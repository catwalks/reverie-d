//! Fault injection exists only in this unit-test executable. Exit without
//! destructors to leave real SQLite rollback journals and half-written views.
mod recurrence;

use std::{env, fs, process::Command};

use reverie_core::delivery::{Coordinator, Writer};
use reverie_core::projection::history::Reading;
use rusqlite::Connection;
use serde_json::{Value, json};
use tempfile::TempDir;

use super::{
    broker::{self, Action},
    export,
};
use crate::{files::Location, home};

pub(super) fn checkpoint(label: &str) {
    if env::var("REVERIE_TEST_CRASH").as_deref() == Ok(label) {
        std::process::exit(71);
    }
}

#[test]
fn crash_worker() {
    let Ok(spec) = env::var("REVERIE_TEST_STEP") else {
        return;
    };
    let step: Value = serde_json::from_str(&spec).unwrap();
    if step == "init" {
        home::init(42).unwrap();
        return;
    }
    let home = Location::home(false).unwrap();
    if let Some(case) = step.get("recurrence") {
        let result = recurrence::run(&home, case);
        fs::write("reply", serde_json::to_vec(&result).unwrap()).unwrap();
        return;
    }
    let action = match step.as_str() {
        Some("repair") => return export::repair(&home).unwrap(),
        Some("poll" | "restart") => Action::Poll,
        Some("publish") => Action::Publish,
        Some("maintain") => Action::Maintain,
        _ => Action::Client(serde_json::from_value(step.clone()).unwrap()),
    };
    let wall = env::var("REVERIE_TEST_WALL").unwrap().parse().unwrap();
    let reading = Reading {
        wall,
        elapsed: if step == "restart" { None } else { Some(0) },
    };
    let commit = broker::transact(&home, reading, action, None).unwrap();
    fs::write(
        env::current_dir().unwrap().join("reply"),
        serde_json::to_vec(&commit.reply).unwrap(),
    )
    .unwrap();
}

struct Fixture {
    dir: TempDir,
    wall: u64,
}

impl Fixture {
    fn new() -> Self {
        let f = Self {
            dir: tempfile::tempdir().unwrap(),
            wall: 1_700_000_000,
        };
        f.run(&json!("init"), "");
        let path = f.dir.path().join("consent.toml");
        let consent = fs::read_to_string(&path)
            .unwrap()
            .replace("fake_writers = false", "fake_writers = true")
            .replace("grace_s = 30", "grace_s = 0")
            .replace("outbox = false", "outbox = true")
            .replace("roots = []", r#"roots = ["notes"]"#);
        fs::write(path, consent).unwrap();
        fs::create_dir(f.dir.path().join("notes")).unwrap();
        fs::write(f.dir.path().join("notes/a.md"), "[[somatic/change]] CANARY").unwrap();
        f
    }

    fn run(&self, action: &Value, crash: &str) {
        let out = Command::new(env::current_exe().unwrap())
            .current_dir(self.dir.path())
            .args([
                "--exact",
                "observer::delivery::tests::crash_worker",
                "--nocapture",
            ])
            .env("REVERIE_HOME", self.dir.path())
            .env("REVERIE_TEST_STEP", action.to_string())
            .env("REVERIE_TEST_WALL", self.wall.to_string())
            .env("REVERIE_TEST_CRASH", crash)
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(if crash.is_empty() { 0 } else { 71 }),
            "{out:?}"
        );
    }

    fn step(&self, action: Value) -> Value {
        self.run(&action, "");
        serde_json::from_slice(&fs::read(self.dir.path().join("reply")).unwrap()).unwrap()
    }

    fn db(&self) -> Connection {
        Connection::open(self.dir.path().join("state.db")).unwrap()
    }
    fn state(&self) -> Coordinator {
        broker::read(&self.db()).unwrap().0
    }
    fn dirty(&self) -> bool {
        broker::read(&self.db()).unwrap().1
    }
    fn count(&self) -> i64 {
        self.db()
            .query_row("SELECT count(*) FROM receipts", [], |r| r.get(0))
            .unwrap()
    }
    fn events(&self) -> i64 {
        self.db()
            .query_row("SELECT count(*) FROM delivery_events", [], |r| r.get(0))
            .unwrap()
    }

    fn interrupt(&self, action: Value) {
        let before = fs::read(self.dir.path().join("state.db")).unwrap_or_default();
        self.run(&action, "before");
        // Read through SQLite first to recover any hot journal.
        self.db().execute_batch("PRAGMA user_version;").unwrap();
        assert_eq!(before, fs::read(self.dir.path().join("state.db")).unwrap());
        self.run(&action, "after");
    }

    fn offer(&self) -> Value {
        self.step(json!("poll"));
        let id = self.step(json!("publish"))["offer"]["offer_id"]
            .as_u64()
            .unwrap();
        json!({"op":"claim","offer_id":id,"writer":"subscriber"})
    }
}

