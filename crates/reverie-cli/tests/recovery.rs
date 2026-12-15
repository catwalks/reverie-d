pub mod common;

use std::fs;
use std::process::Stdio;
use std::sync::Barrier;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use common::*;
use rusqlite::Connection;
use serde_json::Value;

const ARM: &[&str] = &["lifecycle", "arm"];
const STOP: &[&str] = &["lifecycle", "stop"];
const RECOVER: &[&str] = &["daemon", "--recover", "--once", "--json"];
const ONCE: &[&str] = &["daemon", "--once", "--json"];

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn wait_until(mut test: impl FnMut() -> bool) {
    let start = Instant::now();
    while !test() {
        assert!(start.elapsed() < Duration::from_secs(8), "timeout");
        std::thread::sleep(Duration::from_millis(20));
    }
}

impl Home {
    fn recovery(&self, settings: &str) {
        self.write(
            POLICY,
            &format!("{}\n[recovery]\n{settings}\n", self.read(POLICY)),
        );
    }

    fn bounded(&self, start: u64, end: u64, limit: u64) {
        self.recovery(&format!(
            "mode='bounded'\nstart_at={start}\nend_at={end}\nmax_polls={limit}"
        ));
    }

    fn db(&self) -> Connection {
        Connection::open(self.path("state.db")).unwrap()
    }

    fn health(&self) -> Value {
        let raw = self.ok(&["health", "--json"]);
        for private in [
            "nightly",
            "backup",
            "loops/",
            "jobs/",
            "decision",
            "generation",
            "answer",
            "scope",
            "lease_id",
        ] {
            assert!(!raw.contains(private), "{raw}");
        }
        serde_json::from_str(&raw).unwrap()
    }
}

#[test]
fn manual_by_default_health_and_automatic_refusal_never_scan() {
    let h = Home::pair();
    fs::write(h.path("notes/a.md"), [0xff]).unwrap();
    let before = snapshot(h.0.path());
    assert_eq!(
        h.health(),
        serde_json::json!({
            "state":"stopped","reason":"idle","policy":"manual","lock_held":false,
            "stop_requested":false,"last_poll_at":null,"polls_remaining":null
        })
    );
    assert!(h.ok(&["health"]).contains("policy=manual"));
    assert_eq!(snapshot(h.0.path()), before);
    assert!(h.invoke(RECOVER, false).contains("recovery_disabled"));
    assert!(!h.path("state.db").exists());
    h.recovery("mode='resume'");
    assert_eq!(h.health()["reason"], "not_armed");
    for args in [ONCE, RECOVER] {
        assert!(h.invoke(args, false).contains("not_armed"));
    }
    h.ok(ARM);
    assert!(h.health()["last_poll_at"].is_null());
    assert!(h.invoke(RECOVER, false).contains("incomplete_scan"));
    h.write("notes/a.md", TASK);
    let first: Value = serde_json::from_str(&h.ok(RECOVER)).unwrap();
    assert_eq!(first["mode"], "observation_only");
    assert_eq!(first["summary"]["clock"]["timing"], "startup");
    let before = snapshot(h.0.path());
    assert_eq!(
        h.health()["last_poll_at"],
        first["summary"]["clock"]["wall"]
    );
    assert_eq!(snapshot(h.0.path()), before);
    assert!(!h.path("inbox").exists());
    assert!(!h.path("reverie.sock").exists());
}

#[test]
fn strict_consent_rejects_ambiguous_and_delivery_policies() {
    for data in [
        "mode='auto'",
        "mode='resume'\nmax_polls=3",
        "mode='manual'\nend_at=10",
        "mode='bounded'",
        "mode='bounded'\nstart_at=1\nend_at=1\nmax_polls=1",
        "mode='bounded'\nstart_at=1\nend_at=9\nmax_polls=0",
        "mode='bounded'\nstart_at=-1\nend_at=2\nmax_polls=1",
    ] {
        let h = Home::initialized();
        h.recovery(data);
        assert!(h.invoke(ARM, false).contains("invalid_consent"), "{data}");
        assert_eq!(h.health()["state"], "blocked");
        assert!(!h.path("state.db").exists());
    }
    let h = Home::actors();
    assert!(h.invoke(RECOVER, false).contains("recovery_disabled"));
    h.recovery("mode='resume'");
    assert!(h.invoke(ARM, false).contains("invalid_consent"));
    assert!(!h.path("state.db").exists());
    let h = Home::initialized();
    let path = std::env::current_exe().unwrap();
    h.recovery(&format!(
        "mode='resume'\n[harness]\nworkspace='{}'\ncodex='{}'",
        path.parent().unwrap().display(),
        path.display()
    ));
    assert!(h.invoke(RECOVER, false).contains("invalid_consent"));
    assert!(!h.path("state.db").exists());
}

