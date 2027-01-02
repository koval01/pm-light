#!/usr/bin/env python3
"""Writes what package managers need to offer a release: a PKGBUILD for the AUR, a cask for a Homebrew tap and the
manifests for Winget. Each names the release's own files with the SHA-256 sums that CI published beside them, so
nothing is built again and nothing is typed by hand.

    scripts/store-recipes.py <tag> <SHA256SUMS of that release> <folder to write>
    scripts/store-recipes.py --pkgbuild <tag> <SHA256SUMS>    prints the PKGBUILD alone, which a release carries
    scripts/store-recipes.py --self-test

Nothing is sent anywhere: submitting is a person's step, described in docs/STORES.md.
"""

import pathlib
import re
import sys
import tempfile

REPOSITORY = "https://github.com/koval01/pm-light"
SUMMARY = "Unofficial desktop client for Proton Mail"
ABOUT = (
    "PM Light is an unofficial desktop client for Proton Mail, written in Rust. "
    "It is not affiliated with Proton AG."
)
IDENTIFIER = "org.koval-dev.pm-light"
WINGET = "koval01.PMLight"
WINGET_SCHEMA = "1.28.0"


def sums(text):
    """File name to SHA-256. A line that is not one is an error: a wrong sum must not pass for a missing one."""
    found = {}
    for line in text.splitlines():
        match = re.fullmatch(r"([0-9a-f]{64}) [ *]([\w.+~-]+)", line)
        if not match:
            raise ValueError(f"not a line of SHA256SUMS: {line!r}")
        found[match[2]] = match[1]
    return found


def version_of(tag):
    match = re.fullmatch(r"v(\d+\.\d+\.\d+)", tag)
    if not match:
        raise ValueError(f"not the tag of a finished release: {tag!r}")
    return match[1]


def pkgbuild(tag, version, digest):
    deb = f"pm-light-{tag}-linux-x64.deb"
    return f"""# Maintainer: Yaroslav Koval <yaroslav@koval-dev.org>
pkgname=pm-light-bin
pkgver={version}
pkgrel=1
pkgdesc='{SUMMARY}'
arch=('x86_64')
url='{REPOSITORY}'
license=('AGPL-3.0-only')
depends=('cairo' 'dbus' 'fontconfig' 'gcc-libs' 'gdk-pixbuf2' 'glib2' 'glibc' 'gtk3' 'hicolor-icon-theme'
         'libayatana-appindicator' 'libsoup3' 'libxkbcommon' 'libxkbcommon-x11' 'pango' 'webkit2gtk-4.1')
optdepends=('org.freedesktop.secrets: staying signed in after the app is closed')
provides=('pm-light')
conflicts=('pm-light')
options=('!strip' '!debug')
source=("{REPOSITORY}/releases/download/v$pkgver/{deb.replace(version, '$pkgver')}")
sha256sums=('{digest}')

package() {{
    bsdtar -xf "$srcdir"/data.tar.xz -C "$pkgdir"
    install -d "$pkgdir/usr/share/licenses"
    mv "$pkgdir/usr/share/doc/pm-light" "$pkgdir/usr/share/licenses/pm-light-bin"
    rmdir "$pkgdir/usr/share/doc"
}}
"""


def cask(version, digest):
    return f"""cask "pm-light" do
  version "{version}"
  sha256 "{digest}"

  url "{REPOSITORY}/releases/download/v#{{version}}/pm-light-v#{{version}}-macos.zip"
  name "PM Light"
  desc "{SUMMARY}"
  homepage "{REPOSITORY}"

  depends_on arch: :arm64
  depends_on macos: :ventura

  app "PM Light.app"

  uninstall quit: "{IDENTIFIER}"

  zap trash: [
    "~/Library/Application Support/{IDENTIFIER}",
    "~/Library/Caches/{IDENTIFIER}",
  ]

  caveats <<~EOS
    PM Light is not signed by Apple, so macOS stops its first start. Open System Settings,
    Privacy & Security, and choose Open Anyway.

    It is an unofficial client and is not affiliated with Proton AG.
  EOS
end
"""


