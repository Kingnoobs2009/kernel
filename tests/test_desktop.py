import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "desktop"))
import model


class DesktopTest(unittest.TestCase):
    def test_inventory(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in ("Rust", ".git", "go"):
                (root / name).mkdir()
            (root / "main.rs").write_text("test")
            folders, files, truncated = model.directory(root)
            self.assertEqual(folders, ["go", "Rust"])
            self.assertFalse(truncated)
            self.assertEqual(files[0][0], "main.rs")
            self.assertEqual(files[0][2], 4)
            with patch.object(model, "LIMIT", 1):
                self.assertTrue(model.directory(root)[2])

    def query(self, data):
        with patch.dict(model.os.environ, XDG_RUNTIME_DIR="/run/example"), patch("model.socket.socket") as sock:
            conn = sock.return_value.__enter__.return_value
            conn.makefile.return_value = io.BytesIO(data)
            result = model.describe(Path("demo"))
            conn.connect.assert_called_once_with("/run/example/yaiba/devd.sock")
            request = conn.sendall.call_args.args[0]
            self.assertTrue(request.endswith(b"\n"))
            self.assertEqual(json.loads(request), {
                "id": 1, "method": "v1.project.describe", "project": str(Path.cwd() / "demo")})
            return result

    def test_read_only_request(self):
        self.assertEqual(self.query(b'{"ok":true,"result":{"name":"demo"}}\n'), {"name": "demo"})

    def test_missing_manifest(self):
        with self.assertRaisesRegex(ValueError, "yaiba.toml"):
            self.query(b'{"ok":false,"error":{"code":"MANIFEST_NOT_FOUND"}}\n')

    def test_reject_bad_frames(self):
        for frame in [b"", b"{}", b"x" * (512 * 1024 + 1) + b"\n"]:
            with self.assertRaisesRegex(ValueError, "Incomplete"):
                self.query(frame)


if __name__ == "__main__":
    unittest.main()
