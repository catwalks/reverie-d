//! Supervised delivery evaluation. Nothing here can claim an offer, train
//! the gate, start a schedule, or infer a human interruption from outreach.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::experiment::{Label, Question};
use super::history::{Cycle, Fingerprint};
use super::{Lexicon, Score, revision};
use crate::{DAY, Reason, delivery::Completion};

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub retention_s: u64,
    pub max_events: usize,
    pub review_every: u64,
    pub window_s: u64,
}

impl Policy {
    pub fn valid(self) -> bool {
        (1..=31 * DAY).contains(&self.retention_s)
            && (2..=50_000).contains(&self.max_events)
            && (1..=50_000).contains(&self.review_every)
            && (1..self.retention_s).contains(&self.window_s)
    }
}

fn target(salt: &Fingerprint, candidate: &Score) -> Question {
    let mut cards = candidate.cards.clone();
    cards.sort();
    Question::for_cards(salt, &cards, candidate.emergency)
}

/// One question per sampled poll, independent of eligibility, scoring and
/// subsequent claims. A silent scan with no supported cards still gets a vote.
pub fn sample(salt: &Fingerprint, cycle: &Cycle, ordinal: u64) -> Question {
    cycle
        .candidates
        .iter()
        .filter(|c| !c.origins.is_empty())
        .map(|c| target(salt, c))
        .min_by_key(|q| q.id(ordinal))
        .unwrap_or_else(|| Question::for_cards(salt, &[], false))
}

pub fn granted(salt: &Fingerprint, cycle: &Cycle) -> Option<Question> {
    cycle
        .candidates
        .iter()
        .find(|c| c.reason == Reason::Winner)
        .map(|c| target(salt, c))
}

impl Lexicon {
    pub fn routine(&self, salt: &Fingerprint, mut cards: Vec<String>) -> Option<Question> {
        cards.sort();
        if cards.len() > 2
            || (cards.len() == 2 && cards[0] == cards[1])
            || !cards.iter().all(|id| self.approved(id))
        {
            return None;
        }
        Some(Question::for_cards(salt, &cards, false))
    }
}

#[derive(Clone, Copy)]
pub enum Kind {
    Poll { continuous: bool },
    Spark(Option<Completion>),
    Routine { dismissed: Option<bool> },
}

impl Kind {
    fn reviewable(self) -> bool {
        !matches!(
            self,
            Self::Spark(None | Some(Completion::NoFeedback | Completion::Released))
        )
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
pub struct Rating {
    pub label: Label,
    pub interrupted: Option<bool>,
}

pub struct Event {
    pub sequence: u64,
    pub wall: u64,
    pub kind: Kind,
    pub question: Option<Question>,
    pub rating: Option<Rating>,
}

impl Event {
    pub fn poll(&self) -> bool {
        matches!(self.kind, Kind::Poll { .. })
    }

    /// Pending/uncertain grants and no-feedback closures lack a confirmed outcome.
    pub fn review_id(&self) -> Option<String> {
        let q = self.question.as_ref()?;
        if !self.kind.reviewable() {
            return None;
        }
        let key = revision(&format!("trial/v1/{}/{}", self.sequence, q.target));
        Some(format!("t{}-{}", self.sequence, &key[..24]))
    }
}

#[derive(Default, Serialize)]
pub struct Outcomes {
    pub wakes: usize,
    pub useful: usize,
    pub unhelpful: usize,
    pub unsure: usize,
    pub unrated: usize,
    pub dismissals: usize,
    pub dismissal_known: usize,
    pub interruptions: usize,
    pub interruption_known: usize,
    pub useful_per_decided: Option<f64>,
    pub dismissed_per_known: Option<f64>,
    pub interrupted_per_known: Option<f64>,
}

impl Outcomes {
    fn rates(&mut self) {
        fn fraction(count: usize, n: usize) -> Option<f64> {
            (n > 0).then(|| count as f64 / n as f64)
        }
        self.useful_per_decided = fraction(self.useful, self.useful + self.unhelpful);
        self.dismissed_per_known = fraction(self.dismissals, self.dismissal_known);
        self.interrupted_per_known = fraction(self.interruptions, self.interruption_known);
    }

    fn add(&mut self, rating: Option<Rating>, dismissed: Option<bool>) {
        self.wakes += 1;
        self.dismissal_known += usize::from(dismissed.is_some());
        self.dismissals += usize::from(dismissed == Some(true));
        if let Some(r) = rating {
            match r.label {
                Label::Useful => self.useful += 1,
                Label::Unhelpful => self.unhelpful += 1,
                Label::Unsure => self.unsure += 1,
            }
            self.interruption_known += usize::from(r.interrupted.is_some());
            self.interruptions += usize::from(r.interrupted == Some(true));
        } else {
            self.unrated += 1;
        }
    }
}

#[derive(Default, Serialize)]
pub struct Opportunities {
    pub sampled: usize,
    pub answered: usize,
    pub useful: usize,
    pub useful_without_target: usize,
    pub incomplete_window: usize,
    pub unknown_coverage: usize,
    pub both: usize,
    pub spark_only: usize,
    pub routine_only: usize,
    pub neither: usize,
}

#[derive(Default, Serialize)]
pub struct Report {
    pub polls: usize,
    pub gaps: usize,
    pub covered_s: u64,
    pub reordered: bool,
    pub grants: usize,
    pub pending: usize,
    pub no_feedback: usize,
    pub spark: Outcomes,
    pub routine: Outcomes,
    pub opportunities: Opportunities,
    pub comparable: usize,
    pub spark_misses: Option<usize>,
    pub routine_misses: Option<usize>,
}

#[derive(Default)]
struct Index<'a> {
    times: BTreeMap<&'a str, Vec<u64>>,
    unknown: BTreeMap<&'a str, Vec<u64>>,
}

impl<'a> Index<'a> {
    fn record(&mut self, event: &'a Event, confirmed: bool) {
        let Some(q) = &event.question else { return };
        let key = if q.cards.is_empty() { "" } else { &q.target };
        let rows = if confirmed && !key.is_empty() {
            &mut self.times
        } else {
            &mut self.unknown
        };
        rows.entry(key).or_default().push(event.wall);
    }

