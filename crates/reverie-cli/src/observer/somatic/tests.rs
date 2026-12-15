//! Supply the clock and sampler only to the test build. No environment
//! variable or owner-controlled file substitutes a measurement in production.
use std::{env, fs, process::Command};

use reverie_core::Reason;
use reverie_core::projection::{
    Decision,
    history::{Cycle, Reading},
    somatic::Status,
};
use rusqlite::Connection;

use super::super::{experiment, poll, show, store};
use crate::{files::Location, home};

const CONFIG: &str = r#"
[somatic]
metric = "memory_used_ratio"
card = "somatic/strain"
above = 0.75
signal_cap = 0.15

[somatic.emergency]
minimum = 0.9
sustain_s = 4
freshness_s = 3
debounce_s = 6
daily_limit = 2
"#;

#[test]
fn bounded_ratio_or_no_measurement() {
    use super::ratio;
    assert_eq!(ratio(0, 0), None);
    assert_eq!(ratio(100, 0), None);
    assert_eq!(ratio(100, 101), None);
    assert_eq!(ratio(100, 100), Some(0.0));
    assert_eq!(ratio(100, 5), Some(0.95));
}

// Run each transaction test in its own process so even concurrent tests
// cannot change one another's REVERIE_HOME or current working directory.
fn isolated(test: &str) -> Option<(Location, String)> {
    if env::var("REVERIE_SOMATIC_TEST").as_deref() != Ok(test) {
        let dir = tempfile::tempdir().unwrap();
        let result = Command::new(env::current_exe().unwrap())
            .current_dir(dir.path())
            .env("REVERIE_HOME", dir.path())
            .env("REVERIE_SOMATIC_TEST", test)
            .args([
                "--exact",
                &format!("observer::somatic::tests::{test}"),
                "--nocapture",
            ])
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        assert!(dir.path().join("state.db").is_file());
        return None;
    }
    home::init(42).unwrap();
    let original = fs::read_to_string("consent.toml")
        .unwrap()
        .replace("interval_s = 60", "interval_s = 2")
        .replace("grace_s = 30", "grace_s = 0")
        .replace("# daily_limit = 0", "daily_limit = 0");
    fs::write("consent.toml", &original).unwrap();
    Some((Location::home(false).unwrap(), original))
}

fn scan(h: &Location, wall: u64, elapsed: Option<u64>, value: Option<f64>) -> Cycle {
    let c = poll(
        h,
        &mut experiment::Session::default(),
        false,
        || Ok(Reading { wall, elapsed }),
        |_| value,
    )
    .unwrap()
    .0;
    let authority = home::authority(h).unwrap();
    let (store::Snapshot::Observed(saved, _), _) = store::status(h, &authority, wall).unwrap()
    else {
        panic!("snapshot missing");
    };
    assert_eq!(
        serde_json::to_value(&c).unwrap(),
        serde_json::to_value(saved).unwrap()
    );
    assert!(authority.cards.envelope(&c, 1).is_none());
    c
}

fn reason(c: &Cycle) -> Reason {
    c.candidates.iter().find(|s| s.emergency).unwrap().reason
}

fn expect_no_read(h: &Location, wall: u64) -> Cycle {
    poll(
        h,
        &mut experiment::Session::default(),
        false,
        || {
            Ok(Reading {
                wall,
                elapsed: None,
            })
        },
        |_| panic!("unauthorized measurement"),
    )
    .unwrap()
    .0
}

