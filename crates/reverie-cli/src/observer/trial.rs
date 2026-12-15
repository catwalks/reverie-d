//! Bounded supervised trial records. Claims are captured in the grant
//! transaction. Only terminal receipts can confirm sparks for review.
use std::io::{self, Write};

use clap::{Subcommand, ValueEnum};
use reverie_core::delivery::Completion;
use reverie_core::projection::{
    experiment::Label,
    history::{Cycle, Fingerprint, Timing},
    trial::{self, Event, Kind, Policy, Rating},
};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Serialize;

use super::shadow::Stage;
use super::store::{self, Failure, INVALID, Result};
use super::{home, location, wall};
use crate::home::Authority;

fn salt(db: &Connection) -> Result<Fingerprint> {
    Ok(db.query_row("SELECT salt FROM meta", [], |r| r.get(0))?)
}

fn prune(db: &Connection, now: u64, policy: Policy) -> Result<()> {
    // Backfilled routine wakes are bounded by event time, not insertion time.
    db.execute(
        "DELETE FROM trial_events WHERE expires<=? OR sequence IN
        (SELECT sequence FROM trial_events ORDER BY wall DESC,sequence DESC LIMIT -1 OFFSET ?)",
        params![now, policy.max_events],
    )?;
    Ok(())
}

