use super::super::protocol::{Proof, Request};
use super::*;
use reverie_core::delivery::{Denial, Offer};
use reverie_core::projection::{
    Decision,
    sources::{FeedBatch, Item},
};
use timeline::START;

mod selection;

#[cfg(target_os = "linux")]
#[test]
fn linked_study_needs_approved_cards_and_preserves_feedback() {
    let mut run = Run::scripted(false, false).unwrap();
    run.timeline = Timeline::supervised(timeline::Brief::LinkedMemory);
    run.book = Book::new(Documents::new()).unwrap();
    for offset in (0..=3600).step_by(STEP as usize) {
        assert!(run.poll(offset, None).unwrap().offer.is_none());
    }
    assert!(run.timeline.released.contains_key("returns"));
    assert!(!run.timeline.released.contains_key("applications"));

    let mut linked = Run::scripted(false, false).unwrap();
    linked.timeline = Timeline::supervised(timeline::Brief::LinkedMemory);
    let ids = ["return-test", "fresh-case", "order-check"];
    linked.book = Book::new(
        ids.into_iter()
            .map(|id| {
                (
                    id.into(),
                    format!("---\nid: {id}\nkind: epistemic\n---\nWhat changed?"),
                )
            })
            .collect(),
    )
    .unwrap();
    let week = linked.week().unwrap();
    assert_eq!(week["scheduled_scans"], SCANS);
    assert_eq!(week["grants"], 3);
    assert_eq!(week["accepted_feedback"], 3);
    let params = reverie_core::PARAMETERS;
    let recovery = 2.0_f64.powf(-(STEP as f64) / params.recovery_half_life_s as f64);
    for (i, id) in ids.iter().enumerate() {
        let row = &week["wakes"][i];
        assert_eq!(row["at"], 3600 + i as u64 * 2 * DAY);
        assert_eq!(row["envelope"]["cards"][0]["lexicon_id"], *id);
        assert_eq!(row["envelope"]["score"], 0.8);
        let before = row["envelope"]["effective_threshold"].as_f64().unwrap();
        let after = before + [-0.02, 0.0, 0.05][i];
        assert!((row["threshold_after"].as_f64().unwrap() - after).abs() < 1e-12);
        let expected = params.baseline + (after - params.baseline) * recovery;
        assert!((row["next_scan"]["threshold"].as_f64().unwrap() - expected).abs() < 1e-12);
    }
}

fn fixture() -> Run {
    let mut r = Run::scripted(true, false).unwrap();
    r.timeline.released.clear();
    r.ledger.advance(0).unwrap();
    r
}

fn feed(id: &str, title: &str, offset: u64) -> Item {
    Item {
        namespace: "publisher".into(),
        id: id.into(),
        title: title.into(),
        published: START + offset,
        link: Some(format!("https://example.invalid/{id}")),
    }
}

impl Run {
    fn tick(&mut self, t: u64, notes: &str) -> Cycle {
        while self.ledger.state.now() + STEP < START + t {
            self.ledger
                .advance(self.ledger.state.now() + STEP - START)
                .unwrap();
        }
        self.timeline.released.insert("sample".into(), notes.into());
        let clock = self.ledger.advance(t).unwrap();
        let frame = self.ledger.state.frame();
        self.evaluate(clock, &frame).unwrap()
    }
    fn proposed(&mut self, t: u64, notes: &str) -> Offer {
        let cycle = self.tick(t, notes);
        self.ledger
            .offer(&cycle, &self.book.scope)
            .expect("expected an offer")
    }
    fn grant(&mut self, t: u64, notes: &str) -> (Proof, u64) {
        let offer = self.proposed(t, notes);
        let cycle = self.tick(t, notes);
        let Reply::Granted {
            context,
            envelope: Some(e),
            ..
        } = self
            .ledger
            .claim(&self.book, offer.offer_id, &cycle)
            .unwrap()
        else {
            panic!("expected committed grant")
        };
        assert!(e.refs.iter().all(|r| !r.fresh));
        (context, e.spark_id)
    }
    fn deliver(&mut self, t: u64, notes: &str, outcome: Completion) {
        let (proof, spark) = self.grant(t, notes);
        let r = self
            .ledger
            .settle(&self.book, &proof, Some(spark), outcome)
            .unwrap();
        let before = serde_json::to_value(&self.ledger.state.model).unwrap();
        let retry = self
            .ledger
            .settle(&self.book, &proof, Some(spark), outcome)
            .unwrap();
        assert_eq!(
            serde_json::to_value(r).unwrap(),
            serde_json::to_value(retry).unwrap()
        );
        assert_eq!(
            before,
            serde_json::to_value(&self.ledger.state.model).unwrap()
        );
    }
}

