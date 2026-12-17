//! Owner manifest, immutable approval snapshot and create-only initialization.
use std::collections::BTreeMap;
use std::io::{self, ErrorKind};
use std::path::PathBuf;

use cap_std::fs::Dir;
use reverie_core::PARAMETERS;
use reverie_core::delivery;
use reverie_core::projection::history::{Limits, Scan};
use reverie_core::projection::somatic;
use reverie_core::projection::{Blocks, Error, Lexicon, Report, revision, valid_id};
use reverie_core::recovery;
use serde::{Deserialize, Serialize};

use crate::feeds::External;
use crate::files::{self, Location};

const CONFIG_BYTES: usize = 1 << 20;
const LEXICON_BYTES: usize = 16 << 20;
const CONSENT: &str = r#"version = 1

# Authorize only curated local Markdown mirrors. For optional feed snapshots see docs/user/SOURCES.md.
[memory]
roots = []
max_files = 128
max_entries = 1024
max_file_bytes = 65536
max_total_bytes = 1048576
max_fragments = 2048
signal_cap = 0.80

# Owner blocks shared by previews, observations and spark claims.
[gate]
paused = false
quiet = false
# daily_limit = 0
# absolute_limit = 0

# Repeated observation and bounded history.
[observation]
interval_s = 60
retention_s = 86400
sample_size = 128
max_traces = 2048
max_decisions = 128
grace_s = 30

# Delivery is off by default. Use fake writers or an explicit [harness] section.
[delivery]
fake_writers = false
time_zone = "UTC"
queue_s = 300
offer_s = 60
lease_s = 30
hook_delay_s = 10
cooldown_s = 300
outbox = false

# Optional paired observation and private reviews are described in docs/developer/EXPERIMENT.md.
# Direct RAM observation and emergency settings are optional. See docs/user/SOMATIC.md.
# Automatic observation recovery requires a separate opt-in. See docs/user/RECOVERY.md.
# [harness]
# workspace = "/absolute/path/to/disposable-identity"
# interactive = "/absolute/path/to/codex"
# codex = "/absolute/path/to/codex"
# timeout_s = 300
# workspace_write = false
"#;

