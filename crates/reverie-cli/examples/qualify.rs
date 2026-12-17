//! Explicit, local native-manager exercise. No production command or
//! observer accepts fault injection options. See docs/developer/QUALIFICATION.md.
#![forbid(unsafe_code)]
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use clap::Parser;
use reverie_core::projection::history::{Clock, Limits, Reading, Timing};
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Parser)]
struct Options {
    /// Explicitly register a temporary job in this account's real login manager.
    #[arg(long, required = true)]
    service: bool,
    /// Time spent sampling after the first committed poll.
    #[arg(long, default_value_t = 300, value_parser = clap::value_parser!(u64).range(1..=604800))]
    seconds: u64,
    /// Seconds between polls. Set longer than the sample to measure idle cost.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u64).range(1..=1800))]
    interval: u64,
    /// Interrupt only the isolated child after measurement and check recovery.
    #[arg(long)]
    interrupt: bool,
}

struct Lab {
    root: tempfile::TempDir,
    binary: PathBuf,
    home: PathBuf,
}

fn wall() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

impl Lab {
    fn create(options: &Options) -> Result<Self> {
        let mut builder = tempfile::Builder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            builder.permissions(fs::Permissions::from_mode(0o700));
        }
        let root = builder.prefix("reverie-lab-").tempdir()?;
        let bin = format!("reverie{}", env::consts::EXE_SUFFIX);
        let source = env::current_exe()?
            .parent()
            .and_then(Path::parent)
            .ok_or("expected a Cargo example build")?
            .join(bin);
        let binary = root
            .path()
            .join(format!("observer-lab{}", env::consts::EXE_SUFFIX));
        fs::copy(source, &binary)?;
        let home = root.path().join("synthetic");
        let lab = Self {
            root,
            binary: binary.canonicalize()?,
            home,
        };
        lab.cli(&["init", "--seed", "42"])?;
        fs::create_dir(lab.home.join("notes"))?;
        fs::write(
            lab.home.join("notes/input.md"),
            "[[somatic/change]] synthetic one\n\n[[epistemic/novelty]] synthetic two\n",
        )?;
        let path = lab.home.join("consent.toml");
        let now = wall()?;
        let policy = fs::read_to_string(&path)?
            .replace("roots = []", "roots = ['notes']")
            .replace("max_decisions = 128", "max_decisions = 32")
            .replace(
                "interval_s = 60",
                &format!("interval_s = {}", options.interval),
            );
        let end = now + options.seconds + 180;
        let budget = options.seconds / options.interval + 120;
        fs::write(
            path,
            format!(
                "{policy}
[experiment]
retention_s=86400
max_polls=32
review_every=1

[recovery]
mode='bounded'
start_at={now}
end_at={end}
max_polls={budget}
"
            ),
        )?;
        lab.cli(&["lifecycle", "arm"])?;
        lab.cli(&["lifecycle", "upgrade", "--delete-at", &end.to_string()])?;
        Ok(lab)
    }

    fn cli(&self, args: &[&str]) -> Result<Vec<u8>> {
        let result = Command::new(&self.binary)
            .env("REVERIE_HOME", &self.home)
            .args(args)
            .output()?;
        if !result.status.success() {
            return Err(format!(
                "{} failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&result.stderr).trim()
            )
            .into());
        }
        Ok(result.stdout)
    }

    fn status(&self, args: &[&str]) -> Result<Value> {
        Ok(serde_json::from_slice(&self.cli(args)?)?)
    }

    fn database(&self) -> Result<Connection> {
        Ok(Connection::open_with_flags(
            self.home.join("state.db"),
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?)
    }

    fn polls(&self) -> Result<u64> {
        Ok(self
            .database()?
            .query_row("SELECT committed FROM recovery", [], |r| r.get(0))?)
    }

    fn wait_commit(&self, previous: u64) -> Result<u64> {
        let start = Instant::now();
        loop {
            let count = self.polls()?;
            if count > previous {
                return Ok(count);
            }
            if start.elapsed() > Duration::from_secs(30) {
                return Err("commit timeout".into());
            }
            sleep(Duration::from_millis(25));
        }
    }

    fn db_bytes(&self) -> Result<u64> {
        Ok(self.home.join("state.db").metadata()?.len())
    }

    fn verify(&self, count: u64) -> Result<()> {
        let db = self.database()?;
        let ok: bool = db.query_row(
            "SELECT (SELECT count(*) FROM decisions)=min(?1,32)
            AND (SELECT count(*) FROM experiment_polls)=min(?1,32)
            AND (SELECT max(sequence) FROM experiment_polls)=?1
            AND (SELECT count(*) FROM origins)=2
            AND (SELECT serial FROM meta)=2",
            [count],
            |row| row.get(0),
        )?;
        let integrity: String = db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        if !ok || integrity != "ok" {
            return Err("history or replay mismatch".into());
        }
        Ok(())
    }

    fn exercise(&self, options: &Options) -> Result<Value> {
        let empty = self.db_bytes()?;
        self.cli(&["service", "install"])?;
        self.wait_commit(0)?;
        let mut pair = Pair::discover(&self.binary)?;
        let initial = self.polls()?;
        let first = self.db_bytes()?;
        let mut peak = first;
        let mut steady = None;
        let (cpu, rss) = pair.sample()?;
        let mut peak_rss = rss;
        let start = Instant::now();
        let mut progress = Progress::new(initial);
        let (end_cpu, end_rss) = loop {
            sleep(Duration::from_secs(1));
            let current = self.polls()?;
            let size = self.db_bytes()?;
            peak = peak.max(size);
            if current >= 64 {
                steady.get_or_insert(size);
            }
            progress.observe(current, start.elapsed(), options.interval)?;
            let sample = pair.sample()?;
            peak_rss = peak_rss.max(sample.1);
            if start.elapsed().as_secs() >= options.seconds {
                break sample;
            }
        };
        let elapsed = start.elapsed();
        let cpu_ms = end_cpu
            .checked_sub(cpu)
            .ok_or("process CPU counter reset")?;
        let end_bytes = self.db_bytes()?;
        let health = self.status(&["health", "--json"])?;
        if health["state"] != "running"
            || health["lock_held"] != true
            || !health["failure"].is_null()
        {
            return Err("observer stale or stopped".into());
        }
        let recovery = if options.interrupt {
            Some(self.interrupt(&pair, options.interval)?)
        } else {
            None
        };
        let service = self.status(&["service", "status", "--json"])?;
        if service["crashes"] != u64::from(options.interrupt)
            || service["supervisor_running"] != true
            || service["native"] != "enabled"
        {
            return Err("unexpected supervisor state".into());
        }
        self.cli(&["service", "disable"])?;
        let disabled = self.status(&["service", "status", "--json"])?;
        if disabled["native"] != "disabled"
            || disabled["supervisor_running"] != false
            || self.status(&["health", "--json"])?["lock_held"] != false
        {
            return Err("failed to quiesce".into());
        }
        let count = self.polls()?;
        self.verify(count)?;
        self.cli(&["lifecycle", "withdraw"])?;
        if self.status(&["health", "--json"])?["maintenance"] != "cleared" {
            return Err("study not cleared".into());
        }
        Ok(json!({
            "manager":service["manager"],"arch":env::consts::ARCH,"seed":42,
            "interval_s":options.interval,"elapsed_ms":elapsed.as_millis(),
            "sample_start_polls":initial,"sample_end_polls":progress.polls,"final_polls":count,
            "max_progress_gap_ms":progress.longest.as_millis(),
            "cpu_ms":cpu_ms,"cpu_percent_one_core":cpu_ms as f64 / (elapsed.as_secs_f64()*10.0),
            "resident_bytes":{"start":rss,"peak":peak_rss,"end":end_rss},
            "database_bytes":{"empty":empty,"start":first,"after_64":steady,"peak":peak,"end":end_bytes},
            "recovery_ms":recovery.map(|(ms,_)| ms),
            "recovery_timing":recovery.map(|(_,timing)| timing)
        }))
    }

    fn interrupt(&self, pair: &Pair, interval: u64) -> Result<(u128, Timing)> {
        // At high cadence the final sample may coincide with a commit.
        // Align the fault with the start of a fresh inter-poll wait.
        let prior = self.polls()?;
        let prior = if interval <= 2 {
            self.wait_commit(prior)?
        } else {
            prior
        };
        // Confirm the exact, isolated parent/child pair again immediately
        // before interruption. Avoid dependence on any host process names.
        let fresh = Pair::discover(&self.binary)?;
        if fresh.ids != pair.ids {
            return Err("process pair changed".into());
        }
        if self.polls()? != prior {
            return Err("interruption overlapped a poll".into());
        }
        let start = Instant::now();
        if !fresh
            .system
            .process(fresh.ids[1])
            .ok_or("worker exited")?
            .kill()
        {
            return Err("could not interrupt lab worker".into());
        }
        let count = self.wait_commit(prior)?;
        let latency = start.elapsed().as_millis();
        let replacement = Pair::discover(&self.binary)?;
        if replacement.ids[0] != pair.ids[0] || replacement.ids[1] == pair.ids[1] {
            return Err("replacement did not keep the supervisor and change the worker".into());
        }
        if count != prior + 1 {
            return Err(format!("expected one new commit after {prior}, saw {count} polls").into());
        }
        let (previous, summary): (String, String) = self.database()?.query_row(
            "SELECT json_extract(a.summary,'$.clock'), b.summary FROM decisions a
             JOIN decisions b ON b.sequence=a.sequence+1 WHERE a.sequence=?1",
            [prior],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let timing = verify_restart(
            serde_json::from_str(&previous)?,
            &serde_json::from_str(&summary)?,
        )?;
        Ok((latency, timing))
    }
}

fn verify_restart(previous: Clock, summary: &Value) -> Result<Timing> {
    let clock = &summary["clock"];
    let wall = clock["wall"].as_u64().ok_or("missing observation time")?;
    // On a new worker the logical evidence clock can still be ahead of
    // wall time. Check the entire clock against a fresh session, including
    // grace and evidence age. Bounded mode also forbids actual wall rollback.
    let expected = Clock::advance(
        Some(previous),
        Reading {
            wall,
            elapsed: None,
        },
        Limits::default(),
    );
    if wall < previous.wall
        || *clock != json!(expected)
        || summary["activity"]["first_seen"] != 0
        || !summary["proposed_score"].is_null()
        || !(summary["decision"] == "resume_grace"
            || (summary["decision"] == "no_evidence"
                && summary["traces"] == 0
                && summary["activity"]["expired"] == 2))
    {
        return Err(format!(
            "unexpected restart: expected {expected:?}, clock={clock}, decision={}, first_seen={}, traces={}",
            summary["decision"], summary["activity"]["first_seen"], summary["traces"]
        )
        .into());
    }
    Ok(expected.timing)
}

struct Progress {
    polls: u64,
    last: Duration,
    longest: Duration,
}

impl Progress {
    fn new(polls: u64) -> Self {
        Self {
            polls,
            last: Duration::ZERO,
            longest: Duration::ZERO,
        }
    }

    fn observe(&mut self, polls: u64, elapsed: Duration, interval: u64) -> Result<()> {
        if polls < self.polls {
            return Err("poll count moved backward".into());
        }
        // Include a stalled tail even if there is never another commit.
        let gap = elapsed - self.last;
        self.longest = self.longest.max(gap);
        if reverie_core::recovery::stale(gap.as_secs(), 0, interval) {
            return Err("no timely progress".into());
        }
        if polls > self.polls {
            self.polls = polls;
            self.last = elapsed;
        }
        Ok(())
    }
}

struct Pair {
    system: System,
    ids: [Pid; 2],
}

impl Pair {
    fn discover(binary: &Path) -> Result<Self> {
        let mut system = System::new()?;
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .without_tasks()
                .with_exe(UpdateKind::Always),
        );
        let mut candidates = system.processes().values().filter(|p| {
            p.exe().is_some_and(|exe| {
                exe.file_name() == binary.file_name()
                    && exe.canonicalize().is_ok_and(|path| path == binary)
            })
        });
        let a = candidates.next().ok_or("lab processes unavailable")?;
        let b = candidates.next().ok_or("missing lab worker")?;
        if candidates.next().is_some() {
            return Err("ambiguous lab processes".into());
        }
        let ids = if a.parent() == Some(b.pid()) {
            [b.pid(), a.pid()]
        } else if b.parent() == Some(a.pid()) {
            [a.pid(), b.pid()]
        } else {
            return Err("no supervisor/worker relationship".into());
        };
        Ok(Self { system, ids })
    }

    fn sample(&mut self) -> Result<(u64, u64)> {
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&self.ids),
            true,
            ProcessRefreshKind::nothing()
                .without_tasks()
                .with_cpu()
                .with_memory(),
        );
        let mut total = (0, 0);
        for pid in self.ids {
            let p = self.system.process(pid).ok_or("lab process disappeared")?;
            total.0 += p.accumulated_cpu_time();
            total.1 += p.memory();
        }
        if total.1 == 0 {
            return Err("resident memory unavailable".into());
        }
        Ok(total)
    }
}

