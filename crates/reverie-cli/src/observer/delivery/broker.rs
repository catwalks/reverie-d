//! Single-writer SQLite transactions. No RPC response or derived file is
//! visible until the transaction establishing it has committed.
use jiff::{Timestamp, tz::TimeZone};
use reverie_core::delivery::{Completion, Coordinator, Denial, Offer, Policy, Target, Writer};
use reverie_core::projection::Lexicon;
use reverie_core::projection::history::{Clock, Cycle, Limits, Reading};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Serialize;
use std::time::{Duration, Instant};

use super::super::lifecycle;
use super::super::shadow::{IssueSample, Stage};
use super::super::store::{self, Failure, INVALID, Result};
use super::protocol::{Proof, Reply, Request};
use crate::{
    files::Location,
    home::{self, Authority},
};

pub(super) enum Action {
    Poll,
    Publish,
    Maintain,
    Client(Request),
}

#[derive(Serialize)]
pub(crate) struct View {
    pub generation: u64,
    pub writer: Option<Writer>,
    pub active_spark: Option<u64>,
    pub uncertain: bool,
    pub deadline: Option<u64>,
    pub offer: Option<Offer>,
    pub day: i32,
    pub earlier_day: bool,
    pub spent: usize,
    pub threshold: f64,
    pub backoff_until: u64,
    pub cooldown_until: u64,
    pub paused_until: u64,
    pub exports_pending: bool,
}

impl View {
    fn new(state: &Coordinator, dirty: bool) -> Self {
        let active = state.active.as_ref();
        Self {
            generation: state.generation,
            writer: active.map(|l| l.writer),
            active_spark: active.and_then(|l| l.spark),
            uncertain: active.is_some_and(|l| l.uncertain),
            deadline: active.map(|l| l.deadline),
            offer: state.offer(),
            day: state.day,
            earlier_day: state.earlier_day,
            spent: state.model.spent,
            threshold: state.model.threshold,
            backoff_until: state.backoff_until,
            cooldown_until: state.model.cooldown_until,
            paused_until: state.paused_until,
            exports_pending: dirty,
        }
    }
}

pub(super) fn read(db: &Connection) -> Result<(Coordinator, bool)> {
    let (json, dirty): (String, bool) = db.query_row(
        "SELECT state,dirty FROM coordinator WHERE singleton=1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok((serde_json::from_str(&json)?, dirty))
}

pub(crate) fn view(db: &Connection, owner: &Authority, now: u64) -> Result<Option<View>> {
    if !store::coordinated(db)? {
        return Ok(None);
    }
    let (mut state, dirty) = read(db)?;
    state.invalidate(&owner.scope);
    let mut view = View::new(&state, dirty);
    if view.offer.is_some_and(|o| o.expires <= now) {
        view.offer = None;
    }
    view.uncertain |= view.writer.is_some() && !owner.delivery().enabled();
    Ok(Some(view))
}

pub(super) struct Commit {
    pub cycle: Option<Cycle>,
    pub reply: Reply,
    pub lease_deadline: Option<Instant>,
    pub offer_in: Option<u64>,
    pub interval: u64,
    pub dirty: bool,
}

fn civil_day(wall: u64, zone: &str) -> Result<i32> {
    let tz = TimeZone::get(zone).map_err(|_| Failure("invalid_consent"))?;
    let time = Timestamp::from_second(wall as i64)
        .map_err(|_| Failure("invalid_clock"))?
        .to_zoned(tz);
    Ok(i32::from(time.year()) * 10000 + i32::from(time.month()) * 100 + i32::from(time.day()))
}

fn new_proof(state: &Coordinator, writer: Writer) -> Result<Proof> {
    fn random_id() -> Result<String> {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).map_err(|_| Failure("randomness_unavailable"))?;
        Ok(format!("{:032x}", u128::from_be_bytes(bytes)))
    }
    Ok(Proof {
        generation: state.generation.checked_add(1).ok_or(INVALID)?,
        writer,
        owner: random_id()?,
        lease_id: random_id()?,
    })
}

