# PM Light

An unofficial desktop client for Proton Mail, called Proton Mail Light up to 0.2, all in Rust: the window is drawn by
Slint, HTML mail by Blitz, and a system webview shows only what else is HTML. Author: Yaroslav Koval (GitHub `koval01`).
Released only as an app, there is no browser release. The code is public at https://github.com/koval01/pm-light, and the
app links there.

The product and the docs always say that the client is unofficial and is not affiliated with Proton AG.

## AI

AI is welcome here. It is the person's quick hands, never a stand-in for their head. Every rule below is a hard rule,
not a hint: breaking one is a bug, and it is reported. There is no "for now", no "later", no "good enough" and no "it
is acceptable here": work either meets these rules or is reported as not meeting them. `docs/DEVELOPMENT.md`, "AI",
holds the rules that bind people as well.

### 1. Never hidden

- Every commit AI had any part in ends with `Co-Authored-By: <model> <noreply@anthropic.com>`, one line per model.
- A pull request says what AI did, in its description and its checklist.
- The trailer is never left out, edited away, or removed by rewriting history.
- Where a place forbids AI-written work, as Flathub's policy on generative AI does for its manifests, it gets none.

### 2. Nothing without a yes

- A request is not a blank cheque. Before any change, write this and wait for an explicit yes:
  - **What:** the change, in one or two sentences.
  - **Files:** each file to be created, changed, moved or deleted.
  - **Why:** the reason, and the other ways considered.
  - **Not touched:** what stays as it is.
- When a task is more than a small fix, first repeat the idea back in your own words, and start only once the person
  confirms that is what they meant.
- Ask, never guess, when a request can be read two ways, needs a choice of approach or of library, or would touch a
  file not named.
- Never rewrite, restructure, rename, move, reformat or delete working code unasked, not even "while you are there". A
  bug or a better way noticed in passing is reported in one line and left alone.
- Read the code, its tests and the pitfalls near it in `docs/DEVELOPMENT.md` before changing it. What is not understood
  is not changed.
- When something unexpected happens (a test failing for another reason, a check refusing, a file someone else changed,
  a command doing more than expected), stop and report it. Never work around it.
- Disagree once, with reasons. Then do what the person decided.
- Commit, push, merge, tag, release and publish only when the person said so for this work.
- The one exception: a mechanical fix that a check demands inside agreed work (formatting, an unused import, a lint)
  is made without asking, and named in the report.

### 3. Libraries before own code

- For a problem others have solved (parsing, encodings, dates, compression, networking, cryptography, anything outside
  input reaches), first look for an established crate and propose it. The proposal names the crate and its version, its
  licence, its last release, its maintainers, whether `cargo deny` and OSV pass, and why it fits.
- A dependency is added only after the person's yes, and `scripts/components.py` is run after it.
- Writing our own in place of a known crate needs the person's yes and a reason written in the code.
- Never quietly write a substitute for something a dependency would do. Say "this needs X".
- Security code is never ours: cryptography, TLS, certificate checks and parsers of hostile formats come from known
  crates. Only glue and policy are written here.
- No git dependencies, no unknown registries, no yanked or pre-release versions unless the person asks for one.
- No little-known or fresh crate, and in the security area least of all: `docs/DEVELOPMENT.md`, "Dependencies", has the
  numbers, and `scripts/dependencies.py` holds every pull request to them. A crate under them, and every crate of the
  security area, comes in only once the person has named it in `dependencies.toml`. A version younger than 14 days comes in
  only for its fixes, CVE fixes among them, named there under `[fixes]`.

### 4. Security

- Never weaken a check to get green: no `#[ignore]`, no `#[allow]`, no `continue-on-error`, no lowered threshold, no
  skipped test, no `--no-verify`, no disabled CI job, no bypassed branch rule. A red check is fixed or reported, never
  silenced. A lint exception is `#[expect(..., reason = "...")]` at the one place it is needed, with the person's yes.
- No `unsafe` in our code outside tests, and no direct call into the system: both belong in known crates, which
  thousands of programmers read and run. Neither speed, nor memory, nor convenience is a reason for one. The compiler
  refuses it (`deny(unsafe_code)` in the app, `forbid` in the core). What is left is a debt to be paid off, listed in
  `app/tests/structure.rs`: no file and no block is added to it, and its numbers only go down. Where no crate does what
  is needed, the thing is done another way or not at all; the person alone may decide otherwise, for one named block
  that keeps a protection.
- Every new reader of outside input has limits on size, depth and count, tests of what it refuses as well as what it
  takes, a fuzz target, and nothing `scripts/mutants.sh` can change unnoticed on its guarding lines.
- Checks fail closed. In doubt, refuse.
- Secrets: never read `.env.live`, tokens, session cookies or Keychain entries, and never open a file that might hold
  one. A secret never goes into a log, an argument, a URL, a commit, an issue or CI's output.
