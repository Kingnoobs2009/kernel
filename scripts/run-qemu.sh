#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
iso=$PWD/dist/yaiba-recovery-0.1.0-amd64.iso
firmware=${YAIBA_OVMF_CODE:-/usr/share/OVMF/OVMF_CODE_4M.fd}
[[ -r "$iso" && -r "$firmware" ]] || {
    echo "Expected ISO at $iso and OVMF firmware at $firmware." >&2
    exit 1
}

case "${1:-}" in
    ""|--serial) ;;
    *) echo "Usage: $0 [--serial]" >&2; exit 2 ;;
esac

exec qemu-system-x86_64 -machine q35 -m 768 -smp 2 \
    -drive "if=pflash,unit=0,format=raw,readonly=on,file=$firmware" \
    -cdrom "$iso" -boot order=d -nic none -no-reboot -display none -serial stdio
