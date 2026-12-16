//! A comparison starts from one authorized projection. Each configuration
//! gets its own bounded replay and a fresh observation-only gate.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::history::{Caps, Clock, Cycle, Fingerprint, History, Projected, Reading, Scan};
use super::somatic::{Sample, Status};
use super::{Decision, Error, Lexicon, Score, revision};
use crate::{Channel, Reason};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Arm {
    MemoryOnly,
    MemoryFeed,
    MemoryRam,
    Combined,
}

// Only this extra series persists between polls, in process memory. A new
// process breaks physical continuity for both the observer and the control.
#[derive(Default, Clone)]
pub struct Series(Vec<Sample>);

#[derive(Serialize, Deserialize)]
pub struct Finding {
    pub decision: Decision,
    pub winner: Option<String>,
    pub emergency: bool,
    pub score: Option<f64>,
    pub pruned: usize,
    // Only for aggregating a replay as it runs. Do not expand the private
    // observer database or change the serialized paired report.
    #[serde(skip)]
    pub rejections: BTreeMap<Reason, usize>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Label {
    Useful,
    Unhelpful,
    Unsure,
}

// These are salted handles, never card names, evidence IDs or source text.
#[derive(Serialize, Deserialize)]
pub struct Question {
    pub target: String,
    pub cards: Vec<String>,
    pub emergency: bool,
    #[serde(skip)]
    pub label: Option<Label>,
}

#[derive(Serialize, Deserialize)]
pub struct Poll {
    pub somatic: Option<Status>,
    pub arms: BTreeMap<Arm, Finding>,
    pub questions: Vec<Question>,
}

fn card_key(salt: &Fingerprint, id: &str) -> String {
    revision(&format!("review/card/v1/{salt:?}/{id}"))
}

impl Lexicon {
    pub fn review_index<'a>(&'a self, salt: &Fingerprint) -> BTreeMap<String, &'a str> {
        self.cards
            .keys()
            .map(|id| (card_key(salt, id), id.as_str()))
            .collect()
    }
}

impl Question {
    fn new(salt: &Fingerprint, candidate: Option<&Score>) -> Self {
        let emergency = candidate.is_some_and(|s| s.emergency);
        Self::for_cards(salt, candidate.map_or(&[], |s| &s.cards[..]), emergency)
    }

    pub(super) fn for_cards(salt: &Fingerprint, ids: &[String], emergency: bool) -> Self {
        let cards: Vec<_> = ids.iter().map(|id| card_key(salt, id)).collect();
        let target = revision(&format!(
            "review/target/v1/{salt:?}/{emergency}/{}",
            cards.concat()
        ));
        Self {
            target,
            cards,
            emergency,
            label: None,
        }
    }

    // Bind the answer to this home, poll and target. The suffix also gives
    // the local reviewer an order independent of winning arm and score.
    pub fn id(&self, sequence: u64) -> String {
        let key = revision(&format!("review/v1/{sequence}/{}", self.target));
        format!("{sequence}-{}", &key[..24])
    }
}

impl Projected<'_> {
    fn control(&self, feed: bool, ram: bool) -> Self {
        let mut activity = self.activity.clone();
        if !feed {
            activity.external = None;
        }
        if !ram {
            activity.somatic = None;
        }
        Self {
            clock: self.clock,
            blocks: self.blocks,
            max_traces: self.max_traces,
            counts: self.counts.clone(),
            activity,
            traces: self
                .traces
                .iter()
                .filter(|t| feed || t.channel == Channel::Memory)
                .cloned()
                .collect(),
            caps: Caps {
                memory: self.caps.memory,
                external: if feed { self.caps.external } else { None },
                somatic: if ram { self.caps.somatic } else { None },
            },
        }
    }
}

