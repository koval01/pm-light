# Changelog

Every release and what it changed for the people who use it. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org).
A fixed vulnerability is always listed, with its advisory.

## [Unreleased]

### Added

- The journal in a window of its own, with a button that copies it, offered beside every error and before signing in,
  but not on the lock.
- Another DNS server than Quad9 can be chosen, in the settings and before signing in, for networks that block it:
  Cloudflare, Google, OpenDNS, one's own (DNS over HTTPS or plain) or the system's. Quad9 stays the default, the app
  never changes it by itself, and Proton's keys are checked whichever is used.

### Changed

- A sign-in that gets no answer says whether the DNS server, Proton or Tor was silent.
- The journal names the cause of a failed connection and, without Tor, takes each step towards a silent server again:
  the address, TCP and TLS.

### Fixed

- The bar beside a mail can be dragged with the mouse.
- When the connection breaks while a conversation opens, as Tor's may, the app no longer asks Proton for it as if it
  were a single message.
- A mail longer than 65,535 pixels no longer stands still while it scrolls.
- A mail wider than its pane is drawn smaller also when tables, flex boxes or inline blocks make it wide: such a
  newsletter lost its right side.

### Security

- `url` 2.5.9: a `blob:` URL nested thousands of times no longer overflows the stack in `Url::origin()`
  ([RUSTSEC-2026-0592](https://rustsec.org/advisories/RUSTSEC-2026-0592)). The app's own code never calls it.

## [0.1.0] - 2026-11-16

The first release. The builds are not signed by Apple or Microsoft, and the macOS one is not notarized.

### Added

- Signing in with SRP, a second factor and Proton's human verification, passed by a person on Proton's own page.
- Reading, searching and sorting mail by folders, labels and conversations; folders a page at a time or as one list.
- Writing, replying, forwarding, drafts, scheduled and undoable sending, password-protected and expiring mail.
- Attachments with a preview chosen by the file's bytes, printing with check codes and seals, and a picture of a
  whole mail to copy or share.
- Filters with a Sieve editor, blocked senders, unsubscribing, read receipts, snoozing, contacts and sessions.
- Tor, through Proton's onion site or an exit relay, with the circuit shown.
- An app password with Touch ID on macOS, mail kept on disk sealed, and a journal that holds nothing personal.
- English, Russian and German.

### Security

- Mail is cleaned in Rust before a webview with scripts off and no network shows it; remote images come only through
  Proton's proxy, when asked for. Every connection of the app's pages goes to a door that closes it, so a clicked link
  reaches nothing until the browser opens it: WebKit would otherwise connect to it early, around Tor.
- Only Proton's own TLS keys are accepted, names are looked up only through Quad9 over DoH, and redirects are refused.
- An hour of random use on macOS, Windows and Linux, with every connection traced on Linux, reaches only Proton and
  Quad9, or through Tor only Tor's relays and directories.

[Unreleased]: https://github.com/koval01/pm-light/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/koval01/pm-light/releases/tag/v0.1.0
