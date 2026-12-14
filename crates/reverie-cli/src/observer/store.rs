//! One committed snapshot, private replay metadata and a bounded decision log.
//! No source bytes, card bodies or paths enter SQLite.
use std::collections::BTreeMap;
use std::io;
use std::path::Path;
use std::time::Duration;

use reverie_core::delivery::Frame;
use reverie_core::projection::Error;
use reverie_core::projection::history::{
    Cycle, Fingerprint, History, Origin, Reading, Summary, Trace,
};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};

use crate::files::Location;
use crate::home::{self, Authority};

#[derive(Debug)]
pub(crate) struct Failure(pub(super) &'static str);
pub(super) type Result<T> = std::result::Result<T, Failure>;
pub(super) const INVALID: Failure = Failure("invalid_or_unavailable_state");

impl From<rusqlite::Error> for Failure {
    fn from(_: rusqlite::Error) -> Self {
        INVALID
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
    let version: u32 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    match (id, version) {
        (0x52565244, 1 | 2) => Ok(()),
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
    let clock = last
        .map(|s| serde_json::from_str::<Summary>(&s).map(|s| s.clock))
        .transpose()?;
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
        suppress_unknown_until,
    })
}

// The optional tag distinguishes comparable, observation-only polls from
// older, mixed or coordinated history. It is never part of status output.
#[derive(serde::Serialize, serde::Deserialize)]
struct Recorded<T> {
    #[serde(skip_serializing_if = "Option::is_none")]
    observation_scope: Option<String>,
    #[serde(flatten)]
    summary: T,
}

pub(super) fn shadow(location: &Location, owner: &Authority, now: u64) -> Result<Vec<Summary>> {
    let Some(path) = location.database(false).map_err(|_| INVALID)? else {
        return Ok(vec![]);
    };
    let db = open(&path, false)?;
    if db.query_row("PRAGMA page_count", [], |r| r.get::<_, i64>(0))? == 0 {
        return Ok(vec![]);
    }
    schema(&db, false)?;
    let limits = owner.limits();
    let mut stmt = db.prepare("SELECT summary FROM decisions ORDER BY sequence DESC LIMIT ?")?;
    let mut recent = vec![];
    for row in stmt.query_map([limits.max_decisions], |r| r.get::<_, String>(0))? {
        let record: Recorded<Summary> = serde_json::from_str(&row?)?;
        if record.observation_scope.as_ref() == Some(&owner.scope)
            && record.summary.clock.at.saturating_add(limits.retention_s) > now
        {
            recent.push(record.summary);
        }
    }
    Ok(recent)
}

fn save(db: &Connection, owner: &Authority, history: &History, cycle: &Cycle) -> Result<()> {
    let limits = owner.limits();
    let now = cycle.summary.clock.at;
    db.execute(
        "UPDATE meta SET scope=?,roots=?,serial=?,suppress_until=? WHERE singleton=1",
        params![
            owner.scope,
            owner.roots,
            history.serial,
            history.suppress_unknown_until
        ],
    )?;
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
    let mut insert = db.prepare("INSERT INTO evidence VALUES(?,?,'memory',?,?,?,?)")?;
    for t in &cycle.evidence {
        insert.execute(params![t.id, t.card, t.at, t.expires, t.signal, t.valence])?;
    }
    let mut insert = db.prepare("INSERT INTO activations VALUES(?,?)")?;
    for (card, activation) in &cycle.activations {
        insert.execute(params![card, activation])?;
    }
    db.execute(
        "INSERT INTO decisions(at,summary) VALUES(?,?)",
        params![
            now,
            serde_json::to_string(&Recorded {
                observation_scope: (cycle.mode == "observation_only").then(|| owner.scope.clone()),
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
) -> Result<Cycle> {
    let path = location
        .database(true)
        .map_err(|_| INVALID)?
        .ok_or(INVALID)?;
    let mut db = open(&path, true)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    schema(&tx, true)?;
    let cycle = scan(&tx, location, owner, notes, reading, None)?;
    if version(&tx)? == 2 {
        tx.execute("UPDATE coordinator SET frame=NULL", [])?;
    }
    tx.commit()?;
    Ok(cycle)
}

pub(super) fn version(db: &Connection) -> Result<u32> {
    Ok(db.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

pub(super) fn scan(
    tx: &Connection,
    location: &Location,
    owner: &Authority,
    notes: &[String],
    reading: Reading,
    delivery: Option<(reverie_core::projection::history::Clock, &Frame)>,
) -> Result<Cycle> {
    let (salt, roots): (Fingerprint, String) =
        tx.query_row("SELECT salt,roots FROM meta", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    let mut history = load(tx)?;
    let scan = owner.scan(notes, &salt, roots != owner.roots);
    let mut cycle = match delivery {
        Some((clock, frame)) => history.observe_at(&owner.cards, scan, clock, Some(frame)),
        None => history.observe(&owner.cards, scan, reading),
    }
    .map_err(|error| match error {
        Error::FragmentLimit => Failure("incomplete_scan (fragment_limit)"),
        _ => INVALID,
    })?;
    if delivery.is_some() {
        cycle.mode = owner.mode();
    }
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
    let mut stmt = tx.prepare(
        "SELECT origin,card,at,expires,signal,valence FROM evidence WHERE channel='memory'",
    )?;
    let traces = stmt
        .query_map([], |r| {
            Ok(Trace::memory(
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if traces.len() != last.traces || traces.len() > limits.max_traces {
        return Err(INVALID);
    }
    if traces.iter().any(|t| t.expires <= now) {
        return Ok((Snapshot::NeedsScan, delivery));
    }
    let frame: Option<Frame> = if version(&tx)? == 2 {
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
            owner.cap(),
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
    if current.summary.decision != last.decision || current.activations != saved {
        return Err(INVALID);
    }
    Ok((Snapshot::Observed(Box::new(current), recent), delivery))
}