fn main() -> Result<()> {
    let options = Options::parse();
    let mut lab = Lab::create(&options)?;
    // A panic, signal or failed manager call must leave the receipt and
    // executable available for the owner to unregister this exact job.
    lab.root.disable_cleanup(true);
    eprintln!(
        "Private lab for manual removal if interrupted: {}",
        lab.root.path().display()
    );
    let report = lab.exercise(&options);
    if lab.home.join("service.json").try_exists()? {
        lab.cli(&["service", "remove"])?;
    }
    lab.root.close()?;
    let report = report?;
    eprintln!("{report}");
    println!("qualification_passed");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registration_is_explicit_and_duration_is_bounded() {
        assert!(Options::try_parse_from(["qualify", "--interrupt"]).is_err());
        assert!(Options::try_parse_from(["qualify", "--service", "--seconds", "0"]).is_err());
        assert!(Options::try_parse_from(["qualify", "--service", "--seconds", "604801"]).is_err());
        assert!(Options::try_parse_from(["qualify", "--service", "--interval", "0"]).is_err());
        assert!(
            !Options::try_parse_from(["qualify", "--service"])
                .unwrap()
                .interrupt
        );
    }

    #[test]
    fn progress_includes_leading_and_trailing_idle_samples() {
        let mut progress = Progress::new(1);
        progress.observe(1, Duration::from_secs(45), 60).unwrap();
        progress.observe(2, Duration::from_secs(60), 60).unwrap();
        progress.observe(4, Duration::from_secs(182), 60).unwrap();
        assert_eq!(progress.longest, Duration::from_secs(122));
        assert!(progress.observe(3, Duration::from_secs(183), 60).is_err());
        assert!(progress.observe(4, Duration::from_secs(305), 60).is_err());
        assert!(progress.observe(5, Duration::from_secs(306), 60).is_err());
    }

    #[test]
    fn restart_requires_grace_even_after_all_evidence_expires() {
        let previous = Clock::advance(
            None,
            Reading {
                wall: 90,
                elapsed: None,
            },
            Limits::default(),
        );
        let mut summary = json!({
            "clock": {"wall":100,"at":100,"elapsed_s":10,"timing":"restart","grace_until":130},
            "decision":"resume_grace", "traces":2,
            "activity":{"first_seen":0,"expired":0}, "proposed_score":null
        });
        assert_eq!(verify_restart(previous, &summary).unwrap(), Timing::Restart);
        summary["activity"]["first_seen"] = json!(1);
        assert!(verify_restart(previous, &summary).is_err());
        summary["activity"]["first_seen"] = json!(0);
        summary["decision"] = json!("no_evidence");
        summary["traces"] = json!(0);
        assert!(verify_restart(previous, &summary).is_err());
        summary["activity"]["expired"] = json!(2);
        verify_restart(previous, &summary).unwrap();
        summary["clock"]["grace_until"] = json!(100);
        assert!(verify_restart(previous, &summary).is_err());
    }

    #[test]
    fn skew_requires_preserving_logical_age_and_restarting_grace() {
        let previous = Clock {
            wall: 100,
            at: 102,
            elapsed_s: 2,
            timing: Timing::Regular,
            grace_until: 50,
        };
        let mut summary = json!({
            "clock":{"wall":101,"at":102,"elapsed_s":0,"timing":"rollback","grace_until":132},
            "decision":"resume_grace","traces":2,"activity":{"first_seen":0}
        });
        assert_eq!(
            verify_restart(previous, &summary).unwrap(),
            Timing::Rollback
        );
        summary["clock"]["at"] = json!(101);
        assert!(verify_restart(previous, &summary).is_err());
        summary["clock"]["at"] = json!(102);
        summary["clock"]["wall"] = json!(99);
        assert!(verify_restart(previous, &summary).is_err());
    }
}