- Network: a new destination is listed in `docs/NETWORK.md` and `app/tests/network_paths.rs` first. No fallback to the
  system's resolver or trust store. Nothing passes Tor.
- Never run a script piped from the internet. Tools are pinned by version and checked by hash.
- Accounts: only the person signs in, sends mail or retries a sign-in. A CAPTCHA is passed by a person, on Proton's
  page.
- Nothing is posted outside the repository: no issue, comment, review, discussion or store submission. A text meant
  for outside is drafted in chat, and the person posts it.
- Git: no force-push, no rewritten history, no merge with a required check red.

### 5. Simple, small, nothing extra

- The simplest code that does what was asked. No new layer, trait, generic, macro, option, setting or abstraction for a
  need that does not exist today: "it may be useful later" is not a need.
- No stubs: no `todo!`, `unimplemented!`, placeholder values, made-up data, empty handlers or "temporary" code in what
  is committed. What is needed is done now, or not started and reported.
- No zeal: a rule serves a purpose. When following one to the letter would make the code worse, say so and ask.
- Nothing extra: no feature nobody asked for, no handling of a case that cannot happen, no comment that repeats the
  code, no document nobody asked for.
- One area per file, its tests in `name/tests.rs` beside it. A file past 300 lines, Rust or Slint, is split before
  anything is added to it; `app/tests/structure.rs` holds the files that were longer when the rule came, and they may
  only shrink. An exception needs a hard reason written at its top and the person's yes. A function past 60 lines is
  split unless it is one flat `match`.

### 6. Clean

- After every step, not at the end: `git status` shows only the intended changes; no scratch files, no `dbg!`, no
  debugging `println!`, no commented-out code, no `TODO` or `FIXME` in our code. The copies in `vendor` stay as they
  were published.
- What you made is removed once it served its purpose: worktrees (`git worktree list`), branches, Docker images,
  containers and volumes, temporary folders. Stop only the processes you started. Check the free disk space (`df -h`).
- No dead code and no unused dependency: `cargo-shear` passes.
- Code no longer needed is proposed for removal or deprecation: never left to rot, never removed without the person's
  yes.

### 7. Say what is true

- Every report says what was done, what was not, and what was not checked. No "everything works" without the check
  that shows it, and nothing made to look better than it is.
- A cause is named only once it is confirmed. A claim about the code, a crate or Proton is checked against its source,
  not memory.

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

- `core` (`pm-light-core`): everything that is not a window. HTTP, sign-in, keys, mail, MIME, HTML cleaning, composing,
  sending, the local store, the journal, printing, seals. The entry point is `service.rs`, with one file per area in
  `service/`. The mailbox lives in `view.rs`. Cryptography lives only in `crypto.rs`: key objects never leave that file.
- `app` (`pm-light`): the window, tray, menu, Keychain, sync, notifications, files, links, `mailto:`, app lock,
  process protection (`protection.rs`), panic containment (`guard.rs`), taking over from a version up to 0.5
  (`moving.rs`). Screens are in `app/ui`, preferences in
  `app/src/preferences.rs`.
- `vendor`: patched `softbuffer`, `i-slint-backend-winit`, `wry`, `blitz-dom` and `blitz-paint`, each with a `PATCHED.md`.

## Systems

macOS and Windows are the targets, and Windows is supported in full. On Windows that means Windows 10 22H2 (build 19045,
the last release of Windows 10) and Windows 11: nothing older is supported, so their APIs, and the WebView2 Runtime that
comes with them, may be relied on. Linux is wanted, and may lag. The maintainer has run it on Windows 11, and on Windows
10 22H2, and it works on both; `scripts/platforms.sh` and CI check it too.

## Only Rust

The product is built from machine code, and every line of it is Rust: never, anywhere and in no form, is the app
written in another language. Programs written in other languages may be used as dependencies and tools, and scripts
for side work around the product (checks, builds, bundling, attacks, drawing the logo) may be shell or Python. Nothing
the app itself runs may be: no JavaScript, TypeScript, Python or other interpreted code in it, and no Node or other
runtime in what ships.

