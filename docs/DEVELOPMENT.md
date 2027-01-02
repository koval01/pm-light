# Developing PM Light

How the project is laid out, built and checked, and what it has learned the hard way.
[`CONTRIBUTING.md`](../CONTRIBUTING.md) is the short version for a first change.

## AI

The project is written with AI, openly, and is set up for it: [`AGENTS.md`](../AGENTS.md) holds an agent's
instructions, and `CLAUDE.md` points there. Use it as much as helps. Three rules hold without exception, for a person
and an agent alike:

- **Never hidden.** A commit that AI had any part in, however small (code, tests, documentation, a review that changed
  it, the commit message itself), names each model in a trailer of its own, such as
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. A pull request says so in its description and in its
  checklist. The trailer is never left out or taken away, and history is never rewritten to drop it. Unsure whether
  the part was large enough? It was.
- **Never in charge.** AI decides nothing by itself. The person decides what is done, how, and whether it is done at
  all; AI is their quick hands, not a stand-in for their head.
- **Never thoughtless.** Whoever commits answers for every line as if they wrote it alone: read, understood, and seen
  checked. Nothing is taken on trust: a claim is checked against the code or Proton's sources, and a cause is named
  only once it is confirmed.

Where a place forbids AI-written work, as Flathub's policy on generative AI does for its manifests, it gets none.

[`AGENTS.md`](../AGENTS.md), "AI", holds the full rules for an agent: it changes nothing without a yes, proposes before
it writes, and reports what it did not check. These hold for everyone, person or agent, with no "for now", no "later"
and no "good enough":

- **Libraries before own code.** For a problem others have solved (parsing, encodings, dates, compression, networking,
  cryptography, anything outside input reaches), use an established crate. A new dependency names its version, licence,
  last release and maintainers, passes `cargo deny` and OSV, and is agreed in the pull request. Writing our own in place
  of a known crate needs a reason written in the code. Security code is never ours: cryptography, TLS, certificate
  checks and parsers of hostile formats come from known crates. No git dependencies, unknown registries, yanked or
  pre-release versions. The one other registry is Proton's own, for its cryptography.
- **Dependencies.** No little-known or fresh crate, anywhere in the project, and in the security area least of all:
  1. A version is taken 14 days after it came out at the earliest; Dependabot waits as long. Only an update that brings
     fixes, CVE fixes among them, comes sooner, once a person has named it under `[fixes]` with what it fixes. A new
     feature or behaviour waits, whatever it is.
  2. A crate is a year old and was downloaded 100,000 times in 90 days, or comes from the repository of one that is.
  3. In the security area (cryptography, authentication, the network, parsers, encodings, compression, as crates.io
     files a crate), two years and 1,000,000 downloads, and a person has read the crate and named it in
     `dependencies.toml` under `[security]`. A new one fails until a person has.
  A crate under the numbers comes in only by a person's word, under `[accepted]` with where it comes from. Blitz is
  kept whatever its numbers: it carries much of our glue code and is critical. `scripts/dependencies.py` checks it,
  on every pull request and weekly (`dependencies.yml`), and what crates.io does not answer fails.
- **No check weakened.** No `#[ignore]`, `#[allow]`, `continue-on-error`, lowered threshold, skipped test,
  `--no-verify`, disabled CI job or bypassed branch rule to get green. A lint exception is
  `#[expect(..., reason = "...")]` at the one place it is needed. Every new reader of outside input has limits, tests of
  what it refuses, a fuzz target and a clean `scripts/mutants.sh`.
- **Simple and nothing extra.** The simplest code that does what was asked, with no layer, trait, generic, option or
  abstraction for a need that does not exist today. No stubs: no `todo!`, `unimplemented!`, placeholder values,
  made-up data, empty handlers or temporary code. No feature nobody asked for, no handling of a case that cannot
  happen, no comment that repeats the code.
- **Small parts.** One area per file, its tests in `name/tests.rs` beside it. A file past 300 lines, Rust or Slint, is
  split before anything is added (`app/tests/structure.rs` holds the older long ones, which may only shrink); a
  function past 60 lines is split unless it is one flat `match`.
- **Clean.** No dead code, unused dependency (`cargo-shear` passes), commented-out code, `dbg!`, debugging output, or
  `TODO` and `FIXME` in our code; the copies in `vendor` stay as they were published. Code no longer needed is removed
  or deprecated in its own pull request, not left to rot.

## Language

Write anything in this project only in English: documentation, comments, error messages, logs, test text, commit
messages. Other languages exist only in the translation files (`app/lang`). `app/tests/english_only.rs` enforces this.

## Security comes first

Little memory and speed are what the app is for, and security is what it may never pay for them with. Where the two
meet, security decides; a slower way that is safe is taken, then made fast. These hold for every change, whoever
writes it, and a release waits until all of them do:

1. **No check is switched off to get a build through.** An exception names what it lets pass, why that cannot be
   reached, and when it goes, in the file of the tool that asked. A known vulnerability with a fix is fixed before
   anything else is merged.
2. **What a stranger sends is hostile**: mail, names, links, files, and every answer of a server. New code that reads it
   has a limit on size, depth and time, a test for each limit, and a fuzz target in `fuzz/`.
3. **Code that guards something is tested from both sides**: what it lets in and what it refuses. Each test is seen
   failing on broken code, and `cargo-mutants` finds nothing it can change there unnoticed. The files are those
   `scripts/mutants.sh` names; a new one that guards something is added to it. A change no test can tell from the code
   is listed in `.cargo/mutants.toml`, with the reason.
4. **Secrets** (passwords, keys, tokens, decrypted mail) are in types that erase themselves, never in a log, an error, an
   argument, a file name or a URL, and on disk only sealed. They leave the process only for Proton.
5. **No new way out.** A new connection, process, file outside the app's folder, or page that may reach the network is
   listed in its test (`network_paths.rs`, `structure.rs`) and in `docs/SECURITY.md`, with who could abuse it. An
   address the app connects to is also in `docs/NETWORK.md`, by which people set their firewalls.
