# Not seen working yet

Everything from the old interface on `main` has a place in the native window: the file-by-file ledger of that port is
in the history before `543459f`. What follows has been written and tested, but not yet seen in a real run with a real
account, or is known to differ. A line goes only after a run of the real build. The client is unofficial and not
affiliated with Proton AG.

## Not yet pressed on a real account

- **Sign-in:** the app lock freezing after wrong passwords, a letter with words in it kept as a draft when the lock
  comes, the lock coming during a change of accounts (setting, opening, a wrong password and the lock by time over a mail
  and a letter were seen on macOS on 2026-12-26), the waiting screen on a real outage, Proton's check opening
  on the first try.
- **Several accounts:** switching with a letter open, going back from the sign-in, and locking all of them; the sum of
  the counts on the icons, and a notification that opens its account when it is pressed; on the page of accounts, moving
  the pinned, searching, and signing out of several at once; all twelve accounts there may be, with what Proton says to
  being asked after so many and how much memory they take. The rest was seen with two real accounts on macOS on
  2026-12-24.
- **Taking over from a version up to 0.5** under the new identifier: the system's questions about the former secrets on
  macOS, the two questions when the earlier version is open or the store refuses, starting with the system afterwards.
- **Key Transparency:** a real proof from Proton's tree. The certificates and one epoch in the tests are Proton's own,
  the proofs are made from the examples of the VRF's draft; nothing in the app asks for a proof yet.
- **Private details:** the question whether they are covered, after a first sign-in and after an update, and its four
  switches in Settings. Only the choice itself and the drawn question were tested.
- **Writing:** sending of every kind except one external address and password mail, which were seen working:
  plain text, scheduled, with expiry, with undo, from the options panel and the send button's menu. A letter with rich
  text, files, a picture in the text, Cc and Bcc, and a file taken out of the saved draft went from a test account to
  itself and arrived as written (`app/examples/live_letter.rs`); for recipients outside Proton it is checked in
  `core/src/service/sending/tests.rs` alone, and how Gmail and Outlook show its picture has not been seen.
- **List:** the bulk bar's actions, Empty folder, star on real mail; pages after mail was moved off the last one.
- **Inbox categories:** the tabs, their counts and their mail against Proton's web client on the test account (the
  account check lists each tab's rows, and the tour photographs each); moving mail to another category, and the
  settings that turn categories on and show or hide a tab. Tabs count unread mail always: Proton's dot for new mail
  and its setting for counters are not followed.
- **Reader:** the receipt banner, unsubscribing, the toolbar's actions on real mail, the print dialog and seals printed
  for real.
- **Mail drawn dark:** on real mail in the real window, "Show original" pressed, with both engines. The page was drawn
  by WebKit and Blitz alone, and the notice headless. A change of the system's theme reaches a mail already open only
  when it is opened again.
- **Contacts:** adding and removing.
- **Palette and keys:** the commands with a real account.
- **Settings:** most pages were seen on a free test account. Account, security, sessions, keys, domains,
  recovery, subscription, forwarding, the app's own pages and the print check have not been used with a real account.
  Pictures of seal sheets are not shown.
- **Signed files** (a build with the `proofs` feature): the check page with signatures made by mail programs (Outlook, Thunderbird, Apple Mail) and by
  signing services, rather than by OpenSSL alone; a `.p7s` chosen together with its file in the real chooser on Windows
  and Linux; PDFs signed by Adobe Acrobat, DocuSign and national signing apps, rather than by the test script.
- **The choice of a DNS server:** in the real window, with a restart into each, and a sign-in on a network that blocks
  Quad9. The servers themselves were asked live (`live_every_service_resolves_through_doh`, `live_other_servers`).
- **Tor from the sign-in screen:** the link opening the question in the real window, the restart into Tor after Use
  Tor, and Connect directly leaving everything as it was. The link and Use Tor were pressed on the waiting screen, with
  the network off, and the app started again through Tor; Connect directly was not pressed. The splash's Connect
  without Tor, when Tor cannot start, was drawn headless only (`splash-tor-failed.png`).
- **The journal's window:** opening from each error, staying beside a sheet (a letter, a folder's name) and going when
  the app locks; Copy onto the real clipboard. It was drawn headless only (`app/tests/screens/journal-window*.png`).
- **The mail's scroll bar:** dragged headless only, not in the real window over a real mail, nor on a page past 65,535
  pixels.