pub(super) fn record(
    db: &Connection,
    owner: &Authority,
    policy: Policy,
    stage: Stage,
    cycle: &Cycle,
) -> Result<()> {
    let clock = cycle.summary.clock;
    db.execute("DELETE FROM trial_events WHERE scope<>?", [&owner.scope])?;
    let (poll, generation, question) = match stage {
        Stage::Poll => {
            let next: u64 = db.query_row(
                "SELECT COALESCE(MAX(poll),0)+1 FROM trial_events WHERE poll IS NOT NULL",
                [],
                |r| r.get(0),
            )?;
            let q = if next.is_multiple_of(policy.review_every) {
                Some(trial::sample(&salt(db)?, cycle, next))
            } else {
                None
            };
            (Some(next), None, q)
        }
        Stage::Grant { generation } => {
            let topic = trial::granted(&salt(db)?, cycle).ok_or(INVALID)?;
            (None, Some(generation), Some(topic))
        }
    };
    db.execute(
        "INSERT INTO trial_events(scope,wall,expires,poll,continuous,generation,question)
        VALUES(?,?,?,?,?,?,?)",
        params![
            owner.scope,
            clock.wall,
            clock.wall.saturating_add(policy.retention_s),
            poll,
            clock.timing == Timing::Regular,
            generation,
            question.as_ref().map(serde_json::to_string).transpose()?
        ],
    )?;
    prune(db, clock.at, policy)
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum Answer {
    Yes,
    No,
    Unknown,
}

impl Answer {
    fn known(self) -> Option<bool> {
        match self {
            Self::Yes => Some(true),
            Self::No => Some(false),
            Self::Unknown => None,
        }
    }
}

#[derive(Subcommand)]
pub(crate) enum Trial {
    /// Record one actual routine wake. Never invokes a scheduler.
    Routine {
        /// Unix second of the wake, within the retained observation period.
        #[arg(long)]
        at: u64,
        /// Approved card, repeat for a pair. Omit for unknown topic.
        #[arg(long)]
        card: Vec<String>,
        /// Whether this routine wake was dismissed.
        #[arg(long, value_enum)]
        dismissed: Answer,
    },
    /// List private wake and sampled opportunity questions, without outcomes.
    Pending {
        #[arg(long,default_value_t=8,value_parser=clap::value_parser!(u64).range(1..=100))]
        limit: u64,
        #[arg(long)]
        json: bool,
    },
    /// Rate one question. This never submits delivery feedback.
    Answer {
        id: String,
        #[arg(long,value_parser=["useful","unhelpful","unsure"])]
        label: String,
        /// Required only for a wake. Did it actually interrupt a human?
        #[arg(long, value_enum)]
        interrupted: Option<Answer>,
    },
    /// Compare retained local outcomes. No identity or topic handles are printed.
    Report {
        /// Attest that all actual routine wakes in this period have been logged.
        #[arg(long)]
        routine_complete: bool,
        #[arg(long)]
        json: bool,
    },
}

fn events(
    db: &Connection,
    owner: &Authority,
    now: u64,
    sequence: Option<i64>,
) -> Result<Vec<Event>> {
    let mut stmt = db.prepare(
        "SELECT e.sequence,e.wall,e.poll,e.continuous,e.generation,e.dismissed,
        e.question,e.rating,r.completion FROM trial_events e LEFT JOIN receipts r
        ON r.generation=e.generation AND r.spark IS NOT NULL
        WHERE e.scope=?1 AND e.expires>?2 AND e.wall<=?2 AND (?3 IS NULL OR e.sequence=?3)
        ORDER BY e.wall,e.sequence",
    )?;
    let mut rows = stmt.query(params![owner.scope, now, sequence])?;
    let mut list = vec![];
    while let Some(row) = rows.next()? {
        let kind = if row.get::<_, Option<u64>>(2)?.is_some() {
            Kind::Poll {
                continuous: row.get(3)?,
            }
        } else if row.get::<_, Option<u64>>(4)?.is_some() {
            let completion = row
                .get::<_, Option<String>>(8)?
                .as_deref()
                .map(serde_json::from_str::<Completion>)
                .transpose()?;
            if completion == Some(Completion::Released) {
                return Err(INVALID);
            }
            Kind::Spark(completion)
        } else {
            Kind::Routine {
                dismissed: row.get(5)?,
            }
        };
        list.push(Event {
            sequence: row.get(0)?,
            wall: row.get(1)?,
            kind,
            question: row
                .get::<_, Option<String>>(6)?
                .as_deref()
                .map(serde_json::from_str)
                .transpose()?,
            rating: row
                .get::<_, Option<String>>(7)?
                .as_deref()
                .map(serde_json::from_str)
                .transpose()?,
        });
    }
    Ok(list)
}

fn routine(
    db: &Connection,
    owner: &Authority,
    policy: Policy,
    now: u64,
    at: u64,
    cards: Vec<String>,
    dismissed: Option<bool>,
) -> Result<&'static str> {
    if at > now {
        return Err(Failure("outside_trial_coverage"));
    }
    let topic = owner
        .cards
        .routine(&salt(db)?, cards)
        .ok_or(Failure("invalid_trial_cards"))?;
    let question = serde_json::to_string(&topic)?;
    let old: Option<(String, Option<bool>)> = db
        .query_row(
            "SELECT question,dismissed FROM trial_events
        WHERE scope=? AND wall=? AND expires>? AND poll IS NULL AND generation IS NULL",
            params![owner.scope, at, now],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if let Some((existing, prior)) = old {
        return if existing == question && prior == dismissed {
            Ok("duplicate")
        } else {
            Err(Failure("conflicting_routine_wake"))
        };
    }
    let (first, last): (Option<u64>, Option<u64>) = db.query_row(
        "SELECT MIN(wall),MAX(wall) FROM trial_events
        WHERE scope=? AND expires>? AND poll IS NOT NULL",
        params![owner.scope, now],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if first.is_none_or(|t| at < t) || last.is_none_or(|t| at > t) {
        return Err(Failure("outside_trial_coverage"));
    }
    db.execute(
        "INSERT INTO trial_events(scope,wall,expires,question,dismissed) VALUES(?,?,?,?,?)",
        params![
            owner.scope,
            at,
            at.saturating_add(policy.retention_s),
            question,
            dismissed
        ],
    )?;
    prune(db, now, policy)?;
    Ok("recorded")
}

const UNKNOWN: Failure = Failure("unknown_or_expired_trial_question");

fn answer(
    db: &Connection,
    owner: &Authority,
    now: u64,
    id: &str,
    label: &str,
    interrupted: Option<Answer>,
) -> Result<&'static str> {
    let seq = id
        .strip_prefix('t')
        .and_then(|v| v.split_once('-'))
        .and_then(|(n, _)| n.parse::<i64>().ok())
        .ok_or(UNKNOWN)?;
    let e = events(db, owner, now, Some(seq))?
        .pop()
        .filter(|e| e.review_id().as_deref() == Some(id))
        .ok_or(UNKNOWN)?;
    if e.poll() == interrupted.is_some() {
        return Err(Failure("interruption_required_only_for_wakes"));
    }
    let rating = Rating {
        label: match label {
            "useful" => Label::Useful,
            "unhelpful" => Label::Unhelpful,
            "unsure" => Label::Unsure,
            _ => return Err(Failure("invalid_review")),
        },
        interrupted: interrupted.and_then(Answer::known),
    };
    if let Some(old) = e.rating {
        return if rating == old {
            Ok("duplicate")
        } else {
            Err(Failure("conflicting_review"))
        };
    }
    db.execute(
        "UPDATE trial_events SET rating=? WHERE sequence=?",
        params![serde_json::to_string(&rating)?, seq],
    )?;
    Ok("recorded")
}

#[derive(Serialize)]
struct Prompt<'a> {
    id: String,
    wall: u64,
    kind: &'static str,
    cards: Vec<&'a str>,
}

