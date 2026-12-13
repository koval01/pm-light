"""What the system itself saw the app reach over the network, on macOS and Windows, for `connections.py` to judge.

Linux has strace (long-run.yml). On macOS, tcpdump on the `pktap` interface names the process of every packet, and,
as `eproc`, the process another one acts for: a name the system's resolver looks up for the app is the app's. On
Windows, the kernel's own events (ETW) give every connection with the number of its process, every process started
with its parent's, and every name a process asked the system's resolver for.

The app is the program named and, on macOS, WebKit's processes (`com.apple.WebKit.*`); on Windows the program and
every process under it, WebView2's among them. What they reached is written in strace's words, which
`connections.py` reads; a port one of them listened on, as the app's door to nowhere does, is written as held by it.

A name looked up through the system's resolver went around Quad9's DNS over HTTPS, and stops the run. So does a
watch that saw nothing of the app: the watch is then broken, not the app clean. `--expect-lookups` is for a program
that does look names up through the system, such as curl, which the run reaches first to see that the watch sees.

    python3 -I scripts/system-watch.py pktap <outgoing packets> <answers> <trace out> --program pm-light
    python3 -I scripts/system-watch.py etw <events> <trace out> --program pm-light.exe
    python3 -I scripts/system-watch.py --self-test

The packets come from `tcpdump -i pktap,all -k NPI -n -q -l -Q "dir=out"`: SYN alone and UDP, and SYN-ACK alone for the
answers. The events are lines of tab-separated fields written from `Get-WinEvent` by long-run.yml:
`start pid parent image`, `stop pid`, `connect pid address port`, `udp pid address port`, `accept pid port port`, `lookup pid`, with
the addresses and ports as the kernel gives them (little-endian numbers, or bytes for IPv6). No name of anything
looked up or reached is read or written: numbers only.
"""

import argparse
import ipaddress
import json
import re
import sys

WEBKIT = "com.apple.WebKit"
# A packet's process and the process it acts for, as tcpdump's pktap metadata names them.
PROCESS = re.compile(r"(?:^|[ (,])proc ([^:,()]+):(\d+)")
ACTING_FOR = re.compile(r"(?:^|[ (,])eproc ([^:,()]+):(\d+)")
PACKET = re.compile(r"^\S+ \((?P<meta>[^)]*)\) IP6? (?P<source>\S+) > (?P<target>\S+): (?P<kind>tcp|UDP)\b")
DNS = 53


def place(text):
    """An address and port as tcpdump writes them, `10.0.0.1.443` or `2001:db8::1.443`."""
    address, _, port = text.rpartition(".")
    if not port.isascii() or not port.isdigit():
        return None
    try:
        return ipaddress.ip_address(address), int(port)
    except ValueError:
        return None


def owner(meta):
    """The process a packet is for: the one acted for if there is one, else the one that sent it."""
    found = ACTING_FOR.search(meta) or PROCESS.search(meta)
    return (found.group(1).strip(), int(found.group(2))) if found else None


def is_ours(name, program):
    return name == program or (program == "pm-light" and name.startswith(WEBKIT))


def strace_line(pid, call, address, port):
    if address.version == 6:
        where = (
            f"{{sa_family=AF_INET6, sin6_port=htons({port}), sin6_flowinfo=htonl(0), "
            f'inet_pton(AF_INET6, "{address}", &sin6_addr), sin6_scope_id=0}}, 28'
        )
    else:
        where = f'{{sa_family=AF_INET, sin_port=htons({port}), sin_addr=inet_addr("{address}")}}, 16'
    if call == "getsockname":
        return f"{pid}  getsockname(0, {where.rsplit(', ', 1)[0]}, [128 => 16]) = 0"
    return f"{pid}  {call}(0, {where}) = 0"


