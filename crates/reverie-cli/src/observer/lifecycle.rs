//! One owner-selected recovery policy per home. STOPPED is independent of
//! SQLite. A poll debit, in contrast, must be in the snapshot transaction.
mod health;
pub(crate) mod maintenance;
mod retry;
#[cfg(test)]
pub(super) mod tests;
pub(crate) use health::health;
use retry::{Binding, enrollment};
pub(super) use retry::{Wait, attempt};

use std::fs::File;
use std::io::{self, ErrorKind};

use clap::Subcommand;
use rusqlite::{Connection, TransactionBehavior, params};

use super::store::{self, Failure, INVALID, Result};
use super::{acquire, delivery, location, wall};
use crate::files::{self, Location};
use crate::home::{self, Authority};

const STOP: &str = "STOPPED";
const REQUEST: &str = "reverie lifecycle stop v1\n";
const ID: &str = "recovery.id";
const CONTROL: Failure = Failure("invalid_lifecycle_control");

#[derive(Subcommand)]
pub(crate) enum Lifecycle {
    /// Check the ledger, approve settings and clear a CLI stop or failure while idle.
    Arm,
    /// Persist a daemon stop request, including while the worker is offline.
    Stop,
    /// Pin the armed observation policy and enable offline retention.
    Upgrade {
        /// Mark this whole observation history disposable at this Unix second.
        #[arg(long)]
        delete_at: Option<u64>,
    },
    /// Return a non-disposable home to the previous recovery schema.
    Rollback,
    /// Prune expired rows and finish any due disposal without scanning.
    Cleanup,
    /// Permanently stop and clear a previously marked disposable study.
    Withdraw,
}

impl Lifecycle {
    pub fn run(self) -> io::Result<()> {
        let home = location()?;
        match self {
            Self::Upgrade { delete_at } => {
                maintenance::migrate(&home, delete_at, false)?;
                println!("maintenance_enabled");
            }
            Self::Rollback => {
                maintenance::migrate(&home, None, true)?;
                println!("maintenance_rolled_back");
            }
            Self::Cleanup | Self::Withdraw => {
                if matches!(self, Self::Withdraw) {
                    maintenance::withdraw(&home)?;
                }
                let result = maintenance::sweep(&home)?.ok_or(Failure("maintenance_disabled"))?;
                println!(
                    "cleanup_complete cleared={} rows_removed={}",
                    result.cleared, result.removed
                );
            }
            Self::Stop => {
                let _control = home.control_lock().map_err(|_| CONTROL)?;
                if !stopped(&home)?
                    && !files::create_new(&home.dir, STOP.as_ref(), REQUEST.as_bytes())
                        .map_err(|_| CONTROL)?
                {
                    return Err(CONTROL.into());
                }
                home.sync_home().map_err(|_| CONTROL)?;
                println!("stop_requested");
            }
            Self::Arm => {
                let _worker = acquire(&home)?;
                maintenance::before_start(&home)?;
                let _control = home.control_lock().map_err(|_| CONTROL)?;
                let owner = home::authority(&home)?;
                let clear = stopped(&home)?;
                if clear
                    && files::read(&home.dir, STOP.as_ref(), REQUEST.len()).map_err(|_| CONTROL)?
                        != REQUEST
                {
                    return Err(CONTROL.into());
                }
                arm(&home, &owner)?;
                if clear {
                    home.dir.remove_file(STOP).map_err(|_| CONTROL)?;
                    home.sync_home().map_err(|_| CONTROL)?;
                }
                println!("armed policy={}", owner.recovery().mode());
            }
        }
        Ok(())
    }
}

pub(super) fn stopped(home: &Location) -> Result<bool> {
    match home.dir.symlink_metadata(STOP) {
        Ok(_) => Ok(true), // Even a malformed entry vetoes a start.
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(_) => Err(CONTROL),
    }
}

pub(super) fn permitted(home: &Location) -> Result<()> {
    maintenance::access(home)?;
    if stopped(home)? {
        return Err(Failure("stop_requested"));
    }
    if !super::service::authorized(home) {
        return Err(Failure("service_disabled"));
    }
    Ok(())
}

// Registration pins the approved policy and this enrollment. Changing
// either requires an explicit reinstall, even after another successful arm.
pub(super) fn service_scope(home: &Location, owner: &Authority) -> Result<String> {
    let scope = owner
        .recovery_scope
        .as_ref()
        .ok_or(Failure("recovery_disabled"))?;
    let binding = enrollment(home)?.ok_or(Failure("not_armed"))?;
    Ok(reverie_core::projection::revision(&format!(
        "service/v1/{scope}/{}",
        binding.id
    )))
}

