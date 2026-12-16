"""Optional foreground gateway for one separately authorized Linux M7 study.

Run under python3 -ISB. The only upstream is the operator-approved HTTPS
host. The writer cannot see the credential, socket, or gateway process.
"""
import argparse
import contextlib
import getpass
import hashlib
from http.client import HTTPSConnection
import http.server
import json
import os
from pathlib import Path
import re
import signal
import socketserver
import stat
import sys
import time
import tomllib
import warnings


def require(condition):
    if not condition:
        raise ValueError("gateway refused")


def private(directory):
    meta = directory.lstat()
    require(directory.is_absolute() and directory.resolve(strict=True) == directory)
    require(stat.S_ISDIR(meta.st_mode) and meta.st_uid == os.getuid() and not meta.st_mode & 0o077)


def unique(pairs):
    obj = dict(pairs)
    require(len(obj) == len(pairs))
    return obj


def local_tool(tool):
    if tool["type"] == "namespace":
        return all(map(local_tool, tool["tools"]))
    return tool["type"] in ("function", "custom")


class Finished(BaseException):
    """Close the socket even during a blocked request or response."""


class Gateway(socketserver.UnixStreamServer):
    timeout = 0.25

    def __init__(self, study, approval, host):
        private(study)
        require(all(not (p / ".git").exists() for p in (study, *study.parents)))
        require(list(study.iterdir()) == [study / "approval.toml"])
        require(len(host) <= 253 and "." in host)
        require(all(re.fullmatch(r"[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?", label)
                    for label in host.split(".")))
        self.study, self.approval, self.host = study, approval, host
        self.run = study / "run"
        self.lease = None
        self.used = 0
        self.token = None
        policy = self.policy = tomllib.loads(self.agreement().decode())
        require(policy["policy"] == "m7-v1" and policy["study"] == str(study))
        for key in ("authorize_codex", "authorize_workspace_writes", "retain_private_timeline"):
            require(policy[key] is True)
        require(1 <= policy["max_requests"] <= 10000)
        self.check()
        path = self.path = Path(policy["provider_socket"])
        private(path.parent)
        require(not path.is_relative_to(study))
        super().__init__(str(path), Handler)
        self.bound = path.lstat()

    def agreement(self):
        path = self.study / "approval.toml"
        meta = path.lstat()
        require(stat.S_ISREG(meta.st_mode) and meta.st_size <= 16384)
        raw = path.read_bytes()
        require(hashlib.sha256(raw).hexdigest() == self.approval)
        return raw

    def check(self):
        self.agreement()
        require(self.policy["authorized_from"] <= time.time() < self.policy["authorized_until"])
        if os.path.lexists(self.run / "STOP") or os.path.lexists(self.run / "report.json"):
            raise Finished()

    def active(self):
        self.check()
        require((self.study / "consumed").read_text() == "m7-v1 " + self.approval)
        require(1 <= self.used <= self.policy["max_requests"])
        require((self.run / "requests").read_bytes() == b"+" * self.used)
        # The supervisor publishes a single, renewable real lease out of
        # reach of the writer. Never send data after a slow TLS handshake
        # without checking the same session and its current deadline again.
        deadline, = self.run.glob("session-*/deadline")
        require(time.clock_gettime_ns(time.CLOCK_BOOTTIME) < int(deadline.read_text()))
        return deadline

    def reserve(self, data):
        # Each request must already have a distinct durable reservation
        # from the isolated server. A failed forward can never be retried.
        self.used += 1
        lease = self.active()
        request = json.loads(data.decode(), object_pairs_hook=unique)
        require(request["model"] == self.policy["model"])
        require(all(map(local_tool, request.get("tools", []))))
        require(not any(k in request for k in ("previous_response_id", "conversation", "prompt")))
        require(request.get("background", False) is False)
        require(request.setdefault("store", False) is False)
        effort = self.policy["effort"]
        require(request.setdefault("reasoning", {}).setdefault("effort", effort) == effort)
        return lease, json.dumps(request, allow_nan=False, separators=(",", ":")).encode()

    def handle_error(self, request, client_address):
        # Never log request bodies, credentials, reads or provider errors.
        self.shutdown_request(request)
        raise SystemExit("Gateway request failed. Check the study before continuing.") from None

    def serve(self, token):
        require(re.fullmatch(r"[!-~]{1,4096}", token))
        self.token = token
        try:
            while True:
                self.check()
                self.handle_request()
        finally:
            self.token = None

    def server_close(self):
        super().server_close()
        with contextlib.suppress(FileNotFoundError):
            if hasattr(self, "bound") and os.path.samestat(self.bound, self.path.lstat()):
                self.path.unlink()


class Handler(http.server.BaseHTTPRequestHandler):
    timeout = 3

    def log_message(self, *args):
        pass

    def do_POST(self):
        server = self.server
        require(self.path == "/v1/responses" and not self.headers.get("Transfer-Encoding"))
        require(len(self.headers.get_all("Content-Length", [])) == 1)
        size = int(self.headers["Content-Length"])
        require(0 < size <= 16 * 1024 * 1024)
        data = self.rfile.read(size)
        require(len(data) == size)
        lease, body = server.reserve(data)
        server.lease = lease
        try:
            self.forward(server, body)
        finally:
            server.lease = None

    def forward(self, server, body):
        # The standard HTTPS client checks the server certificate and
        # hostname. No redirects, caller headers, proxies or retries.
        with contextlib.closing(HTTPSConnection(server.host, timeout=180)) as upstream:
            upstream.connect()
            upstream.auto_open = False
            require(server.active() == server.lease)
            upstream.request("POST", "/v1/responses", body, {
                "Authorization": "Bearer " + server.token,
                "Content-Type": "application/json",
                "Connection": "close",
            })
            with upstream.getresponse() as response:
                kind = response.headers.get_content_type()
                require(response.status == 200 and kind in ("text/event-stream", "application/json"))
                self.send_response(200)
                self.send_header("Content-Type", kind)
                self.send_header("Connection", "close")
                self.end_headers()
                while chunk := response.read1(65536):
                    self.wfile.write(chunk)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--study", type=Path, required=True)
    parser.add_argument("--approval", required=True)
    parser.add_argument("--host", required=True, help="owner-approved lowercase HTTPS hostname")
    args = parser.parse_args()
    require(sys.stdin.isatty() and sys.stderr.isatty())
    warnings.simplefilter("error", getpass.GetPassWarning)
    os.umask(0o077)
    with Gateway(args.study, args.approval, args.host) as server:
        token = getpass.getpass(f"Approved bearer token for https://{server.host}/v1/responses: ")
        server.check()
        print("Gateway ready. Keep this terminal open until closeout.", file=sys.stderr)

        def watch(*_):
            try:
                server.check()
                if server.lease is not None:
                    require(server.active() == server.lease)
            except Exception:
                raise SystemExit("Gateway stopped.") from None

        signal.signal(signal.SIGALRM, watch)
        signal.setitimer(signal.ITIMER_REAL, 0.25, 0.25)
        try:
            server.serve(token)
        finally:
            signal.setitimer(signal.ITIMER_REAL, 0)


if __name__ == "__main__":
    try:
        main()
    except Finished:
        pass
    except (KeyboardInterrupt, Exception):
        raise SystemExit("Gateway stopped. Check approval and study status.") from None
