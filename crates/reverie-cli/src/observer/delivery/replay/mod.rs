//! One experiment per invocation. Never select a normal home or accept clock
//! readings, source files, commands or arbitrary events from a participant.
mod clock;
mod ledger;
mod report;
#[cfg(test)]
mod tests;
mod timeline;

use clap::Subcommand;
use reverie_core::delivery::{Completion, Frame, Target};
use reverie_core::projection::history::{Clock, Cycle, History};
use reverie_core::projection::{Lexicon, revision};
use reverie_core::{Channel, DAY, Reason};
use rusqlite::Connection;
use serde_json::{Value, json};
use std::io;
use std::time::Instant;

use super::protocol::Reply;
use crate::observer::store::Failure;
use ledger::Ledger;
use report::Summary;
use timeline::{Documents, SCANS, STEP, Timeline, WEEK};

#[derive(Subcommand)]
pub(crate) enum Replay {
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
    Ok(json!({"materials":timeline::materials(), "model":"decay",
        "paired":paired, "memory":memory, "mixed":mixed}))
}

struct Book {
    lexicon: Lexicon,
    scope: String,
    notes: Documents,
    cards: Documents,
}

impl Book {
    fn new(cards: Documents) -> io::Result<Self> {
        let lexicon = timeline::lexicon(&cards)?;
        let scope = revision(&serde_json::to_string(&cards)?);
        Ok(Self {
            lexicon,
            scope,
            notes: Documents::new(),
            cards,
        })
    }
}

struct Run {
    book: Book,
    timeline: Timeline,
    ledger: Ledger,
    history: History,
    salt: [u8; 32],
    mixed: bool,
    report: Summary,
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
        })
    }

    fn evaluate(&mut self, clock: Clock, frame: &Frame) -> io::Result<Cycle> {
        let notes = self.timeline.notes(&self.book.notes);
        let scan = timeline::scan(
            &notes,
            self.mixed.then_some(&self.timeline.feeds),
            &self.salt,
        );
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

    fn step(&mut self, offset: u64) -> io::Result<()> {
        let clock = self.ledger.advance(offset)?;
        let arrivals = self.timeline.expose(offset);
        let frame = self.ledger.state.frame();
        let cycle = self.evaluate(clock, &frame)?;
        let offer = self.ledger.offer(&cycle, &self.book.scope);
        let repeated = self.book.lexicon.issue_shadow(&cycle, &frame).is_some();
        let available = self.ledger.remaining()?;
        self.report
            .scan(&cycle, offer, arrivals, frame.spent, repeated, available)?;
        if let Some(offer) = offer
            && available
        {
            let frozen = self.ledger.advance(offset)?;
            let claim = self.evaluate(frozen, &frame)?;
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
                || Target::winner(&claim) != Target::winner(&cycle)
                || !envelope.refs.iter().any(|r| r.channel == "memory")
            {
                return Err(io::Error::other("inconsistent_grant"));
            }
            let outcome = script(self.report.wakes.len());
            let receipt =
                self.ledger
                    .settle(&self.book, &context, Some(envelope.spark_id), outcome)?;
            // The retry is intentional. It must neither acquire nor learn again.
            let retry =
                self.ledger
                    .settle(&self.book, &context, Some(envelope.spark_id), outcome)?;
            if serde_json::to_value(&receipt)? != serde_json::to_value(&retry)? {
                return Err(io::Error::other("receipt_mismatch"));
            }
            self.report.wakes.push(json!({"at":offset,"offer":offer.offer_id,"generation":context.generation,
                "envelope":envelope,"debit":1,"spent_today":self.ledger.state.model.spent,"receipt":receipt,
                "threshold_after":self.ledger.state.model.threshold,"same_issue":repeated,"duplicate_receipt":true}));
        }
        self.ledger.checkpoint()?;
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
