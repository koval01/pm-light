#!/usr/bin/env python3
"""Lets go of old builds of this project's own crates in `target`.

Cargo keeps every build it ever made of a crate: each change of dependencies or features gives the app a new hash, and
the old one stays, a gigabyte and a half of incremental state and object files each. `target/debug` once held 22
builds of the app and grew to 47 GB. This keeps the newest few of each of our crates and tests, which covers what
`check.sh` builds (the program, its tests, and clippy's check of both), and leaves the dependencies alone. Anything
it removes is only built again when it is needed.

Cargo lays builds out in one of two ways: all crates' files in `deps`, or a folder for each crate in `build` with one
for each build in it. Both are read. `CARGO_TARGET_DIR` is followed: several checkouts that build into one folder each
add their builds to it, and once filled a disk with 245 GB that this script never looked at.

    python3 -I scripts/prune-target.py
    python3 -I scripts/prune-target.py --self-test
"""

import os
import re
import shutil
import sys
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = Path(os.environ.get("CARGO_TARGET_DIR") or ROOT / "target")
# What check.sh builds of a crate: clippy's check of the program and of its tests, the tests, the program.
KEPT = 4
# Incremental state only makes the next build of a configuration faster, at a gigabyte and more each for the app:
# the two newest are kept.
KEPT_INCREMENTAL = 2
HASHED = re.compile(r"^(?P<name>[a-z0-9_]+)-(?P<hash>[0-9a-z]{13,16})(?:[.-]|$)")


def own_names() -> set[str]:
    names = {"pm_light", "proton_mail_light", "proton_core", "build_script_build"}
    for folder in ("app/tests", "core/tests", "app/examples", "core/examples", "app/benches", "core/benches"):
        place = ROOT / folder
        if place.is_dir():
            names.update(entry.stem.replace("-", "_") for entry in place.iterdir() if entry.suffix == ".rs")
    return names


def own_packages() -> set[str]:
    """The packages built from this repository, the patched ones in `vendor` too: each checkout builds its own."""
    names = set()
    for manifest in [*ROOT.glob("*/Cargo.toml"), *ROOT.glob("vendor/*/Cargo.toml")]:
        package = tomllib.loads(manifest.read_text(encoding="utf-8")).get("package")
        if package:
            names.add(package["name"])
    return names


def newest(paths: list[Path]) -> float:
    times = []
    for path in paths:
        try:
            times.append(path.lstat().st_mtime)
        except OSError:
            pass
    return max(times, default=0.0)


# Cargo hard-links a binary into several places: a file is counted once, by its inode.
SEEN: set[tuple[int, int]] = set()


def once(path: Path) -> int:
    try:
        status = path.lstat()
    except OSError:
        return 0
    key = (status.st_dev, status.st_ino)
    if key in SEEN or status.st_nlink > 1:
        # Another name of this file stays, or was counted already: nothing is freed by this one.
        SEEN.add(key)
        return 0
    SEEN.add(key)
    return status.st_size


def size(path: Path) -> int:
    if path.is_symlink() or path.is_file():
        return once(path)
    return sum(once(Path(folder) / file) for folder, _, files in os.walk(path) for file in files)


def remove(path: Path) -> int:
    freed = size(path)
    if path.is_dir() and not path.is_symlink():
        shutil.rmtree(path, ignore_errors=True)
    else:
        try:
            path.unlink()
        except OSError:
            return 0
    return freed


def prune(folder: Path, names: set[str], kept: int = KEPT) -> int:
    """In `deps` or `incremental`: groups entries by crate and build, and removes all but the newest builds."""
    if not folder.is_dir():
        return 0
    builds: dict[str, dict[str, list[Path]]] = {}
    for entry in folder.iterdir():
        found = HASHED.match(entry.name)
        if found and found["name"] in names:
            builds.setdefault(found["name"], {}).setdefault(found["hash"], []).append(entry)
    freed = 0
    for by_hash in builds.values():
        ordered = sorted(by_hash.values(), key=newest, reverse=True)
        for old in ordered[kept:]:
            freed += sum(remove(entry) for entry in old)
    return freed


def prune_packages(folder: Path, packages: set[str], kept: int = KEPT) -> int:
    """In `build`: of each thing built of a package, a library, a program, a test, all but the newest builds."""
    freed = 0
    for package in packages:
        if not (folder / package).is_dir():
            continue
        builds: dict[str, list[Path]] = {}
        for build in (folder / package).iterdir():
            # The fingerprint is named after what was built: `bin-pm-light.json`.
            made = sorted(entry.stem for entry in (build / "fingerprint").glob("*.json"))
            if made:
                builds.setdefault(" ".join(made), []).append(build)
        for same in builds.values():
            same.sort(key=lambda build: newest([*(build / "fingerprint").iterdir()]), reverse=True)
            freed += sum(remove(old) for old in same[kept:])
    return freed


def self_test() -> int:
    with tempfile.TemporaryDirectory() as made:
        folder = Path(made)
        for number in range(6):
            for package, unit in (("ours", "bin-app"), ("ours", "test-one"), ("theirs", "lib-x")):
                mark = folder / package / f"{unit}{number}" / "fingerprint" / f"{unit}.json"
                mark.parent.mkdir(parents=True)
                mark.write_text("x" * 10)
                os.utime(mark, (number, number))
        freed = prune_packages(folder, {"ours", "absent"}, kept=2)
        left = sorted(entry.name for entry in (folder / "ours").iterdir())
        assert left == ["bin-app4", "bin-app5", "test-one4", "test-one5"], left
        assert len(list((folder / "theirs").iterdir())) == 6, "another's crate was touched"
        assert freed == 80, freed
    packages = own_packages()
    assert {"proton-core", "proton-mail-light", "softbuffer"} <= packages, packages
    print("the cleaning of target works")
    return 0


def main() -> int:
    if sys.argv[1:] == ["--self-test"]:
        return self_test()
    if not TARGET.is_dir():
        return 0
    names, packages = own_names(), own_packages()
    freed = 0
    for profile in TARGET.iterdir():
        if profile.is_dir():
            freed += prune(profile / "deps", names) + prune(profile / "incremental", names, KEPT_INCREMENTAL)
            freed += prune_packages(profile / "build", packages)
            for triple in profile.iterdir():
                # Builds for another system keep their own profiles one level down.
                if triple.is_dir() and (triple / "deps").is_dir() and triple.name not in ("deps", "incremental"):
                    freed += prune(triple / "deps", names) + prune(triple / "incremental", names, KEPT_INCREMENTAL)
                if triple.is_dir() and (triple / "build").is_dir():
                    freed += prune_packages(triple / "build", packages)
    print(f"== old builds let go: {freed / 1024**3:.1f} GB")
    return 0


if __name__ == "__main__":
    sys.exit(main())
