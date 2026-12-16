use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::Error;

#[derive(Clone, Copy, Deserialize, PartialEq, serde::Serialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Somatic,
    Epistemic,
    Concept,
    Value,
    OpenLoop,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Sensor {
    pub metric: String,
    pub above: f64,
    pub gain: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Header {
    id: String,
    pub kind: Kind,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub related: Vec<String>,
    #[serde(default)]
    pub conflicts: Vec<String>,
    #[serde(default)]
    pub valence: f64,
    #[serde(default)]
    pub sensors: Vec<Sensor>,
}

pub(super) struct ApprovedCard {
    pub header: Header,
    pub body: String,
}

/// Only complete, verified revisions can enter the projection.
#[derive(Default)]
pub struct Lexicon {
    pub(super) cards: BTreeMap<String, ApprovedCard>,
}

pub fn valid_id(id: &str) -> bool {
    id.split('/').all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-'))
    })
}

pub fn revision(markdown: &str) -> String {
    format!("{:x}", Sha256::digest(markdown.as_bytes()))
}

impl Lexicon {
    /// Only counts of changed declarations. A declaration targeting a
    /// missing card is still inactive at evaluation.
    pub fn relation_changes(&self, next: &Self) -> (usize, usize) {
        fn edges(book: &Lexicon) -> BTreeSet<(&str, bool, &str)> {
            book.cards
                .iter()
                .flat_map(|(id, c)| {
                    let related = c
                        .header
                        .related
                        .iter()
                        .map(move |t| (id.as_str(), false, t.as_str()));
                    let conflicts = c
                        .header
                        .conflicts
                        .iter()
                        .map(move |t| (id.as_str(), true, t.as_str()));
                    related.chain(conflicts)
                })
                .collect()
        }
        let (prior, current) = (edges(self), edges(next));
        (
            current.difference(&prior).count(),
            prior.difference(&current).count(),
        )
    }

    pub fn approve(&mut self, id: &str, pin: &str, markdown: &str) -> Result<(), Error> {
        if !valid_id(id) || self.cards.contains_key(id) || pin != revision(markdown) {
            return Err(Error::InvalidRevision);
        }
        let normalized = markdown.replace("\r\n", "\n");
        let source = normalized.strip_prefix("---\n").ok_or(Error::InvalidCard)?;
        let (yaml, body) = source.split_once("\n---\n").ok_or(Error::InvalidCard)?;
        let body = body.trim();
        let header: Header = serde_saphyr::from_str(yaml).map_err(|_| Error::InvalidCard)?;
        if header.id != id
            || body.is_empty()
            || body
                .chars()
                .any(|c| super::markdown::separator(c) && !matches!(c, '\n' | '\t'))
            || !(-1.0..=1.0).contains(&header.valence)
            || header
                .aliases
                .iter()
                .any(|a| super::markdown::normalize(a).is_empty())
            || header
                .related
                .iter()
                .chain(&header.conflicts)
                .any(|other| !valid_id(other) || other == id)
            || header.sensors.iter().any(|s| {
                s.metric.trim().is_empty() || !s.above.is_finite() || !(0.0..=1.0).contains(&s.gain)
            })
        {
            return Err(Error::InvalidCard);
        }
        self.cards.insert(
            id.to_owned(),
            ApprovedCard {
                header,
                body: body.to_owned(),
            },
        );
        Ok(())
    }
}
