use std::collections::{BTreeMap, BTreeSet};

use crate::model::{Estimate, Model};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Concept,
    OpenLoop,
    Fallback,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Card<'a> {
    pub id: &'a str,
    pub text: &'a str,
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq, Ord, PartialOrd)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    Memory,
    External,
    Somatic,
    Replay,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Observation<'a> {
    pub card: &'a str,
    pub origin: &'a str,
    pub channel: Channel,
    pub signal: f64,
    pub expires: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Support<'a> {
    pub origin: &'a str,
    pub at: u64,
    pub channel: Channel,
    pub signal: f64,
    pub expires: Option<u64>,
    pub initial: bool,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct State<'a> {
    #[serde(flatten)]
    pub estimate: Estimate,
    pub habituation: f64,
    pub evidence: Vec<Support<'a>>,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Admission {
    Accepted,
    Duplicate,
    Replay,
    Expired,
    Inactive,
    Revoked,
}

#[derive(Debug, Serialize)]
pub struct Input<'a> {
    #[serde(flatten)]
    pub observation: Observation<'a>,
    pub admission: Admission,
}

#[derive(Debug)]
pub struct Entry<'a> {
    pub card: Card<'a>,
    pub habituation: f64,
    pub resolved: bool,
    pub history: Vec<Support<'a>>,
}

impl<'a> Entry<'a> {
    fn new(card: Card<'a>) -> Self {
        Self {
            card,
            habituation: 0.0,
            resolved: false,
            history: Vec::new(),
        }
    }

    // Rebuild from the small retained history so revocation removes *all*
    // effects of a reading, including its contribution to Kalman precision.
    fn state(&self, model: Model, now: u64) -> State<'a> {
        let mut estimate = Estimate::new(model);
        let mut last = 0;
        let mut evidence = Vec::new();
        // Entries are chronological, strongest first within each timestamp.
        for group in self
            .history
            .chunk_by(|a, b| a.at == b.at && a.initial == b.initial)
        {
            let best = group[0];
            estimate.predict(best.at - last);
            if best.initial {
                estimate.activation = best.signal;
            } else {
                estimate.observe(best.signal);
            }
            last = best.at;
            // Zero is a valid measurement, but cannot corroborate another source.
            if best.signal > 0.0 {
                evidence.push(best);
            }
        }
        estimate.predict(now - last);
        State {
            estimate,
            habituation: self.habituation,
            evidence,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Edit<'a> {
    Add(Card<'a>),
    Remove(&'a str),
    Resolve(&'a str),
    Revoke(&'a str),
    Relate(&'a str, &'a str),
    Conflict(&'a str, &'a str),
}

#[derive(Default)]
pub struct Pool<'a> {
    pub entries: BTreeMap<&'a str, Entry<'a>>,
    pub related: BTreeSet<(&'a str, &'a str)>,
    pub conflicts: BTreeSet<(&'a str, &'a str)>,
    // Keep tombstones even after removing a measurement, for the fixture lifetime.
    origins: BTreeMap<&'a str, (u64, Channel)>,
    revoked: BTreeSet<&'a str>,
}

impl<'a> Pool<'a> {
    pub fn edit(&mut self, edit: Edit<'a>) -> Result<(), String> {
        match edit {
            Edit::Add(card) => {
                if card.id.is_empty() || self.entries.contains_key(card.id) {
                    return Err(format!("invalid or duplicate card {}", card.id));
                }
                self.entries.insert(card.id, Entry::new(card));
            }
            Edit::Remove(id) => {
                self.entries.remove(id);
                self.related.retain(|&(a, b)| a != id && b != id);
                self.conflicts.retain(|&(a, b)| a != id && b != id);
            }
            Edit::Resolve(id) => {
                if let Some(entry) = self.entries.get_mut(id) {
                    entry.resolved = true;
                    entry.history.clear();
                }
            }
            Edit::Revoke(id) => {
                self.revoked.insert(id);
                for entry in self.entries.values_mut() {
                    entry.history.retain(|s| s.origin != id);
                }
            }
            Edit::Relate(a, b) | Edit::Conflict(a, b) => {
                if a == b || !self.entries.contains_key(a) || !self.entries.contains_key(b) {
                    return Err(format!("invalid edge {a} / {b}"));
                }
                let edge = (a.min(b), a.max(b));
                if matches!(edit, Edit::Relate(..)) {
                    self.related.insert(edge);
                } else {
                    self.conflicts.insert(edge);
                }
            }
        }
        Ok(())
    }

    pub fn expire(&mut self, at: u64) {
        for entry in self.entries.values_mut() {
            entry.history.retain(|s| s.expires.is_none_or(|t| t > at));
        }
    }

    pub fn ingest(
        &mut self,
        at: u64,
        observations: &mut [Observation<'a>],
        initial: bool,
    ) -> Result<Vec<Input<'a>>, String> {
        observations.sort_by(|a, b| {
            a.card
                .cmp(b.card)
                .then(b.signal.total_cmp(&a.signal))
                .then(a.origin.cmp(b.origin))
                .then(a.channel.cmp(&b.channel))
                .then(a.expires.cmp(&b.expires))
        });
        observations
            .iter()
            .map(|&observation| {
                let admission = self.admit(at, observation, initial)?;
                Ok(Input {
                    observation,
                    admission,
                })
            })
            .collect()
    }

    fn admit(&mut self, at: u64, obs: Observation<'a>, initial: bool) -> Result<Admission, String> {
        let Observation {
            card,
            origin,
            channel,
            signal,
            expires,
        } = obs;
        if !(0.0..=1.0).contains(&signal) || origin.is_empty() {
            return Err(format!("invalid input for {card} at {at}"));
        }
        if self.revoked.contains(origin) {
            return Ok(Admission::Revoked);
        }
        if channel == Channel::Replay {
            return Ok(Admission::Replay);
        }
        if expires.is_some_and(|t| t <= at) {
            return Ok(Admission::Expired);
        }
        let Some(entry) = self.entries.get_mut(card).filter(|e| !e.resolved) else {
            return Ok(Admission::Inactive);
        };
        let (first, source) = *self.origins.entry(origin).or_insert((at, channel));
        if first < at || entry.history.iter().any(|s| s.origin == origin) {
            return Ok(Admission::Duplicate);
        }
        if source != channel {
            return Err(format!("conflicting source for {origin}"));
        }
        entry.history.push(Support {
            origin,
            at,
            channel,
            signal,
            expires,
            initial,
        });
        Ok(Admission::Accepted)
    }

    pub fn snapshot(&self, model: Model, now: u64) -> Result<BTreeMap<&'a str, State<'a>>, String> {
        self.entries
            .iter()
            .map(|(&id, entry)| {
                let state = entry.state(model, now);
                let Estimate {
                    activation,
                    variance,
                } = state.estimate;
                if !(0.0..=1.0).contains(&activation)
                    || !(0.0..=1.0).contains(&state.habituation)
                    || variance.is_some_and(|v| !v.is_finite() || v <= 0.0)
                {
                    return Err(format!("invalid state for {id} at {now}"));
                }
                Ok((id, state))
            })
            .collect()
    }
}