#[test]
fn observations_and_replay_do_not_debit_or_extend_a_series() {
    let Some((h, original)) = isolated("observations_and_replay_do_not_debit_or_extend_a_series")
    else {
        return;
    };
    let initial = expect_no_read(&h, 98);
    assert!(initial.summary.activity.somatic.is_none());
    let db = Connection::open("state.db").unwrap();
    assert_eq!(store::version(&db).unwrap(), 1);
    fs::write("consent.toml", original.clone() + CONFIG).unwrap();
    for t in [100, 102] {
        let c = scan(&h, t, Some(2), Some(0.9));
        assert_eq!(reason(&c), Reason::InsufficientReadings);
    }
    assert_eq!(store::version(&db).unwrap(), 5);
    let high = scan(&h, 104, Some(2), Some(0.95));
    assert_eq!(reason(&high), Reason::Winner);
    assert!(high.summary.proposed_emergency);
    assert_eq!(high.summary.proposed_score, Some(0.95));
    assert!(high.evidence.iter().all(|t| t.signal == 0.15));
    assert_eq!(high.candidates[0].origins.len(), 3);
    let mut out = vec![];
    show(&mut out, &high).unwrap();
    assert!(
        String::from_utf8(out)
            .unwrap()
            .contains("emergency somatic/strain")
    );
    let owner = home::authority(&h).unwrap();
    let before = fs::read("state.db").unwrap();
    for t in [104, 105, 107] {
        assert!(matches!(
            store::status(&h, &owner, t).unwrap().0,
            store::Snapshot::Observed(..)
        ));
    }
    for t in [103, 108] {
        assert!(matches!(
            store::status(&h, &owner, t).unwrap().0,
            store::Snapshot::NeedsScan
        ));
    }
    assert_eq!(fs::read("state.db").unwrap(), before);
    for t in [106, 108] {
        assert_eq!(reason(&scan(&h, t, Some(2), Some(0.9))), Reason::Winner);
    }
    assert!(!std::path::Path::new("sparks.jsonl").exists());
    assert_eq!(
        db.query_row("SELECT count(*) FROM somatic_readings", [], |r| r
            .get::<_, i32>(0))
            .unwrap(),
        5
    );
    let restart = scan(&h, 110, None, Some(0.96));
    assert_eq!(reason(&restart), Reason::InsufficientReadings);
    assert_eq!(restart.evidence.len(), 1);
    fs::write("consent.toml", original).unwrap();
    assert!(matches!(
        store::status(&h, &home::authority(&h).unwrap(), 110)
            .unwrap()
            .0,
        store::Snapshot::NeedsScan
    ));
    assert!(expect_no_read(&h, 112).evidence.is_empty());
    assert_eq!(
        db.query_row("SELECT count(*) FROM somatic_readings", [], |r| r
            .get::<_, i32>(0))
            .unwrap(),
        0
    );
}

#[test]
fn missing_data_clock_changes_and_consent_break_continuity() {
    let Some((h, original)) = isolated("missing_data_clock_changes_and_consent_break_continuity")
    else {
        return;
    };
    let policy = original.clone() + CONFIG;
    fs::write("consent.toml", &policy).unwrap();
    for (t, dt, value) in [
        (100, None, Some(0.99)),
        (102, Some(2), Some(0.1)),
        (104, Some(2), Some(0.99)),
        (108, Some(4), Some(0.99)),
        (110, Some(2), None),
        (112, Some(2), Some(0.99)),
        (113, Some(1), Some(f64::NAN)),
        (114, Some(1), Some(0.99)),
        (116, Some(2), Some(0.99)),
        (200, Some(2), Some(0.99)),
        (202, Some(2), Some(0.99)),
        (199, Some(2), Some(0.99)),
        (201, Some(2), Some(0.99)),
        (201, Some(0), Some(0.99)),
    ] {
        let c = scan(&h, t, dt, value);
        assert_eq!(reason(&c), Reason::InsufficientReadings, "t={t}");
        if value.is_none_or(f64::is_nan) {
            assert_eq!(c.summary.activity.somatic, Some(Status::Unavailable));
            assert!(c.evidence.is_empty());
        }
    }
    // Even a small discrepancy between clocks must respect the maximum gap.
    scan(&h, 250, None, Some(0.95));
    scan(&h, 252, Some(2), Some(0.95));
    assert_eq!(
        reason(&scan(&h, 256, Some(2), Some(0.95))),
        Reason::InsufficientReadings
    );
    // An extra wall-clock second must not complete a four-second run early.
    scan(&h, 300, None, Some(0.95));
    scan(&h, 302, Some(1), Some(0.95));
    assert_eq!(
        reason(&scan(&h, 304, Some(2), Some(0.95))),
        Reason::InsufficientReadings
    );
    assert_eq!(reason(&scan(&h, 305, Some(1), Some(0.95))), Reason::Winner);
    fs::write(
        "consent.toml",
        policy.replace("minimum = 0.9", "minimum = 0.8"),
    )
    .unwrap();
    assert_eq!(
        reason(&scan(&h, 307, Some(2), Some(0.95))),
        Reason::InsufficientReadings
    );
    fs::write(
        "consent.toml",
        policy.replace("somatic/strain", "epistemic/novelty"),
    )
    .unwrap();
    let denied = expect_no_read(&h, 309);
    assert_eq!(denied.summary.activity.somatic, Some(Status::Unapproved));
    assert!(denied.evidence.is_empty() && denied.candidates.is_empty());
}

