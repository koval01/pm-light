# Security

What this client defends against, how, and what it does not. It records the findings of an audit and what changed since.

## Who the attackers are

| Attacker                              | What they control                                                     |
| ------------------------------------- | --------------------------------------------------------------------- |
| A stranger sending mail               | Everything in a message: HTML, CSS, headers, MIME, names, attachments |
| A person at the computer, app locked  | The keyboard and the lock screen                                      |
| A network, or a certificate authority | The connection, and possibly a valid certificate for proton.me        |
| Malware running as the user           | Files, and the process if the system allows it. Not defended, see end |

## Layers

- **Mail** is cleaned in Rust by an allowlist, then drawn by Blitz, an engine in Rust inside the app that has no
  JavaScript and is given nothing to load from but the pictures carried in the mail. It works on a thread of its own,
  and refuses a page over 40,000 elements, 512 levels deep or with more than a megabyte of text, which is then shown as
  plain text. When the person chooses the system's web engine instead, the mail is shown in a webview of its own with
  scripts off and a policy of `default-src 'none'` that lets in only those pictures. Each layer is meant to hold alone.
  The cleaner also keeps what engines read as numbers and colours within what browsers allow: a `colspan` of at most
  1,000 and a `rowspan` of at most 65,534, colour attributes in ASCII only, and four layers of shadow at most
  (`html/attributes.rs`, `html/css.rs`; a larger span and a two-byte colour made Blitz panic, a thousand shadows held it
  for half a minute).
  The text a mail's styles make is held to 500,000 bytes for a page, in Blitz itself.
- **A mail in a dark window** is drawn dark only when it sets no colour anywhere (`html/colours.rs`), so that nothing its
  sender wrote can vanish. The check knows what has no colour, and takes everything else, and all it cannot read, for a
  colour: such a mail stays on white. Pictures keep white under them, and "Show original" undoes it for the mail open.
- **The window** is drawn by Slint in this program. No web page holds the app's state, tokens or keys, and there is no
  bridge from a page to them.
- **The composer** edits in a webview of its own, whose one script carries a fresh nonce. It reports only the letter's
  text, focus and pastes, as plain messages that Rust reads, and what enters it is cleaned further by `for_editor`: no
  `<style>`, no `id`, `name` or foreign `class`, and the box contains whatever inline styles remain.
- **The connection** accepts only Proton's own keys, speaks TLS 1.3 alone, ignores proxies, and follows no redirects.
  Its keys are agreed with X25519 and ML-KEM together, which Proton's servers take: a recording of the traffic cannot
  be opened later by a quantum computer. The same is offered to the DNS server and to Tor's relays.
  No answer is read past 128 MiB, and no file past 512 MiB, counted after unpacking.
  A refused key is shown as a possible interception, not as a lost connection, and no fallback relaxes the check.
  Sign-in has a second layer: Proton's SRP modulus is verified, and the session is taken only after the server proves
  it knows the password's verifier, which a false server cannot do.
- **Passwords in the native window** pass through the toolkit's strings, which cannot be overwritten. They stay in the
  field while a step runs, are cleared when it ends, and elsewhere live in `Zeroizing` buffers.
- **A `mailto:` link** can come from any page and only fills in a letter for a person to read. Only recipients, subject
  and body are taken: `attach=` and the like are ignored, the body is escaped, a link over 64 KiB is refused, and a link
  that arrives while the app is locked waits until it is opened.
- **The subject inside an encrypted mail** is the sender's own words, like the one outside. It is read from the outer
  headers of the decrypted MIME only when the server's subject is "...", at most 998 characters, and shown on a line of
  its own with a lock, as Proton's web client shows it. It never takes the place of the subject in the list.
- **Seals, scans and signed files** are read only by a build with the `proofs` feature, which releases leave out
  ([PROOFS.md](PROOFS.md)). What follows on them is about such a build.
- **Signed files** (`proofs/signed.rs`, `crypto/certified.rs`): a `.p7s` with its file, a `.p7m` and S/MIME mail are read as
  CMS. A file over 64 MiB, more than 8 signers or 16 certificates, and BER nested deeper than 48 levels are refused
  before anything is checked; BER is rewritten as DER by a bounded reader of its own, so the strict parser sees only
  DER. SHA-1, MD5 and RSA under 2048 bits are refused rather than checked, and an algorithm not known is never called
  good. Signed attributes must name the content's type and digest exactly once, or the signature says nothing of the
  file. A signature that holds a copy of its content is checked against the file or the part of the mail beside it, not
  against that copy, which could be another letter than the one shown. Every name in a certificate is shown without control characters or marks that reorder text. The signatures
  in the tests are made by OpenSSL (`scripts/signed-fixtures.sh`), with keys made up for them alone.
- **Signed PDFs** (`proofs/signed/pdf.rs`): the PDF is not parsed. Each signature is found by its `/ByteRange`, which must
  start at the start of the file and end inside it, and the hole it leaves must be exactly one hexadecimal string, with
  nothing but zeros after the signature in it; anything else is a signature that cannot be read, shown as such. At most
  8 signatures, and twelve digits to a number. A signature that holds content of its own (a time stamp, or the old form
  that signs a SHA-1 digest) signs that rather than the file, and is not checked. The test files are written and signed
  by `scripts/signed-pdf-fixtures.py` with OpenSSL, and Poppler's `pdfsig` agrees with each answer.
- **Attachment previews** go by the file's bytes, never by what its sender says (`file_kind.rs`). A program is never shown,
  whatever its name, and a file whose bytes differ from its name says so. Text is drawn by the
  window as letters and nothing else. Pictures and thumbnails are decoded here by the `image` crate, memory-safe Rust
  on a worker, after their size was checked by the header: 16 MB and 50 million pixels at most. A video, a sound, a PDF
  and an SVG are left to a web engine's processes, not this program: sandboxed ones on macOS and Windows, and on Linux
  where the system allows it (below). They are served by a protocol of its own that has this one file and nothing else,
  with the type that was found, `nosniff` and a policy that loads only from itself. Scripts are off, no navigation
  leaves it, nothing is kept on disk, and the engine goes when the sheet closes. This is no virus scanner:
  a file that passes is only a file that was recognised, and saving it and opening it elsewhere is not protected by this.
- **Image metadata** leaves every picture sent when the account asks, attached, pasted into the text or carried over in a
  forward: all are cleaned where files are uploaded, by `image_metadata.rs`. It goes by the
  file's first bytes and cuts the file by allowlist: JPEG segments, PNG and WebP chunks, and anything after the end. A file
  it cannot parse goes as it is, so a broken picture may keep its metadata. HEIC is not handled, as in Proton's client.
- **Search patterns** run in the `regex` crate, which is linear in time, and are limited to 256 characters and 256 KiB
  compiled. A pattern is checked only against the rows of a page, and one step reads 1000 messages at most.
- **Recipient domains** are looked up the same way while a letter is written, to mark a domain that takes no mail. The DNS
  server in use sees that domain, and only that. A failed lookup marks nothing.
