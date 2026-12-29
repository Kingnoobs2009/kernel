#!/usr/bin/env bash
# Build in a clean Debian 13 amd64 VM. The first stage needs no privileges.
set -euo pipefail
gui=$(realpath "${1:?pass the trusted GUI checkout}")
cd "$(dirname "$0")/.."
project=$PWD
[[ $(dpkg --print-architecture) == amd64 && -x "$gui/scripts/build-desktop-deb.sh" ]]
mkdir -p build dist
if [[ $EUID != 0 ]]; then
    (cd "$gui" && /usr/bin/python3 -B -m unittest discover -s tests &&
        scripts/check-theme.py && scripts/check-ui-state.py && scripts/build-desktop-deb.sh && scripts/test-package.sh)
    cargo fetch --locked
    cargo test --locked --all-features
    cargo build --locked --release --bin yaiba-core
    scripts/build-allp-deb.sh
    scripts/build-devdash-deb.sh
    scripts/test-devdash-package.sh
    scripts/build-iso.sh
    echo "Packages ready. Run sudo scripts/build-desktop-live.sh '$gui' in the build VM."
    exit 0
fi
# Resolve only the pinned plugin revisions in a fresh staging directory.
work=$(mktemp -d "$project/build/live.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
stage=$work/yaiba-image
mkdir -p "$stage/gui/scripts" "$stage/plugins"
cp LICENSE "$stage/"
cp -a packaging/live packaging/zsh packaging/systemd/system "$stage/"
cp "$gui"/scripts/{test-hypr-live,test-widgets}.py "$stage/gui/scripts/"
install -m 755 target/release/yaiba-core "$stage/yaiba"
touch "$stage/.yaiba-disposable"
while read -r repo sha; do
    dest=$stage/plugins/${repo#*/}
    mkdir "$dest"
    git -C "$dest" init -q
    git -C "$dest" fetch --quiet --depth=1 "https://github.com/$repo.git" "$sha"
    test "$(git -C "$dest" rev-parse FETCH_HEAD)" = "$sha"
    git -C "$dest" archive "$sha" | tar -xf - -C "$dest"
    rm -rf "$dest/.git"
done <packaging/live/plugins.lock
cp "$gui"/dist/yaiba-shell_0.5.0-1+workspace2.hyprland6_all.deb dist/{allp_0.6.11-1+yaiba1,yaiba-devdash_0.1.0-1+yaiba1}_amd64.deb "$stage/"
# Keep the host's apt lists and installed package database out of the image.
packages=$(xargs <packaging/live/packages)
# mmdebstrap supplies $1 to the hook shell.
# shellcheck disable=SC2016
mmdebstrap --variant=minbase --architectures=amd64 --format=directory \
    --aptopt='APT::Install-Recommends "false"' \
    --include=ca-certificates \
    --customize-hook="copy-in $stage /tmp" \
    --customize-hook="chroot \"\$1\" sh -ec 'DEBIAN_FRONTEND=noninteractive apt-get -y -t trixie-backports --no-install-recommends install $packages /tmp/yaiba-image/*.deb'" \
    --customize-hook='chroot "$1" /bin/bash /tmp/yaiba-image/live/configure' \
    --customize-hook='rm -rf "$1/tmp/yaiba-image"' \
    trixie "$work/root" \
    'deb https://deb.debian.org/debian trixie main' \
    'deb https://deb.debian.org/debian trixie-backports main' \
    'deb https://security.debian.org/debian-security trixie-security main'
tar --numeric-owner --xattrs --one-file-system -cf "$work/root.tar" -C "$work/root" .
scripts/assemble-desktop.sh "$work/root.tar" "$gui"
