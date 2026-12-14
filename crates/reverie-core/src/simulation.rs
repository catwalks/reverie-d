use std::collections::BTreeSet;

use serde::Serialize;

use crate::gate::{Decision, FeedbackStatus, Gate, Outcome, Reason};
use crate::model::{DAY, Model, PARAMETERS, Parameters};
pub use crate::scenarios::SCENARIOS;
use crate::scenarios::{BACKUP, CACHE, Case, HEAT, Id, RAM, RESUME, fixtures};

#[derive(Debug, Clone, Serialize)]
pub struct Opportunity {
    pub issue: Id,
    pub cards: Vec<Id>,
    pub start: u64,
    pub end: u64,
    /// A label can require a specific grant type when the same cards compete.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emergency: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct Metrics {
    pub idle_seconds: u64,
    pub deliveries: usize,
    pub useful: usize,
    pub missed: usize,
    pub unmatched: usize,
    pub dismissals: usize,
    pub notifications: usize,
    pub useful_per_idle_day: Option<f64>,
    pub dismissals_per_delivery: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct Run {
    pub scenario: Id,
    pub variant: Id,
    pub scenario_version: u32,
    pub model: Model,
    pub model_version: u32,
    pub seed: u64,
    pub parameters: &'static Parameters,
    pub duration_s: u64,
    pub horizon_s: u64,
    pub complete: bool,
    pub trace: Vec<Decision<'static>>,
    pub opportunities: Vec<Opportunity>,
    pub missed: Vec<Opportunity>,
    pub unmatched_delivery_times: Vec<u64>,
    pub metrics: Metrics,
}

impl Run {
    fn evaluate(&mut self, labels: Vec<Opportunity>) {
        let mut consumed = BTreeSet::new();
        for label in labels.into_iter().filter(|l| l.end <= self.horizon_s) {
            let found = self
                .trace
                .iter()
                .filter_map(|d| d.winner.as_ref())
                .find(|w| {
                    !consumed.contains(&w.at)
                        && (label.start..=label.end).contains(&w.at)
                        && label.issue == w.issue
                        && label.cards == w.cards
                        && label.emergency.is_none_or(|e| e == w.emergency)
                });
            if let Some(w) = found {
                consumed.insert(w.at);
            } else {
                self.missed.push(label.clone());
            }
            self.opportunities.push(label);
        }
        for d in &self.trace {
            if d.winner.is_some() && !consumed.contains(&d.at) {
                self.unmatched_delivery_times.push(d.at);
            }
            for f in d
                .feedback
                .iter()
                .filter(|f| f.status == FeedbackStatus::Applied)
            {
                match f.outcome {
                    Outcome::Dismiss => self.metrics.dismissals += 1,
                    Outcome::ReachOut => self.metrics.notifications += 1,
                    _ => {}
                }
            }
        }
        let m = &mut self.metrics;
        m.useful = consumed.len();
        m.missed = self.missed.len();
        m.unmatched = self.unmatched_delivery_times.len();
        m.deliveries = m.useful + m.unmatched;
        m.useful_per_idle_day =
            (m.idle_seconds > 0).then(|| m.useful as f64 * DAY as f64 / m.idle_seconds as f64);
        m.dismissals_per_delivery =
            (m.deliveries > 0).then(|| m.dismissals as f64 / m.deliveries as f64);
    }
}

#[derive(Default)]
struct Replay {
    trace: Vec<Decision<'static>>,
    idle_seconds: u64,
}

fn replay(c: &Case, model: Model, horizon: u64, extra_snapshots: bool) -> Result<Replay, String> {
    let mut gate = Gate::new(model, &c.cards, &c.edges, &c.initial)?;
    let mut replay = Replay::default();
    let mut previous = 0;
    let mut delivered = BTreeSet::new();
    let mut snapshots = c.snapshots.iter().copied().peekable();
    for (&at, step) in c.steps.range(..=horizon) {
        if !gate.policy.busy && !gate.policy.uncertain {
            replay.idle_seconds += at - previous;
        }
        previous = at;
        if extra_snapshots {
            while let Some(t) = snapshots.next_if(|t| *t < at) {
                gate.advance(t)?;
            }
        }
        let mut batch = step.clone();
        // A scripted reply is conditional on the corresponding fake delivery.
        batch.feedback.retain(|(time, _)| delivered.contains(time));
        if !step.feedback.is_empty()
            && batch.feedback.is_empty()
            && batch.edits.is_empty()
            && batch.observations.is_empty()
            && batch.policy.is_none()
        {
            continue;
        }
        let d = gate.decide(at, batch)?;
        if d.winner.is_some() {
            delivered.insert(at);
        }
        replay.trace.push(d);
    }
    if !gate.policy.busy && !gate.policy.uncertain {
        replay.idle_seconds += horizon - previous;
    }
    Ok(replay)
}

/// Runs one built-in scenario, including its independent controls. All inputs
/// are synthetic. Changing the seed only changes the recorded metadata for v1.
pub fn run(name: &str, model: Model, seed: u64, days: Option<u64>) -> Result<Vec<Run>, String> {
    let scenario = SCENARIOS
        .iter()
        .copied()
        .find(|&s| s == name)
        .ok_or_else(|| format!("unknown scenario {name}"))?;
    let horizon = match days {
        Some(n) => Some(
            n.checked_mul(DAY)
                .filter(|&t| t > 0)
                .ok_or("days must be positive and fit in seconds")?,
        ),
        None => None,
    };
    fixtures(scenario)?
        .into_iter()
        .map(|mut c| {
            let end = horizon.unwrap_or(c.duration);
            let output = replay(&c, model, end, false)?;
            verify(&c, &output.trace, model, end)
                .map_err(|e| format!("{scenario}/{} {model:?}: {e}", c.variant))?;
            if scenario == "competition" || scenario == "time" {
                if scenario == "competition" {
                    c.cards.reverse();
                    c.initial.reverse();
                }
                let alternate = replay(&c, model, end, true)?;
                verify_equivalent(&output.trace, &alternate.trace)?;
            }
            let mut report = Run {
                scenario,
                variant: c.variant,
                scenario_version: 1,
                model,
                model_version: 1,
                seed,
                parameters: &PARAMETERS,
                duration_s: c.duration,
                horizon_s: end,
                complete: end >= c.duration,
                trace: output.trace,
                opportunities: vec![],
                missed: vec![],
                unmatched_delivery_times: vec![],
                metrics: Metrics {
                    idle_seconds: output.idle_seconds,
                    deliveries: 0,
                    useful: 0,
                    missed: 0,
                    unmatched: 0,
                    dismissals: 0,
                    notifications: 0,
                    useful_per_idle_day: None,
                    dismissals_per_delivery: None,
                },
            };
            report.evaluate(c.labels);
            Ok(report)
        })
        .collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9
}

fn verify_equivalent(a: &[Decision], b: &[Decision]) -> Result<(), String> {
    if a.len() != b.len() {
        return Err("extra decision during replay".into());
    }
    for (x, y) in a.iter().zip(b) {
        let aligned = x.at == y.at
            && close(x.threshold, y.threshold)
            && x.winner.as_ref().map(|w| &w.cards) == y.winner.as_ref().map(|w| &w.cards)
            && x.state.len() == y.state.len()
            && x.state.iter().all(|(id, s)| {
                y.state.get(id).is_some_and(|t| {
                    close(s.habituation, t.habituation)
                        && close(s.estimate.activation, t.estimate.activation)
                        && close(
                            s.estimate.variance.unwrap_or_default(),
                            t.estimate.variance.unwrap_or_default(),
                        )
                })
            });
        if !aligned {
            return Err(format!(
                "different decision or state at {} after perturbation",
                x.at
            ));
        }
    }
    Ok(())
}

// Expectations are an independent oracle, never inputs to the gate or evaluator.
fn verify(c: &Case, trace: &[Decision<'static>], model: Model, end: u64) -> Result<(), String> {
    let expected: Vec<_> = c
        .expected
        .iter()
        .filter(|w| w.at <= end && w.model.is_none_or(|m| m == model))
        .map(|w| (w.at, &w.cards, w.emergency))
        .collect();
    let actual: Vec<_> = trace
        .iter()
        .filter_map(|d| d.winner.as_ref())
        .map(|w| (w.at, &w.cards, w.emergency))
        .collect();
    if expected != actual {
        return Err(format!("expected {expected:?}, got {actual:?}"));
    }
    for d in trace {
        let candidate = |id: &str| {
            d.candidates
                .iter()
                .find(|c| !c.emergency && c.cards == [id])
        };
        let pair = d.candidates.iter().find(|c| c.cards.len() == 2);
        let emergency = d.candidates.iter().find(|c| c.emergency);
        let decay = model == Model::Decay;
        let valid = match (c.variant, d.at) {
            ("linked", 3600) => {
                pair.is_some_and(|p| close(p.score, if decay { 0.75 } else { 0.64 }))
                    && candidate(RESUME).is_some_and(|c| c.reason == Reason::ExternalOnly)
            }
            ("linked", 3601) => {
                decay
                    && close(d.threshold, 0.75)
                    && [BACKUP, RESUME]
                        .iter()
                        .all(|id| close(d.state[id].habituation, 0.75))
            }
            ("linked", 3602) => {
                d.state[RESUME].evidence.len() == 1 && d.state[RESUME].evidence[0].at == 3600
            }
            ("memory", 0) => pair.is_some_and(|p| close(p.score, if decay { 0.85 } else { 0.72 })),
            ("lineage", 0..=2) => {
                candidate(RESUME).is_some_and(|c| c.reason == Reason::ExternalOnly)
                    && pair.is_some_and(|c| c.reason == Reason::SameOrigin && c.pair_bonus == 0.0)
                    && d.state[RESUME].evidence.len() == 1
                    && d.state[RESUME].evidence[0].at == 0
            }
            ("lineage", 3) => d.winner.as_ref().is_some_and(|w| {
                w.refs
                    .iter()
                    .all(|r| !r.fresh && r.channel == crate::Channel::External)
            }),
            ("syndication" | "unaccompanied", t) => {
                use crate::evidence::Admission;
                let evidence = &d.state[RESUME].evidence;
                let admission = match t {
                    1 | 60 => Admission::Accepted,
                    2 | 3 => Admission::Duplicate,
                    4 => Admission::Replay,
                    _ => continue,
                };
                d.inputs[0].admission == admission
                    && evidence.len() == if t == 60 { 2 } else { 1 }
                    && evidence[0].at == 1
                    && evidence
                        .iter()
                        .all(|s| s.channel == crate::Channel::External)
                    && candidate(RESUME).is_some_and(|c| c.reason == Reason::ExternalOnly)
            }
            ("memory_feed" | "combined", 4) => {
                let evidence = &d.state[RESUME].evidence;
                evidence.len() == 1
                    && evidence[0].at == 2
                    && evidence[0].channel == crate::Channel::External
                    && candidate(RESUME).is_some_and(|c| c.reason == Reason::ExternalOnly)
            }
            ("combined", 8) => {
                d.candidates.iter().any(|c| {
                    c.cards == [CACHE, RAM]
                        && c.origins == ["cache", "headline", "low"]
                        && c.reason
                            == if decay {
                                Reason::Winner
                            } else {
                                Reason::BelowThreshold
                            }
                }) && d.budget_used.routine == if decay { 2 } else { 1 }
            }
            ("memory_feed", 84) => {
                candidate(RAM).is_some_and(|c| c.reason == Reason::ExternalOnly)
                    && emergency.is_some_and(|c| {
                        c.origins.is_empty() && c.reason == Reason::InsufficientReadings
                    })
            }
            ("memory_ram" | "combined", 84) => {
                emergency.is_some_and(|c| c.origins == ["high-a", "high-b", "high-c"])
                    && d.winner.as_ref().is_some_and(|w| {
                        w.refs.len() == 3
                            && w.refs.iter().all(|r| r.channel == crate::Channel::Somatic)
                    })
                    && d.budget_used.emergency == 1
            }
            ("combined", 160) => pair.is_some_and(|c| {
                c.score >= d.threshold
                    && c.reason
                        == if decay {
                            Reason::DailyBudget
                        } else {
                            Reason::Winner
                        }
            }),
            ("text_only", t) => emergency.is_some_and(|c| {
                c.origins.is_empty()
                    && c.reason
                        == if t == 12 {
                            Reason::QuietHours
                        } else {
                            Reason::InsufficientReadings
                        }
            }),
            ("unarmed", _) => emergency.is_none() && d.budget_used.emergency == 0,
            ("sustained", t) => {
                let (reason, spent) = match t {
                    12 => (Reason::QuietHours, 0),
                    14 => (Reason::Winner, 1),
                    16 | 18 => (Reason::Debounce, 1),
                    20 => (Reason::Winner, 2),
                    22 => (Reason::EmergencyBudget, 2),
                    _ => (Reason::InsufficientReadings, 0),
                };
                emergency.is_some_and(|c| c.reason == reason)
                    && d.winner
                        .as_ref()
                        .is_none_or(|w| w.refs.iter().all(|r| r.channel == crate::Channel::Somatic))
                    && d.budget_used.emergency == spent
                    && d.budget_used.routine == 0
            }
            ("ordered", 0) => candidate("familiar").is_some_and(|c| close(c.score, 0.225)),
            ("recovery", 1) => close(d.threshold, 0.75),
            ("recovery", 3) => d.threshold > 0.79,
            ("recovery", 4) => {
                d.feedback
                    .iter()
                    .any(|f| f.status == FeedbackStatus::Duplicate)
                    && d.threshold < 0.8
            }
            ("recovery", t) if t == 2 * DAY + 4 => (0.74..0.76).contains(&d.threshold),
            ("recovery", t) if t == 2 * DAY + 6 => {
                candidate("later").is_some_and(|c| c.reason == Reason::Snoozed)
            }
            ("edits", 3) => {
                !d.state.contains_key(RESUME)
                    && pair.is_none()
                    && d.state["unrelated"].estimate.activation > 0.0
            }
            ("edits", 4) => d.state[BACKUP].evidence.is_empty(),
            ("edits", 5) => d.state["unrelated"].estimate.activation == 0.0,
            ("guards", 0..=6) => {
                let reasons = [
                    Reason::Paused,
                    Reason::Busy,
                    Reason::QuietHours,
                    Reason::ResumeGrace,
                    Reason::Cooldown,
                    Reason::Uncertain,
                    Reason::WorkspaceChurn,
                ];
                candidate("routine").is_some_and(|c| c.reason == reasons[d.at as usize])
            }
            ("guards", 8) => {
                candidate("extra").is_some_and(|c| c.reason == Reason::DailyBudget)
                    && emergency.is_some_and(|e| e.reason == Reason::InsufficientReadings)
            }
            ("guards", 20 | 21 | 26) => {
                emergency.is_some_and(|e| e.reason == Reason::InsufficientReadings)
            }
            ("guards", 31) => {
                d.budget_used.routine == 1
                    && d.budget_used.emergency == 1
                    && emergency.is_some_and(|e| e.cards == [HEAT])
            }
            ("guards", 36) => emergency.is_some_and(|e| e.reason == Reason::EmergencyBudget),
            _ => true,
        };
        if !valid {
            return Err(format!("invariant failed at {} s", d.at));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_more_routine_slot_recovers_the_late_memory_pair() {
        let mut c = fixtures("mixed")
            .unwrap()
            .into_iter()
            .find(|c| c.variant == "combined")
            .unwrap();
        let original = replay(&c, Model::Decay, c.duration, false).unwrap();
        for step in c.steps.values_mut() {
            if let Some(p) = &mut step.policy {
                p.daily_limit = Some(3);
            }
        }
        let extra = replay(&c, Model::Decay, c.duration, false).unwrap();
        for (before, after) in original.trace.iter().zip(&extra.trace) {
            assert_eq!(before.state, after.state);
            if before.at < 160 {
                assert_eq!(before.winner, after.winner);
            }
        }
        let last = extra.trace.last().unwrap();
        assert!(original.trace.last().unwrap().winner.is_none());
        assert_eq!(last.at, 160);
        assert_eq!(last.winner.as_ref().unwrap().cards, [RESUME, BACKUP]);
        assert_eq!(
            (last.budget_used.routine, last.budget_used.emergency),
            (3, 1)
        );
    }

    #[test]
    fn all_scenarios_pass_under_both_models() {
        for name in SCENARIOS {
            for model in [Model::Decay, Model::Kalman] {
                for r in run(name, model, 42, None).unwrap() {
                    assert!(r.complete);
                    assert_eq!(r.metrics.useful + r.metrics.unmatched, r.metrics.deliveries);
                    assert_eq!(r.metrics.useful + r.metrics.missed, r.opportunities.len());
                }
            }
        }
    }
}
