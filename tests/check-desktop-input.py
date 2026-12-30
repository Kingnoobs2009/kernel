"""Run under GTK3 with an extracted Desktop 11 package. Clipboard and VMware use fixtures."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile
import time
from types import SimpleNamespace
from unittest.mock import patch, Mock

sys.path.insert(0, str(Path(sys.argv[1]).resolve() / "usr/share/yaiba-shell"))
import workspace
import hypr
import model
from view import Gdk, Gtk


class Offscreen:
    @staticmethod
    def Window(title):
        return Gtk.OffscreenWindow()

    def __getattr__(self, name):
        return getattr(Gtk, name)


def settle(until=lambda: True):
    end = time.monotonic() + 3
    while time.monotonic() < end:
        while Gtk.events_pending():
            Gtk.main_iteration_do(False)
        if until():
            return
        time.sleep(.005)
    raise AssertionError("GTK callback timed out")


def press(widget, kind, button=1, state=0):
    event = Gdk.Event.new(kind)
    event.window = widget.get_event_window()
    event.send_event = True
    event.time = Gdk.CURRENT_TIME
    event.button = button
    event.x = event.y = 8
    event.state = state
    pointer = Gdk.Display.get_default().get_default_seat().get_pointer()
    if pointer:
        event.set_device(pointer)
    return widget.event(event)


def click(widget, state=0):
    press(widget, Gdk.EventType.BUTTON_PRESS, state=state)
    press(widget, Gdk.EventType.BUTTON_RELEASE, state=state)


CTRL = Gdk.ModifierType.CONTROL_MASK
SHIFT = Gdk.ModifierType.SHIFT_MASK


def key(w, name, state=CTRL):
    return w.key(None, SimpleNamespace(keyval=Gdk.keyval_from_name(name), state=state, group=0))


def rejected(fn):
    try:
        fn()
    except (ValueError, OSError):
        return
    raise AssertionError("Unexpected success")


def check_files(base):
    src, dest = base / "src", base / "dest"
    src.mkdir()
    dest.mkdir()
    a = src / "اول #1 %.txt"
    a.write_text("سلام\n")
    directory = src / "tree"
    directory.mkdir()
    (directory / "nested").mkdir()
    (directory / "nested/.hidden").write_bytes(b"content")
    (directory / "back").symlink_to(directory)
    paths = (a, directory)
    for move in (False, True):
        mime, data = model.file_offer(paths, move)
        assert model.clipboard_paths(data, mime) == paths
        with patch.object(subprocess, "check_output", side_effect=[mime.encode(), data]):
            assert model.read_files(paths) == (paths, move)
        with patch.object(subprocess, "check_output", side_effect=[mime.encode(), data]):
            assert model.read_files(None) == (paths, False)
    for bad in (b"file://server/path", b"file:///", b"file:///tmp/%2e%2e/a", b"file:///x%00",
                b"https://example.org", b"file:relative", b"# comment"):
        rejected(lambda: model.clipboard_paths(bad, "text/uri-list"))
    model.transfer_files(paths, dest, False)
    assert (dest / a.name).read_text() == a.read_text()
    assert (dest / "tree/nested/.hidden").read_bytes() == b"content"
    assert (dest / "tree/back").is_symlink()
    rejected(lambda: model.transfer_files(paths, dest, True))
    assert a.exists() and directory.is_dir()
    rejected(lambda: model.transfer_files((directory,), directory / "nested", False))
    model.transfer_files((a,), src, False)
    assert (src / "اول #1 % (copy).txt").is_file()
    out = model.text_file(src, "سلام\nHello")
    assert model.file_text(out) == "سلام\nHello"
    rejected(lambda: model.file_text(directory / "back"))
    rejected(lambda: model.text_file(src, "A" * 1048577))
    with patch("shutil.which", return_value=None), patch("os.path.ismount", return_value=False):
        rejected(model.vmware_share)
    with patch("shutil.which", return_value="/usr/bin/vmhgfs-fuse"), \
            patch("os.path.ismount", side_effect=[False, False, True]), \
            patch("subprocess.run", return_value=SimpleNamespace(returncode=0)) as run:
        assert model.vmware_share() == Path.home() / "VMware-YAIBA"
        args = run.call_args.args[0]
        assert args[1] == ".host:/YAIBA" and args[-1] == "nosuid,nodev,noexec" and "sudo" not in args
    print("PASS file operations, text exchange, external clipboard policy and VMware mount arguments")


def check_ui(base):
    desk = SimpleNamespace(project=base, width=996, height=626, message=Mock())
    folder = base / "src"
    names = ["one.txt", "two.txt", "three.txt"]
    for name in names:
        (folder / name).write_text(name)
    out = base / "out"
    out.mkdir()
    with patch.object(workspace, "Gtk", Offscreen()):
        w = workspace.Workspace(desk)
        work = workspace.Workspace(desk, work=True)
    for window, path in [(w, folder), (work, out)]:
        window.window.show_all()
        window.browse(path)
        settle(lambda: not window.pending)
    a = w.actions
    first, second, third = [a.items[folder / name][0] for name in names]
    with patch.object(w, "open_file") as opened:
        click(first)
        opened.assert_not_called()
        assert a.selected == {folder / names[0]}
        press(first, Gdk.EventType.DOUBLE_BUTTON_PRESS)
        opened.assert_called_once_with(folder / names[0])
        assert key(w, "Return", 0)
        assert opened.call_count == 2
    click(second, CTRL)
    assert len(a.selected) == 2
    click(first)
    click(third, SHIFT)
    assert {folder / names[0], folder / names[2]} <= a.selected
    assert key(w, "a") and len(a.selected) == len(a.items)
    assert key(w, "Escape", 0) and not a.selected
    click(first)
    with patch.object(a, "name_dialog") as rename:
        assert key(w, "F2", 0)
        rename.assert_called_once_with(folder / names[0])
        assert key(w, "N", CTRL | SHIFT)
        rename.assert_called_with()
    with patch.object(a, "menu") as menu:
        press(second, Gdk.EventType.BUTTON_PRESS, 3)
        assert menu.call_args.args[0] == folder / names[1]
    with patch.object(w, "step") as step:
        for mouse, direction in ((8, -1), (9, 1)):
            a.mouse(None, SimpleNamespace(button=mouse))
            step.assert_called_with(direction)
    assert key(w, "f")
    for action in ("c", "x", "v", "a"):
        assert not key(w, action)
    assert not key(w, "BackSpace", 0)
    click(first)
    click(second, CTRL)
    work.window.set_focus(None)
    with patch("subprocess.run") as send:
        assert key(w, "c")
        settle(lambda: not desk.file_busy)
        mime, data = send.call_args.args[0][-1], send.call_args.kwargs["input"]
    with patch("subprocess.check_output", side_effect=[mime.encode(), data]):
        assert key(work, "v")
        settle(lambda: not desk.file_busy and not work.pending)
    assert all((out / f).read_text() == f for f in names[:2])
    click(third)
    with patch("subprocess.run") as send:
        assert key(w, "x")
        settle(lambda: not desk.file_busy)
        mime, data = send.call_args.args[0][-1], send.call_args.kwargs["input"]
    with patch("subprocess.check_output", side_effect=[mime.encode(), data]):
        assert key(work, "v")
        settle(lambda: not desk.file_busy and not work.pending)
    assert (out / names[2]).exists() and not (folder / names[2]).exists() and desk.cut_files is None
    desk.message.assert_not_called()
    tile = a.items[folder / "tree"][0]
    press(tile, Gdk.EventType.BUTTON_PRESS, 2)
    settle(lambda: not w.pending)
    assert w.path == folder / "tree" and len(w.tab_views) == 2
    assert key(w, "Tab")
    settle(lambda: not w.pending)
    assert w.path == folder
    assert key(w, "w")
    settle(lambda: not w.pending)
    assert len(w.tab_views) == 1
    assert hypr.event("custom>>yaiba-tasks") == "yaiba-tasks"
    w.window.destroy()
    work.window.destroy()
    print("PASS GTK mouse, selection, text focus, shortcuts, tabs, cross-window copy and cut")


with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, HOME=tmp, YAIBA_VMWARE="1"):
    check_files(Path(tmp))
    check_ui(Path(tmp))
