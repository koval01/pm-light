#!/usr/bin/env bash
# Builds and tests the app for Linux, starts it under a virtual screen, and lints the Windows build, inside Docker.
# GNU ld runs out of Docker's memory linking the app with WebKitGTK, so lld links. Windows cannot run here, so for it this proves that it compiles, not that a window opens: that is what CI's
# pictures are for. The start on Linux echoes the journal and draws a made-up mail with `--check-picture`, a second
# time with WebKitGTK's web process ended on the way, which has to come back.
set -euo pipefail

cd "$(dirname "$0")/.."
image=ubuntu:24.04

# Everything this run makes in Docker goes when it ends, however it ends: the volumes and the image. No image of our
# own is built, so no build cache is left behind either.
# The image goes only if this run fetched it: one that was here before may be someone else's.
had_image="$(docker image inspect "$image" >/dev/null 2>&1 && echo yes || true)"
cleanup() {
    docker volume rm -f pml-platforms-target pml-platforms-cargo pml-platforms-rustup >/dev/null 2>&1 || true
    [ -n "$had_image" ] || docker image rm "$image" >/dev/null 2>&1 || true
}
trap cleanup EXIT

docker run --rm \
    -v "$PWD:/source:ro" \
    -v pml-platforms-cargo:/root/.cargo/registry \
    -v pml-platforms-rustup:/root/.rustup \
    -v pml-platforms-target:/target \
    -e CARGO_TARGET_DIR=/target \
    -e CARGO_PROFILE_DEV_DEBUG=0 -e CARGO_PROFILE_TEST_DEBUG=0 -e CARGO_BUILD_JOBS=2 \
    -e CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C link-arg=-fuse-ld=lld" \
    -e CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C link-arg=-fuse-ld=lld" \
    "$image" bash -uc '
        failed=0
        apt-get update -qq && apt-get install -y -qq --no-install-recommends \
            build-essential curl ca-certificates file pkg-config git \
            libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev libxkbcommon-dev libxkbcommon-x11-0 \
            libfontconfig1-dev libdbus-1-dev libssl-dev gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64 \
            xvfb xauth lld >/dev/null
        # rustup-init of a fixed version, run only if its SHA-256 is the one written here.
        case "$(uname -m)" in
            aarch64) triple=aarch64-unknown-linux-gnu; sum=9f608c142e0e38a78957d0661ba1dfaf0b6fb37184cfaa4b9a0aa57af6184282 ;;
            *) triple=x86_64-unknown-linux-gnu; sum=b1c8cb14e30889e7e2999e6b69e62d9e9b9ffc0f4df8180564d306d9680e6c55 ;;
        esac
        curl -sSf -o /tmp/rustup-init "https://static.rust-lang.org/rustup/archive/1.29.3/$triple/rustup-init"
        echo "$sum  /tmp/rustup-init" | sha256sum -c --quiet || { echo "rustup-init is not the one expected"; exit 1; }
        chmod +x /tmp/rustup-init
        /tmp/rustup-init -y --profile minimal --default-toolchain none >/dev/null 2>&1
        export PATH=/root/.cargo/bin:$PATH
        step() {
            echo "== $1"; shift
            "$@" > /tmp/step.log 2>&1; code=$?
            grep -E "^test result|FAILED|panicked|^error|^warning|^ +-->|undefined reference|multiple definition|/usr/bin/ld|collect2|by signal|SIGKILL" /tmp/step.log | cut -c1-400 | head -60
            [ "$code" -eq 0 ] || { echo "-- failed with $code"; failed=1; }
        }
        mkdir -p /work && cd /work
        # The whole project: tests read the workflows, the scripts and the guides beside the code.
        tar -C /source --exclude=./target --exclude=./.git --exclude=./.claude -cf - . | tar -xf - || exit 1
        rustup show active-toolchain >/dev/null 2>&1
        rustup component add clippy >/dev/null 2>&1
        rustup target add x86_64-pc-windows-gnu >/dev/null 2>&1
        step "Linux: tests" cargo test --workspace
        echo "== Linux: start"
        if cargo build -p pm-light > /tmp/start-build.log 2>&1; then
            # As in linux-packages.sh: what xvfb-run answers may be about its own folder, not the program.
            PML_JOURNAL_ECHO=1 RUST_BACKTRACE=1 xvfb-run -a -s "-screen 0 1440x900x24" sh -c \
                "timeout 30 /target/debug/pm-light --check-picture=/tmp/picture.png --check-window; echo \$? > /tmp/ended" \
                > /tmp/start.log 2>&1
            code=$(cat /tmp/ended 2>/dev/null || echo "no screen to start on")
            if [ "$code" = 124 ]; then echo "ran for 30 seconds"; else echo "-- quit by itself with $code"; failed=1; fi
            cat /tmp/picture.png.txt 2>/dev/null || { echo "-- no picture check"; failed=1; }
            grep -q "^width=[1-9]" /tmp/picture.png.txt 2>/dev/null || { echo "-- the mail picture was not drawn"; failed=1; }
            grep -qx "revived=true" /tmp/picture.png.txt 2>/dev/null || { echo "-- the mail picture did not come back after its engine was ended"; failed=1; }
            grep -qx "engine_left=0" /tmp/picture.png.txt 2>/dev/null || { echo "-- the web engine left processes behind"; failed=1; }
            grep -qx "blitz_width=1440" /tmp/picture.png.txt 2>/dev/null || { echo "-- Blitz did not draw the mail picture"; failed=1; }
            grep -q "what it refuses: true" /tmp/start.log 2>/dev/null || { echo "-- X11 refused no call, so nothing was tried"; failed=1; }
            grep -q "a menu of [1-9]" /tmp/start.log 2>/dev/null || { echo "-- the window menu did not open"; failed=1; }
            grep -viE "^\s*$" /tmp/start.log | cut -c1-300 | tail -40
        else
            grep -E "^error|collect2|by signal" /tmp/start-build.log | head -20; echo "-- failed to build"; failed=1
        fi
        step "Linux: clippy" cargo clippy --workspace --all-targets --features pm-light/proofs -- -D warnings
        step "Windows: clippy" cargo clippy --workspace --all-targets --features pm-light/proofs --target x86_64-pc-windows-gnu -- -D warnings
        exit $failed
    '
