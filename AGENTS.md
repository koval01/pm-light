# PM Light

An unofficial desktop client for Proton Mail, called Proton Mail Light up to 0.2, all in Rust: the window is drawn by
Slint, and a system webview shows only what is HTML. Author: Yaroslav Koval (GitHub `koval01`). Released only as an app,
there is no browser release. The code is to be published at https://github.com/koval01/pm-light, and the app links
there.

The product and the docs always say that the client is unofficial and is not affiliated with Proton AG.

## AI

AI is welcome here and encouraged, and the project is built for working with it: this file and `CLAUDE.md` are its
instructions, and the checks below hold its work to the same bar as anyone's. Two things are never allowed: hiding it,
and using it without thought. `docs/DEVELOPMENT.md`, "AI", is the same rule for people.

- **Never hidden.** A commit that AI had any part in, however small (code, tests, documentation, a review that changed
  it, the commit message itself), names each model in a trailer of its own, such as
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. A pull request says so in its description and in its
  checklist. The trailer is never left out or taken away, and history is never rewritten to drop it. Unsure whether
  the part was large enough? It was.
- **Never in charge.** AI decides nothing by itself. The person decides what is done, how, and whether it is done at
  all; AI is their quick hands, not a stand-in for their head. It does what it is asked, asks when a choice is not
  its own, says so when it disagrees, and then follows the person. It never widens a task, never picks between
  approaches unasked, and never commits, pushes, merges, releases or publishes unless the person said so.
- **Never thoughtless.** Whoever commits answers for every line as if they wrote it alone: read, understood, and seen
  checked (`scripts/check.sh`, each test seen failing on broken code, the window looked at). Nothing is taken on
  trust: a claim is checked against the code or Proton's sources, and a cause is named only once it is confirmed.
- An agent working here keeps these rules itself: it signs every commit it had a part in, and says what it did and
  what it did not check.
- Where a place forbids AI-written work, as Flathub's policy on generative AI does for its manifests, it gets none.

## Language

Write anything in this project only in English: documentation, comments, error messages, logs, test text, commit
messages. Other languages exist only in the translation files (`app/lang`). `app/tests/english_only.rs` enforces this.

## Security comes first

Before speed and memory, though both matter greatly here. The ten rules are in `docs/DEVELOPMENT.md`, "Security comes
first", and bind every change: hostile input has limits, tests and a fuzz target; guarding code is tested for what it
refuses, and `scripts/mutants.sh` must find nothing it can change unnoticed; checks fail closed; no check is switched off.

## Tests are never too many

The project's philosophy, in `docs/DEVELOPMENT.md` under that name: everything is tested, every test is seen failing on
broken code, a bug found becomes a test before its fix, and no test is deleted or ignored to get a build through.

## Layout

- `core` (`proton-core`): everything that is not a window. HTTP, sign-in, keys, mail, MIME, HTML cleaning, composing,
  sending, the local store, the journal, printing, seals. The entry point is `service.rs`, with one file per area in
  `service/`. The mailbox lives in `view.rs`. Cryptography lives only in `crypto.rs`: key objects never leave that file.
- `app` (`proton-mail-light`): the window, tray, menu, Keychain, sync, notifications, files, links, `mailto:`, app lock,
  process protection (`protection.rs`), panic containment (`guard.rs`). Screens are in `app/ui`, preferences in
  `app/src/preferences.rs`.
- `vendor`: patched `softbuffer` and `i-slint-backend-winit`, each with a `PATCHED.md`.

## Systems

macOS and Windows are the targets, and Windows is supported in full. On Windows that means Windows 10 22H2 (build
19045, the last release of Windows 10) and Windows 11: nothing older is supported, so their APIs, and the WebView2
Runtime that comes with them, may be relied on. Linux is wanted, and may lag. There is no Windows machine here: Windows
is checked by `scripts/platforms.sh`, by CI, and later in a virtual machine.

## Only Rust

The product is built from machine code, and every line of it is Rust: never, anywhere and in no form, is the app
written in another language. Programs written in other languages may be used as dependencies and tools, and scripts
for side work around the product (checks, builds, bundling, attacks, drawing the logo) may be shell or Python. Nothing
the app itself runs may be: no JavaScript, TypeScript, Python or other interpreted code in it, and no Node or other
runtime in what ships.

