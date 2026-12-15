# Yaiba OS — kernel

Build inputs for Yaiba OS, a Debian 13 (trixie) based system: a small
standalone recovery image, the live Debian image, and the Rust binaries that
run inside them.

Built images are published as releases:
<https://github.com/Yaiba-os/kernel/releases>. The `v0.1.0` ISO carries both
the live system and the recovery environment in one boot menu.

This repository contains only build inputs and source. Build products (ISOs,
packages, cargo artifacts) are generated and are not committed.

## Desktop preview

The optional [YAIBA Wayland session](docs/desktop.md) includes a Sway
configuration, native GTK shell, Files and a read-only Dev Center.
Build it separately with `./scripts/build-desktop-deb.sh`. The console
live image is unchanged.

## Layout

| Path | Purpose |
| --- | --- |
| `src/main.rs` | `yaiba-core`: `yaiba` CLI, live system status and diagnostics |
| `src/bin/yaiba-recovery.rs` | PID 1 for the recovery initramfs (static musl) |
| `src/bin/recovery/rollback.rs` | Btrfs snapshot rollback used by the recovery shell |
| `src/bin/yaiba-dev.rs`, `src/devdash.rs` | `yaiba-dev` developer dashboard daemon (`--features devdash`) |
| `recovery/debian-inputs.txt` | Debian packages and kernel inputs pinned by SHA-256 |
| `recovery/` | initramfs assets: GRUB menu, bashrc, btrfs demo, console |
| `scripts/build-iso.sh` | Builds the recovery ISO, no root required |
| `scripts/build-allp-deb.sh` | Packages the official ALLP release as a Debian package |
| `scripts/build-debian-live.sh` | Builds the live Debian image with ALLP installed (root + `live-build`) |
| `scripts/build-devdash-deb.sh` | Packages the developer dashboard daemon |
| `scripts/run-qemu.sh` | Boots the recovery ISO in QEMU with OVMF |
| `docs/` | Requirements and backend notes (Persian); `docs/devdash-api.md` is the client spec for UI work |
| `packaging/` | Files used while packaging |

## Build

### Recovery ISO (unprivileged)

Requires `cargo` with the `x86_64-unknown-linux-musl` target, plus `curl`,
`dpkg-deb`, `cpio`, `gzip`, `xz`, `depmod`, `grub-mkrescue`, `xorriso`,
`mformat` and `mcopy` (mtools).

```sh
./scripts/build-iso.sh
./scripts/run-qemu.sh            # UEFI serial console
```

Output: `dist/yaiba-recovery-0.1.0-amd64.iso`.

The ISO is built from the pinned Debian kernel, modules and userspace
packages only; nothing is taken from the host distribution, and every download
is verified against `recovery/debian-inputs.txt`.

### ALLP package

```sh
./scripts/build-allp-deb.sh
```

Downloads the pinned official `allp` release archive, verifies its SHA-256 and
wraps the binary in a Debian package. Output:
`dist/allp_0.6.11-1+yaiba1_amd64.deb`.

ALLP itself lives at <https://github.com/allp-manager/allp-manager> and is MIT
licensed; see `packaging/allp/LICENSE`.

### Live Debian image with ALLP

Run as root on a Debian build host, or reuse the container invocation below.

```sh
docker run --rm --privileged -v "$PWD":/build -w /build debian:trixie bash -c '
  export DEBIAN_FRONTEND=noninteractive
  apt-get update &&
  apt-get install -y build-essential live-build curl ca-certificates \
    grub-pc-bin grub-efi-amd64-bin mtools xorriso isolinux syslinux-common \
    dosfstools squashfs-tools &&
  # debootstrap calls plain wget, which can hang forever on a stalled download.
  printf "#!/bin/sh\nn=0\nuntil /usr/bin/wget --timeout=25 --tries=3 \"\$@\"; do n=\$((n+1)); [ \"\$n\" -ge 6 ] && exit 1; sleep 4; done\n" \
    > /usr/local/bin/wget && chmod +x /usr/local/bin/wget &&
  # Debian 13 rustc is too old for the workspace (needs let-chains).
  curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable &&
  export PATH=/root/.cargo/bin:$PATH &&
  ./scripts/build-debian-live.sh'
```

Output: `dist/yaiba-debian-amd64.iso`, one ISO with four boot menu entries
(live system, live fail-safe, recovery local console, recovery serial
console). The package in `dist/` must be built first
(`build-debian-live.sh` expects it).

## Verified

- Recovery ISO boots under UEFI/OVMF, starts the Rust init, mounts `/dev`,
  `/proc` and `/sys`, runs `bash` on the serial console, reports `yaiba status`
  and powers off cleanly.
- Live Debian image boots to a login prompt (`Yaiba OS 0.1.0 yaiba ttyS0`)
  and contains `allp 0.6.11-1+yaiba1` installed, the `yaiba` CLI, system zsh
  with the Kali-style prompt on the console (powerlevel10k in a real
  terminal) and its plugins, and the weekly `allp self-update` timer enabled.
- Both menu paths of the combined ISO boot in QEMU: live to the login prompt,
  recovery to `yaiba-recovery#` with its own kernel and initramfs.

## Known limitations

- The recovery ISO is UEFI-only unless `grub-pc-bin` is available on the build
  host; without the `i386-pc` GRUB modules no legacy BIOS entry is produced.
- The live image is console-only: no desktop, no installer, no boot splash.
- Recovery is not on the ESP (no firmware fallback `\EFI\BOOT\BOOTX64.EFI`).
- There is no license file for the Yaiba OS code itself yet.
