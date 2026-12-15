#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
project=$PWD
if [[ $EUID -ne 0 ]]; then
    echo 'Build the Debian live image as root inside a Debian build VM.' >&2
    exit 1
fi
command -v lb >/dev/null || { echo 'Install live-build in the build VM.' >&2; exit 1; }
command -v cargo >/dev/null || { echo 'Install Rust and Cargo in the build VM.' >&2; exit 1; }

package=${1:-"$project/dist/allp_0.6.11-1+yaiba1_amd64.deb"}
package=$(realpath -- "$package")
[[ "$(dpkg-deb -f "$package" Package)" == allp &&
    "$(dpkg-deb -f "$package" Architecture)" == amd64 ]] || {
    echo "Expected the amd64 ALLP Debian package: $package" >&2
    exit 1
}

mkdir -p "$project/build" "$project/dist"
# A fixed tree, not mktemp: live-build keeps downloaded packages in cache/, so a
# retry after a network stall reuses them instead of downloading everything again.
work=$project/build/debian-live
mkdir -p "$work"
cd "$work"
# An interrupted run leaves a lock in the reused tree; this script builds once.
rm -f .lock
# debootstrap keeps its own deb cache: a stalled or flaky download resumes here.
mkdir -p "$project/build/debootstrap-cache"
lb config --mode debian --distribution trixie --architectures amd64 \
    --debootstrap-options "--cache-dir=$project/build/debootstrap-cache" \
    --binary-images iso-hybrid --debian-installer none --iso-volume 'YAIBA_DEBIAN' \
    --apt-options '-y -o Acquire::Languages=none -o Acquire::Retries=10 -o Acquire::http::Timeout=60 -o Acquire::http::Pipeline-Depth=0' \
    --apt-source-archives false \
    --bootappend-live 'boot=live components hostname=yaiba username=yaiba'

mkdir -p config/packages.chroot config/package-lists config/hooks/live
install -m 644 "$package" config/packages.chroot/
printf '%s\n' live-boot live-config systemd-sysv sudo flatpak zsh \
    zsh-autosuggestions zsh-syntax-highlighting fzf git ca-certificates > config/package-lists/yaiba.list.chroot

# Weekly ALLP self-update, so the package manager is never a stale pin.
mkdir -p config/includes.chroot/etc/systemd/system/timers.target.wants
install -m 644 "$project/packaging/systemd/system/yaiba-allp-update.service" \
    "$project/packaging/systemd/system/yaiba-allp-update.timer" \
    config/includes.chroot/etc/systemd/system/
ln -sfn ../../yaiba-allp-update.timer \
    config/includes.chroot/etc/systemd/system/timers.target.wants/yaiba-allp-update.timer

# The recovery system boots from the same ISO: same kernel pair, second initrd.
recovery_iso=$project/dist/yaiba-recovery-0.1.0-amd64.iso
if [[ ! -r $recovery_iso ]]; then
    "$project/scripts/build-iso.sh"
fi
mkdir -p config/includes.binary/live
xorriso -osirrox on -indev "$recovery_iso" \
    -extract /boot/linux config/includes.binary/live/recovery-linux \
    -extract /boot/initramfs.gz config/includes.binary/live/recovery-initramfs.gz
chmod 644 config/includes.binary/live/recovery-*
# Boot menu background for both loaders (isolinux and GRUB draw it themselves).
mkdir -p config/includes.binary/isolinux config/includes.binary/boot/grub
install -m 644 "$project/packaging/boot/splash.png" config/includes.binary/isolinux/splash.png
install -m 644 "$project/packaging/boot/splash.png" config/includes.binary/boot/grub/splash.png
cat > config/hooks/live/0950-recovery.binary <<'EOF'
#!/bin/sh
# Binary hook: cwd is the ISO tree (binary/). UEFI boots read
# boot/grub/grub.cfg, BIOS boots read isolinux/live.cfg: the recovery entries
# and the branding have to go into both, or a BIOS boot shows plain Debian.
set -eu
test -s live/recovery-linux
test -s live/recovery-initramfs.gz
chmod u+w isolinux/live.cfg isolinux/menu.cfg boot/grub/grub.cfg \
    boot/grub/live-theme/theme.txt
test -s isolinux/splash.png && test -s boot/grub/splash.png

sed -i 's/^title-text: .*/title-text: "Yaiba OS 0.1.0"/' boot/grub/live-theme/theme.txt
sed -i 's/^menu title .*/menu title/' isolinux/menu.cfg
sed -i \
    -e 's/menu label \^Live system (amd64)/menu label ^Yaiba OS 0.1.0 (live)/' \
    -e 's/menu label Live system (amd64 fail-safe mode)/menu label Yaiba OS 0.1.0 (live, fail-safe)/' \
    isolinux/live.cfg
sed -i \
    -e 's/menuentry "Live system (amd64)"/menuentry "Yaiba OS 0.1.0 (live)"/' \
    -e 's/menuentry "Live system (amd64 fail-safe mode)"/menuentry "Yaiba OS 0.1.0 (live, fail-safe)"/' \
    boot/grub/grub.cfg

cat >> isolinux/live.cfg <<'MENU'

label yaiba-recovery-local
	menu label ^Yaiba Recovery (local console)
	linux /live/recovery-linux
	initrd /live/recovery-initramfs.gz
	append rdinit=/recovery-init console=tty0

label yaiba-recovery-serial
	menu label Yaiba Recovery (serial console)
	linux /live/recovery-linux
	initrd /live/recovery-initramfs.gz
	append rdinit=/recovery-init console=ttyS0,115200n8
MENU

cat >> boot/grub/grub.cfg <<'MENU'

