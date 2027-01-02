"""Drives the app on macOS and Windows with the system's own pointer and keys, and looks at what the system shows.

The app is a debug build started with `--check-systems=<folder>` (app/src/window_check/system_check.rs): a made-up
mailbox, and on GitHub's fresh machines no account, so nothing is sent anywhere. What is checked is what it shares with
the system, which no test without one can see: the menus, the windows, the count on its icon, the tray, a second start, a
link, notifications, dialogs, printing, both engines that draw a mail, the system's dark look and starting with the
system.

Each step says what it expects and is judged by itself; the screen is kept as a picture after each, and where one
failed. The run fails when any step did. It moves the pointer, turns the system dark and sets a login item, so it runs on
GitHub's machines alone (.github/workflows/systems.yml) and refuses to anywhere else.

    python3 -I scripts/system-check.py <program> <folder for the pictures and the report>
"""

import os
import pathlib
import re
import subprocess
import sys
import time
import traceback

# `-I` leaves the script's own folder out, where the two systems' parts lie.
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

if sys.platform == "win32":
    from system_check import windows as system
else:
    from system_check import macos as system

ROOT = pathlib.Path(__file__).resolve().parent.parent
MAC = sys.platform == "darwin"
LINK = "mailto:ann@example.com?subject=TEST"


class Failed(Exception):
    """A step that did not come out as expected, in words for the report."""


def expect(held, what):
    if not held:
        raise Failed(what)


class Program:
    """The app, and the files it is talked to through."""

    def __init__(self, path, out):
        self.path = path
        self.out = out
        self.folder = out / "talk"
        self.folder.mkdir(parents=True, exist_ok=True)
        self.log = out / "app.log"
        self.number = 0
        self.process = None

    def start(self):
        for name in ("ask", "heard", "state"):
            (self.folder / name).unlink(missing_ok=True)
        with self.log.open("ab") as log:
            self.process = subprocess.Popen(
                [self.path, f"--check-systems={self.folder}"],
                stdout=log,
                stderr=log,
                env={**os.environ, "PML_JOURNAL_ECHO": "1", "RUST_BACKTRACE": "1"},
            )
        self.ask("state", patience=60)
        # The envelope of the start flies over the window first.
        time.sleep(4)
        self.ask("mailbox")
        time.sleep(1)

    def runs(self):
        return self.process is not None and self.process.poll() is None

    def put(self, word):
        """Under another name first: the app never reads half of it."""
        coming = self.folder / "ask.part"
        coming.write_text(f"{self.number} {word}", encoding="utf-8")
        os.replace(coming, self.folder / "ask")

    def say(self, word):
        """Hands over a word and returns once the app has heard it. A menu or a dialog may hold the app from then on."""
        self.number += 1
        self.put(word)
        self._wait("heard", str(self.number), 20, word)

    def answer(self, patience=20):
        """How the app stands after the last word."""
        text = self._wait("state", f"number={self.number}\n", patience, "its answer")
        state = dict(line.split("=", 1) for line in text.splitlines())
        expect(state["known"] == "true", "the app does not know the word")
        return state

    def ask(self, word, patience=20):
        if word == "state" and self.number == 0:
            # The first word of all waits for the window to come up.
            deadline = time.monotonic() + patience
            self.number += 1
            self.put(word)
            self._wait("state", f"number={self.number}\n", deadline - time.monotonic(), word)
            return self.answer()
        self.say(word)
        return self.answer(patience)

    def _wait(self, name, start, patience, word):
        deadline = time.monotonic() + patience
        while time.monotonic() < deadline:
            try:
                text = (self.folder / name).read_text(encoding="utf-8")
                if text.startswith(start):
                    return text
            except OSError:
                pass
            expect(self.runs(), f"the app ended at {word!r} with {self.process.poll()}")
            time.sleep(0.02)
        raise Failed(f"the app did not answer {word!r} in {patience:.0f} s")

    def until(self, what, held, patience=5):
        """Asks how the app stands until `held` says yes."""
        deadline = time.monotonic() + patience
        while True:
            state = self.ask("state")
            if held(state):
                return state
            expect(time.monotonic() < deadline, f"{what}: not in {patience} s")
            time.sleep(0.15)

    def second_start(self, *arguments):
        done = subprocess.run([self.path, *arguments], timeout=30, capture_output=True, check=False)
        expect(done.returncode == 0, f"the second start ended with {done.returncode}")

    def journal(self):
        return self.log.read_text(encoding="utf-8", errors="replace")

    def stop(self):
        if self.runs():
            self.process.kill()
        if self.process:
            self.process.wait(10)
        system.end_copies(self.path)


def soon(held, patience=3):
    """Whether `held` comes true in time."""
    deadline = time.monotonic() + patience
    while time.monotonic() < deadline:
        if held():
            return True
        time.sleep(0.04)
    return False


