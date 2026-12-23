#!/usr/bin/env bash
# Starts the installed PM Light under a virtual screen, lets it draw a made-up mail, and fails unless the web engine's
# processes were in WebKitGTK's own sandbox, or outside it, as said.
#
#   scripts/confined-pages.sh <true|false> [program]
set -euo pipefail

wanted=$1
program=${2:-pm-light}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# How the program ended is written down beside it, since xvfb-run may answer with an error of its own.
PML_JOURNAL_ECHO=1 xvfb-run -a -s "-screen 0 1440x900x24" sh -c \
    "timeout 25 '$program' '--check-picture=$work/picture.png'; echo \$? > '$work/ended'" > "$work/log" 2>&1 || true
grep -E "sandbox" "$work/log" | cut -c1-200 || true
[ "$(cat "$work/ended")" = 124 ] || { echo "-- quit by itself"; tail -20 "$work/log" | cut -c1-300; exit 1; }
cat "$work/picture.png.txt"
grep -q "^width=[1-9]" "$work/picture.png.txt" || { echo "-- the mail picture was not drawn"; exit 1; }
grep -qx "revived=true" "$work/picture.png.txt" || { echo "-- the picture did not come back"; exit 1; }
grep -qx "confined=$wanted" "$work/picture.png.txt" || { echo "-- wanted confined=$wanted"; exit 1; }