class Seen:
    def __init__(self):
        self.lines, self.reached, self.lookups, self.processes = [], set(), 0, set()

    def reach(self, pid, call, address, port):
        self.processes.add(pid)
        self.reached.add((address, port))
        if port == DNS:
            self.lookups += 1
        self.lines.append(strace_line(pid, call, address, port))

    def hold(self, pid, address, port):
        self.processes.add(pid)
        self.lines.append(strace_line(pid, "getsockname", address, port))


def read_pktap(outgoing, answers, program):
    seen = Seen()
    for line in answers:
        packet = PACKET.match(line)
        who = packet and owner(packet.group("meta"))
        local = packet and place(packet.group("source"))
        # The SYN-ACK of a connection that one of the app's processes accepted: the port it listens on is its own.
        if who and local and packet.group("kind") == "tcp" and is_ours(who[0], program) and local[0].is_loopback:
            seen.hold(who[1], *local)
    for line in outgoing:
        packet = PACKET.match(line)
        who = packet and owner(packet.group("meta"))
        target = packet and place(packet.group("target"))
        if who and target and is_ours(who[0], program):
            seen.reach(who[1], "connect" if packet.group("kind") == "tcp" else "sendto", *target)
    return seen


def kernel_address(text):
    """An address as the kernel's events give it: a little-endian number for IPv4, sixteen bytes for IPv6."""
    parts = text.split()
    if len(parts) == 16 and all(part.isdigit() and int(part) < 256 for part in parts):
        return ipaddress.IPv6Address(bytes(int(part) for part in parts))
    if len(parts) == 1 and parts[0].isascii() and parts[0].isdigit() and int(parts[0]) < 2**32:
        address = ipaddress.IPv4Address(int(parts[0]).to_bytes(4, "little"))
        return address
    return None


def kernel_port(text):
    """A port in the network's order, read as a little-endian number."""
    if not text.isascii() or not text.isdigit() or int(text) >= 2**16:
        return None
    return int.from_bytes(int(text).to_bytes(2, "little"), "big")


def number(text):
    return int(text) if text.isascii() and text.isdigit() and len(text) <= 10 else None


def read_etw(lines, program):
    """The events in the order they came. Windows gives the number of a process that ended to the next one: in an hour
    the app's webviews start and end hundreds of processes, and a number once the app's later named the runner's own
    and curl's connections. A process is the app's only while it lives, from its start to its end."""
    rows = [line.rstrip("\n").split("\t") for line in lines]
    live, ever = set(), set()
    seen = Seen()
    for row in rows:
        pid = number(row[1]) if len(row) > 1 else None
        if len(row) == 4 and row[0] == "start" and pid is not None and number(row[2]) is not None:
            image = row[3].replace("\\", "/").rsplit("/", 1)[-1].lower()
            live.discard(pid)
            if image == program.lower() or number(row[2]) in live:
                live.add(pid)
                ever.add(pid)
            continue
        if len(row) == 2 and row[0] == "stop":
            live.discard(pid)
            continue
        if pid not in live:
            continue
        if len(row) == 4 and row[0] in ("connect", "udp"):
            address, port = kernel_address(row[2]), kernel_port(row[3])
            if address is not None and port is not None:
                seen.reach(pid, "connect" if row[0] == "connect" else "sendto", address, port)
        elif len(row) in (3, 4) and row[0] == "accept":
            # Both ends of a connection the app accepted: the port it listens on, and the other, which on the loopback
            # interface is one of its own processes too.
            for port in filter(lambda port: port is not None, map(kernel_port, row[2:])):
                seen.hold(pid, ipaddress.ip_address("127.0.0.1"), port)
        elif len(row) == 2 and row[0] == "lookup":
            seen.processes.add(pid)
            seen.lookups += 1
    return seen, len(ever)


def verdict(seen, expect_lookups):
    """What is wrong with what the watch saw, as words for the run's page."""
    problems = []
    if not seen.reached:
        problems.append("the system's watch saw no connection of the program: the watch is broken")
    if expect_lookups and not seen.lookups:
        problems.append("the system's watch saw the program look up no name, though it does")
    if not expect_lookups and seen.lookups:
        problems.append(f"{seen.lookups} names looked up through the system's resolver, around Quad9's DNS over HTTPS")
    return problems


