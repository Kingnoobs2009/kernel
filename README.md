# Yaiba OS — kernel

Build inputs for Yaiba OS, a Debian 13 (trixie) based system: a small
standalone recovery image, the live Debian image, and the Rust binaries that
run inside them.

This repository contains only build inputs and source. Build products (ISOs,
packages, cargo artifacts) are generated and are not committed.

## Desktop preview

[YAIBA Wayland session](docs/desktop.md) includes a Sway configuration,
native GTK shell, Files and a read-only Dev Center. Build it separately with
`./scripts/build-desktop-deb.sh`. The console live image is unchanged.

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
  apt-get update &&
  apt-get install -y live-build grub-pc-bin grub-efi-amd64-bin mtools \
    xorriso isolinux syslinux-common dosfstools squashfs-tools &&
  ./scripts/build-debian-live.sh'
```

Output: `dist/yaiba-debian-amd64.iso`. The package in `dist/` must be built
first (`build-debian-live.sh` expects it).

## Verified

- Recovery ISO boots under UEFI/OVMF, starts the Rust init, mounts `/dev`,
  `/proc` and `/sys`, runs `bash` on the serial console, reports `yaiba status`
  and powers off cleanly.
- Live Debian image boots to a login prompt and contains
  `allp 0.6.11-1+yaiba1` as an installed package.

## Known limitations

- The recovery ISO is UEFI-only unless `grub-pc-bin` is available on the build
  host; without the `i386-pc` GRUB modules no legacy BIOS entry is produced.
- There is no license file for the Yaiba OS code itself yet.
