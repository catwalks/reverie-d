"""One local Responses adapter outside the writer PID and filesystem namespaces.

Only the pinned local provider socket can receive a counted model request.
As the outer PID 1 we also fence the writer if the supervisor stops renewing.
"""
import hashlib
import http.server
import json
import os
import pathlib
import shutil
import socket
import subprocess
import sys
import threading
import time

here = pathlib.Path.cwd()
run = here.parent
settings = json.loads((here / "provider.json").read_text())


def permitted():
    deadline = int((here / "deadline").read_text())
    if time.clock_gettime_ns(time.CLOCK_BOOTTIME) >= deadline:
        return False
    if os.path.lexists(run / "STOP"):
        return False
    if settings["socket"] is None:
        return True
    bound = os.stat(settings["socket"], follow_symlinks=False)
    agreement = (run.parent / "approval.toml").read_bytes()
    return (
        settings["from"] <= time.time() < settings["expires"]
        and [bound.st_dev, bound.st_ino] == settings["socket_id"]
        and hashlib.sha256(agreement).hexdigest() == settings["approval"]
    )


def unique(pairs):
    obj = dict(pairs)
    if len(obj) != len(pairs):
        raise ValueError("duplicate field")
    return obj


def local_tool(tool):
    if not isinstance(tool, dict):
        return False
    if tool.get("type") == "namespace":
        return all(local_tool(item) for item in tool.get("tools", []))
    return tool.get("type") in ("function", "custom")


class Endpoint(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        if self.path != "/v1/responses" or self.headers.get("Transfer-Encoding"):
            return self.send_error(403)
        if len(self.headers.get_all("Content-Length", [])) != 1:
            return self.send_error(411)
        size = int(self.headers["Content-Length"])
        if not 0 < size <= 16 * 1024 * 1024:
            return self.send_error(413)
        data = self.rfile.read(size)
        try:
            request = json.loads(data.decode("utf-8"), object_pairs_hook=unique)
            if (
                len(data) != size
                or request.get("model") != settings["model"]
                or request.get("reasoning", {}).get("effort", settings["effort"]) != settings["effort"]
                or request.get("background")
                or request.get("store")
                or not all(local_tool(tool) for tool in request.get("tools", []))
                or not permitted()
            ):
                return self.send_error(403)
        except (ValueError, AttributeError, TypeError, RecursionError):
            return self.send_error(400)
        if settings["socket"] is None:
            # A rehearsal never opens a provider socket.
            self.send_response(204)
            self.end_headers()
            return
        # HTTPServer handles one request at a time. Every invocation shares
        # this nonrefundable request meter, held outside the writer's view.
        with (run / "requests").open("r+b", buffering=0) as meter:
            if meter.seek(0, os.SEEK_END) >= settings["limit"]:
                return self.send_error(429)
            if meter.write(b"+") != 1:
                return self.send_error(503)
            os.fsync(meter.fileno())
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as upstream:
            upstream.settimeout(180)
            upstream.connect(settings["socket"])
            if not permitted():
                return self.send_error(403)
            upstream.sendall(
                b"POST /v1/responses HTTP/1.1\r\nHost: localhost\r\n"
                b"Connection: close\r\nContent-Type: application/json\r\n"
                b"Content-Length: %d\r\n\r\n" % size + data
            )
            with upstream.makefile("rb", buffering=0) as response:
                shutil.copyfileobj(response, self.wfile)


with http.server.HTTPServer(("127.0.0.1", 8715), Endpoint) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    if not permitted():
        sys.exit(124)
    # Inner PID 1 cannot see the server, settings, control files or host.
    child = subprocess.Popen([
        "/usr/bin/unshare", "--pid", "--fork", "--kill-child=KILL",
        "/bin/sh", "-e", "sandbox.sh", *sys.argv[1:]
    ])
    while child.poll() is None:
        if not permitted():
            # Exit of the outer namespace init also kills all descendants.
            os._exit(124)
        time.sleep(0.02)
    sys.exit(0 if child.returncode == 0 else 1)
