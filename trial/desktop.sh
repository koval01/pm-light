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
    sddm konsole xorg-xwayland xorg-xlsclients xorg-xwininfo noto-fonts gnome-keyring \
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

inside 'echo "127.0.0.1 verify.proton.me" | sudo tee -a /etc/hosts'
inside 'cat > pm-light-debug; chmod +x pm-light-debug' < "$here/../program/pm-light"
inside 'cat > engines.sh' < "$here/engines.sh"
for way in fixed native; do
    case $way in native) set -- GDK_BACKEND=wayland ;; *) set -- ;; esac
    words=("mail 0" sizes "maximise on" sizes "maximise off" sizes write put-away "mail 1" journal shut "mail 0" sizes no-mail check)
    [ "$way" = native ] && words=("mail 1" "maximise on" "maximise off" journal shut)
    inside "bash engines.sh $way start $*"
    drive shot "$seen/$way-0-mailbox.png"
    for word in "${words[@]}"; do
        inside "bash engines.sh $way ask '$word'"
        [ "$word" = sizes ] || drive shot "$seen/$way-${word// /-}.png"
    done
    inside "DISPLAY=:1 XAUTHORITY=\$(ls /run/user/1000/xauth_* | head -1) xwininfo -root -tree" > "$seen/$way-windows.txt" 2>&1 || true
    inside "bash engines.sh $way end" > "$seen/journal-$way.txt"
done
inside 'sudo journalctl -b --no-pager -o short-precise | grep -iE "xwayland|kwin|coredump|segfault|oom" | tail -300' > "$seen/system.txt" || true
inside 'coredumpctl --no-pager list; sudo coredumpctl --no-pager info Xwayland' > "$seen/cores.txt" 2>&1 || true
say "done"
