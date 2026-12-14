pub mod common;

use std::fs;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::Barrier;

use common::*;
use serde_json::Value;

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        self.0.wait().unwrap();
    }
}

impl Home {
    fn actors() -> Self {
        let h = Home::pair();
        h.write(
            "notes/b.md",
            &format!("{RESUME} CANARY https://example.invalid/private"),
        );
        h.enable();
        h
    }

    fn enable(&self) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(self.0.path(), fs::Permissions::from_mode(0o700)).unwrap();
        }
        self.write(
            POLICY,
            &self
                .read(POLICY)
                .replace("grace_s = 30", "grace_s = 0")
                .replace("fake_writers = false", "fake_writers = true")
                .replace("hook_delay_s = 10", "hook_delay_s = 0")
                .replace("cooldown_s = 300", "cooldown_s = 0"),
        );
    }

    fn command(&self) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_reverie"));
        c.env("REVERIE_HOME", self.0.path());
        c
    }

    fn start(&self, args: &[&str]) -> Running {
        let mut running = Running(
            self.command()
                .args(args)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let mut first = String::new();
        BufReader::new(running.0.stdout.as_mut().unwrap())
            .read_line(&mut first)
            .unwrap();
        assert!(
            !first.contains(MARKER) && !first.contains("lease_id") && !first.is_empty(),
            "{first}"
        );
        running
    }

    fn daemon(&self) -> Running {
        self.start(&["daemon", "--json"])
    }
    fn delivery(&self) -> Value {
        let s = self.ok(&["status", "--json"]);
        assert!(!s.contains("lease_id") && !s.contains("card_text") && !s.contains("proof_hash"));
        serde_json::from_str::<Value>(&s).unwrap()["delivery"].clone()
    }
    fn offer(&self) -> String {
        let s = self.ok(&["fake", "offer"]);
        let offer = &serde_json::from_str::<Value>(&s).unwrap()["offer"];
        assert_eq!(offer.as_object().unwrap().len(), 2);
        assert_eq!(
            *offer,
            serde_json::from_str::<Value>(&self.read("inbox/offer.json")).unwrap()
        );
        offer["offer_id"].to_string()
    }
}

