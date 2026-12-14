//! Exercise real Markdown, Atom, approval checks and SQLite with synthetic RAM.
use super::*;
use reverie_core::{Channel, Model, projection::revision};

const FEED: &str = r#"
[external]
feeds = [{name = "local", namespace = "publisher"}]
max_total_bytes = 65536
max_items = 8
signal_cap = 0.65
"#;
const FILE: &str = "feeds/local.xml";

fn setup(test: &str) -> Option<(Location, String, String)> {
    let (h, original) = isolated(&format!("mixed::{test}"))?;
    fs::create_dir("feeds").unwrap();
    fs::create_dir("notes").unwrap();
    fs::create_dir("lexicon/loops").unwrap();
    let mut pins: toml::Table =
        toml::from_str(&fs::read_to_string("lexicon/approved.toml").unwrap()).unwrap();
    for (card, header) in [
        (
            "loops/cache",
            "kind: open_loop\naliases: [cache]\nrelated: [somatic/ram]",
        ),
        (
            "somatic/ram",
            "kind: somatic\naliases: [ram, memory pressure]",
        ),
    ] {
        let body = format!("---\nid: {card}\n{header}\n---\nApproved");
        fs::write(format!("lexicon/{card}.md"), &body).unwrap();
        pins["approved"]
            .as_table_mut()
            .unwrap()
            .insert(card.into(), revision(&body).into());
    }
    fs::write("lexicon/approved.toml", toml::to_string(&pins).unwrap()).unwrap();
    let memory = original
        .replace("roots = []", r#"roots = ["notes"]"#)
        .replace("daily_limit = 0", "# daily_limit = 0");
    Some((h, memory, CONFIG.replace("somatic/strain", "somatic/ram")))
}

fn publish(title: &str, times: &[i64]) {
    let mut xml = String::from(r#"<feed xmlns="http://www.w3.org/2005/Atom">"#);
    for &t in times {
        let date = jiff::Timestamp::from_second(t).unwrap();
        xml.push_str(&format!(
            "<entry><id>CANARY-{t}</id><published>{date}</published><title>{title}</title></entry>"
        ));
    }
    fs::write(FILE, xml + "</feed>").unwrap();
}

#[test]
fn three_origins_match_the_simulator_and_withdraw_independently() {
    let Some((h, memory, ram)) =
        setup("three_origins_match_the_simulator_and_withdraw_independently")
    else {
        return;
    };
    let ram = ram
        .replace("above = 0.75", "above = 0.30")
        .replace("signal_cap = 0.15", "signal_cap = 1.0");
    let feed = memory.clone() + FEED;
    fs::write("notes/a.md", "- [ ] Inspect cache").unwrap();
    publish("CANARY ram", &[100]);
    fs::write("consent.toml", &feed).unwrap();
    let first = expect_no_read(&h, 100);
    assert_eq!(first.summary.proposed_score, None);
    let db = Connection::open("state.db").unwrap();
    assert_eq!(store::version(&db).unwrap(), 3);
    fs::write("consent.toml", feed.clone() + &ram).unwrap();
    let c = scan(&h, 102, Some(2), Some(0.4));
    assert_eq!(store::version(&db).unwrap(), 5);
    assert_eq!(c.summary.activity.external.as_ref().unwrap().replayed, 1);
    assert_eq!(c.summary.activity.somatic, Some(Status::Sampled));
    assert_eq!(c.mode, "observation_only");
    let winner = c
        .candidates
        .iter()
        .find(|s| s.reason == Reason::Winner)
        .unwrap();
    assert_eq!(winner.cards, ["loops/cache", "somatic/ram"]);
    assert_eq!(winner.origins.len(), 3);
    for channel in [Channel::Memory, Channel::External, Channel::Somatic] {
        let t = c.evidence.iter().find(|t| t.channel == channel).unwrap();
        assert!(t.selected && winner.origins.contains(&t.origin));
        if channel != Channel::Somatic {
            assert_eq!(t.at, 100);
            assert!(first.evidence.iter().any(|e| e.origin == t.origin));
        }
    }
    let runs = reverie_core::run("mixed", Model::Decay, 42, None).unwrap();
    let combined = runs.iter().find(|r| r.variant == "combined").unwrap();
    let simulated = combined
        .trace
        .iter()
        .find(|d| d.at == 8)
        .unwrap()
        .winner
        .as_ref()
        .unwrap();
    assert_eq!(winner.score, simulated.score);

    let missing = scan(&h, 104, Some(2), None);
    assert_eq!(missing.summary.activity.somatic, Some(Status::Unavailable));
    assert_eq!(missing.evidence.len(), 2);
    assert!(missing.summary.proposed_score.is_none());
    fs::write("consent.toml", memory.clone() + &ram).unwrap();
    fs::remove_file(FILE).unwrap();
    let local = scan(&h, 106, Some(2), Some(0.4));
    assert!(local.summary.activity.external.is_none());
    assert!(local.summary.proposed_score.is_none());
    assert_eq!(
        db.query_row("SELECT count(*) FROM feed_origins", [], |r| r
            .get::<_, usize>(0))
            .unwrap(),
        0
    );
    fs::write("consent.toml", memory).unwrap();
    let last = expect_no_read(&h, 108);
    assert_eq!(last.evidence.len(), 1);
    assert_eq!(
        (last.evidence[0].channel, last.evidence[0].at),
        (Channel::Memory, 100)
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM somatic_readings", [], |r| r
            .get::<_, usize>(0))
            .unwrap(),
        0
    );
}

#[test]
fn same_tick_headlines_can_neither_supply_nor_hide_an_emergency() {
    let Some((h, memory, ram)) =
        setup("same_tick_headlines_can_neither_supply_nor_hide_an_emergency")
    else {
        return;
    };
    fs::write("consent.toml", memory.clone() + FEED + &ram).unwrap();
    let title = "CANARY memory pressure";
    fs::write("notes/copy.md", format!("{title} [[somatic/ram]]")).unwrap();
    for (i, wall) in [100, 102, 104].into_iter().enumerate() {
        publish(title, &[100, 102, 104][..=i]);
        let c = scan(&h, wall, (i > 0).then_some(2), Some(0.95));
        assert_eq!(
            c.summary.activity.external.as_ref().unwrap().memory_echoes,
            1
        );
        assert_eq!(c.evidence.len(), 2 * (i + 1));
        assert!(
            c.evidence
                .iter()
                .all(|e| e.selected == (e.channel == Channel::External))
        );
        let routine = c.candidates.iter().find(|s| !s.emergency).unwrap();
        assert_eq!(routine.reason, Reason::ExternalOnly);
        let direct = c.candidates.iter().find(|s| s.emergency).unwrap();
        assert_eq!(direct.origins.len(), i + 1);
        for e in &c.evidence {
            assert_eq!(
                direct.origins.contains(&e.origin),
                e.channel == Channel::Somatic
            );
        }
        assert_eq!(c.summary.proposed_emergency, i == 2);
        if i == 2 {
            assert!(routine.score > direct.score);
            assert_eq!(c.summary.proposed_score, Some(0.95));
        }
        assert!(!serde_json::to_string(&c).unwrap().contains("CANARY"));
    }
    let restart = scan(&h, 106, None, Some(0.95));
    assert_eq!(reason(&restart), Reason::InsufficientReadings);
    assert_eq!(
        restart.summary.activity.external.as_ref().unwrap().replayed,
        3
    );
    fs::write("consent.toml", memory + FEED).unwrap();
    let feed = expect_no_read(&h, 108);
    assert_eq!(
        feed.summary.decision,
        Decision::Rejected(Reason::ExternalOnly)
    );
    assert!(feed.evidence.iter().all(|t| t.channel == Channel::External));
    assert!(
        !fs::read("state.db")
            .unwrap()
            .windows(6)
            .any(|w| w == b"CANARY")
    );
}

#[test]
fn failed_poll_and_shared_pruning_cannot_complete_a_series() {
    let Some((h, memory, ram)) = setup("failed_poll_and_shared_pruning_cannot_complete_a_series")
    else {
        return;
    };
    let policy = memory + FEED + &ram;
    fs::write(
        "consent.toml",
        policy.replace("max_traces = 2048", "max_traces = 3"),
    )
    .unwrap();
    let title = "CANARY memory pressure";
    publish(title, &[100]);
    scan(&h, 100, None, Some(0.95));
    scan(&h, 102, Some(2), Some(0.95));
    let partial = scan(&h, 104, Some(2), Some(0.95));
    // At 100 the headline beats the routine RAM signal in the shared limit.
    assert_eq!(partial.summary.activity.pruned, 1);
    assert_eq!(partial.evidence.len(), 3);
    assert_eq!(partial.candidates[0].origins.len(), 2);
    assert_eq!(reason(&partial), Reason::InsufficientReadings);

    let owner = home::authority(&h).unwrap();
    let db = Connection::open("state.db").unwrap();
    db.execute_batch(
        "CREATE TRIGGER fail BEFORE INSERT ON decisions BEGIN SELECT RAISE(ABORT,'CANARY'); END;",
    )
    .unwrap();
    for broken in [true, false] {
        if broken {
            fs::write(FILE, "<feed>").unwrap();
        } else {
            publish(title, &[100, 106]);
        }
        let result = poll(
            &h,
            || {
                Ok(Reading {
                    wall: 106,
                    elapsed: Some(2),
                })
            },
            |_| Some(0.95),
        );
        let err = result.unwrap_err().to_string();
        assert_eq!(err.contains("incomplete_scan"), broken);
        assert!(!err.contains("CANARY"));
        let (store::Snapshot::Observed(last, _), _) = store::status(&h, &owner, 106).unwrap()
        else {
            panic!("lost prior snapshot");
        };
        assert_eq!(
            serde_json::to_value(last).unwrap(),
            serde_json::to_value(&partial).unwrap()
        );
    }
    db.execute_batch("DROP TRIGGER fail").unwrap();
    let after = scan(&h, 108, Some(4), Some(0.95));
    assert_eq!(
        after.summary.activity.external.as_ref().unwrap().admitted,
        1
    );
    assert_eq!(after.candidates[0].origins.len(), 1);
    assert_eq!(reason(&after), Reason::InsufficientReadings);
}
