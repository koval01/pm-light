# Architecture

How the app is built and why. The client is unofficial and not affiliated with Proton AG.

## Decisions

- macOS and Windows must work fully. Linux is wanted, and may lag.
- The window is drawn by [Slint](https://slint.dev), so it looks the same on every system and needs one codebase.
  It is used under the GNU GPL, version 3, which the app's own AGPL-3.0 may be combined with (section 13 of both).
- The app is under the AGPL-3.0 with additional terms in `NOTICE`. The About page shows the license, the author, the
  repository and every component with its version and license, read from the repository at build time.
- Everything is Rust. There is no JavaScript or TypeScript in the project and no Node in the build.
- HTML mail is drawn by [Blitz](https://github.com/DioxusLabs/blitz), an HTML and CSS engine in Rust without JavaScript,
  on a thread of its own inside the app (`core/src/page.rs`, `app/src/page_view.rs`). A mail past its limits is shown as
  plain text. `docs/BLITZ.md` has the study that led there: the pictures, the numbers and the limits it needs.
- A system webview draws the rest of what is HTML: the composer's editor, a preview of a PDF, a video, a sound or an SVG,
  Proton's verification page, the printouts Blitz does not make, and mail when the person chooses the system's engine in
  Settings. Each is a child webview of its own, and the program hands each the few lines of script it needs. A mail has
  scripts off; nothing in any of them reaches the program's state.
- With the system's engine chosen, the mail's webview starts with the list and stays, hidden and emptied between mails:
  WebKit takes about a second to start. A text mail never needs an engine.
- A webview whose engine's process ends comes back by itself, with what it showed: its owner keeps the content, and
  `webviews/ends.rs` tells it when to load the page again or make the webview again. A page that ends the engine each
  time is given up after a few tries.
- `core/src/page/pdf.rs` puts what Blitz paints onto the sheets of a PDF, through krilla, as letters, lines and pictures
  and never as one picture. `core/src/print/paper.rs` puts the headings, the mails and the marks on paper of a given
  size. `core/src/page/sheets.rs` says where the sheets begin: never within a line, and within a picture or a table's
  cell only when it is taller than a sheet. So macOS and Linux print without a web engine (`app/src/print_paper.rs`):
  on macOS a view of the app's own draws the sheets into the system's print panel and lays them out anew when another
  paper is chosen there, and on Linux the desktop's portal asks for the paper first and is then given the file, in
  memory. A webview prints what Blitz refuses, everything on Windows, and builds with codes on their printouts.

## Layout

```text
core/      pm-light-core: everything that is not a window. HTTP, sign-in, keys, mail, MIME, HTML cleaning,
           composing, sending, the local store, the journal, printing.
           proofs.rs: codes on printouts, scans and signed files, only in a build that asks for it (PROOFS.md).
app/       pm-light: the window, tray, menu, Keychain, sync, notifications, files, links, app lock.
app/ui/    Slint screens, icons, the logo, the dust.
app/lang/  translations of the interface, as gettext files.
vendor/    patched copies of softbuffer, i-slint-backend-winit, wry, blitz-dom and blitz-paint, see their PATCHED.md.
scripts/   checks, bundling and packing for each system, the logo, hostile-input runs in Docker.
docs/      this, the protocol, security, the network, package managers, and what has not been seen working yet.
fuzz/      fuzz targets for what strangers send, a workspace of its own.
packaging/ what the packages for Linux and Windows are made from.
site/      the texts and pictures of https://pm.koval-dev.org/.
```

| What the app needs             | Where it comes from                                    |
| ------------------------------ | ------------------------------------------------------ |
| Window                         | Slint with winit, software renderer                    |
| HTML mail                      | Blitz, painted on the processor, as tiles in the window |
| Webviews                       | `wry`, as child views of the window                    |
| Tray and menus                 | `tray-icon` and `muda`, one `muda` in the program      |
| Notifications, autostart       | `notify-rust`, `auto-launch` with `--hidden`           |
| `mailto:` and the Dock         | `incoming.rs`, by AppKit itself on macOS               |
| One copy at a time             | `single_instance.rs`, a local socket                   |
| Window size and place          | `window_place.rs`, in the preferences                  |
| Process protection             | `protection.rs`                                        |
| Packages                       | `scripts/bundle-macos.sh`, `pack-linux.sh` (`.deb`, `.rpm`), `pack-flatpak.sh`, `pack-msix.py`; `docs/STORES.md` |

## Words

`app/ui/say.slint` holds every text of the interface in English, by key, and Rust asks for text through it. The other
languages are `app/lang/{de,es,fr,ja,pt,ru}/LC_MESSAGES/pm-light.po`, which Slint compiles in. A new key goes into
`say.slint` and all six files. `app/tests/words.rs` fails on a text with no translation, an empty one, placeholders that
differ, and a key the code asks for that does not exist. `app/tests/english_only.rs` keeps every other file English.

## Measured on macOS

Footprint in MB, with the real core and the real mailbox, and mail drawn by the system's engine, as it was before Blitz.
With Blitz no WebKit process runs while mail is read; README.md, "Memory", has the figures of the long run.

|                               | App | WebKit | Total               |
| ----------------------------- | --- | ------ | ------------------- |
| Native, list with WebKit warm | 74  | 19     | 93                  |
| Native, an HTML mail open     | 69  | 36     | 105                 |

These are from the build that keeps WebKit running. The earlier, smaller figures flickered under load. The print panel
loads the system's printing code once, about 30 MB, and that stays until the app quits. A hidden window still holds its
frame, 54 MB in all.

What holds them down:

- **Stepping through mail** opens only where the keys stop: `step_to` in `view.rs`.
- **A steady window comes first.** With the system's engine, `keep_to_drawing` in `mail_view.rs` turns off what a mail
  does not need and keeps nothing on disk, and drawing stays on WebKit's GPU path.
- **A mail opens from what is at hand.** It goes on screen first, whole and already fitted. Its logo and the check of
  its pictures follow. The mails on either side are read ahead, and everything is kept sealed on disk: the mail, its
  files, its pictures and what Proton said about them.
- **A read goes once.** Opening a mail, reading ahead and drawing it can ask for the same conversation in the same
  moment. The first read goes and the others wait for its answer (`client/together.rs`); any change, and a change of
  session, makes later reads go on their own. The long run counts a read repeated within a second.
- **The window's frames.** Two surfaces are taken in turn and only what changed is drawn: `softbuffer` made a new one
  for every frame and repainted the window whole. See `vendor/softbuffer/PATCHED.md`.
- **Memory is returned every 10 s**, from the program's heap and the system's. Steadiness comes first.
- **The allocator** is jemalloc on macOS and Linux, set to give back at once what is freed and to share one arena
  (`.cargo/config.toml`), and mimalloc on Windows. With mimalloc a quick run through the list showed 300 MB on
  macOS while the program needed 10 to 35: it keeps blocks of one size in pages of 4 MB, for each thread. The same run
  stays under 90 MB with jemalloc. On Linux, mails of photographs left 190 MB with mimalloc and 9 to 25 with
  jemalloc. `app/tests/memory_held.rs` opens mails of photographs on the threads the app has and
  holds them to a limit.

The footer shows the RAM the app takes, its web engine's processes included (`memory.rs`): on macOS the footprint Activity
Monitor shows, on Windows the private working set Task Manager shows, and on Linux the pages the app wrote and shares with
no one. In a Flatpak the engine's processes are not under the program, and the figure is the program's alone.

## Screens

Settings are a mode of the main window. A page is a list of rows that Rust puts together in `app/src/settings`, and
`app/ui/settings.slint` knows how to draw each kind, so a page costs nothing until its tab opens.

Hidden values sit under dust, like a spoiler in a chat. The loop is baked into tiles in `app/ui/dust` that join at their
edges, so a strip of any width is one tile repeated.

The logo is drawn from `app/ui/logo/source` by `scripts/logo.sh`, which also makes every app icon and the tray icon.

## Building and signing

`cargo build --profile native -p pm-light` builds the program, and `scripts/bundle-macos.sh` puts it into
`target/native/PM Light.app` and signs it. macOS takes the menu bar's name and the Dock icon from the bundle, so
a bare binary shows its file name and no icon.

`scripts/sign-local.sh` signs with an Apple Development certificate when there is one, and for no one otherwise, with
the hardened runtime either way. The
Keychain admits a program by its Team ID, or by the exact hash of the build when it has none, so a self-signed
certificate does not help: "Always allow" holds only for that one build. With a free Apple Development certificate it
holds across builds: checked with a rebuild that changed the code hash.

`scripts/check.sh` comes first in every build: `cargo deny`, clippy with the strict rules of the root `Cargo.toml`, and
every test. `scripts/platforms.sh` runs the Linux tests and the Linux and Windows lints in Docker, which catches code
that compiles only on macOS. `.github/workflows/build.yml` runs the checks, builds on macOS, Windows and Linux, starts
the app on each, and keeps a picture of its screen. `.github/workflows/codeql.yml` is GitHub's code
scanning.
