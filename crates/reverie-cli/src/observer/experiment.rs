//! Local-only field comparisons and labels. No delivery handles, event log,
//! model writes or callbacks. The database transaction serializes reviewers.
use std::collections::BTreeMap;
use std::io::{self, Write};

use clap::Args;
use reverie_core::projection::experiment::{Label, Poll, Report, Series};
use reverie_core::projection::history::{Clock, Fingerprint};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Serialize;

use super::store::{self, Failure, INVALID, Result};
use super::{home, location, preview, wall};
use crate::files::Location;
use crate::home::{Authority, Experiment};

#[derive(Default)]
pub(super) struct Session {
    scope: String,
    pub series: Series,
}

impl Session {
    pub fn for_owner(&self, owner: &Authority) -> Self {
        if owner.experiment().is_none() {
            return Self::default();
        }
        Self {
            scope: owner.scope.clone(),
            series: if self.scope == owner.scope {
                self.series.clone()
            } else {
                Series::default()
            },
        }
    }
}

// The provisional row and the main observation always commit together.
pub(super) fn reserve(db: &Connection, owner: &Authority) -> Result<u64> {
    db.execute(
        "INSERT INTO experiment_polls(scope,at,wall,expires,data) VALUES(?,0,0,0,'')",
        [&owner.scope],
    )?;
    db.last_insert_rowid().try_into().map_err(|_| INVALID)
}

pub(super) fn save(
    db: &Connection,
    sequence: u64,
    policy: Experiment,
    clock: Clock,
    poll: &Poll,
) -> Result<()> {
    db.execute(
        "UPDATE experiment_polls SET at=?,wall=?,expires=?,data=? WHERE sequence=?",
        params![
            clock.at,
            clock.wall,
            clock.at.saturating_add(policy.retention_s),
            serde_json::to_string(poll)?,
            sequence
        ],
    )?;
    db.execute(
        "DELETE FROM experiment_polls WHERE expires <= ? OR at <= ? OR sequence <= ?",
        params![
            clock.at,
            clock.at as i64 - policy.retention_s as i64,
            sequence.saturating_sub(policy.max_polls as u64)
        ],
    )?;
    Ok(())
}

fn open(location: &Location, owner: &Authority, write: bool) -> Result<Option<Connection>> {
    if owner.experiment().is_none() || owner.delivery().enabled() {
        return Err(Failure("experiment_disabled"));
    }
    let Some(path) = location.database(false).map_err(|_| INVALID)? else {
        return Ok(None);
    };
    let db = store::open(&path, write)?;
    if db.query_row("PRAGMA page_count", [], |r| r.get::<_, i64>(0))? == 0 {
        return Ok(None);
    }
    store::schema(&db, false)?;
    super::lifecycle::maintenance::check_read(location, &db)?;
    Ok((store::version(&db)? >= 7).then_some(db))
}

fn decode(data: &str, answers: &str) -> Result<Poll> {
    let mut poll: Poll = serde_json::from_str(data)?;
    let mut labels: BTreeMap<String, Label> = serde_json::from_str(answers)?;
    for q in &mut poll.questions {
        q.label = labels.remove(&q.target);
    }
    if !labels.is_empty() {
        return Err(INVALID);
    }
    Ok(poll)
}

fn visit(
    db: &Connection,
    owner: &Authority,
    now: u64,
    mut handle: impl FnMut(u64, u64, Poll) -> Result<bool>,
) -> Result<()> {
    let mut stmt = db.prepare(
        "SELECT sequence,wall,data,answers FROM experiment_polls
        WHERE scope=? AND expires>? AND wall<=? ORDER BY sequence",
    )?;
    let mut rows = stmt.query(params![owner.scope, now, now])?;
    while let Some(row) = rows.next()? {
        let poll = decode(&row.get::<_, String>(2)?, &row.get::<_, String>(3)?)?;
        if !handle(row.get(0)?, row.get(1)?, poll)? {
            break;
        }
    }
    Ok(())
}

pub(super) fn report(
    location: &Location,
    owner: &Authority,
    now: u64,
    json: bool,
) -> io::Result<()> {
    let mut report = Report::default();
    if let Some(db) = open(location, owner, false)? {
        visit(&db, owner, now, |_, wall, poll| {
            report.include(wall, &poll).map_err(|_| INVALID)?;
            Ok(true)
        })?;
    }
    super::lifecycle::maintenance::access(location)?;
    let mut out = io::stdout().lock();
    if json {
        #[derive(Serialize)]
        struct ChannelReport {
            version: u32,
            mode: &'static str,
            model: reverie_core::Model,
            #[serde(flatten)]
            report: Report,
        }
        serde_json::to_writer(
            &mut out,
            &ChannelReport {
                version: 1,
                mode: owner.mode(),
                model: reverie_core::Model::Decay,
                report,
            },
        )?;
        return writeln!(out);
    }
    writeln!(
        out,
        "observation_only model=decay polls={} sampled_polls={} questions={} answered={} ram_samples={} ram_unavailable={} ram_unapproved={}",
        report.polls,
        report.sampled_polls,
        report.questions,
        report.answered,
        report.ram_samples,
        report.ram_unavailable,
        report.ram_unapproved
    )?;
    for (arm, a) in report.arms {
        writeln!(
            out,
            "{} proposals={} emergencies={} repeated={} pruned_polls={} added={} lost={} changed={} useful_proposed={} unhelpful_proposed={} unsure_proposed={} useful_missed={}",
            preview::label(arm),
            a.proposals,
            a.emergencies,
            a.repeated,
            a.pruned_polls,
            a.added,
            a.lost,
            a.changed,
            a.useful_proposed,
            a.unhelpful_proposed,
            a.unsure_proposed,
            a.useful_missed
        )?;
    }
    Ok(())
}

