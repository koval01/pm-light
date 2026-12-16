#!/bin/bash
# Writes core/src/crypto/pgp_letters: keys and mail made by GnuPG, as programs outside Proton make them, for the tests
# in core/src/crypto/tests.rs. Run in Docker, never on the host: the keyring and the agent live and die in the container.
# The letters are kept in the repository, so this runs only when one is added or changed.
set -euo pipefail

# Pinned by digest, and GnuPG by version: what made the letters can be made again.
IMAGE=python:3.13-slim-trixie@sha256:168d3a5d10f2152f8e8d77b6843ac82c22a846cfefeef7afdf9aa630404e82a7
GNUPG=2.4.7-21+deb13u1
SOURCE="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$SOURCE/core/src/crypto/pgp_letters"

had_image="$(docker image inspect "$IMAGE" >/dev/null 2>&1 && echo yes || true)"
cleanup() {
    [ -n "$had_image" ] || docker image rm "$IMAGE" >/dev/null 2>&1 || true
}
trap cleanup EXIT

rm -rf "$OUT"
mkdir -p "$OUT"
docker run --rm -e DEBIAN_FRONTEND=noninteractive -v "$SOURCE/scripts/pgp-letters.py":/letters.py:ro -v "$OUT":/out "$IMAGE" sh -c "
    apt-get update -qq >/dev/null && apt-get install -y -qq --no-install-recommends gnupg=$GNUPG >/dev/null &&
    python3 -I /letters.py /out"
ls "$OUT"