- **Names** are resolved by one server: Quad9 over DNS-over-HTTPS, unless the person chose another. The public ones,
  Quad9, Cloudflare, Google and OpenDNS, have their addresses built in, and each must chain to the roots of the
  authorities it uses, known by their keys. A false answer gains nothing against Proton's API: the key check above still has to pass.
  - The choice is the person's alone, made in a window that says what each server sees, and the app restarts for it.
    Nothing moves the app from one server to another: whoever attacks a connection could bring that about. A kept choice
    that does not read is Quad9.
  - **Their own server** is DNS over HTTPS, under any authority of Mozilla's and TLS 1.2 too, or plain DNS at an IP
    address. A server given by name is found by the system's resolver. Plain answers must match the question's random
    number, its name and its kind, on a socket connected to that server alone; a long one is asked for over TCP. The
    network can still read and change them.
  - **The system's resolver** gives addresses alone, so checks of domain records and of recipients' domains fail, and a
    failed lookup is never taken for an answer.
  - The journal says which kind of server is in use, and never the address of the person's own.
  - After a failure each step towards the server, and towards Proton, is taken again for the journal (`probe.rs`): TCP
    and a TLS handshake, under the same trust, with no request sent. It goes only where the app was going, once in five
    minutes, and never when the way is Tor. The journal gets fixed words, numbers and public addresses, and of an
    error only its kind and the system's code (`failure.rs`).
  - Through Tor the choice does not apply: nothing is looked up on this computer.
- **A mail in the webview**, when the system's engine is chosen, has scripts off, the policy above, a navigation filter,
  and a data store that is never written to disk. The few lines that fit its height and scroll it are run by the
  program, not by the page. Canvas, WebGPU, the page cache and the GPU process are off too, which also leaves less of
  WebKit to attack. The switches for those are private, so each is checked for and a system without them only uses more
  memory: the policy above does not depend on them.
- **A mail that ends its engine.** A hostile mail could crash the web engine's process, or run it out of memory, every
  time it is drawn. The app brings a page back by itself when the process behind it ends (`webviews/ends.rs`), so
  without a limit such a mail would start and end the engine again and again, holding the processor and filling the
  journal. A page is tried again at most `MOST_TRIES` times, two, while each end comes within `QUIET`, five minutes,
  of the one before; then it is given up, the webview goes, and the pane says in plain words that the mail cannot be
  shown. Opening it again tries afresh, one click at a time. The editor, previews, printouts, the mail picture and
  Proton's check have the same limit. The journal records an end by the webview's fixed word and the system's kind as
  a number, never anything the engine wrote, and a late report from a webview already replaced is let be.
- **The app's pages have no network.** A mail, the editor, previews and printouts get what they show over protocols of
  the app's own. WebKit still connected by itself to a clicked link's address, before the app said no to going there
  (`LinkPreconnect`), and that went around Tor and Quad9. Every connection of those pages now goes, as to a SOCKS
  proxy, to the door to nowhere (`nowhere.rs`), which closes it unread, so no name is looked up and nothing leaves;
  macOS takes such a proxy from version 14 on, and before it only `LinkPreconnect` off stands in the way. A link that
  asks for a window of its own goes to the browser's way out, as any other, and no window opens.
- **The account password in settings.** The way back into an account, the second factor and Sentinel ask for it. The
  person types it into a card on the page, it goes through SRP with `ServerProof` checked, and it is not kept: it is
  zeroed after the call and the field goes when the page is drawn again. The raised scope is dropped with
  `PUT /core/v4/users/lock` right after. A refusal is shown and never retried by itself. Changing the password or the
  keys stays on Proton's site, where a mistake cannot cost the mail. A secret for an authenticator app and recovery
  codes live in memory only until the page is left, and are not written to the journal.
- **Settings** go out through a closed table in `mapping/settings.rs`: a key and a value that are not in it never reach
  the server, whatever the window sends.
- **Pictures on disk.** A remote picture that was shown, and Proton's answer about its tracker, are sealed in the mail
  store with the mail. They follow the same switch and the same erasing.
- **Verification** runs Proton's page in a native webview with no access to the app's commands, a private data store,
  and no way to stay on a page outside proton.me. Its outcome counts only with the secret made for that page, which a
  frame of the captcha's hosts cannot know.
- **The lock** comes after the minutes chosen with no input, with the window out of focus, or with the machine asleep,
  whichever comes first (`autolock.rs`, `idle.rs`), whatever is on screen: also while the app waits for Proton. It is
  looked at on a thread of its own, which no request holds up. Until the password is typed, no menu, key or command opens
  anything over the lock (`auth/locked.rs`), and an account that was still opening puts nothing back. macOS and Windows count input anywhere; on Linux only what reaches
  the app's own window counts, so scrolling a mail alone may lock it early, never late.
- **The session** is in the Keychain, sealed with Argon2id and XChaCha20-Poly1305 when an app password is set. Wrong
  passwords cost a pause, then a freeze that survives a restart, counted for all accounts together. The key is plain Argon2id, version 0x13, 64 MiB, three
  passes and one lane: tests hold it to OpenSSL's output and open a session sealed by an older build, so an update of
  the crate cannot lock anyone out. It is deleted when Proton refuses it twice, 10 s
  apart, and not because Proton is away or struggling: then the app waits and keeps trying.
- **Touch ID** (`app/src/session/touch_id.rs`). The key that opens the session is sealed to a key made in the Mac's
  Secure Enclave, which never leaves the chip and works only for the fingers known when it was made. The keychain holds
  what the chip wrapped, of no use without the chip and the finger. Up to 0.6.1 the key itself lay there and only the
  program asked for the finger. The first unlock with the password after such a version changes the keys of the session
  and of the mail on disk for every account, erases that mail to be read again, and deletes the open key. A copy taken before opens
  that copy still: the secret of Proton's keys inside it changes only with the account's password.
- **Taking over from a version up to 0.5** (`moving.rs`): its secrets lay under the app's former name. Each is written
  under the present one, read back, and only then deleted there; the count of wrong app passwords goes before any
  session. A store that refuses leaves everything as it was. Starting anew after a refusal deletes the former session, so
  it opens nothing the app lock guards.
- **Several accounts** (`accounts.rs` and `service/resting.rs` in the core). Each has a `Service` of its own, with its own
  entry in the Keychain, folder of mail and keys, so what is meant for one cannot land in another. An account that is not
  on screen holds no mail and no keys in memory, only its tokens, its name and address, and its counts. One app password
  seals all of them, one added later from its first moment, and a lock empties them all. The entry that lists them holds
  random names only. One that cannot be read is never written over: no account is added then, so none is lost.
  In the window, everything asks for the account on screen at the moment it is used (`app/src/accounts.rs`), and what
  an account answers after another took the window is dropped. Every account takes the one way to Proton chosen at the
  start, through Tor or not, those added later too. The others are asked for their counts of unread mail, five
  of them once a minute, the pinned before those used last, and the rest once in ten, and once after a start for the settings those counts
  depend on: that needs no keys. With several accounts a notification also names the person's own address, which the
  lock screen may show.

- **Notifications** name the sender and the subject of new mail, as Proton's client does, and never its text. Proton can
  read both itself, so an account beside the one on screen is asked for them without its keys. The price: a locked screen
  may show them, and the system keeps the notifications it showed outside the app's encryption. A switch in Settings,
  Application, leaves only the number, and nothing is asked then. While the app is locked no mail is asked about at all.
  What a stranger wrote is made one short line with nothing invisible or reordering in it (`safety::shown_line`), and its
  tags are escaped on Linux, whose desktops read them in a notification. More than three letters at once, and mail that was
  only marked unread somewhere else, are told of by number.

