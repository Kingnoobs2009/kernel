#!/usr/bin/env bash
# A trusted, offline rootfs export with relative ./ paths, numeric owners and xattrs.
set -euo pipefail
archive=$(realpath "${1:?prepared root tar}")
gui=$(realpath "${2:?GUI checkout}")
cd "$(dirname "$0")/.."
mkdir -p build dist
work=$(mktemp -d "$PWD/build/desktop-iso.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
tree=$work/tree
live=$tree/live
mkdir -p "$live" "$tree/.disk"
echo "YAIBA Live Desktop 0.2.0-rc2 amd64" > "$tree/.disk/info"
scripts/stage-menu.sh "$tree" "$gui"
recovery=yaiba-recovery-0.1.0-amd64.iso
(cd dist && sha256sum -c "$recovery.sha256")
xorriso -osirrox on -indev "dist/$recovery" \
    -extract /boot/linux "$live/recovery-linux" \
    -extract /boot/initramfs.gz "$live/recovery-initramfs.gz"
tar -tf "$archive" >"$work/paths"
for asset in vmlinuz initrd.img; do
    mapfile -t found < <(grep -E "^\\./boot/$asset-[0-9].*-amd64$" "$work/paths")
    [[ ${#found[@]} == 1 ]] || { echo "Expected a single $asset" >&2; exit 1; }
    tar -xOf "$archive" "${found[0]}" >"$live/$asset"
    test -s "$live/$asset"
done
for path in usr/share/yaiba-live/ephemeral usr/bin/yaiba-session usr/bin/yaiba usr/bin/yaiba-dev \
    usr/local/bin/yaiba-start usr/lib/live/config/9980-yaiba usr/bin/Hyprland etc/skel/.zprofile; do
    grep -Fxq "./$path" "$work/paths" || { echo "Missing $path" >&2; exit 1; }
done
tar -xOf "$archive" ./usr/share/doc/yaiba-live/packages.tsv > "$live/filesystem.packages"
grep -q '^yaiba-shell[[:space:]]0.5.0-1+workspace2.hyprland6$' "$live/filesystem.packages"
# Keep the boot pair once on the ISO. Never extract the system through an
# unprivileged user directory, which would lose IDs and setuid permissions.
cp --sparse=always --reflink=auto "$archive" "$work/fs.tar"
grep -E '^\./(boot/[^/]+|vmlinuz(\.old)?|initrd\.img(\.old)?)$' "$work/paths" >"$work/remove"
tar --delete --no-recursion -f "$work/fs.tar" -T "$work/remove"
mksquashfs - "$live/filesystem.squashfs" -tar -root-mode 755 -root-uid 0 -root-gid 0 \
    -comp zstd -Xcompression-level 14 -b 1M -noappend -no-progress <"$work/fs.tar"
unsquashfs -lln "$live/filesystem.squashfs" usr/bin/sudo | grep '^.rwsr-xr-x .*0/0 .*usr/bin/sudo$'
(cd "$tree" && sha256sum live/* > SHA256SUMS)
scripts/master-hybrid.sh "$tree" "$work/YAIBA-0.2.0-rc2-amd64.iso" YAIBA_LIVE
mv "$work"/YAIBA-*.iso* dist/
