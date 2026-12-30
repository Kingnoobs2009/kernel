"""Standalone checks for the RC2, Preview 7 and Desktop 8 desktop update."""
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
        self.assertIn("Version: " + update["VERSIONS"][-1], (data / "control").read_text())

    def test_current_version_no_install(self):
        with patch.object(update["subprocess"], "check_output", return_value=update["TARGET"]), \
                patch.object(update["subprocess"], "run") as run, patch("sys.argv", ["update-desktop"]):
            update["main"]()
            run.assert_not_called()

    def test_desktop9_manifest(self):
        fixes = update["FIXES"]
        inputs = {line.split()[1] for line in (update["DATA"] / "files").read_text().splitlines()}
        recipes = set()
        for line in (fixes / "files").read_text().splitlines():
            path, digest = line.split()
            self.assertIn(path, inputs)
            self.assertRegex(digest, r"^[a-f0-9]{64}$")
            recipe = fixes / (Path(path).name + ".in")
            self.assertNotIn(recipe, recipes)
            recipes.add(recipe)
            self.assertIn("@reuse ", recipe.read_text())
        self.assertEqual(recipes, set(fixes.glob("*.in")))

    def test_chain_and_modified_inputs(self):
        stage = update["stage"]
        digest = lambda b: hashlib.sha256(b).hexdigest()
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            data, fixes, source = root / "8", root / "9", root / "input"
            for d in (data, fixes, source / "usr"):
                d.mkdir(parents=True)
            a, b, c = b"A\n", b"B\nA\n", b"A\nC\n"
            (data / "files").write_text(f"0644 usr/test {digest(a)} {digest(b)} {digest(c)}\n")
            (data / "test.in").write_bytes(b"@reuse 1 2 1\nC\n")
            (data / "control").write_text(f"Version: {update['VERSIONS'][-1]}\n")
            (fixes / "files").write_text("usr/test " + digest(b"C\nD\n") + "\n")
            template = fixes / "test.in"
            template.write_bytes(b"@reuse 2 1\nD\n")
            src = source / "usr/test"
            with patch.dict(stage.__globals__, DATA=data, FIXES=fixes):
                for version, initial in zip(update["VERSIONS"], (a, b, c), strict=True):
                    src.write_bytes(initial)
                    dest = root / version
                    stage(source, version, dest)
                    self.assertEqual((dest / "usr/test").read_bytes(), b"C\nD\n")
                    self.assertEqual(src.read_bytes(), initial)
                    self.assertEqual((dest / "DEBIAN/control").read_text(), f"Version: {update['NINE']}\n")
                template.write_bytes(b"@reuse 2 1\nwrong\n")
                with self.assertRaises(ValueError):
                    stage(source, version, root / "wrong")
                src.write_bytes(b"local change")
                with self.assertRaises(ValueError):
                    stage(source, version, root / "modified")

    def test_check_and_output_are_exclusive(self):
        import contextlib
        import io
        with patch("sys.argv", ["update-desktop", "--check", "--output", "ignored.deb"]), \
                contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as exc:
            update["main"]()
        self.assertEqual(exc.exception.code, 2)
