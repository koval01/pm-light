#!/usr/bin/env bash
# Builds PM Light as a Flatpak from this commit's source, as packaging/flatpak describes it: flatpak-builder fetches what
# Cargo.lock and the manifest name, checks every sum, then builds with no network.
#
#   scripts/pack-flatpak.sh <folder to write> <name without extension> [profile]
#
# The profile is `native`, as in every release, or `dev` for a quick check. Needs git, python3, flatpak and
# flatpak-builder, with Flathub as a remote of this user. Uncommitted changes are left out.
set -euo pipefail

cd "$(dirname "$0")/.."
id=io.github.koval01.pm-light
# Flathub's recipes for the tray's libraries, at a commit that was read.
modules=34add58f536223b780a3c9f077980cdaa51fc81f
out=$1
name=$2
profile=${3:-native}
case "$profile" in native | dev) ;; *) echo "Not a profile for a package: $profile" >&2; exit 1 ;; esac

mkdir -p "$out"
out=$(cd "$out" && pwd)
work=${PML_FLATPAK_WORK:-target/flatpak}
rm -rf "$work/manifest" "$work/repo"
mkdir -p "$work/manifest/source"
work=$(cd "$work" && pwd)

git archive HEAD | tar -x -C "$work/manifest/source"
sed "s/^\( *PROFILE: \)native$/\1$profile/" "packaging/flatpak/$id.yml" > "$work/manifest/$id.yml"
grep -q "PROFILE: $profile" "$work/manifest/$id.yml"
python3 -I scripts/flatpak-sources.py Cargo.lock "$work/manifest/cargo-sources.json"
git init -q "$work/manifest/shared-modules"
git -C "$work/manifest/shared-modules" fetch -q --depth 1 https://github.com/flathub/shared-modules.git "$modules"
git -C "$work/manifest/shared-modules" checkout -q "$modules"

flatpak-builder --user --force-clean --install-deps-from=flathub --state-dir="$work/state" --repo="$work/repo" \
    "$work/build" "$work/manifest/$id.yml"
flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
    "$work/repo" "$out/$name.flatpak" "$id"
