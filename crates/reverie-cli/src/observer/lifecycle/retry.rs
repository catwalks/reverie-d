//! The worker holds active.lock. Publish a bounded intent before opening
//! sources. SQLite's committed count resolves it even if the process dies
//! immediately after COMMIT, before the successful attempt can be cleared.
use std::fmt;
use std::io::{self, ErrorKind};

use reverie_core::recovery::{FailureRun, Fault};
use serde::{Deserialize, Serialize};

use super::{
    Authority, CONTROL, Failure, ID, Ledger, Location, Result, current_time, files, open_ledger,
    permitted, store,
};

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Binding {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<super::maintenance::Plan>,
    attempt: Option<Attempt>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Attempt {
    // None only when SQLite was inaccessible before the scan.
    before: Option<u64>,
    failure: FailureRun,
}

pub(super) fn enrollment(home: &Location) -> Result<Option<Binding>> {
    let data = match files::read(&home.dir, ID.as_ref(), 512) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(CONTROL),
    };
    let binding = if data.len() == 64 {
        Binding {
            id: data,
            plan: None,
            attempt: None,
        }
    } else {
        serde_json::from_str(&data).map_err(|_| CONTROL)?
    };
    if binding.id.len() != 64
        || !binding.id.bytes().all(|b| b.is_ascii_hexdigit())
        || binding.plan.as_ref().is_some_and(|p| !p.valid())
        || binding.attempt.is_some_and(|a| {
            !a.failure.valid()
                || (a.before.is_none()
                    && !matches!(
                        a.failure.kind,
                        Fault::StorageBusy | Fault::StorageUnavailable
                    ))
        })
    {
        return Err(CONTROL);
    }
    Ok(Some(binding))
}

impl Binding {
    pub(super) fn started_at(&self, committed: u64) -> bool {
        self.attempt
            .is_some_and(|a| a.before == Some(committed) && a.failure.kind == Fault::Interrupted)
    }

    // When the database itself cannot be opened only a recorded outage
    // from before the scan has an unambiguous outcome.
    pub(super) fn outage(&self) -> Option<FailureRun> {
        self.attempt
            .filter(|a| a.before.is_none())
            .map(|a| a.failure)
    }

    pub(super) fn failure(&self, committed: u64) -> Result<Option<FailureRun>> {
        let Some(a) = self.attempt else {
            return Ok(None);
        };
        if let Some(before) = a.before {
            match committed.checked_sub(before) {
                Some(0) => (),
                Some(1) => return Ok(None),
                _ => return Err(CONTROL),
            }
        }
        Ok(Some(a.failure))
    }

    fn save(&mut self, home: &Location, attempt: Option<Attempt>) -> Result<()> {
        if enrollment(home)?.as_ref() != Some(self) {
            return Err(CONTROL);
        }
        self.attempt = attempt;
        self.publish(home)
    }

    pub(super) fn publish(&self, home: &Location) -> Result<()> {
        let data = if self.attempt.is_some() || self.plan.is_some() {
            serde_json::to_vec(self)?
        } else {
            self.id.as_bytes().to_vec()
        };
        if data.len() > 512 {
            return Err(CONTROL);
        }
        publish(home, &data)
    }

    pub(super) fn reset(&mut self, home: &Location) -> Result<()> {
        if self.attempt.is_some() {
            self.save(home, None)?;
        }
        Ok(())
    }
}

pub(super) fn publish(home: &Location, data: &[u8]) -> Result<()> {
    files::export(&home.dir, ID, Some(data))
        .and_then(|_| home.sync_home())
        .map_err(|e| {
            if e.kind() == ErrorKind::StorageFull {
                store::FULL
            } else {
                CONTROL
            }
        })
}

#[derive(Debug)]
pub(in crate::observer) struct Wait {
    pub seconds: u64,
    reason: &'static str,
}

impl fmt::Display for Wait {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (retry in {}s)", self.reason, self.seconds)
    }
}
impl std::error::Error for Wait {}

fn check_delay(previous: Option<FailureRun>) -> io::Result<()> {
    if let Some(run) = previous {
        let seconds = run.wait(current_time()?).map_err(io::Error::other)?;
        if seconds > 0 {
            return Err(io::Error::other(Wait {
                seconds,
                reason: "retry_wait",
            }));
        }
    }
    Ok(())
}

fn failed<T>(
    home: &Location,
    binding: &mut Binding,
    before: Option<u64>,
    previous: Option<FailureRun>,
    error: Failure,
) -> io::Result<T> {
    let kind = match error {
        store::MISSING => Fault::InputUnavailable,
        store::BAD_FEED | store::BAD_NOTES | store::FRAGMENTS => Fault::InvalidInput,
        store::BUSY => Fault::StorageBusy,
        store::UNAVAILABLE => Fault::StorageUnavailable,
        store::FULL => Fault::StorageFull,
        store::CORRUPT | store::INVALID => Fault::InvalidState,
        _ => return Err(error.into()),
    };
    let failure = FailureRun::next(previous, kind, current_time()?);
    binding.save(home, Some(Attempt { before, failure }))?;
    match failure.wait(failure.at) {
        Ok(seconds) => Err(io::Error::other(Wait {
            seconds,
            reason: error.0,
        })),
        Err(code) => Err(io::Error::other(format!("{} ({code})", error.0))),
    }
}

pub(in crate::observer) fn attempt<T>(
    home: &Location,
    owner: &Authority,
    scan: impl FnOnce(&Ledger) -> Result<T>,
) -> io::Result<T> {
    permitted(home)?;
    let binding = enrollment(home)?;
    let state = if binding.as_ref().is_some_and(|b| b.plan.is_some()) {
        super::maintenance::before_start(home)
            .and_then(|()| open_ledger(home, owner, binding.as_ref()))
    } else {
        open_ledger(home, owner, binding.as_ref())
    };
    if !owner.recovery().managed() {
        let ledger = state?;
        ledger.check_source(home, owner)?;
        return Ok(scan(&ledger)?);
    }
    let Some(mut binding) = binding else {
        state?;
        return Err(io::Error::other("not_armed"));
    };
    let ledger = match state {
        Ok(ledger) => ledger,
        Err(error @ (store::BUSY | store::UNAVAILABLE)) => {
            permitted(home)?;
            super::verify_owner(home, owner)?;
            owner
                .recovery()
                .window(current_time()?)
                .map_err(io::Error::other)?;
            // No source access while the database is unavailable. The prior
            // intent may still be unresolved, so count it conservatively.
            let previous = binding.attempt.map(|a| a.failure);
            check_delay(previous)?;
            return failed(home, &mut binding, None, previous, error);
        }
        Err(error) => return Err(error.into()),
    };
    ledger.check_source(home, owner)?;
    let previous = binding.failure(ledger.committed)?;
    check_delay(previous)?;
    let before = Some(ledger.committed);
    let failure = FailureRun::next(previous, Fault::Interrupted, current_time()?);
    binding.save(home, Some(Attempt { before, failure }))?;
    ledger.check_source(home, owner)?;
    match scan(&ledger) {
        Ok(result) => {
            // The transaction is final. A cleanup error must never make
            // the caller repeat it. The next reader can resolve the intent.
            if binding.reset(home).is_err() {
                eprintln!("observation: committed, recovery marker cleanup pending");
            }
            Ok(result)
        }
        Err(error) => failed(home, &mut binding, before, previous, error),
    }
}
