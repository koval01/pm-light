#!/usr/bin/env python3
"""Holds the crates from crates.io to the rule in docs/DEVELOPMENT.md, "Dependencies", with dependencies.toml.

1. A version is taken 14 days after it came out at the earliest, unless it brings fixes, CVE fixes among them, and a
   person has named it under [fixes] with what it fixes.
2. A crate is a year old and was downloaded 100,000 times in 90 days, or comes from the repository of one that is.
3. A crate of the security area is two years old and was downloaded 1,000,000 times in 90 days, or comes from the
   repository of one that is, and a person has read it and named it in dependencies.toml under [security].
A crate under the numbers is taken only once a person has named it under [accepted], with the reason.

    scripts/dependencies.py                       every crate in Cargo.lock, by its crate and its family
    scripts/dependencies.py --base <Cargo.lock>   only what is new or changed since that lock, ages of versions too
    scripts/dependencies.py --test                its own rules, without the network

What crates.io does not answer fails the check: no answer is no proof.
"""

import datetime
import json
import pathlib
import re
import subprocess
import sys
import time
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
DAY = datetime.timedelta(days=1)
VERSION_DAYS = 14
KNOWN = (365, 100_000)
STRONG = (730, 1_000_000)
SECURITY_CATEGORIES = {
    "authentication", "compression", "cryptography", "encoding", "network-programming", "parser-implementations",
}
SECURITY_WORDS = {"crypto", "cryptography", "dns", "parser", "random", "rng", "ssl", "tls", "x509"}


def fetch(name):
    """The crate as crates.io knows it, one question a second, as crates.io asks of tools."""
    time.sleep(1.1)
    ask = ["curl", "--proto", "=https", "--fail", "--silent", "--show-error", "--max-time", "30"]
    ask += ["--user-agent", "pm-light-dependency-check", f"https://crates.io/api/v1/crates/{name}"]
    answer = subprocess.run(ask, capture_output=True, text=True, check=False)
    if answer.returncode:
        sys.exit(f"crates.io gave no answer about {name}: {answer.stderr.strip()}")
    return json.loads(answer.stdout)


def repository(url):
    """A repository as host/owner/name, so that its crates are seen as one family."""
    found = re.match(r"https?://(?:www\.)?([^/]+)/([^/]+)/([^/#?]+)", (url or "").strip())
    if not found:
        return None
    host, owner, name = found.groups()
    return f"{host.lower()}/{owner.lower()}/{name.lower().removesuffix('.git')}"


def in_security_area(crate):
    categories = {category["slug"] for category in crate.get("categories", [])}
    words = {keyword["keyword"].lower() for keyword in crate.get("keywords", [])}
    return bool(categories & SECURITY_CATEGORIES or words & SECURITY_WORDS)


def meets(crate, now, bar):
    days, downloads = bar
    created = datetime.datetime.fromisoformat(crate["crate"]["created_at"])
    return now - created >= days * DAY and (crate["crate"].get("recent_downloads") or 0) >= downloads


def version_days(crate, version, now):
    for entry in crate.get("versions", []):
        if entry["num"] == version:
            return (now - datetime.datetime.fromisoformat(entry["created_at"])) / DAY
    return None


def family_meets(name, crate, family, ask, now, bar):
    """The crate by its numbers, or failing that the first of its repository's crates that meets them."""
    if meets(crate, now, bar):
        return True
    return any(meets(ask(other), now, bar) for other in family if other != name)


