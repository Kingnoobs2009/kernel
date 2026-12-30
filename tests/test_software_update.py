"""Desktop channel, installation and rollback checks. Never touch the host package manager."""
import json
from pathlib import Path
import runpy
import shutil
import tempfile
import unittest
from unittest.mock import patch

REPO = Path(__file__).resolve().parents[1]
tools = runpy.run_path(str(REPO / "scripts/build-desktop-delta"))
u = tools["u"]


class SoftwareUpdate(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.temp = Path(work.name)
        self.channel = self.temp / "updates"
        self.channel.mkdir()
        (self.channel / "desktop.json").write_bytes(u.encode(
            dict(format=1, package="yaiba-shell", latest=10, deltas=[])))
        self.before, self.after = self.temp / "before", self.temp / "after"
        self.name = "usr/share/yaiba-shell/example.py"
        for number, root in [(10, self.before), (11, self.after)]:
            p = root / self.name
            p.parent.mkdir(parents=True)
            p.write_text(f"# unchanged line\nversion = {number}\n")
            u.metadata(root, number, "Package: yaiba-shell\nVersion: @VERSION@\n")
        tools["generate"](self.before, self.after, self.channel)
        self.index = (self.channel / "desktop.json").read_bytes()
        self.row = u.plan(self.index, 10)
        self.digest = self.row["sha256"]
        self.payload = (self.channel / (self.digest + ".json")).read_bytes()

    def apply(self, payload):
        u.apply_delta(self.before, 10, 11, payload, self.temp / "old", self.temp / "new")

    def test_roundtrip(self):
        with patch.object(u, "fetch", side_effect=[self.index, self.payload]):
            self.apply(u.download(10, 11, self.digest))
        self.assertEqual(u.inventory(self.temp / "new"), u.inventory(self.after))
        self.assertNotIn(b"unchanged line", self.payload)
        self.assertIsNone(u.plan(self.index, 11))
        self.assertIsNone(u.plan(self.index, 12))

    def test_stale_offer_and_corrupt_download(self):
        for result in (self.payload[:-1], self.payload[:-1] + b"!"):
            with patch.object(u, "fetch", side_effect=[self.index, result]), self.assertRaises(ValueError):
                u.download(10, 11, self.digest)
        with patch.object(u, "fetch", return_value=self.index), self.assertRaises(ValueError):
            u.download(10, 11, "a" * 64)

    def test_invalid_release(self):
        for field, value in (("from", 11), ("to", 9), ("size", u.MAX_DELTA + 1), ("sha256", "../foo")):
            data = json.loads(self.index)
            data["deltas"][0][field] = value
            with self.assertRaises(ValueError):
                u.plan(u.encode(data), 10)

    def test_unknown_path(self):
        delta = json.loads(self.payload)
        delta["changes"]["../../escape"] = delta["changes"].pop(self.name)
        with self.assertRaises(ValueError):
            self.apply(u.encode(delta))

    def test_local_modification(self):
        (self.before / self.name).write_text("local customization")
        with self.assertRaises(ValueError):
            self.apply(self.payload)

    def test_wrong_output(self):
        delta = json.loads(self.payload)
        delta["changes"][self.name]["sha256"] = "0"*64
        with self.assertRaises(ValueError):
            self.apply(u.encode(delta))

    def test_bounds(self):
        for invalid in ([[0, 5]], [[-1, 0]], ["???"]):
            with self.assertRaises(ValueError):
                u.reconstruct(b"one", invalid)

    def test_package_commands(self):
        with patch.object(u.subprocess, "run") as call, patch.object(u, "live", return_value=False):
            u.install(self.after)
            args = call.call_args.args[0]
            self.assertIn("--no-remove", args)
            self.assertIn("--no-download", args)
            self.assertNotIn("--allow-downgrades", args)
            u.install(self.after, downgrade=True)
            self.assertIn("--allow-downgrades", call.call_args.args[0])
        with patch.object(u.subprocess, "run") as call, patch.object(u, "live", return_value=True):
            u.install(self.after)
            self.assertEqual(call.call_args.args[0][:2], ["/usr/bin/dpkg", "--install"])

    def test_failed_upgrade_restores_previous(self):
        calls = []
        def prepare(old, new):
            shutil.copytree(self.before, old)
            shutil.copytree(self.after, new)
        def install(pkg, downgrade=False):
            calls.append(downgrade)
            if not downgrade:
                raise OSError("transaction interrupted")
        with patch.object(u, "CACHE", self.temp), patch.object(u, "ROOT", self.before), \
                patch.object(u, "build", side_effect=lambda src, dest: dest.write_bytes(b"test")), \
                patch.object(u, "install", side_effect=install), patch.object(u, "version", side_effect=[10, 11, 10]):
            with self.assertRaisesRegex(OSError, "interrupted"):
                u.upgrade(10, 11, prepare)
        self.assertEqual(calls, [False, True])

    def test_corrupt_backup(self):
        (self.temp / "previous.json").write_bytes(u.encode({"from": 11, "to": 10, "sha256": "0"*64}))
        (self.temp / "previous.deb").write_bytes(b"tampered")
        with patch.object(u, "CACHE", self.temp), patch.object(u, "install") as install:
            self.assertIsNone(u.previous(10))
            with self.assertRaisesRegex(ValueError, "damaged"):
                u.restore(11)
            install.assert_not_called()