#[test]
fn shadow_controls_and_limits_are_independent_of_routine_scoring() {
    let Some((h, original)) =
        isolated("shadow_controls_and_limits_are_independent_of_routine_scoring")
    else {
        return;
    };
    let policy = original + CONFIG;
    let quiet = policy.replace("quiet = false", "quiet = true");
    let waive = quiet.clone() + "waive_quiet = true\n";
    let mut wall = 100;
    for (config, expected) in [
        (quiet, Reason::QuietHours),
        (waive.clone(), Reason::Winner),
        (
            waive.replace("paused = false", "paused = true"),
            Reason::Paused,
        ),
        (
            waive.replace("# absolute_limit = 0", "absolute_limit = 0"),
            Reason::AbsoluteCap,
        ),
        (
            policy.replace("daily_limit = 2", "daily_limit = 0"),
            Reason::EmergencyBudget,
        ),
        (
            policy.replace("grace_s = 0", "grace_s = 10"),
            Reason::ResumeGrace,
        ),
        (
            policy.replace("max_traces = 2048", "max_traces = 2"),
            Reason::InsufficientReadings,
        ),
        (
            policy.replace("signal_cap = 0.15", "signal_cap = 0.0"),
            Reason::Winner,
        ),
    ] {
        fs::write("consent.toml", config).unwrap();
        let first = scan(&h, wall, None, Some(0.99));
        assert_ne!(first.summary.decision, Decision::Proposed);
        scan(&h, wall + 2, Some(2), Some(0.99));
        let c = scan(&h, wall + 4, Some(2), Some(0.99));
        assert_eq!(reason(&c), expected);
        if expected == Reason::InsufficientReadings {
            assert_eq!(c.evidence.len(), 2);
            assert_eq!(c.summary.activity.pruned, 1);
        }
        wall += 6;
    }
    fs::write(
        "consent.toml",
        policy.split("[somatic.emergency]").next().unwrap(),
    )
    .unwrap();
    for t in [wall, wall + 2, wall + 4] {
        let c = scan(&h, t, Some(2), Some(0.99));
        assert!(c.candidates.iter().all(|s| !s.emergency));
        assert_eq!(c.summary.decision, Decision::Rejected(Reason::DailyBudget));
    }
}

#[test]
fn approved_sensor_gain_and_words_only_affect_routine_scoring() {
    let Some((h, original)) =
        isolated("approved_sensor_gain_and_words_only_affect_routine_scoring")
    else {
        return;
    };
    let custom = "---\nid: somatic/strain\nkind: somatic\nsensors:\n  - metric: memory_used_ratio\n    above: 0.8\n    gain: 0.1\n---\nApproved";
    fs::write("lexicon/somatic/strain.md", custom).unwrap();
    let mut pins: toml::Table =
        toml::from_str(&fs::read_to_string("lexicon/approved.toml").unwrap()).unwrap();
    pins["approved"]["somatic/strain"] = reverie_core::projection::revision(custom).into();
    fs::write("lexicon/approved.toml", toml::to_string(&pins).unwrap()).unwrap();
    fs::create_dir("notes").unwrap();
    fs::write("notes/test.md", "[[somatic/strain]] CANARY").unwrap();
    let policy = original
        .replace("roots = []", r#"roots = ["notes"]"#)
        .replace("daily_limit = 0", "# daily_limit = 0")
        + CONFIG;
    fs::write("consent.toml", policy).unwrap();
    let low = scan(&h, 100, None, Some(0.8));
    assert_eq!(reason(&low), Reason::InsufficientReadings);
    assert_eq!(low.summary.proposed_score, Some(0.8));
    assert_eq!(
        low.evidence
            .iter()
            .find(|t| t.sample.is_some())
            .unwrap()
            .signal,
        0.0
    );
    for t in [102, 104, 106] {
        let c = scan(&h, t, Some(2), Some(0.94));
        assert!(c.candidates[0].emergency);
        assert!((c.evidence.last().unwrap().signal - 0.094).abs() < 1e-12);
        if t == 106 {
            assert_eq!(reason(&c), Reason::Winner);
            assert_eq!(c.summary.proposed_score, Some(0.94));
            let direct = &c.candidates[0].origins;
            assert_eq!(direct.len(), 3);
            assert!(
                c.evidence
                    .iter()
                    .filter(|e| direct.contains(&e.origin))
                    .all(|e| e.sample.is_some())
            );
            assert!(
                c.candidates
                    .iter()
                    .any(|r| !r.emergency && r.reason == Reason::Outranked)
            );
        }
    }
    fs::write("lexicon/approved.toml", "[approved]\n").unwrap();
    let withdrawn = expect_no_read(&h, 108);
    assert_eq!(withdrawn.summary.activity.somatic, Some(Status::Unapproved));
    assert!(withdrawn.evidence.is_empty());
}

mod mixed;
