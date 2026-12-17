//! Supervise one disposable identity. No daemon, scheduler or restart path.
use super::approval::Approval;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::{Grant, m9};
use reverie_core::delivery::{Completion, Writer};
use reverie_core::projection::history::History;
use rusqlite::params;
use serde_json::{Value, json};

use super::super::{
    harness::{LaunchFailure, Tree},
    protocol::{Proof, Reply, Request},
};
use super::clock::{HEARTBEAT, INVOCATION, Timer};
use super::isolation::{Adapter, Invocation, STAND_IN};
use super::recording::Recording;
use super::review::{Review, Snapshot};
use super::{Book, Documents, Ledger, Run, Summary, Timeline, timeline};
use crate::files::{self, Location};
use crate::observer::store::{self, Failure};

struct Supervisor {
    root: Location,
    brief: timeline::Brief,
    timer: Timer,
    review: Review,
    approval: Option<Approval>,
    stop_file: Option<PathBuf>,
    started: u64,
    recordings: Vec<Value>,
    pauses: Duration,
    paused_since: Option<Instant>,
}

pub(super) fn rehearse(
    mixed: bool,
    seconds: Option<u64>,
    stop_file: Option<PathBuf>,
    sparks: bool,
) -> io::Result<Value> {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .prefix("reverie-m7-")
        .tempdir()?;
    let root = Location::absolute(temp.path(), false)?;
    let mut supervisor = Supervisor {
        root,
        brief: if sparks {
            timeline::Brief::Sparks
        } else {
            timeline::Brief::Original
        },
        timer: Timer::new(seconds.map(Duration::from_secs), None),
        review: Review::default(),
        approval: None,
        stop_file,
        started: 0,
        recordings: Vec::new(),
        pauses: Duration::ZERO,
        paused_since: None,
    };
    let result = supervisor.run(mixed)?;
    drop(supervisor);
    temp.close()?;
    Ok(result)
}

pub(super) fn live(study: &Path, hash: String) -> io::Result<Value> {
    let approval = Approval::load(study, hash)?;
    // Linked observations exercise delivery without sleeping between polls.
    // Real execution, review, lease and authorization deadlines still apply.
    let pace = (!matches!(
        approval.brief,
        timeline::Brief::LinkedMemory | timeline::Brief::Sparks
    ))
    .then_some(super::clock::HOUR);
    let timer = Timer::new(pace, Some(approval.policy.authorized_until));
    let mixed = approval.policy.synthetic_mixed;
    let root = approval.begin()?;
    let _lock = crate::observer::acquire(&root)?;
    let mut supervisor = Supervisor {
        root,
        timer,
        review: Review::default(),
        brief: approval.brief,
        approval: Some(approval),
        stop_file: None,
        started: 0,
        recordings: Vec::new(),
        pauses: Duration::ZERO,
        paused_since: None,
    };
    let result = supervisor.run(mixed)?;
    Ok(
        json!({"status":"complete","grants":result["decisions"]["grants"],"launches":supervisor.started,
        "writer_active":false,"scheduled_work":false}),
    )
}

impl Supervisor {
    fn brief(&self) -> timeline::Brief {
        self.brief
    }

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

