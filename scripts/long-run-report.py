"""One report of the whole long run, every system side by side, from what each job's judges wrote (soak-report.py,
connections.py, system-watch.py): memory, the processor, the window's answers, what was done, what was asked of
Proton, and every place the app reached as the system saw it. Markdown, for the run's page and as a file.

    python3 -I scripts/long-run-report.py <folder of the run's artifacts> [<report.md>]
    python3 -I scripts/long-run-report.py --self-test

Each job's artifact is a folder named `long-run-<system>`. A system whose job wrote nothing is named as missing: a
report that leaves it out would read as if all were well there. Numbers, owners and fixed words only.
"""

import json
import os
import sys
import tempfile

PREFIX = "long-run-"
NAMES = {"linux-direct": "Linux", "linux-tor": "Linux, through Tor", "macOS": "macOS", "Windows": "Windows"}
WATCHED = {
    "linux-direct": "strace, every call of every process",
    "linux-tor": "strace, every call of every process",
    "macOS": "tcpdump on pktap, the process of every packet",
    "Windows": "the kernel's events (ETW), the process of every connection",
}


def load(path):
    try:
        with open(path, encoding="utf-8") as file:
            return json.load(file)
    except (OSError, ValueError):
        return None


def numbers(text):
    return [int(n) for n in str(text or "").split(",") if n.strip().isdigit()]


