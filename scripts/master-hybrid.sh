#!/usr/bin/env bash
# Build the same GRUB menu for USB and optical media on amd64.
set -euo pipefail
tree=$(realpath "${1:?ISO tree}")
output=$(realpath -m "${2:?ISO output}")
vol=${3:?volume id}
grub=${GRUB_MODULES:-/usr/lib/grub}
test -s "$tree/boot/grub/grub.cfg"
[[ $vol =~ ^[A-Z0-9_]{1,32}$ ]]
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
mkdir -p "$tree/EFI/BOOT"
# GRUB expands $root at boot.
# shellcheck disable=SC2016
printf 'search --no-floppy --label --set=root %s\nset prefix=($root)/boot/grub\n' "$vol" >"$work/early"
for platform in i386-pc x86_64-efi; do
    dir=$grub/$platform
    target=$work/core.img
    extra=()
    if [[ $platform == i386-pc ]]; then extra+=(biosdisk); fi
    [[ $platform != x86_64-efi ]] || target=$tree/EFI/BOOT/BOOTX64.EFI
    grub-mkimage -O "$platform" -d "$dir" -p /boot/grub -c "$work/early" -o "$target" \
        "${extra[@]}" part_gpt part_msdos fat iso9660 normal linux search search_label configfile \
        gfxmenu gfxterm all_video font png gfxterm_background serial echo test sleep reboot halt
done
cat "$grub/i386-pc/cdboot.img" "$work/core.img" >"$tree/boot/grub/bios.img"
truncate -s 8M "$work/esp.img"
mformat -i "$work/esp.img" ::
mmd -i "$work/esp.img" ::/EFI ::/EFI/BOOT
mcopy -i "$work/esp.img" "$tree/EFI/BOOT/BOOTX64.EFI" ::/EFI/BOOT/
xorriso -as mkisofs -r -J -iso-level 3 -V "$vol" \
    --grub2-mbr "$grub/i386-pc/boot_hybrid.img" -partition_offset 16 \
    --mbr-force-bootable -append_partition 2 0xef "$work/esp.img" -appended_part_as_gpt \
    -b boot/grub/bios.img -no-emul-boot -boot-load-size 4 -boot-info-table --grub2-boot-info \
    -eltorito-alt-boot -e '--interval:appended_partition_2:all::' -no-emul-boot \
    -o "$output" "$tree"
xorriso -indev "$output" -report_el_torito plain > "$work/boot"
grep -q 'BIOS' "$work/boot"
grep -q 'UEFI' "$work/boot"
(cd "$(dirname "$output")" && sha256sum "$(basename "$output")" > "$(basename "$output").sha256")
