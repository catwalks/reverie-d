//! Isolated local reviews. Real RAM is never authorized in these processes.
pub mod common;
use common::*;
use rusqlite::Connection;
use serde_json::{Value, json};
use std::process::Stdio;

const EXPERIMENT: &str = r#"
[experiment]
retention_s = 604800
max_polls = 10080
review_every = 1
"#;
const FEED: &str = r#"
[external]
feeds = [{name = "news", namespace = "example"}]
max_total_bytes = 65536
max_items = 8
signal_cap = 0.65
"#;
const CHANNELS: &[&str] = &["shadow", "--channels", "--json"];
const LIST: &[&str] = &["review", "--json"];

fn configure(h: &Home, extra: &str) {
    h.write(
        POLICY,
        &(h.read(POLICY).replace("grace_s = 30", "grace_s = 0") + EXPERIMENT + extra),
    );
}

fn read(h: &Home, args: &[&str]) -> Value {
    let before = snapshot(h.0.path());
    let result = serde_json::from_str(&h.ok(args)).unwrap();
    assert_eq!(before, snapshot(h.0.path()));
    result
}

fn scan(h: &Home) -> Value {
    serde_json::from_str(&h.ok(&["daemon", "--once", "--json"])).unwrap()
}

fn db(h: &Home) -> Connection {
    Connection::open(h.path("state.db")).unwrap()
}

