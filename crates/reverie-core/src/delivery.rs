//! Pure, single-writer delivery transitions. The adapter serializes transitions,
//! supplies verified evidence and private lease identities, and commits before
//! exposing a result. An offer never gives its reader permission to write.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::gate::{habituate, recover};
use crate::projection::history::{Clock, Cycle, Timing};
use crate::{Candidate, DAY, Outcome, PARAMETERS, Reason};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Policy {
    pub fake_writers: bool,
    // Derived by the adapter from a separate owner-approved launch configuration.
    #[serde(skip)]
    pub wrap: bool,
    #[serde(skip)]
    pub codex: bool,
    pub time_zone: String,
    pub queue_s: u64,
    pub offer_s: u64,
    pub lease_s: u64,
    pub hook_delay_s: u64,
    pub cooldown_s: u64,
    pub outbox: bool,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            fake_writers: false,
            wrap: false,
            codex: false,
            time_zone: "UTC".into(),
            queue_s: 300,
            offer_s: 60,
            lease_s: 30,
            hook_delay_s: 10,
            cooldown_s: 300,
            outbox: false,
        }
    }
}

impl Policy {
    pub fn enabled(&self) -> bool {
        self.fake_writers || self.wrap || self.codex
    }

    pub fn permits(&self, writer: Writer) -> bool {
        match writer {
            Writer::Wrapped => self.wrap,
            Writer::Codex => self.codex,
            _ => self.fake_writers,
        }
    }

