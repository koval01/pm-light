#!/usr/bin/env python3
"""Says when Proton's keys are no longer the ones the app was built with.

The app connects only to the keys in PROTON_PINS (core/src/tls.rs). If Proton retired all of them, no copy of the app
could connect until an update, and Proton announces nothing. The keys come from the source of Proton's own Bridge,
TrustedAPIPins, which has to be ready before Proton's servers change theirs. Two things are compared:

    the list in Bridge      a key added or taken away there is the early warning
    the key in use          a server already on a backup key means that the current one is gone

    scripts/proton-keys.py          looks, and fails on any difference
    scripts/proton-keys.py --test   checks its own rules, without the network
"""

import base64
import hashlib
import json
import os
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
BRIDGE = "https://api.github.com/repos/ProtonMail/proton-bridge/contents/internal/dialer/dialer_pinning.go"
HOST = "mail-api.proton.me"
PIN = re.compile(r'"([A-Za-z0-9+/]{43}=)"')


def ours(source):
    """In their order: the current key, then the backups."""
    listed = re.search(r"pub const PROTON_PINS: &\[&str\] = &\[(.*?)\];", source, re.S)
    return PIN.findall(listed.group(1)) if listed else []


def bridges(source):
    """The keys listed under `// proton.me`, up to the next heading or the end of the list."""
    listed = re.search(r"TrustedAPIPins = \[\]string\{.*?\n\s*// proton\.me\n(.*?)(?:\n\s*//|\n\})", source, re.S)
    return PIN.findall(listed.group(1)) if listed else []


def news(app, bridge, in_use):
    if not app or not bridge:
        # A list that moved or was written another way must not pass for one with no news.
        return ["the keys could not be read: " + ("core/src/tls.rs" if not app else "Bridge's source")]
    found = [f"Bridge trusts a key the app does not: {key}" for key in bridge if key not in app]
    found += [f"Bridge no longer trusts a key the app does: {key}" for key in app if key not in bridge]
    if in_use not in app:
        found.append(f"{HOST} uses a key the app does not know, and no copy of the app can connect: {in_use}")
    elif in_use != app[0]:
        found.append(f"{HOST} has gone over to a backup key: {in_use}")
    return found


def bridge_source():
    headers = {"User-Agent": "pm-light-key-check", "Accept": "application/vnd.github+json"}
    if os.environ.get("GITHUB_TOKEN"):
        headers["Authorization"] = "Bearer " + os.environ["GITHUB_TOKEN"]
    # curl, held to HTTPS and following no redirects: urllib would open a file:// address as well. The headers go in by
    # its input, where no other program sees the token.
    ask = ["curl", "--proto", "=https", "--fail", "--silent", "--show-error", "--max-time", "30"]
    ask += ["--header", "@-", BRIDGE]
    given = "".join(f"{name}: {value}\n" for name, value in headers.items())
    answer = subprocess.run(ask, input=given, capture_output=True, text=True, check=False)
    if answer.returncode:
        sys.exit(answer.stderr)
    return base64.b64decode(json.loads(answer.stdout)["content"]).decode()


def key_in_use():
    """The SHA-256 of the public key the server shows, as the app computes it."""

    def openssl(*arguments, given=b""):
        return subprocess.run(["openssl", *arguments], input=given, capture_output=True, timeout=30, check=True).stdout

    shown = openssl("s_client", "-connect", f"{HOST}:443", "-servername", HOST)
    key = openssl("x509", "-noout", "-pubkey", given=shown)
    der = openssl("pkey", "-pubin", "-outform", "der", given=key)
    return base64.b64encode(hashlib.sha256(der).digest()).decode()


def look():
    app = ours((ROOT / "core/src/tls.rs").read_text())
    found = news(app, bridges(bridge_source()), key_in_use())
    for line in found:
        print(line)
    if found:
        sys.exit("\nCompare with Bridge's source by hand, then put its list into PROTON_PINS and make a release.")
    print(f"Proton's keys are the {len(app)} the app knows")


def test():
    a, b, c, d = (letter * 43 + "=" for letter in "abcd")
    assert news([a, b, c], [a, b, c], a) == []
    assert "does not: " + d in news([a, b, c], [a, b, c, d], a)[0]
    assert "no longer" in news([a, b, c], [a, b], a)[0]
    assert "backup" in news([a, b, c], [a, b, c], b)[0]
    assert "no copy" in news([a, b, c], [a, b, c], d)[0]
    assert len(news([], [a], a)) == len(news([a], [], a)) == 1
    go = f'''// pin-sha256="{d}" is not in the list
var TrustedAPIPins = []string{{ //nolint
	// protonmail.com
	`pin-sha256="{d}"`, // current

	// proton.me
	`pin-sha256="{a}"`, // current
	`pin-sha256="{b}"`, // backup

	// proxies
	`pin-sha256="{c}"`,
}}
'''
    assert bridges(go) == [a, b]
    assert bridges(go.replace("\n\t// proxies", "")) == [a, b, c]
    assert bridges(go.replace("// proton.me", "// other")) == []
    assert len(ours((ROOT / "core/src/tls.rs").read_text())) == 3
    print("self-test passed")


if __name__ == "__main__":
    test() if "--test" in sys.argv[1:] else look()
