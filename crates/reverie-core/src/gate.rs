use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

use crate::evidence::{Card, Channel, Edit, Input, Kind, Observation, Pool, State, Support};
use crate::model::{DAY, Model, PARAMETERS, retention};

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Reflect,
    Explore,
    ReachOut,
    Dismiss,
    Defer { until: u64 },
}

impl Outcome {
    pub(crate) fn update(self, threshold: &mut f64) -> f64 {
        let (h, delta) = self.increments();
        *threshold = (*threshold + delta).clamp(PARAMETERS.min_threshold, PARAMETERS.max_threshold);
        h
    }

    fn increments(self) -> (f64, f64) {
        match self {
            Self::Reflect => (0.35, 0.0),
            Self::Explore => (0.35, -0.02),
            Self::ReachOut => (0.5, -0.02),
            Self::Dismiss => (0.75, 0.05),
            Self::Defer { .. } => (0.0, 0.0),
        }
    }
}

pub(crate) fn recover(threshold: &mut f64, seconds: u64) -> f64 {
    let factor = retention(seconds, PARAMETERS.recovery_half_life_s);
    *threshold = PARAMETERS.baseline + (*threshold - PARAMETERS.baseline) * factor;
    factor
}

pub(crate) fn habituate(level: &mut f64, increment: f64) {
    *level = (*level + increment).min(1.0);
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Emergency<'a> {
    pub metric_card: &'a str,
    pub minimum: f64,
    pub sustain_s: u64,
    pub freshness_s: u64,
    pub debounce_s: u64,
    pub daily_limit: usize,
    pub waive_quiet: bool,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Policy<'a> {
    pub paused: bool,
    pub busy: bool,
    pub uncertain: bool,
    pub workspace_churn: bool,
    pub unavailable: bool,
    pub grace_until: u64,
    pub quiet: bool,
    pub cooldown_until: u64,
    pub daily_limit: Option<usize>,
    pub absolute_limit: Option<usize>,
    pub external_only: bool,
    pub emergency: Option<Emergency<'a>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Paused,
    Busy,
    Uncertain,
    WorkspaceChurn,
    NoPolicy,
    ResumeGrace,
    AbsoluteCap,
    QuietHours,
    DailyBudget,
    Cooldown,
    Snoozed,
    Handled,
    Conflict,
    Fallback,
    SameOrigin,
    ExternalOnly,
    BelowThreshold,
    Outranked,
    Winner,
    EmergencyBudget,
    Debounce,
    InsufficientReadings,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Candidate<'a> {
    pub issue: &'a str,
    pub cards: Vec<&'a str>,
    pub origins: Vec<&'a str>,
    pub emergency: bool,
    pub mean_activation: f64,
    pub pair_bonus: f64,
    pub mean_habituation: f64,
    pub score: f64,
    pub reason: Reason,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Reference<'a> {
    pub ref_id: String,
    pub card: &'a str,
    pub channel: Channel,
    pub fresh: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Wake<'a> {
    pub at: u64,
    pub issue: &'a str,
    pub cards: Vec<&'a str>,
    pub approved_text: Vec<&'a str>,
    pub refs: Vec<Reference<'a>>,
    pub score: f64,
    pub emergency: bool,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackStatus {
    Applied,
    Duplicate,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Feedback {
    pub delivery_at: u64,
    pub outcome: Outcome,
    pub status: FeedbackStatus,
}

#[derive(Debug, Default, Clone)]
pub struct Batch<'a> {
    pub policy: Option<Policy<'a>>,
    pub edits: Vec<Edit<'a>>,
    pub feedback: Vec<(u64, Outcome)>,
    pub observations: Vec<Observation<'a>>,
}

/// The scoring result has no delivery handles or authority to charge a budget.
pub(crate) struct Evaluation<'a> {
    pub state: BTreeMap<&'a str, State<'a>>,
    pub candidates: Vec<Candidate<'a>>,
    pub threshold: f64,
}

