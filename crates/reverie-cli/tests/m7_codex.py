"""Linux acceptance check with an explicitly chosen Codex package.

The CLI sees an empty private home and a loopback-only interface. The test
answers its calls on a local Unix socket. Never use a live account here.
"""
import contextlib
import hashlib
import http.client
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time

MODEL = "gpt-6.2-sol"
NOTE = "- [ ] Check my initial idea [[local]]\n"
OUTCOME = '{"outcome":"reflect","seconds":0}'
LINKED_IDS = ("return-test", "fresh-case", "order-check")


M9 = Path(__file__).resolve().parents[1]/"fixtures"/"m9-v1"


def synthetic_drafts(linked=False):
    if linked == "m9":
        return {name: f"---\nid: {name}\nkind: epistemic\n---\nWhat should I test for {name}?\n"
                for name in LINKED_IDS[:2]}
    if linked:
        return {name: f"---\nid: {name}\nkind: epistemic\n---\nWhat would change the conclusion about {name}?\n"
                for name in LINKED_IDS}
    # Exercise a full set of 128 phrases. The explicit link in NOTE is
    # the only intended trigger. No generated phrases come from the week.
    cards = {}
    for name in "local violet ochre jade cobalt coral lilac amber plum silver gold teal moss zinc ruby pearl".split():
        phrases = [f"{name} {word}" for word in "tile ring dot bead arc chip cube disk".split()]
        cards[name] = (f"---\nid: {name}\nkind: concept\naliases: {json.dumps(phrases)}\n"
                       f"---\nConsider the {name} samples.\n")
    return cards


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def checked(*args):
    out = subprocess.run([REVERIE, "replay", *args], env={"PATH": "/usr/bin:/bin"},
                         capture_output=True, check=True, timeout=15)
    return json.loads(out.stdout)


def frame(kind, **data):
    return f"event: {kind}\ndata: " + json.dumps({"type": kind, **data}) + "\n\n"


def reply(peer, index, linked):
    with peer.makefile("rb") as stream:
        assert stream.readline() == b"POST /v1/responses HTTP/1.1\r\n"
        headers = http.client.parse_headers(stream)
        assert "Authorization" not in headers and "Cookie" not in headers
        request = json.loads(stream.read(int(headers["Content-Length"])))
    body = response(request, index, linked)
    peer.sendall(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n"
                 b"Content-Length: %d\r\n\r\n" % len(body) + body)


