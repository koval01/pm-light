#!/usr/bin/env bash
# Packs the Linux program as a .deb and an .rpm, so that apt or dnf brings in the libraries it needs at run time,
# which the plain archive leaves to the person. The packages hold the program, a menu entry that also offers it for
# `mailto:` links, its icon, and the license with its additional terms.
#
#   scripts/pack-linux.sh <version> <program> <folder to write> <name without extension>
#
# Needs `dpkg-deb` and `rpmbuild`. The architecture is read from the program itself, so a build for ARM packs as one.
set -euo pipefail

source=$(cd "$(dirname "$0")/.." && pwd)
version=${1#v}
program=$2
out=$3
name=$4

# Neither format takes `-` in a version, and both read `~` as "comes before": 0.3.0~rc1 sorts before 0.3.0.
version=${version//-/\~}
[[ $version =~ ^[0-9][0-9A-Za-z.~+]*$ ]] || { echo "Not a version a package can carry: $version" >&2; exit 1; }

# The machine the ELF header names, at bytes 18 and 19.
machine=$(od -An -tx1 -j18 -N2 "$program" | tr -d ' \n')
case "$machine" in
    3e00) deb_arch=amd64 rpm_arch=x86_64 ;;
    b700) deb_arch=arm64 rpm_arch=aarch64 ;;
    *) echo "Not a Linux program for x64 or ARM: machine $machine" >&2; exit 1 ;;
esac

# The newest C library the program asks for: a build on a newer system needs a newer one.
glibc=$(grep -aoE 'GLIBC_2\.[0-9]+' "$program" | sed 's/GLIBC_//' | sort -V | tail -n 1)
[ -n "$glibc" ] || { echo "The program names no C library version" >&2; exit 1; }

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$out"
out=$(cd "$out" && pwd)

summary="Unofficial desktop client for Proton Mail"
about="PM Light is an unofficial desktop client for Proton Mail, written in Rust. It is not affiliated with Proton AG."

# What both packages install, laid out under a root.
lay_out() {
    local root=$1 size
    install -Dm755 "$program" "$root/usr/bin/pm-light"
    install -Dm644 "$source/packaging/linux/pm-light.desktop" "$root/usr/share/applications/pm-light.desktop"
    for size in 32 64 128; do
        install -Dm644 "$source/app/icons/${size}x${size}.png" "$root/usr/share/icons/hicolor/${size}x${size}/apps/pm-light.png"
    done
    install -Dm644 "$source/app/icons/icon.png" "$root/usr/share/icons/hicolor/512x512/apps/pm-light.png"
    install -Dm644 "$source/LICENSE" "$root/usr/share/doc/pm-light/LICENSE"
    install -Dm644 "$source/NOTICE" "$root/usr/share/doc/pm-light/NOTICE"
}

# Debian and Ubuntu. Since the 64-bit time move, some libraries carry `t64` in their name, and the older name stays
# for older systems. The tray and the Keychain are wanted, not needed: without them the app starts, keeps no session
# and has no tray icon.
deb=$work/deb
lay_out "$deb"
mkdir -p "$deb/DEBIAN"
# Ubuntu lets no program without a profile make the sandbox WebKitGTK draws a mail in (app/src/webviews/confined.rs).
install -Dm644 "$source/packaging/linux/apparmor" "$deb/etc/apparmor.d/pm-light"
echo /etc/apparmor.d/pm-light > "$deb/DEBIAN/conffiles"
install -m755 "$source/packaging/linux/postinst" "$deb/DEBIAN/postinst"
cat > "$deb/DEBIAN/control" <<CONTROL
Package: pm-light
Version: $version
Architecture: $deb_arch
Maintainer: Yaroslav Koval <yaroslav@koval-dev.org>
Installed-Size: $(du -sk "$deb" | cut -f1)
Depends: libc6 (>= $glibc), libgcc-s1, libwebkit2gtk-4.1-0, libjavascriptcoregtk-4.1-0, libgtk-3-0t64 | libgtk-3-0, libglib2.0-0t64 | libglib2.0-0, libsoup-3.0-0, libcairo2, libpango-1.0-0, libgdk-pixbuf-2.0-0, libxkbcommon-x11-0, libxkbcommon0, libdbus-1-3, libfontconfig1
Recommends: libayatana-appindicator3-1, gnome-keyring | kwalletmanager | keepassxc
Section: mail
Priority: optional
Homepage: https://github.com/koval01/pm-light
Description: $summary
 $about
CONTROL
dpkg-deb --root-owner-group -Zxz --build "$deb" "$out/$name.deb" >/dev/null

# Fedora and its kin. rpmbuild adds the shared libraries the program links to by itself; what it opens later is
# named here. The program goes in as it was built: no stripping, no debug package.
rpm=$work/rpm
lay_out "$rpm/root"
cat > "$rpm/pm-light.spec" <<SPEC
%global debug_package %{nil}
%global __os_install_post %{nil}
%global _build_id_links none
Name: pm-light
Packager: Yaroslav Koval <yaroslav@koval-dev.org>
Version: $version
Release: 1
Summary: $summary
License: AGPL-3.0-only
URL: https://github.com/koval01/pm-light
Requires: webkit2gtk4.1, gtk3, libxkbcommon-x11, hicolor-icon-theme
Recommends: libayatana-appindicator-gtk3
Recommends: (gnome-keyring or kf6-kwallet or keepassxc)

%description
$about

%install
cp -a "$rpm/root/." %{buildroot}/

%files
/usr/bin/pm-light
/usr/share/applications/pm-light.desktop
/usr/share/icons/hicolor/*/apps/pm-light.png
%license /usr/share/doc/pm-light/LICENSE
%license /usr/share/doc/pm-light/NOTICE
SPEC
rpmbuild -bb --quiet --target "$rpm_arch" --define "_topdir $rpm/build" --define "_rpmdir $rpm/out" \
    "$rpm/pm-light.spec" >/dev/null
find "$rpm/out" -name '*.rpm' -exec cp {} "$out/$name.rpm" \;
test -f "$out/$name.rpm" || { echo "rpmbuild made no package" >&2; exit 1; }
