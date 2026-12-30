"""Run with /usr/bin/python3 in a GTK session against an extracted Desktop 9 package."""
from pathlib import Path
import sys
import time
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(sys.argv[1]).resolve() / "usr/share/yaiba-shell"))
import workspace
import view
from view import Gtk


class Offscreen:
    @staticmethod
    def Window(title):
        return Gtk.OffscreenWindow()

    def __getattr__(self, name):
        return getattr(Gtk, name)


def settle():
    end = time.monotonic() + .15
    while time.monotonic() < end:
        while Gtk.events_pending():
            Gtk.main_iteration_do(False)
        time.sleep(.002)


def check(dev, dark, large):
    view.theme(dark, False, False, large)
    desktop = SimpleNamespace(width=1280, height=800, project=Path.home(), terminal=lambda: None)
    with patch.object(workspace, "Gtk", Offscreen()):
        w = workspace.Workspace(desktop, dev)
    w.window.set_default_size(1, 1)
    if dev:
        import center
        w.center.path = Path.home()
        w.center.data = dict(root="/home/yaiba", name="yaiba", branch="", trusted=False,
                             managed=False, tasks=[], services=[], markers=[], versions={}, note="",
                             environment=dict(provider="Local", profile="System"))
        # Layout only. No compositor, drawing bridge or daemon is needed.
        with patch.object(center, "Summit", lambda hero: None):
            w.center.render()
    else:
        w.home.saved = dict(recent=[], favorites=[], pinned=[])
        w.home.sidebar()
        w.home.tab = "Files"
        w.data = (["Public", "Templates"], [("Welcome.txt", 0, 235)], False)
        w.redraw_tabs()
        w.populate()
    w.window.show_all()
    for width, height in [(1252, 658), (772, 460), (996, 626), (1892, 938), (1252, 658)]:
        w.window.set_size_request(width, height)
        settle()
        for pane in (w.scroll, w.rail):
            adj = pane.get_hadjustment()
            assert adj.get_upper() <= adj.get_page_size(), (dev, dark, large, width)
        if width >= 996:
            adj = w.rail.get_vadjustment()
            assert adj.get_upper() <= adj.get_page_size(), (dev, dark, large, width)
        if dev:
            assert all(t.get_visible() == (width >= limit) for t, limit in w.captions)
            cards = w.content.get_children()[1]
            assert (cards.get_orientation() == Gtk.Orientation.VERTICAL) == (width == 772)
        else:
            assert not w.tabbar.get_visible()
            assert w.search.get_width_chars() == (10 if width < 900 else 20)
            grid = next(item for item in w.content.get_children() if isinstance(item, Gtk.FlowBox))
            assert grid.get_children()
    w.window.destroy()


if __name__ == "__main__":
    for dev in (False, True):
        for dark in (False, True):
            for large in (False, True):
                check(dev, dark, large)
    print("PASS 40 GTK layout checks")
