# Proofs on paper and in files

A part of PM Light that its releases leave out, and that anyone can build in. It does three things:

- **Codes on a printout.** Two more boxes in the print dialog: a check code beside the heading, which ties the sheet to
  a message in your account, and a seal, a last sheet of signed codes that holds the message itself.
- **Checking a printout.** A page in the settings, "Check a signature", reads those codes from a scan or pasted text and
  shows what was sealed, to lay beside the paper.
- **Checking a signed file.** The same page checks signatures made with X.509 certificates: a `.p7s` with its file, a
  `.p7m`, S/MIME mail, and the signatures inside a PDF.

What each of them proves, and what it does not, is in [SECURITY.md](SECURITY.md) under the known limits.

## Why it is off

Reading and sending mail needs none of it, and it is a good deal of code to trust: readers of pictures, codes, ASN.1 and
PDF, all of them fed by strangers, and the arithmetic for certificates. Without it the program has that much less to
attack and to audit, and nineteen crates fewer.

It is not a switch inside the program. The compiler never sees this part unless the feature is on: not its Rust, not its
crates, not its page in the settings, nor its words in any language. `scripts/left-out.py` reads the finished program
for its traces, in `scripts/check.sh` and in CI for every build that is released, and fails if it finds one.

## Turning it on

Build the app from source with the `proofs` feature:

```bash
cargo build --profile native --locked -p proton-mail-light --features proofs
```

The program is then `target/native/pm-light` (`pm-light.exe` on Windows). It shares its settings and session with the
released one, which forgets the two boxes of the print dialog when it saves the settings.

## For developers

The code is `core/src/proofs.rs` and what is beside it, `core/src/crypto/certified.rs`, `core/src/service/proofs.rs` and
`app/src/settings/print_check.rs`, with the page and its words in `app/ui/proofs`. `app/build.rs` compiles that folder
in as `@proofs`, or `app/ui/without_proofs`, the same files with nothing in them. `scripts/check.sh` lints and tests both builds, the fuzzers, the sanitizers and the
broken-code runs build it in, and `cargo deny` and `app/components/` cover its crates, marked there with a `p`.
`app/tests/structure.rs` fails if anything that makes a release turns it on.
