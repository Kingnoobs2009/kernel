#!/usr/bin/env bash
# Run as an ordinary user in a Debian 13 test environment.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
python3 -B tests/test_desktop.py
./scripts/build-desktop-deb.sh
work=$(mktemp -d)
cleanup() {
    if [[ -n ${pid:-} ]]; then
        kill "$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
    fi
    rm -rf -- "$work"
}
trap cleanup EXIT
dpkg-deb -x dist/yaiba-shell_0.1.0-1_all.deb "$work"
export PATH="$work/usr/bin:$PATH" HOME="$work" XDG_RUNTIME_DIR="$work"
export WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1
export GSETTINGS_BACKEND=memory GDK_BACKEND=wayland YAIBA_PROJECT="$work/Development"
unset WAYLAND_DISPLAY DISPLAY SWAYSOCK
mkdir -p "$YAIBA_PROJECT/Rust"
cp docs/yaiba.toml.example "$YAIBA_PROJECT/yaiba.toml"
config=$work/usr/share/yaiba-shell/sway.conf
sway -C -c "$config"
sway -c "$config" >"$work/log" 2>&1 &
pid=$!
export SWAYSOCK="$work/sway-ipc.$UID.$pid.sock"
wait_for() {
    for attempt in {1..120}; do
        if [[ -S $SWAYSOCK ]] && swaymsg -t get_tree | grep -F "$1"; then return; fi
        sleep 0.25
    done
    cat "$work/log" >&2
    exit 1
}
wait_for 'YAIBA Files'
swaymsg workspace number 2
wait_for 'YAIBA Dev Center'
swaymsg workspace number 1
sleep 1
if grep -E 'Traceback|CRITICAL' "$work/log"; then exit 1; fi
