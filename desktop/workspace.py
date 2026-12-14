"""Normal Wayland toplevels. Sway controls placement, focus and movement."""
from pathlib import Path
from threading import Thread

import model
from view import Gdk, Gtk, box, button, folder, icon, label, put, separator, style
from gi.repository import GLib


def background(work, show):
    def run():
        try:
            result = work()
        except (OSError, ValueError, KeyError, TypeError) as exc:
            result = exc
        GLib.idle_add(show, result)
    Thread(target=run, daemon=True).start()


class Workspace:
    def __init__(self, desktop, dev=False):
        self.desktop = desktop
        self.dev = dev
        self.pending = False
        self.generation = 0
        self.window = Gtk.Window(title="YAIBA Dev Center" if dev else "YAIBA Files")
        w, h = desktop.width, desktop.height
        self.window.set_default_size(int(w * .67) if w >= 1280 else w - 60, h - 244)
        self.window.set_decorated(False)
        self.window.set_visual(self.window.get_screen().get_rgba_visual())
        self.window.connect("delete-event", lambda win, *_: win.hide_on_delete())
        self.window.connect("key-press-event", self.key)
        root = box(True, css="workframe")
        self.window.add(root)
        grip = put(root, Gtk.EventBox(visible_window=False))
        grip.connect("button-press-event", self.drag)
        bar = box(spacing=8, css="toolbar")
        grip.add(bar)
        if dev:
            put(bar, icon("brand", 28))
            put(bar, label("Dev Center", "heading"), True)
            put(bar, button("Refresh", self.refresh, css="soft"))
        else:
            put(bar, button("Parent folder", self.up, "left", "soft", True))
            self.crumb = put(bar, label("", "strong", limit=42), True)
            self.search = put(bar, Gtk.SearchEntry(placeholder_text="Search files…", width_chars=26))
            self.search.connect("search-changed", lambda *_: self.populate())
        put(bar, button("×", self.window.hide, css="heading"))
        body = put(root, box(), True)
        self.side = put(body, box(True, 5, "side"))
        self.side.set_size_request(192, -1)
        if dev:
            put(self.side, button("Overview", self.refresh, "home", "selected"))
            put(self.side, button("Project files", lambda: desktop.open(1), "folder"))
            put(self.side, button("Terminal", desktop.terminal, "terminal"))
        else:
            self.links = {}
            for title, path, symbol in [
                ("Home", Path.home(), "home"), ("Development", desktop.start, "folder"),
                ("Documents", Path.home() / "Documents", "file"),
                ("Downloads", Path.home() / "Downloads", "download"),
                ("Pictures", Path.home() / "Pictures", "image"), ("System", Path("/"), "drive")
            ]:
                if path.is_dir() and path not in self.links:
                    self.links[path] = put(self.side, button(title, lambda p=path: self.browse(p), symbol))
            put(self.side, separator())
            put(self.side, button("Dev Center", lambda: desktop.open(2), "code"))
        self.scroll = put(body, Gtk.ScrolledWindow(), True)
        self.scroll.set_policy(Gtk.PolicyType.NEVER, Gtk.PolicyType.AUTOMATIC)
        self.content = box(True, 10, "body")
        self.scroll.add(self.content)
        self.data = None

    def drag(self, _, event):
        if event.button == 1:
            self.window.begin_move_drag(1, int(event.x_root), int(event.y_root), event.time)
            return True

    def key(self, _, event):
        if event.keyval == Gdk.KEY_Escape:
            self.window.hide()
        elif event.keyval == Gdk.KEY_F5:
            self.refresh()
        elif event.state & Gdk.ModifierType.CONTROL_MASK and event.keyval == Gdk.KEY_d:
            self.desktop.toggle()
        elif not self.dev and event.state & Gdk.ModifierType.MOD1_MASK and event.keyval == Gdk.KEY_Up:
            self.up()
        elif not self.dev and event.state & Gdk.ModifierType.CONTROL_MASK and event.keyval == Gdk.KEY_f:
            self.search.grab_focus()
        else:
            return False
        return True

    def show(self):
        self.window.show_all()
        self.window.present()
        self.refresh()

    def browse(self, path):
        self.desktop.path = path
        self.search.set_text("")
        self.refresh()

    def up(self):
        self.browse(self.desktop.path.parent)

    def clear(self):
        for widget in self.content.get_children():
            widget.destroy()
        self.scroll.get_vadjustment().set_value(0)

    def refresh(self):
        self.project_path = self.desktop.path
        self.generation += 1
        self.data = None
        self.clear()
        put(self.content, label("Loading…", "muted"))
        self.content.show_all()
        if not self.dev:
            self.crumb.set_text(str(self.desktop.path).replace(str(Path.home()) + "/", "Home  /  ", 1))
            for path, b in self.links.items():
                ctx = b.get_style_context()
                (ctx.add_class if path == self.desktop.path else ctx.remove_class)("selected")
        if not self.pending:
            self.load()

    def load(self):
        self.pending = True
        generation, path = self.generation, self.desktop.path

        def done(data):
            self.pending = False
            if generation != self.generation:
                self.load()
                return
            self.data = data
            self.populate()
        background(lambda: (model.describe if self.dev else model.directory)(path), done)

    def populate(self):
        if self.data is None:
            return
        self.clear()
        if isinstance(self.data, Exception):
            put(self.content, label("Project unavailable" if self.dev else "Folder unavailable", "title"))
            message = str(self.data)
            if self.dev and isinstance(self.data, OSError):
                message = "Cannot reach yaiba-dev. Start the user daemon and retry."
            put(self.content, label(message, "muted", limit=65))
            put(self.content, button("Try again", self.refresh, css="soft"))
        elif self.dev:
            self.project()
        else:
            self.files()
        self.content.show_all()

    def files(self):
        dirs, files, truncated = self.data
        path = self.desktop.path
        term = self.search.get_text().casefold()
        dirs = [name for name in dirs if term in name.casefold()]
        files = [row for row in files if term in row[0].casefold()]
        put(self.content, label(path.name or "/", "title", limit=30))
        note = f"{len(dirs)} folders  ·  {len(files)} files"
        if truncated:
            note += f"  ·  First {model.LIMIT} entries only"
        put(self.content, label(note, "muted"))
        if dirs:
            grid = put(self.content, Gtk.Grid(column_homogeneous=True, row_spacing=6))
            for i, name in enumerate(dirs):
                grid.attach(folder(name, lambda p=path / name: self.browse(p)), i % 3, i // 3, 1, 1)
        if files:
            put(self.content, separator())
            put(self.content, label("Recent files", "heading"))
            for name, stamp, size in files:
                row = put(self.content, box(spacing=12))
                suffix = Path(name).suffix[1:5].upper() or "—"
                put(row, label(suffix, "badge", .5)).set_size_request(34, -1)
                put(row, label(name, limit=28), True)
                date, amount = model.metadata(stamp, size)
                put(row, label(date, "small"))
                put(row, label(amount, "small", 1)).set_size_request(76, -1)
                put(self.content, separator())
        if not dirs and not files:
            put(self.content, label("No matches" if term else "This folder is empty.", "muted"))

    def project(self):
        data = self.data
        env = data["environment"]
        put(self.content, label(data["name"], "title", limit=28))
        put(self.content, label(data["root"], "muted", limit=48))
        actions = put(self.content, box(spacing=8))
        put(actions, button("Open in Files", lambda: self.desktop.open(1), "folder", "selected"))
        put(actions, button("Terminal", self.desktop.terminal, "terminal", "selected"))
        put(self.content, separator())
        row = put(self.content, box(spacing=12))
        row.set_homogeneous(True)
        for title, lines in [
            ("Environment", [env["provider"] + "  ·  " + env["profile"],
                             "Trusted" if data["trusted"] else "Untrusted"]),
            ("Tasks", data["tasks"])
        ]:
            card = put(row, box(True, 10, "tile"), True)
            put(card, label(title, "strong"))
            for line in lines or ["None defined"]:
                put(card, label(line, "muted", limit=22))
        services = put(self.content, box(True, 12, "tile"))
        put(services, label("Services", "strong"))
        for service in data["services"]:
            ports = ", ".join(str(p["port"]) for p in service["ports"] if p["tcp_listening"])
            line = put(services, box(spacing=10))
            put(line, label(service["name"], limit=20), True)
            put(line, label(service["active_state"] + ("  ·  " + ports if ports else ""), "muted", limit=26))
        if not data["services"]:
            put(services, label("None defined", "muted"))
        put(self.content, label("Read-only preview  ·  yaiba-dev API v1", "small"))
