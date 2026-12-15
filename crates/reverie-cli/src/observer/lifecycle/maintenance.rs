//! Optional maintenance for an armed observation-only database. The
//! binding fences out older executables before SQLite changes. Only a
//! sealed, explicitly disposable enrollment permits terminal erasure.
use std::io::ErrorKind;

use reverie_core::projection::revision;
use reverie_core::recovery::Policy;
use rusqlite::{Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};

use super::{
    Authority, Binding, CONTROL, Failure, Location, Result, acquire, current_time, enrollment,
    files, home, identity, store, verify_owner,
};
use store::{MAINTENANCE, RECOVERY};

const WITHDRAWN: &str = "WITHDRAWN";
const DISABLED: Failure = Failure("maintenance_disabled");
const INCOMPLETE: Failure = Failure("incomplete_migration");
const UNSAFE: Failure = Failure("unsafe_migration");
const CLOSED: Failure = Failure("study_closed");

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Plan {
    scope: String,
    retention_s: u64,
    max_decisions: usize,
    experiment: Option<(u64, usize)>,
    delete_at: Option<u64>,
}

impl Plan {
    pub(super) fn valid(&self) -> bool {
        self.scope.len() == 64
            && self.scope.bytes().all(|c| c.is_ascii_hexdigit())
            && (1..=i64::MAX as u64 / 2).contains(&self.retention_s)
            && self.max_decisions > 0
            && self.experiment.is_none_or(|(age, count)| {
                (1..=31 * reverie_core::DAY).contains(&age) && (1..=50_000).contains(&count)
            })
            && self
                .delete_at
                .is_none_or(|t| (1..=i64::MAX as u64).contains(&t))
    }

    fn seal(&self, id: &str) -> String {
        let (age, count) = self.experiment.unwrap_or_default();
        revision(&format!(
            "maintenance/v1/{id}/{}/{}/{}/{age}/{count}/{}",
            self.scope,
            self.retention_s,
            self.max_decisions,
            self.delete_at.unwrap_or(0)
        ))
    }

    fn due(&self, now: u64) -> bool {
        self.delete_at.is_some_and(|at| now >= at)
    }
}

pub(super) fn check_pin(binding: Option<&Binding>, owner: &Authority) -> Result<()> {
    if let Some(plan) = binding.and_then(|b| b.plan.as_ref())
        && owner.recovery_scope.as_ref() != Some(&plan.scope)
    {
        return Err(Failure("policy_pinned"));
    }
    Ok(())
}

fn marker(home: &Location) -> Result<Option<String>> {
    match files::read(&home.dir, WITHDRAWN.as_ref(), 64) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(_) => Err(CONTROL),
    }
}

pub(crate) fn closed(home: &Location) -> Result<bool> {
    Ok(marker(home)?.is_some())
}

// A read-only veto. In particular, a preview never initiates maintenance.
pub(crate) fn access(home: &Location) -> Result<()> {
    if closed(home)? {
        return Err(CLOSED);
    }
    if let Some(plan) = enrollment(home)?.and_then(|b| b.plan)
        && plan.due(current_time()?)
    {
        return Err(Failure("cleanup_due"));
    }
    Ok(())
}

fn close(home: &Location, seal: &str) -> Result<()> {
    if marker(home)?.is_none() {
        files::create_new(&home.dir, WITHDRAWN.as_ref(), seal.as_bytes()).map_err(|_| CONTROL)?;
    }
    if marker(home)?.as_deref() != Some(seal) {
        return Err(CONTROL);
    }
    home.sync_home().map_err(|_| CONTROL)
}

pub(super) fn withdraw(home: &Location) -> Result<()> {
    // Independent of the database, consent file and the worker lease.
    // Never wait for SQLite while holding the commit gate here.
    let _guard = home.control_lock().map_err(|_| CONTROL)?;
    let binding = enrollment(home)?.ok_or(DISABLED)?;
    let plan = binding.plan.ok_or(DISABLED)?;
    if plan.delete_at.is_none() {
        return Err(Failure("not_disposable"));
    }
    close(home, &plan.seal(&binding.id))
}

fn database(home: &Location) -> Result<Connection> {
    let path = home
        .maintenance_database()
        .map_err(|_| CONTROL)?
        .ok_or(store::UNAVAILABLE)?;
    store::open(&path, true)
}

