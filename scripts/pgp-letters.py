#!/usr/bin/env python3
"""Makes keys and mail with GnuPG, as a person outside Proton would send them. Run by scripts/pgp-letters.sh, in Docker.

The address keys are locked with the key secret Proton's example password gives (core/src/crypto/tests.rs, `PASSWORD`),
as Proton's older address keys are: the tests open them as the app opens an account's. Every other key is a sender's,
with no passphrase. Each letter is what Proton's server hands the app for mail from outside: the sender's OpenPGP
message to the address key, or, for inline PGP, the text that holds it.
"""

import os
import pathlib
import subprocess
import sys
import tempfile

# The key secret of Proton's example password: public, in Proton's test vectors, and no one's secret.
SECRET = "/rCVeRoVm24uu5/5Gl2GXEBVCDsHyKC"
OUT = pathlib.Path(sys.argv[1])
HOME = tempfile.mkdtemp()
TEXT = "A letter from GnuPG.\r\n"
NOTES = "Notes for Monday.\r\n"


def gpg(*args, data=None, passphrase="", time=None):
    command = ["gpg", "--homedir", HOME, "--batch", "--yes", "--quiet", "--pinentry-mode", "loopback",
               "--passphrase", passphrase, "--trust-model", "always"]
    if time:
        command += ["--faked-system-time", time]
    found = subprocess.run(command + list(args), input=data, capture_output=True, check=False)
    if found.returncode != 0:
        raise SystemExit(f"gpg {' '.join(args[:2])} failed: {found.stderr.decode(errors='replace')}")
    return found.stdout


def new_key(uid, kind, passphrase="", time=None, expires="0"):
    """A primary key that signs and a subkey that encrypts: Ed25519 and Cv25519, or RSA of `kind`'s size twice.
    Gives the fingerprint GnuPG reports in its `KEY_CREATED` status line."""
    signing, encrypting = ("ed25519", "cv25519") if kind == "ecc" else (kind, kind)
    status = gpg("--status-fd", "1", "--quick-gen-key", uid, signing, "sign", expires, passphrase=passphrase, time=time)
    created = [line.split()[-1] for line in status.decode().splitlines() if line.startswith("[GNUPG:] KEY_CREATED")]
    if len(created) != 1:
        raise SystemExit(f"no key made for {uid}")
    gpg("--quick-add-key", created[0], encrypting, "encr", expires, passphrase=passphrase, time=time)
    return created[0]


def write(name, data):
    (OUT / name).write_bytes(data if isinstance(data, bytes) else data.encode())


def mime(*parts, head=""):
    boundary = "letter"
    body = "".join(f"--{boundary}\r\n{part}\r\n" for part in parts)
    return f'Content-Type: multipart/mixed; boundary="{boundary}"{head}\r\n\r\n{body}--{boundary}--\r\n'


TEXT_PART = f"Content-Type: text/plain; charset=utf-8\r\n\r\n{TEXT}"
NOTES_PART = f'Content-Type: text/plain; name="notes.txt"\r\nContent-Disposition: attachment; filename="notes.txt"\r\n\r\n{NOTES}'
LETTER = mime(TEXT_PART, NOTES_PART)


def encrypt(to, data, signer=None, time=None):
    signing = ["--sign", "--local-user", signer] if signer else []
    return gpg("--armor", "--encrypt", "--recipient", to, *signing, data=data.encode(), time=time)


