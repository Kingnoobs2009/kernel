# Handoff for the next AI — Yaiba OS

Date: 2026-12-15. Repository: `~/Documents/yaiba-os` (remote
`https://github.com/Yaiba-os/kernel.git`, branch `main`, HEAD `da907d4`).

**Status: this is a beta (0.1.0), NOT a final release.** The user was explicit:
the current image is a beta handed to the next person, not the finished OS.

This file records the user's requests, what was done, what was not, and the
facts needed to continue without re-reading the chat.

## 1. The user's requests (in order received)

1. Build **Yaiba OS**: a Debian 13 (trixie) based OS image with **ALLP** as the
   package manager inside the image.
2. ALLP must always end up at the latest release: a **weekly self-update
   timer**. Do NOT auto-run `allp upgrade` (a snapshot must come first).
3. **One OS, two boot-menu entries**: Yaiba OS and Yaiba Recovery. The recovery
   environment must be independent of the installed system (own kernel +
   initramfs), and recovery + live must live on **one ISO** with a boot menu.
4. **Branding** (Yaiba splash/name instead of Debian's) and a **`yaiba` CLI** in
   the live image.
5. **Kali-style zsh** prompt; later: replicate the user's own terminal setup
   (powerlevel10k, zsh-autosuggestions, zsh-syntax-highlighting,
   zsh-completions, fzf-tab), except `neofetch` and the login banner. The
   prompt frame must be **blue**.
6. Package **devdash** and write an **API spec** for a future UI/dashboard.
7. Give **progress reports** suitable for posting on Telegram.
8. **Commit and push** to GitHub and publish the ISO as a **GitHub release**.
9. "Look at **my system** and build/edit based on it" — i.e. the user wanted
   their own machine's setup reflected/applied, not just a generic image.
10. Complaint at the end: "what is version 1? we don't have a version one",
    and "you did not apply the edits I gave you on my system".

## 2. What was done

### Repository / code
- Rust workspace: `yaiba` CLI (`yaiba status`, `yaiba ports`), recovery init.
- `scripts/build-iso.sh` (unprivileged recovery ISO build) and
  `dist/yaiba-recovery-0.1.0-amd64.iso` — boots under UEFI/OVMF to a Rust
  init, mounts `/dev`, `/proc`, `/sys`, runs bash, `yaiba status`,
  clean `poweroff -f` (verified earlier).
- `scripts/build-allp-deb.sh` -> `dist/allp_0.6.11-1+yaiba1_amd64.deb`
  (ALLP 0.6.11, MIT license vendored in `packaging/allp/LICENSE`).
- `scripts/build-devdash-deb.sh`, systemd user unit
  `packaging/systemd/user/yaiba-devd.service`; `yaiba-dev daemon` listens on
  `$XDG_RUNTIME_DIR/yaiba/devd.sock`, `yaiba-dev ping` answers.
  `docs/devdash-api.md` holds the dashboard API spec (tested against the live
  socket). No UI was built (spec only, as requested).
- `scripts/build-debian-live.sh` builds the combined live ISO with `live-build`
  in a privileged `debian:trixie` container (full command in section 5).

### Live ISO (the main deliverable)
- One ISO, 460,128,256 bytes (439 MB), **sha256
  `1a43cf7f6a406b4e7bab124fed1c9b7b6903e23bb072342127e84afd26cc9d16`**,
  copied to `dist/yaiba-debian-amd64.iso` and `~/Downloads/`.
- Four boot entries, identical in UEFI (GRUB, `boot/grub/grub.cfg`) and BIOS
  (isolinux, `isolinux/live.cfg`), with the Yaiba splash:
  "Yaiba OS 0.1.0 (live)", "(live, fail-safe)", "Yaiba Recovery (local
  console)", "Yaiba Recovery (serial console)". Recovery ships its own kernel
  6.12.117 + initramfs extracted into `config/includes.binary/live/`;
  hook `0950-recovery.binary` asserts the entries exist.
- Inside the squashfs (verified by extraction): `usr/bin/yaiba`, `usr/bin/allp`,
  `usr/bin/zsh`, `usr/lib/os-release` with `ID=yaiba`, `/etc/issue`, `/etc/motd`,
  `yaiba-allp-update.timer` enabled (weekly `allp self-update --update-channel
  stable`), live-config stage `9990-yaiba-zsh` (chsh to zsh + skel copy).
- zsh: `/etc/zsh/zshrc` + `/etc/zsh/p10k.zsh` + `/etc/skel/.zshrc`; plugins
  bundled at `/usr/share/zsh/plugins/{powerlevel10k,zsh-completions,fzf-tab}`
  plus `/usr/share/zsh-autosuggestions` and `/usr/share/zsh-syntax-highlighting`
  (Debian packages). On `TERM=linux` the zshrc uses a Kali two-line prompt
  (blue frame + blue user@host + blue `$`, red `#` for root); elsewhere it
  loads powerlevel10k with the user's `~/.p10k.zsh` (byte-identical copy).
  `POWERLEVEL9K_DISABLE_GITSTATUS=true` (read-only live root).
