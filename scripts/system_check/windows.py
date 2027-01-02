"""What `system-check.py` does and sees on Windows: the pointer and keys as `user32` sends them, the windows it lists, and
PowerShell for pictures of the screen and for what only UI Automation names, the taskbar and the tray."""

import ctypes
import hashlib
import pathlib
import platform
import subprocess
import time
from ctypes import wintypes

user32 = ctypes.WinDLL("user32")
user32.FindWindowExW.restype = wintypes.HWND
user32.FindWindowExW.argtypes = [wintypes.HWND, wintypes.HWND, wintypes.LPCWSTR, wintypes.LPCWSTR]
user32.GetForegroundWindow.restype = wintypes.HWND
user32.WindowFromPoint.restype = wintypes.HWND
user32.WindowFromPoint.argtypes = [wintypes.POINT]
EACH = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
KEYS = {"escape": 0x1B, "return": 0x0D, "down": 0x28}
NAME = "PM Light"
CLOSE = 0x0010
FIND = """
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$root = [System.Windows.Automation.AutomationElement]::RootElement
$all = [System.Windows.Automation.Condition]::TrueCondition
function Within($class) {
  $root.FindAll('Children', $all) | Where-Object { $_.Current.ClassName -eq $class } |
    ForEach-Object { $_.FindAll('Descendants', $all) }
}
"""


def powershell(script):
    done = subprocess.run(
        ["powershell", "-NoProfile", "-NonInteractive", "-Command", script], capture_output=True, text=True, timeout=60, check=False
    )
    return done.stdout.strip()


def name():
    return f"Windows {platform.version()} on {platform.machine()}"


def installed(program):
    return program


def clear():
    """Windows 11 opens a console that asks to install its Linux, minutes after the start and over everything."""
    subprocess.run(["taskkill", "/F", "/IM", "wsl.exe"], capture_output=True, check=False)
    window = None
    while True:
        # Its window stays when it has ended.
        window = user32.FindWindowExW(None, window, "CASCADIA_HOSTING_WINDOW_CLASS", None)
        if not window:
            return
        text = ctypes.create_unicode_buffer(200)
        user32.GetWindowTextW(wintypes.HWND(window), text, 200)
        if "wsl" in text.value.lower():
            user32.PostMessageW(wintypes.HWND(window), CLOSE, 0, 0)


def prepare():
    user32.SetProcessDPIAware()
    # Server 2022 greets with windows of its own over the app's, Edge with its first start, and Windows 11 with its
    # questions on privacy, over the whole screen.
    powershell(
        r"""Get-Process SystemProperties*, ServerManager -ErrorAction SilentlyContinue | Stop-Process -Force
foreach ($rule in @('Edge', 'HideFirstRunExperience'), @('Windows\OOBE', 'DisablePrivacyExperience')) {
  $key = "HKLM:\SOFTWARE\Policies\Microsoft\$($rule[0])"
  New-Item $key -Force | Out-Null
  Set-ItemProperty $key $rule[1] 1 -Type DWord
}
# Whatever starts wsl.exe starts a program without a window instead (see `clear`).
$key = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\wsl.exe'
New-Item $key -Force | Out-Null
Set-ItemProperty $key Debugger 'systray.exe'"""
    )
    move(500, 400)
    for _ in range(4):
        over = under_the_pointer()
        if not over.startswith("Windows.UI.Core.CoreWindow"):
            break
        print(f"over the whole screen: {over}", powershell(f"(Get-Process -Id {over.split()[-1]}).Name"), flush=True)
        powershell(f"Stop-Process -Id {over.split()[-1]} -Force")
        time.sleep(4)


def end_copies(program):
    """The app starts itself again after a panic: that copy would turn the next one away."""
    powershell(f"Stop-Process -Name '{pathlib.Path(program).stem}' -Force -ErrorAction SilentlyContinue")


def tidy():
    key("escape")
    time.sleep(0.5)
    # Who started it is told, should it have been the app.
    edge = powershell(
        """$all = Get-CimInstance Win32_Process
$all | Where-Object { $_.Name -eq 'msedge.exe' -and $_.CommandLine -notmatch '--type=' } | ForEach-Object {
  $by = $_.ParentProcessId
  "$(($all | Where-Object ProcessId -eq $by).Name) started $($_.CommandLine)"
}
Stop-Process -Name msedge, wsl -Force -ErrorAction SilentlyContinue"""
    )
    if edge:
        print(f"Edge was open: {edge}", flush=True)


def move(x, y):
    user32.SetCursorPos(int(x), int(y))
    # A move of no length: the system tells the window of a pointer put there only once it moves.
    user32.mouse_event(0x0001, 0, 0, 0, 0)


