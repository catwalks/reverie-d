//! One experiment per invocation. Never select a normal home or accept clock
//! readings, source files, commands or arbitrary events from a participant.
#[cfg(target_os = "linux")]
mod approval;
#[cfg(any(test, target_os = "linux"))]
mod clock;
#[cfg(target_os = "linux")]
mod closeout;
#[cfg(target_os = "linux")]
mod isolation;
mod ledger;
#[cfg(target_os = "linux")]
mod m9;
#[cfg(target_os = "linux")]
mod recording;
mod report;
#[cfg(target_os = "linux")]
mod review;
#[cfg(target_os = "linux")]
mod supervised;
#[cfg(test)]
mod tests;
mod timeline;

use clap::Subcommand;
use reverie_core::delivery::{Completion, Frame, Offer, Target};
use reverie_core::projection::history::{Clock, Cycle, History};
use reverie_core::projection::{Envelope, Lexicon, revision};
use reverie_core::{Channel, DAY, Reason};
use rusqlite::Connection;
use serde_json::{Value, json};
use std::io;
use std::time::Instant;

use super::protocol::{Proof, Reply};
use crate::observer::store::Failure;
use ledger::Ledger;
use report::Summary;
use timeline::{Documents, SCANS, STEP, Timeline, WEEK};

#[derive(Subcommand)]
pub(crate) enum Replay {
    /// Print build, policy and fixture identifiers without opening a study.
    #[cfg(target_os = "linux")]
    Describe {
        /// Pin the alternative setup brief requesting at least 128 phrase aliases.
        #[arg(long = "lexicon-128")]
        lexicon_128: bool,
        /// Request distinctive two- or three-word phrases for the expanded lexicon.
        #[arg(long, requires = "lexicon_128")]
        short_phrases: bool,
        /// Pin a memory-only study with three explicitly linked observations and no pacing waits.
        #[arg(long, conflicts_with = "lexicon_128")]
        linked_memory: bool,
        /// Pin the M9 memory-only contract and observation program study.
        #[arg(long, conflicts_with_all=["lexicon_128","linked_memory"])]
        sparks: bool,
    },
    /// Validate the study, consent and executable pins without launching or connecting.
    #[cfg(target_os = "linux")]
    Verify {
        #[arg(long)]
        study: std::path::PathBuf,
        #[arg(long)]
        approval: String,
    },
    /// Start one paid, separately approved Codex study. Requires a pinned owner document.
    #[cfg(target_os = "linux")]
    Supervise {
        #[arg(long)]
        study: std::path::PathBuf,
        /// SHA-256 of the separately approved approval.toml.
        #[arg(long)]
        approval: String,
    },
    /// Check a stopped study without opening the workspace.
    #[cfg(target_os = "linux")]
    Inspect {
        #[arg(long)]
        study: std::path::PathBuf,
    },
    /// Settle an interrupted study grant. This can never restart a study.
    #[cfg(target_os = "linux")]
    Reconcile {
        #[arg(long)]
        study: std::path::PathBuf,
        #[command(flatten)]
        result: super::Reconcile,
    },
    /// Delete the dedicated run directory after confirming all work has stopped.
    #[cfg(target_os = "linux")]
    Dispose {
        #[arg(long)]
        study: std::path::PathBuf,
        #[arg(long, required = true)]
        stopped: bool,
    },
    /// Supervise only the built-in, network-isolated stand-in (Linux).
    #[cfg(target_os = "linux")]
    Rehearse {
        /// Permit synthetic feed support in this disposable run.
        #[arg(long)]
        mixed: bool,
        /// Spread the week over this many real seconds. Omit for immediate replay.
        #[arg(long,value_parser=clap::value_parser!(u64).range(1..=3600))]
        pace_seconds: Option<u64>,
        /// Halt if this operator-controlled marker appears.
        #[arg(long)]
        stop_file: Option<std::path::PathBuf>,
        /// Run the M9 author, observer and inspection stand-in.
        #[arg(long,conflicts_with_all=["mixed","pace_seconds"])]
        sparks: bool,
    },
    /// Compare paired observation and scripted delivery with no process launches.
    Check {
        /// Authorize an additional fake-writer run with synthetic feeds.
        #[arg(long)]
        mixed: bool,
        /// Include scheduled decisions and suppressions in the JSON result.
        #[arg(long)]
        trace: bool,
    },
}

