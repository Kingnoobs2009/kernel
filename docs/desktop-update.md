# Update the YAIBA desktop in place

Desktop 8 targets unmodified YAIBA 0.2.0-rc2 or Desktop Preview 7.
It updates only the desktop package. Your boot image, partitions and home
directory stay in place. Save open work before ending your session.

## Install

Open a terminal in YAIBA as your normal user. Use a new directory for the checkout.

```sh
git clone --depth 1 https://github.com/Yaiba-os/kernel yaiba8
./yaiba8/scripts/update-desktop
```

With a local copy you can run the second command offline. To check the
inputs and build without installing, add `--check`. To keep a local package
without installing, use `--output ./yaiba-shell-8.deb` with a new filename.

On success press **Super+Shift+E**, choose **Log out** and run
`yaiba-session` at the text console. Check the package with
`dpkg-query -W yaiba-shell`. Expect `0.5.0-1+workspace2.hyprland8`.

- Live media keep changes only until shutdown or reboot. Log out to reload
  the desktop without resetting the Live system.
- Installed systems use APT with downloads and removals disabled. Keep a
  backup and check your [snapshot coverage](recovery-snapshots.md) first.
  Live sessions use dpkg directly.
- If a package file differs, the updater stops before installation. Keep
  your customizations and check the reported file against the original
  package. Do not edit the checksums to bypass the check.

## Using the update

Select Home or Workspace in the top bar, or press Super+1 or Super+2.
Files and Dev Center open maximized with the dock and top bar accessible.
The shell uses monochrome outline icons and shorter transitions. Workspace
keeps the original summit and changes its lighting at 05:00, 11:00, 15:00,
17:00 and 20:00 using the guest clock. No location service is required.

VMware uses a default scale of 1. Run `yaiba-hd` for a temporary 1920×1080
preset at 100% on one compatible output. It requires an advertised mode
near 60 Hz. Restart the session to restore the default. The preset does
not enable hardware acceleration.

## Package inputs

The updater accepts `0.5.0-1+workspace2.hyprland6` and
`0.5.0-1+workspace2.hyprland7`. Running it again on Desktop 8 does nothing.
The manifest in `packaging/desktop8/files` records file modes, symlink
targets and SHA-256 digests. Each `@reuse A B N` directive copies N unchanged
lines from line A of RC2 or line B of Preview 7, counting from one. The
updater checks the result before packaging and requests sudo only to install.
Use a trusted checkout. The manifest checks consistency within that checkout.
