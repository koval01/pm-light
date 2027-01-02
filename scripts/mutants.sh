#!/bin/bash
# Breaks the code that guards something, one place at a time, and fails if no test notices (cargo-mutants).
# A survivor is a gap in the tests: write the test that catches it, or say in the code why the change does nothing.
#
#   scripts/mutants.sh                      every file below
#   scripts/mutants.sh core/src/safety.rs   only these
#   MUTANTS_KEEP=1 scripts/mutants.sh ...   keep the build between runs, for writing tests
#   MUTANTS_DIFF=changes.diff               only the lines a change touched, in those files
#   MUTANTS_SHARD=2/8                       the second eighth, for runs side by side in CI
#
# It runs in Docker: the tool and the crates are fetched first, and the code is broken and tested with no network,
# no capabilities and the source read-only. What it finds is in target/mutants.
set -euo pipefail

# Code that refuses something a stranger sent, or keeps a secret, and what says which mail is printed or saved. A new
# file that guards something is added here.
FILES=(
    core/src/safety.rs
    core/src/file_kind.rs
    core/src/html.rs
    core/src/html/attributes.rs
    core/src/html/colours.rs
    core/src/html/css.rs
    core/src/mailto.rs
    core/src/print/paper.rs
    core/src/proofs/scan.rs
    core/src/proofs/scan/sizes.rs
    core/src/send.rs
    core/src/service/sending.rs
    core/src/service/sending/beginning.rs
    core/src/compose/pictures.rs
    core/src/mail_store.rs
    core/src/mime.rs
    core/src/tls.rs
    core/src/vault.rs
    core/src/accounts.rs
    core/src/accounts/order.rs
    core/src/accounts/slots.rs
    core/src/service/resting.rs
    core/src/service/saved.rs
    core/src/service/print.rs
    core/src/eml.rs
    core/src/dns.rs
    core/src/dns/server.rs
    core/src/dns/plain.rs
    core/src/tor/socks.rs
    core/src/tor/connections.rs
    core/src/tor/circuits.rs
    core/src/tor/page_door.rs
    core/src/tor/connect.rs
    core/src/client/answers.rs
    core/src/client/connection.rs
    core/src/client/kept.rs
    core/src/client/renewal.rs
    core/src/service/lock.rs
    core/src/service/sensitive.rs
    core/src/service/protection.rs
    core/src/crypto/certified.rs
    core/src/crypto/session_key.rs
    core/src/service/files.rs
    core/src/crypto/theirs.rs
    core/src/crypto/vrf.rs
    core/src/service/mailbox/keys.rs
    core/src/transparency.rs
    core/src/transparency/certificate.rs
    core/src/transparency/logs.rs
    core/src/transparency/timestamps.rs
    core/src/transparency/tree.rs
    core/src/proofs/signed.rs
    core/src/proofs/signed/ber.rs
    core/src/proofs/signed/algorithm.rs
    core/src/proofs/signed/holder.rs
    core/src/proofs/signed/smime.rs
    core/src/proofs/signed/pdf.rs
)
MUTANTS_VERSION=27.1.0

SOURCE="$(cd "$(dirname "$0")/.." && pwd)"
TOOLCHAIN="$(sed -n 's/^channel = "\(.*\)"/\1/p' "$SOURCE/rust-toolchain.toml")"
# Not the slim image: Stylo, the CSS engine in the core, runs Python while it is built.
IMAGE="rust:$TOOLCHAIN-bookworm"
OUT="$SOURCE/target/mutants"
[ "$#" -gt 0 ] && FILES=("$@")
for file in "${FILES[@]}"; do
    [ -f "$SOURCE/$file" ] || { echo "no such file: $file" >&2; exit 1; }
done

had_image="$(docker image inspect "$IMAGE" >/dev/null 2>&1 && echo yes || true)"
cleanup() {
    [ -n "${MUTANTS_KEEP:-}" ] && return
    docker volume rm -f pml-mutants-cargo pml-mutants-work >/dev/null 2>&1 || true
    [ -n "$had_image" ] || docker image rm "$IMAGE" >/dev/null 2>&1 || true
}
trap cleanup EXIT
docker volume create pml-mutants-cargo >/dev/null
docker volume create pml-mutants-work >/dev/null
rm -rf "$OUT"
mkdir -p "$OUT"
limits=()
if [ -n "${MUTANTS_DIFF:-}" ]; then
    cp "$MUTANTS_DIFF" "$OUT/changes.diff"
    limits+=(--in-diff /out/changes.diff)
fi
[ -n "${MUTANTS_SHARD:-}" ] && limits+=(--shard "$MUTANTS_SHARD")

run() {
    docker run --rm "${@:2}" -v "$SOURCE":/source:ro -v "$OUT":/out -v pml-mutants-cargo:/cargo \
        -v pml-mutants-work:/work -e CARGO_HOME=/cargo -e HOME=/work \
        -e PATH=/cargo/bin:/usr/local/cargo/bin:/usr/bin:/bin -e CARGO_TARGET_DIR=/work/target \
        -e CARGO_PROFILE_DEV_DEBUG=0 -e CARGO_PROFILE_TEST_DEBUG=0 \
        "$IMAGE" bash -euc "$1"
}

# A fresh copy of the source, so the tool may break it in place, and the build of the last run is reused. The image
# holds the pinned toolchain: without the file that pins it, rustup asks for nothing it would fetch with no network.
# The volumes then pass to this computer's user, who breaks the code: root with no capabilities may not write the
# output folder, which belongs to that user.
run "test -x /cargo/bin/cargo-mutants || cargo install --locked --quiet cargo-mutants --version $MUTANTS_VERSION
    rm -rf /work/src && mkdir -p /work/src && cd /source
    cp -r Cargo.toml Cargo.lock LICENSE NOTICE .cargo core app vendor /work/src
    cd /work/src && cargo fetch --locked --quiet
    chown -R $(id -u):$(id -g) /cargo /work"

files="${FILES[*]/#/--file }"
# Five minutes for a change: one that waits after every answer fails 87 tests, which takes them two and a half. One that
# runs out of time still fails the run.
run "cd /work/src && CARGO_NET_OFFLINE=true cargo mutants -p pm-light-core --features proofs $files ${limits[*]:-} --in-place \
    --no-shuffle --timeout 300 --output /out -- --lib" --network none --cap-drop ALL --security-opt no-new-privileges \
    --user "$(id -u):$(id -g)" ||
    status=$?

# 0: every change was caught; 2: some were not; 3: some ran out of time; 4: the tests fail on the code as it is.
# Read in the container too: the code under test can write there, and a link it left would name a file of this computer.
run 'missed=/out/mutants.out/missed.txt
    if [ -s "$missed" ]; then echo "Not caught by any test:"; cat "$missed"; fi' --network none --cap-drop ALL \
    --security-opt no-new-privileges --user "$(id -u):$(id -g)"
exit "${status:-0}"