pub(super) fn check_install(home: &Location) -> io::Result<String> {
    maintenance::before_start(home)?;
    permitted(home)?;
    let owner = home::authority(home)?;
    let scope = service_scope(home, &owner)?;
    let binding = enrollment(home)?.ok_or(CONTROL)?;
    let ledger = open_ledger(home, &owner, Some(&binding))?;
    let now = current_time()?;
    if owner.recovery().remaining(ledger.committed) == Some(0) {
        return Err(Failure("poll_limit").into());
    }
    match ledger.check(&owner, now) {
        Err(Failure("before_window")) => (),
        other => other?,
    }
    if let Some(run) = binding.failure(ledger.committed)? {
        run.wait(now).map_err(io::Error::other)?;
    }
    Ok(scope)
}

pub(super) fn commit_guard(home: &Location) -> Result<File> {
    let guard = home.control_lock().map_err(|_| CONTROL)?;
    permitted(home)?;
    Ok(guard)
}

fn identity(home: &Location, db: &Connection) -> Result<String> {
    let salt: [u8; 32] =
        db.query_row("SELECT salt FROM meta WHERE singleton=1", [], |r| r.get(0))?;
    Ok(home.recovery_id(&salt))
}

fn arm(home: &Location, owner: &Authority) -> Result<()> {
    let id = enrollment(home)?;
    let managed = owner.recovery().managed();
    let Some(path) = home
        .database(managed && id.is_none())
        .map_err(|_| INVALID)?
    else {
        return if id.is_some() { Err(INVALID) } else { Ok(()) };
    };
    let mut db = store::open(&path, true)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if !managed
        && id.is_none()
        && tx.query_row("PRAGMA page_count", [], |r| r.get::<_, u64>(0))? == 0
    {
        // Interrupted first scan of a manual home. No ledger to update.
        return Ok(());
    }
    store::schema(&tx, managed && id.is_none())?;
    let version = store::raw_version(&tx)?;
    maintenance::verify(&tx, id.as_ref())?;
    maintenance::check_pin(id.as_ref(), owner)?;
    let enrolled = version & store::RECOVERY != 0;
    if !managed && !enrolled && id.is_none() {
        return Ok(());
    }
    let expected = identity(home, &tx)?;
    if id.as_ref().is_some_and(|s| !enrolled || s.id != expected) {
        return Err(CONTROL);
    }
    // Re-arming is the owner's explicit retry reset. Check the existing
    // database before clearing a failure. Never print integrity diagnostics.
    if tx.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0))? != "ok" {
        return Err(store::CORRUPT);
    }
    store::load(&tx)?;
    if managed && delivery::view(&tx, owner, current_time()?)?.is_some_and(|v| v.writer.is_some()) {
        return Err(Failure("writer_unresolved"));
    }
    if !enrolled {
        tx.execute_batch(
            "CREATE TABLE recovery (
                singleton INTEGER PRIMARY KEY CHECK(singleton=1),
                scope TEXT,
                committed INTEGER NOT NULL CHECK(committed>=0),
                last_wall INTEGER NOT NULL CHECK(last_wall>=0)
            ) STRICT;
            INSERT INTO recovery VALUES(1,NULL,0,0);",
        )?;
        tx.pragma_update(None, "user_version", version | store::RECOVERY)?;
    }
    let ledger = Ledger::load(&tx)?;
    if let Some(binding) = &id {
        binding.failure(ledger.committed)?;
    }
    verify_owner(home, owner)?;
    let now = current_time()?;
    // A future window can be armed in advance. Re-arming never gives
    // back committed slots or moves the recorded clock backwards.
    match owner
        .recovery()
        .check(now, ledger.last_wall, ledger.committed)
    {
        Ok(()) | Err("before_window") => (),
        Err(reason) => return Err(Failure(reason)),
    }
    tx.execute(
        "UPDATE recovery SET scope=?,last_wall=max(last_wall,?) WHERE singleton=1",
        params![owner.recovery_scope, now],
    )?;
    tx.commit()?;
    // Publish the identity last. If interrupted here, automatic admission
    // fails closed. An explicit arm can finish publishing the same ledger.
    if let Some(mut binding) = id {
        binding.reset(home)?;
    } else {
        if enrollment(home)?.is_some() {
            return Err(CONTROL);
        }
        retry::publish(home, expected.as_bytes())?;
    }
    Ok(())
}

