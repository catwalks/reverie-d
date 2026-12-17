//! Replay a complete authorized scan under supplied clocks. Evaluation can use
//! a coordinator frame but never acquires a writer or changes its budget.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::somatic;
use super::sources::{FeedBatch, FeedStats, Occurrence};
use super::{Blocks, Counts, Decision, Error, Lexicon, OpaqueRef, Rule, Score, markdown, matching};
use crate::delivery::Frame;
use crate::evidence::{Observation, Support};
use crate::{Channel, DAY, Model, Reason};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    pub interval_s: u64,
    pub retention_s: u64,
    pub sample_size: usize,
    pub max_traces: usize,
    pub max_decisions: usize,
    pub grace_s: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            interval_s: 60,
            retention_s: DAY,
            sample_size: 128,
            max_traces: 2048,
            max_decisions: 128,
            grace_s: 30,
        }
    }
}

impl Limits {
    pub fn valid(&self) -> bool {
        self.interval_s > 0
            && self.interval_s <= DAY
            && self.retention_s > 0
            && self.retention_s <= i64::MAX as u64 / 2
            && self.grace_s <= DAY
            && self.sample_size > 0
            && self.max_traces > 0
            && self.max_decisions > 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Timing {
    Startup,
    Restart,
    Regular,
    Resume,
    Rollback,
}

/// Seconds since the Unix epoch and monotonic seconds since the previous
/// committed scan. A missing monotonic delta identifies a new process.
#[derive(Clone, Copy)]
pub struct Reading {
    pub wall: u64,
    pub elapsed: Option<u64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Clock {
    pub wall: u64,
    pub at: u64,
    pub elapsed_s: u64,
    pub timing: Timing,
    pub grace_until: u64,
}

impl Clock {
    pub fn advance(last: Option<Self>, reading: Reading, limits: Limits) -> Self {
        let wall = reading.wall;
        let Some(prev) = last else {
            return Self {
                wall,
                at: wall,
                elapsed_s: 0,
                timing: Timing::Startup,
                grace_until: wall.saturating_add(limits.grace_s),
            };
        };
        // A suspend may stop the platform monotonic clock. Count a forward
        // wall gap once. A backward adjustment may never rejuvenate evidence.
        let mono = reading.elapsed.unwrap_or(0);
        let at = wall.max(prev.at.saturating_add(mono));
        let elapsed_s = at - prev.at;
        let gap = wall.saturating_sub(prev.wall);
        let timing = if wall < prev.wall
            || gap.saturating_add(2) < mono
            || (reading.elapsed.is_none() && wall < prev.at)
        {
            Timing::Rollback
        } else if reading.elapsed.is_none() {
            Timing::Restart
        } else if gap > mono.saturating_add(2) || elapsed_s > 2 * limits.interval_s + 2 {
            Timing::Resume
        } else {
            Timing::Regular
        };
        let grace_until = if timing == Timing::Regular {
            prev.grace_until
        } else {
            at.saturating_add(limits.grace_s)
        };
        Self {
            wall,
            at,
            elapsed_s,
            timing,
            grace_until,
        }
    }
}

pub type Fingerprint = [u8; 32];

fn fingerprint(salt: &Fingerprint, key: &markdown::Key) -> Fingerprint {
    let mut hash = Sha256::new();
    hash.update(b"reverie/memory/v1");
    hash.update(salt);
    for part in std::iter::once(&key.text).chain(&key.targets) {
        hash.update((part.len() as u64).to_be_bytes());
        hash.update(part.as_bytes());
    }
    hash.finalize().into()
}

/// Private storage records, deliberately excluded from serializable reports.
#[derive(Clone, Copy)]
pub struct Origin {
    pub id: u64,
    pub first_seen: u64,
    pub expires: u64,
    pub sampled: bool,
    pub present: bool,
}

impl Origin {
    // Keep a digest alone for a continuously present, expired fragment.
    const EXPIRED: Self = Self {
        id: 0,
        first_seen: 0,
        expires: 0,
        sampled: false,
        present: true,
    };
}

#[derive(Default, Clone)]
pub struct History {
    pub clock: Option<Clock>,
    pub serial: u64,
    pub origins: BTreeMap<Fingerprint, Origin>,
    pub external: BTreeMap<Fingerprint, Occurrence>,
    pub samples: Vec<somatic::Sample>,
    pub suppress_unknown_until: u64,
}

/// A bounded synthetic memory input. The adapter, never the observation
/// program, supplies identity, release time and the permitted signal.
#[derive(Clone, Copy)]
pub struct TypedMemory<'a> {
    pub fingerprint: Fingerprint,
    pub released: u64,
    pub association: Option<&'a str>,
}

pub struct Scan<'a> {
    pub notes: &'a [String],
    pub feeds: Option<&'a FeedBatch>,
    pub somatic: Option<(&'a somatic::Policy, Option<f64>)>,
    pub max_fragments: usize,
    pub signal_cap: f64,
    pub blocks: Blocks,
    pub limits: Limits,
    pub salt: &'a Fingerprint,
    pub roots_changed: bool,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Activity {
    pub first_seen: usize,
    pub sampled: usize,
    pub pending: usize,
    pub replayed: usize,
    pub expired: usize,
    pub removed: usize,
    pub pruned: usize,
    pub suppressed: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external: Option<FeedStats>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub somatic: Option<somatic::Status>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Summary {
    pub clock: Clock,
    pub counts: Counts,
    pub activity: Activity,
    pub decision: Decision,
    pub traces: usize,
    pub rejected: usize,
    pub rejection_reasons: BTreeMap<Reason, usize>,
    pub proposed_score: Option<f64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub proposed_emergency: bool,
}

/// Replay always uses the original channel, including for a mirrored item.
#[derive(Debug, Clone, Serialize)]
pub struct Trace {
    #[serde(skip)]
    pub id: u64,
    pub origin: OpaqueRef,
    pub card: String,
    pub channel: Channel,
    pub at: u64,
    pub expires: u64,
    pub signal: f64,
    pub valence: f64,
    pub selected: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample: Option<somatic::Sample>,
    #[serde(skip)]
    pub(super) first_observation: bool,
}

impl Trace {
    pub fn new(
        channel: Channel,
        id: u64,
        card: String,
        at: u64,
        expires: u64,
        signal: f64,
        valence: f64,
    ) -> Self {
        Self {
            id,
            origin: OpaqueRef(format!("ref_{id:019}")),
            card,
            channel,
            at,
            expires,
            signal,
            valence,
            selected: false,
            sample: None,
            first_observation: false,
        }
    }
}

// The display mode can be changed by adapters. Never use it as permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Delivery {
    Memory,
    SyntheticMixed,
}

#[derive(Debug, Serialize)]
pub struct Cycle {
    #[serde(skip)]
    pub(super) delivery: Option<Delivery>,
    pub mode: &'static str,
    pub model: Model,
    pub threshold: f64,
    pub gate: Blocks,
    pub summary: Summary,
    pub evidence: Vec<Trace>,
    pub activations: BTreeMap<String, f64>,
    pub candidates: Vec<Score>,
}

/// Diagnostic only. No issue, card or evidence identifiers leave the evaluator.
/// A missing replacement means no other eligible candidate would win.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct IssueChange {
    pub support_count: usize,
    pub replacement_score: Option<f64>,
}

impl Lexicon {
    /// Compare against the same pre-grant frame and already ranked candidates.
    /// Never re-score, mutate the winner or combine support from separate grants.
    pub fn issue_shadow(&self, cycle: &Cycle, frame: &Frame) -> Option<IssueChange> {
        let covered = |candidate: &Score| {
            self.cards
                .get(&candidate.issue)
                .is_some_and(|card| card.header.kind == super::CardKind::OpenLoop)
                && frame.handled.iter().any(|prior| {
                    prior.until > cycle.summary.clock.at
                        && prior.issue == candidate.issue
                        && prior.cards.iter().all(|id| self.approved(id))
                        && candidate
                            .origins
                            .iter()
                            .all(|origin| prior.origins.iter().any(|id| id == origin.as_str()))
                })
        };
        let winner = cycle
            .candidates
            .iter()
            .find(|c| c.reason == Reason::Winner)?;
        if !covered(winner) {
            return None;
        }
        let replacement = cycle
            .candidates
            .iter()
            .find(|c| c.reason == Reason::Outranked && !covered(c));
        Some(IssueChange {
            support_count: winner.origins.len(),
            replacement_score: replacement.map(|c| c.score),
        })
    }
}

impl History {
    /// Map a subset of a completed scan back to existing memory identities.
    /// Never allocate identities or expose text, source keys or fingerprints.
    pub fn memory_ids(
        &self,
        notes: &[String],
        salt: &Fingerprint,
        limit: usize,
    ) -> Result<BTreeSet<u64>, Error> {
        let fragments = markdown::extract(notes, limit, &mut Counts::default())?;
        Ok(fragments
            .keys()
            .filter_map(|key| {
                let origin = self.origins.get(&fingerprint(salt, key))?;
                (origin.present && origin.sampled && origin.id != 0).then_some(origin.id)
            })
            .collect())
    }

    /// Called on scratch state. Commit the entire result or discard the change.
    pub fn observe(
        &mut self,
        lexicon: &Lexicon,
        scan: Scan<'_>,
        reading: Reading,
    ) -> Result<Cycle, Error> {
        let clock = Clock::advance(self.clock, reading, scan.limits);
        self.observe_at(lexicon, scan, clock, reading.elapsed, None)
    }

    pub fn observe_at(
        &mut self,
        lexicon: &Lexicon,
        scan: Scan<'_>,
        clock: Clock,
        elapsed: Option<u64>,
        frame: Option<&Frame>,
    ) -> Result<Cycle, Error> {
        if frame.is_some() && (scan.feeds.is_some() || scan.somatic.is_some()) {
            return Err(Error::InvalidLimits);
        }
        self.project(lexicon, &scan, clock, elapsed, None)?.finish(
            lexicon,
            self,
            frame.map(|f| (f, Delivery::Memory)),
        )
    }

    fn typed_key(salt: &Fingerprint, fingerprint: &Fingerprint) -> Fingerprint {
        Sha256::new()
            .chain_update(b"reverie/typed/v1")
            .chain_update(salt)
            .chain_update(fingerprint)
            .finalize()
            .into()
    }

    pub fn typed_id(&self, salt: &Fingerprint, fingerprint: &Fingerprint) -> Option<u64> {
        let origin = self.origins.get(&Self::typed_key(salt, fingerprint))?;
        (origin.present && origin.sampled && origin.expires > self.clock?.at).then_some(origin.id)
    }

    /// A typed observation has no Markdown or aliases. Give it one durable
    /// identity even when the program is quiet. Rechecks keep its original age.
    pub fn synthetic_memory(
        &mut self,
        lexicon: &Lexicon,
        scan: Scan<'_>,
        clock: Clock,
        frame: &Frame,
        event: TypedMemory<'_>,
    ) -> Result<Cycle, Error> {
        if scan.feeds.is_some() || scan.somatic.is_some() || event.released > clock.at {
            return Err(Error::InvalidLimits);
        }
        let key = Self::typed_key(scan.salt, &event.fingerprint);
        let prior = self.origins.remove(&key);
        let mut projected = self.project(lexicon, &scan, clock, Some(clock.elapsed_s), None)?;
        let expires = event.released.saturating_add(scan.limits.retention_s);
        let origin = match prior {
            Some(old) if old.first_seen == event.released && old.present => old,
            None if clock.at == event.released => {
                self.serial = self.serial.checked_add(1).ok_or(Error::InvalidHistory)?;
                projected.activity.first_seen += 1;
                projected.activity.sampled += 1;
                Origin {
                    id: self.serial,
                    first_seen: event.released,
                    expires,
                    present: true,
                    sampled: true,
                }
            }
            _ => return Err(Error::InvalidHistory),
        };
        self.origins.insert(key, origin);
        if origin.expires.min(expires) > clock.at {
            projected.activity.replayed += usize::from(prior.is_some());
            projected.counts.origins += 1;
            if let Some(card) = event.association
                && let Some(approved) = lexicon.cards.get(card)
                && approved.header.kind == super::CardKind::Epistemic
                && scan.signal_cap > 0.0
            {
                let mut trace = Trace::new(
                    Channel::Memory,
                    origin.id,
                    card.to_owned(),
                    origin.first_seen,
                    origin.expires.min(expires),
                    scan.signal_cap.min(0.80),
                    approved.header.valence,
                );
                trace.first_observation = prior.is_none();
                projected.traces.push(trace);
            }
        }
        projected.finish(lexicon, self, Some((frame, Delivery::Memory)))
    }

    /// Only for an explicitly opted-in synthetic experiment. Ordinary scans,
    /// stored snapshots and paired observation cannot select this path.
    pub fn synthetic_mixed(
        &mut self,
        lexicon: &Lexicon,
        scan: Scan<'_>,
        clock: Clock,
        frame: &Frame,
    ) -> Result<Cycle, Error> {
        if scan.feeds.is_none() || scan.somatic.is_some() {
            return Err(Error::InvalidLimits);
        }
        self.project(lexicon, &scan, clock, Some(clock.elapsed_s), None)?
            .finish(lexicon, self, Some((frame, Delivery::SyntheticMixed)))
    }

    // Assign origins and suppress known copies once, before the experiment
    // separates channels. Each view enforces its own trace limit afterwards.
    pub(super) fn project<'a>(
        &mut self,
        lexicon: &Lexicon,
        scan: &Scan<'a>,
        clock: Clock,
        elapsed: Option<u64>,
        ram_control: Option<&mut History>,
    ) -> Result<Projected<'a>, Error> {
        if self.clock.is_some_and(|last| clock.at < last.at) {
            return Err(Error::InvalidHistory);
        }
        if !scan.limits.valid()
            || scan.max_fragments == 0
            || !(0.0..=1.0).contains(&scan.signal_cap)
        {
            return Err(Error::InvalidLimits);
        }
        let mut counts = Counts {
            files: scan.notes.len(),
            ..Counts::default()
        };
        let groups = markdown::extract(scan.notes, scan.max_fragments, &mut counts)?;
        let mut activity = Activity::default();
        let matcher = matching::Matcher::new(lexicon);
        let mut external = self.project_feeds(scan, clock, lexicon, &matcher, &mut counts)?;
        if let Some((policy, ratio)) = scan.somatic {
            if let Some(control) = ram_control {
                // The same sample and serial, but the no-feed view may have
                // retained a longer series when articles displaced readings.
                control.serial = self.serial;
                control.clock = self.clock;
                control.measure(lexicon, policy, ratio, clock, elapsed, scan.limits)?;
            }
            activity.somatic =
                Some(self.measure(lexicon, policy, ratio, clock, elapsed, scan.limits)?);
        } else {
            self.samples.clear();
        }
        let prior_serial = self.serial;
        let mut absent = std::mem::take(&mut self.origins);
        let mut pending = vec![];
        let mut eligible = vec![];

        for (key, copies) in groups {
            let digest = fingerprint(scan.salt, &key);
            if external.copied(scan.salt, &key) {
                // A continuously visible copy must not acquire a new, trusted
                // memory identity when its feed disappears or is revoked.
                let mut entry = absent.remove(&digest).unwrap_or(Origin::EXPIRED);
                entry.present = true;
                entry.expires = entry
                    .expires
                    .min(entry.first_seen.saturating_add(scan.limits.retention_s));
                if entry.expires <= clock.at {
                    entry = Origin::EXPIRED;
                }
                self.origins.insert(digest, entry);
                external.stats.memory_echoes += 1;
                continue;
            }
            let kind = copies.kind(&mut counts);
            let mut entry = if let Some(old) = absent.remove(&digest) {
                old
            } else if clock.at < self.suppress_unknown_until {
                activity.suppressed += 1;
                continue;
            } else {
                self.serial = self.serial.checked_add(1).ok_or(Error::InvalidHistory)?;
                activity.first_seen += 1;
                Origin {
                    id: self.serial,
                    first_seen: clock.at,
                    expires: clock.at.saturating_add(scan.limits.retention_s),
                    sampled: false,
                    present: true,
                }
            };
            entry.present = true;
            // A relaxed retention setting cannot bring back expired evidence.
            entry.expires = entry
                .expires
                .min(entry.first_seen.saturating_add(scan.limits.retention_s));
            if entry.expires <= clock.at {
                activity.expired += 1;
                entry = Origin::EXPIRED;
            } else if let Some(kind) = kind {
                if entry.sampled {
                    activity.replayed += 1;
                } else {
                    pending.push((entry.id, digest));
                }
                eligible.push((digest, key, kind));
            }
            self.origins.insert(digest, entry);
        }
        // Complete scans invalidate absent support immediately. Keep bounded
        // identity metadata for temporary deletion or a copy reappearing.
        self.remember_absences(absent, scan, clock.at, &mut activity);
        pending.sort_unstable();
        for (_, digest) in pending.into_iter().take(scan.limits.sample_size) {
            self.origins.get_mut(&digest).unwrap().sampled = true;
            activity.sampled += 1;
        }

        let mut traces = external.traces;
        activity.external = scan.feeds.map(|_| external.stats);
        for (digest, key, kind) in eligible {
            let entry = self.origins[&digest];
            if !entry.sampled {
                activity.pending += 1;
                continue;
            }
            for (card, rule) in matcher.strongest(&key, kind, &mut counts) {
                let signal = scan.signal_cap.min(rule.weight());
                if rule == Rule::Fallback {
                    counts.fallbacks += usize::from(signal > 0.0);
                } else if signal > 0.0 {
                    let mut trace = Trace::new(
                        Channel::Memory,
                        entry.id,
                        card.to_owned(),
                        entry.first_seen,
                        entry.expires,
                        signal,
                        lexicon.cards[card].header.valence,
                    );
                    // Two scans may share the same whole-second timestamp.
                    trace.first_observation = entry.id > prior_serial;
                    traces.push(trace);
                }
            }
        }
        Ok(Projected {
            clock,
            traces,
            counts,
            activity,
            blocks: scan.blocks,
            max_traces: scan.limits.max_traces,
            caps: Caps {
                memory: scan.signal_cap,
                external: scan.feeds.map(|f| f.signal_cap),
                somatic: scan.somatic.map(|(policy, _)| policy),
            },
        })
    }