fn validate(home: &Location, db: &Connection, binding: &Binding) -> Result<()> {
    store::schema(db, false)?;
    let version = store::version(db)?;
    // Never let a trigger, cascade or mismatched feature version change
    // what our fixed list of DELETE statements affects.
    let suspect: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema
            WHERE type='trigger' OR name IN ('coordinator','trial_events'))
            OR EXISTS(SELECT 1 FROM sqlite_schema s, pragma_foreign_key_list(s.name) WHERE s.type='table')
            OR (EXISTS(SELECT 1 FROM sqlite_schema WHERE name='feed_origins') != (?1>=3))
            OR (EXISTS(SELECT 1 FROM sqlite_schema WHERE name='somatic_readings') != (?1>=5))
            OR (EXISTS(SELECT 1 FROM sqlite_schema WHERE name='experiment_polls') != (?1>=7))
            OR (EXISTS(SELECT 1 FROM sqlite_schema WHERE name='maintenance') != ?2)",
        (version, store::raw_version(db)? & MAINTENANCE != 0),
        |r| r.get(0),
    )?;
    if store::raw_version(db)? & RECOVERY == 0
        || store::coordinated(db)?
        || identity(home, db)? != binding.id
        || suspect
    {
        return Err(UNSAFE);
    }
    Ok(())
}

fn sealed(db: &Connection, binding: &Binding) -> Result<bool> {
    let plan = binding.plan.as_ref().ok_or(INCOMPLETE)?;
    let (seal, cleared, scope): (String, bool, Option<String>) = db.query_row(
        "SELECT seal,cleared,recovery.scope FROM maintenance JOIN recovery USING(singleton) WHERE singleton=1",
        [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))
    )?;
    if seal != plan.seal(&binding.id) || scope.as_ref() != Some(&plan.scope) {
        return Err(CONTROL);
    }
    Ok(cleared)
}

pub(super) fn verify(db: &Connection, binding: Option<&Binding>) -> Result<()> {
    let upgraded = store::raw_version(db)? & MAINTENANCE != 0;
    if upgraded != binding.is_some_and(|b| b.plan.is_some()) {
        return Err(INCOMPLETE);
    }
    if upgraded && sealed(db, binding.ok_or(CONTROL)?)? {
        return Err(CLOSED);
    }
    Ok(())
}

pub(crate) fn check_read(home: &Location, db: &Connection) -> Result<()> {
    if store::raw_version(db)? & MAINTENANCE != 0 {
        let binding = enrollment(home)?.ok_or(CONTROL)?;
        validate(home, db, &binding)?;
        verify(db, Some(&binding))?;
        access(home)?;
    }
    Ok(())
}

pub(super) fn health(
    home: &Location,
    binding: &Binding,
    now: u64,
) -> Result<Option<(&'static str, Option<u64>)>> {
    let Some(plan) = &binding.plan else {
        return Ok(None);
    };
    let due = closed(home)? || plan.due(now);
    let path = home.maintenance_database().map_err(|_| CONTROL)?;
    let cleared = if let Some(path) = path {
        let db = store::open(&path, false)?;
        validate(home, &db, binding)?;
        if store::raw_version(&db)? & MAINTENANCE == 0 {
            return Err(INCOMPLETE);
        }
        sealed(&db, binding)?
    } else {
        false
    };
    let state = if cleared {
        "cleared"
    } else if due {
        "cleanup_due"
    } else {
        "active"
    };
    Ok(Some((state, plan.delete_at)))
}

pub(super) fn migrate(
    home: &Location,
    delete_at: Option<u64>,
    rollback: bool,
) -> std::io::Result<()> {
    let _worker = acquire(home)?;
    let _guard = home.control_lock().map_err(|_| CONTROL)?;
    change(home, delete_at, rollback)?;
    if !rollback {
        sweep(home)?;
    }
    Ok(())
}