def judge(name, version, family, ask, rules, now, check_version):
    """What keeps one crate out, in words; nothing when it may stay."""
    crate = ask(name)
    out = []
    if check_version:
        days = version_days(crate, version, now)
        fixed = days is not None and f"{name}@{version}" in rules.get("fixes", {})
        if (days is None or days < VERSION_DAYS) and not fixed:
            out.append(f"{name} {version}: out {VERSION_DAYS} days at the earliest, it is {days or 0:.0f} days old")
    accepted = name in rules.get("accepted", {})
    if in_security_area(crate):
        if name not in rules.get("security", {}):
            out.append(f"{name}: in the security area, and no person has named it under [security]")
        if not accepted and not family_meets(name, crate, family, ask, now, STRONG):
            out.append(f"{name}: in the security area, under two years or 1,000,000 downloads in 90 days")
    elif not accepted and not family_meets(name, crate, family, ask, now, KNOWN):
        out.append(f"{name}: under a year or 100,000 downloads in 90 days, and its repository has none that is not")
    return out


def packages(metadata, lock):
    """name -> (version, repository) of every crate from crates.io in the lock, and the families by repository."""
    versions = {(p["name"], p["version"]) for p in lock["package"] if p.get("source") == CRATES_IO}
    found, families = {}, {}
    for package in metadata["packages"]:
        if (package["name"], package["version"]) in versions:
            key = repository(package.get("repository"))
            found[package["name"]] = (package["version"], key)
            families.setdefault(key, set()).add(package["name"])
    return found, families


def excepted(key, rules):
    return key is not None and key in rules.get("exceptions", {}).get("repositories", [])


def changed(found, base):
    if base is None:
        return set(found)
    before = {(p["name"], p["version"]) for p in base["package"] if p.get("source") == CRATES_IO}
    return {name for name, (version, _) in found.items() if (name, version) not in before}


def check(found, families, rules, ask, now, base):
    out = []
    for name in sorted(changed(found, base)):
        version, key = found[name]
        if excepted(key, rules):
            continue
        family = families.get(key, set()) if key else set()
        out += judge(name, version, family, ask, rules, now, check_version=base is not None)
    return out


def main(arguments):
    rules = tomllib.loads((ROOT / "dependencies.toml").read_text())
    lock = tomllib.loads((ROOT / "Cargo.lock").read_text())
    base = None
    if "--base" in arguments:
        base = tomllib.loads(pathlib.Path(arguments[arguments.index("--base") + 1]).read_text())
    ask_cargo = ["cargo", "metadata", "--format-version", "1", "--locked", "--all-features"]
    metadata = json.loads(subprocess.run(ask_cargo, cwd=ROOT, capture_output=True, text=True, check=True).stdout)
    found, families = packages(metadata, lock)
    cache = {}

    def ask(name):
        if name not in cache:
            cache[name] = fetch(name)
        return cache[name]

    out = check(found, families, rules, ask, datetime.datetime.now(datetime.UTC), base)
    for line in out:
        print(line)
    if out:
        sys.exit(f"\n{len(out)} against the rule: docs/DEVELOPMENT.md, \"Dependencies\"")
    print(f"{len(changed(found, base))} crates looked at, all within the rule")


