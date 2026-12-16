//! Only a reviewer can move bytes from a draft into the approved lexicon.
//! Keep prior revisions private for one-change-at-a-time counterfactuals.
use std::collections::{BTreeMap, BTreeSet};
use std::io;

use cap_std::fs::Dir;
use reverie_core::delivery::Target;
use reverie_core::projection::history::History;
use reverie_core::projection::{Lexicon, revision, valid_id};
use serde_json::{Value, json};

use super::{Book, Documents, Poll, Run, timeline};
use crate::files::{self, Location};

#[derive(Default, PartialEq)]
pub(super) struct Snapshot {
    notes: Documents,
    drafts: Documents,
}

fn read_area(dir: &Dir, area: &str) -> io::Result<Documents> {
    let dir = files::child(dir, area.as_ref(), false)?;
    let mut result = Documents::new();
    for entry in dir.entries()? {
        let name = entry?.file_name();
        let id = name
            .to_str()
            .and_then(|s| s.strip_suffix(".md"))
            .filter(|s| s.len() <= 64 && valid_id(s) && !s.contains('/'))
            .ok_or_else(|| io::Error::other("invalid_workspace_entry"))?;
        if result.len() >= 32 {
            return Err(io::Error::other("workspace_limit"));
        }
        result.insert(id.into(), files::read(&dir, &name, 16384)?);
    }
    Ok(result)
}

fn pins(documents: &Documents) -> Documents {
    documents
        .iter()
        .map(|(name, text)| (name.clone(), revision(text)))
        .collect()
}

fn changes<'a>(from: &'a Documents, to: &'a Documents) -> impl Iterator<Item = &'a String> {
    from.keys()
        .chain(to.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|key| from.get(*key) != to.get(*key))
}

fn operation(from: &Documents, to: &Documents, id: &str) -> &'static str {
    if !to.contains_key(id) {
        "remove"
    } else if !from.contains_key(id) {
        "add"
    } else {
        "edit"
    }
}

impl Snapshot {
    pub fn read(root: &Location) -> io::Result<Self> {
        let dir = files::child(&root.dir, "workspace".as_ref(), false)?;
        Ok(Self {
            notes: read_area(&dir, "notes")?,
            drafts: read_area(&dir, "drafts")?,
        })
    }

    pub fn proposed(&self, next: &Self, book: &Book) -> Documents {
        changes(&self.drafts, &next.drafts)
            .filter_map(|id| {
                if let Some(text) = next.drafts.get(id) {
                    Some((id.clone(), revision(text)))
                } else {
                    book.cards
                        .get(id)
                        .map(|text| (id.clone(), format!("remove:{}", revision(text))))
                }
            })
            .collect()
    }
}

struct Edit {
    generation: u64,
    prior: Option<String>,
    // Cached alternative does not change between scans. Rebuild it whenever
    // another card is approved so only one decision input differs.
    alternative: Option<Lexicon>,
}

#[derive(Default)]
pub(super) struct Review {
    pub snapshot: Snapshot,
    active: BTreeMap<(bool, String), Edit>,
    pub sessions: Vec<Value>,
    pub reuse: Vec<Value>,
    seen: BTreeSet<(u64, bool, String, Vec<String>, bool)>,
}

impl Review {
    pub fn verify(&self, root: &Location, book: &Book) -> io::Result<()> {
        let active = files::read(&root.dir, "approved.json".as_ref(), 131072)?;
        if Snapshot::read(root)? != self.snapshot
            || active != serde_json::to_string(&pins(&book.cards))?
        {
            return Err(io::Error::other("workspace_or_approvals_changed"));
        }
        Ok(())
    }

