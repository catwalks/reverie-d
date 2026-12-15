//! The login manager starts one supervisor with automatic restarts off.
//! The supervisor never opens sources or writes the observation database.
use std::io;
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

use reverie_core::recovery::{FailureRun, Fault};
use serde::{Deserialize, Serialize};

use super::super::wall;
use super::{
    Job, LOCK, Location, RUN, executable, invalid, lifecycle, location, lock, native, nonce, read,
    save,
};
use crate::home;
use lifecycle::maintenance;

// A normal refusal (including an exhausted poll retry budget) must never
// be interpreted as an unexpected process loss.
const REFUSED: u8 = 75;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum State {
    Ready,
    Waiting,
    Observing,
    Maintaining,
    Backoff,
    Exhausted,
    Blocked,
    Stopped,
    Finished,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Run {
    pub state: State,
    pub ticket: String,
    pub crashes: u8,
    last_crash: u64,
}

impl Run {
    pub fn ready() -> Self {
        Self {
            state: State::Ready,
            ticket: String::new(),
            crashes: 0,
            last_crash: 0,
        }
    }

    pub fn load(home: &Location) -> io::Result<Self> {
        let run: Self = read(home, RUN)?.ok_or_else(invalid)?;
        if run.loss().is_some_and(|f| !f.valid())
            || (run.state == State::Observing && run.ticket.len() != 32)
        {
            return Err(invalid());
        }
        Ok(run)
    }

    fn loss(&self) -> Option<FailureRun> {
        (self.crashes > 0).then_some(FailureRun {
            consecutive: self.crashes,
            kind: Fault::Interrupted,
            at: self.last_crash,
        })
    }

    fn record(&mut self, home: &Location, state: State) -> io::Result<()> {
        self.state = state;
        save(home, RUN, self)
    }
}

pub(super) fn worker(ticket: String) -> ExitCode {
    let result = location().and_then(|mut home| {
        home.service_ticket = Some(ticket);
        super::super::run_at(home, false, false, true)
    });
    if result.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(REFUSED)
    }
}

fn launch(home: &Location, ticket: &str) -> io::Result<std::process::ExitStatus> {
    let mut command = Command::new(executable()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    command
        .env("REVERIE_HOME", home.path())
        .args(["service", "worker", ticket])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| io::Error::other("service_spawn_failed"))
}

pub(super) fn run(id: &str) -> io::Result<()> {
    // Never take the home from the manager's inherited environment.
    let home = Location::absolute(&std::env::current_dir().map_err(|_| invalid())?, false)
        .map_err(|_| invalid())?;
    if Job::load(&home)?.is_none_or(|job| job.id != id) {
        return Err(invalid());
    }
    let _supervisor = lock(&home, LOCK)?;
    // Removal and reinstallation may have raced the initial lookup.
    let job = Job::load(&home)?.ok_or_else(invalid)?;
    if job.id != id || job.exe != executable()? {
        return Err(invalid());
    }
    let approval = job.approval.ok_or_else(invalid)?;
    // Even a stopped or crash-exhausted observer can owe deletion.
    let next = maintenance::schedule(&home)?;
    let mut run = Run::load(&home)?;
    if run.state == State::Exhausted {
        if next.is_some() {
            native::session()?;
            maintain(&home, &approval, &mut run)?;
            run.record(&home, State::Exhausted)?;
        }
        return Err(io::Error::other("service_retry_exhausted"));
    }
    // Retire an interrupted supervisor's ticket before any manager call.
    if run.state == State::Observing {
        run.ticket.clear();
        run.record(&home, State::Ready)?;
    }
    if let Err(error) = native::session() {
        run.record(&home, State::Blocked)?;
        return Err(error);
    }
    let result = supervise(&home, &approval, &mut run, launch);
    let state = result.as_ref().copied().unwrap_or(State::Blocked);
    match maintain(&home, &approval, &mut run) {
        Ok(()) => {
            run.record(&home, state)?;
            result.map(|_| ())
        }
        Err(e) => {
            run.record(&home, State::Blocked)?;
            Err(e)
        }
    }
}

// An enabled service can outlive the collection window solely to honor
// retention. This phase has no path back to launch(), even after a re-arm.
fn maintain(home: &Location, approval: &str, run: &mut Run) -> io::Result<()> {
    while super::matches_scope(home, approval) {
        let Some(due) = maintenance::sweep(home)?.and_then(|s| s.next) else {
            break;
        };
        if run.state != State::Maintaining {
            run.record(home, State::Maintaining)?;
        }
        while wall()? < due {
            if !super::matches_scope(home, approval) || maintenance::closed(home)? {
                break;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }
    Ok(())
}

fn supervise(
    home: &Location,
    approval: &str,
    run: &mut Run,
    mut launch: impl FnMut(&Location, &str) -> io::Result<std::process::ExitStatus>,
) -> io::Result<State> {
    let revoked = || -> io::Result<bool> {
        Ok(lifecycle::stopped(home)?
            || maintenance::closed(home)?
            || !super::matches_scope(home, approval))
    };
    loop {
        if revoked()? {
            return Ok(State::Stopped);
        }
        let owner = home::authority(home)?;
        if lifecycle::service_scope(home, &owner)? != approval {
            return Ok(State::Blocked);
        }
        let policy = owner.recovery();
        let now = wall()?;
        if policy.ended(now) {
            return Ok(State::Finished);
        }
        if let Some(loss) = run.loss() {
            match loss.wait(now) {
                Err("retry_exhausted") => return Ok(State::Exhausted),
                Err(_) => return Ok(State::Blocked),
                Ok(0) => (),
                Ok(_) => {
                    std::thread::sleep(Duration::from_secs(1));
                    continue;
                }
            }
        }
        if policy.window(now).is_err() {
            run.record(home, State::Waiting)?;
            let mut next = maintenance::schedule(home)?;
            while policy.window(wall()?) == Err("before_window") {
                if revoked()? {
                    return Ok(State::Stopped);
                }
                let now = wall()?;
                if next.is_some_and(|due| now >= due) {
                    next = maintenance::schedule(home)?;
                }
                std::thread::sleep(Duration::from_secs(1));
            }
            continue;
        }
        run.ticket = nonce()?;
        run.record(home, State::Observing)?;
        let exit = launch(home, &run.ticket)?;
        if revoked()? {
            return Ok(State::Stopped);
        }
        if exit.success() {
            return Ok(State::Finished);
        }
        if exit.code() == Some(i32::from(REFUSED)) {
            return Ok(State::Blocked);
        }
        run.crashes += 1;
        run.last_crash = wall()?;
        run.record(home, State::Backoff)?;
    }
}

#[cfg(test)]
mod tests;