impl<'a> Evaluation<'a> {
    pub fn proposal(&self) -> Option<&Candidate<'a>> {
        self.candidates.iter().find(|c| c.reason == Reason::Winner)
    }
}

#[derive(Debug, Serialize)]
pub struct Decision<'a> {
    pub at: u64,
    pub policy: Policy<'a>,
    pub edits: Vec<Edit<'a>>,
    pub inputs: Vec<Input<'a>>,
    pub feedback: Vec<Feedback>,
    pub state: BTreeMap<&'a str, State<'a>>,
    pub threshold: f64,
    pub candidates: Vec<Candidate<'a>>,
    pub winner: Option<Wake<'a>>,
    pub budget_used: Budget,
    pub snoozes: BTreeMap<&'a str, u64>,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Budget {
    pub routine: usize,
    pub emergency: usize,
}

struct Delivery<'a> {
    issue: &'a str,
    cards: Vec<&'a str>,
    origins: Vec<&'a str>,
    outcome: Option<Outcome>,
}

pub struct Gate<'a> {
    model: Model,
    pool: Pool<'a>,
    pub policy: Policy<'a>,
    at: u64,
    threshold: f64,
    budget: Budget,
    last_emergency: Option<u64>,
    snoozes: BTreeMap<&'a str, u64>,
    deliveries: BTreeMap<u64, Delivery<'a>>,
    prior: &'a [crate::delivery::Target],
    handles: BTreeMap<&'a str, usize>,
}

