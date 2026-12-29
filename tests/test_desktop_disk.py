from io import BytesIO
from pathlib import Path
import runpy
import unittest

disk = runpy.run_path(str(Path(__file__).resolve().parents[1]/"packaging/live/yaiba-disk"))


class DiskTests(unittest.TestCase):
    def setUp(self):
        self.target = dict(path="/dev/vda", type="disk", ro=False, rm=False, fstype=None,
                           pttype=None, mountpoints=[None], size=disk["MINIMUM"])

    def test_candidate(self):
        self.assertTrue(disk["candidate"](self.target))
        for key, value in (("path", "/dev/vda1"), ("ro", True), ("rm", True), ("fstype", "ext4"),
                           ("pttype", "gpt"), ("mountpoints", ["/"]), ("children", [{}]), ("size", 1)):
            with self.subTest(key=key):
                self.assertFalse(disk["candidate"]({**self.target, key: value}))

    def test_zero_required(self):
        n = 4*1024**2
        disk["verify_zero"](BytesIO(bytes(n+1)), n+1)
        with self.assertRaises(ValueError):
            disk["verify_zero"](BytesIO(bytes(n)+b"x"), n+1)

    def test_short_read(self):
        with self.assertRaises(ValueError):
            disk["verify_zero"](BytesIO(b""), 1)

    def test_no_reserved_identity(self):
        for name in ("yaiba", "root", "a:b", "-option", "../dev"):
            with self.assertRaises(ValueError):
                disk["identity"](name)

    def test_partition(self):
        self.assertEqual(disk["part"]("/dev/vda", 3), "/dev/vda3")
        self.assertEqual(disk["part"]("/dev/nvme0n1", 3), "/dev/nvme0n1p3")

    def test_reject_arbitrary_source(self):
        for dev in ("/dev/sda", "/dev/sda1", "/dev/../vda3", "/tmp/file"):
            with self.assertRaises(ValueError):
                disk["recovery"](dev, None)
