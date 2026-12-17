//! Deterministic projection of a complete, authorized batch. Raw fields live
//! for one scan. Only private, salted keys and numeric metadata can persist.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::history::{Clock, Fingerprint, History, Scan, Trace};
use super::{Counts, Error, FragmentKind, Lexicon, Rule, markdown, matching};
use crate::Channel;

pub struct FeedBatch {
    pub items: Vec<Item>,
    pub signal_cap: f64,
}

pub struct Item {
    pub namespace: String,
    pub id: String,
    pub title: String,
    pub published: u64,
    pub link: Option<String>,
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct FeedStats {
    pub items: usize,
    pub admitted: usize,
    pub replayed: usize,
    pub duplicates: usize,
    pub stale: usize,
    pub withheld: usize,
    pub memory_echoes: usize,
}

pub const MAX_IDENTITIES: usize = 2048;
pub const MAX_ITEMS: usize = 256;
pub const MAX_SIGNAL: f64 = 0.65;

#[derive(Clone, Copy)]
pub struct Occurrence {
    pub serial: u64,
    pub namespace: Fingerprint,
    pub title: Fingerprint,
    pub link: Option<Fingerprint>,
    pub at: u64,
    pub expires: u64,
}

impl Occurrence {
    // An expired but continuously visible ID must never come back as a
    // young measurement just because a mirror re-dated the same article.
    pub const RETIRED: Self = Self {
        serial: 0,
        namespace: [0; 32],
        title: [0; 32],
        link: None,
        at: 0,
        expires: 0,
    };
}

fn digest(salt: &Fingerprint, parts: &[&str]) -> Fingerprint {
    let mut hash = Sha256::new();
    hash.update(b"reverie/external/v1");
    hash.update(salt);
    for part in parts {
        hash.update((part.len() as u64).to_be_bytes());
        hash.update(part.as_bytes());
    }
    hash.finalize().into()
}

fn headline(salt: &Fingerprint, text: &str) -> Fingerprint {
    digest(salt, &["title", text])
}

struct Article {
    key: Fingerprint,
    namespace: Fingerprint,
    title: Fingerprint,
    link: Option<Fingerprint>,
    published: u64,
    text: String,
}

impl Article {
    fn new(salt: &Fingerprint, item: &Item) -> Self {
        let text = markdown::normalized(&item.title, true);
        Self {
            key: digest(salt, &["item", &item.namespace, &item.id]),
            namespace: digest(salt, &["namespace", &item.namespace]),
            title: headline(salt, &text),
            link: item.link.as_ref().map(|s| digest(salt, &["link", s])),
            published: item.published,
            text,
        }
    }

    fn overlaps(&self, prior: &Occurrence) -> bool {
        (self.link.is_some() && self.link == prior.link)
            || (self.title == prior.title
                && (self.published == prior.at || self.namespace != prior.namespace))
    }
}

#[derive(Default)]
pub(super) struct Projection {
    pub stats: FeedStats,
    pub traces: Vec<Trace>,
    titles: BTreeSet<Fingerprint>,
}

impl Projection {
    pub fn copied(&self, salt: &Fingerprint, key: &markdown::Key) -> bool {
        !self.titles.is_empty() && self.titles.contains(&headline(salt, &key.text))
    }
}

impl History {
    // Resolve against private history before matching. An alias never creates a
    // second measurement. Ambiguous joins and edited identities fail closed.
    fn resolve(&mut self, item: &Article, deadline: u64) -> Result<Option<Occurrence>, Error> {
        if let Some(old) = self.external.get(&item.key) {
            return Ok(
                (old.serial != 0 && old.title == item.title && old.at <= item.published)
                    .then_some(*old),
            );
        }
        if self.external.len() >= MAX_IDENTITIES {
            return Ok(None);
        }
        let mut aliases = self
            .external
            .values()
            .filter(|old| old.serial != 0 && item.overlaps(old));
        let (serial, at, expires, namespace) = if let Some(old) = aliases.next() {
            if old.title != item.title
                || old.at > item.published
                || aliases.any(|o| o.serial != old.serial)
            {
                return Ok(None);
            }
            // A mirror must not turn a later, independently identified
            // occurrence in the original namespace into a duplicate.
            (old.serial, old.at, old.expires, old.namespace)
        } else {
            self.serial = self.serial.checked_add(1).ok_or(Error::InvalidHistory)?;
            (self.serial, item.published, deadline, item.namespace)
        };
        let occurrence = Occurrence {
            serial,
            at,
            expires,
            namespace,
            title: item.title,
            link: item.link,
        };
        self.external.insert(item.key, occurrence);
        Ok(Some(occurrence))
    }

    pub(super) fn project_feeds(
        &mut self,
        scan: &Scan<'_>,
        clock: Clock,
        lexicon: &Lexicon,
        matcher: &matching::Matcher<'_>,
        counts: &mut Counts,
    ) -> Result<Projection, Error> {
        let mut out = Projection::default();
        let Some(feeds) = scan.feeds else {
            self.external.clear();
            return Ok(out);
        };
        if !(0.0..=MAX_SIGNAL).contains(&feeds.signal_cap) || feeds.items.len() > MAX_ITEMS {
            return Err(Error::InvalidLimits);
        }
        let retention = scan.limits.retention_s;
        // File order and the random database salt must not decide which
        // upstream observation gets the first serial for a tied timestamp.
        let mut items: Vec<_> = feeds.items.iter().collect();
        items.sort_unstable_by_key(|i| (i.published, &i.namespace, &i.id, &i.title, &i.link));
        let articles: Vec<_> = items
            .into_iter()
            .map(|item| Article::new(scan.salt, item))
            .collect();
        let mut present = BTreeMap::new();
        let mut conflicts = BTreeSet::new();
        for a in &articles {
            if present
                .insert(a.key, a.title)
                .is_some_and(|old| old != a.title)
            {
                conflicts.insert(a.key);
            }
        }
        self.external.retain(|key, old| {
            old.expires = old.expires.min(old.at.saturating_add(retention));
            if old.expires > clock.at {
                out.titles.insert(old.title);
                true
            } else {
                *old = Occurrence::RETIRED;
                present.contains_key(key)
            }
        });
        let prior = self.serial;
        let mut selected = BTreeSet::new();
        out.stats.items = articles.len();
        for article in articles {
            if article.text.is_empty() || conflicts.contains(&article.key) {
                out.stats.withheld += 1;
                continue;
            }
            let expires = article.published.saturating_add(retention);
            if article.published > clock.wall || expires <= clock.at {
                out.stats.stale += 1;
                continue;
            }
            let Some(origin) = self.resolve(&article, expires)? else {
                out.stats.withheld += 1;
                continue;
            };
            out.titles.insert(article.title);
            if !selected.insert(origin.serial) {
                out.stats.duplicates += 1;
                continue;
            }
            if origin.serial > prior {
                out.stats.admitted += 1;
            } else {
                out.stats.replayed += 1;
            }
            let key = markdown::Key {
                text: article.text,
                targets: BTreeSet::new(),
            };
            for (id, rule) in matcher.strongest(&key, FragmentKind::Paragraph, counts) {
                if rule == Rule::Fallback || feeds.signal_cap == 0.0 {
                    continue;
                }
                let mut trace = Trace::new(
                    Channel::External,
                    origin.serial,
                    id.to_owned(),
                    origin.at,
                    origin.expires,
                    feeds.signal_cap.min(rule.weight()),
                    lexicon.cards[id].header.valence,
                );
                trace.first_observation = origin.serial > prior;
                out.traces.push(trace);
            }
        }
        Ok(out)
    }
}
