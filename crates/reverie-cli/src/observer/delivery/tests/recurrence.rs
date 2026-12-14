//! Counterfactual subscribers, confined to the test executable. Each run has
//! a fresh home. Only the production broker may decide, grant and learn.
use std::fs;

use reverie_core::delivery::{Completion, Target, Writer};
use reverie_core::projection::history::{Cycle, Fingerprint, Reading, Timing};
use reverie_core::projection::revision;
use reverie_core::{DAY, Reason};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::super::protocol::{Reply, Request};
use super::{Action, Fixture, Location, broker};

const START: u64 = 1_700_000_000;
const PAIR: &str = "- [ ] Alpha [[a]]\n\nBeta [[b]]";
const SOFT: &str = "- [ ] Alpha task\n\nBeta detail";
const SHARED: &str = "- [ ] Alpha [[a]]\n\nBeta [[b]] timer drift";
const DISTINCT: &str = "- [ ] Alpha [[a]]\n\nBeta [[b]]\n\nTimer drift";
const NEW: &str = "- [ ] Alpha second [[a]]\n\nBeta second [[b]]";
const EDITED: &str = "- [ ] Alpha! [[a]]\n\nBeta! [[b]]";
const FILL: &str = "Neutral one\n\nNeutral two";
const CAP: usize = 16;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Mode {
    Baseline,
    Issue,
    Digest,
}

// Only the synthetic subscriber has permission for this experiment. Its
// private, fixed-size cache survives the coordinator restarts in one trial.
// No fingerprint or issue text is written to the report.
type Hash = [u8; 64]; // SHA-256 in the same hex representation as revision().
#[derive(Default)]
struct Cache {
    scope: Option<Hash>,
    entries: Vec<(Hash, u64)>,
}

impl Cache {
    fn advance(&mut self, scope: Hash, at: u64) {
        if self.scope != Some(scope) {
            self.entries.clear();
            self.scope = Some(scope);
        }
        self.entries.retain(|&(_, until)| until > at);
    }

    fn key(db: &Connection, target: &Target) -> Hash {
        let mut digests: Vec<Fingerprint> = target
            .origins
            .iter()
            .map(|origin| {
                let id: u64 = origin.strip_prefix("ref_").unwrap().parse().unwrap();
                db.query_row(
                    "SELECT fingerprint FROM origins WHERE serial=? AND present=1",
                    [id],
                    |r| r.get(0),
                )
                .unwrap()
            })
            .collect();
        digests.sort_unstable();
        revision(&serde_json::to_string(&("test/recurrence/v1", &target.issue, digests)).unwrap())
            .into_bytes()
            .try_into()
            .unwrap()
    }

    fn add(&mut self, key: Hash, at: u64) {
        if self.entries.len() == CAP {
            self.entries.remove(0);
        }
        self.entries.push((key, at + 2 * DAY));
    }
}

struct Trial<'a> {
    home: &'a Location,
    mode: Mode,
    cache: Cache,
    last: Option<u64>,
    outcome: Completion,
    grants: u64,
    log: Vec<Value>,
}

