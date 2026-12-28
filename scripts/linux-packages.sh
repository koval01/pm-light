#!/usr/bin/env bash
# Installs the Linux packages on clean systems with nothing but the system's own installer, and starts the app from
# them under a virtual screen: the libraries they declare have to be all it needs. Each system is a fresh container,
# with network only to fetch its packages. Docker must be running.
#
#   scripts/linux-packages.sh            builds the program, packs it with pack-linux.sh, then installs the packages
#   scripts/linux-packages.sh <folder>   installs the .deb and .rpm already in that folder, as CI does, and on Arch
#                                        what its PKGBUILD makes of the .deb: Arch is for x64 only
#
# On Debian and Ubuntu it starts once more without the library of the tray icon, which the package only recommends.
#
# A system fails if the installer refuses, if the program misses a library, if it quits by itself, or if the mail
# picture is not drawn through WebKitGTK.
set -euo pipefail

cd "$(dirname "$0")/.."
debian_like=(debian:stable ubuntu:24.04)
fedora_like=(fedora:latest)
arch_like=()
[ "$#" -eq 0 ] || arch_like=(archlinux:base-devel)
builder=ubuntu:24.04

images=("${debian_like[@]}" "${fedora_like[@]}" "${arch_like[@]}")
had=()
for image in "${images[@]}"; do
    docker image inspect "$image" >/dev/null 2>&1 && had+=("$image")
done
packed=
cleanup() {
    docker volume rm -f pml-packages-target pml-packages-cargo pml-packages-rustup >/dev/null 2>&1 || true
    [ -z "$packed" ] || rm -rf "$packed"
    # An image goes only if this run fetched it: one that was here before may be someone else's.
    for image in "${images[@]}"; do
        [[ " ${had[*]} " == *" $image "* ]] || docker image rm "$image" >/dev/null 2>&1 || true
    done
}
trap cleanup EXIT

# Docker Hub answers with an error now and then, which says nothing of the packages: three tries, then it is a failure.
for image in "${images[@]}"; do
    docker image inspect "$image" >/dev/null 2>&1 && continue
    docker pull -q "$image" || { sleep 10; docker pull -q "$image"; } || { sleep 60; docker pull -q "$image"; }
done

if [ "$#" -gt 0 ]; then
    folder=$(cd "$1" && pwd)
else
    packed=$(mktemp -d "${TMPDIR:-/tmp}/pml-packages.XXXXXX")
    folder=$packed
    echo "== building and packing on $builder"
    docker run --rm \
        -v "$PWD:/source:ro" -v "$folder:/packed" \
        -v pml-packages-cargo:/root/.cargo/registry -v pml-packages-rustup:/root/.rustup -v pml-packages-target:/target \
        -e CARGO_TARGET_DIR=/target -e CARGO_PROFILE_DEV_DEBUG=0 -e CARGO_BUILD_JOBS=2 \
        -e CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C link-arg=-fuse-ld=lld" \
        -e CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C link-arg=-fuse-ld=lld" \
        "$builder" bash -euc '
            apt-get update -qq && apt-get install -y -qq --no-install-recommends \
                build-essential curl ca-certificates pkg-config git rpm lld \
                libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev libxkbcommon-dev \
                libfontconfig1-dev libdbus-1-dev libssl-dev >/dev/null
            # rustup-init of a fixed version, run only if its SHA-256 is the one written here, as in platforms.sh.
            case "$(uname -m)" in
                aarch64) triple=aarch64-unknown-linux-gnu; sum=9f608c142e0e38a78957d0661ba1dfaf0b6fb37184cfaa4b9a0aa57af6184282 ;;
                *) triple=x86_64-unknown-linux-gnu; sum=b1c8cb14e30889e7e2999e6b69e62d9e9b9ffc0f4df8180564d306d9680e6c55 ;;
            esac
            curl -sSf -o /tmp/rustup-init "https://static.rust-lang.org/rustup/archive/1.29.3/$triple/rustup-init"
            echo "$sum  /tmp/rustup-init" | sha256sum -c --quiet || { echo "rustup-init is not the one expected"; exit 1; }
            chmod +x /tmp/rustup-init
            /tmp/rustup-init -y --profile minimal --default-toolchain none >/dev/null 2>&1
            export PATH=/root/.cargo/bin:$PATH
            mkdir -p /work && cd /work
            cp -r /source/Cargo.toml /source/Cargo.lock /source/rust-toolchain.toml /source/LICENSE /source/NOTICE \
                /source/.cargo /source/core /source/app /source/vendor /source/scripts /source/packaging .
            cargo build --locked -p pm-light > /tmp/build.log 2>&1 || { grep -E "^error" /tmp/build.log | head; exit 1; }
            echo "-- linked libraries:"; ldd /target/debug/pm-light | sed "s/ (0x.*//" | sort
            scripts/pack-linux.sh 0.0.0-check /target/debug/pm-light /packed pm-light-check'
fi

