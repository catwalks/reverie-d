//! Offline simulation, owner-controlled previews and observation.
#![forbid(unsafe_code)]

mod feeds;
mod files;
mod home;
mod observer;
mod preview;

use std::io::{self, Write};
use std::process::ExitCode;
use std::time::Instant;

use clap::{Args, Parser, Subcommand, ValueEnum};
use reverie_core::{Model, Run, SCENARIOS, run};

#[derive(Parser)]
#[command(
    name = "reverie",
    version,
    about = "Observe approved memory and feeds or coordinate opt-in writers"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run isolated synthetic experiments. Ignores REVERIE_HOME.
    #[command(subcommand)]
    Replay(observer::delivery::replay::Replay),
    /// Compare routine times, channels or issue-level deduplication in shadow.
    Shadow(observer::Shadow),
    /// List sampled private questions or label one without training the gate.
    Review(observer::Review),
    /// Review an opt-in supervised trial without launching or training an agent.
    #[command(subcommand)]
    Trial(observer::trial::Trial),
    /// Run one approved interactive program under the identity lease.
    Wrap {
        #[arg(last=true, required=true, num_args=1.., value_name="COMMAND")]
        command: Vec<std::ffi::OsString>,
    },
    /// Claim at most one offer and supervise a Codex CLI spark.
    Codex {
        /// Claim this exact offer ID. Required for supervised trials.
        #[arg(long)]
        offer: Option<u64>,
    },
    /// Exercise a local fake writer or inspect the current offer.
    Fake(observer::delivery::Fake),
    /// Submit an outcome for a stopped spark. Read private context JSON from stdin.
    Feedback(observer::delivery::Feedback),
    /// Resolve an uncertain grant after checking writer and destination.
    Reconcile(observer::delivery::Reconcile),
    /// Pause new sparks indefinitely or for a number of seconds.
    Pause {
        #[arg(value_parser=clap::value_parser!(u64).range(1..))]
        seconds: Option<u64>,
    },
    /// Clear the coordinator pause and begin resume grace.
    Resume,
    /// Arm the current policy or persist a stop independently of the daemon.
    #[command(subcommand)]
    Lifecycle(observer::lifecycle::Lifecycle),
    /// Manage an opt-in observation service for the current login.
    #[command(subcommand)]
    Service(observer::service::Service),
    /// Read operational health without displaying evidence or private decisions.
    Health {
        /// Emit one JSON report.
        #[arg(long)]
        json: bool,
    },
    /// Observe in the foreground. Serve writers only with owner opt-in.
    Daemon {
        /// Use the observation-only recovery entry point. Requires prior arming.
        #[arg(long)]
        recover: bool,
        /// Commit one observation and exit.
        #[arg(long)]
        once: bool,
        /// Print one redacted JSON object per committed scan.
        #[arg(long)]
        json: bool,
    },
    /// Read the last committed observation and recent decisions without scanning notes.
    Status {
        /// Print a redacted JSON snapshot.
        #[arg(long)]
        json: bool,
    },
    /// Create missing policy, profile and basal cards under REVERIE_HOME.
    Init {
        /// Record the profile seed. Version 1 has fixed parameters.
        #[arg(long, default_value_t = 0)]
        seed: u64,
    },
    /// Preview one authorized snapshot without writing state or waking an agent.
    DryRun {
        /// Explain evidence, candidate scores and exclusions.
        #[arg(long, conflicts_with = "json")]
        trace: bool,
        /// Emit deterministic, redacted diagnostics and the optional preview.
        #[arg(long)]
        json: bool,
    },
    /// Run the synthetic acceptance scenarios without waking a live agent.
    Sim(Options),
}