fn finish(
    db: &Connection,
    state: &mut Coordinator,
    proof: &Proof,
    spark: Option<u64>,
    completion: Completion,
    policy: &Policy,
) -> Result<Reply> {
    let generation = proof.generation;
    if generation == 0 || generation > state.generation {
        return Ok(Denial::StaleLease.into());
    }
    let hash = proof.hash();
    let stored: Option<(String, Option<u64>, String, u64)> = db
        .query_row(
            "SELECT proof_hash,spark,completion,completed_at FROM receipts WHERE generation=?",
            [generation],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    if let Some((key, id, prior, completed_at)) = stored {
        if key != hash || spark != id {
            return Ok(Denial::StaleLease.into());
        }
        if serde_json::from_str::<Completion>(&prior)? != completion {
            return Ok(Denial::ConflictingFeedback.into());
        }
        return Ok(Reply::Completed {
            generation,
            completion,
            completed_at,
        });
    }
    if state.active.as_ref().is_none_or(|a| a.spark != spark) {
        return Ok(Denial::StaleLease.into());
    }
    complete(db, state, generation, Some(&hash), completion, policy)
}

fn complete(
    db: &Connection,
    state: &mut Coordinator,
    generation: u64,
    hash: Option<&str>,
    completion: Completion,
    policy: &Policy,
) -> Result<Reply> {
    let lease = match state.finish(generation, hash, completion, policy) {
        Ok(lease) => lease,
        Err(reason) => return Ok(reason.into()),
    };
    let completed_at = state.now();
    db.execute(
        "INSERT INTO receipts VALUES(?,?,?,?,?)",
        params![
            generation,
            lease.proof_hash,
            lease.spark,
            serde_json::to_string(&completion)?,
            completed_at
        ],
    )?;
    Ok(Reply::Completed {
        generation,
        completion,
        completed_at,
    })
}

/// Only the enclosing coordinator supplies the pinned policy, never a client.
pub(super) struct Access<'a> {
    pub policy: &'a Policy,
    pub scope: &'a str,
    pub cards: &'a Lexicon,
    pub limits: Limits,
}

pub(super) fn request(
    db: &Connection,
    state: &mut Coordinator,
    owner: Access<'_>,
    req: Request,
    cycle: Option<&Cycle>,
) -> Result<Reply> {
    let policy = owner.policy;
    if let Request::Claim { writer, scope, .. } | Request::Acquire { writer, scope } = &req {
        let expected = matches!(writer, Writer::Wrapped | Writer::Codex).then_some(owner.scope);
        if !policy.permits(*writer) || scope.as_deref() != expected {
            return Ok(Denial::Disabled.into());
        }
    }
    let reply = match req {
        Request::Offer => Reply::Available {
            offer: state.offer(),
        },
        Request::Claim {
            writer, offer_id, ..
        } => {
            let Some(scan) = cycle else {
                return Ok(state.available().err().unwrap_or(Denial::StaleOffer).into());
            };
            let proof = new_proof(state, writer)?;
            if let Err(reason) = state.claim(
                writer,
                offer_id,
                Target::winner(scan),
                owner.scope,
                proof.hash(),
                policy,
            ) {
                return Ok(reason.into());
            }
            let spark = state.active.as_ref().and_then(|a| a.spark).ok_or(INVALID)?;
            let envelope = owner.cards.envelope(scan, spark).ok_or(INVALID)?;
            Reply::Granted {
                context: proof,
                lease_s: policy.lease_s,
                envelope: Some(Box::new(envelope)),
            }
        }
        Request::Acquire { writer, .. } => {
            let proof = new_proof(state, writer)?;
            if let Err(reason) = state.acquire(writer, proof.hash(), policy) {
                return Ok(reason.into());
            }
            Reply::Granted {
                context: proof,
                lease_s: policy.lease_s,
                envelope: None,
            }
        }
        Request::Renew { context } => {
            if !policy.permits(context.writer) {
                return Ok(Denial::Disabled.into());
            }
            match state.renew(context.generation, &context.hash(), policy) {
                Ok(deadline) => Reply::Renewed { deadline },
                Err(reason) => reason.into(),
            }
        }
        Request::Disconnect { context } => {
            if let Err(reason) = state.authenticate(context.generation, &context.hash()) {
                return Ok(reason.into());
            }
            state.disconnect();
            Reply::Updated
        }
        Request::Release { context } => {
            return finish(db, state, &context, None, Completion::Released, policy);
        }
        Request::Feedback {
            context,
            spark,
            outcome,
        } => {
            if matches!(outcome, Completion::Released | Completion::NoFeedback) {
                return Ok(Denial::InvalidOutcome.into());
            }
            return finish(db, state, &context, Some(spark), outcome, policy);
        }
        Request::Failed { context, spark } => {
            return finish(
                db,
                state,
                &context,
                Some(spark),
                Completion::NoFeedback,
                policy,
            );
        }
        Request::Reconcile {
            generation,
            stopped,
            completion,
        } => {
            if !stopped {
                return Ok(Denial::Uncertain.into());
            }
            return complete(db, state, generation, None, completion, policy);
        }
        Request::Pause { seconds } => {
            state.pause(seconds);
            Reply::Updated
        }
        Request::Resume => {
            state.resume(owner.limits.grace_s);
            Reply::Updated
        }
    };
    Ok(reply)
}

