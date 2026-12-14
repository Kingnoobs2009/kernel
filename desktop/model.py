"""Small, read-only adapters for the desktop."""
import json
import os
import socket
from datetime import datetime
from itertools import islice
from pathlib import Path

LIMIT = 240


def directory(path):
    with os.scandir(path) as entries:
        visible = (item for item in entries if not item.name.startswith("."))
        items = list(islice(visible, LIMIT + 1))
    folders, files = [], []
    for item in items[:LIMIT]:
        try:
            if item.is_dir():
                folders.append(item.name)
            else:
                meta = item.stat(follow_symlinks=False)
                files.append((item.name, meta.st_mtime, meta.st_size))
        except OSError:
            continue
    folders.sort(key=str.casefold)
    files.sort(key=lambda f: f[1], reverse=True)
    return folders, files, len(items) > LIMIT


def metadata(stamp, size):
    date = datetime.fromtimestamp(stamp).strftime("%b %d, %H:%M")
    return date, f"{size / 1024:.1f} KiB" if size >= 1024 else f"{size} B"


def describe(project):
    request = {"id": 1, "method": "v1.project.describe", "project": str(project.absolute())}
    path = Path(os.environ["XDG_RUNTIME_DIR"]) / "yaiba/devd.sock"
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as client:
        client.settimeout(4)
        client.connect(str(path))
        client.sendall(json.dumps(request).encode() + b"\n")
        with client.makefile("rb") as stream:
            data = stream.readline(512 * 1024 + 1)
    if not data.endswith(b"\n"):
        raise ValueError("Incomplete or oversized response from yaiba-dev.")
    reply = json.loads(data)
    if not reply["ok"]:
        code = reply["error"]["code"]
        if code == "MANIFEST_NOT_FOUND":
            raise ValueError("Open a folder containing yaiba.toml in Files, then refresh.")
        raise ValueError(str(code))
    return reply["result"]


def memory():
    fields = {}
    for line in Path("/proc/meminfo").read_text().splitlines():
        key, value, *_ = line.split()
        fields[key] = int(value)
    total = fields["MemTotal:"]
    used = total - fields["MemAvailable:"]
    return used / total, f"{used / 1024:.0f} / {total / 1024:.0f} MiB"