impl<'a> Gate<'a> {
    pub fn new(
        model: Model,
        cards: &[Card<'a>],
        edges: &[Edit<'a>],
        initial: &[(&'a str, f64, f64)],
    ) -> Result<Self, String> {
        let mut pool = Pool::default();
        for &card in cards {
            pool.edit(Edit::Add(card))?;
        }
        for &edit in edges {
            pool.edit(edit)?;
        }
        // Fixtures may start with known memory levels, independent of estimator.
        for &(id, level, h) in initial {
            let entry = pool.entries.get_mut(id).ok_or("unknown initial card")?;
            if !(0.0..=1.0).contains(&h) {
                return Err("invalid initial habituation".into());
            }
            entry.habituation = h;
            pool.ingest(
                0,
                &mut [Observation {
                    card: id,
                    origin: id,
                    signal: level,
                    channel: Channel::Memory,
                    expires: None,
                }],
                true,
            )?;
        }
        Ok(Self {
            model,
            pool,
            policy: Policy::default(),
            at: 0,
            threshold: PARAMETERS.baseline,
            budget: Budget::default(),
            last_emergency: None,
            snoozes: BTreeMap::new(),
            deliveries: BTreeMap::new(),
            prior: &[],
            handles: BTreeMap::new(),
        })
    }

    pub fn advance(&mut self, now: u64) -> Result<(), String> {
        let seconds = now.checked_sub(self.at).ok_or("clock moved backward")?;
        let factor = recover(&mut self.threshold, seconds);
        for entry in self.pool.entries.values_mut() {
            entry.habituation *= factor;
        }
        if now / DAY != self.at / DAY {
            self.budget = Budget::default();
        }
        self.at = now;
        self.pool.expire(now);
        self.snoozes.retain(|_, until| *until > now);
        Ok(())
    }

    fn feedback(&mut self, time: u64, outcome: Outcome) -> Result<FeedbackStatus, String> {
        let delivery = self
            .deliveries
            .get_mut(&time)
            .ok_or("feedback has no delivery")?;
        if let Some(previous) = delivery.outcome {
            if previous != outcome {
                return Err(format!("conflicting feedback for {time}"));
            }
            return Ok(FeedbackStatus::Duplicate);
        }
        if let Outcome::Defer { until } = outcome {
            if until <= self.at {
                return Err("invalid snooze deadline".into());
            }
            self.snoozes.insert(delivery.issue, until);
        }
        delivery.outcome = Some(outcome);
        let h = outcome.update(&mut self.threshold);
        for id in &delivery.cards {
            if let Some(entry) = self.pool.entries.get_mut(id) {
                habituate(&mut entry.habituation, h);
            }
        }
        Ok(FeedbackStatus::Applied)
    }

    /// Restore a coordinator's already time-adjusted policy and learning.
    /// Replay of the evidence itself must finish before applying this frame.
    pub(crate) fn restore(&mut self, frame: &'a crate::delivery::Frame) {
        self.budget.routine = frame.spent;
        self.policy.busy = frame.busy;
        self.policy.uncertain = frame.uncertain;
        self.policy.paused |= frame.paused;
        self.policy.cooldown_until = frame.cooldown_until;
        self.threshold = frame.threshold;
        self.prior = &frame.handled;
        for (&id, entry) in &mut self.pool.entries {
            entry.habituation = frame.habituation.get(id).copied().unwrap_or_default();
            if let Some(&until) = frame.snoozes.get(id) {
                self.snoozes.insert(id, until);
            }
        }
    }

    fn blocked(&self) -> Option<Reason> {
        let p = self.policy;
        if p.paused {
            Some(Reason::Paused)
        } else if p.busy {
            Some(Reason::Busy)
        } else if p.uncertain {
            Some(Reason::Uncertain)
        } else if p.unavailable {
            Some(Reason::NoPolicy)
        } else if p.workspace_churn {
            Some(Reason::WorkspaceChurn)
        } else if self.at < p.grace_until {
            Some(Reason::ResumeGrace)
        } else if p
            .absolute_limit
            .is_some_and(|n| self.budget.routine + self.budget.emergency >= n)
        {
            Some(Reason::AbsoluteCap)
        } else {
            None
        }
    }

    fn routine(&self, c: &Candidate<'a>, external_only: bool, conflict: bool) -> Reason {
        let p = self.policy;
        if let Some(reason) = self.blocked() {
            return reason;
        }
        if p.quiet {
            return Reason::QuietHours;
        }
        if p.daily_limit.is_some_and(|n| self.budget.routine >= n) {
            return Reason::DailyBudget;
        }
        if self.at < p.cooldown_until {
            return Reason::Cooldown;
        }
        if self.snoozes.contains_key(c.issue) {
            return Reason::Snoozed;
        }
        if conflict {
            return Reason::Conflict;
        }
        if c.cards
            .iter()
            .all(|id| self.pool.entries[id].card.kind == Kind::Fallback)
        {
            return Reason::Fallback;
        }
        if c.origins.len() < c.cards.len() {
            return Reason::SameOrigin;
        }
        if external_only && !p.external_only {
            return Reason::ExternalOnly;
        }
        if self.prior.iter().any(|d| d.covers(c))
            || self.deliveries.values().any(|d| {
                d.issue == c.issue
                    && d.cards == c.cards
                    && !matches!(d.outcome, Some(Outcome::Defer { .. }))
                    && c.origins.iter().all(|o| d.origins.contains(o))
            })
        {
            return Reason::Handled;
        }
        if c.score < self.threshold {
            Reason::BelowThreshold
        } else {
            Reason::Outranked
        }
    }

    // Inspect the original sensor stream independently of the strongest
    // conceptual observation. An external match must never mask a reading.
    fn sustained_samples(
        &self,
        rule: Emergency<'a>,
        readings: Option<&[Support<'a>]>,
    ) -> Vec<Support<'a>> {
        let mut newer = self.at;
        let mut samples = Vec::new();
        let stream = readings.unwrap_or(&self.pool.entries[rule.metric_card].history);
        for &e in stream
            .iter()
            .rev()
            .filter(|s| s.channel == Channel::Somatic)
        {
            if newer - e.at > rule.freshness_s || e.signal < rule.minimum {
                break;
            }
            samples.push(e);
            newer = e.at;
        }
        samples.reverse();
        samples
    }

    fn emergency(&self, rule: Emergency<'a>, samples: &[Support<'a>]) -> Reason {
        if let Some(reason) = self.blocked() {
            return reason;
        }
        if self.policy.quiet && !rule.waive_quiet {
            return Reason::QuietHours;
        }
        if self.budget.emergency >= rule.daily_limit {
            return Reason::EmergencyBudget;
        }
        if self
            .last_emergency
            .is_some_and(|t| self.at - t < rule.debounce_s)
        {
            return Reason::Debounce;
        }
        if let (Some(first), Some(last)) = (samples.first(), samples.last())
            && last.at - first.at >= rule.sustain_s
            && self.last_emergency.is_none_or(|t| last.at > t)
        {
            return Reason::Outranked;
        }
        Reason::InsufficientReadings
    }

    fn candidates(
        &self,
        states: &BTreeMap<&'a str, State<'a>>,
        readings: Option<&[Support<'a>]>,
    ) -> Result<Vec<Candidate<'a>>, String> {
        let mut result = Vec::new();
        let singles = states.keys().map(|&id| vec![id]);
        let pairs = self.pool.related.iter().map(|&(a, b)| vec![a, b]);
        for cards in singles.chain(pairs) {
            if cards.iter().any(|id| states[id].evidence.is_empty()) {
                continue;
            }
            let issue = cards
                .iter()
                .copied()
                .find(|id| self.pool.entries[id].card.kind == Kind::OpenLoop)
                .unwrap_or(cards[0]);
            let n = cards.len() as f64;
            let mean_activation = cards
                .iter()
                .map(|id| states[id].estimate.activation)
                .sum::<f64>()
                / n;
            let mean_habituation = cards.iter().map(|id| states[id].habituation).sum::<f64>() / n;
            let mut roots = BTreeSet::new();
            let mut external = true;
            for e in cards.iter().flat_map(|id| &states[id].evidence) {
                roots.insert(e.origin);
                external &= e.channel == Channel::External;
            }
            let conflict = cards.len() == 2 && self.pool.conflicts.contains(&(cards[0], cards[1]));
            let pair_bonus = if cards.len() == 2 && roots.len() >= 2 && !conflict {
                PARAMETERS.pair_bonus
            } else {
                0.0
            };
            let score = (mean_activation + pair_bonus).min(1.0) * (1.0 - mean_habituation);
            if !(0.0..=1.0).contains(&score) {
                return Err("invalid score".into());
            }
            let mut c = Candidate {
                issue,
                cards,
                origins: roots.into_iter().collect(),
                emergency: false,
                mean_activation,
                mean_habituation,
                pair_bonus,
                score,
                reason: Reason::Outranked,
            };
            c.reason = self.routine(&c, external, conflict);
            result.push(c);
        }
        if let Some(rule) = self.policy.emergency {
            if !(0.0..=1.0).contains(&rule.minimum) || rule.sustain_s == 0 || rule.freshness_s == 0
            {
                return Err("invalid emergency rule".into());
            }
            if states.contains_key(rule.metric_card) {
                let direct = self.sustained_samples(rule, readings);
                let score = direct.last().map_or(0.0, |e| e.signal);
                result.push(Candidate {
                    issue: rule.metric_card,
                    cards: vec![rule.metric_card],
                    origins: direct.iter().map(|e| e.origin).collect(),
                    emergency: true,
                    mean_activation: score,
                    pair_bonus: 0.0,
                    mean_habituation: 0.0,
                    score,
                    reason: self.emergency(rule, &direct),
                });
            }
        }
        result.sort_by(|a, b| {
            b.emergency
                .cmp(&a.emergency)
                .then(b.score.total_cmp(&a.score))
                .then(a.cards.cmp(&b.cards))
        });
        Ok(result)
    }

    fn grant(
        &mut self,
        c: &Candidate<'a>,
        states: &BTreeMap<&'a str, State<'a>>,
    ) -> Result<Wake<'a>, String> {
        if self.deliveries.contains_key(&self.at) || self.blocked().is_some() {
            return Err(format!("invalid delivery at {}", self.at));
        }
        if c.emergency {
            self.last_emergency = Some(self.at);
            self.budget.emergency += 1;
        } else {
            self.budget.routine += 1;
        }
        let mut refs = Vec::new();
        for &card in &c.cards {
            let observations = if c.emergency {
                &self.pool.entries[card].history
            } else {
                &states[card].evidence
            };
            for e in observations {
                if !c.origins.contains(&e.origin) {
                    continue;
                }
                let next = self.handles.len() + 1;
                let id = self.handles.entry(e.origin).or_insert(next);
                refs.push(Reference {
                    card,
                    ref_id: format!("ref_{id:04}"),
                    channel: e.channel,
                    fresh: e.at == self.at,
                });
            }
        }
        self.deliveries.insert(
            self.at,
            Delivery {
                issue: c.issue,
                cards: c.cards.clone(),
                origins: c.origins.clone(),
                outcome: None,
            },
        );
        Ok(Wake {
            at: self.at,
            issue: c.issue,
            cards: c.cards.clone(),
            score: c.score,
            emergency: c.emergency,
            approved_text: c
                .cards
                .iter()
                .map(|id| self.pool.entries[id].card.text)
                .collect(),
            refs,
        })
    }

    /// Evaluate the current evidence without creating a delivery or learning.
    pub fn evaluate(&self) -> Result<Evaluation<'a>, String> {
        self.evaluate_with_readings(None)
    }

    // Projected routine pulses can be attenuated or absent. The physical
    // threshold must still see every direct reading, including zeroes.
    pub(crate) fn evaluate_with_readings(
        &self,
        readings: Option<&[Support<'a>]>,
    ) -> Result<Evaluation<'a>, String> {
        let state = self.pool.snapshot(self.model, self.at)?;
        if !(PARAMETERS.min_threshold..=PARAMETERS.max_threshold).contains(&self.threshold) {
            return Err("invalid threshold".into());
        }
        let mut candidates = self.candidates(&state, readings)?;
        if let Some(c) = candidates
            .iter_mut()
            .find(|c| c.reason == Reason::Outranked)
        {
            c.reason = Reason::Winner;
        }
        Ok(Evaluation {
            state,
            candidates,
            threshold: self.threshold,
        })
    }

    pub fn observe(
        &mut self,
        observations: &mut [Observation<'a>],
    ) -> Result<Vec<Input<'a>>, String> {
        self.pool.ingest(self.at, observations, false)
    }

    /// Simulator only. Its fake consumer immediately accepts the proposal.
    pub fn decide(&mut self, at: u64, mut batch: Batch<'a>) -> Result<Decision<'a>, String> {
        self.advance(at)?;
        if let Some(p) = batch.policy {
            self.policy = p;
        }
        for &edit in &batch.edits {
            self.pool.edit(edit)?;
        }
        let mut feedback = Vec::new();
        for (delivery_at, outcome) in batch.feedback {
            let status = self.feedback(delivery_at, outcome)?;
            feedback.push(Feedback {
                delivery_at,
                outcome,
                status,
            });
        }
        let inputs = self.observe(&mut batch.observations)?;
        let evaluation = self.evaluate()?;
        let winner = evaluation
            .proposal()
            .map(|c| self.grant(c, &evaluation.state))
            .transpose()?;
        Ok(Decision {
            at,
            policy: self.policy,
            edits: batch.edits,
            inputs,
            feedback,
            state: evaluation.state,
            threshold: evaluation.threshold,
            candidates: evaluation.candidates,
            winner,
            budget_used: self.budget,
            snoozes: self.snoozes.clone(),
        })
    }
}
