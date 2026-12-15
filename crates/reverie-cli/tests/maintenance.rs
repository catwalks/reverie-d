//! Disposable, synthetic observation homes only. No login manager.
pub mod common;

use common::*;
use rusqlite::Connection;
use serde_json::Value;
use std::{
    fs,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const ARM: &[&str] = &["lifecycle", "arm"];
const STOP: &[&str] = &["lifecycle", "stop"];
const UPGRADE: &[&str] = &["lifecycle", "upgrade"];
const ROLLBACK: &[&str] = &["lifecycle", "rollback"];
const CLEANUP: &[&str] = &["lifecycle", "cleanup"];
const WITHDRAW: &[&str] = &["lifecycle", "withdraw"];
const POLL: &[&str] = &["daemon", "--recover", "--once", "--json"];

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn study(end: u64) -> Home {
    let h = Home::pair();
    h.write(POLICY, &format!("{}\n[experiment]\nretention_s=604800\nmax_polls=10\nreview_every=1\n[recovery]\nmode='bounded'\nstart_at=1\nend_at={end}\nmax_polls=8\n",h.read(POLICY)));
    h.ok(ARM);
    h
}

fn disposable(h: &Home, at: u64) {
    h.ok(&["lifecycle", "upgrade", "--delete-at", &at.to_string()]);
}

fn db(h: &Home) -> Connection {
    Connection::open(h.path("state.db")).unwrap()
}
fn number(h: &Home, sql: &str) -> i64 {
    db(h).query_row(sql, [], |r| r.get(0)).unwrap()
}
fn count(h: &Home, table: &str) -> i64 {
    number(h, &format!("SELECT count(*) FROM {table}"))
}
fn health(h: &Home) -> Value {
    serde_json::from_str(&h.ok(&["health", "--json"])).unwrap()
}

fn assert_cleared(h: &Home) {
    for table in [
        "experiment_polls",
        "decisions",
        "evidence",
        "origins",
        "activations",
        "feed_origins",
        "somatic_readings",
    ] {
        assert_eq!(count(h, table), 0, "{table}");
    }
    assert_eq!(number(h, "SELECT committed FROM recovery"), 1);
    assert_eq!(number(h, "SELECT cleared FROM maintenance"), 1);
    assert_eq!(health(h)["maintenance"], "cleared");
    assert!(h.ok(CLEANUP).contains("rows_removed=0"));
    for cmd in [
        ARM,
        POLL,
        &["daemon", "--once"],
        &["status"],
        &["shadow", "--channels"],
        &["review"],
        &["dry-run"],
    ] {
        assert!(h.invoke(cmd, false).contains("study_closed"), "{cmd:?}");
    }
}

#[test]
fn withdrawal_survives_offline_database_and_only_erases_disposable_rows() {
    let h = study(now() + 600);
    h.ok(POLL);
    disposable(&h, now() + 1000);
    h.write("owner.md", "opaque private note");
    let notes = snapshot(&h.path("notes"));
    let cards = snapshot(&h.path("lexicon"));
    let original = h.read(POLICY);
    h.write(POLICY, "CANARY invalid");
    db(&h)
        .execute_batch("CREATE TABLE protected(value INTEGER); INSERT INTO protected VALUES(17);")
        .unwrap();
    fs::rename(h.path("state.db"), h.path("offline")).unwrap();
    assert!(h.invoke(WITHDRAW, false).contains("storage_unavailable"));
    assert!(h.path("WITHDRAWN").is_file());
    assert!(!h.path("state.db").exists());
    assert_eq!(health(&h)["maintenance"], "cleanup_due");
    assert!(h.invoke(&["review"], false).contains("study_closed"));
    fs::rename(h.path("offline"), h.path("state.db")).unwrap();
    assert_eq!(count(&h, "experiment_polls"), 1);
    assert!(h.invoke(POLL, false).contains("study_closed"));
    assert_cleared(&h);
    assert_eq!(number(&h, "SELECT value FROM protected"), 17);
    assert_eq!(snapshot(&h.path("notes")), notes);
    assert_eq!(snapshot(&h.path("lexicon")), cards);
    assert_eq!(h.read("owner.md"), "opaque private note");
    h.write(POLICY, &original);
    assert_cleared(&h);
    assert!(h.invoke(ROLLBACK, false).contains("unsafe_downgrade"));
}

#[test]
fn upgrade_preserves_pins_judgments_stops_and_budget_across_safe_rollback() {
    let h = study(now() + 600);
    h.ok(POLL);
    let binding = h.read("recovery.id");
    let questions: Value = serde_json::from_str(&h.ok(&["review", "--json"])).unwrap();
    let id = questions[0]["id"].as_str().unwrap();
    h.ok(&["review", id, "--label", "useful"]);
    let original = h.read(POLICY);
    h.ok(STOP);
    h.ok(UPGRADE);
    h.ok(UPGRADE);
    assert_eq!(number(&h, "PRAGMA user_version"), 0x307);
    assert_eq!(health(&h)["maintenance"], "active");
    assert!(h.invoke(WITHDRAW, false).contains("not_disposable"));
    assert!(h.invoke(POLL, false).contains("stop_requested"));
    h.write(POLICY, &original.replace("max_polls=8", "max_polls=9"));
    assert!(h.invoke(ARM, false).contains("policy_pinned"));
    assert!(h.path("STOPPED").exists());
    h.write(POLICY, &original);
    h.ok(ARM);
    h.ok(POLL);
    h.ok(STOP);
    h.ok(ROLLBACK);
    assert_eq!(h.read("recovery.id"), binding);
    assert_eq!(number(&h, "PRAGMA user_version"), 0x107);
    assert_eq!(number(&h, "SELECT committed FROM recovery"), 2);
    assert_eq!(
        number(
            &h,
            "SELECT count(*) FROM experiment_polls WHERE answers!='{}'"
        ),
        1
    );
    assert!(h.path("STOPPED").exists());
    assert_eq!(health(&h)["polls_remaining"], 6);
    assert_eq!(h.read(POLICY), original);
    h.ok(ARM);
    h.ok(POLL);
    assert_eq!(health(&h)["polls_remaining"], 5);
}

#[test]
fn offline_deadline_blocks_reviews_then_cleans_before_stopped_start() {
    let end = now() + 4;
    let h = study(end);
    disposable(&h, end);
    h.ok(POLL);
    h.ok(STOP);
    assert_eq!(number(&h, "PRAGMA user_version"), 0x307);
    assert!(h.invoke(ROLLBACK, false).contains("unsafe_downgrade"));
    assert!(
        h.invoke(
            &[
                "lifecycle",
                "upgrade",
                "--delete-at",
                &(end + 999).to_string()
            ],
            false
        )
        .contains("policy_pinned")
    );
    while now() < end {
        std::thread::sleep(Duration::from_millis(50));
    }
    let before = snapshot(h.0.path());
    assert_eq!(health(&h)["maintenance"], "cleanup_due");
    for cmd in [
        &["review"][..],
        &["shadow", "--channels"],
        &["dry-run"],
        &["status"],
    ] {
        assert!(h.invoke(cmd, false).contains("cleanup_due"));
    }
    assert_eq!(snapshot(h.0.path()), before);
    h.write(POLICY, "invalid");
    assert!(h.invoke(POLL, false).contains("study_closed"));
    assert!(h.path("STOPPED").is_file());
    assert_cleared(&h);
}

#[test]
fn running_observer_stops_on_withdrawal() {
    let h = study(now() + 600);
    disposable(&h, now() + 1000);
    let mut worker = h.start(&["daemon", "--recover", "--json"]);
    assert!(h.invoke(ROLLBACK, false).contains("daemon_already_running"));
    h.ok(WITHDRAW);
    let start = Instant::now();
    while worker.0.try_wait().unwrap().is_none() {
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_cleared(&h);
}

#[test]
fn independent_expiry_keeps_replay_tombstones_and_never_refunds_slots() {
    let h = study(now() + 600);
    h.ok(UPGRADE);
    h.ok(POLL);
    db(&h)
        .execute_batch("UPDATE experiment_polls SET expires=1;")
        .unwrap();
    h.ok(CLEANUP);
    assert_eq!(count(&h, "experiment_polls"), 0);
    assert_eq!(count(&h, "decisions"), 1);
    db(&h).execute_batch("UPDATE decisions SET at=1; UPDATE origins SET expires=1; UPDATE evidence SET at=0,expires=1;").unwrap();
    h.ok(CLEANUP);
    assert_eq!(count(&h, "decisions"), 0);
    assert_eq!(count(&h, "activations"), 0);
    assert_eq!(number(&h, "SELECT count(*) FROM origins WHERE serial=0"), 2);
    let poll: Value = serde_json::from_str(&h.ok(POLL)).unwrap();
    assert_eq!(poll["summary"]["activity"]["first_seen"], 0);
    assert_eq!(poll["summary"]["clock"]["timing"], "restart");
    assert_eq!(health(&h)["polls_remaining"], 6);
}

#[test]
fn no_implicit_opt_in_or_cleanup_of_foreign_state() {
    let h = Home::initialized();
    for args in [UPGRADE, ROLLBACK, CLEANUP, WITHDRAW] {
        h.invoke(args, false);
    }
    assert!(!h.path("state.db").exists());
    assert!(!h.path("WITHDRAWN").exists());
    let h = study(now() + 600);
    h.ok(POLL);
    assert!(
        h.invoke(
            &[
                "lifecycle",
                "upgrade",
                "--delete-at",
                &(now() + 1).to_string()
            ],
            false
        )
        .contains("invalid_deletion_deadline")
    );
    disposable(&h, now() + 1000);
    let other = study(now() + 600);
    other.ok(POLL);
    fs::copy(other.path("state.db"), h.path("state.db")).unwrap();
    assert!(h.invoke(WITHDRAW, false).contains("unsafe_migration"));
    assert_eq!(count(&h, "experiment_polls"), 1);
    db(&h).execute_batch("PRAGMA user_version=9999").unwrap();
    assert!(
        h.invoke(CLEANUP, false)
            .contains("unsupported_state_schema")
    );
    assert_eq!(count(&h, "experiment_polls"), 1);
}

#[test]
fn withdrawal_cannot_follow_cascades_or_a_replaced_binding() {
    let h = study(now() + 600);
    disposable(&h, now() + 1000);
    h.ok(POLL);
    let original = h.read("recovery.id");
    let mut binding: Value = serde_json::from_str(&original).unwrap();
    binding["plan"]["delete_at"] = 1.into();
    h.write("recovery.id", &binding.to_string());
    assert!(
        h.invoke(CLEANUP, false)
            .contains("invalid_lifecycle_control")
    );
    assert_eq!(count(&h, "experiment_polls"), 1);
    assert!(!h.path("WITHDRAWN").exists());
    h.write("recovery.id", &original);
    db(&h).execute_batch(
        "CREATE TABLE linked(parent INTEGER REFERENCES experiment_polls(sequence) ON DELETE CASCADE);
         INSERT INTO linked VALUES(1);"
    ).unwrap();
    assert!(h.invoke(WITHDRAW, false).contains("unsafe_migration"));
    assert_eq!(count(&h, "linked"), 1);
    assert_eq!(count(&h, "experiment_polls"), 1);
    db(&h).execute_batch("DROP TABLE linked;").unwrap();
    h.ok(CLEANUP);
    assert_cleared(&h);
}

#[test]
fn upgrade_and_rollback_preserve_persistent_retry_state() {
    let h = study(now() + 600);
    h.ok(POLL);
    fs::write(h.path("notes/a.md"), [0xff]).unwrap();
    assert!(h.invoke(POLL, false).contains("invalid or unsafe notes"));
    let before = h.read("recovery.id");
    h.ok(UPGRADE);
    assert!(h.invoke(POLL, false).contains("repair_required"));
    h.ok(ROLLBACK);
    assert_eq!(before, h.read("recovery.id"));
    assert!(h.invoke(POLL, false).contains("repair_required"));
    assert_eq!(number(&h, "SELECT committed FROM recovery"), 1);
}

#[test]
fn upgrade_refuses_a_home_with_delivery_history() {
    let h = Home::actors();
    h.ok(&["daemon", "--once", "--json"]);
    h.write(
        POLICY,
        &(h.read(POLICY)
            .replace("fake_writers = true", "fake_writers = false")
            + "\n[recovery]\nmode='resume'\n"),
    );
    h.ok(ARM);
    let version = number(&h, "PRAGMA user_version");
    assert!(h.invoke(UPGRADE, false).contains("unsafe_migration"));
    assert_eq!(number(&h, "PRAGMA user_version"), version);
    assert_eq!(count(&h, "coordinator"), 1);
}

#[test]
fn migration_tightens_existing_limits_without_extending_a_shorter_lifetime() {
    let h = study(now() + 600);
    for _ in 0..3 {
        h.ok(POLL);
    }
    db(&h)
        .execute(
            "UPDATE experiment_polls SET expires=at+60 WHERE sequence=3",
            [],
        )
        .unwrap();
    h.write(
        POLICY,
        &h.read(POLICY)
            .replace("retention_s = 86400", "retention_s = 180")
            .replace("retention_s=604800", "retention_s=240")
            .replace("max_decisions = 128", "max_decisions = 1")
            .replace("max_polls=10", "max_polls=2"),
    );
    h.ok(ARM);
    h.ok(UPGRADE);
    assert_eq!(count(&h, "decisions"), 1);
    assert_eq!(count(&h, "experiment_polls"), 2);
    assert_eq!(
        number(&h, "SELECT max(expires-at) FROM experiment_polls"),
        240
    );
    assert_eq!(
        number(&h, "SELECT min(expires-at) FROM experiment_polls"),
        60
    );
    assert_eq!(
        number(&h, "SELECT max(expires-first_seen) FROM origins"),
        180
    );
    assert_eq!(number(&h, "SELECT max(expires-at) FROM evidence"), 180);
    assert_eq!(health(&h)["polls_remaining"], 5);
}