6. **It fails closed.** A check that cannot be made refuses. There is no fallback to something weaker, and no silent one.
7. **No `unsafe` of our own.** A call into the system goes through a known crate, whose `unsafe` thousands of
   programmers read and run; ours would be read by a few, and for Windows and Linux often without running it. Reading a
   block against its `Safety` comment does not rule out undefined behaviour, so an explained block is still a block to
   be rid of. Speed, memory and convenience are no reason for one. Where no crate does what is needed, it is done
   another way or left out; only the maintainer may decide otherwise, for one named block that keeps a protection.
   The core forbids `unsafe_code` and the app denies it, both outside their tests. What the app still has is a debt,
   listed in `app/tests/structure.rs` by file, count and what stands in the way: the total and every count only go
   down, and nothing is added. Until it goes, each block has a `Safety` comment that names every condition, and runs in
   a test or a check of CI on its own system, under a sanitizer where there is one (Linux and macOS).
8. **A dependency is an attacker's way in.** A new one needs a reason the standard library or what is already here cannot
   answer, no build script that was not read, and an owner who still answers. Less is better, with one exception:
   cryptography, network protocols and the reading of hostile formats come from established crates with public
   advisories, not from here, so that a flaw found anywhere is heard of and closed, and there is less of our own to
   audit. Ours are only the glue and the policy: which keys, hosts and algorithms are accepted, and what is refused.
9. **Every fixed vulnerability** leaves a test that fails without the fix, an entry in `docs/SECURITY.md`, and one in the
   changelog.
10. **A measurement of memory or speed** that would loosen any of these is no reason to loosen it.

## Tests are never too many

A test costs a few lines once. A bug that reaches a person costs their mail, their trust, or their account. So there is
no such thing as too many tests, only tests not yet written, and a change is not finished while something it does is
left unchecked:

1. **Everything is tested**: the normal path, every edge, every limit, hostile input, and every way it can fail. Code
   that "obviously works" is tested too: that is where a mistake stays longest.
2. **A test is proven before it is trusted.** Break the code, watch the test fail, put the code back. A test that has
   never failed has not shown that it can.
3. **A bug found is a test written**, before the fix, so that it cannot come back unnoticed.
4. **Stubs are not the app.** A test with the window or the network replaced says nothing about the real program;
   where the window meets the core, a real build is run and looked at.
5. **A test that is slow, flaky or in the way is made better, never deleted or ignored** to get a build through.
6. **A test reads as a sentence** that says what must hold, so that its failure says what broke.

## Layout

- `core` (`pm-light-core`): everything that is not a window. HTTP, sign-in, keys, mail, MIME, HTML cleaning, composing,
  sending, the local store, the journal, printing, seals. The entry point is `service.rs`, with one file per area in
  `service/`. The mailbox lives in `view.rs`. Cryptography lives only in `crypto.rs`: key objects never leave that file.
- `app` (`pm-light`): the window, tray, menu, Keychain, sync, notifications, files, links, `mailto:`, app lock,
  process protection (`protection.rs`), panic containment (`guard.rs`). Screens are in `app/ui`, preferences in
  `app/src/preferences.rs`.
- `vendor`: patched `softbuffer`, `i-slint-backend-winit`, `wry`, `blitz-dom` and `blitz-paint`, each with a `PATCHED.md`.

## Systems

macOS and Windows are the targets, and Windows is supported in full. On Windows that means Windows 10 22H2 (build
19045, the last release of Windows 10) and Windows 11: nothing older is supported, so their APIs, and the WebView2
Runtime that comes with them, may be relied on. Linux is wanted, and may lag. Windows is checked by
`scripts/platforms.sh` and by CI; the author has also run it on Windows 11 and on Windows 10 22H2.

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

`app/ui/say.slint` holds each interface text in English, by key. The words of the proofs are in
`app/ui/proofs/words.slint`, under the context `ProofWords`. A new key goes into one of the two and into
every `app/lang/{de,es,fr,ja,pt,ru}/LC_MESSAGES/pm-light.po`, braces doubled where Rust fills a value in. `app/tests/words.rs`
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
cargo run -p pm-light --features proofs               # with printed codes and the check of signatures (PROOFS.md)
scripts/check.sh                                     # dependencies, lints, tests: before every build
scripts/bundle-macos.sh                              # check, build and bundle in target/native, signed
cargo run -p pm-light                                # the app, built for debugging
scripts/platforms.sh                                 # Linux tests and lints, Windows lints, in Docker
scripts/attacks.sh                                   # hostile input, in Docker only
scripts/mutants.sh                                   # whether the tests notice guarding code broken, in Docker
python3 -I scripts/site.py                           # the site, in target/site; --check only reads its languages
```

`scripts/check.sh` runs `cargo deny` (`deny.toml`), clippy over everything with warnings as errors, and every test.
The lints are in the root `Cargo.toml`: clippy's pedantic and nursery groups whole, with four exceptions that say
why, and `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!`, indexing and string slicing that can fail, and
`process::exit` as errors outside tests. A cast goes through `app/src/numbers.rs` or `try_from`, never a bare `as`
that could lose a sign or digits. Never silence one to get a build through: an
exception carries `#[expect(..., reason = "...")]` at the one place it is needed, and only Slint's generated code is
fenced off whole. Before a change is pushed: `scripts/check.sh`, `scripts/platforms.sh`, and for anything in the
window, a look at the bundle running.

