//! Projection v1. The caller provides one complete, authorized snapshot.
//! Raw text and content keys are private to this module. Only selected card
//! revisions, numeric evidence, run-local handles and fixed labels may leave it.

mod card;
pub mod experiment;
pub mod history;
mod markdown;
mod matching;
pub mod somatic;
pub mod sources;
pub mod trial;

use serde::{Deserialize, Serialize, Serializer};

use crate::evidence::{Card, Edit, Kind, Observation};
use crate::gate::{Gate, Policy};
use crate::{Candidate, Channel, Model, Reason};

pub use card::Kind as CardKind;
pub use card::{Lexicon, revision, valid_id};
pub use markdown::{NoteChanges, note_changes};

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    InvalidRevision,
    InvalidCard,
    InvalidLimits,
    FragmentLimit,
    InvalidHistory,
    Gate,
}

#[derive(Default, Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Blocks {
    pub paused: bool,
    pub quiet: bool,
    pub daily_limit: Option<usize>,
    pub absolute_limit: Option<usize>,
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct Counts {
    pub files: usize,
    pub fragments: usize,
    pub excluded_blocks: usize,
    pub empty: usize,
    pub origins: usize,
    pub duplicates: usize,
    pub checked: usize,
    pub ambiguous_tasks: usize,
    pub ambiguous_aliases: usize,
    pub unresolved_links: usize,
    pub inactive_edges: usize,
    pub requires_open_task: usize,
    pub fallbacks: usize,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FragmentKind {
    Paragraph,
    ListItem,
    OpenTask,
}

// Ordered from weakest to strongest before the cap is imposed.
#[derive(Debug, Clone, Copy, Serialize, PartialOrd, Ord, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    Fallback,
    Alias,
    Phrase,
    Explicit,
}

impl Rule {
    fn weight(self) -> f64 {
        match self {
            Self::Explicit => 0.80,
            Self::Phrase => 0.65,
            Self::Alias => 0.40,
            Self::Fallback => 0.20,
        }
    }
}

/// An adapter-generated label. Paths and source IDs cannot construct one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct OpaqueRef(String);

