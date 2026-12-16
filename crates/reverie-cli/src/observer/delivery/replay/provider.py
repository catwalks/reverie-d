"""A single-use loopback adapter in the private Linux network namespace.

There is no DNS, host networking, arbitrary URL, credential or proxy header.
Only an approved local provider socket can receive a counted model request.
The adapter runs outside the writer's PID and filesystem namespaces.
"""
import http.server
import json
import os
import pathlib
import shutil
import socket
import time

here = pathlib.Path.cwd()
run = here.parent
settings = json.loads((here / "provider.json").read_text())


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
        if len(data) != size or json.loads(data).get("model") != settings["model"]:
            return self.send_error(403)
        if settings["socket"] is None:
            # A rehearsal never opens a provider socket.
            self.send_response(204)
            self.end_headers()
            return
        if time.time() >= settings["expires"] or os.path.lexists(run / "STOP"):
            return self.send_error(403)
        # The coordinator owns a fresh, locked directory. The supervisor and
        # every later invocation count the same nonrefundable reservations.
        with (run / "requests").open("r+b", buffering=0) as meter:
            if meter.seek(0, os.SEEK_END) >= settings["limit"]:
                return self.send_error(429)
            if meter.write(b"+") != 1:
                return self.send_error(503)
            os.fsync(meter.fileno())
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as upstream:
            upstream.settimeout(180)
            upstream.connect(settings["socket"])
            upstream.sendall(
                b"POST /v1/responses HTTP/1.1\r\nHost: localhost\r\n"
                b"Connection: close\r\nContent-Type: application/json\r\n"
                b"Content-Length: %d\r\n\r\n" % size + data
            )
            with upstream.makefile("rb", buffering=0) as response:
                shutil.copyfileobj(response, self.wfile)


with http.server.HTTPServer(("127.0.0.1", 8715), Endpoint) as server:
    (here / "ready").touch(exist_ok=False)
    server.serve_forever()