fn records(h: &Home) -> Vec<String> {
    db(h)
        .prepare("SELECT data FROM experiment_polls ORDER BY sequence")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn explicit_opt_in_never_enables_inputs_or_delivery() {
    let h = Home::initialized();
    for args in [LIST, CHANNELS] {
        assert!(h.invoke(args, false).contains("experiment_disabled"));
    }
    let original = h.read(POLICY);
    let policy = original.clone() + EXPERIMENT;
    for invalid in [
        policy.replace("review_every = 1", "review_every = 0"),
        policy.replace("604800", "0"),
        policy.replace("10080", "50001"),
        policy.replace("fake_writers = false", "fake_writers = true"),
        policy.clone() + "external_only = true",
        policy.clone() + "[harness]\nworkspace = '/tmp'\ncodex = '/bin/false'",
    ] {
        h.write(POLICY, &invalid);
        assert!(
            h.invoke(&["daemon", "--once"], false)
                .contains("invalid_consent")
        );
    }
    h.write(POLICY, &policy);
    assert_eq!(read(&h, LIST), json!([]));
    assert_eq!(read(&h, CHANNELS)["polls"], 0);
    assert!(!h.path("state.db").exists());
    assert_eq!(scan(&h)["summary"]["decision"], "no_memory_files");
    let prompt = &read(&h, LIST)[0];
    assert_eq!(prompt["cards"], json!([]));
    let id = prompt["id"].as_str().unwrap();
    h.ok(&["review", id, "--label", "useful"]);
    let report = read(&h, CHANNELS);
    assert_eq!(report["arms"].as_object().unwrap().len(), 1);
    assert_eq!(report["arms"]["memory_only"]["useful_missed"], 1);
    assert_eq!(report["arms"]["memory_only"]["proposals"], 0);
    assert!(!h.path("sparks.jsonl").exists() && !h.path("inbox").exists());
    h.write(POLICY, &original);
    assert!(h.invoke(LIST, false).contains("experiment_disabled"));
    scan(&h);
    assert!(records(&h).is_empty());
    h.write(POLICY, &policy);
    scan(&h);
    assert!(
        h.invoke(&["review", id, "--label", "useful"], false)
            .contains("unknown_or_expired_review")
    );
}

#[test]
fn one_blind_judgment_scores_matching_and_suppressed_choices_without_training() {
    let h = Home::pair();
    let before = h.json();
    h.write("notes/b.md", "");
    configure(&h, FEED);
    let now = jiff::Timestamp::now();
    h.write(
        "feeds/news.xml",
        &format!(
            r#"<feed xmlns="http://www.w3.org/2005/Atom"><entry>
    <id>CANARY-ID</id><published>{now}</published><title>CANARY resume boundary</title>
    </entry></feed>"#
        ),
    );
    let cycle = scan(&h);
    assert_eq!(cycle["summary"]["decision"], "proposed");
    let questions = read(&h, LIST);
    let rows = questions.as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(read(&h, &["review", "--limit", "1", "--json"])[0], rows[0]);
    for row in rows {
        assert_eq!(row.as_object().unwrap().len(), 4);
        assert!(row["wall"].is_number() && row["emergency"] == false);
    }
    let pair = rows
        .iter()
        .find(|q| q["cards"].as_array().unwrap().len() == 2)
        .unwrap();
    let id = pair["id"].as_str().unwrap();
    let single = rows.iter().find(|q| *q != pair).unwrap();
    let private = records(&h);
    let status = h.ok(&["status", "--json"]);
    let timing = h.ok(&["shadow", "--json"]);
    assert_eq!(
        h.ok(&["review", id, "--label", "useful"]).trim(),
        "recorded"
    );
    assert_eq!(
        h.ok(&["review", id, "--label", "useful"]).trim(),
        "duplicate"
    );
    assert!(
        h.invoke(&["review", id, "--label", "unhelpful"], false)
            .contains("conflicting_review")
    );
    h.ok(&[
        "review",
        single["id"].as_str().unwrap(),
        "--label",
        "useful",
    ]);
    assert_eq!(read(&h, LIST), json!([]));
    assert_eq!(private, records(&h));
    assert_eq!(status, h.ok(&["status", "--json"]));
    assert_eq!(timing, h.ok(&["shadow", "--json"]));
    let report = read(&h, CHANNELS);
    let base = &report["arms"]["memory_only"];
    let feed = &report["arms"]["memory_feed"];
    assert_eq!(report["answered"], 2);
    assert_eq!(base["useful_missed"], 2);
    assert_eq!(feed["added"], 1);
    assert_eq!(feed["useful_proposed"], 1);
    assert_eq!(feed["useful_missed"], 1);
    for secret in [
        "jobs/resume",
        "loops/backup",
        "CANARY",
        "resume boundary",
        id,
    ] {
        assert!(!private[0].contains(secret) && !report.to_string().contains(secret));
    }
    assert_eq!(scan(&h)["threshold"], before["threshold"]);
    assert_eq!(read(&h, CHANNELS)["arms"]["memory_feed"]["repeated"], 1);
    std::fs::remove_file(h.path("feeds/news.xml")).unwrap();
    std::fs::remove_file(h.path("notes/a.md")).unwrap();
    assert_eq!(read(&h, CHANNELS)["polls"], 2);
    assert_eq!(read(&h, LIST).as_array().unwrap().len(), 2);
}

#[test]
fn current_scope_count_age_and_poll_sampling_bound_the_queue() {
    let h = Home::pair();
    configure(&h, "");
    let policy = h
        .read(POLICY)
        .replace("10080", "2")
        .replace("review_every = 1", "review_every = 2");
    h.write(POLICY, &policy);
    scan(&h);
    assert_eq!(read(&h, LIST), json!([]));
    scan(&h);
    let q = read(&h, LIST);
    let id = q[0]["id"].as_str().unwrap();
    assert_eq!(read(&h, CHANNELS)["sampled_polls"], 1);
    h.write(POLICY, &policy.replace("quiet = false", "quiet = true"));
    assert_eq!(read(&h, LIST), json!([]));
    assert_eq!(read(&h, CHANNELS)["polls"], 0);
    assert!(
        h.invoke(&["review", id, "--label", "useful"], false)
            .contains("unknown_or_expired_review")
    );
    h.write(POLICY, &policy);
    scan(&h);
    scan(&h);
    assert_eq!(records(&h).len(), 2);
    assert_eq!(read(&h, CHANNELS)["sampled_polls"], 1);
    assert!(
        h.invoke(&["review", id, "--label", "useful"], false)
            .contains("unknown_or_expired_review")
    );
    let latest = read(&h, LIST);
    let id = latest[0]["id"].as_str().unwrap();
    db(&h)
        .execute("UPDATE experiment_polls SET expires=0", [])
        .unwrap();
    assert_eq!(read(&h, CHANNELS)["polls"], 0);
    assert_eq!(read(&h, LIST), json!([]));
    assert!(
        h.invoke(&["review", id, "--label", "unsure"], false)
            .contains("unknown_or_expired_review")
    );
    scan(&h);
    assert_eq!(records(&h).len(), 1);
}

#[test]
fn concurrent_reviewers_and_foreign_ids_cannot_overwrite_a_label() {
    let h = Home::pair();
    let other = Home::pair();
    for home in [&h, &other] {
        configure(home, "");
        scan(home);
    }
    let q = read(&h, LIST);
    let id = q[0]["id"].as_str().unwrap();
    assert!(
        other
            .invoke(&["review", id, "--label", "useful"], false)
            .contains("unknown_or_expired_review")
    );
    let children = ["unsure", "unhelpful"].map(|label| {
        h.command()
            .args(["review", id, "--label", label])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    });
    let results = children.map(|p| p.wait_with_output().unwrap());
    assert_eq!(results.iter().filter(|r| r.status.success()).count(), 1);
    let rejected = results.iter().find(|r| !r.status.success()).unwrap();
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("conflicting_review"));
    assert_eq!(read(&h, CHANNELS)["answered"], 1);
    assert_eq!(read(&other, CHANNELS)["answered"], 0);
}

