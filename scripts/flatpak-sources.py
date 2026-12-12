#!/usr/bin/env python3
"""Writes the sources Cargo needs as flatpak-builder takes them, since it builds with no network: each crate of Cargo.lock
from crates.io with the SHA-256 the lock file gives it, and each git repository at its commit.

    python3 -I scripts/flatpak-sources.py <Cargo.lock> <file to write>
    python3 -I scripts/flatpak-sources.py --self-test

A package from anywhere else stops it: what cannot be checked is not built.
"""

import json
import re
import sys
import tomllib

CRATES = "registry+https://github.com/rust-lang/crates.io-index"
GIT = re.compile(r"git\+(https://[A-Za-z0-9./_-]+)(?:\?[^#]*)?#([0-9a-f]{40})")
NAME = re.compile(r"[A-Za-z0-9_-]+")
VERSION = re.compile(r"[A-Za-z0-9.+-]+")
SUM = re.compile(r"[0-9a-f]{64}")
CONFIG = """[source.crates-io]
replace-with = "vendored"

[source.vendored]
directory = "/run/build/pm-light/cargo/vendor"

[net]
git-fetch-with-cli = true
"""


class Refused(Exception):
    """A package whose source cannot be fetched and checked."""


def sources(lock):
    found, repositories = [], {}
    for package in lock.get("package", []):
        name, version, source = package["name"], package["version"], package.get("source")
        if source is None:
            continue
        if not NAME.fullmatch(name) or not VERSION.fullmatch(version):
            raise Refused(f"{name} {version}: not a name and a version")
        if source == CRATES:
            checksum = package.get("checksum", "")
            if not SUM.fullmatch(checksum):
                raise Refused(f"{name} {version}: no SHA-256 in the lock file")
            folder = f"cargo/vendor/{name}-{version}"
            found.append({
                "type": "archive",
                "archive-type": "tar-gzip",
                "url": f"https://static.crates.io/crates/{name}/{name}-{version}.crate",
                "sha256": checksum,
                "dest": folder,
            })
            found.append({
                "type": "inline",
                "contents": json.dumps({"package": checksum, "files": {}}),
                "dest": folder,
                "dest-filename": ".cargo-checksum.json",
            })
            continue
        git = GIT.fullmatch(source)
        if not git:
            raise Refused(f"{name} {version}: from {source}")
        url, commit = git.groups()
        if repositories.setdefault(url, commit) != commit:
            raise Refused(f"{url}: at two commits")
    for url, commit in repositories.items():
        found.append({
            "type": "git",
            "url": url,
            "commit": commit,
            "disable-shallow-clone": True,
            "dest": "cargo/" + url.rstrip("/").removesuffix(".git").rsplit("/", 1)[1],
        })
    found.append({"type": "inline", "contents": CONFIG, "dest": "cargo", "dest-filename": "config.toml"})
    return found


def self_test():
    checksum, commit = "a" * 64, "b" * 40
    crate = {"name": "one", "version": "1.0.0+x", "source": CRATES, "checksum": checksum}
    git = {"name": "two", "version": "1.0.0", "source": f"git+https://github.com/a/b?rev={commit}#{commit}"}
    own = {"name": "own", "version": "0.1.0"}
    made = sources({"package": [own, crate, git, dict(git, name="three")]})
    assert [entry["type"] for entry in made] == ["archive", "inline", "git", "inline"], made
    assert made[0]["sha256"] == checksum and made[0]["url"].endswith("/one/one-1.0.0+x.crate")
    assert json.loads(made[1]["contents"]) == {"package": checksum, "files": {}}
    assert made[2]["commit"] == commit and made[2]["dest"] == "cargo/b"
    refused = [
        dict(crate, checksum=""),
        dict(crate, checksum="a" * 63),
        dict(crate, name="../one"),
        dict(crate, version="1/../../x"),
        dict(crate, source="registry+https://example.com/index"),
        dict(git, source="git+https://github.com/a/b?branch=main"),
        dict(git, source=f"git+http://github.com/a/b#{commit}"),
    ]
    for package in refused:
        try:
            sources({"package": [package]})
        except Refused:
            continue
        raise AssertionError(f"taken: {package}")
    try:
        sources({"package": [git, dict(git, source=f"git+https://github.com/a/b#{'c' * 40}")]})
    except Refused:
        return
    raise AssertionError("one repository at two commits was taken")


def main():
    if sys.argv[1:] == ["--self-test"]:
        self_test()
        return
    lock_file, out = sys.argv[1:]
    with open(lock_file, "rb") as lock:
        made = sources(tomllib.load(lock))
    with open(out, "w", encoding="utf-8") as written:
        json.dump(made, written, indent=1)
        written.write("\n")
    print(f"{sum(entry['type'] == 'archive' for entry in made)} crates, "
          f"{sum(entry['type'] == 'git' for entry in made)} git repositories")


if __name__ == "__main__":
    main()
