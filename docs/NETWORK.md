# Where the app connects

Every place PM Light reaches over the network, how to hold it to them with a firewall, and how to check it yourself.
`app/tests/network_paths.rs` fails when the code names an address that is missing here.

## The short answer

| How it is set                 | Who the app itself connects to                                  |
| ----------------------------- | --------------------------------------------------------------- |
| Directly, as installed        | Proton and Quad9, over HTTPS on port 443                        |
| Directly, another DNS server  | Proton and that server                                          |
| Through Tor                   | Relays of the Tor network, and nothing else                     |

There is no telemetry, no crash reporting, no advertising and no check for updates. Nothing is sent to the author.

## Every destination

### Proton

| Name                                                                            | Port    | When                                        |
| ------------------------------------------------------------------------------- | ------- | ------------------------------------------- |
| `mail-api.proton.me`                                                            | TCP 443 | Always: sign-in, mail, contacts, settings   |
| `verify.proton.me`                                                              | TCP 443 | Only while Proton asks whether you are human |
| `mail-api.protonmailrmez3lotccipshtkleegetolb73fuirgj7r4o4vfu7ozyd.onion`       | 443     | Through Tor only, inside the Tor network    |

For `mail-api.proton.me` only Proton's own keys are accepted, so a firewall that opens TLS to look inside makes the app
stop, not work around it.

The human check is Proton's page in the system's web engine, and it is the one exception to much of what is said here.
It loads further parts from hosts Proton chooses, which the app does not control and which can change. Connected
directly, the engine looks their names up through the system's resolver, not through the DNS server chosen in the app.
Through Tor, the page goes through Tor.

### The DNS server

One server, asked over HTTPS on TCP port 443 at addresses built into the app. The system's resolver is not used, unless
you choose it.

| Server          | Name                 | Addresses                                                                                        |
| --------------- | -------------------- | ------------------------------------------------------------------------------------------------ |
| Quad9 (default) | `dns.quad9.net`      | `9.9.9.9`, `149.112.112.112`, `2620:fe::fe`, `2620:fe::9`                                         |
| Cloudflare      | `cloudflare-dns.com` | `1.1.1.1`, `1.0.0.1`, `2606:4700:4700::1111`, `2606:4700:4700::1001`                              |
| Google          | `dns.google`         | `8.8.8.8`, `8.8.4.4`, `2001:4860:4860::8888`, `2001:4860:4860::8844`                              |
| OpenDNS         | `doh.opendns.com`    | `146.112.41.2`, `208.67.222.222`, `2620:119:fc::2`                                                |
| Your own        | what you enter       | Over HTTPS at your address, or plain DNS over UDP and TCP, port 53 unless you name another        |
| The system's    |                      | Whatever the system asks                                                                         |

The app never moves from one server to another by itself. If the chosen one is blocked, the app stays offline and says
so. Through Tor the server is always Quad9, reached inside Tor.

### Tor

Off unless you turn it on. Then the app connects to relays of the Tor network, over TCP, on whatever port each relay
uses: 443 and 9001 are common. The relays change, so they cannot be listed. Nothing goes out directly, and if Tor cannot
start, the app stays offline.

### Pictures, and Gravatar

Remote pictures in a mail stay held back until you ask for them, and senders' logos come from Proton. Both are fetched by
Proton's servers: the app connects only to Proton.

Gravatar (`www.gravatar.com`) is off by default, and turning it on shows a warning first. The app never connects to it
either: Proton's image proxy does. Gravatar sees Proton's address, not yours, but it does learn the SHA-256 of the
addresses of people who write to you.

### What other programs do for it

- **Links** open in your browser, which then connects to them itself. Through Tor the app asks first, because the browser
  is outside Tor.
- **The web engine.** Mail is drawn inside the app by Blitz, which has nothing to connect with. The system's web engine
  draws the editor, a preview of a PDF, a video, a sound or an SVG, some printouts, and mail if you choose it in
  Settings. Its every connection is sent to a port on this computer that closes it unread. Without it: macOS before 14,
  which cannot do this, where only the page's own policy and switches hold it back.
- **WebView2 on Windows** is part of Microsoft Edge and tries to reach Microsoft by itself. From the app's own pages it
  cannot, for the reason above. While Proton's human check is open without Tor, it can. Windows updates WebView2
  separately from the app.

### On this computer

