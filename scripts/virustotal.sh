#!/usr/bin/env bash
# Hands the programs of a release to VirusTotal, where some seventy scanners look at them, and writes the links to what
# they say, as Markdown, to the standard output. For .github/workflows/virustotal.yml.
#
#   VIRUSTOTAL_API_KEY=... scripts/virustotal.sh <folder with a release's files>
#
# What VirusTotal holds already is not sent again, so a run that broke off may be started once more. Any file that was not
# taken fails the whole: a list with a hole in it would look complete.
set -euo pipefail

folder=$1
: "${VIRUSTOTAL_API_KEY:?is not set}"
api=https://www.virustotal.com/api/v3
# A free key may ask four times a minute.
pause=${VIRUSTOTAL_PAUSE:-16}
# Above this VirusTotal wants the file at an address made for it, and it says 32 MB without saying which.
small=32000000

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The key goes to curl by a pipe and not as an argument, which any program on the machine could read.
ask() {
    sleep "$pause"
    curl --silent --show-error --max-time 600 --header @<(printf 'x-apikey: %s' "$VIRUSTOTAL_API_KEY") "$@"
}

send() {
    local file=$1 sum=$2 to=$api/files answer status
    status=$(ask --output /dev/null --write-out '%{http_code}' "$api/files/$sum")
    case $status in
        200) echo "$(basename "$file"): known already" >&2 && return ;;
        404) ;;
        *) echo "VirusTotal answered $status about $(basename "$file")" >&2 && return 1 ;;
    esac
    if [ "$(wc -c < "$file")" -gt "$small" ]; then
        to=$(ask --fail "$api/files/upload_url" | jq --exit-status --raw-output .data)
        # Large files have a machine of their own there. The key goes along, so only to VirusTotal.
        if ! [[ $to =~ ^https://[a-z0-9-]+\.virustotal\.com/ ]]; then
            echo "VirusTotal named an address that is not its own: $(cut -d / -f 1-3 <<< "$to")" >&2
            return 1
        fi
    fi
    answer=$(ask --fail --form "file=@$file" "$to")
    jq --exit-status '.data.id' <<< "$answer" > /dev/null
    echo "$(basename "$file"): sent" >&2
}

files=()
for file in "$folder"/pm-light-*; do
    case $file in *.jsonl) continue ;; esac
    files+=("$file")
done
# People look up the program itself, and not only the archive it came in.
unzip -q "$folder"/pm-light-*-windows-x64.zip pm-light.exe -d "$work"
files+=("$work/pm-light.exe")

links=
for file in "${files[@]}"; do
    sum=$(shasum -a 256 "$file" | cut -d ' ' -f 1)
    send "$file" "$sum"
    links+="- [\`$(basename "$file")\`](https://www.virustotal.com/gui/file/$sum)"$'\n'
done

cat <<NOTES
## VirusTotal

What other companies' scanners say of these files, as of now and not as of the release:

$links
A program that is new and not signed is now and then taken for a bad one by a single scanner that guesses. A clean list
proves nothing either: compare your download with \`SHA256SUMS\`, and see where it was built with \`gh attestation verify\`.
NOTES
