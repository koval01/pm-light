#!/usr/bin/env python3
"""Packs the Windows program for the Microsoft Store, from packaging/windows. Run on Windows, with the Windows SDK.

    python3 -I scripts/pack-msix.py <pm-light.exe> <version> <out.msix>
    python3 -I scripts/pack-msix.py --self-test

The package is not signed: the Store signs it, and nothing else installs it as it is.
"""

import hashlib
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ElementTree

ROOT = pathlib.Path(__file__).resolve().parent.parent
PARTS = ROOT / "packaging" / "windows"
KITS = pathlib.Path("C:/Program Files (x86)/Windows Kits/10/bin")
FOUNDATION = "{http://schemas.microsoft.com/appx/manifest/foundation/windows10}"
# What Windows looks for by name: the picture in each size, and the bare one for the taskbar, dark and light.
ICONS = {
    "StoreLogo.scale-100": 50,
    "StoreLogo.scale-200": 100,
    "Square150x150Logo.scale-100": 150,
    "Square150x150Logo.scale-200": 300,
    "Square44x44Logo.scale-100": 44,
    "Square44x44Logo.scale-200": 88,
    **{
        f"Square44x44Logo.targetsize-{size}{form}": size
        for size in (16, 24, 32, 48, 256)
        for form in ("", "_altform-unplated", "_altform-lightunplated")
    },
}


def store_version(version):
    """The Store takes no version that begins with 0 and keeps the fourth number to itself, so the first goes up by one."""
    found = re.fullmatch(r"(\d{1,4})\.(\d{1,4})\.(\d{1,4})", version, re.ASCII)
    if not found:
        raise ValueError(f"not a version: {version!r}")
    major, minor, patch = map(int, found.groups())
    return f"{major + 1}.{minor}.{patch}.0"


def manifest(version):
    return (PARTS / "AppxManifest.xml").read_text(encoding="utf-8").replace("@VERSION@", store_version(version))


def family(name, publisher):
    """The name Windows makes of a package's name and publisher, which Partner Center shows beside them."""
    digest = hashlib.sha256(publisher.encode("utf-16-le")).digest()[:8]
    bits = "".join(f"{byte:08b}" for byte in digest) + "0"
    letters = "0123456789abcdefghjkmnpqrstvwxyz"
    return f"{name}_" + "".join(letters[int(bits[at : at + 5], 2)] for at in range(0, 65, 5))


def lay_out(program, text, folder):
    """The package's files as they are installed."""
    assets = folder / "Assets"
    assets.mkdir(parents=True)
    (folder / "AppxManifest.xml").write_text(text, encoding="utf-8")
    shutil.copyfile(program, folder / "pm-light.exe")
    for icon, size in ICONS.items():
        shutil.copyfile(PARTS / "icons" / f"{size}.png", assets / f"{icon}.png")


def tool(name):
    found = sorted(KITS.glob(f"10.*/x64/{name}.exe"), key=lambda path: [int(part) for part in path.parts[-3].split(".")])
    if not found:
        sys.exit(f"{name} is not here: the Windows SDK is missing")
    return found[-1]


def pack(program, version, out):
    with tempfile.TemporaryDirectory() as scratch:
        scratch = pathlib.Path(scratch)
        folder = scratch / "package"
        lay_out(program, manifest(version), folder)
        # The index of the pictures by size. Its own settings ask for a package of its own for each scale.
        settings = scratch / "priconfig.xml"
        index = tool("makepri")
        subprocess.run([index, "createconfig", "/cf", settings, "/dq", "en-US", "/o"], check=True)
        text = settings.read_text(encoding="utf-8-sig")
        settings.write_text(re.sub(r"(?s)<packaging>.*?</packaging>", "", text), encoding="utf-8")
        resources = folder / "resources.pri"
        subprocess.run(
            [index, "new", "/pr", folder, "/cf", settings, "/mn", folder / "AppxManifest.xml", "/of", resources, "/o"],
            check=True,
        )
        out.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run([tool("makeappx"), "pack", "/d", folder, "/p", out, "/o"], check=True)


def refuses(call, *arguments):
    try:
        call(*arguments)
    except ValueError:
        return True
    return False


def width_of(picture):
    data = picture.read_bytes()
    assert data.startswith(b"\x89PNG\r\n\x1a\n"), picture
    return int.from_bytes(data[16:20], "big")


def self_test():
    assert store_version("0.4.0") == "1.4.0.0" and store_version("1.0.0") == "2.0.0.0"
    for version in ("v0.4.0", "0.4", "0.4.0-rc1", "0.4.0\n", "0.4.0.1", "", "99999.0.0"):
        assert refuses(store_version, version), version
    text = manifest("0.4.0")
    about = ElementTree.fromstring(text).find(f"{FOUNDATION}Identity").attrib
    assert about["Version"] == "1.4.0.0" and "@" not in text
    # As Partner Center shows it: a letter changed in the name or the publisher, and the Store refuses the package.
    assert family(about["Name"], about["Publisher"]) == "YaroslavKoval.PMLightMail_ya66krptyatg8"
    with tempfile.TemporaryDirectory() as scratch:
        folder = pathlib.Path(scratch) / "package"
        lay_out(__file__, text, folder)
        for icon, size in ICONS.items():
            assert width_of(folder / "Assets" / f"{icon}.png") == size, icon
        named = re.findall(r"Assets\\(\w+)\.png", text)
        assert len(named) == 3 and all(f"{name}.scale-100" in ICONS for name in named), named
        assert set(re.findall(r'Executable="([^"]+)"', text)) == {"pm-light.exe"}
    print("the Store's package is laid out as it should be")


def main(arguments):
    if arguments == ["--self-test"]:
        return self_test()
    if len(arguments) != 3:
        sys.exit(__doc__)
    program, version, out = arguments
    pack(pathlib.Path(program), version, pathlib.Path(out).resolve())


if __name__ == "__main__":
    main(sys.argv[1:])