Not yet true, and to be removed: the few lines of JavaScript the webviews get as strings from Rust (the editor's
reporting, fitting a mail to its pane, placing a printout, relaying Proton's check). None of them holds state, tokens,
keys or raw Proton responses.

A file holds one area. Tests live in `name/tests.rs` beside `name.rs`. When a file grows past a few hundred lines of
code, split it before adding to it. `docs/ARCHITECTURE.md` explains the choices.

## License

AGPL-3.0 (`LICENSE`) with additional terms under its section 7 (`NOTICE`): the author's name, the link to the
repository and a mark on changed versions stay. The About page shows them, read from those files at build time. After
any change to the dependencies run `scripts/components.py`: `app/tests/components.rs` fails until the list in
`app/components/` matches `Cargo.lock`. Every source file is under the same license.

## Words

`app/ui/say.slint` holds each interface text in English, by key. A new key goes into it and into both
`app/lang/{de,es,fr,ja,pt,ru}/LC_MESSAGES/proton-mail-light.po`, braces doubled where Rust fills a value in. `app/tests/words.rs`
fails on a missing or empty translation, placeholders that differ, and a key the code asks for that does not exist.

## Journal and failures

- `journal.rs` records what the app does through the `log` macros. Each record is sealed with a key from the Keychain,
  files last an hour, nothing outlives a day, and quitting erases them with the webviews' caches. A crash skips that on
  purpose: the record is what explains it.
- Never pass a journal macro an address, a subject, a file name, a token, a server's message or mail text. Use numbers,
  `error.kind()` and `journal::clean_path`. Panic messages stay out for the same reason, only the place is kept.
- The journal is detailed: a start with the version and system, folders, mail opened with its timing and counts, the
  editor, sending, previews, settings tabs, failed actions by a fixed word. `app/tests/journal_privacy.rs` reads every
  record in both crates and fails on anything of the person's or an error's own text.
- Boundaries are few and central: `guard::contain` for threads and native callbacks. A panic on a worker ends only its
  task and frees the window. One on the window's thread restarts the program, at most three times in a row.

## Commands

```bash
scripts/check.sh                                     # dependencies, lints, tests: before every build
scripts/bundle-macos.sh                              # check, build and bundle in target/native, signed
cargo run -p proton-mail-light                       # the app, built for debugging
scripts/platforms.sh                                 # Linux tests and lints, Windows lints, in Docker
scripts/attacks.sh                                   # hostile input, in Docker only
scripts/mutants.sh                                   # whether the tests notice guarding code broken, in Docker
```

`scripts/check.sh` runs `cargo deny` (`deny.toml`), clippy over everything with warnings as errors, and every test.
The lints are in the root `Cargo.toml`: clippy's pedantic and nursery groups whole, with four exceptions that say
why, and `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!`, indexing and string slicing that can fail, and
`process::exit` as errors outside tests. A cast goes through `app/src/numbers.rs` or `try_from`, never a bare `as`
that could lose a sign or digits. Never silence one to get a build through: an
exception carries `#[expect(..., reason = "...")]` at the one place it is needed, and only Slint's generated code is
fenced off whole. Before handing work over: `scripts/check.sh`, `scripts/platforms.sh`, and for anything in the
window, a look at the bundle running.

`.github/workflows/build.yml` does the same on Windows and Linux on every push to main and every pull request, and on
macOS when started by hand or for a release. It starts the app on each with `--check-picture`, which draws a made-up
mail through the system's web engine: read `started.png` and `picture.png` after a change that touches them. Minutes
on the private repository are few, macOS's count ten times: push seldom, several changes at once.
`security.yml` runs cargo-deny, gitleaks and zizmor; `codeql.yml`, `scorecard.yml` and dependency review wait for
the repository to be public. A release is a tag `v<version>` (`release.yml`). The protection of `main` is
`.github/rulesets/main.json`, which GitHub takes only from a public repository (or GitHub Pro): once public, apply it
with `gh api -X POST repos/koval01/pm-light/rulesets --input .github/rulesets/main.json`. Admins may bypass it.

## Checking

- Tests are never too many. Test everything: the normal path, the edges, hostile input and failure, and prove every
  new check by breaking the code and watching it fail.
- A test with the window or the network stubbed out says nothing about the real app. Behaviour where the window meets
  the core is checked by running a real build.
- First prove the check catches the error: put the bug back and see it fail.
- Every change to the window is looked at at its smallest size, 900 by 580, and at full screen.
- `app/tests/screens.rs` draws the main screens headless and compares them with `app/tests/screens/*.png`. A change
  meant to be seen is written with `UPDATE_SCREENS=1 cargo test -p proton-mail-light --test screens`, and the new
  pictures are looked at before they are committed. A failure leaves the picture and its difference in
  `target/screens/`. A new screen or mode gets a picture there.
- Mail and previews are drawn by WebKit on macOS, WebView2 on Windows and WebKitGTK on Linux.
- Do not name a cause until it is confirmed.

## Attacks

Hostile-input tests never run on the host. `scripts/attacks.sh` builds with network, then runs the tests marked
`#[ignore]` in a container with no network, a read-only file system, no capabilities, and memory, CPU and process
limits. `html/parsed_tests.rs` parses the cleaned mail with html5ever, twice, and reads its CSS with a CSS tokenizer.
Docker must be running. Only crafted input is used, never real malware. Tests named `live_` reach Proton and are
skipped there.

Threats, findings and known limits are in `docs/SECURITY.md`: update it with every security change.

## Test builds

A build pointed at a local server opens a real window on the maintainer's screen, and they may sign in to it. It must say
`TEST BUILD` on screen, and the maintainer is told before it starts. It never touches the real Keychain entries.

## Live checks

The maintainer allowed checks through the app's session. They live in `app/examples` and run with
`cargo run -p proton-mail-light --example <name>`:

- `live_check`: read-only, its output holds only numbers and statuses.
- `live_send`: sends mail, the recipient comes from `LIVE_SEND_TO`. Mail may be sent only to the address the maintainer
  named, and nowhere else.

Neither refreshes tokens (`forbid_token_refresh`) or changes the session, so a running app stays signed in. macOS asks
for Keychain access, and the maintainer confirms it. The address, tokens and mail content stay out of the repository and
the output.

## Known pitfalls

`docs/DEVELOPMENT.md`, "Known pitfalls", holds what the project learned the hard way: a crash, a race or a refusal
each, and how it is kept from coming back. Read the ones near a change before making it, and add one with every new
lesson.

## Rules for working with Proton

- The client introduces itself honestly: `x-pm-appversion: Other` and a `User-Agent` with its name and author. It does
  not pose as an official client: `web-mail@...` led to code 2028.
- CAPTCHA and human verification are passed only by a person, on Proton's own page. Protection is never bypassed.
- Check the protocol against Proton's sources (`gh search code`, `gh api`), not memory. The record is
  `docs/PROTOCOL.md`: update it with every new API call.
- Signing in to a real account, sending, and retrying a sign-in are done only by the maintainer. Do not read `.env.live`.
  After a sign-in error do not retry: failures can lock the account.
- No one's trademarks, Proton's included, in the app's name, logo, icons, look, file and bundle names, the site or a
  domain. Proton's name appears only to say what the app works with ("an unofficial client for Proton Mail"), always
  beside the line that it is not affiliated with Proton AG. No Proton logo, product icon, purple, fonts or artwork,
  and nothing that would let a person take the app for Proton's. A new name is checked first: TMview and USPTO for
  live marks on software (classes 9 and 42), then GitHub and crates.io.
- The internal names (`org.koval-dev.proton-mail-light`, the crates `proton-core` and `proton-mail-light`, the `.po`
  files) stay from before the rename: they hold the Keychain entry, folders and settings of installed copies. The
  program is `pm-light`, so its log targets are `pm_light::`, which `journal.rs` keeps beside `proton_`.

## Code and design

- Rust: edition 2024, the version is pinned in `rust-toolchain.toml`. The release profile matters: performance and
  memory come first, and every change to it needs a measurement.
- Interface text in en, ru and de: new keys go into `say.slint` and every language file.
- Strict flat design: no gradients or decorative shadows on buttons. The gradient logo stays. It is a plain envelope,
  blue and never Proton's purple, and it comes from `scripts/logo.sh`.
- In Rust logic, third-party file names, links and HTML are hostile input.
- No `unwrap` and no slicing of strings in Rust: clippy denies both, because a panic on mail is a crash someone else
  can trigger. Use `split_at_checked` or bytes.

## Status

`docs/UNCHECKED.md` lists what has not been seen working, and `docs/PARITY.md` what Proton's web client has that this
one lacks, with ideas beyond it. Take the next work from them. Refactoring goes in small commits; otherwise commit only
when asked, and never push unless asked.