`.github/workflows/build.yml` does the same on macOS, Windows and Linux on every push to main and every pull request,
with the dependencies cached from main. On macOS and Windows, the slowest, `check.sh lints` and `check.sh tests`
run at the same time as two jobs, both required. Every system starts the debug build the tests made; the release profile, a quarter
of an hour of whole-program optimisation, is built only for a release. It starts the app on each with `--check-picture`, which draws a made-up mail through the system's web engine, and
`--check-window`, which maximises the window, makes it full screen and brings it back while CI photographs each: read
the `window-*.png`, `picture.png` and the screens after a change that touches them. `security.yml` runs cargo-deny, gitleaks and zizmor,
`codeql.yml` GitHub's code scanning, `scorecard.yml` the OpenSSF Scorecard, and pull requests get a dependency review.
Before a release, `scripts/ct-logs.py` renews the public Certificate Transparency logs that Key Transparency trusts
(`core/src/transparency/logs.json`), in a pull request of its own: the app stops trusting a list older than 70 days.
A release is a tag `v<version>` (`release.yml`). Once it is out, `virustotal.yml` hands its programs to VirusTotal with
the secret `VIRUSTOTAL_API_KEY` and puts the links into the release's notes. A failure there leaves the release as it is:
start it again by hand with the release's tag, which sends only what VirusTotal does not have.
`main` is protected by `.github/rulesets/main.json`, applied with
`gh api -X POST repos/koval01/pm-light/rulesets --input .github/rulesets/main.json`: changes come through pull
requests that pass these checks, and only an admin may bypass it.

The site, https://pm.koval-dev.org/, is written by `scripts/site.py` from `site/lang`, one file for each of the app's
languages, and has no script and asks no one else for anything. `/privacy/` there is the privacy policy: a change to
what the app sends, keeps or asks of anyone changes its words in every language, and its date. `site.yml` checks and
builds it on every pull request that touches it and publishes main's to Cloudflare Pages, the project `pm-light`. Only
that job holds the token, in the `cloudflare-pages` environment, which takes it from main alone; the token may edit
Cloudflare Pages and nothing else. `_headers` sets the page policy for Cloudflare and keeps the project's
`pm-light.pages.dev` address out of search. Each page shows the window in its own language, in pictures the app draws
headless into `site/shots/<language>/` from the made-up mail in `site/sample/<language>.json`: after a change to the
window, write them anew with `UPDATE_SITE=1 cargo test -p pm-light --test site_shots` and look at every one
before committing them.

## Checking

- Tests are never too many. Test everything: the normal path, the edges, hostile input and failure, and prove every
  new check by breaking the code and watching it fail.
- A test with the window or the network stubbed out says nothing about the real app. Behaviour where the window meets
  the core is checked by running a real build.
- First prove the check catches the error: put the bug back and see it fail.
- Every change to the window is looked at at its smallest size, 900 by 580, and at full screen.
- `app/tests/screens.rs` draws the main screens headless, from the smallest window to 4K and at one to two pixels to
  a point, and compares them with `app/tests/screens/*.png` on macOS; on Windows and Linux it writes them to
  `target/screens/`, which CI keeps. A change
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

`fuzz/` fuzzes the code that reads what strangers send: MIME, OpenPGP, HTML and CSS, links, attachments, pictures and
pasted codes. It is a workspace of its own and needs a nightly compiler: `cargo +nightly fuzz run <target>`. CI runs
every target for a minute on each push and for ten once a day (`.github/workflows/fuzz.yml`). A new parser of outside
input gets a target there.

The nightly compiler of the fuzzers and the sanitizers has a date, `NIGHTLY` in `fuzz.yml` and `sanitizers.yml`: a new
one may refuse a dependency, and then fails every pull request at once. To raise it, write a later date into both and
let their checks pass.

Threats, findings and known limits are in `docs/SECURITY.md`: update it with every security change.

## The account check

`.github/workflows/live.yml` opens the test account on macOS, Windows and Linux: `live_check` reads it, and the app,
started with `--check-account=<file>`, opens its inbox and draws its first mail through the system's web engine. It
uses a session of CI's own, handed over once with `scripts/live-session.sh` from a test build signed in to the test
account, and sends nothing. A first job renews that session's tokens and writes them back to GitHub through
`SESSION_WRITER`, a fine-grained token for this repository that may write its secrets
(`core/examples/renew_session.rs`): the session then never runs out between runs, and the jobs after it never refresh
it, or each system would rotate the tokens under the others. It never comes from the app itself, which the first
renewal would sign out, and the script refuses the app's identifier. It runs by hand only, and only from main: the environment `live-account`, which holds the session,
takes no other branch. Its log is public, with only numbers and fixed words. Its artifacts show the test account's
first mail, which holds nothing of worth, and the whole screen at each step of a tour of the window (`screen_tour.rs`):
every mail of the inbox, every folder, the search, a new letter, a reply and a forward, every settings page, the
smallest window, maximised and full screen, the looks and palettes, the reader below the list, compact rows, zoom, and
Russian and German. The app and `scripts/photograph-tour.sh` take turns through a file, so no picture is taken early.

Started with `letter` ticked, that workflow does one thing instead: `core/examples/live_sent.rs` sends one letter from
the test account to itself and asks Proton to save it, take a file for it, send it and delete it once more. The answers'
codes are what `service/sending.rs` tells a letter that went already by, and no source names all of them alike.

`live_tidy` keeps that account fit for the check: a Sieve filter sends to spam all mail not from Proton, and
`--import` fills the inbox with made-up letters through Proton's import call (`core/src/import.rs`), so the check
always has mail to open: a thread, a reply, a long letter, attachments, an inline picture, Cyrillic, remote images.