#[test]
fn grace_copy_decay_expiry_and_new_support() {
    let mut run = fixture();
    let note = "[[cue]]";
    for t in [0, 29, 30, 31] {
        let c = run.tick(t, note);
        assert_eq!(
            c.summary.decision,
            if t < 30 {
                Decision::Rejected(Reason::ResumeGrace)
            } else {
                Decision::Proposed
            }
        );
    }
    let copies = [note; 100].join("\n\n");
    let aged = run.tick(3600, &copies);
    assert_eq!(aged.summary.counts.duplicates, 99);
    assert_eq!(aged.evidence.len(), 1);
    assert_eq!(aged.evidence[0].at, START);
    assert!((aged.activations["cue"] - 0.40).abs() < 1e-12);
    assert_eq!(run.tick(DAY - 1, note).evidence.len(), 1);
    for t in [DAY, DAY + 1] {
        assert!(run.tick(t, note).evidence.is_empty());
    }
    let new = run.tick(DAY + 2, "[[cue]]\n\nDifferent [[cue]]");
    assert_eq!(new.evidence.len(), 1);
    assert_ne!(aged.evidence[0].origin, new.evidence[0].origin);
    assert_eq!(new.summary.decision, Decision::Proposed);
}

#[test]
fn no_unsupported_grants_or_invented_independence() {
    let mut run = fixture();
    for text in [
        "",
        "unrelated noise",
        "- [x] [[return]]",
        "position marker and blank margin",
        "position marker\n\nblank margin",
    ] {
        let c = run.tick(60, text);
        assert!(Target::winner(&c).is_none());
        assert!(
            c.candidates
                .iter()
                .filter(|s| s.cards.len() == 2)
                .all(|s| s.pair_bonus == 0.0)
        );
    }
    let c = run.tick(61, "- [ ] interrupted draft and position marker");
    assert!(
        c.candidates
            .iter()
            .any(|s| s.reason == Reason::SameOrigin && s.pair_bonus == 0.0)
    );
    assert!(Target::winner(&c).is_none());
    run.timeline.feeds.items = (0..100)
        .map(|n| feed(&format!("source-{n}"), "position marker", 62))
        .collect();
    let copy = run.tick(62, "position marker");
    let stats = copy.summary.activity.external.as_ref().unwrap();
    assert_eq!((stats.duplicates, stats.memory_echoes), (99, 1));
    assert_eq!(copy.evidence.len(), 1);
    assert_eq!(copy.evidence[0].channel, Channel::External);
    assert_eq!(
        copy.summary.decision,
        Decision::Rejected(Reason::ExternalOnly)
    );
    let missing = run.tick(63, "<!-- reverie:external -->\n[[cue]]");
    assert!(Target::winner(&missing).is_none());
}

#[test]
fn equal_signals_can_select_a_shared_origin_despite_a_distinct_match() {
    // Same two aliases and weights. The neutral prefixes change the
    // stable order of the two fragment keys. Reversing the paragraph order
    // must leave the result unchanged.
    for (joint, separate, expected) in [("alpha", "beta", 0), ("beta", "alpha", 22)] {
        let both = format!("{joint} position marker and restart cue");
        let one = format!("{separate} restart cue");
        for text in [format!("{both}\n\n{one}"), format!("{one}\n\n{both}")] {
            let mut run = fixture();
            let mut proposals = 0;
            for minute in 0..=23 {
                let cycle = run.tick(minute * STEP, &text);
                let pair = cycle
                    .candidates
                    .iter()
                    .find(|candidate| candidate.cards.len() == 2)
                    .unwrap();
                assert_eq!(cycle.evidence.len(), 3);
                assert!(
                    cycle
                        .evidence
                        .iter()
                        .all(|e| e.signal == 0.65 && e.at == START)
                );
                let won = Target::winner(&cycle).is_some();
                if expected == 0 {
                    assert_eq!(pair.origins.len(), 1);
                    assert_eq!(pair.pair_bonus, 0.0);
                    if minute > 0 {
                        assert_eq!(pair.reason, Reason::SameOrigin);
                    }
                } else {
                    assert_eq!(pair.origins.len(), 2);
                    assert_eq!(pair.pair_bonus, 0.2);
                }
                assert_eq!(won, minute != 0 && minute <= expected);
                proposals += u64::from(won);
            }
            assert_eq!(proposals, expected);
            assert_eq!(run.ledger.state.frame().spent, 0);
        }
    }
}