- **The journal** holds what the app did, never who or what about: no addresses, subjects, file names, tokens, ids,
  server messages or panic messages. Each record is sealed with XChaCha20-Poly1305 under a random key in the Keychain,
  files are readable by the owner alone, and only the settings page of the window reads them. Nothing outlives a
  day: records older than that go at start, even without the key, and quitting erases everything.

- **Mail at rest.** Read mail and folder lists stay on disk for the next start, each file sealed on its own with
  XChaCha20-Poly1305. File names are keyed hashes and reveal nothing. The key sits inside the saved session, so an app
  password protects it as it protects the session, and a locked app holds no key. Signing out or turning the store off
  erases it. It trims itself to 256 MiB and 30 days. Unlike the journal, it survives quitting, because that is its
  purpose. In memory, 16 messages or 16 MiB stay ready, and settings answers are kept until a change or a sign-out.
  Spam, trash and drafts are never read ahead, and reading ahead marks nothing as read and loads nothing remote.
- **Contact data on screen.** The accounts' addresses, the sign-in log, recovery contacts and payment methods can each
  stay under moving dust until pointed at, against someone looking over a shoulder. It is not access control: they are
  in the window. The app asks once. Until the answer a first start shows the accounts' addresses and the sign-in log,
  and an updated app keeps everything covered; recovery contacts and payment methods show only by their own switch.
- **Tor**, when chosen, carries everything the app sends: Proton's API, Quad9 and Proton's verification page. It runs
  inside the program as the Tor Project's own arti, with vanguards for onion services, and keeps its guards between
  starts. The default route is Proton's onion site, `mail-api.protonmailrmez3lotccipshtkleegetolb73fuirgj7r4o4vfu7ozyd.onion`,
  so a connection never leaves Tor; its certificate is pinned with its issuer's key. The other route leaves at an exit
  for `mail-api.proton.me`, under Proton's own pins. What keeps anything from going around it:
  - The way to Proton is chosen once, before the first request, and never changed: turning Tor on or off starts the
    app again, so no request of the old way outlives the change. Until it is chosen, nothing goes out.
  - Under Tor, no name is looked up on this machine: every connection goes into Tor by name, and the resolver the
    HTTP clients carry refuses whatever reaches it. Quad9 goes into Tor by its built-in address.
  - If Tor cannot start, the app stays offline and says so. There is no fallback to a direct connection.
  - The door to Tor is a SOCKS5 server on the loopback interface, with a random password for each start. Proton and
    Quad9 have circuits of their own, as Tor's `IsolateSOCKSAuth` keeps them, and each may reach only its own hosts:
    Proton's names on port 443, Quad9's addresses.
  - The verification page has a door of its own, an HTTP proxy that knows `CONNECT` alone (`tor/connect.rs`, read by
    `hyper`), since WebView2 gives a SOCKS5 proxy no password. Its circuits are its own too, by a Tor client kept apart
    for it (`tor/circuits.rs`), and it reaches Proton's names on port 443 alone. Each opening of the page has a new random name and
    password, and without them nothing is let in. The webview gets them through wry (`vendor/wry/PATCHED.md`), never as
    an argument of a program, which others could read. The door belongs to the page (`tor/page_door.rs`): when the page
    goes, or could not be made, the door closes, and every connection that came in by it ends. macOS before 14 gives a
    webview no proxy, so under Tor the page does not open there, and the app offers it in the browser.
  - A door takes 128 connections at once, and waits a second when the system has none to give, so that another
    program cannot use up the app's files or a processor through it.
  - The client for Proton hands names to the door as names (`socks5h`), never as addresses it looked up itself. A
    test reads what the app's own HTTP client sends to a SOCKS server and fails if a name is resolved first.
  - New circuits cut every stream open through the door, and the HTTP clients let their kept-alive connections go:
    nothing goes on over a circuit the person asked to leave. A live test fails without the cut. A stream that was
    still being built over the old circuits is dropped and built over the new ones, and the window never shows a
    circuit that was given up (`tor/circuits.rs`).
  - Circuits follow Tor's own rule: new connections take new circuits after ten minutes, and nothing is rotated
    faster, which would only add relays to be chosen from. A circuit to Proton that stays slow is replaced: when the
    middle of the last five answers is over five seconds, Quad9 is asked over its own circuit, and if it answers
    within three, the circuit is to blame. Only Proton's connections get new circuits then: the verification page's
    go on. Nothing is asked outside Tor to tell the two apart.
  - Hostile input at the door (thousands of random and cut-short openings, names that are not text, a client that
    sends a byte and waits) is turned away in bounded time, in the attack run.
  - The verification page has WebRTC turned off, which could send UDP past any proxy.
  - Every page the app writes forbids DNS prefetching, by which an engine looks up the names of a page's links. This
    holds without Tor too, where it would have gone past Quad9.
  - Links open in the browser, outside Tor, only after the person agrees, each time.
  - Pictures from Gravatar are off unless the person turns them on, after a warning: Gravatar would learn, in coded
    form, the addresses of the people who write to them. Turned on, they come through Proton's image proxy, so
    Gravatar sees Proton and not this computer.
  - Remote pictures and logos come through Proton's image proxy over the same way: the sender sees Proton's server,
    and Proton sees Tor.
  - `app/tests/network_paths.rs` names every way out of the program and the one file it may live in. A new one fails
    the build until it is routed and listed.
- **A picture of a mail.** Copying a mail as a picture, or sharing it, takes it out of Proton's encryption: the
  person is told so once, before the first. It is drawn by Blitz, within the reader's limits, and its heading is a
  page of its own, which the mail's styles cannot reach. A mail Blitz refuses, or any mail when the system's engine is
  chosen, is drawn as printing draws it, in a webview out of sight with scripts off and a policy that lets in nothing
  but the document's own data. Remote pictures are in it only when the reader shows them. A shared picture is written as `mail.png`, a name that tells nothing of the mail, into the cache folder
  that quitting empties. Nothing of it goes to the journal but its size. `--check-picture=<file>`, for CI, draws a
  made-up mail the same way and writes it to that file; it puts it on the system's clipboard on Windows and Linux,
  and on a pasteboard of its own on macOS.
- **The repository.** Actions are pinned to commits, checkouts keep no credentials, and every workflow starts with
  read-only permissions. gitleaks reads every commit for secrets (one published test key is allowed by path, in
  `.gitleaks.toml`), zizmor reads the workflows, cargo-deny the dependencies, daily. Dependabot proposes updates weekly,
  each 14 days after its release. CodeQL reads the Rust and the workflows with both of its extended suites, the OpenSSF
  Scorecard rates how the repository is kept, pull requests get a dependency review, and secret scanning refuses a push
  that carries a secret. `main` takes changes only through pull requests that pass these checks, and cannot be deleted
  or force-pushed. With one maintainer no pull request can be approved by someone else, so approvals are not required
  and the maintainer may bypass the rules; both change once there is a second reviewer.