def self_test():
    failed = []

    def check(title, condition):
        if not condition:
            failed.append(title)

    out = [
        "1797169785.086446 (en0, proc mDNSResponder:198, eproc curl:1055) IP 192.168.64.8.59718 > 192.168.64.1.53: UDP, length 29",
        "1797169785.105484 (en0, proc curl:1055) IP 192.168.64.8.49161 > 172.66.147.243.443: tcp 0",
        "1797169785.192369 (en0, proc curl:1057) IP6 fd00::8.49162 > 2606:4700::6812:179a.443: tcp 0",
        "1797169785.2 (en0, proc Safari:77) IP 192.168.64.8.49170 > 10.9.9.9.443: tcp 0",
        "1797169785.3 (lo0, proc com.apple.WebKit:310, eproc pm-light:300) IP 127.0.0.1.50000 > 127.0.0.1.61000: tcp 0",
        "1797169785.4 (en0, proc com.apple.WebKit:311) IP 192.168.64.8.50001 > 185.70.42.37.443: UDP, length 1200",
        "1797169785.5 (en0, proc pm-light:300) IP 192.168.64.8.50002 > 185.70.42.37.443: tcp 0",
        "garbage (en0, proc pm-light:300) IP 1.2.3.4.x > 5.6.7.8.y: tcp 0",
        "1797169785.6 (en0, proc pm-light:300) IP 192.168.64.8.50003 > 999.1.1.1.443: tcp 0",
        "1797169785.7 (en0, proc pm-light-evil:9) IP 192.168.64.8.50004 > 9.9.9.9.443: tcp 0",
    ]
    answers = ["1797169785.31 (lo0, proc pm-light:300) IP 127.0.0.1.61000 > 127.0.0.1.50000: tcp 0"]
    curl = read_pktap(out, [], "curl")
    check("curl's two connections and its lookup", len(curl.reached) == 3 and curl.lookups == 1)
    check("the lookup belongs to the process acted for", any(port == DNS for _, port in curl.reached))
    check("curl's IPv6 address", ipaddress.ip_address("2606:4700::6812:179a") in {a for a, _ in curl.reached})
    app = read_pktap(out, answers, "pm-light")
    reached = {(str(a), p) for a, p in app.reached}
    check("WebKit's QUIC packet is the app's", ("185.70.42.37", 443) in reached and app.lookups == 0)
    check("WebKit acting for the app reaches the door", ("127.0.0.1", 61000) in reached)
    check("a stranger's packet is not the app's", ("10.9.9.9", 443) not in reached and ("9.9.9.9", 443) not in reached)
    check("broken lines are passed over", len(app.reached) == 2 and len(app.lines) == 4)
    check("the door is held", any("getsockname" in line and "htons(61000)" in line for line in app.lines))
    check("a door answered by a stranger is not the app's", not read_pktap([], [answers[0].replace("pm-light", "nc")], "pm-light").lines)

    # Windows: curl, a WebView2 under the app, a stranger; the example address 172.66.147.243 and port 443 as the
    # kernel's events give them, read off a real run.
    events = [
        "start\t500\t1\tC:\\Program\\pm-light.exe",
        "start\t600\t500\tC:\\Program\\msedgewebview2.exe",
        "start\t700\t600\tC:\\Program\\msedgewebview2.exe",
        "start\t800\t1\tC:\\Windows\\curl.exe",
        "connect\t700\t4086514348\t47873",
        "udp\t600\t4086514348\t47873",
        "connect\t800\t4086514348\t47873",
        "connect\t500\t" + " ".join(["32", "1", "13", "184"] + ["0"] * 11 + ["1"]) + "\t47873",
        "accept\t500\t15043\t47873",
        "lookup\t800",
        "lookup\t9",
        "connect\tx\t1\t2",
        "connect\t500\t99999999999\t47873",
        "connect\t500\t4086514348\t99999999",
    ]
    app, count = read_etw(events, "pm-light.exe")
    reached = {(str(a), p) for a, p in app.reached}
    check("the app and both of WebView2's processes", count == 3)
    check("the kernel's address and port read", ("172.66.147.243", 443) in reached)
    check("an IPv6 address from its bytes", ("2001:db8::1", 443) in reached)
    check("curl is not the app", len(app.reached) == 2 and app.lookups == 0)
    held = [line for line in app.lines if "getsockname" in line]
    check("both ports of an accepted connection are held", len(held) == 2 and "htons(49978)" in held[0])
    curl, _ = read_etw(events, "curl.exe")
    check("curl's lookup", curl.lookups == 1 and len(curl.reached) == 1)
    check("no program, nothing seen", read_etw(events, "nothing.exe")[1] == 0)
    # A number the app's process had, given to another process after it ended, or after it started again.
    reused = [
        "start\t500\t1\tC:\\Program\\pm-light.exe",
        "start\t600\t500\tC:\\Program\\msedgewebview2.exe",
        "stop\t600",
        "start\t610\t500\tC:\\Program\\msedgewebview2.exe",
        "start\t600\t4\tC:\\Windows\\svchost.exe",
        "connect\t600\t4086514348\t47873",
        "stop\t610",
        "connect\t610\t4086514348\t47873",
        "start\t610\t9\tC:\\Windows\\curl.exe",
        "start\t620\t610\tC:\\Windows\\conhost.exe",
        "lookup\t620",
        "connect\t500\t" + " ".join(["32", "1", "13", "184"] + ["0"] * 11 + ["1"]) + "\t47873",
    ]
    again, count = read_etw(reused, "pm-light.exe")
    check("a number given again is not the app's", count == 3 and len(again.reached) == 1 and again.lookups == 0)

    check("a clean run passes", verdict(app, False) == [])
    check("a lookup stops the run", len(verdict(curl, False)) == 1)
    check("nothing seen stops the run", len(verdict(Seen(), False)) == 1)
    check("curl looked nothing up: the watch is broken", len(verdict(app, True)) == 1)
    check("curl seen whole", verdict(curl, True) == [])
    for title in failed:
        print(f"::error::self-test: {title}")
    print(f"self-test: {'failed' if failed else 'passed'}")
    return 1 if failed else 0


