//! Opt-in synthetic memory experiment. Keep the observation tables, controller
//! and evaluator out of the mounted workspace, including during authoring.
use std::collections::BTreeSet;
use std::io;
use std::time::{Duration, Instant};

use reverie_core::delivery::{Frame, Target};
use reverie_core::projection::{
    Lexicon,
    history::{Clock, Cycle, History, Scan, TypedMemory},
    revision,
};
use reverie_core::sparks::{Contract, Facts, Program, Scores, State, View, since_last_spark};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{
    Book, Documents, Run,
    timeline::{self, START, STEP},
};
use crate::files::{self, Location};

pub(super) const GUIDE: &str = include_str!("../../../../fixtures/m9-v1/guide.md");
pub(super) const BRIEF: &str = include_str!("../../../../fixtures/m9-v1/brief.md");
pub(super) const OBS: &str = include_str!("../../../../fixtures/m9-v1/observations.json");
pub(super) const KEY: &str = "@sparks";
pub(super) const FIRST: u64 = 3600;
pub(super) const SECOND: u64 = 2 * reverie_core::DAY + FIRST;
pub(super) const HORIZON: u64 = SECOND + 2 * STEP;
pub(super) const LINK: &str = "[[return-test]]";
pub(super) const CLIENT: &str = include_str!("spark.py");
pub(super) const CHECK: &str = "Use /spark inspect with the supplied transfer reference to check whether participants could still see the cue.\n";

