//! Supervise exactly one owner-selected executable under a committed grant.
//! Never retry acquisition, a claim or a launch.
pub(super) mod codex;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

use std::ffi::OsString;
use std::io;
use std::path::Path;
use std::process::{Command, ExitCode, ExitStatus};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use reverie_core::delivery::Writer;
use reverie_core::projection::Envelope;

use super::client::{call, print};
use super::protocol::{Proof, Reply, Request};
use crate::files::Location;
use crate::{home, observer};
#[cfg(unix)]
pub(super) use unix::Tree;
#[cfg(windows)]
pub(super) use windows::Tree;

pub(super) enum LaunchFailure {
    Stopped,
    Uncertain,
}

struct Grant {
    home: Arc<Location>,
    context: Proof,
    interval: Duration,
    envelope: Option<Box<Envelope>>,
}

impl Grant {
    fn get(home: &Arc<Location>, request: Request) -> io::Result<Self> {
        let writer = match &request {
            Request::Acquire { writer, .. } | Request::Claim { writer, .. } => *writer,
            _ => unreachable!("only acquisition or claim can return a grant"),
        };
        let Reply::Granted {
            context,
            lease_s,
            envelope,
        } = call(home, &request)?
        else {
            return Err(io::Error::other("unexpected_reply"));
        };
        if context.writer != writer
            || writer.spark() != envelope.is_some()
            || !(1..=86400).contains(&lease_s)
        {
            return Err(io::Error::other("invalid_grant"));
        }
        Ok(Self {
            home: Arc::clone(home),
            context,
            interval: Duration::from_secs(lease_s) / 3,
            envelope,
        })
    }

    // A stalled daemon must never suspend the process timeout or renew a
    // writer indefinitely. At most one outstanding renewal can outlive us.
    fn bounded_call(&self, request: Request, limit: Duration) -> io::Result<Reply> {
        let home = Arc::clone(&self.home);
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .spawn(move || {
                let _ = tx.send(call(&home, &request));
            })
            .map_err(|_| io::Error::other("ipc_worker_unavailable"))?;
        rx.recv_timeout(limit)
            .map_err(|_| io::Error::other("lease_unconfirmed"))?
    }

    fn renew(&self, limit: Duration) -> io::Result<()> {
        let reply = self.bounded_call(
            Request::Renew {
                context: self.context.clone(),
            },
            limit,
        )?;
        if !matches!(reply, Reply::Renewed { .. }) {
            return Err(io::Error::other("lease_unconfirmed"));
        }
        Ok(())
    }

    fn uncertain(&self) -> io::Error {
        let _ = self.bounded_call(
            Request::Disconnect {
                context: self.context.clone(),
            },
            self.interval.min(Duration::from_secs(1)),
        );
        io::Error::other("writer_uncertain (check status and reconcile after verifying stop)")
    }

    fn stopped(&self, answer: Option<reverie_core::delivery::Completion>) -> io::Result<Reply> {
        let context = self.context.clone();
        let request = match &self.envelope {
            None => Request::Release { context },
            Some(env) => {
                let spark = env.spark_id;
                match answer {
                    Some(outcome) => Request::Feedback {
                        context,
                        spark,
                        outcome,
                    },
                    None => Request::Failed { context, spark },
                }
            }
        };
        // A receipt may already be durable even when the response was lost.
        let reply = match call(&self.home, &request) {
            Err(e) if e.kind() == io::ErrorKind::NotConnected => call(&self.home, &request),
            result => result,
        }?;
        match reply {
            Reply::Completed { generation, .. } if generation == self.context.generation => {
                Ok(reply)
            }
            _ => Err(io::Error::other("unexpected_reply")),
        }
    }

