//! A single foreground observer, with no consumer, grant, or feedback path.
mod store;

use std::fs::{File, TryLockError};
use std::io::{self, Write};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use reverie_core::projection::history::{Cycle, Reading, Summary};
use serde::Serialize;

use crate::files::Location;
use crate::{home, preview};

fn wall() -> io::Result<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .map_err(|_| io::Error::other("invalid_clock"))
}

fn location() -> io::Result<Location> {
    Location::home(false).map_err(|_| io::Error::other("invalid_home"))
}

fn acquire(home: &Location) -> io::Result<File> {
    let lock = home
        .daemon_lock(true)
        .ok()
        .flatten()
        .ok_or_else(|| io::Error::other("invalid_daemon_lock"))?;
    lock.try_lock().map_err(|e| match e {
        TryLockError::WouldBlock => io::Error::other("daemon_already_running"),
        _ => io::Error::other("invalid_daemon_lock"),
    })?;
    Ok(lock)
}

fn running(home: &Location) -> io::Result<bool> {
    let Some(lock) = home
        .daemon_lock(false)
        .map_err(|_| io::Error::other("invalid_daemon_lock"))?
    else {
        return Ok(false);
    };
    match lock.try_lock_shared() {
        Ok(()) => Ok(false),
        Err(TryLockError::WouldBlock) => Ok(true),
        Err(_) => Err(io::Error::other("invalid_daemon_lock")),
    }
}

fn poll(location: &Location, reading: Reading) -> io::Result<(Cycle, u64)> {
    let owner = home::authority(location)?;
    let notes = owner.notes(location)?;
    let cycle = store::observe(location, &owner, &notes, reading)?;
    Ok((cycle, owner.limits().interval_s))
}

pub fn run(once: bool, json: bool) -> io::Result<()> {
    let location = location()?;
    home::authority(&location)?;
    let _lock = acquire(&location)?;
    let start = Instant::now();
    let mut previous = None;
    loop {
        let tick = start.elapsed().as_secs();
        let reading = Reading {
            wall: wall()?,
            elapsed: previous.map(|then| tick - then),
        };
        let before = Instant::now();
        let mut result = None;
        let allocations = allocation_counter::measure(|| {
            result = Some(poll(&location, reading));
        });
        let (cycle, interval) = result.unwrap()?;
        eprintln!(
            "cost observation: {} us, {} B peak Rust heap",
            before.elapsed().as_micros(),
            allocations.bytes_max
        );
        {
            let mut out = io::stdout().lock();
            if json {
                serde_json::to_writer(&mut out, &cycle)?;
                writeln!(out)?;
            } else {
                show(&mut out, &cycle)?;
            }
            out.flush()?;
        }
        if once {
            return Ok(());
        }
        previous = Some(tick);
        // Wait from completion. Never issue a catch-up burst after sleep.
        std::thread::sleep(Duration::from_secs(interval));
    }
}

fn line(out: &mut impl Write, s: &Summary) -> io::Result<()> {
    write!(
        out,
        "at={} elapsed={}s {}  {}  traces={} rejected={} proposed_score={}",
        s.clock.at,
        s.clock.elapsed_s,
        preview::label(s.clock.timing),
        preview::label(s.decision),
        s.traces,
        s.rejected,
        s.proposed_score
            .map_or_else(|| "-".into(), |v| format!("{v:.3}"))
    )?;
    for (reason, count) in &s.rejection_reasons {
        write!(out, " {}={count}", preview::label(reason))?;
    }
    writeln!(out)
}

fn show(out: &mut impl Write, c: &Cycle) -> io::Result<()> {
    writeln!(
        out,
        "mode={} model={} threshold={:.2}",
        c.mode,
        preview::label(c.model),
        c.threshold
    )?;
    let s = &c.summary;
    line(out, s)?;
    let a = &s.activity;
    writeln!(
        out,
        "files={} origins={} first_seen={} sampled={} pending={} replayed={} expired={} removed={} pruned={} suppressed={}",
        s.counts.files,
        s.counts.origins,
        a.first_seen,
        a.sampled,
        a.pending,
        a.replayed,
        a.expired,
        a.removed,
        a.pruned,
        a.suppressed
    )?;
    if s.clock.grace_until > s.clock.at {
        writeln!(out, "grace_remaining={}s", s.clock.grace_until - s.clock.at)?;
    }
    for e in &c.evidence {
        writeln!(
            out,
            "{}  {}  memory@{}  age={}s signal={:.3} selected={}",
            e.origin.as_str(),
            e.card,
            e.at,
            s.clock.at - e.at,
            e.signal,
            e.selected
        )?;
    }
    preview::candidates(out, &c.candidates)
}

#[derive(Serialize)]
struct Status {
    mode: &'static str,
    running: bool,
    state: &'static str,
    last: Option<Box<Cycle>>,
    recent: Vec<Summary>,
}

pub fn status(json: bool) -> io::Result<()> {
    let location = location()?;
    let owner = home::authority(&location)?;
    let running = running(&location)?;
    let (state, last, recent) = match store::status(&location, &owner, wall()?)? {
        store::Snapshot::Empty => ("unobserved", None, vec![]),
        store::Snapshot::NeedsScan => ("needs_scan", None, vec![]),
        store::Snapshot::Observed(cycle, prior) => ("observed", Some(cycle), prior),
    };
    let mut out = io::stdout().lock();
    if json {
        serde_json::to_writer(
            &mut out,
            &Status {
                mode: "observation_only",
                running,
                state,
                last,
                recent,
            },
        )?;
        writeln!(out)
    } else {
        writeln!(out, "observer running={running} state={state}")?;
        if let Some(current) = last {
            show(&mut out, &current)?;
            if !recent.is_empty() {
                writeln!(out, "Earlier decisions (newest first)")?;
                for s in recent {
                    line(&mut out, &s)?;
                }
            }
        }
        Ok(())
    }
}
