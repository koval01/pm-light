"""What `system-check.py` does and sees on macOS: the pointer and keys as CoreGraphics posts them, the windows it lists,
`screencapture` for pictures, and System Events for what only accessibility names, the Dock and the menu bar."""

import ctypes
import ctypes.util
import hashlib
import pathlib
import platform
import plistlib
import shutil
import subprocess
import time

graphics = ctypes.CDLL("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics")
core = ctypes.CDLL("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation")


class Point(ctypes.Structure):
    _fields_ = [("x", ctypes.c_double), ("y", ctypes.c_double)]


pointer = ctypes.c_void_p
graphics.CGEventCreateMouseEvent.restype = pointer
graphics.CGEventCreateMouseEvent.argtypes = [pointer, ctypes.c_uint32, Point, ctypes.c_uint32]
graphics.CGEventCreateKeyboardEvent.restype = pointer
graphics.CGEventCreateKeyboardEvent.argtypes = [pointer, ctypes.c_uint16, ctypes.c_bool]
graphics.CGEventCreateScrollWheelEvent.restype = pointer
graphics.CGEventCreateScrollWheelEvent.argtypes = [pointer, ctypes.c_uint32, ctypes.c_uint32, ctypes.c_int32]
graphics.CGEventSetFlags.argtypes = [pointer, ctypes.c_uint64]
graphics.CGEventPost.argtypes = [ctypes.c_uint32, pointer]
graphics.CGEventCreate.restype = pointer
graphics.CGEventCreate.argtypes = [pointer]
graphics.CGEventGetLocation.restype = Point
graphics.CGEventGetLocation.argtypes = [pointer]
graphics.CGWindowListCopyWindowInfo.restype = pointer
graphics.CGWindowListCopyWindowInfo.argtypes = [ctypes.c_uint32, ctypes.c_uint32]
core.CFArrayGetCount.restype = ctypes.c_long
core.CFArrayGetCount.argtypes = [pointer]
core.CFArrayGetValueAtIndex.restype = pointer
core.CFArrayGetValueAtIndex.argtypes = [pointer, ctypes.c_long]
core.CFDictionaryGetValue.restype = pointer
core.CFDictionaryGetValue.argtypes = [pointer, pointer]
core.CFNumberGetValue.argtypes = [pointer, ctypes.c_long, pointer]
core.CFStringCreateWithCString.restype = pointer
core.CFStringCreateWithCString.argtypes = [pointer, ctypes.c_char_p, ctypes.c_uint32]
core.CFRelease.argtypes = [pointer]

KEYS = {"escape": 53, "return": 36, "down": 125, "q": 12}
COMMAND = 1 << 20
LONG = 4
UTF8 = 0x08000100
ON_SCREEN = 1
# The levels of windows: an ordinary one, a dialog over others, and a menu opened in a window.
ORDINARY, MODAL, MENU = 0, 8, 101
OWNER = core.CFStringCreateWithCString(None, b"kCGWindowOwnerPID", UTF8)
LAYER = core.CFStringCreateWithCString(None, b"kCGWindowLayer", UTF8)
NUMBER = core.CFStringCreateWithCString(None, b"kCGWindowNumber", UTF8)


def post(event):
    graphics.CGEventPost(0, event)
    core.CFRelease(event)


def script(text):
    done = subprocess.run(["osascript", "-e", text], capture_output=True, text=True, timeout=60, check=False)
    return done.stdout.strip()


def name():
    return f"macOS {platform.mac_ver()[0]} on {platform.machine()}"


def installed(program):
    """The program in a bundle, as a person has it: as a bare file it is another kind of program to the system."""
    bundle = program.parent / "pm-light.app"
    inside = bundle / "Contents/MacOS/pm-light"
    inside.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(program, inside)
    about = {
        "CFBundleExecutable": "pm-light",
        "CFBundleIdentifier": "org.koval-dev.pm-light",
        "CFBundleName": "PM Light",
        "CFBundlePackageType": "APPL",
        "LSMinimumSystemVersion": "13.3",
        "NSHighResolutionCapable": True,
    }
    (bundle / "Contents/Info.plist").write_bytes(plistlib.dumps(about))
    subprocess.run(["codesign", "--force", "--sign", "-", str(bundle)], check=True)
    return inside


def forget():
    """Takes the app's entry out of the Keychain, where the bundle and the bare file are two programs: the system would ask
    for a password over the window."""
    for _ in range(10):
        gone = subprocess.run(["security", "delete-generic-password", "-s", "org.koval-dev.pm-light"], capture_output=True, check=False)
        if gone.returncode:
            return


def clear():
    """Nothing of the system's comes over the app by itself."""


def prepare():
    dark(on=False)
    # On GitHub's Intel Macs with macOS 26 the system's service for icons does not answer, and with it neither the Dock nor
    # any dialog comes: the app stood in `-[NSAlert init]`, waiting for it. It starts again by itself.
    subprocess.run(["sudo", "-n", "killall", "iconservicesd", "iconservicesagent"], capture_output=True, check=False)
    # Whether the Dock takes a program of Apple's own: on GitHub's Intel Macs with macOS 26 it did not take the app.
    subprocess.run(["open", "-a", "TextEdit"], check=False)
    began = time.monotonic()
    while not in_the_dock("TextEdit") and time.monotonic() - began < 40:
        time.sleep(0.5)
    print(f"TextEdit in the Dock: {in_the_dock('TextEdit')} after {time.monotonic() - began:.0f} s", flush=True)
    subprocess.run(["killall", "TextEdit"], check=False)