    fn supervise(
        &self,
        command: Command,
        scope: &str,
        timeout: Option<Duration>,
    ) -> io::Result<ExitStatus> {
        // Preparation and IPC may have taken a full lease interval.
        let start = Instant::now();
        self.renew(self.interval)?;
        if !home::authority(&self.home).is_ok_and(|current| current.scope == scope)
            || start.elapsed() >= self.interval * 2
        {
            self.stopped(None)?;
            return Err(io::Error::other("launch_authority_changed"));
        }
        let mut tree = match Tree::spawn(command, timeout.is_none()) {
            Ok(tree) => tree,
            Err(LaunchFailure::Uncertain) => return Err(self.uncertain()),
            Err(LaunchFailure::Stopped) => {
                self.stopped(None)?;
                return Err(io::Error::other("launch_failed"));
            }
        };
        let mut next = start + self.interval;
        let deadline = timeout.map(|t| Instant::now() + t);
        let mut lost = false;
        loop {
            match tree.poll() {
                Ok(Some(status)) if !lost && deadline.is_none_or(|d| Instant::now() < d) => {
                    return Ok(status);
                }
                Ok(Some(_)) => return Err(self.uncertain()),
                Ok(None) => (),
                Err(_) => {
                    if timeout.is_some() {
                        tree.kill();
                    }
                    return Err(self.uncertain());
                }
            }
            if !lost && Instant::now() >= next {
                next = Instant::now() + self.interval;
                let limit = deadline.map_or(self.interval, |d| {
                    self.interval
                        .min(d.saturating_duration_since(Instant::now()))
                });
                lost = self.renew(limit).is_err();
                if lost && timeout.is_none() {
                    eprintln!("reverie wrap: lease lost, waiting for interactive writer to stop");
                }
            }
            if deadline.is_some_and(|d| lost || Instant::now() >= d) {
                tree.kill();
                return Err(self.uncertain());
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    }
}

fn executable(program: Option<&Path>, workspace: &Path) -> io::Result<Command> {
    let program = program.ok_or_else(|| io::Error::other("harness_disabled"))?;
    let path = program
        .canonicalize()
        .map_err(|_| io::Error::other("invalid_executable"))?;
    if !path.is_file()
        || path.starts_with(
            workspace
                .canonicalize()
                .map_err(|_| io::Error::other("invalid_workspace"))?,
        )
    {
        return Err(io::Error::other("invalid_executable"));
    }
    #[cfg(windows)]
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    {
        return Err(io::Error::other("invalid_executable"));
    }
    let mut command = Command::new(path);
    command.current_dir(workspace).env_remove("REVERIE_HOME");
    Ok(command)
}

pub(crate) fn wrap(args: Vec<OsString>) -> io::Result<ExitCode> {
    let location = Arc::new(observer::location()?);
    let owner = home::authority(&location)?;
    let config = owner.harness()?;
    let allowed = config
        .interactive
        .as_deref()
        .ok_or_else(|| io::Error::other("harness_disabled"))?;
    let (program, args) = args
        .split_first()
        .ok_or_else(|| io::Error::other("missing_command"))?;
    // A short name selects the configured binary, never an ambient PATH lookup.
    if program != allowed.as_os_str() && Some(program.as_os_str()) != allowed.file_name() {
        return Err(io::Error::other("command_not_approved"));
    }
    let workspace = location
        .workspace(&config.workspace)
        .map_err(|_| io::Error::other("invalid_workspace"))?;
    let mut command = executable(Some(allowed), &workspace)?;
    command.args(args);
    let grant = Grant::get(
        &location,
        Request::Acquire {
            writer: Writer::Wrapped,
            scope: Some(owner.scope.clone()),
        },
    )?;
    let status = grant.supervise(command, &owner.scope, None)?;
    grant.stopped(None)?;
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return Ok(ExitCode::from((128 + signal) as u8));
        }
    }
    Ok(ExitCode::from(
        status
            .code()
            .and_then(|c| u8::try_from(c).ok())
            .unwrap_or(1),
    ))
}

pub(crate) fn codex(offer: Option<u64>) -> io::Result<()> {
    let location = Arc::new(observer::location()?);
    let owner = home::authority(&location)?;
    let config = owner.harness()?;
    let workspace = location
        .workspace(&config.workspace)
        .map_err(|_| io::Error::other("invalid_workspace"))?;
    let mut command = executable(config.codex.as_deref(), &workspace)?;
    let offer_id = match offer {
        Some(id) => id,
        // In a supervised trial the operator selects one specific offer.
        None if owner.trial().is_some() => return Err(io::Error::other("trial_requires_offer")),
        None => match call(&location, &Request::Offer)? {
            Reply::Available { offer: Some(o) } => o.offer_id,
            quiet @ Reply::Available { offer: None } => return print(&quiet),
            _ => return Err(io::Error::other("unexpected_reply")),
        },
    };
    let grant = Grant::get(
        &location,
        Request::Claim {
            writer: Writer::Codex,
            offer_id,
            scope: Some(owner.scope.clone()),
        },
    )?;
    let envelope = grant
        .envelope
        .as_deref()
        .ok_or_else(|| io::Error::other("invalid_grant"))?;
    let session = match codex::Session::prepare(&location, config, &mut command, envelope) {
        Ok(session) => session,
        Err(_) => {
            grant.stopped(None)?;
            return Err(io::Error::other("adapter_setup_failed"));
        }
    };
    let status = grant.supervise(
        command,
        &owner.scope,
        Some(Duration::from_secs(config.timeout_s)),
    )?;
    let answer = status
        .success()
        .then(|| session.answer(&location).ok())
        .flatten();
    let receipt = grant.stopped(answer)?;
    if answer.is_none() {
        return Err(io::Error::other("no_feedback"));
    }
    print(&receipt)
}
