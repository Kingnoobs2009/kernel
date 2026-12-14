"""Native GTK widgets and YAIBA 0.4 artwork."""
import json
from functools import lru_cache
from pathlib import Path

import gi
gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Gdk, GdkPixbuf, Gtk, Pango

ROOT = Path(__file__).resolve().parent
ASSETS = ROOT / "assets"
ICONS = json.loads((ASSETS / "icons.json").read_text())
CSS = Gtk.CssProvider()
Gtk.StyleContext.add_provider_for_screen(Gdk.Screen.get_default(), CSS, 700)


def theme(dark):
    colors = ("#20222c", "#292c37", "#333745", "#f2f3fa", "#b8bed2", "#414655", "#ff8c9c", "#472d39") if dark else (
        "#ffffff", "#f8f8fb", "#efeff3", "#191a21", "#5d6275", "#e4e4ea", "#c81131", "#faedf0")
    keys = "surface side well ink muted line accent tint".split()
    definitions = "".join(f"@define-color {key} {value};\n" for key, value in zip(keys, colors))
    CSS.load_from_data((definitions + (ROOT / "style.css").read_text()).encode())


def style(widget, names):
    for name in names.split():
        widget.get_style_context().add_class(name)
    return widget


def box(vertical=False, spacing=0, css=""):
    axis = Gtk.Orientation.VERTICAL if vertical else Gtk.Orientation.HORIZONTAL
    return style(Gtk.Box(orientation=axis, spacing=spacing), css)


def put(parent, child, expand=False):
    parent.pack_start(child, expand, True, 0)
    return child


def label(text, css="", align=0, limit=0):
    item = style(Gtk.Label(label=text, xalign=align), css)
    if limit:
        item.set_ellipsize(Pango.EllipsizeMode.MIDDLE)
        item.set_max_width_chars(limit)
    return item


def separator(vertical=False):
    return Gtk.Separator(orientation=Gtk.Orientation.VERTICAL if vertical else Gtk.Orientation.HORIZONTAL)


@lru_cache(maxsize=128)
def svg(source, width, height):
    loader = GdkPixbuf.PixbufLoader.new_with_type("svg")
    loader.set_size(width, height)
    loader.write(source.encode())
    loader.close()
    return loader.get_pixbuf()


def icon(name, size=20, color=None):
    if name == "brand":
        pix = GdkPixbuf.Pixbuf.new_from_file_at_scale(str(ASSETS / "yaiba.png"), size, size, True)
        return Gtk.Image.new_from_pixbuf(pix)
    source = ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" '
              'stroke="COLOR" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">'
              + ICONS[name] + '</svg>')
    image = Gtk.Image()

    def update(*_):
        ink = image.get_style_context().get_color(Gtk.StateFlags.NORMAL)
        stroke = color or ("#ced4e8" if ink.red > 0.6 else "#494e60")
        image.set_from_pixbuf(svg(source.replace("COLOR", stroke), size, size))
    image.connect("style-updated", update)
    update()
    return image


def button(title, action, symbol=None, css="", compact=False, color=None):
    b = style(Gtk.Button(), css)
    b.set_tooltip_text(title)
    b.get_accessible().set_name(title)
    row = box(spacing=9)
    b.add(row)
    if symbol:
        put(row, icon(symbol, 26 if symbol == "brand" else 21, color))
    if not compact:
        put(row, label(title), True)
    b.connect("clicked", lambda *_: action())
    return b


LANGUAGES = {
    "python": ("Py", "#d4e8f0", "#316c91"),
    "typescript": ("TS", "#d9e7fa", "#3178ad"),
    "javascript": ("JS", "#f6eac9", "#885813"),
    "rust": ("R", "#f2dacf", "#985033"),
    "go": ("Go", "#cee9e9", "#176d76"),
    "c++": ("C++", "#e5def5", "#7655aa"),
}


def folder(name, action):
    mark, fill, ink = LANGUAGES.get(name.casefold(), ("", "#dde6fb", "#6988c0"))
    source = f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 86 70">
      <path d="M4 20V14Q4 4 14 4H31Q37 4 41 11H72Q82 11 82 21V56Q82 66 72 66H14Q4 66 4 56Z"
            fill="{fill}" stroke="{ink}" stroke-opacity=".32"/>
      <path d="M4 19H36Q43 19 41 11" fill="none" stroke="{ink}" stroke-opacity=".3"/>
      <text x="43" y="52" font-family="Noto Sans" font-size="21" font-weight="bold"
            text-anchor="middle" fill="{ink}">{mark}</text></svg>'''
    item = Gtk.Button()
    item.set_tooltip_text(name)
    item.get_accessible().set_name(name)
    col = box(True, 4)
    item.add(col)
    put(col, Gtk.Image.new_from_pixbuf(svg(source, 86, 70)))
    put(col, label(name, align=.5, limit=14))
    item.connect("clicked", lambda *_: action())
    return item
