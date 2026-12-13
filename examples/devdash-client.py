#!/usr/bin/env python3
"""Minimal yaiba-dev client.

    export XDG_RUNTIME_DIR=/run/user/$(id -u)
    python3 devdash-client.py v1.ping
    python3 devdash-client.py v1.project.describe /path/to/project
    python3 devdash-client.py v1.task.run /path/to/project name=hello
    python3 devdash-client.py v1.service.logs /path/to/project name=api tail=50
"""
import json
import os
import socket
import sys


def call(method, **params):
    path = os.path.join(os.environ["XDG_RUNTIME_DIR"], "yaiba", "devd.sock")
    connection = socket.socket(socket.AF_UNIX)
    connection.settimeout(3600)  # task.run is synchronous and may be slow
    connection.connect(path)
    request = {"id": 1, "method": method, **params}
    connection.sendall(json.dumps(request).encode() + b"\n")
    data = b""
    while not data.endswith(b"\n"):
        chunk = connection.recv(65536)
        if not chunk:
            break
        data += chunk
    connection.close()
    reply = json.loads(data)
    if not reply.get("ok"):
        error = reply["error"]
        raise SystemExit(f'{error["code"]}: {error["message"]}')
    return reply["result"]


if __name__ == "__main__":
    arguments = sys.argv[1:]
    if not arguments:
        raise SystemExit(__doc__)
    # The first argument after the method is the project path, if it is absolute.
    params = {}
    if len(arguments) > 1 and arguments[1].startswith("/"):
        params["project"] = arguments[1]
        arguments = arguments[:1] + arguments[2:]
    for extra in arguments[1:]:
        key, _, value = extra.partition("=")
        params[key] = json.loads(value)
    print(json.dumps(call(arguments[0], **params), indent=2, ensure_ascii=False))