`.github/workflows/long-run.yml` drives the app for an hour on every system, by hand and weekly: the app at random by a
seed (`soak.rs`), and on Linux real clicks and keys at random places of its window as well. The window is also
minimised, put away, brought back and put over the whole screen, switches are turned, the other engine draws a mail, the
interface changes its language and the search builder and the print dialog open, now at a person's pace, now faster than
anyone clicks, and in rushes of forty through the mail and the folders. Two accounts are signed in, the second handed
over with `scripts/live-session.sh <identifier> second` from a test build of its own: one rests while the other is on
screen, and they take turns (`soak/accounts.rs`). The run fails when an account is lost, when a mail of one is listed in
the other, and when the one at rest is asked for more or less than its unread mail once a minute. It fails on a window
that stays dead for ten seconds, on a peak of memory far over the usual, on a processor kept busy in the two minutes the
app is left alone at the end (`soak/watch.rs`), on memory that keeps growing, on a flood of requests, with the pictures
of mail counted apart, and on requests repeated within a second (`scripts/soak-report.py`). A change the check refused
and the app asks for again is no repeat: the account never changed, so a conversation marked read stays unread, and the
app marks it again when it comes back to it. Every connection of the app and its webviews' processes is seen by the
system itself and judged (`scripts/connections.py`): by strace on Linux, directly and through Tor, by tcpdump on macOS,
which names the process of each packet, and by the kernel's own events on Windows (`scripts/system-watch.py`). RIPEstat and the
Tor Project, asked whose an address is, are asked again up to three times when they give no answer, and the run fails if
none comes. Mail stays kept on disk while the app is driven: turned off, that switch erases it, and each mail is then
asked for again. A click that turned it off is undone before the next action, and the run turns it off and on itself
once, at the end (`soak/actions/switches.rs`). A last
job puts every system side by side in one report on the run's page (`scripts/long-run-report.py`). The journal names
each action before it is taken. A crash in native code leaves no record of its own, and the app forbids a dump of its
memory: started by hand with the tracer `gdb`, the run on Linux has gdb attached as root in place of strace, which
writes the stack of a fatal signal, names and lines with no argument's value, to `crash.txt`, with the libraries' places
in memory and Ubuntu's symbols of GTK and GLib, the very builds installed, taken from Launchpad for the names inside
them. In every check, this one, the account check and its tour, the core refuses every request but a read, and the app
refuses what would wait on a person or leave the window (`checks.rs`): nothing of the account changes, whatever is
clicked.

## The systems check

`.github/workflows/systems.yml` drives the app on macOS 15 and 26, Apple Silicon and Intel, on Windows Server 2022 and
2025, and on Windows 11 for ARM, by hand, weekly and before a release. `scripts/system-check.py` moves the system's own
pointer and presses its keys, and looks at what the system shows: menus, windows, the count on the icon, the tray, a
second start, a `mailto:` link, notifications, dialogs, printing, both engines that draw a mail, the dark look, and
starting with the system. What differs between the two systems is in `scripts/system_check/`.

- The app is a debug build started with `--check-systems=<folder>` (`app/src/window_check/system_check.rs`): a made-up
  mailbox that says TEST BUILD. GitHub's fresh machines have no account, so nothing is sent: where one is saved, the app
  would sign in with it as at any start. The two talk through files in that folder. A release has none of it.
- The places the pointer goes to are written in `system_check.rs`, and a test clicks on each button among them: one that
  moves fails it, before the check presses beside it.
- Each step is judged by itself, and the run fails when one did. The report is on the run's page, the pictures are in
  its artifacts: look at them, a step knows only what it asked for.
- It takes the pointer and changes the system's settings, so it refuses to run anywhere but on GitHub's machines.
- GitHub has no Windows 10, no macOS 13 or 14, no fingerprint reader and no printer with paper.

## Test builds

A build pointed at a local server opens a real window, and someone may try to sign in to it. It must say `TEST BUILD` on
screen, and it never touches the real Keychain entries.

## Known pitfalls

- **A webview and a proxy's password.** WebView2 (Chromium) gives a SOCKS5 proxy no password and then opens nothing; an
  HTTP proxy's it asks the app for. WebKit on macOS and WebKitGTK give both theirs. So the door for Proton's page is an
  HTTP proxy (`tor/connect.rs`). WebView2 and WebKitGTK repeat a wrong password dozens of times.
- **A server's task and its connections.** Aborting the task that accepts connections leaves those it spawned running:
  the door for Proton's page closed, and what had come in by it went on over Tor. The connections belong to a `JoinSet`
  of that task (`tor/socks.rs`), and end with it. An `accept` that fails must wait before the next try, or a system out
  of files turns the loop into a busy one.
- **A new identifier.** Changed alone, it leaves every person signed out, with their mail and settings under a name
  nothing reads. `moving.rs` takes all of it over at the first start: every secret is read before the first change,
  none is deleted before its copy was read back, and the former folder of data goes last, as it is what says that
  something is left. macOS reads an entry to delete it, and so asks: the former journal's key is left there. The count
  of wrong app passwords goes before any session. macOS asks about each former secret, as the build that made it is
  another, asks anew whether the app may show notifications, and forgets a choice of it as the program for `mailto:`.
- **WebKitGTK's sandbox.** It is taken only before a context's first process, and an incognito webview's context is
  made inside wry, hence `vendor/wry/PATCHED.md`. Turned on later, or on a system that refuses it, WebKitGTK ends the
  program instead of answering with an error: `webviews/confined.rs` tries it first. It does not go together with
  Landlock, under which nothing may mount: WebKitGTK's sandbox then fails, and the program with it.
- **WebKitGTK's memory.** Its own limit for a page's process is the computer's memory, up to three gigabytes, and it
  frees nothing before a third of that. `webviews/contexts.rs` gives it 250 MB, looked at every second, through
  `vendor/wry/PATCHED.md`. The cache model for viewing documents (`CacheModel::DocumentViewer`), which reads like the
  remedy, held more in the same measurement: 785 MB against 521. A `WebContext` with a folder,
  kept after the last page, keeps WebKitGTK's network process alive (one without a folder does not): on Linux none is
  kept, and the picture check's `engine_left=0` holds it to that.
- **WebView2's print panel.** It is drawn inside the page that asks for it: in a webview out of sight it is out of sight
  too, and nothing fails. The page gets a window of its own (`print_view/window.rs`). With the page's scripts off nothing
  tells when the panel closes, so the person closes the window.
- **A hint over a button.** While a Slint `PopupWindow` is up, a click outside it goes to nothing below, whatever its
  `close-policy`: the button under the pointer is not pressed. A hint is a `Tooltip`, which lets the pointer through
  (`app/tests/hints.rs`).
- **The taskbar's picture on Windows.** The taskbar reads a window's big picture anew only when something else of the
  window changes, its title or its small picture. Both pictures are set together (`tray/unread.rs`).
- **Verification page.** Proton's `frame-ancestors` forbids an iframe, and that is respected. The page runs at the top of
  a native child webview (`verify.rs`) and reports only by navigating to `pm-light-verify://`. Navigation
  checks also see frames on macOS.
