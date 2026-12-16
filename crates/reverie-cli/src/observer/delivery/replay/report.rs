use std::collections::BTreeMap;
use std::io;

use reverie_core::Reason;
use reverie_core::delivery::{Offer, Target};
use reverie_core::projection::experiment::{Arm, Report, Series};
use reverie_core::projection::history::{Cycle, History};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::timeline::{self, Documents, SCANS, STEP, Timeline};

pub(super) fn paired(trace: bool) -> io::Result<Value> {
    let mut timeline = Timeline::new();
    let lexicon = timeline::lexicon(&timeline::fixed_cards())?;
    let mut history = History::default();
    let mut series = Series::default();
    let mut report = Report::default();
    let mut reasons = BTreeMap::<Arm, BTreeMap<Reason, usize>>::new();
    let mut labels = Vec::new();
    let mut rows = Vec::new();
    let mut digest = Sha256::new();
    let mut previous = None;
    for index in 0..SCANS {
        let offset = index * STEP;
        timeline.expose(offset);
        let notes = timeline.notes(&Documents::new());
        let scan = timeline::scan(&notes, Some(&timeline.feeds), &[42; 32]);
        let reading = timeline::reading(offset, previous.replace(offset));
        let (cycle, poll) = series
            .observe(&mut history, &lexicon, scan, reading, None)
            .map_err(|_| io::Error::other("paired_scan_failed"))?;
        report
            .include(reading.wall, &poll)
            .map_err(|_| io::Error::other("paired_report_failed"))?;
        for (arm, finding) in &poll.arms {
            let counts = reasons.entry(*arm).or_default();
            for (reason, n) in &finding.rejections {
                *counts.entry(*reason).or_default() += n;
            }
        }
        let winner = Target::winner(&cycle);
        if let Some((label, topic)) = timeline.labels.get(&offset) {
            labels.push(json!({"at":offset,"label":label,"topic":topic,
                "topic_supported":cycle.evidence.iter().any(|e|e.card==*topic),
                "winner":winner.as_ref().map(|t|&t.cards),"decision":cycle.summary.decision,
                "sources":cycle.summary.activity.external}));
        }
        let row = json!({"at":offset,"arms":poll.arms,
            "rejections":poll.arms.iter().map(|(arm,f)|(*arm,&f.rejections)).collect::<BTreeMap<_,_>>()});
        digest.update(serde_json::to_vec(&row)?);
        if trace {
            rows.push(row);
        }
    }
    Ok(
        json!({"observation":report, "rejections":reasons, "labels":labels,
        "decisions_sha256":format!("{:x}",digest.finalize()),"trace":rows}),
    )
}

#[derive(Default)]
pub(super) struct Summary {
    pub scans: u64,
    proposed: usize,
    repeated: usize,
    previous: Option<String>,
    recurrence: usize,
    pruned: usize,
    blocked: usize,
    rejections: BTreeMap<Reason, usize>,
    pub wakes: Vec<Value>,
    trace: Option<Vec<Value>>,
    digest: Sha256,
}

impl Summary {
    #[cfg(test)]
    pub fn rows(&self) -> &[Value] {
        self.trace.as_deref().unwrap()
    }
    pub fn new(trace: bool) -> Self {
        Self {
            trace: trace.then(Vec::new),
            ..Self::default()
        }
    }

    pub fn scan(
        &mut self,
        cycle: &Cycle,
        offer: Option<Offer>,
        arrivals: (usize, usize),
        spent: usize,
        repeated: bool,
        available: bool,
    ) -> io::Result<()> {
        self.scans += 1;
        self.pruned += cycle.summary.activity.pruned;
        self.recurrence += usize::from(repeated);
        let winner = Target::winner(cycle);
        self.previous = if let Some(winner) = winner {
            self.proposed += 1;
            self.repeated += usize::from(self.previous.as_ref() == Some(&winner.issue));
            self.blocked += usize::from(!available);
            Some(winner.issue)
        } else {
            None
        };
        for (reason, n) in &cycle.summary.rejection_reasons {
            *self.rejections.entry(*reason).or_default() += n;
        }
        let row = json!({"at":cycle.summary.clock.at-timeline::START,"arrivals":arrivals,"offer":offer,
            "spent":spent,"decision":cycle.summary.decision,"threshold":cycle.threshold,
            "candidates":cycle.candidates,"pruned":cycle.summary.activity.pruned,
            "issue_shadow":repeated,"dispatch_enabled":available});
        self.digest.update(serde_json::to_vec(&row)?);
        if let Some(trace) = &mut self.trace {
            trace.push(row)
        }
        Ok(())
    }

    pub fn finish(self) -> Value {
        json!({"scheduled_scans":self.scans,"virtual_seconds":self.scans*STEP,
            "proposals":self.proposed,"silent":self.scans as usize-self.proposed,
            "consecutive_same_issue":self.repeated,"recurrence_flags":self.recurrence,"pruned_traces":self.pruned,
            "blocked_proposals":self.blocked,"rejections":self.rejections,
            "decisions_sha256":format!("{:x}",self.digest.finalize()),
            "grants":self.wakes.len(),"wakes":self.wakes,"trace":self.trace})
    }
}