    fn remember_absences(
        &mut self,
        absent: BTreeMap<Fingerprint, Origin>,
        scan: &Scan<'_>,
        now: u64,
        activity: &mut Activity,
    ) {
        activity.removed = absent.values().filter(|entry| entry.present).count();
        if scan.roots_changed {
            self.suppress_unknown_until = 0;
            return;
        }
        let mut deleted = Vec::new();
        for (key, mut entry) in absent {
            entry.present = false;
            entry.expires = entry
                .expires
                .min(entry.first_seen.saturating_add(scan.limits.retention_s));
            if entry.expires > now {
                deleted.push((key, entry));
            }
        }
        deleted.sort_by_key(|(_, entry)| std::cmp::Reverse(entry.expires));
        // If churn exceeds the identity cache, conservatively withhold unknown
        // keys until the last discarded tombstone would have expired.
        for (index, (key, entry)) in deleted.into_iter().enumerate() {
            if index < scan.max_fragments {
                self.origins.insert(key, entry);
            } else {
                self.suppress_unknown_until = self.suppress_unknown_until.max(entry.expires);
            }
        }
    }
}

pub(super) struct Projected<'a> {
    pub(super) clock: Clock,
    pub(super) traces: Vec<Trace>,
    pub(super) counts: Counts,
    pub(super) activity: Activity,
    pub(super) blocks: Blocks,
    pub(super) max_traces: usize,
    pub(super) caps: Caps<'a>,
}