def main():
    if "--self-test" in sys.argv:
        return self_test()
    parser = argparse.ArgumentParser()
    parser.add_argument("format", choices=["pktap", "etw"])
    parser.add_argument("files", nargs="+")
    parser.add_argument("--program", required=True)
    parser.add_argument("--expect-lookups", action="store_true")
    parser.add_argument("--json")
    arguments = parser.parse_args()
    if arguments.format == "pktap":
        outgoing, answers, out = (arguments.files + [None, None])[:3]
        with open(outgoing, encoding="utf-8", errors="replace") as one, open(answers, encoding="utf-8", errors="replace") as two:
            seen = read_pktap(one, two, arguments.program)
        processes = len(seen.processes)
    else:
        events, out = (arguments.files + [None])[:2]
        with open(events, encoding="utf-8", errors="replace") as lines:
            seen, processes = read_etw(lines, arguments.program)
    if out:
        with open(out, "w", encoding="utf-8") as trace:
            trace.write("\n".join(seen.lines) + "\n")
    problems = verdict(seen, arguments.expect_lookups)
    print(f"the system saw {arguments.program}: {processes} processes, {len(seen.reached)} places reached, "
          f"{seen.lookups} names looked up through the system")
    if arguments.json:
        with open(arguments.json, "w", encoding="utf-8") as report:
            json.dump({"processes": processes, "places": len(seen.reached), "lookups": seen.lookups,
                       "problems": problems}, report)
    for problem in problems:
        print(f"::error::{problem}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