#[test]
fn interrupted_queue_offer_expiry_lost_grant_and_reconciliation() {
    let mut f = Fixture::new();
    f.interrupt(json!("poll"));
    assert_eq!(f.events(), 1);
    assert!(f.state().offer().is_none());
    f.interrupt(json!("publish"));
    let old = f.state().offer().unwrap();
    f.wall = old.expires;
    f.interrupt(json!("maintain"));
    assert!(f.state().offer().is_none());
    assert_eq!(f.state().model.spent, 0);
    assert_eq!(f.state().failures, 0);
    let req = f.offer();
    assert_ne!(req["offer_id"], old.offer_id);
    f.interrupt(req.clone()); // no grant response
    assert_eq!(f.state().model.spent, 1);
    f.wall -= 2;
    f.interrupt(json!("restart")); // surviving writer even on clock rollback
    assert!(f.state().active.unwrap().uncertain);
    assert_eq!(f.step(req)["reason"], "uncertain");
    for role in ["manual", "interactive"] {
        assert_eq!(
            f.step(json!({"op":"acquire","writer":role}))["reason"],
            "uncertain"
        );
    }
    for (generation, stopped) in [(1, false), (2, true)] {
        assert_eq!(f.step(json!({"op":"reconcile","generation":generation,"stopped":stopped,"completion":"no_feedback"}))["status"],"denied");
    }
    f.interrupt(json!({"op":"reconcile","generation":1,"stopped":true,"completion":"no_feedback"}));
    let state = f.state();
    assert_eq!(state.model.spent, 1);
    assert_eq!(state.backoff_until, state.now() + 900);
    assert_eq!(state.model.threshold, 0.7);
    assert!(state.model.habituation.is_empty());
    assert!(state.active.is_none());
    assert_eq!(f.count(), 1);
}

#[test]
fn interrupted_feedback_retry_and_export_ack() {
    let f = Fixture::new();
    let grant = f.step(f.offer());
    let context = &grant["context"];
    let spark = &grant["envelope"]["spark_id"];
    let feedback = json!({"op":"feedback","context":context,"spark":spark,"outcome":"reach_out"});
    for (key, value) in [
        ("owner", json!("x")),
        ("lease_id", json!("x")),
        ("writer", json!("hook")),
        ("generation", json!(99)),
    ] {
        let mut invalid = feedback.clone();
        invalid["context"][key] = value;
        assert_eq!(f.step(invalid)["reason"], "stale_lease");
    }
    assert_eq!(f.count(), 0);
    f.interrupt(feedback.clone());
    let events = f.events();
    let receipt = f.step(feedback.clone());
    assert_eq!(receipt["completed_at"], f.wall);
    assert_eq!(receipt, f.step(feedback));
    assert_eq!(
        f.step(json!({"op":"failed","context":context,"spark":spark}))["reason"],
        "conflicting_feedback"
    );
    assert_eq!(
        f.step(json!({"op":"feedback","context":context,"spark":spark,"outcome":"dismiss"}))["reason"],
        "conflicting_feedback"
    );
    assert_eq!(
        f.step(json!({"op":"renew","context":context}))["reason"],
        "stale_lease"
    );
    assert_eq!(f.events(), events);
    assert_eq!(f.count(), 1);
    assert_eq!(f.state().model.habituation["somatic/change"], 0.5);
    assert!((f.state().model.threshold - 0.68).abs() < 1e-12);
    assert!(f.dirty());
    f.run(&json!("repair"), "before_export_ack");
    assert!(f.dirty());
    let path = f.dir.path().join("sparks.jsonl");
    let audit = fs::read_to_string(&path).unwrap();
    fs::write(&path, "partial").unwrap();
    f.run(&json!("repair"), "after_export_ack");
    assert!(!f.dirty());
    assert_eq!(audit, fs::read_to_string(&path).unwrap());
    let outbox = fs::read_to_string(f.dir.path().join("outbox/reach_out.jsonl")).unwrap();
    assert_eq!(outbox.lines().count(), 1);
    assert!(audit.ends_with(&outbox));
    for key in [
        "CANARY",
        "somatic/change",
        "owner",
        "lease_id",
        "card_text",
        context["lease_id"].as_str().unwrap(),
    ] {
        assert!(!audit.contains(key));
    }
}