impl OpaqueRef {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::borrow::Borrow<str> for OpaqueRef {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

#[derive(Debug, Serialize)]
pub struct Match {
    pub origin: OpaqueRef,
    pub card: String,
    pub fragment: FragmentKind,
    pub rule: Rule,
    pub channel: Channel,
    pub at: u64,
    pub signal: f64,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Score {
    #[serde(skip)]
    pub issue: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub emergency: bool,
    pub cards: Vec<String>,
    pub origins: Vec<OpaqueRef>,
    pub mean_activation: f64,
    pub pair_bonus: f64,
    pub mean_habituation: f64,
    pub score: f64,
    #[serde(serialize_with = "preview_reason")]
    pub reason: Reason,
}

fn preview_reason<S: Serializer>(reason: &Reason, serializer: S) -> Result<S::Ok, S::Error> {
    if *reason == Reason::Winner {
        serializer.serialize_str("proposed")
    } else {
        reason.serialize(serializer)
    }
}

impl Score {
    // Private to this adapter. Only the scratch gate receives run-local handles.
    fn from_candidate(c: &Candidate<'_>) -> Self {
        Self {
            issue: c.issue.to_owned(),
            emergency: c.emergency,
            cards: c.cards.iter().map(|s| s.to_string()).collect(),
            origins: c.origins.iter().map(|s| OpaqueRef(s.to_string())).collect(),
            mean_activation: c.mean_activation,
            pair_bonus: c.pair_bonus,
            mean_habituation: c.mean_habituation,
            score: c.score,
            reason: c.reason,
        }
    }
}

/// A display value with no grant, delivery identifier or observation payload.
#[derive(Debug, Serialize)]
pub struct Preview {
    #[serde(flatten)]
    pub candidate: Score,
    pub approved_text: Vec<String>,
    pub threshold: f64,
    pub channel: Channel,
    pub at: u64,
}

#[derive(Debug, Serialize)]
pub struct Assumptions {
    pub virtual_time: u64,
    pub initial_evidence: usize,
    pub initial_habituation: f64,
    pub active_writer: bool,
    pub budget_used: usize,
    pub random_modulation: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    NoMemoryFiles,
    ZeroCap,
    NoEvidence,
    Proposed,
    #[serde(untagged)]
    Rejected(Reason),
}

impl Decision {
    fn classify(candidates: &[Score], files: usize, cap: f64) -> Self {
        if candidates.iter().any(|c| c.reason == Reason::Winner) {
            Self::Proposed
        } else if let Some(first) = candidates.first() {
            Self::Rejected(first.reason)
        } else if files == 0 {
            Self::NoMemoryFiles
        } else if cap == 0.0 {
            Self::ZeroCap
        } else {
            Self::NoEvidence
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub projection: u8,
    pub mode: &'static str,
    pub model: Model,
    pub assumptions: Assumptions,
    pub threshold: f64,
    pub signal_cap: f64,
    pub gate: Blocks,
    pub counts: Counts,
    pub matches: Vec<Match>,
    pub candidates: Vec<Score>,
    pub decision: Decision,
    pub preview: Option<Preview>,
}

impl Lexicon {
    fn gate(&self, blocks: Blocks, counts: &mut Counts) -> Result<Gate<'_>, Error> {
        let mut cards = vec![];
        let mut edges = vec![];
        for (id, card) in &self.cards {
            cards.push(Card {
                id,
                text: &card.body,
                kind: if card.header.kind == card::Kind::OpenLoop {
                    Kind::OpenLoop
                } else {
                    Kind::Concept
                },
            });
            for target in &card.header.related {
                if self.cards.contains_key(target) {
                    edges.push(Edit::Relate(id, target));
                } else {
                    counts.inactive_edges += 1;
                }
            }
            for target in &card.header.conflicts {
                if self.cards.contains_key(target) {
                    edges.push(Edit::Conflict(id, target));
                } else {
                    counts.inactive_edges += 1;
                }
            }
        }
        let mut gate = Gate::new(Model::Decay, &cards, &edges, &[]).map_err(|_| Error::Gate)?;
        gate.policy = Policy {
            paused: blocks.paused,
            quiet: blocks.quiet,
            daily_limit: blocks.daily_limit,
            absolute_limit: blocks.absolute_limit,
            ..Policy::default()
        };
        Ok(gate)
    }

    pub fn project(
        &self,
        notes: &[String],
        max_fragments: usize,
        signal_cap: f64,
        blocks: Blocks,
    ) -> Result<Report, Error> {
        if max_fragments == 0 || !(0.0..=1.0).contains(&signal_cap) {
            return Err(Error::InvalidLimits);
        }
        let mut counts = Counts {
            files: notes.len(),
            ..Counts::default()
        };
        let groups = markdown::extract(notes, max_fragments, &mut counts)?;
        let matcher = matching::Matcher::new(self);
        let mut matches = vec![];
        let width = groups.len().to_string().len().max(4);
        for (index, (key, copies)) in groups.into_iter().enumerate() {
            let Some(fragment) = copies.kind(&mut counts) else {
                continue;
            };
            for (card, rule) in matcher.strongest(&key, fragment, &mut counts) {
                let signal = signal_cap.min(rule.weight());
                if signal > 0.0 {
                    counts.fallbacks += usize::from(rule == Rule::Fallback);
                    matches.push(Match {
                        origin: OpaqueRef(format!("ref_{:0width$}", index + 1)),
                        card: card.to_owned(),
                        fragment,
                        rule,
                        channel: Channel::Memory,
                        at: 0,
                        signal,
                        selected: false,
                    });
                }
            }
        }

        let mut gate = self.gate(blocks, &mut counts)?;
        let mut batch = matches
            .iter()
            .filter(|m| m.rule != Rule::Fallback)
            .map(|m| Observation {
                card: &m.card,
                origin: m.origin.as_str(),
                channel: m.channel,
                signal: m.signal,
                expires: None,
            })
            .collect::<Vec<_>>();
        gate.observe(&mut batch).map_err(|_| Error::Gate)?;
        let evaluation = gate.evaluate().map_err(|_| Error::Gate)?;
        let threshold = evaluation.threshold;
        let candidates: Vec<_> = evaluation
            .candidates
            .iter()
            .map(Score::from_candidate)
            .collect();
        let preview = evaluation.proposal().map(|c| Preview {
            candidate: Score::from_candidate(c),
            approved_text: c
                .cards
                .iter()
                .map(|id| self.cards[*id].body.clone())
                .collect(),
            threshold,
            channel: Channel::Memory,
            at: 0,
        });
        let selected: Vec<_> = matches
            .iter()
            .map(|m| {
                evaluation.state[m.card.as_str()]
                    .evidence
                    .iter()
                    .any(|e| e.origin == m.origin.as_str())
            })
            .collect();
        for (m, selected) in matches.iter_mut().zip(selected) {
            m.selected = selected;
        }

        let decision = Decision::classify(&candidates, notes.len(), signal_cap);
        Ok(Report {
            projection: 1,
            mode: "preview",
            model: Model::Decay,
            assumptions: Assumptions {
                virtual_time: 0,
                initial_evidence: 0,
                initial_habituation: 0.0,
                active_writer: false,
                budget_used: 0,
                random_modulation: false,
            },
            threshold,
            signal_cap,
            gate: blocks,
            counts,
            matches,
            candidates,
            decision,
            preview,
        })
    }
}

/// Built only for the consumer of a committed spark. No grant credentials,
/// source locators, unapproved hints or content digests belong here.
#[derive(Serialize, Deserialize)]
pub struct Envelope {
    pub protocol: String,
    pub spark_id: u64,
    pub emitted_at: u64,
    pub wake_kind: String,
    pub core: String,
    pub cards: Vec<EnvelopeCard>,
    pub score: f64,
    pub effective_threshold: f64,
    pub refs: Vec<EnvelopeReference>,
    pub allowed_outcomes: [String; 5],
}

#[derive(Serialize, Deserialize)]
pub struct EnvelopeCard {
    pub lexicon_id: String,
    pub kind: CardKind,
    pub activation: f64,
    pub card_text: String,
}

#[derive(Serialize, Deserialize)]
pub struct EnvelopeReference {
    pub ref_id: String,
    pub lexicon_id: String,
    pub channel: String,
    pub fresh: bool,
}

impl Lexicon {
    pub fn approved(&self, id: &str) -> bool {
        self.cards.contains_key(id)
    }