impl Trial<'_> {
    fn tick(&mut self, at: u64, text: &str) -> Cycle {
        self.poll(at, text, true)
    }

    fn poll(&mut self, at: u64, text: &str, claim: bool) -> Cycle {
        fs::write("notes/a.md", text).unwrap();
        let elapsed = self.last.replace(at).map(|t| at - t);
        let wall = START + at;
        let poll =
            broker::transact(self.home, Reading { wall, elapsed }, Action::Poll, None).unwrap();
        let cycle = poll.cycle.unwrap();
        assert_eq!(cycle.summary.clock.at, wall);
        let Reply::Available { offer } = self.step(wall, Action::Publish).reply else {
            panic!("missing availability")
        };
        let db = Connection::open("state.db").unwrap();
        let before = broker::read(&db).unwrap().0;
        let target = Target::winner(&cycle);
        assert_eq!(target.is_some(), offer.is_some());
        let (scope, until): (String, u64) = db
            .query_row("SELECT scope,suppress_until FROM meta", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        self.cache
            .advance(scope.into_bytes().try_into().unwrap(), wall);
        let key = target
            .as_ref()
            .filter(|_| self.mode == Mode::Digest)
            .map(|t| Cache::key(&db, t));
        let veto = target.as_ref().is_some_and(|t| match self.mode {
            Mode::Baseline => false,
            Mode::Issue => before.model.handled.iter().any(|old| {
                t.issue == old.issue && t.origins.iter().all(|id| old.origins.contains(id))
            }),
            Mode::Digest => self.cache.entries.iter().any(|(k, _)| Some(*k) == key),
        });

        let grant = if let Some(offer) = offer
            && claim
            && !veto
        {
            let grant = self.claim(&db, &cycle, offer.offer_id, before.model.spent);
            if let Some(key) = key
                && !matches!(self.outcome, Completion::Defer { .. })
            {
                self.cache.add(key, wall);
            }
            self.outcome = Completion::Reflect;
            grant
        } else {
            Value::Null
        };
        let state = broker::read(&db).unwrap().0;
        assert!(state.active.is_none());
        assert_eq!(state.generation, self.grants);
        let receipts: u64 = db
            .query_row("SELECT count(*) FROM receipts", [], |r| r.get(0))
            .unwrap();
        assert_eq!(receipts, self.grants);
        let origins: Vec<_> = db
            .prepare("SELECT serial,first_seen,present FROM origins ORDER BY serial")
            .unwrap()
            .query_map([], |r| {
                let first: u64 = r.get(1)?;
                Ok(json!([
                    r.get::<_, u64>(0)?,
                    first.checked_sub(START),
                    r.get::<_, bool>(2)?
                ]))
            })
            .unwrap()
            .map(Result::unwrap)
            .collect();
        let traces: Vec<_> = cycle
            .evidence
            .iter()
            .map(|e| json!([e.id, e.at - START, e.card, e.selected]))
            .collect();
        let candidates: Vec<_> = cycle
            .candidates
            .iter()
            .map(|c| {
                json!({"issue": c.issue, "cards": c.cards, "origins": c.origins,
                "score": c.score, "reason": c.reason})
            })
            .collect();
        self.log.push(json!({
            "at":at, "timing":cycle.summary.clock.timing, "decision":cycle.summary.decision,
            "origins":origins, "traces":traces, "activity":cycle.summary.activity,
            "suppress_until":until.checked_sub(START), "threshold":cycle.threshold,
            "candidates":candidates, "offer":offer.map(|o|o.offer_id), "veto":veto,
            "grant":grant, "receipts":receipts, "spent":state.model.spent,"cache":self.cache.entries.len()
        }));
        cycle
    }

    fn step(&self, wall: u64, action: Action) -> broker::Commit {
        broker::transact(
            self.home,
            Reading {
                wall,
                elapsed: Some(0),
            },
            action,
            None,
        )
        .unwrap()
    }

    fn claim(&mut self, db: &Connection, cycle: &Cycle, offer_id: u64, spent: usize) -> Value {
        let wall = cycle.summary.clock.at;
        let target = Target::winner(cycle);
        let req = Request::Claim {
            writer: Writer::Subscriber,
            scope: None,
            offer_id,
        };
        let confirmed = self.step(wall, Action::Client(req));
        let rescan = confirmed.cycle.unwrap();
        assert_eq!(Target::winner(&rescan), target);
        let Reply::Granted {
            context,
            envelope: Some(env),
            ..
        } = confirmed.reply
        else {
            panic!("claim did not commit")
        };
        let state = broker::read(db).unwrap().0;
        assert_eq!(state.model.spent, spent + 1);
        assert_eq!(state.active.unwrap().target, target);
        assert!(env.refs.iter().all(|r| !r.fresh && r.channel == "memory"));
        let winner = cycle
            .candidates
            .iter()
            .find(|c| c.reason == Reason::Winner)
            .unwrap();
        assert_eq!(winner.score, env.score);
        let refs = env.refs.iter().map(|r| (&r.lexicon_id, r.ref_id.as_str()));
        let selected = cycle
            .evidence
            .iter()
            .filter(|e| e.selected && winner.cards.contains(&e.card))
            .map(|e| (&e.card, e.origin.as_str()));
        assert!(refs.eq(selected));
        self.grants += 1;
        assert_eq!(context.generation, self.grants);
        let grant = json!({"generation":self.grants,"spark":env.spark_id,"cards":winner.cards,
                "fresh":env.refs.iter().map(|r|r.fresh).collect::<Vec<_>>(),"result":self.outcome});
        let spark = env.spark_id;
        let request = if self.outcome == Completion::NoFeedback {
            Request::Failed { context, spark }
        } else {
            Request::Feedback {
                context,
                spark,
                outcome: self.outcome,
            }
        };
        let Reply::Completed { completion, .. } = self.step(wall, Action::Client(request)).reply
        else {
            panic!("no receipt")
        };
        assert_eq!(completion, self.outcome);
        grant
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Case {
    Grace,
    BeforeExpiry,
    Continuous,
    AfterExpiry,
    DefaultReturn,
    EditedCopy,
    NoInterveningScan,
    RemovedAfterExpiry,
    LateCopy,
    WeakCopy,
    NewText,
    TracePruning,
    CachePressure,
    LostNovelty,
    RoomForNovelty,
    RoomForCopies,
    SharedSupport,
    SharedRestart,
    DistinctSupport,
    NewSupport,
    Deferred,
    Failure,
    Withdrawal,
}

fn prepare(case: Case) {
    // One open question a, two related clues b and c, unrelated card d.
    let mut pins = String::from("[approved]\n");
    for (id, fields) in [
        (
            "a",
            "kind: open_loop\nrelated: [b, c]\naliases: [alpha task]",
        ),
        ("b", "kind: concept\naliases: [beta detail]"),
        ("c", "kind: concept\naliases: [timer drift]"),
        ("d", "kind: concept"),
    ] {
        let card = format!("---\nid: {id}\n{fields}\n---\nSynthetic card {id}");
        fs::write(format!("lexicon/{id}.md"), &card).unwrap();
        pins.push_str(&format!("{id} = \"{}\"\n", revision(&card)));
    }
    fs::write("lexicon/approved.toml", pins).unwrap();
    let mut consent = fs::read_to_string("consent.toml")
        .unwrap()
        .replace("outbox = true", "outbox = false");
    match case {
        Case::Grace | Case::DefaultReturn | Case::SharedRestart => {
            consent = consent.replace("grace_s = 0", "grace_s = 30")
        }
        Case::TracePruning => consent = consent.replace("max_traces = 2048", "max_traces = 2"),
        Case::CachePressure | Case::LostNovelty => {
            consent = consent.replace("max_fragments = 2048", "max_fragments = 2")
        }
        Case::RoomForNovelty | Case::RoomForCopies => {
            consent = consent.replace("max_fragments = 2048", "max_fragments = 4")
        }
        _ => (),
    }
    fs::write("consent.toml", consent).unwrap();
}

fn reason(cycle: &Cycle, cards: &[&str]) -> Reason {
    cycle
        .candidates
        .iter()
        .find(|c| c.cards == cards)
        .unwrap()
        .reason
}

pub(super) fn run(home: &Location, spec: &Value) -> Value {
    use Case::*;
    let (case, mode): (Case, Mode) = serde_json::from_value(spec.clone()).unwrap();
    prepare(case);
    let mut t = Trial {
        home,
        mode,
        cache: Cache::default(),
        last: None,
        grants: 0,
        log: vec![],
        outcome: match case {
            Deferred => Completion::Defer { seconds: 300 },
            Failure => Completion::NoFeedback,
            _ => Completion::Reflect,
        },
    };
    let ab = &["a", "b"];
    let ac = &["a", "c"];
    let first = match case {
        WeakCopy | Deferred => SOFT,
        SharedSupport | SharedRestart => SHARED,
        DistinctSupport => DISTINCT,
        _ => PAIR,
    };
    let mut initial = t.tick(0, first);
    if matches!(case, DefaultReturn | SharedRestart) {
        assert_eq!(reason(&initial, ab), Reason::ResumeGrace);
        initial = t.tick(60, first);
    }
    if case != Grace {
        assert_eq!(t.grants, 1);
        assert_eq!(reason(&initial, ab), Reason::Winner);
    }
    match case {
        Grace => {
            assert_eq!(reason(&initial, ab), Reason::ResumeGrace);
            let offered = t.poll(30, PAIR, false);
            let repeated = t.poll(60, PAIR, false);
            assert_eq!(reason(&offered, ab), Reason::Winner);
            assert_eq!(reason(&repeated, ab), Reason::Winner);
            assert_eq!(t.grants, 0);
            assert_eq!(reason(&t.tick(90, PAIR), ab), Reason::Winner);
            assert_eq!(t.grants, 1);
            for at in [180, 300, 389] {
                assert_eq!(reason(&t.tick(at, PAIR), ab), Reason::Cooldown);
            }
            assert_eq!(reason(&t.tick(390, PAIR), ab), Reason::Handled);
            t.last = None;
            let restart = t.tick(400, PAIR);
            assert_eq!(restart.summary.clock.timing, Timing::Restart);
            assert_eq!(reason(&restart, ab), Reason::ResumeGrace);
            let final_scan = t.tick(430, PAIR);
            assert_eq!(reason(&final_scan, ab), Reason::Handled);
            assert_eq!(final_scan.summary.activity.replayed, 2);
        }
        BeforeExpiry | TracePruning => {
            if case == TracePruning {
                let pruned = t.tick(120, &format!("{PAIR}\n\nDelta [[d]]"));
                assert_eq!(pruned.summary.activity.pruned, 1);
            } else {
                assert!(t.tick(120, "").evidence.is_empty());
            }
            t.last = None;
            let back = t.tick(300, PAIR);
            assert_eq!(reason(&back, ab), Reason::Handled);
            assert!(back.evidence.iter().all(|e| e.at == START && e.id <= 2));
        }
        Continuous => {
            assert!(t.tick(DAY, PAIR).evidence.is_empty());
            t.last = None;
            assert_eq!(t.tick(DAY + 1, PAIR).summary.activity.expired, 2);
        }
        DefaultReturn => {
            t.tick(120, "");
            t.last = None;
            assert!(t.tick(DAY, "").evidence.is_empty());
            let back = t.tick(DAY + 60, PAIR);
            assert_eq!(reason(&back, ab), Reason::Winner);
            assert_eq!(back.summary.activity.first_seen, 2);
        }
        AfterExpiry | EditedCopy | LateCopy | NoInterveningScan | RemovedAfterExpiry | NewText
        | WeakCopy => {
            if case == RemovedAfterExpiry {
                assert!(t.tick(DAY, first).evidence.is_empty());
                t.tick(DAY + 1, "");
            } else {
                t.tick(120, "");
                if case != NoInterveningScan {
                    t.tick(DAY, "");
                }
            }
            t.last = None;
            let at = match case {
                LateCopy => 2 * DAY,
                RemovedAfterExpiry => DAY + 2,
                _ => DAY + 1,
            };
            let back = t.tick(
                at,
                match case {
                    NewText => NEW,
                    EditedCopy => EDITED,
                    _ => first,
                },
            );
            if case == NoInterveningScan {
                assert_eq!(back.summary.activity.expired, 2);
                assert!(back.evidence.is_empty());
            } else {
                assert_eq!(back.summary.activity.first_seen, 2);
                assert!(back.evidence.iter().all(|e| e.at == START + at && e.id > 2));
                assert_eq!(
                    reason(&back, ab),
                    if case == WeakCopy {
                        Reason::BelowThreshold
                    } else {
                        Reason::Winner
                    }
                );
            }
        }
        CachePressure | LostNovelty | RoomForNovelty | RoomForCopies => {
            t.tick(10, FILL);
            t.tick(20, "");
            let notes = if matches!(case, CachePressure | RoomForCopies) {
                PAIR
            } else {
                "Delta [[d]]"
            };
            let back = t.tick(300, notes);
            match case {
                CachePressure => {
                    assert_eq!(back.summary.activity.suppressed, 2);
                    t.last = None;
                    assert_eq!(t.tick(DAY - 1, PAIR).summary.activity.suppressed, 2);
                    let release = t.tick(DAY, PAIR);
                    assert_eq!(release.summary.activity.first_seen, 2);
                    assert_eq!(reason(&release, ab), Reason::Winner);
                }
                RoomForCopies => {
                    assert_eq!(reason(&back, ab), Reason::Handled);
                    t.last = None;
                    t.tick(DAY - 1, PAIR);
                    let end = t.tick(DAY, PAIR);
                    assert_eq!(end.summary.activity.expired, 2);
                    assert!(end.evidence.is_empty());
                }
                LostNovelty => {
                    assert_eq!(back.summary.activity.suppressed, 1);
                    t.tick(360, "");
                }
                _ => assert_eq!(reason(&back, &["d"]), Reason::Winner),
            }
        }
        SharedSupport | SharedRestart | DistinctSupport | NewSupport => {
            let next = if case == SharedRestart {
                for at in [120, 180, 240, 300] {
                    assert_eq!(reason(&t.tick(at, first), ab), Reason::Cooldown);
                }
                t.last = None;
                assert_eq!(reason(&t.tick(360, first), ac), Reason::ResumeGrace);
                t.tick(420, first)
            } else {
                t.tick(300, if case == NewSupport { DISTINCT } else { first })
            };
            assert_eq!(reason(&next, ab), Reason::Handled);
            assert_eq!(reason(&next, ac), Reason::Winner);
            assert_eq!(
                next.summary.activity.first_seen,
                usize::from(case == NewSupport)
            );
            let old = Target::winner(&initial).unwrap();
            let new = Target::winner(&next).unwrap();
            assert_eq!(old.issue, new.issue);
            assert_eq!(
                old.origins == new.origins,
                matches!(case, SharedSupport | SharedRestart)
            );
        }
        Deferred => {
            assert_eq!(reason(&t.tick(299, SOFT), ab), Reason::Snoozed);
            t.last = None;
            assert_eq!(reason(&t.tick(300, SOFT), ab), Reason::Winner);
        }
        Failure => {
            assert_eq!(reason(&t.tick(899, PAIR), ab), Reason::Cooldown);
            let end = t.tick(900, PAIR);
            assert_eq!(reason(&end, ab), Reason::Handled);
            assert!(end.candidates[0].score > end.threshold);
        }
        Withdrawal => {
            let consent = fs::read_to_string("consent.toml").unwrap();
            fs::write(
                "consent.toml",
                consent.replace("roots = [\"notes\"]", "roots = []"),
            )
            .unwrap();
            assert!(t.tick(120, PAIR).evidence.is_empty());
            assert_eq!(t.log.last().unwrap()["origins"], json!([]));
            assert!(t.cache.entries.is_empty());
            fs::write("consent.toml", consent).unwrap();
            t.last = None;
            assert_eq!(t.tick(DAY + 1, PAIR).summary.activity.first_seen, 2);
        }
    }
    // The experimental subscribers above decide independently whether to
    // claim. Production shadow must agree on these two re-pairings without
    // affecting a single baseline grant, receipt or trace.
    let owner = crate::home::authority(home).unwrap();
    let rows = crate::observer::store::shadow(home, &owner, START + t.last.unwrap()).unwrap();
    let changes: Vec<_> = rows
        .iter()
        .filter_map(|r| r.issue.as_ref()?.change)
        .collect();
    let expected = if matches!(case, SharedSupport | SharedRestart) {
        1 + usize::from(mode == Mode::Baseline) // poll, plus an actual grant
    } else {
        0
    };
    assert_eq!(changes.len(), expected, "{case:?} {mode:?}");
    assert!(
        changes
            .iter()
            .all(|c| c.support_count == 2 && c.replacement_score.is_none())
    );
    json!({"case":case,"mode":mode,"scans":t.log,"grants":t.grants})
}

#[test]
fn recurrence_and_replay() {
    use Case::*;
    // One label per follow-up, supplied independently of the scorer.
    // Withdrawal starts a new authority period and is excluded.
    let mut errors = [[(0, 0); 3]; 2];
    // Expected committed grants in each independent run, including the first.
    for (case, expected) in [
        (Grace, [1, 1, 1]),
        (BeforeExpiry, [1, 1, 1]),
        (Continuous, [1, 1, 1]),
        (AfterExpiry, [2, 2, 1]),
        (DefaultReturn, [2, 2, 1]),
        (EditedCopy, [2, 2, 2]),
        (NoInterveningScan, [1, 1, 1]),
        (RemovedAfterExpiry, [2, 2, 1]),
        (LateCopy, [2, 2, 2]),
        (WeakCopy, [1, 1, 1]),
        (NewText, [2, 2, 2]),
        (TracePruning, [1, 1, 1]),
        (CachePressure, [2, 2, 1]),
        (LostNovelty, [1, 1, 1]),
        (RoomForNovelty, [2, 2, 2]),
        (RoomForCopies, [1, 1, 1]),
        (SharedSupport, [2, 1, 1]),
        (SharedRestart, [2, 1, 1]),
        (DistinctSupport, [2, 2, 2]),
        (NewSupport, [2, 2, 2]),
        (Deferred, [2, 2, 2]),
        (Failure, [1, 1, 1]),
        (Withdrawal, [2, 2, 2]),
    ] {
        let wanted = match case {
            NoInterveningScan | NewText | LostNovelty | RoomForNovelty | DistinctSupport
            | NewSupport | Deferred => Some(true),
            Withdrawal => None,
            _ => Some(false),
        };
        // The same observations could instead describe a genuine repeated
        // incident or a useful second interpretation. Vary only those labels.
        let alternate = match case {
            AfterExpiry | SharedSupport => Some(true),
            _ => wanted,
        };
        for (i, mode) in [Mode::Baseline, Mode::Issue, Mode::Digest]
            .into_iter()
            .enumerate()
        {
            let f = Fixture::new();
            let mut report = f.step(json!({"recurrence":[case,mode]}));
            let count = f.count();
            assert_eq!(report["grants"], count);
            assert_eq!(count, expected[i], "{case:?} {mode:?}");
            for (row, label) in errors.iter_mut().zip([wanted, alternate]) {
                let (false_wakes, misses) = &mut row[i];
                *false_wakes += usize::from(count > 1 && label == Some(false));
                *misses += usize::from(count == 1 && label == Some(true));
            }
            report["wanted"] = json!(wanted);
            report["alternate"] = json!(alternate);
            println!("recurrence {report}");
        }
    }
    assert_eq!(errors[0], [(8, 2), (6, 2), (2, 2)]);
    assert_eq!(errors[1], [(6, 2), (5, 3), (2, 4)]);
}

#[test]
fn cache_limit_and_scope() {
    let mut cache = Cache::default();
    cache.advance([0; 64], START);
    for key in 0..=CAP {
        cache.add([key as u8; 64], START + key as u64);
    }
    assert_eq!(cache.entries.len(), CAP);
    assert_eq!(cache.entries[0].0, [1; 64]);
    cache.advance([0; 64], START + 2 * DAY + 1);
    assert_eq!(cache.entries.len(), CAP - 1);
    cache.advance([1; 64], START + 2 * DAY + 1);
    assert!(cache.entries.is_empty());
}