    pub fn valid(&self) -> bool {
        !(self.fake_writers && (self.wrap || self.codex))
            && (1..=DAY).contains(&self.queue_s)
            && (1..=self.queue_s).contains(&self.offer_s)
            && (1..=DAY).contains(&self.lease_s)
            && self.hook_delay_s < self.offer_s
            && self.cooldown_s <= DAY
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Writer {
    Interactive,
    Manual,
    Subscriber,
    Inbox,
    Hook,
    Wrapped,
    Codex,
}

impl Writer {
    pub fn spark(self) -> bool {
        matches!(
            self,
            Self::Subscriber | Self::Inbox | Self::Hook | Self::Codex
        )
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Completion {
    Reflect,
    Explore,
    ReachOut,
    Dismiss,
    Defer { seconds: u64 },
    Released,
    NoFeedback,
}

impl Completion {
    fn outcome(self, now: u64) -> Result<Option<Outcome>, Denial> {
        Ok(match self {
            Self::Reflect => Some(Outcome::Reflect),
            Self::Explore => Some(Outcome::Explore),
            Self::ReachOut => Some(Outcome::ReachOut),
            Self::Dismiss => Some(Outcome::Dismiss),
            Self::Defer { seconds } if (1..=365 * DAY).contains(&seconds) => Some(Outcome::Defer {
                until: now.saturating_add(seconds),
            }),
            Self::Defer { .. } => return Err(Denial::InvalidOutcome),
            Self::NoFeedback | Self::Released => None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Denial {
    Busy,
    Uncertain,
    StaleOffer,
    TooEarly,
    StaleLease,
    InvalidOutcome,
    ConflictingFeedback,
    NotUncertain,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transition {
    Queued,
    Offered,
    Expired,
    Granted,
    Renewed,
    Uncertain,
    Completed,
    Paused,
    Resumed,
}

/// Only fixed enums and daemon-generated numbers can enter exported events.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub at: u64,
    pub transition: Transition,
    pub spark: Option<u64>,
    pub writer: Option<Writer>,
    pub generation: Option<u64>,
    pub completion: Option<Completion>,
    pub reconciled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Target {
    pub issue: String,
    pub cards: Vec<String>,
    pub origins: Vec<String>,
    pub until: u64,
}

impl Target {
    pub fn winner(cycle: &Cycle) -> Option<Self> {
        let winner = cycle
            .candidates
            .iter()
            .find(|c| c.reason == Reason::Winner)?;
        let until = cycle
            .evidence
            .iter()
            .filter(|t| t.selected && winner.cards.contains(&t.card))
            .map(|t| t.expires)
            .max()?;
        Some(Self {
            issue: winner.issue.clone(),
            cards: winner.cards.clone(),
            origins: winner
                .origins
                .iter()
                .map(|o| o.as_str().to_owned())
                .collect(),
            until,
        })
    }

    pub(crate) fn covers(&self, c: &Candidate<'_>) -> bool {
        self.issue == c.issue
            && self.cards == c.cards
            && c.origins
                .iter()
                .all(|o| self.origins.iter().any(|s| s == o))
    }
}

/// The exact non-evidence state used by the shared gate on one scan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Frame {
    pub spent: usize,
    pub threshold: f64,
    pub habituation: BTreeMap<String, f64>,
    pub snoozes: BTreeMap<String, u64>,
    pub handled: Vec<Target>,
    pub cooldown_until: u64,
    pub paused: bool,
    pub busy: bool,
    pub uncertain: bool,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            spent: 0,
            threshold: PARAMETERS.baseline,
            habituation: BTreeMap::new(),
            snoozes: BTreeMap::new(),
            handled: vec![],
            cooldown_until: 0,
            paused: false,
            busy: false,
            uncertain: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Offer {
    pub offer_id: u64,
    pub expires: u64,
}

#[derive(Clone, Serialize, Deserialize)]
struct Pending {
    spark: u64,
    expires: u64,
    offered_at: u64,
    offer: Option<Offer>,
    scope: String,
    target: Target,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Lease {
    pub generation: u64,
    pub writer: Writer,
    pub deadline: u64,
    pub uncertain: bool,
    pub proof_hash: String,
    pub spark: Option<u64>,
    pub target: Option<Target>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Coordinator {
    pub clock: Option<Clock>,
    pub generation: u64,
    pub day: i32,
    pub earlier_day: bool,
    pub active: Option<Lease>,
    pub failures: u32,
    pub backoff_until: u64,
    pub paused_until: u64,
    pub model: Frame,
    serial: u64,
    pending: Option<Pending>,
    #[serde(skip)]
    pub events: Vec<Event>,
}

impl Coordinator {
    pub fn now(&self) -> u64 {
        self.clock.expect("advance before transitions").at
    }

    fn event(&mut self, transition: Transition) {
        let lease = self.active.as_ref();
        self.events.push(Event {
            at: self.now(),
            transition,
            spark: lease
                .and_then(|l| l.spark)
                .or_else(|| self.pending.as_ref().map(|p| p.spark)),
            generation: lease.map(|l| l.generation),
            writer: lease.map(|l| l.writer),
            completion: None,
            reconciled: false,
        });
    }

    /// A live adapter has an exact monotonic lease timer. Use the stored
    /// whole-second deadline for virtual time or a suspend that stopped it.
    pub fn advance(&mut self, clock: Clock, day: i32, timer_expired: Option<bool>) {
        let dt = self.clock.map_or(0, |old| clock.at.saturating_sub(old.at));
        self.clock = Some(clock);
        let factor = recover(&mut self.model.threshold, dt);
        self.model
            .habituation
            .values_mut()
            .for_each(|h| *h *= factor);
        self.model.snoozes.retain(|_, until| *until > clock.at);
        self.model.handled.retain(|t| t.until > clock.at);
        // The date is supplied by the owner's zone adapter. Never reset a
        // spent civil day on rollback, repeated local hours or an old date.
        // During a rollback even an unspent *new* day must not let a
        // previous, possibly exhausted date spend again.
        self.earlier_day = day < self.day;
        if day > self.day {
            self.model.spent = 0;
            self.day = day;
        }
        if self.active.as_ref().is_some_and(|l| {
            let expired = match (timer_expired, clock.timing) {
                (Some(expired), Timing::Resume) => expired || l.deadline <= clock.at,
                (Some(expired), _) => expired,
                (None, _) => l.deadline <= clock.at,
            };
            expired || matches!(clock.timing, Timing::Restart | Timing::Startup)
        }) {
            self.disconnect();
        }
        if self.pending.as_ref().is_some_and(|p| {
            p.expires <= clock.at || p.offer.is_some_and(|o| o.expires <= clock.at)
        }) {
            self.cancel();
        }
    }

    pub fn frame(&self) -> Frame {
        let mut frame = self.model.clone();
        frame.paused = self.earlier_day || self.paused_until > self.now();
        frame.uncertain = self.active.as_ref().is_some_and(|l| l.uncertain);
        frame.busy = self.active.is_some() && !frame.uncertain;
        frame.cooldown_until = frame.cooldown_until.max(self.backoff_until);
        frame
    }

    pub fn pause(&mut self, seconds: Option<u64>) {
        self.cancel();
        self.paused_until = seconds.map_or(u64::MAX, |s| self.now().saturating_add(s));
        self.event(Transition::Paused);
    }

    pub fn resume(&mut self, grace_s: u64) {
        self.paused_until = 0;
        if let Some(clock) = &mut self.clock {
            clock.grace_until = clock.grace_until.max(clock.at.saturating_add(grace_s));
        }
        self.event(Transition::Resumed);
    }

    pub fn offer(&self) -> Option<Offer> {
        self.pending.as_ref()?.offer
    }

    pub fn cancel(&mut self) {
        if self.pending.is_some() {
            self.event(Transition::Expired);
            self.pending = None;
        }
    }

    pub fn invalidate(&mut self, scope: &str) {
        if self.pending.as_ref().is_some_and(|p| p.scope != scope) {
            self.cancel();
        }
    }

    // One bounded queue slot. Polling an unchanged winner never extends a TTL.
    pub fn queue(&mut self, target: Option<Target>, scope: &str, policy: &Policy) {
        self.invalidate(scope);
        if self.pending.as_ref().map(|p| &p.target) == target.as_ref() {
            return;
        }
        self.cancel();
        if let Some(target) = target
            && self.active.is_none()
            && (policy.fake_writers || policy.codex)
        {
            self.serial += 1;
            self.pending = Some(Pending {
                spark: self.serial,
                expires: self.now().saturating_add(policy.queue_s).min(target.until),
                offered_at: 0,
                offer: None,
                target,
                scope: scope.to_owned(),
            });
            self.event(Transition::Queued);
        }
    }

    pub fn publish(&mut self, policy: &Policy) -> Option<Offer> {
        let now = self.now();
        let pending = self.pending.as_mut()?;
        if pending.offer.is_none() {
            self.serial += 1;
            pending.offered_at = now;
            pending.offer = Some(Offer {
                offer_id: self.serial,
                expires: pending.expires.min(now.saturating_add(policy.offer_s)),
            });
            self.event(Transition::Offered);
        }
        self.offer()
    }

    pub fn available(&self) -> Result<(), Denial> {
        match &self.active {
            Some(l) if l.uncertain => Err(Denial::Uncertain),
            Some(_) => Err(Denial::Busy),
            None => Ok(()),
        }
    }

    /// The transaction owner supplies the current, fully re-evaluated winner.
    pub fn claim(
        &mut self,
        writer: Writer,
        offer_id: u64,
        winner: Option<Target>,
        scope: &str,
        proof_hash: String,
        policy: &Policy,
    ) -> Result<(), Denial> {
        self.available()?;
        if !policy.permits(writer) || !writer.spark() {
            return Err(Denial::Disabled);
        }
        let pending = self.pending.as_ref().ok_or(Denial::StaleOffer)?;
        if !pending
            .offer
            .is_some_and(|o| o.offer_id == offer_id && o.expires > self.now())
        {
            return Err(Denial::StaleOffer);
        }
        if pending.scope != scope || winner.as_ref() != Some(&pending.target) {
            self.cancel();
            return Err(Denial::StaleOffer);
        }
        if writer == Writer::Hook
            && self.now() < pending.offered_at.saturating_add(policy.hook_delay_s)
        {
            return Err(Denial::TooEarly);
        }
        let p = self.pending.take().unwrap();
        self.model.spent += 1;
        self.grant(writer, proof_hash, Some(p), policy);
        Ok(())
    }

    pub fn acquire(
        &mut self,
        writer: Writer,
        proof_hash: String,
        policy: &Policy,
    ) -> Result<(), Denial> {
        self.available()?;
        if !policy.permits(writer) || writer.spark() {
            return Err(Denial::Disabled);
        }
        self.cancel();
        self.grant(writer, proof_hash, None, policy);
        Ok(())
    }

    fn grant(
        &mut self,
        writer: Writer,
        proof_hash: String,
        spark: Option<Pending>,
        policy: &Policy,
    ) {
        self.generation += 1;
        self.active = Some(Lease {
            generation: self.generation,
            writer,
            proof_hash,
            uncertain: false,
            deadline: self.now().saturating_add(policy.lease_s),
            spark: spark.as_ref().map(|p| p.spark),
            target: spark.map(|p| p.target),
        });
        self.event(Transition::Granted);
    }

    pub fn authenticate(&self, generation: u64, proof_hash: &str) -> Result<(), Denial> {
        let l = self.active.as_ref().ok_or(Denial::StaleLease)?;
        if generation != l.generation || l.proof_hash != proof_hash {
            return Err(Denial::StaleLease);
        }
        if l.uncertain {
            return Err(Denial::Uncertain);
        }
        Ok(())
    }

    pub fn renew(
        &mut self,
        generation: u64,
        proof_hash: &str,
        policy: &Policy,
    ) -> Result<u64, Denial> {
        self.authenticate(generation, proof_hash)?;
        let deadline = self.now().saturating_add(policy.lease_s);
        self.active.as_mut().unwrap().deadline = deadline;
        self.event(Transition::Renewed);
        Ok(deadline)
    }

    pub fn disconnect(&mut self) {
        if let Some(l) = &mut self.active
            && !l.uncertain
        {
            l.uncertain = true;
            self.event(Transition::Uncertain);
        }
    }

    /// A private proof authenticates a normal terminal request. Only an
    /// explicit operator reconciliation can resolve an uncertain generation.
    pub fn finish(
        &mut self,
        generation: u64,
        proof_hash: Option<&str>,
        completion: Completion,
        policy: &Policy,
    ) -> Result<Lease, Denial> {
        let l = self.active.as_ref().ok_or(Denial::StaleLease)?;
        if l.generation != generation {
            return Err(Denial::StaleLease);
        }
        if let Some(proof) = proof_hash {
            self.authenticate(generation, proof)?;
        } else if !l.uncertain {
            return Err(Denial::NotUncertain);
        }
        if l.writer.spark() == (completion == Completion::Released) {
            return Err(Denial::InvalidOutcome);
        }
        let now = self.now();
        let outcome = completion.outcome(now)?;
        if let Some(target) = &l.target {
            let model = &mut self.model;
            if let Some(outcome) = outcome {
                let increment = outcome.update(&mut model.threshold);
                if let Outcome::Defer { until } = outcome {
                    model.snoozes.insert(target.issue.clone(), until);
                } else {
                    for id in &target.cards {
                        habituate(model.habituation.entry(id.clone()).or_default(), increment);
                    }
                    let multiplier = if matches!(outcome, Outcome::Dismiss | Outcome::ReachOut) {
                        2
                    } else {
                        1
                    };
                    model.cooldown_until = now.saturating_add(policy.cooldown_s * multiplier);
                }
                self.failures = 0;
                self.backoff_until = 0;
            } else {
                self.failures = self.failures.saturating_add(1);
                self.backoff_until =
                    now.saturating_add((900 << (self.failures - 1).min(5)).min(21_600));
            }
            if !matches!(outcome, Some(Outcome::Defer { .. })) {
                model.handled.push(target.clone());
            }
        }
        self.event(Transition::Completed);
        let event = self.events.last_mut().unwrap();
        event.completion = Some(completion);
        event.reconciled = proof_hash.is_none();
        Ok(self.active.take().unwrap())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clock(at: u64) -> Clock {
        Clock {
            wall: at,
            at,
            elapsed_s: 0,
            timing: Timing::Regular,
            grace_until: 0,
        }
    }

    fn policy() -> Policy {
        Policy {
            fake_writers: true,
            ..Policy::default()
        }
    }
    fn target(id: u64) -> Target {
        Target {
            issue: "a".into(),
            cards: vec!["a".into(), "b".into()],
            origins: vec![id.to_string()],
            until: 100 * DAY,
        }
    }

    fn grant(s: &mut Coordinator) {
        let p = policy();
        let winner = target(s.generation);
        s.queue(Some(winner.clone()), "scope", &p);
        let offer = s.publish(&p).unwrap();
        s.claim(
            Writer::Subscriber,
            offer.offer_id,
            Some(winner),
            "scope",
            "key".into(),
            &p,
        )
        .unwrap();
    }

    #[test]
    fn expiry_never_extends_or_debits_and_stale_target_cannot_win() {
        let mut s = Coordinator::default();
        let p = policy();
        s.advance(clock(0), 1, None);
        s.queue(Some(target(1)), "scope", &p);
        s.advance(clock(299), 1, None);
        s.queue(Some(target(1)), "scope", &p);
        let old = s.publish(&p).unwrap();
        assert_eq!(old.expires, 300);
        s.advance(clock(300), 1, None);
        assert_eq!(s.offer(), None);
        s.queue(Some(target(1)), "scope", &p);
        let new = s.publish(&p).unwrap();
        assert_ne!(old, new);
        for (id, winner) in [(old.offer_id, target(1)), (new.offer_id, target(2))] {
            assert_eq!(
                s.claim(Writer::Inbox, id, Some(winner), "scope", "x".into(), &p),
                Err(Denial::StaleOffer)
            );
        }
        assert!(s.offer().is_none());
        assert_eq!(s.model.spent, 0);
        assert_eq!(s.backoff_until, 0);
        assert!(s.model.habituation.is_empty());
    }

    #[test]
    fn failure_backoff_is_independent_capped_and_reset_by_feedback() {
        let mut s = Coordinator::default();
        s.advance(clock(0), 1, None);
        for delay in [900, 1800, 3600, 7200, 14400, 21600, 21600] {
            grant(&mut s);
            s.finish(s.generation, Some("key"), Completion::NoFeedback, &policy())
                .unwrap();
            assert_eq!(s.frame().cooldown_until, s.now() + delay);
            assert_eq!(s.model.threshold, PARAMETERS.baseline);
            assert!(s.model.habituation.is_empty());
            s.advance(clock(s.backoff_until), 1, None);
        }
        grant(&mut s);
        s.finish(s.generation, Some("key"), Completion::Explore, &policy())
            .unwrap();
        assert_eq!(s.failures, 0);
        assert_eq!(s.backoff_until, 0);
        assert_eq!(s.frame().cooldown_until, s.now() + 300);
        assert_eq!(s.model.habituation["a"], 0.35);
        assert_eq!(s.model.habituation["b"], 0.35);
        s.advance(clock(s.now() + PARAMETERS.recovery_half_life_s), 2, None);
        assert!((s.model.threshold - 0.69).abs() < 1e-12);
        assert!((s.model.habituation["a"] - 0.175).abs() < 1e-12);
    }

    #[test]
    fn only_current_lease_may_renew_or_finish_and_deadline_is_exclusive() {
        let mut s = Coordinator::default();
        s.advance(clock(0), 1, None);
        grant(&mut s);
        assert_eq!(s.renew(1, "wrong", &policy()), Err(Denial::StaleLease));
        assert!(matches!(
            s.finish(1, None, Completion::Reflect, &policy()),
            Err(Denial::NotUncertain)
        ));
        assert!(matches!(
            s.finish(1, Some("key"), Completion::Defer { seconds: 0 }, &policy()),
            Err(Denial::InvalidOutcome)
        ));
        s.advance(clock(25), 1, None);
        assert_eq!(s.renew(1, "key", &policy()), Ok(55));
        s.advance(clock(55), 1, None);
        assert_eq!(s.renew(1, "key", &policy()), Err(Denial::Uncertain));
        assert!(matches!(
            s.finish(1, Some("key"), Completion::Dismiss, &policy()),
            Err(Denial::Uncertain)
        ));
        s.finish(1, None, Completion::Dismiss, &policy()).unwrap();
        assert_eq!(s.model.spent, 1);
        assert_eq!(s.model.cooldown_until, 655);
        assert_eq!(s.model.threshold, 0.75);
        assert_eq!(s.model.habituation["b"], 0.75);
    }
}
