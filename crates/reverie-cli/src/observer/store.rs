//! One committed snapshot, private replay metadata and a bounded decision log.
//! No source bytes, card bodies or paths enter SQLite.
use std::collections::BTreeMap;
use std::io;
use std::path::Path;
use std::time::Duration;

use reverie_core::Channel;
use reverie_core::delivery::Frame;
use reverie_core::projection::Error;
use reverie_core::projection::history::{
    Caps, Cycle, Fingerprint, History, Origin, Reading, Summary, Trace,
};
use reverie_core::projection::somatic::Sample;
use reverie_core::projection::sources::{MAX_IDENTITIES, Occurrence};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};

use super::experiment::{self, Session};
use super::lifecycle;
use super::shadow::IssueSample;
use crate::files::Location;
use crate::home::{self, Authority};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Failure(pub(super) &'static str);
pub(super) type Result<T> = std::result::Result<T, Failure>;
pub(super) const INVALID: Failure = Failure("invalid_or_unavailable_state");
pub(super) const BUSY: Failure = Failure("storage_busy");
pub(super) const UNAVAILABLE: Failure = Failure("storage_unavailable");
pub(super) const FULL: Failure = Failure("storage_full");
pub(super) const CORRUPT: Failure = Failure("corrupt_state");
pub(super) const MISSING: Failure = Failure("incomplete_scan (input_unavailable)");
pub(super) const BAD_NOTES: Failure = Failure("incomplete_scan (invalid or unsafe notes)");
pub(super) const BAD_FEED: Failure = Failure("incomplete_scan (invalid or unsafe feed)");
pub(super) const FRAGMENTS: Failure = Failure("incomplete_scan (fragment_limit)");

impl Failure {
    pub(super) fn input(error: io::Error, invalid: Self) -> Self {
        use io::ErrorKind::*;
        match error.kind() {
            NotFound
            | Interrupted
            | WouldBlock
            | TimedOut
            | NotConnected
            | StaleNetworkFileHandle => MISSING,
            _ => invalid,
        }
    }
}

impl From<rusqlite::Error> for Failure {
    fn from(error: rusqlite::Error) -> Self {
        use rusqlite::ErrorCode::*;
        match error.sqlite_error_code() {
            Some(DatabaseBusy | DatabaseLocked) => BUSY,
            Some(DiskFull) => FULL,
            Some(DatabaseCorrupt | NotADatabase) => CORRUPT,
            Some(SystemIoFailure | CannotOpen) => UNAVAILABLE,
            _ => INVALID,
        }
    }
}
impl From<serde_json::Error> for Failure {
    fn from(_: serde_json::Error) -> Self {
        INVALID
    }
}
impl From<Failure> for io::Error {
    fn from(error: Failure) -> Self {
        io::Error::other(error.0)
    }
}

pub(super) fn open(path: &Path, write: bool) -> Result<Connection> {
    let mode = if write {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    } else {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    };
    let conn = Connection::open_with_flags(path, mode | OpenFlags::SQLITE_OPEN_NOFOLLOW)?;
    conn.busy_timeout(Duration::from_secs(2))?;
    conn.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA temp_store=MEMORY;")?;
    if write {
        conn.execute_batch("PRAGMA secure_delete=ON; PRAGMA synchronous=FULL;")?;
    } else {
        conn.execute_batch("PRAGMA query_only=ON;")?;
    }
    Ok(conn)
}

pub(super) fn schema(db: &Connection, create: bool) -> Result<()> {
    let id: u32 = db.query_row("PRAGMA application_id", [], |r| r.get(0))?;
    let version = raw_version(db)?;
    match (id, version) {
        (0x52565244, v)
            if matches!(v & !RECOVERY, 1..=8 | 10)
                || matches!(v, 0x301 | 0x303 | 0x305 | 0x307) =>
        {
            Ok(())
        }
        (0, 0)
            if create
                && !db.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_schema)", [], |r| {
                    r.get::<_, bool>(0)
                })? =>
        {
            db.execute_batch(include_str!("schema.sql"))?;
            Ok(())
        }
        _ => Err(Failure("unsupported_state_schema")),
    }
}