    fn blocked(&self) -> io::Result<Option<&'static str>> {
        Ok(if !self.timer.can_dispatch()? {
            Some("time_reserve")
        } else if let Some(approval) = &self.approval
            && self.usage()? >= approval.policy.max_requests as usize
        {
            Some("request_cap")
        } else {
            None
        })
    }

    fn control(&self) -> io::Result<()> {
        self.timer.check()?;
        // The foreground gateway also watches STOP and can withdraw its
        // socket before this poll. Preserve the explicit stop reason even
        // when that happened during the authorization check.
        let authorization = self
            .approval
            .as_ref()
            .map_or(Ok(()), |approval| approval.check_run(&self.root));
        if self.stop_file.as_ref().is_some_and(
            |p| !matches!(p.symlink_metadata(),Err(e) if e.kind()==io::ErrorKind::NotFound),
        ) || !matches!(self.root.dir.symlink_metadata("STOP"),Err(e) if e.kind()==io::ErrorKind::NotFound)
        {
            return Err(io::Error::other("operator_stop"));
        }
        authorization
    }

    fn setup(&self, mixed: bool) -> io::Result<Run> {
        self.control()?;
        let workspace = files::child(&self.root.dir, "workspace".as_ref(), true)?;
        for name in ["released", "notes", "drafts"] {
            files::child(&workspace, name.as_ref(), true)?;
        }
        let mut book = Book::new(Documents::new())?;
        let m9 = if matches!(self.brief, timeline::Brief::Sparks) {
            book.guide = m9::GUIDE;
            Some(m9::Study::new()?)
        } else {
            None
        };
        files::export(&workspace, "GUIDE.md", Some(book.guide.as_bytes()))?;
        files::export(&self.root.dir, "approved.json", Some(b"{}"))?;
        let materials = timeline::materials(self.brief());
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
            book,
            m9,
            history: History::default(),
            timeline: Timeline::supervised(self.brief()),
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
        self.paused_since = Some(Instant::now());
        let mut run = self.setup(mixed)?;
        let result = self.play(&mut run).and_then(|()| run.ledger.verify_close());
        self.resume();
        let stop = result.as_ref().err().map(stop_reason);
        if result.is_err() {
            run.ledger.state.disconnect();
            run.ledger.state.cancel();
            run.ledger.checkpoint()?;
            self.log(&run,json!({"stop":stop,"scans":run.report.scans,"uncertain":run.ledger.state.active.is_some()}))?;
        }
        eprintln!(
            "supervision: {} ms paused, {} ms elapsed",
            self.pauses.as_millis(),
            self.timer.elapsed().as_millis()
        );
        let accounting = super::ledger::accounting(&run.ledger.db)?;
        let last_scan = run.report.scans.checked_sub(1).map(|n| n * timeline::STEP);
        let mut decisions = run.report.finish();
        if result.is_err() {
            decisions["virtual_seconds"] = json!(run.ledger.state.now() - timeline::START);
        }
        if result.is_ok()
            && (decisions["grants"] != accounting["debits"]
                || accounting["processes_started"] != self.started)
        {
            return Err(io::Error::other("unaccounted_attempt"));
        }
        let mut report = json!({"materials":timeline::materials(self.brief()),"mode":"stand_in","mixed":mixed,
            "accounting":accounting, "stop":stop,"last_scheduled_scan":last_scan,
            "initial_lexicon_sha256":self.review.sessions.first().map(|s|&s["active_sha256"]),
            "later_scan_after_feedback":decisions["wakes"].as_array().is_some_and(|rows|
                rows.iter().any(|r|r["feedback_accepted"] == true && r["next_scan"].is_object())),
            "post_setup_edit_changed_winner":self.review.reuse.iter().any(|r|r["winner_changed"]==true),
            "same_question_pursued":"requires_review",
            "limits":{"seconds":3600,"invocation":180,"daily":timeline::DAILY,"sparks":super::ledger::SPARKS},
            "launches":self.started,"sessions":self.review.sessions,"reuse":self.review.reuse,
            "complete":result.is_ok(),"last_virtual":run.ledger.state.now()-timeline::START,
            "read_actions":"unknown","writer_active":run.ledger.state.active.is_some(),"scheduled_work":false,
            "decisions":decisions});
        if let Some(study) = run.m9 {
            report["sparks"] = json!({"events":study.events,"tools":study.tools});
        }
        if let Some(approval) = &self.approval {
            report["mode"] = json!("supervised");
            report["recordings"] = json!(self.recordings);
            if approval.policy.record_sessions {
                report["read_actions"] = json!("see_private_recordings");
            }
            report["settings"] = json!({"approval":approval.hash,"model":approval.policy.model,"effort":approval.policy.effort,
                "record_sessions":approval.policy.record_sessions,"codex_helpers":approval.policy.codex_helpers,
                "build_sha256":approval.policy.build_sha256,"fixture_sha256":approval.policy.fixture_sha256,
                "executable_sha256":approval.policy.executable_sha256,"reviewer":approval.policy.reviewer,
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

    fn resume(&mut self) {
        if let Some(pause) = self.paused_since.take() {
            let elapsed = pause.elapsed();
            self.timer.pause(elapsed);
            self.pauses += elapsed;
        }
    }

    fn play(&mut self, run: &mut Run) -> io::Result<()> {
        self.release(run)?;
        self.review
            .verify(&self.root, &run.book, &run.timeline.released)?;
        if self.blocked()?.is_some() {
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
        self.log(run, json!({"initialization_reserved":context.generation}))?;
        let (outcome, status) = self.invoke(run, &context, None)?;
        run.ledger
            .settle(&run.book, &context, None, Completion::Released)?;
        self.log(
            run,
            json!({"initialization_closed":context.generation,"status":status}),
        )?;
        if outcome != Completion::Released {
            return Err(io::Error::other(status));
        }
        self.review(run, true)?;
        self.resume();

        let horizon = if run.m9.is_some() {
            m9::HORIZON
        } else {
            timeline::WEEK
        };
        for index in 0..horizon / timeline::STEP {
            self.control()?;
            let prior = run.history.clone();
            let poll = run.poll(index * timeline::STEP, self.blocked()?)?;
            self.log(
                run,
                json!({"poll":index,"summary":poll.cycle.summary,"candidates":poll.cycle.candidates,
                "threshold":poll.cycle.threshold,"evidence":poll.cycle.evidence,"offer":poll.offer,
                "dispatch_enabled":poll.enabled,"issue_shadow":poll.repeated}),
            )?;
            self.review.compare(run, &prior, &poll)?;
            if let Some(study) = &mut run.m9
                && index * timeline::STEP == m9::SECOND
            {
                let inputs = run.timeline.notes(&run.book.notes);
                study.compare(
                    &run.book,
                    prior,
                    timeline::scan(&inputs, None, &run.salt),
                    &poll.cycle,
                    &run.ledger.state.frame(),
                )?;
            }
            if let Some(offer) = poll.offer.filter(|_| poll.enabled) {
                self.paused_since = Some(Instant::now());
                self.release(run)?;
                self.review
                    .verify(&self.root, &run.book, &run.timeline.released)?;
                self.control()?;
                if self.blocked()?.is_none()
                    && let Some(mut grant) = run.claim(&poll)?
                {
                    self.review
                        .link_grant(offer.offer_id, grant.proof.generation);
                    self.log(run, json!({"grant":grant.row}))?;
                    if self.approval.is_some() {
                        // The reviewer can evaluate the input before seeing
                        // the outcome, without looking at diagnostic scores.
                        let name = format!("envelope-{}.json", grant.proof.generation);
                        let bytes = if run.m9.is_some() {
                            serde_json::to_vec(&grant.row["envelope"])?
                        } else {
                            serde_json::to_vec(&grant.envelope)?
                        };
                        files::export(&self.root.dir, &name, Some(&bytes))?;
                    }
                    let (outcome, status) = self.invoke(run, &grant.proof, Some(&grant))?;
                    grant.row["status"] = json!(status);
                    if outcome == Completion::NoFeedback {
                        // A definitely stopped peer can still have written
                        // files. Record counts but never activate its work.
                        grant.row["unapplied_changes"] = self
                            .review
                            .snapshot
                            .stopped_changes(&self.root)
                            .unwrap_or(json!("unknown"));
                    }
                    run.settle(grant, outcome, self.approval.is_none())?;
                    self.log(run, json!({"settled":run.report.wakes.last()}))?;
                    if outcome == Completion::NoFeedback {
                        // No implicit retry after a broken adapter or sandbox.
                        return Err(io::Error::other(status));
                    }
                    self.review(run, false)?;
                }
                self.resume();
            }
            self.timer.pace(index + 1, || self.control())?;
        }
        self.control()?;
        run.ledger.advance(horizon)?;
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
        if run.m9.is_some() && proposals.contains_key(m9::KEY) {
            let name = format!("preview-{}.json", run.ledger.state.generation);
            files::export(
                &self.root.dir,
                &name,
                Some(&serde_json::to_vec(&next.preview())?),
            )?;
        }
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
        self.control()?;
        self.review
            .apply(&self.root, run, next, accepted, initial)?;
        self.log(run, json!({"review":self.review.sessions.last()}))
    }

    fn invoke(
        &mut self,
        run: &mut Run,
        proof: &Proof,
        grant: Option<&Grant>,
    ) -> io::Result<(Completion, &'static str)> {
        let envelope = grant.map(|g| &g.envelope);
        let standin;
        let (adapter, model, effort) = match &self.approval {
            Some(a) => (
                a.adapter(),
                a.policy.model.as_str(),
                a.policy.effort.as_str(),
            ),
            None if run.m9.is_some() => {
                standin = m9::standin();
                (Adapter::Offline(&standin), "offline-model", "medium")
            }
            None => (Adapter::Offline(STAND_IN), "offline-model", "medium"),
        };
        let record = self
            .approval
            .as_ref()
            .is_some_and(|a| a.policy.record_sessions);
        let mut invocation = Invocation::prepare(
            self.root.path(),
            adapter,
            model,
            effort,
            self.brief(),
            grant,
            record.then_some(proof.generation),
        )?;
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
        self.review
            .verify(&self.root, &run.book, &run.timeline.released)?;
        self.control()?;
        if self.blocked()?.is_some() {
            return Ok((Completion::NoFeedback, "dispatch_window_closed"));
        }
        let mut recording = if record {
            Some(Recording::start(
                &self.root,
                &mut invocation,
                proof.generation,
                run.ledger.state.now(),
                self.timer.elapsed().as_millis() as u64,
                self.usage()?,
                envelope.map(|e| e.spark_id),
            )?)
        } else {
            None
        };
        let (command, scratch) = invocation.into_parts();
        self.control()?;
        if self.blocked()?.is_some() {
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
                if done.is_none() && run.m9.is_some() {
                    m9::tool(run, proof, &self.root, &scratch, grant)?;
                }
                if let Some(capture) = recording.as_mut() {
                    capture.drain(self.timer.elapsed().as_millis() as u64, false)?;
                }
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
        if let Some(capture) = recording {
            let summary = capture.finish(
                &self.root,
                &scratch,
                self.timer.elapsed().as_millis() as u64,
                self.usage()?,
                started,
                status.success(),
            )?;
            let missing = summary["has_reply"] != true;
            self.recordings.push(summary);
            if started && status.success() && missing {
                return Ok((Completion::NoFeedback, "missing_recorded_reply"));
            }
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

// Arbitrary io / parser errors can include paths or input bytes.
fn stop_reason(error: &io::Error) -> String {
    let name = error.to_string();
    if name.len() <= 64 && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
        name
    } else {
        "io_or_policy_failure".to_owned()
    }
}