def place(state, name):
    x, y = state[name].split()
    return int(x), int(y)


def comes_to_front(app, how):
    app.until(how, lambda state: state["visible"] == "true" and state["minimised"] == "false")
    expect(soon(lambda: system.in_front(app.process.pid)), f"{how}: another window stayed in front")
    # A window still flying out of the Dock takes no click.
    time.sleep(1)


# The steps. Each gets the app in its mailbox, and leaves it so.


def menus_open_at_the_first_click(app, button, wait):
    state = app.ask("mail 1")
    system.move(500, 500)
    time.sleep(0.5)
    system.move(*place(state, button))
    time.sleep(wait)
    system.click()
    opened = soon(lambda: system.menu_open(app.process.pid), 2)
    if opened:
        system.shot(app.out / f"menu-{button}-{wait}.png")
        system.key("escape")
    expect(opened, f"no menu after the click; under the pointer: {system.under_the_pointer()}; the app: {app.process.pid}")
    expect(soon(lambda: not system.menu_open(app.process.pid)), "the menu stayed after Escape")
    app.ask("state")


def menu_choice(app, how, wanted):
    system.move(*place(app.ask("no-mail"), "mail"))
    app.say("choose")
    expect(soon(lambda: system.menu_open(app.process.pid)), "no menu")
    time.sleep(0.4)
    how()
    app.answer()
    soon(lambda: app.ask("state")["chosen"] == str(wanted))
    chosen = app.ask("state")["chosen"]
    expect(chosen == str(wanted), f"line {chosen} was chosen instead of {wanted}")


def second_by_keys():
    # Off the menu: it opens under the pointer, and macOS 15 takes its first line for the one pointed at.
    system.move_by(-40, -40)
    time.sleep(0.2)
    for name in ("down", "down", "return"):
        system.key(name)
        time.sleep(0.15)


def first_by_the_pointer():
    system.move_by(25, 14)
    time.sleep(0.2)
    system.click()


def count_on_the_icon(app):
    if MAC:
        # In a bundle the system shows the count only once the person has allowed notifications, which nobody here can.
        app.stop()
        system.forget()
        app.path, bundled = sys.argv[1], app.path
        app.number = 0
        try:
            app.start()
        finally:
            app.path = bundled
        expect(soon(system.in_the_dock, 90), "the app is not in the Dock")
    app.ask("unread 0")
    time.sleep(1.5)
    plain = system.badge(app.out)
    seen = [plain]
    for count, text in ((1, "1"), (27, "27"), (1200, "999+")):
        app.ask(f"unread {count}")
        # The Dock says what it shows. The taskbar gives a picture alone: another one for each count.
        came = soon(lambda: (now := system.badge(app.out)) == text or (not MAC and now not in seen), 10)
        expect(came, f"the icon does not show {text}")
        seen.append(system.badge(app.out))
        system.shot(app.out / f"count-{count}.png")
    app.ask("unread 0")
    expect(soon(lambda: system.badge(app.out) == plain, 10), "the count stays on the icon after the mail was read")
    if MAC:
        app.stop()
        system.forget()


def window_ways(app):
    for word, key in (("maximise", "maximised"), ("full-screen", "full_screen")):
        app.ask(f"{word} on")
        app.until(word, lambda state, key=key: state[key] == "true", 8)
        time.sleep(1)
        system.shot(app.out / f"window-{word}.png")
        app.ask(f"{word} off")
        app.until(f"back from {word}", lambda state, key=key: state[key] == "false", 8)
        time.sleep(1)
    app.ask("mailbox")


def second_start_brings_back(app):
    app.ask("minimise on")
    app.until("minimising", lambda state: state["minimised"] == "true")
    time.sleep(1)
    app.second_start()
    comes_to_front(app, "a second start")


def closed_window_comes_back(app):
    app.ask("tray on")
    system.close_window(app.ask("state"))
    app.until("closing the window", lambda state: state["visible"] == "false")
    expect(app.runs(), "the app quit with its window")
    app.second_start()
    comes_to_front(app, "a second start after the window closed")


def link_arrives(app):
    before = app.journal().count("a mailto link arrived")
    app.second_start(LINK)
    expect(soon(lambda: app.journal().count("a mailto link arrived") > before), "the link did not arrive")
    comes_to_front(app, "a link")


def icon_in_the_tray(app):
    app.ask("tray on")
    time.sleep(2)
    system.close_window(app.ask("state"))
    app.until("closing the window", lambda state: state["visible"] == "false")
    try:
        found = system.click_tray_icon(app.process.pid, app.out, lambda: app.ask("state")["visible"] == "true")
        expect(found, "no icon in the tray")
        comes_to_front(app, "a click on the tray's icon")
    finally:
        app.second_start()


