//! One direct physical metric. The owner authorizes sampling and, separately,
//! an emergency test on the unweighted ratio. Card gains only affect routine evidence.
use serde::{Deserialize, Serialize};

use super::history::{Clock, History, Limits, Timing, Trace};
use super::{CardKind, Error, Lexicon, valid_id};
use crate::gate::Emergency;
use crate::{Channel, DAY};

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Metric {
    MemoryUsedRatio,
}

impl Metric {
    fn name(self) -> &'static str {
        match self {
            Self::MemoryUsedRatio => "memory_used_ratio",
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub metric: Metric,
    pub card: String,
    pub above: f64,
    pub signal_cap: f64,
    pub emergency: Option<Exception>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exception {
    pub minimum: f64,
    pub sustain_s: u64,
    pub freshness_s: u64,
    pub debounce_s: u64,
    pub daily_limit: usize,
    #[serde(default)]
    pub waive_quiet: bool,
}

impl Policy {
    pub fn valid(&self, limits: Limits) -> bool {
        valid_id(&self.card)
            && (0.0..=1.0).contains(&self.above)
            && (0.0..=1.0).contains(&self.signal_cap)
            && self.emergency.as_ref().is_none_or(|rule| {
                rule.minimum > 0.0
                    && rule.minimum <= 1.0
                    && rule.sustain_s > 0
                    && rule.sustain_s < limits.retention_s
                    && (limits.interval_s..=DAY).contains(&rule.freshness_s)
                    && (1..=DAY).contains(&rule.debounce_s)
                    && rule.daily_limit <= 8
                    && limits.max_traces >= 2
            })
    }

    pub(super) fn rule(&self) -> Option<Emergency<'_>> {
        let r = self.emergency.as_ref()?;
        Some(Emergency {
            metric_card: &self.card,
            minimum: r.minimum,
            sustain_s: r.sustain_s,
            freshness_s: r.freshness_s,
            debounce_s: r.debounce_s,
            daily_limit: r.daily_limit,
            waive_quiet: r.waive_quiet,
        })
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Sampled,
    Unavailable,
    Unapproved,
}

/// Only the numeric measurement is displayed. The monotonic clock is local
/// to a continuous series and is discarded on any timing discontinuity.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Sample {
    #[serde(skip)]
    pub id: u64,
    #[serde(skip)]
    pub at: u64,
    #[serde(skip)]
    pub expires: u64,
    #[serde(skip)]
    pub tick: u64,
    pub ratio: f64,
}

impl Lexicon {
    pub fn permits_metric(&self, policy: &Policy) -> bool {
        self.cards
            .get(&policy.card)
            .is_some_and(|card| card.header.kind == CardKind::Somatic)
    }

    pub fn physical_trace(&self, policy: &Policy, sample: Sample) -> Result<Trace, Error> {
        if !self.permits_metric(policy) || !(0.0..=1.0).contains(&sample.ratio) {
            return Err(Error::InvalidHistory);
        }
        let header = &self.cards[&policy.card].header;
        let mut signal = if sample.ratio > policy.above {
            sample.ratio.min(policy.signal_cap)
        } else {
            0.0
        };
        // If a card declares sensors, only a matching declaration can
        // contribute. Multiple rules on the same device never add together.
        if !header.sensors.is_empty() {
            let gain = header
                .sensors
                .iter()
                .filter(|s| s.metric == policy.metric.name() && sample.ratio > s.above)
                .map(|s| s.gain)
                .fold(0.0, f64::max);
            signal = signal.min(sample.ratio * gain);
        }
        let mut trace = Trace::new(
            Channel::Somatic,
            sample.id,
            policy.card.clone(),
            sample.at,
            sample.expires,
            signal,
            header.valence,
        );
        trace.sample = Some(sample);
        Ok(trace)
    }
}

impl History {
    pub(super) fn measure(
        &mut self,
        lexicon: &Lexicon,
        policy: &Policy,
        ratio: Option<f64>,
        clock: Clock,
        elapsed: Option<u64>,
        limits: Limits,
    ) -> Result<Status, Error> {
        if !policy.valid(limits) {
            return Err(Error::InvalidLimits);
        }
        if !lexicon.permits_metric(policy) {
            self.samples.clear();
            return Ok(Status::Unapproved);
        }
        let Some(ratio) = ratio.filter(|r| (0.0..=1.0).contains(r)) else {
            self.samples.clear();
            return Ok(Status::Unavailable);
        };
        // A reboot, suspended clock, missed reading or a second snapshot at
        // the same tick cannot establish duration. Start a new series.
        let dt = elapsed.unwrap_or(0);
        if clock.timing != Timing::Regular
            || dt == 0
            || policy
                .emergency
                .as_ref()
                .is_some_and(|r| clock.elapsed_s > r.freshness_s)
            || self
                .samples
                .last()
                .is_some_and(|p| self.clock.is_none_or(|c| c.at != p.at))
        {
            self.samples.clear();
        }
        self.samples.retain(|p| p.expires > clock.at);
        let tick = match self.samples.last() {
            Some(last) => last.tick.checked_add(dt).ok_or(Error::InvalidHistory)?,
            None => 0,
        };
        self.serial = self.serial.checked_add(1).ok_or(Error::InvalidHistory)?;
        self.samples.push(Sample {
            id: self.serial,
            at: clock.at,
            expires: clock.at.saturating_add(limits.retention_s),
            tick,
            ratio,
        });
        Ok(Status::Sampled)
    }
}
