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
- Live Debian image (one ISO, recovery included) builds with `live-build` in a
  privileged container: `dist/yaiba-debian-amd64.iso`, 439 MB,
  sha256 `1a43cf7f6a406b4e7bab124fed1c9b7b6903e23bb072342127e84afd26cc9d16`
  (copy in `~/Downloads/`). Verified by extracting the squashfs (yaiba, allp,
  zsh, timer + symlink, `ID=yaiba`) and by booting both menu paths in QEMU.
- zsh no longer greets a fresh live session with `zsh-newuser-install`: zsh
  runs that wizard when the account has no startup file, so `/etc/skel/.zshrc`
  ships in the image and the live-config stage copies it into the live home.
  Verified by booting to tty1: automatic login, then
  `┌──(yaiba@yaiba)-[~]` / `└─$`.
- Shell config is the user's own zsh setup, system-wide in `/etc/zsh/zshrc`:
  zsh-autosuggestions, zsh-syntax-highlighting, zsh-completions, fzf-tab and
  powerlevel10k (`/etc/zsh/p10k.zsh`) ship in the image, so nothing is
  downloaded at login. `neofetch`, the login banner and zinit are left out.
- On the VGA console (`TERM=linux`) p10k's Nerd Font glyphs would be boxes, so
  `/etc/zsh/zshrc` falls back to the Kali two-line prompt in blue:
  frame `%F{%(#.blue.green)}`, user@host `%F{%(#.red.blue)}`, bold path,
  `%(#.%F{red}#.%F{blue}$)` symbol. In any other terminal p10k loads the
  user's `p10k.zsh`, so the remote/terminal session looks like their desktop.
- Both bootloaders carry the same four entries and the Yaiba splash: UEFI reads
  `boot/grub/grub.cfg`, BIOS reads `isolinux/live.cfg`; editing only the former
  is why a BIOS boot showed plain Debian. Checked with QEMU screendumps of the
  isolinux and GRUB menus.
- `yaiba-devdash` deb builds and runs: unit at
  `packaging/systemd/user/yaiba-devd.service`, `yaiba-dev daemon` listens on
  `$XDG_RUNTIME_DIR/yaiba/devd.sock` and `yaiba-dev ping` answers.
  API spec in `docs/devdash-api.md` (tested against the live socket).
- The optional [Wayland desktop preview](docs/desktop.md) is packaged separately.
  Earlier headless Sway tests in QEMU covered Files, Dev Center and foot.
  All four desktop unit tests and the Debian package build passed again.
  The headless test requires Sway and GTK layer-shell. Next, test login,
  pointer input, scaling and logout on Debian 13 with a display manager.
  Use a disposable session on one output. The preview has no screen locker.

## Boot test of this ISO

```sh
cd /tmp/opencode
xorriso -osirrox on -indev ~/Downloads/yaiba-debian-amd64.iso \
  -extract /live/vmlinuz vmlinuz -extract /live/initrd.img initrd.img \
  -extract /live/recovery-linux rc-linux -extract /live/recovery-initramfs.gz rc-initrd.gz
# Live system -> "Yaiba OS 0.1.0 yaiba ttyS0" + login prompt
qemu-system-x86_64 -m 2048 -kernel vmlinuz -initrd initrd.img \
  -append 'boot=live components hostname=yaiba username=yaiba console=ttyS0' \
  -cdrom ~/Downloads/yaiba-debian-amd64.iso -display none -serial file:kboot.log
# Recovery -> "Yaiba Recovery 0.1.0 | Rust init | Debian Linux" + yaiba-recovery#
qemu-system-x86_64 -m 1024 -kernel rc-linux -initrd rc-initrd.gz \
  -append 'rdinit=/recovery-init console=ttyS0' -display none -serial file:rboot.log
```

The ISO's own GRUB menu is graphical, so a serial log of a `-cdrom` boot shows
only firmware output; use `-kernel/-initrd` as above to see the serial console.

## What the live ISO contains

