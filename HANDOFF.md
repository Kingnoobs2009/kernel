# Handoff

State of the build, so a fresh session needs only this file.

Start a session with: "Read HANDOFF.md and AGENTS.md, then take the next item
from docs/backlog.md". End it by updating this file.

## Done and verified

- Recovery ISO builds unprivileged from pinned Debian 13 packages:
  `./scripts/build-iso.sh` -> `dist/yaiba-recovery-0.1.0-amd64.iso`.
  Fixed bug: the build script installed the 16-byte
  `usr/share/initramfs-tools/conf-hooks.d/busybox` instead of the busybox
  binary; selector now uses `-perm -111`.
  Verified in QEMU/OVMF: GRUB -> Rust init -> `/dev`, `/proc` mounted -> bash
  prompt -> `yaiba status` -> clean `poweroff -f`.
- ALLP deb builds from the pinned upstream release:
  `./scripts/build-allp-deb.sh` -> `dist/allp_0.6.11-1+yaiba1_amd64.deb`.
  Needs `packaging/allp/LICENSE` (taken from the ALLP repo, MIT).
- Live Debian image builds with `live-build` in a privileged container and
  contains ALLP installed. Verified by extracting `live/filesystem.squashfs`
  and by booting to the login prompt.

- `yaiba-devdash` deb builds and runs: unit at
  `packaging/systemd/user/yaiba-devd.service`, `yaiba-dev daemon` listens on
  `$XDG_RUNTIME_DIR/yaiba/devd.sock` and `yaiba-dev ping` answers.

- YAIBA desktop preview packaged separately for Debian 13 with Sway and
  GTK layer-shell. See `docs/desktop.md`. A minimal Debian kernel QEMU guest
  with a headless 1440x900 output ran Files, Dev Center with yaiba-dev,
  and foot. Keyboard search, theme switching and virtual pointer input
  worked. `scripts/test-desktop.sh` passed in that guest. No physical GPU
  or login tested. After syncing with main, all four desktop unit tests
  and the Debian package build passed. Rerun the headless test on a host
  with Sway and GTK layer-shell installed.

## Current work in progress

Next desktop step: install both debs on a Debian 13 test machine with
logind and a display manager, select YAIBA Preview and verify pointer input,
scaling and session exit. No autologin. The desktop targets one output
and does not include a screen locker. Keep live integration opt-in.

`scripts/build-debian-live.sh` now also installs `yaiba` (`yaiba-core` built
with cargo) into the image and writes branding:
`/usr/lib/os-release` (ID=yaiba), `/etc/issue`, `/etc/motd`.
A rebuild was started with the container command below; check
`dist/yaiba-debian-amd64.iso` timestamp and boot it.

## Build command that works

```sh
docker run --rm --privileged -v "$PWD":/build -w /build debian:trixie bash -lc '
  export DEBIAN_FRONTEND=noninteractive
  apt-get update && apt-get -y install build-essential live-build curl \
    ca-certificates grub-pc-bin grub-efi-amd64-bin mtools xorriso isolinux \
    syslinux-common dosfstools squashfs-tools
  curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
  export PATH=/root/.cargo/bin:$PATH
  ./scripts/build-debian-live.sh'
```

Gotchas:

- Debian 13 `rustc` 1.85 is too old (needs let-chains, 1.88+): install Rust
  with rustup inside the build container.
- `cc` is required as the linker: install `build-essential`.
- `mtools` is required by `grub-mkrescue`; on a host without root it can be
  unpacked from the Debian `mtools` deb and put on `PATH`.
- `--apt-options` **replaces** live-build's default options, so it must keep
  `-y` (`-y -o Acquire::Languages=none`); otherwise apt stops at
  `Do you want to continue? [Y/n] Abort.`
- `--apt-source-archives false` is required: the `deb-src` index for trixie
  404s on some mirrors and aborts the bootstrap.
- `debootstrap` can hang forever on a single download (no timeout): run the
  build under `timeout` with a retry loop, e.g. `timeout 1700` per attempt.
- The live build tree in `build/debian-live.*` is root-owned and is not
  removed by the script; remove it with a container when done.
- Recovery ISO is UEFI-only unless `grub-pc-bin` is present on the build host.

## Not done

- Desktop integration (the live image is console-only), boot splash, GRUB
  title branding.
- No license file for the Yaiba OS code.
- Requirements from `docs/requirements.fa.md` not implemented: isolation,
  snapshot-before-upgrade with health check, system status widgets, agent
  dashboard, VPN manager, media manager.
