# YAIBA desktop preview

This is an opt-in Debian 13 Wayland session. It uses Sway for window management,
keyboard bindings and composition. The GTK 3 shell draws the island panel,
dock, wallpaper and Quick Settings on separate layer-shell surfaces. Files
and Dev Center are ordinary xdg-shell windows. The artwork comes from the
YAIBA Soft Liquid 0.4 design. No web runtime is needed.

## Install on a Debian 13 test machine

Build the shell with dpkg-dev and Bash, then install it with APT.

```sh
./scripts/build-desktop-deb.sh
sudo apt install ./dist/yaiba-shell_0.1.0-1_all.deb
```

Select **YAIBA Preview** from a Wayland-capable login manager or type
`yaiba-session` from a local TTY as a regular user with a logind session.
The package adds its own session entry and leaves the existing desktop,
login defaults, Sway dotfiles and live ISO recipe alone.

### Optional developer backend

The existing amd64 backend uses Rust 1.88+ and an offline build script.
Fetch dependencies once before building it. The shell can be installed
independently when only the desktop is wanted.

```sh
cargo fetch --locked
./scripts/build-devdash-deb.sh
sudo apt install ./dist/yaiba-devdash_0.1.0-1+yaiba1_amd64.deb
systemctl --user daemon-reload
systemctl --user start yaiba-devd.service
```

For a first run with the repository example, run the following from the
repository on the TTY before launching the desktop. The temporary directory
contains a manifest only. Dev Center does not trust or execute its contents.

```sh
example=$(mktemp -d)
cp docs/yaiba.toml.example "$example/yaiba.toml"
YAIBA_PROJECT="$example" yaiba-session
```

Otherwise Files starts in ~/Development when present, then falls back to
the home directory. Browse to the folder containing yaiba.toml and click
**Code**. The project details come from [v1.project.describe](devdash-api.md)
over the user's Unix socket. If the daemon was stopped, start it and refresh.

## Controls

| Action | Shortcut |
| --- | --- |
| Files, Code, Terminal workspaces | Super + 1, 2, 3 |
| Open another terminal | Super + Enter |
| Filter current folder | Ctrl + F |
| Parent directory | Alt + Up |
| Refresh active YAIBA window | F5 |
| Toggle light or dark while in Files or Dev Center | Ctrl + D |
| Hide a YAIBA window | Esc |
| Move a floating window | Super + left drag |
| Close focused window | Super + Shift + Q |
| End the preview session immediately | Super + Shift + E |

The panel and dock also open the workspaces. Quick Settings displays system
memory and one-minute load average. Use the gear to show or hide it.
On narrower screens it starts hidden.

## Verification

Run the following as a non-root user on Debian with the shell dependencies
installed. The smoke test extracts a newly built package into a temporary
directory, creates a headless Sway session, and checks for both windows.
It also exercises the unavailable-daemon path. It does not change the
logged-in user's Sway configuration.

```sh
./scripts/test-desktop.sh
cargo test --locked --features devdash --bin yaiba-dev
```

Before enabling the session in a release image, test a real display, keyboard
and pointer, hardware acceleration, fractional scaling and hotplug. Initial
target is one 1440 × 900 logical output. The file view provides navigation,
metadata and filtering of up to 240 non-hidden entries per directory. It does
not edit or launch files. Project changes, Wi-Fi, Bluetooth, sound, brightness,
persistent themes, XWayland and login automation are outside this preview.
The session has no screen locker. Use a disposable test session.
