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
import io
import json
import os
from pathlib import Path
import re
import resource
import signal
import socketserver
import stat
import subprocess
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
    if tool.get("name") in {"collaboration", "spawn_agent", "request_user_input_async",
                             "send_message_to_user_async", "list_agent_models"}:
        return False
    if tool["type"] == "namespace":
        return all(map(local_tool, tool["tools"]))
    return tool["type"] in ("function", "custom")


class Finished(BaseException):
    """Close the socket even during a blocked request or response."""


class Exchange:
    """Validate one complete response and optionally record visible fields.

    Read complete SSE data fields in memory. Never save raw frames, IDs,
    private reasoning, error descriptions or raw headers.
    """

    def __init__(self, server):
        self.file = None
        self.model = server.policy["model"]
        self.complete = False
        if server.policy.get("record_sessions") is True:
            tools, = server.run.glob(f"recordings/*/tools-{server.used}.json")
            private(tools.parent)
            path = tools.with_name(f"response-{server.used}.jsonl")
            self.file = path.open("xb")
            self.save("request", number=server.used, model=self.model, effort=server.policy["effort"])

    def save(self, kind, **fields):
        if self.file:
            line = dict(type=kind, utc_ns=time.time_ns(), **fields)
            self.file.write(json.dumps(line, ensure_ascii=False, allow_nan=False).encode() + b"\n")
            self.file.flush()

    def close(self):
        if self.file:
            with self.file:
                if not self.complete:
                    self.save("unverified")
                os.fsync(self.file.fileno())

    def transport(self, code):
        media = {b"E": "event_stream", b"P": "text", b"B": "binary", b"J": "json",
                 b"M": "missing", b"H": "html", b"O": "other"}
        require(code in media)
        self.save("transport", http=200, media=media[code])
        require(code != b"H")

    def reported_model(self, event, response):
        # Codex can also receive the effective model in event headers.
        # Refuse conflicting reports even when the request used the right slug.
        reported = []
        if "model" in response:
            reported.append(response["model"])
        for data in (response, event):
            for name, value in (data.get("headers") or {}).items():
                if name.lower() in ("openai-model", "x-openai-model"):
                    reported.extend(value if isinstance(value, list) else [value])
        for actual in reported:
            require(isinstance(actual, str))
            require(re.fullmatch(re.escape(self.model) + r"(?:-\d{4}-\d\d-\d\d)?", actual, re.ASCII))
        return reported[0] if reported else None

    def validate(self, stream):
        # Codex consumes SSE, including events split across transport chunks.
        # No partial answer, ordinary JSON, HTML, or unverified model reaches
        # the CLI. Never write a raw body to disk, even for rejected replies.
        require(not self.complete)
        event_name = None
        parts = []
        confirmed = None
        created = False
        completed = None
        ended = False
        visible = []
        for line in stream:
            require(line.endswith(b"\n"))
            line = line.removesuffix(b"\n").removesuffix(b"\r")
            require(b"\r" not in line)
            if line.startswith(b":"):
                continue
            if line:
                require(not ended)
                field, sep, value = line.partition(b":")
                require(sep and field in (b"event", b"data", b"id", b"retry"))
                if field == b"event":
                    require(event_name is None)
                    event_name = value.strip().decode()
                if field == b"data":
                    require(len(parts) < 65536)
                    parts.append(value.removeprefix(b" "))
                continue
            if not parts:
                require(event_name is None)
                continue
            data = b"\n".join(parts)
            parts.clear()
            if data == b"[DONE]":
                require(completed is not None and event_name is None)
                ended = True
                continue
            event = json.loads(data.decode(), object_pairs_hook=unique)
            require(isinstance(event, dict))
            kind = event.get("type")
            require(event_name in (None, kind) and completed is None)
            event_name = None
            require(isinstance(kind, str) and kind.startswith("response."))
            require(kind not in ("response.failed", "response.incomplete", "response.error"))
            response = event.get("response") or {}
            require(isinstance(response, dict) and not event.get("error") and not response.get("error"))
            actual = self.reported_model(event, response)
            if kind in ("response.created", "response.completed"):
                require(response)
                confirmed = actual or confirmed
                if kind == "response.created":
                    require(not created)
                    created = True
                else:
                    require(response.get("status", "completed") == "completed")
                    require(not response.get("incomplete_details"))
                    completed = response
            elif kind == "response.output_item.done" and self.file:
                item = event["item"]
                what = item.get("type")
                if what in ("function_call", "custom_tool_call"):
                    fields = {k: item[k] for k in ("namespace", "name", "arguments", "input")
                              if isinstance(item.get(k), str)}
                    visible.append((what, fields))
                elif (what == "message" and item.get("role") == "assistant"
                      and item.get("phase") in (None, "commentary", "final_answer")):
                    content = [part["text"] for part in item["content"]
                               if part.get("type") == "output_text" and isinstance(part.get("text"), str)]
                    visible.append(("message", dict(phase=item.get("phase"), text=content)))
        require(completed is not None and confirmed and not parts and event_name is None)
        usage = completed.get("usage") or {}
        counts = {}
        for key in ("input_tokens", "output_tokens", "total_tokens"):
            if type(usage.get(key)) is int and usage[key] >= 0:
                counts[key] = usage[key]
        for section, key in (("input_tokens_details", "cached_tokens"),
                             ("output_tokens_details", "reasoning_tokens")):
            value = (usage.get(section) or {}).get(key)
            if type(value) is int and value >= 0:
                counts[key] = value
        for what, fields in visible:
            self.save(what, **fields)
        self.save("completed", model=confirmed, usage=counts)
        self.complete = True


