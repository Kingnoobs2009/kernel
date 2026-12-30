"""YAIBA desktop updates. Network input is data, never a package or executable installer."""
import argparse
import base64
import contextlib
import fcntl
import hashlib
import http.client
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request

PREFIX = "0.5.0-1+workspace2.hyprland"
FEED = "https://raw.githubusercontent.com/Yaiba-os/kernel/main/updates/"
STATE = "usr/share/yaiba-shell/update-state.json"
CACHE = Path("/var/lib/yaiba-desktop")
ROOT = Path("/")
MAX_DELTA = 2 * 1024 * 1024
MAX_FILE = 4 * 1024 * 1024
INDEX_LIMIT = 65536
ERRORS = (OSError, ValueError, subprocess.SubprocessError, http.client.HTTPException, RecursionError)


def require(ok, message):
    if not ok:
        raise ValueError(message)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def encode(obj):
    return (json.dumps(obj, sort_keys=True, separators=(",", ":")) + "\n").encode()


def version():
    value = subprocess.check_output(
        ["/usr/bin/dpkg-query", "-W", "-f=${db:Status-Status} ${Version}", "yaiba-shell"],
        text=True, timeout=10).strip()
    match = re.fullmatch("installed " + re.escape(PREFIX) + r"([1-9][0-9]{0,5})", value)
    require(match, "A configured YAIBA desktop package is required.")
    return int(match[1])


def live():
    return (ROOT / "usr/share/yaiba-live/ephemeral").is_file() and "boot=live" in (
        ROOT / "proc/cmdline").read_text().split()


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def fetch(name, limit):
    require(os.geteuid() != 0, "The network client must run unprivileged.")
    require(re.fullmatch(r"desktop\.json|[a-f0-9]{64}\.json", name), "Unknown update path.")
    opener = urllib.request.build_opener(NoRedirect())
    try:
        with opener.open(FEED + name, timeout=12) as response:
            data = response.read(limit + 1)
    except urllib.error.HTTPError as error:
        if error.code == 404:
            raise OSError("Update not published on GitHub yet. Try again later.") from error
        raise OSError(f"GitHub returned HTTP {error.code}. Retry later.") from error
    except (OSError, http.client.HTTPException) as error:
        raise OSError("Cannot reach GitHub. Check the connection and system clock.") from error
    require(len(data) <= limit, "Oversized update response.")
    return data


def plan(data, current):
    index = json.loads(data)
    require(isinstance(index, dict) and index.get("format") == 1 and
            index.get("package") == "yaiba-shell", "Invalid update channel.")
    latest, rows = index.get("latest"), index.get("deltas")
    require(type(latest) is int and 10 <= latest <= 999999 and isinstance(rows, list),
            "Malformed update index.")
    if current >= latest:
        return None
    choices = []
    for row in rows:
        require(isinstance(row, dict) and type(row.get("from")) is int and
                type(row.get("to")) is int and 10 <= row["from"] < row["to"] <= latest and
                type(row.get("size")) is int and 0 < row["size"] <= MAX_DELTA and
                isinstance(row.get("sha256"), str) and re.fullmatch("[0-9a-f]{64}", row["sha256"]),
                "Invalid update entry.")
        if row["from"] == current:
            choices.append(row)
    require(choices, "No compatible delta. Use the latest YAIBA update disc.")
    return max(choices, key=lambda row: row["to"])


def check(current):
    return plan(fetch("desktop.json", INDEX_LIMIT), current)


def download(current, target, digest):
    row = check(current)
    require(row and row["to"] == target and row["sha256"] == digest,
            "The available update has changed. Check again.")
    payload = fetch(digest + ".json", row["size"])
    require(len(payload) == row["size"] and sha(payload) == digest, "Incomplete or corrupt download.")
    return payload


def inventory(root):
    result = {}
    for path in sorted((root / "usr").rglob("*")):
        name = path.relative_to(root).as_posix()
        if path.is_symlink():
            result[name] = ["link", os.readlink(path)]
        elif path.is_file() and name != STATE:
            result[name] = [path.stat().st_mode & 0o777, sha(path.read_bytes())]
    return result