`scripts/build-debian-live.sh` produces one ISO with a four-entry GRUB menu:
Live system, Live fail-safe, Yaiba Recovery (local console), Yaiba Recovery
(serial console). Recovery boots its own kernel+initrd extracted from
`dist/yaiba-recovery-0.1.0-amd64.iso` into `config/includes.binary/live/`, so it
never mounts the installed root.

Also installed by that script:

- `yaiba` (`yaiba-core` via cargo), `/usr/lib/os-release` (ID=yaiba),
  `/etc/issue`, `/etc/motd`.
- System zsh: `packaging/zsh/zshrc` -> `/etc/zsh/zshrc`,
  `packaging/zsh/p10k.zsh` -> `/etc/zsh/p10k.zsh`, live-config stage
  `9990-yaiba-zsh` runs `chsh -s /usr/bin/zsh yaiba`.
- `yaiba-allp-update.service`/`.timer`: weekly `allp self-update
  --update-channel stable` (no `allp upgrade`; snapshots come first).
- Chroot hook `0900-allp.hook.chroot` asserts all of the above exist.

## Build command that works

```sh
docker run --rm --privileged -v "$PWD":/build -w /build debian:trixie bash -lc '
  export DEBIAN_FRONTEND=noninteractive
  apt-get update && apt-get -y install build-essential live-build curl \
    ca-certificates grub-pc-bin grub-efi-amd64-bin mtools xorriso isolinux \
    syslinux-common dosfstools squashfs-tools
  # Network stall guard: debootstrap calls plain wget with no timeout.
  printf "#!/bin/sh\nn=0\nuntil /usr/bin/wget --timeout=25 --tries=3 \"\$@\"; do n=\$((n+1)); [ \"\$n\" -ge 6 ] && exit 1; sleep 4; done\n" \
    > /usr/local/bin/wget && chmod +x /usr/local/bin/wget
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
- `debootstrap` hangs on a stalled download and fails on a flaky one with
  `Couldn't download packages: ...`: use the `wget` shim above and
  `--debootstrap-options --cache-dir=...` (the script sets it), so a retry
  reuses the debs it already fetched.
- The build tree is fixed at `build/debian-live` on purpose (package cache
  survives a retry). Consequences: the script removes a stale `.lock` itself,
  uses `ln -sf` for the timer symlink, and a run interrupted mid-bootstrap
  needs `rm -rf build/debian-live/{chroot,binary}` before retrying.
- The Debian mirror has bursts of multi-minute stalls: the script keeps
  `Acquire::Retries=10`, `Acquire::http::Timeout=60`,
  `Acquire::http::Pipeline-Depth=0` and retries a failed `lb build` up to
  three times. A failed *binary* stage eats `chroot/`, so the retry drops
  `chroot/`, `binary/` and every stage marker in `.build/` (except
  `.build/config`) and starts the tree again from `cache/` (packages) and
  `build/debootstrap-cache` (debs) — both survive. Forgetting the markers
  makes the "retry" skip bootstrap and die on a missing `chroot/`.
- The tree is root-owned; remove it with a container when done.
- Patching the ISO's `filesystem.squashfs` must be done as root: unpacking with
  `unsquashfs` as a normal user makes every file owned by that user and drops
  sudo's setuid bit, which breaks `allp` (it refuses a root-required binary
  not owned by root). Remaster: extract as root in a container, `mksquashfs`
  there too, then `xorriso -indev ... -outdev ... -boot_image any keep
  -boot_image any boot_info_table=on -rm /live/filesystem.squashfs --
  -map new.squashfs /live/filesystem.squashfs` (exit 32 "tolerated SORRY" is
  the MBR note, the image is still valid).
- Recovery ISO is UEFI-only unless `grub-pc-bin` is present on the build host.

## Not done

- Desktop integration in the console-only live image and GRUB title branding.
- Recovery on the ESP for firmware fallback (`\EFI\BOOT\BOOTX64.EFI` in a
  small FAT partition) is not implemented; recovery currently lives on the ISO.
- No license file for the Yaiba OS code.
- Requirements from `docs/requirements.fa.md` not implemented: isolation,
  snapshot-before-upgrade with health check, system status widgets, agent
  dashboard, VPN manager, media manager. UI spec for the dashboard exists in
  `docs/devdash-api.md`.
