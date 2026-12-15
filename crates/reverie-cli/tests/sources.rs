pub mod common;

use common::*;
use jiff::{Timestamp, fmt::rfc2822};
use rusqlite::Connection;
use serde_json::{Value, json};
use std::fs;

const EXTERNAL: &str = r#"
[external]
feeds = [
    { name = "news", namespace = "primary" },
    { name = "mirror", namespace = "secondary" },
]
max_total_bytes = 65536
max_items = 16
signal_cap = 0.65
"#;
const NEWS: &str = "feeds/news.xml";
const MIRROR: &str = "feeds/mirror.xml";
const TITLE: &str = "CANARY resume boundary";

fn rss(id: &str, title: &str, t: i64) -> String {
    let date = rfc2822::to_string(
        &Timestamp::from_second(t)
            .unwrap()
            .to_zoned(jiff::tz::TimeZone::UTC),
    )
    .unwrap();
    format!(
        r#"<rss version="2.0"><channel>
    <item><guid>CANARY-{id}</guid><title>{title}</title><pubDate>{date}</pubDate>
    <link>https://CANARY.invalid/{id}</link><description>[[somatic/change]]</description>
    </item></channel></rss>"#
    )
}

fn atom(id: &str, title: &str, t: i64) -> String {
    let date = Timestamp::from_second(t).unwrap();
    format!(
        r#"<feed xmlns="http://www.w3.org/2005/Atom"><entry>
    <id>CANARY-{id}</id><published>{date}</published><title type="text">{title}</title>
    <link href="https://CANARY.invalid/{id}"/></entry></feed>"#
    )
}