#[derive(Args)]
struct Options {
    /// Select one scenario, including its controls. Defaults to the eight reference scenarios. Select sources, somatic or mixed for the channel experiments.
    #[arg(long, value_parser=SCENARIOS)]
    scenario: Option<String>,
    /// Override each scenario's horizon in virtual days.
    #[arg(long,value_parser=clap::value_parser!(u64).range(1..=u64::MAX/reverie_core::DAY))]
    days: Option<u64>,
    /// Record the seed. Version 1 uses fixed fixtures with no random draws.
    #[arg(long, default_value_t = 0)]
    seed: u64,
    /// Select the estimator or compare both on identical inputs.
    #[arg(long, value_enum, default_value = "decay")]
    model: Choice,
    /// Show each candidate, its score, the gate decision and scripted feedback.
    #[arg(long, conflicts_with = "json")]
    trace: bool,
    /// Write the complete deterministic report and traces as JSON on stdout.
    #[arg(long)]
    json: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum Choice {
    Decay,
    Kalman,
    Both,
}

impl Choice {
    fn models(self) -> &'static [Model] {
        match self {
            Self::Decay => &[Model::Decay],
            Self::Kalman => &[Model::Kalman],
            Self::Both => &[Model::Decay, Model::Kalman],
        }
    }
}

fn ratio(n: Option<f64>) -> String {
    n.map_or_else(|| "n/a".into(), |v| format!("{v:.2}"))
}

fn text(
    out: &mut impl Write,
    reports: &[Run],
    options: &Options,
    coverage: &str,
) -> io::Result<()> {
    writeln!(
        out,
        "reverie sim   |   seed {}   |   {coverage}",
        options.seed
    )?;
    writeln!(
        out,
        "{:<24} {:<7} {:>5} {:>6} {:>5} {:>7} {:>8} {:>8} {:>6}",
        "Scenario / control",
        "Model",
        "Wakes",
        "Useful",
        "Miss",
        "Unmatch",
        "Use/day",
        "Dismiss",
        "Notify"
    )?;
    for r in reports {
        let m = &r.metrics;
        writeln!(
            out,
            "{:<24} {:<7} {:>5} {:>6} {:>5} {:>7} {:>8} {:>8} {:>6}",
            format!("{}/{}", r.scenario, r.variant),
            format!("{:?}", r.model),
            m.deliveries,
            m.useful,
            m.missed,
            m.unmatched,
            ratio(m.useful_per_idle_day),
            ratio(m.dismissals_per_delivery),
            m.notifications
        )?;
    }
    writeln!(
        out,
        "\nUse/day = labeled matches per idle day. Dismiss = dismissals per wake."
    )?;
    for r in reports {
        if options.days.is_some() || !r.complete {
            writeln!(
                out,
                "  {}/{} {:?}: {} s simulated, {} s scheduled{}",
                r.scenario,
                r.variant,
                r.model,
                r.horizon_s,
                r.duration_s,
                if r.complete { "" } else { " (partial)" }
            )?;
        }
        for miss in &r.missed {
            let candidate = r
                .trace
                .iter()
                .filter(|d| (miss.start..=miss.end).contains(&d.at))
                .find_map(|d| {
                    d.candidates
                        .iter()
                        .find(|c| {
                            c.cards == miss.cards && miss.emergency.is_none_or(|e| e == c.emergency)
                        })
                        .map(|c| (d, c))
                });
            let why = candidate.map_or_else(
                || "no matching candidate".into(),
                |(d, c)| {
                    if c.emergency {
                        return format!(
                            "{:?} (emergency, {} qualifying readings)",
                            c.reason,
                            c.origins.len()
                        );
                    }
                    format!(
                        "{:?} (score {:.3}, gate {:.3})",
                        c.reason, c.score, d.threshold
                    )
                },
            );
            writeln!(
                out,
                "  Miss {}/{} {:?} @{}s: {} — {why}",
                r.scenario, r.variant, r.model, miss.start, miss.issue
            )?;
        }
        for t in &r.unmatched_delivery_times {
            let wake = r
                .trace
                .iter()
                .filter_map(|d| d.winner.as_ref())
                .find(|w| w.at == *t)
                .unwrap();
            writeln!(
                out,
                "  Unmatched {}/{} {:?} @{t}s: {} (score {:.3})",
                r.scenario,
                r.variant,
                r.model,
                wake.cards.join(" + "),
                wake.score
            )?;
        }
    }
    if options.trace {
        for r in reports {
            writeln!(out, "\n{}/{}  {:?}", r.scenario, r.variant, r.model)?;
            for d in &r.trace {
                let selected = d
                    .winner
                    .as_ref()
                    .map_or_else(|| "quiet".into(), |w| w.cards.join(" + "));
                writeln!(
                    out,
                    "  t={:>7}s   threshold {:.3}   {selected}",
                    d.at, d.threshold
                )?;
                for i in &d.inputs {
                    writeln!(
                        out,
                        "    {:?} {} -> {}  {:?}",
                        i.observation.channel,
                        i.observation.origin,
                        i.observation.card,
                        i.admission
                    )?;
                }
                for f in &d.feedback {
                    writeln!(
                        out,
                        "    feedback for {}s: {:?} {:?}",
                        f.delivery_at, f.outcome, f.status
                    )?;
                }
                for c in &d.candidates {
                    writeln!(
                        out,
                        "    {:.3}  {}{}  {:?}  [{}]",
                        c.score,
                        if c.emergency { "emergency " } else { "" },
                        c.cards.join(" + "),
                        c.reason,
                        c.origins.join(", ")
                    )?;
                }
            }
        }
    }
    Ok(())
}

