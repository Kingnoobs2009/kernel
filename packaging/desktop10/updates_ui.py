"""Nonprivileged YAIBA Software Update window."""
from pathlib import Path
import subprocess
import sys
import threading

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.append("/usr/share/yaiba-shell")
import updater
import gi
gi.require_version("Gtk", "3.0")
from gi.repository import GLib, Gtk
from view import box, button, label, put, theme
import services


def paragraph(parent, value, css="muted"):
    line = put(parent, label(value, css))
    line.set_line_wrap(True)
    line.set_max_width_chars(52)
    line.set_selectable(True)
    return line


def authorize(script, *args):
    command = ["/usr/bin/sudo", "/usr/bin/python3", "-I", str(script), *args]
    if updater.live():
        command.insert(1, "-n")
        result = subprocess.run(command, capture_output=True, text=True, errors="replace")
        if result.returncode:
            raise OSError(result.stderr.strip()[-300:] or "Installation failed. Check the package state.")
    else:
        # Keep credentials in sudo's own terminal. No password crosses GTK.
        result = subprocess.run(["/usr/bin/foot", "--title=YAIBA Software Update", *command])
        if result.returncode:
            raise OSError("Authorization canceled or installation failed. Check your desktop version.")


class Panel:
    def __init__(self, window, bootstrap=None):
        self.window, self.bootstrap = window, bootstrap
        self.alive, self.busy, self.current = True, False, None
        self.action = None
        window.set_title("Software Update")
        window.set_default_size(535, 435)
        window.connect("destroy", self.destroy)
        window.connect("delete-event", lambda *_: self.busy)
        root = box(True, 14, "workframe body")
        window.add(root)
        row = put(root, box(spacing=10))
        put(row, label("Software Update", "title"), True)
        self.spinner = put(row, Gtk.Spinner())
        card = put(root, box(True, 9, "tile"))
        self.version = put(card, label("YAIBA Desktop", "heading"))
        self.status = paragraph(card, "Checking installed version…")
        self.status.get_accessible().set_name("Update status")
        self.progress = put(card, Gtk.ProgressBar())
        actions = put(card, box(spacing=8))
        self.primary = put(actions, Gtk.Button(label="Check again"), True)
        self.primary.get_style_context().add_class("primary")
        self.primary.connect("clicked", lambda *_: self.run(self.action) if self.action else self.check())
        self.retry = put(actions, button("Check again", self.check, "refresh", "soft"))
        self.details = put(root, box(True, 5))
        put(self.details, label("Included in Desktop 10", "strong"))
        paragraph(self.details, "Updates in Settings and Setup, flexible folder layouts and a local restore option.")
        self.back = put(root, Gtk.Button())
        self.back.connect("clicked", self.rollback)
        self.note = paragraph(root, "", "small")
        self.note.set_yalign(1)
        self.note.set_vexpand(True)
        window.show_all()
        self.back.hide()
        self.details.hide()
        self.retry.hide()
        self.check()

    def destroy(self, *_):
        self.alive = False

    def pulse(self):
        if self.alive and self.busy:
            self.progress.pulse()
            return True
        return False

    def work(self, text, task, done):
        if self.busy:
            return
        self.busy = True
        for widget in (self.primary, self.retry, self.back):
            widget.set_sensitive(False)
        self.status.set_text(text)
        self.spinner.start()
        self.progress.show()
        timer = GLib.timeout_add(100, self.pulse)

        def finish(result):
            if not self.alive:
                return False
            GLib.source_remove(timer)
            self.busy = False
            self.spinner.stop()
            self.progress.hide()
            for widget in (self.primary, self.retry, self.back):
                widget.set_sensitive(True)
            if isinstance(result, Exception):
                self.status.set_text(str(result)[:320])
                self.action = None
                self.primary.set_label("Check again")
                self.retry.hide()
            else:
                done(result)
            return False

        def worker():
            try:
                result = task()
            except Exception as exc:
                result = exc
            GLib.idle_add(finish, result)
        threading.Thread(target=worker, daemon=True).start()

    def installed(self, current):
        self.current = current
        self.version.set_text(f"YAIBA Desktop {current}")
        prior = updater.previous(current)
        self.back.set_visible(prior is not None)
        if prior is not None:
            self.back.set_label(f"Restore Desktop {prior}…")
        self.note.set_text("Live session  ·  Updates and backups disappear when you restart."
                           if updater.live() else "Installed system  ·  Authorize changes in the terminal. "
                           "Save your work before signing out.")

    def check(self):
        def found(current):
            self.installed(current)
            self.details.hide()
            if self.bootstrap and 6 <= current < 10:
                self.details.show()
                self.status.set_text("Desktop 10 is ready to install. A rollback copy will be saved first.")
                self.action = (10, self.bootstrap, "--apply", str(current))
                self.primary.set_label("Install Desktop 10")
            elif current >= 10:
                self.work("Checking Yaiba-os/kernel on GitHub…", lambda: updater.check(current), self.offer)
            else:
                self.status.set_text("Use the Desktop 10 update disc to start.")
                self.primary.hide()
        self.work("Checking installed version…", updater.version, found)

    def offer(self, row):
        if row is None:
            self.status.set_text("No newer desktop is available on GitHub.")
            self.primary.set_label("Check again")
            self.retry.hide()
            self.action = None
            return
        target = row["to"]
        self.status.set_text(f"Desktop {target} is ready. Download {row['size'] / 1024:.1f} KiB of changes "
                             "from Yaiba-os/kernel. A rollback copy will be saved first.")
        self.action = (target, HERE / "updater.py", "--install", str(self.current), str(target), row["sha256"])
        self.primary.set_label(f"Install Desktop {target}")
        self.retry.show()

    def rollback(self, *_):
        target = updater.previous(self.current)
        if not target:
            return self.check()
        dialog = Gtk.MessageDialog(transient_for=self.window, modal=True,
                                   message_type=Gtk.MessageType.QUESTION,
                                   buttons=Gtk.ButtonsType.CANCEL, text=f"Restore Desktop {target}?")
        dialog.format_secondary_text("This replaces the desktop package only. Save your work first." +
                                     (" This older version does not include Software Update." if target < 10 else ""))
        dialog.add_button("Restore", Gtk.ResponseType.OK)
        accepted = dialog.run() == Gtk.ResponseType.OK
        dialog.destroy()
        if accepted:
            self.run((target, HERE / "updater.py", "--restore", str(self.current)))

    def run(self, action):
        target, script, *args = action
        def apply():
            authorize(script, *args)
            updater.require(updater.version() == target, "Version not confirmed. Check again.")
            return target
        def done(current):
            self.installed(current)
            self.status.set_text("Done. Save work, press Super+Shift+E and log out. "
                                 "At the console run yaiba-session.")
            self.retry.hide()
            self.primary.hide()
            self.details.hide()
            self.back.hide()
        self.work("Restoring the previous desktop…" if args[0] == "--restore" else
                  "Verifying files, saving a backup and installing…", apply, done)


def main(bootstrap=None):
    theme(**services.preferences())
    app = Gtk.Application(application_id="org.yaiba.desktop.updates")
    def activate(application):
        windows = application.get_windows()
        if windows:
            windows[0].present()
            return
        window = Gtk.ApplicationWindow(application=application)
        window.set_titlebar(Gtk.HeaderBar(title="YAIBA OS", show_close_button=True))
        window.panel = Panel(window, bootstrap)
    app.connect("activate", activate)
    return app.run([sys.argv[0]])


if __name__ == "__main__":
    sys.exit(main())
