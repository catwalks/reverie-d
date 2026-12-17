//! Only a reviewer can move bytes from a draft into the approved lexicon.
//! Keep prior revisions private for one-change-at-a-time counterfactuals.
use std::collections::{BTreeMap, BTreeSet};
use std::io;

use cap_std::fs::Dir;
use reverie_core::Channel;
use reverie_core::delivery::Target;
use reverie_core::projection::history::History;
use reverie_core::projection::{Lexicon, note_changes, revision, valid_id};
use serde_json::{Value, json};

use super::{Book, Documents, Poll, Run, timeline};
use crate::files::{self, Location};

#[derive(Default, PartialEq, serde::Serialize)]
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
    pub fn workspace(root: &Location) -> io::Result<Value> {
        let dir = files::child(&root.dir, "workspace".as_ref(), false)?;
        let mut snapshot = serde_json::to_value(Self::read(root)?)?;
        snapshot["released"] = serde_json::to_value(read_area(&dir, "released")?)?;
        snapshot["guide"] = json!(files::read(&dir, "GUIDE.md".as_ref(), 16384)?);
        Ok(snapshot)
    }

    pub fn read(root: &Location) -> io::Result<Self> {
        let dir = files::child(&root.dir, "workspace".as_ref(), false)?;
        Ok(Self {
            notes: read_area(&dir, "notes")?,
            drafts: read_area(&dir, "drafts")?,
        })
    }

    pub fn stopped_changes(&self, root: &Location) -> io::Result<Value> {
        let next = Self::read(root)?;
        Ok(
            json!({"notes_changed":changes(&self.notes,&next.notes).count(),
            "drafts_changed":changes(&self.drafts,&next.drafts).count(),
            "activated":false}),
        )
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
    origin_floor: u64,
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
    pub fn verify(&self, root: &Location, book: &Book, released: &Documents) -> io::Result<()> {
        let workspace = files::child(&root.dir, "workspace".as_ref(), false)?;
        let names = workspace
            .entries()?
            .map(|e| e.map(|entry| entry.file_name()))
            .collect::<io::Result<BTreeSet<_>>>()?;
        let allowed = ["GUIDE.md", "notes", "drafts", "released"].map(std::ffi::OsString::from);
        if names != BTreeSet::from(allowed)
            || read_area(&workspace, "released")? != *released
            || files::read(&workspace, "GUIDE.md".as_ref(), 16384)? != timeline::GUIDE
        {
            return Err(io::Error::other("unexpected_workspace_input"));
        }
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
                            origin_floor: run.history.serial,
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
        let delta = note_changes(
            &run.book.notes.values().cloned().collect::<Vec<_>>(),
            &updated.notes.values().cloned().collect::<Vec<_>>(),
            timeline::FRAGMENTS,
        )
        .map_err(|_| io::Error::other("workspace_limit"))?;
        let (added, removed) = run.book.lexicon.relation_changes(&updated.lexicon);
        let drafts: Vec<_> = changes(&self.snapshot.drafts, &next.drafts)
            .map(|id| {
                json!({"id":id,"change":operation(&self.snapshot.drafts,&next.drafts,id),
                "approved":accepted.contains_key(id)})
            })
            .collect();
        let record = json!({"generation":generation,"phase":if initial {"initialization"}else{"after_spark"},
            "effective_at":(effective<timeline::WEEK).then_some(effective),"changes":entries,
            "notes":delta,"relations_added":added,"relations_removed":removed,"draft_changes":drafts,
            "drafts":proposed,"approved":accepted,"active_sha256":updated.scope});
        if files::read(&root.dir, "approved.json".as_ref(), 131072)?
            != serde_json::to_string(&pins(&run.book.cards))?
        {
            return Err(io::Error::other("workspace_or_approvals_changed"));
        }
        files::export(
            &root.dir,
            "approved.json",
            Some(&serde_json::to_vec(&pins(&updated.cards))?),
        )?;
        self.snapshot = next;
        self.verify(root, &updated, &run.timeline.released)?;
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

    pub fn link_grant(&mut self, offer: u64, generation: u64) {
        for event in &mut self.reuse {
            if event["offer"] == offer {
                event["grant_generation"] = json!(generation);
            }
        }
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
            // Attribute only selected, new origins absent from the snapshot
            // with this one change withdrawn. An alias, an old copy or a
            // score change alone cannot identify an authored observation.
            let others = if *card {
                BTreeSet::new()
            } else {
                run.history
                    .memory_ids(&inputs, &run.salt, timeline::FRAGMENTS)
                    .map_err(|_| io::Error::other("invalid_counterfactual"))?
            };
            let matched: Vec<_> = actual
                .evidence
                .iter()
                .filter(|trace| {
                    trace.selected
                        && if *card {
                            trace.card == *id
                        } else {
                            trace.channel == Channel::Memory
                                && trace.id > edit.origin_floor
                                && !others.contains(&trace.id)
                        }
                })
                .collect();
            let mut refs = BTreeSet::new();
            let mut affected = Vec::new();
            for candidate in &actual.candidates {
                let mut used = false;
                for trace in &matched {
                    if candidate.cards.contains(&trace.card)
                        && candidate.origins.contains(&trace.origin)
                    {
                        used = true;
                        refs.insert(trace.origin.as_str());
                    }
                }
                if used {
                    affected.push(candidate.cards.clone())
                }
            }
            let used_by_winner = winner.as_ref().is_some_and(|w| affected.contains(w));
            if !changed && affected.is_empty() {
                continue;
            }
            let may_claim = poll.enabled && poll.offer.is_some();
            let first = self.seen.insert((
                edit.generation,
                *card,
                id.clone(),
                winner.clone().unwrap_or_default(),
                changed,
            ));
            if may_claim || first {
                self.reuse.push(
                    json!({"from_generation":edit.generation,"kind":if *card{"card"}else{"note"},
                    "id":if *card{id.clone()}else{revision(id)},"at":clock.at-timeline::START,
                    "candidates":affected,"references":refs,"used_by_winner":used_by_winner,"winner":winner,"without_edit":without,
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

#[cfg(test)]
mod tests {
    use super::*;
    use reverie_core::delivery::Completion;

    const START: &str = "---\nid: start\nkind: concept\n---\nWhy?";
    const NEXT: &str = "---\nid: next\nkind: open_loop\nrelated: [start]\n---\nWhat changed?";

    struct Fixture {
        _dir: tempfile::TempDir,
        location: Location,
        workspace: Dir,
        review: Review,
        run: Run,
    }
    impl Fixture {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let location = Location::absolute(dir.path(), false).unwrap();
            let workspace = files::child(&location.dir, "workspace".as_ref(), true).unwrap();
            for name in ["notes", "released", "drafts"] {
                files::child(&workspace, name.as_ref(), true).unwrap();
            }
            workspace.write("GUIDE.md", timeline::GUIDE).unwrap();
            location.dir.write("approved.json", "{}").unwrap();
            let mut run = Run::scripted(false, false).unwrap();
            run.book = Book::new(Documents::new()).unwrap();
            run.ledger.advance(0).unwrap();
            run.timeline.released.clear();
            let review = Review::default();
            Self {
                _dir: dir,
                location,
                workspace,
                review,
                run,
            }
        }
        fn apply(&mut self, initial: bool, accept: bool) -> io::Result<()> {
            let next = Snapshot::read(&self.location)?;
            let accepted = if accept {
                self.review.snapshot.proposed(&next, &self.run.book)
            } else {
                Documents::new()
            };
            self.review
                .apply(&self.location, &mut self.run, next, accepted, initial)
        }
        fn poll(&mut self, t: u64) -> Poll {
            let prior = self.run.history.clone();
            let poll = self.run.poll(t, None).unwrap();
            self.review.compare(&self.run, &prior, &poll).unwrap();
            poll
        }
    }

    #[test]
    fn rejected_edit_and_unreviewed_removal_cannot_change_the_active_revision() {
        let mut f = Fixture::new();
        f.workspace.write("drafts/start.md", START).unwrap();
        f.apply(true, true).unwrap();
        let initial = f.run.book.scope.clone();
        f.workspace.write("drafts/start.md", "invalid").unwrap();
        f.apply(false, false).unwrap();
        f.workspace.remove_file("drafts/start.md").unwrap();
        f.apply(false, false).unwrap();
        assert_eq!(f.run.book.scope, initial);
        assert!(f.review.active.is_empty());
        assert_eq!(f.review.sessions[1]["draft_changes"][0]["approved"], false);
        f.workspace
            .write("drafts/start.md", START.replace("Why?", "Why again?"))
            .unwrap();
        f.apply(false, true).unwrap();
        let revised = f.run.book.cards["start"].clone();
        assert_ne!(f.run.book.scope, initial);
        f.workspace.remove_file("drafts/start.md").unwrap();
        f.apply(false, true).unwrap();
        assert_eq!(
            f.review.sessions[4]["approved"]["start"],
            format!("remove:{}", revision(&revised))
        );
        assert!(!f.run.book.lexicon.approved("start"));
    }

    #[test]
    fn setup_and_repeated_text_cannot_be_mistaken_for_voluntary_new_support() {
        let mut f = Fixture::new();
        f.workspace.write("drafts/start.md", START).unwrap();
        f.workspace.write("notes/original.md", "[[start]]").unwrap();
        f.apply(true, true).unwrap();
        f.poll(0);
        let poll = f.poll(60);
        let grant = f.run.claim(&poll).unwrap().unwrap();
        f.run.settle(grant, Completion::Explore, true).unwrap();
        assert!(f.review.reuse.is_empty());
        f.workspace.write("notes/copy.md", "[[start]]").unwrap();
        f.workspace
            .write("notes/authored.md", "- [ ] Why now? [[next]]")
            .unwrap();
        f.workspace.write("drafts/next.md", NEXT).unwrap();
        f.apply(false, true).unwrap();
        let record = &f.review.sessions[1];
        assert_eq!(record["effective_at"], 120);
        assert_eq!(record["relations_added"], 1);
        assert_eq!(record["notes"]["new_questions"], 1);
        for i in 2..6 {
            f.poll(i * 60);
        }
        let poll = f.poll(360);
        let offer = poll.offer.unwrap();
        let grant = f.run.claim(&poll).unwrap().unwrap();
        f.review.link_grant(offer.offer_id, grant.proof.generation);
        let support = &f.review.reuse;
        assert!(!support.iter().any(|r| r["id"] == revision("copy")));
        let linked: Vec<_> = support
            .iter()
            .filter(|r| r["grant_generation"] == grant.proof.generation)
            .collect();
        assert_eq!(linked.len(), 2);
        for row in linked {
            assert_eq!(row["used_by_winner"], true);
            assert_eq!(row["winner_changed"], true);
            assert!(row["without_edit"].is_null());
            assert!(
                grant
                    .envelope
                    .refs
                    .iter()
                    .any(|e| row["references"][0] == e.ref_id)
            );
        }
    }

    #[test]
    fn unexpected_inputs_and_approval_changes_stop_before_a_launch() {
        let f = Fixture::new();
        let check = || {
            f.review
                .verify(&f.location, &f.run.book, &f.run.timeline.released)
        };
        check().unwrap();
        f.workspace.write("released/later.md", "extra").unwrap();
        assert!(check().is_err());
        f.workspace.remove_file("released/later.md").unwrap();
        f.workspace.write("extra", "secret").unwrap();
        assert!(check().is_err());
        f.workspace.remove_file("extra").unwrap();
        f.location.dir.write("approved.json", "foreign").unwrap();
        assert!(check().is_err());
    }
}
