#!/usr/bin/env bash
# Builds the Flatpak in a container, installs it there as a person would, and starts the app from it under a virtual
# screen. Docker must be running. The container is privileged, since Flatpak makes a sandbox of its own inside it.
#
#   scripts/flatpak.sh <folder to write> <name without extension> [profile]
#
# It fails if the store's description or the menu entry is wrong, if a library is missing, if the app quits by itself, if
# the mail picture is not drawn through WebKitGTK, or if a second start does not reach the first copy.
#
# PML_FLATPAK_KEEP=1 keeps the runtimes and what was built, in two volumes, for the next run.
set -euo pipefail

cd "$(dirname "$0")/.."
mkdir -p "$1"
out=$(cd "$1" && pwd)
name=$2
profile=${3:-native}
image=fedora:latest
had=yes
docker image inspect "$image" >/dev/null 2>&1 || had=no
cleanup() {
    [ -n "${PML_FLATPAK_KEEP:-}" ] && return
    docker volume rm -f pml-flatpak pml-flatpak-work >/dev/null 2>&1 || true
    [ "$had" = yes ] || docker image rm "$image" >/dev/null 2>&1 || true
}
trap cleanup EXIT

docker run --rm --privileged -v "$PWD:/source:ro" -v "$out:/out" \
    -v pml-flatpak:/root/.local/share/flatpak -v pml-flatpak-work:/work \
    -e NAME="$name" -e PROFILE="$profile" ${PML_FLATPAK_CPUS:+--cpuset-cpus="$PML_FLATPAK_CPUS"} \
    "$image" bash -euo pipefail -c '
        id=io.github.koval01.pm-light
        dnf install -y -q flatpak flatpak-builder git python3 appstream desktop-file-utils dbus-daemon gnome-keyring \
            xorg-x11-server-Xvfb > /tmp/tools.log 2>&1 || { tail -20 /tmp/tools.log; exit 1; }
        git config --global --add safe.directory "*"
        flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo

        echo "== the description and the menu entry"
        appstreamcli validate --no-net --explain "/source/packaging/flatpak/$id.metainfo.xml"
        desktop-file-validate /source/packaging/linux/pm-light.desktop

        echo "== building"
        cd /source
        PML_FLATPAK_WORK=/work scripts/pack-flatpak.sh /out "$NAME" "$PROFILE" > /tmp/build.log 2>&1 \
            || { grep -iE "^error|error:" /tmp/build.log | head || true; tail -20 /tmp/build.log | cut -c1-300; exit 1; }
        ls -l "/out/$NAME.flatpak"

        echo "== installing and starting"
        flatpak install --user -y --noninteractive --reinstall "/out/$NAME.flatpak" > /tmp/install.log 2>&1 \
            || { tail -20 /tmp/install.log; exit 1; }
        flatpak info --user --show-permissions "$id"
        missing=$(flatpak run --user --command=ldd "$id" /app/bin/pm-light | grep "not found" || true)
        [ -z "$missing" ] || { echo "-- libraries missing:"; echo "$missing"; exit 1; }
        export XDG_RUNTIME_DIR=/run/user/0
        mkdir -p -m 700 "$XDG_RUNTIME_DIR"
        Xvfb :99 -screen 0 1440x900x24 > /dev/null 2>&1 &
        export DISPLAY=:99
        sleep 1
        dbus-run-session -- bash -euo pipefail -c "
            printf \"\\n\" | gnome-keyring-daemon --unlock --components=secrets > /dev/null
            cache=/root/.var/app/$id/cache
            flatpak run --user --env=PML_JOURNAL_ECHO=1 $id --check-picture=\$cache/picture.png > /tmp/start.log 2>&1 &
            first=\$!
            sleep 25
            kill -0 \$first 2>/dev/null || { echo \"-- quit by itself\"; cut -c1-300 /tmp/start.log | tail -20; exit 1; }
            code=0
            timeout 15 flatpak run --user $id mailto:someone@example.com > /tmp/second.log 2>&1 || code=\$?
            [ \$code -eq 0 ] || { echo \"-- the second start ended with \$code\"; tail -5 /tmp/second.log; exit 1; }
            grep -q \"a mailto link arrived\" /tmp/start.log || { echo \"-- the link did not reach the first copy\"; exit 1; }
            grep -E \"WARN|ERROR\" /tmp/start.log | cut -c1-200 | sort | uniq -c || true
            cat \$cache/picture.png.txt
            grep -q \"^width=[1-9]\" \$cache/picture.png.txt || { echo \"-- the mail picture was not drawn\"; exit 1; }
            grep -qx \"revived=true\" \$cache/picture.png.txt || { echo \"-- the picture did not come back\"; exit 1; }
            find /run/user/0/app/$id -maxdepth 2
            flatpak kill $id || true
        "
        echo "-- started, drew the mail, and took a link from a second start"
    '