    pub fn apply(
        &mut self,
        root: &Location,
        run: &mut Run,
        next: Snapshot,
        accepted: Documents,
        initial: bool,
    ) -> io::Result<()> {
        let proposed = self.snapshot.proposed(&next, &run.book);
        if accepted
            .iter()
            .any(|(id, pin)| proposed.get(id) != Some(pin))
        {
            return Err(io::Error::other("unreviewed_revision"));
        }
        let generation = run.ledger.state.generation;
        let effective = if initial {
            0
        } else {
            run.ledger.state.now() - timeline::START + timeline::STEP
        };
        let mut cards = run.book.cards.clone();
        for id in accepted.keys() {
            replace(&mut cards, id, next.drafts.get(id));
        }
        if cards.len() > 32 {
            return Err(io::Error::other("card_limit"));
        }
        let mut updated = Book::new(cards)?;
        updated.notes = next.notes.clone();
        let mut entries = Vec::new();
        for (card, from, to) in [
            (false, &run.book.notes, &updated.notes),
            (true, &run.book.cards, &updated.cards),
        ] {
            for id in changes(from, to) {
                let key = if card { id.clone() } else { revision(id) };
                entries.push(json!({"kind":if card{"card"}else{"note"},"id":key,
                    "change":operation(from,to,id),"before":from.get(id).map(|s|revision(s)),
                    "after":to.get(id).map(|s|revision(s))}));
                if !initial {
                    self.active.insert(
                        (card, id.clone()),
                        Edit {
                            generation,
                            prior: from.get(id).cloned(),
                            alternative: None,
                        },
                    );
                }
            }
        }
        if !accepted.is_empty() {
            for ((card, id), edit) in &mut self.active {
                if *card {
                    let mut alternate = updated.cards.clone();
                    replace(&mut alternate, id, edit.prior.as_ref());
                    edit.alternative = Some(timeline::lexicon(&alternate)?);
                }
            }
        }
        let record = json!({"generation":generation,"phase":if initial {"initialization"}else{"after_spark"},
            "effective_at":(effective<timeline::WEEK).then_some(effective),"changes":entries,
            "drafts":proposed,"approved":accepted,"active_sha256":updated.scope});
        files::export(
            &root.dir,
            "approved.json",
            Some(&serde_json::to_vec(&pins(&updated.cards))?),
        )?;
        self.snapshot = next;
        self.verify(root, &updated)?;
        run.ledger.state.invalidate(&updated.scope);
        let model = &mut run.ledger.state.model;
        model
            .habituation
            .retain(|id, _| updated.lexicon.approved(id));
        model.snoozes.retain(|id, _| updated.lexicon.approved(id));
        model
            .handled
            .retain(|target| target.cards.iter().all(|id| updated.lexicon.approved(id)));
        run.book = updated;
        self.sessions.push(record);
        Ok(())
    }

    pub fn compare(&mut self, run: &Run, prior: &History, poll: &Poll) -> io::Result<()> {
        let actual = &poll.cycle;
        let clock = actual.summary.clock;
        let frame = run.ledger.state.frame();
        let winner = Target::winner(actual).map(|t| t.cards);
        for ((card, id), edit) in &self.active {
            let mut notes = run.book.notes.clone();
            if !card {
                replace(&mut notes, id, edit.prior.as_ref())
            }
            let inputs = run.timeline.notes(&notes);
            let scan = timeline::scan(&inputs, run.mixed.then_some(&run.timeline.feeds), &run.salt);
            let mut history = prior.clone();
            let alt = super::project(
                &mut history,
                edit.alternative.as_ref().unwrap_or(&run.book.lexicon),
                scan,
                clock,
                &frame,
            )?;
            let without = Target::winner(&alt).map(|t| t.cards);
            let changed = winner != without;
            let mut affected = Vec::new();
            for candidate in &actual.candidates {
                let used = if *card {
                    candidate.cards.contains(id)
                } else {
                    !alt.candidates.iter().any(|other| {
                        candidate.cards == other.cards
                            && candidate.score == other.score
                            && candidate.origins.len() == other.origins.len()
                    })
                };
                if used {
                    affected.push(candidate.cards.clone())
                }
            }
            if !changed && affected.is_empty() {
                continue;
            }
            let granted = poll.enabled && poll.offer.is_some();
            let first = self.seen.insert((
                edit.generation,
                *card,
                id.clone(),
                winner.clone().unwrap_or_default(),
                changed,
            ));
            if granted || first {
                self.reuse.push(
                    json!({"from_generation":edit.generation,"kind":if *card{"card"}else{"note"},
                    "id":if *card{id.clone()}else{revision(id)},"at":clock.at-timeline::START,
                    "candidates":affected,"winner":winner,"without_edit":without,
                    "winner_changed":changed,"offer":poll.offer.map(|o|o.offer_id)}),
                );
            }
        }
        Ok(())
    }
}

fn replace(docs: &mut Documents, id: &str, content: Option<&String>) {
    if let Some(content) = content {
        docs.insert(id.into(), content.clone());
    } else {
        docs.remove(id);
    }
}