#[test]
fn durable_stop_interrupts_wait_and_only_an_explicit_arm_clears_it() {
    let h = Home::pair();
    h.recovery("mode='resume'");
    h.ok(ARM);
    let mut worker = h.start(&["daemon", "--recover", "--json"]);
    let first = h.health();
    assert_eq!(first["state"], "running");
    assert_eq!(first["lock_held"], true);
    for args in [ARM, ONCE, RECOVER] {
        assert!(h.invoke(args, false).contains("daemon_already_running"));
    }
    h.ok(STOP);
    h.ok(STOP);
    wait_until(|| worker.0.try_wait().unwrap().is_some());
    assert!(worker.0.wait().unwrap().success());
    assert_eq!(h.health()["lock_held"], false);
    assert_eq!(h.health()["reason"], "stop_requested");
    let config = h.read(POLICY);
    h.write(POLICY, "CANARY");
    h.ok(STOP);
    h.invoke(ARM, false);
    h.write(POLICY, &config);
    for args in [ONCE, RECOVER] {
        assert!(h.invoke(args, false).contains("stop_requested"));
    }
    h.ok(ARM);
    let second: Value = serde_json::from_str(&h.ok(RECOVER)).unwrap();
    assert_eq!(second["summary"]["clock"]["timing"], "restart");
    assert_eq!(second["summary"]["decision"], "resume_grace");
    assert_eq!(second["summary"]["activity"]["first_seen"], 0);
    assert_eq!(second["summary"]["activity"]["replayed"], 2);
}

#[test]
fn consent_card_and_profile_changes_block_before_any_input_read() {
    let h = Home::pair();
    let original = h.read(POLICY);
    h.recovery("mode='resume'");
    h.ok(ARM);
    h.write("PAUSED", "");
    h.ok(RECOVER);
    fs::remove_file(h.path("PAUSED")).unwrap();
    h.ok(RECOVER);
    fs::remove_dir_all(h.path("notes")).unwrap();
    h.approve("jobs/resume", &format!("{RESUME_CARD}\nCANARY"));
    assert_eq!(h.health()["reason"], "authority_changed");
    assert!(h.invoke(RECOVER, false).contains("authority_changed"));
    h.ok(ARM);
    h.write(
        "temperament.toml",
        &h.read("temperament.toml").replace("seed = 42", "seed = 43"),
    );
    assert!(h.invoke(ONCE, false).contains("authority_changed"));
    h.ok(ARM);
    h.roots("[]");
    assert!(h.invoke(RECOVER, false).contains("authority_changed"));
    h.ok(ARM);
    h.ok(RECOVER);
    h.write(POLICY, &original);
    assert!(h.invoke(ONCE, false).contains("authority_changed"));
    h.ok(ARM);
    assert!(h.invoke(RECOVER, false).contains("recovery_disabled"));
    assert!(h.invoke(ONCE, false).contains("incomplete_scan"));
}

#[test]
fn bounded_slots_survive_pruning_stop_failed_commit_and_process_death() {
    let h = Home::pair();
    h.ok(ONCE);
    h.write(
        POLICY,
        &format!(
            "{}\n[experiment]\nretention_s=86400\nmax_polls=1\nreview_every=1\n",
            h.read(POLICY)
                .replace("max_decisions = 128", "max_decisions = 1")
        ),
    );
    h.bounded(1, now() + 600, 3);
    h.ok(ARM);
    assert_eq!(h.health()["polls_remaining"], 3);
    let worker = h.start(&["daemon", "--recover", "--json"]);
    drop(worker);
    assert_eq!(h.health()["polls_remaining"], 2);
    let db = h.db();
    let version = || {
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
            .unwrap()
    };
    assert_eq!(version(), 0x100 + 7);
    db.execute_batch("CREATE TRIGGER refuse BEFORE UPDATE OF committed ON recovery BEGIN SELECT RAISE(ABORT,'CANARY'); END;").unwrap();
    assert!(
        h.invoke(RECOVER, false)
            .contains("invalid_or_unavailable_state")
    );
    let sequence = || {
        db.query_row("SELECT sequence FROM experiment_polls", [], |r| {
            r.get::<_, u64>(0)
        })
        .unwrap()
    };
    assert_eq!(sequence(), 1);
    assert_eq!(h.health()["polls_remaining"], 2);
    db.execute_batch("DROP TRIGGER refuse").unwrap();
    h.ok(ONCE);
    h.ok(STOP);
    h.ok(ARM);
    assert_eq!(h.health()["polls_remaining"], 1);
    let mut last = h.start(&["daemon", "--recover", "--json"]);
    wait_until(|| last.0.try_wait().unwrap().is_some());
    assert!(last.0.wait().unwrap().success());
    assert_eq!(sequence(), 3);
    assert_eq!(h.health()["polls_remaining"], 0);
    assert_eq!(h.health()["reason"], "poll_limit");
    fs::remove_dir_all(h.path("notes")).unwrap();
    for args in [ARM, ONCE, RECOVER] {
        assert!(h.invoke(args, false).contains("poll_limit"));
    }
    assert_eq!(sequence(), 3);
}

