use std::collections::{BTreeMap, BTreeSet};

use caseless::Caseless;
use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};
use unicode_normalization::UnicodeNormalization;
use unicode_script::{Script, UnicodeScript};

use super::{Counts, Error, FragmentKind};

pub(super) fn separator(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

pub(super) fn normalize(text: &str) -> String {
    normalized(text, false)
}

// CommonMark treats bare URLs as prose. Exclude the whole whitespace-delimited
// token, even if a path looks like a card link or contains a phrase alias.
fn bare_url(word: &str) -> bool {
    let word = word.trim_start_matches(['(', '[', '"', '\'']);
    word.contains("://")
        || word
            .get(..4)
            .is_some_and(|s| s.eq_ignore_ascii_case("www."))
        || word
            .get(..7)
            .is_some_and(|s| s.eq_ignore_ascii_case("mailto:"))
}

pub(super) fn normalized(text: &str, mask_urls: bool) -> String {
    text.chars()
        .map(|c| if separator(c) { ' ' } else { c })
        .nfkc()
        .default_case_fold()
        .nfkc()
        .collect::<String>()
        .split_whitespace()
        .filter(|word| !mask_urls || !bare_url(word))
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn han(c: char) -> bool {
    c.script() == Script::Han
}

pub(super) fn tokens(text: &str) -> Vec<&str> {
    let mut result = vec![];
    let mut start = None;
    for (i, c) in text.char_indices() {
        if c.is_alphanumeric() && !han(c) {
            start.get_or_insert(i);
        } else {
            if let Some(s) = start.take() {
                result.push(&text[s..i]);
            }
            if han(c) {
                result.push(&text[i..i + c.len_utf8()]);
            }
        }
    }
    if let Some(s) = start {
        result.push(&text[s..]);
    }
    result
}

// Never serialize the text or targets. History stores only a salted digest.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Key {
    pub text: String,
    pub targets: BTreeSet<String>,
}

#[derive(Default)]
pub(super) struct Copies {
    checked: bool,
    open: bool,
    item: bool,
}

impl Copies {
    pub fn kind(&self, counts: &mut Counts) -> Option<FragmentKind> {
        if self.checked {
            counts.ambiguous_tasks += usize::from(self.open);
            None
        } else if self.open {
            Some(FragmentKind::OpenTask)
        } else if self.item {
            Some(FragmentKind::ListItem)
        } else {
            Some(FragmentKind::Paragraph)
        }
    }
}

#[derive(Default)]
struct Fragment {
    text: String,
    targets: BTreeSet<String>,
    checked: Option<bool>,
    item: bool,
    html_depth: usize,
}

impl Fragment {
    fn html(&mut self, tag: &str) {
        self.text.push(' ');
        if tag.starts_with("</") {
            self.html_depth = self.html_depth.saturating_sub(1);
        } else if tag.starts_with('<')
            && !tag.starts_with("<!")
            && !tag.starts_with("<?")
            && !tag.ends_with("/>")
        {
            let name = tag[1..]
                .split([' ', '\t', '\n', '>'])
                .next()
                .unwrap_or_default();
            if !matches!(
                name.to_ascii_lowercase().as_str(),
                "area"
                    | "base"
                    | "br"
                    | "col"
                    | "embed"
                    | "hr"
                    | "img"
                    | "input"
                    | "link"
                    | "meta"
                    | "param"
                    | "source"
                    | "track"
                    | "wbr"
            ) {
                self.html_depth += 1;
            }
        }
    }
}

pub(super) fn extract(
    notes: &[String],
    max: usize,
    counts: &mut Counts,
) -> Result<BTreeMap<Key, Copies>, Error> {
    let mut groups = BTreeMap::new();
    let options = Options::ENABLE_TASKLISTS
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | Options::ENABLE_PLUSES_DELIMITED_METADATA_BLOCKS
        | Options::ENABLE_WIKILINKS;
    for note in notes {
        // An explicit provenance declaration can only remove support.
        if note
            .lines()
            .next()
            .is_some_and(|s| s.trim_start_matches('\u{feff}').trim() == "<!-- reverie:external -->")
        {
            counts.excluded_blocks += 1;
            continue;
        }
        // Tight lists omit paragraph events. A loose item's multiple paragraphs
        // still contribute to that one item, independently of its nested items.
        let mut stack: Vec<Fragment> = Vec::new();
        let mut skip = 0usize;
        for (event, range) in Parser::new_ext(note, options).into_offset_iter() {
            if skip != 0 {
                match event {
                    Event::Start(_) => skip += 1,
                    Event::End(_) => skip -= 1,
                    _ => {}
                }
                continue;
            }
            match event {
                Event::Start(
                    Tag::Heading { .. }
                    | Tag::BlockQuote(_)
                    | Tag::CodeBlock(_)
                    | Tag::HtmlBlock
                    | Tag::MetadataBlock(_),
                ) => {
                    counts.excluded_blocks += 1;
                    skip = 1;
                }
                Event::Start(Tag::Item) => stack.push(Fragment {
                    item: true,
                    ..Fragment::default()
                }),
                Event::Start(Tag::Paragraph) if stack.is_empty() => stack.push(Fragment::default()),
                Event::End(TagEnd::Item | TagEnd::Paragraph) => {
                    if event == Event::End(TagEnd::Paragraph)
                        && stack.last().is_some_and(|f| f.item)
                    {
                        stack.last_mut().unwrap().text.push(' ');
                        continue;
                    }
                    let Some(f) = stack.pop() else { continue };
                    let text = normalized(&f.text, true);
                    if text.is_empty() && f.targets.is_empty() {
                        counts.empty += 1;
                        continue;
                    }
                    counts.fragments += 1;
                    if counts.fragments > max {
                        return Err(Error::FragmentLimit);
                    }
                    let key = Key {
                        text,
                        targets: f.targets,
                    };
                    let copies: &mut Copies = groups.entry(key).or_default();
                    copies.item |= f.item;
                    copies.open |= f.checked == Some(false);
                    copies.checked |= f.checked == Some(true);
                    counts.checked += usize::from(f.checked == Some(true));
                }
                _ => {
                    let Some(f) = stack.last_mut() else { continue };
                    match event {
                        Event::InlineHtml(t) => f.html(&t),
                        _ if f.html_depth > 0 => {}
                        Event::TaskListMarker(checked) => f.checked = Some(checked),
                        Event::Text(t) => f.text.push_str(&t),
                        Event::SoftBreak | Event::HardBreak | Event::Code(_) => f.text.push(' '),
                        Event::Start(Tag::Link {
                            link_type: LinkType::WikiLink { .. },
                            ..
                        }) => {
                            // Take the literal target, without case folding, entity
                            // decoding or treating a piped label as an approved ID.
                            let raw = &note[range];
                            if !f
                                .text
                                .rsplit(char::is_whitespace)
                                .next()
                                .is_some_and(bare_url)
                                && let Some(target) =
                                    raw.strip_prefix("[[").and_then(|s| s.strip_suffix("]]"))
                            {
                                f.targets.insert(target.to_owned());
                                f.text.push(' ');
                            }
                            skip = 1;
                        }
                        Event::Start(
                            Tag::Link {
                                link_type: LinkType::Autolink | LinkType::Email,
                                ..
                            }
                            | Tag::Image { .. },
                        ) => {
                            f.text.push(' ');
                            skip = 1;
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    counts.origins = groups.len();
    counts.duplicates = counts.fragments - groups.len();
    Ok(groups)
}

/// Observable syntax only. A question mark does not establish intent.
#[derive(Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct NoteChanges {
    pub new_questions: usize,
    pub new_open_tasks: usize,
    pub closed_tasks: usize,
}

/// Count normalized fragments across the whole authored area. A rename,
/// checked duplicate or deleted file alone is not a new closed task.
pub fn note_changes(
    before: &[String],
    after: &[String],
    limit: usize,
) -> Result<NoteChanges, Error> {
    let before = extract(before, limit, &mut Counts::default())?;
    let after = extract(after, limit, &mut Counts::default())?;
    let mut delta = NoteChanges::default();
    for (key, current) in after {
        let prior = before.get(&key);
        let was_open = prior.is_some_and(|p| p.open && !p.checked);
        delta.new_questions +=
            usize::from(prior.is_none() && !current.checked && key.text.ends_with('?'));
        delta.new_open_tasks += usize::from(!was_open && current.open && !current.checked);
        delta.closed_tasks += usize::from(was_open && current.checked && !current.open);
    }
    Ok(delta)
}
