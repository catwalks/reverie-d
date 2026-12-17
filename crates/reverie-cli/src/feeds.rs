//! Owner-named snapshots only. No locator from XML is ever opened.
use std::collections::BTreeSet;
use std::io;

use jiff::{Timestamp, fmt::rfc2822};
use reverie_core::projection::sources::{FeedBatch, Item, MAX_ITEMS, MAX_SIGNAL};
use roxmltree::{Document, Node, ParsingOptions};
use serde::{Deserialize, Serialize};

use crate::files::{self, Location};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct External {
    feeds: Vec<Feed>,
    max_total_bytes: usize,
    max_items: usize,
    pub signal_cap: f64,
}

#[derive(Deserialize, Serialize, PartialOrd, Ord, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Feed {
    name: String,
    namespace: String,
}

fn label(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-".contains(&b))
}

impl External {
    pub fn validate(&mut self) -> bool {
        self.feeds.sort_unstable();
        let mut names = BTreeSet::new();
        (1..=8).contains(&self.feeds.len())
            && (1..=1_048_576).contains(&self.max_total_bytes)
            && (1..=MAX_ITEMS).contains(&self.max_items)
            && (0.0..=MAX_SIGNAL).contains(&self.signal_cap)
            && self
                .feeds
                .iter()
                .all(|f| label(&f.name) && label(&f.namespace) && names.insert(&f.name))
    }

    pub fn scope(&self) -> String {
        // The list is sorted and labels cannot contain the delimiters.
        let identity = self
            .feeds
            .iter()
            .map(|f| format!("{}/{}", f.name, f.namespace))
            .collect::<Vec<_>>()
            .join(",");
        reverie_core::projection::revision(&identity)
    }

    pub fn read(&self, location: &Location) -> io::Result<FeedBatch> {
        let dir = files::child(&location.dir, "feeds".as_ref(), false)?;
        let mut left = self.max_total_bytes;
        let mut items = Vec::new();
        for feed in &self.feeds {
            let name = format!("{}.xml", feed.name);
            let xml = files::read(&dir, name.as_ref(), left)?;
            left -= xml.len();
            parse(&xml, &feed.namespace, &mut items, self.max_items)
                .ok_or_else(|| io::Error::other("invalid_feed"))?;
        }
        Ok(FeedBatch {
            items,
            signal_cap: self.signal_cap,
        })
    }
}

const ATOM: &str = "http://www.w3.org/2005/Atom";

fn children<'a>(parent: Node<'a, 'a>, tag: &'static str) -> impl Iterator<Item = Node<'a, 'a>> {
    let ns = parent.tag_name().namespace();
    parent.children().filter(move |n| {
        n.is_element() && n.tag_name().namespace() == ns && n.tag_name().name() == tag
    })
}

fn only<'a>(parent: Node<'a, 'a>, tag: &'static str) -> Option<Node<'a, 'a>> {
    let mut nodes = children(parent, tag);
    let node = nodes.next()?;
    nodes.next().is_none().then_some(node)
}

fn plain(node: Node<'_, '_>, limit: usize) -> Option<String> {
    if node.children().any(|n| !n.is_text()) {
        return None;
    }
    let text = node.text()?.trim();
    (!text.is_empty() && text.len() <= limit).then(|| text.to_string())
}

pub(crate) fn parse(xml: &str, namespace: &str, items: &mut Vec<Item>, limit: usize) -> Option<()> {
    let doc = Document::parse_with_options(
        xml,
        ParsingOptions {
            allow_dtd: false,
            nodes_limit: 16_384,
            ..ParsingOptions::default()
        },
    )
    .ok()?;
    let root = doc.root_element();
    let atom = root.has_tag_name((ATOM, "feed"));
    let (parent, tag) = if atom {
        (root, "entry")
    } else if root.tag_name().namespace().is_none()
        && root.has_tag_name("rss")
        && root.attribute("version") == Some("2.0")
    {
        (only(root, "channel")?, "item")
    } else {
        return None;
    };
    for entry in children(parent, tag) {
        if items.len() >= limit {
            return None;
        }
        let title = only(entry, "title")?;
        if atom && title.attribute("type").is_some_and(|t| t != "text") {
            return None;
        }
        let title = plain(title, 2048)?;
        let id = plain(only(entry, if atom { "id" } else { "guid" })?, 1024)?;
        let date = plain(
            only(entry, if atom { "published" } else { "pubDate" })?,
            128,
        )?;
        let timestamp = if atom {
            date.parse::<Timestamp>().ok()?
        } else {
            rfc2822::DateTimeParser::new().parse_timestamp(date).ok()?
        };
        let published = u64::try_from(timestamp.as_second()).ok()?;
        let link = if atom {
            children(entry, "link")
                .find(|n| n.attribute("rel").is_none_or(|s| s == "alternate"))
                .and_then(|n| n.attribute("href"))
                .map(str::trim)
        } else {
            children(entry, "link")
                .next()
                .and_then(|n| n.text())
                .map(str::trim)
        }
        .filter(|s| s.len() <= 2048 && (s.starts_with("https://") || s.starts_with("http://")))
        .map(str::to_owned);
        items.push(Item {
            namespace: namespace.to_owned(),
            id,
            published,
            title,
            link,
        });
    }
    Some(())
}
