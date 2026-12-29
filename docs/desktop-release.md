# YAIBA 0.2.0-rc2 | Live Desktop

This amd64 image pairs the Debian 13 base with the separately maintained GUI
and keeps the 0.1.0 Recovery environment independent. The existing v0.1.0
tag belongs to the console milestone. Never replace that tag or its assets.

## Boot

Choose **Live Desktop** to start Hyprland. The next entry requests software
rendering. The third opens the live console. Two Recovery entries use the
independent Rust initramfs on the display or a 115200 baud serial terminal.
Use BIOS or UEFI without Secure Boot. For an isolated trial, use QEMU with a
virtio graphics device, at least 3 GiB RAM and no physical disks attached.

```sh
cd dist
sha256sum -c YAIBA-0.2.0-rc2-amd64.iso.sha256
qemu-system-x86_64 -machine q35 -m 4096 -smp 4 -cpu max -vga none \
  -device virtio-vga -nic none -boot d -cdrom YAIBA-0.2.0-rc2-amd64.iso
```

The live user is temporary and has passwordless sudo. Anyone at the console
can use that account. The live desktop is ephemeral. Disk installation requires explicit action.
Do not place secrets in this session. Automatic locking and suspend in the
session menu are unavailable on the temporary account. Save work elsewhere
before powering off. Desktop logout returns to a shell. Run `yaiba-session`
there to restart. Super+Return opens a terminal, Super+A opens Quick Settings,
Super+I opens Control Center, Super+2 opens Dev Center, Super+Shift+E opens the power menu.

## Install on a disposable disk

Use a fresh virtual disk. Disconnect data drives. Create a test disk with
`qemu-img create -f qcow2 trial.qcow2 16G` and attach it with
`-drive file=trial.qcow2,if=virtio,format=qcow2` alongside the CD above.
Boot Live Desktop and choose Super+I → Setup → Review disks and install.
The console equivalent starts with `sudo yaiba-disk plan`. Check the device,
serial and size. The following example assumes the new virtual drive is vda.

```sh
sudo yaiba-disk install /dev/vda developer
```

This writes GPT, BIOS boot, EFI and Btrfs partitions. Use only a separate,
non-removable zero-filled disk of at least 8 GiB. Installation requires a
matching confirmation and a personal password of 12–128 printable characters
excluding colon. The installer checks the payload hashes and reads the whole
target before partitioning. Keep devices connected throughout. It refuses
existing data, partitions and short reads. No erase, encryption, disk resizing
or dual boot. A partial install can leave the trial disk unusable for retries.
Create another empty virtual disk in that case.

Remove the ISO and boot the drive. GRUB uses the fallback EFI path without
writing NVRAM. Log in at tty1 with your personal account. Zsh starts YAIBA.
The account has sudo and Nix access. Root password login is locked. Choose
Finish setup to dismiss the first-run panel on subsequent logins.

## Protect and restore an installed system

APT invokes `yaiba-disk snapshot` before package writes and `yaiba-disk health`
after dpkg. The preflight requires matching Btrfs mounts and 1 GiB free.
Failures require operator review. Direct dpkg, ALLP and manual filesystem
changes bypass these hooks. Use `sudo yaiba-disk list` and
`sudo yaiba-disk health` on the installation, or use the Setup tab.

To recover, boot the **Live console** or Live Desktop from the CD. Leave the
installed disk unmounted. Check the partition identity with `lsblk -f`.
Use the third partition labelled YAIBA_ROOT and select an exact listed name.

```sh
sudo yaiba-disk points /dev/vda3
sudo yaiba-disk restore /dev/vda3 NAME_FROM_POINTS
```

Confirm the displayed request. A writable clone of the selected read-only
snapshot replaces @root by atomic exchange. The former root stays under
@previous-*. Reboot from the drive and check health. The operation includes
system account information, packages and /boot. It excludes @home and the
EFI partition. Keep separate backups. There is no automatic snapshot pruning.
The independent Recovery shell exposes lower-level tools and uses a different
command set.

## Rebuild in a disposable Debian 13 amd64 VM