impl Replay {
    pub fn run(self) -> io::Result<()> {
        let start = Instant::now();
        let result = match self {
            #[cfg(target_os = "linux")]
            Self::Inspect { study } => closeout::run(&study, closeout::Operation::Inspect),
            #[cfg(target_os = "linux")]
            Self::Reconcile { study, result } => {
                closeout::run(&study, closeout::Operation::Reconcile(result.request()?))
            }
            #[cfg(target_os = "linux")]
            Self::Dispose {
                study,
                stopped: true,
            } => closeout::run(&study, closeout::Operation::Dispose),
            #[cfg(target_os = "linux")]
            Self::Dispose { .. } => Err(io::Error::other("confirm_stop_first")),
            #[cfg(target_os = "linux")]
            Self::Describe {
                lexicon_128,
                short_phrases,
                linked_memory,
                sparks,
            } => approval::describe(if sparks {
                timeline::Brief::Sparks
            } else if linked_memory {
                timeline::Brief::LinkedMemory
            } else if short_phrases {
                timeline::Brief::Short128
            } else if lexicon_128 {
                timeline::Brief::Lexicon128
            } else {
                timeline::Brief::Original
            }),
            #[cfg(target_os = "linux")]
            Self::Verify { study, approval } => {
                approval::Approval::load(&study, approval)?.preflight()
            }
            #[cfg(target_os = "linux")]
            Self::Supervise { study, approval } => supervised::live(&study, approval),
            #[cfg(target_os = "linux")]
            Self::Rehearse {
                mixed,
                pace_seconds,
                stop_file,
                sparks,
            } => supervised::rehearse(mixed, pace_seconds, stop_file, sparks),
            Self::Check { mixed, trace } => check(mixed, trace),
        };
        eprintln!("cost replay: {} ms elapsed", start.elapsed().as_millis());
        super::client::print(&result?)
    }
}

fn check(mixed: bool, trace: bool) -> io::Result<Value> {
    let paired = report::paired(trace)?;
    let memory = Run::scripted(false, trace)?.week()?;
    let mixed = if mixed {
        Run::scripted(true, trace)?.week()?
    } else {
        json!({"blocked":"synthetic_mixed_permission_required"})
    };
    Ok(
        json!({"materials":timeline::materials(timeline::Brief::Original), "model":"decay",
        "paired":paired, "memory":memory, "mixed":mixed}),
    )
}

struct Book {
    lexicon: Lexicon,
    scope: String,
    notes: Documents,
    #[cfg(target_os = "linux")]
    cards: Documents,
    #[cfg(target_os = "linux")]
    sparks: Option<m9::Approved>,
    #[cfg(target_os = "linux")]
    guide: &'static str,
}

impl Book {
    fn new(cards: Documents) -> io::Result<Self> {
        let lexicon = timeline::lexicon(&cards)?;
        let scope = revision(&serde_json::to_string(&cards)?);
        Ok(Self {
            lexicon,
            scope,
            notes: Documents::new(),
            #[cfg(target_os = "linux")]
            cards,
            #[cfg(target_os = "linux")]
            sparks: None,
            #[cfg(target_os = "linux")]
            guide: timeline::GUIDE,
        })
    }
}

struct Poll {
    cycle: Cycle,
    offer: Option<Offer>,
    enabled: bool,
    repeated: bool,
    #[cfg(target_os = "linux")]
    bound: Option<(String, Value)>,
}

struct Grant {
    proof: Proof,
    envelope: Box<Envelope>,
    row: Value,
}

struct Run {
    book: Book,
    timeline: Timeline,
    ledger: Ledger,
    history: History,
    salt: [u8; 32],
    mixed: bool,
    report: Summary,
    #[cfg(target_os = "linux")]
    m9: Option<m9::Study>,
}

