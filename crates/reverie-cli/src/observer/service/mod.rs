//! An installation is separate from observation consent and from the
//! supervisor's crash budget. Only the owner commands change registration.
mod native;
mod supervisor;

use std::fs::{File, TryLockError};
use std::io::{self, ErrorKind};
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::Subcommand;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::{acquire, lifecycle, location};
use crate::files::{self, Location};
use native::{Action, Native};
use supervisor::{Run, State};

const RECEIPT: &str = "service.json";
const RUN: &str = "service-run.json";
const LOCK: &str = "service.lock";
const LIMIT: usize = 32768;

#[derive(Subcommand)]
pub(crate) enum Service {
    /// Register and start the armed observer, or re-enable it after review.
    Install,
    /// Inspect local permission, native registration and supervisor state.
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Withdraw service permission and disable automatic starts.
    Disable,
    /// Remove this home's service, preserving history and stop requests.
    Remove,
    #[command(hide = true)]
    Run { id: String },
    #[command(hide = true)]
    Worker { ticket: String },
}

fn invalid() -> io::Error {
    io::Error::other("invalid_service_state")
}

fn nonce() -> io::Result<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|_| invalid())?;
    Ok(format!("{:032x}", u128::from_be_bytes(bytes)))
}

fn read<T: DeserializeOwned>(home: &Location, name: &str) -> io::Result<Option<T>> {
    match files::read(&home.dir, name.as_ref(), LIMIT) {
        Ok(data) => serde_json::from_str(&data).map(Some).map_err(|_| invalid()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(_) => Err(invalid()),
    }
}

fn save(home: &Location, name: &str, value: &impl Serialize) -> io::Result<()> {
    let data = serde_json::to_vec(value).map_err(|_| invalid())?;
    if data.len() > LIMIT {
        return Err(invalid());
    }
    files::export(&home.dir, name, Some(&data))
        .and_then(|()| home.sync_home())
        .map_err(|_| invalid())
}

fn lock(home: &Location, name: &str) -> io::Result<File> {
    let file = home
        .lease(name, true)
        .map_err(|_| invalid())?
        .ok_or_else(invalid)?;
    file.try_lock()
        .map_err(|_| io::Error::other("service_busy"))?;
    Ok(file)
}

fn active(home: &Location) -> io::Result<bool> {
    let Some(file) = home.lease(LOCK, false).map_err(|_| invalid())? else {
        return Ok(false);
    };
    match file.try_lock_shared() {
        Ok(()) => Ok(false),
        Err(TryLockError::WouldBlock) => Ok(true),
        Err(_) => Err(invalid()),
    }
}

fn path_text(path: &Path) -> io::Result<String> {
    let text = path.to_str().ok_or_else(invalid)?;
    #[cfg(windows)]
    let text = text.strip_prefix(r"\\?\").unwrap_or(text);
    if !Path::new(text).is_absolute() || text.chars().any(char::is_control) {
        return Err(io::Error::other("unsupported_service_path"));
    }
    Ok(text.to_owned())
}

fn executable() -> io::Result<String> {
    path_text(&std::env::current_exe().map_err(|_| invalid())?)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Job {
    id: String,
    exe: String,
    home: String,
    #[cfg(unix)]
    directory: String,
    // None is a durable veto, including during a failed native operation.
    approval: Option<String>,
}

impl Job {
    fn load(home: &Location) -> io::Result<Option<Self>> {
        let Some(job) = read::<Self>(home, RECEIPT)? else {
            return Ok(None);
        };
        if job.id.len() != 32
            || !job.id.bytes().all(|b| b.is_ascii_hexdigit())
            || job.home != path_text(home.path())?
            || job.exe != path_text(Path::new(&job.exe))?
            || job
                .approval
                .as_ref()
                .is_some_and(|s| s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(invalid());
        }
        Ok(Some(job))
    }

    fn revoke(&mut self, home: &Location) -> io::Result<()> {
        let _guard = home.control_lock().map_err(|_| invalid())?;
        self.approval = None;
        save(home, RECEIPT, self)
    }
}

pub(super) fn matches_scope(home: &Location, scope: &str) -> bool {
    Job::load(home).is_ok_and(|job| job.is_some_and(|job| job.approval.as_deref() == Some(scope)))
}

// Ordinary daemons don't depend on the service files. A service worker must
// still belong to the live supervisor, including at the poll commit gate.
pub(super) fn authorized(home: &Location) -> bool {
    let Some(ticket) = &home.service_ticket else {
        return true;
    };
    active(home).unwrap_or(false)
        && Job::load(home).is_ok_and(|job| job.is_some_and(|j| j.approval.is_some()))
        && Run::load(home).is_ok_and(|run| run.state == State::Observing && run.ticket == *ticket)
}

fn install(home: &Location, existing: Option<Job>) -> io::Result<()> {
    let exe = executable()?;
    let mut job = match existing {
        Some(j) if j.exe != exe => return Err(io::Error::other("remove_previous_service_first")),
        Some(j) => j,
        None => Job {
            id: nonce()?,
            exe,
            home: path_text(home.path())?,
            #[cfg(unix)]
            directory: native::directory()?,
            approval: None,
        },
    };
    {
        let _worker = acquire(home)?;
        let _supervisor = lock(home, LOCK)?;
        let scope = lifecycle::check_install(home)?;
        native::session()?;
        native::apply(&job, Action::Status)?;
        // Never block a durable stop on a call to a session manager.
        let _control = home.control_lock().map_err(|_| invalid())?;
        lifecycle::permitted(home)?;
        job.approval = Some(scope);
        save(home, RUN, &Run::ready())?;
        save(home, RECEIPT, &job)?;
    }
    if let Err(e) = native::apply(&job, Action::Install) {
        job.revoke(home)?;
        return Err(e);
    }
    Ok(())
}

fn withdraw(home: &Location, mut job: Job, remove: bool) -> io::Result<()> {
    job.revoke(home)?;
    // Let a managed worker finish a read and release its locks normally.
    // A timeout leaves the veto in place and permits a later retry.
    let start = Instant::now();
    while active(home)? {
        if start.elapsed() >= Duration::from_secs(8) {
            return Err(io::Error::other("service_stopping"));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _supervisor = lock(home, LOCK)?;
    native::apply(
        &job,
        if remove {
            Action::Remove
        } else {
            Action::Disable
        },
    )?;
    if remove {
        for name in [RUN, RECEIPT] {
            files::export(&home.dir, name, None).map_err(|_| invalid())?;
        }
        home.sync_home().map_err(|_| invalid())?;
    }
    Ok(())
}

#[derive(Serialize)]
struct Status {
    manager: &'static str,
    registered: bool,
    enabled: bool,
    native: Native,
    supervisor_running: bool,
    last_state: Option<State>,
    crashes: u8,
}

fn status(home: &Location, job: Option<Job>, json: bool) -> io::Result<()> {
    let run = job.as_ref().map(|_| Run::load(home)).transpose()?;
    let s = Status {
        manager: native::manager(),
        registered: job.is_some(),
        enabled: job.as_ref().is_some_and(|j| j.approval.is_some()),
        native: match job {
            Some(ref job) => native::apply(job, Action::Status).unwrap_or_else(|e| {
                if e.kind() == ErrorKind::AlreadyExists {
                    Native::Conflict
                } else {
                    Native::Unavailable
                }
            }),
            None => Native::Missing,
        },
        supervisor_running: active(home)?,
        last_state: run.as_ref().map(|r| r.state),
        crashes: run.map_or(0, |r| r.crashes),
    };
    if json {
        println!("{}", serde_json::to_string(&s)?);
    } else {
        let data = serde_json::to_value(&s)?;
        println!(
            "manager={} registered={} enabled={} native={} supervisor_running={} last_state={} crashes={}",
            s.manager,
            s.registered,
            s.enabled,
            data["native"].as_str().unwrap(),
            s.supervisor_running,
            data["last_state"].as_str().unwrap_or("none"),
            s.crashes
        );
    }
    Ok(())
}

impl Service {
    pub fn run(self) -> io::Result<ExitCode> {
        match self {
            Self::Run { id } => supervisor::run(&id)?,
            Self::Worker { ticket } => return Ok(supervisor::worker(ticket)),
            Self::Status { json } => {
                let home = location()?;
                status(&home, Job::load(&home)?, json)?;
            }
            command => {
                let home = location()?;
                let _admin = lock(&home, "service-admin.lock")?;
                let job = Job::load(&home)?;
                match command {
                    Self::Install => {
                        install(&home, job)?;
                        println!("service_start_requested");
                    }
                    Self::Disable | Self::Remove => {
                        let remove = matches!(command, Self::Remove);
                        if let Some(job) = job {
                            withdraw(&home, job, remove)?;
                        }
                        println!(
                            "{}",
                            if remove {
                                "service_removed"
                            } else {
                                "service_disabled"
                            }
                        );
                    }
                    _ => unreachable!(),
                }
            }
        }
        Ok(ExitCode::SUCCESS)
    }
}