impl Projected<'_> {
    pub(super) fn finish(
        self,
        lexicon: &Lexicon,
        history: &mut History,
        delivery: Option<(&Frame, Delivery)>,
    ) -> Result<Cycle, Error> {
        let Self {
            mut traces,
            counts,
            mut activity,
            clock,
            blocks,
            max_traces,
            caps,
        } = self;
        if let Some(policy) = caps.somatic {
            for &sample in &history.samples {
                traces.push(lexicon.physical_trace(policy, sample)?);
            }
        }
        // Retain recent measurements, strongest first within a timestamp.
        traces.sort_by(|a, b| {
            b.at.cmp(&a.at)
                .then(b.signal.total_cmp(&a.signal))
                .then(a.id.cmp(&b.id))
                .then(a.card.cmp(&b.card))
        });
        activity.pruned = traces.len().saturating_sub(max_traces);
        traces.truncate(max_traces);
        if !history.samples.is_empty() {
            let retained = traces.iter().filter(|t| t.sample.is_some()).count();
            history.samples.drain(..history.samples.len() - retained);
        }
        history.clock = Some(clock);
        lexicon.rebuild(traces, clock, blocks, caps, (counts, activity), delivery)
    }
}

pub struct Caps<'a> {
    pub somatic: Option<&'a somatic::Policy>,
    pub memory: f64,
    pub external: Option<f64>,
}

