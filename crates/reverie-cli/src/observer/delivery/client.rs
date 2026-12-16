//! Local stand-ins only. Nothing here launches a program or sends a message.
use std::io::{self, Read, Write};
use std::time::{Duration, Instant};

use clap::{Args, ValueEnum};
use reverie_core::delivery::{Completion, Offer, Writer};

use super::{
    ipc,
    protocol::{Proof, Reply, Request},
};
use crate::{
    files::{self, Location},
    observer, preview,
};

pub(super) fn call(home: &Location, req: &Request) -> io::Result<Reply> {
    let unavailable = || io::Error::new(io::ErrorKind::NotConnected, "coordinator_unavailable");
    if !observer::running(home)? {
        return Err(unavailable());
    }
    match ipc::call(home, req).map_err(|_| unavailable())? {
        Reply::Denied { reason } => Err(io::Error::other(preview::label(reason))),
        reply => Ok(reply),
    }
}

pub(super) fn print(value: &impl serde::Serialize) -> io::Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, value)?;
    writeln!(out)?;
    out.flush()
}

fn submit(home: &Location, req: &Request) -> io::Result<()> {
    match call(home, req)? {
        r @ (Reply::Completed { .. } | Reply::Updated | Reply::Available { .. }) => print(&r),
        _ => Err(io::Error::other("unexpected_reply")),
    }
}

pub(crate) fn pause(seconds: Option<u64>) -> io::Result<()> {
    submit(&observer::location()?, &Request::Pause { seconds })
}

pub(crate) fn resume() -> io::Result<()> {
    submit(&observer::location()?, &Request::Resume)
}

#[derive(Clone, Copy, ValueEnum, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Outcome {
    Reflect,
    Explore,
    #[value(name = "reach_out", alias = "reach-out")]
    ReachOut,
    Dismiss,
    Defer,
}

pub(super) fn outcome(value: Option<Outcome>, snooze: Option<u64>) -> io::Result<Completion> {
    Ok(match (value, snooze) {
        (Some(Outcome::Reflect), None) => Completion::Reflect,
        (Some(Outcome::Explore), None) => Completion::Explore,
        (Some(Outcome::ReachOut), None) => Completion::ReachOut,
        (Some(Outcome::Dismiss), None) => Completion::Dismiss,
        (Some(Outcome::Defer), Some(seconds @ 1..=31_536_000)) => Completion::Defer { seconds },
        _ => return Err(io::Error::other("invalid_outcome_or_snooze")),
    })
}

#[derive(Args)]
pub(crate) struct Feedback {
    spark: u64,
    #[arg(long, value_enum)]
    outcome: Outcome,
    /// Seconds to snooze this issue. Required only for defer.
    #[arg(long)]
    snooze: Option<u64>,
}

impl Feedback {
    pub(crate) fn run(self) -> io::Result<()> {
        let outcome = outcome(Some(self.outcome), self.snooze)?;
        let mut input = vec![];
        io::stdin().take(4097).read_to_end(&mut input)?;
        if input.len() > 4096 {
            return Err(io::Error::other("invalid_context"));
        }
        let context: Proof =
            serde_json::from_slice(&input).map_err(|_| io::Error::other("invalid_context"))?;
        submit(
            &observer::location()?,
            &Request::Feedback {
                context,
                spark: self.spark,
                outcome,
            },
        )
    }
}

#[derive(Args)]
pub(crate) struct Reconcile {
    generation: u64,
    /// Attest that the writer stopped and any destination effect was checked.
    #[arg(long, required = true)]
    stopped: bool,
    #[arg(long,value_enum,conflicts_with_all=["no_feedback","release"])]
    outcome: Option<Outcome>,
    /// Seconds to snooze this issue. Required only for defer.
    #[arg(long, requires = "outcome")]
    snooze: Option<u64>,
    /// Confirm a stopped spark writer with no outcome.
    #[arg(long, conflicts_with = "release")]
    no_feedback: bool,
    /// Close a stopped interactive or manual lease.
    #[arg(long)]
    release: bool,
}

impl Reconcile {
    pub(crate) fn run(self) -> io::Result<()> {
        submit(&observer::location()?, &self.request()?)
    }

