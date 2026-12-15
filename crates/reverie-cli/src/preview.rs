use std::io::{self, Write};

use reverie_core::Reason;
use reverie_core::projection::{Report, Rule};

use crate::home;

pub(crate) fn label(value: impl serde::Serialize) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(name)) => name,
        _ => unreachable!("only fixed enum labels are rendered"),
    }
}

fn limit(value: Option<usize>) -> String {
    value.map_or_else(|| "unset".into(), |n| n.to_string())
}

fn text(out: &mut impl Write, report: &Report, trace: bool) -> io::Result<()> {
    let a = &report.assumptions;
    writeln!(
        out,
        "projection=v{} model={} mode={} threshold={:.2} signal_cap={:.2}",
        report.projection,
        label(report.model),
        report.mode,
        report.threshold,
        report.signal_cap
    )?;
    writeln!(
        out,
        "assumed time={} evidence={} habituation={:.2} active_writer={} budget_used={} random_modulation={}",
        a.virtual_time,
        a.initial_evidence,
        a.initial_habituation,
        a.active_writer,
        a.budget_used,
        a.random_modulation
    )?;
    if trace {
        let b = &report.gate;
        writeln!(
            out,
            "paused={} quiet={} daily_limit={} absolute_limit={}",
            b.paused,
            b.quiet,
            limit(b.daily_limit),
            limit(b.absolute_limit)
        )?;
        let c = &report.counts;
        writeln!(
            out,
            "files={} fragments={} excluded_blocks={} empty={} origins={} duplicates={} checked={} ambiguous_tasks={}",
            c.files,
            c.fragments,
            c.excluded_blocks,
            c.empty,
            c.origins,
            c.duplicates,
            c.checked,
            c.ambiguous_tasks
        )?;
        writeln!(
            out,
            "ambiguous_aliases={} unresolved_links={} inactive_edges={} requires_open_task={} fallbacks={}",
            c.ambiguous_aliases,
            c.unresolved_links,
            c.inactive_edges,
            c.requires_open_task,
            c.fallbacks
        )?;
        for m in &report.matches {
            let status = if m.selected {
                "selected"
            } else if m.rule == Rule::Fallback {
                "diagnostic_only"
            } else {
                "weaker_or_tied"
            };
            writeln!(
                out,
                "{}  {}  {}  {}  {:.2}  {}  {}@{}",
                m.origin.as_str(),
                m.card,
                label(m.fragment),
                label(m.rule),
                m.signal,
                status,
                label(m.channel),
                m.at
            )?;
        }
        candidates(out, &report.candidates)?;
    }
    if let Some(p) = &report.preview {
        writeln!(
            out,
            "preview  {:.2}  {}",
            p.candidate.score,
            p.candidate.origins.join(" ")
        )?;
        for (id, body) in p.candidate.cards.iter().zip(&p.approved_text) {
            writeln!(out, "[{id}] {body}")?;
        }
        Ok(())
    } else {
        writeln!(out, "quiet  {}", label(report.decision))
    }
}

pub(crate) fn candidates(
    out: &mut impl Write,
    scores: &[reverie_core::projection::Score],
) -> io::Result<()> {
    for c in scores {
        if c.emergency {
            write!(out, "emergency ")?;
        }
        let reason = if c.reason == Reason::Winner {
            "proposed".into()
        } else {
            label(c.reason)
        };
        writeln!(
            out,
            "{}  {:.2}  {}  activation={:.2} bonus={:.2} habituation={:.2}  {}",
            c.cards.join(" + "),
            c.score,
            reason,
            c.mean_activation,
            c.pair_bonus,
            c.mean_habituation,
            c.origins.join(" ")
        )?;
    }
    Ok(())
}

pub fn render(trace: bool, json: bool) -> io::Result<()> {
    let report = home::snapshot()?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    if json {
        serde_json::to_writer(&mut out, &report)?;
        writeln!(out)?;
    } else {
        text(&mut out, &report, trace)?;
    }
    out.flush()
}