impl Lexicon {
    /// Rebuild from the authorized evidence in original observation order.
    /// A status reader can reproduce the committed decision without reading notes.
    pub fn replay(
        &self,
        traces: Vec<Trace>,
        clock: Clock,
        blocks: Blocks,
        caps: Caps<'_>,
        counts: (Counts, Activity),
        frame: Option<&Frame>,
    ) -> Result<Cycle, Error> {
        self.rebuild(
            traces,
            clock,
            blocks,
            caps,
            counts,
            frame.map(|f| (f, Delivery::Memory)),
        )
    }

    fn rebuild(
        &self,
        mut traces: Vec<Trace>,
        clock: Clock,
        blocks: Blocks,
        caps: Caps<'_>,
        (mut counts, activity): (Counts, Activity),
        delivery: Option<(&Frame, Delivery)>,
    ) -> Result<Cycle, Error> {
        let frame = delivery.map(|(f, _)| f);
        let mode = delivery.map(|(_, mode)| mode);
        counts.inactive_edges = 0;
        let mut gate = self.gate(blocks, &mut counts)?;
        gate.policy.grace_until = clock.grace_until;
        if frame.is_some()
            && (caps.somatic.is_some()
                || caps.external.is_some() != (mode == Some(Delivery::SyntheticMixed)))
        {
            return Err(Error::InvalidHistory);
        }
        if let Some(policy) = caps.somatic
            && self.permits_metric(policy)
        {
            gate.policy.emergency = policy.rule();
        }
        traces.sort_by(|a, b| (a.at, a.id, &a.card).cmp(&(b.at, b.id, &b.card)));
        let mut seen = BTreeSet::new();
        let direct = direct_stream(&traces, clock, caps.somatic, activity.somatic)?;
        for group in traces.chunk_by(|a, b| a.at == b.at) {
            gate.advance(group[0].at)
                .map_err(|_| Error::InvalidHistory)?;
            let mut batch = Vec::with_capacity(group.len());
            for trace in group {
                let card = self.cards.get(&trace.card).ok_or(Error::InvalidHistory)?;
                let cap = match trace.channel {
                    Channel::Memory => caps.memory,
                    Channel::Somatic => caps.somatic.ok_or(Error::InvalidHistory)?.signal_cap,
                    Channel::External if mode != Some(Delivery::Memory) => {
                        caps.external.ok_or(Error::InvalidHistory)?
                    }
                    _ => return Err(Error::InvalidHistory),
                };
                if trace.id == 0
                    || trace.at > clock.at
                    || trace.expires <= clock.at
                    || !(0.0..=cap).contains(&trace.signal)
                    || (trace.signal == 0.0 && trace.channel != Channel::Somatic)
                    || trace.valence != card.header.valence
                    || !seen.insert((trace.id, &trace.card))
                {
                    return Err(Error::InvalidHistory);
                }
                if trace.signal == 0.0 {
                    continue;
                }
                batch.push(Observation {
                    card: &trace.card,
                    origin: trace.origin.as_str(),
                    channel: trace.channel,
                    signal: trace.signal,
                    expires: Some(trace.expires),
                });
            }
            gate.observe(&mut batch)
                .map_err(|_| Error::InvalidHistory)?;
        }
        gate.advance(clock.at).map_err(|_| Error::InvalidHistory)?;
        if let Some(frame) = frame {
            gate.restore(frame);
        }
        let evaluation = gate
            .evaluate_with_readings(Some(&direct))
            .map_err(|_| Error::Gate)?;
        let candidates: Vec<_> = evaluation
            .candidates
            .iter()
            .map(Score::from_candidate)
            .collect();
        let inputs = counts.files + usize::from(caps.external.is_some() || caps.somatic.is_some());
        let decision = Decision::classify(
            &candidates,
            inputs,
            caps.memory
                .max(caps.external.unwrap_or_default())
                .max(caps.somatic.map_or(0.0, |p| p.signal_cap)),
        );
        let mut rejection_reasons = BTreeMap::new();
        for candidate in &candidates {
            if candidate.reason != Reason::Winner {
                *rejection_reasons.entry(candidate.reason).or_insert(0) += 1;
            }
        }
        let summary = Summary {
            clock,
            counts,
            activity,
            decision,
            traces: traces.len(),
            rejected: rejection_reasons.values().sum(),
            rejection_reasons,
            proposed_score: evaluation.proposal().map(|c| c.score),
            proposed_emergency: evaluation.proposal().is_some_and(|c| c.emergency),
        };
        let threshold = evaluation.threshold;
        let activations = evaluation
            .state
            .iter()
            .filter(|(_, s)| !s.evidence.is_empty())
            .map(|(&id, s)| (id.to_owned(), s.estimate.activation))
            .collect();
        let selected: BTreeSet<_> = evaluation
            .state
            .into_iter()
            .flat_map(|(id, s)| s.evidence.into_iter().map(move |e| (id, e.origin)))
            .collect();
        let used: Vec<_> = traces
            .iter()
            .map(|t| selected.contains(&(t.card.as_str(), t.origin.as_str())))
            .collect();
        for (t, used) in traces.iter_mut().zip(used) {
            t.selected = used;
        }
        Ok(Cycle {
            delivery: mode,
            mode: match mode {
                None => "observation_only",
                Some(Delivery::Memory) => "fake_writers",
                Some(Delivery::SyntheticMixed) => "synthetic_mixed",
            },
            model: Model::Decay,
            threshold,
            gate: blocks,
            summary,
            evidence: traces,
            activations,
            candidates,
        })
    }
}

