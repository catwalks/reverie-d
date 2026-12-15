pub mod common;

use common::*;
use serde_json::{Value, json};
use std::fs;
use std::process::Command;
use std::time::{Duration, Instant};
use tempfile::TempDir;

struct Fixture(TempDir);

impl Fixture {
    fn new() -> Self {
        let f = Self(tempfile::tempdir().unwrap());
        let status = Command::new("rustc")
            .args(["--edition=2024", "tests/fixtures/harness.rs", "-o"])
            .arg(f.program())
            .status()
            .unwrap();
        assert!(status.success());
        f
    }
    fn program(&self) -> std::path::PathBuf {
        self.0.path().join(Self::name())
    }

    fn name() -> &'static str {
        if cfg!(windows) {
            "adapter.exe"
        } else {
            "adapter"
        }
    }

    fn home(&self) -> (Home, Home) {
        let h = Home::actors();
        let work = Home::empty();
        let program = json!(self.program());
        let workspace = json!(work.0.path());
        h.write(
            POLICY,
            &format!(
                r#"{}
[harness]
workspace = {workspace}
interactive = {program}
codex = {program}
timeout_s = 15
model = "test-model"
effort = "medium"
"#,
                h.read(POLICY)
                    .replace("fake_writers = true", "fake_writers = false")
                    .replace("outbox = false", "outbox = true")
            ),
        );
        (h, work)
    }
}