def metadata(stage, number, control):
    require(control.count("Version: @VERSION@\n") == 1, "Invalid package control.")
    path = stage / "DEBIAN/control"
    path.parent.mkdir(exist_ok=True)
    path.write_text(control.replace("@VERSION@", PREFIX + str(number)))
    if number >= 10:
        (stage / STATE).write_bytes(encode(dict(version=number, control=control, files=inventory(stage))))


def copy_checked(root, dest, files):
    for name, (mode, expected) in files.items():
        require(name.startswith("usr/") and ".." not in Path(name).parts and name != STATE,
                "Invalid inventory path.")
        src, dst = root / name, dest / name
        dst.parent.mkdir(parents=True, exist_ok=True)
        if mode == "link":
            require(src.is_symlink() and os.readlink(src) == expected, f"Unexpected link at {src}")
            dst.symlink_to(expected)
        else:
            require(mode in (0o644, 0o755) and not src.is_symlink() and src.is_file(),
                    f"Missing or invalid desktop file at {src}")
            data = src.read_bytes()
            require(sha(data) == expected, f"Local change at {src}. Installation stopped.")
            dst.write_bytes(data)
            dst.chmod(mode)


def reconstruct(original, chunks):
    lines = original.splitlines(keepends=True)
    result = bytearray()
    require(isinstance(chunks, list), "Invalid change list.")
    for chunk in chunks:
        if isinstance(chunk, str):
            result.extend(base64.b64decode(chunk, validate=True))
        else:
            require(isinstance(chunk, list) and len(chunk) == 2 and
                    all(type(i) is int for i in chunk) and 0 <= chunk[0] < chunk[1] <= len(lines),
                    "Invalid line range.")
            result.extend(b"".join(lines[chunk[0]:chunk[1]]))
        require(len(result) <= MAX_FILE, "Oversized desktop file.")
    return bytes(result)


def apply_delta(root, current, target, payload, old, new):
    # Only root-owned local metadata supplies path names, permissions and control fields.
    state = json.loads((root / STATE).read_bytes())
    require(state["version"] == current and target > current >= 10, "Wrong installed version.")
    copy_checked(root, old, state["files"])
    metadata(old, current, state["control"])
    shutil.copytree(old / "usr", new / "usr", symlinks=True)
    delta = json.loads(payload)
    require(isinstance(delta, dict) and delta.get("from") == current and delta.get("to") == target
            and isinstance(delta.get("changes"), dict) and delta["changes"], "Incompatible delta.")
    for name, entry in delta["changes"].items():
        require(name in state["files"] and state["files"][name][0] != "link" and
                isinstance(entry, dict), "Unknown or unsupported desktop file.")
        path = new / name
        data = reconstruct(path.read_bytes(), entry.get("chunks"))
        require(sha(data) == entry.get("sha256"), f"Output mismatch for {name}")
        path.write_bytes(data)
    metadata(new, target, state["control"])
    require(sha((new / STATE).read_bytes()) == delta.get("result"), "Incorrect target inventory.")


def build(stage, path):
    for source in (stage / "usr/share/yaiba-shell").glob("*.py"):
        compile(source.read_bytes(), str(source), "exec")
    subprocess.run(["/usr/bin/dpkg-deb", "--root-owner-group", "--build", stage, path], check=True)


def install(package, downgrade=False):
    if live():
        cmd = ["/usr/bin/dpkg", "--install"]
    else:
        cmd = ["/usr/bin/apt-get", "--no-download", "--no-remove", "--no-install-recommends", "-y"]
        if downgrade:
            cmd.append("--allow-downgrades")
        cmd.append("install")
    subprocess.run([*cmd, str(package)], check=True)


def previous(current):
    try:
        info = json.loads((CACHE / "previous.json").read_bytes())
        if info["from"] == current and 6 <= info["to"] < current:
            return info["to"]
    except (OSError, ValueError, KeyError, TypeError):
        pass
    return None


