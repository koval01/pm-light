#!/usr/bin/env bash
# Signs a build for this computer. The Keychain lets a program back in by its Team ID, and by the
# exact hash of the build when it has none, which is why an unsigned or self-signed build is asked
# again after every compile. An "Apple Development" certificate carries a Team ID, and a free Apple
# ID added in Xcode gets one. It proves nothing to anyone else: a public release needs a Developer ID.
#
# With or without a certificate the hardened runtime is on, and no entitlement loosens it: macOS then loads no library
# that the environment names (DYLD_INSERT_LIBRARIES), and gives the program's memory to no debugger. Library validation
# is asked for by name too: where System Integrity Protection is off, as on GitHub's Macs, the runtime alone let such a
# library in.
set -euo pipefail

identifier="org.koval-dev.proton-mail-light"
binary="${1:?usage: sign-local.sh path/to/binary}"

# By hash: an expired certificate with the same name would make the name ambiguous.
identity="$(security find-identity -v -p codesigning | awk '/Apple Development|Developer ID Application/ { print $2; exit }')"
if [ -z "$identity" ]; then
    echo "No Apple Development certificate: macOS will ask for Keychain access after every build." >&2
    echo "Add an Apple ID in Xcode, Settings, Accounts, then Manage Certificates." >&2
    # Signed for no one, which still seals the bundle as a whole, so macOS will start it.
    identity=-
fi
codesign --force --sign "$identity" --identifier "$identifier" --options runtime,library --timestamp=none "$binary"

# What was asked for is read back: a build without it is not one to hand anyone.
codesign --verify --strict "$binary"
signature="$(codesign --display --verbose=2 "$binary" 2>&1)"
for flag in runtime library-validation; do
    if ! grep -qE "^CodeDirectory .*flags=0x[0-9a-f]+\(([a-z-]+,)*$flag(,[a-z-]+)*\)" <<< "$signature"; then
        echo "The signature is without $flag." >&2
        exit 1
    fi
done
entitlements="$(codesign --display --entitlements - --xml "$binary" 2> /dev/null)"
if [ -n "$entitlements" ]; then
    echo "The program has entitlements, and it is to have none." >&2
    exit 1
fi
