#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
mkdir -p build dist
work=$(mktemp -d build/desktop.XXXXXXXX)
trap 'rm -rf -- "$work"' EXIT
root=$work/root
share=$root/usr/share/yaiba-shell
mkdir -p "$root/DEBIAN" "$root/usr/bin" "$share/assets"
install -m 644 desktop/{view,workspace,model}.py desktop/{style.css,sway.conf} "$share/"
install -m 644 desktop/assets/* "$share/assets/"
install -m 755 desktop/shell.py "$share/"
install -m 755 desktop/yaiba-session "$root/usr/bin/"
install -Dm 644 desktop/yaiba.desktop "$root/usr/share/wayland-sessions/yaiba.desktop"
ln -s ../share/yaiba-shell/shell.py "$root/usr/bin/yaiba-shell"
cat > "$root/DEBIAN/control" <<'CONTROL'
Package: yaiba-shell
Version: 0.1.0-1
Architecture: all
Maintainer: Yaiba OS packaging <yaiba-packaging@localhost>
Section: x11
Priority: optional
Depends: sway, foot, dbus-daemon, python3 (>= 3.11), python3-gi, python3-gi-cairo, gir1.2-gtk-3.0, gir1.2-gtklayershell-0.1, librsvg2-common, fonts-noto-core, shared-mime-info
Suggests: yaiba-devdash
Description: YAIBA Wayland desktop preview
 A dedicated Sway session, panel, dock, file browser and read-only Dev Center.
CONTROL
dpkg-deb --root-owner-group --build "$root" dist/yaiba-shell_0.1.0-1_all.deb
