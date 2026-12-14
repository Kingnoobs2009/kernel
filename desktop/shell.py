#!/usr/bin/python3
"""YAIBA's Wayland shell for a dedicated Sway session."""
import json
import os
import subprocess
import sys
import time
from pathlib import Path
from threading import Thread

import gi
gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
gi.require_version("GtkLayerShell", "0.1")
from gi.repository import Gdk, GLib, Gtk, GtkLayerShell as Layer

if not Gdk.Display.get_default() or not Layer.is_supported() or not os.getenv("SWAYSOCK"):
    sys.exit("Start yaiba-session in a dedicated Sway session.")

import model
from view import ASSETS, box, button, icon, label, put, separator, svg, theme
from workspace import Workspace

TOP, BOTTOM = Layer.Edge.TOP, Layer.Edge.BOTTOM
LEFT, RIGHT = Layer.Edge.LEFT, Layer.Edge.RIGHT


class Desktop:
    def __init__(self):
        home = Path.home()
        self.start = Path(os.environ.get("YAIBA_PROJECT", home / "Development")).absolute()
        if not self.start.is_dir():
            self.start = home
        self.path = self.start
        self.windows = {}
        self.layers = []
        self.dark = False
        self.current = 1
        self.terminal_process = None
        screen = Gdk.Display.get_default().get_monitor(0).get_geometry()
        self.width, self.height = screen.width, screen.height
        theme(False)
        self.wall = Gtk.DrawingArea()
        self.wall.connect("draw", self.paint)
        self.surface("wall", self.wall, Layer.Layer.BACKGROUND, [LEFT, RIGHT, TOP, BOTTOM], -1)
        self.top()
        self.dock()
        self.quick()
        self.update()
        GLib.timeout_add_seconds(3, self.update)
        self.focused(1)
        self.events = subprocess.Popen(
            ["swaymsg", "-m", "-r", "-t", "subscribe", '["workspace"]'],
            stdout=subprocess.PIPE, text=True)
        Thread(target=self.watch, daemon=True).start()
        self.open(1)

    def surface(self, name, child, level, anchors, zone=0):
        win = Gtk.Window()
        win.set_visual(win.get_screen().get_rgba_visual())
        Layer.init_for_window(win)
        Layer.set_namespace(win, "yaiba-" + name)
        Layer.set_layer(win, level)
        for edge in anchors:
            Layer.set_anchor(win, edge, True)
        Layer.set_exclusive_zone(win, zone)
        win.add(child)
        win.show_all()
        self.layers.append(win)
        return win

    def paint(self, area, cr):
        path = ASSETS / ("dark.svg" if self.dark else "light.svg")
        pix = svg(path.read_text(), area.get_allocated_width(), area.get_allocated_height())
        Gdk.cairo_set_source_pixbuf(cr, pix, 0, 0)
        cr.paint()

    def toggle(self):
        self.dark = not self.dark
        theme(self.dark)
        self.wall.queue_draw()
        self.appearance.set_text("Dark" if self.dark else "Light")

    def top(self):
        top = box()
        top.set_margin_start(30)
        top.set_margin_end(30)
        top.set_margin_top(14)
        top.set_margin_bottom(20)
        brand = put(top, box(spacing=8, css="panel"))
        put(brand, button("YAIBA", lambda: self.open(1), "brand", "brand"))
        self.active = put(brand, label("Files", "small"))
        self.active.set_margin_end(8)
        nav = box(spacing=3, css="panel")
        top.set_center_widget(nav)
        self.tabs = []
        for n, title in enumerate(["Files", "Code", "Terminal"], 1):
            text = f"{n}   {title}" if self.width >= 1050 else str(n)
            self.tabs.append(put(nav, button(text, lambda i=n: self.open(i), css="strong")))
        status = box(spacing=4, css="panel")
        top.pack_end(status, False, False, 0)
        put(status, button("Change appearance", self.toggle, "moon", "soft", True))
        self.clock = put(status, label("", "strong"))
        put(status, button("Quick Settings", self.settings, "settings", compact=True))
        self.surface("panel", top, Layer.Layer.TOP, [TOP, LEFT, RIGHT], 77)

    def dock(self):
        dock = box(spacing=4, css="panel dock")
        dock.set_margin_top(16)
        dock.set_margin_start(22)
        dock.set_margin_end(22)
        dock.set_margin_bottom(20)
        for name, symbol, action, color in [
            ("Home", "home", self.home, None),
            ("Files", "folder", lambda: self.open(1), "#3580c7"),
            ("Dev Center", "code", lambda: self.open(2), "#9068d7"),
            ("Terminal", "terminal", self.terminal, None),
            ("System status", "monitor", self.settings, "#239686"),
            ("Quick Settings", "settings", self.settings, None)
        ]:
            if symbol == "monitor":
                put(dock, separator(True))
            put(dock, button(name, action, symbol, compact=True, color=color))
        self.surface("dock", dock, Layer.Layer.TOP, [BOTTOM], 91)

    def quick(self):
        panel = box(True, 14, "sheet")
        panel.set_size_request(340, -1)
        panel.set_margin_top(14)
        panel.set_margin_end(32)
        panel.set_margin_start(18)
        panel.set_margin_bottom(24)
        head = put(panel, box(spacing=6))
        put(head, label("Quick Settings", "heading"), True)
        put(head, button("×", lambda: self.quick_win.hide()))
        tiles = put(panel, box(spacing=9))
        tiles.set_homogeneous(True)
        mode = put(tiles, button("Theme", self.toggle, "sun", "tile selected"), True)
        self.appearance = mode.get_child().get_children()[1]
        self.appearance.set_text("Light")
        put(tiles, button("Terminal", self.terminal, "terminal", "tile"), True)
        put(panel, separator())
        put(panel, label("System status", "strong"))
        memory = put(panel, box(spacing=8))
        put(memory, icon("monitor", 19))
        put(memory, label("Memory"), True)
        self.ram = put(memory, label("", "small"))
        self.bar = put(panel, Gtk.ProgressBar())
        line = put(panel, box(spacing=8))
        put(line, icon("layers", 19))
        put(line, label("Load average"), True)
        self.load = put(line, label("", "small"))
        put(panel, separator())
        put(panel, label("Workspace shortcuts", "strong"))
        for action, keys in [("Switch workspace", "Super + 1 / 2 / 3"),
                             ("New terminal", "Super + Enter"),
                             ("End session", "Super + Shift + E")]:
            line = put(panel, box(spacing=10))
            put(line, label(action, "muted"), True)
            put(line, label(keys, "small"))
        self.quick_win = self.surface("settings", panel, Layer.Layer.BOTTOM, [TOP, RIGHT])
        if self.width < 1280 or self.height < 670:
            self.quick_win.hide()

    def settings(self):
        if self.quick_win.get_visible():
            self.quick_win.hide()
        else:
            Layer.set_layer(self.quick_win, Layer.Layer.TOP)
            self.quick_win.show_all()

    def update(self):
        self.clock.set_text(time.strftime(" %H:%M "))
        try:
            fraction, amount = model.memory()
            self.ram.set_text(amount)
            self.bar.set_fraction(fraction)
            self.load.set_text(f"{os.getloadavg()[0]:.2f}  ·  1 min")
        except (OSError, KeyError, ValueError):
            self.ram.set_text("Unavailable")
        return True

    def watch(self):
        for line in self.events.stdout:
            event = json.loads(line)
            if event.get("change") == "focus":
                GLib.idle_add(self.changed, event["current"]["num"])

    def changed(self, number):
        self.focused(number)
        if number in (1, 2):
            window = self.windows.get(number)
            if window is None or not window.window.get_visible():
                self.open(number)
            elif number == 2 and window.project_path != self.path:
                window.refresh()
        elif number == 3:
            self.open(3)

    def focused(self, number):
        self.current = number
        self.active.set_text({1: "Files", 2: "Code", 3: "Terminal"}.get(number, "Workspace"))
        for index, tab in enumerate(self.tabs, 1):
            ctx = tab.get_style_context()
            (ctx.add_class if index == number else ctx.remove_class)("selected")

    def home(self):
        self.path = Path.home()
        self.open(1)

    def terminal(self):
        self.open(3, new=True)

    def open(self, number, new=False):
        if number != self.current:
            subprocess.run(["swaymsg", "-q", f"workspace number {number}"], check=True, timeout=2)
            self.focused(number)
        if number == 3:
            if new or self.terminal_process is None or self.terminal_process.poll() is not None:
                self.terminal_process = subprocess.Popen(["foot", "--working-directory", str(self.path)])
            return
        if number not in self.windows:
            self.windows[number] = Workspace(self, dev=number == 2)
        self.windows[number].show()


if __name__ == "__main__":
    desktop = Desktop()
    try:
        Gtk.main()
    finally:
        desktop.events.terminate()
