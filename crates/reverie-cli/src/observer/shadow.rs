//! Read-only comparisons of retained decisions. Never infer grants from polls
//! or simulate feedback from the alternative policy.
use std::collections::BTreeMap;
use std::io::{self, Write};

use clap::Args;
use reverie_core::projection::Decision;
use reverie_core::projection::history::{IssueChange, Summary};
use serde::{Deserialize, Serialize};

use super::{home, location, preview, store, wall};

#[derive(Args)]
pub(crate) struct Shadow {
    /// Compare paired observation-only polls from an opted-in experiment.
    #[arg(long, conflicts_with_all = ["issue", "wake", "window"])]
    channels: bool,
    /// Review issue-level deduplication on coordinated polls and actual grants.
    #[arg(long, conflicts_with_all = ["wake", "window"])]
    issue: bool,
    /// Existing routine wake in Unix seconds. Repeat for each wake.
    #[arg(long, value_name = "SECONDS")]
    wake: Vec<u64>,
    /// Maximum time difference on either side for an overlap, in seconds.
    #[arg(long, default_value_t = 300)]
    window: u64,
    /// Print the selected report as JSON.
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
    fn compare(&mut self, rows: impl IntoIterator<Item = Summary>) -> Comparison {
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
        super::lifecycle::maintenance::access(&location)?;
        let owner = home::authority(&location)?;
        if !self.issue && owner.delivery().enabled() {
            return Err(io::Error::other("observation_only_required"));
        }
        if self.channels {
            return super::experiment::report(&location, &owner, wall()?, self.json);
        }
        let rows = store::shadow(&location, &owner, wall()?)?;
        super::lifecycle::maintenance::access(&location)?;
        let mut out = io::stdout().lock();
        if self.issue {
            return IssueReport::new(owner.mode(), rows)?.render(&mut out, self.json);
        }
        let report = self.compare(rows.into_iter().map(|r| r.summary));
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

// Keep the scope fingerprint off the wire. Only new, tagged samples can
// distinguish an agreement from an older decision that was never compared.
#[derive(Serialize, Deserialize)]
pub(super) struct IssueSample {
    pub scope: String,
    #[serde(flatten)]
    pub stage: Stage,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub change: Option<IssueChange>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
pub(super) enum Stage {
    Poll,
    Grant { generation: u64 },
}

#[derive(Default, Serialize)]
struct Counts {
    total: usize,
    would_suppress: usize,
    would_replace: usize,
}

#[derive(Serialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum Action {
    WouldSuppress,
    WouldReplace { replacement_score: f64 },
}

#[derive(Serialize)]
struct Difference {
    wall: u64,
    #[serde(flatten)]
    stage: Stage,
    score: f64,
    support_count: usize,
    #[serde(flatten)]
    action: Action,
}

#[derive(Serialize)]
struct IssueReport {
    mode: &'static str,
    polls: usize,
    proposals: Counts,
    grants: Counts,
    disagreements: Vec<Difference>,
}

impl IssueReport {
    fn new(mode: &'static str, rows: Vec<store::Recorded<Summary>>) -> store::Result<Self> {
        let mut report = Self {
            mode,
            polls: 0,
            proposals: Counts::default(),
            grants: Counts::default(),
            disagreements: vec![],
        };
        for row in rows {
            let Some(sample) = row.issue else { continue };
            let counts = match sample.stage {
                Stage::Poll => {
                    report.polls += 1;
                    if row.summary.decision != Decision::Proposed {
                        continue;
                    }
                    &mut report.proposals
                }
                Stage::Grant { .. } => &mut report.grants,
            };
            counts.total += 1;
            let Some(change) = sample.change else {
                continue;
            };
            let action = match change.replacement_score {
                Some(replacement_score) => {
                    counts.would_replace += 1;
                    Action::WouldReplace { replacement_score }
                }
                None => {
                    counts.would_suppress += 1;
                    Action::WouldSuppress
                }
            };
            report.disagreements.push(Difference {
                wall: row.summary.clock.wall,
                stage: sample.stage,
                score: row.summary.proposed_score.ok_or(store::INVALID)?,
                support_count: change.support_count,
                action,
            });
        }
        Ok(report)
    }

    fn render(&self, out: &mut impl Write, json: bool) -> io::Result<()> {
        if json {
            serde_json::to_writer(&mut *out, self)?;
            return writeln!(out);
        }
        writeln!(out, "issue shadow mode={} polls={}", self.mode, self.polls)?;
        for (label, counts) in [("proposals", &self.proposals), ("grants", &self.grants)] {
            writeln!(
                out,
                "{label}={} would_suppress={} would_replace={}",
                counts.total, counts.would_suppress, counts.would_replace
            )?;
        }
        for d in &self.disagreements {
            write!(
                out,
                "wall={} score={:.6} support_count={} ",
                d.wall, d.score, d.support_count
            )?;
            match d.stage {
                Stage::Poll => write!(out, "stage=poll ")?,
                Stage::Grant { generation } => write!(out, "stage=grant generation={generation} ")?,
            }
            match d.action {
                Action::WouldSuppress => writeln!(out, "would_suppress")?,
                Action::WouldReplace { replacement_score } => writeln!(
                    out,
                    "would_replace replacement_score={replacement_score:.6}"
                )?,
            }
        }
        Ok(())
    }
}