pub(super) fn load(db: &Connection) -> Result<History> {
    let (serial, suppress_unknown_until) =
        db.query_row("SELECT serial,suppress_until FROM meta", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    let last: Option<String> = db
        .query_row(
            "SELECT summary FROM decisions ORDER BY sequence DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?;
    let mut clock = last
        .map(|s| serde_json::from_str::<Summary>(&s).map(|s| s.clock))
        .transpose()?;
    if clock.is_none() && raw_version(db)? & MAINTENANCE != 0 {
        let data: Option<String> =
            db.query_row("SELECT last_clock FROM maintenance", [], |r| r.get(0))?;
        clock = data.map(|s| serde_json::from_str(&s)).transpose()?;
    }
    let mut stmt =
        db.prepare("SELECT fingerprint,serial,first_seen,expires,sampled,present FROM origins")?;
    let origins = stmt
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                Origin {
                    id: r.get(1)?,
                    first_seen: r.get(2)?,
                    expires: r.get(3)?,
                    sampled: r.get(4)?,
                    present: r.get(5)?,
                },
            ))
        })?
        .collect::<rusqlite::Result<BTreeMap<Fingerprint, Origin>>>()?;
    if origins.values().any(|o| {
        o.id > serial
            || o.first_seen > clock.map_or(0, |c| c.at)
            || (o.id != 0 && o.first_seen >= o.expires)
    }) {
        return Err(INVALID);
    }
    Ok(History {
        clock,
        serial,
        origins,
        samples: vec![],
        external: BTreeMap::new(),
        suppress_unknown_until,
    })
}

// Diagnostics are private additions to bounded summaries. Legacy rows
// without coverage tags remain readable but do not count as agreements.
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Recorded<T> {
    #[serde(skip_serializing_if = "Option::is_none")]
    commit_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    observation_scope: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issue: Option<IssueSample>,
    #[serde(flatten)]
    pub summary: T,
}

pub(super) fn shadow(
    location: &Location,
    owner: &Authority,
    now: u64,
) -> Result<Vec<Recorded<Summary>>> {
    let Some(path) = location.database(false).map_err(|_| INVALID)? else {
        return Ok(vec![]);
    };
    let db = open(&path, false)?;
    if db.query_row("PRAGMA page_count", [], |r| r.get::<_, i64>(0))? == 0 {
        return Ok(vec![]);
    }
    schema(&db, false)?;
    lifecycle::maintenance::check_read(location, &db)?;
    let limits = owner.limits();
    let mut stmt = db.prepare("SELECT summary FROM decisions ORDER BY sequence DESC LIMIT ?")?;
    let mut recent = vec![];
    for row in stmt.query_map([limits.max_decisions], |r| r.get::<_, String>(0))? {
        let record: Recorded<Summary> = serde_json::from_str(&row?)?;
        let scope = if owner.delivery().enabled() {
            record.issue.as_ref().map(|sample| &sample.scope)
        } else {
            record.observation_scope.as_ref()
        };
        if scope == Some(&owner.scope)
            && record.summary.clock.at.saturating_add(limits.retention_s) > now
        {
            recent.push(record);
        }
    }
    Ok(recent)
}

// v1 / v2 are the original observer / coordinator. Adding feeds upgrades
// each independently to v3 / v4. The direct stream adds v5 / v6 and experiments v7 / v8.
pub(super) fn coordinated(db: &Connection) -> Result<bool> {
    Ok(matches!(version(db)?, 2 | 4 | 6 | 8 | 10))
}

