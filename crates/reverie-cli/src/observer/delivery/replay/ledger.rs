//! Single-use coordinator. There is no daemon, IPC listener, recovery loop or
//! environment-selected home. A grant and reservation commit before dispatch.
//! After a crash the only permitted writer transition is reconciliation.
use std::io;
use std::time::{Duration, Instant};

use reverie_core::delivery::{Completion, Coordinator, Offer, Policy, Target, Writer};
use reverie_core::projection::Lexicon;
use reverie_core::projection::history::{Clock, Cycle, Limits, Timing};
use rusqlite::{Connection, params};

use super::super::broker::{self, Access};
use super::super::protocol::{Proof, Reply, Request};
use super::timeline::{self, DAILY, START};
use crate::observer::store::{Failure, Result};

pub(super) const SPARKS: usize = 7;
pub(super) const LEASE_S: u64 = 6;
const LIMIT: Failure = Failure("attempt_limit");
const INVALID: Failure = Failure("invalid_experiment_state");

pub(super) struct Ledger {
    pub db: Connection,
    pub state: Coordinator,
    policy: Policy,
    deadline: Option<Instant>,
}

impl Ledger {
    #[cfg(test)]
    pub fn expire_for_test(&mut self) {
        self.deadline = Some(Instant::now());
    }
    pub fn new(db: Connection, supervised: bool) -> Result<Self> {
        db.execute_batch(include_str!("../schema.sql"))?;
        db.execute_batch(
            "CREATE TABLE attempts (
            generation INTEGER PRIMARY KEY,
            day INTEGER NOT NULL,
            at INTEGER NOT NULL,
            spark INTEGER UNIQUE,
            launched INTEGER NOT NULL DEFAULT 0,
            started INTEGER NOT NULL DEFAULT 0
        ) STRICT;",
        )?;
        let state = Coordinator::default();
        db.execute(
            "INSERT INTO coordinator VALUES(1,?,NULL,0)",
            [serde_json::to_string(&state)?],
        )?;
        let policy = Policy {
            fake_writers: !supervised,
            codex: supervised,
            wrap: supervised,
            lease_s: LEASE_S,
            ..Policy::default()
        };
        Ok(Self {
            db,
            state,
            policy,
            deadline: None,
        })
    }

    pub fn advance(&mut self, offset: u64) -> Result<Clock> {
        let previous = self.state.clock.map(|c| c.at - START);
        if previous.is_some_and(|t| t > offset) || offset > timeline::WEEK {
            return Err(INVALID);
        }
        let reading = timeline::reading(offset, previous);
        let clock = Clock::advance(self.state.clock, reading, Limits::default());
        if !matches!(clock.timing, Timing::Regular | Timing::Startup) || clock.at != reading.wall {
            return Err(Failure("unexpected_virtual_clock_gap"));
        }
        // Synthetic weeks start at midnight UTC. The coordinator only needs
        // a strictly increasing civil-day key.
        let day = (clock.wall / reverie_core::DAY) as i32;
        self.state
            .advance(clock, day, self.deadline.map(|d| Instant::now() >= d));
        Ok(clock)
    }

    pub fn offer(&mut self, cycle: &Cycle, scope: &str) -> Option<Offer> {
        self.state.queue(Target::winner(cycle), scope, &self.policy);
        self.state.publish(&self.policy)
    }

    pub fn blocked(&self) -> Result<Option<&'static str>> {
        blocked(&self.db, self.state.day)
    }

    pub fn claim(&mut self, book: &super::Book, id: u64, cycle: &Cycle) -> Result<Reply> {
        let writer = if self.policy.codex {
            Writer::Codex
        } else {
            Writer::Subscriber
        };
        self.request(
            &book.lexicon,
            &book.scope,
            Request::Claim {
                writer,
                offer_id: id,
                scope: self.policy.codex.then(|| book.scope.clone()),
            },
            Some(cycle),
        )
    }

    pub fn send(&mut self, book: &super::Book, request: Request) -> Result<Reply> {
        self.request(&book.lexicon, &book.scope, request, None)
    }

    fn request(
        &mut self,
        cards: &Lexicon,
        scope: &str,
        req: Request,
        cycle: Option<&Cycle>,
    ) -> Result<Reply> {
        // A transaction may arrive at the very same virtual instant as its
        // poll. Real lease time still passes during the freeze.
        self.advance(self.state.now() - START)?;
        self.state.invalidate(scope);
        let tx = self.db.transaction()?;
        match &req {
            Request::Claim { .. } if blocked(&tx, self.state.day)?.is_some() => return Err(LIMIT),
            Request::Acquire { .. }
                if tx.query_row("SELECT EXISTS(SELECT 1 FROM attempts)", [], |r| {
                    r.get::<_, bool>(0)
                })? =>
            {
                return Err(LIMIT);
            }
            _ => (),
        }
        let scope_access = Access {
            policy: &self.policy,
            scope,
            cards,
            limits: Limits::default(),
        };
        // The caller can still make a stop checkpoint after an I/O error.
        // It must never publish an uncommitted debit or learning update.
        let mut staged = self.state.clone();
        let reply = broker::request(&tx, &mut staged, scope_access, req, cycle)?;
        if let Reply::Granted {
            context, envelope, ..
        } = &reply
        {
            let spark = envelope.as_ref().map(|e| e.spark_id);
            tx.execute(
                "INSERT INTO attempts(generation,day,spark,at) VALUES(?,?,?,?)",
                params![context.generation, self.state.day, spark, self.state.now()],
            )?;
        }
        broker::record(&tx, &staged, &self.policy, Limits::default(), false)?;
        tx.commit()?;
        self.state = staged;
        self.state.events.clear();
        if matches!(reply, Reply::Granted { .. } | Reply::Renewed { .. }) {
            self.deadline = Some(Instant::now() + Duration::from_secs(self.policy.lease_s));
        } else if self.state.active.is_none() {
            self.deadline = None;
        }
        Ok(reply)
    }

    pub fn settle(
        &mut self,
        book: &super::Book,
        proof: &Proof,
        spark: Option<u64>,
        outcome: Completion,
    ) -> Result<Reply> {
        let context = proof.clone();
        let request = match (spark, outcome) {
            (None, Completion::Released) => Request::Release { context },
            (None, _) => return Err(INVALID),
            (Some(spark), Completion::NoFeedback) => Request::Failed { context, spark },
            (Some(spark), outcome) => Request::Feedback {
                context,
                spark,
                outcome,
            },
        };
        let receipt = self.send(book, request)?;
        match &receipt {
            Reply::Completed {
                generation,
                completion,
                ..
            } if *generation == proof.generation && *completion == outcome => Ok(receipt),
            _ => Err(Failure("unconfirmed_receipt")),
        }
    }

    #[cfg(target_os = "linux")]
    pub fn current(&self, proof: &Proof) -> bool {
        self.deadline.is_some_and(|d| Instant::now() < d)
            && self.state.active.as_ref().is_some_and(|a| {
                !a.uncertain
                    && a.generation == proof.generation
                    && a.writer == proof.writer
                    && a.proof_hash == proof.hash()
            })
    }

    pub fn checkpoint(&mut self) -> Result<()> {
        self.checkpoint_with(None)
    }

    pub fn checkpoint_with(&mut self, state: Option<String>) -> Result<()> {
        let tx = self.db.transaction()?;
        if let Some(payload) = state {
            tx.execute_batch("CREATE TABLE IF NOT EXISTS spark_state(singleton INTEGER PRIMARY KEY, payload TEXT NOT NULL) STRICT;")?;
            tx.execute("INSERT OR REPLACE INTO spark_state VALUES(1,?)", [payload])?;
        }
        broker::record(&tx, &self.state, &self.policy, Limits::default(), false)?;
        tx.commit()?;
        self.state.events.clear();
        Ok(())
    }

    pub fn verify_close(&mut self) -> io::Result<()> {
        self.state.cancel();
        self.checkpoint()?;
        let (attempts, receipts, missing): (u64, u64, u64) = self
            .db
            .query_row(
                "SELECT (SELECT count(*) FROM attempts),(SELECT count(*) FROM receipts),
             (SELECT count(*) FROM attempts a LEFT JOIN receipts r USING(generation)
                WHERE r.generation IS NULL OR a.spark IS NOT r.spark)",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(Failure::from)?;
        if self.state.active.is_some()
            || attempts != self.state.generation
            || receipts != attempts
            || missing > 0
        {
            return Err(io::Error::other("reconciliation_required"));
        }
        Ok(())
    }
}