def winget(tag, version, digest):
    head = f"PackageIdentifier: {WINGET}\nPackageVersion: {version}\n"

    def manifest(kind, body):
        schema = f"# yaml-language-server: $schema=https://aka.ms/winget-manifest.{kind}.{WINGET_SCHEMA}.schema.json\n\n"
        return f"{schema}{head}{body}ManifestType: {kind}\nManifestVersion: {WINGET_SCHEMA}\n"

    return {
        f"{WINGET}.yaml": manifest("version", "DefaultLocale: en-US\n"),
        f"{WINGET}.installer.yaml": manifest(
            "installer",
            f"""Platform:
- Windows.Desktop
MinimumOSVersion: 10.0.19045.0
InstallerType: zip
NestedInstallerType: portable
NestedInstallerFiles:
- RelativeFilePath: pm-light.exe
  PortableCommandAlias: pm-light
Dependencies:
  PackageDependencies:
  - PackageIdentifier: Microsoft.EdgeWebView2Runtime
  - PackageIdentifier: Microsoft.VCRedist.2015+.x64
Installers:
- Architecture: x64
  InstallerUrl: {REPOSITORY}/releases/download/{tag}/pm-light-{tag}-windows-x64.zip
  InstallerSha256: {digest.upper()}
""",
        ),
        f"{WINGET}.locale.en-US.yaml": manifest(
            "defaultLocale",
            f"""PackageLocale: en-US
Publisher: Yaroslav Koval
PublisherUrl: https://github.com/koval01
PublisherSupportUrl: {REPOSITORY}/issues
PrivacyUrl: https://pm.koval-dev.org/privacy/
PackageName: PM Light
PackageUrl: {REPOSITORY}
License: AGPL-3.0-only
LicenseUrl: {REPOSITORY}/blob/{tag}/LICENSE
ShortDescription: {SUMMARY}
Description: {ABOUT}
Tags:
- email
- mail
- rust
ReleaseNotesUrl: {REPOSITORY}/releases/tag/{tag}
""",
        ),
    }


def recipes(tag, listed):
    """Every file to write, by its path. A release that lacks one of the programs is an error, not a shorter list."""
    version = version_of(tag)
    of = lambda end: listed[f"pm-light-{tag}-{end}"]
    folder = f"winget/manifests/k/koval01/PMLight/{version}"
    return {
        "aur/pm-light-bin/PKGBUILD": pkgbuild_of(tag, listed),
        "homebrew/Casks/pm-light.rb": cask(version, of("macos.zip")),
        **{f"{folder}/{name}": text for name, text in winget(tag, version, of("windows-x64.zip")).items()},
    }


def pkgbuild_of(tag, listed):
    return pkgbuild(tag, version_of(tag), listed[f"pm-light-{tag}-linux-x64.deb"])


def write(files, out):
    for name, text in files.items():
        path = out / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        print(path)


def refuses(call, *arguments):
    try:
        call(*arguments)
    except (ValueError, KeyError):
        return True
    return False


def self_test():
    ends = {"linux-x64.deb": "a" * 64, "macos.zip": "b" * 64, "windows-x64.zip": "c" * 64}
    text = "".join(f"{digest}  pm-light-v1.2.3-{end}\n" for end, digest in ends.items())
    made = recipes("v1.2.3", sums(text))
    assert len(made) == 5
    aur, brew = made["aur/pm-light-bin/PKGBUILD"], made["homebrew/Casks/pm-light.rb"]
    assert f"sha256sums=('{'a' * 64}')" in aur and "pm-light-v$pkgver-linux-x64.deb" in aur and "pkgver=1.2.3" in aur
    assert f'sha256 "{"b" * 64}"' in brew and 'version "1.2.3"' in brew
    installer = next(text for name, text in made.items() if name.endswith("installer.yaml"))
    assert "InstallerSha256: " + "C" * 64 in installer and "/v1.2.3/pm-light-v1.2.3-windows-x64.zip" in installer
    manifests = [text for name, text in made.items() if name.startswith("winget/")]
    assert all(".1.28.0.schema.json\n" in text and text.endswith("ManifestVersion: 1.28.0\n") for text in manifests), (
        "winget-pkgs takes the latest schema only")
    assert all("not affiliated with Proton AG" in "".join(made[name] for name in made if part in name)
               for part in ("homebrew", "winget"))
    for tag in ("1.2.3", "v1.2", "v1.2.3-rc1", "v1.2.3\n", "v1.2.3'$(x)"):
        assert refuses(version_of, tag), tag
    for line in ("xyz  file", "a" * 63 + "  file", "a" * 64 + "  ../file", "a" * 64 + "  a b", "a" * 64 + "  a'b"):
        assert refuses(sums, line), line
    assert refuses(recipes, "v1.2.3", sums(text.splitlines()[0])), "a release without all its programs"
    assert pkgbuild_of("v1.2.3", sums(text)) == aur
    assert refuses(pkgbuild_of, "v1.2.3", sums(text.splitlines()[1])), "a release without its .deb"
    with tempfile.TemporaryDirectory() as folder:
        write({"a/b": "c"}, pathlib.Path(folder))
        assert (pathlib.Path(folder) / "a/b").read_text(encoding="utf-8") == "c"
    print("the recipes are made as they should be")


def main(arguments):
    if arguments == ["--self-test"]:
        return self_test()
    if len(arguments) != 3:
        sys.exit(__doc__)
    if arguments[0] == "--pkgbuild":
        _, tag, listed = arguments
        return print(pkgbuild_of(tag, sums(pathlib.Path(listed).read_text(encoding="utf-8"))), end="")
    tag, listed, out = arguments
    write(recipes(tag, sums(pathlib.Path(listed).read_text(encoding="utf-8"))), pathlib.Path(out))


if __name__ == "__main__":
    main(sys.argv[1:])