menuentry 'Yaiba Recovery (local console)' {
    linux /live/recovery-linux rdinit=/recovery-init console=tty0
    initrd /live/recovery-initramfs.gz
}
menuentry 'Yaiba Recovery (serial console)' {
    linux /live/recovery-linux rdinit=/recovery-init console=ttyS0,115200n8
    initrd /live/recovery-initramfs.gz
}
MENU

test "$(grep -c 'Yaiba Recovery' isolinux/live.cfg)" = 2
test "$(grep -c 'Yaiba Recovery' boot/grub/grub.cfg)" = 2
EOF
chmod 755 config/hooks/live/0950-recovery.binary

export CARGO_TARGET_DIR="$project/build/cargo"
cargo build --locked --release --bin yaiba-core
mkdir -p config/includes.chroot/usr/bin config/includes.chroot/usr/lib config/includes.chroot/etc
install -m 755 "$CARGO_TARGET_DIR/release/yaiba-core" config/includes.chroot/usr/bin/yaiba

cat > config/includes.chroot/usr/lib/os-release <<'EOF'
PRETTY_NAME="Yaiba OS 0.1.0"
NAME="Yaiba OS"
VERSION_ID="0.1.0"
VERSION="0.1.0 (trixie)"
VERSION_CODENAME=trixie
ID=yaiba
ID_LIKE=debian
HOME_URL="https://github.com/Yaiba-os"
SUPPORT_URL="https://github.com/Yaiba-os"
BUG_REPORT_URL="https://github.com/Yaiba-os/kernel/issues"
EOF
printf 'Yaiba OS 0.1.0 \\n \\l\n' > config/includes.chroot/etc/issue
mkdir -p config/includes.chroot/etc/zsh config/includes.chroot/etc/skel config/includes.chroot/lib/live/config
install -m 644 "$project/packaging/zsh/zshrc" config/includes.chroot/etc/zsh/zshrc
install -m 644 "$project/packaging/zsh/p10k.zsh" config/includes.chroot/etc/zsh/p10k.zsh
cat > config/includes.chroot/etc/skel/.zshrc <<'EOF'
# Yaiba OS: shell settings are system-wide in /etc/zsh/zshrc.
# This file exists only so zsh skips its zsh-newuser-install wizard.
EOF
cat > config/includes.chroot/lib/live/config/9990-yaiba-zsh <<'EOF'
#!/bin/sh
# live-config runs this after user-setup created the live user.
chsh -s /usr/bin/zsh yaiba
# zsh runs zsh-newuser-install for an account without any startup file.
[ -f /home/yaiba/.zshrc ] ||
    install -m 644 -o yaiba -g yaiba /etc/skel/.zshrc /home/yaiba/.zshrc
EOF
chmod 755 config/includes.chroot/lib/live/config/9990-yaiba-zsh
cat > config/includes.chroot/etc/motd <<'EOF'
Yaiba OS 0.1.0 — Debian 13 base

  yaiba status    system status
  yaiba ports     listening ports
  allp detect     package managers available
  allp upgrade    upgrade every package manager
EOF

cat > config/hooks/live/0900-allp.hook.chroot <<'EOF'
#!/bin/sh
set -eu
test "$(dpkg-query -W -f='${db:Status-Status}' allp)" = installed
/usr/bin/allp --version
grep -qx 'ID=yaiba' /usr/lib/os-release
/usr/bin/yaiba status >/dev/null
test -x /usr/bin/zsh
test -s /etc/zsh/zshrc
test -x /lib/live/config/9990-yaiba-zsh
test -s /etc/skel/.zshrc
test -s /etc/zsh/p10k.zsh
test -r /etc/systemd/system/yaiba-allp-update.timer
test -L /etc/systemd/system/timers.target.wants/yaiba-allp-update.timer
EOF
chmod 755 config/hooks/live/0900-allp.hook.chroot

cat > config/hooks/live/0910-zsh-plugins.hook.chroot <<'EOF'
#!/bin/sh
# powerlevel10k, zsh-completions and fzf-tab are not Debian packages; clone
# them at build time so the live session never needs the network for its prompt.
set -eu
mkdir -p /usr/share/zsh/plugins
for p in romkatv/powerlevel10k zsh-users/zsh-completions Aloxaf/fzf-tab; do
    name=${p#*/}
    test -d /usr/share/zsh/plugins/$name ||
        git clone --depth 1 "https://github.com/$p" /usr/share/zsh/plugins/$name
    rm -rf /usr/share/zsh/plugins/$name/.git
done
test -s /usr/share/zsh/plugins/powerlevel10k/powerlevel10k.zsh-theme
test -s /usr/share/zsh/plugins/fzf-tab/fzf-tab.zsh
test -d /usr/share/zsh/plugins/zsh-completions/src
EOF
chmod 755 config/hooks/live/0910-zsh-plugins.hook.chroot

# live-build is resumable, except a failed binary stage eats chroot/: retry by
# dropping the tree but keeping cache/ (downloaded packages). The mirror this
# builds against has bursts of multi-minute stalls, so retry.
for attempt in 1 2 3; do
    if lb build; then
        built=1
        break
    fi
    echo "lb build attempt $attempt failed, rebuilding the tree" >&2
    # Stage markers live in .build/ (config/ is the lb config, keep it).
    find .build -mindepth 1 -maxdepth 1 ! -name config -exec rm -rf {} +
    rm -rf .lock chroot binary chroot.files chroot.packages.install chroot.packages.live
done
[[ ${built:-} == 1 ]] || { echo 'lb build failed three times' >&2; exit 1; }
install -m 644 live-image-amd64.hybrid.iso "$project/dist/yaiba-debian-amd64.iso"
