//! Only the unit-test executable recognizes these fault injection points.
//! Each worker owns a temporary home and exits without destructors on crash.
use std::env;
use std::fs;
use std::process::Command;

use rusqlite::Connection;
use serde_json::Value;

use super::{Lifecycle, enrollment, location};
use crate::{home, observer};

const STEP: &str = "REVERIE_TEST_OBSERVER_FAILURE";

pub(in crate::observer) fn checkpoint(point: &str) {
    if env::var(STEP).as_deref() == Ok(point) {
        std::process::exit(71);
    }
}

pub(in crate::observer) fn limit_pages(db: &Connection) {
    if env::var(STEP).as_deref() == Ok("full") {
        let pages: u64 = db.query_row("PRAGMA page_count", [], |r| r.get(0)).unwrap();
        let limit: u64 = db
            .query_row(&format!("PRAGMA max_page_count={pages}"), [], |r| r.get(0))
            .unwrap();
        assert_eq!(pages, limit);
    }
}

#[test]
fn worker() {
    let Ok(mode) = env::var(STEP) else { return };
    if mode == "week" {
        return run_week();
    }
    let command = match mode.split('_').next().unwrap() {
        "upgrade" => Some(Lifecycle::Upgrade { delete_at: None }),
        "disposable" => Some(Lifecycle::Upgrade {
            delete_at: Some(4102444900),
        }),
        "rollback" => Some(Lifecycle::Rollback),
        "cleanup" => Some(Lifecycle::Withdraw),
        _ => None,
    };
    if let Some(cmd) = command {
        cmd.run().unwrap();
        return;
    }
    if mode == "incomplete" {
        let err = observer::run(true, true, true).unwrap_err();
        assert!(err.to_string().contains("incomplete_migration"));
        return;
    }
    if mode == "init" {
        home::init(42).unwrap();
        let policy = fs::read_to_string("consent.toml")
            .unwrap()
            .replace("roots = []", "roots = ['notes']");
        fs::write(
            "consent.toml",
            policy
                + "
[experiment]
retention_s=604800
max_polls=10
review_every=1
[recovery]
mode='bounded'
start_at=1
end_at=4102444800
max_polls=8
",
        )
        .unwrap();
        fs::create_dir("notes").unwrap();
        fs::write("notes/first.md", "[[somatic/change]] CANARY").unwrap();
        Lifecycle::Arm.run().unwrap();
    }
    if mode == "repair" {
        Lifecycle::Arm.run().unwrap();
    }
    let result = observer::run(true, true, true);
    if mode == "full" {
        assert!(result.unwrap_err().to_string().contains("storage_full"));
    } else if mode == "exhausted" {
        assert!(result.unwrap_err().to_string().contains("retry_exhausted"));
    } else {
        result.unwrap();
    }
    let home = location().unwrap();
    let count: u64 = Connection::open("state.db")
        .unwrap()
        .query_row("SELECT committed FROM recovery", [], |r| r.get(0))
        .unwrap();
    let failure = enrollment(&home).unwrap().unwrap().failure(count).unwrap();
    assert_eq!(
        failure.is_some(),
        matches!(mode.as_str(), "full" | "exhausted")
    );
}

struct Fixture(tempfile::TempDir);

#[test]
fn a_week_of_hourly_readings_survives_gaps_restarts_and_expiry() {
    Fixture(tempfile::tempdir().unwrap()).run("week");
}