def notification(app):
    taken = app.journal().count("the system took a notification")
    refused = app.journal().count("could not show a notification")
    app.ask("notify 3")
    came = soon(lambda: app.journal().count("the system took a notification") > taken, 15)
    system.shot(app.out / "notification.png")
    expect(app.journal().count("could not show a notification") == refused, "the system refused the notification")
    expect(came, "the system did not take the notification in 15 s")


def cancel_in(language):
    """The word on the button that says no, as the app has it."""
    words = (ROOT / f"app/lang/{language}/LC_MESSAGES/pm-light.po").read_text(encoding="utf-8")
    return re.search(r'^msgid "Cancel"\nmsgstr "(.+)"$', words, re.MULTILINE)[1]


def question(app, language):
    no = "Cancel" if language == "en" else cancel_in(language)
    for key, answered in (("return", "yes"), ("escape", "no")):
        before = system.windows(app.process.pid)
        app.say(f"question {no}")
        shown = soon(lambda: len(system.windows(app.process.pid)) > len(before), 60)
        if MAC and not shown:
            system.stands_at(app.process.pid, app.out / f"stands-at-{language}.txt")
        expect(shown, "no question on the screen")
        time.sleep(0.7)
        system.shot(app.out / f"question-{language}-{answered}.png")
        system.key(key)
        expect(app.answer()["answered"] == answered, f"{key} did not answer {answered}")


def file_dialog(app):
    before = len(system.windows(app.process.pid))
    app.say("file")
    shown = soon(lambda: len(system.windows(app.process.pid)) > before, 60)
    time.sleep(3)
    system.shot(app.out / "file-dialog.png")
    expect(shown, "no dialog for files on the screen")
    system.key("escape")
    expect(app.answer()["answered"] == "no file", "the dialog for files chose one")
    expect(soon(lambda: len(system.windows(app.process.pid)) <= before, 10), "the dialog for files stayed")


def own_windows(app):
    for word in ("journal", "dns", "text", "moment"):
        before = len(system.windows(app.process.pid))
        app.ask(word)
        expect(soon(lambda: len(system.windows(app.process.pid)) > before, 10), f"no window for {word}")
        time.sleep(0.8)
        system.shot(app.out / f"window-{word}.png")
        app.ask("shut")
        expect(soon(lambda: len(system.windows(app.process.pid)) <= before), f"the window for {word} stayed")
    comes_to_front(app, "the main window after the others")


def printing(app):
    shown = len(system.windows(app.process.pid))
    app.say("print")
    appeared = soon(lambda: len(system.windows(app.process.pid)) > shown, 12)
    # On Windows the page comes into the window first, and the engine's panel over it.
    time.sleep(1.5 if MAC else 6)
    system.shot(app.out / "print-panel.png")
    expect(appeared, "the system's print panel did not come up")
    if MAC:
        system.refuse()
    panel = system.picture(app.out)
    system.key("escape")
    time.sleep(1.5)
    system.shot(app.out / "print-escaped.png")
    if not MAC:
        # The window is the app's own and would stand there without a panel too. Escape leaves the panel alone, and only
        # the page under it is left: with no panel nothing changes. The person then closes the window.
        left = system.windows(app.process.pid)[shown:]
        expect(left, "the window of the printout went with Escape")
        expect(system.picture(app.out) != panel, "no print panel stood in the window of the printout")
        for name in left:
            system.close_named(name)
    app.answer(30)
    expect(soon(lambda: len(system.windows(app.process.pid)) <= shown, 5), "something of the printout stayed")
    comes_to_front(app, "the main window after printing")


def mail_in(app, engine):
    app.ask("no-mail")
    time.sleep(0.5)
    empty = system.picture(app.out)
    links = app.journal().count("opening a https link")
    state = app.ask(f"mail {engine}")
    time.sleep(3)
    drawn = system.picture(app.out)
    system.shot(app.out / f"mail-engine-{engine}.png")
    expect(drawn != empty, "no mail on the screen")
    system.move(*place(state, "mail"))
    system.scroll(-5)
    moved = soon(lambda: system.picture(app.out) != drawn, 6)
    system.shot(app.out / f"mail-engine-{engine}-scrolled.png")
    expect(moved, "the mail does not scroll")
    expect(app.journal().count("opening a https link") == links, "the app opened a page of its own in the browser")


def engine_comes_back(app):
    app.ask("no-mail")
    state = app.ask("mail 0")
    time.sleep(3)
    heard = app.journal().count("the engine behind")
    ended = system.end_engine(app.process.pid)
    expect(ended, "no process of the engine was found")
    time.sleep(5)
    system.shot(app.out / "engine-back.png")
    expect(app.journal().count("the engine behind") > heard, "the app did not hear of it")
    expect(system.end_engine(app.process.pid, look_only=True), "the engine did not start again")
    # An empty page has nothing to scroll.
    back = system.picture(app.out)
    system.move(*place(state, "mail"))
    system.scroll(-5)
    scrolled = soon(lambda: system.picture(app.out) != back, 6)
    system.shot(app.out / "engine-back-scrolled.png")
    expect(scrolled, "the engine came back without the mail")
    app.ask("no-mail")


