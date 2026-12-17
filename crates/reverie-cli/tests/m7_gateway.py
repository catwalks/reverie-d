"""Offline gateway checks. The only executable peer is the embedded shell fixture."""
import contextlib
import hashlib
import http.client
import importlib.util
import io
import json
from pathlib import Path
import socket
import ssl
import subprocess
import sys
import tempfile
import time
import unittest
from concurrent.futures import ThreadPoolExecutor
from unittest.mock import Mock, patch

CLI = Path(__file__).resolve().parents[1]
BINARY = Path(sys.argv.pop(1)).resolve()
HOST = "provider.invalid"
HTTPS = http.client.HTTPSConnection


def local_only(event, args):
    if event == "socket.getaddrinfo" or (event == "socket.connect" and args[0].family != socket.AF_UNIX):
        raise AssertionError("unexpected network use")


sys.addaudithook(local_only)
spec = importlib.util.spec_from_file_location("gateway", CLI / "examples/m7_gateway.py")
gateway = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gateway)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def cli(*args):
    return subprocess.run([BINARY, "replay", *args], capture_output=True, check=True, timeout=10)


class Offline(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        base = Path(temporary.name)
        self.study = base / "study"
        self.study.mkdir(mode=0o700)
        self.run = self.study / "run"
        self.path = base / "adapter.sock"
        self.program = base / "local-peer"
        script = (CLI / "src/observer/delivery/replay/standin.sh").read_bytes()
        script = script.replace(b'--output /dev/null', b'--output /tmp/event --dump-header /tmp/header')
        script = script.replace(b'test "$result" = 204', b'''test "$result" = 200
grep -q 'data: ok' /tmp/event
if grep -qE 'withheld|synthetic-token' /tmp/header /tmp/event; then exit 14; fi''')
        self.program.write_bytes(script)
        self.program.chmod(0o700)
        now = int(time.time())
        info = json.loads(cli("describe").stdout)
        config = dict(study=str(self.study), policy="m7-v1", model="offline-model", effort="medium",
                      provider_socket=str(self.path), executable=str(self.program), cli_version="stand-in",
                      executable_sha256=digest(script), build_sha256=info["build_sha256"],
                      fixture_sha256=info["fixture_sha256"], max_requests=2, authorized_from=now-60,
                      authorized_until=now+4000, delete_by=now+8000, authorize_codex=True,
                      authorize_workspace_writes=True, retain_private_timeline=True,
                      synthetic_mixed=True, reviewer="operator")
        data = "".join(f"{k} = {json.dumps(v)}\n" for k, v in config.items()).encode()
        (self.study / "approval.toml").write_bytes(data)
        self.approval = digest(data)
        self.args = ["--study", self.study, "--approval", self.approval]
        self.upstream = self.enterContext(patch.object(gateway, "HTTPSConnection"))

    def open(self):
        return self.enterContext(gateway.Gateway(self.study, self.approval, HOST))

    def reservation(self):
        (self.study / "consumed").write_text("m7-v1 " + self.approval)
        session = self.run / "session-1"
        session.mkdir(parents=True)
        future = time.clock_gettime_ns(time.CLOCK_BOOTTIME) + 6000000000
        (session / "deadline").write_text(str(future))
        (self.run / "requests").write_bytes(b"+")

    def test_pins_socket_and_approval_must_be_fresh(self):
        for host in ["https://example.invalid", "example.invalid:80", "a@b.invalid", "a.invalid\n"]:
            with self.assertRaises(ValueError):
                gateway.Gateway(self.study, self.approval, host)
        with self.assertRaises(ValueError):
            gateway.Gateway(self.study, "0"*64, HOST)
        self.path.write_bytes(b"preserve")
        with self.assertRaises(OSError):
            self.open()
        self.assertEqual(self.path.read_bytes(), b"preserve")
        self.path.unlink()
        (self.study / "consumed").touch()
        with self.assertRaises(ValueError):
            self.open()
        self.upstream.assert_not_called()

    def test_invalid_bodies_are_never_forwarded(self):
        bodies = [
            b'{"model":"other"}',
            b'{"model":"other","model":"offline-model"}',
            b'{"model":"offline-model","tools":[{"type":"web_search"}]}',
            b'{"model":"offline-model","reasoning":{"effort":"high"}}',
            b'{"model":"offline-model","background":true}',
            b'{"model":"offline-model","store":true}',
            b'{"model":"offline-model","previous_response_id":"prior"}',
            b'{"model":"offline-model","input":[{"type":"additional_tools","tools":[{"type":"web_search"}]}]}',
            b'{"model":"offline-model","tools":[{"type":"namespace","name":"collaboration","tools":[]}]}',
            b'{"model":"offline-model","tools":[{"type":"function","name":"spawn_agent"}]}',
        ]
        peer = self.open()
        self.reservation()
        for body in bodies:
            # Independent malformed requests at the same initial reservation.
            peer.used = 0
            with self.assertRaises(ValueError):
                peer.reserve(body)
        self.upstream.assert_not_called()

    def test_companion_never_starts_on_wrong_settings_or_binary(self):
        policy = dict(model="gpt-6.2-sol", effort="medium", cli_version="0.178.0",
                      codex_helpers={"bwrap": "test"}, max_requests=64)
        pin = digest(self.program.read_bytes())
        with patch.object(gateway.subprocess, "Popen") as start:
            for override in [dict(model="other"), dict(effort="high"), dict(max_requests=65),
                             dict(cli_version="other"), dict(codex_helpers=None), {}]:
                with self.assertRaises(ValueError), gateway.chatgpt(
                        self.program, pin if override else "0"*64, policy | override):
                    self.fail("invalid adapter accepted")
            start.assert_not_called()
        self.upstream.assert_not_called()

    def test_stop_before_forward_never_releases_a_frame(self):
        peer = self.open()
        self.reservation()
        peer.lease, body = peer.reserve(b'{"model":"offline-model"}')
        with patch.object(peer, "companion") as companion:
            (self.run / "STOP").touch()
            with self.assertRaises(gateway.Finished):
                gateway.Handler.forward_chatgpt(None, peer, body)
            companion.stdin.write.assert_not_called()
        self.upstream.assert_not_called()

    def test_stream_model_and_completion_are_checked_without_recording(self):
        peer = self.open()
        created = (b": keepalive\n\nevent: response.created\ndata: {\"type\":\"response.created\",\r\n"
                   b'data: "response":{"model":"offline-model"}}\r\n\r\n')
        done = b'data: {"type":"response.completed","response":{"model":"offline-model"}}\n\n'
        marker = b'data: [DONE]\n\n'
        missing = b'data: {"type":"response.completed","response":{"status":"completed"}}\n\n'
        for body in (created, created + created + done, done[:-1], done + done, done + b'unexpected\n',
                     marker + done, done + marker + marker, done + marker + created,
                     created + done.replace(b'offline-model', b'other'),
                     created + b'data: {"type":"response.failed"}\n\n' + done,
                     created + missing.replace(b'"status":"completed"', b'"status":"incomplete"'),
                     missing, created.replace(b'response.created', b'response.other') + missing,
                     done.replace(b'"model"', b'"headers":{"OpenAI-Model":"other"},"model"'),
                     done.replace(b'"model"', b'"model":"offline-model","model"'),
                     b'event: response.failed\n' + done, b'{}', b'<html>bad</html>'):
            with self.subTest(body=body), self.assertRaises(ValueError):
                gateway.Exchange(peer).validate(io.BytesIO(body))
        nested = missing.replace(b'"status"', b'"headers":{"X-OpenAI-Model":["offline-model"]},"status"')
        for body in (nested, created + missing, done.replace(b'offline-model', b'offline-model-2026-01-01')):
            with self.subTest(body=body):
                gateway.Exchange(peer).validate(io.BytesIO(body))
        stream = gateway.Exchange(peer)
        self.assertIsNone(stream.file)
        for body in (created, missing):
            with self.assertRaises(ValueError):
                stream.validate(io.BytesIO(body))
        stream.validate(io.BytesIO(created + done + marker))
        self.assertTrue(stream.complete)
        with self.assertRaises(ValueError):
            stream.validate(io.BytesIO(done))
        stream.close()
        self.assertFalse(self.run.exists())

    def test_only_verified_sse_reaches_the_writer_and_invalid_bytes_are_not_recorded(self):
        peer = self.open()
        self.reservation()
        peer.policy["record_sessions"] = True
        peer.lease, request = peer.reserve(b'{"model":"offline-model"}')
        path = self.run/"recordings/1"
        path.mkdir(mode=0o700, parents=True)
        (path/"tools-1.json").write_bytes(b"{}")
        target = path/"response-1.jsonl"
        valid = b'data: {"type":"response.completed","response":{"model":"offline-model"}}\n\n'
        hidden = (b'data: {"type":"response.output_item.done","item":{"type":"message",'
                  b'"role":"assistant","content":[{"type":"output_text","text":"withheld"}]}}\n\n')
        for code, body in [(b"H", valid), (b"J", b'{"error":"withheld"}'),
                           (b"E", hidden), (b"O", b"<html>withheld</html>\n"), (b"M", valid*2),
                           (b"B", hidden + valid.replace(b"offline-model", b"unapproved"))]:
            handler = Mock(spec=gateway.Handler)
            handler.wfile = io.BytesIO()
            child = Mock(stdin=io.BytesIO(),
                         stdout=io.BytesIO(code + len(body).to_bytes(4, "big") + body + bytes(4)))
            with self.subTest(code=code), self.assertRaises(ValueError):
                with contextlib.closing(gateway.Exchange(peer)) as exchange:
                    gateway.Handler.stream_chatgpt(handler, peer, child, request, exchange)
            handler.send_response.assert_not_called()
            self.assertEqual(handler.wfile.getvalue(), b"")
            data = target.read_bytes()
            self.assertNotIn(b"withheld", data)
            self.assertEqual([json.loads(line)["type"] for line in data.splitlines()],
                             ["request", "transport", "unverified"])
            target.unlink()
        self.upstream.assert_not_called()

    def test_a_current_lease_and_one_distinct_reservation_per_request_are_required(self):
        peer = self.open()
        self.reservation()
        message = b'{"model":"offline-model"}'
        peer.reserve(message)
        with self.assertRaises(ValueError):
            peer.reserve(message)
        (self.run / "requests").write_bytes(b"+++")
        with self.assertRaises(ValueError):
            peer.reserve(message)
        peer.used = 1
        (self.run / "requests").write_bytes(b"+")
        (self.run / "session-1/deadline").write_text("0")
        with self.assertRaises(ValueError):
            peer.active()
        self.upstream.assert_not_called()

    def test_stop_while_connecting_sends_no_credential_or_body(self):
        peer = self.open()
        self.reservation()
        peer.lease, body = peer.reserve(b'{"model":"offline-model"}')
        self.upstream.return_value.connect.side_effect = (self.run / "STOP").touch
        with self.assertRaises(gateway.Finished):
            gateway.Handler.forward(None, peer, body)
        self.upstream.return_value.request.assert_not_called()

    def test_no_redirects_retries_or_provider_error_bodies(self):
        peer = self.open()
        self.reservation()
        peer.token = "synthetic-token"
        peer.lease, body = peer.reserve(b'{"model":"offline-model"}')
        upstream = self.upstream.return_value
        response = upstream.getresponse.return_value.__enter__.return_value
        response.status = 307
        response.headers.get_content_type.return_value = "application/json"
        with self.assertRaises(ValueError):
            gateway.Handler.forward(None, peer, body)
        self.upstream.assert_called_once_with(HOST, timeout=180)
        upstream.request.assert_called_once()
        response.read1.assert_not_called()
        upstream.close.assert_called_once()

    def test_idle_gateway_honors_withdrawal_and_removes_its_socket(self):
        with self.open() as peer:
            with patch.object(peer, "handle_request", side_effect=(self.study / "approval.toml").unlink):
                with self.assertRaises(FileNotFoundError):
                    peer.serve("synthetic-token")
            self.assertIsNone(peer.token)
        self.assertFalse(self.path.exists())
        self.upstream.assert_not_called()

    def test_isolated_writer_through_counted_gateway_and_disposal(self):
        stream = (b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n"
                  b"X-Private: withheld\r\n\r\n8\r\ndata: ok\r\n2\r\n\n\n\r\n0\r\n\r\n")

        # Real TLS on a Unix socket pair, with one disposable certificate.
        # No network interface is involved and the audit hook forbids DNS.
        key, cert = self.study.parent / "key", self.study.parent / "cert"
        subprocess.run(["openssl", "req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256",
                        "-nodes", "-days", "1", "-subj", f"/CN={HOST}", "-addext", f"subjectAltName=DNS:{HOST}",
                        "-keyout", key, "-out", cert], check=True, capture_output=True, timeout=10)
        server = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        server.load_cert_chain(cert, key)
        client = ssl.create_default_context(cafile=cert)

        def provider(sock):
            with server.wrap_socket(sock, server_side=True) as remote, remote.makefile("rb") as file:
                first = file.readline()
                headers = http.client.parse_headers(file)
                body = file.read(int(headers["Content-Length"]))
                remote.sendall(stream)
                return first, headers, json.loads(body)

        calls = []

        # HTTPConnection normally sets TCP_NODELAY. On a Unix pair,
        # supply an already connected socket directly to its TLS layer.
        class LocalConnection(HTTPS):
            def connect(self):
                self.sock = client.wrap_socket(self.local, server_hostname=self.host)

        def connect(host, timeout):
            request = LocalConnection(host, timeout=timeout, context=client)
            outgoing, incoming = socket.socketpair()
            outgoing.settimeout(5)
            incoming.settimeout(5)
            calls.append(pool.submit(provider, incoming))
            request.local = outgoing
            return request

        self.upstream.side_effect = connect
        with ThreadPoolExecutor(1) as pool, self.open() as peer:
            cli("verify", *self.args)
            self.upstream.assert_not_called()
            with subprocess.Popen([BINARY, "replay", "supervise", *self.args],
                                  stdout=subprocess.PIPE, stderr=subprocess.PIPE) as child:
                try:
                    peer.token = "synthetic-token"
                    for generation in (1, 2):
                        request = self.run / f"request-{generation}.json"
                        start = time.monotonic()
                        while not request.exists():
                            self.assertIsNone(child.poll())
                            self.assertLess(time.monotonic()-start, 15)
                            peer.handle_request()
                        self.assertEqual(peer.used, generation)
                        if generation == 1:
                            pins = json.loads(request.read_bytes())
                            self.assertEqual(set(pins), {"draft", "gap", "marker", "review"})
                            (self.run / "answer").write_bytes(request.read_bytes())
                            (self.run / "answer").rename(self.run / "review-1.json")
                    (self.run / "STOP").touch()
                    stdout, stderr = child.communicate(timeout=10)
                finally:
                    if child.poll() is None:
                        child.kill()
                self.assertFalse(stdout)
                self.assertIn(b"operator_stop", stderr)
        self.assertFalse(self.path.exists())
        self.assertEqual(self.upstream.call_count, 2)
        self.upstream.assert_called_with(HOST, timeout=180)
        self.assertEqual(len(calls), 2)
        for call in calls:
            first, headers, data = call.result()
            self.assertEqual(first, b"POST /v1/responses HTTP/1.1\r\n")
            self.assertEqual(headers["Host"], HOST)
            self.assertEqual(headers["Authorization"], "Bearer synthetic-token")
            self.assertEqual(data, {"model": "offline-model", "store": False,
                                    "reasoning": {"effort": "medium"}})
        report = (self.run / "report.json").read_bytes()
        self.assertNotIn(b"synthetic-token", report)
        self.assertEqual(json.loads(report)["settings"]["requests"], 2)
        state = json.loads(cli("inspect", "--study", self.study).stdout)
        self.assertFalse(state["uncertain"])
        self.assertEqual((state["debits"], state["receipts"]), (1, 2))
        cli("dispose", "--study", self.study, "--stopped")
        self.assertFalse(self.run.exists())


if __name__ == "__main__":
    unittest.main()
