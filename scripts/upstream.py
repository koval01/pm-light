#!/usr/bin/env python3
"""Says what came out at the sources Dependabot and the advisory databases do not cover.

Proton's cryptography is taken from Proton's own registry, which Dependabot does not read, and some crates are kept
in vendor/ with changes, where a fix on crates.io is not taken by itself. Proton has fixed faults in how signatures are
read with no advisory. This compares what is used with what is out, and fails when there is something no one has
looked at yet.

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
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
PROTON = "sparse+https://rust-registry.proton.me/index/"
VENDORED = sorted(manifest.parent.name for manifest in ROOT.glob("vendor/*/Cargo.toml"))
# The newest version or commit someone read and left, and why.
LOOKED_AT = {}


def fetch(url, lines=False):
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
    if lines:
        return [json.loads(line) for line in answer.stdout.splitlines() if line.strip()]
    return json.loads(answer.stdout)


def pinned(lock):
    """Proton's crates and their versions, one each: two would be two copies of the cryptography."""
    found = {}
    for package in tomllib.loads(lock)["package"]:
        if package.get("source") == PROTON:
            if package["name"] in found:
                sys.exit(f"{package['name']} is in Cargo.lock twice")
            found[package["name"]] = package["version"]
    if not found:
        sys.exit("no crate of Proton's registry in Cargo.lock")
    return found


def index_path(name):
    """Where a registry's index keeps a crate, by Cargo's rule for names of four letters and more."""
    return f"{name[:2]}/{name[2:4]}/{name}"


def vendored(name):
    manifest = (ROOT / "vendor" / name / "Cargo.toml").read_text()
    return re.search(r'^\[package\].*?^version = "([^"]+)"', manifest, re.S | re.M).group(1)


def order(version):
    """Versions in their order: a beta comes before what it is a beta of."""
    numbers, _, before = version.split("+")[0].partition("-")
    parts = [(0, int(part), "") if part.isdigit() else (1, 0, part) for part in before.split(".")] if before else []
    return [int(number) for number in numbers.split(".")], not before, parts


def crate_news(name, used, versions, looked_at):
    base = max(used, looked_at or used, key=order)
    # A beta is news only to who uses one.
    out = [v["num"] for v in versions if not v["yanked"] and ("-" in used or "-" not in v["num"])]
    news = sorted((version for version in out if order(version) > order(base)), key=order)
    return [f"{name}: {version} is out, {used} is used" for version in news]


def look():
    news = []
    for name, used in pinned((ROOT / "Cargo.lock").read_text()).items():
        entries = fetch(PROTON.removeprefix("sparse+") + index_path(name), lines=True)
        versions = [{"num": entry["vers"], "yanked": entry["yanked"]} for entry in entries]
        news += crate_news(name, used, versions, LOOKED_AT.get(name))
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

    def lock(*packages):
        return "".join(f'[[package]]\nname = "{n}"\nversion = "{v}"\nsource = "{s}"\n\n' for n, v, s in packages)

    other = "registry+https://github.com/rust-lang/crates.io-index"
    assert pinned(lock(("p", "1.0.0", PROTON), ("q", "2.0.0", other))) == {"p": "1.0.0"}
    for refused in (lock(("p", "1.0.0", PROTON), ("p", "1.1.0", PROTON)), lock(("q", "2.0.0", other))):
        try:
            pinned(refused)
        except SystemExit:
            pass
        else:
            raise AssertionError("taken: " + refused)
    assert index_path("proton-srp") == "pr/ot/proton-srp"
    assert index_path("gopenpgp-sys") == "go/pe/gopenpgp-sys"
    assert order("0.10.0") > order("0.9.9") > order("0.9.9-beta.10") > order("0.9.9-beta.9") > order("0.9.8")
    assert crate_news("c", "1.0.0", versions("1.0.0", "0.9.0", "2.0.0-rc.1"), None) == []
    assert len(crate_news("c", "1.0.0-beta.1", versions("1.0.0-beta.1", "1.0.0-beta.2", "1.0.0"), None)) == 2
    assert len(crate_news("c", "1.0.0", versions("1.0.1", "1.1.0"), "1.0.1")) == 1
    assert crate_news("c", "1.0.0", [{"num": "1.0.1", "yanked": True}], None) == []
    assert "proton-crypto-account" in pinned((ROOT / "Cargo.lock").read_text())
    assert VENDORED, "nothing found in vendor/"
    assert all(order(vendored(name)) for name in VENDORED)
    print("self-test passed")


if __name__ == "__main__":
    test() if "--test" in sys.argv[1:] else look()