def main():
    # Made in 2019, so that mail signed by a key that held only in 2020 can still be sent to them.
    address = new_key("user@proton.me", "ecc", passphrase=SECRET, time="20190101T000000")
    address_rsa = new_key("rsa@proton.me", "rsa3072", passphrase=SECRET, time="20190101T000000")
    for name, key in [("address-ecc", address), ("address-rsa", address_rsa)]:
        write(f"{name}.asc", gpg("--armor", "--export-secret-keys", key, passphrase=SECRET))

    senders = {
        "sender-ecc": new_key("ecc@example.org", "ecc"),
        "sender-rsa2048": new_key("rsa2048@example.org", "rsa2048"),
        "sender-rsa4096": new_key("rsa4096@example.org", "rsa4096"),
        "stranger": new_key("stranger@example.org", "ecc"),
        # Made in 2020 and ran out a year later: what it signed in 2020 was signed while it held.
        "expired": new_key("expired@example.org", "ecc", time="20200101T000000", expires="1y"),
        "revoked": new_key("revoked@example.org", "ecc"),
    }
    sender = senders["sender-ecc"]

    write("signed-inside.pgp", encrypt(address, LETTER, sender))
    write("unsigned.pgp", encrypt(address, LETTER))
    write("stranger.pgp", encrypt(address, LETTER, senders["stranger"]))
    write("rsa-recipient.pgp", encrypt(address_rsa, LETTER, sender))
    write("rsa2048.pgp", encrypt(address, LETTER, senders["sender-rsa2048"]))
    write("rsa4096.pgp", encrypt(address, LETTER, senders["sender-rsa4096"]))
    write("expired.pgp", encrypt(address, LETTER, senders["expired"], time="20200601T000000"))
    write("revoked.pgp", encrypt(address, LETTER, senders["revoked"]))

    # Signed in MIME, as RFC 3156 has it and as some programs send it: the signature is a part of its own.
    def signed_in_mime(signer):
        signature = gpg("--armor", "--detach-sign", "--digest-algo", "sha256", "--local-user", signer,
                        data=LETTER.encode()).decode().replace("\n", "\r\n")
        return (
            'Content-Type: multipart/signed; micalg=pgp-sha256; protocol="application/pgp-signature"; boundary="sig"'
            f"\r\n\r\n--sig\r\n{LETTER}\r\n--sig\r\n"
            'Content-Type: application/pgp-signature; name="signature.asc"\r\n'
            'Content-Disposition: attachment; filename="signature.asc"\r\n\r\n'
            f"{signature}\r\n--sig--\r\n"
        )
    write("multipart-signed.pgp", encrypt(address, signed_in_mime(sender)))
    # Signed twice: the encrypted message by the sender, its MIME by someone else.
    write("signed-twice.pgp", encrypt(address, signed_in_mime(senders["stranger"]), sender))

    # The subject inside the encrypted part, where the outside shows only a placeholder.
    protected = mime(TEXT_PART, head='; protected-headers="v1"\r\nSubject: The plan for Monday')
    write("protected-subject.pgp", encrypt(address, protected, sender))

    # The sender's public key sent along, as a file.
    public = gpg("--armor", "--export", sender).decode().replace("\n", "\r\n")
    key_part = (f'Content-Type: application/pgp-keys; name="ecc.asc"\r\n'
                f'Content-Disposition: attachment; filename="ecc.asc"\r\n\r\n{public}')
    write("attached-key.pgp", encrypt(address, mime(TEXT_PART, key_part), sender))

    # Inline PGP: the armor is the text of a plain mail. Its lines end in LF, as git keeps text files.
    text = TEXT.replace("\r\n", "\n").encode()
    write("inline-encrypted.txt", gpg("--armor", "--encrypt", "--recipient", address, "--sign", "--local-user",
                                      sender, data=text))
    write("inline-signed.txt", gpg("--clearsign", "--local-user", sender, data=text))

    # Revoked once it had signed: the key that comes back from a key server says so. GnuPG keeps a revocation for
    # each key it makes, with a colon before the armor so that it is not imported by mistake.
    stored = pathlib.Path(HOME, "openpgp-revocs.d", f"{senders['revoked']}.rev").read_text()
    gpg("--import", data=stored.replace(":-----BEGIN", "-----BEGIN").encode())
    for name, key in senders.items():
        write(f"{name}.pub.asc", gpg("--armor", "--export", key))


if __name__ == "__main__":
    os.umask(0o022)
    main()
