# Handoff

Read AGENTS.md first. Keep generated files under build/ and dist/.
Use docs/backlog.md for open work. Keep this handoff under 100 lines.

## Desktop 8 update

- scripts/update-desktop reconstructs yaiba-shell hyprland8 from stock
  hyprland6 (RC2) or hyprland7 files. See docs/desktop-update.md. Preserve
  the historical ISO build pins and keep the sibling GUI checkout private.
- Compared both staged package trees to the reference, ran the kernel
  Python tests and upgraded Preview 7 in QEMU Live. Restarted the session,
  checked Hyprland config, Home, Workspace and the clock-driven illustration.
- Next test the upgrade on an installed disposable Btrfs VM, verify its APT
  snapshot and reboot, then exercise VMware SVGA and yaiba-hd. Live changes
  only last until reboot. Never regenerate the manifest from a modified guest.

## Current milestone

- Desktop 0.2.0-rc2 for amd64. Debian 13, Hyprland 0.55.2, separate
  Yaiba-os/GUI package 0.5.0-1+workspace2.hyprland6. Recovery stays at
  0.1.0. Preserve v0.1.0 and its assets. The RC2 source integration is
  separate from the ISO release. Use the private RC2 GUI patch as described
  in docs/desktop-release.md when preparing the sibling checkout.
- Final local ISO SHA-256
  d75f5d373ba4b9e80b63368e2ef81b4ba04f487135b6d147829840413f4a34ec
- The original code uses MIT. Installed GUI Python files are approved for
  inclusion in the ISO. Keep private repository history and review patches
  outside public assets. Consult docs/desktop-release.md for operator steps.
- This build used a verified RC1 root in an isolated Debian VM, updated
  packages, packaging/live/configure, scripts/assemble-desktop.sh and
  scripts/verify-desktop-iso.sh. The Rust binaries, ALLP 0.6.11 package
  and independent Recovery payload are unchanged. ALLP timer stays off.
- Live-config creates an ephemeral account with passwordless sudo on the
  live medium. The actual account and boot=live matter in 9980-yaiba.
  Session exit falls back to the shell. Installed systems use a personal
  account at tty1, a locked root password and first-run Control Center.

## Verification

- All five boot entries exercised in QEMU across BIOS and OVMF. Desktop,
  software rendering, live console, local Recovery and serial Recovery.
  yaiba-check passed in the graphical Live session.
- Blank 8 GiB virtual disk install with both GRUB targets. A second install
  was refused. APT pre/post hooks ran in the installed root, then Live
  restored a read-only Btrfs point, retained the former root and preserved
  the home marker. Booted this restored disk to BIOS login and UEFI desktop.
- 128 GUI tests, six GTK tests, 16 styles, 20 icons, daemon fixtures and
  ten disk guard tests passed. Live checks covered project isolation,
  a real user service, WAV decoding to a fake sink, Nix profile changes
  and a local offline derivation. A privileged NetworkManager test used the
  GUI adapter to connect, ping and disconnect a local WireGuard peer.
- Two graphical Live poweroffs reached power down with a virtio-gpu queue
  warning. Plain VGA console poweroff reported a busy Live loop device.
  Preserve these observations for physical graphics and shutdown testing.
- APT hooks exclude direct dpkg and ALLP. Snapshots exclude home and ESP.
  Keep separate backups. No automatic pruning, encryption or dual boot.

## Next step

- Run scripts/build-desktop-live.sh with a clean sibling GUI checkout in
  a networked disposable Debian 13 VM. It needs Rust 1.88+, the musl target
  and both GRUB platforms. Moving archives may change package versions.
  Regenerate manifests, sources and checksums for new bytes and repeat QA.
- Review hardware, shutdown, audio output, external network and VPN,
  user authorization and real project dependencies. Use disposable devices.
- The RC2 Debian source pool was staged and verified against 1,703 records
  from signed indexes. Review the final distribution set with the notices.
  Only use an authorized existing release key on a trusted signing host.
  The candidate is unsigned and lacks Secure Boot support.
