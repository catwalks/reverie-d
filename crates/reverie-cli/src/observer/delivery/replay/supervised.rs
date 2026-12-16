//! Supervise one disposable identity. No daemon, scheduler or restart path.
use super::approval::Approval;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use reverie_core::delivery::{Completion, Writer};
use reverie_core::projection::{Envelope, history::History};
use rusqlite::params;
use serde_json::{Value, json};

use super::super::{
    harness::{LaunchFailure, Tree},
    protocol::{Proof, Reply, Request},
};
use super::clock::{HEARTBEAT, INVOCATION, Timer};
use super::isolation::{Adapter, Invocation, STAND_IN};
use super::review::{Review, Snapshot};
use super::{Book, Documents, Ledger, Run, Summary, Timeline, timeline};
use crate::files::{self, Location};
use crate::observer::store::{self, Failure};

struct Supervisor {
    root: Location,
    timer: Timer,
    review: Review,
    stand_in: &'static str,
    approval: Option<Approval>,
    stop_file: Option<PathBuf>,
    started: u64,
    pauses: Duration,
}

pub(super) fn rehearse(
    mixed: bool,
    seconds: Option<u64>,
    stop_file: Option<PathBuf>,
) -> io::Result<Value> {
    let temp = tempfile::Builder::new().prefix("reverie-m7-").tempdir()?;
    let root = Location::absolute(temp.path(), false)?;
    let mut supervisor = Supervisor {
        root,
        timer: Timer::new(seconds.map(Duration::from_secs), None),
        review: Review::default(),
        stand_in: STAND_IN,
        approval: None,
        stop_file,
        started: 0,
        pauses: Duration::ZERO,
    };
    let result = supervisor.run(mixed)?;
    drop(supervisor);
    temp.close()?;
    Ok(result)
}

pub(super) fn live(study: &Path, hash: String) -> io::Result<Value> {
    let approval = Approval::load(study, hash)?;
    let timer = Timer::new(
        Some(super::clock::HOUR),
        Some(approval.policy.authorized_until),
    );
    let mixed = approval.policy.synthetic_mixed;
    let root = approval.begin()?;
    let _lock = crate::observer::acquire(&root)?;
    let mut supervisor = Supervisor {
        root,
        timer,
        review: Review::default(),
        stand_in: STAND_IN,
        approval: Some(approval),
        stop_file: None,
        started: 0,
        pauses: Duration::ZERO,
    };
    let result = supervisor.run(mixed)?;
    Ok(
        json!({"status":"complete","grants":result["decisions"]["grants"],"launches":supervisor.started,
        "writer_active":false,"scheduled_work":false}),
    )
}

impl Supervisor {
    fn usage(&self) -> io::Result<usize> {
        if self.approval.is_none() {
            return Ok(0);
        }
        let meter = files::read(&self.root.dir, "requests".as_ref(), 10000)?;
        if !meter.bytes().all(|b| b == b'+') {
            return Err(io::Error::other("invalid_meter"));
        }
        Ok(meter.len())
    }

    fn available(&self) -> io::Result<bool> {
        Ok(self.timer.can_dispatch()?
            && match &self.approval {
                Some(approval) => self.usage()? < approval.policy.max_requests as usize,
                None => true,
            })
    }

    fn control(&self) -> io::Result<()> {
        self.timer.check()?;
        if let Some(approval) = &self.approval {
            approval.check()?;
        }
        if self.stop_file.as_ref().is_some_and(
            |p| !matches!(p.symlink_metadata(),Err(e) if e.kind()==io::ErrorKind::NotFound),
        ) || !matches!(self.root.dir.symlink_metadata("STOP"),Err(e) if e.kind()==io::ErrorKind::NotFound)
        {
            return Err(io::Error::other("operator_stop"));
        }
        Ok(())
    }

    fn setup(&self, mixed: bool) -> io::Result<Run> {
        self.control()?;
        let workspace = files::child(&self.root.dir, "workspace".as_ref(), true)?;
        for name in ["released", "notes", "drafts"] {
            files::child(&workspace, name.as_ref(), true)?;
        }
        files::export(&workspace, "GUIDE.md", Some(timeline::GUIDE.as_bytes()))?;
        files::export(&self.root.dir, "approved.json", Some(b"{}"))?;
        let materials = timeline::materials();
        files::export(
            &self.root.dir,
            "materials.json",
            Some(&serde_json::to_vec(&materials)?),
        )?;
        if !files::create_new(&self.root.dir, "state.db".as_ref(), &[])? {
            return Err(io::Error::other("single_use_only"));
        }
        let db = store::open(&self.root.path().join("state.db"), true)?;
        db.execute_batch("CREATE TABLE timeline(seq INTEGER PRIMARY KEY, at INTEGER NOT NULL, elapsed_ms INTEGER NOT NULL, data TEXT NOT NULL) STRICT;").map_err(Failure::from)?;
        let mut ledger = Ledger::new(db, true)?;
        ledger.advance(0)?;
        let mut salt = [0; 32];
        getrandom::fill(&mut salt).map_err(|_| io::Error::other("randomness_unavailable"))?;
        Ok(Run {
            book: Book::new(Documents::new())?,
            history: History::default(),
            timeline: Timeline::new(),
            ledger,
            salt,
            mixed,
            report: Summary::new(false),
        })
    }