const BASAL: [(&str, &str); 9] = [
    ("somatic/strain", "The host may be under strain."),
    ("somatic/stillness", "The host has been still."),
    ("somatic/change", "A physical condition has changed."),
    ("epistemic/unresolved", "A question remains open."),
    (
        "epistemic/contradiction",
        "Two expectations appear to conflict.",
    ),
    (
        "epistemic/resonance",
        "Separate observations may be related.",
    ),
    ("epistemic/recurrence", "A pattern may have returned."),
    ("epistemic/novelty", "An observation is unfamiliar."),
    (
        "epistemic/decay",
        "Earlier evidence may be losing relevance.",
    ),
];

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Consent {
    version: u32,
    memory: Memory,
    #[serde(default)]
    gate: Blocks,
    #[serde(default)]
    observation: Limits,
    #[serde(default, skip_serializing_if = "default_delivery")]
    delivery: delivery::Policy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    harness: Option<Harness>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    external: Option<External>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    somatic: Option<somatic::Policy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    experiment: Option<Experiment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trial: Option<reverie_core::projection::trial::Policy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recovery: Option<recovery::Policy>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Experiment {
    pub retention_s: u64,
    pub max_polls: usize,
    pub review_every: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Harness {
    pub workspace: PathBuf,
    pub interactive: Option<PathBuf>,
    pub codex: Option<PathBuf>,
    pub model: Option<String>,
    pub effort: Option<String>,
    #[serde(default = "timeout")]
    pub timeout_s: u64,
    #[serde(default)]
    pub workspace_write: bool,
}

fn timeout() -> u64 {
    300
}

impl Harness {
    fn valid(&self) -> bool {
        self.workspace.is_absolute()
            && (self.interactive.is_some() || self.codex.is_some())
            && self
                .interactive
                .iter()
                .chain(&self.codex)
                .all(|p| p.is_absolute() && p.file_name().is_some())
            && (1..=86400).contains(&self.timeout_s)
            && self.model.as_ref().is_none_or(|s| {
                !s.is_empty()
                    && s.len() <= 128
                    && !s.starts_with('-')
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            })
            && matches!(
                self.effort.as_deref(),
                None | Some("minimal" | "low" | "medium" | "high" | "xhigh")
            )
    }
}

// Preserve the scope fingerprint of M3 homes with default settings.
fn default_delivery(p: &delivery::Policy) -> bool {
    *p == delivery::Policy::default()
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Memory {
    roots: Vec<PathBuf>,
    max_files: usize,
    #[serde(default = "default_entries")]
    max_entries: usize,
    max_file_bytes: usize,
    max_total_bytes: usize,
    max_fragments: usize,
    signal_cap: f64,
}

fn default_entries() -> usize {
    1024
}

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Temperament {
    generator_version: u32,
    seed: u64,
    random_modulation: bool,
    baseline: f64,
    pair_bonus: f64,
    activation_half_life_s: u64,
    recovery_half_life_s: u64,
}

impl Temperament {
    fn fixed(seed: u64) -> Self {
        Self {
            generator_version: 1,
            seed,
            random_modulation: false,
            baseline: PARAMETERS.baseline,
            pair_bonus: PARAMETERS.pair_bonus,
            activation_half_life_s: PARAMETERS.activation_half_life_s,
            recovery_half_life_s: PARAMETERS.recovery_half_life_s,
        }
    }
}

#[derive(Deserialize, Serialize, Default)]
#[serde(deny_unknown_fields)]
struct Pins {
    approved: BTreeMap<String, String>,
}

// Do not propagate errors from parsers or operating system calls across the CLI
// boundary. Even their context lines can contain private input or locators.
fn config<T: serde::de::DeserializeOwned>(
    dir: &Dir,
    name: &str,
    error: &'static str,
) -> io::Result<T> {
    let text =
        files::read(dir, name.as_ref(), CONFIG_BYTES).map_err(|_| io::Error::other(error))?;
    toml::from_str(&text).map_err(|_| io::Error::other(error))
}

fn policy(home: &Dir) -> io::Result<(Consent, Temperament)> {
    let mut consent: Consent = config(home, "consent.toml", "invalid_consent")?;
    if let Some(harness) = &consent.harness {
        if !harness.valid() {
            return Err(io::Error::other("invalid_consent"));
        }
        consent.delivery.wrap = harness.interactive.is_some();
        consent.delivery.codex = harness.codex.is_some();
    }
    if let Some(sources) = &mut consent.external
        && (!sources.validate() || consent.delivery.enabled())
    {
        return Err(io::Error::other("invalid_consent"));
    }
    if let Some(physical) = &consent.somatic
        && (consent.delivery.enabled()
            || !consent.observation.valid()
            || !physical.valid(consent.observation))
    {
        return Err(io::Error::other("invalid_consent"));
    }
    if let Some(p) = consent.experiment
        && (consent.delivery.enabled()
            || !(1..=31 * reverie_core::DAY).contains(&p.retention_s)
            || !(1..=50_000).contains(&p.max_polls)
            || !(1..=50_000).contains(&p.review_every))
    {
        return Err(io::Error::other("invalid_consent"));
    }
    if let Some(p) = consent.trial
        && (!p.valid() || !(consent.delivery.fake_writers || consent.delivery.codex))
    {
        return Err(io::Error::other("invalid_consent"));
    }
    if let Some(p) = consent.recovery
        && (!p.valid() || (p.managed() && consent.delivery.enabled()))
    {
        return Err(io::Error::other("invalid_consent"));
    }
    let m = &consent.memory;
    if consent.version != 1
        || !consent.observation.valid()
        || !consent.delivery.valid()
        || jiff::tz::TimeZone::get(&consent.delivery.time_zone).is_err()
        || [
            m.max_files,
            m.max_entries,
            m.max_file_bytes,
            m.max_total_bytes,
            m.max_fragments,
        ]
        .contains(&0)
        || m.roots.len() > m.max_entries
        || !(0.0..=1.0).contains(&m.signal_cap)
    {
        return Err(io::Error::other("invalid_consent"));
    }
    let profile: Temperament = config(home, "temperament.toml", "invalid_temperament")?;
    if profile != Temperament::fixed(profile.seed) {
        return Err(io::Error::other("invalid_temperament"));
    }
    Ok((consent, profile))
}

fn card_path(lexicon: &Dir, id: &str, create: bool) -> io::Result<(Dir, String)> {
    if !valid_id(id) {
        return Err(io::Error::other("invalid_id"));
    }
    let mut parts = id.split('/');
    let name = format!("{}.md", parts.next_back().unwrap());
    let mut dir = lexicon.try_clone()?;
    for part in parts {
        dir = files::child(&dir, part.as_ref(), create)?;
    }
    Ok((dir, name))
}

fn lexicon(dir: &Dir) -> io::Result<(Lexicon, Pins)> {
    let pins: Pins = config(dir, "approved.toml", "invalid_approvals")?;
    if pins.approved.iter().any(|(id, pin)| {
        !valid_id(id)
            || pin.len() != 64
            || !pin
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
    }) {
        return Err(io::Error::other("invalid_approvals"));
    }
    let mut lexicon = Lexicon::default();
    let mut left = LEXICON_BYTES;
    for (id, pin) in &pins.approved {
        let (parent, name) = card_path(dir, id, false)?;
        let source = files::read(&parent, name.as_ref(), CONFIG_BYTES.min(left))?;
        left -= source.len();
        lexicon
            .approve(id, pin, &source)
            .map_err(|_| io::Error::other("invalid_card"))?;
    }
    Ok((lexicon, pins))
}

fn initialize(seed: u64) -> io::Result<(usize, usize)> {
    let temperament = toml::to_string(&Temperament::fixed(seed)).map_err(io::Error::other)?;
    let home = Location::home(true)?.dir;
    let mut created = 0;
    created += usize::from(files::create_new(
        &home,
        "consent.toml".as_ref(),
        CONSENT.as_bytes(),
    )?);
    created += usize::from(files::create_new(
        &home,
        "temperament.toml".as_ref(),
        temperament.as_bytes(),
    )?);
    let dir = files::child(&home, "lexicon".as_ref(), true)?;
    let mut pins = Pins::default();
    for (id, body) in BASAL {
        let kind = id.split_once('/').unwrap().0;
        let source = format!("---\nid: {id}\nkind: {kind}\n---\n{body}\n");
        let (parent, name) = card_path(&dir, id, true)?;
        if files::create_new(&parent, name.as_ref(), source.as_bytes())? {
            created += 1;
            // Even an identical file left by an interrupted run needs review.
            pins.approved.insert(id.to_owned(), revision(&source));
        }
    }
    let approvals = toml::to_string(&pins).map_err(io::Error::other)?;
    created += usize::from(files::create_new(
        &dir,
        "approved.toml".as_ref(),
        approvals.as_bytes(),
    )?);
    policy(&home)?;
    let (_, active) = lexicon(&dir)?;
    let unapproved = BASAL
        .iter()
        .filter(|(id, _)| !active.approved.contains_key(*id))
        .count();
    Ok((created, unapproved))
}

pub fn init(seed: u64) -> io::Result<String> {
    let (created, unapproved) = initialize(seed)
        .map_err(|_| io::Error::other("incomplete_initialization (conflict or invalid existing files, review before retrying)"))?;
    let preserved = BASAL.len() + 3 - created;
    Ok(format!(
        "init created={created} preserved={preserved} unapproved_basal={unapproved}\n"
    ))
}

fn scan(roots: Vec<Dir>, limits: &Memory) -> io::Result<Vec<String>> {
    let mut entries_left = limits.max_entries;
    let mut left = limits.max_total_bytes;
    let mut notes = vec![];
    for dir in roots {
        let mut names = Vec::new();
        for entry in dir.entries()? {
            entries_left = entries_left
                .checked_sub(1)
                .ok_or_else(|| io::Error::other("entry_limit"))?;
            let name = entry?.file_name();
            if std::path::Path::new(&name)
                .extension()
                .is_some_and(|ext| ext == "md")
            {
                if notes.len() + names.len() >= limits.max_files {
                    return Err(io::Error::other("file_limit"));
                }
                names.push(name);
            }
        }
        names.sort_unstable();
        for name in names {
            let note = files::read(&dir, &name, left.min(limits.max_file_bytes))?;
            left -= note.len();
            notes.push(note);
        }
    }
    Ok(notes)
}

pub struct Authority {
    consent: Consent,
    pub cards: Lexicon,
    pub scope: String,
    pub roots: String,
    pub recovery_scope: Option<String>,
}

pub fn authority(location: &Location) -> io::Result<Authority> {
    let (mut consent, profile) = policy(&location.dir)?;
    let (cards, pins) = files::child(&location.dir, "lexicon".as_ref(), false)
        .and_then(|dir| lexicon(&dir))
        .map_err(|_| io::Error::other("invalid_approved_snapshot"))?;
    // A temporary delivery pause affects decisions but does not change
    // which reviewed configuration the owner has armed.
    let recovery_scope = if consent.recovery.is_some_and(recovery::Policy::managed) {
        Some(revision(
            &serde_json::to_string(&(&consent, &profile, &pins))
                .map_err(|_| io::Error::other("invalid_consent"))?,
        ))
    } else {
        None
    };
    match location.dir.symlink_metadata("PAUSED") {
        Ok(_) => consent.gate.paused = true,
        Err(e) if e.kind() == ErrorKind::NotFound => (),
        Err(_) => return Err(io::Error::other("invalid_consent")),
    }
    // Neither private paths nor card bodies go into the database.
    let scope = revision(
        &serde_json::to_string(&(&consent, &pins))
            .map_err(|_| io::Error::other("invalid_consent"))?,
    );
    let mut roots = consent.memory.roots.clone();
    roots.sort();
    let roots =
        revision(&serde_json::to_string(&roots).map_err(|_| io::Error::other("invalid_consent"))?);
    Ok(Authority {
        consent,
        cards,
        scope,
        roots,
        recovery_scope,
    })
}

impl Authority {
    pub fn recovery(&self) -> recovery::Policy {
        self.consent.recovery.unwrap_or_default()
    }
    pub fn mode(&self) -> &'static str {
        if self.consent.harness.is_some() {
            "harness"
        } else if self.delivery().fake_writers {
            "fake_writers"
        } else {
            "observation_only"
        }
    }

    pub fn harness(&self) -> io::Result<&Harness> {
        self.consent
            .harness
            .as_ref()
            .ok_or_else(|| io::Error::other("harness_disabled"))
    }

    pub fn delivery(&self) -> &delivery::Policy {
        &self.consent.delivery
    }
    pub fn limits(&self) -> Limits {
        self.consent.observation
    }
    pub fn blocks(&self) -> Blocks {
        self.consent.gate
    }
    pub fn somatic(&self) -> Option<&somatic::Policy> {
        self.consent.somatic.as_ref()
    }
    pub fn external(&self) -> Option<&External> {
        self.consent.external.as_ref()
    }
    pub fn experiment(&self) -> Option<Experiment> {
        self.consent.experiment
    }
    pub fn trial(&self) -> Option<reverie_core::projection::trial::Policy> {
        self.consent.trial
    }
    pub fn cap(&self) -> f64 {
        self.consent.memory.signal_cap
    }

    pub fn notes(&self, location: &Location) -> io::Result<Vec<String>> {
        let memory = &self.consent.memory;
        let roots = location
            .roots(&memory.roots)
            .map_err(|e| io::Error::new(e.kind(), "incomplete_scan (invalid or unsafe roots)"))?;
        scan(roots, memory)
            .map_err(|e| io::Error::new(e.kind(), "incomplete_scan (unsafe input or read limit)"))
    }

    pub fn scan<'a>(
        &self,
        notes: &'a [String],
        salt: &'a [u8; 32],
        roots_changed: bool,
    ) -> Scan<'a> {
        Scan {
            notes,
            feeds: None,
            somatic: None,
            max_fragments: self.consent.memory.max_fragments,
            signal_cap: self.cap(),
            blocks: self.blocks(),
            limits: self.limits(),
            salt,
            roots_changed,
        }
    }
}

pub fn snapshot() -> io::Result<Report> {
    let location = Location::home(false).map_err(|_| io::Error::other("invalid_home"))?;
    crate::observer::lifecycle::maintenance::access(&location)?;
    let owner = authority(&location)?;
    let notes = owner.notes(&location)?;
    owner
        .cards
        .project(
            &notes,
            owner.consent.memory.max_fragments,
            owner.cap(),
            owner.blocks(),
        )
        .map_err(|error| match error {
            Error::FragmentLimit => io::Error::other("incomplete_scan (fragment_limit)"),
            _ => io::Error::other("invalid_projection"),
        })
}