- **Spanish, French, Portuguese and Japanese:** read by no native speaker. Drawn headless on macOS only: the settings'
  list of languages, the menus and the tray in them have not been seen in the real window, nor Japanese with Yu Gothic UI
  on Windows. With Noto Sans CJK on Linux it was drawn headless in Docker.
- **System:** notifications, the tray's menu, autostart after a real login, and
  Touch ID after the fingers known to the Mac change: turned on, asked, refused and taken over from 0.6.1 it was seen.
- **A mail as a picture:** on Windows (DevTools' `captureBeyondViewport` on a webview out of sight, and the clipboard)
  not yet seen: CI draws a made-up mail with `--check-picture`. On Linux it was drawn (720 by 1929) and copied under a
  virtual screen in Docker, by `scripts/platforms.sh`; mail itself has not been opened there. Sharing exists only on
  macOS: Windows' own share sheet is not used yet. On macOS, pasting into Telegram and WhatsApp has not been tried.
  Since Blitz draws the picture, only the made-up mail has been looked at, not a real one copied from the menu.

## Account settings not followed yet

Saved to the account for Proton's own apps, and the settings say so. Everything else on those pages acts here.

- A folder taking its parent's colour: folders here are flat.
- Signing for external recipients, attaching the public key, the PGP scheme and the prompt to trust keys.

## PGP from outside Proton

`core/src/crypto/tests.rs`, `letters`, reads mail GnuPG made (`scripts/pgp-letters.sh`): PGP/MIME signed and encrypted
to a Curve25519 or an RSA address key, senders with Ed25519 and RSA keys of 2048 and 4096 bits, unsigned mail, a key
that ran out after it signed, a revoked one, a public key sent along, a signature in MIME, a subject inside the
encryption, and inline PGP. None of it
has been seen in the
real window with mail sent from Thunderbird or GnuPG. Known to differ from Proton's web client, by its `pmcrypto`:

- A subject sent as an attached part of headers (`text/rfc822-headers`, the older way of Enigmail) is not read, only one
  in the outer headers of the encrypted part.
- Inline PGP is shown as its armor. Whether Proton's web client opens it was not found in its code.

## Conversations

With `ViewMode` 0 a row is a conversation: its id is the conversation's, `messages` says how many it holds, and every action
goes to `/mail/v4/conversations/*`, so it reaches the whole conversation as in Proton's client. Search and Drafts and Sent
stay single messages. `message_of_row` picks the mail that opens, by `findMessageToExpand`. The toolbar acts on the row
(`current_id`), and whatever needs a real message takes `open_message_id`. Star, unread, moving and counts were seen live
with a draft reply as the second mail; a conversation with real mail from several people has not been.

## Attachment viewer

Pictures, video, sound, PDF and text are shown, chosen by bytes in `core/src/file_kind.rs`. Formats are what the system's engine
plays: MP4, MOV and WebM with its codecs, not MKV or AVI. Office files, archives and the rest have an icon and are saved. Only
pictures have thumbnails; a video's or a PDF's first page would need a decoder here or a file on disk.

## Image metadata

Pictures are cut, not encoded again as in Proton's client, so their pixels stay as they are. A JPEG keeps only what drawing
needs, with a one-entry `Exif` block when the photo is turned, and anything after its end goes. PNG and WebP keep a fixed
list of chunks. Tested against a Proton of our own: a photo pasted into the editor and one forwarded have not been sent
from a build running.

## Attachments drawn in the window

Pictures and text are shown without a web engine since `preview/picture.rs` and `preview/text.rs`. Drawn headless on
macOS only: a real file opened from a mail, the picture made anew after the sheet was resized, and selecting and copying
text have not been seen in a build running. A selection ends with its piece in a text past 128 KB. An SVG, a PDF,
videos and sounds still go to the engine.

## Embedded pictures

Pictures in `<img>` are held back on the page alone, and the stored mail keeps them. A background picture in a style is not
held. Showing remote and embedded ones is one button, so an account that shows remote pictures but hides embedded ones gets
both only when asked. Mail kept on disk before `from_proton` existed is read again once, if the account hides pictures.
Pressing Show images on held embedded pictures has not been seen live.

## Plain text letters

A new letter follows `DraftMIMEType`, and any other takes the type of the mail it starts from, as in Proton's client: a
reply to HTML mail stays HTML whatever the setting says. Saved drafts were seen coming back. A real `text/plain` send is
left to a real run.

## Printing without a web engine

Seen on macOS: a test sheet on A4 paper, whose punch mark a ruler found at 148 mm, a millimetre at most from its place;
the choice of paper and orientation in the print panel; the marks on A5 saved as a PDF; a real mail of three sheets saved
as a PDF. Not yet seen: the whole of it on Linux, where nobody has seen the portal's dialog, a turned sheet among them;
in the panel on macOS, the empty sheet for a paper the document cannot be laid out for, and that a panel still open when
the mailbox locks draws no mail any more. In a black and white printout a coloured emoji may keep its colours.

## Windows

The author has run the app on Windows 11 and on Windows 10, and it works. On Windows 10 these were seen: signing in
and the mailbox, a window that opens at the size and place it was closed at, maximised included, from the tray and from
the program file, the session kept in the Credential Manager after quitting, the icons in the program file and the
taskbar, and the program and its WebView2 processes together at about 20 MB in Task Manager. On 22H2 (build 19045.2006)
the windows opened from the sign-in page, the DNS server's and the journal's, had their envelope at once
(`backend.rs`), Task Manager named the program PM Light (`build.rs`), typing reached the fields, and Proton's check for
people was drawn by WebView2 and passed by hand. What follows has not been looked at one by one on either.

- Prepared before any run: every webview has a data folder of the app's own, a mail and the editor come over a protocol
  instead of `NavigateToString` and its 2 MB, notifications carry a registered app id, the title bar follows the theme,
  crash reports leave out the heap, and a webview that cannot start says so. None of it has run on Windows yet.
- The old ways to put a library into a program are closed (`protection.rs`), and an input method that still works that
  way would stop working in the app: typing Japanese, Chinese or Korean on Windows has not been tried since.
- The package for the Microsoft Store (`scripts/check-msix.ps1`) is installed and started only by CI, on Windows Server:
  its picture in the taskbar and the Start menu, a notification under its name, and a real start with the system have
  not been seen. Nor has the copy the Store itself signs.
- A `mailto:` link starts a second program on Windows and Linux. `single_instance.rs` hands it to the first one over a
  local socket, which the systems check saw on macOS and Windows, not on Linux. Windows does not yet know that the app
  takes `mailto:`: an installer has to register it.
- The Linux packages put PM Light in the menu and offer it for `mailto:` links. CI installs them on clean containers
  and starts the app; no desktop has shown the menu entry, its icon, or a link from a browser reaching it yet.
- Notifications have not been seen on the screen: the systems check saw only that Windows took one. The start without a
  console window and the tray's icon were.
- The unread mail on Windows (`tray/unread.rs`): the count on the taskbar's icon was seen in CI's live check on Windows
  Server 2025, the same as the inbox's, and since then with its new digits by the systems check on Windows Server 2022
  and 2025 and on Windows 11. The dot on the tray's icon has not been looked at.
- A panel over an open mail (the account panel, the tour) shows a picture of the mail's page on macOS, taken by
  WebKit. Windows and Linux have no picture yet: there the page is hidden while the panel is open.
- The memory figure in the footer adds the program's private working set to its WebView2 processes', as Task Manager
  shows them. Only the choice of processes is tested; the figure itself has not been seen on Windows. On one Windows 10
  it was not shown at all: the private working set needs the update of September 2023 (`PROCESS_MEMORY_COUNTERS_EX2`),
  and without a figure the footer shows none. That this was the cause is not confirmed.

## A web engine's process that ends

Every webview comes back by itself when the engine's process behind it ends, or, past `MOST_TRIES` close together, its
place says so in plain words (`webviews/ends.rs`). CI's picture check ends the engine's page processes while the
made-up mail's page is loaded, on every system, and requires the picture back: WebView2's browser processes under the
program on Windows, WebKitGTK's web process on Linux, WebKit's web content processes on macOS. Beyond that check:

- macOS: seen in a real build. The picture check: one web content process ended, the end heard, the picture drawn
  again and delivered, and `revived=false` with the handler taken out. In the account check: the open mail and the
  editor, its letter whole, back after their web content processes were ended, and past the limit the plain line in
  the mail's pane and in the editor's place, both at once. Not yet seen: a preview, printing and Proton's check after
  their process was ended, and the composer's line at the smallest size (the mail's is in `app/tests/screens`).
