//! One foreground observer. Writers are an explicit owner opt-in.
pub(crate) mod delivery;
mod experiment;
pub(crate) mod lifecycle;
pub(crate) mod service;
mod shadow;
pub(crate) use experiment::Review;
mod somatic;
mod store;
pub(crate) mod trial;
pub(crate) use shadow::Shadow;

use std::fs::{File, TryLockError};
use std::io::{self, Write};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use reverie_core::projection::history::{Cycle, Reading, Summary};
use serde::Serialize;

use crate::files::Location;
use crate::{home, preview};

fn wall() -> io::Result<u64> {
    #[cfg(test)]
    if let Some(now) = lifecycle::tests::CLOCK.get() {
        return Ok(now);
    }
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

fn poll(
    location: &Location,
    session: &mut experiment::Session,
    recover: bool,
    read_clock: impl FnOnce() -> io::Result<Reading>,
    sample: impl FnOnce(reverie_core::projection::somatic::Metric) -> Option<f64>,
) -> io::Result<(Cycle, Option<u64>)> {
    let owner = home::authority(location)?;
    if recover && !owner.recovery().managed() {
        return Err(io::Error::other("recovery_disabled"));
    }
    if owner.delivery().enabled() {
        return Err(io::Error::other("delivery_mode_changed (restart daemon)"));
    }
    lifecycle::attempt(location, &owner, |ledger| {
        let notes = owner
            .notes(location)
            .map_err(|e| store::Failure::input(e, store::BAD_NOTES))?;
        if owner.somatic().is_some() {
            ledger.check_source(location, &owner)?;
        }
        let ratio = owner
            .somatic()
            .filter(|policy| owner.cards.permits_metric(policy))
            .and_then(|policy| sample(policy.metric));
        let reading = read_clock().map_err(|_| store::Failure("invalid_clock"))?;
        let (cycle, exhausted) = store::observe(location, &owner, &notes, reading, ratio, session)?;
        Ok((cycle, (!exhausted).then_some(owner.limits().interval_s)))
    })
}

pub fn run(once: bool, json: bool, recover: bool) -> io::Result<()> {
    run_at(location()?, once, json, recover)
}

fn run_at(location: Location, once: bool, json: bool, recover: bool) -> io::Result<()> {
    lifecycle::maintenance::schedule(&location)?;
    lifecycle::permitted(&location)?;
    let owner = home::authority(&location)?;
    if recover && !owner.recovery().managed() {
        return Err(io::Error::other("recovery_disabled"));
    }
    let _lock = acquire(&location)?;
    if owner.delivery().enabled() {
        lifecycle::preflight(&location, &owner)?;
        return delivery::run(&location, once, json);
    }
    let start = Instant::now();
    let mut previous = None;
    let mut session = experiment::Session::default();
    loop {
        let mut tick = 0;
        let before = Instant::now();
        let mut result = None;
        let allocations = allocation_counter::measure(|| {
            result = Some(poll(
                &location,
                &mut session,
                recover,
                || {
                    tick = start.elapsed().as_secs();
                    Ok(Reading {
                        wall: wall()?,
                        elapsed: previous.map(|then| tick - then),
                    })
                },
                somatic::read,
            ));
        });
        let (cycle, interval) = match result.unwrap() {
            Ok(result) => result,
            Err(error) => {
                let retry = error
                    .get_ref()
                    .and_then(|e| e.downcast_ref::<lifecycle::Wait>());
                let Some(wait) = retry.filter(|_| recover && !once) else {
                    return Err(error);
                };
                eprintln!("observation: {wait}");
                // A failed scan breaks continuous measurements, even if
                // the next successful read is only one second later.
                session = experiment::Session::default();
                previous = None;
                if wait_for_poll(&location, owner.recovery(), wait.seconds, true)? {
                    return Ok(());
                }
                continue;
            }
        };
        if location.service_ticket.is_none() {
            eprintln!(
                "cost observation: {} us, {} B peak Rust heap",
                before.elapsed().as_micros(),
                allocations.bytes_max
            );
            render(&cycle, json)?;
        }
        let Some(interval) = interval.filter(|_| !once) else {
            return Ok(());
        };
        previous = Some(tick);
        // Wait from completion. Never issue a catch-up burst after sleep.
        if wait_for_poll(&location, owner.recovery(), interval, false)? {
            return Ok(());
        }
    }
}

fn wait_for_poll(
    home: &Location,
    policy: reverie_core::recovery::Policy,
    seconds: u64,
    retry: bool,
) -> io::Result<bool> {
    let start = Instant::now();
    let start_wall = wall()?;
    let mut next_cleanup = lifecycle::maintenance::schedule(home)?;
    loop {
        let now = wall()?;
        if next_cleanup.is_some_and(|due| now >= due) {
            next_cleanup = lifecycle::maintenance::schedule(home)?;
        }
        if lifecycle::maintenance::closed(home)? {
            return Ok(true);
        }
        if lifecycle::stopped(home)? || policy.ended(now) || !service::authorized(home) {
            return Ok(true);
        }
        let elapsed = start.elapsed();
        let left = Duration::from_secs(seconds).saturating_sub(elapsed);
        if left.is_zero()
            || (!retry
                && reverie_core::recovery::poll_due(seconds, start_wall, now, elapsed.as_secs()))
        {
            return Ok(false);
        }
        std::thread::sleep(left.min(Duration::from_secs(1)));
    }
}

fn render(cycle: &Cycle, json: bool) -> io::Result<()> {
    let mut out = io::stdout().lock();
    if json {
        serde_json::to_writer(&mut out, cycle)?;
        writeln!(out)?;
    } else {
        show(&mut out, cycle)?;
    }
    out.flush()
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
    if s.proposed_emergency {
        write!(out, " proposed_emergency=true")?;
    }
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
    if let Some(status) = a.somatic {
        writeln!(out, "somatic memory_used_ratio={}", preview::label(status))?;
    }
    if let Some(f) = &a.external {
        writeln!(
            out,
            "external items={} admitted={} replayed={} duplicates={} stale={} withheld={} memory_echoes={}",
            f.items, f.admitted, f.replayed, f.duplicates, f.stale, f.withheld, f.memory_echoes
        )?;
    }
    if s.clock.grace_until > s.clock.at {
        writeln!(out, "grace_remaining={}s", s.clock.grace_until - s.clock.at)?;
    }
    for e in &c.evidence {
        if let Some(sample) = e.sample {
            write!(out, "ratio={:.4} ", sample.ratio)?;
        }
        writeln!(
            out,
            "{}  {}  {}@{}  age={}s signal={:.3} selected={}",
            e.origin.as_str(),
            e.card,
            preview::label(e.channel),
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
    #[serde(skip_serializing_if = "Option::is_none")]
    delivery: Option<delivery::View>,
}

pub fn status(json: bool) -> io::Result<()> {
    let location = location()?;
    lifecycle::maintenance::access(&location)?;
    let owner = home::authority(&location)?;
    let running = running(&location)?;
    let (snapshot, mut delivery) = store::status(&location, &owner, wall()?)?;
    lifecycle::maintenance::access(&location)?;
    if let Some(d) = &mut delivery
        && !running
        && d.writer.is_some()
    {
        d.uncertain = true;
    }
    let (state, last, recent) = match snapshot {
        store::Snapshot::Empty => ("unobserved", None, vec![]),
        store::Snapshot::NeedsScan => ("needs_scan", None, vec![]),
        store::Snapshot::Observed(cycle, prior) => ("observed", Some(cycle), prior),
    };
    let mut out = io::stdout().lock();
    if json {
        serde_json::to_writer(
            &mut out,
            &Status {
                mode: owner.mode(),
                delivery,
                running,
                state,
                last,
                recent,
            },
        )?;
        writeln!(out)
    } else {
        writeln!(out, "observer running={running} state={state}")?;
        if let Some(d) = delivery {
            let number = |id: Option<u64>| id.map_or_else(|| "-".into(), |n| n.to_string());
            writeln!(
                out,
                "delivery generation={} writer={} uncertain={} spark={} offer={} spent={} day={} threshold={:.3} exports_pending={}",
                d.generation,
                d.writer.map_or_else(|| "-".into(), preview::label),
                d.uncertain,
                number(d.active_spark),
                number(d.offer.map(|o| o.offer_id)),
                d.spent,
                d.day,
                d.threshold,
                d.exports_pending
            )?;
        }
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