#[test]
fn competing_processes_and_late_hook_can_only_have_one_writer() {
    let h = Home::actors();
    let _daemon = h.daemon();
    let offer = h.offer();
    let barrier = Barrier::new(5);
    let results = std::thread::scope(|s| {
        let jobs = ["subscriber", "subscriber", "inbox", "interactive", "hook"].map(|role| {
            let (h, offer, barrier) = (&h, offer.as_str(), &barrier);
            s.spawn(move || {
                let mut cmd = h.command();
                cmd.args(["fake", role, "--disconnect"]);
                if role != "interactive" {
                    cmd.args(["--offer", offer]);
                }
                barrier.wait();
                cmd.output().unwrap()
            })
        });
        jobs.map(|j| j.join().unwrap())
    });
    assert_eq!(
        results.iter().filter(|r| r.status.success()).count(),
        1,
        "{results:?}"
    );
    for r in &results {
        let printed = String::from_utf8_lossy(&r.stdout);
        assert!(!printed.contains("lease_id") && !printed.contains(MARKER));
        if !r.status.success() {
            assert!(printed.is_empty());
            let e = String::from_utf8_lossy(&r.stderr);
            assert!(e.contains("uncertain") || e.contains("busy"), "{e}");
        }
    }
    let s = h.delivery();
    assert_eq!(s["generation"], 1);
    assert_eq!(s["uncertain"], true);
    assert_eq!(s["spent"], u64::from(s["writer"] != "interactive"));
    assert!(!h.path("inbox/offer.json").exists());
    assert!(
        h.invoke(
            &["fake", "hook", "--offer", &offer, "--outcome", "reflect"],
            false
        )
        .contains("uncertain")
    );
    assert!(h.invoke(&["fake", "manual"], false).contains("uncertain"));
    assert_eq!(
        h.read("sparks.jsonl")
            .matches(r#""transition":"granted""#)
            .count(),
        1
    );
}

#[test]
fn daemon_restart_does_not_replace_a_surviving_client() {
    let h = Home::actors();
    let first = h.daemon();
    let mut client = h.start(&["fake", "subscriber", "--hold", "60", "--outcome", "explore"]);
    assert_eq!(h.delivery()["writer"], "subscriber");
    drop(first);
    assert_eq!(h.delivery()["uncertain"], true);
    let _second = h.daemon();
    assert!(client.0.try_wait().unwrap().is_none());
    assert!(
        h.invoke(&["fake", "interactive"], false)
            .contains("uncertain")
    );
    assert!(
        h.invoke(&["reconcile", "1", "--stopped", "--release"], false)
            .contains("invalid_outcome")
    );
    drop(client);
    h.ok(&["reconcile", "1", "--stopped", "--no-feedback"]);
    let status = h.delivery();
    assert_eq!(status["writer"], Value::Null);
    assert_eq!(status["threshold"], 0.7);
    assert_eq!(status["spent"], 1);
    assert!(status["backoff_until"].as_u64().unwrap() > 0);
    h.ok(&["fake", "interactive", "--retry"]);
    assert_eq!(h.delivery()["generation"], 2);
}

#[test]
fn offer_is_rechecked_against_current_notes_approval_gate_and_sentinel() {
    for case in [
        "task",
        "revision",
        "withdraw",
        "pause",
        "cap",
        "quiet",
        "sentinel",
        "interactive",
        "manual",
    ] {
        let h = Home::actors();
        let _daemon = h.daemon();
        let offer = h.offer();
        match case {
            "task" => h.write("notes/a.md", &TASK.replace("[ ]", "[x]")),
            "revision" => h.approve("jobs/resume", &format!("{RESUME_CARD}\nnew approved body")),
            "withdraw" => {
                let mut pins: toml::Table = toml::from_str(&h.read(PINS)).unwrap();
                pins["approved"]
                    .as_table_mut()
                    .unwrap()
                    .remove("loops/backup");
                h.write(PINS, &toml::to_string(&pins).unwrap());
            }
            "pause" => {
                h.ok(&["pause"]);
                h.ok(&["resume"]);
            }
            "cap" => h.write(
                POLICY,
                &h.read(POLICY).replace("# daily_limit", "daily_limit"),
            ),
            "quiet" => h.write(
                POLICY,
                &h.read(POLICY).replace("quiet = false", "quiet = true"),
            ),
            "sentinel" => h.write("PAUSED", ""),
            role => {
                h.ok(&["fake", role]);
            }
        }
        let err = h.invoke(
            &[
                "fake",
                "subscriber",
                "--offer",
                &offer,
                "--outcome",
                "reflect",
            ],
            false,
        );
        assert!(err.contains("stale_offer"), "{case} {err}");
        assert_eq!(h.delivery()["spent"], 0, "{case}");
        assert!(!h.path("inbox/offer.json").exists());
    }
}

#[test]
fn migrate_observer_retry_outcome_and_repair_views_on_restart() {
    let h = Home::pair();
    let m3 = h
        .read(POLICY)
        .split("[delivery]")
        .next()
        .unwrap()
        .to_owned();
    let policy = h.read(POLICY);
    h.write(POLICY, &m3);
    let cycle: Value = serde_json::from_str(&h.ok(&["daemon", "--once", "--json"])).unwrap();
    assert_eq!(cycle["mode"], "observation_only");
    assert!(h.delivery().is_null());
    assert!(!h.path("inbox").exists());
    h.write(POLICY, &policy.replace("outbox = false", "outbox = true"));
    h.enable();
    let first = h.daemon();
    let offer = h.offer();
    h.write("inbox/offer.json", "{");
    assert!(
        h.invoke(&["fake", "inbox", "--outcome", "reflect"], false)
            .contains("no_offer")
    );
    drop(first);
    let second = h.daemon();
    assert_eq!(h.offer(), offer);
    let reply = h.ok(&["fake", "inbox", "--outcome", "reach_out", "--retry"]);
    let messages: Vec<Value> = reply
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(messages.len(), 3);
    assert_eq!(messages[1], messages[2]);
    assert!(!reply.contains("lease_id") && !reply.contains("context"));
    let envelope = &messages[0]["envelope"];
    assert_eq!(envelope["core"], "loops/backup");
    assert_eq!(envelope["cards"].as_array().unwrap().len(), 2);
    assert_eq!(envelope["refs"].as_array().unwrap().len(), 2);
    assert_eq!(
        envelope["refs"][0]["ref_id"],
        cycle["evidence"][0]["origin"]
    );
    let s = h.delivery();
    assert_eq!(s["spent"], 1);
    assert!((s["threshold"].as_f64().unwrap() - 0.68).abs() < 0.0001);
    let audit = h.read("sparks.jsonl");
    let outbox = h.read("outbox/reach_out.jsonl");
    assert_eq!(outbox.lines().count(), 1);
    assert!(audit.ends_with(&outbox));
    drop(second);
    h.write("sparks.jsonl", "partial");
    fs::remove_file(h.path("outbox/reach_out.jsonl")).unwrap();
    let _third = h.daemon();
    assert_eq!(h.read("sparks.jsonl"), audit);
    assert_eq!(h.read("outbox/reach_out.jsonl"), outbox);
    assert!(h.delivery()["offer"].is_null());
    assert_eq!(h.delivery()["spent"], 1);
}

#[test]
fn deferral_snoozes_only_the_named_issue_and_preview_stays_independent() {
    let h = Home::actors();
    h.write(
        "notes/b.md",
        "[[jobs/resume]] CANARY https://example.invalid/private",
    );
    let preview = h.json();
    let daemon = h.daemon();
    h.invoke(&["fake", "subscriber", "--outcome", "defer"], false);
    assert_eq!(h.delivery()["spent"], 0);
    let reply = h.ok(&[
        "fake",
        "subscriber",
        "--outcome",
        "defer",
        "--snooze",
        "300",
        "--retry",
    ]);
    assert!(!reply.contains("example.invalid"));
    drop(daemon);
    let _daemon = h.daemon();
    let status: Value = serde_json::from_str(&h.ok(&["status", "--json"])).unwrap();
    assert_eq!(status["delivery"]["threshold"], 0.7);
    assert_eq!(status["last"]["candidates"][0]["reason"], "snoozed");
    assert_eq!(status["delivery"]["spent"], 1);
    let offer = h.offer();
    let other = h.ok(&["fake", "hook", "--offer", &offer, "--outcome", "reflect"]);
    assert_eq!(
        serde_json::from_str::<Value>(other.lines().next().unwrap()).unwrap()["envelope"]["core"],
        "jobs/resume"
    );
    assert_eq!(h.delivery()["spent"], 2);
    assert_eq!(preview, h.json());
    assert!(!h.path("outbox/reach_out.jsonl").exists());
}

#[cfg(unix)]
#[test]
fn feedback_needs_private_context_and_retry_survives_restart() {
    use serde_json::json;
    use std::{
        io::Write,
        os::unix::{fs::PermissionsExt, net::UnixStream},
    };
    let h = Home::actors();
    let first = h.daemon();
    let sock = h.path("reverie.sock");
    assert_eq!(
        fs::metadata(&sock).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let mut stream = UnixStream::connect(sock).unwrap();
    writeln!(
        stream,
        "{}",
        json!({"op":"claim","offer_id":h.offer().parse::<u64>().unwrap(),"writer":"subscriber"})
    )
    .unwrap();
    let raw = BufReader::new(stream).lines().next().unwrap().unwrap();
    let grant: Value = serde_json::from_str(&raw).unwrap();
    let proof = &grant["context"];
    let spark = grant["envelope"]["spark_id"].to_string();
    let lease = proof["lease_id"].as_str().unwrap();
    assert_eq!(lease.len(), 32);
    assert!(!grant["envelope"].to_string().contains(lease));
    let submit = |context: &Value, outcome: &str, ok: bool| {
        let mut child = h
            .command()
            .args(["feedback", &spark, "--outcome", outcome])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        serde_json::to_writer(child.stdin.take().unwrap(), context).unwrap();
        let result = child.wait_with_output().unwrap();
        assert_eq!(result.status.success(), ok);
        let out = String::from_utf8(result.stdout).unwrap();
        let err = String::from_utf8(result.stderr).unwrap();
        assert!(!out.contains(lease) && !err.contains(lease));
        if ok { out } else { err }
    };
    let mut forged = proof.clone();
    forged["owner"] = json!("another");
    assert!(submit(&forged, "dismiss", false).contains("stale_lease"));
    let receipt = submit(proof, "reach_out", true);
    drop(first);
    let _second = h.daemon();
    assert_eq!(submit(proof, "reach_out", true), receipt);
    assert!(submit(proof, "dismiss", false).contains("conflicting_feedback"));
    assert!(!h.path("outbox/reach_out.jsonl").exists());
    assert!(!h.read("sparks.jsonl").contains(lease));
    assert!(
        !fs::read(h.path("state.db"))
            .unwrap()
            .windows(lease.len())
            .any(|w| w == lease.as_bytes())
    );
}

#[test]
fn export_fault_leaves_receipt_durable_and_retryable() {
    let h = Home::actors();
    let _daemon = h.daemon();
    fs::remove_file(h.path("sparks.jsonl")).unwrap();
    fs::create_dir(h.path("sparks.jsonl")).unwrap();
    h.ok(&["fake", "subscriber", "--outcome", "explore", "--retry"]);
    let s = h.delivery();
    assert_eq!(s["spent"], 1);
    assert_eq!(s["exports_pending"], true);
    assert!(s["writer"].is_null());
    fs::remove_dir(h.path("sparks.jsonl")).unwrap();
    h.ok(&["fake", "offer"]);
    assert_eq!(h.delivery()["exports_pending"], false);
    assert_eq!(
        h.read("sparks.jsonl")
            .matches(r#""transition":"completed""#)
            .count(),
        1
    );
}

#[test]
fn invalid_zone_and_inconsistent_deadlines_fail_closed() {
    let h = Home::actors();
    let policy = h.read(POLICY);
    for (before, after) in [
        ("UTC", "Invalid/Zone"),
        ("lease_s = 30", "lease_s = 0"),
        ("hook_delay_s = 0", "hook_delay_s = 60"),
        ("queue_s = 300", "queue_s = 20"),
    ] {
        h.write(POLICY, &policy.replace(before, after));
        assert!(
            h.invoke(&["daemon", "--once"], false)
                .contains("invalid_consent")
        );
        assert!(!h.path("state.db").exists());
    }
}

#[test]
fn subsecond_renewals_keep_a_one_second_lease_alive() {
    let h = Home::actors();
    h.write(
        POLICY,
        &h.read(POLICY).replace("lease_s = 30", "lease_s = 1"),
    );
    let _daemon = h.daemon();
    h.ok(&["fake", "subscriber", "--hold", "2", "--outcome", "reflect"]);
    let status = h.delivery();
    assert_eq!(status["spent"], 1);
    assert!(status["writer"].is_null());
    assert!(h.read("sparks.jsonl").contains("renewed"));
}

#[test]
fn lost_client_times_out_without_a_poll_and_still_blocks_new_writers() {
    let h = Home::actors();
    h.write(
        POLICY,
        &h.read(POLICY).replace("lease_s = 30", "lease_s = 1"),
    );
    let _daemon = h.daemon();
    let client = h.start(&["fake", "manual", "--hold", "30"]);
    drop(client);
    let start = std::time::Instant::now();
    while h.delivery()["uncertain"] != true {
        assert!(start.elapsed() < std::time::Duration::from_secs(5));
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
    assert!(
        h.invoke(&["fake", "interactive"], false)
            .contains("uncertain")
    );
    h.ok(&["reconcile", "1", "--stopped", "--release"]);
    h.ok(&["fake", "interactive"]);
    assert_eq!(h.delivery()["spent"], 0);
}