fn change(home: &Location, delete_at: Option<u64>, rollback: bool) -> Result<()> {
    let mut binding = enrollment(home)?.ok_or(Failure("not_armed"))?;
    let mut db = database(home)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    validate(home, &tx, &binding)?;
    if tx.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0))? != "ok" {
        return Err(store::CORRUPT);
    }
    store::load(&tx)?;
    let version = store::raw_version(&tx)?;
    let upgraded = version & MAINTENANCE != 0;
    let ledger = super::Ledger::load(&tx)?;
    binding.failure(ledger.committed)?;
    if rollback {
        let plan = binding.plan.as_ref().ok_or(DISABLED)?;
        if plan.delete_at.is_some() || marker(home)?.is_some() {
            return Err(Failure("unsafe_downgrade"));
        }
        if upgraded {
            verify(&tx, Some(&binding))?;
            prune(&tx, plan, current_time()?)?;
            tx.execute_batch("DROP TABLE maintenance")?;
            tx.pragma_update(None, "user_version", version & !MAINTENANCE)?;
            store::load(&tx)?;
        }
        // Preserve retained history, labels, failures, debits and stops.
        // A crash between these writes leaves the old executable fenced.
        #[cfg(test)]
        super::tests::checkpoint("rollback_before");
        tx.commit()?;
        #[cfg(test)]
        super::tests::checkpoint("rollback_after");
        binding.plan = None;
        binding.publish(home)?;
        return Ok(());
    }
    if let Some(plan) = &binding.plan {
        if plan.delete_at != delete_at || ledger.scope.as_ref() != Some(&plan.scope) {
            return Err(Failure("policy_pinned"));
        }
        if upgraded {
            verify(&tx, Some(&binding))?;
            return Ok(());
        }
    } else {
        if upgraded || marker(home)?.is_some() {
            return Err(INCOMPLETE);
        }
        let owner = home::authority(home).map_err(|_| Failure("invalid_authority"))?;
        let scope = owner
            .recovery_scope
            .clone()
            .ok_or(Failure("recovery_disabled"))?;
        if ledger.scope.as_ref() != Some(&scope) {
            return Err(Failure("authority_changed"));
        }
        if let Some(at) = delete_at {
            let Policy::Bounded { end_at, .. } = owner.recovery() else {
                return Err(Failure("bounded_study_required"));
            };
            if owner.experiment().is_none()
                || at < end_at
                || at > i64::MAX as u64
                || at <= current_time()?
            {
                return Err(Failure("invalid_deletion_deadline"));
            }
        }
        verify_owner(home, &owner)?;
        binding.plan = Some(Plan {
            scope,
            retention_s: owner.limits().retention_s,
            max_decisions: owner.limits().max_decisions,
            experiment: owner.experiment().map(|p| (p.retention_s, p.max_polls)),
            delete_at,
        });
    }
    let plan = binding.plan.as_ref().ok_or(CONTROL)?;
    tx.execute_batch(
        "CREATE TABLE maintenance (
        singleton INTEGER PRIMARY KEY CHECK(singleton=1),
        seal TEXT NOT NULL, cleared INTEGER NOT NULL CHECK(cleared IN (0,1)), last_clock TEXT
    ) STRICT;",
    )?;
    tx.execute(
        "INSERT INTO maintenance VALUES(1,?,0,NULL)",
        [plan.seal(&binding.id)],
    )?;
    tx.pragma_update(None, "user_version", version | MAINTENANCE)?;
    adopt_limits(&tx, plan)?;
    binding.publish(home)?;
    #[cfg(test)]
    super::tests::checkpoint("upgrade_before");
    tx.commit()?;
    #[cfg(test)]
    super::tests::checkpoint("upgrade_after");
    Ok(())
}

// An arm can precede the first scan under a tighter policy. Bound earlier
// rows in the migration itself without restarting their age.
fn adopt_limits(db: &Connection, plan: &Plan) -> Result<()> {
    let version = store::version(db)?;
    for (level, table, start) in [
        (1, "origins", "first_seen"),
        (1, "evidence", "at"),
        (3, "feed_origins", "at"),
        (5, "somatic_readings", "at"),
    ] {
        if version >= level {
            db.execute(
                &format!("UPDATE {table} SET expires={start}+?1 WHERE expires>{start}+?1"),
                [plan.retention_s],
            )?;
        }
    }
    db.execute(
        "DELETE FROM decisions WHERE sequence IN
         (SELECT sequence FROM decisions ORDER BY sequence DESC LIMIT -1 OFFSET ?)",
        [plan.max_decisions],
    )?;
    if version >= 7 {
        if let Some((age, count)) = plan.experiment {
            db.execute(
                "UPDATE experiment_polls SET expires=at+?1 WHERE expires>at+?1",
                [age],
            )?;
            db.execute(
                "DELETE FROM experiment_polls WHERE sequence IN
                 (SELECT sequence FROM experiment_polls ORDER BY sequence DESC LIMIT -1 OFFSET ?)",
                [count],
            )?;
        } else {
            db.execute("DELETE FROM experiment_polls", [])?;
        }
    }
    Ok(())
}

pub(crate) struct Outcome {
    pub cleared: bool,
    pub removed: usize,
    pub next: Option<u64>,
}

pub(crate) fn before_start(home: &Location) -> Result<()> {
    sweep(home)?;
    access(home)
}

// The managed worker must still charge transient storage failures against
// M8b's retry limit. Defer those to attempt(), which retries maintenance
// before opening any source. Administrative operations never defer.
pub(crate) fn schedule(home: &Location) -> Result<Option<u64>> {
    match sweep(home) {
        Ok(outcome) => Ok(outcome.and_then(|s| s.next)),
        Err(store::BUSY | store::UNAVAILABLE) => {
            access(home)?;
            Ok(enrollment(home)?
                .and_then(|b| b.plan)
                .and_then(|p| p.delete_at))
        }
        Err(e) => Err(e),
    }
}