fn load_sources(db: &Connection, history: &mut History, scope: &str) -> Result<()> {
    if version(db)? < 3
        || db.query_row("SELECT feeds FROM meta", [], |r| r.get::<_, String>(0))? != scope
    {
        return Ok(());
    }
    let mut stmt = db.prepare(
        "SELECT fingerprint,serial,namespace,title,link,at,expires FROM feed_origins LIMIT ?",
    )?;
    let mut rows = stmt.query([MAX_IDENTITIES + 1])?;
    while let Some(r) = rows.next()? {
        let origin = Occurrence {
            serial: r.get(1)?,
            namespace: r.get(2)?,
            title: r.get(3)?,
            link: r.get(4)?,
            at: r.get(5)?,
            expires: r.get(6)?,
        };
        if history.external.len() >= MAX_IDENTITIES
            || origin.serial > history.serial
            || (origin.serial != 0
                && history
                    .clock
                    .is_none_or(|last| origin.at > last.at || origin.expires <= last.at))
        {
            return Err(INVALID);
        }
        history.external.insert(r.get(0)?, origin);
    }
    Ok(())
}

fn save_sources(db: &Connection, owner: &Authority, history: &History) -> Result<()> {
    if version(db)? < 3 {
        return Ok(());
    }
    db.execute(
        "UPDATE meta SET feeds=?",
        [owner.external().map(|f| f.scope()).unwrap_or_default()],
    )?;
    db.execute("DELETE FROM feed_origins", [])?;
    let mut insert = db.prepare("INSERT INTO feed_origins VALUES(?,?,?,?,?,?,?)")?;
    for (key, o) in &history.external {
        insert.execute(params![
            key,
            o.serial,
            o.namespace,
            o.title,
            o.link,
            o.at,
            o.expires
        ])?;
    }
    Ok(())
}

fn load_samples(db: &Connection, owner: &Authority, serial: u64) -> Result<Vec<Sample>> {
    if version(db)? < 5
        || owner.somatic().is_none()
        || db.query_row("SELECT scope FROM meta", [], |r| r.get::<_, String>(0))? != owner.scope
    {
        return Ok(vec![]);
    }
    let limits = owner.limits();
    let mut q = db
        .prepare("SELECT origin,at,expires,tick,ratio FROM somatic_readings ORDER BY at LIMIT ?")?;
    let mut rows = q.query([limits.max_traces.saturating_add(1)])?;
    let mut samples = vec![];
    while let Some(row) = rows.next()? {
        let s = Sample {
            id: row.get(0)?,
            at: row.get(1)?,
            expires: row.get(2)?,
            tick: row.get(3)?,
            ratio: row.get(4)?,
        };
        if samples.len() >= limits.max_traces
            || s.id > serial
            || s.expires != s.at.saturating_add(limits.retention_s)
        {
            return Err(INVALID);
        }
        samples.push(s);
    }
    Ok(samples)
}

fn save_samples(db: &Connection, history: &History) -> Result<()> {
    if version(db)? < 5 {
        return Ok(());
    }
    db.execute("DELETE FROM somatic_readings", [])?;
    let mut insert = db.prepare("INSERT INTO somatic_readings VALUES(?,?,?,?,?)")?;
    for s in &history.samples {
        insert.execute(params![s.id, s.at, s.expires, s.tick, s.ratio])?;
    }
    Ok(())
}

fn save(db: &Connection, owner: &Authority, history: &History, cycle: &Cycle) -> Result<()> {
    db.execute(
        "UPDATE meta SET scope=?,roots=?,serial=?,suppress_until=? WHERE singleton=1",
        params![
            owner.scope,
            owner.roots,
            history.serial,
            history.suppress_unknown_until
        ],
    )?;
    save_sources(db, owner, history)?;
    save_samples(db, history)?;
    db.execute_batch("DELETE FROM origins; DELETE FROM evidence; DELETE FROM activations;")?;
    let mut insert = db.prepare("INSERT INTO origins VALUES(?,?,?,?,?,?)")?;
    for (digest, origin) in &history.origins {
        insert.execute(params![
            digest,
            origin.id,
            origin.first_seen,
            origin.expires,
            origin.sampled,
            origin.present
        ])?;
    }
    let mut insert = db.prepare("INSERT INTO evidence VALUES(?,?,?,?,?,?,?)")?;
    for t in &cycle.evidence {
        let channel = match t.channel {
            Channel::Memory => "memory",
            Channel::Somatic if owner.somatic().is_some() => continue,
            Channel::External if owner.external().is_some() => "external",
            _ => return Err(INVALID),
        };
        insert.execute(params![
            t.id, t.card, channel, t.at, t.expires, t.signal, t.valence
        ])?;
    }
    let mut insert = db.prepare("INSERT INTO activations VALUES(?,?)")?;
    for (card, activation) in &cycle.activations {
        insert.execute(params![card, activation])?;
    }
    Ok(())
}

