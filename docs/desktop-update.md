# YAIBA Software Update

Software Update manages the `yaiba-shell` desktop package. It does not install
the OS, partition disks, replace the Linux kernel or upgrade Debian dependencies.
Live changes, including backups, disappear when the machine restarts.
For persistence, apply the update while booted from the installed YAIBA system.

## First use

On an unmodified RC2, Preview 7, Desktop 8 or Desktop 9, run these commands
from the YAIBA terminal as your regular user. Choose a new checkout directory.

```sh
git clone --depth 1 https://github.com/Yaiba-os/kernel yaiba10
./yaiba10/scripts/update-desktop --gui
```

Select **Install Desktop 10**. Installed accounts authorize through sudo
in a terminal. The official Live session uses its existing passwordless sudo.
No password is collected by the graphical application. The bootstrap includes
the previous updates, so no intermediate install is needed.

For the optional offline disc, keep the boot image connected, attach the
update as a second CD/DVD and use an empty /mnt directory.

```sh
sudo mount -L YAIBA_UPDATE10 /mnt
sh /mnt/install
```

Close the updater before running `sudo umount /mnt`. For a text console use
`sh /mnt/install --cli` or run `./scripts/update-desktop` from the checkout.
Add `--check` to verify and build without installing, or use
`--output ./yaiba-shell-10.deb` to write a new package. Manually installing
that package bypasses the updater's backup step.

## Install and restore

After an installation or a restore, save work, press **Super+Shift+E**,
choose **Log out** and run `yaiba-session` at the console. Check
`dpkg-query -W yaiba-shell` for the installed version. After the initial
Desktop 10 bootstrap, use Software Update to install Desktop 11. The
version should then end in `hyprland11`.

Open **Settings → Software Update**, **Control Center → Setup → Software
Update**, or run `yaiba-update`. Opening the window checks GitHub. Click
the install button to download the offered delta. No background service,
timer or unattended installation is enabled. If the machine is offline,
use **Check again** or select **Restore Desktop …** to use the previous
local package. Confirm before restoring. Returning to Desktop 9 or earlier
removes this UI. Keep the bootstrap disc or checkout to install it again.

Before an upgrade, the helper verifies the stock files and builds the
previous package. After a successful transaction it retains one copy in
`/var/lib/yaiba-desktop/previous.deb`. Installed systems use APT with
removals and dependency downloads disabled, preserving the existing
[snapshot hooks](recovery-snapshots.md). Live sessions use dpkg.
If installation changes the package and fails its checks, the helper
attempts to restore the prior package. If that fails, check
`/var/lib/yaiba-desktop/recovery.deb` and the package manager state.
Keep independent backups. Avoid shutting down during package changes.

For local modifications the updater stops. Check the reported files
against the original package and preserve customizations separately.
A package rollback does not revert personal settings, unrelated packages
or disk contents.

## Desktop 11 input and clipboard

The Windows key is Super. Super+E opens Files, Super+Tab shows Task view,
Alt+Tab cycles windows and Alt+F4 requests close. In the foot terminal use
Ctrl+Shift+C and Ctrl+Shift+V. Ctrl+C still interrupts terminal jobs.

In Files and Project Files, click once to select and double-click to open.
Use Ctrl or Shift to select multiple items. Right-click for actions.
Middle-click a folder in Files for a new tab. Mouse buttons 8 and 9 go
back and forward. Ctrl+Tab switches tabs. F2 renames a single selection,
Ctrl+Shift+N creates a folder and Delete asks before trashing a single item.
Ctrl+A selects visible entries on the current page, skipping Quick access
links. Search fields retain their text shortcuts.

Ctrl+C, Ctrl+X and Ctrl+V use wl-clipboard. Copy offers local file URIs.
Only an outstanding YAIBA cut can trigger a move in Files. A foreign file
list is copied. Use Copy across drives. Paste never replaces existing
items. An interrupted group transfer may leave some items at the target.
Check both folders before retrying.

### Windows and VMware Workstation

The default Workstation shortcuts are Ctrl+G to capture input and Ctrl+Alt
to release it. YAIBA uses a software cursor for VMware SVGA. The native
Wayland host clipboard and drag-and-drop depend on VMware support.
This update provides an explicit shared folder workflow.

