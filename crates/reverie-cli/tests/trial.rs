//! Synthetic trial only. No scheduler or live harness.
pub mod common;
use common::*;
use rusqlite::Connection;
use serde_json::{Value, json};
use std::fs;

const TRIAL: &str =
    "\n[trial]\nretention_s = 86400\nmax_events = 128\nreview_every = 1\nwindow_s = 60\n";
const PENDING: &[&str] = &["trial", "pending", "--json"];
const REPORT: &[&str] = &["trial", "report", "--json"];
const ONCE: &[&str] = &["daemon", "--once"];

fn setup() -> Home {
    let h = Home::actors();
    h.write(POLICY, &(h.read(POLICY) + TRIAL));
    h
}
fn db(h: &Home) -> Connection {
    Connection::open(h.path("state.db")).unwrap()
}
fn read(h: &Home, cmd: &[&str]) -> Value {
    let before = snapshot(h.0.path());
    let value = serde_json::from_str(&h.ok(cmd)).unwrap();
    assert_eq!(before, snapshot(h.0.path()));
    value
}

#[test]
fn opt_in_never_grants_writer_permission_or_changes_existing_experiments() {
    let h = Home::initialized();
    let base = h.read(POLICY);
    assert!(h.invoke(REPORT, false).contains("trial_disabled"));
    for addition in [
        TRIAL.to_string(),
        format!("[harness]\nworkspace='/tmp'\ninteractive='/bin/false'\n{TRIAL}"),
    ] {
        h.write(POLICY, &format!("{base}\n{addition}"));
        assert!(h.invoke(ONCE, false).contains("invalid_consent"));
    }
    assert!(!h.path("state.db").exists());
    let h = setup();
    let valid = h.read(POLICY);
    for invalid in [
        valid.replace("review_every = 1", "review_every = 0"),
        valid.replace("max_events = 128", "max_events = 50001"),
        valid.replace("window_s = 60", "window_s = 86400"),
        valid.clone() + "notify = true\n",
        valid.clone() + "[experiment]\nmax_polls=100\nreview_every=1\nretention_s=60\n",
    ] {
        h.write(POLICY, &invalid);
        assert!(h.invoke(ONCE, false).contains("invalid_consent"));
    }
    h.write(POLICY, &valid);
    assert!(h.invoke(PENDING, false).contains("trial_not_started"));
    assert!(!h.path("state.db").exists());
    h.ok(ONCE);
    assert!(h.invoke(&["review"], false).contains("experiment_disabled"));
    assert_eq!(read(&h, REPORT)["grants"], 0);
}