def dark_look(app):
    was = app.ask("state")["dark"]
    try:
        system.dark(was != "true")
        if not soon(lambda: app.ask("state")["dark"] != was, 8):
            system.dark(was != "true")
            again = soon(lambda: app.ask("state")["dark"] != was, 4)
            raise Failed(f"the system's other look: not in 8 s, {'but' if again else 'nor'} when told again")
        time.sleep(1)
        system.shot(app.out / "other-look.png")
    finally:
        system.dark(was == "true")
    app.until("the system's look again", lambda state: state["dark"] == was, 8)


def starts_with_the_system(app):
    expect(app.ask("login on")["starts_with_system"] == "true", "starting with the system was not set")
    expect(system.login_item(), "the system knows of no such start")
    expect(app.ask("login off")["starts_with_system"] == "false", "starting with the system stayed on")
    expect(not system.login_item(), "the system still starts the app")


def quits_with_its_window(app):
    if MAC:
        # There the app stays in the Dock without its window, as every other does.
        system.key("q", command=True)
    else:
        app.ask("tray off")
        system.close_window(app.ask("state"))
    expect(soon(lambda: not app.runs(), 10), "the app did not quit")
    expect(app.process.returncode == 0, f"the app ended with {app.process.returncode}")


STEPS = [
    *(
        (f"The {button} menu opens at the first click, {wait} s after the pointer came", menus_open_at_the_first_click, (button, wait))
        for _ in range(2)
        for button in ("more", "snooze")
        for wait in (0.05, 0.3, 0.7, 1.5)
    ),
    ("A menu's line is chosen with the keys", menu_choice, (second_by_keys, 2)),
    ("A menu's line is chosen with the pointer", menu_choice, (first_by_the_pointer, 1)),
    ("A menu left with Escape chooses nothing", menu_choice, (lambda: system.key("escape"), 0)),
    ("The count comes onto the icon and goes", count_on_the_icon, ()),
    ("The window fills the screen and comes back", window_ways, ()),
    ("A second start brings back a minimised window", second_start_brings_back, ()),
    ("A closed window leaves the app running and comes back", closed_window_comes_back, ()),
    ("A mailto: link reaches the running app", link_arrives, ()),
    ("The tray's icon brings the window back", icon_in_the_tray, ()),
    ("A notification is taken by the system", notification, ()),
    *(
        (f"A question is answered with the keys, its words in '{language}'", question, (language,))
        for language in ("en", "de", "es", "fr", "ja", "pt", "ru")
    ),
    ("The dialog for files opens and is left", file_dialog, ()),
    ("The app's own windows open and close", own_windows, ()),
    ("A mail drawn by the system's engine shows and scrolls", mail_in, (0,)),
    ("A mail drawn by Blitz shows and scrolls", mail_in, (1,)),
    ("The system's engine comes back after its process ended", engine_comes_back, ()),
    ("The app follows the system's dark look", dark_look, ()),
    ("The app is set to start with the system", starts_with_the_system, ()),
    ("The print panel comes up and is left", printing, ()),
    ("The app quits", quits_with_its_window, ()),
]


def main():
    # A machine of somebody's own that runs GitHub's jobs says "self-hosted".
    if os.environ.get("GITHUB_ACTIONS") != "true" or os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted":
        sys.exit("This check takes the pointer and changes the system's settings: it runs on GitHub's machines alone.")
    out = pathlib.Path(sys.argv[2]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    app = Program(str(system.installed(pathlib.Path(sys.argv[1]).resolve())), out)
    system.prepare()
    lines, failed = [f"{system.name()}", ""], 0
    for number, (title, step, more) in enumerate(STEPS, 1):
        began = time.monotonic()
        system.clear()
        try:
            if not app.runs():
                app.number = 0
                app.start()
            step(app, *more)
            said = "ok"
        except Failed as why:
            said = f"FAILED: {why}"
        except Exception:  # noqa: BLE001 - a step that breaks must not hide what comes after it
            said = f"FAILED: {traceback.format_exc(limit=-2)}"
        if said != "ok":
            failed += 1
            system.shot(out / f"failed-{number:02}.png")
            # Whatever a failed step left open must not fail the next one.
            app.stop()
            system.tidy()
        line = f"{number:02} {title}: {said} ({time.monotonic() - began:.1f} s)"
        print(line, flush=True)
        lines.append(f"- {line}")
    app.stop()
    lines += ["", f"{len(STEPS) - failed} of {len(STEPS)} as expected"]
    print(lines[-1])
    (out / "report.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