- Boot-tested in QEMU (KVM): BIOS and UEFI menus (4 entries, splash), auto-login
  as `yaiba`, tty1 Kali prompt, `sudo allp detect` works as root, sudo has
  setuid.
- Release driver binaries are inside the ISO; other package managers detected
  as not installed (expected).

### Release
- GitHub release **`v0.1.0`**, published, at
  <https://github.com/Yaiba-os/kernel/releases/tag/v0.1.0>. Release notes were
  updated to the new hash. **Its ISO asset was deleted by `gh --clobber`
  before the replacement upload; the upload of the new ISO was still running
  (~96 KB/s, 20 MB test = 3m29s, so 439 MB ≈ 76 min) when this handoff was
  written. Only `yaiba-debian-amd64.iso.sha256` (89 bytes) is on the release
  right now.** To finish: see section 6.

## 3. What is NOT done / is wrong

1. **Release ISO upload incomplete.** The release currently has no ISO asset.
   Old ISO `…64ea6cd5…` was broken (see gotcha 7) and was removed.
2. **"Apply my edits on my system" was not done.** Only the repository got the
   config (`packaging/zsh/*`); the host files `~/.zshrc` and `~/.p10k.zsh` were
   not modified. The host `~/.zshrc` still runs
   `node ~/.banner.js && neofetch --ascii_distro bsd` (line 82). The repo
   `p10k.zsh` is a byte-identical copy of the host one, but
   `packaging/zsh/zshrc` (41 lines) is a **rewrite**, not a copy of the 82-line
   host `~/.zshrc`: aliases/PATH/history were kept, zinit replaced by direct
   plugin sourcing, `neofetch`/banner removed. Confirm with the user whether
   they wanted the **host machine** edited too, and what "edits" exactly.
3. **Version naming unresolved.** The tag is `v0.1.0` ("Yaiba OS 0.1.0"
   everywhere). The user says "we don't have version one". Decide whether to
   keep `0.1.0` or retag as `v1.0.0`; a retag means `git tag v1.0.0`, release
   rename/recreate, and updating version strings in README/release notes.
4. **No full end-to-end build after the zsh plugin hook was added.**
   `scripts/build-debian-live.sh` now lists `zsh-autosuggestions
   zsh-syntax-highlighting fzf git ca-certificates` and has hook
   `0910-zsh-plugins.hook.chroot` cloning powerlevel10k, zsh-completions and
   fzf-tab. The shipped ISO was produced by applying the same steps manually
   (verified inside the squashfs), so the script should be re-run once on a
   clean tree to prove it reproduces the ISO.
5. **Console-only image.** No desktop, no installer, no GRUB title branding.
   Recovery is not on the ESP (`\EFI\BOOT\BOOTX64.EFI`), so firmware fallback
   is missing. No license file for the Yaiba OS code.
6. Features in `docs/requirements.fa.md` still open: isolation,
   snapshot-before-upgrade + health check, dashboard widgets, agent dashboard,
   VPN manager, media manager (only the dashboard API spec exists).
7. Progress reports were given as chat status updates; no polished
   Telegram-ready post file exists.

## 4. Current verified facts (do not re-derive)

- ISO sha256 `1a43cf7f6a406b4e7bab124fed1c9b7b6903e23bb072342127e84afd26cc9d16`,
  460,128,256 bytes; copies in `dist/` and `~/Downloads/` with `.sha256`.
- Extracted `/live/filesystem.squashfs` matches the built squashfs; `sudo` is
  `-rwsr-xr-x root/root`; `etc/zsh/{zshrc,p10k.zsh}`, `etc/skel/.zshrc`,
  plugin dirs present; `etc/zsh/zshrc` contains the `TERM == linux` branch.
- Live login: user `yaiba`, password `live` (auto-login on tty1).
- Git HEAD `1468a6d` pushed to `origin/main`.

## 5. Build command that works

```sh
docker run --rm --privileged -v "$PWD":/build -w /build debian:trixie bash -lc '
  export DEBIAN_FRONTEND=noninteractive
  apt-get update && apt-get -y install build-essential live-build curl \
    ca-certificates grub-pc-bin grub-efi-amd64-bin mtools xorriso isolinux \
    syslinux-common dosfstools squashfs-tools
  # debootstrap calls plain wget, which can hang forever on a stalled download.
  printf "#!/bin/sh\nn=0\nuntil /usr/bin/wget --timeout=25 --tries=3 \"\$@\"; do n=\$((n+1)); [ \"\$n\" -ge 6 ] && exit 1; sleep 4; done\n" \
    > /usr/local/bin/wget && chmod +x /usr/local/bin/wget
  # Debian 13 rustc 1.85 is too old (let-chains need 1.88+).
  curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
  export PATH=/root/.cargo/bin:$PATH
  ./scripts/build-debian-live.sh'
```

