//! One event loop owns SQLite and the observation clock. Network workers
//! only read a bounded request and send the committed result back.
mod broker;
mod client;
mod export;
mod harness;
mod ipc;
mod protocol;
pub(crate) mod replay;
#[cfg(test)]
mod tests;

use std::io;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use reverie_core::projection::history::Reading;

use crate::files::Location;
use broker::{Action, Commit};
pub(crate) use broker::{View, view};
pub(crate) use client::{Fake, Feedback, Reconcile, pause, resume};
pub(crate) use harness::{codex, wrap};
use protocol::{Reply, Request};

struct Server<'a> {
    home: &'a Location,
    start: Instant,
    previous: Option<u64>,
    lease_deadline: Option<Instant>,
    offer_deadline: Option<Instant>,
}

impl Server<'_> {
    fn commit(&mut self, action: Action) -> io::Result<Commit> {
        let tick = self.start.elapsed().as_secs();
        let reading = Reading {
            wall: super::wall()?,
            elapsed: self.previous.map(|t| tick - t),
        };
        let result = broker::transact(self.home, reading, action, self.lease_deadline)?;
        self.previous = Some(tick);
        self.lease_deadline = result.lease_deadline;
        self.offer_deadline = result
            .offer_in
            .map(|n| self.start + Duration::from_secs(tick + n));
        if result.dirty && export::repair(self.home).is_err() {
            eprintln!("delivery exports_pending");
        }
        Ok(result)
    }

    fn poll(&mut self, json: bool) -> io::Result<Instant> {
        let before = Instant::now();
        let mut result = None;
        let allocations = allocation_counter::measure(|| {
            result = Some(self.commit(Action::Poll).and_then(|commit| {
                self.commit(Action::Publish)?;
                Ok(commit)
            }));
        });
        let commit = result.unwrap()?;
        let cycle = commit.cycle.expect("poll always returns an observation");
        eprintln!(
            "cost observation: {} us, {} B peak Rust heap",
            before.elapsed().as_micros(),
            allocations.bytes_max
        );
        super::render(&cycle, json)?;
        Ok(Instant::now() + Duration::from_secs(commit.interval))
    }
}

pub(super) fn run(home: &Location, once: bool, json: bool) -> io::Result<()> {
    let exchanges = if once {
        None
    } else {
        Some(ipc::listen(home).map_err(|_| io::Error::other("private_ipc_unavailable"))?)
    };
    let mut server = Server {
        home,
        start: Instant::now(),
        previous: None,
        lease_deadline: None,
        offer_deadline: None,
    };
    let mut next = server.poll(json)?;
    let Some(exchanges) = exchanges else {
        return Ok(());
    };
    loop {
        if super::lifecycle::stopped(home)? {
            return Ok(());
        }
        if Instant::now() >= next {
            next = server.poll(json)?;
            continue;
        }
        let until = server
            .lease_deadline
            .or(server.offer_deadline)
            .map_or(next, |d| next.min(d));
        let wait = until
            .saturating_duration_since(Instant::now())
            .min(Duration::from_secs(1));
        match exchanges.recv_timeout(wait) {
            Ok(exchange) => {
                let result = server.commit(Action::Client(exchange.request))?;
                if let Err(e) = exchange.response.send(result.reply)
                    && let Reply::Granted { context, .. } = e.0
                {
                    server.commit(Action::Client(Request::Disconnect { context }))?;
                }
            }
            Err(RecvTimeoutError::Timeout) if Instant::now() < until => continue,
            Err(RecvTimeoutError::Timeout) => {
                server.commit(Action::Maintain)?;
            }
            Err(RecvTimeoutError::Disconnected) => {
                return Err(io::Error::other("private_ipc_unavailable"));
            }
        }
    }
}