#[derive(Args)]
pub(crate) struct Review {
    /// Private question ID from this home. Omit to list unanswered questions.
    #[arg(requires = "label")]
    id: Option<String>,
    /// Would a discretionary wake about these cards have been useful then?
    #[arg(long, requires = "id", value_parser = ["useful","unhelpful","unsure"])]
    label: Option<String>,
    /// Maximum pending questions to list.
    #[arg(long, conflicts_with = "id", default_value_t = 8, value_parser=clap::value_parser!(u64).range(1..=100))]
    limit: u64,
    /// Write JSON. Pending questions contain private approved card IDs.
    #[arg(long)]
    json: bool,
}

#[derive(Serialize)]
struct Prompt<'a> {
    id: String,
    wall: u64,
    cards: Vec<&'a str>,
    emergency: bool,
}

fn pending<'a>(
    location: &Location,
    owner: &'a Authority,
    now: u64,
    limit: u64,
) -> Result<Vec<Prompt<'a>>> {
    let Some(db) = open(location, owner, false)? else {
        return Ok(vec![]);
    };
    let salt: Fingerprint = db.query_row("SELECT salt FROM meta", [], |r| r.get(0))?;
    let cards = owner.cards.review_index(&salt);
    let mut list = vec![];
    visit(&db, owner, now, |sequence, wall, poll| {
        for q in poll.questions.iter().filter(|q| q.label.is_none()) {
            list.push(Prompt {
                id: q.id(sequence),
                wall,
                cards: q
                    .cards
                    .iter()
                    .map(|k| cards.get(k).copied().ok_or(INVALID))
                    .collect::<Result<_>>()?,
                emergency: q.emergency,
            });
            if list.len() as u64 >= limit {
                return Ok(false);
            }
        }
        Ok(true)
    })?;
    Ok(list)
}

const UNKNOWN: Failure = Failure("unknown_or_expired_review");

fn answer(
    location: &Location,
    owner: &Authority,
    now: u64,
    id: &str,
    label: Label,
) -> Result<&'static str> {
    let sequence = id
        .split_once('-')
        .and_then(|(s, _)| s.parse::<i64>().ok())
        .ok_or(UNKNOWN)?;
    let mut db = open(location, owner, true)?.ok_or(UNKNOWN)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (data, answers): (String, String) = tx
        .query_row(
            "SELECT data,answers FROM experiment_polls WHERE
        sequence=? AND scope=? AND expires>? AND wall<=?",
            params![sequence, owner.scope, now, now],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or(UNKNOWN)?;
    let mut poll = decode(&data, &answers)?;
    let item = poll
        .questions
        .iter_mut()
        .find(|q| q.id(sequence as u64) == id)
        .ok_or(UNKNOWN)?;
    if let Some(previous) = item.label {
        return if previous == label {
            Ok("duplicate")
        } else {
            Err(Failure("conflicting_review"))
        };
    }
    item.label = Some(label);
    let labels: BTreeMap<_, _> = poll
        .questions
        .iter()
        .filter_map(|q| Some((&q.target, q.label?)))
        .collect();
    tx.execute(
        "UPDATE experiment_polls SET answers=? WHERE sequence=?",
        params![serde_json::to_string(&labels)?, sequence],
    )?;
    if home::authority(location).map_err(|_| INVALID)?.scope != owner.scope {
        return Err(Failure("authority_changed"));
    }
    let _guard = location.control_lock().map_err(|_| INVALID)?;
    super::lifecycle::maintenance::access(location)?;
    tx.commit()?;
    Ok("recorded")
}

impl Review {
    pub(crate) fn run(self) -> io::Result<()> {
        let location = location()?;
        super::lifecycle::maintenance::access(&location)?;
        let owner = home::authority(&location)?;
        let now = wall()?;
        let mut out = io::stdout().lock();
        if let Some(id) = self.id {
            let label = match self.label.as_deref() {
                Some("useful") => Label::Useful,
                Some("unhelpful") => Label::Unhelpful,
                Some("unsure") => Label::Unsure,
                _ => return Err(io::Error::other("invalid_review")),
            };
            let status = answer(&location, &owner, now, &id, label)?;
            if self.json {
                serde_json::to_writer(&mut out, &serde_json::json!({"status":status}))?;
                return writeln!(out);
            }
            return writeln!(out, "{status}");
        }
        let prompts = pending(&location, &owner, now, self.limit)?;
        super::lifecycle::maintenance::access(&location)?;
        if self.json {
            serde_json::to_writer(&mut out, &prompts)?;
            return writeln!(out);
        }
        if prompts.is_empty() {
            return writeln!(out, "No pending questions");
        }
        writeln!(
            out,
            "Would a wake have been useful at that time? Label useful, unhelpful or unsure."
        )?;
        for p in prompts {
            let kind = if p.emergency { "emergency" } else { "routine" };
            let topic = if p.cards.is_empty() {
                "any topic".into()
            } else {
                p.cards.join(" + ")
            };
            writeln!(out, "{} wall={} {} {}", p.id, p.wall, kind, topic)?;
        }
        Ok(())
    }
}