- Build tree is fixed at `build/debian-live`; stage markers must be cleared
  before a retry: `cd build/debian-live && find .build -mindepth 1 -maxdepth 1
  ! -name config -exec rm -rf {} + ; rm -rf .lock chroot binary
  chroot.files chroot.packages.install chroot.packages.live`.
- `--apt-options` replaces live-build defaults, so it must include `-y`; the
  script also needs `--apt-source-archives false`.
- To patch an existing ISO instead of rebuilding (used here):
  ```sh
  xorriso -indev in.iso -outdev out.iso \
    -boot_image any keep -boot_image any boot_info_table=on \
    -rm /live/filesystem.squashfs -- -map new.squashfs /live/filesystem.squashfs
  ```
  Exit code 32 ("tolerated SORRY", MBR note) is normal; verify the result.

## 6. Finishing the release upload

```sh
cd ~/Documents/yaiba-os
gh release upload v0.1.0 dist/yaiba-debian-amd64.iso --clobber
gh release view v0.1.0 --json assets -q '.assets[] | "\(.name) \(.size)"'
# expected: yaiba-debian-amd64.iso 460128256
```
Uploading takes ~76 min on this connection; `--clobber` deletes the current
asset first, so do not interrupt it. Retry on "unexpected EOF". Alternatively
tell the user the ISO is ready locally in `~/Downloads/`.

## 7. Gotchas (learned the hard way)

1. **Squashfs ownership:** unpacking with `unsquashfs` as a normal user makes
   every file owned by that user and drops sudo's setuid bit; `allp` then
   refuses with "root-required executable is not owned by root: /usr/bin/apt-get".
   Always extract and rebuild `filesystem.squashfs` **as root** (a privileged
   container works). The old release ISO (sha `64ea6cd5…`) was broken exactly
   this way.
2. **KVM contention:** the user's VirtualBox VM "yaiba os" holds `/dev/kvm`;
   QEMU with `-enable-kvm` fails with "KVM: entry failed, hardware error 0x0".
   Use `-accel tcg`, or shut the VM down first.
3. `/tmp` is a 5.6 GB tmpfs; prune old ISO/squashfs copies before new builds
   (`/tmp/opencode` was used for scratch space). Root-owned trees there need a
   container to delete.
4. VGA console has no Nerd Font: p10k glyphs render as boxes, hence the
   Kali prompt fallback for `TERM=linux`.
5. live-build retries: mirror stalls need `Acquire::Retries=10`,
   `Acquire::http::Timeout=60`, `Acquire::http::Pipeline-Depth=0`; a failed
   binary stage eats `chroot/`, so a retry must clear the stage markers.
6. QEMU screen capture used QMP `screendump` over a unix socket + `convert`
   (no display). Boot serial log with `console=ttyS0`.
7. Release uploads to GitHub from this host are ~96 KB/s; `gh release upload`
   does not resume, and `--clobber` removes the old asset first.

## 8. What to hand to the next person

- Repo: <https://github.com/Yaiba-os/kernel> (source, scripts, docs).
- This document: `HANDOFF-FOR-NEXT-AI.md` in the repo root.
- Verified beta image: `~/Downloads/yaiba-debian-amd64.iso` and
  `dist/yaiba-debian-amd64.iso` in the repo,
  sha256 `1a43cf7f6a406b4e7bab124fed1c9b7b6903e23bb072342127e84afd26cc9d16`.
- Release page (beta, ISO upload may still be in flight):
  <https://github.com/Yaiba-os/kernel/releases/tag/v0.1.0>
- Build history and gotchas: `HANDOFF.md`.

## 9. Key files

- `scripts/build-debian-live.sh` — live ISO build (branding, ALLP timer, zsh,
  plugin hook `0910-zsh-plugins.hook.chroot`, recovery entries hook
  `0950-recovery.binary`).
- `packaging/zsh/zshrc`, `packaging/zsh/p10k.zsh` — shipped shell config.
- `packaging/boot/splash.png` — boot splash (GRUB + isolinux).
- `packaging/systemd/` — ALLP timer, devdash user unit.
- `docs/devdash-api.md` — dashboard API spec.
- `HANDOFF.md` — build history plus the full gotcha list.
- `dist/yaiba-debian-amd64.iso` (+ `.sha256`) — the beta image.
