#!/usr/bin/env bash
# Makes the signed files that `core/src/proofs/signed/tests.rs` checks, with OpenSSL: a signer the app did not write, so a
# test proves that the app reads what others make. Every key and certificate here is made up on the spot for this and
# signs nothing else. Run it again only to add a case; the files are kept in the repository.
#
#   scripts/signed-fixtures.sh            # writes core/src/proofs/signed/fixtures/
set -euo pipefail

openssl=${OPENSSL:-$(command -v /opt/homebrew/opt/openssl@3/bin/openssl || command -v openssl)}
"$openssl" version | grep -q '^OpenSSL 3' || { echo "OpenSSL 3 is needed, not $("$openssl" version)" >&2; exit 1; }

out="$(cd "$(dirname "$0")/.." && pwd)/core/src/proofs/signed/fixtures"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$out"
cd "$work"

subject() { printf '/CN=%s/O=Sample Signers%s' "$1" "${2:+/emailAddress=$2}"; }

# A root, and signers issued by it. Long-lived, so the files stay valid; one has expired on purpose.
"$openssl" req -x509 -newkey rsa:3072 -nodes -keyout root.key -out root.pem -days 36500 \
    -subj "$(subject 'Sample Root' root@example.org)" -addext basicConstraints=critical,CA:TRUE \
    -addext keyUsage=critical,keyCertSign 2>/dev/null

leaf() { # name, key spec, days, start, end
    local name=$1 spec=$2 days=$3
    "$openssl" req -new -newkey "$spec" -nodes -keyout "$name.key" -out "$name.csr" \
        -subj "$(subject "Ann $name" "ann.$name@example.org")" 2>/dev/null
    printf 'keyUsage=critical,digitalSignature,nonRepudiation\nsubjectAltName=email:ann.%s@example.org\n' "$name" > "$name.ext"
    "$openssl" x509 -req -in "$name.csr" -CA root.pem -CAkey root.key -CAcreateserial -out "$name.pem" \
        -days "$days" -extfile "$name.ext" ${4:+-not_before "$4"} ${5:+-not_after "$5"} 2>/dev/null
}
leaf rsa rsa:2048 36500
leaf ec256 ec:<("$openssl" ecparam -name prime256v1) 36500
leaf ec384 ec:<("$openssl" ecparam -name secp384r1) 36500
leaf weak rsa:1024 36500
leaf expired rsa:2048 1 20200101000000Z 20200201000000Z

# A signer whose address is only among its other names, and one whose name is written to mislead.
"$openssl" req -new -newkey ec:<("$openssl" ecparam -name prime256v1) -nodes -keyout san.key -out san.csr \
    -subj "$(subject 'Ann san' '')" 2>/dev/null
printf 'subjectAltName=email:ann.san@example.org\n' > san.ext
"$openssl" x509 -req -in san.csr -CA root.pem -CAkey root.key -CAcreateserial -out san.pem -days 36500 \
    -extfile san.ext 2>/dev/null
long=$(printf 'Long%.0s' $(seq 1 15))
"$openssl" req -new -newkey ec:<("$openssl" ecparam -name prime256v1) -nodes -keyout hostile.key -out hostile.csr \
    -utf8 -subj "/CN=$(printf 'Ann\xe2\x80\xaefdp.exe')/O=$long" 2>/dev/null
"$openssl" x509 -req -in hostile.csr -CA root.pem -CAkey root.key -CAcreateserial -out hostile.pem -days 36500 2>/dev/null

# Someone else's root under the same name, which did not issue the signers.
"$openssl" req -x509 -newkey rsa:2048 -nodes -keyout impostor.key \
    -out impostor.pem -days 36500 -subj "$(subject 'Sample Root' root@example.org)" 2>/dev/null
"$openssl" req -x509 -newkey ec:<("$openssl" ecparam -name prime256v1) -nodes -keyout impostor-ec.key \
    -out impostor-ec.pem -days 36500 -subj "$(subject 'Sample Root' root@example.org)" 2>/dev/null

# A crowd of signers with certificates of their own, for the limits.
for i in $(seq 1 17); do
    "$openssl" req -x509 -newkey ec:<("$openssl" ecparam -name prime256v1) -nodes -keyout "crowd$i.key" \
        -out "crowd$i.pem" -days 36500 -subj "$(subject "Crowd $i" '')" 2>/dev/null
done

printf 'A letter to be signed.\r\nIt has two lines.\r\n' > letter.txt
cp letter.txt "$out/letter.txt"
printf 'A letter to be signed.\r\nIt has two lines, and one was changed.\r\n' > "$out/letter-changed.txt"

sign() { # out, signer, extra arguments
    local file=$1 signer=$2; shift 2
    "$openssl" cms -sign -binary -in letter.txt -signer "$signer.pem" -inkey "$signer.key" -certfile root.pem \
        -outform DER -out "$out/$file" "$@"
}
sign rsa-sha256.p7s rsa -md sha256
sign rsa-sha512.p7s rsa -md sha512
sign rsa-pss.p7s rsa -md sha256 -keyopt rsa_padding_mode:pss -keyopt rsa_pss_saltlen:32
sign ec256-sha256.p7s ec256 -md sha256
sign ec384-sha384.p7s ec384 -md sha384
sign rsa-no-attributes.p7s rsa -md sha256 -noattr
sign rsa-sha1.p7s rsa -md sha1
sign weak-rsa.p7s weak -md sha256
sign expired.p7s expired -md sha256
"$openssl" cms -sign -binary -in letter.txt -signer rsa.pem -inkey rsa.key -md sha256 -nocerts -outform DER \
    -out "$out/rsa-no-certificates.p7s"
