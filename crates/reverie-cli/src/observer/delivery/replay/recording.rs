//! Opt-in private observations for a sealed run. The grant and its feedback
//! never depend on parsing a CLI message event. Raw pipes stay in memory.
use std::io::{self, Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::Stdio;

use cap_std::fs::{Dir, File, OpenOptions, OpenOptionsExt};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::super::harness::codex;
use super::{clock, isolation::Invocation, review::Snapshot};
use crate::files::{self, Location};

const MAX_LINE: usize = 4 * 1024 * 1024;
const MAX_EVENTS: usize = 32 * 1024 * 1024;

pub(super) struct Recording {
    generation: u64,
    dir: Dir,
    events: File,
    rx: UnixStream,
    partial: Vec<u8>,
    read: usize,
    visible: usize,
    unrecognized: usize,
    usage: Option<Value>,
    start_ms: u64,
    requests: usize,
}

fn save(dir: &Dir, name: &str, entry: &Value) -> io::Result<()> {
    if !files::create_new(dir, name.as_ref(), &serde_json::to_vec(entry)?)? {
        return Err(io::Error::other("recording_exists"));
    }
    Ok(())
}

impl Recording {
    pub fn start(
        root: &Location,
        invocation: &mut Invocation,
        generation: u64,
        at: u64,
        elapsed_ms: u64,
        requests: usize,
        spark: Option<u64>,
    ) -> io::Result<Self> {
        let records = files::child(&root.dir, "recordings".as_ref(), true)?;
        let dir = files::child(&records, generation.to_string().as_ref(), true)?;
        save(
            &dir,
            "input.json",
            &json!({
                "version":1, "generation":generation, "spark":spark,
                "virtual_utc":at,"utc":clock::unix_now()?,"elapsed_ms":elapsed_ms,
                "requests_before":requests,"stdin":invocation.input,
                "output_schema":spark.map(|_|codex::SCHEMA),
                "workspace":Snapshot::workspace(root)?,
            }),
        )?;
        let mut options = OpenOptions::new();
        options.create_new(true).write(true).mode(0o600);
        let events = dir.open_with("events.jsonl", &options)?;
        // Avoid a blocking read or a join on a writer that kept a pipe open.
        // One bounded batch per poll keeps the real lease and stop responsive.
        let (rx, tx) = UnixStream::pair()?;
        rx.set_nonblocking(true)?;
        invocation.command.stdout(Stdio::from(OwnedFd::from(tx)));
        Ok(Self {
            generation,
            dir,
            events,
            rx,
            partial: Vec::new(),
            read: 0,
            visible: 0,
            unrecognized: 0,
            usage: None,
            start_ms: elapsed_ms,
            requests,
        })
    }

    pub fn drain(&mut self, elapsed_ms: u64, done: bool) -> io::Result<()> {
        let mut data = [0; 16384];
        let mut batch = 0;
        while done || batch < 256 * 1024 {
            let size = match self.rx.read(&mut data) {
                Ok(0) => {
                    if !self.partial.is_empty() {
                        self.line(elapsed_ms)?;
                    }
                    return Ok(());
                }
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock && !done => return Ok(()),
                Err(_) => return Err(io::Error::other("recording_incomplete")),
            };
            batch += size;
            self.read += size;
            for piece in data[..size].split_inclusive(|b| *b == b'\n') {
                if self.read > MAX_EVENTS || self.partial.len() + piece.len() > MAX_LINE {
                    return Err(io::Error::other("recording_limit"));
                }
                self.partial.extend_from_slice(piece);
                if piece.ends_with(b"\n") {
                    self.line(elapsed_ms)?;
                }
            }
        }
        Ok(())
    }

    fn line(&mut self, elapsed_ms: u64) -> io::Result<()> {
        let row = serde_json::from_slice::<Value>(&self.partial)
            .map_err(|_| io::Error::other("invalid_recording_event"))?;
        self.partial.clear();
        if let Some(mut event) = project_event(&row) {
            if let Some(usage) = event.get("usage") {
                self.usage = Some(usage.clone());
            }
            self.visible += 1;
            event["sequence"] = self.visible.into();
            event["elapsed_ms"] = elapsed_ms.into();
            let mut data = serde_json::to_vec(&event)?;
            data.push(b'\n');
            self.events.write_all(&data)?;
        } else {
            self.unrecognized += 1;
        }
        Ok(())
    }

    pub fn finish(
        mut self,
        root: &Location,
        scratch: &TempDir,
        elapsed_ms: u64,
        requests: usize,
        started: bool,
        success: bool,
    ) -> io::Result<Value> {
        self.drain(elapsed_ms, true)?;
        self.events.sync_all()?;
        // The final message is distinct from commentary and tool activity.
        // A missing or oversized output never becomes a valid result.
        let answer = match Invocation::message(scratch, MAX_LINE) {
            Ok(s) => Some(s),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(_) => return Err(io::Error::other("unsafe_recording_output")),
        };
        let summary = json!({"generation":self.generation,
            "start_ms":self.start_ms,"end_ms":elapsed_ms,"utc":clock::unix_now()?,
            "requests":requests.checked_sub(self.requests).ok_or_else(||io::Error::other("invalid_meter"))?,
            "events":self.visible,"unrecorded_events":self.unrecognized,
            "process_started":started,"success":success,"has_reply":answer.is_some(),
            "usage":self.usage});
        save(
            &self.dir,
            "output.json",
            &json!({"summary":summary,
            "message":answer,"workspace":Snapshot::workspace(root)?}),
        )?;
        Ok(summary)
    }
}

// Select fields and check their types. Never copy an event object, arbitrary
// metadata, provider identifiers, private reasoning, stderr or error details.
fn project_event(row: &Value) -> Option<Value> {
    let kind = row.get("type")?.as_str()?;
    let mut event = json!({"type":kind});
    match kind {
        "turn.started" | "turn.failed" => (),
        "turn.completed" => {
            if let Some(usage) = row.get("usage").and_then(Value::as_object) {
                let mut counts = json!({});
                for key in [
                    "input_tokens",
                    "cached_input_tokens",
                    "cache_write_input_tokens",
                    "output_tokens",
                    "reasoning_output_tokens",
                    "total_tokens",
                ] {
                    if let Some(n) = usage.get(key).and_then(Value::as_u64) {
                        counts[key] = n.into();
                    }
                }
                if counts != json!({}) {
                    event["usage"] = counts;
                }
            }
        }
        "item.started" | "item.completed" | "item.updated" => {
            let item = row.get("item")?;
            let what = item.get("type")?.as_str()?;
            event["item"] = what.into();
            match what {
                "agent_message" => {
                    event["text"] = item.get("text")?.as_str()?.into();
                    if let Some(phase @ ("commentary" | "final_answer")) =
                        item.get("phase").and_then(Value::as_str)
                    {
                        event["phase"] = phase.into();
                    }
                }
                "command_execution" => {
                    event["command"] = item.get("command")?.as_str()?.into();
                    event["output"] = json!(item.get("aggregated_output").and_then(Value::as_str));
                    event["exit_code"] = json!(item.get("exit_code").and_then(Value::as_i64));
                }
                "file_change" => {
                    let mut changes = Vec::new();
                    for entry in item.get("changes")?.as_array()? {
                        let op = entry.get("kind")?.as_str()?;
                        if matches!(op, "add" | "update" | "delete") {
                            changes.push(json!({"kind":op,"path":entry.get("path")?.as_str()?}));
                        }
                    }
                    event["changes"] = changes.into();
                }
                _ => return None,
            }
            if let Some(status @ ("completed" | "in_progress" | "failed" | "declined")) =
                item.get("status").and_then(Value::as_str)
            {
                event["status"] = status.into();
            }
        }
        _ => return None,
    }
    Some(event)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_projection_excludes_reasoning_headers_and_unknown_variants() {
        for row in [
            json!({"type":"item.completed","item":{"type":"reasoning","text":"SECRET"}}),
            json!({"type":"error","message":"SECRET"}),
            json!({"type":"item.completed","item":{"type":"agent_message","text":{"private":"SECRET"}}}),
            json!({"type":"unexpected","metadata":{"cookie":"SECRET"}}),
        ] {
            assert!(project_event(&row).is_none());
        }
        let row = json!({"type":"item.completed","item":{"type":"command_execution","id":"SECRET",
            "command":"cat GUIDE.md","aggregated_output":"ok","exit_code":0,"status":"completed",
            "env":{"Authorization":"SECRET"}}});
        let event = project_event(&row).unwrap();
        assert!(!event.to_string().contains("SECRET"));
        assert_eq!(event["output"], "ok");
        assert_eq!(event["exit_code"], 0);
        let usage = project_event(&json!({"type":"turn.completed","usage":{"input_tokens":5,
            "output_tokens":-1,"reasoning":"SECRET","extra":42}}))
        .unwrap();
        assert_eq!(usage["usage"], json!({"input_tokens":5}));
    }
}