deb=$(find "$folder" -maxdepth 1 -name '*.deb' | head -n 1)
rpm=$(find "$folder" -maxdepth 1 -name '*.rpm' | head -n 1)
[ -n "$deb" ] && [ -n "$rpm" ] || { echo "No .deb and .rpm in $folder"; exit 1; }
[ "$#" -eq 0 ] || [ -f "$folder/PKGBUILD" ] || { echo "No PKGBUILD in $folder"; exit 1; }

# The same for every system once the package is in: no library missing, a start, and the mail drawn twice.
# shellcheck disable=SC2016 # expanded by the shell in each container
start='
    missing=$(ldd /usr/bin/pm-light | grep "not found" || true)
    [ -z "$missing" ] || { echo "-- libraries missing:"; echo "$missing"; exit 1; }
    test -f /usr/share/applications/pm-light.desktop || { echo "-- no menu entry"; exit 1; }
    test -f /usr/share/icons/hicolor/512x512/apps/pm-light.png || { echo "-- no icon"; exit 1; }
    # How the program ended is written down beside it: xvfb-run answers with an error of its own when the folder of its
    # screen cannot be removed afterwards, and that says nothing of the program.
    PML_JOURNAL_ECHO=1 xvfb-run -a -s "-screen 0 1440x900x24" sh -c \
        "timeout 30 pm-light --check-picture=/tmp/picture.png; echo \$? > /tmp/ended" > /tmp/start.log 2>&1 || true
    code=$(cat /tmp/ended 2>/dev/null || echo "no screen to start on")
    if [ "$code" != 124 ]; then
        echo "-- quit by itself with $code"; grep -viE "^\s*$" /tmp/start.log | cut -c1-300 | tail -20; exit 1
    fi
    cat /tmp/picture.png.txt 2>/dev/null || { echo "-- no picture check"; exit 1; }
    grep -q "^width=[1-9]" /tmp/picture.png.txt || { echo "-- the mail picture was not drawn"; exit 1; }
    grep -qx "revived=true" /tmp/picture.png.txt || { echo "-- the picture did not come back"; exit 1; }
    echo "-- started, and drew the mail"
'

failed=0
for image in "${debian_like[@]}"; do
    echo "== $image"
    docker run --rm -v "$deb:/pm-light.deb:ro" -e DEBIAN_FRONTEND=noninteractive "$image" bash -euc "
        apt-get update -qq
        apt-get install -y -qq /pm-light.deb > /tmp/install.log 2>&1 || { tail -20 /tmp/install.log; exit 1; }
        echo \"-- installed \$(dpkg-query -W -f '\${Version}' pm-light)\"
        apt-get install -y -qq --no-install-recommends xvfb xauth > /tmp/tools.log 2>&1 || { tail -20 /tmp/tools.log; exit 1; }
        $start
        apt-get remove -y -qq libayatana-appindicator3-1 > /tmp/remove.log 2>&1 || { tail -20 /tmp/remove.log; exit 1; }
        ! ldconfig -p | grep appindicator || { echo '-- the library of the tray icon is still there'; exit 1; }
        rm -f /tmp/picture.png* /tmp/ended
        echo '-- without the library of the tray icon:'
        $start" || failed=1
done
for image in "${fedora_like[@]}"; do
    echo "== $image"
    docker run --rm -v "$rpm:/pm-light.rpm:ro" "$image" bash -euc "
        dnf install -y -q /pm-light.rpm > /tmp/install.log 2>&1 || { tail -20 /tmp/install.log; exit 1; }
        echo \"-- installed \$(rpm -q --qf '%{VERSION}' pm-light)\"
        dnf install -y -q /usr/bin/xvfb-run /usr/bin/xauth /usr/bin/ldd /usr/bin/timeout > /tmp/tools.log 2>&1 || { tail -20 /tmp/tools.log; exit 1; }
        $start" || failed=1
done
for image in "${arch_like[@]}"; do
    echo "== $image"
    # As a person does it, who is not root: makepkg refuses root. It takes the .deb beside the PKGBUILD for the one to
    # download, and still checks its sum.
    docker run --rm -v "$deb:/given/$(basename "$deb"):ro" -v "$folder/PKGBUILD:/given/PKGBUILD:ro" "$image" bash -euc "
        pacman -Syu --noconfirm > /tmp/update.log 2>&1 || { tail -20 /tmp/update.log; exit 1; }
        useradd -m person
        echo 'person ALL=(ALL) NOPASSWD: ALL' > /etc/sudoers.d/person
        install -o person -m644 /given/* -t /home/person
        su person -c 'cd && makepkg -si --noconfirm' > /tmp/install.log 2>&1 || { tail -20 /tmp/install.log; exit 1; }
        echo \"-- installed \$(pacman -Q pm-light-bin)\"
        pacman -S --noconfirm --needed xorg-server-xvfb xorg-xauth > /tmp/tools.log 2>&1 || { tail -20 /tmp/tools.log; exit 1; }
        $start" || failed=1
done
exit $failed