// Called once per scan, in the same transaction, after the broker knows
// whether a claim actually won. Denied rescans retain their normal summary.
pub(super) fn record_decision(
    db: &Connection,
    owner: &Authority,
    cycle: &Cycle,
    issue: Option<IssueSample>,
) -> Result<()> {
    let limits = owner.limits();
    let now = cycle.summary.clock.at;
    db.execute(
        "INSERT INTO decisions(at,summary) VALUES(?,?)",
        params![
            now,
            serde_json::to_string(&Recorded {
                commit_at: owner
                    .recovery()
                    .managed()
                    .then(super::wall)
                    .transpose()
                    .map_err(|_| Failure("invalid_clock"))?,
                observation_scope: (cycle.mode == "observation_only").then(|| owner.scope.clone()),
                issue,
                summary: &cycle.summary,
            })?
        ],
    )?;
    db.execute(
        "DELETE FROM decisions WHERE at <= ? OR sequence IN
        (SELECT sequence FROM decisions ORDER BY sequence DESC LIMIT -1 OFFSET ?)",
        params![now as i64 - limits.retention_s as i64, limits.max_decisions],
    )?;
    Ok(())
}

pub(super) fn observe(
    location: &Location,
    owner: &Authority,
    notes: &[String],
    reading: Reading,
    ratio: Option<f64>,
    session: &mut Session,
) -> Result<(Cycle, bool)> {
    let create = !owner.recovery().managed();
    let path = location
        .database(create)
        .map_err(|_| INVALID)?
        .ok_or(INVALID)?;
    let mut db = open(&path, true)?;
    #[cfg(test)]
    lifecycle::tests::limit_pages(&db);
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    schema(&tx, create)?;
    // Publish the extra in-memory series only after its poll commits.
    let mut next = session.for_owner(owner);
    let cycle = scan(
        &tx,
        location,
        owner,
        notes,
        reading,
        Mode::Observe {
            ratio,
            session: &mut next,
        },
    )?;
    record_decision(&tx, owner, &cycle, None)?;
    if coordinated(&tx)? {
        tx.execute("UPDATE coordinator SET frame=NULL", [])?;
    }
    let _guard = lifecycle::commit_guard(location)?;
    let exhausted = lifecycle::record(location, &tx, owner)?;
    #[cfg(test)]
    lifecycle::tests::checkpoint("before");
    tx.commit()?;
    #[cfg(test)]
    lifecycle::tests::checkpoint("after");
    *session = next;
    Ok((cycle, exhausted))
}

// Recovery adds an independent ledger without forcing feed, experiment or
// coordinator migrations. Older binaries reject every enrolled version.
pub(super) const RECOVERY: u32 = 0x100;
pub(super) const MAINTENANCE: u32 = 0x200;
const FLAGS: u32 = RECOVERY | MAINTENANCE;

