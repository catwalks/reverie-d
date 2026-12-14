//! Fixed, versioned inputs. Only the evaluator receives opportunities and expectations.
use std::collections::BTreeMap;

use crate::evidence::{Card, Channel, Edit, Kind, Observation};
use crate::gate::{Batch, Emergency, Outcome, Policy};
use crate::model::{DAY, Model};
use crate::simulation::Opportunity;

pub type Id = &'static str;
pub const SCENARIOS: [&str; 11] = [
    "silence",
    "resume",
    "echo",
    "competition",
    "time",
    "feedback",
    "lexicon",
    "policy",
    "sources",
    "somatic",
    "mixed",
];
pub const BACKUP: Id = "loops/backup";
pub const RESUME: Id = "jobs/resume";
pub const HEAT: Id = "somatic/strain";
pub const RAM: Id = "somatic/ram";
pub const CACHE: Id = "loops/cache";

pub struct Expected {
    pub at: u64,
    pub cards: Vec<Id>,
    pub emergency: bool,
    pub model: Option<Model>,
}

pub struct Case {
    pub variant: Id,
    pub duration: u64,
    pub cards: Vec<Card<'static>>,
    pub edges: Vec<Edit<'static>>,
    pub initial: Vec<(Id, f64, f64)>,
    pub steps: BTreeMap<u64, Batch<'static>>,
    pub snapshots: Vec<u64>,
    pub labels: Vec<Opportunity>,
    pub expected: Vec<Expected>,
}

impl Case {
    fn new(variant: Id, ids: &[Id]) -> Self {
        Self {
            variant,
            duration: DAY,
            cards: ids.iter().map(|&id| card(id)).collect(),
            edges: vec![],
            initial: vec![],
            steps: BTreeMap::new(),
            snapshots: vec![],
            labels: vec![],
            expected: vec![],
        }
    }
    fn at(&mut self, t: u64) -> &mut Batch<'static> {
        self.steps.entry(t).or_default()
    }
    fn observe(&mut self, t: u64, observations: Vec<Observation<'static>>) {
        self.at(t).observations.extend(observations);
    }
    fn reply(&mut self, t: u64, delivery: u64, outcome: Outcome) {
        self.at(t).feedback.push((delivery, outcome));
    }
    fn label(&mut self, t: u64, issue: Id, cards: &[Id]) {
        self.label_for(t, issue, cards, None);
    }
    fn label_for(&mut self, t: u64, issue: Id, cards: &[Id], emergency: Option<bool>) {
        let mut cards = cards.to_vec();
        cards.sort();
        self.labels.push(Opportunity {
            issue,
            cards,
            start: t,
            end: t,
            emergency,
        });
    }
    fn expect(&mut self, t: u64, cards: &[Id]) {
        let mut cards = cards.to_vec();
        cards.sort();
        self.expected.push(Expected {
            at: t,
            cards,
            emergency: false,
            model: None,
        });
    }
}

pub fn card(id: Id) -> Card<'static> {
    let (kind, text) = match id {
        BACKUP => (
            Kind::OpenLoop,
            "Why does the nightly backup fail after sleep?",
        ),
        RESUME => (
            Kind::Concept,
            "Scheduled work can cross a suspend/resume boundary.",
        ),
        HEAT => (Kind::Concept, "Check sustained thermal strain."),
        RAM => (Kind::Concept, "Check physical RAM use."),
        CACHE => (Kind::OpenLoop, "Is the cache growing?"),
        _ if id.starts_with("epistemic/") || id.starts_with("somatic/") => (Kind::Fallback, id),
        _ => (Kind::Concept, id),
    };
    Card { id, kind, text }
}
pub fn memory(card: Id, origin: Id, signal: f64) -> Observation<'static> {
    Observation {
        card,
        origin,
        channel: Channel::Memory,
        signal,
        expires: None,
    }
}
fn external(card: Id, origin: Id, signal: f64) -> Observation<'static> {
    Observation {
        channel: Channel::External,
        ..memory(card, origin, signal)
    }
}
fn replay(card: Id, origin: Id) -> Observation<'static> {
    Observation {
        channel: Channel::Replay,
        ..memory(card, origin, 1.0)
    }
}