def move_by(x, y):
    at = wintypes.POINT()
    user32.GetCursorPos(ctypes.byref(at))
    move(at.x + x, at.y + y)


def click():
    user32.mouse_event(0x0002, 0, 0, 0, 0)
    time.sleep(0.06)
    user32.mouse_event(0x0004, 0, 0, 0, 0)


def scroll(steps):
    user32.mouse_event(0x0800, 0, 0, ctypes.c_uint32(steps * 120).value, 0)


def press(code, up):
    user32.keybd_event(code, 0, 2 if up else 0, 0)


def key(what, command=False):
    del command
    press(KEYS[what], up=False)
    time.sleep(0.05)
    press(KEYS[what], up=True)


def owner(window):
    number = wintypes.DWORD()
    user32.GetWindowThreadProcessId(wintypes.HWND(window), ctypes.byref(number))
    return number.value


def titles(pid):
    found = []

    def each(window, _):
        if owner(window) == pid and user32.IsWindowVisible(wintypes.HWND(window)):
            text = ctypes.create_unicode_buffer(200)
            user32.GetWindowTextW(wintypes.HWND(window), text, 200)
            if text.value:
                found.append((window, text.value))
        return True

    user32.EnumWindows(EACH(each), 0)
    return found


def windows(pid):
    """The windows of the app in sight, the main one first."""
    return sorted((text for _, text in titles(pid)), key=lambda text: text != NAME)


def close_named(text):
    window = user32.FindWindowExW(None, None, None, text)
    if window:
        user32.PostMessageW(wintypes.HWND(window), CLOSE, 0, 0)


def in_front(pid):
    return owner(user32.GetForegroundWindow()) == pid


def under_the_pointer():
    """The window that would get a click now, for the report of one that came to nothing."""
    at = wintypes.POINT()
    user32.GetCursorPos(ctypes.byref(at))
    window = user32.WindowFromPoint(at)
    text = ctypes.create_unicode_buffer(200)
    user32.GetClassNameW(wintypes.HWND(window), text, 200)
    return f"{text.value} of process {owner(window)}"


def menu_open(pid):
    window = None
    while True:
        window = user32.FindWindowExW(None, window, "#32768", None)
        if not window:
            return False
        if user32.IsWindowVisible(wintypes.HWND(window)) and owner(window) == pid:
            return True


def close_window(state):
    """Presses the cross at the window's top right, by the place of the mail's middle."""
    x, y = map(int, state["mail"].split())
    scale = float(state["scale"])
    move(x + (250 - 23) * scale, y - (float(state["height"]) / 2 + 15) * scale)
    time.sleep(0.3)
    click()


def shot(path, area="[System.Windows.Forms.Screen]::PrimaryScreen.Bounds"):
    powershell(
        f"""Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$area = {area}
$shot = New-Object System.Drawing.Bitmap $area.Width, $area.Height
[System.Drawing.Graphics]::FromImage($shot).CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
$shot.Save('{path}')"""
    )


def hash_of(out, area):
    path = pathlib.Path(out) / "compared.png"
    path.unlink(missing_ok=True)
    shot(path, area)
    return hashlib.sha256(path.read_bytes()).hexdigest() if path.exists() else None


def picture(out):
    """The screen without the taskbar, whose clock changes, and the corner where notifications come."""
    return hash_of(out, "(New-Object System.Drawing.Rectangle 0, 0, 840, 560)")


def badge(out):
    """The app's button on the taskbar, as a picture."""
    place = powershell(
        FIND
        + f"""$button = Within 'Shell_TrayWnd' | Where-Object {{ $_.Current.Name -like '{NAME}*' -and $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Button' -and $_.Current.BoundingRectangle.Width -gt 30 }} | Select-Object -First 1
if ($button) {{ $r = $button.Current.BoundingRectangle; "$([int]$r.X), $([int]$r.Y), $([int]$r.Width), $([int]$r.Height)" }}"""
    )
    # Server 2022 names no button: the part of the taskbar with all of them, without the clock.
    return hash_of(out, f"(New-Object System.Drawing.Rectangle {place or '370, 728, 440, 40'})")


