pub mod common;

use std::fs;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use common::*;
use rusqlite::Connection;
use serde_json::Value;

impl Home {
    fn tune(&self, field: &str, n: u64) {
        let mut policy: toml::Table = toml::from_str(&self.read(POLICY)).unwrap();
        policy["observation"]
            .as_table_mut()
            .unwrap()
            .insert(field.into(), (n as i64).into());
        self.write(POLICY, &toml::to_string(&policy).unwrap());
    }

    fn once(&self) -> Value {
        serde_json::from_str(&self.ok(&["daemon", "--once", "--json"])).unwrap()
    }

    fn status(&self) -> Value {
        let before = snapshot(self.0.path());
        let result = serde_json::from_str(&self.ok(&["status", "--json"])).unwrap();
        assert_eq!(before, snapshot(self.0.path()));
        result
    }

    fn db(&self) -> Connection {
        Connection::open(self.path("state.db")).unwrap()
    }
}

#[test]
fn read_only_status_and_restarts_reproduce_committed_state() {
    let h = Home::pair();
    let s = h.status();
    assert_eq!(s["state"], "unobserved");
    assert!(!h.path("state.db").exists());
    let startup = h.once();
    assert_eq!(startup["summary"]["decision"], "resume_grace");
    assert_eq!(h.status()["last"], startup);
    h.tune("grace_s", 0);
    assert_eq!(h.status()["state"], "needs_scan");
    let first = h.once();
    assert_eq!(first["mode"], "observation_only");
    assert_eq!(first["summary"]["decision"], "proposed");
    assert_eq!(first["summary"]["rejected"], 2);
    assert_eq!(first["summary"]["rejection_reasons"]["below_threshold"], 2);
    assert_eq!(first["candidates"][0]["reason"], "proposed");
    assert_eq!(first["candidates"][1]["reason"], "below_threshold");
    h.write("notes/CANARY.md", TASK);
    let next = h.once();
    assert_eq!(next["summary"]["counts"]["duplicates"], 1);
    assert_eq!(next["summary"]["activity"]["first_seen"], 0);
    assert_eq!(next["summary"]["activity"]["replayed"], 2);
    assert_eq!(next["evidence"], first["evidence"]);
    let status = h.status();
    assert_eq!(status["last"], next);
    assert_eq!(status["running"], false);
    assert_eq!(status["recent"][0], first["summary"]);
    assert_eq!(status["recent"][1], startup["summary"]);
    let text = h.ok(&["status"]);
    assert!(
        text.contains("proposed")
            && text.contains("below_threshold")
            && text.contains("resume_grace")
    );
    assert!(!text.contains("Approved question"));
    h.ok(&["dry-run", "--json"]);
    assert_eq!(h.status(), status);
}

#[test]
fn deletion_checked_tasks_and_revocation_clear_support() {
    let h = Home::pair();
    h.tune("grace_s", 0);
    let initial = h.once();
    h.write("notes/a.md", &TASK.replace("[ ]", "[x]"));
    assert_eq!(h.once()["summary"]["decision"], "below_threshold");
    h.write("notes/a.md", TASK);
    fs::remove_file(h.path("notes/b.md")).unwrap();
    let deleted = h.once();
    assert_eq!(deleted["summary"]["activity"]["removed"], 1);
    assert_eq!(deleted["evidence"][0], initial["evidence"][0]);
    assert!(deleted["activations"].get("jobs/resume").is_none());
    h.write("notes/renamed.md", RESUME);
    assert_eq!(h.once()["evidence"], initial["evidence"]);
    let pins = h.read(PINS);
    h.write(
        PINS,
        &pins
            .lines()
            .filter(|l| !l.contains("jobs/resume"))
            .collect::<Vec<_>>()
            .join("\n"),
    );
    assert!(h.status()["last"].is_null());
    let revoked = h.once();
    assert!(!revoked.to_string().contains("jobs/resume"));
    assert_eq!(revoked["summary"]["counts"]["inactive_edges"], 1);
    h.write(PINS, &pins);
    assert_eq!(h.once()["evidence"], initial["evidence"]);
    h.roots("[]");
    assert_eq!(h.status()["state"], "needs_scan");
    let quiet = h.once();
    assert_eq!(quiet["summary"]["decision"], "no_memory_files");
    for table in ["origins", "evidence", "activations"] {
        let count: i64 = h
            .db()
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }
    assert!(!h.status().to_string().contains("loops/backup"));
}

