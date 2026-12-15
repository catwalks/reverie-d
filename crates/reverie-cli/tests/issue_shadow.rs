pub mod common;

use common::*;
use rusqlite::Connection;
use serde_json::{Value, json};

fn home() -> Home {
    let h = Home::actors();
    h.approve(
        "loops/backup",
        &BACKUP_CARD.replace("[jobs/resume]", "[jobs/resume, jobs/timer]"),
    );
    h.approve(
        "jobs/timer",
        "---\nid: jobs/timer\nkind: concept\naliases: [timer drift]\n---\nPrivate timer card",
    );
    h.write("notes/a.md", "- [ ] Alpha [[loops/backup]]");
    h.write("notes/b.md", "Beta [[jobs/resume]] timer drift CANARY");
    h
}

fn report(h: &Home) -> Value {
    let before = snapshot(h.0.path());
    let text = h.ok(&["shadow", "--issue", "--json"]);
    for secret in [
        "CANARY",
        "Private timer",
        "loops/backup",
        "jobs/",
        "ref_",
        "scope",
        "lease_id",
        "owner",
        "fingerprint",
    ] {
        assert!(!text.contains(secret), "{text}");
    }
    assert_eq!(before, snapshot(h.0.path()));
    serde_json::from_str(&text).unwrap()
}

fn complete(h: &Home, outcome: &str, clue: &str) {
    let output = h.ok(&["fake", "subscriber", "--outcome", outcome, "--retry"]);
    let rows: Vec<Value> = output
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(rows[0]["envelope"]["core"], "loops/backup");
    assert_eq!(rows[0]["envelope"]["cards"][0]["lexicon_id"], clue);
    assert_eq!(rows[1]["completion"], outcome);
    assert_eq!(rows[1], rows[2]);
}

#[test]
fn disagreement_cannot_cancel_a_grant_or_change_its_feedback() {
    let h = home();
    let first = h.daemon();
    complete(&h, "reflect", "jobs/resume");
    let initial = report(&h);
    assert_eq!(initial["polls"], 1);
    assert_eq!(initial["disagreements"], json!([]));
    drop(first);

    let second = h.daemon();
    let offered = report(&h);
    assert_eq!(
        offered["proposals"],
        json!({"total":2,"would_suppress":1,"would_replace":0})
    );
    assert_eq!(offered["grants"]["total"], 1);
    assert_eq!(offered["disagreements"][0]["stage"], "poll");
    assert!(h.delivery()["offer"].is_object());

    complete(&h, "explore", "jobs/timer");
    let view = h.delivery();
    assert_eq!(view["generation"], 2);
    assert_eq!(view["spent"], 2);
    assert!(view["writer"].is_null());
    assert!((view["threshold"].as_f64().unwrap() - 0.68).abs() < 0.0001);
    assert_eq!(h.read("sparks.jsonl").matches("\"completed\"").count(), 2);
    assert!(!h.read("sparks.jsonl").contains("would_suppress"));
    drop(second);
    let done = report(&h);
    assert_eq!(done["mode"], "fake_writers");
    assert_eq!(done["polls"], 2);
    assert_eq!(
        done["grants"],
        json!({"total":2,"would_suppress":1,"would_replace":0})
    );
    assert_eq!(done["disagreements"].as_array().unwrap().len(), 2);
    let last = &done["disagreements"][0];
    assert_eq!(last["stage"], "grant");
    assert_eq!(last["generation"], 2);
    assert_eq!(last["support_count"], 2);
    assert_eq!(last["action"], "would_suppress");
    assert!(last["score"].as_f64().unwrap() >= 0.70);
    assert!(
        h.ok(&["shadow", "--issue"])
            .contains("stage=grant generation=2 would_suppress")
    );
    assert_eq!(report(&h), done);
    let _restart = h.daemon();
    assert_eq!(report(&h)["disagreements"], done["disagreements"]);
}

#[test]
fn an_eligible_alternative_is_reported_without_switching_the_real_winner() {
    let h = home();
    // The separate pair scores (0.65 + 0.40) / 2 + 0.20 = 0.725.
    h.approve(
        "other/printer",
        "---\nid: other/printer\nkind: concept\naliases: [stalled printer]\nrelated: [other/paper]\n---\nPrinter",
    );
    h.approve(
        "other/paper",
        "---\nid: other/paper\nkind: concept\naliases: [paper]\n---\nPaper",
    );
    h.write("notes/c.md", "Stalled printer\n\nPaper");
    let first = h.daemon();
    complete(&h, "reflect", "jobs/resume");
    drop(first);
    let _second = h.daemon();
    complete(&h, "reflect", "jobs/timer");
    let r = report(&h);
    assert_eq!(
        r["grants"],
        json!({"total":2,"would_suppress":0,"would_replace":1})
    );
    assert_eq!(r["proposals"]["would_replace"], 1);
    let d = &r["disagreements"][0];
    assert_eq!(d["action"], "would_replace");
    let alternative = d["replacement_score"].as_f64().unwrap();
    assert!((0.70..=0.725001).contains(&alternative));
    assert!(alternative < d["score"].as_f64().unwrap());
}

#[test]
fn no_inferred_grant_from_an_offer_or_denied_rescan() {
    let h = home();
    let _daemon = h.daemon();
    let before = report(&h);
    assert_eq!(before["proposals"]["total"], 1);
    assert_eq!(before["grants"]["total"], 0);
    h.write("notes/b.md", "");
    assert!(
        h.invoke(&["fake", "subscriber", "--outcome", "reflect"], false)
            .contains("stale_offer")
    );
    assert_eq!(before, report(&h));
    h.ok(&["fake", "interactive"]);
    assert_eq!(before, report(&h));
    assert_eq!(h.delivery()["spent"], 0);
}

#[test]
fn scoped_retained_samples_only_and_no_legacy_backfill() {
    let h = Home::pair();
    assert_eq!(report(&h)["polls"], 0);
    assert!(!h.path("state.db").exists());
    h.ok(&["daemon", "--once"]);
    assert_eq!(report(&h)["polls"], 0);
    assert_eq!(
        serde_json::from_str::<Value>(&h.ok(&["shadow", "--json"])).unwrap()["polls"],
        1
    );
    for option in ["--wake", "--window"] {
        assert!(
            !h.command()
                .args(["shadow", "--issue", option, "1"])
                .output()
                .unwrap()
                .status
                .success()
        );
    }
    h.enable();
    h.write(
        POLICY,
        &h.read(POLICY)
            .replace("max_decisions = 128", "max_decisions = 2"),
    );
    for _ in 0..3 {
        h.ok(&["daemon", "--once"]);
    }
    assert_eq!(report(&h)["polls"], 2);
    let db = Connection::open(h.path("state.db")).unwrap();
    db.execute(
        "UPDATE decisions SET summary=json_remove(summary,'$.issue')
        WHERE sequence=(SELECT min(sequence) FROM decisions)",
        [],
    )
    .unwrap();
    assert_eq!(report(&h)["polls"], 1);
    h.write("notes/a.md", "CANARY");
    assert_eq!(report(&h)["polls"], 1);
    h.approve(
        "loops/backup",
        &BACKUP_CARD.replace("Approved question?", "Revised question?"),
    );
    assert_eq!(report(&h)["polls"], 0);
    h.approve("loops/backup", BACKUP_CARD);
    db.execute(
        "UPDATE decisions SET summary=json_set(summary,'$.clock.at',1)",
        [],
    )
    .unwrap();
    assert_eq!(report(&h)["polls"], 0);
}