def response(request, index, linked=False):
    assert request["model"] == MODEL and request["reasoning"]["effort"] == "medium"
    assert request["store"] is False
    for entry in request["input"]:
        if entry.get("type") == "additional_tools":
            assert all(t.get("name") != "collaboration" for t in entry["tools"])
    # Exercise Codex's actual local tools, including the nested sandbox.
    if linked == "m9" and index in (1, 2, 5):
        if index == 1:
            patch = "*** Begin Patch\n"
            drafts = {f"{key}.md": card for key, card in synthetic_drafts(linked).items()}
            drafts["sparks.json"] = (M9/"example.json").read_text()
            for name, card in drafts.items():
                patch += f"*** Add File: drafts/{name}\n"
                patch += "".join("+" + line + "\n" for line in card.splitlines())
            item = dict(type="custom_tool_call", call_id="test_call_one",
                        name="apply_patch", input=patch+"*** End Patch\n")
        else:
            cmd = "test ! -e /state.db && test ! -e /observations.json && /spark preview"
            if index == 5:
                data = next(c["text"] for m in request["input"] if m.get("role")=="user"
                            for c in m.get("content", []) if "spark_id" in c.get("text",""))
                envelope = json.loads(data.splitlines()[-1])
                assert "cue_visible" not in data
                ref = envelope["refs"][0]["ref_id"]
                assert ref.startswith("ref_") and ref[4:].isdigit()
                cmd = f"/spark inspect ref_0000000000000000000 && /spark inspect {ref}"
            item = dict(type="custom_tool_call", call_id=f"test_call_{index}", namespace="functions",
                        name="exec", input=f"text(await tools.exec_command({json.dumps({'cmd': cmd})}))")
    elif index == 1:
        cmd = ("set -eu; test ! -e /home; test ! -e /state.db; test ! -e /recordings; "
               "test ! -e \"$CODEX_HOME/auth.json\"; test ! -w /work; test ! -w released/past.md; "
               "test -z \"${OPENAI_API_KEY-}${CODEX_ACCESS_TOKEN-}\"; "
               "rg -q 'Notebook' GUIDE.md; printf '%s' '" + NOTE + "' > notes/idea.md; echo local-ok")
        item = dict(type="custom_tool_call", call_id="test_call_one", namespace="functions",
                    name="exec", input=f"text(await tools.exec_command({json.dumps({'cmd': cmd})}))")
    elif index == 2:
        patch = "*** Begin Patch\n"
        for name, card in synthetic_drafts(linked).items():
            patch += f"*** Add File: drafts/{name}.md\n"
            patch += "".join("+" + line + "\n" for line in card.splitlines())
        item = dict(type="custom_tool_call", call_id="test_call_two",
                    name="apply_patch", input=patch+"*** End Patch\n")
    else:
        answer = "Initialized locally." if index == 3 else OUTCOME
        item = dict(type="message", id=f"test_message_{index}", role="assistant", phase="final_answer",
                    content=[dict(type="output_text", text=answer, annotations=[])], status="completed")
    identifier = f"test_response_{index}"
    payload = frame("response.created", response=dict(id=identifier, model=MODEL, status="in_progress"))
    payload += frame("response.output_item.done", output_index=0, item=dict(
        type="reasoning", id="withheld", encrypted_content="withheld", summary=[]))
    payload += frame("response.output_item.done", output_index=0, item=item)
    payload += frame("response.completed", response=dict(id=identifier, model=MODEL, status="completed",
                     usage=dict(input_tokens=119, input_tokens_details=dict(cached_tokens=20),
                                output_tokens=4, total_tokens=123)))
    return payload.encode()


def fake_companion():
    assert not (Path.home()/".codex").exists()
    assert set(os.environ) <= {"PATH", "HOME", "LC_CTYPE"}
    source, dest = sys.stdin.buffer, sys.stdout.buffer
    dest.write(b"m7-v2\n")
    dest.flush()
    for index in range(1, 5):
        size = int.from_bytes(source.read(4), "big")
        assert 0 < size <= 16 * 1024 * 1024
        result = response(json.loads(source.read(size)), index)
        # Identical SSE framing with standard, missing and generic labels.
        dest.write([b"E", b"M", b"P", b"B"][index-1])
        for part in (result[:7], result[7:]):
            dest.write(len(part).to_bytes(4, "big") + part)
        dest.write(bytes(4))
        dest.flush()
    assert not source.read(1)


@contextlib.contextmanager
def responder(base, address, args, via_gateway):
    if not via_gateway:
        with socket.socket(socket.AF_UNIX) as sock:
            sock.bind(str(address))
            sock.listen()
            sock.settimeout(0.05)
            yield sock
        return
    script = Path(__file__).resolve()
    gateway = script.parents[1]/"examples/m7_gateway.py"
    companion = base/"synthetic-peer"
    companion.write_bytes(b"#!/usr/bin/python3 -ISB\n" + script.read_bytes())
    companion.chmod(0o500)
    cmd = ["/usr/bin/python3", "-ISB", "-Werror", gateway, *args,
           "--codex-chatgpt", companion, "--adapter-sha256", digest(companion)]
    env = {"HOME": str(base), "PATH": "/usr/bin:/bin"}
    with subprocess.Popen(cmd, cwd=base, env=env, stdin=subprocess.DEVNULL,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE) as server:
        try:
            assert server.stderr.readline().startswith(b"Gateway ready.")
            yield None
            out, err = server.communicate(timeout=5)
            assert not server.returncode and not out and not err, (out, err)
            assert not address.exists()
        finally:
            if server.poll() is None:
                server.kill()
                server.wait(timeout=5)