- **The test account's session in CI** lives in the environment `live-account`, which only runs from `main` may read.
  It is a session of CI's own, never the app's: a first job renews its tokens and writes them back through
  `SESSION_WRITER`, a fine-grained token for this repository alone that may write its secrets and environments, kept
  in the same environment. The program is built before either secret is in reach, so no build script of a dependency
  sees them, and the renewed session passes through a file of the runner's own that is deleted after. A run that
  took that token could change the repository's secrets and the environment's rules: what it holds is the test
  account, which holds nothing of worth.
- **The process.** Core dumps are off. On Windows a crash report leaves the heap out, and libraries are not loaded
  from a network share or a low-integrity folder, with the system's own preferred. The old ways by which Windows puts
  another program's library into this one (extension points) are closed, and where a variable by which WebView2 takes
  another engine or more arguments (`WEBVIEW2_*`) is set, the program starts again without it and this copy quits; where
  that start fails, none runs. CI names an engine that is not there and requires the picture still. On macOS a release build refuses debuggers (`PT_DENY_ATTACH`: the
  signature alone let one in where System Integrity Protection is off), and
  every build signed by `scripts/sign-local.sh` has the hardened runtime and library validation with no entitlement, certificate or not: macOS
  loads no library the environment names into it. CI starts the app with such a library and fails if it gets in. On Linux the
  process stays dumpable, so another program of the same account may read its memory where the system allows
  tracing (Yama's `ptrace_scope` 0): the desktop's portal refuses a process that is not, and the theme, file dialogs
  and starting with the system need it. A second start hands its link to the first copy over a local socket and quits: a message
  over 256 KiB is dropped, and only `mailto:` links are taken from it. The socket is the person's own
  (`single_instance.rs`). On macOS and Linux it lies in a folder no other account may enter: `XDG_RUNTIME_DIR`, the
  temporary folder macOS gives each account, or a folder of the app's own made for that person alone, and a folder
  anyone else may open is never used. On Windows the pipe's name carries the person's security identifier, a start
  hands over only to a pipe whose server runs as the same person, and other accounts may only read a pipe they did not
  make. The program's arguments are read in one place (`program.rs`), never its own name: they switch on the checks
  CI runs, under which the core refuses every request but a read, or carry a `mailto:` link.
- **WebKitGTK's sandbox.** On Linux the engine sandboxes the processes that draw pages only when asked, and up to 0.5.0
  the app did not ask: outside a Flatpak a mail's page process could read all the person could. Now every page's
  process sees the system's libraries and fonts and none of the person's files, and has no network of its own
  (`webviews/confined.rs`). WebKitGTK ends the whole program where the system refuses such a sandbox, so the app first
  tries one around a program that does nothing; where that fails, pages are drawn without it, and the journal and a note
  at each start say so. Ubuntu refuses it to every program without an AppArmor profile: the `.deb` brings one for
  `/usr/bin/pm-light` that allows user namespaces and changes nothing else, so the archive started by hand on Ubuntu has
  no sandbox. CI installs the `.deb` on Ubuntu, looks at the page processes' namespaces, and fails if they share the program's. The engine's
  network process stays outside, by WebKitGTK's choice, and so does the app itself.
- **The login item** starts the app from where it runs now, and is refused on macOS and Linux when a folder on the way
  to it may be written by anyone, as `/tmp` or `/Users/Shared`: another account could put its own program there once
  the app was gone.

## Interception

| Attack                                                 | What stops it                                      | Checked by                   |
| ------------------------------------------------------ | -------------------------------------------------- | ---------------------------- |
| A hacked or coerced authority issues a cert for Proton | The key must be one of Proton's three              | Rogue CA test, and live      |
| A local CA added by a company or malware               | The system's trust store is never read             | Roots are built into the app |
| Recording traffic for a quantum computer to open later  | X25519 with ML-KEM is offered first, on every connection | What the client says first is read in a test, and a live one sees Proton agree |
| Forcing TLS 1.2                                        | TLS 1.3 only                                       | A TLS 1.2 server test        |
| A proxy variable on the machine                        | Proxies are ignored                                | A proxy test                 |
| A false DNS answer for Proton                          | DNS over HTTPS, and the key check above regardless | False server test            |
| Someone posing as a public DNS service                 | Only its own authorities' roots are trusted for it | False server test, and live  |
| A made-up answer of plain DNS, when chosen             | Number, name and kind must match; then the key     | Made-up answers test         |
| Moving the app to a DNS server the network controls    | Only the person chooses; there is no fallback      | By design                    |
| A redirect to take the session's headers elsewhere     | Redirects are refused                              | A redirect test              |
| A false server at sign-in                              | SRP: the server must prove itself                  | Compared before any session  |

The journal records a refused certificate, and the app says so on screen instead of "no connection".

### Where the keys come from

All of them are in `core/src/tls.rs`, as the SHA-256 of a public key in Base64. A certificate may be renewed as often
as its owner likes, as Proton does every few months: while the key stays, so does the trust.

| What                                 | Source                                                                                   | How it was checked |
| ------------------------------------ | ---------------------------------------------------------------------------------------- | ------------------ |
| Proton's three keys, `PROTON_PINS`   | The source of Proton's own Bridge: `TrustedAPIPins` in `internal/dialer/dialer_pinning.go` of `ProtonMail/proton-bridge`, the part headed `proton.me`: the current key, the hot backup and the cold backup | The current one is the key `mail-api.proton.me` shows. The backups are in no use, so Bridge's word is all there is for them |
| Proton's onion site, `ONION_PINS`    | Proton publishes no list. They are the key the site itself showed through Tor, and the key of its issuer, DigiCert EV RSA CA G2 | The onion address is itself the key of the site's owner, so no one else could have answered there |
| Public DNS services, `*_ROOTS`       | The authorities each service uses, out of Mozilla's list of trusted roots, which the crate `webpki-roots` builds into the app, each named by the SHA-256 of its public key and not by the name it gives itself | The services' live certificates chain to them |

Proton does not say when it will change its keys. `.github/workflows/proton-keys.yml` compares the three with Bridge's
source and with the key in use, every day (`scripts/proton-keys.py`), and a difference fails the run, which reaches the
owner by mail. A key new in Bridge is the early warning. The onion site is not in that check.

When it fails: compare with Bridge's source by hand, in the browser, take its list into `PROTON_PINS`, see the live
tests pass (`cargo test -p pm-light-core live_ -- --ignored`), and make a release. Never take a key from a server's
answer alone, as someone in between could have given it, and never add a way to connect without the check: whoever is
in between would be the one to set it off.

## Checks

```bash
scripts/attacks.sh   # hostile input in Docker, with no network
```

`html/parsed_tests.rs` crosses known mutation-XSS shapes from `html/hostile_fragments.json` into 6000 messages. The
sanitizer cleans them in the container, then the result is parsed by html5ever, the HTML standard's algorithm in Rust,
written out and parsed again, because mutation attacks live in that second reading. Its CSS is read by a CSS tokenizer,
as an engine reads it. The test fails on any tag, attribute, handler, address or CSS the allowlist does not permit,
and two ordinary tests prove it catches each kind and leaves clean mail alone.

html5ever is not an engine: an engine's own parsing quirks are not covered.

`scripts/check.sh` runs before every build, locally and in CI: `cargo deny` for known vulnerabilities, yanked crates,
licenses and sources, then clippy with its pedantic and nursery groups and warnings as errors, then every test.
Clippy denies `unwrap`, `expect`,
`panic!`, `unreachable!`, indexing and string slicing that can fail, and `process::exit`, outside tests. Patterns
written into the code go through `pattern.rs`, which matches nothing rather than panicking, and a test compiles each.
GitHub's CodeQL scans the Rust code and the workflows on every push and weekly. Each finding below has a test that
fails on the old code.

Beside them, on every push and on a timetable, all in CI:

- **Advisories, every four hours.** `cargo deny` against RustSec, and OSV-Scanner against OSV, which joins RustSec
  with GitHub's advisories and others; both read `Cargo.lock`, and a new advisory fails the run, which GitHub mails
  to the owner. Advisories that cannot be fixed here are listed with their reasons in `deny.toml` and
  `osv-scanner.toml`. Many advisory feeds are sold to companies only: what reaches these open ones is known here
  within hours, and not before.
- **No little-known or fresh crate** (`scripts/dependencies.py`, `dependencies.toml`, on every pull request and
  weekly). A version is taken at 14 days at the earliest, sooner only for its fixes and by a person's name, a crate at a year and 100,000 downloads in 90 days or with a
  family that has them, and a crate of the security area at two years and 1,000,000, and only once a person has named
  it. What falls under the numbers comes in by a person's word, with where it comes from: today 38 crates, almost all
  of them Tor's through arti, and `reseeding_rng`, the generator of random numbers in Tor's cryptography, among them.
- **New versions at the sources, weekly** (`scripts/upstream.py`). Proton's cryptography is taken from its registry
  at one version, and some crates are patched in `vendor/`: a fix there may come with no advisory, as one to how
  signatures are read did in November 2026. Anything new that nobody has read yet fails the run.
- **Code that runs at build time.** A poisoned release strikes first in a build script or a procedural macro, before
  anyone names it. Only the crates in `deny.toml` may have a build script, and every program and script such code
  carries is pinned by its path and SHA-256, the Windows import libraries aside: one more, or one changed, stops the
  build until someone has read it.
- **Semgrep**, once a day and on every push, with its rules for Rust, security audits, secrets and GitHub Actions,
  as a second engine beside CodeQL. Its findings go to the Security tab. A note on code that is safe on purpose is
  marked where it stands, `// nosemgrep: <rule>` under the reason: the arguments and the program's own path are read
  in `program.rs` alone, `TMPDIR` only once it is found private, and `scripts/connections.py` asks only RIPEstat and
  Onionoo, over HTTPS, which its self-test proves. Every `unsafe` block was read against its `// Safety:` comment:
  three comments said more than was true and were corrected with the code, and each carries the mark below it. That
  reading was not enough for the maintainer, as it cannot rule undefined behaviour out: the blocks go, and known crates
  make the calls (`docs/DEVELOPMENT.md`, rule 7). 43 of 57 are left in the app, and the compiler refuses a new one. A
  marked finding still comes in Semgrep's SARIF, flagged as suppressed, and GitHub opened an alert for it anyway: the
  workflow leaves those out before the upload and says how many. Every rule still runs, so a block added later is an
  alert until someone reads it and marks it.
- **Sanitizers and Miri** (`sanitizers.yml`): AddressSanitizer over the core's tests with LeakSanitizer, and over the
  app's tests that strike its `unsafe` calls; Miri over the core's pure code; and `scripts/attacks.sh`, the hostile
  input above, sealed in a container.
- **Fuzzing** of what strangers send (`fuzz/`), a minute a target on every push and ten minutes daily: mail and its
  MIME, headers and HTML and CSS, its layout by the app's own engine, into pixels and onto a PDF, its printout, links,
  attachments, scans of printed sheets, search, Key Transparency's epochs, proofs and certificates, seal codes, signed
  files and S/MIME mail, DNS answers, what other programs send to the door to Tor, the sealed session and count of wrong passwords on disk, and OpenPGP: messages, the packets inside
  them, encrypted files, signatures and senders' keys. `pgp` also writes over letters made by GnuPG and fails if a
  signature is called good of another text. Where the code is not public, the targets reach it through the `fuzzing`
  feature of the core, which only the fuzz workspace turns on. The same feature makes a scan read at 1 million pixels
  instead of 9, and refuses a picture over 3,000 pixels across instead of 12,000: under the sanitizer the full sizes
  took over ten seconds and counted as a hang. The time at the full sizes is held in a release build by
  `scan::tests::hostile`, under 2.5 s.
- **Mutants** (`mutants.yml`, `scripts/mutants.sh`): cargo-mutants breaks the code that guards something, one place
  at a time, and fails if no test notices: TLS, the vault, Key Transparency, signed files, DNS and its servers, the door to Tor, file names and kinds,
  the HTML and CSS cleaners, `mailto:`, the mail store, the client's kept answers and connections, the app password and
  the settings guarded by the account password. It breaks the lines a pull request changes, and every line weekly. It
  finds tests that are missing, not vulnerabilities. Its first run over these files left 145 of 726 changes unnoticed;
  each now has a test, or a reason in `.cargo/mutants.toml` why no test can tell it from the code. Among them: a server
  that answered the password's proof wrongly was refused, but nothing proved it; a removal Proton refused could have
  been reported done; a picture too large to decode, a name only an extension, text called a picture, and a CSS
  string at the top level had no test at their edges.
- **The long run** (`long-run.yml`), an hour of random use of the real app on the test account: memory that keeps
  growing, the program's own or with its webviews', a flood of requests, repeated ones and requests for a mail that is
  not there fail it, and every connection the app and its webviews' processes make is seen by the system itself: strace
  on Linux, tcpdump with each packet's process on macOS, the kernel's events on Windows (`system-watch.py`, whose
  self-test proves its reading, and which first sees curl reach a known place, or the run fails as blind). Directly only
  Proton, Quad9 and, when turned on, Gravatar may be reached; through Tor only Tor's relays; and a lookup on port 53 is
  a leak either way, as is a name looked up through the system's resolver. On the machine itself only the app's own Tor door may be reached, a loopback port the trace shows
  one of the app's sockets holding; any other local port is another program. `connections.py --self-test` proves these
  rules on made-up traces in every check. Before the random use, a made-up mail that is one link is pressed by a real
  pointer on Linux, and nothing may reach the port it points at (`link_check.rs`); beside it, WebKitGTK alone is shown
  the same press (`scripts/link-preconnect.py`). A check changes nothing of the account: the core refuses every request
  but a read.

## Findings of the audit

All are fixed unless listed under [Known limits](#known-limits).

| Severity | Finding                                                                                                | Fix                                                     |
| -------- | ------------------------------------------------------------------------------------------------------ | ------------------------------------------------------- |
| High     | A clicked link in a mail made WebKit connect to its address before the app said no, around Tor and Quad9 (`LinkPreconnect`; found by the long run's trace on Linux) | The app's pages go to the door to nowhere; LinkPreconnect off on macOS; a link's window goes to the browser |
| High     | Removing a CSS comment rebuilt `</style>` and let markup out of the sanitizer                          | Comments become a space; `<` is escaped in style blocks |
| High     | Replying or forwarding put a mail's `<style>`, ids and classes into the app's own document             | `for_editor`, and containment on the editor             |
| High     | A header name with a Kelvin sign, or a type with a multi-byte character at byte 6, panicked on slicing | Checked cuts; clippy denies string slicing              |
| Medium   | `ht\ntps://`, `https:host` and similar images escaped the hold on remote images; CSP stopped the fetch | Addresses are read the way a browser reads them         |
| Medium   | A name like `a.exe.` or `a.e\u{202e}xe` passed the program check and was saved as `a.exe`              | The check judges the name that reaches the disk         |
| Medium   | A long attachment name was cut to 200 characters and could end on a dot: `<195 letters>.bat.<20 letters>` became `<195 letters>.bat.`, which has no extension to judge, and Windows saved it as a batch file with no warning | A cut name is trimmed again, and an extension is read past the dots and spaces Windows drops |
| Medium   | On Windows the program looked for libraries such as `dwmapi.dll` and `VCRUNTIME140.dll` in its own folder first, often Downloads: one a page placed there ran as the program started, before any protection of its own | The linker sends the loader to System32 for every library the program names, libraries asked for later come from there too, and the C runtime is linked in |
| Medium   | One picture of a mail, named in it thousands of times, was written out whole at each place: a small mail could fill the memory and end the app, even when only read ahead | A picture's place is marked while the mail is cleaned, and all of a mail's pictures together may take 64 MiB |
| Medium   | The signature a sender makes over each attachment was never checked: a file changed on its way opened and saved like any other | Checked with the sender's keys when a file is opened or saved, with a warning if it does not fit, and a picture that fails is not drawn in the mail |
| Medium   | A mail signed by a key that is none of the sender's known keys was called unknown, not invalid: a forged signature looked like one that could not be checked | Called invalid when the sender's keys are known, as Proton's web client does; unknown only with no key of theirs to check it by |
| Medium   | A mail signed in its MIME (`multipart/signed`, RFC 3156) was shown with no word on its signature, which was listed as a file `signature.asc`: a forged one looked like an unsigned mail | The signed part is checked with the sender's keys when the encrypted message carries no signature of its own, as Proton's web client does; only the mail as a whole, and a signature of at most 64 KiB |
| Medium   | A file whose signature did not fit it went on in a forwarded letter, where the person's own signature was made over it: whoever got it saw a good one | Left out of the letter, which says so; one that cannot be checked, or has no signature, goes on as before |
| Medium   | Redirects were followed with the session's headers                                                     | Redirects are refused                                   |
| Medium   | Any trusted certificate for proton.me was accepted                                                     | Proton's keys are pinned                                |
| Medium   | Secrets stayed in memory: passwords, and the key secret in saved sessions                              | `Zeroizing` on each path                                |
| Medium   | A token refresh landing during a lock could save the session unsealed, or bring it back into memory    | Secrets go first, and a refresh after a lock is dropped |
| Medium   | A token refresh still out while the person signed in to another account put the old account's tokens in the place of the new ones, and a second refusal of the old tokens could end the new session. A lock between two lines of code could be undone the same way (found by reading, in an outside review; never seen) | The session is replaced in one step, and only if it is still the one the answer is about |
| Low      | A request waiting out a rate limit or a token refresh was made again with whatever session was there by then, another account's included | It is given up if the account changed |
| Low      | A setting read for one account, answered after a change of account, was kept and could be shown in the next one | Kept only for the account that asked, and only if nothing was changed since |
| Low      | The proof of a completed human verification went with every request made during the sign-in, all to Proton | Only with the sign-in's own requests |
| Low      | A page that is not JSON, answered with status 200, counted as success for a change | An error |
| Medium   | On Windows, two mails opened in a row could send the mail view's earlier page to Edge, unasked         | The view's own pages never go out as links              |
| Low      | On Windows Server 2022 WebView2 asked for the mail view's page over https, and the app opened that address, which holds only the page's number, in Edge | The page's host is `localhost`, which stays on http, and its https address is no link either |
| Medium   | A file taken out of a letter after a save stayed in the draft at Proton, which the letter was then sent from | What the draft holds and the letter does not is deleted before sending, and a refused deletion stops it |
| Medium   | A letter to someone at Proton with no usable key went out as ordinary mail, and nothing said so        | It is not sent, unless that person turned encryption off |
| Medium   | The app password could be guessed without limit                                                        | A pause and persistent freezes                          |
| Medium   | The app locked only when its window lost focus or the machine slept: a window left in front stayed open however long no one was there | Time with no key, click or move of the pointer counts too, as the system counts it on macOS and Windows |
| Medium   | The app never locked by itself while the account on screen was not fully open, as when Proton did not answer after a switch or an unlock: the app password's key and the other accounts' tokens stayed in memory, and the way back to another account asked for no password | The lock comes whatever is on screen |
| Medium   | The command palette, by ⌘K or Ctrl K and from the menu, opened over the lock and led to the settings: whoever sat at a locked app could turn off the automatic lock, Tor or the covering of addresses. No mail could be read | Keys, menus, commands and the settings refuse while the app is locked |
| Medium   | An app locked while an account was opening put that account's keys, its addresses and the key of the mail on disk back into memory once Proton's answer came | An opening overtaken by a lock keeps nothing |
| Low      | The automatic lock was looked at between two requests to Proton, on the same thread: a request that hung held it up for as much as two minutes at a time, and a sleep during it did not count | A thread of its own |
| Low      | An account panel left open stayed over the lock, with the names and addresses of the accounts signed in, and so did the dialogs for printing and for a folder's name | They close with the mailbox |
| Low      | Each account counted wrong app passwords for itself while the app ran, so with several accounts there were more tries before the freeze | One count, read each time |
| Medium   | Remote desktop files, Excel add-ins, OneNote pages, ClickOnce, search connectors and others from Outlook's blocked list were saved with no warning | They are on the runnable list                           |
| Medium   | A frame from another host inside Proton's check could navigate to the app's report address and close the check or hand in a token of its own | Each report carries a secret only the top page's script holds |
| Medium   | A proxy in the environment was obeyed, which would have taken names away from Quad9                    | Proxies are ignored                                     |
| Medium   | Any 4xx to a token refresh, 429 and 409 among them, deleted the session; any error at startup did too  | Only 400/401/422 count, twice, 10 s apart               |
| Medium   | A 401 from the refresh itself waited for its own lock and hung every request for good                  | The refresh path never refreshes                        |
| Medium   | The socket a second start handed its link through was `/tmp/org.koval-dev.proton-mail-light.sock` on macOS and an abstract name on Linux, open to every account: another could take the name first, receive each link and keep the app from starting, or knock and hand it links (found from Semgrep's note on `temp_dir`, whose fallback never ran) | A folder only the person may enter; on Windows a pipe named for the person, served by the same person |
| Low      | Sleep did not count as being away, so a closed laptop with a focused window stayed unlocked            | Time asleep counts                                      |
| Low      | An attachment renamed in the save panel, `notes.txt` into `notes.command`, was saved with no warning   | The name chosen there is judged again                   |
| Low      | `COM0`, `LPT0`, `COM¹` to `LPT³`, `CONIN$`, `CONOUT$` and `con .txt` were not taken for the devices Windows reserves: a file of that name went to the device | Microsoft's whole list, read past spaces before the dot |
| Low      | Answers from Proton were read whole, however large, compressed or not                                  | 128 MiB for an answer and 512 MiB for a file, counted unpacked |
| Low      | A scan handed to the seal check was read at the size its file claimed: a GIF of thirty bytes opened as 46 million pixels and kept the readers busy for seconds, and a picture of the largest size let through ran out of a gigabyte (found by the fuzzer) | A picture is averaged down to 9 million pixels, an A4 sheet at 300 dpi, before it is read, and a PDF's pages are read one at a time |
| Low      | The attachment viewer let a page load any address that only began like its own origin                 | Compared up to the end of the origin                    |
| Low      | A mail over 4 MB cut inside a character showed as empty instead of as plain text                       | Cut at the character before                             |
| Low      | A login item could point into a folder anyone may write, where another account could place a program once the app was gone | Refused on macOS and Linux                  |
| Medium   | One long string in a mail's styles was copied for every element it fits, as `content` or as the mark of a list: a small mail could ask for gigabytes, and ended the app | The text styles make is held to 500,000 bytes for a page, where it is made (`vendor/blitz-dom`) |
| Low      | A mail of very many pictures held the thread that reads mail: each address was compared with all before it | Each address is looked up once |
| Low      | Switching accounts, or the app locking, in the moment the app password was set could leave the sessions kept for the accounts unsealed, or a key and tokens in the memory of a locked app | The others take the very lock that was set, wherever the person is by then, and are locked again if the app was locked meanwhile. A former change handed on late is refused, by an account added since as well |
| Low      | The door to Tor for Proton's check had no password: while the page was open, another program on this computer could use it to reach Proton's hosts over the page's circuits, and take up its connections | The door asks for a name and a password, new for each opening of the page |
| Low      | `prctl` got `int` where it reads `unsigned long`, and a private WebKit class was sent `key` without being asked whether it has one | The widths it reads; the class is asked, and the answer must be a string |
| Low      | A sender's logo in SVG could name picture files on this computer, which were then read and drawn, and could ask for a picture of any size (whether Proton lets such a logo through was not tried) | Logos are drawn with nothing to look files up with, at the size they are shown |
| Low      | The onion address's issuer was looked for among all the certificates sent, one that had signed nothing included | Only an issuer that signed the certificate counts |
| Low      | A file encrypted in a way Proton's packages have no name for was passed on as AES-256, and could not be opened by whoever got it | Refused (`crypto/session_key.rs`) |
| Low      | The buffer with a letter's or a file's key stayed in memory after it was sent | Wiped when dropped. The text of the request to Proton, which names the key when someone outside Proton gets the letter, is not |
| Low      | When the account's primary key did not open, another was called primary in its place | The primary key is known by its id |
| Low      | A sender's display name could add lines to a contact's vCard                                           | Line breaks are escaped, control characters dropped     |
| Low      | `CON` and other device names, invisible characters and padding survived in saved file names            | Handled, and a long name keeps its extension            |
| Low      | A link dialog showed `https://bank.example@evil.example/` with no hint of the real host                | The host comes first                                    |
| Low      | Network errors could carry a mail's image address into logs                                            | Errors drop the address                                 |

The runnable list also grew to cover macOS links and profiles, macros, scripts, and HTML files, which open in a browser
with no sanitizer in front of them.

## Known limits

- **A signature that is gone.** A file with no signature, or with one by a key that is not the sender's, opens with no
  warning: files from outside Proton have none, and a forwarded file may carry the signature of whoever made it. Whoever
  can take a signature away, Proton's server above all, is not noticed by this check.
- **`servo_arc` under Stacked Borrows.** Miri (`.github/workflows/sanitizers.yml`) finds `servo_arc` 0.4.3, which
  `lol_html`'s CSS selectors use when the mail is cleaned, writing through a reference made for zero bytes, which the
  older Stacked Borrows model forbids and Miri itself calls experimental. The check runs under Tree Borrows, the newer
  model. The code is not this app's, and has no newer version to take.
- **Page scripts on Linux.** Elsewhere a page's JavaScript is off entirely, and the app's own calls run in a world of
  their own. WebKitGTK's switch for that stops the app's calls too, so on Linux only the scripts of the markup are
  turned off, right after the webview is made. Until then, and always, the page's policy (`default-src 'none'`)
  forbids every script, and the mail has been cleaned of them.
- **Malware running as the user, an administrator, the kernel.** They can read process memory or the webview's. Core
  dumps are off and debuggers are refused where the system allows it, and that is all a client can do.
- **A finger can be forced.** Touch ID is held by the chip, but a hand can be held to the sensor and a password cannot be
  taken that way. The switch in the settings says so and advises the password alone for mail that must never be read.
- **Touch ID's key stands on an attribute Apple does not document** (`toid`, which CryptoKit uses too). Were it to go,
  Touch ID would stop opening the app, and the password would go on doing so.
- **The toolkit's strings cannot be wiped.** A password typed into a Slint field lives in its strings until they are
  freed. The mail's webview frees a mail when the engine chooses.
- **Password-protected mail** keeps its password as a plain string while sending.
- **Key trust is the server's word.** Recipient keys come from `/core/v4/keys/all`. They are compared with the list their
  owner signed, but the server gives that list too, and a difference is only noted in the journal. The check against
  Proton's Key Transparency is written (`core/src/transparency.rs`) and not in use yet: nothing asks for a proof.
- **A lost refresh reply.** If a lock or a dropped connection discards rotated tokens, Proton may refuse the old ones.
  The client cannot tell that from a revoked session, so the person signs in again, with an explanation.
- **The journal's reach.** Whoever can read the Keychain entry can read the journal. A file erased from an SSD can
  linger in free blocks, though only as ciphertext. A crash leaves the journal on disk until the next quit or a day, as
  does an app killed by force, because that record is what explains the failure.
- **A DNS service can go stale too.** If one moves to another certificate authority, or is blocked on a network, the
  client stays offline until the person chooses another server. That is the price of having no fallback.
- **The verification page** runs in the system's webview, which resolves names the system's way. Only that page does.
- **A signed file names no one by itself.** The app has no list of issuers to trust yet, so "intact" means only that
  the file is what the key in its certificate signed. Whose key that is, whether the certificate was revoked, and a
  qualified signature's status are not checked, and the page says so. The signing time is the signer's own clock.
- **A signed PDF can be added to.** A signature covers the file as it was then. Anything appended later, a new page,
  other words over the old ones or a form filled in, is outside it: the page says that something was added, not
  whether what was added changes what a reader sees. Time stamps and long-term validation data are not checked.
- **A seal cannot see paper.** It proves what the signer's address sealed, and shows it to compare. Text changed on the
  sheet leaves the codes intact, and only that comparison finds it. A sheet can be copied whole, seal included. The key
  comes from Proton, so a seal says "Proton lists this key for this address", and nothing about who owns the address.
  Scans and PDFs are hostile input, and two QR decoders read them on a worker. PDFs yield only their embedded pictures,
  with sizes bounded before anything is unpacked. It is not an ICAO or BSI visible digital seal, which need a state's certificate and code. Its format is standard
  OpenPGP, checked with GnuPG from a printed page.
- **The simple check code** only ties a sheet to a message in this account, and proves nothing to anyone outside it.
- **Pins can go stale.** If Proton retires all three keys, the client reports that it cannot reach Proton until an
  update. That is the price of the check, and Proton's Bridge pays it too. A daily check gives warning of it
  ([Where the keys come from](#where-the-keys-come-from)).
- **Printing** puts each cleaned mail inside two nested shadow roots of a webview out of sight, so a mail's styles reach
  only its own part of the printout. Without a web engine the heading and the mail are pages of their own, which keeps
  them as far apart. A print panel still open on macOS when the mailbox locks draws no mail from then on, though what
  it drew before may stay in its preview.
- **Windows and Linux** have been run, on fewer computers than macOS: `docs/UNCHECKED.md` lists what was not seen there. On
  Windows there is no equivalent yet of the macOS debugger block. Without a Secret Service on
  Linux there is nowhere to keep the session or the journal's key, so sign-in does not survive a restart.
- **Tor's limits.** Proton still knows which account asks: Tor hides where a person is, not who signs in. Links opened
  in the browser leave Tor, as the app warns. The verification page runs Proton's scripts in the system's webview,
  whose engine Tor does not harden as Tor Browser does. Choosing Tor on a network that blocks it leaves the app
  offline: bridges are not offered yet. arti's GeoIP feature, which names the countries of a circuit, is marked
  experimental by the Tor Project.
- **A login item on Windows.** Windows grants by lists of rights, which the app does not read, so it does not refuse a
  login item for a program in a folder another account may write. Installed for all users or in the person's own
  folders, the program is not another account's to change.
- **Unsigned builds.** There is no Developer ID or notarization, so nothing protects the installed app from being
  replaced, or signed anew without its protections, by something running as the user.
- **Antivirus programs guess.** A new program without a signature is now and then named a trojan by one scanner's
  heuristics. CI hands every release to VirusTotal, only after it is public, and its notes link the reports, whatever
  they say. The app itself sends nothing there. The links are no proof that a file is good: `SHA256SUMS` and the signed
  record of the build say where it came from.
- **The `PKGBUILD` of a release** is a script that `makepkg` runs on the person's computer. It names the `.deb` by its SHA-256,
  and is itself in `SHA256SUMS` and in the signed provenance, as the programs are. VirusTotal is not given it.

### Advisories in dependencies

`cargo audit` reports four, all reached through the `pgp` crate inside Proton's own crates, which are taken from
Proton's registry. None has a fix available here.

| Crate                 | Advisory          | Effect here                                                                                                                                                     |
| --------------------- | ----------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `rsa` 0.9.10          | RUSTSEC-2023-0071 | Marvin timing attack. It needs many measured decryptions. This client decrypts locally and reveals no timing to a sender, since opening a mail contacts nobody. |
| `crypto-bigint` 0.5.5 | RUSTSEC-2026-0387 | Non-constant-time operations, reached through `cx448`. Same reasoning; only keys of that type are affected.                                                     |
| `ml-dsa` 0.0.4        | RUSTSEC-2025-0144 | Timing in post-quantum signing, which an attacker would have to measure locally.                                                                                |
| `curve25519-dalek` 4.1.3 | RUSTSEC-2026-0620 | Wrong results of scalar multiplication on the AVX-512 backend, which 4.1.3 builds only on a nightly compiler: the app is built with the stable one named in `rust-toolchain.toml`. The other copy, under arti, is at 5.1.0, which has the fix. Goes away when Proton moves `pgp`. |

GitHub's Dependabot reports more, from GitHub's own advisory database:

| Crate          | Advisory            | Effect here                                                                                                                         |
| -------------- | ------------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| `ml-dsa` 0.0.4 | GHSA-5x2r-hc65-25f9 | A post-quantum signature with repeated hint indices is accepted. Reached through Proton's `pgp`; fixed only when Proton moves it.   |
| `ml-dsa` 0.0.4 | GHSA-h37v-hp6w-2pp8 | An off-by-two in `UseHint` when `r0` is zero. Same path, same wait.                                                                 |
| `glib` 0.18.5  | GHSA-wrw7-89jp-8q8g | Unsound `VariantStrIter`, Linux only, through the `gtk` 0.18 wry is pinned to. The app never iterates a `Variant`'s strings.         |
| `lru` 0.7.8    | RUSTSEC-2026-0253   | A use-after-free when a key's or value's `Hash` or `Drop` panics, inside `reed-solomon-erasure`. Its keys are `Vec<usize>`, its values `Arc<Matrix>`: neither panics. |

`osv-scanner.toml` lists each of these with its reason, for osv-scanner and the OpenSSF Scorecard, and asks for each
to be looked at again by a date. The rest are `unmaintained` notices for Linux-only and build-time crates, one for
`chrono` (RUSTSEC-2026-0543), and one for `humantime` (RUSTSEC-2026-0542), which follows chrono's. The app's own dates
and time zones moved to `jiff` when `chrono` and `chrono-tz` were declared unmaintained; `chrono` stays in the build
only inside Slint's `i-slint-core` and `rxing`, and `humantime` only inside arti, the Tor client. Each goes when the
crate that brings it moves. `cargo deny` reports `unmaintained` only for crates the app depends on directly (`unmaintained = "workspace"`),
so it no longer stops the build. `cargo deny` also found two
advisories in `hickory-proto` 0.25 (RUSTSEC-2026-0118 and 0119): the first needs DNSSEC validation, which is not
built in, and the second only slows the encoding of the app's own queries. It was moved to 0.26.3 regardless. `url`
2.5.8 overflowed the stack in `Url::origin()` on a `blob:` URL nested thousands of times (RUSTSEC-2026-0592), which
ends the process; the app's own code never asks a URL for its origin, and it was moved to 2.5.9. `cookie` 0.18.2
could seal two private cookies with the same nonce in processes that fork (RUSTSEC-2026-0594). Only wry brings it, for
the cookies of WebView2, without its `private` feature, so the sealing code is not even built; it was moved to 0.18.3
regardless. `zbus` stopped reading from D-Bus at a message with a header field it did not know (RUSTSEC-2026-0724), so
any program of the same person could cut the app off from the desktop until a restart: no notifications, no theme, no
dialogs of the portal. Only 6.9.0 had the fix, so all that uses it was moved there: `ashpd`, `notify-rust` and the copy
of Slint's window code in `vendor`. It was then moved to 6.12.0, as a message of 1 MiB could
still take up to 3 GiB in a service or end the connection (RUSTSEC-2026-0740), and a service could lock itself up
(RUSTSEC-2026-0752); on Linux the app reads from the person's own bus. `ammonia` from 4.2.0 panicked on a style nested
too deep (RUSTSEC-2026-0756), only where it is told to filter styles. The app does not tell it to, as it cleans CSS
itself, and it was moved to 4.2.9 regardless. `rfd` speaks to the portal through libdbus since 0.17, which `keyring` already uses.