impl Run {
    fn scripted(mixed: bool, trace: bool) -> io::Result<Self> {
        let db = Connection::open_in_memory().map_err(Failure::from)?;
        Ok(Self {
            book: Book::new(timeline::fixed_cards())?,
            timeline: Timeline::new(),
            ledger: Ledger::new(db, false)?,
            history: History::default(),
            salt: [42; 32],
            mixed,
            report: Summary::new(trace),
            #[cfg(target_os = "linux")]
            m9: None,
        })
    }

    fn evaluate(&mut self, clock: Clock, frame: &Frame) -> io::Result<Cycle> {
        let notes = self.timeline.notes(&self.book.notes);
        let scan = timeline::scan(
            &notes,
            self.mixed.then_some(&self.timeline.feeds),
            &self.salt,
        );
        #[cfg(target_os = "linux")]
        if let Some(study) = &self.m9 {
            return study.project(
                &mut self.history,
                &self.book.lexicon,
                scan,
                clock,
                frame,
                self.book.sparks.as_ref(),
            );
        }
        project(&mut self.history, &self.book.lexicon, scan, clock, frame)
    }

    fn week(mut self) -> io::Result<Value> {
        for index in 0..SCANS {
            self.step(index * STEP)?;
        }
        self.ledger.advance(WEEK)?;
        self.ledger.verify_close()?;
        Ok(self.report.finish())
    }

    fn poll(&mut self, offset: u64, blocked: Option<&'static str>) -> io::Result<Poll> {
        let clock = self.ledger.advance(offset)?;
        #[allow(unused_mut)]
        let mut arrivals = self.timeline.expose(offset);
        #[cfg(target_os = "linux")]
        let checkpoint = if let Some(study) = self.m9.as_mut() {
            if offset == m9::FIRST {
                self.timeline
                    .released
                    .insert("returns".into(), m9::LINK.into());
                arrivals.0 += 1;
            }
            if offset == m9::SECOND {
                arrivals.0 += 1;
            }
            study
                .advance(offset, self.book.sparks.as_ref())?
                .then(|| study.checkpoint(&self.book.scope))
        } else {
            None
        };
        #[cfg(not(target_os = "linux"))]
        let checkpoint = None;
        let frame = self.ledger.state.frame();
        let cycle = self.evaluate(clock, &frame)?;
        let repeated = self.book.lexicon.issue_shadow(&cycle, &frame).is_some();
        let blocked = blocked.or(self.ledger.blocked()?);
        let enabled = blocked.is_none();
        let offer = if enabled {
            self.ledger.offer(&cycle, &self.book.scope)
        } else {
            self.ledger.state.cancel();
            None
        };
        self.report
            .scan(&cycle, offer, arrivals, &frame, repeated, blocked)?;
        #[cfg(target_os = "linux")]
        let bound = if offer.is_some()
            && let Some(study) = &self.m9
        {
            Some((
                self.book.scope.clone(),
                study.extension(&self.book, &self.history, &self.salt, &cycle)?,
            ))
        } else {
            None
        };
        self.ledger.checkpoint_with(checkpoint)?;
        Ok(Poll {
            #[cfg(target_os = "linux")]
            bound,
            cycle,
            offer,
            enabled,
            repeated,
        })
    }