def median(figures):
    ordered = sorted(figures)
    return ordered[len(ordered) // 2] if ordered else None


def settled_and_last(figures):
    """As soak-report.py judges it: the second quarter against the last."""
    if len(figures) < 8:
        return None, None
    quarter = len(figures) // 4
    mean = lambda part: sum(part) / len(part)
    return mean(figures[quarter : 2 * quarter]), mean(figures[-quarter:])


def shown(value, unit=""):
    if value is None:
        return "—"
    if isinstance(value, float):
        value = round(value)
    return f"{value}{unit}"


class System:
    def __init__(self, key, folder):
        self.key, self.name = key, NAMES.get(key, key)
        self.soak = load(os.path.join(folder, "soak.json")) if folder else None
        self.connections = load(os.path.join(folder, "connections.json")) if folder else None
        self.watch = load(os.path.join(folder, "watch.json")) if folder else None
        self.values = (self.soak or {}).get("values", {})

    def figure(self, key):
        found = self.values.get(key)
        return int(found) if str(found or "").isdigit() else None

    def problems(self):
        found = list((self.soak or {}).get("problems", []))
        found += (self.connections or {}).get("problems", [])
        found += (self.watch or {}).get("problems", [])
        if self.soak is None:
            found.append("the long run wrote no figures")
        if self.connections is None:
            found.append("no connection was judged")
        return found

    def warnings(self):
        return list((self.soak or {}).get("warnings", []))

    def verdict(self):
        problems, warnings = len(self.problems()), len(self.warnings())
        if problems:
            return f"**failed**, {problems} problems"
        return f"passed, {warnings} warnings" if warnings else "passed"


def table(head, rows):
    lines = ["| " + " | ".join(head) + " |", "|" + "---|" * len(head)]
    lines += ["| " + " | ".join(str(cell) for cell in row) + " |" for row in rows]
    return lines + [""]


def memory_rows(systems):
    rows = []
    for system in systems:
        memory = numbers(system.values.get("memory MB"))
        own = numbers(system.values.get("own memory MB"))
        processes = numbers(system.values.get("processes"))
        settled, last = settled_and_last(memory)
        own_settled, own_last = settled_and_last(own)
        peak = max(numbers(system.values.get("peak memory MB")) or [0]) or None
        during = next((k.removeprefix("highest memory ") for k in system.values if k.startswith("highest memory ")), "")
        growth = None if settled is None else f"{last - settled:+.0f} MB"
        rows.append([
            system.name, shown(settled, " MB"), shown(median(memory), " MB"),
            f"{shown(peak, ' MB')}{f' ({during})' if peak and during else ''}", shown(memory[-1] if memory else None, " MB"),
            shown(growth), f"{shown(own_settled)} → {shown(own_last, ' MB')}",
            shown(median(numbers(system.values.get("pages of files MB"))), " MB"),
            shown(system.figure("memory after pressure MB"), " MB"),
            f"{shown(median(processes))}, at most {shown(max(processes) if processes else None)}",
        ])
    return table(["System", "Settled", "Median", "Peak", "End", "Growth", "Program's own", "Files beside it",
                  "After pressure", "Processes"], rows)


def processor_rows(systems):
    rows = []
    for system in systems:
        spent = numbers(system.values.get("processor ms"))
        rows.append([
            system.name,
            shown(sum(spent) / 1000 if spent else None, " s"),
            shown(sum(spent) / len(spent) / 600 if spent else None, "%"),
            shown(max(spent) / 600 if spent else None, "%"),
            shown(system.figure("quiet processor ms"), " ms"),
            shown(system.figure("minimised processor ms"), " ms"),
        ])
    return table(["System", "In all", "Of one core, on average", "Busiest minute", "A minute alone, in sight",
                  "A minute alone, minimised"], rows)


def window_rows(systems):
    rows = []
    for system in systems:
        waits = {k.removeprefix("longest wait "): v for k, v in system.values.items() if k.startswith("longest wait ")}
        slowest = max(waits, key=lambda key: int(waits[key]) if str(waits[key]).isdigit() else 0, default="")
        rows.append([
            system.name, shown(system.figure("waits asked")), shown(system.figure("waits most ms"), " ms"),
            f"{shown(system.figure('waits longest ms'), ' ms')}{f' ({slowest})' if slowest else ''}",
            shown(system.figure("found minimised")),
        ])
    return table(["System", "Answers measured", "99 in 100 within", "Longest", "Found minimised after it was back"],
                 rows)


def action_rows(systems):
    names = sorted({k.removeprefix("action ") for s in systems for k in s.values if k.startswith("action ")})
    rows = [[name] + [shown(s.figure(f"action {name}")) for s in systems] for name in names]
    rows.append(["**in all**"] + [
        shown(sum(int(v) for k, v in s.values.items() if k.startswith("action ") and str(v).isdigit()) or None)
        for s in systems
    ])
    return table(["Action"] + [s.name for s in systems], rows)


def request_rows(systems):
    rows = []
    for system in systems:
        repeats = sum(int(v) for k, v in system.values.items() if k.startswith("repeated ") and str(v).isdigit())
        answered = sum(int(v) for k, v in system.values.items() if k.startswith("answered ") and str(v).isdigit())
        rows.append([
            system.name, shown(system.figure("requests")), shown(system.figure("most in a minute")),
            shown(system.figure("most pictures in a minute")), shown(repeats), shown(answered),
            shown(system.figure("turned away at the door to nowhere")),
        ])
    return table(["System", "Requests", "Busiest minute", "Pictures in a minute", "Asked again within a second",
                  "Answered with an error", "Turned away at the door to nowhere"], rows)


def account_rows(systems):
    keys = ["accounts", "accounts at the end", "account switches", "mails of another account", "minutes at rest",
            "asked at rest", "most at rest in a minute"]
    rows = [[system.name] + [shown(system.figure(key)) for key in keys] for system in systems]
    return table(["System", "At the start", "At the end", "Another took the window", "Mail of another listed",
                  "Whole minutes at rest", "Requests in them", "Most in one"], rows)


def network(system):
    lines = [f"**{system.name}**, watched by {WATCHED.get(system.key, 'the system')}.", ""]
    if system.watch:
        lines += [f"The system saw {system.watch.get('processes', 0)} processes of the app reach "
                  f"{system.watch.get('places', 0)} places, and look up {system.watch.get('lookups', 0)} names "
                  "through the system's resolver.", ""]
    if not system.connections:
        return lines + ["No connection was judged.", ""]
    rows = [[row.get("owner", ""), row.get("verdict", ""), row.get("addresses", 0),
             ", ".join(str(port) for port in row.get("ports", []))] for row in system.connections.get("rows", [])]
    return lines + table(["Whom it reached", "Verdict", "Addresses", "Ports"], rows)


def chart(systems):
    """Memory per minute, one line for each system, drawn by GitHub from Mermaid."""
    series = [(s.name, numbers(s.values.get("memory MB"))) for s in systems]
    series = [(name, figures) for name, figures in series if figures]
    if not series:
        return []
    longest = max(len(figures) for _, figures in series)
    top = max(max(figures) for _, figures in series)
    lines = ["```mermaid", "xychart-beta", '    title "Memory each minute, MB"',
             f'    x-axis "minute" 1 --> {longest}', f'    y-axis "MB" 0 --> {top + top // 10 + 1}']
    lines += [f"    line [{', '.join(str(n) for n in figures)}]" for _, figures in series]
    lines += ["```", "", "Lines, in order: " + ", ".join(name for name, _ in series) + ".", ""]
    return lines


def report(folder):
    found = {}
    for entry in sorted(os.listdir(folder)) if os.path.isdir(folder) else []:
        if entry.startswith(PREFIX) and os.path.isdir(os.path.join(folder, entry)):
            found[entry.removeprefix(PREFIX)] = os.path.join(folder, entry)
    keys = list(NAMES) + sorted(key for key in found if key not in NAMES)
    systems = [System(key, found.get(key)) for key in keys]
    minutes = max((s.figure("minutes") or 0 for s in systems), default=0)
    lines = [f"# The long run: {minutes} minutes on each system", ""]
    lines += table(["System", "Verdict", "Seed", "Minutes", "Actions"], [
        [s.name, s.verdict(), shown(s.figure("seed")), shown(s.figure("minutes")),
         shown(sum(int(v) for k, v in s.values.items() if k.startswith("action ") and str(v).isdigit()) or None)]
        for s in systems
    ])
    lines += ["## Memory", "", "The app with its web engine's processes, as the system counts it: Activity Monitor's "
              "Memory on macOS, Task Manager's on Windows, on Linux the pages the app wrote and no one shares. Files beside "
              "it, on Linux: code and the like that only the app maps, which the system drops at will.", ""]
    lines += memory_rows(systems) + chart(systems)
    lines += ["## The processor", ""] + processor_rows(systems)
    lines += ["## The window", "", "How long the window kept a person waiting for an answer.", ""]
    lines += window_rows(systems)
    lines += ["## What was done", ""] + action_rows(systems)
    lines += ["## What was asked of Proton", ""] + request_rows(systems)
    lines += ["## The accounts", "", "One on screen, the others at rest, asked only how much unread mail they have.", ""]
    lines += account_rows(systems)
    lines += ["## The network", "", "Every place the app and its web engine's processes reached, as the system saw it, "
              "and whom each address belongs to. Directly the app may reach Proton and Quad9 only; through Tor, "
              "Tor's relays only; and it looks up no name through the system.", ""]
    for system in systems:
        lines += network(system)
    lines += ["## Problems and warnings", ""]
    for system in systems:
        problems, warnings = system.problems(), system.warnings()
        if not problems and not warnings:
            lines += [f"- {system.name}: none"]
        lines += [f"- {system.name}, problem: {problem}" for problem in problems]
        lines += [f"- {system.name}, warning: {warning}" for warning in warnings]
    return "\n".join(lines) + "\n", any(system.problems() for system in systems)


def self_test():
    failed = []
    with tempfile.TemporaryDirectory() as folder:
        def write(system, name, content):
            os.makedirs(os.path.join(folder, PREFIX + system), exist_ok=True)
            with open(os.path.join(folder, PREFIX + system, name), "w", encoding="utf-8") as file:
                json.dump(content, file)

        memory = ",".join(str(n) for n in [90, 92, 91, 93, 95, 94, 96, 95, 97, 96])
        good = {"values": {"minutes": "60", "seed": "7", "memory MB": memory, "own memory MB": memory,
                           "processes": "3,3,3,3,3,3,3,3,3,3", "peak memory MB": "100,180,99",
                           "highest memory Print": "180", "processor ms": "6000,12000", "quiet processor ms": "300",
                           "minimised processor ms": "100", "waits asked": "900", "waits most ms": "30",
                           "waits longest ms": "400", "longest wait Language": "400", "action Rush": "12",
                           "action Print": "9", "requests": "800", "answered 422 GET /x": "2",
                           "accounts": "2", "accounts at the end": "2", "account switches": "21",
                           "mails of another account": "0", "minutes at rest": "33", "asked at rest": "34",
                           "most at rest in a minute": "3"},
                "warnings": [], "problems": []}
        reached = {"way": "direct", "rows": [{"owner": "AS62371 PROTON", "verdict": "allowed", "addresses": 2,
                                              "ports": [443]}], "problems": []}
        for system in ("linux-direct", "linux-tor", "macOS", "Windows"):
            write(system, "soak.json", good)
            write(system, "connections.json", reached)
        files = {**good, "values": {**good["values"], "pages of files MB": "120,134,150"}}
        write("linux-direct", "soak.json", files)
        write("Windows", "watch.json", {"processes": 5, "places": 3, "lookups": 0, "problems": []})
        text, failing = report(folder)
        for title, holds in [
            ("a clean run passes", not failing),
            ("every system is named", all(name in text for name in NAMES.values())),
            ("the peak and its action", "180 MB (Print)" in text),
            ("the longest wait and its action", "400 ms (Language)" in text),
            ("the actions added up", "| **in all** | 21 |" in text),
            ("the owner reached", "AS62371 PROTON | allowed | 2 | 443" in text),
            ("the system's own view", "5 processes of the app reach 3 places" in text),
            ("the accounts", "| macOS | 2 | 2 | 21 | 0 | 33 | 34 | 3 |" in text),
            ("a chart of memory", "xychart-beta" in text and "line [90, 92" in text),
            ("the growth", "+4 MB" in text),
            ("the pages of files", "| 134 MB | — |" in text and "| — | — |" in text),
        ]:
            if not holds:
                failed.append(title)
        write("macOS", "connections.json", {**reached, "problems": ["8.8.8.8 (GOOGLE), which is none of Proton"]})
        text, failing = report(folder)
        if not failing or "macOS, problem: 8.8.8.8" not in text or "**failed**, 1 problems" not in text:
            failed.append("a place not allowed fails the report")
        write("macOS", "connections.json", reached)
        write("Windows", "watch.json", {"processes": 5, "places": 3, "lookups": 1,
                                        "problems": ["1 names looked up through the system's resolver"]})
        text, failing = report(folder)
        if not failing or "Windows, problem: 1 names looked up" not in text:
            failed.append("a name looked up through the system fails the report")
        os.remove(os.path.join(folder, PREFIX + "Windows", "soak.json"))
        text, failing = report(folder)
        if not failing or "Windows, problem: the long run wrote no figures" not in text:
            failed.append("a system with no figures fails the report")
    text, failing = report("/nonexistent")
    if not failing:
        failed.append("no artifacts at all fails the report")
    for title in failed:
        print(f"::error::self-test: {title}")
    print(f"self-test: {'failed' if failed else 'passed'}")
    return 1 if failed else 0


def main():
    if "--self-test" in sys.argv:
        return self_test()
    if len(sys.argv) < 2:
        print("usage: long-run-report.py <folder> [<report.md>]")
        return 2
    text, failing = report(sys.argv[1])
    print(text)
    if len(sys.argv) > 2:
        with open(sys.argv[2], "w", encoding="utf-8") as file:
            file.write(text)
    return 1 if failing else 0


if __name__ == "__main__":
    sys.exit(main())
