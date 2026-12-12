#!/usr/bin/env python3
"""Makes the signed PDFs that core/src/proofs/signed/pdf/tests.rs checks.

The PDF is written here by hand, and each signature is made by OpenSSL over the bytes its /ByteRange names, as
PAdES has it, with the CAdES attributes it asks for: a signer the app did not write. Poppler's pdfsig calls each one
valid but the changed one. Every key and certificate is made up on the spot for this and signs
nothing else. Run it again only to add a case; the files are kept in the repository.

    scripts/signed-pdf-fixtures.py            # writes core/src/proofs/signed/fixtures/pdf-*.pdf
"""

import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "core" / "src" / "signed" / "fixtures"
# Room for a signature, in bytes; the hole holds twice as many hexadecimal digits.
ROOM = 8192
WIDTH = 10


def openssl_path():
    for candidate in ("/opt/homebrew/opt/openssl@3/bin/openssl", shutil.which("openssl")):
        if candidate and os.path.exists(candidate):
            version = subprocess.run([candidate, "version"], capture_output=True, text=True).stdout
            if version.startswith("OpenSSL 3"):
                return candidate
    sys.exit("OpenSSL 3 is needed")


OPENSSL = os.environ.get("OPENSSL") or openssl_path()


def run(*args):
    subprocess.run([OPENSSL, *args], check=True, capture_output=True)


def make_signers(work):
    run("req", "-x509", "-newkey", "rsa:3072", "-nodes", "-keyout", f"{work}/root.key", "-out", f"{work}/root.pem",
        "-days", "36500", "-subj", "/CN=Sample Root/O=Sample Signers",
        "-addext", "basicConstraints=critical,CA:TRUE", "-addext", "keyUsage=critical,keyCertSign")
    for name, spec in (("ann", "rsa:2048"), ("bob", "ec:" + f"{work}/p256.pem")):
        if name == "bob":
            run("ecparam", "-name", "prime256v1", "-out", f"{work}/p256.pem")
        run("req", "-new", "-newkey", spec, "-nodes", "-keyout", f"{work}/{name}.key", "-out", f"{work}/{name}.csr",
            "-subj", f"/CN={name.title()} Example/O=Sample Signers/emailAddress={name}@example.org")
        Path(f"{work}/{name}.ext").write_text(
            f"keyUsage=critical,digitalSignature,nonRepudiation\nsubjectAltName=email:{name}@example.org\n")
        run("x509", "-req", "-in", f"{work}/{name}.csr", "-CA", f"{work}/root.pem", "-CAkey", f"{work}/root.key",
            "-CAcreateserial", "-out", f"{work}/{name}.pem", "-days", "36500", "-extfile", f"{work}/{name}.ext")


def objects_pdf(objects, start=b"", first=1, previous=None, root=1):
    """A PDF (or an update appended to `start`) of the objects given, numbered from `first`, with its cross-reference
    table and trailer. Returns the bytes."""
    out = bytearray(start)
    if not start:
        out += b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n"
    offsets = []
    for number, body in enumerate(objects, first):
        offsets.append(len(out))
        out += b"%d 0 obj\n" % number + body + b"\nendobj\n"
    xref = len(out)
    if not start:
        out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1)
    else:
        out += b"xref\n%d %d\n" % (first, len(objects))
    for offset in offsets:
        out += b"%010d 00000 n \n" % offset
    size = first + len(objects)
    out += b"trailer\n<< /Size %d /Root %d 0 R" % (size, root)
    if previous is not None:
        out += b" /Prev %d" % previous
    out += b" >>\nstartxref\n%d\n%%%%EOF\n" % xref
    return bytes(out)


def signature_object(subfilter):
    return (b"<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /" + subfilter
            + b" /ByteRange [0 " + b"0" * WIDTH + b" " + b"0" * WIDTH + b" " + b"0" * WIDTH + b"]"
            + b" /Contents <" + b"0" * (ROOM * 2) + b"> /M (D:20260101120000Z) >>")