The app listens only on the loopback address `127.0.0.1`, on ports the system picks: one that closes whatever the web
engine sends, and, with Tor on, the app's own door to Tor. Nothing listens for other computers.

## Firewall

Firewalls that work by program need a rule for each process:

| System  | The app     | The web engine (only for the human check) |
| ------- | ----------- | ----------------------------------------- |
| macOS   | `PM Light`  | `com.apple.WebKit.Networking`             |
| Windows | `pm-light.exe` | `msedgewebview2.exe`                   |
| Linux   | `pm-light`  | `WebKitNetworkProcess`                    |

Other programs use the same web engine, so limit the rule to the app where your firewall can.

### Connected directly

1. Allow the app TCP 443 to `mail-api.proton.me`.
2. Allow it TCP 443 to the addresses of your DNS server, from the table above.
3. Allow connections within the computer (`127.0.0.1`).
4. Deny the app everything else, UDP and port 53 included.
5. Leave the web engine denied. If Proton asks for a human check, allow it for that time, or open the check in the browser
   with the button the app offers.

The app looks names up itself, so a firewall that learns names by watching DNS does not see them. If a rule by name does
not match, use addresses. Proton's network is AS62371. In December 2026 `mail-api.proton.me` was at `185.70.42.41`,
inside `185.70.40.0/22`, which Proton announces. It can move: look the name up again if the app goes offline, and see
[what AS62371 announces now](https://stat.ripe.net/AS62371).

### Through Tor

1. Allow the app outgoing TCP to any address and port.
2. Allow connections within the computer (`127.0.0.1`).
3. Deny it UDP, and port 53 over TCP.
4. To prove that nothing goes around Tor, also deny it `185.70.40.0/22` and the addresses of the DNS servers above. The
   app must keep working.

### By system

- **macOS:** the built-in firewall filters only incoming connections. Use a program such as LuLu or Little Snitch.
- **Windows:** Windows Defender Firewall lets outgoing connections through unless told otherwise, and there a rule that
  blocks wins over one that allows. So either set the outbound default to block and allow each program you use, or use a
  firewall that asks about each program.
- **Linux:** `ufw` and `firewalld` work by address, not by program. OpenSnitch works by program.
- **A router or a Pi-hole** sees only addresses: the app does not ask the network's DNS. If the network blocks DNS over
  HTTPS on purpose, choose its server in the app, beside the sign-in or in the settings.

These are rules to build from, not files to import. They follow from the code, and have not been tried in each of these
firewalls.

## Check it yourself

### A look at the moment

```bash
# macOS
lsof -nP -a -i -p "$(pgrep -x pm-light)"

# Linux: as root, because the app does not let other programs look into it
sudo ss -tunp | grep pm-light
```

```powershell
# Windows
Get-NetTCPConnection -OwningProcess (Get-Process pm-light).Id
```

Directly, expect Proton and the DNS server on port 443; through Tor, only relays. Lines with `127.0.0.1` on both sides are
the app talking to itself. The web engine has processes of its own, named above.

### Every connection, on Linux

A look misses what is over in a moment. This records each connection of the app and of every process it starts, without
what was sent, and then judges each address:

```bash
sudo -E strace -u "$USER" -f -q -Y -s 0 -e trace=connect,sendto,sendmsg,getsockname \
    -o connections.trace pm-light
python3 -I scripts/connections.py connections.trace --way direct    # or: --way tor
```

It names the owner of each address, and fails on any that is not expected and on any lookup through port 53. Under
`direct` it knows Proton and Quad9. It asks RIPEstat who owns the addresses, and the Tor Project which of them are
relays, so those two services learn the addresses in the trace.

The project runs the same check on itself: the long run (`.github/workflows/long-run.yml`) uses the real app for an hour
on a test account, directly and through Tor, and fails on a connection to anyone else and on a name looked up through
the system. On Linux strace sees every connection; on macOS tcpdump names the process of every packet, and the process
another acts for, so a name the system's resolver looks up for the app is the app's; on Windows the kernel's own events
give every connection with its process and every name a process asks the system for (`scripts/system-watch.py`).

### What is in the traffic

Wireshark shows where connections go, but not what they carry: the app accepts only Proton's keys, so a proxy that opens
TLS is refused. The requests themselves are in the source, and [PROTOCOL.md](PROTOCOL.md) lists them.