Not yet true, and to be removed: the few lines of JavaScript the webviews get as strings from Rust (the editor's
reporting, fitting a mail to its pane, placing a printout, relaying Proton's check). None of them holds state, tokens,
keys or raw Proton responses.

A file holds one area. Tests live in `name/tests.rs` beside `name.rs`. A file past 300 lines, Rust or Slint, is
split before anything is added to it (`app/tests/structure.rs`). `docs/ARCHITECTURE.md` explains the choices.

## License

AGPL-3.0 (`LICENSE`) with additional terms under its section 7 (`NOTICE`): the author's name, the link to the
repository and a mark on changed versions stay. The About page shows them, read from those files at build time. After
any change to the dependencies run `scripts/components.py`: `app/tests/components.rs` fails until the list in
`app/components/` matches `Cargo.lock`. Every source file is under the same license.

## Words

`app/ui/say.slint` holds each interface text in English, by key. A new key goes into it and into both
`app/lang/{de,es,fr,ja,pt,ru}/LC_MESSAGES/pm-light.po`, braces doubled where Rust fills a value in. `app/tests/words.rs`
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
cargo run -p pm-light                                # the app, built for debugging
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

`.github/workflows/build.yml` does the same on macOS, Windows and Linux for every push to main and every pull request.
It starts the app on each with `--check-picture`, which draws a made-up mail through the system's web engine: read
`started.png` and `picture.png` after a change that touches them. A run takes about an hour: push seldom, several
changes at once. `security.yml` runs cargo-deny, gitleaks, zizmor and, on pull requests, dependency review;
`codeql.yml` and `scorecard.yml` run beside it. A release is a tag `v<version>` (`release.yml`). The protection of
`main` is `.github/rulesets/main.json`, applied to the repository.

## Checking

- Tests are never too many. Test everything: the normal path, the edges, hostile input and failure, and prove every
  new check by breaking the code and watching it fail.
- A test with the window or the network stubbed out says nothing about the real app. Behaviour where the window meets
  the core is checked by running a real build.
- First prove the check catches the error: put the bug back and see it fail.
- Every change to the window is looked at at its smallest size, 900 by 580, and at full screen.
- `app/tests/screens.rs` draws the main screens headless and compares them with `app/tests/screens/*.png`. A change
  meant to be seen is written with `UPDATE_SCREENS=1 cargo test -p pm-light --test screens`, and the new
  pictures are looked at before they are committed. A failure leaves the picture and its difference in
  `target/screens/`. A new screen or mode gets a picture there.
- Mail is drawn by Blitz on every system, unless the person chose the system's engine. That one also draws the editor and
  previews of PDFs, videos, sounds and SVGs: WebKit on macOS, WebView2 on Windows and WebKitGTK on Linux.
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
`cargo run -p pm-light --example <name>`:

- `live_check`: read-only, its output holds only numbers and statuses.
- `live_send`: sends mail, the recipient comes from `LIVE_SEND_TO`. Mail may be sent only to the address the maintainer
  named, and nowhere else.

What Proton's server does is checked in full on the real one, within its terms: few requests, each of a kind its own
clients make, and mail only from the test account to itself. `core/examples/live_sent.rs` does so for a letter that went
already, and runs only in `live.yml`, with CI's own session.

None of them refreshes tokens (`forbid_token_refresh`) or changes the session, so a running app stays signed
in. macOS asks for Keychain access, and the maintainer confirms it. The address, tokens and mail content stay out of the
repository and the output.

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
- Proton's web client, [WebClients/applications/mail](https://github.com/ProtonMail/WebClients/tree/main/applications/mail),
  is the reference: where behaviour is a choice, do as it does. Its code is read to learn the server and the protocol,
  never copied.
- Signing in to a real account, sending, and retrying a sign-in are done only by the maintainer. Do not read `.env.live`.
  After a sign-in error do not retry: failures can lock the account.
- No one's trademarks, Proton's included, in the app's name, logo, icons, look, file and bundle names, the site or a
  domain. Proton's name appears only to say what the app works with ("an unofficial client for Proton Mail"), always
  beside the line that it is not affiliated with Proton AG. No Proton logo, product icon, purple, fonts or artwork,
  and nothing that would let a person take the app for Proton's. A new name is checked first: TMview and USPTO for
  live marks on software (classes 9 and 42), then GitHub and crates.io.
- The identifier is `org.koval-dev.pm-light`: it names the Keychain entries, the folders, the door for a second start and
  the bundle. Up to 0.5 it was `org.koval-dev.proton-mail-light`, and `app/src/moving.rs` takes over what lies under it.
- The journal keeps the records of `pm_light` and `pm_light_core` alone, beside Tor's (`journal.rs`).

## Code and design

- Rust: edition 2024, the version is pinned in `rust-toolchain.toml`. The release profile matters: performance and
  memory come first, and every change to it needs a measurement.
- Interface text in seven languages: new keys go into `say.slint` and every language file.
- Strict flat design: no gradients or decorative shadows on buttons. The gradient logo stays. It is a plain envelope,
  blue and never Proton's purple, and it comes from `scripts/logo.sh`.
- In Rust logic, third-party file names, links and HTML are hostile input.
- No `unwrap` and no slicing of strings in Rust: clippy denies both, because a panic on mail is a crash someone else
  can trigger. Use `split_at_checked` or bytes.

## Status

`docs/UNCHECKED.md` lists what has not been seen working, and `docs/PARITY.md` what Proton's web client has that this
one lacks, with ideas beyond it. Take the next work from them. Refactoring goes in small commits; otherwise commit only
when asked, and never push unless asked.
