//! Health reads only the daemon lock, control state, authority, last poll
//! timestamp and writer status. It never replays or publishes a decision.
use std::io::{self, Write};

use reverie_core::projection::history::{Clock, Timing};
use reverie_core::recovery::{self, FailureRun, Fault};
use rusqlite::OptionalExtension;
use serde::Serialize;

use super::{
    Failure, INVALID, Ledger, Result, delivery, enrollment, home, inspect, location, stopped,
    store, wall,
};
use crate::observer::running;

#[derive(Default, Serialize)]
struct Health {
    state: &'static str,
    reason: &'static str,
    policy: Option<&'static str>,
    lock_held: Option<bool>,
    stop_requested: Option<bool>,
    last_poll_at: Option<u64>,
    polls_remaining: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_commit_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_timing: Option<Timing>,
    #[serde(skip_serializing_if = "Option::is_none")]
    elapsed_s: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    failure: Option<FailureRun>,
    #[serde(skip_serializing_if = "Option::is_none")]
    retry_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    maintenance: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    delete_at: Option<u64>,
}

impl Health {
    fn probe(&mut self) -> Result<()> {
        let home = location().map_err(|_| Failure("invalid_home"))?;
        self.stop_requested = Some(stopped(&home)?);
        let held = running(&home).map_err(|_| Failure("invalid_daemon_lock"))?;
        self.lock_held = Some(held);
        let now = wall().map_err(|_| Failure("invalid_clock"))?;
        let id = enrollment(&home)?;
        if let Some(binding) = &id
            && let Some((state, deadline)) = super::maintenance::health(&home, binding, now)?
        {
            self.maintenance = Some(state);
            self.delete_at = deadline;
            if state != "active" {
                (self.state, self.reason) = ("stopped", state);
                return Ok(());
            }
        }
        let owner = home::authority(&home).map_err(|_| Failure("invalid_authority"))?;
        let policy = owner.recovery();
        self.policy = Some(policy.mode());
        if let Some(run) = id.as_ref().and_then(|b| b.outage()) {
            self.failure = Some(run);
            self.retry_at = run.retry_at().filter(|at| !policy.ended(*at));
        }
        let mut ledger = Ledger::default();
        if let Some(path) = home.database(false).map_err(|_| INVALID)? {
            let mut db = store::open(&path, false)?;
            let tx = db.transaction()?;
            if tx.query_row("PRAGMA page_count", [], |r| r.get::<_, u64>(0))? > 0 {
                store::schema(&tx, false)?;
                ledger = inspect(&home, &tx, id.as_ref())?;
                let last: Option<(String, Option<u64>)> = tx
                    .query_row(
                        "SELECT json_extract(summary,'$.clock'),json_extract(summary,'$.commit_at')
                     FROM decisions ORDER BY sequence DESC LIMIT 1",
                        [],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;
                if let Some((data, at)) = last {
                    let clock: Clock = serde_json::from_str(&data)?;
                    self.last_poll_at = Some(clock.wall);
                    self.last_commit_at = at;
                    self.last_timing = Some(clock.timing);
                    self.elapsed_s = Some(clock.elapsed_s);
                }
                if delivery::view(&tx, &owner, now)?
                    .is_some_and(|v| v.uncertain || (!held && v.writer.is_some()))
                {
                    return Err(Failure("writer_unresolved"));
                }
            } else if id.is_some() {
                return Err(store::UNAVAILABLE);
            }
        } else if id.is_some() {
            return Err(store::UNAVAILABLE);
        }
        if ledger.scope == owner.recovery_scope {
            self.polls_remaining = policy.remaining(ledger.committed);
        }
        ledger.check(&owner, now)?;
        if let Some(binding) = id
            && let Some(run) = binding.failure(ledger.committed)?
            && !(held && run.kind == Fault::Interrupted)
        {
            self.failure = Some(run);
            self.retry_at = run.retry_at().filter(|at| !policy.ended(*at));
            let delay = run.wait(now).map_err(Failure)?;
            if delay > 0 {
                return Err(Failure("retry_wait"));
            }
            if !held {
                (self.state, self.reason) = ("stopped", "retry_due");
                return Ok(());
            }
        }
        (self.state, self.reason) = match (held, self.last_poll_at) {
            (false, _) => ("stopped", "idle"),
            (true, None) => ("running", "starting"),
            (true, Some(last)) if recovery::stale(now, last, owner.limits().interval_s) => {
                ("stale", "poll_time")
            }
            _ => ("running", "ok"),
        };
        Ok(())
    }

    fn read() -> Self {
        let mut report = Self::default();
        if let Err(reason) = report.probe() {
            report.state = "blocked";
            report.reason = reason.0;
            if matches!(reason, store::UNAVAILABLE | store::BUSY)
                && report.failure.is_some_and(|run| run.retry_at().is_none())
            {
                report.reason = "retry_exhausted";
            }
        }
        if report.stop_requested == Some(true) {
            report.state = "stopped";
            report.reason = "stop_requested";
        }
        report
    }
}

pub(crate) fn health(json: bool) -> io::Result<()> {
    let report = Health::read();
    let mut out = io::stdout().lock();
    if json {
        serde_json::to_writer(&mut out, &report)?;
        return writeln!(out);
    }
    fn value(n: Option<impl ToString>) -> String {
        n.map_or_else(|| "-".into(), |n| n.to_string())
    }
    writeln!(
        out,
        "state={} reason={} policy={} lock_held={} stop_requested={} last_poll_at={} polls_remaining={} last_commit_at={} last_timing={} elapsed_s={} failure={} consecutive={} retry_at={} maintenance={} delete_at={}",
        report.state,
        report.reason,
        value(report.policy),
        value(report.lock_held),
        value(report.stop_requested),
        value(report.last_poll_at),
        value(report.polls_remaining),
        value(report.last_commit_at),
        value(report.last_timing.map(crate::preview::label)),
        value(report.elapsed_s),
        value(report.failure.map(|f| crate::preview::label(f.kind))),
        value(report.failure.map(|f| f.consecutive)),
        value(report.retry_at),
        value(report.maintenance),
        value(report.delete_at),
    )
}