def fill(pdf, work, signer, attached_digest=False, signature_at=None):
    """Signs the last empty signature hole in `pdf` with `signer`, over its byte range."""
    marker = b"/Contents <" + b"0" * (ROOM * 2) + b">"
    at = pdf.rfind(marker) if signature_at is None else signature_at
    hole_start = at + len(b"/Contents ")
    hole_end = hole_start + ROOM * 2 + 2
    numbers = (0, hole_start, hole_end, len(pdf) - hole_end)
    placeholder = b"[0 " + b"0" * WIDTH + b" " + b"0" * WIDTH + b" " + b"0" * WIDTH + b"]"
    range_at = pdf.rfind(placeholder, 0, at)
    written = b"[" + b" ".join(b"%d" % numbers[0] if i == 0 else b"%0*d" % (WIDTH, n)
                                for i, n in enumerate(numbers)) + b"]"
    written = written.ljust(len(placeholder), b" ")
    pdf = pdf[:range_at] + written + pdf[range_at + len(placeholder):]
    covered = pdf[:hole_start] + pdf[hole_end:]
    Path(f"{work}/covered").write_bytes(covered)
    if attached_digest:
        # The old adbe.pkcs7.sha1 form: the signature holds a SHA-1 digest of the file and signs that. SHA-1 is the
        # point: the test file proves the app refuses this form rather than checking it.
        # nosemgrep: python.lang.security.insecure-hash-algorithms.insecure-hash-algorithm-sha1
        Path(f"{work}/covered").write_bytes(hashlib.sha1(covered).digest())
    arguments = ["cms", "-sign", "-binary", "-in", f"{work}/covered", "-signer", f"{work}/{signer}.pem",
                 "-inkey", f"{work}/{signer}.key", "-certfile", f"{work}/root.pem", "-md", "sha256",
                 "-cades", "-outform", "DER", "-out", f"{work}/signature"]
    if attached_digest:
        arguments.append("-nodetach")
    run(*arguments)
    signature = Path(f"{work}/signature").read_bytes()
    assert len(signature) <= ROOM, "a signature larger than the room left for it"
    digits = signature.hex().upper().encode().ljust(ROOM * 2, b"0")
    return pdf[:hole_start + 1] + digits + pdf[hole_end - 1:]


def letter(text):
    stream = b"BT /F1 14 Tf 72 720 Td (" + text + b") Tj ET"
    return b"<< /Length %d >>\nstream\n" % len(stream) + stream + b"\nendstream"


def document(subfilter=b"ETSI.CAdES.detached", text=b"A letter to be signed."):
    return objects_pdf([
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Annots [5 0 R]"
        b" /Resources << /Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> >> >>",
        letter(text),
        b"<< /FT /Sig /Type /Annot /Subtype /Widget /Rect [0 0 0 0] /F 132 /T (Signature1) /P 3 0 R /V 6 0 R >>",
        signature_object(subfilter),
    ])


def startxref(pdf):
    return int(pdf[pdf.rfind(b"startxref") + 9:].split()[0])


def main():
    work = tempfile.mkdtemp()
    try:
        make_signers(work)
        OUT.mkdir(parents=True, exist_ok=True)

        signed = fill(document(), work, "ann")
        (OUT / "pdf-signed.pdf").write_bytes(signed)

        (OUT / "pdf-unsigned.pdf").write_bytes(objects_pdf([
            b"<< /Type /Catalog /Pages 2 0 R >>", b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>", letter(b"Not signed."),
        ]))

        # A change inside what the signature covers: one letter of the text.
        changed = signed.replace(b"(A letter to be signed.)", b"(A letter to be signed!)")
        assert changed != signed
        (OUT / "pdf-changed.pdf").write_bytes(changed)

        # Signed, then added to: a new page content that shows other words, which the signature does not cover.
        added = objects_pdf([letter(b"Words added after signing.")], start=signed, first=4, previous=startxref(signed))
        (OUT / "pdf-added-after.pdf").write_bytes(added)

        # Signed by Ann, then by Bob in an update that covers Ann's revision too.
        second = objects_pdf([
            b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 8 0 R] /SigFlags 3 >> >>",
            b"<< /FT /Sig /Type /Annot /Subtype /Widget /Rect [0 0 0 0] /F 132 /T (Signature2) /P 3 0 R /V 9 0 R >>",
            signature_object(b"ETSI.CAdES.detached"),
        ], start=signed, first=7, previous=startxref(signed), root=7)
        (OUT / "pdf-two-signers.pdf").write_bytes(fill(second, work, "bob"))

        # The old form that signs a SHA-1 digest of the file rather than the file.
        (OUT / "pdf-sha1-digest.pdf").write_bytes(fill(document(b"adbe.pkcs7.sha1"), work, "ann", attached_digest=True))
    finally:
        shutil.rmtree(work)


if __name__ == "__main__":
    main()
