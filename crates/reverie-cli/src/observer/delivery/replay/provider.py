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


def restrict_tools(request):
    # Newer clients can also advertise tools inside the input. A study
    # has exactly one actor. It has no support for delegation or outreach.
    def permitted_tools(tools):
        if not all(map(local_tool, tools)):
            raise PermissionError()
        result = []
        for tool in tools:
            if tool.get("name") in ("collaboration", "spawn_agent", "request_user_input_async",
                                   "send_message_to_user_async", "list_agent_models"):
                continue
            if tool["type"] == "namespace":
                tool["tools"] = permitted_tools(tool["tools"])
                if not tool["tools"]:
                    continue
            result.append(tool)
        return result

    if "tools" in request:
        request["tools"] = permitted_tools(request["tools"])
    items = request.get("input", [])
    if isinstance(items, list):
        for item in items:
            if isinstance(item, dict) and item.get("type") == "additional_tools":
                item["tools"] = permitted_tools(item.get("tools", []))


class Calls:
    """Keep just observable calls and their textual results, once per call.

    The client can repeat every preceding item with every request. Keep the
    upstream IDs in memory only. Do not serialize the general input array.
    """
    def __init__(self):
        self.ids = {}
        self.seen = set()
        self.size = 0

    def save(self, request, number):
        generation = settings.get("record_generation")
        if generation is None:
            return
        rows = []
        for item in request.get("input", []):
            if not isinstance(item, dict):
                continue
            kind = item.get("type")
            if kind not in ("function_call", "custom_tool_call", "function_call_output",
                            "custom_tool_call_output"):
                continue
            key = item.get("call_id")
            if not isinstance(key, str) or (key, kind) in self.seen:
                continue
            self.seen.add((key, kind))
            local = self.ids.setdefault(key, len(self.ids) + 1)
            event = {"call": local, "type": kind}
            if kind.endswith("_output"):
                output = item.get("output")
                if isinstance(output, str):
                    event["output"] = output
                elif isinstance(output, list):
                    event["output"] = [v["text"] for v in output if isinstance(v, dict)
                                       and v.get("type") in ("input_text", "output_text")
                                       and isinstance(v.get("text"), str)]
                    event["omitted_parts"] = len(output) - len(event["output"])
            else:
                for field in ("namespace", "name", "arguments", "input"):
                    if isinstance(item.get(field), str):
                        event[field] = item[field]
            rows.append(event)
        entry = json.dumps({"request": number, "utc_ns": time.time_ns(),
                            "events": rows}, ensure_ascii=False).encode()
        self.size += len(entry)
        if self.size > 32 * 1024 * 1024:
            raise ValueError()
        path = run / "recordings" / str(generation) / ("tools-%d.json" % number)
        with path.open("xb") as out:
            out.write(entry)
            out.flush()
            os.fsync(out.fileno())


calls = Calls()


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
                or not permitted()
            ):
                return self.send_error(403)
            restrict_tools(request)
            data = json.dumps(request, ensure_ascii=False, allow_nan=False, separators=(",", ":")).encode()
            size = len(data)
            if size > 16 * 1024 * 1024:
                return self.send_error(413)
        except PermissionError:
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
            number = meter.tell()
        try:
            calls.save(request, number)
        except (OSError, ValueError, RecursionError, TypeError):
            # The reservation is spent. A missing private record must not
            # silently turn into an unobserved model request or a retry.
            os._exit(124)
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
        "/usr/bin/unshare", "--mount", "--pid", "--fork", "--kill-child=KILL",
        "/bin/sh", "-e", "sandbox.sh", *sys.argv[1:]
    ])
    while child.poll() is None:
        if not permitted():
            # Exit of the outer namespace init also kills all descendants.
            os._exit(124)
        time.sleep(0.02)
    sys.exit(0 if child.returncode == 0 else 1)