    pub fn envelope(&self, cycle: &history::Cycle, spark_id: u64) -> Option<Envelope> {
        let winner = cycle
            .candidates
            .iter()
            .find(|c| c.reason == Reason::Winner)?;
        let delivery = cycle.delivery?;
        if cycle.mode == "observation_only"
            || cycle.evidence.iter().any(|t| match t.channel {
                Channel::Memory => false,
                Channel::External => delivery != history::Delivery::SyntheticMixed,
                Channel::Somatic | Channel::Replay => true,
            })
        {
            return None;
        }
        let support = cycle.evidence.iter().filter(|t| {
            t.selected && winner.cards.contains(&t.card) && winner.origins.contains(&t.origin)
        });
        // Check the winning support itself, not the mere presence of a note
        // elsewhere in the snapshot. The gate also checks this before ranking.
        if !support.clone().any(|t| t.channel == Channel::Memory) {
            return None;
        }
        let mut cards = vec![];
        for id in &winner.cards {
            let card = self.cards.get(id)?;
            cards.push(EnvelopeCard {
                lexicon_id: id.clone(),
                kind: card.header.kind,
                activation: *cycle.activations.get(id)?,
                card_text: card.body.clone(),
            });
        }
        let emitted_at = cycle.summary.clock.at;
        let refs = support
            .map(|e| EnvelopeReference {
                ref_id: e.origin.as_str().to_owned(),
                lexicon_id: e.card.clone(),
                channel: if e.channel == Channel::External {
                    "external"
                } else {
                    "memory"
                }
                .into(),
                fresh: e.first_observation,
            })
            .collect();
        Some(Envelope {
            protocol: "reverie/v0.1".into(),
            spark_id,
            emitted_at,
            wake_kind: "routine".into(),
            core: winner.issue.clone(),
            cards,
            score: winner.score,
            effective_threshold: cycle.threshold,
            refs,
            allowed_outcomes: ["reflect", "explore", "reach_out", "dismiss", "defer"]
                .map(str::to_owned),
        })
    }
}

#[cfg(test)]
mod tests;
