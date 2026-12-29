#!/usr/bin/env bash
# Everything a build must pass first, in the order that fails fastest. scripts/bundle-macos.sh and CI
# run it before they build: a build that skips it is not one to hand anyone.
#
#   dependencies  cargo-deny: known vulnerabilities, yanked crates, licenses, where crates come from
#   format        rustfmt, by rustfmt.toml: a file written another way fails
#   lints         clippy over every crate and test, warnings as errors; the rules are in Cargo.toml
#                 and forbid unwrap, expect, panic and indexing that can fail
#   tests         every test, including the dictionaries and the English-only check, the rules the long run
#                 judges connections by (scripts/connections.py --self-test), and the site's languages
#                 (scripts/site.py --check), and the rules by which new versions at the sources are news
#                 (scripts/upstream.py --test), and the rule for crates (scripts/dependencies.py --test)
#   tests         every test, including the dictionaries and the English-only check, nothing of the proofs in the
#                 program (scripts/left-out.py), the rules the long run judges connections by
#                 (scripts/connections.py --self-test), the Flatpak's list of sources
#                 (scripts/flatpak-sources.py --self-test), and the site's languages (scripts/site.py --check)
#
#   scripts/check.sh            # all of it
#   scripts/check.sh lints      # dependencies, format and lints alone
#   scripts/check.sh tests      # the tests alone: CI runs the two halves at the same time on macOS and Windows
set -euo pipefail
cd "$(dirname "$0")/.."
part=${1:-all}
case "$part" in
all | lints | tests) ;;
*)
    echo "$0: lints, tests, or nothing for both, not $part" >&2
    exit 2
    ;;
esac
# Old builds go however this ends: a failed check builds as much as a passing one.
trap 'python3 -I scripts/prune-target.py' EXIT

if [ "$part" != tests ]; then
    echo "== dependencies"
    cargo deny check

    echo "== format"
    cargo fmt --check

    echo "== lints"
    cargo clippy --workspace --all-targets --locked -- -D warnings
    # The part a build has only when it asks for it (docs/PROOFS.md): checked every time, so that it never goes stale.
    cargo clippy --workspace --all-targets --features pm-light/proofs --locked -- -D warnings
    # The ways in that only the fuzz targets build.
    cargo clippy -p pm-light-core --features fuzzing --lib --locked -- -D warnings
fi

if [ "$part" != lints ]; then
    echo "== tests"
    cargo test --workspace --locked
    # The program those tests built, read for anything of the part that is left out.
    program="${CARGO_TARGET_DIR:-target}/debug/pm-light"
    [ -f "$program" ] || program="$program.exe"
    python3 -I scripts/left-out.py "$program"
    cargo test -p pm-light-core -p pm-light --lib --bins --test screens --features pm-light/proofs --locked
    python3 -I scripts/connections.py --self-test
    python3 -I scripts/flatpak-sources.py --self-test
    python3 -I scripts/prune-target.py --self-test
    python3 -I scripts/soak-report.py --self-test > /dev/null
    python3 -I scripts/site.py --check
    python3 -I scripts/upstream.py --test
    python3 -I scripts/dependencies.py --test
    python3 -I scripts/proton-keys.py --test
    python3 -I scripts/ct-logs.py --test
    python3 -I scripts/store-recipes.py --self-test
    python3 -I scripts/pack-msix.py --self-test
fi

echo "== all checks passed: $part"