#[derive(Default)]
pub(super) struct Ledger {
    scope: Option<String>,
    committed: u64,
    last_wall: u64,
}

impl Ledger {
    pub(super) fn check_source(&self, home: &Location, owner: &Authority) -> Result<()> {
        // A preceding read or SQLite lock wait may have crossed a deadline.
        if owner.recovery().managed() {
            verify_owner(home, owner)?;
        }
        self.check(owner, current_time()?)?;
        permitted(home)
    }

    fn load(db: &Connection) -> Result<Self> {
        Ok(db.query_row(
            "SELECT scope,committed,last_wall FROM recovery WHERE singleton=1",
            [],
            |row| {
                Ok(Self {
                    scope: row.get(0)?,
                    committed: row.get(1)?,
                    last_wall: row.get(2)?,
                })
            },
        )?)
    }

    fn check(&self, owner: &Authority, now: u64) -> Result<()> {
        if self.scope != owner.recovery_scope {
            return Err(Failure(if self.scope.is_none() {
                "not_armed"
            } else {
                "authority_changed"
            }));
        }
        owner
            .recovery()
            .check(now, self.last_wall, self.committed)
            .map_err(Failure)
    }
}

fn inspect(home: &Location, db: &Connection, id: Option<&Binding>) -> Result<Ledger> {
    maintenance::verify(db, id)?;
    if store::raw_version(db)? & store::RECOVERY == 0 {
        return if id.is_some() {
            Err(CONTROL)
        } else {
            Ok(Ledger::default())
        };
    }
    if id.map(|b| &b.id) != Some(&identity(home, db)?) {
        return Err(CONTROL);
    }
    Ledger::load(db)
}

// Before any notes, feed or sensor reads. Manual and automatic starts use
// the same ledger. A missing enrolled database must never become a new one.
pub(super) fn preflight(home: &Location, owner: &Authority) -> Result<Ledger> {
    permitted(home)?;
    let ledger = open_ledger(home, owner, enrollment(home)?.as_ref())?;
    ledger.check_source(home, owner)?;
    Ok(ledger)
}

fn open_ledger(home: &Location, owner: &Authority, id: Option<&Binding>) -> Result<Ledger> {
    let path = home.database(false).map_err(|_| INVALID)?;
    let Some(path) = path else {
        if id.is_some() {
            return Err(store::UNAVAILABLE);
        }
        return Ok(Ledger::default());
    };
    // Allow SQLite to recover a hot rollback journal on a daemon start.
    let db = store::open(&path, true)?;
    if id.is_none() && db.query_row("PRAGMA page_count", [], |r| r.get::<_, u64>(0))? == 0 {
        return Ok(Ledger::default());
    }
    store::schema(&db, false)?;
    let ledger = inspect(home, &db, id)?;
    if owner.recovery().managed()
        && delivery::view(&db, owner, current_time()?)?.is_some_and(|v| v.writer.is_some())
    {
        return Err(Failure("writer_unresolved"));
    }
    Ok(ledger)
}

fn current_time() -> Result<u64> {
    wall().map_err(|_| Failure("invalid_clock"))
}

pub(super) fn current(home: &Location, db: &Connection) -> Result<Ledger> {
    inspect(home, db, enrollment(home)?.as_ref())
}

fn verify_owner(home: &Location, owner: &Authority) -> Result<()> {
    if home.service_ticket.is_some()
        && !super::service::matches_scope(home, &service_scope(home, owner)?)
    {
        return Err(Failure("authority_changed"));
    }
    let current = home::authority(home).map_err(|_| Failure("authority_changed"))?;
    if current.scope != owner.scope || current.recovery_scope != owner.recovery_scope {
        return Err(Failure("authority_changed"));
    }
    Ok(())
}

pub(super) fn record(home: &Location, db: &Connection, owner: &Authority) -> Result<bool> {
    let policy = owner.recovery();
    if !policy.managed() {
        return Ok(false);
    }
    verify_owner(home, owner)?;
    let binding = enrollment(home)?.ok_or(CONTROL)?;
    let ledger = inspect(home, db, Some(&binding))?;
    if !binding.started_at(ledger.committed) {
        return Err(CONTROL);
    }
    let now = current_time()?;
    ledger.check(owner, now)?;
    if db.execute(
        "UPDATE recovery SET committed=committed+1,last_wall=max(last_wall,?) WHERE singleton=1",
        [now],
    )? != 1
    {
        return Err(INVALID);
    }
    Ok(policy.remaining(ledger.committed + 1) == Some(0))
}
