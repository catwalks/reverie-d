"""Build a private, offline HTML review beside a completed M9 recording."""
from datetime import datetime, timezone
from html import escape
import json
import os
from pathlib import Path
import sys
import time


def read(path):
    if path.is_symlink() or not path.is_file() or path.stat().st_nlink != 1:
        raise ValueError("expected a private regular file")
    return path.read_text(encoding="utf-8")


def pretty(value):
    return json.dumps(value, ensure_ascii=False, indent=2)


def block(value):
    raw = value if isinstance(value, str) else pretty(value)
    return "<pre>" + escape(raw) + "</pre>"


def fold(title, data):
    return f"<details><summary>{escape(title)}</summary>{block(data)}</details>"


def utc(seconds):
    return datetime.fromtimestamp(seconds, timezone.utc).strftime("%Y-%m-%d %H:%M UTC")


STYLE = """
*{box-sizing:border-box}body{background:#f4f3ed;color:#162d2d;font:16px/1.55 system-ui,sans-serif;margin:0}
main{max-width:1020px;margin:auto;padding:4vw 20px}h1,h2{font-family:Georgia,serif;font-weight:500;line-height:1.1}
h1{font-size:clamp(32px,6vw,58px);margin:.3em 0}h2{font-size:32px;margin:.4em 0}h3{margin:1.4em 0 .3em}
small,nav{font-size:13px;letter-spacing:.04em;color:#225c54}a{color:#075d55;text-underline-offset:4px}
nav{display:flex;flex-wrap:wrap;gap:20px;padding:20px 0}section{background:white;padding:clamp(16px,4vw,38px);margin:20px 0;border-radius:10px}
pre{padding:16px;background:#f7f7f4;color:#223838;font:14px/1.55 ui-monospace,monospace;white-space:pre-wrap;overflow-wrap:anywhere;max-height:55vh;overflow:auto}
.message pre{background:#e4f2eb;border-left:3px solid #237e68;max-height:none}
summary{cursor:pointer;font-weight:550;color:#185d54;padding:10px 0}details{border-top:1px solid #e4e8e2}
p{max-width:78ch}strong{color:#226254}
"""


def session(folder, report, record):
    number = record["generation"]
    path = folder / "recordings" / str(number)
    if path.is_symlink():
        raise ValueError("invalid session directory")
    before = json.loads(read(path / "input.json"))
    after = json.loads(read(path / "output.json"))
    wake = next((w for w in report["decisions"]["wakes"] if w["generation"] == number), None)
    label = wake["envelope"]["core"] if wake else "Setup"
    launched = "Confirmed start" if record["process_started"] else "Start unconfirmed"
    rows = [f'<section id="s{number}"><small>SESSION {number} · {utc(before["virtual_utc"])} · Virtual</small>',
            f'<h2>{escape(label)}</h2><p>{launched} · {record["requests"]} model requests · '
            f'{(record["end_ms"]-record["start_ms"])/1000:.2f} seconds</p>']
    if wake:
        envelope = wake["envelope"]
        if not before["stdin"].endswith(read(folder / f"envelope-{number}.json")):
            raise ValueError("recorded input and prepared envelope disagree")
        for msg in envelope["spark"]["messages"]:
            rows += ['<h3>Message delivered to the agent</h3><div class="message">',
                     block(msg["message"]), "</div>",
                     fold("Verified fields and reference", {"ref_id": msg["ref_id"], "inbox": msg["inbox"]})]
        rows.append(fold("Full envelope", envelope))
    else:
        rows.append(block(before["stdin"]))
    rows += [fold("Exact standard input", before["stdin"]), fold("Starting workspace and response schema", before)]
    calls = [t for t in report["sparks"]["tools"] if t["generation"] == number]
    for call in calls:
        if call["args"][0] == "inspect":
            rows += ["<h3>Evidence inspection</h3>", block(call)]
        else:
            rows.append(fold("Program validator and sample messages", call))
    rows += ["<h3>Visible response</h3>", block(after["message"])]
    files = after["workspace"]
    for key in ["sparks", "drafts", "notes"]:
        if files.get(key) == before["workspace"].get(key):
            continue
        if key == "sparks":
            rows += ["<h3>Contract and script draft</h3>", block(files.get(key))]
        else:
            rows.append(f"<h3>Changes in {key}</h3>")
            for name in sorted(set(files[key]) | set(before["workspace"][key])):
                if files[key].get(name) != before["workspace"][key].get(name):
                    rows += [f"<strong>{escape(name)}</strong>", block(files[key].get(name, "Removed"))]
    review = next((r for r in report["sessions"] if r["generation"] == number), None)
    rows.append(fold("Draft review and active revision", review))
    if wake:
        rows.append(fold("Receipt and next decision", wake))
    rows += [fold("Visible CLI events", read(path / "events.jsonl")), fold("Final workspace and usage", after)]
    for request in range(before["requests_before"]+1, before["requests_before"]+record["requests"]+1):
        tools = path / f"tools-{request}.json"
        response = path / f"response-{request}.jsonl"
        rows.append(fold(f"Request {request} · Visible tool calls and results",
                         json.loads(read(tools)) if tools.exists() else "Unavailable"))
        if response.exists():
            rows.append(fold(f"Request {request} · Verified response events", read(response)))
    return "".join(rows) + "</section>"


def build(folder):
    if any(p.is_symlink() or (p/".git").exists() for p in [folder, *folder.parents]):
        raise ValueError("use the original private study outside a repository")
    if folder.stat().st_mode & 0o077 or folder.stat().st_uid != os.getuid() or (folder/"recordings").is_symlink():
        raise ValueError("private run directory required")
    report = json.loads(read(folder/"report.json"))
    opts = report["settings"]
    if (report["materials"]["version"] != "m9-v1" or not opts["record_sessions"]
            or not report["complete"] or report["writer_active"] or (folder/"STOP").exists()
            or time.time() >= opts["delete_by"]):
        raise ValueError("expected a completed, authorized M9 recording")
    nav = "".join(f'<a href="#s{r["generation"]}">Session {r["generation"]}</a>' for r in report["recordings"])
    sessions = "".join(session(folder, report, r) for r in report["recordings"])
    page = f"""<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'">
<title>M9 · Private session review</title><style>{STYLE}</style><main>
<small>REVERIE-D &nbsp; / &nbsp; M9 &nbsp; / &nbsp; PRIVATE &nbsp; · &nbsp; Delete by {utc(opts['delete_by'])}</small>
<h1>What brought Codex back?</h1>
<p>{escape(opts['model'])} · {escape(opts['effort'])} effort · {opts['requests']} requests ·
{report['decisions']['grants']} grants · {report['decisions']['accepted_feedback']} accepted outcomes</p>
<p>Setup requested the cards, messages and program. The transfer session explicitly requested inspection.
Follow-up edits were optional. This view contains visible study inputs and actions only.</p>
<nav>{nav}<a href="#evidence">Trigger and accounting</a></nav>{sessions}
<section id="evidence"><h2>What changed the decision?</h2>
<p>Compare the selected cards against the same observations and prior feedback with the script disabled.
An empty result means silence. No second model session was run for this comparison.</p>
{block(report['sparks']['events'])}{fold('Ledger',report['accounting'])}
{fold('Run conditions',opts)}{fold('Materials',report['materials'])}</section></main></html>"""
    with (folder/"review.html").open("x", encoding="utf-8") as f:
        f.write(page)


if __name__ == "__main__":
    os.umask(0o077)
    if len(sys.argv) != 2:
        sys.exit("usage: m9_review.py /absolute/path/to/study/run")
    build(Path(sys.argv[1]).absolute())