    fn log(&self, run: &Run, row: Value) -> io::Result<()> {
        run.ledger
            .db
            .execute(
                "INSERT INTO timeline(at,elapsed_ms,data) VALUES(?,?,?)",
                params![
                    run.ledger.state.now(),
                    self.timer.elapsed().as_millis() as u64,
                    serde_json::to_string(&row)?
                ],
            )
            .map_err(Failure::from)?;
        Ok(())
    }

    fn run(&mut self, mixed: bool) -> io::Result<Value> {
        let mut run = self.setup(mixed)?;
        let result = self.play(&mut run);
        if result.is_err() {
            run.ledger.state.disconnect();
            run.ledger.state.cancel();
            run.ledger.checkpoint()?;
            self.log(&run,json!({"stop":true,"scans":run.report.scans,"uncertain":run.ledger.state.active.is_some()}))?;
        } else {
            run.ledger.verify_close()?;
        }
        eprintln!(
            "supervision: {} ms paused, {} ms elapsed",
            self.pauses.as_millis(),
            self.timer.elapsed().as_millis()
        );
        let mut report = json!({"materials":timeline::materials(),"mode":"stand_in","mixed":mixed,
            "launches":self.started,"sessions":self.review.sessions,"reuse":self.review.reuse,
            "complete":result.is_ok(),"last_virtual":run.ledger.state.now()-timeline::START,
            "read_actions":"unknown","writer_active":run.ledger.state.active.is_some(),"scheduled_work":false,
            "decisions":run.report.finish()});
        if let Some(approval) = &self.approval {
            report["mode"] = json!("supervised");
            report["settings"] = json!({"approval":approval.hash,"model":approval.policy.model,"effort":approval.policy.effort,
                "cli_version":approval.policy.cli_version,"requests":self.usage()?,"limit":approval.policy.max_requests,
                "delete_by":approval.policy.delete_by,"elapsed_ms":self.timer.elapsed().as_millis(),"paused_ms":self.pauses.as_millis()});
            files::export(
                &self.root.dir,
                "report.json",
                Some(&serde_json::to_vec(&report)?),
            )?;
        }
        result?;
        Ok(report)
    }

    fn play(&mut self, run: &mut Run) -> io::Result<()> {
        let pause = Instant::now();
        self.release(run)?;
        self.review.verify(&self.root, &run.book)?;
        if !self.available()? {
            return Err(io::Error::other("initialization_window_closed"));
        }
        let Reply::Granted { context, .. } = run.ledger.send(
            &run.book,
            Request::Acquire {
                writer: Writer::Wrapped,
                scope: Some(run.book.scope.clone()),
            },
        )?
        else {
            return Err(io::Error::other("initialization_denied"));
        };
        let (outcome, status) = self.invoke(run, &context, None)?;
        run.ledger
            .settle(&run.book, &context, None, Completion::Released)?;
        if outcome != Completion::Released {
            return Err(io::Error::other(status));
        }
        self.review(run, true)?;
        self.pauses += pause.elapsed();

        for index in 0..timeline::SCANS {
            self.control()?;
            let prior = run.history.clone();
            let poll = run.poll(index * timeline::STEP, self.available()?)?;
            self.log(
                run,
                json!({"poll":index,"summary":poll.cycle.summary,"candidates":poll.cycle.candidates,
                "threshold":poll.cycle.threshold,"evidence":poll.cycle.evidence,"offer":poll.offer,
                "dispatch_enabled":poll.enabled,"issue_shadow":poll.repeated}),
            )?;
            self.review.compare(run, &prior, &poll)?;
            if poll.offer.is_some() && poll.enabled {
                let pause = Instant::now();
                self.release(run)?;
                self.review.verify(&self.root, &run.book)?;
                self.control()?;
                if self.available()?
                    && let Some(mut grant) = run.claim(&poll)?
                {
                    self.log(run, json!({"grant":grant.row}))?;
                    let (outcome, status) =
                        self.invoke(run, &grant.proof, Some(&grant.envelope))?;
                    grant.row["status"] = json!(status);
                    run.settle(grant, outcome, self.approval.is_none())?;
                    self.log(run, json!({"settled":run.report.wakes.last()}))?;
                    self.review(run, false)?;
                }
                self.pauses += pause.elapsed();
            }
            self.timer.pace(index + 1, || self.control())?;
        }
        self.control()?;
        run.ledger.advance(timeline::WEEK)?;
        Ok(())
    }

    fn release(&self, run: &Run) -> io::Result<()> {
        let workspace = files::child(&self.root.dir, "workspace".as_ref(), false)?;
        let dir = files::child(&workspace, "released".as_ref(), false)?;
        for (id, text) in &run.timeline.released {
            files::export(&dir, &format!("{id}.md"), Some(text.as_bytes()))?;
        }
        Ok(())
    }

