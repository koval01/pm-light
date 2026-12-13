#!/usr/bin/env python3
"""Says what came out at the sources Dependabot and the advisory databases do not cover.

Proton's cryptography is taken from its repository at one commit, and some crates are kept in vendor/ with changes.
A fix there has no new version on a registry that anything here would notice, and Proton has fixed faults in how
signatures are read with a line in its history and no advisory. This compares what is used with what is out, and
fails when there is something no one has looked at yet.

    scripts/upstream.py           looks, and fails on anything new
    scripts/upstream.py --test    checks its own rules, without the network

Having looked at a version that is not taken, put it in LOOKED_AT with the reason.
"""

import json
import os
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
PROTON = "ProtonMail/proton-crypto-rs"
# Proton puts this commit on top anew at each push, so nothing is ever taken at it, and it changes no code.
ON_TOP = "configure proton registry"
VENDORED = sorted(manifest.parent.name for manifest in ROOT.glob("vendor/*/Cargo.toml"))
# The newest version or commit someone read and left, and why.
LOOKED_AT = {}


def fetch(url):
    headers = {"User-Agent": "pm-light-upstream-check", "Accept": "application/json"}
    if url.startswith("https://api.github.com/") and os.environ.get("GITHUB_TOKEN"):
        headers["Authorization"] = "Bearer " + os.environ["GITHUB_TOKEN"]
    # curl, held to HTTPS and following no redirects: urllib would open a file:// address as well. The headers go in by
    # its input, where no other program sees the token.
    ask = ["curl", "--proto", "=https", "--fail", "--silent", "--show-error", "--max-time", "30"]
    ask += ["--header", "@-", url]
    given = "".join(f"{name}: {value}\n" for name, value in headers.items())
    answer = subprocess.run(ask, input=given, capture_output=True, text=True, check=False)
    if answer.returncode:
        sys.exit(answer.stderr)
    return json.loads(answer.stdout)


def pinned():
    """The one commit Proton's crates are taken at: two would be two copies of the cryptography."""
    found = set()
    for manifest in ("core/Cargo.toml", "app/Cargo.toml"):
        for line in (ROOT / manifest).read_text().splitlines():
            if PROTON in line and not line.lstrip().startswith("#"):
                found.update(re.findall(r'rev = "([0-9a-f]{40})"', line))
    if len(found) != 1:
        sys.exit(f"Proton's crates should be at one commit, and are at {len(found)}")
    return found.pop()


def vendored(name):
    manifest = (ROOT / "vendor" / name / "Cargo.toml").read_text()
    return re.search(r'^\[package\].*?^version = "([^"]+)"', manifest, re.S | re.M).group(1)


def order(version):
    """Versions in their order: a beta comes before what it is a beta of."""
    numbers, _, before = version.split("+")[0].partition("-")
    parts = [(0, int(part), "") if part.isdigit() else (1, 0, part) for part in before.split(".")] if before else []
    return [int(number) for number in numbers.split(".")], not before, parts


def proton_news(rev, compared, looked_at):
    if compared["status"] not in ("ahead", "identical"):
        return [f"{PROTON}: {rev[:10]} is no longer on the branch ({compared['status']})"]
    commits = [
        (commit["sha"], commit["commit"]["message"].splitlines()[0])
        for commit in compared["commits"]
        if ON_TOP not in commit["commit"]["message"].lower()
    ]
    shas = [sha for sha, _ in commits]
    if looked_at in shas:
        commits = commits[shas.index(looked_at) + 1 :]
    return [f"{PROTON}: {sha[:10]} {title}" for sha, title in commits]


def crate_news(name, used, versions, looked_at):
    base = max(used, looked_at or used, key=order)
    # A beta is news only to who uses one.
    out = [v["num"] for v in versions if not v["yanked"] and ("-" in used or "-" not in v["num"])]
    news = sorted((version for version in out if order(version) > order(base)), key=order)
    return [f"{name}: {version} is out, {used} is used" for version in news]


def look():
    rev = pinned()
    compared = fetch(f"https://api.github.com/repos/{PROTON}/compare/{rev}...HEAD")
    news = proton_news(rev, compared, LOOKED_AT.get(PROTON))
    for name in VENDORED:
        versions = fetch(f"https://crates.io/api/v1/crates/{name}")["versions"]
        news += crate_news(name, vendored(name), versions, LOOKED_AT.get(name))
    for line in news:
        print(line)
    if news:
        sys.exit("\nRead what changed, then take it or put it in LOOKED_AT in scripts/upstream.py with the reason.")
    print("nothing new at the sources")


def test():
    def versions(*numbers):
        return [{"num": number, "yanked": False} for number in numbers]

    def compared(*titles, status="ahead"):
        commits = [{"sha": str(i) * 40, "commit": {"message": title}} for i, title in enumerate(titles)]
        return {"status": status, "commits": commits}

    top = "chore: Configure proton registry"
    assert proton_news("a" * 40, compared(top), None) == []
    assert proton_news("a" * 40, compared(status="identical"), None) == []
    assert len(proton_news("a" * 40, compared("fix: x\n\nmore", "feat: y", top), None)) == 2
    assert len(proton_news("a" * 40, compared("fix: x", "feat: y", top), "0" * 40)) == 1
    assert "no longer" in proton_news("a" * 40, compared(status="diverged"), None)[0]
    assert order("0.10.0") > order("0.9.9") > order("0.9.9-beta.10") > order("0.9.9-beta.9") > order("0.9.8")
    assert crate_news("c", "1.0.0", versions("1.0.0", "0.9.0", "2.0.0-rc.1"), None) == []
    assert len(crate_news("c", "1.0.0-beta.1", versions("1.0.0-beta.1", "1.0.0-beta.2", "1.0.0"), None)) == 2
    assert len(crate_news("c", "1.0.0", versions("1.0.1", "1.1.0"), "1.0.1")) == 1
    assert crate_news("c", "1.0.0", [{"num": "1.0.1", "yanked": True}], None) == []
    assert re.fullmatch("[0-9a-f]{40}", pinned())
    assert VENDORED, "nothing found in vendor/"
    assert all(order(vendored(name)) for name in VENDORED)
    print("self-test passed")


if __name__ == "__main__":
    test() if "--test" in sys.argv[1:] else look()