1. In VMware Settings → Options → Shared Folders, enable sharing and add
   a dedicated empty Windows folder with share name **YAIBA**. Enable
   write access only if you intend to send files to Windows.
2. Select **VMware share** in the Files sidebar. If vmhgfs-fuse is missing,
   run `sudo apt update && sudo apt install open-vm-tools fuse3` in the
   guest, review the package transaction and try again. This optional
   step needs Debian network access. Desktop 11 does not install these packages.
3. Copy files in either direction via this folder. For text from Windows,
   save a UTF-8 .txt file there and right-click it in Files → **Copy text
   from file**. For text to Windows, copy in YAIBA, open the share and use
   **Folder actions → Paste text as file…**. The limit is 1 MiB. The file
   remains on the host until you delete it. No clipboard sync runs in the
   background.

YAIBA uses an existing mount at /mnt/hgfs/YAIBA or mounts only the named
share at ~/VMware-YAIBA as your user. For the latter, leave the folder
before running `fusermount3 -u "$HOME/VMware-YAIBA"` to disconnect.

## Using the update

Home adapts the folder grid and sidebar to the window. The tab strip
appears when you open a second tab with Ctrl+T. Reopening Files resumes
a canceled search. Dev Center stacks its cards on narrower windows.
The desktop watches appearance settings and falls back to polling if
a directory monitor cannot be created.

Select Home or Workspace in the top bar, or press Super+1 or Super+2.
Files and Dev Center open maximized with the dock and top bar accessible.
The shell uses monochrome outline icons and shorter transitions. Workspace
keeps the original summit and changes its lighting at 05:00, 11:00, 15:00,
17:00 and 20:00 using the guest clock. No location service is required.

VMware uses a default scale of 1. Run `yaiba-hd` for a temporary 1920×1080
preset at 100% on one compatible output. It requires an advertised mode
near 60 Hz. Restart the session to restore the default. The preset does
not enable hardware acceleration.

## Update channel and trust

The client trusts the repository maintainers and HTTPS for the fixed
`raw.githubusercontent.com/Yaiba-os/kernel/main/updates/` channel.
The index and content-addressed deltas come from the same origin. SHA-256
checks detect mismatches. There is no independent release signature.
Protect the branch and only install from a checkout you trust.

Desktop 10 is the initial channel version. Desktop 11 is a delta from 10. The first install uses the local desktop8
and desktop9 templates with the installed package, plus desktop10 files.
The desktop8 directive `@reuse A B N` copies N unchanged lines from one-based
line A of RC2 or B of Preview 7. The desktop9 form `@reuse A N` uses verified
Desktop 8 bytes. The GUI repository and full images stay separate.

Future maintainers can generate a delta with
`./scripts/build-desktop-delta OLD NEW updates` using two extracted packages
with valid update-state.json inventories. Stage NEW with the same layout,
modes, links and control template as OLD. Call `updater.metadata` from
`packaging/desktop10/updater.py` to refresh its inventory and version.
The generator reproduces the destination before writing the candidate
index and payload. Review and test both files before publishing together.
Only changed lines and ranges referencing local files are needed. The
client checks the offer again, downloads the selected payload as an
unprivileged user, verifies digests and repacks the local allowlisted
files. For a different layout or dependency set prepare a fresh installer.
A missing delta is reported separately from an up-to-date system.

## Checks

Run `python3 -B -m unittest discover -s tests`. To test GTK layout on
a supported older system with an active GTK 3 session, run

```sh
work=$(mktemp -d)
./scripts/update-desktop --output "$work/shell.deb"
dpkg-deb -x "$work/shell.deb" "$work/root"
/usr/bin/python3 -B tests/check-desktop-layout.py "$work/root"
```

These checks use offscreen GTK windows and sample project data.
They do not measure compositor performance or validate VMware graphics.

For Desktop 11 run `/usr/bin/python3 -B tests/check-desktop-input.py ROOT`
with an extracted Desktop 11 package and a GTK display. It uses temporary
files, GTK events and fixtures for the clipboard processes and VMware mount.
Verify real pointer capture, file exchange and text paste on Workstation
separately before claiming host integration.