#[test]
fn stronger_ineligible_loses_and_ties_are_stable() {
    for notes in ["[[test]]\n\n[[buckle]]", "[[buckle]]\n\n[[test]]"] {
        let mut run = fixture();
        run.timeline.feeds = FeedBatch {
            items: vec![
                feed("1", "position marker", 60),
                feed("2", "restart cue", 60),
            ],
            signal_cap: 0.65,
        };
        let c = run.tick(60, notes);
        assert!(c.candidates[0].score > 0.8);
        assert_eq!(c.candidates[0].reason, Reason::ExternalOnly);
        assert_eq!(Target::winner(&c).unwrap().cards, ["buckle"]);
        assert_eq!(
            c.candidates
                .iter()
                .filter(|s| s.reason == Reason::Winner)
                .count(),
            1
        );
        let near = run.tick(61, "[[buckle]]\n\nnew [[test]]");
        assert_eq!(Target::winner(&near).unwrap().cards, ["test"]);
    }
}

#[test]
fn copied_article_cannot_survive_a_withdrawn_claim_or_regain_youth() {
    let mut r = fixture();
    let notes = "- [ ] interrupted draft";
    r.timeline
        .feeds
        .items
        .push(feed("private-source", "position marker", 30));
    let offer = r.proposed(60, notes);
    let claim = r.tick(60, "");
    assert!(matches!(
        r.ledger.claim(&r.book, offer.offer_id, &claim).unwrap(),
        Reply::Denied {
            reason: Denial::StaleOffer
        }
    ));
    assert_eq!(r.ledger.state.model.spent, 0);
    r.timeline.feeds.items = vec![feed("private-source", "position marker", 90)];
    let c = r.tick(90, notes);
    let ext = c
        .evidence
        .iter()
        .find(|t| t.channel == Channel::External)
        .unwrap();
    assert_eq!(ext.at, START + 30);
    let offer = r.ledger.offer(&c, &r.book.scope).unwrap();
    let claim = r.tick(90, notes);
    let Reply::Granted {
        context,
        envelope: Some(e),
        ..
    } = r.ledger.claim(&r.book, offer.offer_id, &claim).unwrap()
    else {
        panic!()
    };
    assert!(e.refs.iter().all(|s| !s.fresh));
    assert!(e.refs.iter().any(|s| s.channel == "external"));
    let encoded = serde_json::to_string(&e).unwrap();
    for secret in [
        "example.invalid",
        "private-source",
        "position marker",
        "interrupted draft",
        "lease_id",
        "proof_hash",
    ] {
        assert!(!encoded.contains(secret));
    }
    r.ledger
        .settle(&r.book, &context, Some(e.spark_id), Completion::Reflect)
        .unwrap();
    let c = r.tick(DAY + 30, notes);
    assert!(c.evidence.iter().all(|t| t.channel == Channel::Memory));
    assert!(Target::winner(&c).is_none());
}

#[test]
fn new_pair_on_old_support_is_an_issue_flag_not_a_second_debit_on_retry() {
    let mut r = fixture();
    let note = "- [ ] [[return]]\n\n[[bookmark]] restart cue";
    r.deliver(60, note, Completion::Reflect);
    assert_eq!(
        r.tick(359, note).summary.decision,
        Decision::Rejected(Reason::Cooldown)
    );
    for t in [360, 361] {
        let c = r.tick(t, note);
        assert_eq!(Target::winner(&c).unwrap().cards, ["cue", "return"]);
        assert!(
            r.book
                .lexicon
                .issue_shadow(&c, &r.ledger.state.frame())
                .is_some()
        );
    }
    r.deliver(361, note, Completion::Explore);
    assert_eq!(r.ledger.state.generation, 2);
    assert_eq!(r.ledger.state.model.spent, 2);
    assert!((r.ledger.state.model.threshold - 0.68).abs() < 1e-12);
    r.ledger.verify_close().unwrap();
}