pub fn fixtures(name: &str) -> Result<Vec<Case>, String> {
    Ok(match name {
        "silence" => {
            let mut c = Case::new("idle", &[]);
            c.duration = 30 * DAY;
            c.at(0);
            c.at(10 * DAY);
            c.at(20 * DAY).policy = Some(Policy {
                grace_until: 20 * DAY + 300,
                ..Policy::default()
            });
            c.at(20 * DAY + 300);
            c.at(30 * DAY);
            vec![c]
        }
        "resume" => resume(),
        "echo" => vec![echo()],
        "sources" => sources(),
        "somatic" => somatic(),
        "mixed" => mixed(),
        "competition" => {
            let mut c = Case::new("ordered", &["familiar", "fresh"]);
            c.initial = vec![("familiar", 0.90, 0.75), ("fresh", 0.80, 0.0)];
            c.at(0);
            c.label(0, "fresh", &["fresh"]);
            c.expect(0, &["fresh"]);
            vec![c]
        }
        "time" => {
            let mut c = Case::new("gap", &["first", "second"]);
            c.observe(
                0,
                vec![memory("first", "A", 0.9), memory("second", "B", 0.60)],
            );
            c.reply(1, 0, Outcome::Dismiss);
            c.observe(1800, vec![memory("second", "C", 0.99)]);
            c.label(0, "first", &["first"]);
            c.label(1800, "second", &["second"]);
            c.expect(0, &["first"]);
            c.expect(1800, &["second"]);
            c.snapshots = vec![2, 60, 139, 600, 900, 1799];
            vec![c]
        }
        "feedback" => vec![feedback()],
        "lexicon" => vec![lexicon()],
        "policy" => vec![policy()],
        _ => return Err(format!("unknown scenario {name}")),
    })
}

fn resume() -> Vec<Case> {
    let basal = [
        "somatic/strain",
        "somatic/stillness",
        "somatic/change",
        "epistemic/unresolved",
        "epistemic/contradiction",
        "epistemic/resonance",
        "epistemic/recurrence",
        "epistemic/novelty",
        "epistemic/decay",
    ];
    let mut linked = Case::new("linked", &[BACKUP, RESUME, "epistemic/novelty"]);
    let mut local = Case::new("memory", &[BACKUP, RESUME]);
    let mut generic = Case::new("basal", &basal);
    for c in [&mut linked, &mut local] {
        c.edges.push(Edit::Relate(BACKUP, RESUME));
    }
    for (c, a, b) in [
        (&mut linked, BACKUP, RESUME),
        (&mut generic, "epistemic/unresolved", "epistemic/novelty"),
    ] {
        c.observe(0, vec![memory(a, "A", 0.60)]);
        c.observe(3600, vec![external(b, "B", 0.80)]);
        c.reply(3601, 3600, Outcome::Dismiss);
        c.observe(3602, vec![external(b, "B", 0.80), replay(b, "B")]);
        c.observe(
            3603,
            vec![
                external("epistemic/novelty", "N1", 0.9),
                external("epistemic/novelty", "N2", 0.9),
            ],
        );
        c.label(3600, BACKUP, &[BACKUP, RESUME]);
    }
    linked.expected.push(Expected {
        at: 3600,
        cards: vec![RESUME, BACKUP],
        emergency: false,
        model: Some(Model::Decay),
    });
    local.observe(
        0,
        vec![memory(BACKUP, "A", 0.65), memory(RESUME, "B", 0.65)],
    );
    local.label(0, BACKUP, &[BACKUP, RESUME]);
    local.expect(0, &[BACKUP, RESUME]);
    vec![linked, local, generic]
}