- Windows: nothing seen. The mail, the editor, a preview and Proton's check after WebView2's processes were ended in
  Task Manager, a hung renderer (`ProcessFailed` kind 2, made again), a frame's renderer (kind 3, reloaded), and the
  plain line after a mail that ends its renderer each time.
- Linux: seen under a virtual screen (`scripts/platforms.sh`), the picture check: the web process ended, reported as
  crashed (0), and the picture drawn again. Not yet seen: the mail, the editor, a preview and Proton's check after
  `WebKitWebProcess` was ended, and WebKitGTK's own reason for running out of memory.

## Found by the systems check, not corrected

`.github/workflows/systems.yml` stays red until these are gone:

- On macOS, Escape answers a question in English and not in German, where the button is not called "Cancel". The other
  languages were not tried.
- GitHub's Intel Mac with macOS 26 cannot be judged: the system's service for icons does not answer there, and the app
  waits for it in every dialog. Whether it is so on a person's Mac is not known.

## Notifications on macOS

The bundle asks the system for notifications with badges at its start, and the Dock shows the unread count only once
they are allowed: once the system answered "not allowed" without asking, because an answer was already
recorded for the app, and the count appeared after the switch was turned on in the system's settings. The question a
new person gets at the first start has not been seen, nor the notice in Settings, under Application, that points to
the system's settings when they are refused.