impl Series {
    pub fn observe(
        &mut self,
        history: &mut History,
        lexicon: &Lexicon,
        scan: Scan<'_>,
        reading: Reading,
        review: Option<u64>,
    ) -> Result<(Cycle, Poll), Error> {
        let clock = Clock::advance(history.clock, reading, scan.limits);
        let feed = scan.feeds.is_some();
        let ram = scan.somatic.is_some();
        let mut ram_only = History {
            samples: std::mem::take(&mut self.0),
            ..History::default()
        };
        let batch = history.project(
            lexicon,
            &scan,
            clock,
            reading.elapsed,
            (feed && ram).then_some(&mut ram_only),
        )?;
        let mut poll = Poll {
            somatic: batch.activity.somatic,
            arms: BTreeMap::new(),
            questions: vec![],
        };
        let mut targets = BTreeMap::new();
        let mut record = |arm, c: &Cycle| {
            let mut winner = None;
            for s in &c.candidates {
                if s.reason != Reason::Winner && (review.is_none() || s.origins.is_empty()) {
                    continue;
                }
                let question = Question::new(scan.salt, Some(s));
                if s.reason == Reason::Winner {
                    winner = Some(question.target.clone());
                }
                if review.is_some() {
                    targets.insert(question.target.clone(), question);
                }
            }
            poll.arms.insert(
                arm,
                Finding {
                    decision: c.summary.decision,
                    winner,
                    emergency: c.summary.proposed_emergency,
                    score: c.summary.proposed_score,
                    pruned: c.summary.activity.pruned,
                    rejections: c.summary.rejection_reasons.clone(),
                },
            );
        };
        if feed || ram {
            record(
                Arm::MemoryOnly,
                &batch
                    .control(false, false)
                    .finish(lexicon, &mut History::default(), None)?,
            );
        }
        if feed && ram {
            record(
                Arm::MemoryFeed,
                &batch
                    .control(true, false)
                    .finish(lexicon, &mut History::default(), None)?,
            );
            record(
                Arm::MemoryRam,
                &batch
                    .control(false, true)
                    .finish(lexicon, &mut ram_only, None)?,
            );
            self.0 = ram_only.samples;
        }
        // Reuse the ordinary result for the richest authorized configuration.
        let primary = batch.finish(lexicon, history, None)?;
        record(
            match (feed, ram) {
                (true, true) => Arm::Combined,
                (false, true) => Arm::MemoryRam,
                (true, false) => Arm::MemoryFeed,
                (false, false) => Arm::MemoryOnly,
            },
            &primary,
        );
        if let Some(sequence) = review {
            // Present identical targets only once, plus one sampled alternative.
            let winners: BTreeSet<_> = poll
                .arms
                .values()
                .filter_map(|a| a.winner.as_ref())
                .collect();
            for key in winners {
                poll.questions
                    .push(targets.remove(key).ok_or(Error::InvalidHistory)?);
            }
            if let Some(other) = targets
                .into_values()
                .min_by_key(|q| revision(&format!("alternative/{sequence}/{}", q.target)))
            {
                poll.questions.push(other);
            }
            if poll.questions.is_empty() {
                poll.questions.push(Question::new(scan.salt, None));
            }
            poll.questions.sort_by_cached_key(|q| q.id(sequence));
        }
        Ok((primary, poll))
    }
}

/// Public comparison has no card, review, scope or evidence handles. Counts
/// describe opportunities to propose, never deliveries or feedback outcomes.
#[derive(Default, Serialize)]
pub struct Report {
    pub polls: usize,
    pub first_wall: Option<u64>,
    pub last_wall: Option<u64>,
    pub ram_samples: usize,
    pub ram_unavailable: usize,
    pub ram_unapproved: usize,
    pub sampled_polls: usize,
    pub questions: usize,
    pub answered: usize,
    pub arms: BTreeMap<Arm, Totals>,
    #[serde(skip)]
    previous: BTreeMap<Arm, String>,
}

#[derive(Default, Serialize)]
pub struct Totals {
    pub proposals: usize,
    pub emergencies: usize,
    pub repeated: usize,
    pub pruned_polls: usize,
    pub added: usize,
    pub lost: usize,
    pub changed: usize,
    pub useful_proposed: usize,
    pub unhelpful_proposed: usize,
    pub unsure_proposed: usize,
    pub useful_missed: usize,
}

impl Report {
    /// Consume retained polls chronologically, including silent polls.
    pub fn include(&mut self, wall: u64, poll: &Poll) -> Result<(), Error> {
        let baseline = &poll
            .arms
            .get(&Arm::MemoryOnly)
            .ok_or(Error::InvalidHistory)?
            .winner;
        if self.polls > 0 && !self.arms.keys().eq(poll.arms.keys()) {
            return Err(Error::InvalidHistory);
        }
        self.polls += 1;
        self.first_wall.get_or_insert(wall);
        self.last_wall = Some(wall);
        match poll.somatic {
            Some(Status::Sampled) => self.ram_samples += 1,
            Some(Status::Unavailable) => self.ram_unavailable += 1,
            Some(Status::Unapproved) => self.ram_unapproved += 1,
            None => (),
        }
        self.sampled_polls += usize::from(!poll.questions.is_empty());
        self.questions += poll.questions.len();
        self.answered += poll.questions.iter().filter(|q| q.label.is_some()).count();
        for (&arm, f) in &poll.arms {
            if f.winner.is_some() != (f.decision == Decision::Proposed)
                || f.score.is_some() != f.winner.is_some()
                || (f.emergency && f.winner.is_none())
            {
                return Err(Error::InvalidHistory);
            }
            let a = self.arms.entry(arm).or_default();
            a.pruned_polls += usize::from(f.pruned > 0);
            a.emergencies += usize::from(f.emergency);
            if let Some(target) = &f.winner {
                a.proposals += 1;
                a.repeated += usize::from(self.previous.get(&arm) == Some(target));
                self.previous.insert(arm, target.clone());
            } else {
                self.previous.remove(&arm);
            }
            match (baseline, &f.winner) {
                (None, Some(_)) => a.added += 1,
                (Some(_), None) => a.lost += 1,
                (Some(x), Some(y)) if x != y => a.changed += 1,
                _ => (),
            }
            for q in &poll.questions {
                match (f.winner.as_ref() == Some(&q.target), q.label) {
                    (true, Some(Label::Useful)) => a.useful_proposed += 1,
                    (true, Some(Label::Unhelpful)) => a.unhelpful_proposed += 1,
                    (true, Some(Label::Unsure)) => a.unsure_proposed += 1,
                    (false, Some(Label::Useful)) => a.useful_missed += 1,
                    _ => (),
                }
            }
        }
        Ok(())
    }
}