#[derive(serde::Serialize)]
struct Report<'a> {
    coverage: &'a str,
    runs: &'a [Run],
}

fn simulate(options: Options) -> Result<(), io::Error> {
    let mut reports = Vec::new();
    for name in SCENARIOS {
        if options
            .scenario
            .as_deref()
            .map_or(matches!(name, "sources" | "somatic" | "mixed"), |s| {
                s != name
            })
        {
            continue;
        }
        let mut controls = Vec::new();
        for &model in options.model.models() {
            // Wall time and peak heap belong to the adapter, outside the replay.
            let mut result = None;
            let start = Instant::now();
            let memory = allocation_counter::measure(|| {
                result = Some(run(name, model, options.seed, options.days));
            });
            let elapsed = start.elapsed();
            let runs = result.unwrap().map_err(io::Error::other)?;
            eprintln!(
                "cost {name} {model:?}: {} us, {} B peak heap",
                elapsed.as_micros(),
                memory.bytes_max
            );
            for (index, r) in runs.into_iter().enumerate() {
                controls.push((index, r));
            }
        }
        controls.sort_by_key(|(index, _)| *index);
        reports.extend(controls.into_iter().map(|(_, r)| r));
    }
    let coverage = if reports.iter().any(|r| !r.complete) {
        "partial horizon"
    } else if options.scenario.is_some() {
        "selected scenario passed"
    } else if matches!(options.model, Choice::Both) {
        "full comparison passed"
    } else {
        "single-model suite passed"
    };
    let mut out = io::BufWriter::new(io::stdout().lock());
    if options.json {
        serde_json::to_writer(
            &mut out,
            &Report {
                coverage,
                runs: &reports,
            },
        )?;
        writeln!(out)?;
    } else {
        text(&mut out, &reports, &options, coverage)?;
    }
    out.flush()
}

fn main() -> ExitCode {
    let (name, result) = match Cli::parse().command {
        Command::Replay(command) => ("replay", command.run()),
        Command::Wrap { command } => match observer::delivery::wrap(command) {
            Ok(code) => return code,
            Err(e) => ("wrap", Err(e)),
        },
        Command::Review(options) => ("review", options.run()),
        Command::Trial(options) => ("trial", options.run()),
        Command::Shadow(options) => ("shadow", options.run()),
        Command::Codex { offer } => ("codex", observer::delivery::codex(offer)),
        Command::Fake(args) => ("fake", args.run()),
        Command::Feedback(args) => ("feedback", args.run()),
        Command::Reconcile(args) => ("reconcile", args.run()),
        Command::Pause { seconds } => ("pause", observer::delivery::pause(seconds)),
        Command::Resume => ("resume", observer::delivery::resume()),
        Command::Lifecycle(command) => ("lifecycle", command.run()),
        Command::Service(command) => match command.run() {
            Ok(code) => return code,
            Err(e) => ("service", Err(e)),
        },
        Command::Health { json } => ("health", observer::lifecycle::health(json)),
        Command::Daemon {
            once,
            json,
            recover,
        } => ("daemon", observer::run(once, json, recover)),
        Command::Status { json } => ("status", observer::status(json)),
        Command::Sim(options) => ("sim", simulate(options)),
        Command::Init { seed } => (
            "init",
            home::init(seed).and_then(|s| io::stdout().lock().write_all(s.as_bytes())),
        ),
        Command::DryRun { trace, json } => ("dry-run", preview::render(trace, json)),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("reverie {name}: {e}");
            ExitCode::FAILURE
        }
    }
}