    pub(super) fn request(self) -> io::Result<Request> {
        let completion = if self.no_feedback {
            Completion::NoFeedback
        } else if self.release {
            Completion::Released
        } else {
            outcome(self.outcome, self.snooze)?
        };
        Ok(Request::Reconcile {
            generation: self.generation,
            stopped: self.stopped,
            completion,
        })
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum Role {
    Offer,
    Subscriber,
    Inbox,
    Hook,
    Interactive,
    Manual,
}

#[derive(Args)]
pub(crate) struct Fake {
    #[arg(value_enum)]
    role: Role,
    /// Claim this exact offer ID (e.g. a late reply).
    #[arg(long)]
    offer: Option<u64>,
    /// Simulate work for this many seconds, renewing the lease.
    #[arg(long, default_value_t = 0)]
    hold: u64,
    #[arg(long,value_enum,conflicts_with_all=["fail","disconnect"])]
    outcome: Option<Outcome>,
    /// Seconds to snooze this issue. Required only for defer.
    #[arg(long, requires = "outcome")]
    snooze: Option<u64>,
    /// Simulate a known stopped spark with no feedback.
    #[arg(long, conflicts_with = "disconnect")]
    fail: bool,
    /// Leave the grant uncertain for manual reconciliation.
    #[arg(long)]
    disconnect: bool,
    /// Repeat a terminal request using the identical private context.
    #[arg(long, conflicts_with = "disconnect")]
    retry: bool,
}

fn discover(home: &Location, writer: Writer) -> io::Result<u64> {
    let missing = || io::Error::other("no_offer");
    let offer = if writer == Writer::Inbox {
        let dir = files::child(&home.dir, "inbox".as_ref(), false).map_err(|_| missing())?;
        let bytes = files::read(&dir, "offer.json".as_ref(), 4096).map_err(|_| missing())?;
        serde_json::from_str::<Offer>(&bytes).map_err(|_| missing())?
    } else if let Reply::Available { offer: Some(o) } = call(home, &Request::Offer)? {
        o
    } else {
        return Err(missing());
    };
    Ok(offer.offer_id)
}

impl Fake {
    pub(crate) fn run(self) -> io::Result<()> {
        let home = observer::location()?;
        let invalid = || io::Error::other("invalid_fake_options");
        let writer = match self.role {
            Role::Offer => {
                if self.offer.is_some()
                    || self.hold > 0
                    || self.outcome.is_some()
                    || self.fail
                    || self.disconnect
                    || self.retry
                {
                    return Err(invalid());
                }
                return submit(&home, &Request::Offer);
            }
            Role::Interactive => Writer::Interactive,
            Role::Manual => Writer::Manual,
            Role::Subscriber => Writer::Subscriber,
            Role::Inbox => Writer::Inbox,
            Role::Hook => Writer::Hook,
        };
        let (request, result) = if writer.spark() {
            let result = if self.fail || self.disconnect {
                None
            } else {
                Some(outcome(self.outcome, self.snooze)?)
            };
            let offer_id = match self.offer {
                Some(id) => id,
                None => discover(&home, writer)?,
            };
            (
                Request::Claim {
                    writer,
                    offer_id,
                    scope: None,
                },
                result,
            )
        } else {
            if self.offer.is_some() || self.outcome.is_some() || self.fail {
                return Err(invalid());
            }
            (
                Request::Acquire {
                    writer,
                    scope: None,
                },
                None,
            )
        };
        let Reply::Granted {
            context,
            lease_s,
            envelope,
        } = call(&home, &request)?
        else {
            return Err(io::Error::other("unexpected_reply"));
        };
        print(
            &serde_json::json!({"status":"granted","generation":context.generation,"writer":writer,"envelope":envelope}),
        )?;
        let start = Instant::now();
        let hold = Duration::from_secs(self.hold);
        let heartbeat = Duration::from_secs(lease_s) / 3;
        while start.elapsed() < hold {
            std::thread::sleep(heartbeat.min(hold.saturating_sub(start.elapsed())));
            if start.elapsed() < hold
                && !matches!(
                    call(
                        &home,
                        &Request::Renew {
                            context: context.clone()
                        }
                    )?,
                    Reply::Renewed { .. }
                )
            {
                return Err(io::Error::other("unexpected_reply"));
            }
        }
        let finish = if self.disconnect {
            Request::Disconnect { context }
        } else if let Some(envelope) = envelope {
            let spark = envelope.spark_id;
            if let Some(outcome) = result {
                Request::Feedback {
                    context,
                    spark,
                    outcome,
                }
            } else {
                Request::Failed { context, spark }
            }
        } else {
            Request::Release { context }
        };
        submit(&home, &finish)?;
        if self.retry {
            submit(&home, &finish)?;
        }
        Ok(())
    }
}