@contextlib.contextmanager
def chatgpt(executable, digest, policy):
    """The separate companion owns the ChatGPT session. Never pipe a credential."""
    require(policy["model"] == "gpt-6.2-sol" and policy["effort"] == "medium")
    require(policy["cli_version"] == "0.178.0" and policy.get("codex_helpers"))
    require(policy["max_requests"] <= 64)
    require(executable.is_absolute() and executable.resolve(strict=True) == executable)
    private(executable.parent)
    with executable.open("rb") as file:
        meta = os.fstat(file.fileno())
        require(stat.S_ISREG(meta.st_mode) and meta.st_uid == os.getuid())
        require(meta.st_mode & 0o100 and not meta.st_mode & 0o7022)
        require(hashlib.file_digest(file, "sha256").hexdigest() == digest)
        command = ["/usr/bin/setpriv", "--pdeathsig", "KILL", "--no-new-privs",
                   f"/proc/self/fd/{file.fileno()}", "--gateway"]
        env = {"PATH": "/usr/bin:/bin", "HOME": str(Path.home())}
        with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              stderr=subprocess.DEVNULL, cwd="/", env=env,
                              pass_fds=(file.fileno(),)) as process:
            try:
                require(process.stdout.readline(7) == b"m7-v2\n")
                yield process
            finally:
                if process.poll() is None:
                    process.kill()
                status = process.wait(timeout=5)
                if status > 0:
                    print(f"Codex companion stopped with status {status}.", file=sys.stderr)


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
        self.companion = None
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
        for item in request.get("input", []):
            if isinstance(item, dict) and item.get("type") == "additional_tools":
                require(all(map(local_tool, item["tools"])))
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
        if self.companion is None:
            require(re.fullmatch(r"[!-~]{1,4096}", token))
        else:
            require(token is None and self.host == "chatgpt.com")
        self.token = token
        try:
            while True:
                self.check()
                if self.companion is not None:
                    require(self.companion.poll() is None)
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
        if server.companion is not None:
            return self.forward_chatgpt(server, body)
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

    def forward_chatgpt(self, server, body):
        process = server.companion
        require(server.active() == server.lease and process.poll() is None)
        with contextlib.closing(Exchange(server)) as exchange:
            self.stream_chatgpt(server, process, body, exchange)

    def stream_chatgpt(self, server, process, body, exchange):
        require(server.active() == server.lease)
        process.stdin.write(len(body).to_bytes(4, "big") + body)
        process.stdin.flush()
        exchange.transport(process.stdout.read(1))
        stream = io.BytesIO()
        while True:
            header = process.stdout.read(4)
            require(len(header) == 4)
            count = int.from_bytes(header, "big")
            if count == 0:
                break
            require(count <= 65536 and stream.tell() + count <= 32 * 1024 * 1024)
            data = process.stdout.read(count)
            require(len(data) == count and server.active() == server.lease)
            stream.write(data)
        stream.seek(0)
        exchange.validate(stream)
        require(server.active() == server.lease)
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Content-Length", str(stream.tell()))
        self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(stream.getbuffer())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--study", type=Path, required=True)
    parser.add_argument("--approval", required=True)
    route = parser.add_mutually_exclusive_group(required=True)
    route.add_argument("--host", help="owner-approved lowercase HTTPS hostname for a bearer token")
    route.add_argument("--codex-chatgpt", type=Path, help="private standalone first-party companion")
    parser.add_argument("--adapter-sha256", help="required with --codex-chatgpt")
    args = parser.parse_args()
    require(bool(args.codex_chatgpt) == bool(args.adapter_sha256))
    os.umask(0o077)
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    host = "chatgpt.com" if args.codex_chatgpt else args.host
    with Gateway(args.study, args.approval, host) as server, contextlib.ExitStack() as stack:
        if args.codex_chatgpt:
            token = None
            server.companion = stack.enter_context(chatgpt(
                args.codex_chatgpt, args.adapter_sha256, server.policy))
        else:
            require(sys.stdin.isatty() and sys.stderr.isatty())
            warnings.simplefilter("error", getpass.GetPassWarning)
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
