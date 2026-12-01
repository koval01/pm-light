#!/usr/bin/env bash
# Draws the repository's social preview, docs/social/preview.png, from docs/social/preview.svg, the logo, the app's
# font and a picture of the window with made-up mail. GitHub takes it only by hand: Settings, General, Social preview.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT

# Only files beside the drawing are read into it, and only the app's own font is known to it.
cp "$root/docs/social/preview.svg" "$scratch/preview.svg"
cp "$root/app/ui/logo/source/logo.svg" "$scratch/logo.svg"
cp "$root/app/tests/screens/mail-small-200.png" "$scratch/window.png"
cat >"$scratch/fonts.conf" <<XML
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "fonts.dtd">
<fontconfig><dir>$root/app/ui/fonts</dir><cachedir>$scratch/cache</cachedir></fontconfig>
XML

# PANGOCAIRO_BACKEND: on macOS Pango would otherwise ask the system for its fonts and pass over this one.
FONTCONFIG_FILE="$scratch/fonts.conf" PANGOCAIRO_BACKEND=fc \
    rsvg-convert -w 1280 -h 640 "$scratch/preview.svg" -o "$root/docs/social/preview.png"
