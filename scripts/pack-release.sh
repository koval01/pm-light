#!/usr/bin/env bash
# Packs the programs that the build left as artifacts (.github/workflows/build.yml) for a release: one archive for
# each system, the package for the Microsoft Store, a .deb and an .rpm for Linux (pack-linux.sh, which needs dpkg-deb and rpmbuild), a PKGBUILD that
# makes Arch's package of the .deb, and their SHA-256 sums. A file is found by its name wherever the artifact keeps it, since
# upload-artifact keeps paths from the folder its paths share, and exactly one of each must be there.
#
#   scripts/pack-release.sh <tag> <folder of the downloaded artifacts> <folder to write> [--no-macos]
#
# `--no-macos` is for an ordinary build, which makes no macOS bundle: every push checks the packing with it.
set -euo pipefail

tag=$1
built=$2
out=$3
macos=yes
[ "${4:-}" = --no-macos ] && macos=no

# The one file of this name under the system's artifact.
one() {
    local found count
    found=$(find "$built/pm-light-$1" -type f -name "$2" 2>/dev/null)
    count=$(printf '%s' "$found" | grep -c . || true)
    if [ "$count" -ne 1 ]; then
        echo "The $1 artifact holds $count files named $2, not one" >&2
        exit 1
    fi
    printf '%s' "$found"
}

mkdir -p "$out"
out=$(cd "$out" && pwd)
windows=$(one Windows pm-light.exe)
store=$(one Windows PM-Light-store.msix)
linux=$(one Linux pm-light)
if [ "$macos" = yes ]; then
    bundle=$(one macOS PM-Light-macos.zip)
    cp "$bundle" "$out/pm-light-$tag-macos.zip"
fi
(cd "$(dirname "$windows")" && zip -q -9 "$out/pm-light-$tag-windows-x64.zip" pm-light.exe)
cp "$store" "$out/pm-light-$tag-microsoft-store.msix"
chmod +x "$linux"
tar -C "$(dirname "$linux")" -czf "$out/pm-light-$tag-linux-x64.tar.gz" pm-light
"$(dirname "$0")/pack-linux.sh" "$tag" "$linux" "$out" "pm-light-$tag-linux-x64"
(cd "$out" && sha256sum -- * > SHA256SUMS)
# It names the .deb by its sum, so it comes after the others. Arch takes no `-` in a version, so a trial version has none.
if [[ $tag != *-* ]]; then
    python3 -I "$(dirname "$0")/store-recipes.py" --pkgbuild "$tag" "$out/SHA256SUMS" > "$out/PKGBUILD"
    (cd "$out" && sha256sum -- PKGBUILD >> SHA256SUMS)
fi
cat "$out/SHA256SUMS"
