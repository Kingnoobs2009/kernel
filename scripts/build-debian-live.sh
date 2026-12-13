#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
project=$PWD
if [[ $EUID -ne 0 ]]; then
    echo 'Build the Debian live image as root inside a Debian build VM.' >&2
    exit 1
fi
command -v lb >/dev/null || { echo 'Install live-build in the build VM.' >&2; exit 1; }

package=${1:-"$project/dist/allp_0.6.11-1+yaiba1_amd64.deb"}
package=$(realpath -- "$package")
[[ "$(dpkg-deb -f "$package" Package)" == allp &&
    "$(dpkg-deb -f "$package" Architecture)" == amd64 ]] || {
    echo "Expected the amd64 ALLP Debian package: $package" >&2
    exit 1
}

mkdir -p "$project/build" "$project/dist"
work=$(mktemp -d "$project/build/debian-live.XXXXXXXX")
cd "$work"
lb config --mode debian --distribution trixie --architectures amd64 \
    --binary-images iso-hybrid --debian-installer none --iso-volume 'YAIBA_DEBIAN' \
    --bootappend-live 'boot=live components hostname=yaiba username=yaiba'

mkdir -p config/packages.chroot config/package-lists config/hooks/live
install -m 644 "$package" config/packages.chroot/
printf '%s\n' live-boot live-config systemd-sysv sudo flatpak > config/package-lists/yaiba.list.chroot
cat > config/hooks/live/0900-allp.hook.chroot <<'EOF'
#!/bin/sh
set -eu
test "$(dpkg-query -W -f='${db:Status-Status}' allp)" = installed
/usr/bin/allp --version
EOF
chmod 755 config/hooks/live/0900-allp.hook.chroot

lb build
install -m 644 live-image-amd64.hybrid.iso "$project/dist/yaiba-debian-amd64.iso"