pub(crate) fn sweep(home: &Location) -> Result<Option<Outcome>> {
    let Some(binding) = enrollment(home)? else {
        return Ok(None);
    };
    let Some(plan) = &binding.plan else {
        return Ok(None);
    };
    let mut db = database(home)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    validate(home, &tx, &binding)?;
    if store::raw_version(&tx)? & MAINTENANCE == 0 {
        return Err(INCOMPLETE);
    }
    let cleared = sealed(&tx, &binding)?;
    let now = current_time()?;
    let seal = plan.seal(&binding.id);
    let withdrawn = marker(home)?;
    if withdrawn.as_ref().is_some_and(|m| m != &seal) {
        return Err(CONTROL);
    }
    let result = if cleared || plan.due(now) || withdrawn.is_some() {
        if plan.delete_at.is_none() {
            return Err(CONTROL);
        }
        close(home, &seal)?;
        let removed = if cleared { 0 } else { erase(&tx)? };
        Outcome {
            cleared: true,
            removed,
            next: None,
        }
    } else {
        prune(&tx, plan, now)?
    };
    #[cfg(test)]
    super::tests::checkpoint("cleanup_before");
    tx.commit()?;
    #[cfg(test)]
    super::tests::checkpoint("cleanup_after");
    Ok(Some(result))
}

// Only the enumerated, local observation rows. Do not follow source paths,
// traverse the home, drop the ledger or reset a monotonic review sequence.
fn erase(db: &Connection) -> Result<usize> {
    let version = store::version(db)?;
    let mut count = 0;
    for (level, table) in [
        (1, "origins"),
        (1, "evidence"),
        (1, "activations"),
        (1, "decisions"),
        (3, "feed_origins"),
        (5, "somatic_readings"),
        (7, "experiment_polls"),
    ] {
        if version >= level {
            count += db.execute(&format!("DELETE FROM {table}"), [])?;
        }
    }
    db.execute("UPDATE meta SET scope='',roots='',suppress_until=0", [])?;
    if version >= 3 {
        db.execute("UPDATE meta SET feeds=''", [])?;
    }
    db.execute("UPDATE maintenance SET cleared=1,last_clock=NULL", [])?;
    Ok(count)
}

fn prune(db: &Connection, plan: &Plan, now: u64) -> Result<Outcome> {
    let version = store::version(db)?;
    let mut next = plan.delete_at;
    let mut expiry = |sql| -> Result<()> {
        if let Some(at) = db.query_row(sql, [], |r| r.get::<_, Option<u64>>(0))? {
            next = Some(next.map_or(at, |n| n.min(at)));
        }
        Ok(())
    };
    let mut removed = 0;
    if version >= 7 {
        removed += db.execute("DELETE FROM experiment_polls WHERE expires<=?", [now])?;
        expiry("SELECT min(expires) FROM experiment_polls")?;
    }
    let mut stale = db.execute("DELETE FROM evidence WHERE expires<=?", [now])?;
    if version >= 5 {
        stale += db.execute("DELETE FROM somatic_readings WHERE expires<=?", [now])?;
        expiry("SELECT min(expires) FROM somatic_readings")?;
    }
    if version >= 3 {
        db.execute(
            "UPDATE feed_origins SET serial=0,at=0,expires=0 WHERE serial>0 AND expires<=?",
            [now],
        )?;
        expiry("SELECT min(expires) FROM feed_origins WHERE serial>0")?;
    }
    // Retain replay tombstones for continuously present fragments.
    removed += db.execute("DELETE FROM origins WHERE present=0 AND expires<=?", [now])?;
    db.execute("UPDATE origins SET serial=0,first_seen=0,expires=0,sampled=0 WHERE serial>0 AND expires<=?", [now])?;
    expiry("SELECT min(expires) FROM origins WHERE serial>0")?;
    expiry("SELECT min(expires) FROM evidence")?;
    // A full gap can age out every summary. Keep only clock continuity
    // for replay, never a decision, rating or trace.
    let cutoff = now as i64 - plan.retention_s as i64;
    db.execute(
        "UPDATE maintenance SET last_clock=(
        SELECT json_extract(summary,'$.clock') FROM decisions ORDER BY sequence DESC LIMIT 1)
        WHERE (SELECT max(at) FROM decisions)<=?",
        [cutoff],
    )?;
    removed += db.execute("DELETE FROM decisions WHERE at<=?", [cutoff])?;
    if stale > 0
        || !db.query_row("SELECT EXISTS(SELECT 1 FROM decisions)", [], |r| {
            r.get::<_, bool>(0)
        })?
    {
        removed += db.execute("DELETE FROM activations", [])?;
        db.execute("UPDATE meta SET scope='' WHERE scope!=''", [])?;
    }
    if let Some(at) = db.query_row("SELECT min(at) FROM decisions", [], |r| {
        r.get::<_, Option<u64>>(0)
    })? {
        let due = at.saturating_add(plan.retention_s);
        next = Some(next.map_or(due, |n| n.min(due)));
    }
    Ok(Outcome {
        cleared: false,
        removed: removed + stale,
        next,
    })
}