#[test]
fn interrupted_presence_renewal_release_disconnect_and_pause() {
    let mut f = Fixture::new();
    f.offer();
    f.interrupt(json!({"op":"pause","seconds":100}));
    assert!(f.state().offer().is_none());
    assert_eq!(f.state().paused_until, f.wall + 100);
    f.interrupt(json!({"op":"resume"}));
    f.interrupt(json!({"op":"acquire","writer":"interactive"}));
    assert_eq!(f.state().active.unwrap().writer, Writer::Interactive);
    assert_eq!(f.state().model.spent, 0);
    f.wall += 30;
    f.interrupt(json!("maintain"));
    assert!(f.state().active.unwrap().uncertain);
    f.interrupt(json!({"op":"reconcile","generation":1,"stopped":true,"completion":"released"}));
    let acquire = json!({"op":"acquire","writer":"manual"});
    let ctx = f.step(acquire.clone())["context"].clone();
    f.wall += 10;
    f.interrupt(json!({"op":"renew","context":ctx}));
    assert_eq!(f.state().active.unwrap().deadline, f.wall + 30);
    f.interrupt(json!({"op":"release","context":ctx}));
    let next = f.step(acquire)["context"].clone();
    assert_eq!(
        f.step(json!({"op":"release","context":ctx}))["status"],
        "completed"
    );
    assert_eq!(f.state().active.unwrap().generation, 3);
    f.interrupt(json!({"op":"disconnect","context":next}));
    assert!(f.state().active.unwrap().uncertain);
    assert_eq!(
        f.step(json!({"op":"release","context":next}))["reason"],
        "uncertain"
    );
}

#[test]
fn same_second_replay_late_fallback_and_confirmed_failure() {
    let mut f = Fixture::new();
    let mut req = f.offer();
    req["writer"] = json!("hook");
    assert_eq!(f.step(req.clone())["reason"], "too_early");
    assert_eq!(f.state().model.spent, 0);
    f.wall += 10;
    let grant = f.step(req);
    let fail =
        json!({"op":"failed","context":grant["context"],"spark":grant["envelope"]["spark_id"]});
    f.interrupt(fail.clone());
    assert_eq!(f.step(fail)["completion"], "no_feedback");
    assert_eq!(f.state().failures, 1);
    assert_eq!(f.state().model.spent, 1);
    let f = Fixture::new();
    let grant = f.step(f.offer());
    assert_eq!(grant["envelope"]["refs"][0]["fresh"], false);
}

#[test]
fn local_date_cap_and_rollback_cannot_reopen_a_spent_day() {
    let mut f = Fixture::new();
    // 2024-01-01 15:59:59 UTC, one second before Taipei midnight.
    f.wall = 1_704_124_799;
    let path = f.dir.path().join("consent.toml");
    let policy = fs::read_to_string(&path)
        .unwrap()
        .replace("# daily_limit = 0", "daily_limit = 1")
        .replace("\"UTC\"", "\"Asia/Taipei\"")
        .replace("cooldown_s = 300", "cooldown_s = 0");
    fs::write(path, policy).unwrap();
    let grant = f.step(f.offer());
    assert_eq!(f.state().day, 20240101);
    f.step(json!({"op":"feedback","context":grant["context"],"spark":grant["envelope"]["spark_id"],"outcome":"dismiss"}));
    fs::write(f.dir.path().join("notes/a.md"), "[[somatic/stillness]]").unwrap();
    f.step(json!("poll"));
    assert!(f.step(json!("publish"))["offer"].is_null());
    f.wall += 1;
    f.step(json!("poll"));
    assert_eq!(f.state().day, 20240102);
    assert_eq!(f.state().model.spent, 0);
    assert!(f.step(json!("publish"))["offer"].is_object());
    f.wall -= 1;
    f.step(json!("poll"));
    assert!(f.state().earlier_day);
    assert!(f.step(json!("publish"))["offer"].is_null());
    f.wall += 1;
    assert_eq!(f.step(f.offer())["status"], "granted");
    assert_eq!(f.state().model.spent, 1);
}

#[test]
fn trial_grant_and_measurement_are_one_commit() {
    let f = Fixture::new();
    let path = f.dir.path().join("consent.toml");
    let cfg = fs::read_to_string(&path).unwrap();
    fs::write(
        &path,
        cfg + "\n[trial]\nretention_s=300\nmax_events=50\nreview_every=2\nwindow_s=10\n",
    )
    .unwrap();
    let claim = f.offer();
    let counts = || {
        f.db()
            .query_row(
                "SELECT count(poll),count(generation),count(question) FROM trial_events",
                [],
                |r| {
                    Ok((
                        r.get::<_, u64>(0)?,
                        r.get::<_, u64>(1)?,
                        r.get::<_, u64>(2)?,
                    ))
                },
            )
            .unwrap()
    };
    assert_eq!(counts(), (1, 0, 0));
    f.run(&claim, "before");
    assert_eq!(counts(), (1, 0, 0));
    assert_eq!(f.state().model.spent, 0);
    f.run(&claim, "after");
    assert_eq!(counts(), (1, 1, 1));
    assert_eq!(f.state().model.spent, 1);
    f.step(json!("restart"));
    assert_eq!(counts(), (2, 1, 2));
    f.interrupt(json!({"op":"reconcile","generation":1,"stopped":true,"completion":"dismiss"}));
    assert_eq!(counts(), (2, 1, 2));
    assert_eq!(f.count(), 1);
    assert_eq!(f.state().model.spent, 1);
}