fn echo() -> Case {
    let mut c = Case::new("lineage", &[BACKUP, RESUME]);
    c.edges.push(Edit::Relate(BACKUP, RESUME));
    c.observe(
        0,
        vec![
            external(RESUME, "feed", 0.99),
            external(BACKUP, "feed", 0.35),
        ],
    );
    c.observe(1, vec![external(RESUME, "feed", 0.99)]);
    c.observe(2, vec![replay(RESUME, "feed")]);
    c.at(3).policy = Some(Policy {
        external_only: true,
        ..Policy::default()
    });
    c.at(4).policy = Some(Policy::default());
    c.observe(5, vec![memory(BACKUP, "note", 0.68)]);
    c.expect(3, &[RESUME]);
    c.expect(5, &[BACKUP, RESUME]);
    c.label(5, BACKUP, &[BACKUP, RESUME]);
    c
}

// Paired labels stay the same when the feed is disabled. At the gate boundary
// all routes to the initial article already carry one occurrence handle.
fn sources() -> Vec<Case> {
    let mut control = Case::new("notes", &[BACKUP, RESUME]);
    let mut linked = Case::new("syndication", &[BACKUP, RESUME]);
    let mut alone = Case::new("unaccompanied", &[RESUME]);
    for c in [&mut control, &mut linked] {
        c.edges.push(Edit::Relate(BACKUP, RESUME));
        c.observe(0, vec![memory(BACKUP, "question", 0.65)]);
        for t in [1, 60] {
            c.label(t, BACKUP, &[BACKUP, RESUME]);
        }
    }
    for c in [&mut linked, &mut alone] {
        c.observe(1, vec![external(RESUME, "original", 0.65)]);
        c.observe(2, vec![external(RESUME, "original", 0.65)]); // re-poll
        c.observe(3, vec![external(RESUME, "original", 0.65)]); // mirror
        c.observe(4, vec![replay(RESUME, "original")]); // derived note
        c.observe(60, vec![external(RESUME, "follow-up", 0.65)]);
    }
    for t in [1, 2, 3, 4, 60] {
        control.at(t);
    }
    for t in [1, 60] {
        linked.expect(t, &[BACKUP, RESUME]);
    }
    vec![control, linked, alone]
}

// Disable routine delivery in every arm so the measurement and the
// permission to use the emergency lane can be varied independently.
fn somatic() -> Vec<Case> {
    let mut text = Case::new("text_only", &[HEAT]);
    let mut observed = Case::new("unarmed", &[HEAT]);
    let mut authorized = Case::new("sustained", &[HEAT]);
    let rule = Emergency {
        metric_card: HEAT,
        minimum: 0.9,
        sustain_s: 4,
        freshness_s: 3,
        debounce_s: 6,
        daily_limit: 2,
        waive_quiet: false,
    };
    for c in [&mut text, &mut observed, &mut authorized] {
        let base = Policy {
            daily_limit: Some(0),
            emergency: (c.variant != "unarmed").then_some(rule),
            ..Policy::default()
        };
        c.at(0).policy = Some(base);
        c.at(12).policy = Some(Policy {
            quiet: true,
            ..base
        });
        c.at(14).policy = Some(base);
        c.observe(0, vec![memory(HEAT, "word", 1.0)]);
        for t in [14, 20] {
            c.label(t, HEAT, &[HEAT]);
        }
        for (t, id) in [
            (0, "A"),
            (2, "B"),
            (4, "C"),
            (8, "D"),
            (10, "E"),
            (12, "F"),
            (14, "G"),
            (16, "H"),
            (18, "I"),
            (20, "J"),
            (22, "K"),
        ] {
            if c.variant == "text_only" {
                c.at(t);
            } else {
                c.observe(
                    t,
                    vec![Observation {
                        channel: Channel::Somatic,
                        ..memory(HEAT, id, if t == 2 { 0.2 } else { 0.95 })
                    }],
                );
            }
        }
        c.observe(6, vec![replay(HEAT, "C")]);
    }
    for at in [14, 20] {
        authorized.expected.push(Expected {
            at,
            cards: vec![HEAT],
            emergency: true,
            model: None,
        });
    }
    vec![text, observed, authorized]
}

