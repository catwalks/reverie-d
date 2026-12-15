//! Health reads only the daemon lock, control state, authority, last poll
//! timestamp and writer status. It never replays or publishes a decision.
use std::io::{self, Write};

use reverie_core::recovery;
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
}

impl Health {
    fn probe(&mut self) -> Result<()> {
        let home = location().map_err(|_| Failure("invalid_home"))?;
        self.stop_requested = Some(stopped(&home)?);
        let held = running(&home).map_err(|_| Failure("invalid_daemon_lock"))?;
        self.lock_held = Some(held);
        let owner = home::authority(&home).map_err(|_| Failure("invalid_authority"))?;
        let policy = owner.recovery();
        self.policy = Some(policy.mode());
        let now = wall().map_err(|_| Failure("invalid_clock"))?;
        let id = enrollment(&home)?;
        let mut ledger = Ledger::default();
        if let Some(path) = home.database(false).map_err(|_| INVALID)? {
            let mut db = store::open(&path, false)?;
            let tx = db.transaction()?;
            if tx.query_row("PRAGMA page_count", [], |r| r.get::<_, u64>(0))? > 0 {
                store::schema(&tx, false)?;
                ledger = inspect(&home, &tx, id.as_deref())?;
                self.last_poll_at = tx.query_row(
                    "SELECT json_extract(summary,'$.clock.wall') FROM decisions ORDER BY sequence DESC LIMIT 1",
                    [], |r| r.get(0)
                ).optional()?;
                if delivery::view(&tx, &owner, now)?
                    .is_some_and(|v| v.uncertain || (!held && v.writer.is_some()))
                {
                    return Err(Failure("writer_unresolved"));
                }
            } else if id.is_some() {
                return Err(INVALID);
            }
        } else if id.is_some() {
            return Err(INVALID);
        }
        if ledger.scope == owner.recovery_scope {
            self.polls_remaining = policy.remaining(ledger.committed);
        }
        ledger.check(&owner, now)?;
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
        "state={} reason={} policy={} lock_held={} stop_requested={} last_poll_at={} polls_remaining={}",
        report.state,
        report.reason,
        value(report.policy),
        value(report.lock_held),
        value(report.stop_requested),
        value(report.last_poll_at),
        value(report.polls_remaining)
    )
}
