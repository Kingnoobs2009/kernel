#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
iso=${YAIBA_ISO:-$PWD/dist/yaiba-recovery-0.1.0-amd64.iso}
firmware=${YAIBA_OVMF_CODE:-/usr/share/OVMF/OVMF_CODE_4M.fd}

case "${1:-}" in
    ""|--serial) ;;
    -h|--help)
        echo "Usage: $0 [ISO] [--serial]"
        echo "  Defaults to the recovery ISO (headless, serial console)."
        echo "  Any other ISO, e.g. dist/yaiba-debian-amd64.iso, opens a window."
        exit 0
        ;;
    *) iso=$1 ;;
esac

[[ -r "$iso" && -r "$firmware" ]] || {
    echo "Expected a readable ISO ($iso) and OVMF firmware at $firmware." >&2
    exit 1
}

if [[ ${iso##*/} == *recovery* ]]; then
    ram=768
    display=(-display none -serial stdio)
else
    # The live image is a full Debian userland: give it a screen and more RAM.
    ram=${YAIBA_RAM:-2048}
    display=()
fi

exec qemu-system-x86_64 -machine q35 -m "$ram" -smp 2 \
    -drive "if=pflash,unit=0,format=raw,readonly=on,file=$firmware" \
    -cdrom "$iso" -boot order=d -nic none -no-reboot "${display[@]}"