    fn hit(&self, target: &str, from: u64, to: u64) -> Option<bool> {
        let contains = |times: &Vec<u64>| {
            times
                .get(times.partition_point(|t| *t < from))
                .is_some_and(|t| *t <= to)
        };
        if self.times.get(target).is_some_and(contains) {
            Some(true)
        } else if self.unknown.get(target).is_some_and(contains)
            || self.unknown.get("").is_some_and(contains)
        {
            None
        } else {
            Some(false)
        }
    }
}

/// Input is ordered by wall time and sequence. Only compare forward windows bracketed
/// by regular polls. One wake can cover repeated samples of the same issue.
pub fn compare(events: &[Event], window: u64, interval: u64, routine_complete: bool) -> Report {
    let mut result = Report::default();
    let mut sparks = Index::default();
    let mut routine = Index::default();
    let mut previous = 0;
    for e in events {
        // Routine entries are backfilled. A reversal among the coordinator's
        // own records makes wall-time comparisons ambiguous after rollback.
        if !matches!(e.kind, Kind::Routine { .. }) {
            result.reordered |= e.sequence < previous;
            previous = e.sequence;
        }
        match e.kind {
            Kind::Poll { .. } => result.polls += 1,
            Kind::Routine { dismissed } => {
                result.routine.add(e.rating, dismissed);
                routine.record(e, true);
            }
            Kind::Spark(completion) => {
                result.grants += 1;
                match completion {
                    None => result.pending += 1,
                    Some(Completion::NoFeedback | Completion::Released) => result.no_feedback += 1,
                    Some(c) => result.spark.add(e.rating, Some(c == Completion::Dismiss)),
                }
                sparks.record(e, e.kind.reviewable());
            }
        }
    }
    let q = &mut result.opportunities;
    let mut next = None;
    let mut end = 0;
    for e in events.iter().rev() {
        let Kind::Poll { continuous } = e.kind else {
            continue;
        };
        match next {
            Some((time, true)) if time >= e.wall && time - e.wall <= 2 * interval + 2 => {
                result.covered_s += time - e.wall;
            }
            _ => {
                result.gaps += usize::from(next.is_some());
                end = e.wall;
            }
        }
        next = Some((e.wall, continuous));
        let Some(topic) = e.question.as_ref() else {
            continue;
        };
        q.sampled += 1;
        let Some(rating) = e.rating else { continue };
        q.answered += 1;
        if rating.label != Label::Useful {
            continue;
        }
        q.useful += 1;
        let until = e.wall.saturating_add(window);
        if topic.cards.is_empty() {
            q.useful_without_target += 1;
        } else if end < until {
            q.incomplete_window += 1;
        } else if !routine_complete || result.reordered {
            q.unknown_coverage += 1;
        } else {
            match (
                sparks.hit(&topic.target, e.wall, until),
                routine.hit(&topic.target, e.wall, until),
            ) {
                (Some(true), Some(true)) => q.both += 1,
                (Some(true), Some(false)) => q.spark_only += 1,
                (Some(false), Some(true)) => q.routine_only += 1,
                (Some(false), Some(false)) => q.neither += 1,
                _ => q.unknown_coverage += 1,
            }
        }
    }
    if result.reordered {
        result.covered_s = 0;
    }
    result.comparable = q.both + q.spark_only + q.routine_only + q.neither;
    if result.comparable > 0 {
        result.spark_misses = Some(q.neither + q.routine_only);
        result.routine_misses = Some(q.neither + q.spark_only);
    }
    result.spark.rates();
    result.routine.rates();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    const POLL: Kind = Kind::Poll { continuous: true };
    const SPARK: Kind = Kind::Spark(Some(Completion::Dismiss));
    const ROUTINE: Kind = Kind::Routine {
        dismissed: Some(false),
    };
    fn event(wall: u64, kind: Kind, topic: &str) -> Event {
        Event {
            sequence: wall,
            wall,
            kind,
            question: Some(Question::for_cards(
                &[7; 32],
                &topic
                    .split_whitespace()
                    .map(str::to_string)
                    .collect::<Vec<_>>(),
                false,
            )),
            rating: Some(Rating {
                label: Label::Useful,
                interrupted: None,
            }),
        }
    }

    #[test]
    fn exact_target_and_inclusive_forward_window_share_one_denominator() {
        let rows = [
            event(0, POLL, "a b"),
            event(0, SPARK, "a b"),
            event(5, ROUTINE, "a b"),
            event(10, POLL, "c"),
            event(11, SPARK, "c"),
            event(16, ROUTINE, "c"),
            event(19, SPARK, "d"),
            event(20, POLL, "d"),
            event(20, ROUTINE, "d"),
            event(30, POLL, "a b"),
            event(32, SPARK, "a"),
            event(33, ROUTINE, "b"),
            event(40, POLL, "open"),
        ];
        let r = compare(&rows, 5, 10, true);
        let q = &r.opportunities;
        assert_eq!(
            (q.both, q.spark_only, q.routine_only, q.neither),
            (1, 1, 1, 1)
        );
        assert_eq!(
            (r.comparable, r.spark_misses, r.routine_misses),
            (4, Some(2), Some(2))
        );
        assert_eq!(q.incomplete_window, 1);
        assert_eq!((r.gaps, r.covered_s), (0, 40));
        assert_eq!(r.spark.dismissed_per_known, Some(1.0));
        assert_eq!(r.spark.useful_per_decided, Some(1.0));
        assert_eq!(r.spark.interrupted_per_known, None);
        let r = compare(&rows, 5, 10, false);
        assert_eq!(
            (r.comparable, r.spark_misses, r.routine_misses),
            (0, None, None)
        );
        assert_eq!(r.opportunities.unknown_coverage, 4);
    }

    #[test]
    fn failure_silence_and_discontinuity_do_not_become_misses() {
        let rows = [
            event(0, POLL, "a"),
            event(1, Kind::Spark(None), "a"),
            event(5, POLL, "b"),
            event(6, Kind::Spark(Some(Completion::NoFeedback)), "b"),
            event(10, POLL, "c"),
            event(11, ROUTINE, ""),
            event(15, POLL, ""),
            event(20, POLL, "d"),
            event(25, Kind::Poll { continuous: false }, "e"),
            event(100, POLL, "f"),
        ];
        let r = compare(&rows, 5, 5, true);
        let q = r.opportunities;
        assert_eq!(
            (
                q.useful,
                q.useful_without_target,
                q.unknown_coverage,
                q.incomplete_window
            ),
            (7, 1, 3, 3)
        );
        assert_eq!(
            (r.grants, r.spark.wakes, r.pending, r.no_feedback),
            (2, 0, 1, 1)
        );
        assert_eq!((r.gaps, r.covered_s), (2, 20));
        assert_eq!(r.comparable, 0);
    }
}