pub(super) fn record(
    db: &Connection,
    state: &Coordinator,
    policy: &Policy,
    limits: Limits,
    dirty: bool,
) -> Result<()> {
    let events = &state.events;
    for event in events {
        let outbox = policy.outbox && event.completion == Some(Completion::ReachOut);
        db.execute(
            "INSERT INTO delivery_events(at,event,outbox) VALUES(?,?,?)",
            params![event.at, serde_json::to_string(event)?, outbox],
        )?;
    }
    let cutoff = state.now() as i64 - limits.retention_s as i64;
    let pruned = db.execute(
        "DELETE FROM delivery_events WHERE at<=? OR id IN
        (SELECT id FROM delivery_events ORDER BY id DESC LIMIT -1 OFFSET ?)",
        params![cutoff, limits.max_decisions],
    )?;
    let revoked =
        !policy.outbox && db.execute("UPDATE delivery_events SET outbox=0 WHERE outbox=1", [])? > 0;
    db.execute(
        "UPDATE coordinator SET state=?, dirty=? WHERE singleton=1",
        params![
            serde_json::to_string(state)?,
            dirty || revoked || pruned > 0 || !events.is_empty()
        ],
    )?;
    Ok(())
}

pub(super) fn transact(
    location: &Location,
    reading: Reading,
    action: Action,
    lease_deadline: Option<Instant>,
) -> Result<Commit> {
    lifecycle::permitted(location)?;
    let path = location
        .database(true)
        .map_err(|_| INVALID)?
        .ok_or(INVALID)?;
    let mut db = store::open(&path, true)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    store::schema(&tx, true)?;
    let owner = home::authority(location).map_err(|_| Failure("invalid_authority"))?;
    let policy = owner.delivery();
    if !policy.enabled() {
        return Err(Failure("delivery_disabled"));
    }
    if !store::coordinated(&tx)? {
        let schema = store::version(&tx)?;
        tx.execute_batch(include_str!("schema.sql"))?;
        store::set_version(&tx, schema + 1)?;
        tx.execute(
            "INSERT INTO coordinator VALUES(1,?,NULL,1)",
            [serde_json::to_string(&Coordinator::default())?],
        )?;
    }
    let (mut state, dirty) = read(&tx)?;
    // Observation-only polls may have advanced further while delivery
    // was off. Keep the model's older timestamp for recovery arithmetic.
    let mut previous = state.clock;
    if reading.elapsed.is_none() {
        let observed = store::load(&tx)?.clock;
        if observed.is_some_and(|c| state.clock.is_none_or(|old| old.at < c.at)) {
            previous = observed;
        }
    }
    let clock = Clock::advance(previous, reading, owner.limits());
    state.advance(
        clock,
        civil_day(reading.wall, &policy.time_zone)?,
        lease_deadline.map(|until| Instant::now() >= until),
    );
    if reading.elapsed.is_none() {
        state.disconnect();
    }
    state.invalidate(&owner.scope);
    let poll = matches!(action, Action::Poll);
    let claim = matches!(&action,Action::Client(Request::Claim{writer,offer_id,..}) if
        policy.permits(*writer) && state.available().is_ok() && state.offer().is_some_and(|o|o.offer_id==*offer_id));
    let frame = (poll || claim).then(|| state.frame());
    let cycle = if let Some(frame) = frame.as_ref() {
        lifecycle::permitted(location)?;
        let notes = owner
            .notes(location)
            .map_err(|_| Failure("incomplete_scan"))?;
        let cycle = store::scan(
            &tx,
            location,
            &owner,
            &notes,
            reading,
            store::Mode::Coordinated { clock, frame },
        )?;
        tx.execute(
            "UPDATE coordinator SET frame=?",
            [serde_json::to_string(frame)?],
        )?;
        Some(cycle)
    } else {
        None
    };
    let reply = match action {
        Action::Poll => {
            state.queue(
                cycle.as_ref().and_then(Target::winner),
                &owner.scope,
                policy,
            );
            Reply::Updated
        }
        Action::Publish => Reply::Available {
            offer: state.publish(policy),
        },
        Action::Maintain => Reply::Updated,
        Action::Client(req) => request(
            &tx,
            &mut state,
            Access {
                policy,
                scope: &owner.scope,
                cards: &owner.cards,
                limits: owner.limits(),
            },
            req,
            cycle.as_ref(),
        )?,
    };
    // The baseline has already chosen the offer or granted the writer.
    // Compare using the immutable pre-grant evidence and handled history.
    if let (Some(cycle), Some(frame)) = (&cycle, &frame) {
        let stage = match &reply {
            _ if poll => Some(Stage::Poll),
            Reply::Granted { context, .. } => Some(Stage::Grant {
                generation: context.generation,
            }),
            _ => None,
        };
        if let (Some(policy), Some(stage)) = (owner.trial(), stage) {
            super::super::trial::record(&tx, &owner, policy, stage, cycle)?;
        }
        let sample = stage.map(|stage| IssueSample {
            scope: owner.scope.clone(),
            stage,
            change: owner.cards.issue_shadow(cycle, frame),
        });
        store::record_decision(&tx, &owner, cycle, sample)?;
    }
    // Prune revoked cards even if feedback arrived after withdrawal.
    state
        .model
        .habituation
        .retain(|id, _| owner.cards.approved(id));
    state.model.snoozes.retain(|id, _| owner.cards.approved(id));
    state
        .model
        .handled
        .retain(|t| t.cards.iter().all(|id| owner.cards.approved(id)));
    record(&tx, &state, policy, owner.limits(), dirty || poll)?;
    let _guard = lifecycle::commit_guard(location)?;
    if matches!(reply, Reply::Granted { .. })
        && home::authority(location)
            .map_err(|_| Failure("authority_changed"))?
            .scope
            != owner.scope
    {
        return Err(Failure("authority_changed"));
    }
    let offer_in = state.offer().map(|o| o.expires.saturating_sub(state.now()));
    let dirty = tx.query_row("SELECT dirty FROM coordinator", [], |r| r.get(0))?;
    #[cfg(test)]
    super::tests::checkpoint("before");
    tx.commit()?;
    #[cfg(test)]
    super::tests::checkpoint("after");
    // Only a committed grant or renewal starts a new lease interval.
    // Polls, failed renewals and unrelated requests preserve the same Instant.
    let lease_deadline = if matches!(reply, Reply::Granted { .. } | Reply::Renewed { .. }) {
        Some(Instant::now() + Duration::from_secs(policy.lease_s))
    } else if state.active.as_ref().is_some_and(|l| !l.uncertain) {
        lease_deadline
    } else {
        None
    };
    Ok(Commit {
        cycle,
        reply,
        lease_deadline,
        offer_in,
        interval: owner.limits().interval_s,
        dirty,
    })
}
