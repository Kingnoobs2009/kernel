#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
project=$PWD
[[ "$(dpkg --print-architecture)" == amd64 ]] || {
    echo 'Build the Yaiba Dev Dashboard package on an amd64 Debian host.' >&2
    exit 1
}
command -v cargo >/dev/null || { echo 'Install Rust and Cargo in the build environment.' >&2; exit 1; }
command -v dpkg-deb >/dev/null || { echo 'Install dpkg-deb in the build environment.' >&2; exit 1; }
command -v rustc >/dev/null || { echo 'Install Rust 1.88+ (rustc) in the build environment.' >&2; exit 1; }

for input in Cargo.lock packaging/systemd/user/yaiba-devd.service docs/dev-dashboard-backend.fa.md; do
    [[ -f "$input" ]] || { echo "Required package input is missing: $input" >&2; exit 1; }
done

rust_version=$(rustc --version | awk '{print $2}')
if ! printf '%s\\n' 1.88.0 "$rust_version" | sort -V -C; then
    echo 'Rust 1.88 or newer is required to build yaiba-dev.' >&2
    rustc --version >&2
    exit 1
fi

export CARGO_TARGET_DIR="$project/build/cargo"
cargo build --locked --offline --release --features devdash --bin yaiba-dev

mkdir -p "$project/build" "$project/dist"
work=$(mktemp -d "$project/build/yaiba-devdash.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
root="$work/package"
mkdir -p "$root/DEBIAN" "$root/usr/bin" "$root/usr/lib/systemd/user" "$root/usr/share/doc/yaiba-devdash"
install -m 755 "$CARGO_TARGET_DIR/release/yaiba-dev" "$root/usr/bin/yaiba-dev"
install -m 644 packaging/systemd/user/yaiba-devd.service "$root/usr/lib/systemd/user/yaiba-devd.service"
install -m 644 docs/dev-dashboard-backend.fa.md "$root/usr/share/doc/yaiba-devdash/README.md"
install -m 644 LICENSE "$root/usr/share/doc/yaiba-devdash/copyright"
cat > "$root/DEBIAN/control" <<'EOF'
Package: yaiba-devdash
Version: 0.1.0-1+yaiba1
Architecture: amd64
Maintainer: Yaiba OS packaging <yaiba-packaging@localhost>
Section: utils
Priority: optional
Depends: systemd, libc6 (>= 2.39), libgcc-s1
Description: Local backend and CLI for the Yaiba Developer Dashboard
 Yaiba Dev Dashboard manages Nix project environments and user-level
 development tasks and services through a local Unix socket.
EOF

package=yaiba-devdash_0.1.0-1+yaiba1_amd64.deb
dpkg-deb --root-owner-group --build "$root" "$work/$package"
mv -- "$work/$package" "$project/dist/$package"
(
    cd "$project/dist"
    sha256sum "$package" > "$package.sha256"
)
