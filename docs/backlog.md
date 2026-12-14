# Backlog

One item per session. Tick it off and update `HANDOFF.md`.

## Base image

- [x] Recovery ISO from pinned Debian inputs (boots, `yaiba status`, poweroff)
- [x] ALLP packaged from the pinned upstream release
- [x] Live Debian image with ALLP installed
- [ ] `yaiba` CLI and Yaiba OS branding inside the live image (built once,
      not yet verified by booting it)
- [x] Package a first YAIBA desktop preview on a Wayland compositor
- [ ] Integrate the desktop in the live image, autologin, boot splash, GRUB menu title
- [ ] First-run user setup instead of the plain live-config user

## System safety (from docs/requirements.fa.md)

- [ ] Snapshot before every upgrade, health check after, visible rollback
- [ ] Per-app/per-project isolation with explicit file and network access
- [ ] Project environments with switchable profiles and lockfiles

## Interfaces

- [ ] `yaiba-dev` daemon packaged (needs `packaging/systemd/user/yaiba-devd.service`)
- [ ] System status widgets fed by `yaiba`
- [ ] Agent dashboard
- [ ] VPN manager
- [ ] Media and music manager

## Housekeeping

- [ ] License for the Yaiba OS code
- [ ] Decide whether the recovery ISO should be UEFI-only