def click_each(came):
    """Server 2022 names no icon under the arrow: each is pressed until the app has come. Those of copies that were killed
    go as the pointer passes over them first."""
    panel = user32.FindWindowExW(None, None, "NotifyIconOverflowWindow", None)
    area = wintypes.RECT()

    def places():
        if not panel or not user32.IsWindowVisible(wintypes.HWND(panel)):
            return []
        user32.GetWindowRect(wintypes.HWND(panel), ctypes.byref(area))
        return [(x, y) for y in range(area.top + 24, area.bottom - 10, 40) for x in range(area.left + 24, area.right - 10, 40)]

    for _ in range(3):
        for x, y in places():
            move(x, y)
            time.sleep(0.1)
    for x, y in reversed(places()):
        if (x, y) not in places():
            continue
        move(x, y)
        time.sleep(0.2)
        click()
        time.sleep(0.8)
        if came():
            return True
    return False


def click_tray_icon(pid, out, came):
    """Presses the app's icon, first among those in sight, then under the arrow."""
    look = f"""$icon = 'Shell_TrayWnd', 'NotifyIconOverflowWindow', 'TopLevelWindowForOverflowXamlIsland' | ForEach-Object {{ Within $_ }} |
  Where-Object {{ $_.Current.Name -like '{NAME}*' -and $_.Current.BoundingRectangle.Width -gt 0 -and $_.Current.BoundingRectangle.Width -lt 42 }} | Select-Object -First 1
if ($icon) {{ $r = $icon.Current.BoundingRectangle; "$([int]($r.X + $r.Width / 2)) $([int]($r.Y + $r.Height / 2))" }}"""
    # The arrow has no name on Server 2022, where it is the one plain button beside the icons.
    arrow = """$arrow = Within 'Shell_TrayWnd' | Where-Object { $_.Current.Name -match 'hidden icons|Notification Chevron' -or ($_.Current.ClassName -eq 'Button' -and -not $_.Current.Name) } | Select-Object -First 1
if ($arrow) { $r = $arrow.Current.BoundingRectangle; "$([int]($r.X + $r.Width / 2)) $([int]($r.Y + $r.Height / 2))" }"""
    del pid
    at = powershell(FIND + look)
    if not at:
        where = powershell(FIND + arrow)
        if not where:
            named = powershell(FIND + "Within 'Shell_TrayWnd' | ForEach-Object { $_.Current.Name + ' | ' + $_.Current.ClassName }")
            print(f"the taskbar holds: {named}", flush=True)
            return False
        move(*map(int, where.split()))
        click()
        time.sleep(1.5)
        shot(pathlib.Path(out) / "tray-opened.png")
        at = powershell(FIND + look)
    if not at:
        return click_each(came)
    move(*map(int, at.split()))
    time.sleep(0.3)
    click()
    return True


def print_panel(pid, shown, before, out):
    """The engine draws its panel inside the app's window: a new window of the app, or its picture changed."""
    return len(windows(pid)) > shown or picture(out) != before


def end_engine(pid, look_only=False):
    """Ends the page processes of WebView2 under the app; true when there were any."""
    act = "" if look_only else "| ForEach-Object { Stop-Process -Id $_.ProcessId -Force; $_ }"
    found = powershell(
        f"""$all = Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'"
$own = @($all | Where-Object ParentProcessId -eq {int(pid)}).ProcessId
@($all | Where-Object {{ $_.CommandLine -match '--type=renderer' -and $own -contains $_.ParentProcessId }} {act}).Count"""
    )
    return found.isdigit() and int(found) > 0


def dark(on):
    """By the system's own theme, as the person's choice of one does it; where there is none, by its setting."""
    theme = pathlib.Path(r"C:\Windows\Resources\Themes") / ("dark.theme" if on else "aero.theme")
    if pathlib.Path(r"C:\Windows\Resources\Themes\dark.theme").exists():
        powershell(f"Start-Process '{theme}'; Start-Sleep 3; Stop-Process -Name SystemSettings -Force -ErrorAction SilentlyContinue")
        return
    powershell(
        f"""$key = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize'
Set-ItemProperty $key AppsUseLightTheme {0 if on else 1} -Type DWord
Add-Type -Namespace N -Name U -MemberDefinition '[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, string l, uint f, uint t, out IntPtr r);'
$r = [IntPtr]::Zero
[N.U]::SendMessageTimeoutW([IntPtr]0xffff, 0x1A, [IntPtr]::Zero, 'ImmersiveColorSet', 2, 2000, [ref]$r) | Out-Null"""
    )


def login_item():
    """GitHub's user is an administrator, for whom it goes to the whole computer's list instead of the person's."""
    return bool(
        powershell(
            r"""'HKCU:', 'HKLM:' | ForEach-Object { (Get-ItemProperty "$_\Software\Microsoft\Windows\CurrentVersion\Run").PSObject.Properties } | Where-Object { $_.Value -like '*pm-light*' } | ForEach-Object { $_.Name }"""
        )
    )
