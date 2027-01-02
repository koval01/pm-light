#!/usr/bin/env bash
# Arch with KDE Plasma on Wayland in a machine of its own: installed, started, and the released app driven in it.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
seen=$PWD/seen; mkdir -p "$seen" work; cd work
began=$SECONDS
say() { echo "== $((SECONDS - began)) s: $*" | tee -a "$seen/times.txt"; }

build=20270101.657423
image=Arch-Linux-x86_64-cloudimg-$build.qcow2
curl -fsSL --retry 3 -o "$image" "https://geo.mirror.pkgbuild.com/images/v$build/$image"
echo "0862202617c569ddc585f8fb3376d99ff779ba95f5237b1eda6f23d9f8e0d8a5  $image" | sha256sum -c -
curl -fsSL --retry 3 -o pm-light.deb https://github.com/koval01/pm-light/releases/download/v0.7.0/pm-light-v0.7.0-linux-x64.deb
echo "$DEB_SHA256  pm-light.deb" | sha256sum -c -
qemu-img resize -q "$image" 30G
ssh-keygen -q -t ed25519 -N '' -f key
cat > user-data <<DATA
#cloud-config
users:
  - name: person
    groups: [wheel]
    sudo: "ALL=(ALL) NOPASSWD:ALL"
    shell: /bin/bash
    ssh_authorized_keys: ["$(cat key.pub)"]
DATA
echo 'instance-id: trial' > meta-data
cloud-localds seed.img user-data meta-data
say "the image is here"

qemu-system-x86_64 -enable-kvm -cpu host -smp 4 -m 8192 -drive "file=$image,if=virtio,cache=unsafe" \
    -drive file=seed.img,if=virtio,format=raw -nic user,model=virtio-net-pci,hostfwd=tcp:127.0.0.1:2222-:22 \
    -device virtio-vga,xres=1280,yres=800 -device virtio-tablet-pci -device virtio-keyboard-pci \
    -display none -qmp unix:qmp.sock,server=on,wait=off -serial "file:$seen/serial.txt" &
machine=$!
trap 'kill $machine 2>/dev/null || true' EXIT
inside() { ssh -q -i key -p 2222 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=5 person@127.0.0.1 "$@"; }
drive() { python3 -I "$here/machine.py" qmp.sock "$@"; }
until_so() { local tries=$1; shift; for _ in $(seq "$tries"); do "$@" && return 0; sleep 3; done; return 1; }

until_so 60 inside true || { drive shot "$seen/no-start.png"; say "no answer over ssh"; exit 1; }
say "the machine answers"
inside 'sudo cloud-init status --wait >/dev/null; sudo pacman -Syu --noconfirm --needed plasma-desktop plasma-workspace \
    sddm konsole xorg-xwayland xorg-xlsclients noto-fonts gnome-keyring \
    cairo dbus fontconfig gcc-libs gdk-pixbuf2 glib2 glibc gtk3 hicolor-icon-theme libayatana-appindicator libsoup3 \
    libxkbcommon libxkbcommon-x11 pango webkit2gtk-4.1' > "$seen/install.txt" 2>&1 || { tail -30 "$seen/install.txt"; exit 1; }
say "the desktop is installed"
inside 'ls /usr/share/wayland-sessions; pacman -Q plasma-desktop kwin webkit2gtk-4.1 linux
    sudo mkdir -p /etc/sddm.conf.d
    printf "[Autologin]\nUser=person\nSession=plasma\n" | sudo tee /etc/sddm.conf.d/login.conf
    printf "[Daemon]\nAutolock=false\nLockOnResume=false\n" > ~/.config/kscreenlockerrc 2>/dev/null ||
        { mkdir -p ~/.config; printf "[Daemon]\nAutolock=false\n" > ~/.config/kscreenlockerrc; }
    sudo systemctl enable sddm; sudo systemctl set-default graphical.target'
inside 'mkdir pml && cd pml && cat > pm-light.deb && bsdtar -xf pm-light.deb && sudo bsdtar -xf data.tar.* -C /' < pm-light.deb
inside 'sudo systemctl reboot' || true
sleep 10
desktop() { inside 'pgrep -u person plasmashell >/dev/null'; }
until_so 60 desktop || { drive shot "$seen/no-desktop.png"; inside 'sudo journalctl -b -n 200' > "$seen/journal.txt"; say "no desktop"; exit 1; }
sleep 15
say "the desktop is there"
drive shot "$seen/1-desktop.png"
inside 'loginctl list-sessions; systemctl --user show-environment | grep -E "DISPLAY|XDG_SESSION|XDG_CURRENT"; free -m; nproc' | tee "$seen/session.txt"
drive keys meta_l; sleep 3; drive shot "$seen/2-menu-by-a-key.png"; drive keys esc; sleep 1

inside 'command -v pm-light; systemd-run --user --unit=app pm-light'
sleep 15
drive shot "$seen/3-app.png"
inside 'systemctl --user status app --no-pager; free -m' | tee "$seen/app.txt" || true
say "the app was started"
inside 'xlsclients -l 2>/dev/null || echo "no xlsclients"; for name in $(ls /proc/$(pgrep -x pm-light)/fd); do readlink /proc/$(pgrep -x pm-light)/fd/$name; done | sort | uniq -c | head -40; ss -xp 2>/dev/null | grep pm-light | head -20' | tee "$seen/window.txt" || true
# The second half of a switch in the app, the arrow beside the tray, the app's icon in it, and the window's own button.
drive click 759 311; sleep 2; drive shot "$seen/4-switch.png"
drive click 1129 768; sleep 3; drive shot "$seen/5-arrow.png"; drive keys esc; sleep 1
drive click 1041 776; sleep 3; drive shot "$seen/6-tray.png"; drive keys esc; sleep 1
drive shot "$seen/6b-after.png"
inside 'notify-send -a Trial "A notice" "of the trial" 2>/dev/null || gdbus call --session --dest org.freedesktop.Notifications \
    --object-path /org/freedesktop/Notifications --method org.freedesktop.Notifications.Notify Trial 0 "" "A notice" "of the trial" "[]" "{}" 5000' || true
sleep 1; drive shot "$seen/7-notice.png"
# The same as an X11 program, through XWayland.
inside 'systemctl --user stop app; systemd-run --user --unit=appx -E WAYLAND_DISPLAY= pm-light'; sleep 12
drive shot "$seen/8-through-xwayland.png"
inside 'xlsclients -l' | tee "$seen/window-x.txt" || true
inside 'systemctl --user is-active appx; systemctl --user is-active xdg-desktop-portal; coredumpctl list --no-pager 2>/dev/null | tail -5' | tee "$seen/after.txt" || true
inside 'systemctl --user stop appx; cat > pm-light-debug; chmod +x pm-light-debug' < "$here/../program/pm-light"
inside 'cat > engines.sh' < "$here/engines.sh"
for display in wayland xwayland; do
    inside "bash engines.sh $display start $([ $display = xwayland ] && echo WAYLAND_DISPLAY=)"
    drive shot "$seen/e-$display-0-mailbox.png"
    for word in "mail 0" no-mail "mail 1" no-mail text; do
        inside "bash engines.sh $display ask '$word'"
        drive shot "$seen/e-$display-${word// /-}.png"
    done
    inside "bash engines.sh $display end" > "$seen/journal-$display.txt"
done
say "done"