pub(super) fn raw_version(db: &Connection) -> Result<u32> {
    Ok(db.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

pub(super) fn version(db: &Connection) -> Result<u32> {
    Ok(raw_version(db)? & !FLAGS)
}

pub(super) fn set_version(db: &Connection, base: u32) -> Result<()> {
    db.pragma_update(None, "user_version", base | (raw_version(db)? & FLAGS))?;
    Ok(())
}

// Versions come in pairs, preserving the optional coordinator. All schema
// changes, including clearing withdrawn experiment data, commit with the scan.
fn prepare(db: &Connection, owner: &Authority) -> Result<()> {
    // A trial can only be enabled after installing the coordinator (even version).
    let target = if owner.trial().is_some() {
        if !coordinated(db)? {
            return Err(INVALID);
        }
        10
    } else if owner.experiment().is_some() {
        7
    } else if owner.somatic().is_some() {
        5
    } else if owner.external().is_some() {
        3
    } else {
        1
    };
    let mut current = version(db)?;
    for (level, sql) in [
        (3, include_str!("sources.sql")),
        (5, include_str!("somatic.sql")),
        (7, include_str!("experiment.sql")),
        (10, include_str!("trial.sql")),
    ] {
        if current < level && level <= target {
            db.execute_batch(sql)?;
            current += 2;
            set_version(db, current)?;
        }
    }
    if current >= 7 && owner.experiment().is_none() {
        db.execute("DELETE FROM experiment_polls", [])?;
    }
    if current == 10 && owner.trial().is_none() {
        db.execute("DELETE FROM trial_events", [])?;
    }
    Ok(())
}

pub(super) enum Mode<'a> {
    Observe {
        ratio: Option<f64>,
        session: &'a mut Session,
    },
    Coordinated {
        clock: reverie_core::projection::history::Clock,
        frame: &'a Frame,
    },
}

pub(super) fn scan(
    tx: &Connection,
    location: &Location,
    owner: &Authority,
    notes: &[String],
    reading: Reading,
    mode: Mode<'_>,
) -> Result<Cycle> {
    prepare(tx, owner)?;
    let (salt, roots): (Fingerprint, String) =
        tx.query_row("SELECT salt,roots FROM meta", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    let mut history = load(tx)?;
    let feeds = if let Some(config) = owner.external() {
        lifecycle::current(location, tx)?.check_source(location, owner)?;
        load_sources(tx, &mut history, &config.scope())?;
        Some(
            config
                .read(location)
                .map_err(|e| Failure::input(e, BAD_FEED))?,
        )
    } else {
        None
    };
    let mut scan = owner.scan(notes, &salt, roots != owner.roots);
    scan.feeds = feeds.as_ref();
    let project_error = |error| match error {
        Error::FragmentLimit => FRAGMENTS,
        _ => INVALID,
    };
    let cycle = match mode {
        Mode::Observe { ratio, session } => {
            if let Some(policy) = owner.somatic() {
                history.samples = load_samples(tx, owner, history.serial)?;
                scan.somatic = Some((policy, ratio));
            }
            if let Some(policy) = owner.experiment() {
                let sequence = experiment::reserve(tx, owner)?;
                let review = sequence
                    .is_multiple_of(policy.review_every)
                    .then_some(sequence);
                let (primary, poll) = session
                    .series
                    .observe(&mut history, &owner.cards, scan, reading, review)
                    .map_err(project_error)?;
                experiment::save(tx, sequence, policy, primary.summary.clock, &poll)?;
                primary
            } else {
                history
                    .observe(&owner.cards, scan, reading)
                    .map_err(project_error)?
            }
        }
        Mode::Coordinated { clock, frame } => {
            if !owner.delivery().enabled() {
                return Err(INVALID);
            }
            let mut coordinated = history
                .observe_at(&owner.cards, scan, clock, reading.elapsed, Some(frame))
                .map_err(project_error)?;
            coordinated.mode = owner.mode();
            coordinated
        }
    };
    // Reject a mixed snapshot if policy or approved revisions changed mid-scan.
    if home::authority(location)
        .map_err(|_| Failure("authority_changed"))?
        .scope
        != owner.scope
    {
        return Err(Failure("authority_changed"));
    }
    save(tx, owner, &history, &cycle)?;
    Ok(cycle)
}

pub(super) enum Snapshot {
    Empty,
    NeedsScan,
    Observed(Box<Cycle>, Vec<Summary>),
}

pub(super) fn status(
    location: &Location,
    owner: &Authority,
    now: u64,
) -> Result<(Snapshot, Option<super::delivery::View>)> {
    let Some(path) = location.database(false).map_err(|_| INVALID)? else {
        return Ok((Snapshot::Empty, None));
    };
    let mut db = open(&path, false)?;
    let tx = db.transaction()?;
    // A failed or interrupted first scan can leave an empty database file.
    if tx.query_row("PRAGMA page_count", [], |r| r.get::<_, i64>(0))? == 0 {
        return Ok((Snapshot::Empty, None));
    }
    schema(&tx, false)?;
    lifecycle::maintenance::check_read(location, &tx)?;
    let delivery = super::delivery::view(&tx, owner, now)?;
    let scope: String = tx.query_row("SELECT scope FROM meta", [], |r| r.get(0))?;
    if scope != owner.scope {
        return Ok((Snapshot::NeedsScan, delivery));
    }
    let limits = owner.limits();
    let mut stmt = tx.prepare("SELECT summary FROM decisions ORDER BY sequence DESC LIMIT ?")?;
    let mut recent = Vec::new();
    for row in stmt.query_map([limits.max_decisions], |r| r.get::<_, String>(0))? {
        let summary: Summary = serde_json::from_str(&row?)?;
        if summary.clock.at.saturating_add(limits.retention_s) > now {
            recent.push(summary);
        }
    }
    if recent.is_empty() {
        return Ok((Snapshot::NeedsScan, delivery));
    }
    let last = recent.remove(0);
    if owner.external().is_some() && tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM evidence e WHERE
          (e.channel='external' AND NOT EXISTS(SELECT 1 FROM feed_origins f
              WHERE f.serial=e.origin AND f.at=e.at AND f.expires=e.expires))
          OR (e.channel='memory' AND NOT EXISTS(SELECT 1 FROM origins m
              WHERE m.serial=e.origin AND m.first_seen=e.at AND m.expires=e.expires AND m.present)))",
        [], |r| r.get::<_, bool>(0))? {
        return Err(INVALID);
    }
    let mut stmt =
        tx.prepare("SELECT origin,card,at,expires,signal,valence,channel FROM evidence")?;
    let mut traces = stmt
        .query_map([], |r| {
            let channel = match r.get::<_, String>(6)?.as_str() {
                "memory" => Channel::Memory,
                "external" => Channel::External,
                _ => return Err(rusqlite::Error::InvalidQuery),
            };
            Ok(Trace::new(
                channel,
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if let Some(policy) = owner.somatic() {
        if let Some(rule) = &policy.emergency
            && (now < last.clock.wall || now - last.clock.wall > rule.freshness_s)
        {
            return Ok((Snapshot::NeedsScan, delivery));
        }
        let serial = tx.query_row("SELECT serial FROM meta", [], |r| r.get(0))?;
        for sample in load_samples(&tx, owner, serial)? {
            traces.push(
                owner
                    .cards
                    .physical_trace(policy, sample)
                    .map_err(|_| INVALID)?,
            );
        }
    }
    if traces.len() != last.traces || traces.len() > limits.max_traces {
        return Err(INVALID);
    }
    if traces.iter().any(|t| t.expires <= now) {
        return Ok((Snapshot::NeedsScan, delivery));
    }
    let frame: Option<Frame> = if coordinated(&tx)? {
        let data: Option<String> =
            tx.query_row("SELECT frame FROM coordinator", [], |r| r.get(0))?;
        data.map(|s| serde_json::from_str(&s)).transpose()?
    } else {
        None
    };
    let mut current = owner
        .cards
        .replay(
            traces,
            last.clock,
            owner.blocks(),
            Caps {
                memory: owner.cap(),
                external: owner.external().map(|f| f.signal_cap),
                somatic: owner.somatic(),
            },
            (last.counts, last.activity),
            frame.as_ref(),
        )
        .map_err(|_| INVALID)?;
    if frame.is_some() {
        current.mode = owner.mode();
    }
    let mut stmt = tx.prepare("SELECT card,activation FROM activations")?;
    let saved = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<BTreeMap<String, f64>>>()?;
    if current.summary.decision != last.decision
        || current.summary.proposed_emergency != last.proposed_emergency
        || current.activations != saved
    {
        return Err(INVALID);
    }
    Ok((Snapshot::Observed(Box::new(current), recent), delivery))
}