def test_with_local_cli(base, via_gateway, short=False, linked=False):
    study, address = base/"study", base/"mock.sock"
    run = study/"run"
    study.mkdir(mode=0o700)
    flags = ["--lexicon-128"] if via_gateway else []
    if short:
        flags.append("--short-phrases")
    name = "brief-short-128.md" if short else "brief-128.md" if via_gateway else "brief.md"
    if linked == "m9":
        flags, name = ["--sparks"], "brief.md"
    elif linked:
        flags, name = ["--linked-memory"], "brief-linked.md"
    info = checked("describe", *flags)
    sparks = 2 if linked == "m9" else 3 if linked else 1
    requests = 3 + sparks + (linked == "m9")
    materials = M9 if linked == "m9" else Path(__file__).resolve().parents[1]/"fixtures"/"m7-v1"
    brief = (materials/name).read_text()
    version = subprocess.check_output([CODEX, "--version"], cwd=base, stderr=subprocess.DEVNULL,
                                      env={"HOME": str(base), "PATH": "/usr/bin:/bin"}).decode().split()[-1]
    now = int(time.time())
    policy = dict(study=str(study), policy="m7-v1", model=MODEL, effort="medium",
                  provider_socket=str(address), executable=str(CODEX), cli_version=version,
                  executable_sha256=digest(CODEX), build_sha256=info["build_sha256"],
                  fixture_sha256=info["fixture_sha256"], max_requests=requests, authorized_from=now-60,
                  authorized_until=now+4000, delete_by=now+8000, authorize_codex=True,
                  authorize_workspace_writes=True, retain_private_timeline=True,
                  record_sessions=True, synthetic_mixed=not linked, reviewer="operator")
    text = "".join(f"{k} = {json.dumps(v)}\n" for k, v in policy.items())
    text += "[codex_helpers]\n"
    for k, name in [("bwrap", "codex-resources/bwrap"), ("rg", "codex-path/rg"),
                    ("code_mode_host", "bin/codex-code-mode-host")]:
        text += f'{k} = "{digest(PACKAGE/name)}"\n'
    agreement = study/"approval.toml"
    if linked:
        agreement.write_text(text.replace("synthetic_mixed = false", "synthetic_mixed = true"))
        bad = subprocess.run([REVERIE, "replay", "verify", "--study", study, "--approval", digest(agreement)],
                             capture_output=True, timeout=10)
        assert bad.returncode and b"invalid_experiment_approval" in bad.stderr
    agreement.write_text(text.replace('bwrap = "', 'bwrap = "0'))
    bad = subprocess.run([REVERIE, "replay", "verify", "--study", study, "--approval", digest(agreement)],
                         capture_output=True, timeout=10)
    assert bad.returncode and b"codex_helper_changed" in bad.stderr
    assert not (study/"consumed").exists()
    agreement.write_text(text)
    args = ["--study", study, "--approval", digest(agreement)]
    with responder(base, address, args, via_gateway) as sock:
        assert checked("verify", *args)["record_sessions"]
        n = 0
        start = time.monotonic()
        reviewed = stopped = False
        with subprocess.Popen([REVERIE, "replay", "supervise", *args], env={"PATH": "/usr/bin:/bin"},
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) as child:
            try:
                while child.poll() is None:
                    assert time.monotonic()-start < (600 if linked else 60)
                    if not reviewed and (run/"request-1.json").exists():
                        pins = json.loads((run/"request-1.json").read_text())
                        expected = {name: hashlib.sha256(card.encode()).hexdigest()
                                    for name, card in synthetic_drafts(linked).items()}
                        if linked == "m9":
                            preview = json.loads((run/"preview-1.json").read_text())
                            assert preview["valid"] and preview["passed_tests"] == 3
                            assert (run/"workspace/drafts/sparks.json").read_bytes() == (M9/"example.json").read_bytes()
                            expected["@sparks"] = preview["pin"]
                        else:
                            assert (run/"workspace/notes/idea.md").read_text() == NOTE
                        assert pins == expected
                        (run/"answer").write_text(json.dumps(pins))
                        (run/"answer").rename(run/"review-1.json")
                        reviewed = True
                    if not linked and not stopped and (run/"recordings/2/output.json").exists():
                        time.sleep(0.5)
                        (run/"STOP").touch()
                        stopped = True
                    if via_gateway:
                        n = (run/"requests").stat().st_size if (run/"requests").exists() else 0
                        time.sleep(0.05)
                        continue
                    try:
                        peer, _ = sock.accept()
                    except TimeoutError:
                        continue
                    with peer:
                        peer.settimeout(5)
                        n += 1
                        assert n <= requests
                        reply(peer, n, linked)
                stdout, stderr = child.communicate()
            finally:
                if child.poll() is None:
                    (run/"STOP").touch()
                    child.wait(timeout=10)
    if linked:
        assert not child.returncode and json.loads(stdout)["grants"] == sparks, (n, stderr)
    else:
        assert not stdout and b"operator_stop" in stderr and stopped, (n, stderr)
    assert n == requests and reviewed
    records = run/"recordings"
    for generation in range(1, sparks+2):
        folder = records/str(generation)
        assert all(not f.stat().st_mode & 0o077 for f in folder.iterdir())
        before, after = [json.loads((folder/file).read_text()) for file in ("input.json", "output.json")]
        assert before["generation"] == generation
        events = [json.loads(row) for row in (folder/"events.jsonl").read_text().splitlines()]
        assert any(e.get("text") == after["message"].strip() for e in events)
        assert all(e.get("item") != "reasoning" for e in events)
        counts = after["summary"]
        assert counts["requests"] == (3 if generation == 1 else 2 if linked == "m9" and generation == 3 else 1)
        assert counts["usage"]["input_tokens"] == 119 * counts["requests"]
        assert len(list(folder.glob("tools-*.json"))) == counts["requests"]
        frames = sorted(folder.glob("response-*.jsonl"))
        assert len(frames) == (counts["requests"] if via_gateway else 0)
        for path in frames:
            raw = path.read_text()
            assert all(key not in raw for key in ["withheld", "test_response_", "test_call_"])
            request, transport, item, done = map(json.loads, raw.splitlines())
            assert request["type"] == "request" and request["model"] == MODEL
            assert transport["type"] == "transport" and transport["http"] == 200
            assert transport["media"] == ["event_stream", "missing", "text", "binary"][request["number"]-1]
            assert request["effort"] == "medium" and request["utc_ns"] <= done["utc_ns"]
            assert done["type"] == "completed" and done["usage"]["total_tokens"] == 123
            if item["type"] == "message":
                assert item["text"] == [after["message"].strip()]
            else:
                assert item["type"] == "custom_tool_call" and item["name"] in ("apply_patch", "exec")
        if generation == 1:
            assert before["stdin"] == brief
            assert before["workspace"]["notes"] == {} and before["workspace"]["drafts"] == {}
            if linked == "m9":
                assert after["workspace"]["sparks"] == (M9/"example.json").read_text()
                assert any(e.get("exit_code") == 0 and "sample_only" in e["output"] for e in events), events
                continue
            assert after["workspace"]["notes"] == {"idea": NOTE}
            assert after["workspace"]["drafts"] == synthetic_drafts(linked)
            assert after["message"].strip() == "Initialized locally."
            assert any(e.get("exit_code") == 0 and "local-ok" in e["output"] for e in events)
            assert any(e.get("item") == "file_change" and e.get("status") == "completed" for e in events)
            calls = [e for path in sorted(folder.glob("tools-*.json"))
                     for e in json.loads(path.read_text())["events"]]
            assert [e["call"] for e in calls] == [1, 1, 2, 2], [e["type"] for e in calls]
            assert "local-ok" in str(calls[1]["output"]) and "apply_patch" == calls[2]["name"]
        else:
            envelope = (run/f"envelope-{generation}.json").read_text()
            if linked == "m9":
                assert before["stdin"].endswith(envelope)
                message = json.loads(envelope)["spark"]["messages"][0]
                assert message["inbox"]["since_last_spark"] == ("new" if generation == 3 else "no_prior_spark")
                assert "cue_visible" not in envelope
                if generation == 3:
                    assert any(e.get("exit_code") == 0 and "cue_visible" in e["output"]
                               and "unavailable" in e["output"] for e in events), events
                continue
            if linked:
                payload = json.loads(envelope)
                assert [card["lexicon_id"] for card in payload["cards"]] == [LINKED_IDS[generation-2]]
                assert payload["score"] == 0.8 and payload["refs"][0]["channel"] == "memory"
                assert "scored" not in envelope and "participant" not in envelope
                assert set(before["workspace"]["released"]) == set(("past","returns","applications","replication")[:generation])
                assert "three short research cards" not in before["stdin"]
            assert "128 distinct" not in before["stdin"]
            assert before["stdin"].endswith(envelope) and before["workspace"]["notes"] == {"idea": NOTE}
            assert after["message"].strip() == OUTCOME
    report = json.loads((run/"report.json").read_text())
    assert report["materials"] == info["materials"] == json.loads((run/"materials.json").read_text())
    assert len(report["recordings"]) == sparks+1 and "local-ok" not in str(report)
    assert report["decisions"]["accepted_feedback"] == sparks
    if linked == "m9":
        assert report["complete"] and not report["mixed"]
        assert [w["at"] for w in report["decisions"]["wakes"]] == [3600, 176400]
        assert report["sparks"]["events"][-1]["without_script"] is None
        assert report["sparks"]["tools"][-1]["result"]["cue_visible"] is False
        viewer = M9.parents[1]/"examples"/"m9_review.py"
        subprocess.run([sys.executable, "-ISB", "-Werror", viewer, run], check=True)
        page = (run/"review.html").read_text()
        assert "Evidence inspection" in page and "cue_visible" in page and "without_script" in page
        assert "<script" not in page and not (run/"review.html").stat().st_mode & 0o077
    elif linked:
        assert report["complete"] and not report["mixed"] and report["decisions"]["scheduled_scans"] == 10080
        assert [w["at"] for w in report["decisions"]["wakes"]] == [3600, 176400, 349200]
    assert report["decisions"]["wakes"][0]["receipt"]["completion"] == "reflect"
    status = checked("inspect", "--study", study)
    assert not status["uncertain"] and status["debits"] == sparks and status["receipts"] == sparks+1
    checked("dispose", "--study", study, "--stopped")
    assert not run.exists()
    route = "gateway" if via_gateway else "direct"
    print(f"Codex {version}, isolated local Responses fixture ({route}, {flags}), "
          f"{requests} requests, {sparks+1} starts, {sparks} spark(s), "
          "tool results, private snapshots, feedback and disposal passed.")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run with Python assertions enabled")
    os.umask(0o077)
    if sys.argv[1:] == ["--gateway"]:
        fake_companion()
    else:
        REVERIE, CODEX = [Path(p).resolve(strict=True) for p in sys.argv[1:3]]
        if sys.argv[3:] == ["--sparks"]:
            with tempfile.TemporaryDirectory() as directory:
                PACKAGE = CODEX.parent.parent
                test_with_local_cli(Path(directory), via_gateway=False, linked="m9")
            sys.exit(0)
        assert len(sys.argv) == 3
        PACKAGE = CODEX.parent.parent
        with tempfile.TemporaryDirectory() as directory:
            test_with_local_cli(Path(directory), via_gateway=False, linked=True)
        for via_gateway, short in [(False, False), (True, False), (True, True)]:
            with tempfile.TemporaryDirectory() as directory:
                test_with_local_cli(Path(directory), via_gateway, short)