    fn review(&mut self, run: &mut Run, initial: bool) -> io::Result<()> {
        self.control()?;
        let next = Snapshot::read(&self.root)?;
        let proposals = self.review.snapshot.proposed(&next, &run.book);
        // The built-in peer has a fixed script, never use this permission
        // for any owner-supplied executable.
        let accepted = if self.approval.is_none() || proposals.is_empty() {
            proposals
        } else {
            let generation = run.ledger.state.generation;
            let offer = format!("request-{generation}.json");
            let answer = format!("review-{generation}.json");
            files::export(
                &self.root.dir,
                &offer,
                Some(&serde_json::to_vec(&proposals)?),
            )?;
            eprintln!("review requested for generation {generation}");
            let start = Instant::now();
            loop {
                self.control()?;
                if start.elapsed() >= INVOCATION {
                    break Documents::new();
                }
                match self.root.dir.symlink_metadata(&answer) {
                    Ok(_) => {
                        let text = files::read(&self.root.dir, answer.as_ref(), 131072)?;
                        break serde_json::from_str(&text)
                            .map_err(|_| io::Error::other("invalid_review"))?;
                    }
                    Err(e) if e.kind() == io::ErrorKind::NotFound => std::thread::sleep(HEARTBEAT),
                    Err(e) => return Err(e),
                }
            }
        };
        self.review
            .apply(&self.root, run, next, accepted, initial)?;
        self.log(run, json!({"review":self.review.sessions.last()}))
    }

    fn invoke(
        &mut self,
        run: &mut Run,
        proof: &Proof,
        envelope: Option<&Envelope>,
    ) -> io::Result<(Completion, &'static str)> {
        let (adapter, model, effort) = match &self.approval {
            Some(a) => (
                a.adapter(),
                a.policy.model.as_str(),
                a.policy.effort.as_str(),
            ),
            None => (Adapter::Offline(self.stand_in), "offline-model", "medium"),
        };
        let invocation = Invocation::prepare(self.root.path(), adapter, model, effort, envelope)?;
        let (command, scratch) = invocation.into_parts();
        let renew = |run: &mut Run| -> io::Result<()> {
            if matches!(
                run.ledger.send(
                    &run.book,
                    Request::Renew {
                        context: proof.clone()
                    }
                )?,
                Reply::Renewed { .. }
            ) {
                Ok(())
            } else {
                Err(io::Error::other("writer_uncertain"))
            }
        };
        let renewed = Invocation::now()?;
        renew(run)?;
        self.review.verify(&self.root, &run.book)?;
        self.control()?;
        if !self.available()? {
            return Ok((Completion::NoFeedback, "dispatch_window_closed"));
        }
        let start = Instant::now();
        let end = Invocation::now()? + INVOCATION;
        Invocation::pulse(&scratch, end, renewed)?;
        let mut tree = match Tree::spawn(command, false) {
            Ok(tree) => tree,
            Err(LaunchFailure::Stopped) => return Ok((Completion::NoFeedback, "launch_failed")),
            Err(LaunchFailure::Uncertain) => return Err(io::Error::other("writer_uncertain")),
        };
        let mut started = false;
        let mut supervise = || -> io::Result<_> {
            run.ledger
                .db
                .execute(
                    "UPDATE attempts SET launched=1 WHERE generation=?",
                    [proof.generation],
                )
                .map_err(Failure::from)?;
            self.log(run, json!({"launcher_start":proof.generation}))?;
            let mut next = start + Duration::from_secs(2);
            loop {
                let done = tree.poll()?;
                if !started && Invocation::started(&scratch)? {
                    started = true;
                    self.started += 1;
                    run.ledger
                        .db
                        .execute(
                            "UPDATE attempts SET started=1 WHERE generation=? AND launched=1",
                            [proof.generation],
                        )
                        .map_err(Failure::from)?;
                    self.log(run, json!({"process_start":proof.generation}))?;
                }
                self.control()?;
                if start.elapsed() >= INVOCATION {
                    return Err(io::Error::other("timeout_uncertain"));
                }
                if Instant::now() >= next {
                    let renewed = Invocation::now()?;
                    renew(run)?;
                    Invocation::pulse(&scratch, end, renewed)?;
                    next = Instant::now() + Duration::from_secs(2);
                }
                if let Some(status) = done {
                    return Ok(status);
                }
                std::thread::sleep(HEARTBEAT);
            }
        };
        let status = match supervise() {
            Ok(status) => status,
            Err(e) => {
                tree.kill();
                return Err(e);
            }
        };
        self.log(run,json!({"process_end":proof.generation,"elapsed_ms":start.elapsed().as_millis(),"success":status.success()}))?;
        if status.code() == Some(124) {
            self.control()?;
            return Err(io::Error::other("writer_uncertain"));
        }
        if !started {
            return Ok((Completion::NoFeedback, "launch_failed"));
        }
        if !status.success() {
            return Ok((Completion::NoFeedback, "unsuccessful_exit"));
        }
        if envelope.is_none() {
            return Ok((Completion::Released, "initialized"));
        }
        Ok(match Invocation::answer(&scratch) {
            Ok(answer) => (answer, "completed"),
            Err(_) => (Completion::NoFeedback, "invalid_outcome"),
        })
    }
}