#[test]
fn deferral_blocks_only_this_issue_until_the_exclusive_deadline() {
    let mut r = fixture();
    let question = "- [ ] [[retention]]";
    r.deliver(60, question, Completion::Defer { seconds: 3 * DAY });
    assert_eq!(
        r.tick(61, question).summary.decision,
        Decision::Rejected(Reason::Snoozed)
    );
    assert_eq!(
        Target::winner(&r.tick(62, "- [ ] [[retention]]\n\n[[buckle]]"))
            .unwrap()
            .issue,
        "buckle"
    );
    let renewed = "- [ ] New question [[retention]]";
    for t in [3 * DAY + 59, 3 * DAY + 60, 3 * DAY + 61] {
        let c = r.tick(t, renewed);
        assert_eq!(Target::winner(&c).is_some(), t >= 3 * DAY + 60);
    }
    assert_eq!(r.ledger.state.model.threshold, 0.70);
    assert!(r.ledger.state.model.habituation.is_empty());
}

#[test]
fn repeated_dismissals_recover_and_daily_limits_are_independent() {
    let mut r = fixture();
    r.deliver(60, "[[cue]]", Completion::Dismiss);
    assert_eq!(r.ledger.state.model.threshold, 0.75);
    assert_eq!(r.ledger.state.model.habituation["cue"], 0.75);
    r.deliver(660, "[[test]]", Completion::Dismiss);
    let threshold = r.ledger.state.model.threshold;
    assert!((0.79..0.8).contains(&threshold));
    let new = "[[blank]]";
    assert_eq!(
        r.tick(DAY - 1, new).summary.decision,
        Decision::Rejected(Reason::DailyBudget)
    );
    for t in [DAY, DAY + 1] {
        assert_eq!(r.tick(t, new).summary.decision, Decision::Proposed);
        assert_eq!(r.ledger.state.model.spent, 0);
    }
    r.tick(2 * DAY + 60, new);
    assert!((r.ledger.state.model.habituation["cue"] - 0.375).abs() < 1e-10);
    assert!(r.ledger.state.model.threshold < threshold);
}

#[test]
fn free_offer_expiry_busy_and_real_lease_loss_while_virtual_time_is_frozen() {
    let mut r = fixture();
    let first = r.proposed(60, "[[cue]]");
    assert_eq!(first.expires, START + 120);
    r.ledger.advance(119).unwrap();
    assert_eq!(r.ledger.state.offer(), Some(first));
    for t in [120, 121] {
        r.ledger.advance(t).unwrap();
        assert_eq!(r.ledger.state.offer(), None);
    }
    assert_eq!(r.ledger.state.model.spent, 0);
    let (proof, spark) = r.grant(121, "[[cue]]");
    assert_eq!(r.ledger.state.available(), Err(Denial::Busy));
    r.ledger.expire_for_test();
    let renew = r
        .ledger
        .send(
            &r.book,
            Request::Renew {
                context: proof.clone(),
            },
        )
        .unwrap();
    assert!(matches!(
        renew,
        Reply::Denied {
            reason: Denial::Uncertain
        }
    ));
    assert_eq!(r.ledger.state.now(), START + 121);
    assert!(
        r.ledger
            .settle(&r.book, &proof, Some(spark), Completion::Explore)
            .is_err()
    );
    assert_eq!(r.ledger.state.available(), Err(Denial::Uncertain));
    let retry = r
        .ledger
        .send(
            &r.book,
            Request::Reconcile {
                generation: proof.generation,
                stopped: true,
                completion: Completion::NoFeedback,
            },
        )
        .unwrap();
    assert!(matches!(retry, Reply::Completed { .. }));
    assert_eq!(r.ledger.state.model.spent, 1);
    assert_eq!(r.ledger.state.model.threshold, 0.70);
    assert_eq!(
        r.tick(1020, "[[blank]]").summary.decision,
        Decision::Rejected(Reason::Cooldown)
    );
    assert_eq!(
        r.tick(1021, "[[blank]]").summary.decision,
        Decision::Proposed
    );
    r.ledger.verify_close().unwrap();
}

#[test]
fn independent_run_limit_survives_midnight() {
    let mut r = fixture();
    for (day, id) in [
        "test",
        "cue",
        "buckle",
        "blank",
        "bookmark",
        "spacing",
        "retention",
    ]
    .into_iter()
    .enumerate()
    {
        let question = format!("- [ ] [[{id}]]");
        r.deliver(day as u64 * DAY + 60, &question, Completion::Reflect);
    }
    assert_eq!(r.ledger.blocked().unwrap(), Some("run_cap"));
    let offer = r.proposed(6 * DAY + 600, "- [ ] [[return]]");
    let c = r.tick(6 * DAY + 600, "- [ ] [[return]]");
    assert!(r.ledger.claim(&r.book, offer.offer_id, &c).is_err());
    assert_eq!(r.ledger.state.model.spent, 1);
    assert_eq!(r.ledger.state.generation, 7);
    r.ledger.verify_close().unwrap();
}

