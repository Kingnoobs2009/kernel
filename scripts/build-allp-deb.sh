#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
project=$PWD
cache=${YAIBA_ALLP_CACHE:-"$project/build/cache"}
mkdir -p "$cache" "$project/build" "$project/dist"

upstream_version=0.6.11
package_version="$upstream_version-1+yaiba1"
archive="allp-v$upstream_version-x86_64-unknown-linux-gnu.tar.gz"
digest=cefe7202e49fd82800e4f39d5a7ff0d07afaca8ff67e82ade4304bfc50c0894d
work=$(mktemp -d "$project/build/allp.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT

verify() {
    printf '%s  %s\n' "$digest" "$1" | sha256sum --status -c -
}

if ! verify "$cache/$archive" 2>/dev/null; then
    curl --fail --silent --show-error --location --retry 2 --max-time 120 \
        "https://github.com/allp-manager/allp-manager/releases/download/v$upstream_version/$archive" \
        --output "$work/$archive"
    verify "$work/$archive" || { echo "Checksum mismatch: $archive" >&2; exit 1; }
    mv -- "$work/$archive" "$cache/$archive"
fi

root=$work/package
mkdir -p "$root"/{DEBIAN,usr/bin,usr/share/doc/allp}
tar -xOzf "$cache/$archive" -- allp > "$root/usr/bin/allp"
chmod 755 "$root/usr/bin/allp"
install -m 644 packaging/allp/LICENSE "$root/usr/share/doc/allp/copyright"
cat > "$root/DEBIAN/control" <<EOF
Package: allp
Version: $package_version
Architecture: amd64
Maintainer: Yaiba OS packaging <yaiba-packaging@localhost>
Section: admin
Priority: optional
Depends: apt, libc6 (>= 2.39), libgcc-s1
Homepage: https://github.com/allp-manager/allp-manager
Description: Package-manager orchestrator for Yaiba OS
 Allp provides a common command-line interface for APT and other
 supported package managers. This package contains the official amd64 build.
EOF

package="allp_${package_version}_amd64.deb"
dpkg-deb --root-owner-group --build "$root" "$work/$package"
mv -- "$work/$package" "$project/dist/$package"
(
    cd "$project/dist"
    sha256sum "$package" > "$package.sha256"
)
