# Yaiba OS — kernel

Build inputs for Yaiba OS, a Debian 13 (trixie) based system: a small
standalone recovery image, the live Debian image, and the Rust binaries that
run inside them.

The current combined **Hyprland desktop candidate** is 0.2.0-rc2.
See [build and test instructions](docs/desktop-release.md). The older
[v0.1.0 release](https://github.com/Yaiba-os/kernel/releases/tag/v0.1.0)
is a separate console milestone.

Build products stay in ignored directories. The desktop source lives in
Yaiba-os/GUI and is supplied as a separate checkout. The older Sway example
under desktop/ is not used to produce this image.

## Software Update

On YAIBA RC2 and Desktops 7–9, run `./scripts/update-desktop --gui` once
from a trusted checkout. This installs Desktop 10, including the Desktop 9
layout fixes. Open **Settings → Software Update** or **Control Center →
Setup → Software Update** for later updates and rollback. Changes to a
Live session disappear at reboot. See the [update guide](docs/desktop-update.md).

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
| `scripts/build-desktop-live.sh` | Builds the combined Hyprland live image with the sibling GUI checkout |
| `scripts/build-devdash-deb.sh` | Packages the developer dashboard daemon |
| `scripts/run-qemu.sh` | Boots the recovery ISO in QEMU with OVMF |
| `docs/` | Requirements and backend notes (Persian); `docs/devdash-api.md` is the client spec for UI work |
| `packaging/` | Files used while packaging |

## Build

### Recovery ISO (unprivileged)

Requires `cargo` with the `x86_64-unknown-linux-musl` target, plus `curl`,
`dpkg-deb`, `cpio`, `gzip`, `xz`, `depmod`, `grub-mkimage` with both i386-pc and x86_64-efi modules, `xorriso`,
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

## Previous console image verification

- Recovery ISO boots under UEFI/OVMF, starts the Rust init, mounts `/dev`,
  `/proc` and `/sys`, runs `bash` on the serial console, reports `yaiba status`
  and powers off cleanly.
- Live Debian image boots to a login prompt (`Yaiba OS 0.1.0 yaiba ttyS0`)
  and contains `allp 0.6.11-1+yaiba1` installed, the `yaiba` CLI, system zsh
  with the Kali-style prompt on the console (powerlevel10k in a real
  terminal) and its plugins, and the weekly `allp self-update` timer enabled.
- Both menu paths of the combined ISO boot in QEMU: live to the login prompt,
  recovery to `yaiba-recovery#` with its own kernel and initramfs.

## Desktop candidate

Super+I opens Control Center. Installation is opt-in and accepts a separate
zero-filled disk only. Test in an isolated VM. The installer creates a personal
account and separate Btrfs system, home and snapshot subvolumes. For APT
protection and offline rollback see [the operator guide](docs/desktop-release.md).
The ISO is unsigned. Secure Boot and encrypted or dual-boot installs are outside
this candidate. See the [backlog](docs/backlog.md).

Original YAIBA code is distributed under [MIT](LICENSE). Debian packages,
the Linux kernel, GRUB, third-party tools, fonts and artwork retain their own
licenses. The GUI comes from a separate checkout.