#[test]
fn invalid_policy_or_incomplete_scan_cannot_replace_committed_evidence() {
    let h = Home::pair();
    let committed = h.once();
    let db = h.path("state.db");
    let before = fs::read(&db).unwrap();
    let policy = h.read(POLICY);
    for field in [
        "interval_s",
        "max_decisions",
        "sample_size",
        "max_traces",
        "retention_s",
    ] {
        h.tune(field, 0);
        assert!(
            h.invoke(&["daemon", "--once"], false)
                .contains("invalid_consent")
        );
        h.write(POLICY, &policy);
    }
    h.write(
        POLICY,
        &policy.replace("max_fragments = 2048", "max_fragments = 1"),
    );
    assert!(
        h.invoke(&["daemon", "--once"], false)
            .contains("incomplete_scan")
    );
    h.write(POLICY, &policy);
    fs::write(h.path("notes/b.md"), [0xff]).unwrap();
    assert!(
        h.invoke(&["daemon", "--once"], false)
            .contains("incomplete_scan")
    );
    assert_eq!(h.status()["last"], committed);
    h.write("lexicon/jobs/resume.md", "CANARY");
    for args in [&["status"][..], &["daemon", "--once"]] {
        assert!(h.invoke(args, false).contains("invalid_approved_snapshot"));
    }
    assert_eq!(before, fs::read(db).unwrap());
}

#[test]
fn database_and_output_exclude_prose_paths_and_unapproved_payloads() {
    let h = Home::pair();
    h.tune("grace_s", 0);
    h.write(
        "notes/CANARY.md",
        "CANARY [[jobs/resume]] https://CANARY.invalid/foo\n\n- [ ] CANARY nightly backup",
    );
    h.approve(
        "jobs/resume",
        &RESUME_CARD.replace("Approved explanation.", "CANARY reviewed body."),
    );
    let cycle = h.once();
    assert!(cycle["summary"]["proposed_score"].is_number());
    h.ok(&["status"]);
    h.status();
    let bytes = fs::read(h.path("state.db")).unwrap();
    for marker in [
        "CANARY",
        "nightly backup",
        "Approved question",
        "scheduler lost",
        "notes/",
    ] {
        assert!(!bytes.windows(marker.len()).any(|b| b == marker.as_bytes()));
    }
    for name in ["inbox", "outbox", "sparks.jsonl", "reverie.sock", "logs"] {
        assert!(!h.path(name).exists());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for name in ["state.db", "leases/active.lock"] {
            assert_eq!(
                h.path(name).metadata().unwrap().permissions().mode() & 0o077,
                0
            );
        }
    }
}

