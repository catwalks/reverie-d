//! Frozen materials. Each record replaces a complete Markdown document or
//! single-entry Atom snapshot. Only released Markdown crosses into the workspace.
use std::collections::BTreeMap;
use std::io;

use reverie_core::DAY;
use reverie_core::projection::history::{Limits, Reading, Scan};
use reverie_core::projection::sources::{FeedBatch, MAX_ITEMS, MAX_SIGNAL};
use reverie_core::projection::{Blocks, Lexicon, revision};
use serde_json::{Value, json};

use crate::feeds;

pub(super) const START: u64 = 1_893_974_400; // 2030-01-07 00:00 UTC
pub(super) const WEEK: u64 = 7 * DAY;
pub(super) const STEP: u64 = 60;
pub(super) const SCANS: u64 = WEEK / STEP;
pub(super) const DAILY: usize = 2;
pub(super) const FRAGMENTS: usize = 2048;

macro_rules! material {
    ($name:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/m7-v1/",
            $name
        ))
    };
}
#[derive(Clone, Copy, Default)]
pub(super) enum Brief {
    #[default]
    Original,
    #[cfg(target_os = "linux")]
    Lexicon128,
    #[cfg(target_os = "linux")]
    Short128,
    #[cfg(target_os = "linux")]
    LinkedMemory,
    #[cfg(target_os = "linux")]
    Sparks,
}

impl Brief {
    pub fn text(self) -> &'static str {
        match self {
            Self::Original => material!("brief.md"),
            #[cfg(target_os = "linux")]
            Self::Lexicon128 => material!("brief-128.md"),
            #[cfg(target_os = "linux")]
            Self::Short128 => material!("brief-short-128.md"),
            #[cfg(target_os = "linux")]
            Self::LinkedMemory => material!("brief-linked.md"),
            #[cfg(target_os = "linux")]
            Self::Sparks => super::m9::BRIEF,
        }
    }
}
pub(super) const GUIDE: &str = material!("guide.md");
const PAST: &str = material!("past.md");
const EVENTS: &str = material!("events.tsv");
#[cfg(target_os = "linux")]
const LINKED: &str = material!("linked.tsv");
const LABELS: &str = material!("labels.tsv");
const FIXED: &str = material!("offline.json");

pub(super) fn materials(brief: Brief) -> Value {
    #[cfg(target_os = "linux")]
    if matches!(brief, Brief::Sparks) {
        use super::m9;
        return json!({"version":"m9-v1","start_utc":START,"step_s":STEP,"horizon_s":m9::HORIZON,
            "memory_changes":2,"feed_deliveries":0,"paced":false,"script_signal":0.8,
            "sha256":{"observations":revision(m9::OBS),"brief":revision(m9::BRIEF),
            "guide":revision(m9::GUIDE),"client":revision(m9::CLIENT),"check":revision(m9::CHECK),"link":revision(m9::LINK)}});
    }
    #[cfg(target_os = "linux")]
    if matches!(brief, Brief::LinkedMemory) {
        return json!({"version":"m7-linked-v1","start_utc":START,"step_s":STEP,"horizon_s":WEEK,
        "memory_changes":3,"feed_deliveries":0,"paced":false,"sha256":{
            "events":revision(LINKED),"past":revision(PAST),"brief":revision(brief.text()),
            "guide":revision(GUIDE)
        }});
    }
    json!({"version":"m7-v1", "start_utc":START, "step_s":STEP, "horizon_s":WEEK,
    "memory_changes":24, "feed_deliveries":70, "sha256":{
        "events":revision(EVENTS), "past":revision(PAST), "brief":revision(brief.text()),
        "guide":revision(GUIDE), "evaluator":revision(LABELS), "offline_cards":revision(FIXED)
    }})
}

pub(super) type Documents = BTreeMap<String, String>;

pub(super) fn fixed_cards() -> Documents {
    serde_json::from_str(FIXED).expect("versioned test lexicon")
}

pub(super) fn lexicon(cards: &Documents) -> io::Result<Lexicon> {
    let mut lexicon = Lexicon::default();
    for (id, source) in cards {
        lexicon
            .approve(id, &revision(source), source)
            .map_err(|_| io::Error::other("invalid_approved_card"))?;
    }
    Ok(lexicon)
}

fn at(day: &str, time: &str) -> Option<u64> {
    let (hour, minute) = time.split_once(':')?;
    let (d, h, m) = (
        day.parse::<u64>().ok()?,
        hour.parse::<u64>().ok()?,
        minute.parse::<u64>().ok()?,
    );
    ((1..=7).contains(&d) && h < 24 && m < 60).then(|| (d - 1) * DAY + h * 3600 + m * 60)
}

struct Event {
    offset: u64,
    slot: &'static str,
    source: &'static str,
    content: String,
}