pub(super) fn standin() -> String {
    include_str!("m9-standin.sh").replace(
        "EXAMPLE",
        include_str!("../../../../fixtures/m9-v1/example.json"),
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    offset: u64,
    order: Vec<u8>,
    scores: Scores,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    explanation: Row,
    transfer: Row,
    cue_visible: bool,
}

pub(super) struct Approved {
    pub text: String,
    pub pin: String,
    program: Program,
}

pub(super) fn pin(text: &str, cards: &Documents) -> String {
    // Binding the bundle to exact card bytes also invalidates outstanding
    // reviews when either side changes independently.
    revision(&serde_json::to_string(&(text, cards)).expect("string map"))
}

impl Approved {
    pub fn parse(text: &str, cards: &Documents, lexicon: &Lexicon) -> io::Result<Self> {
        if text.len() > 16384 {
            return Err(io::Error::other("bundle too large"));
        }
        let program: Program = serde_json::from_str(text).map_err(|e| {
            io::Error::other(format!(
                "invalid sparks.json at line {} column {}",
                e.line(),
                e.column()
            ))
        })?;
        program.validate(lexicon).map_err(io::Error::other)?;
        Ok(Self {
            text: text.to_owned(),
            pin: pin(text, cards),
            program,
        })
    }

    fn preview(&self) -> io::Result<Value> {
        // Never preview the hidden evaluation fixture.
        let first = Scores {
            marker: vec![1, 0, 0, 0],
            reason_note: vec![1, 1, 1, 0],
        };
        let next = Scores {
            marker: vec![1, 1, 0, 0],
            reason_note: vec![0, 1, 1, 0],
        };
        let mut messages = vec![];
        for c in &self.program.contracts {
            let second = c.view == View::PairedTransferV1;
            let facts = Facts::paired(&first, second.then_some(&next)).map_err(io::Error::other)?;
            messages.push(render(c, facts, "sample", "unknown")?);
        }
        Ok(json!({"valid":true,"sample_only":true,"messages":messages,
            "passed_tests":self.program.script.as_ref().map_or(0,|s|s.tests.len()),"pin":self.pin}))
    }
}

pub(super) fn preview(cards: &Documents, text: Option<&str>) -> Value {
    let check = || {
        let lexicon = timeline::lexicon(cards)?;
        let text = text.ok_or_else(|| io::Error::other("missing drafts/sparks.json"))?;
        Approved::parse(text, cards, &lexicon)?.preview()
    };
    check().unwrap_or_else(|e| json!({"valid":false,"reason":e.to_string()}))
}

fn render(contract: &Contract, facts: Facts, reference: &str, label: &str) -> io::Result<Value> {
    let mut inbox = serde_json::to_value(facts)?;
    inbox["since_last_spark"] = json!(label);
    let (before, after) = contract
        .template
        .split_once("{{inbox}}")
        .ok_or_else(|| io::Error::other("missing_slot"))?;
    let message = format!("{before}{}{after}", serde_json::to_string(&inbox)?);
    if message.len() > 4096 {
        return Err(io::Error::other("message_limit"));
    }
    Ok(
        json!({"card":contract.card,"variant":contract.variant,"view":contract.view,
        "ref_id":reference,"template_author":"prior_agent",
        "inbox_author":"reverie","inbox":inbox,"message":message}),
    )
}

pub(super) struct Study {
    data: Fixture,
    key: [u8; 32],
    pub state: State,
    pub baseline: Option<u64>,
    pub faulted: bool,
    pub events: Vec<Value>,
    pub tools: Vec<Value>,
}

impl Study {
    pub fn new() -> io::Result<Self> {
        let data: Fixture = serde_json::from_str(OBS)?;
        let a = &data.explanation;
        let b = &data.transfer;
        if a.offset != FIRST
            || b.offset != SECOND
            || a.order != b.order
            || a.order.len() != a.scores.marker.len()
            || a.order.iter().collect::<BTreeSet<_>>().len() != a.order.len()
        {
            return Err(io::Error::other("invalid_cohort"));
        }
        Facts::paired(&a.scores, Some(&b.scores)).map_err(io::Error::other)?;
        Ok(Self {
            data,
            key: Sha256::digest(OBS).into(),
            state: State::default(),
            baseline: None,
            faulted: false,
            events: vec![],
            tools: vec![],
        })
    }

    fn facts(&self, offset: u64) -> io::Result<Facts> {
        if offset < FIRST {
            return Err(io::Error::other("unreleased_comparison"));
        }
        Facts::paired(
            &self.data.explanation.scores,
            (offset >= SECOND).then_some(&self.data.transfer.scores),
        )
        .map_err(io::Error::other)
    }

    // Only a scheduled observation or a due timer can advance the interpreter.
    // Poll retries and claim rescans reuse the already committed suggestion.
    pub fn advance(&mut self, offset: u64, approved: Option<&Approved>) -> io::Result<bool> {
        if self.faulted {
            return Ok(false);
        }
        let Some(a) = approved else { return Ok(false) };
        let Some(script) = &a.program.script else {
            return Ok(false);
        };
        let event = if offset >= SECOND { SECOND } else { FIRST };
        if offset < event || offset >= event + reverie_core::DAY {
            if self.state.pending.is_some() || self.state.due.is_some() {
                self.state.pending = None;
                self.state.due = None;
                return Ok(true);
            }
            return Ok(false);
        }
        if offset != event && self.state.due.is_none_or(|due| due > offset) {
            return Ok(false);
        }
        let start = Instant::now();
        let step = script.step(&self.state, self.facts(offset)?.input(), event, offset);
        // No return from a failed invocation is usable. Disable just this
        // program until an independently approved revision replaces it.
        let Ok(next) = step else {
            return Ok(self.disable(a, offset, "invalid_script"));
        };
        if start.elapsed() > Duration::from_millis(100) {
            return Ok(self.disable(a, offset, "script_timeout"));
        }
        if next == self.state {
            return Ok(false);
        }
        self.events
            .push(json!({"at":offset,"pin":a.pin,"state":next,"source":event}));
        self.state = next;
        Ok(true)
    }

    fn disable(&mut self, a: &Approved, offset: u64, reason: &str) -> bool {
        self.state = State::default();
        self.faulted = true;
        self.events
            .push(json!({"at":offset,"pin":a.pin,"fault":reason}));
        true
    }

    pub fn checkpoint(&self, scope: &str) -> String {
        json!({"scope":scope,"state":self.state,"faulted":self.faulted}).to_string()
    }

    pub fn project(
        &self,
        history: &mut History,
        lexicon: &Lexicon,
        scan: Scan<'_>,
        clock: Clock,
        frame: &Frame,
        approved: Option<&Approved>,
    ) -> io::Result<Cycle> {
        if clock.at < START + SECOND {
            return super::project(history, lexicon, scan, clock, frame);
        }
        let script = approved.and_then(|a| a.program.script.as_ref());
        let association = script
            .filter(|_| self.state.last_event == Some(SECOND) && self.state.pending.is_some())
            .map(|s| s.card.as_str());
        history
            .synthetic_memory(
                lexicon,
                scan,
                clock,
                frame,
                TypedMemory {
                    fingerprint: self.key,
                    released: START + SECOND,
                    association,
                },
            )
            .map_err(|_| io::Error::other("invalid_typed_observation"))
    }

    pub fn compare(
        &mut self,
        book: &Book,
        mut prior: History,
        scan: Scan<'_>,
        cycle: &Cycle,
        frame: &Frame,
    ) -> io::Result<()> {
        let clock = cycle.summary.clock;
        // Both projections share every preceding poll, approval, grant and
        // outcome. The typed origin exists on both sides, even in silence.
        let alt = self.project(&mut prior, &book.lexicon, scan, clock, frame, None)?;
        self.events.push(
            json!({"at":SECOND,"winner":Target::winner(cycle).map(|t|t.cards),
            "without_script":Target::winner(&alt).map(|t|t.cards),
            "without_script_evidence":alt.evidence}),
        );
        Ok(())
    }

    pub fn is_typed(&self, history: &History, salt: &[u8; 32], id: u64) -> bool {
        history.typed_id(salt, &self.key) == Some(id)
    }

    pub fn extension(
        &self,
        book: &Book,
        history: &History,
        salt: &[u8; 32],
        cycle: &Cycle,
    ) -> io::Result<Value> {
        let Some(winner) = Target::winner(cycle) else {
            return Ok(Value::Null);
        };
        let offset = cycle.summary.clock.at - START;
        let mut messages = vec![];
        let mut labels = vec![];
        for t in cycle.evidence.iter().filter(|t| {
            t.selected
                && winner.cards.contains(&t.card)
                && winner.origins.iter().any(|o| o == t.origin.as_str())
        }) {
            let label = since_last_spark(t.id, self.baseline);
            labels.push(json!({"ref_id":t.origin.as_str(),"since_last_spark":label}));
            let Some(approved) = &book.sparks else {
                continue;
            };
            let program = &approved.program;
            let (variant, view) = if t.at == START + FIRST
                && t.card == "return-test"
                && history
                    .memory_ids(&[LINK.into()], salt, 1)
                    .is_ok_and(|ids| ids.contains(&t.id))
            {
                (None, View::ExplanationV1)
            } else if t.at == START + SECOND
                && history.typed_id(salt, &self.key) == Some(t.id)
                && program.script.as_ref().is_some_and(|s| s.card == t.card)
            {
                (self.state.pending.as_deref(), View::PairedTransferV1)
            } else {
                continue;
            };
            let Some(c) = program.variant(&t.card, variant).filter(|c| c.view == view) else {
                continue;
            };
            messages.push(render(c, self.facts(offset)?, t.origin.as_str(), label)?);
        }
        Ok(json!({"version":1,"messages":messages,"history":labels}))
    }
}

pub(super) fn tool(
    run: &mut Run,
    proof: &super::Proof,
    root: &Location,
    scratch: &tempfile::TempDir,
    grant: Option<&super::Grant>,
) -> io::Result<()> {
    let Some(study) = run.m9.as_mut() else {
        return Ok(());
    };
    let workspace = files::child(&root.dir, "workspace".as_ref(), false)?;
    let notes = files::child(&workspace, "notes".as_ref(), false)?;
    let name = ".spark-request";
    if matches!(notes.symlink_metadata(name),Err(e) if e.kind()==io::ErrorKind::NotFound) {
        return Ok(());
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Request {
        id: String,
        args: Vec<String>,
    }
    let request: Request = serde_json::from_str(&files::read(&notes, name.as_ref(), 512)?)?;
    notes.remove_file(name)?;
    if request.id.len() != 24
        || !request.id.bytes().all(|b| b.is_ascii_hexdigit())
        || study.tools.len() >= 64
    {
        return Err(io::Error::other("invalid_tool_request"));
    }
    let mut result = json!({"unavailable":true});
    if run.ledger.current(proof) {
        match request.args.as_slice() {
            [op] if op == "preview" => {
                result = super::review::Snapshot::preview_workspace(&workspace)
                    .unwrap_or_else(|_| json!({"valid":false,"reason":"invalid workspace files"}));
            }
            [op, reference] if op == "inspect" => {
                if super::review::Review::verify_pins(root, &run.book).is_ok()
                    && let Some(g) = grant
                    && g.proof.hash() == proof.hash()
                    && let Some(messages) = g.row["envelope"]["spark"]["messages"].as_array()
                    && let Some(message) =
                        messages.iter().find(|m| m["ref_id"] == reference.as_str())
                    && g.envelope
                        .refs
                        .iter()
                        .any(|r| r.ref_id == *reference && r.channel == "memory")
                    && g.envelope.emitted_at == run.ledger.state.now()
                    && matches!(
                        message["view"].as_str(),
                        Some("paired-transfer-v1" | "explanation-v1")
                    )
                    && run.book.sparks.is_some()
                    && g.row["scope"] == run.book.scope
                {
                    result = message["inbox"].clone();
                    if message["view"] == "paired-transfer-v1"
                        && g.envelope.emitted_at >= START + SECOND
                        && g.envelope.emitted_at < START + SECOND + reverie_core::DAY
                    {
                        result["cue_visible"] = json!(study.data.cue_visible);
                    }
                }
            }
            _ => {}
        }
    }
    let dir = Location::absolute(&scratch.path().join("results"), false)?;
    if !run.ledger.current(proof) {
        result = json!({"unavailable":true});
    }
    files::export(&dir.dir, &request.id, Some(&serde_json::to_vec(&result)?))?;
    study
        .tools
        .push(json!({"generation":proof.generation,"args":request.args,"result":result}));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverie_core::delivery::Completion;
    const EXAMPLE: &str = include_str!("../../../../fixtures/m9-v1/example.json");
    fn cards() -> Documents {
        ["fresh-case", "return-test"]
            .into_iter()
            .map(|id| {
                (
                    id.to_owned(),
                    format!("---\nid: {id}\nkind: epistemic\n---\nHow would I check this?"),
                )
            })
            .collect()
    }

    #[test]
    fn validation_limits_and_preview_isolation() {
        let cards = cards();
        let a = preview(&cards, Some(EXAMPLE));
        assert_eq!(a, preview(&cards, Some(EXAMPLE)));
        assert_eq!(a["messages"][1]["inbox"]["paired_people"], 4);
        assert!(!a.to_string().contains("cue_visible"));
        assert_eq!(a["passed_tests"], 3);
        for text in [
            EXAMPLE.replace("{{inbox}}", "{{inbox}}{{inbox}}"),
            EXAMPLE.replace("{{inbox}}", "{{source}}"),
            EXAMPLE.replace("{{inbox}}", "/private/source {{inbox}}"),
            EXAMPLE.replace("{{inbox}}", "missing"),
            EXAMPLE.replace("{{inbox}}", &format!("{}{{{{inbox}}}}", "X".repeat(2049))),
            EXAMPLE.replace("\"propose\":\"transfer\"", "\"propose\":\"fake\""),
            EXAMPLE.replace("\"propose\":", "\"refs\":[\"forged\"],\"propose\":"),
            EXAMPLE.replace("\"propose\":", "\"score\":1,\"propose\":"),
            EXAMPLE.replace("complete == 1", "complete == 2"),
            EXAMPLE.replace("explanation_gain > 0", "signal > 0"),
            EXAMPLE.replace("explanation_gain > 0", "state > 0 or timer == 1"),
            EXAMPLE.replace("paired-transfer-v1", "unknown"),
            "0".repeat(16385),
        ] {
            assert_eq!(preview(&cards, Some(&text))["valid"], false, "{text}");
        }
        let mut edited = cards.clone();
        edited.get_mut("fresh-case").unwrap().push(' ');
        assert_ne!(pin(EXAMPLE, &cards), pin(EXAMPLE, &edited));
    }

    fn experiment() -> Run {
        let mut run = Run::scripted(false, false).unwrap();
        run.timeline = timeline::Timeline::supervised(timeline::Brief::Sparks);
        run.m9 = Some(Study::new().unwrap());
        run.book = Book::new(cards()).unwrap();
        let a = Approved::parse(EXAMPLE, &run.book.cards, &run.book.lexicon).unwrap();
        run.book.sparks = Some(a);
        run
    }

    #[test]
    fn program_state_and_reference_survive_duplicate_scans_without_inventing_support() {
        let mut run = experiment();
        assert!(run.m9.as_ref().unwrap().facts(0).is_err());
        for offset in (0..HORIZON).step_by(STEP as usize) {
            let prior = run.history.clone();
            let poll = run.poll(offset, None).unwrap();
            if ![FIRST, SECOND].contains(&offset) {
                assert!(poll.offer.is_none());
                continue;
            }
            let serial = run.history.serial;
            let state: String = run
                .ledger
                .db
                .query_row("SELECT payload FROM spark_state", [], |r| r.get(0))
                .unwrap();
            let saved: Value = serde_json::from_str(&state).unwrap();
            let study = run.m9.as_mut().unwrap();
            assert_eq!(saved["state"], json!(study.state));
            assert!(!study.advance(offset, run.book.sparks.as_ref()).unwrap());
            if offset == SECOND {
                let mut alt = prior;
                let notes = run.timeline.notes(&run.book.notes);
                let disabled = study
                    .project(
                        &mut alt,
                        &run.book.lexicon,
                        timeline::scan(&notes, None, &run.salt),
                        poll.cycle.summary.clock,
                        &run.ledger.state.frame(),
                        None,
                    )
                    .unwrap();
                assert!(Target::winner(&disabled).is_none());
                assert_eq!(alt.serial, serial);
            }
            let grant = run.claim(&poll).unwrap().unwrap();
            assert_eq!(run.history.serial, serial);
            let e = &grant.row["envelope"];
            assert_eq!(e["score"], 0.8);
            assert_eq!(e["refs"][0]["fresh"], false);
            let m = &e["spark"]["messages"][0];
            assert_eq!(m["ref_id"], e["refs"][0]["ref_id"]);
            assert_eq!(
                m["message"],
                run.book
                    .sparks
                    .as_ref()
                    .unwrap()
                    .program
                    .variant(m["card"].as_str().unwrap(), m["variant"].as_str())
                    .unwrap()
                    .template
                    .replace("{{inbox}}", &m["inbox"].to_string())
            );
            assert!(!e.to_string().contains("cue_visible"));
            assert!(!e.to_string().contains("{{inbox}}"));
            if offset == FIRST {
                assert_eq!(m["inbox"]["since_last_spark"], "no_prior_spark");
                assert!(m["inbox"].get("transfer").is_none());
                assert_eq!(
                    m["inbox"]["explanation"],
                    json!({"marker":2,"reason_note":5})
                );
            } else {
                assert_eq!(m["inbox"]["since_last_spark"], "new");
                assert_eq!(m["inbox"]["transfer"], json!({"marker":2,"reason_note":2}));
                assert_eq!(m["inbox"]["same_transfer_successes"], "yes");
                assert_eq!(m["inbox"]["gainers_missing_both_transfer_items"], 3);
            }
            run.settle(grant, Completion::Reflect, true).unwrap();
        }
        assert_eq!(run.report.wakes.len(), 2);
        assert_eq!(run.m9.unwrap().events.len(), 2);
        run.ledger.verify_close().unwrap();
    }

    #[test]
    fn changed_offered_content_never_debits_or_advances_baseline() {
        let mut run = experiment();
        for offset in (0..FIRST).step_by(STEP as usize) {
            run.poll(offset, None).unwrap();
        }
        let offer = run.poll(FIRST, None).unwrap();
        assert!(offer.offer.is_some());
        run.book.sparks = None;
        assert!(run.claim(&offer).unwrap().is_none());
        assert_eq!(run.ledger.state.model.spent, 0);
        assert!(run.m9.unwrap().baseline.is_none());
    }
}