// Run the unmodified ordinary broker in its own OS process so no other test
// ever inherits the disposable home. The same coherent readings drive all
// three paths, including the immediate claim and the end of cooldown.
#[test]
fn ordinary_event_and_paced_equivalence() {
    const CHILD: &str = "REVERIE_REPLAY_EQUIVALENCE";
    if std::env::var_os(CHILD).is_none() {
        let temp = tempfile::tempdir().unwrap();
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .current_dir(temp.path())
            .env("REVERIE_HOME", temp.path())
            .env(CHILD, "1")
            .args([
                "--exact",
                "observer::delivery::replay::tests::ordinary_event_and_paced_equivalence",
                "--nocapture",
            ])
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        assert!(temp.path().join("verified").exists());
        return;
    }
    use super::super::broker::{self, Action};
    use crate::{files::Location, home};
    use reverie_core::delivery::Writer;
    use std::fs;
    home::init(42).unwrap();
    let location = Location::home(false).unwrap();
    fs::create_dir("notes").unwrap();
    let policy = fs::read_to_string("consent.toml")
        .unwrap()
        .replace("roots = []", "roots = [\"notes\"]")
        .replace("fake_writers = false", "fake_writers = true")
        .replace("# daily_limit = 0", "daily_limit = 2")
        .replace("lease_s = 30", "lease_s = 6");
    fs::write("consent.toml", policy).unwrap();
    let mut pins = String::from("[approved]\n");
    for (id, card) in timeline::fixed_cards() {
        pins.push_str(&format!("{id} = \"{}\"\n", revision(&card)));
        fs::write(format!("lexicon/{id}.md"), card).unwrap();
    }
    fs::write("lexicon/approved.toml", pins).unwrap();
    let mut previous = None;
    let mut normal = vec![];
    let mut event = Run::scripted(false, true).unwrap();
    let mut paced = Run::scripted(false, true).unwrap();
    let timer = clock::Timer::new(Some(std::time::Duration::from_secs(20)), None);
    let mut schedule = Timeline::new();
    for i in 0..18 {
        let offset = i * STEP;
        schedule.expose(offset);
        for (name, text) in &schedule.released {
            fs::write(format!("notes/{name}.md"), text).unwrap();
        }
        let reading = timeline::reading(offset, previous.replace(offset));
        let poll = broker::transact(&location, reading, Action::Poll, None).unwrap();
        let c = poll.cycle.unwrap();
        let same = timeline::reading(offset, Some(offset));
        let step = |a| broker::transact(&location, same, a, None).unwrap().reply;
        let Reply::Available { offer } = step(Action::Publish) else {
            panic!()
        };
        event.step(offset).unwrap();
        paced.step(offset).unwrap();
        timer.pace(i + 1, || Ok(())).unwrap();
        for r in [&event, &paced] {
            let raw = &r.report.rows()[i as usize];
            assert_eq!(raw["decision"], json!(c.summary.decision));
            assert_eq!(raw["offer"], json!(offer));
            for (actual, expected) in raw["candidates"]
                .as_array()
                .unwrap()
                .iter()
                .zip(&c.candidates)
            {
                assert_eq!(actual["cards"], json!(expected.cards));
                assert_eq!(actual["origins"], json!(expected.origins));
                assert_eq!(actual["reason"], json!(expected)["reason"]);
                assert!((actual["score"].as_f64().unwrap() - expected.score).abs() < 1e-12);
            }
            assert_eq!(
                raw["candidates"].as_array().unwrap().len(),
                c.candidates.len()
            );
        }
        if let Some(offer) = offer {
            let Reply::Granted {
                context,
                envelope: Some(e),
                ..
            } = step(Action::Client(Request::Claim {
                writer: Writer::Subscriber,
                offer_id: offer.offer_id,
                scope: None,
            }))
            else {
                panic!()
            };
            let receipt = step(Action::Client(Request::Feedback {
                context,
                spark: e.spark_id,
                outcome: script(normal.len()),
            }));
            for r in [&event, &paced] {
                let wake = &r.report.wakes[normal.len()];
                assert_eq!(wake["receipt"], json!(receipt));
                assert_eq!(wake["envelope"], json!(e));
                assert_eq!(wake["spent_today"], normal.len() + 1);
            }
            normal.push(receipt);
        }
    }
    assert_eq!(normal.len(), 2);
    assert_eq!(event.report.finish(), paced.report.finish());
    fs::write("verified", "ok").unwrap();
}