#[test]
fn retention_and_sampling_apply_across_real_restarts() {
    let h = Home::pair();
    h.tune("sample_size", 1);
    h.tune("max_decisions", 2);
    assert_eq!(h.once()["summary"]["activity"]["pending"], 1);
    assert_eq!(h.once()["summary"]["traces"], 2);
    h.tune("max_traces", 1);
    let pruned = h.once();
    assert_eq!(pruned["summary"]["activity"]["pruned"], 1);
    assert_eq!(h.status()["recent"].as_array().unwrap().len(), 1);
    h.tune("retention_s", 1);
    std::thread::sleep(std::time::Duration::from_millis(1050));
    assert_eq!(h.status()["state"], "needs_scan");
    let expired = h.once();
    assert_eq!(expired["summary"]["activity"]["expired"], 2);
    assert_eq!(expired["summary"]["traces"], 0);
    assert_eq!(
        h.db()
            .query_row("SELECT count(*) FROM decisions", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
    h.tune("retention_s", 86400);
    assert_eq!(h.once()["summary"]["traces"], 0);
}

#[test]
fn daemon_lock_excludes_a_second_writer_and_recovers_after_exit() {
    struct Observer(std::process::Child);
    impl Drop for Observer {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    let h = Home::pair();
    h.tune("interval_s", 1);
    h.tune("grace_s", 0);
    let mut child = Observer(
        Command::new(env!("CARGO_BIN_EXE_reverie"))
            .env("REVERIE_HOME", h.0.path())
            .args(["daemon", "--json"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut lines = BufReader::new(child.0.stdout.take().unwrap()).lines();
    let mut read = || {
        let raw = lines.next().unwrap().unwrap();
        assert!(!raw.contains(MARKER));
        serde_json::from_str::<Value>(&raw).unwrap()
    };
    let first = read();
    assert_eq!(first["summary"]["decision"], "proposed");
    assert!(
        h.invoke(&["daemon", "--once"], false)
            .contains("daemon_already_running")
    );
    let status: Value = serde_json::from_str(&h.ok(&["status", "--json"])).unwrap();
    assert_eq!(status["running"], true);
    assert_eq!(status["last"]["evidence"], first["evidence"]);
    // This policy change must be honored without restarting the observer.
    h.write("PAUSED", "CANARY");
    let mut next = read();
    if next["summary"]["decision"] != "paused" {
        next = read();
    }
    assert_eq!(next["summary"]["decision"], "paused");
    assert_eq!(next["evidence"], first["evidence"]);
    assert!(next["activations"]["jobs/resume"].as_f64().unwrap() < 0.65);
    drop(child);
    assert_eq!(h.status()["running"], false);
    assert_eq!(h.once()["evidence"], first["evidence"]);
}

#[test]
fn failed_writes_roll_back_all_tables_and_do_not_leak_database_errors() {
    let h = Home::pair();
    let prior = h.once();
    h.db()
        .execute_batch(
            "CREATE TRIGGER refuse BEFORE INSERT ON decisions
                         BEGIN SELECT RAISE(ABORT, 'CANARY'); END;",
        )
        .unwrap();
    h.write("notes/b.md", "[[jobs/resume]] CANARY");
    assert!(
        h.invoke(&["daemon", "--once"], false)
            .contains("invalid_or_unavailable_state")
    );
    assert_eq!(h.status()["last"], prior);
    h.db().execute_batch("DROP TRIGGER refuse;").unwrap();
    let next = h.once();
    assert_eq!(next["summary"]["activity"]["first_seen"], 1);
    assert_eq!(h.status()["recent"].as_array().unwrap().len(), 1);
}

#[test]
fn foreign_or_newer_databases_are_never_reinitialized() {
    let h = Home::initialized();
    h.db()
        .execute_batch("CREATE TABLE unrelated (n INTEGER);")
        .unwrap();
    let original = fs::read(h.path("state.db")).unwrap();
    assert!(
        h.invoke(&["daemon", "--once"], false)
            .contains("unsupported_state_schema")
    );
    assert_eq!(original, fs::read(h.path("state.db")).unwrap());
    let h = Home::initialized();
    h.once();
    h.db().execute_batch("PRAGMA user_version=100").unwrap();
    let original = fs::read(h.path("state.db")).unwrap();
    for args in [&["daemon", "--once"][..], &["status"]] {
        assert!(h.invoke(args, false).contains("unsupported_state_schema"));
        assert_eq!(original, fs::read(h.path("state.db")).unwrap());
    }
}

#[test]
fn state_paths_reject_multiply_linked_files() {
    for name in ["state.db", "state.db-journal", "leases/active.lock"] {
        let h = Home::initialized();
        h.write("private", "CANARY");
        fs::create_dir_all(h.path("leases")).unwrap();
        fs::hard_link(h.path("private"), h.path(name)).unwrap();
        h.invoke(&["daemon", "--once"], false);
        h.invoke(&["status"], false);
        assert_eq!(h.read("private"), MARKER);
    }
}

#[cfg(unix)]
#[test]
fn dangling_journal_link_is_not_a_missing_journal() {
    let h = Home::initialized();
    h.once();
    let journal = h.path("state.db-journal");
    std::os::unix::fs::symlink("missing", &journal).unwrap();
    let before = snapshot(h.0.path());
    for args in [&["daemon", "--once"][..], &["status"]] {
        h.invoke(args, false);
        assert_eq!(snapshot(h.0.path()), before);
        assert!(journal.is_symlink());
        assert!(!h.path("missing").exists());
    }
}

#[cfg(unix)]
#[test]
fn state_paths_never_follow_symlinks() {
    for name in [
        "state.db",
        "state.db-journal",
        "state.db-wal",
        "state.db-shm",
        "leases",
        "leases/active.lock",
    ] {
        let h = Home::initialized();
        let private = Home::empty();
        if name == "leases/active.lock" {
            fs::create_dir(h.path("leases")).unwrap();
        }
        std::os::unix::fs::symlink(private.0.path(), h.path(name)).unwrap();
        h.invoke(&["daemon", "--once"], false);
        h.invoke(&["status"], false);
        assert!(snapshot(private.0.path()).is_empty());
    }
}

#[test]
fn bundled_sqlite_includes_fts5() {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE VIRTUAL TABLE probe USING fts5(token)")
        .unwrap();
}

#[test]
fn interrupted_first_scan_has_no_published_decision() {
    let h = Home::pair();
    let policy = h.read(POLICY);
    h.write(
        POLICY,
        &policy.replace("max_fragments = 2048", "max_fragments = 1"),
    );
    assert!(
        h.invoke(&["daemon", "--once"], false)
            .contains("incomplete_scan")
    );
    assert_eq!(h.status()["state"], "unobserved");
    h.write(POLICY, &policy);
    assert_eq!(h.once()["summary"]["clock"]["timing"], "startup");
}