fn pending<'a>(
    db: &Connection,
    owner: &'a Authority,
    events: &[Event],
    limit: u64,
) -> Result<Vec<Prompt<'a>>> {
    let index = owner.cards.review_index(&salt(db)?);
    let mut list = vec![];
    for event in events.iter().filter(|e| e.rating.is_none()) {
        let Some(id) = event.review_id() else {
            continue;
        };
        let q = event.question.as_ref().ok_or(INVALID)?;
        list.push(Prompt {
            id,
            wall: event.wall,
            kind: if event.poll() { "opportunity" } else { "wake" },
            cards: q
                .cards
                .iter()
                .map(|k| index.get(k).copied().ok_or(INVALID))
                .collect::<Result<_>>()?,
        });
        if list.len() >= limit as usize {
            break;
        }
    }
    Ok(list)
}

impl Trial {
    pub(crate) fn run(self) -> io::Result<()> {
        let location = location()?;
        let owner = home::authority(&location)?;
        let policy = owner.trial().ok_or(Failure("trial_disabled"))?;
        let writes = matches!(self, Self::Routine { .. } | Self::Answer { .. });
        let path = location
            .database(false)?
            .ok_or(Failure("trial_not_started"))?;
        let mut db = store::open(&path, writes)?;
        store::schema(&db, false)?;
        if store::version(&db)? != 10 {
            return Err(Failure("trial_not_started").into());
        }
        let tx = db
            .transaction_with_behavior(if writes {
                TransactionBehavior::Immediate
            } else {
                TransactionBehavior::Deferred
            })
            .map_err(Failure::from)?;
        let now = wall()?;
        let mut buf = Vec::new();
        match self {
            Self::Routine {
                at,
                card,
                dismissed,
            } => writeln!(
                buf,
                "{}",
                routine(&tx, &owner, policy, now, at, card, dismissed.known())?
            )?,
            Self::Answer {
                id,
                label,
                interrupted,
            } => writeln!(
                buf,
                "{}",
                answer(&tx, &owner, now, &id, &label, interrupted)?
            )?,
            Self::Pending { json, limit } => {
                let prompts = pending(&tx, &owner, &events(&tx, &owner, now, None)?, limit)?;
                if json {
                    serde_json::to_writer(&mut buf, &prompts)?;
                    writeln!(buf)?;
                } else if prompts.is_empty() {
                    writeln!(buf, "No pending questions")?
                } else {
                    for p in prompts {
                        writeln!(
                            buf,
                            "{} {} wall={} cards={}",
                            p.id,
                            p.kind,
                            p.wall,
                            p.cards.join(",")
                        )?;
                    }
                }
            }
            Self::Report {
                routine_complete,
                json,
            } => {
                let report = trial::compare(
                    &events(&tx, &owner, now, None)?,
                    policy.window_s,
                    owner.limits().interval_s,
                    routine_complete,
                );
                #[derive(Serialize)]
                struct Report<'a> {
                    version: u32,
                    mode: &'a str,
                    window_s: u64,
                    routine_complete: bool,
                    #[serde(flatten)]
                    report: trial::Report,
                }
                let view = Report {
                    version: 1,
                    mode: owner.mode(),
                    window_s: policy.window_s,
                    routine_complete,
                    report,
                };
                if json {
                    serde_json::to_writer(&mut buf, &view)?
                } else {
                    serde_json::to_writer_pretty(&mut buf, &view)?
                }
                writeln!(buf)?;
            }
        }
        if home::authority(&location)?.scope != owner.scope {
            return Err(Failure("authority_changed").into());
        }
        tx.commit().map_err(Failure::from)?;
        io::stdout().lock().write_all(&buf)
    }
}