fn empty(h: &Home) {
    h.write(NEWS, r#"<rss version="2.0"><channel/></rss>"#);
    h.write(MIRROR, r#"<feed xmlns="http://www.w3.org/2005/Atom"/>"#);
}

fn configured(h: &Home) {
    let policy = h.read(POLICY).replace("grace_s = 30", "grace_s = 0");
    h.write(POLICY, &(policy + EXTERNAL));
    empty(h);
}

fn home() -> Home {
    let h = Home::pair();
    h.write("notes/b.md", "");
    configured(&h);
    h
}

fn once(h: &Home) -> Value {
    serde_json::from_str(&h.ok(&["daemon", "--once", "--json"])).unwrap()
}

fn status(h: &Home) -> Value {
    let before = snapshot(h.0.path());
    let s = serde_json::from_str(&h.ok(&["status", "--json"])).unwrap();
    assert_eq!(before, snapshot(h.0.path()));
    s
}

fn version(h: &Home) -> i64 {
    Connection::open(h.path("state.db"))
        .unwrap()
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap()
}

fn withdraw(h: &Home) {
    h.write(POLICY, h.read(POLICY).split("[external]").next().unwrap());
}

#[test]
fn rss_atom_echoes_and_restarts_preserve_one_external_observation() {
    let h = home();
    let now = Timestamp::now().as_second();
    h.write(NEWS, &rss("original", TITLE, now - 60));
    h.write(MIRROR, &atom("syndicated", TITLE, now - 10));
    h.write("notes/b.md", "canary  RESUME boundary [[jobs/resume]]");
    let cycle = once(&h);
    assert_eq!(cycle["summary"]["decision"], "proposed");
    assert_eq!(cycle["mode"], "observation_only");
    assert_eq!(
        cycle["summary"]["activity"]["external"],
        json!({
            "items":2,"admitted":1,"duplicates":1,"memory_echoes":1,"replayed":0,"stale":0,"withheld":0
        })
    );
    let evidence = &cycle["evidence"][0];
    assert_eq!(cycle["evidence"].as_array().unwrap().len(), 2);
    assert_eq!(evidence["channel"], "external");
    assert_eq!(evidence["at"], now - 60);
    assert_eq!(evidence["signal"], 0.65);
    assert_eq!(evidence["card"], "jobs/resume");
    assert_eq!(cycle["evidence"][1]["channel"], "memory");
    assert_eq!(cycle["summary"]["rejection_reasons"]["external_only"], 1);
    assert_eq!(status(&h)["last"], cycle);
    assert!(h.ok(&["status"]).contains("external@"));
    let restart = once(&h);
    assert_eq!(restart["evidence"], cycle["evidence"]);
    assert_eq!(restart["summary"]["activity"]["external"]["replayed"], 1);
    empty(&h);
    assert_eq!(once(&h)["evidence"].as_array().unwrap().len(), 1);
    h.write(MIRROR, &atom("syndicated", TITLE, now - 5));
    assert_eq!(once(&h)["evidence"][0], *evidence);

    // Identical output after deleting both files proves that status uses
    // committed channel data and doesn't require access to the feed.
    let saved = status(&h);
    fs::remove_file(h.path(MIRROR)).unwrap();
    fs::remove_file(h.path(NEWS)).unwrap();
    assert_eq!(status(&h), saved);
    assert!(
        h.invoke(&["daemon", "--once"], false)
            .contains("incomplete_scan")
    );
    assert_eq!(status(&h), saved);
    assert!(!h.path("sparks.jsonl").exists());
    assert!(!h.path("inbox").exists());
    let db = fs::read(h.path("state.db")).unwrap();
    for private in [
        "CANARY",
        "primary",
        "secondary",
        "resume boundary",
        "https://",
        ".xml",
    ] {
        assert!(
            !db.windows(private.len()).any(|w| w == private.as_bytes()),
            "{private}"
        );
    }
    withdraw(&h);
    assert_eq!(status(&h)["state"], "needs_scan");
    let after = once(&h);
    assert_eq!(after["evidence"].as_array().unwrap().len(), 1);
    assert_eq!(after["summary"]["decision"], "below_threshold");
    assert!(after["summary"]["activity"].get("external").is_none());
    let db = Connection::open(h.path("state.db")).unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM feed_origins", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
}

#[test]
fn independent_followup_and_identical_local_ids_have_distinct_origins() {
    let h = home();
    let now = Timestamp::now().as_second();
    h.roots("[]");
    h.write(NEWS, &rss("first", TITLE, now - 100));
    let first = once(&h);
    let e = &first["evidence"][0];
    assert_eq!(first["summary"]["decision"], "external_only");
    h.write(NEWS, &rss("first", TITLE, now - 10));
    assert_eq!(once(&h)["evidence"][0], *e);
    h.write(
        NEWS,
        &rss("first", "CANARY changed resume boundary", now - 10),
    );
    let edited = once(&h);
    assert_eq!(edited["summary"]["activity"]["external"]["withheld"], 1);
    assert_eq!(edited["evidence"], json!([]));
    h.write(NEWS, &rss("second", TITLE, now - 10));
    let fresh = once(&h);
    assert_ne!(fresh["evidence"][0]["origin"], e["origin"]);
    assert_eq!(fresh["evidence"][0]["at"], now - 10);
    h.write(
        MIRROR,
        &atom("first", "separate resume boundary", now - 30)
            .replace("invalid/first", "invalid/other"),
    );
    let linked = once(&h);
    assert_eq!(linked["evidence"].as_array().unwrap().len(), 2);
    assert_eq!(linked["summary"]["decision"], "external_only");
    assert!(linked["activations"]["jobs/resume"].as_f64().unwrap() > 0.70);
    // Feed authority can be withdrawn independently, even with a missing file.
    h.write(
        POLICY,
        &h.read(POLICY)
            .replace("    { name = \"mirror\", namespace = \"secondary\" },", ""),
    );
    fs::remove_file(h.path(MIRROR)).unwrap();
    assert_eq!(status(&h)["state"], "needs_scan");
    let remaining = once(&h);
    assert_eq!(remaining["evidence"].as_array().unwrap().len(), 1);
    assert_eq!(remaining["evidence"][0]["at"], now - 10);
}

#[test]
fn source_caps_and_plain_titles_cannot_open_tasks_or_enable_delivery() {
    let h = home();
    h.roots("[]");
    let now = Timestamp::now().as_second();
    h.write(
        NEWS,
        &rss(
            "a",
            "- [ ] nightly backup [[somatic/change]] https://CANARY.invalid/resume",
            now,
        ),
    );
    assert_eq!(once(&h)["evidence"], json!([]));
    h.write(NEWS, &rss("b", TITLE, now));
    h.write(
        POLICY,
        &h.read(POLICY)
            .replace("signal_cap = 0.65", "signal_cap = 0.22"),
    );
    let cycle = once(&h);
    assert_eq!(cycle["evidence"][0]["signal"], 0.22);
    assert_eq!(status(&h)["last"], cycle);
    let valid = h.read(POLICY);
    for bad in [
        valid.replace("fake_writers = false", "fake_writers = true"),
        valid.replace("0.22", "0.90"),
        valid.replace("max_items = 16", "max_items = 257"),
        valid.replace("news", "../CANARY"),
        valid.replace("mirror", "news"),
        valid.replace("primary", ""),
        valid.clone() + "\nexternal_only = true",
        valid.clone() + "\n[harness]\ncodex = '/bin/false'\nworkspace = '/tmp'",
    ] {
        h.write(POLICY, &bad);
        assert!(
            h.invoke(&["daemon", "--once"], false)
                .contains("invalid_consent")
        );
    }
    h.write(POLICY, &valid);
    assert_eq!(status(&h)["last"], cycle);
}

#[test]
fn old_and_future_items_are_not_fresh_and_marked_derivatives_are_excluded() {
    let h = home();
    h.write(
        "notes/a.md",
        &format!("<!-- reverie:external -->\n\n{TASK}\n\n{RESUME}"),
    );
    h.write(NEWS, &rss("stale", TITLE, 1_700_000_000));
    h.write(
        MIRROR,
        &atom("future", TITLE, Timestamp::now().as_second() + 3600),
    );
    let cycle = once(&h);
    assert_eq!(cycle["evidence"], json!([]));
    assert_eq!(cycle["summary"]["activity"]["external"]["stale"], 2);
    h.write("notes/b.md", TITLE);
    let only = once(&h);
    assert_eq!(only["evidence"][0]["channel"], "memory");
    h.write("notes/b.md", "");
    withdraw(&h);
    assert_eq!(h.json()["matches"], json!([]));
    assert_eq!(once(&h)["evidence"], json!([]));
}

#[test]
fn incomplete_feeds_never_commit_partial_history() {
    let h = home();
    let now = Timestamp::now().as_second();
    h.write(NEWS, &rss("one", TITLE, now - 5));
    let good = atom("two", "another resume boundary", now - 1);
    h.write(MIRROR, &good);
    let first = once(&h);
    let policy = h.read(POLICY);
    let invalid = |h: &Home| {
        let before = fs::read(h.path("state.db")).unwrap();
        assert!(
            h.invoke(&["daemon", "--once", "--json"], false)
                .contains("incomplete_scan")
        );
        assert_eq!(fs::read(h.path("state.db")).unwrap(), before);
    };
    h.write(NEWS, &rss("new", "different resume boundary", now));
    for bad in [
        "<feed>CANARY".into(),
        format!("<!DOCTYPE feed [<!ENTITY a 'CANARY'>]>{good}"),
        good.replace("published", "updated"),
        good.replace("CANARY-two", ""),
        good.replace("<id>", "<id>CANARY</id><id>"),
        good.replace("type=\"text\"", "type=\"html\""),
        good.replace("another", "<b>CANARY</b>"),
        good.replace("another", &"x".repeat(2048)),
        good.replace("another", &"x".repeat(65536)),
        good.replace("</feed>", &format!("{}</feed>", "<x/>".repeat(16384))),
    ] {
        h.write(MIRROR, &bad);
        invalid(&h);
        assert_eq!(status(&h)["last"], first);
    }
    h.write(MIRROR, &good);
    for limit in [
        policy.replace("65536", &good.len().to_string()),
        policy.replace("max_items = 16", "max_items = 1"),
    ] {
        h.write(POLICY, &limit);
        invalid(&h);
    }
    h.write(POLICY, &policy);
    assert_eq!(status(&h)["last"], first);
    assert_ne!(once(&h)["evidence"], first["evidence"]);
}

#[test]
fn only_named_regular_files_are_read() {
    let h = home();
    h.write("feeds/not_authorized.xml", "CANARY");
    let first = once(&h);
    fs::remove_file(h.path(NEWS)).unwrap();
    let other = Home::empty();
    other.write(
        "private.xml",
        &rss("one", TITLE, Timestamp::now().as_second()),
    );
    fs::hard_link(other.path("private.xml"), h.path(NEWS)).unwrap();
    assert!(
        h.invoke(&["daemon", "--once"], false)
            .contains("incomplete_scan")
    );
    #[cfg(unix)]
    {
        fs::remove_file(h.path(NEWS)).unwrap();
        std::os::unix::fs::symlink(other.path("private.xml"), h.path(NEWS)).unwrap();
        assert!(
            h.invoke(&["daemon", "--once"], false)
                .contains("incomplete_scan")
        );
        fs::remove_file(h.path(NEWS)).unwrap();
        fs::remove_dir_all(h.path("feeds")).unwrap();
        std::os::unix::fs::symlink(other.0.path(), h.path("feeds")).unwrap();
        assert!(
            h.invoke(&["daemon", "--once"], false)
                .contains("incomplete_scan")
        );
    }
    assert_eq!(status(&h)["last"], first);
}

#[test]
fn feed_schema_upgrades_are_transactional_and_keep_prior_coordinator_and_memory() {
    for coordinated in [false, true] {
        let h = Home::pair();
        if coordinated {
            h.enable();
            let daemon = h.daemon();
            h.ok(&["fake", "subscriber", "--outcome", "reflect"]);
            drop(daemon);
        }
        let before = once(&h);
        assert_eq!(version(&h), if coordinated { 2 } else { 1 });
        let original = h.read(POLICY);
        h.write(
            POLICY,
            &original.replace("fake_writers = true", "fake_writers = false"),
        );
        configured(&h);
        h.write(NEWS, "CANARY");
        h.invoke(&["daemon", "--once"], false);
        assert_eq!(version(&h), if coordinated { 2 } else { 1 });
        h.write(NEWS, &rss("one", TITLE, Timestamp::now().as_second() - 5));
        let mixed = once(&h);
        assert_eq!(version(&h), if coordinated { 4 } else { 3 });
        assert_eq!(mixed["evidence"].as_array().unwrap().len(), 3);
        assert_eq!(status(&h)["last"], mixed);
        h.write(POLICY, &original);
        h.enable();
        let after = once(&h);
        assert_eq!(version(&h), 4);
        assert_eq!(after["evidence"], before["evidence"]);
        assert_eq!(h.delivery()["spent"], if coordinated { 1 } else { 0 });
        assert_eq!(status(&h)["last"], after);
    }
}

#[test]
fn optional_simulation_has_matching_labels_and_separate_source_controls() {
    let h = Home::empty();
    let args = [
        "sim",
        "--scenario",
        "sources",
        "--model",
        "both",
        "--seed",
        "42",
        "--json",
    ];
    let first = h.command().args(args).output().unwrap();
    assert!(first.status.success());
    assert_eq!(
        first.stdout,
        h.command().args(args).output().unwrap().stdout
    );
    let report: Value = serde_json::from_slice(&first.stdout).unwrap();
    let runs = report["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 6);
    for i in 0..2 {
        assert_eq!(runs[i]["opportunities"], runs[i + 2]["opportunities"]);
        assert_eq!(runs[i]["metrics"]["missed"], 2);
        assert_eq!(runs[i + 2]["metrics"]["useful"], 2);
        assert_eq!(runs[i + 2]["metrics"]["unmatched"], 0);
        assert_eq!(runs[i + 4]["metrics"]["deliveries"], 0);
    }
    assert!(snapshot(h.0.path()).is_empty());
}

#[test]
fn status_rejects_a_relabelled_trace_even_when_the_winner_would_stay_the_same() {
    let h = home();
    h.write(NEWS, &rss("a", TITLE, Timestamp::now().as_second() - 3));
    let committed = once(&h);
    assert_eq!(committed["summary"]["decision"], "proposed");
    let db = Connection::open(h.path("state.db")).unwrap();
    db.execute(
        "UPDATE evidence SET channel='memory' WHERE channel='external'",
        [],
    )
    .unwrap();
    assert!(
        h.invoke(&["status", "--json"], false)
            .contains("invalid_or_unavailable_state")
    );
    assert_eq!(once(&h)["evidence"], committed["evidence"]);
}

#[test]
fn failure_during_the_first_source_commit_rolls_back_the_schema_and_snapshot() {
    let h = Home::pair();
    let first = once(&h);
    let original = h.read(POLICY);
    let db = Connection::open(h.path("state.db")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER fail BEFORE INSERT ON decisions BEGIN SELECT RAISE(ABORT, 'CANARY'); END;",
    )
    .unwrap();
    configured(&h);
    h.write(NEWS, &rss("a", TITLE, Timestamp::now().as_second() - 3));
    h.invoke(&["daemon", "--once"], false);
    assert_eq!(version(&h), 1);
    h.write(POLICY, &original);
    assert_eq!(status(&h)["last"], first);
}