// One timeline and one set of labels for the four source combinations.
// Filtering removes observations, never decision times, cards or policy.
fn mixed() -> Vec<Case> {
    let base = Policy {
        daily_limit: Some(2),
        emergency: Some(Emergency {
            metric_card: RAM,
            minimum: 0.90,
            sustain_s: 4,
            freshness_s: 3,
            debounce_s: 6,
            daily_limit: 1,
            waive_quiet: false,
        }),
        ..Policy::default()
    };
    let reading = |id, ratio| Observation {
        channel: Channel::Somatic,
        ..memory(RAM, id, ratio)
    };
    let events = [
        (0, memory(BACKUP, "question", 0.65)),
        (2, external(RESUME, "bulletin", 0.65)),
        (4, external(RESUME, "bulletin", 0.65)),
        (4, replay(RESUME, "bulletin")),
        // An unlabeled connection can compete for the last routine slot.
        (6, memory(CACHE, "cache", 0.40)),
        (6, external(RAM, "headline", 0.40)),
        (8, reading("low", 0.40)),
        // High activation from headlines alone must not become an emergency.
        (80, external(RAM, "notice-a", 0.65)),
        (80, reading("high-a", 0.95)),
        (82, external(RAM, "notice-b", 0.65)),
        (82, reading("high-b", 0.95)),
        (84, external(RAM, "notice-c", 0.65)),
        (84, reading("high-c", 0.95)),
        // New independent local evidence, after all earlier inputs expired.
        (160, memory(BACKUP, "new-question", 0.65)),
        (160, memory(RESUME, "local-clue", 0.65)),
    ];
    let mut cases = vec![];
    for (variant, feed, ram) in [
        ("memory_only", false, false),
        ("memory_feed", true, false),
        ("memory_ram", false, true),
        ("combined", true, true),
    ] {
        let mut c = Case::new(variant, &[BACKUP, RESUME, CACHE, RAM]);
        c.edges = vec![Edit::Relate(BACKUP, RESUME), Edit::Relate(CACHE, RAM)];
        c.at(0).policy = Some(base);
        c.at(80).policy = Some(Policy {
            quiet: true,
            ..base
        });
        c.at(84).policy = Some(base);
        for (at, mut event) in events {
            let step = c.at(at);
            let enabled = match event.channel {
                Channel::Memory => true,
                Channel::External | Channel::Replay => feed,
                Channel::Somatic => ram,
            };
            if enabled {
                // The duplicate and echo share the original deadline.
                let published = if event.origin == "bulletin" { 2 } else { at };
                event.expires = Some(published + 60);
                step.observations.push(event);
            }
        }
        c.label_for(2, BACKUP, &[BACKUP, RESUME], Some(false));
        c.label_for(84, RAM, &[RAM], Some(true));
        c.label_for(160, BACKUP, &[BACKUP, RESUME], Some(false));

        if feed {
            c.expect(2, &[BACKUP, RESUME]);
        }
        if feed && ram {
            c.expected.push(Expected {
                at: 8,
                cards: vec![CACHE, RAM],
                emergency: false,
                model: Some(Model::Decay),
            });
        }
        if ram {
            c.expected.push(Expected {
                at: 84,
                cards: vec![RAM],
                emergency: true,
                model: None,
            });
        }
        c.expected.push(Expected {
            at: 160,
            cards: vec![RESUME, BACKUP],
            emergency: false,
            model: (feed && ram).then_some(Model::Kalman),
        });
        cases.push(c);
    }
    cases
}