    fn claim(&mut self, poll: &Poll) -> io::Result<Option<Grant>> {
        let Some(offer) = poll.offer.filter(|_| poll.enabled) else {
            return Ok(None);
        };
        let offset = poll.cycle.summary.clock.at - timeline::START;
        let frozen = self.ledger.advance(offset)?;
        let frame = self.ledger.state.frame();
        let claim = self.evaluate(frozen, &frame)?;
        #[cfg(target_os = "linux")]
        if let Some((scope, expected)) = &poll.bound {
            let study = self
                .m9
                .as_ref()
                .ok_or_else(|| io::Error::other("study_changed"))?;
            if *scope != self.book.scope
                || *expected != study.extension(&self.book, &self.history, &self.salt, &claim)?
            {
                self.ledger.state.cancel();
                self.ledger.checkpoint()?;
                return Ok(None);
            }
        }
        let granted = self.ledger.claim(&self.book, offer.offer_id, &claim)?;
        let Reply::Granted {
            context,
            envelope: Some(envelope),
            ..
        } = granted
        else {
            return Err(io::Error::other("claim_rejected"));
        };
        if self.ledger.state.model.spent != frame.spent + 1
            || Target::winner(&claim) != Target::winner(&poll.cycle)
            || !envelope.refs.iter().any(|r| r.channel == "memory")
        {
            return Err(io::Error::other("inconsistent_grant"));
        }
        #[allow(unused_mut)]
        let mut row = json!({"at":offset,"offer":offer.offer_id,"generation":context.generation,
            "envelope":envelope,"debit":1,"spent_today":self.ledger.state.model.spent,
            "same_issue":poll.repeated});
        #[cfg(target_os = "linux")]
        if let Some((scope, extension)) = &poll.bound {
            row["scope"] = json!(scope);
            row["envelope"]["spark"] = extension.clone();
        }
        self.report.pending = Some(row.clone());
        Ok(Some(Grant {
            proof: context,
            envelope,
            row,
        }))
    }

    fn settle(&mut self, mut grant: Grant, outcome: Completion, retry: bool) -> io::Result<()> {
        let spark = Some(grant.envelope.spark_id);
        let receipt = self
            .ledger
            .settle(&self.book, &grant.proof, spark, outcome)?;
        if retry {
            // Intentional offline retry must neither acquire nor learn again.
            let second = self
                .ledger
                .settle(&self.book, &grant.proof, spark, outcome)?;
            if serde_json::to_value(&receipt)? != serde_json::to_value(&second)? {
                return Err(io::Error::other("receipt_mismatch"));
            }
        }
        #[cfg(target_os = "linux")]
        if outcome != Completion::NoFeedback
            && let Some(study) = &mut self.m9
        {
            study.baseline = Some(self.history.serial);
        }
        grant.row["receipt"] = json!(receipt);
        grant.row["threshold_after"] = json!(self.ledger.state.model.threshold);
        grant.row["duplicate_receipt"] = json!(retry);
        self.report.pending = None;
        grant.row["feedback_accepted"] = json!(outcome != Completion::NoFeedback);
        self.report.wakes.push(grant.row);
        Ok(())
    }

    fn step(&mut self, offset: u64) -> io::Result<()> {
        let poll = self.poll(offset, None)?;
        if let Some(grant) = self.claim(&poll)? {
            self.settle(grant, script(self.report.wakes.len()), true)?;
        }
        Ok(())
    }
}

fn project(
    history: &mut History,
    lexicon: &Lexicon,
    scan: reverie_core::projection::history::Scan<'_>,
    clock: Clock,
    frame: &Frame,
) -> io::Result<Cycle> {
    let cycle = if scan.feeds.is_some() {
        history.synthetic_mixed(lexicon, scan, clock, frame)
    } else {
        history.observe_at(lexicon, scan, clock, Some(clock.elapsed_s), Some(frame))
    }
    .map_err(|_| io::Error::other("invalid_experiment_scan"))?;
    let mut winners = cycle
        .candidates
        .iter()
        .filter(|c| c.reason == Reason::Winner);
    if let Some(winner) = winners.next()
        && (winners.next().is_some()
            || !cycle.evidence.iter().any(|e| {
                e.selected
                    && e.channel == Channel::Memory
                    && winner.cards.contains(&e.card)
                    && winner.origins.contains(&e.origin)
            }))
    {
        return Err(io::Error::other("unsupported_winner"));
    }
    Ok(cycle)
}

fn script(index: usize) -> Completion {
    use Completion::*;
    [
        Explore,
        Reflect,
        Dismiss,
        Defer { seconds: 3 * DAY },
        ReachOut,
        Dismiss,
        Reflect,
    ][index]
}