fn blocked(db: &Connection, day: i32) -> Result<Option<&'static str>> {
    let (total, today): (usize, usize) = db.query_row(
        "SELECT count(*),count(*) FILTER(WHERE day=?) FROM attempts WHERE spark IS NOT NULL",
        [day],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(if total >= SPARKS {
        Some("run_cap")
    } else if today >= DAILY {
        Some("daily_cap")
    } else {
        None
    })
}

/// Read reservation facts independently of the writer's responses. A crash
/// between dispatch and exec acknowledgement leaves the start unconfirmed.
#[cfg(target_os = "linux")]
pub(super) fn accounting(db: &Connection) -> Result<serde_json::Value> {
    use serde_json::json;
    let mut statement = db.prepare(
        "SELECT a.generation,a.at,a.spark,a.launched,a.started,r.completion
         FROM attempts a LEFT JOIN receipts r USING(generation) ORDER BY a.generation",
    )?;
    let mut records = statement.query([])?;
    let mut entries = Vec::new();
    let (mut launched, mut started, mut debits, mut receipts) = (0, 0, 0, 0);
    while let Some(row) = records.next()? {
        let generation: u64 = row.get(0)?;
        let at: u64 = row.get(1)?;
        let spark: Option<u64> = row.get(2)?;
        let launcher: bool = row.get(3)?;
        let process: bool = row.get(4)?;
        let receipt: Option<Completion> = row
            .get::<_, Option<String>>(5)?
            .map(|text| serde_json::from_str(&text))
            .transpose()?;
        launched += usize::from(launcher);
        started += usize::from(process);
        debits += usize::from(spark.is_some());
        receipts += usize::from(receipt.is_some());
        entries.push(json!({"generation":generation,"at":at.checked_sub(START).ok_or(INVALID)?,
            "spark":spark,"launcher":launcher,"process_start_confirmed":process,"completion":receipt}));
    }
    Ok(
        json!({"reserved":entries.len(),"launchers_started":launched,"processes_started":started,
        "debits":debits,"receipts":receipts,"attempts":entries}),
    )
}