#[test]
fn one_confirmed_grant_and_a_routine_have_separate_labels_without_training() {
    let h = setup();
    {
        let _daemon = h.daemon();
        h.ok(&["fake", "subscriber", "--outcome", "dismiss", "--retry"]);
    }
    let pending = read(&h, PENDING);
    let questions = pending.as_array().unwrap();
    assert_eq!(questions.len(), 2);
    assert_eq!(questions[0]["kind"], "opportunity");
    assert_eq!(questions[1]["kind"], "wake");
    assert_eq!(questions[1].as_object().unwrap().len(), 4);
    let opp = questions[0]["id"].as_str().unwrap();
    let wake = questions[1]["id"].as_str().unwrap();
    let baseline = h.delivery();
    assert_eq!(baseline["spent"], 1);
    // The idempotent feedback retry may cross a clock tick. Only the
    // original dismissal trains the threshold, which then relaxes normally.
    let elapsed: u64 = db(&h)
        .query_row(
            "SELECT json_extract(state,'$.clock.at')-completed_at
         FROM coordinator CROSS JOIN receipts WHERE generation=1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let parameters = reverie_core::PARAMETERS;
    let expected = parameters.baseline
        + 0.05 * (-(elapsed as f64) / parameters.recovery_half_life_s as f64).exp2();
    assert!((baseline["threshold"].as_f64().unwrap() - expected).abs() < 1e-12);
    assert!(
        h.invoke(&["trial", "answer", wake, "--label", "useful"], false)
            .contains("interruption_required")
    );
    h.invoke(
        &[
            "trial",
            "answer",
            opp,
            "--label",
            "useful",
            "--interrupted",
            "no",
        ],
        false,
    );
    let args = [
        "trial",
        "answer",
        wake,
        "--label",
        "useful",
        "--interrupted",
        "no",
    ];
    assert_eq!(h.ok(&args), "recorded\n");
    assert_eq!(h.ok(&args), "duplicate\n");
    let mut conflict = args;
    conflict[6] = "yes";
    assert!(h.invoke(&conflict, false).contains("conflicting_review"));
    h.ok(&["trial", "answer", opp, "--label", "useful"]);
    let wall = &questions[0]["wall"].to_string();
    let mut routine = [
        "trial",
        "routine",
        "--at",
        wall,
        "--dismissed",
        "no",
        "--card",
        "jobs/resume",
        "--card",
        "loops/backup",
    ];
    assert_eq!(h.ok(&routine), "recorded\n");
    routine.swap(7, 9);
    assert_eq!(h.ok(&routine), "duplicate\n");
    routine[5] = "yes";
    assert!(
        h.invoke(&routine, false)
            .contains("conflicting_routine_wake")
    );
    routine[7] = "unapproved";
    assert!(h.invoke(&routine, false).contains("invalid_trial_cards"));
    routine[3] = "0";
    routine[7] = "loops/backup";
    assert!(h.invoke(&routine, false).contains("outside_trial_coverage"));
    let q = read(&h, PENDING);
    let id = q[0]["id"].as_str().unwrap();
    h.ok(&[
        "trial",
        "answer",
        id,
        "--label",
        "unhelpful",
        "--interrupted",
        "yes",
    ]);
    assert_eq!(read(&h, PENDING), json!([]));
    assert_eq!(h.delivery(), baseline);
    let rep = read(&h, REPORT);
    assert_eq!(rep["mode"], "fake_writers");
    assert_eq!(rep["grants"], 1);
    assert_eq!(rep["spark"]["useful"], 1);
    assert_eq!(rep["spark"]["dismissals"], 1);
    assert_eq!(rep["spark"]["interrupted_per_known"], 0.0);
    assert_eq!(rep["routine"]["wakes"], 1);
    assert_eq!(rep["routine"]["unhelpful"], 1);
    assert_eq!(rep["routine"]["interruptions"], 1);
    assert_eq!(rep["opportunities"]["answered"], 1);
    assert_eq!(rep["spark_misses"], Value::Null);
    let out = rep.to_string();
    let raw: String = db(&h)
        .query_row("SELECT group_concat(question) FROM trial_events", [], |r| {
            r.get(0)
        })
        .unwrap();
    for secret in [
        "loops/backup",
        "jobs/resume",
        "CANARY",
        "https://",
        opp,
        wake,
        id,
        "proof_hash",
        "lease_id",
    ] {
        assert!(!out.contains(secret) && !raw.contains(secret));
    }
}

#[test]
fn grants_without_a_verified_result_are_never_counted_as_wakes() {
    let h = setup();
    let _daemon = h.daemon();
    h.ok(&["fake", "subscriber", "--disconnect"]);
    let r = read(&h, REPORT);
    assert_eq!(r["pending"], 1);
    assert_eq!(r["spark"]["wakes"], 0);
    assert_eq!(read(&h, PENDING).as_array().unwrap().len(), 1);
    h.ok(&["reconcile", "1", "--stopped", "--no-feedback"]);
    let r = read(&h, REPORT);
    assert_eq!(r["pending"], 0);
    assert_eq!(r["no_feedback"], 1);
    assert_eq!(r["spark"]["wakes"], 0);
    assert_eq!(read(&h, PENDING).as_array().unwrap().len(), 1);
}

#[test]
fn migration_sampling_pruning_and_withdrawal_are_atomic() {
    let h = Home::actors();
    h.ok(ONCE);
    let version = || {
        db(&h)
            .query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
            .unwrap()
    };
    assert_eq!(version(), 2);
    let orig = h.read(POLICY);
    let trial = orig.clone() + &TRIAL.replace("128", "2").replace("every = 1", "every = 2");
    h.write(POLICY, &trial);
    fs::rename(h.path("notes"), h.path("saved")).unwrap();
    h.invoke(ONCE, false);
    assert_eq!(version(), 2);
    fs::rename(h.path("saved"), h.path("notes")).unwrap();
    h.ok(ONCE);
    assert_eq!(version(), 10);
    assert_eq!(read(&h, PENDING), json!([]));
    h.ok(ONCE);
    let q = read(&h, PENDING);
    let id = q[0]["id"].as_str().unwrap();
    let other = setup();
    other.ok(ONCE);
    other.ok(ONCE);
    let cmd = ["trial", "answer", id, "--label", "useful"];
    assert!(other.invoke(&cmd, false).contains("unknown_or_expired"));
    h.write(POLICY, &trial.replace("window_s = 60", "window_s = 61"));
    assert!(h.invoke(&cmd, false).contains("unknown_or_expired"));
    h.write(POLICY, &trial);
    h.ok(ONCE);
    h.ok(ONCE);
    assert_eq!(read(&h, REPORT)["polls"], 2);
    assert!(h.invoke(&cmd, false).contains("unknown_or_expired"));
    db(&h)
        .execute("UPDATE trial_events SET expires=0", [])
        .unwrap();
    assert_eq!(read(&h, PENDING), json!([]));
    h.write(POLICY, &orig);
    assert!(h.invoke(REPORT, false).contains("trial_disabled"));
    h.ok(ONCE);
    assert_eq!(
        db(&h)
            .query_row("SELECT count(*) FROM trial_events", [], |r| r
                .get::<_, u32>(0))
            .unwrap(),
        0
    );
}

#[test]
fn concurrent_ratings_serialize_without_changing_receipts() {
    let h = setup();
    h.ok(ONCE);
    let list = read(&h, PENDING);
    let id = list[0]["id"].as_str().unwrap();
    let barrier = std::sync::Barrier::new(2);
    let replies = std::thread::scope(|scope| {
        let workers = ["useful", "unhelpful"].map(|label| {
            let (barrier, h) = (&barrier, &h);
            scope.spawn(move || {
                barrier.wait();
                h.command()
                    .args(["trial", "answer", id, "--label", label])
                    .output()
                    .unwrap()
            })
        });
        workers.map(|w| w.join().unwrap())
    });
    assert_eq!(replies.iter().filter(|o| o.status.success()).count(), 1);
    assert!(
        replies
            .iter()
            .any(|o| String::from_utf8_lossy(&o.stderr).contains("conflicting_review")),
        "{replies:?}"
    );
    assert_eq!(read(&h, REPORT)["opportunities"]["answered"], 1);
    assert_eq!(
        db(&h)
            .query_row("SELECT count(*) FROM receipts", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        0
    );
}

#[test]
fn paired_miss_requires_a_closed_window_and_a_complete_routine_log() {
    let h = setup();
    h.write("notes/a.md", "[[somatic/change]]");
    h.write("notes/b.md", "");
    h.ok(ONCE);
    let list = read(&h, PENDING);
    let id = list[0]["id"].as_str().unwrap();
    h.ok(&["trial", "answer", id, "--label", "useful"]);
    let complete = ["trial", "report", "--routine-complete", "--json"];
    assert!(read(&h, &complete)["spark_misses"].is_null());
    // Model the next regular poll exactly one window later without sleeping.
    let db = db(&h);
    db.execute(
        "UPDATE trial_events SET wall=wall-60,expires=expires-60",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO trial_events(scope,wall,expires,poll,continuous)
        SELECT scope,wall+60,expires+60,2,1 FROM trial_events",
        [],
    )
    .unwrap();
    h.ok(&[
        "trial",
        "routine",
        "--at",
        &list[0]["wall"].to_string(),
        "--dismissed",
        "unknown",
        "--card",
        "somatic/change",
    ]);
    assert!(read(&h, REPORT)["spark_misses"].is_null());
    let r = read(&h, &complete);
    assert_eq!(r["opportunities"]["routine_only"], 1);
    assert_eq!(r["comparable"], 1);
    assert_eq!(r["spark_misses"], 1);
    assert_eq!(r["routine_misses"], 0);
    assert_eq!(r["covered_s"], 60);
    assert!(r["routine"]["dismissed_per_known"].is_null());
    db.execute("UPDATE trial_events SET wall=wall-61 WHERE poll=2", [])
        .unwrap();
    let r = read(&h, &complete);
    assert_eq!(r["reordered"], true);
    assert_eq!(r["covered_s"], 0);
    assert!(r["spark_misses"].is_null());
}
