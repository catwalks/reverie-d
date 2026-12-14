//! Process tests never opt in to sampling the test machine. The private
//! observer unit tests supply synthetic ratios to the physical adapter.
pub mod common;
use common::*;
use rusqlite::Connection;
use serde_json::Value;

const CONFIG: &str = r#"
[somatic]
metric = "memory_used_ratio"
card = "somatic/strain"
above = 0.80
signal_cap = 0.4

[somatic.emergency]
minimum = 0.95
sustain_s = 120
freshness_s = 90
debounce_s = 1800
daily_limit = 2
"#;

const FEED: &str = r#"
[external]
feeds = [{name = "local", namespace = "publisher"}]
max_total_bytes = 65536
max_items = 8
signal_cap = 0.65"#;

fn version(h: &Home) -> u32 {
    Connection::open(h.path("state.db"))
        .unwrap()
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap()
}

#[test]
fn dry_run_and_an_unapproved_sensor_never_collect() {
    let h = Home::pair();
    let before = h.ok(&["dry-run", "--json"]);
    let policy = h.read(POLICY) + CONFIG;
    h.write(POLICY, &policy);
    assert_eq!(before, h.ok(&["dry-run", "--json"]));
    assert!(!h.path("state.db").exists());
    h.write(POLICY, &policy.replace("somatic/strain", "jobs/resume"));
    let c: Value = serde_json::from_str(&h.ok(&["daemon", "--once", "--json"])).unwrap();
    assert_eq!(c["summary"]["activity"]["somatic"], "unapproved");
    assert_eq!(c["mode"], "observation_only");
    assert!(
        c["evidence"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t["channel"] == "memory")
    );
    assert!(
        c["candidates"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c.get("emergency").is_none())
    );
    assert!(h.ok(&["status"]).contains("memory_used_ratio=unapproved"));
    assert!(!h.path("inbox").exists());
}

#[test]
fn combined_policy_keeps_preview_and_delivery_separate() {
    let h = Home::pair();
    let preview = h.ok(&["dry-run", "--json"]);
    let policy = h.read(POLICY).replace("grace_s = 30", "grace_s = 0") + CONFIG + FEED;
    h.write(POLICY, &policy);
    assert_eq!(preview, h.ok(&["dry-run", "--json"]));
    assert!(!h.path("state.db").exists());

    // No approved metric card. A memory-only proposal inside a combined
    // scan cannot enable a writer, even with no optional evidence left.
    h.write(POLICY, &policy.replace("somatic/strain", "jobs/resume"));
    h.write(
        "feeds/local.xml",
        r#"<feed xmlns="http://www.w3.org/2005/Atom"/>"#,
    );
    let poll: Value = serde_json::from_str(&h.ok(&["daemon", "--once", "--json"])).unwrap();
    assert_eq!(poll["mode"], "observation_only");
    assert_eq!(poll["summary"]["decision"], "proposed");
    assert_eq!(poll["summary"]["activity"]["somatic"], "unapproved");
    assert_eq!(poll["summary"]["activity"]["external"]["items"], 0);
    std::fs::remove_file(h.path("feeds/local.xml")).unwrap();
    let status: Value = serde_json::from_str(&h.ok(&["status", "--json"])).unwrap();
    assert_eq!(status["last"], poll);
    assert!(status.get("delivery").is_none());
    assert!(!h.path("inbox").exists());
    assert!(!h.path("sparks.jsonl").exists());
}

#[test]
fn malformed_controls_and_mixed_authority_fail_before_opening_the_database() {
    let h = Home::initialized();
    let valid = h.read(POLICY) + CONFIG;
    for invalid in [
        valid.replace("memory_used_ratio", "CANARY"),
        valid.replace("somatic/strain", "../CANARY"),
        valid.replace("above = 0.80", "above = nan"),
        valid.replace("signal_cap = 0.4", "signal_cap = 2.0"),
        valid.replace("minimum = 0.95", "minimum = 0.0"),
        valid.replace("sustain_s = 120", "sustain_s = 86400"),
        valid.replace("freshness_s = 90", "freshness_s = 0"),
        valid.replace("debounce_s = 1800", "debounce_s = 0"),
        valid.replace("daily_limit = 2", "daily_limit = 9"),
        valid.replace("max_traces = 2048", "max_traces = 1"),
        valid.replace("fake_writers = false", "fake_writers = true"),
        valid.clone() + "\nprogram = 'CANARY'",
        valid.clone() + "\n[harness]\nworkspace = '/tmp'\ncodex = '/bin/false'",
        valid.replace("fake_writers = false", "fake_writers = true") + FEED,
        valid.clone() + FEED + "\n[harness]\nworkspace = '/tmp'\ncodex = '/bin/false'",
        valid.clone() + FEED + "\nexternal_only = true",
    ] {
        h.write(POLICY, &invalid);
        assert!(
            h.invoke(&["daemon", "--once"], false)
                .contains("invalid_consent")
        );
        assert!(!h.path("state.db").exists());
    }
}

#[test]
fn schema_preserves_writer_state_and_rolls_back_on_failure() {
    let h = Home::actors();
    let daemon = h.daemon();
    h.ok(&["fake", "subscriber", "--outcome", "explore"]);
    drop(daemon);
    let original = h.read(POLICY);
    let before = h.delivery();
    assert_eq!(before["spent"], 1);
    assert_eq!(version(&h), 2);
    let observer = original.replace("fake_writers = true", "fake_writers = false");
    let sensor = observer.clone() + &CONFIG.replace("somatic/strain", "disabled/card");
    h.write(POLICY, &sensor);
    let db = Connection::open(h.path("state.db")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER fail BEFORE INSERT ON decisions BEGIN SELECT RAISE(ABORT,'CANARY'); END;",
    )
    .unwrap();
    h.invoke(&["daemon", "--once"], false);
    assert_eq!(version(&h), 2);
    db.execute_batch("DROP TRIGGER fail").unwrap();
    h.ok(&["daemon", "--once"]);
    assert_eq!(version(&h), 6);
    assert_eq!(h.delivery()["spent"], before["spent"]);
    h.write(POLICY, &original);
    h.ok(&["daemon", "--once"]);
    assert_eq!(h.delivery()["spent"], before["spent"]);
    assert_eq!(h.delivery()["generation"], before["generation"]);
}

#[test]
fn simulation_separates_measurement_and_permission() {
    let h = Home::empty();
    let args = [
        "sim",
        "--scenario",
        "somatic",
        "--model",
        "both",
        "--seed",
        "42",
        "--json",
    ];
    let a = h.command().args(args).output().unwrap();
    assert!(a.status.success());
    assert_eq!(a.stdout, h.command().args(args).output().unwrap().stdout);
    let report: Value = serde_json::from_slice(&a.stdout).unwrap();
    let runs = report["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 6);
    for i in 0..2 {
        assert_eq!(runs[i]["metrics"]["deliveries"], 0);
        assert_eq!(runs[i + 2]["metrics"]["deliveries"], 0);
        let authorized = &runs[i + 4];
        assert_eq!(authorized["metrics"]["useful"], 2);
        assert_eq!(authorized["metrics"]["unmatched"], 0);
        let winners: Vec<_> = authorized["trace"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t["winner"]["emergency"] == true)
            .map(|t| t["at"].as_u64().unwrap())
            .collect();
        assert_eq!(winners, [14, 20]);
    }
    assert!(snapshot(h.0.path()).is_empty());
}