def end_copies(program):
    """The app starts itself again after a panic: that copy would turn the next one away."""
    subprocess.run(["pkill", "-9", "-f", str(program)], check=False)


def stands_at(pid, file):
    """Where the app's threads stand, for a step in which it does not answer, and whether the system's own question comes."""
    subprocess.run(["sample", str(pid), "2", "-file", str(file)], capture_output=True, timeout=60, check=False)
    began = time.monotonic()
    script('tell application "System Events" to display dialog "TEST" giving up after 1')
    print(f"a question of the system's own took {time.monotonic() - began:.0f} s", flush=True)


def refuse():
    """macOS 26 asks over the print panel whether the app may look for devices on the network."""
    script(
        'tell application "System Events" to tell process "UserNotificationCenter" to click '
        '(first button of window 1 whose name starts with "Don")'
    )
    time.sleep(1)


def tidy():
    key("escape")
    time.sleep(0.5)


def where():
    event = graphics.CGEventCreate(None)
    at = graphics.CGEventGetLocation(event)
    core.CFRelease(event)
    return at


def mouse(kind, at):
    post(graphics.CGEventCreateMouseEvent(None, kind, at, 0))


def move(x, y):
    mouse(5, Point(x, y))


def move_by(x, y):
    at = where()
    move(at.x + x, at.y + y)


def click():
    at = where()
    mouse(1, at)
    time.sleep(0.06)
    mouse(2, at)


def scroll(steps):
    post(graphics.CGEventCreateScrollWheelEvent(None, 1, 1, steps))


def key(what, command=False):
    for down in (True, False):
        event = graphics.CGEventCreateKeyboardEvent(None, KEYS[what], down)
        graphics.CGEventSetFlags(event, COMMAND if command else 0)
        post(event)
        time.sleep(0.05)


def listed():
    """Each window on the screen, the front one first: its process, its level and its number."""
    found = []
    everything = graphics.CGWindowListCopyWindowInfo(ON_SCREEN, 0)
    for index in range(core.CFArrayGetCount(everything)):
        about = core.CFArrayGetValueAtIndex(everything, index)
        values = []
        for what in (OWNER, LAYER, NUMBER):
            value = ctypes.c_longlong()
            core.CFNumberGetValue(core.CFDictionaryGetValue(about, what), LONG, ctypes.byref(value))
            values.append(value.value)
        found.append(tuple(values))
    core.CFRelease(everything)
    return found


def windows(pid):
    return [number for owner, layer, number in listed() if owner == pid and ORDINARY <= layer <= MODAL]


def in_front(pid):
    front = next((owner for owner, layer, _ in listed() if layer == ORDINARY), None)
    return front == pid


def under_the_pointer():
    """What is in front now, for the report of a click that came to nothing."""
    return f"front windows {listed()[:4]}"


def menu_open(pid):
    return any(owner == pid and layer == MENU for owner, layer, _ in listed())


def close_window(state):
    """Presses the red button at the window's top left, by the place of the mail's middle."""
    x, y = map(int, state["mail"].split())
    left, top = x - (float(state["width"]) - 250), y - float(state["height"]) / 2
    move(left + 20, top + 20)
    time.sleep(0.3)
    click()


def shot(path):
    subprocess.run(["screencapture", "-x", str(path)], timeout=60, check=False)


def picture(out):
    """The screen below the menu bar, whose clock changes, and above the Dock. Big enough for the window of a big screen,
    which does not stand in the corner."""
    path = pathlib.Path(out) / "compared.png"
    path.unlink(missing_ok=True)
    subprocess.run(["screencapture", "-x", "-R", f"0,40,{min(1230, graphics.CGDisplayPixelsWide(graphics.CGMainDisplayID()))},560", str(path)], timeout=60, check=False)
    return hashlib.sha256(path.read_bytes()).hexdigest() if path.exists() else None


def in_the_dock(other=None):
    named = f'name is "{other}"' if other else 'name is "PM Light" or name is "pm-light"'
    return script(f'tell application "System Events" to tell process "Dock" to exists (first UI element of list 1 whose {named})') == "true"


def badge(out):
    """What the Dock says on the app's icon."""
    del out
    return script(
        'tell application "System Events" to tell process "Dock" to get value of attribute "AXStatusLabel" of '
        '(first UI element of list 1 whose name is "PM Light" or name is "pm-light")'
    )


def click_tray_icon(pid, out, came):
    del out, came
    at = script(
        f'tell application "System Events" to tell (first process whose unix id is {int(pid)}) to '
        "get {position, size} of menu bar item 1 of menu bar 2"
    )
    numbers = [int(part) for part in at.replace(",", " ").split() if part.lstrip("-").isdigit()]
    if len(numbers) != 4:
        return False
    move(numbers[0] + numbers[2] / 2, numbers[1] + numbers[3] / 2)
    time.sleep(0.3)
    click()
    return True


def print_panel(pid, shown, before, out):
    del before, out
    return len(windows(pid)) > shown


def end_engine(pid, look_only=False):
    """Ends WebKit's page processes; no other program on GitHub's Macs has any. True when there were some."""
    del pid
    found = subprocess.run(["pgrep", "-f", "com.apple.WebKit.WebContent"], capture_output=True, text=True, check=False)
    numbers = found.stdout.split()
    if numbers and not look_only:
        subprocess.run(["kill", "-9", *numbers], check=False)
    return bool(numbers)


def dark(on):
    script(f'tell application "System Events" to tell appearance preferences to set dark mode to {str(on).lower()}')


def login_item():
    folder = pathlib.Path.home() / "Library/LaunchAgents"
    return any("pm-light" in path.read_text(errors="replace") for path in folder.glob("*.plist"))