sign san-only.p7s san -md sha256
sign rsa-key-id.p7s rsa -md sha256 -keyid
sign hostile-names.p7s hostile -md sha256
"$openssl" cms -sign -binary -in letter.txt -signer rsa.pem -inkey rsa.key -md sha256 -outform DER \
    -out "$out/rsa-without-issuer.p7s"
"$openssl" cms -sign -binary -in letter.txt -signer rsa.pem -inkey rsa.key -certfile impostor.pem -md sha256 \
    -outform DER -out "$out/rsa-impostor-issuer.p7s"
"$openssl" cms -sign -binary -in letter.txt -signer rsa.pem -inkey rsa.key -certfile impostor-ec.pem -md sha256 \
    -outform DER -out "$out/rsa-impostor-ec-issuer.p7s"
crowd() { # out, signers, extra certificates
    local file=$1 signers=$2 extra=$3 arguments=() i
    for ((i = 1; i <= signers; i++)); do arguments+=(-signer "crowd$i.pem" -inkey "crowd$i.key"); done
    : > extra.pem
    for ((i = 0; i < extra; i++)); do cat "crowd$((17 - i)).pem" >> extra.pem; done
    [ "$extra" -gt 0 ] && arguments+=(-certfile extra.pem)
    "$openssl" cms -sign -binary -in letter.txt "${arguments[@]}" -md sha256 -outform DER -out "$out/$file"
}
crowd signers-8.p7s 8 0
crowd signers-9.p7s 9 0
crowd certificates-16.p7s 1 15
crowd certificates-17.p7s 1 16
"$openssl" cms -encrypt -binary -in letter.txt -aes256 -outform DER -out "$out/encrypted.p7m" rsa.pem
sign ec256-attached.p7m ec256 -md sha256 -nodetach
"$openssl" cms -sign -binary -in letter.txt -signer rsa.pem -inkey rsa.key -signer ec256.pem -inkey ec256.key \
    -md sha256 -outform DER -out "$out/two-signers.p7s"
"$openssl" cms -sign -binary -in letter.txt -signer rsa.pem -inkey rsa.key -md sha256 -nodetach -stream \
    -outform DER -out "$out/rsa-streamed.p7m"
"$openssl" cms -sign -binary -in letter.txt -signer rsa.pem -inkey rsa.key -md sha256 -outform PEM \
    -out "$out/rsa-sha256.pem"

# S/MIME: a mail signed beside its text, and one whose text is inside the signature.
printf 'Content-Type: text/plain; charset=utf-8\r\n\r\nA letter to be signed.\r\n' > mail-part.txt
"$openssl" cms -sign -in mail-part.txt -signer rsa.pem -inkey rsa.key -md sha256 -outform SMIME \
    -out signed.eml
{ printf 'From: ann.rsa@example.org\r\nTo: bob@example.org\r\nSubject: Signed\r\n'; cat signed.eml; } \
    > "$out/smime-detached.eml"
"$openssl" cms -sign -in mail-part.txt -signer ec256.pem -inkey ec256.key -md sha256 -nodetach -outform SMIME \
    -out opaque.eml
{ printf 'From: ann.ec256@example.org\r\nTo: bob@example.org\r\nSubject: Signed\r\n'; cat opaque.eml; } \
    > "$out/smime-opaque.eml"

# Bare signatures over the letter, with the keys that made them, for `crypto/certified.rs`.
mkdir -p "$out/raw"
"$openssl" genpkey -algorithm ed25519 -out ed25519.key 2>/dev/null
for name in rsa ec256 ec384 weak ed25519; do
    "$openssl" pkey -in "$name.key" -pubout -outform DER -out "$out/raw/$name.der"
done
raw() { # out, key, digest, extra arguments
    local file=$1 key=$2 digest=$3; shift 3
    "$openssl" dgst "-$digest" -sign "$key.key" -out "$out/raw/$file" "$@" letter.txt
}
raw rsa-sha256.sig rsa sha256
raw rsa-sha384.sig rsa sha384
raw rsa-sha512.sig rsa sha512
raw rsa-pss-sha256.sig rsa sha256 -sigopt rsa_padding_mode:pss -sigopt rsa_pss_saltlen:32
raw rsa-pss-sha512.sig rsa sha512 -sigopt rsa_padding_mode:pss -sigopt rsa_pss_saltlen:64
raw ec256-sha256.sig ec256 sha256
raw ec384-sha384.sig ec384 sha384
raw ec256-sha512.sig ec256 sha512
raw weak-sha256.sig weak sha256

# What the signature of the detached mail covered, changed after signing.
sed 's/A letter to be signed\./A letter that was changed./' "$out/smime-detached.eml" > "$out/smime-changed.eml"

ls -lR "$out"