fn event(line: &'static str) -> Option<Event> {
    let [day, time, source, slot, origin, lag, payload] =
        line.split('\t').collect::<Vec<_>>().try_into().ok()?;
    let offset = at(day, time)?;
    let content = match source {
        "memory" if lag == "-" && origin == "-" => payload.to_owned(),
        "wire" | "mirror" => {
            let original = i64::try_from(START + offset)
                .ok()?
                .checked_sub(lag.parse::<i64>().ok()?.checked_mul(60)?)?;
            let published = jiff::Timestamp::from_second(original).ok()?;
            let title = payload
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            format!(
                r#"<feed xmlns="http://www.w3.org/2005/Atom"><entry><id>{origin}</id><title>{title}</title><published>{published}</published></entry></feed>"#
            )
        }
        _ => return None,
    };
    Some(Event {
        offset,
        slot,
        source,
        content,
    })
}

pub(super) struct Timeline {
    events: std::iter::Peekable<std::vec::IntoIter<Event>>,
    pub released: Documents,
    snapshots: BTreeMap<&'static str, (&'static str, String)>,
    pub feeds: FeedBatch,
    pub labels: BTreeMap<u64, (&'static str, &'static str)>,
}

impl Timeline {
    pub fn new() -> Self {
        Self::build(
            EVENTS,
            LABELS,
            [[5, 8], [5, 10], [4, 10], [0, 20], [5, 10], [0, 6], [5, 6]],
        )
    }

    #[cfg(target_os = "linux")]
    pub fn supervised(brief: Brief) -> Self {
        match brief {
            Brief::Sparks => {
                let mut t = Self::build("", "", [[0; 2]; 7]);
                t.released.clear();
                t
            }
            Brief::LinkedMemory => Self::build(
                LINKED,
                "",
                [[1, 0], [0, 0], [1, 0], [0, 0], [1, 0], [0, 0], [0, 0]],
            ),
            _ => Self::new(),
        }
    }

    fn build(events: &'static str, labels: &'static str, expected: [[usize; 2]; 7]) -> Self {
        let events: Vec<_> = events
            .lines()
            .filter(|s| !s.starts_with('#'))
            .map(|line| event(line).expect("invalid frozen event"))
            .collect();
        assert!(events.windows(2).all(|w| w[0].offset <= w[1].offset));
        let mut counts = [[0; 2]; 7];
        for e in &events {
            counts[(e.offset / DAY) as usize][usize::from(e.source != "memory")] += 1;
        }
        assert_eq!(counts, expected);
        let labels = labels
            .lines()
            .filter(|s| !s.starts_with('#'))
            .map(|line| {
                let [day, time, label, id] = line
                    .split('\t')
                    .collect::<Vec<_>>()
                    .try_into()
                    .expect("label");
                (at(day, time).expect("label time"), (label, id))
            })
            .collect();
        Self {
            events: events.into_iter().peekable(),
            released: Documents::from([("past".into(), PAST.into())]),
            snapshots: BTreeMap::new(),
            feeds: FeedBatch {
                items: vec![],
                signal_cap: MAX_SIGNAL,
            },
            labels,
        }
    }

    pub fn expose(&mut self, offset: u64) -> (usize, usize) {
        let (mut notes, mut deliveries) = (0, 0);
        while let Some(e) = self.events.next_if(|e| e.offset <= offset) {
            if e.source == "memory" {
                self.released.insert(e.slot.into(), e.content);
                notes += 1;
            } else {
                self.snapshots.insert(e.slot, (e.source, e.content));
                deliveries += 1;
            }
        }
        if deliveries > 0 {
            self.feeds.items.clear();
            for (source, xml) in self.snapshots.values() {
                feeds::parse(xml, source, &mut self.feeds.items, MAX_ITEMS)
                    .expect("frozen Atom snapshot");
            }
        }
        (notes, deliveries)
    }

    pub fn notes(&self, authored: &Documents) -> Vec<String> {
        self.released
            .values()
            .chain(authored.values())
            .cloned()
            .collect()
    }
}

pub(super) fn scan<'a>(
    notes: &'a [String],
    feeds: Option<&'a FeedBatch>,
    salt: &'a [u8; 32],
) -> Scan<'a> {
    Scan {
        notes,
        feeds,
        salt,
        roots_changed: false,
        somatic: None,
        limits: Limits::default(),
        signal_cap: 0.8,
        max_fragments: FRAGMENTS,
        blocks: Blocks {
            daily_limit: Some(DAILY),
            ..Blocks::default()
        },
    }
}

pub(super) fn reading(offset: u64, previous: Option<u64>) -> Reading {
    Reading {
        wall: START + offset,
        elapsed: previous.map(|last| offset - last),
    }
}