A notification of new mail has been seen with the window minimised, while it still said only how many came. Not seen: one
that names the sender and the subject, three at once, and all of it on Windows and Linux, where the desktop decides how
much of two lines it shows.

## Seen once, not reproduced

- The bundle on macOS: an exception inside the system's print panel (`PrintingUI`) while it laid
  out its column of page pictures, during an animation, which ended the app. Afterwards, printing a mail through
  that panel five times, cancelling it at once or after scrolling the page pictures, did not bring it back, and nor
  did asking the app to quit while the panel was open: the system held the quit back until the panel was cancelled,
  and then dropped it. What was done in the panel that time is not known.

## Tor

Checked: arti reaching Proton through the onion site and through an exit, with the circuit's countries, and the door
refusing other hosts (`live_tor_` test). Seen in the window on macOS: the first question, the
Tor tab with the circuit drawn, the sidebar line, new circuits, the start waiting for Tor, and the waiting screen with
its way out of Tor (with the network blocked). Not yet seen: a relaunch after changing the route, Proton's
verification page through Tor, and anything of Tor on Windows. Not done: bridges for networks that block Tor.

## Known gaps on Linux

- The Flatpak is built, installed and started in a container (`scripts/flatpak.sh`): the mail picture is drawn and a link
  reaches the running copy. Not yet seen on a real desktop: the tray icon, starting with the system through the desktop's
  portal, the file window (since `rfd` 0.17 through libdbus), printing, notifications, and a session kept in the keyring
  across a restart.
- The menus that open from the window (More, Move to, labels, snooze, the sender list, and choices in the settings)
  open as a frameless window of the app's own (`popup.rs`), since `muda` can show a system menu only over a GTK window.
  Opening and closing one is checked under a virtual screen (`--check-window`, `scripts/platforms.sh`); choosing from
  them and dismissing them by clicking outside have not yet been tried on a real Linux desktop with a window manager.
- The window through XWayland was seen on Arch with KDE Plasma, in a virtual machine without a graphics card: a mail
  drawn by the system's engine, the editor, and the window of Proton's check, whose page itself was not reached there.
  Not yet seen: GNOME, a real graphics card, and a scale such as 125 %, where XWayland may draw letters less sharply.
- After the first mail drawn by the system's engine there, a corner of the maximised window, right of and below the
  mail, stayed empty until the window was drawn whole again. The cause is not known.

## Not looked at yet

- A window that opens in full screen because it was closed so (`window_place.rs`), on Windows and Linux, and maximised
  on Linux: on macOS both were seen in a build running, and on Windows 10 maximised, with the size and place of before
  coming back.
- The lock after the minutes chosen with the window left in front and no one at the machine. The system's count of
  time without input was read on macOS in a test; on Windows (`GetLastInputInfo`) it has not run, and on Linux only
  the window's own input counts.
- Proton's check with its report secret, on a real challenge: the captcha's frames must not hold the secret, and on
  WebView2, which puts the script into every frame, the script must step aside in them.
- Marking spam with unsubscribing on, and blocking with the question turned off.