Use two trusted checkouts as siblings. The GUI is a separate private project.
Do not copy its history or credentials into the public kernel repository.
For the tested desktop, maintainers need the RC2 GUI changes in their
sibling checkout. The private release kit includes the patch under
`changes/GUI.patch`. From the kernel directory in a fresh workspace, point
`KIT` at the extracted kit and prepare a detached checkout.

```sh
git clone --no-checkout https://github.com/Yaiba-os/GUI.git ../GUI
git -C ../GUI checkout --detach 1d6b11d7a92464c9a83cb14402d4a6ceabef093d
git -C ../GUI apply --check "$KIT/changes/GUI.patch"
git -C ../GUI apply "$KIT/changes/GUI.patch"
grep -Fx 'Version: 0.5.0-1+workspace2.hyprland6' ../GUI/scripts/build-desktop-deb.sh
```

If you already have the matching GUI checkout, skip this preparation.
The console and independent Recovery builds do not need the GUI.

Install Rust 1.88+ with the x86_64-unknown-linux-musl target, then install
the build dependencies and run these commands from kernel.

```sh
sudo apt-get install build-essential dpkg-dev mmdebstrap ca-certificates curl git \
  python3 python3-gi python3-gi-cairo gir1.2-gtk-3.0 gir1.2-gtklayershell-0.1 \
  librsvg2-common librsvg2-bin lua5.4 cpio kmod xz-utils grub-common \
  grub-efi-amd64-bin grub-pc-bin xorriso mtools squashfs-tools fonts-dejavu-core
./scripts/build-desktop-live.sh ../GUI
sudo ./scripts/build-desktop-live.sh ../GUI
./scripts/verify-desktop-iso.sh dist/YAIBA-0.2.0-rc2-amd64.iso
```

The first invocation builds packages and Recovery. The second runs the
mmdebstrap image build. Use a clean, trusted VM because the second step runs
package maintainer scripts. The desktop image depends on Debian mirrors and
backports. Fresh builds may resolve different package revisions. The ISO
contains the installed package manifest and payload hashes. Recovery inputs
are verified against recovery/debian-inputs.txt. If a pinned input disappears,
restore the exact file from a trusted archive and verify it before retrying.

For a separate offline build, stage the locally built packages, pinned plugin
sources, launcher, tests and CLI in a clean Debian 13 root. Run the same
packaging/live/configure inside that root. Export a numeric-owner tar with
relative ./ paths and xattrs, omitting mounts, logs and temporary build files.
Then run `scripts/assemble-desktop.sh /path/to/root.tar ../GUI`. The two
routes share the GRUB menu, SquashFS builder, Recovery payload and ISO checks.

## Test boundaries

Run `YAIBA_TEST_SLOW_VM=1 yaiba-check` from a graphical terminal with Quick
Settings closed on workspace 1, 2 or 4. It changes workspaces and opens
temporary GTK windows. Check for a usable desktop after a shell crash and a
clean shutdown. Confirm real hardware input, GPU, multi-monitor, suspend,
audio and network behavior separately. The live preview includes Nix tooling.
Real project builds may require network access. The ALLP timer is installed
and disabled. Use `python3 -B -m unittest discover -s tests` for disk guard
tests without accessing a block device.

## Release review

The original YAIBA code uses MIT. Installed GUI Python files are included.
Keep the separate GUI repository and maintainer patches private. Review
third-party notices and stage corresponding sources for the exact distributed
versions before public distribution. Retain all package copyright files.
The manifest is on the CD under live/filesystem.packages.

After approving the final bytes, use the existing release key on a trusted host.
The following command verifies the digest before making a detached signature.
Distribute the verified public key fingerprint independently.

```sh
scripts/sign-desktop-release.sh dist/YAIBA-0.2.0-rc2-amd64.iso "$SIGNING_FINGERPRINT"
cd dist
gpg --verify YAIBA-0.2.0-rc2-amd64.iso.sha256.asc YAIBA-0.2.0-rc2-amd64.iso.sha256
sha256sum -c YAIBA-0.2.0-rc2-amd64.iso.sha256
```

The candidate has no release signature and does not support Secure Boot.
Both RC2 Live graphical sessions in QEMU (BIOS and UEFI) showed a virtio-gpu
queue warning at poweroff. The plain VGA Live console logged a busy loopback
device during shutdown. All three guests reached power down. Check for these
messages and test representative physical machines before stable release.