def restore(current):
    target = previous(current)
    require(target, "No backup for the current desktop.")
    info = json.loads((CACHE / "previous.json").read_bytes())
    package = CACHE / "previous.deb"
    require(sha(package.read_bytes()) == info["sha256"], "Rollback copy is damaged.")
    with tempfile.TemporaryDirectory(dir=CACHE) as folder:
        state = json.loads((ROOT / STATE).read_bytes())
        require(state["version"] == current and version() == current, "Wrong rollback version.")
        copy_checked(ROOT, Path(folder) / "audit", state["files"])
        install(package, downgrade=True)
        require(version() == target, "Could not verify the restored version.")
    (CACHE / "previous.json").unlink()


@contextlib.contextmanager
def locked():
    require(os.geteuid() == 0, "Administrator authorization is required.")
    CACHE.mkdir(mode=0o755, parents=True, exist_ok=True)
    require(not CACHE.is_symlink() and CACHE.stat().st_uid == 0 and not CACHE.stat().st_mode & 0o022,
            "Unsafe backup directory.")
    with (CACHE / "transaction.lock").open("a") as guard:
        fcntl.flock(guard, fcntl.LOCK_EX | fcntl.LOCK_NB)
        yield


def upgrade(current, target, prepare):
    with tempfile.TemporaryDirectory(dir=CACHE) as folder:
        work = Path(folder)
        old, new = work / "old", work / "new"
        prepare(old, new)
        backup, package = work / "previous.deb", work / "desktop.deb"
        build(old, backup)
        build(new, package)
        require(version() == current, "Desktop changed during preparation.")
        record = work / "previous.json"
        record.write_bytes(encode({"from": target, "to": current, "sha256": sha(backup.read_bytes())}))
        record.chmod(0o644)
        backup.chmod(0o600)
        # Keep the older backup until this transaction has committed or needs recovery.
        try:
            install(package)
            require(version() == target, "Unexpected version after installation.")
            require((ROOT / STATE).read_bytes() == (new / STATE).read_bytes(), "Inventory mismatch.")
            copy_checked(ROOT, work / "audit", inventory(new))
        except (OSError, ValueError, subprocess.SubprocessError):
            try:
                unchanged = version() == current
                if unchanged:
                    copy_checked(ROOT, work / "audit-old", inventory(old))
            except (OSError, ValueError, subprocess.SubprocessError):
                unchanged = False
            if not unchanged:
                try:
                    install(backup, downgrade=True)
                    require(version() == current, "Recovery did not complete.")
                except (OSError, ValueError, subprocess.SubprocessError) as error:
                    backup.replace(CACHE / "recovery.deb")
                    raise OSError(f"Recovery failed. Backup saved at {CACHE}/recovery.deb") from error
            raise
        backup.replace(CACHE / "previous.deb")
        record.replace(CACHE / "previous.json")


def main():
    parser = argparse.ArgumentParser()
    actions = parser.add_mutually_exclusive_group(required=True)
    actions.add_argument("--restore", type=int)
    actions.add_argument("--install", nargs=3)
    actions.add_argument("--fetch", nargs=3)
    args = parser.parse_args()
    if args.fetch:
        sys.stdout.buffer.write(download(int(args.fetch[0]), int(args.fetch[1]), args.fetch[2]))
        return
    with locked():
        current = version()
        if args.restore is not None:
            require(args.restore == current, "Desktop changed. Reopen Software Update.")
            restore(current)
            return
        start, end, digest = args.install
        target = int(end)
        require(current == int(start) and current < target <= 999999 and
                re.fullmatch("[0-9a-f]{64}", digest), "Invalid update request.")
        # Fetch in a separate process with no elevated credentials.
        payload = subprocess.check_output(
            ["/usr/bin/python3", "-I", str(Path(__file__).resolve()), "--fetch", start, end, digest],
            user="nobody", group="nogroup", extra_groups=[], cwd="/", timeout=35,
            env={"PATH": "/usr/bin:/bin", "LC_ALL": "C.UTF-8"})
        require(sha(payload) == digest, "Download verification failed.")
        upgrade(current, target, lambda old, new: apply_delta(ROOT, current, target, payload, old, new))


if __name__ == "__main__":
    try:
        main()
    except ERRORS as error:
        sys.exit(f"YAIBA update failed. {error}")
