#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
project=$PWD
cache=${YAIBA_CACHE_DIR:-"$project/build/cache"}
mkdir -p "$cache" "$project/build" "$project/dist"
cache=$(cd "$cache" && pwd)

for command in cargo curl sha256sum dpkg-deb cpio gzip xz depmod grub-mkimage xorriso mformat mmd mcopy; do
    command -v "$command" >/dev/null || { echo "Required tool: $command" >&2; exit 1; }
done

work=$(mktemp -d "$project/build/iso.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
root=$work/root
image=$work/image
mkdir -p "$root"/{bin,dev,etc,lib,mnt,proc,sys,tmp} "$image/boot/grub"
chmod 1777 "$root/tmp"
ln -s bin "$root/sbin"
ln -s usr/lib64 "$root/lib64"
ln -s ../usr/lib/x86_64-linux-gnu "$root/lib/x86_64-linux-gnu"

verify() {
    printf '%s  %s\n' "$1" "$2" | sha256sum --status -c -
}

while read -r hash path; do
    [[ -n "$hash" && "$hash" != \#* ]] || continue
    name=${path##*/}
    input=$cache/$name
    if ! verify "$hash" "$input" 2>/dev/null; then
        curl --fail --silent --show-error --location --retry 2 \
            --connect-timeout 20 --max-time 180 "https://deb.debian.org/debian/$path" \
            --output "$work/$name"
        verify "$hash" "$work/$name" || { echo "Checksum mismatch: $name" >&2; exit 1; }
        mv -- "$work/$name" "$input"
    fi
    case "$name" in
        linux) install -m 644 "$input" "$image/boot/linux" ;;
        initrd.gz)
            mkdir "$work/installer"
            (
                cd "$work/installer"
                gzip -dc "$input" | cpio --quiet -id --no-absolute-filenames \
                    'usr/lib/modules/*/kernel/crypto/crc32c_generic.ko.xz' \
                    'usr/lib/modules/*/kernel/drivers/usb/common/usb-common.ko.xz' \
                    'usr/lib/modules/*/kernel/drivers/usb/core/usbcore.ko.xz' \
                    'usr/lib/modules/*/kernel/fs/mbcache.ko.xz' \
                    'usr/lib/modules/*/kernel/lib/crc16.ko.xz' \
                    'usr/lib/modules/*/kernel/lib/libcrc32c.ko.xz'
            )
            cp -a "$work/installer/usr/lib/modules" "$root/lib/"
            ;;
        busybox-static_*.deb) dpkg-deb -x "$input" "$work/busybox" ;;
        *.deb|*.udeb) dpkg-deb -x "$input" "$root" ;;
    esac
done < recovery/debian-inputs.txt

busybox=$(find "$work/busybox" -type f -name busybox -perm -111 -print -quit)
install -m 755 "$busybox" "$root/bin/busybox"
while read -r applet; do
    [[ "$applet" != busybox ]] || continue
    ln -s busybox "$root/bin/$applet"
done < <("$root/bin/busybox" --list)

export CARGO_TARGET_DIR="$project/build/cargo"
target=x86_64-unknown-linux-musl
cargo build --locked --offline --release --target "$target"
install -m 755 "$CARGO_TARGET_DIR/$target/release/yaiba-core" "$root/bin/yaiba"
install -m 755 "$CARGO_TARGET_DIR/$target/release/yaiba-recovery" "$root/bin/recovery"
ln -s bin/recovery "$root/recovery-init"
ln -s ../usr/bin/bash "$root/bin/bash"
install -m 644 recovery/bashrc "$root/etc/yaiba-recovery.bashrc"
install -m 644 recovery/grub-recovery.cfg "$image/boot/grub/grub.cfg"

find "$root/lib/modules" -name '*.ko.xz' -exec xz -d {} +
for modules in "$root/lib/modules/"*; do
    touch "$modules"/modules.{order,builtin,builtin.modinfo}
    depmod -b "$root" "${modules##*/}"
done

cat > "$root/etc/os-release" <<'EOF'
NAME="Yaiba Recovery"
PRETTY_NAME="Yaiba Recovery 0.1.0"
ID=yaiba-recovery
ID_LIKE=debian
VERSION_ID=0.1.0
EOF
printf 'root:x:0:0:root:/root:/bin/bash\n' > "$root/etc/passwd"
printf 'root:x:0:\n' > "$root/etc/group"
mkdir -p "$root/root"
(
    cd "$root"
    find . -print0 | LC_ALL=C sort -z | cpio --quiet --null -o -H newc --owner 0:0 | gzip -n -9
) > "$image/boot/initramfs.gz"

iso_name=yaiba-recovery-0.1.0-amd64.iso
scripts/master-hybrid.sh "$image" "$work/$iso_name" YAIBA_RECOVERY
mv -- "$work/$iso_name" "$project/dist/$iso_name"
(
    cd "$project/dist"
    sha256sum "$iso_name" > "$iso_name.sha256"
)
printf '\nBuilt %s\n' "$project/dist/$iso_name"
