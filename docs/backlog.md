# Backlog

One item per session. Tick it off and update `HANDOFF.md`.

## Base image

- [x] Recovery ISO from pinned Debian inputs (boots, `yaiba status`, poweroff)
- [x] ALLP packaged from the pinned upstream release
- [x] Live Debian image with ALLP installed
- [x] `yaiba` CLI and Yaiba OS branding inside the live image
- [x] Package a first YAIBA desktop preview on a Wayland compositor
- [x] Integrate the desktop in the live image, autologin, boot splash, GRUB menu title
- [x] First-run setup for personal installed accounts, retaining temporary Live login

## System safety (from docs/requirements.fa.md)

- [x] Installed APT pre-dpkg snapshot, post-dpkg health and manual Live rollback
- [ ] Cover upgrade paths outside APT and manage retention and ESP recovery
- [x] Opt-in project terminal with explicit file write and network switches
- [ ] Extend isolation to graphical applications and persistent policies
- [x] Project profiles and lockfile checks, including offline Nix evaluation and a local build
- [ ] Validate networked Nix builds against real project dependencies

## Interfaces

- [x] Desktop 11 mouse and keyboard actions, file clipboard and opt-in VMware share in Files

- [x] Add Software Update in Settings and Setup, on-demand GitHub deltas and local desktop package rollback

- [x] Fix Desktop 8 layout on resized windows, resume interrupted searches and remove idle preference polling on monitored systems

- [x] Deliver Desktop 8 in place on RC2 and Preview 7 with maximized modes, outline icons and clock-based Workspace lighting

- [x] Package yaiba-devd and render system status widgets from the CLI
- [x] Agent dashboard for explicitly named systemd user services
- [x] NetworkManager VPN controls with isolated WireGuard peer test
- [x] Local media queue and playback controls
- [ ] Test live VPN endpoints, sound devices and physical GPU and power behavior

## Housekeeping

- [x] MIT for original YAIBA code
- [x] Retain BIOS and UEFI support for Recovery
- [x] Integrate the RC2 desktop build, installer and recovery checks in the main OS project
- [ ] Rebuild on clean networked Debian, review redistribution inputs and sign release metadata