def test():
    now = datetime.datetime(2026, 12, 21, tzinfo=datetime.UTC)

    def crate(days, downloads, versions=(), categories=(), keywords=()):
        made = (now - days * DAY).isoformat()
        return {
            "crate": {"created_at": made, "recent_downloads": downloads},
            "versions": [{"num": num, "created_at": (now - age * DAY).isoformat()} for num, age in versions],
            "categories": [{"slug": slug} for slug in categories],
            "keywords": [{"keyword": word} for word in keywords],
        }

    world = {
        "old": crate(2000, 50_000_000, [("1.0.0", 400), ("1.1.0", 3)]),
        "young": crate(100, 5_000),
        "sibling": crate(40, 10, [("0.1.0", 30)]),
        "lonely": crate(40, 10),
        "lock": crate(1000, 9_000_000, [("2.0.0", 30)], categories=["cryptography"]),
        "weak": crate(800, 200_000, [("1.0.0", 30)], keywords=["TLS"]),
        "grown": crate(365, 100_000),
    }
    ask = world.__getitem__
    rules = {"security": {"lock": "read", "weak": "read"}, "accepted": {"young": "a person said why"}}
    assert repository("https://github.com/RustCrypto/SSH/tree/master/ssh-key") == "github.com/rustcrypto/ssh"
    assert repository("https://gitlab.torproject.org/tpo/core/arti.git/") == "gitlab.torproject.org/tpo/core"
    assert repository("not a link") is None and repository(None) is None
    assert in_security_area(world["lock"]) and in_security_area(world["weak"]) and not in_security_area(world["old"])
    assert meets(world["grown"], now, KNOWN), "a year and 100,000 exactly are enough"
    assert not meets(crate(364, 10**9), now, KNOWN) and not meets(crate(10**4, 99_999), now, KNOWN)
    assert judge("old", "1.0.0", set(), ask, rules, now, True) == []
    assert "14 days" in judge("old", "1.1.0", set(), ask, rules, now, True)[0], "a version three days old"
    assert judge("old", "1.1.0", set(), ask, rules, now, False) == [], "the age of a version is asked at intake"
    assert "14 days" in judge("old", "9.9.9", set(), ask, rules, now, True)[0], "a version crates.io does not list"
    assert judge("young", "0.1.0", set(), ask, rules, now, False) == [], "accepted by a person"
    assert judge("sibling", "0.1.0", {"sibling", "old"}, ask, rules, now, False) == [], "carried by its family"
    assert "under a year" in judge("lonely", "0.1.0", {"lonely"}, ask, rules, now, False)[0]
    assert "under a year" in judge("lonely", "0.1.0", {"lonely", "sibling"}, ask, rules, now, False)[0]
    assert judge("lock", "2.0.0", set(), ask, rules, now, True) == []
    assert "two years" in judge("weak", "1.0.0", set(), ask, rules, now, False)[0], "200,000 is not enough there"
    unread = judge("lock", "2.0.0", set(), ask, {"security": {}}, now, False)
    assert len(unread) == 1 and "[security]" in unread[0], "a crate of the area no person named"
    fixes = {"fixes": {"old@1.1.0": "fixes a panic"}}
    assert judge("old", "1.1.0", set(), ask, fixes, now, True) == [], "a young version a person named for its fixes"
    assert "14 days" in judge("old", "1.1.0", set(), ask, {"fixes": {"old@1.0.9": "x"}}, now, True)[0], "another version"
    assert "14 days" in judge("old", "9.9.9", set(), ask, {"fixes": {"old@9.9.9": "x"}}, now, True)[0], "not on crates.io"
    accepted_weak = judge("weak", "1.0.0", set(), ask, {"security": {"weak": "read"}, "accepted": {"weak": "why"}}, now, False)
    assert accepted_weak == [], "accepted under the numbers, and read"
    metadata = {"packages": [
        {"name": "old", "version": "1.0.0", "repository": "https://github.com/a/b"},
        {"name": "sibling", "version": "0.1.0", "repository": "https://github.com/A/b.git"},
        {"name": "ours", "version": "0.5.0", "repository": None},
    ]}
    lock = {"package": [
        {"name": "old", "version": "1.0.0", "source": CRATES_IO},
        {"name": "sibling", "version": "0.1.0", "source": CRATES_IO},
        {"name": "ours", "version": "0.5.0"},
    ]}
    found, families = packages(metadata, lock)
    assert set(found) == {"old", "sibling"} and families["github.com/a/b"] == {"old", "sibling"}
    base = {"package": [{"name": "old", "version": "1.0.0", "source": CRATES_IO}]}
    assert changed(found, base) == {"sibling"} and changed(found, None) == {"old", "sibling"}
    assert check(found, families, {"exceptions": {"repositories": ["github.com/a/b"]}}, ask, now, None) == []
    assert check(found, families, {}, ask, now, base) == [], "the sibling is carried by old"
    print("self-test passed")


if __name__ == "__main__":
    test() if "--test" in sys.argv[1:] else main(sys.argv[1:])