fn feedback() -> Case {
    let mut c = Case::new("recovery", &["first", "second", "later", "other"]);
    c.duration = 3 * DAY;
    c.observe(0, vec![memory("first", "A", 0.99)]);
    c.reply(1, 0, Outcome::Dismiss);
    c.observe(2, vec![memory("second", "B", 0.99)]);
    c.reply(3, 2, Outcome::Dismiss);
    c.reply(4, 2, Outcome::Dismiss);
    let t = 2 * DAY + 4;
    c.observe(t, vec![memory("later", "C", 0.99)]);
    c.reply(t + 1, t, Outcome::Defer { until: t + 5 });
    c.observe(t + 2, vec![memory("other", "D", 0.99)]);
    c.reply(t + 3, t + 2, Outcome::ReachOut);
    c.at(t + 5);
    c.reply(t + 6, t + 5, Outcome::Explore);
    for (at, id) in [
        (0, "first"),
        (2, "second"),
        (t, "later"),
        (t + 2, "other"),
        (t + 5, "later"),
    ] {
        c.expect(at, &[id]);
    }
    c.label(t + 2, "other", &["other"]);
    c.label(t + 5, "later", &["later"]);
    c
}

fn lexicon() -> Case {
    let mut c = Case::new("edits", &[BACKUP, "unrelated"]);
    c.observe(
        0,
        vec![memory(BACKUP, "A", 0.65), memory("unrelated", "B", 0.4)],
    );
    c.at(1).edits = vec![Edit::Add(card(RESUME)), Edit::Relate(BACKUP, RESUME)];
    c.observe(1, vec![memory(RESUME, "C", 0.65)]);
    c.expect(1, &[BACKUP, RESUME]);
    c.label(1, BACKUP, &[BACKUP, RESUME]);
    c.reply(2, 1, Outcome::Reflect);
    c.at(3).edits.push(Edit::Remove(RESUME));
    c.observe(3, vec![memory(RESUME, "D", 0.99)]);
    c.at(4).edits.push(Edit::Resolve(BACKUP));
    c.observe(4, vec![memory(BACKUP, "E", 0.99)]);
    c.at(5).edits.push(Edit::Revoke("B"));
    c
}

fn policy() -> Case {
    let mut c = Case::new("guards", &[HEAT, "routine", "extra"]);
    let base = Policy {
        daily_limit: Some(1),
        absolute_limit: Some(3),
        emergency: Some(Emergency {
            metric_card: HEAT,
            minimum: 0.9,
            sustain_s: 10,
            freshness_s: 6,
            debounce_s: 30,
            daily_limit: 1,
            waive_quiet: false,
        }),
        ..Policy::default()
    };
    for (t, p) in [
        (
            0,
            Policy {
                paused: true,
                ..base
            },
        ),
        (1, Policy { busy: true, ..base }),
        (
            2,
            Policy {
                quiet: true,
                ..base
            },
        ),
        (
            3,
            Policy {
                grace_until: 4,
                ..base
            },
        ),
        (
            4,
            Policy {
                cooldown_until: 5,
                ..base
            },
        ),
        (
            5,
            Policy {
                uncertain: true,
                ..base
            },
        ),
        (
            6,
            Policy {
                workspace_churn: true,
                ..base
            },
        ),
        (7, base),
    ] {
        c.at(t).policy = Some(p);
    }
    c.observe(
        0,
        vec![
            memory("routine", "note", 0.99),
            external(HEAT, "overheat", 1.0),
        ],
    );
    c.observe(8, vec![memory("extra", "another", 1.0)]);
    let sample = |id| Observation {
        channel: Channel::Somatic,
        ..memory(HEAT, id, 0.96)
    };
    c.observe(9, vec![sample("old")]);
    c.at(20);
    c.observe(21, vec![sample("S1")]);
    c.observe(26, vec![sample("S2")]);
    c.observe(31, vec![sample("S3")]);
    c.observe(36, vec![sample("S4")]);
    c.expect(7, &["routine"]);
    c.expected.push(Expected {
        at: 31,
        cards: vec![HEAT],
        emergency: true,
        model: None,
    });
    c.label(7, "routine", &["routine"]);
    c.label(31, HEAT, &[HEAT]);
    c
}
