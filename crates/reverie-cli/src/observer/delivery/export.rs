use reverie_core::delivery::Event;
use rusqlite::Connection;
use serde::Serialize;

use super::super::store::{self, INVALID, Result};
use crate::files::{self, Location};

#[derive(Serialize)]
struct Record {
    event_id: u64,
    #[serde(flatten)]
    event: Event,
}

fn views(db: &Connection) -> Result<(Vec<u8>, Vec<u8>)> {
    let mut audit = vec![];
    let mut outbox = vec![];
    let mut stmt = db.prepare("SELECT id,event,outbox FROM delivery_events ORDER BY id")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        // Reconstruct from fixed enums so even a malformed database cannot
        // smuggle arbitrary strings into exports.
        let event = serde_json::from_str(&row.get::<_, String>(1)?)?;
        let record = Record {
            event_id: row.get(0)?,
            event,
        };
        let mut line = serde_json::to_vec(&record)?;
        line.push(b'\n');
        audit.extend_from_slice(&line);
        if row.get::<_, bool>(2)? {
            outbox.extend_from_slice(&line);
        }
    }
    Ok((audit, outbox))
}

/// SQLite contains the work list. Replacing whole bounded views is idempotent
/// even after a crash between individual renames and the final acknowledgement.
pub(super) fn repair(home: &Location) -> Result<()> {
    let path = home.database(false).map_err(|_| INVALID)?.ok_or(INVALID)?;
    let mut db = store::open(&path, true)?;
    let tx = db.transaction()?;
    let (state, dirty) = super::broker::read(&tx)?;
    if !dirty {
        return Ok(());
    }
    let (audit, outbox) = views(&tx)?;
    let offer = state.offer().map(|o| serde_json::to_vec(&o)).transpose()?;
    let inbox = files::child(&home.dir, "inbox".as_ref(), true).map_err(|_| INVALID)?;
    files::export(&inbox, "offer.json", offer.as_deref()).map_err(|_| INVALID)?;
    files::export(&home.dir, "sparks.jsonl", Some(&audit)).map_err(|_| INVALID)?;
    let out = files::child(&home.dir, "outbox".as_ref(), true).map_err(|_| INVALID)?;
    files::export(
        &out,
        "reach_out.jsonl",
        (!outbox.is_empty()).then_some(outbox.as_slice()),
    )
    .map_err(|_| INVALID)?;
    tx.execute("UPDATE coordinator SET dirty=0", [])?;
    #[cfg(test)]
    super::tests::checkpoint("before_export_ack");
    tx.commit()?;
    #[cfg(test)]
    super::tests::checkpoint("after_export_ack");
    Ok(())
}