#[test]
fn trial_migration_and_poll_roll_back_together() {
    let h = Home::pair();
    scan(&h);
    let db = db(&h);
    let version = || {
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, usize>(0))
            .unwrap()
    };
    assert_eq!(version(), 1);
    configure(&h, "");
    db.execute_batch(
        "CREATE TRIGGER fail BEFORE INSERT ON decisions BEGIN SELECT RAISE(ABORT,'CANARY'); END;",
    )
    .unwrap();
    h.invoke(&["daemon", "--once"], false);
    assert_eq!(version(), 1);
    assert_eq!(read(&h, CHANNELS)["polls"], 0);
    db.execute_batch("DROP TRIGGER fail").unwrap();
    scan(&h);
    assert_eq!(version(), 7);
    assert_eq!(read(&h, CHANNELS)["polls"], 1);
    db.execute_batch("CREATE TRIGGER fail BEFORE UPDATE OF data ON experiment_polls BEGIN SELECT RAISE(ABORT,'CANARY'); END;").unwrap();
    let before = h.ok(&["status", "--json"]);
    h.write("notes/a.md", "");
    h.invoke(&["daemon", "--once"], false);
    assert_eq!(before, h.ok(&["status", "--json"]));
    assert_eq!(read(&h, CHANNELS)["polls"], 1);
}

#[test]
fn a_different_target_and_a_lost_proposal_are_distinct() {
    let h = Home::pair();
    h.write("notes/a.md", "- [ ] [[loops/backup]]");
    h.write("notes/b.md", "");
    let base = h.read(POLICY).replace("grace_s = 30", "grace_s = 0") + EXPERIMENT + FEED;
    h.write(POLICY, &base);
    let publish = |t| {
        h.write(
            "feeds/news.xml",
            &format!(
                r#"<feed xmlns="http://www.w3.org/2005/Atom"><entry>
    <id>CANARY-{t}</id><published>{t}</published><title>CANARY resume boundary</title>
    </entry></feed>"#
            ),
        )
    };
    publish(jiff::Timestamp::now());
    scan(&h);
    let r = read(&h, CHANNELS);
    assert_eq!(r["arms"]["memory_only"]["proposals"], 1);
    assert_eq!(r["arms"]["memory_feed"]["changed"], 1);
    assert_eq!(r["arms"]["memory_feed"]["lost"], 0);
    h.write(POLICY, &base.replace("max_traces = 2048", "max_traces = 1"));
    // The retained note must be older than the article to exercise pruning.
    db(&h)
        .execute("UPDATE origins SET first_seen=first_seen-10", [])
        .unwrap();
    scan(&h);
    let r = read(&h, CHANNELS);
    assert_eq!(r["polls"], 1);
    assert_eq!(r["arms"]["memory_only"]["proposals"], 1);
    assert_eq!(r["arms"]["memory_feed"]["lost"], 1);
    assert_eq!(r["arms"]["memory_feed"]["changed"], 0);
    assert_eq!(r["arms"]["memory_feed"]["pruned_polls"], 1);
}

#[test]
fn returning_to_delivery_purges_experiment_without_resetting_the_writer() {
    let h = Home::actors();
    let daemon = h.daemon();
    h.ok(&["fake", "subscriber", "--outcome", "explore"]);
    drop(daemon);
    let original = h.read(POLICY);
    let before = h.delivery();
    assert_eq!(before["spent"], 1);
    h.write(
        POLICY,
        &(original.replace("fake_writers = true", "fake_writers = false") + EXPERIMENT),
    );
    scan(&h);
    assert_eq!(
        db(&h)
            .query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        8
    );
    let q = read(&h, LIST);
    let id = q[0]["id"].as_str().unwrap();
    h.ok(&["review", id, "--label", "unhelpful"]);
    assert_eq!(read(&h, CHANNELS)["answered"], 1);
    h.write(POLICY, &original);
    h.ok(&["daemon", "--once"]);
    assert!(records(&h).is_empty());
    let after = h.delivery();
    for key in ["spent", "generation"] {
        assert_eq!(before[key], after[key]);
    }
}
