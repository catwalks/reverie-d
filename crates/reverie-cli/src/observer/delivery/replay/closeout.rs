//! A sealed study can be inspected, reconciled or disposed of. None of
//! these operations can launch a writer, rescan inputs or restart replay.
use reverie_core::delivery::Policy;
use reverie_core::projection::{Lexicon, history::Limits, revision};
use serde_json::{Value, json};
use std::io;
use std::path::Path;

use super::super::{
    broker,
    protocol::{Reply, Request},
};
use super::approval::private;
use super::clock::unix_now;
use crate::files::{self, Location};
use crate::observer::{
    self,
    store::{self, Failure},
};

pub(super) enum Operation {
    Inspect,
    Reconcile(Request),
    Dispose,
}

pub(super) fn seal(root: &Location, consumed: &str, deadline: u64) -> io::Result<()> {
    let id = stamp(root, consumed, deadline)?;
    if !files::create_new(
        &root.dir,
        "study.json".as_ref(),
        &serde_json::to_vec(&json!({"id":id,"delete_by":deadline}))?,
    )? {
        return Err(io::Error::other("study_conflict"));
    }
    root.sync_home()
}

fn stamp(root: &Location, consumed: &str, deadline: u64) -> io::Result<String> {
    use cap_std::fs::MetadataExt;
    let m = root.dir.dir_metadata()?;
    Ok(revision(&format!(
        "replay/v1/{}/{}/{}/{consumed}/{deadline}",
        root.path().display(),
        m.dev(),
        m.ino()
    )))
}

pub(super) fn run(path: &Path, op: Operation) -> io::Result<Value> {
    let study = private(path)?;
    let consumed = files::read(&study.dir, "consumed".as_ref(), 128)?;
    let root = private(&path.join("run"))?;
    let seal: Value = serde_json::from_str(&files::read(&root.dir, "study.json".as_ref(), 1024)?)
        .map_err(|_| io::Error::other("invalid_study"))?;
    let deadline = seal["delete_by"]
        .as_u64()
        .ok_or_else(|| io::Error::other("invalid_study"))?;
    if seal["id"] != stamp(&root, &consumed, deadline)? {
        return Err(io::Error::other("wrong_study"));
    }
    let _lock = observer::acquire(&root)?;
    let database = root
        .maintenance_database()?
        .ok_or_else(|| io::Error::other("missing_study_state"))?;
    let mut db = store::open(&database, true)?;
    let (mut state, _) = broker::read(&db)?;
    // If the lock can be held, a surviving lease is uncertain regardless
    // of its last estimated deadline. No time or generation is advanced.
    state.disconnect();
    state.cancel();
    match op {
        Operation::Inspect => {
            let (reserved,launched,started,debits,receipts):(u64,u64,u64,u64,u64)=db.query_row(
                "SELECT count(*),coalesce(sum(launched),0),coalesce(sum(started),0),count(spark),(SELECT count(*) FROM receipts) FROM attempts",
                [],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).map_err(Failure::from)?;
            Ok(
                json!({"generation":state.generation,"writer":state.active.as_ref().map(|l|l.writer),
                "uncertain":state.active.is_some(),"reserved":reserved,"launchers_started":launched,"processes_started":started,
                "debits":debits,"receipts":receipts,"last_virtual_utc":state.clock.map(|c|c.at),
                "delete_by":deadline,"overdue":unix_now()?>=deadline}),
            )
        }
        Operation::Reconcile(request @ Request::Reconcile { .. }) => {
            let tx = db.transaction().map_err(Failure::from)?;
            let access = broker::Access {
                policy: &Policy::default(),
                scope: "",
                cards: &Lexicon::default(),
                limits: Limits::default(),
            };
            let reply = broker::request(&tx, &mut state, access, request, None)?;
            if !matches!(reply, Reply::Completed { .. }) {
                return Err(io::Error::other("reconciliation_refused"));
            }
            broker::record(&tx, &state, &Policy::default(), Limits::default(), false)?;
            tx.execute(
                "INSERT INTO timeline(at,elapsed_ms,data) VALUES(?,0,?)",
                rusqlite::params![
                    state.now(),
                    json!({"reconciliation":reply,"real_utc":unix_now()?}).to_string()
                ],
            )
            .map_err(Failure::from)?;
            tx.commit().map_err(Failure::from)?;
            Ok(serde_json::to_value(&reply)?)
        }
        Operation::Reconcile(_) => Err(io::Error::other("reconciliation_only")),
        Operation::Dispose => {
            if state.active.is_some() {
                return Err(io::Error::other("reconciliation_required"));
            }
            drop(db);
            // This entire newly created directory is disposable. Never remove
            // the owner's approval, executable, gateway or consumed marker.
            root.dir.remove_open_dir_all()?;
            study.sync_home()?;
            Ok(json!({"disposed":true}))
        }
    }
}