// Anchor the last direct reading at the decision, then use only monotonic
// differences to measure duration. Wall-clock advances cannot add sustain time.
fn direct_stream<'a>(
    traces: &'a [Trace],
    clock: Clock,
    policy: Option<&somatic::Policy>,
    status: Option<somatic::Status>,
) -> Result<Vec<Support<'a>>, Error> {
    if policy.is_some() != status.is_some() {
        return Err(Error::InvalidHistory);
    }
    let mut readings = Vec::new();
    let mut newer: Option<somatic::Sample> = None;
    let mut at = clock.at;
    for t in traces.iter().rev() {
        if (t.channel == Channel::Somatic) != t.sample.is_some() {
            return Err(Error::InvalidHistory);
        }
        let Some(s) = t.sample else { continue };
        if status != Some(somatic::Status::Sampled)
            || policy.is_none_or(|p| p.card != t.card)
            || (t.id, t.at, t.expires) != (s.id, s.at, s.expires)
            || !(0.0..=1.0).contains(&s.ratio)
        {
            return Err(Error::InvalidHistory);
        }
        if let Some(next) = newer {
            if next.tick <= s.tick
                || next.at <= s.at
                || next.id <= s.id
                || next.tick - s.tick > next.at - s.at
            {
                return Err(Error::InvalidHistory);
            }
            at -= next.tick - s.tick;
        } else if s.at != clock.at {
            return Err(Error::InvalidHistory);
        }
        readings.push(Support {
            origin: t.origin.as_str(),
            at,
            channel: Channel::Somatic,
            signal: s.ratio,
            expires: Some(s.expires),
            initial: false,
        });
        newer = Some(s);
    }
    readings.reverse();
    Ok(readings)
}