fn wait(work: &Home, name: &str) {
    let start = Instant::now();
    while !work.path(name).exists() {
        assert!(start.elapsed() < Duration::from_secs(8), "missing {name}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn wrap(h: &Home, action: &str) -> Running {
    Running(
        h.command()
            .args(["wrap", "--", Fixture::name(), action])
            .spawn()
            .unwrap(),
    )
}

#[test]
fn fail_closed_modes_and_argument_boundaries() {
    let f = Fixture::new();
    let fake = Home::actors();
    let _fake = fake.daemon();
    for args in [&["codex"][..], &["wrap", "--", Fixture::name(), "launch"]] {
        assert!(fake.invoke(args, false).contains("harness_disabled"));
    }
    assert_eq!(fake.delivery()["generation"], 0);
    let (h, work) = f.home();
    let policy = h.read(POLICY);
    h.write(
        POLICY,
        &policy.replace("fake_writers = false", "fake_writers = true"),
    );
    h.error("invalid_consent");
    h.write(
        POLICY,
        &policy.replace(
            &json!(work.0.path()).to_string(),
            &json!(h.0.path()).to_string(),
        ),
    );
    assert!(h.invoke(&["codex"], false).contains("invalid_workspace"));
    h.write(POLICY, &policy);
    assert!(
        h.invoke(&["codex"], false)
            .contains("coordinator_unavailable")
    );
    let _daemon = h.daemon();
    assert!(
        h.invoke(&["wrap", "--", "unapproved"], false)
            .contains("command_not_approved")
    );
    assert!(
        h.invoke(&["fake", "interactive"], false)
            .contains("disabled")
    );
    assert!(
        h.invoke(&["fake", "subscriber", "--outcome", "explore"], false)
            .contains("disabled")
    );
    assert!(
        h.invoke(&["shadow"], false)
            .contains("observation_only_required")
    );
    assert_eq!(h.delivery()["generation"], 0);
    let output = h
        .command()
        .args([
            "wrap",
            "--",
            Fixture::name(),
            "args",
            "two words",
            "--flag",
            "$not_a_variable",
            "",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(23), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "interactive"
    );
    assert!(output.stderr.is_empty());
    assert_eq!(h.delivery()["generation"], 1);
    assert_eq!(h.delivery()["spent"], 0);
    assert!(h.delivery()["writer"].is_null());
    assert_eq!(
        serde_json::from_str::<Value>(&h.ok(&["codex"])).unwrap()["offer"],
        Value::Null
    );
    assert!(!work.path("launched").exists());
}

#[test]
fn lease_outlives_the_launcher_and_blocks_competing_sparks() {
    let f = Fixture::new();
    let (h, work) = f.home();
    // Only this test needs to span a full lease. Keep the normal renewal
    // window for other tests, especially the independent process timeout.
    let policy = h.read(POLICY);
    assert!(policy.contains("lease_s = 30"));
    h.write(POLICY, &policy.replace("lease_s = 30", "lease_s = 2"));
    let _daemon = h.daemon();
    let offer = h.delivery()["offer"]["offer_id"].to_string();
    let mut wrapper = wrap(&h, "launch");
    wait(&work, "running");
    std::thread::sleep(Duration::from_millis(2250));
    assert!(wrapper.0.try_wait().unwrap().is_none());
    assert_eq!(h.delivery()["writer"], "wrapped");
    assert!(
        h.invoke(&["codex", "--offer", &offer], false)
            .contains("busy")
    );
    assert!(
        h.invoke(&["wrap", "--", Fixture::name(), "hold"], false)
            .contains("busy")
    );
    assert!(!work.path("launched").exists());
    work.write("stop", "");
    assert!(wrapper.0.wait().unwrap().success());
    assert!(work.path("stopped").exists());
    assert!(h.delivery()["writer"].is_null());
    assert_eq!(h.delivery()["spent"], 0);
    assert!(
        h.invoke(&["codex", "--offer", &offer], false)
            .contains("stale_offer")
    );
}

#[test]
fn surviving_interactive_writer_after_daemon_restart_requires_reconciliation() {
    let f = Fixture::new();
    let (h, work) = f.home();
    let first = h.daemon();
    let mut wrapper = wrap(&h, "hold");
    wait(&work, "running");
    drop(first);
    let _next = h.daemon();
    assert_eq!(h.delivery()["uncertain"], true);
    assert!(
        h.invoke(&["wrap", "--", Fixture::name(), "hold"], false)
            .contains("uncertain")
    );
    assert!(wrapper.0.try_wait().unwrap().is_none());
    work.write("stop", "");
    assert!(!wrapper.0.wait().unwrap().success());
    assert!(work.path("stopped").exists());
    assert_eq!(h.delivery()["uncertain"], true);
    h.ok(&["reconcile", "1", "--stopped", "--release"]);
    h.ok(&["wrap", "--", Fixture::name(), "hold"]);
    assert_eq!(h.delivery()["generation"], 2);
}

#[test]
fn only_the_stopped_consumer_can_apply_its_choice() {
    let f = Fixture::new();
    for (choice, expected) in [
        ("reflect", 0.70),
        ("explore", 0.68),
        ("dismiss", 0.75),
        ("reach_out", 0.68),
        ("defer", 0.70),
    ] {
        let (h, work) = f.home();
        let seconds = if choice == "defer" { 300 } else { 0 };
        work.write(
            "choice",
            &json!({"outcome":choice,"seconds":seconds}).to_string(),
        );
        if choice == "defer" {
            h.write("notes/b.md", "[[jobs/resume]] CANARY");
        }
        if choice == "explore" {
            work.write("write", "");
            h.write(
                POLICY,
                &format!("{}\nworkspace_write = true", h.read(POLICY)),
            );
        }
        let daemon = h.daemon();
        let raw = h
            .command()
            .env("TEST_CREDENTIAL", "CANARY")
            .arg("codex")
            .output()
            .unwrap();
        assert!(raw.status.success() && raw.stderr.is_empty(), "{raw:?}");
        let reply: Value = serde_json::from_slice(&raw.stdout).unwrap();
        assert_eq!(
            reply["completion"],
            if seconds > 0 {
                json!({"defer":{"seconds":300}})
            } else {
                json!(choice)
            }
        );
        let view = h.delivery();
        assert_eq!(view["spent"], 1);
        assert!(view["writer"].is_null());
        assert!((view["threshold"].as_f64().unwrap() - expected).abs() < 0.0001);
        let shadow: Value = serde_json::from_str(&h.ok(&["shadow", "--issue", "--json"])).unwrap();
        assert_eq!(shadow["mode"], "harness");
        assert_eq!(shadow["grants"]["total"], 1);
        assert_eq!(shadow["disagreements"], json!([]));
        let events = h.read("sparks.jsonl");
        assert_eq!(events.matches("\"completed\"").count(), 1);
        for secret in [
            "CANARY",
            "lease_id",
            "Approved question?",
            "test-model",
            "proof_hash",
        ] {
            assert!(!events.contains(secret));
        }
        assert_eq!(
            h.path("outbox/reach_out.jsonl").exists(),
            choice == "reach_out"
        );
        assert!(!fs::read_dir(h.0.path()).unwrap().any(|d| {
            d.unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".codex-")
        }));
        if choice == "defer" {
            drop(daemon);
            let _restart = h.daemon();
            let status: Value = serde_json::from_str(&h.ok(&["status", "--json"])).unwrap();
            assert_eq!(status["last"]["candidates"][0]["reason"], "snoozed");
            assert!(status["delivery"]["offer"].is_object());
        }
    }
}

#[test]
fn bad_answers_or_nonzero_exit_fail_without_learning() {
    let f = Fixture::new();
    for choice in [
        r#"["explore",0]"#,
        r#"{"outcome":{"dismiss":null},"seconds":0}"#,
        r#"{"outcome":"explore","seconds":0,"seconds":0}"#,
        r#"{"outcome":"defer","seconds":31536001}"#,
        r#"{"outcome":"defer","seconds":0}"#,
        r#"{"outcome":"explore","seconds":2}"#,
        r#"{"outcome":"reflect","seconds":0,"body":"CANARY"}"#,
        r#"{"outcome":"reach_out","seconds":0}"#,
        "CANARY",
    ] {
        let (h, work) = f.home();
        work.write("choice", choice);
        if choice.contains("reach_out") {
            work.write("fail", "");
        }
        let _daemon = h.daemon();
        let error = h.invoke(&["codex"], false);
        assert!(error.contains("no_feedback"), "{error}");
        let view = h.delivery();
        assert_eq!(view["spent"], 1);
        assert_eq!(view["threshold"], 0.70);
        assert!(view["backoff_until"].as_u64().unwrap() > 0);
        assert!(!h.path("outbox/reach_out.jsonl").exists());
    }
}

#[test]
fn timed_out_spark_blocks_new_writers_until_checked() {
    let f = Fixture::new();
    let (h, work) = f.home();
    work.write("hold", "");
    h.write(
        POLICY,
        &h.read(POLICY).replace("timeout_s = 15", "timeout_s = 2"),
    );
    let _daemon = h.daemon();
    let mut spark = Running(h.command().arg("codex").spawn().unwrap());
    wait(&work, "running");
    assert_eq!(h.delivery()["writer"], "codex");
    assert!(
        h.invoke(&["wrap", "--", Fixture::name(), "hold"], false)
            .contains("busy")
    );
    assert!(!spark.0.wait().unwrap().success());
    assert_eq!(h.delivery()["uncertain"], true);
    assert_eq!(h.delivery()["spent"], 1);
    assert!(
        h.invoke(&["wrap", "--", Fixture::name(), "hold"], false)
            .contains("uncertain")
    );
    h.ok(&["reconcile", "1", "--stopped", "--no-feedback"]);
    assert_eq!(h.delivery()["threshold"], 0.7);
}

#[test]
fn shadow_counts_only_comparable_observations_and_never_writes() {
    let h = Home::pair();
    assert_eq!(
        serde_json::from_str::<Value>(&h.ok(&["shadow", "--json"])).unwrap()["polls"],
        0
    );
    let plain = h.read(POLICY).replace("grace_s = 30", "grace_s = 0");
    h.enable();
    h.ok(&["daemon", "--once"]);
    h.write(POLICY, &plain.replace("quiet = false", "quiet = true"));
    h.ok(&["daemon", "--once"]);
    h.write(POLICY, &plain);
    h.ok(&["daemon", "--once"]);
    let scan: Value = serde_json::from_str(&h.ok(&["daemon", "--once", "--json"])).unwrap();
    let now = scan["summary"]["clock"]["wall"].as_u64().unwrap();
    let before = snapshot(h.0.path());
    let result: Value = serde_json::from_str(&h.ok(&[
        "shadow",
        "--json",
        "--wake",
        &now.to_string(),
        "--wake",
        &now.to_string(),
        "--wake",
        &(now + 601).to_string(),
        "--window",
        "300",
    ]))
    .unwrap();
    assert_eq!(result["polls"], 2);
    assert_eq!(result["decisions"]["proposed"], 2);
    assert_eq!(result["routine_wakes"], 2);
    assert_eq!(result["wakes_without_poll"], 1);
    assert_eq!(result["wakes_near_proposal"], 1);
    assert_eq!(result["proposals_near_wake"], 2);
    assert_eq!(before, snapshot(h.0.path()));
}

#[cfg(unix)]
#[test]
fn lost_receipt_after_exit_retries_only_feedback() {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::{UnixListener, UnixStream};

    let f = Fixture::new();
    let (h, work) = f.home();
    work.write("choice", r#"{"outcome":"reach_out","seconds":0}"#);
    let _daemon = h.daemon();
    // Relay private frames in memory. Drop just the first committed receipt.
    let endpoint = h.path("reverie.sock");
    let backend = h.path("daemon.sock");
    fs::rename(&endpoint, &backend).unwrap();
    let listener = UnixListener::bind(endpoint).unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut client = Running(
        h.command()
            .arg("codex")
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut committed = None;
    let start = Instant::now();
    loop {
        assert!(start.elapsed() < Duration::from_secs(10));
        let (mut consumer, _) = match listener.accept() {
            Ok(c) => c,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(client.0.try_wait().unwrap().is_none());
                std::thread::sleep(Duration::from_millis(5));
                continue;
            }
            Err(e) => panic!("{e}"),
        };
        let mut req = String::new();
        BufReader::new(&consumer).read_line(&mut req).unwrap();
        let mut daemon = UnixStream::connect(&backend).unwrap();
        daemon.write_all(req.as_bytes()).unwrap();
        let mut response = String::new();
        BufReader::new(daemon).read_line(&mut response).unwrap();
        if let Some((prior, receipt)) = committed.take() {
            assert!(req == prior && response == receipt);
            consumer.write_all(response.as_bytes()).unwrap();
            break;
        }
        if serde_json::from_str::<Value>(&req).unwrap()["op"] == "feedback" {
            assert_eq!(
                serde_json::from_str::<Value>(&response).unwrap()["status"],
                "completed"
            );
            committed = Some((req, response));
        } else {
            consumer.write_all(response.as_bytes()).unwrap();
        }
    }
    assert!(client.0.wait().unwrap().success());
    let db = rusqlite::Connection::open(h.path("state.db")).unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM receipts", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        1
    );
    let view = h.delivery();
    assert_eq!(view["spent"], 1);
    assert_eq!(view["generation"], 1);
    assert!((view["threshold"].as_f64().unwrap() - 0.68).abs() < 0.0001);
    assert_eq!(h.read("outbox/reach_out.jsonl").lines().count(), 1);
    assert_eq!(h.read("sparks.jsonl").matches("\"completed\"").count(), 1);
}

#[test]
fn each_launch_capability_requires_its_own_path() {
    let f = Fixture::new();
    let (h, work) = f.home();
    let policy = h.read(POLICY);
    let omit = |key: &str| {
        policy
            .lines()
            .filter(|l| !l.starts_with(key))
            .collect::<Vec<_>>()
            .join("\n")
    };
    h.write(POLICY, &omit("codex = "));
    let interactive = h.daemon();
    assert!(h.delivery()["offer"].is_null());
    assert!(h.invoke(&["codex"], false).contains("harness_disabled"));
    drop(interactive);

    h.write(POLICY, &omit("interactive = "));
    let _spark = h.daemon();
    assert!(h.delivery()["offer"].is_object());
    assert!(
        h.invoke(&["wrap", "--", Fixture::name(), "hold"], false)
            .contains("harness_disabled")
    );
    assert_eq!(h.delivery()["generation"], 0);
    assert!(!work.path("running").exists());
}

#[cfg(unix)]
#[test]
fn losing_the_supervisor_does_not_free_its_childs_lease() {
    let f = Fixture::new();
    let (h, work) = f.home();
    let daemon = h.daemon();
    let wrapper = wrap(&h, "hold");
    wait(&work, "running");
    drop(wrapper);
    drop(daemon);
    let _restart = h.daemon();
    assert_eq!(h.delivery()["uncertain"], true);
    assert!(
        h.invoke(&["wrap", "--", Fixture::name(), "hold"], false)
            .contains("uncertain")
    );
    work.write("stop", "");
    wait(&work, "stopped");
    assert_eq!(h.delivery()["uncertain"], true);
}

#[cfg(unix)]
#[test]
fn confirmed_exec_failure_closes_the_lease_without_learning() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    let (h, _work) = f.home();
    fs::set_permissions(f.program(), fs::Permissions::from_mode(0o600)).unwrap();
    let first = h.daemon();
    assert!(
        h.invoke(&["wrap", "--", Fixture::name(), "hold"], false)
            .contains("launch_failed")
    );
    assert!(h.delivery()["writer"].is_null());
    drop(first);
    let _restart = h.daemon();
    assert!(h.invoke(&["codex"], false).contains("launch_failed"));
    let state = h.delivery();
    assert!(state["writer"].is_null());
    assert_eq!(state["spent"], 1);
    assert_eq!(state["threshold"], 0.70);
    assert!(state["backoff_until"].as_u64().unwrap() > 0);
}

#[test]
fn trial_requires_an_exact_offer_and_keeps_outreach_separate_from_interruption() {
    let f = Fixture::new();
    let (h, work) = f.home();
    h.write(
        POLICY,
        &(h.read(POLICY)
            + "\n[trial]\nretention_s=3600\nmax_events=64\nreview_every=1\nwindow_s=120\n"),
    );
    work.write("choice", r#"{"outcome":"reach_out","seconds":0}"#);
    let _daemon = h.daemon();
    let offer = h.delivery()["offer"]["offer_id"].to_string();
    assert!(h.invoke(&["codex"], false).contains("trial_requires_offer"));
    h.invoke(&["codex", "--offer", "999"], false);
    assert_eq!(h.delivery()["spent"], 0);
    h.ok(&["codex", "--offer", &offer]);
    let r: Value = serde_json::from_str(&h.ok(&["trial", "report", "--json"])).unwrap();
    assert_eq!(r["mode"], "harness");
    assert_eq!(r["grants"], 1);
    assert_eq!(r["spark"]["unrated"], 1);
    assert_eq!(r["spark"]["interruption_known"], 0);
    assert!(r["spark"]["interrupted_per_known"].is_null());
    assert!(h.read("outbox/reach_out.jsonl").contains("reach_out"));
}