thread_local! {
    pub(in crate::observer) static CLOCK: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

// Give maintenance, permission checks and readings the same clock. Only
// this isolated test worker advances it. All SQLite transactions are real.
fn run_week() {
    use reverie_core::projection::history::{Reading, Timing};
    home::init(42).unwrap();
    let policy = fs::read_to_string("consent.toml")
        .unwrap()
        .replace("roots = []", "roots = ['notes']")
        .replace("interval_s = 60", "interval_s = 3600");
    let start = 1_900_000_000;
    CLOCK.set(Some(start));
    let end = start + 8 * 86400;
    fs::write(
        "consent.toml",
        format!(
            "{policy}
[experiment]
retention_s = 86400
max_polls = 16
review_every = 1
[recovery]
mode = 'bounded'
start_at = {start}
end_at = {end}
max_polls = 168
"
        ),
    )
    .unwrap();
    fs::create_dir("notes").unwrap();
    fs::write("notes/input.md", "[[somatic/change]] synthetic").unwrap();
    Lifecycle::Arm.run().unwrap();
    Lifecycle::Upgrade {
        delete_at: Some(end),
    }
    .run()
    .unwrap();
    let home = location().unwrap();
    let _lock = observer::acquire(&home).unwrap();
    let mut session = observer::experiment::Session::default();
    // An eight-hour sleep after poll 12. Restart once per day, including
    // after the fragment expires while continuously present.
    let mut wall = start;
    for index in 0..168 {
        let restart = index % 24 == 0;
        if restart {
            session = observer::experiment::Session::default();
        }
        if index == 12 {
            wall += 8 * 3600;
        }
        CLOCK.set(Some(wall));
        let reading = Reading {
            wall,
            elapsed: (!restart).then_some(3600),
        };
        let (cycle, interval) = observer::poll(
            &home,
            &mut session,
            true,
            || Ok(reading),
            |_| panic!("unexpected sensor read"),
        )
        .unwrap();
        let summary = cycle.summary;
        assert_eq!(summary.activity.first_seen, usize::from(index == 0));
        assert_eq!(summary.activity.expired, usize::from(index >= 16));
        assert_eq!(interval, (index != 167).then_some(3600));
        let expected = match index {
            0 => Timing::Startup,
            12 => Timing::Resume,
            _ if restart => Timing::Restart,
            _ => Timing::Regular,
        };
        assert_eq!(summary.clock.timing, expected);
        if restart || index == 12 {
            assert_eq!(summary.clock.grace_until, wall + 30);
        }
        wall += 3600;
    }
    let db = Connection::open("state.db").unwrap();
    let ok: bool = db
        .query_row(
            "SELECT (SELECT committed FROM recovery)=168
        AND (SELECT count(*) FROM decisions)=24
        AND (SELECT count(*) FROM experiment_polls)=16
        AND (SELECT max(sequence) FROM experiment_polls)=168
        AND (SELECT count(*) FROM evidence)=0
        AND (SELECT count(*) FROM origins WHERE serial=0 AND present)=1
        AND (SELECT serial FROM meta)=1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(ok);
    drop(_lock);
    CLOCK.set(Some(end + 3600));
    assert!(super::maintenance::sweep(&home).unwrap().unwrap().cleared);
    let cleared: bool = db
        .query_row(
            "SELECT (SELECT committed FROM recovery)=168
        AND NOT EXISTS (SELECT * FROM decisions)
        AND NOT EXISTS (SELECT * FROM origins)
        AND NOT EXISTS (SELECT * FROM experiment_polls)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(cleared);
}

impl Fixture {
    fn new() -> Self {
        let f = Self(tempfile::tempdir().unwrap());
        f.run("init");
        // Use the actual sampled target, as in the private review command.
        f.db().execute("UPDATE experiment_polls SET answers=json_object(json_extract(data,'$.questions[0].target'),'useful') WHERE sequence=1",[]).unwrap();
        f
    }

    fn run(&self, mode: &str) {
        let result = Command::new(env::current_exe().unwrap())
            .current_dir(self.0.path())
            .env("REVERIE_HOME", self.0.path())
            .env(STEP, mode)
            .args([
                "--exact",
                "observer::lifecycle::tests::worker",
                "--nocapture",
            ])
            .output()
            .unwrap();
        let expected = if mode.ends_with("before") || mode.ends_with("after") {
            71
        } else {
            0
        };
        assert_eq!(result.status.code(), Some(expected), "{result:?}");
    }

    fn db(&self) -> Connection {
        Connection::open(self.0.path().join("state.db")).unwrap()
    }

    fn check(&self, expected: u64) {
        let db = self.db();
        assert_eq!(
            db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "ok"
        );
        for q in [
            "SELECT committed FROM recovery",
            "SELECT count(*) FROM decisions",
            "SELECT count(*) FROM experiment_polls",
        ] {
            assert_eq!(
                db.query_row(q, [], |r| r.get::<_, u64>(0)).unwrap(),
                expected
            );
        }
        assert_eq!(
            db.query_row(
                "SELECT answers=json_object(json_extract(data,'$.questions[0].target'),'useful') FROM experiment_polls WHERE sequence=1",
                [],
                |r| r.get::<_, u32>(0)
            )
            .unwrap(),
            1
        );
        assert_eq!(
            db.query_row("SELECT min(serial) FROM origins", [], |r| r
                .get::<_, u64>(0))
                .unwrap(),
            1
        );
    }

    fn binding(&self) -> Value {
        let bytes = fs::read(self.0.path().join("recovery.id")).unwrap();
        assert!(bytes.len() < 512);
        assert!(!String::from_utf8_lossy(&bytes).contains("CANARY"));
        serde_json::from_slice(&bytes).unwrap()
    }
}

#[test]
fn interrupted_upgrades_and_rollbacks_preserve_the_current_ledger() {
    for side in ["before", "after"] {
        let f = Fixture::new();
        f.run(&format!("upgrade_{side}"));
        f.check(1);
        assert!(f.binding()["plan"].is_object());
        if side == "before" {
            f.run("incomplete");
        }
        f.run("upgrade");
        f.run("ok");
        f.check(2);
        f.run(&format!("rollback_{side}"));
        f.check(2);
        if side == "after" {
            f.run("incomplete");
        }
        f.run("rollback");
        assert_eq!(fs::read(f.0.path().join("recovery.id")).unwrap().len(), 64);
        f.run("ok");
        f.check(3);
    }
}

#[test]
fn interrupted_disposal_never_reopens_collection() {
    for side in ["before", "after"] {
        let f = Fixture::new();
        f.run("disposable");
        f.run(&format!("cleanup_{side}"));
        assert!(f.0.path().join("WITHDRAWN").exists());
        if side == "before" {
            f.check(1);
        }
        f.run("cleanup");
        let db = f.db();
        for table in ["decisions", "origins", "experiment_polls"] {
            assert_eq!(
                db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r
                    .get::<_, u64>(0))
                    .unwrap(),
                0
            );
        }
        assert_eq!(
            db.query_row("SELECT committed FROM recovery", [], |r| r.get::<_, u64>(0))
                .unwrap(),
            1
        );
        assert!(f.0.path().join("notes/first.md").is_file());
    }
}

#[test]
fn abrupt_exit_on_either_side_of_commit_is_resolved_by_the_durable_count() {
    let f = Fixture::new();
    f.run("after");
    f.check(2);
    // A lost report is not an interrupted transaction.
    f.run("ok");
    f.check(3);
    assert_eq!(
        fs::metadata(f.0.path().join("recovery.id")).unwrap().len(),
        64
    );
    for n in 1..=4 {
        f.run("before");
        f.check(3);
        let mut a = f.binding();
        assert_eq!(a["attempt"]["failure"]["consecutive"], n);
        // Advance past the persisted deadline without changing the host clock.
        a["attempt"]["failure"]["at"] = 1.into();
        fs::write(f.0.path().join("recovery.id"), a.to_string()).unwrap();
    }
    f.run("exhausted");
    f.check(3);
    f.run("repair");
    f.check(4);
}

#[test]
fn sqlite_full_preserves_the_previous_snapshot_and_repair_resumes_in_place() {
    let f = Fixture::new();
    let first: (u64, u64) = f
        .db()
        .query_row("SELECT serial,first_seen FROM origins", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    // More private fingerprints than fit in the existing SQLite pages.
    let notes: String = (0..1400)
        .map(|n| format!("[[somatic/change]] note {n}\n\n"))
        .collect();
    fs::write(f.0.path().join("notes/many.md"), notes).unwrap();
    f.run("full");
    f.check(1);
    assert_eq!(f.binding()["attempt"]["failure"]["kind"], "storage_full");
    f.run("repair");
    f.check(2);
    let retained: (u64, u64) = f
        .db()
        .query_row(
            "SELECT serial,first_seen FROM origins WHERE serial=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(retained, first);
}