#[test]
fn window_limits_clock_and_stale_health_are_distinct() {
    let h = Home::pair();
    h.bounded(now() + 600, now() + 720, 2);
    h.ok(ARM);
    fs::remove_dir_all(h.path("notes")).unwrap();
    for args in [ONCE, RECOVER] {
        assert!(h.invoke(args, false).contains("before_window"));
    }
    assert_eq!(h.health()["reason"], "before_window");
    let h = Home::pair();
    h.bounded(1, 2, 2);
    assert!(h.invoke(ARM, false).contains("window_closed"));
    let h = Home::pair();
    h.bounded(1, now() + 600, 2);
    h.ok(ARM);
    let _worker = h.daemon();
    let db = h.db();
    db.execute_batch("UPDATE decisions SET summary=json_set(summary,'$.clock.wall',1)")
        .unwrap();
    assert_eq!(h.health()["state"], "stale");
    drop(_worker);
    db.execute("UPDATE recovery SET last_wall=?", [now() + 600])
        .unwrap();
    assert_eq!(h.health()["reason"], "clock_rollback");
    assert!(h.invoke(RECOVER, false).contains("clock_rollback"));
}

#[test]
fn two_supervisors_cannot_both_spend_the_last_slot() {
    let h = Home::pair();
    h.bounded(1, now() + 600, 1);
    h.ok(ARM);
    let barrier = Barrier::new(2);
    let result = std::thread::scope(|s| {
        let jobs = [ONCE, RECOVER].map(|args| {
            let (h, barrier) = (&h, &barrier);
            s.spawn(move || {
                barrier.wait();
                h.command().args(args).output().unwrap()
            })
        });
        jobs.map(|j| j.join().unwrap())
    });
    assert_eq!(result.iter().filter(|r| r.status.success()).count(), 1);
    assert_eq!(h.health()["reason"], "poll_limit");
    assert_eq!(
        h.db()
            .query_row("SELECT COUNT(*) FROM decisions", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
}

#[test]
fn a_stop_while_startup_waits_for_sqlite_prevents_the_first_poll() {
    let h = Home::pair();
    h.bounded(1, now() + 600, 1);
    h.ok(ARM);
    let db = h.db();
    db.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let lock = fs::File::open(h.path("leases/active.lock")).unwrap();
    let mut child = Running(
        h.command()
            .args(RECOVER)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    wait_until(|| match lock.try_lock_shared() {
        Ok(()) => {
            lock.unlock().unwrap();
            false
        }
        Err(fs::TryLockError::WouldBlock) => true,
        Err(e) => panic!("{e}"),
    });
    h.ok(STOP);
    db.execute_batch("ROLLBACK").unwrap();
    wait_until(|| child.0.try_wait().unwrap().is_some());
    assert!(!child.0.wait().unwrap().success());
    let health = h.health();
    assert_eq!(health["reason"], "stop_requested");
    assert_eq!(health["polls_remaining"], 1);
    assert!(health["last_poll_at"].is_null());
}

#[test]
fn manual_stop_works_without_an_existing_database() {
    let h = Home::initialized();
    h.ok(STOP);
    assert!(!h.path("state.db").exists());
    assert!(h.invoke(ONCE, false).contains("stop_requested"));
    h.ok(ARM);
    assert!(!h.path("state.db").exists());
    h.ok(ONCE);
    assert_eq!(h.health()["policy"], "manual");
    assert!(!h.path("recovery.id").exists());
}

#[test]
fn returning_to_manual_delivery_preserves_the_observation_limit() {
    let h = Home::pair();
    let manual = h.read(POLICY);
    h.bounded(1, now() + 600, 2);
    let bounded = h.read(POLICY);
    h.ok(ARM);
    h.ok(RECOVER);
    h.write(POLICY, &manual);
    h.enable();
    assert!(h.invoke(ONCE, false).contains("authority_changed"));
    h.ok(ARM);
    assert!(h.invoke(RECOVER, false).contains("recovery_disabled"));
    h.ok(ONCE);
    assert_eq!(h.delivery()["spent"], 0);
    assert_eq!(
        h.db()
            .query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        0x100 + 2
    );
    h.write(POLICY, &bounded);
    assert!(h.invoke(RECOVER, false).contains("not_armed"));
    h.ok(ARM);
    assert_eq!(h.health()["polls_remaining"], 1);
    h.ok(RECOVER);
    assert_eq!(h.health()["reason"], "poll_limit");
    assert_eq!(h.delivery()["spent"], 0);
}

#[test]
fn revocation_during_a_poll_rolls_back_the_snapshot_and_debit() {
    let h = Home::pair();
    h.bounded(1, now() + 600, 2);
    h.ok(ARM);
    // Stall the worker at its final commit check, after it has the SQLite
    // write lock. This works with the real binary and no clock overrides.
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(h.path("leases/control.lock"))
        .unwrap();
    lock.lock().unwrap();
    let db = h.db();
    db.busy_timeout(Duration::ZERO).unwrap();
    let mut child = Running(
        h.command()
            .args(RECOVER)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    wait_until(|| match db.execute_batch("BEGIN IMMEDIATE") {
        Ok(()) => {
            db.execute_batch("ROLLBACK").unwrap();
            false
        }
        Err(e) => e.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy),
    });
    h.roots("[]");
    drop(lock);
    wait_until(|| child.0.try_wait().unwrap().is_some());
    assert!(!child.0.wait().unwrap().success());
    h.ok(ARM);
    assert_eq!(h.health()["polls_remaining"], 2);
    assert!(h.health()["last_poll_at"].is_null());
}

#[test]
fn damaged_or_replaced_home_cannot_silently_reset_a_run() {
    let h = Home::pair();
    h.bounded(1, now() + 600, 2);
    h.ok(ARM);
    h.ok(ONCE);
    fs::rename(h.path("state.db"), h.path("saved")).unwrap();
    for args in [RECOVER, ONCE, ARM] {
        h.invoke(args, false);
        assert!(!h.path("state.db").exists());
    }
    let other = Home::pair();
    other.recovery("mode='resume'");
    other.ok(ARM);
    fs::copy(other.path("state.db"), h.path("state.db")).unwrap();
    assert!(
        h.invoke(RECOVER, false)
            .contains("invalid_lifecycle_control")
    );
    h.write("state.db", "CANARY");
    assert_eq!(h.health()["state"], "blocked");
    h.ok(STOP);
    h.invoke(ARM, false);
    assert_eq!(h.health()["stop_requested"], true);
    assert_eq!(h.read("state.db"), "CANARY");
}

#[test]
fn stop_and_recovery_cannot_forget_an_uncertain_delivery() {
    let h = Home::actors();
    let config = h.read(POLICY);
    let mut worker = h.daemon();
    h.ok(&["fake", "subscriber", "--disconnect"]);
    h.ok(STOP);
    wait_until(|| worker.0.try_wait().unwrap().is_some());
    assert_eq!(h.delivery()["uncertain"], true);
    assert!(h.invoke(ONCE, false).contains("stop_requested"));
    h.write(
        POLICY,
        &config.replace("fake_writers = true", "fake_writers = false"),
    );
    h.recovery("mode='resume'");
    assert!(h.invoke(ARM, false).contains("writer_unresolved"));
    assert_eq!(h.health()["stop_requested"], true);
    h.write(POLICY, &config);
    h.ok(ARM);
    assert_eq!(h.health()["reason"], "writer_unresolved");
    let _new = h.daemon();
    h.ok(&["reconcile", "1", "--stopped", "--no-feedback"]);
    assert_eq!(h.delivery()["spent"], 1);
}

#[cfg(unix)]
#[test]
fn a_foreign_stop_entry_is_never_followed_or_removed() {
    let h = Home::pair();
    h.write("private", MARKER);
    std::os::unix::fs::symlink(h.path("private"), h.path("STOPPED")).unwrap();
    h.ok(STOP);
    h.invoke(ARM, false);
    assert!(h.invoke(ONCE, false).contains("stop_requested"));
    assert_eq!(h.read("private"), MARKER);
    assert!(h.path("STOPPED").is_symlink());
}
