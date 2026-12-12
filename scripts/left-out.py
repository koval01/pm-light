#!/usr/bin/env python3
"""Reads a built program and fails if anything of the `proofs` feature is in it (docs/PROOFS.md).

    scripts/left-out.py target/debug/pm-light            # a build as it is released: nothing may be found
    scripts/left-out.py --built-in target/debug/pm-light # a build with the feature: every kind of mark must be found

The second way proves the first: a mark that cannot be seen in a program that has the feature would say nothing when it
is missing from one that does not. The marks are read from the source, so new words are looked for by themselves.
"""

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
WORDS = "app/ui/proofs/words.slint"
TRANSLATIONS = "app/lang/*/LC_MESSAGES/proton-mail-light.po"
SHORTEST = 16


def texts(path):
    found = re.findall(r'@tr\("((?:[^"\\]|\\.)*)"', path.read_text(encoding="utf-8"))
    return {text for text in found if "{" not in text and "\\" not in text}


def marks():
    """What to look for, by kind. Only texts long enough to be no accident, and said nowhere else in the app."""
    own = texts(ROOT / WORDS)
    others = set()
    for path in (ROOT / "app/ui").rglob("*.slint"):
        if "proofs" not in path.parent.name:
            others |= texts(path)
    english = {text for text in own if len(text) >= SHORTEST and not any(text in other for other in others)}
    translated = set()
    for path in ROOT.glob(TRANSLATIONS):
        for block in path.read_text(encoding="utf-8").split("\n\n"):
            pair = re.search(r'^msgctxt "ProofWords"\nmsgid "(.*)"\nmsgstr "(.*)"$', block, re.MULTILINE)
            if pair and pair[1] in english and len(pair[2]) >= SHORTEST:
                translated.add(pair[2])
    return {
        "English words": english,
        "translations": translated,
        "marks of the codes": {"proton-mail-light print 1", ".seal-sheet"},
        "the settings tab": {"printCheck"},
    }


def program_at(name):
    """The program by its name without the `.exe` that Windows gives it."""
    path = pathlib.Path(name)
    return path if path.is_file() else path.with_name(f"{path.name}.exe")


def main(arguments):
    built_in = "--built-in" in arguments
    programs = [argument for argument in arguments if not argument.startswith("--")]
    if len(programs) != 1:
        sys.exit(__doc__)
    program = program_at(programs[0]).read_bytes()
    failed = False
    for kind, wanted in marks().items():
        if not wanted:
            sys.exit(f"no {kind} to look for: the source was not read")
        found = sorted(mark for mark in wanted if mark.encode() in program)
        print(f"{kind}: {len(found)} of {len(wanted)} found")
        if built_in and not found:
            failed = True
        if not built_in and found:
            failed = True
            print("\n".join(f"  {mark!a}" for mark in found[:10]))
    if failed:
        sys.exit("the proofs are not where they should be")


if __name__ == "__main__":
    main(sys.argv[1:])