#[test]
fn a_failed_transaction_cannot_leak_into_a_stop_checkpoint() {
    use super::super::broker;
    let mut run = fixture();
    let offer = run.proposed(60, "[[cue]]");
    let cycle = run.tick(60, "[[cue]]");
    run.ledger.db.execute_batch("CREATE TRIGGER prevent_reservation BEFORE INSERT ON attempts BEGIN SELECT RAISE(ABORT,'fail'); END;").unwrap();
    assert!(run.ledger.claim(&run.book, offer.offer_id, &cycle).is_err());
    run.ledger.checkpoint().unwrap();
    let state = broker::read(&run.ledger.db).unwrap().0;
    assert_eq!(state.model.spent, 0);
    assert_eq!(state.generation, 0);
    assert_eq!(state.offer(), Some(offer));
    assert!(state.active.is_none());
    run.ledger
        .db
        .execute_batch("DROP TRIGGER prevent_reservation;")
        .unwrap();
    let (proof, spark) = run.grant(60, "[[cue]]");
    run.ledger.db.execute_batch("CREATE TRIGGER prevent_receipt BEFORE INSERT ON receipts BEGIN SELECT RAISE(ABORT,'fail'); END;").unwrap();
    assert!(
        run.ledger
            .settle(&run.book, &proof, Some(spark), Completion::Explore)
            .is_err()
    );
    run.ledger.state.disconnect();
    run.ledger.checkpoint().unwrap();
    let state = broker::read(&run.ledger.db).unwrap().0;
    assert_eq!(state.model.spent, 1);
    assert_eq!(state.model.threshold, 0.7);
    assert_eq!(state.available(), Err(Denial::Uncertain));
}

#[test]
fn a_new_article_after_memory_expires_still_needs_independent_memory() {
    let mut run = fixture();
    let note = "- [ ] interrupted draft";
    assert!(Target::winner(&run.tick(60, note)).is_none());
    run.timeline
        .feeds
        .items
        .push(feed("first", "position marker", 120));
    run.deliver(120, note, Completion::Reflect);
    run.timeline.feeds.items = vec![
        feed("second", "another position marker", DAY + 60),
        feed("third", "another restart cue", DAY + 60),
    ];
    let cycle = run.tick(DAY + 60, note);
    assert!(
        cycle
            .evidence
            .iter()
            .all(|t| t.channel == Channel::External)
    );
    assert!(
        cycle
            .candidates
            .iter()
            .any(|c| c.score > cycle.threshold && c.reason == Reason::ExternalOnly)
    );
    assert!(Target::winner(&cycle).is_none());
    assert_eq!(run.ledger.state.model.spent, 0);
    let changed = "- [ ] a different interrupted draft";
    run.deliver(DAY + 60, changed, Completion::ReachOut);
    assert_eq!(run.ledger.state.model.spent, 1);
    let outbox: u64 = run
        .ledger
        .db
        .query_row(
            "SELECT count(*) FROM delivery_events WHERE outbox=1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(outbox, 0);
    run.ledger.verify_close().unwrap();
}

#[test]
fn a_silent_setup_and_a_blocked_proposal_never_publish_a_claimable_offer() {
    let mut run = Run::scripted(true, false).unwrap();
    let fixed = std::mem::replace(&mut run.book, Book::new(Documents::new()).unwrap());
    for offset in [0, 60, 120, 180, 240, 300] {
        let quiet = run.poll(offset, None).unwrap();
        assert!(quiet.offer.is_none());
        assert!(Target::winner(&quiet.cycle).is_none());
    }
    run.book = fixed;
    let blocked = run.poll(360, Some("request_cap")).unwrap();
    assert!(Target::winner(&blocked.cycle).is_some());
    assert!(blocked.offer.is_none());
    assert!(run.claim(&blocked).unwrap().is_none());
    run.ledger.verify_close().unwrap();
    assert_eq!(run.ledger.state.model.spent, 0);
    let report = run.report.finish();
    assert_eq!(report["blocked_proposals"], 1);
    assert_eq!(report["observation_only"][0]["from"], 360);
    assert_eq!(report["grants"], 0);
    assert_eq!(report["accepted_feedback"], 0);
}
