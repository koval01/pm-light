# Changelog

Every release and what it changed for the people who use it. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org).
A fixed vulnerability is always listed, with its advisory.

## [Unreleased]

### Security

- On Linux another program of the same person can no longer cut the app off from the desktop, or have it take gigabytes of
  memory, with one D-Bus message ([RUSTSEC-2026-0740](https://rustsec.org/advisories/RUSTSEC-2026-0740) and
  [RUSTSEC-2026-0752](https://rustsec.org/advisories/RUSTSEC-2026-0752), in `zbus`).
- The library that cleans a mail's HTML, `ammonia`, is updated to 4.2.9, which fixes RUSTSEC-2026-0756. The app was not
  open to it: it does not use the part that failed.
- An answer from Proton about one account, late enough to come after signing in to another, can no longer replace or end
  the new session, nor can a request of the first be made again in the second.
- A file whose signature is found not to fit it is left out when a mail is forwarded, and the letter says that a file
  could not be added. Before, it went on under your own good signature. A file whose signature cannot be checked goes on
  as before.
- A small mail made for it could take gigabytes of memory when it was opened, by one long text in its styles repeated for
  every element. Such text now has a limit. A mail with tens of thousands of pictures no longer takes long to open.
- Changing accounts at the very moment the app password was set could leave the accounts' saved sessions without it. Every
  account now takes the password that was set, and the app locking at that moment locks them all.
- The buffer that holds the key of a letter or a file while it is sent is wiped from memory after use. For a person
  outside Proton the key also goes into the request to Proton as text, which is not wiped.
- Through Tor, a connection that was still being made when new circuits were asked for stayed on the old one. It is made
  again over the new one now.
- The way through Tor for Proton's check that a person is signing in now closes with the page, along with every
  connection through it. Before, connections already open went on, and it stayed open when the page could not be shown.
- That way now asks for a password, new each time the page opens. Before, another program on the computer could use it to
  reach Proton, and nothing else, for as long as the page was open.

### Added

- A release carries a `PKGBUILD`, with which `makepkg -si` installs PM Light on Arch Linux.
- On a Mac, `brew install --cask koval01/tap/pm-light` installs it.

### Changed

- On Windows a window laid over the main one, such as a letter being written, belongs to it from the start and has no
  button of its own in the taskbar.
- The keys of people at Proton are asked for in the way of Proton's web client now, so an address served by the key of
  its whole domain is known too. Only Proton is asked: the server of the person's domain does not learn of it.

### Fixed

- A letter no longer loses its last words when it is sent, saved or closed by its keys right after typing.
- A letter that could not be sent or saved at the first try no longer leaves another draft behind with every try, and a
  second try can no longer send it twice: it stays one draft, which Proton sends once.
- A letter that was sent while Proton's answer got lost is known as sent at the next try, instead of failing every time.
  If it was changed since, or sent from another device, what is in the window stays as a new draft, and the app says so.
- Closing a letter that could not be saved no longer throws it away. Its window stays open and says that it is not saved.
  While a letter is being sent, its window stays until that is over.
- A letter thrown away while it was being saved for the first time no longer stays among the drafts.
- On Linux with Wayland, as KDE and GNOME have it, the window of the `.deb`, the `.rpm` and the package for Arch went
  where no web engine can be put into it: the editor, a PDF and Proton's check that a person is signing in did not open.
  The window goes through XWayland now, as the Flatpak's always did.
- On Linux, a mail drawn by the system's engine could stay small in the corner of its place, and the app could end as it
  opened another window after such a mail.
- On a Mac, Escape closes a question in every language. Before, it did so in English only.
- Through Tor, a slow circuit to Proton no longer interrupts Proton's check that a person is signing in: only the slow
  connections are made anew.
- After one failed request for a sender's keys, their signatures stayed unchecked until the app was started again. Now
  the next message asks again.
- On Linux without the library of the tray icon (`libayatana-appindicator`) the app ended at its start. It now runs
  without the icon, and closing the window then quits the app instead of hiding it where nothing brings it back.
- A request given up while it renews the session no longer loses the new tokens, which could have led to being signed
  out. A sender's logo is waited for only briefly, and so could do that.
- An access token that runs out while Proton asks the app to wait is renewed, instead of the request failing.
- On Windows printing showed nothing after the app's own window of choices: the web engine's print panel opened in a page
  that was out of sight. The page now has a window, with the panel and its preview in it.
- A button with a picture did nothing when it was clicked while its hint was up: the click only closed the hint. On
  Windows the "…" menu opened after several clicks because of it. The hint now stands by the pointer.
- On Windows the count of unread mail on the taskbar came late, and stayed after the mail was read.
- On a Mac, quitting after a mail was drawn by the system's engine started the app again.
- On some versions of Windows, opening a mail drawn by the system's engine opened a page of the app's own in the browser
  as well. The page's address held only its number, nothing of the mail.

## [0.7.0] - 2026-12-28

### Security

- Touch ID is now held by the Mac's Secure Enclave. Before, with Touch ID on, the key that opens the saved session lay in
  the keychain beside it, so whoever could read the keychain needed neither the finger nor the app password. The first
  unlock after the update asks for the password, changes these keys and reads the mail kept on disk anew. Touch ID stays
  on. After a change of the fingers known to the Mac it has to be turned on again
  ([GHSA-jgjq-vmpp-chj9](https://github.com/koval01/pm-light/security/advisories/GHSA-jgjq-vmpp-chj9)).
- On Linux another program of the same person can no longer cut the app off from the desktop with one odd D-Bus message,
  after which notifications, the theme and the desktop's own dialogs stopped until a restart
  ([RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724), in `zbus`).

### Changed

- macOS and Linux print without a web engine: text goes to the printer as text, a line is never cut between two sheets,
  and fold and hole marks are drawn at their true size. The print panel on macOS offers the paper and its orientation,
  and the mail is laid out for what is chosen.
- The switch for Touch ID says that a finger can be forced, and advises the password alone for mail no one may ever read.
- On Linux the app says at its start when the system gives the web engine's pages no sandbox, as Ubuntu does to the
  unpacked archive. Before, only the journal knew.

### Fixed

- With "remove image metadata" on in the account, pictures pasted into a letter and pictures of a forwarded mail lose
  their metadata too. Before, only files attached from disk did, so a pasted photo could tell where it was taken.

## [0.6.1] - 2026-12-26

### Security

- With an app password set, the app now locks by itself while it waits for Proton too. Before, with an account on screen
  that had not opened yet, it never did, and the other accounts could be opened without the password ([GHSA-753x-vhg9-gcj9](https://github.com/koval01/pm-light/security/advisories/GHSA-753x-vhg9-gcj9)).
- The command palette and the settings no longer open over the lock. Whoever sat at a locked app could turn off the
  automatic lock or Tor there. Mail could not be read ([GHSA-86jw-cq46-p4c5](https://github.com/koval01/pm-light/security/advisories/GHSA-86jw-cq46-p4c5)).
- An app locked while an account was opening no longer takes that account's keys back into memory ([GHSA-w6q8-9999-7gwq](https://github.com/koval01/pm-light/security/advisories/GHSA-w6q8-9999-7gwq)).
- The automatic lock no longer waits for a request to Proton that hangs, and a sleep during one counts ([GHSA-753x-vhg9-gcj9](https://github.com/koval01/pm-light/security/advisories/GHSA-753x-vhg9-gcj9)).
- An account panel left open closes with the lock. Its names and addresses stayed over it ([GHSA-86jw-cq46-p4c5](https://github.com/koval01/pm-light/security/advisories/GHSA-86jw-cq46-p4c5)).
- Wrong app passwords are counted for all accounts together ([GHSA-753x-vhg9-gcj9](https://github.com/koval01/pm-light/security/advisories/GHSA-753x-vhg9-gcj9)).

## [0.6.0] - 2026-12-26

### Added

- Settings, About: the version stands with its build and system, and a button copies them, as for a bug report (#146).
- Several accounts: the panel under the picture at the top right lists them, adds one more and switches to another. A
  letter being written is kept as a draft first. Up to twelve can be signed in at once. One app password locks all of
  them, and signing out concerns only the account on screen (#116).
- The account panel lists up to five more accounts, the pinned first and marked, then those used last. "Show the
  rest" leads to a page of all accounts in Settings, where they are found by name or address, pinned, put in order, and
  signed out, several at once (#116).
- With several accounts, the others are asked how much unread mail they have: five of them once a minute, the pinned
  before those used last, and the rest once in ten minutes. The count on the Dock, the taskbar and the
  tray is the sum of all, and a notification says which account it is about. Pressing it opens that account (#116).
- A notification of new mail names the sender and the subject, as Proton's client does. They may be readable on a locked
  screen: a switch in Settings, Application, leaves only the number of new messages, as before.
- The app asks once whether your addresses and the IP addresses of your sign-ins stay covered on screen, instead of
  covering them unasked. Settings, Application, has a switch for each kind: account addresses, sign-ins, recovery
  contacts and payment methods. After an update everything stays as it was until you answer.
- The address in the account panel has a button that copies it.
- While the app starts it shows a line on security, one of six chosen at random, with its author.

### Changed

- The question about Tor shows what is chosen, Tor or a direct connection, and the route through Tor only while Tor is.
  Asked again from the sign-in screen it shows the way this start took, also with Tor on, where it was not offered.
- Opening an account, at a start or by switching to it, asks Proton for less: the user and the number of unread mails were
  asked for twice within a second.
- The app keeps its data under `org.koval-dev.pm-light`, without Proton's name in it. The first start takes over the
  sign-in, the mail and the settings of an earlier version, which must be closed. macOS may ask whether PM Light may read
  what the earlier version kept: choose Always Allow. It also asks anew about notifications, and PM Light has to be chosen
  again as the program for mail links. Going back to an earlier version means signing in there anew.
- Copying or sharing a mail as a picture starts no web engine any more: Blitz draws it inside the app, as it draws the
  open mail. The system's engine still does it when Settings choose it, or when Blitz does not take a mail.
- Pictures and text files opened from a mail are drawn by the app itself, without a web engine. A moving GIF or WebP
  shows its first picture. An SVG, a PDF, videos and sounds are still shown by the system's engine.

### Fixed

- Lines thinner than a pixel, as some mails have on sharp screens, are drawn wherever they fall. About half were lost.
- Printing and "Copy as a picture" take the mail that is open. In a conversation they took the one its row in the list
  opens, usually the newest.
- A mail of plain text is printed, and copied as a picture, with its text. Only its heading came out.
- Conversations chosen in the list are printed. Proton was asked for a message by the conversation's number and refused.
- On Linux the app kept much of the memory it had finished with: after a run through mails of photographs 190 MB stayed,
  where 9 to 25 do now. What a closed editor leaves in the system's own libraries goes back too.
- On Linux the memory shown in the footer counted code read from the disk, which the system drops when it needs the room.
  It now counts what the app holds, as on macOS and Windows.
- On Linux, WebKitGTK held several hundred megabytes after stepping through mail drawn by the system's engine, and one of
  its processes outlived its last page. It now lives within a limit, and ends with its last page.
- The search in the settings finds each setting by its name. It knew only some of them, and "tray" found nothing (#145).
- After the app was locked in a folder other than the inbox, the inbox opened under that folder's name and with its
  buttons: after the trash, the one that deletes for good.
- After the settings or the account panel were closed, Escape left the letter open and the other keys did nothing until a
  letter was clicked. Escape also closes a letter when the account's keyboard shortcuts are off.
- A letter opened as a draft and then sent was shown as that draft, with the draft's time, until it was read anew.
- A draft open beside the list stayed there after it was sent or thrown away, and could still be edited.
- A new mail in the list could now and then keep its sender's initials though the sender has a logo.

### Security

- Proton's logo stood beside everyone who writes from an address at proton.me, as if Proton had written. A sender's logo
  is now shown only where Proton's server allows one for that sender, as in its web client. Others have their initials,
  and no logo is asked for.
- On Linux a mail, an attachment's preview and the editor are drawn in WebKitGTK's own sandbox, which sees none of the
  person's files. It was off, though `docs/SECURITY.md` spoke of sandboxed processes. The `.deb` brings the AppArmor
  profile Ubuntu asks for; where the system allows no such sandbox, pages are drawn as before.
- The library that cleans a mail's HTML, `ammonia`, is updated to 4.2.7, which fixes RUSTSEC-2026-0716. The app was not
  open to it: it allows neither the `math` and `set` tags nor a link on them.

## [0.5.0] - 2026-12-20

### Added

- In a dark window, an HTML mail that sets no colours of its own is shown dark too, with "Show original" above it. A
  mail that sets any colour, and every picture, stays as its sender made it (#110).
- A window closed maximised or in full screen opens so again, and comes back from it to the size and place it had
  before (#115).
- A package for the Microsoft Store, where the app is called PM Light Mail. It is not published there yet.

### Fixed

- On macOS the window could stay on the mailbox after signing out, showing the old mail and answering no click, though
  the session had ended.

## [0.4.0] - 2026-12-19

### Added

- A subject the sender hid inside the encryption is shown on a line of its own with a lock, above the mail, when the
  server knows only "...", as Proton's web client shows it.
- Mail signed as a whole in its MIME (`multipart/signed`, as Thunderbird and other OpenPGP mail programs send it) has
  its signature checked, and `signature.asc` no longer shows as an attached file.

### Changed

- A signature that none of the sender's known keys made is called invalid, as Proton's web client calls it, rather
  than unknown. A sender who moved to a key Proton does not know yet therefore gets the red mark, and such mail is not
  marked "Official".
- On Windows and Linux the tray icon is there only while *Stay in the tray when the window closes* is on: with it off,
  closing the window ends the app and leaves nothing behind (#111).

### Fixed

- On Linux the window follows the desktop's dark or light theme, also when it changes while the app runs (#106). The
  desktop's portal refused the app everything, because the app made its process unreadable to others; it no longer
  does, and core files stay off. File dialogs and starting with the system in Flatpak go through the same portal.

## [0.3.0] - 2026-12-16

### Added

- The hour-long test on every system does more: it changes the interface's language, opens the search builder and the
  print dialog, puts the window over the whole screen and rushes through the mail, and on macOS and Windows the system
  itself now watches every connection the app makes, as strace does on Linux. Each run ends in one report of memory,
  the processor, the window's answers, the requests and every place reached, all systems side by side.

- [A guide to the network](docs/NETWORK.md): every address the app connects to, rules for a firewall, and how to check
  it yourself. A test fails when the code names an address the guide does not.
- A Flatpak for every Linux distribution that has Flatpak, whatever its version. The app runs in a sandbox that lets
  through the network, the window, sound, the keyring, notifications and the tray icon, and none of your files: the ones
  you attach or save go through the system's own file window.
- Mail that Proton itself sent is marked "Official". Proton's server has to say so, the address has to be Proton's, and
  nothing may speak against the mail: a failed check of its sender, a suspicion, spam, an import or a forward.
- Linux packages: a `.deb` for Debian and Ubuntu and an `.rpm` for Fedora, which bring in the libraries the app needs
  and put it in the menu, also as a handler of `mailto:` links. The plain archive stays. CI installs both on clean
  systems and starts the app from them on every push.
- In a build with the `proofs` feature: the page that checks a printout is now "Check a signature", and it also checks files signed with X.509
  certificates: a `.p7s` with its file, a `.p7m`, S/MIME mail, and the signatures inside a PDF (PAdES). Each signer
  gets an answer of its own, with the certificate's facts. A PDF added to after a signature says so. Who stands behind
  a certificate is not confirmed yet, and the page says that on every answer.
- The interface in Spanish, French, Portuguese (Brazil) and Japanese. No native speaker has checked these translations
  yet. Japanese takes the system's own font, and on Linux it is offered only where one is installed, such as Noto
  Sans CJK.
- Tor can be turned on from the sign-in screen, beside the DNS server, for someone who first chose to connect directly
  and then found their network blocks the DNS server or Proton. The app starts again through Tor.
- A dot in the theme's colour at the end of each unread mail in the list.

### Changed

- On Linux the memory figure counts what the app and WebKit's processes hold of their own, as on macOS and Windows.
  It counted the app's resident pages before, shared libraries whole and WebKit not at all.
- Codes and seals on a printout, and the page that checks them, are no longer in the released app: few need them, and
  they bring readers of scans, PDF and certificates that mail does without. They stay in the source and are built in
  with `--features proofs` ([docs/PROOFS.md](docs/PROOFS.md)). A message prints as before, without the two boxes.
- The app is now called PM Light, and Proton's name is used only to say what it works with. The program is `pm-light`,
  the macOS bundle `PM Light.app`. The session, settings and saved mail stay where they were, a login item made under
  the old name is moved to the new one, and printed seals of earlier versions are still read.
- The language is chosen from a list.
- The app takes far less memory on macOS. A quick run through dozens of newsletters peaked at 350 MB and now stays
  under 90, and the list at rest takes about 45. A window nobody sees lets go of what it is drawn with, on every system.
- The number of unread mails above the list is that of the open category, no longer of the whole inbox.
- Mail the app draws itself scrolls evenly under a trackpad, where it used to stand at some frames and leap at others.
- The entrance to Tor that the app keeps for itself is read by the Tor Project's own crate, and the names of files in the
  store of read mail come from HMAC. Mail kept under the old names is let go once and kept again as it is opened.
- When the DNS server or Proton does not answer a sign-in, the message names the ways around it: another DNS server, or
  Tor.

### Fixed

- The hint under "Hide remote images" says what the switch does: pictures load only when asked. It read as if the
  switch sent them through Proton's proxy, which every picture goes through anyway.
- In the settings the name of a group of tabs stands apart from the group above, and the scroll bar no longer covers
  the edge of the tabs.
- On Linux under X11 the app no longer ends at times as a mail or the composer opens: GTK gave the window of a new
  web view its icon again and read a record such a window does not have.
- The tray, a `mailto:` link and a second start bring a minimised window back. On Linux under X11 it stayed minimised.
- Taking back a word typed in the search field, or opening a folder just after typing, no longer reads the list on
  screen from Proton a second time.
- A folder opened again within two seconds of being read, by a double click or going to another and straight back, is
  shown as it was read instead of being asked for again, unless a change was made or new mail came in between.
- A conversation pressed in the list a moment after another folder was chosen, before its list came, opens. It was
  asked for as a single message, which Proton refused.
- In Settings, Appearance, the choices of what draws mail and of pages or one long list did nothing when pressed.
- The mail just left no longer stands beside the placeholders of the next one while that loads.
- A mouse's wheel and the keys move a mail drawn by Blitz smoothly, where it jumped step by step.
- A mail drawn by Blitz no longer blinks under a quick flick of a trackpad: the part it scrolled to was painted after it
  came into sight, and showed nothing for a moment. It is now painted in small pieces, those in sight first and those
  ahead before they are reached.
- A mail whose pictures load by themselves opens with them, where it was drawn without them first and then blinked.
  Pictures that take long come into the page without a blank moment, and where it was scrolled to.
- Pictures that came after another mail was opened no longer put the earlier mail's text under its heading.
- The list goes along when mails are stepped through with the keys.
- Pictures a mail shows smaller than they are keep their thin lines.
- After a run through many mails the app gives back the memory their pages took.
- On macOS the keyboard's language no longer comes up where a field of the sign-in had been.
- The inbox's categories are shown: the list this app looked for them in comes to it without them, so the
  tabs were missing on accounts that use them. When their answer does not arrive, it is asked for again.
- Choosing a mail in the list of a conversation no longer closes that list.
- A file name split over several pieces, as some mail programs send long names, is put together again.
- The Linux packages no longer ask for `libxdo`, which the app has not used since it took Slint 1.19.
- On Linux, the menus that open from the window (More, Move to, Labels, Snooze, the sender of a letter, and choices in
  the settings) now open as a menu of the app's own, at the pointer and above the mail's page: system menus there need
  a GTK window, and never opened over the app's.
- When Tor cannot start at all, the splash offers to connect without it, after the same warning as the waiting screen.
  The app stood on the splash with no way out.
- The tour's frame follows what it shows: its corners let the window through, it cut the last labels off, and in a narrow
  window the folders stood out of their column.
- A scanned PDF of several sheets has every sheet checked: only the first one was read.
- A picture inside a letter reaches mail programs that refuse pictures written into the text: it goes as a file the
  text points at, as other mail programs send it. Pictures from the web in a quoted or forwarded mail are no longer
  left out of it.
- A file that its sender marked as part of the text, as Apple's Mail marks a PDF, is shown among the files and goes
  along when the mail is forwarded. It was not shown at all.
- A file that cannot be read, or cannot be fetched for a forward, is said so in the letter's window. It was left out
  without a word.
- A letter with files that failed to save or send can be tried again: the second try said its files were gone.
- On macOS the text of a mail is drawn as the system draws it. Its letters were thin and unevenly spaced, and lines
  stood too close where a mail asks for a font that is not installed.
- A mail is shown to its end. One that measures itself by the window, or puts much into a table cell of a set height,
  could end in the middle of a line.
- Mails drawn without the system's web engine look as they do in a browser: columns take the widths they ask for, lines
  between the rows of a table are all there, captions, lettered lists, rules and quotation marks are shown, signs such
  as arrows and stars are no longer empty boxes, and a picture that is held back leaves a frame with its words.
- The code of a second step has one caret: macOS drew another, black, in the corner of the field.

### Security

- Where a number in the app's own code grows past what it can hold, the app stops that task rather than go on with a
  wrong number. Only test builds did so before.
- The signature a sender makes over each attachment is now checked. If it does not fit the file, the app says so before
  the file is saved and above its preview, and a picture that fails is not drawn inside the mail. Before, a file changed
  on its way opened like any other ([GHSA-r3fr-4g67-cr56](https://github.com/koval01/pm-light/security/advisories/GHSA-r3fr-4g67-cr56)).
- An attachment with a long name that ended, once cut to length, on a dot is judged by the name Windows saves it under:
  such a batch file or program was saved with no warning ([GHSA-7j8r-84cp-pm2x](https://github.com/koval01/pm-light/security/advisories/GHSA-7j8r-84cp-pm2x)).
- On Windows the program looks for its libraries in System32 alone, never beside itself, where a library placed in
  Downloads would have run as it started. The C runtime is linked in, and Control Flow Guard is on ([GHSA-hmw2-3qcc-rg43](https://github.com/koval01/pm-light/security/advisories/GHSA-hmw2-3qcc-rg43)).
- A file named after any of the devices Windows reserves, `COM0`, `CONIN$` and `con .txt` among them, is renamed ([GHSA-7j8r-84cp-pm2x](https://github.com/koval01/pm-light/security/advisories/GHSA-7j8r-84cp-pm2x)).
- A mail that names one of its pictures thousands of times no longer fills the memory. All the pictures inside one mail
  may take 64 MiB together ([GHSA-4m7p-2v8p-qppf](https://github.com/koval01/pm-light/security/advisories/GHSA-4m7p-2v8p-qppf)).
- A sender's logo can no longer name files on the computer, nor ask to be drawn larger than it is shown ([GHSA-8qqm-2wqr-84j4](https://github.com/koval01/pm-light/security/advisories/GHSA-8qqm-2wqr-84j4)).
- The authorities trusted for the DNS services and the onion address are known by their keys, no longer by their names,
  and an issuer counts only if it signed the certificate ([GHSA-x86p-68pg-953g](https://github.com/koval01/pm-light/security/advisories/GHSA-x86p-68pg-953g)).
- Connections agree on their keys in a way a quantum computer cannot undo later (X25519 with ML-KEM), wherever the
  other side knows it, as Proton does. The cryptography of connections is AWS-LC now, in place of `ring`.
- A file taken out of a letter after the letter was saved is taken out of the draft at Proton too. It stayed there, and
  the draft was sent with it still inside.
- A letter to someone at Proton whose keys cannot be used is not sent. It went as ordinary mail, readable by the server.
- The app lock now also comes after the minutes chosen with no key pressed and no pointer moved. Before, it came only
  when the window lost focus or the machine slept, so a window left in front stayed open however long no one was there ([GHSA-4hhr-x9q7-qgfh](https://github.com/koval01/pm-light/security/advisories/GHSA-4hhr-x9q7-qgfh)).
- Saving a remote desktop file, an Excel add-in, a OneNote page, a ClickOnce application, a search connector and other
  kinds that run when opened now warns first, as other programs did. So does a name changed in the save panel into
  one of them ([GHSA-h326-g85g-wqf5](https://github.com/koval01/pm-light/security/advisories/GHSA-h326-g85g-wqf5)).
- Proton's check takes its outcome only from its own page, not from a frame of another host inside it ([GHSA-9m9q-593g-rpcm](https://github.com/koval01/pm-light/security/advisories/GHSA-9m9q-593g-rpcm)).
- An answer from Proton is no longer read past 128 MiB, nor a file past 512 MiB.
- Proton's own cryptography crates at their version of November 2026. A signature now counts for a letter or a text only
  if it was made for one: before, one made for another purpose, such as confirming a key, was taken where its bytes fit.
  At sign-in, the group the password is proved in is checked to be a safe prime, as well as signed by Proton. A key part
  that ran out no longer counts for a signature; old mail still opens with it.
- Tor (`arti`) 0.49, and with it SQLite 3.54.1 for Tor's own cache of the network: the older SQLite could show stale
  memory when it opened files someone else had prepared (CVE-2026-119375), which nothing but the app writes there.
- `hickory-proto` 0.26.4: a DNS answer that claims more questions than it holds no longer makes the app set memory aside
  for them (GHSA-jwf5-j4q9-4jj8).
- `serde_json` 1.0.157: a crafted JSON text no longer overflows the stack past the nesting limit
  ([RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650)), and a `RawValue` taken from a map is
  checked ([RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649)).
- A scan handed to the seal check is made smaller before its codes are read, so a small file that claims a vast
  picture no longer keeps the app busy or runs it out of memory.
- No vulnerability was found, but the tests of the code that guards something had gaps: 145 ways to break it went
  unnoticed. Each now has a test, or a stated reason why none can tell it from the code. Among them: a server that
  cannot prove it knows the account password, which the settings it guards were refusing without a test that said so.
  On every pull request and every week, cargo-mutants breaks that code to find such gaps, and DNS answers, the door
  to Tor and the sealed session are fuzzed.

## [0.2.0] - 2026-12-01

Like 0.1.0, the builds are not signed by Apple or Microsoft, and the macOS one is not notarized.

### Added

- The inbox by category, as in Proton's web client: tabs with their unread mail, and a settings page that turns
  categories on and shows or hides each.
- A page whose web engine ends by itself comes back: the mail, the editor and the picture of a mail. One that ends it
  each time is given up, and says so.
- The journal in a window of its own, with a button that copies it, offered beside every error and before signing in,
  but not on the lock.
- Another DNS server than Quad9 can be chosen, in the settings and before signing in, for networks that block it:
  Cloudflare, Google, OpenDNS, one's own (DNS over HTTPS or plain) or the system's. Quad9 stays the default, the app
  never changes it by itself, and Proton's keys are checked whichever is used.

### Changed

- Mail is drawn by [Blitz](https://github.com/DioxusLabs/blitz), an engine written in Rust that runs inside the app and
  fetches nothing. The system's web view can be chosen in the settings instead.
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

- The door through which a second start hands its link to the running app lies in a folder no other account may enter.
  On macOS and Linux any account of the computer could take it first, receive each link and keep the app from starting.
- A login item is refused on macOS and Linux for a program in a folder anyone may write: another account could have put
  its own program there.
- `curve25519-dalek` 5.1.0, under the Tor client: wrong results on one backend
  ([RUSTSEC-2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620)). Proton's library still brings 4.1.3, which
  builds that backend only on a nightly compiler; the app is built with the stable one.
- `cookie` 0.18.3: two private cookies could be sealed with the same nonce in processes that fork
  ([RUSTSEC-2026-0594](https://rustsec.org/advisories/RUSTSEC-2026-0594)). The app builds without that part.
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

[Unreleased]: https://github.com/koval01/pm-light/compare/v0.7.0...HEAD
[0.7.0]: https://github.com/koval01/pm-light/compare/v0.6.1...v0.7.0
[0.6.1]: https://github.com/koval01/pm-light/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/koval01/pm-light/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/koval01/pm-light/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/koval01/pm-light/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/koval01/pm-light/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/koval01/pm-light/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/koval01/pm-light/releases/tag/v0.1.0
