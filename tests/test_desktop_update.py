"""Standalone checks for the RC2 and Preview 7 desktop update."""
import hashlib
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
update = runpy.run_path(str(ROOT / "scripts/update-desktop"))
art = runpy.run_path(str(update["DATA"] / "daylight.py"))


class DesktopUpdate(unittest.TestCase):
    def test_clock(self):
        names = ["night"] * 5 + ["morning"] * 6 + ["noon"] * 4
        names += ["afternoon"] * 2 + ["sunset"] * 3 + ["night"] * 4
        self.assertEqual(list(map(art["phase"], range(24))), names)
        for hour in (4, 5, 10, 11, 14, 15, 16, 17, 19, 20, 23):
            with patch.object(art["time"], "localtime") as local:
                local.return_value.tm_hour = hour
                self.assertEqual(art["phase"](), names[hour])

    def test_offsets(self):
        piece = b"@reuse 1 2 2\nextra\n"
        for index, content in enumerate((b"one\ntwo\n", b"skip\none\ntwo\n")):
            self.assertEqual(update["assemble"](piece, content, index), b"one\ntwo\nextra\n")
        for invalid in (b"@reuse 0 1 1", b"@reuse 1 1 4", b"@reuse 1 1 -1"):
            with self.assertRaises(ValueError):
                update["assemble"](invalid, b"one", 0)

    def test_integrity(self):
        with self.assertRaises(ValueError):
            update["verify"]("modified", b"x", hashlib.sha256(b"y").hexdigest())
        with tempfile.TemporaryDirectory() as work:
            for version in (*update["VERSIONS"], "other"):
                with self.assertRaises(ValueError):
                    update["stage"](Path(work), version, Path(work) / "staging")

    def test_manifest(self):
        data = update["DATA"]
        paths = set()
        for row in (data / "files").read_text().splitlines():
            mode, path, *hashes = row.split()
            self.assertNotIn(path, paths)
            self.assertTrue(path.startswith("usr/") and ".." not in Path(path).parts)
            paths.add(path)
            if mode == "link":
                self.assertTrue(hashes[0].startswith("../share/yaiba-shell/"))
                continue
            self.assertIn(mode, ("0644", "0755"))
            self.assertIn(len(hashes), (1, 3))
            if len(hashes) == 1:
                continue
            name = Path(path).name
            if hashes[0] == "-":
                update["verify"](path, (data / name).read_bytes(), hashes[-1])
            else:
                self.assertIn("@reuse ", (data / (name + ".in")).read_text())
        self.assertIn("Version: " + update["TARGET"], (data / "control").read_text())

    def test_current_version_no_install(self):
        with patch.object(update["subprocess"], "check_output", return_value=update["TARGET"]), \
                patch.object(update["subprocess"], "run") as run, patch("sys.argv", ["update-desktop"]):
            update["main"]()
            run.assert_not_called()
