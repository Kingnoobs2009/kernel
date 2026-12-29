#!/usr/bin/env bash
set -euo pipefail
project=$(cd "$(dirname "$0")/.." && pwd)
menu=${1:?ISO tree}/boot/grub
gui=${2:?GUI checkout}
fonts=/usr/share/fonts/truetype/dejavu
mkdir -p "$menu"
install -m 644 "$project"/packaging/live/{grub.cfg,theme.txt} "$menu/"
install -m 644 "${GRUB_FONT:-/usr/share/grub/unicode.pf2}" "$menu/unicode.pf2"
grub-mkfont -s 32 -o "$menu/title.pf2" "$fonts/DejaVuSans-Bold.ttf"
grub-mkfont -s 19 -o "$menu/body.pf2" "$fonts/DejaVuSans.ttf"
grub-mkfont -s 15 -o "$menu/note.pf2" "$fonts/DejaVuSans.ttf"
rsvg-convert -w 66 -h 66 --page-width 1024 --page-height 768 --left 122 --top 99 \
    -b '#101725' -o "$menu/background.png" "$gui/desktop/assets/yaiba.svg"
grub-script-check "$menu/grub.cfg"