- **A refused refresh.** Only 400/401/422 on `/auth/v4/refresh` end a session, and only when repeated (`client/renewal.rs`).
  Everything else is a `Link`: the session stays, and the window is told how the connection stands.
- **A late answer about a session.** A request can be out for minutes, and the person may lock, sign out or sign in to
  another account meanwhile. So the session changes only in one step, if it is still the one asked about
  (`Client::replace`), a request is made again only for the account that asked, and an answer is kept only for that
  account. Looking first and writing after leaves a gap between the two.
- **Renewing tokens outlives its request.** Proton may take the old tokens back as it gives the new ones, so a request
  dropped midway, by a timeout or `abort`, would lose both. The renewal is a task of its own (`refresh_apart`).
- **DNS.** `core/src/dns.rs` asks one server per start: Quad9 over DoH, with its addresses built in, unless the person
  chose another in `dns_window.rs` (`dns/server.rs`: Cloudflare, Google, OpenDNS, their own, the system's). Quad9 speaks
  HTTP/2 only. Never add a fallback from one to another, to the system's resolver or to the usual trust store: the
  party attacking the connection could trigger it. Through Tor it is always Quad9, and the choice is not offered.
- **A network that blocks the app.** The journal names the cause of a failure in fixed words (`failure.rs`), and after
  one, on the direct way alone and once in five minutes, takes each step again: TCP to each address, then TLS
  (`probe.rs`). "TCP failed" is a closed address; "TLS was closed", "cut off" or "got no answer" after TCP connected is a
  firewall reading the server's name; "what came is not TLS" is a block page; "its issuer is not trusted" or "not one
  of Proton's" is someone in the middle. Of plain DNS, answers passed over mean that someone answers in its place.
- **TLS pins.** `core/src/tls.rs` accepts only Proton's keys. "Cannot reach Proton" on a working network may mean they
  changed: compare with `TrustedAPIPins` in proton-bridge, and check with `cargo test -p pm-light-core live_ -- --ignored`.
- **Printing by a web engine**, which is everything on Windows and elsewhere what Blitz refuses. `core/src/print.rs`
  builds the document, and a webview out of sight paginates it, each mail inside two nested shadow roots so that its
  `:host` rule reaches nothing else. WebKit ignores `@page size`, repeats neither `position: fixed` nor table headers on
  later sheets, and draws 1 CSS mm as 1.07 mm on paper. Never put a CSS filter on the whole document: it turns the text
  into a blurred picture. It also cuts a grid row in two at the end of a sheet, whatever `break-inside` says, so seal
  codes go in whole sheets of six. Check any change by printing through WebKit to a PDF and measuring it. A check code
  knows nothing of the paper: never word a result as if it did.
- **Letters in a PDF.** Blitz hands over shapes, not letters, and one shape may stand for several letters or several for
  one, as in Thai and Hindi. `page/pdf/fonts.rs` remembers which run of shapes stood for which text. Taking one shape for
  a whole group's text put extra letters into what was copied. krilla panics on a layer opened and not closed.
  It also never gives back the memory of a gradient that turns or repeats, so such a one is drawn in its middle colour.
- **Seals.** Only in a build with the `proofs` feature ([PROOFS.md](PROOFS.md)). `core/src/proofs/seal.rs` writes standard OpenPGP clear signatures, so that any tool can check them. Two decoders
  read a sheet, whole and block by block, because a code among its neighbours can be missed. Spare codes are
  Reed-Solomon over the text's parts. A signed line must not end in a space: GnuPG refuses the signature while our own
  library accepts it. Any change here is checked with GnuPG, from text read back off a printed page. `scan.rs` reads a
  sheet at several scales. Never name a state or claim ICAO or BSI conformity.
- **The lock asks what there is to lock, not what is on screen.** It once asked whether the account on screen was open,
  and never came while Proton was silent. `Accounts::lock` says itself whether there is a password's key to forget. What
  opens a window, a panel or a page first asks `auth::refuses`, and what is put into memory after waiting for Proton
  asks `Rest::still` under `saving`, or it lands in an app that was locked meanwhile.
- **A lock guard lives to the end of its statement.** `(self.view.lock().x, self.list_options(0))` took the same
  `parking_lot` lock twice and froze every start. Take values out in separate statements. `view_*` have tests in
  `service/tests.rs`, which fail by timeout.
- **Keychain prompts.** Every new unsigned build makes macOS ask again, and `restore` waits for that answer. That is the
  `session` stage on the splash. `Always allow` lasts for that build only, unless it is signed with an Apple
  Development certificate (`scripts/sign-local.sh`).
- **One `muda` in the program.** Slint links it on macOS whether or not a menu is used, and `tray-icon` must stay on the
  same version. Two versions register one Objective-C class, which corrupts memory: a crash in the release build, and no
  menu in any build. Slint's own default menu also has to be off (`with_default_menu_bar`), or it takes the bar back.
- **A window after `show`.** Slint realises it later, so a child webview or a sheet fails with `WindowHandleError`
  until `modal::after_show`. It also puts the window on screen after the first frame, which tears a sheet off its parent.
- **Editing keys in Slint fields.** Slint knows Copy and Paste by their letter, so they die on a Cyrillic layout. The macOS
  menu bar takes them and `menu::edit` hands them on, and `shortcuts.rs` does the same on Windows.
- **A webview fits only into a window of X11.** On a Wayland desktop winit took Wayland and `wry` refused the window, so
  nothing but a mail drawn by Blitz was shown; the Flatpak, which has no Wayland socket, hid it. `gtk_loop::start` lets
  GTK open X11 first, and `backend::pick` sends the window after it. GTK and the window on different displays end the app
  inside `wry`.
- **An X11 error of somebody else.** winit's handler hears every error of X11 in the program and keeps the last one for
  its own next call, which then fails: under XWayland without a graphics card, Mesa's `GLXBadWindow` on GTK's connection
  ended the app as it opened the next window. `gtk_loop::leave_errors_of_others` leaves winit only those of its own
  connection, by the hook winit has for it. `--check-window` makes such an error before it opens the menu.
- **Escape in a question on macOS.** The system gives the key to a button called "Cancel" alone, so in every other
  language nothing but the pointer said no. `rfd` cannot set it: `actions/question/escape.rs` finds the button once the
  question is up, by the system's queue, since the toolkit's timers stand still meanwhile.
- **`rfd` without a parent.** On macOS the alert then comes from another process, and the main thread waits behind it.
- **WebKit reduced to drawing.** `keep_to_drawing` must set its switches on a configuration before the webview exists:
  changed on a live page they do nothing or leave it blank. Drawing stays on WebKit's GPU path. Turning that off saved
  20 MB and left a mail a white sheet with no error unless `AcceleratedDrawingEnabled` went too. Do not save memory at the
  cost of smoothness: a steady window matters more than a smaller number. It also turns the media process off, so
  video and sound in the viewer take a plain webview.
- **Window frames on macOS.** `vendor/softbuffer` shows `IOSurface`s directly. A row must be a multiple of 64 bytes: at
  any other width the window is empty and nothing reports it, and most widths are such widths. So a buffer can be longer
  than `width * height`, and `vendor/i-slint-backend-winit` takes the row from its length. After touching either, check
  odd window widths, and that a worked window matches a whole repaint pixel for pixel.
- **A size for an `if`.** An element behind `if` gets its preferred size, not its parent's, and is centred. A mode that
  covers the window needs its `x`, `y`, `width` and `height` set.
- **Rows on a short page.** A layout with room to spare stretches what is in it, so a settings page on sample data can
  look right while a short real one falls apart. Lists of rows use `alignment: start`, and a control has a fixed height.
- **A window held in a thread local.** Copy its handle out before acting on it. Text set in a field runs that window's
  callbacks at once, and they reach for the same `RefCell`: paste in the palette crashed the app this way.
- **A Keychain entry of another build.** Reading it stops the start behind a system question, and every other Keychain
  call waits on it. The journal has an entry of its own for this reason.
- **The search field.** A Slint caret takes the colour of the text, and the coloured pieces need that text transparent, so
  the field draws its own caret. Spaces in the pieces are no-break ones, or a trailing one is not measured.
- **The application delegate.** `winit` panics if the delegate is not its own, so `incoming.rs` adds the two calls it
  needs to `winit`'s class. Check any change with `open -a` on the bundle: with a link while it runs, with a link as the
  start, and with no link for the Dock's reopen.
- **One copy at a time.** `single_instance.rs` hands a second start's arguments to the first copy and quits. A restart
  after a panic skips that check, or it would hand itself to the copy that is dying.
- **A field's line height.** A `TextInput` sets its lines closer than `Text`s stacked in a layout, and the difference adds
  up over a script. A layer that must match a field measures ten lines of a hidden field, as `CodeArea` does.
- **Sheets over sheets.** `moment_picker` opens over a composer or the search builder as readily as over the main window:
  it is given the window that asks, and `modal::fitted` is only for the main one.
- **A viewer for attachments.** It draws pictures and text in the window itself. For the rest `preview/engine.rs` serves
  one file over a protocol of its own, which seeking in a video needs (`Range`, status 206). On Windows the protocol is
  `http://attachment.preview`.
- **A row is not always a message.** In conversations `current_id` is a conversation's id, and `message()` cannot take it. What
  needs a message uses `open_message_id` or `message_of_row`. Where a conversation opens depends on what is unread, so it is
  asked before the row is marked read. Whether a row is a conversation is known only while it is in the view, so it is
  settled where the row is chosen (`row_opens`), a mail brought back is its message (`open_message_id`), not its row,
  and a mail that leaves the screen is let go (`let_go_of_mail`). Otherwise a conversation's id reaches Proton as a
  message's and is refused, which the long run counts.
- **The composer's editor.** Anything entering it goes through `html::for_editor`. A `<textarea>` drops the first newline
  of its text, so a plain letter is written with one more. The page tells the letter a moment after the last key, and a
  command of its keys comes at once: whatever it asks for goes through `ask`, which tells what was typed last first.
- **A draft is made before anything else can fail.** `save_draft` and `send_composed` write its id into the letter they
  are given, and the composer takes it over after a failure too: a try without it makes another draft, and Proton, which
  refuses to send one draft twice, would send both. Saving, sending, closing and throwing away take turns (`SAVING`):
  a save marks the letter as saved when it begins, so whoever looks without waiting is told wrong if it fails.
- **A failed send may have gone.** The answer can be lost on its way. Proton then refuses the draft with a code of its
  own (`Error::AlreadySent`), and only a letter equal to every try since is called sent (`saving::went_before`): one
  changed since did not go, and becomes a new draft.
- **Slint's compiler and the stack.** It walks the window's tree deep enough to overflow a 1 MB main thread, which is
  what Windows gives one: `build.rs` runs it on a thread with 64 MB. Reproduce on macOS with `ulimit -s 1024`.
- **Linux needs `libxkbcommon-x11`.** winit opens it at run time and panics without it, before any window: the app
  then restarts and dies again, with nothing on screen. `libxkbcommon-dev` does not bring it. `platforms.sh` starts the
  app under a virtual screen with the journal echoed, which showed it.
- **The tray icon's library may be missing.** `libappindicator-sys` opens it when the icon is made, and panics when it is
  not installed: a package that is only recommended ended the app at its start. `tray.rs` makes the icon inside
  `guard::contain_quietly`, and `scripts/linux-packages.sh` starts the app once without that library.
- **GTK on Linux.** Menus, the tray and webviews are GTK's, the window is winit's: `gtk_loop.rs` starts GTK before
  them and hands its events on every 16 ms. wry needs its `x11` feature for a webview in the window, or refuses every
  one. WebKitGTK's switch for page scripts also stops the app's calls into the page: `webviews::PageScriptsOff`.
  A hidden WebKitGTK page is never laid out, so the mail picture's page is shown past the window's edge.
- **A webview going on X11.** wry (0.54 to 0.57 alike) destroys its X11 window before the GTK widgets in it. The
  server takes their windows along, and GTK, destroying them again in its loop, gets a `BadWindow` on `DestroyWindow`
  and ends the program: a race, lost now and then, right after `the webview for the editor goes`. Closing the GTK window
  first did not help. `webviews::Held` lets a webview go inside GDK's own trap for X11 errors, runs GTK's loop inside
  it, and writes any refusal in the journal; every webview kept is one. A webview also goes before the window it sits
  in, which takes its children along the same way: fields go in the order they are written, and `main` lets every
  webview go before the main window. `app/tests/structure.rs` holds both. `GDK_SYNCHRONIZE=1` hides the race: check
  without it.
- **A clicked link connects by itself.** WebKit connects to a clicked link's address before the app's navigation
  handler has said no (`LinkPreconnect`, `HTMLAnchorElement::handleClick`); hovering and pressing do not. Every page of
  the app goes to the door to nowhere (`webviews::page`, `nowhere.rs`), and on macOS the switch is off too. wry on
  Linux shows the navigation handler no link that asks for a window of its own, and every link of a mail does:
  the mail view hands those to the browser in its new-window handler. `scripts/link-preconnect.py` shows WebKitGTK's
  part alone, and the long run presses a made-up link in the real app (`link_check.rs`).
- **A webview that does not grow on X11.** wry's `set_bounds` sizes the X11 window but not GTK's window inside it,
  which keeps the size the page was made at, and the page with it: a mail was laid out in a strip, a letter wide under
  Tor, and the rest stayed black. `webviews::place_at` gives the page itself the size too, measured by the long run's
  link check (`gtk_window_resize` did nothing) and holds it there whenever GTK lays the page out again, which a size given once
  did not survive; `app/tests/structure.rs` keeps every `set_bounds` there. The mail's
  page is also not made ahead of time until its pane has room (`mail_view::warm_up`).
  GTK gives a hidden widget no size at all: a page placed before it was shown stayed 200 by 200 in its corner, so it is
  given its size once more as it is shown.
- **A minimised window brought back.** Slint's `show` leaves a minimised window minimised, and on X11 never brought
  one back. Its copy of the minimised state lags behind the system's, since winit's X11 side reports no minimising by
  the window manager, so `set_minimized(false)` can change nothing and reach no one: the long run found the window
  minimised after two Minimises in a row, the system saying minimised and Slint not. `bring_back` asks winit itself,
  and `app/tests/structure.rs` keeps every other way out.
- **A window shown twice.** The first `show` of a window that is already on screen clears the redraw asked for before
  it (`set_visibility` in Slint's winit backend, 1.19.1), and as what changed stays marked as changed, nothing asks
  again. On macOS, which draws from a display link, the window then kept its old picture for good: after the first
  sign-out of a start, the mailbox, while the sign-in screen behind it took no click that showed. `bring_back::show`
  asks for the redraw after the `show`, and `app/tests/structure.rs` keeps every other `show` of the main window out.
- **A webview's icon on X11.** wry puts a webview in an X window of its own under a `GtkWindow`, which GDK knows as a
  foreign window. Made a toplevel, GTK gave it an icon again whenever its style's icon theme changed, and
  `gdk_window_update_icon` read the toplevel record a foreign window lacks: SIGSEGV inside `gtk_window_show`, as a mail
  or the editor opened. `vendor/wry` makes it a popup, which takes no icon. `--check-picture` gives the window an icon
  on purpose (`webviews::icon_again`), and an unpatched build ends there with 139.
- **A webview with no size on X11.** wry makes an X window of the size a webview is given, and X11 refuses one with no
  width or height: GTK then ends the program, with a `BadValue` on `CreateWindow` and no panic to contain. A layout
  not yet measured gives just that. Every webview takes its place from `webviews::area`, a pixel at least, which says
  in the journal which one had no room; `app/tests/structure.rs` keeps every other place from building one.
- **A build script runs on the building machine.** `cfg(windows)` in `build.rs` asks about that machine, not the one the
  program is for: read `CARGO_CFG_TARGET_OS`.
- **WebView2 and `with_html`.** `NavigateToString` takes 2 MB at most. Pages that can grow (a mail, the editor) come from
  `webviews::OnePage`, a protocol of the webview's own, on every system. Such a webview must be incognito: on Linux a
  shared context registers a protocol once, and a second webview would be refused.
- **The host of a page of our own.** On Windows wry makes such a page an http address. On Windows Server 2022 WebView2
  asked for `http://mailpage.page/1` over https, and the app took that for a link and opened it in Edge. The host is
  `localhost`, which browsers leave on http, and the page's https address is no link either.
- **What goes at the exit.** On macOS the menu's Quit never comes back to `main`: what the `thread_local!`s hold is
  dropped as the thread ends, in an order the app does not choose. A `Drop` that reads another of them then panics, and
  a panic starts the app again. wry's own does, for a webview. So every webview goes before, in `exiting`
  (`shortcuts.rs`), which every way out passes.
- **A webview's data folder.** Every webview is made through `webviews::page` or `webviews::proton`. Without a folder,
  WebView2 writes beside the program, which fails under Program Files.
- **Memory that is free and still counted.** A figure far above what the program holds is the allocator's, not a leak.
  Count what is live before looking for who holds it. A test of one part says little: the page alone took 48 MB where
  the app took 300, for the rest came from the threads that gather, seal and put pictures together.
- **A property nobody reads.** Slint works out a binding only when something reads it, so one out of sight keeps its old
  value, and a list in it stays alive. The splash's frames stayed that way: empty the list itself.
- **An engine's process that ends.** Ended in Task Manager or Activity Monitor, crashed or out of memory, it left a
  webview black until the app started again. `webviews::page` and `webviews::proton` take a `Keeper`, and
  `webviews/ends.rs` hears the end on each system (wry's web content handler on macOS, `ProcessFailed` by its kind on
  Windows, `web-process-terminated` on Linux) and tells the keeper, on the window's thread, to load the page again or
  make the webview again from what it holds. A page that ends it each time is given up after `MOST_TRIES`, with a plain
  line in its place. Printing and the mail picture may run twice, so each of their callbacks checks it belongs to the
  webview made last. `--check-picture` ends the engine in its second drawing, and CI requires the picture back.
- **Toasts are numbers.** Every number is named in `toasts.rs` and worded in `app.slint`; `tests/toasts.rs` holds them
  together. A folder that failed to save once said "Sender blocked".
- **Translations have a context.** Slint looks a text up by the component it is in. The same English in two components
  is two entries in each `.po` file. Every key of `say.slint` shares the context `Say`, so two keys with the same
  English share one translation: one with another meaning takes a context of its own, `@tr("key" => "text")`, and
  `app/tests/words.rs` lists the shared texts that do mean the same.
- **Tor and leaks.** The way to Proton is chosen once per start (`client::Way`); turning Tor on or off relaunches the
  app. Under Tor nothing is looked up locally (`dns::NoLookups`) and there is no fallback. A new way out of the program
  must be listed in `app/tests/network_paths.rs`, and a new page must forbid DNS prefetching. `live_tor_` tests reach
  the Tor network.
- **A release without the cache.** GitHub keeps 10 GB of caches and drops the ones least used first. The macOS build's
  is used only by releases, so it is the first to go, and without it the release builds of 0.5.0 ran out of their hour.
  A release gets two hours (`build.yml`); a push or a pull request keeps one.
- **A window's icons on Windows.** The taskbar's picture is apart from the title bar's, and the toolkit gives a new
  window at most the title bar's: set after the window was up, Windows showed its blank program for a second. Both are
  given before a window exists, in `backend.rs`. Its name in Task Manager is `FileDescription`, which `winresource`
  takes from the package's name unless told (`build.rs`).
- **Two counts of memory on Linux.** `/proc/<pid>/statm` and `VmRSS` are kept per thread and gathered late, so with
  threads at work they lag `smaps_rollup`, which walks the pages, by megabytes. A test comparing one with the other
  failed four runs in ten; figures compared with each other come from one reading of `smaps_rollup`.
- **The target folder.** Debug builds keep line tables only, and none for dependencies: with arti, full debug info
  grew `target` past 80 GB. Cargo also keeps every build of a crate, one for each change of dependencies or features:
  `scripts/prune-target.py`, at the end of `check.sh`, keeps the newest four of our own.
- **Proton registry.** The `proton-crypto-rs` crates come from Proton's registry, named in `.cargo/config.toml` and
  allowed in `deny.toml`. The crates of the same names on crates.io are published by someone outside Proton, and a
  commit of Proton's repository is left on no branch once Proton moves its last one on top again.
- **Sync.** The interval is 30 seconds, as in Proton's clients. Polling more often is not allowed. An account that is
  not on screen is asked for its counts alone, at most once a minute.
- **The desktop's portal on Linux.** `xdg-desktop-portal` names every caller by opening `/proc/<pid>/root`, and a
  process made not dumpable (`PR_SET_DUMPABLE`) has that folder owned by root: the portal then answers `AccessDenied`
  to everything, so the window stayed light on a dark desktop (issue 106), and file dialogs and starting with the
  system in Flatpak cannot work. The process stays dumpable on Linux; `protection/tests.rs` fails if it is not.

## Rules for working with Proton

- The client introduces itself honestly: `x-pm-appversion: Other` and a `User-Agent` with its name and author. It does
  not pose as an official client: `web-mail@...` led to code 2028.
- CAPTCHA and human verification are passed only by a person, on Proton's own page. Protection is never bypassed.
- Check the protocol against Proton's sources (`gh search code`, `gh api`), never from assumption. The record is
  `docs/PROTOCOL.md`: update it with every new API call.
- A failed sign-in is never retried by the app or by a script: failures can lock the account.
- No one's trademarks, Proton's included, in the app's name, logo, icons, look, file and bundle names, the site or a
  domain. Proton's name appears only to say what the app works with ("an unofficial client for Proton Mail"), always
  beside the line that it is not affiliated with Proton AG. No Proton logo, product icon, purple, fonts or artwork,
  and nothing that would let a person take the app for Proton's. A new name is checked first: TMview and USPTO for
  live marks on software (classes 9 and 42), then GitHub and crates.io.
- The identifier is `org.koval-dev.pm-light`: it names the Keychain entries, the folders, the door for a second start and
  the bundle. Up to 0.5 it was `org.koval-dev.proton-mail-light`, and `app/src/moving.rs` takes over what lies under it.
  A test build has an identifier of its own and must have a former one of its own too (`FORMER` there): else it takes
  the data of the app installed on that computer.

## Code and design

- Rust: edition 2024, the version is pinned in `rust-toolchain.toml`. The release profile matters: performance and
  memory come first, and every change to it needs a measurement.
- Interface text in seven languages: new keys go into `say.slint` and all six language files.
- Strict flat design: no gradients or decorative shadows on buttons. The gradient logo stays. It is a plain envelope,
  blue and never Proton's purple, and it comes from `scripts/logo.sh`.
- In Rust logic, third-party file names, links and HTML are hostile input.
- No `unwrap` and no slicing of strings in Rust: clippy denies both, because a panic on mail is a crash someone else
  can trigger. Use `split_at_checked` or bytes.
- One format, `rustfmt.toml`'s: `cargo fmt` before a commit, and `scripts/check.sh` fails on anything else.
- A lint is set aside only where it is wrong, with `#[expect]` and a reason, never `#[allow]`: rewrite the code
  first. What the app says goes to the journal; a program of `app/examples` writes its report to stdout itself.
- A Semgrep note on code that is safe on purpose is marked at that one place: the reason in a comment, then
  `// nosemgrep: <rule>` alone on the line right above the code, as Semgrep reads only that line. The program's
  arguments and its own path are read only through `app/src/program.rs`.
- `app/tests/structure.rs` holds the shape: tests in `name/tests.rs`, a `//!` line atop every file, at most 300 lines
  a file (the few longer ones may only shrink), `unsafe` only in the files listed there, as many blocks as listed and never more, and none in the core.
