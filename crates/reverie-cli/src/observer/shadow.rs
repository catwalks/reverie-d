//! Compare observed polls with operator-supplied times. No schedule access,
//! inferred grants, counterfactual feedback or correction for unobserved time.
use std::collections::BTreeMap;
use std::io::{self, Write};

use clap::Args;
use reverie_core::projection::Decision;
use reverie_core::projection::history::Summary;
use serde::Serialize;

use super::{home, location, preview, store, wall};

#[derive(Args)]
pub(crate) struct Shadow {
    /// Existing routine wake in Unix seconds. Repeat for each wake.
    #[arg(long, value_name = "SECONDS")]
    wake: Vec<u64>,
    /// Maximum time difference on either side for an overlap, in seconds.
    #[arg(long, default_value_t = 300)]
    window: u64,
    /// Print JSON, including the wall time of every proposed poll.
    #[arg(long)]
    json: bool,
}

#[derive(Serialize)]
struct Comparison {
    polls: usize,
    first_wall: Option<u64>,
    last_wall: Option<u64>,
    decisions: BTreeMap<String, usize>,
    proposed_polls: Vec<u64>,
    window_s: u64,
    routine_wakes: usize,
    wakes_near_proposal: usize,
    wakes_without_poll: usize,
    proposals_near_wake: usize,
}

fn near(times: &[u64], time: u64, window: u64) -> bool {
    let i = times.partition_point(|&t| t < time.saturating_sub(window));
    times.get(i).is_some_and(|&t| t.abs_diff(time) <= window)
}

impl Shadow {
    fn compare(&mut self, rows: Vec<Summary>) -> Comparison {
        let mut polls = vec![];
        let mut proposed = vec![];
        let mut decisions = BTreeMap::new();
        for row in rows {
            polls.push(row.clock.wall);
            *decisions.entry(preview::label(row.decision)).or_default() += 1;
            if row.decision == Decision::Proposed {
                proposed.push(row.clock.wall);
            }
        }
        polls.sort_unstable();
        proposed.sort_unstable();
        self.wake.sort_unstable();
        self.wake.dedup();
        Comparison {
            polls: polls.len(),
            first_wall: polls.first().copied(),
            last_wall: polls.last().copied(),
            decisions,
            window_s: self.window,
            routine_wakes: self.wake.len(),
            wakes_near_proposal: self
                .wake
                .iter()
                .filter(|&&t| near(&proposed, t, self.window))
                .count(),
            wakes_without_poll: self
                .wake
                .iter()
                .filter(|&&t| !near(&polls, t, self.window))
                .count(),
            proposals_near_wake: proposed
                .iter()
                .filter(|&&t| near(&self.wake, t, self.window))
                .count(),
            proposed_polls: proposed,
        }
    }

    pub(crate) fn run(mut self) -> io::Result<()> {
        let location = location()?;
        let owner = home::authority(&location)?;
        if owner.delivery().enabled() {
            return Err(io::Error::other("observation_only_required"));
        }
        let report = self.compare(store::shadow(&location, &owner, wall()?)?);
        let mut out = io::stdout().lock();
        if self.json {
            serde_json::to_writer(&mut out, &report)?;
            writeln!(out)
        } else {
            writeln!(
                out,
                "polls={} proposed={} routine_wakes={} window_s={}",
                report.polls,
                report.proposed_polls.len(),
                report.routine_wakes,
                report.window_s
            )?;
            writeln!(
                out,
                "wakes_near_proposal={} wakes_without_poll={} proposals_near_wake={}",
                report.wakes_near_proposal, report.wakes_without_poll, report.proposals_near_wake
            )?;
            for (decision, count) in report.decisions {
                writeln!(out, "{decision}={count}")?;
            }
            Ok(())
        }
    }
}
