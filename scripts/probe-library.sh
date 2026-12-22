#!/usr/bin/env bash
# Makes a library that leaves a file behind when a program loads it, to see whether macOS lets the environment put one
# into ours (.github/workflows/build.yml). First it is put into a program with no hardened runtime, where it has to
# load: a probe that never loads would pass every program.
#
#   scripts/probe-library.sh <new folder>
#
# Then start a program with DYLD_INSERT_LIBRARIES=<folder>/probe.dylib and PROBE_MARK=<file>: the file must not appear.
set -euo pipefail

folder="${1:?usage: probe-library.sh <new folder>}"
mkdir "$folder"
folder="$(cd "$folder" && pwd)"

cat > "$folder/probe.c" <<'C'
#include <stdio.h>
#include <stdlib.h>

__attribute__((constructor)) static void loaded(void) {
    const char *mark = getenv("PROBE_MARK");
    FILE *file = mark ? fopen(mark, "w") : NULL;
    if (file) fclose(file);
}
C
echo 'int main(void) { return 0; }' > "$folder/open.c"
clang -dynamiclib -o "$folder/probe.dylib" "$folder/probe.c"
clang -o "$folder/open" "$folder/open.c"

PROBE_MARK="$folder/open.mark" DYLD_INSERT_LIBRARIES="$folder/probe.dylib" "$folder/open"
if [ ! -e "$folder/open.mark" ]; then
    echo "The probe did not load into a program that is open to it, so it can show nothing." >&2
    exit 1
fi
