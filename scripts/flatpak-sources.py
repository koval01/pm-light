#!/usr/bin/env python3
"""Writes the sources Cargo needs as flatpak-builder takes them, since it builds with no network: each crate of Cargo.lock
from crates.io with the SHA-256 the lock file gives it, and each git repository as GitHub's archive of its commit.

    python3 -I scripts/flatpak-sources.py <Cargo.lock> <file to write>
    python3 -I scripts/flatpak-sources.py --self-test

A package from anywhere else stops it: what cannot be checked is not built.
"""

import json
import re
import sys
import tomllib

CRATES = "registry+https://github.com/rust-lang/crates.io-index"
GIT = re.compile(r"git\+(https://github\.com/[A-Za-z0-9._-]+/([A-Za-z0-9_-]+))\?rev=([0-9a-f]{40})#([0-9a-f]{40})")
# The lock file names a commit and no sum, so each archive has one here. A clone would need none, but flatpak-builder
# finds only commits that are on a branch, and Proton moves its branch off the one it had. Before a new one is written
# here, the archive's files are compared with the commit's: unpack it, `git add -Af .`, and `git write-tree` has to
# give the commit's tree.
ARCHIVES = {
    "c468e282625206eda9b48d539949e6183b1da32a": "8bf2882be90ca4d38d54d784d291f45e97ce9ff27527a1b57a7a087a43ffd2f4",
}
NAME = re.compile(r"[A-Za-z0-9_-]+")
VERSION = re.compile(r"[A-Za-z0-9.+-]+")
SUM = re.compile(r"[0-9a-f]{64}")
CONFIG = """[source.crates-io]
replace-with = "vendored"

[source.vendored]
directory = "/run/build/pm-light/cargo/vendor"
"""
# What Cargo would take from the repository, it takes from its unpacked archive.
REPOSITORY = """
[source."{url}?rev={commit}"]
git = "{url}"
rev = "{commit}"
replace-with = "{name}"

[source.{name}]
directory = "/run/build/pm-light/cargo/git/{name}"
"""


class Refused(Exception):
    """A package whose source cannot be fetched and checked."""


def sources(lock, archives):
    found, marks, repositories, config = [], [], {}, CONFIG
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
        url, short, asked, commit = git.groups()
        if asked != commit or commit not in archives:
            raise Refused(f"{url}: no archive of {commit} is written in ARCHIVES")
        if repositories.setdefault(url, (short, commit)) != (short, commit):
            raise Refused(f"{url}: at two commits")
        # Each crate lies in the folder of its name. Those without this file are not asked for, and the manifest takes
        # them away before the build.
        marks.append({
            "type": "inline",
            "contents": json.dumps({"files": {}}),
            "dest": f"cargo/git/{short}/{name}",
            "dest-filename": ".cargo-checksum.json",
        })
    for url, (short, commit) in repositories.items():
        found.append({
            "type": "archive",
            "archive-type": "tar-gzip",
            "url": f"{url}/archive/{commit}.tar.gz",
            "sha256": archives[commit],
            "dest": f"cargo/git/{short}",
        })
        config += REPOSITORY.format(url=url, commit=commit, name=short)
    found += marks
    found.append({"type": "inline", "contents": config, "dest": "cargo", "dest-filename": "config.toml"})
    return found


def self_test():
    checksum, commit, other = "a" * 64, "b" * 40, "c" * 40
    archives = {commit: "d" * 64, other: "e" * 64}
    crate = {"name": "one", "version": "1.0.0+x", "source": CRATES, "checksum": checksum}
    git = {"name": "two", "version": "1.0.0", "source": f"git+https://github.com/a/b?rev={commit}#{commit}"}
    own = {"name": "own", "version": "0.1.0"}
    made = sources({"package": [own, crate, git, dict(git, name="three")]}, archives)
    assert [entry["type"] for entry in made] == ["archive", "inline", "archive"] + ["inline"] * 3, made
    assert made[0]["sha256"] == checksum and made[0]["url"].endswith("/one/one-1.0.0+x.crate")
    assert json.loads(made[1]["contents"]) == {"package": checksum, "files": {}}
    assert made[2]["sha256"] == archives[commit] and made[2]["url"] == f"https://github.com/a/b/archive/{commit}.tar.gz"
    assert [entry["dest"] for entry in made[3:5]] == ["cargo/git/b/two", "cargo/git/b/three"]
    config = tomllib.loads(made[5]["contents"])["source"]
    assert config["crates-io"]["replace-with"] == "vendored"
    assert config[f"https://github.com/a/b?rev={commit}"]["replace-with"] == "b"
    assert config["b"]["directory"].endswith("/cargo/git/b")
    refused = [
        [dict(crate, checksum="")],
        [dict(crate, checksum="a" * 63)],
        [dict(crate, name="../one")],
        [dict(crate, version="1/../../x")],
        [dict(crate, source="registry+https://example.com/index")],
        [dict(git, source="git+https://github.com/a/b?branch=main")],
        [dict(git, source=f"git+https://github.com/a/b?branch=main#{commit}")],
        [dict(git, source=f"git+http://github.com/a/b?rev={commit}#{commit}")],
        [dict(git, source=f"git+https://example.com/a/b?rev={commit}#{commit}")],
        [dict(git, source=f"git+https://github.com/a/b?rev={other}#{commit}")],
        [dict(git, source=f"git+https://github.com/a/b?rev={'f' * 40}#{'f' * 40}")],
        [git, dict(git, source=f"git+https://github.com/a/b?rev={other}#{other}")],
    ]
    for packages in refused:
        try:
            sources({"package": packages}, archives)
        except Refused:
            continue
        raise AssertionError(f"taken: {packages}")


def main():
    if sys.argv[1:] == ["--self-test"]:
        self_test()
        return
    lock_file, out = sys.argv[1:]
    with open(lock_file, "rb") as lock:
        made = sources(tomllib.load(lock), ARCHIVES)
    with open(out, "w", encoding="utf-8") as written:
        json.dump(made, written, indent=1)
        written.write("\n")
    print(f"{sum(entry['type'] == 'archive' for entry in made)} archives")


if __name__ == "__main__":
    main()
