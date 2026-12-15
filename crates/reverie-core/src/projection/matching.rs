use std::collections::BTreeMap;

use super::card::Kind;
use super::markdown::{Key, han, normalize, tokens};
use super::{Counts, FragmentKind, Lexicon, Rule};

#[derive(Default)]
struct Node<'a> {
    next: BTreeMap<String, usize>,
    hit: Option<(&'a str, Rule)>,
    ambiguous: bool,
}

/// The flat index avoids recursive traversal and keeps unapproved text out of matches.
pub(super) struct Matcher<'a> {
    lexicon: &'a Lexicon,
    nodes: Vec<Node<'a>>,
}

impl<'a> Matcher<'a> {
    pub fn new(lexicon: &'a Lexicon) -> Self {
        let mut nodes = vec![Node::default()];
        for (id, card) in &lexicon.cards {
            for alias in &card.header.aliases {
                let alias = normalize(alias);
                let words = tokens(&alias);
                let count_han = words.iter().filter(|w| w.starts_with(han)).count();
                let other = words.len() - count_han;
                let rule = if count_han >= 4 || other >= 2 {
                    Rule::Phrase
                } else if count_han >= 2 || other >= 1 {
                    Rule::Alias
                } else {
                    continue;
                };
                let mut index = 0;
                for word in words {
                    if let Some(&child) = nodes[index].next.get(word) {
                        index = child;
                    } else {
                        let child = nodes.len();
                        nodes[index].next.insert(word.to_owned(), child);
                        nodes.push(Node::default());
                        index = child;
                    }
                }
                let node = &mut nodes[index];
                node.ambiguous |= node.hit.is_some_and(|(other, _)| other != id);
                node.hit = Some((id, rule));
            }
        }
        Self { lexicon, nodes }
    }

    pub fn strongest(
        &self,
        key: &Key,
        kind: FragmentKind,
        counts: &mut Counts,
    ) -> BTreeMap<&'a str, Rule> {
        let mut hits = BTreeMap::new();
        for target in &key.targets {
            if let Some((id, _)) = self.lexicon.cards.get_key_value(target) {
                hits.insert(id.as_str(), Rule::Explicit);
            } else {
                counts.unresolved_links += 1;
            }
        }
        let words = tokens(&key.text);
        for start in 0..words.len() {
            let mut node = &self.nodes[0];
            for &word in &words[start..] {
                let Some(&child) = node.next.get(word) else {
                    break;
                };
                node = &self.nodes[child];
                if node.ambiguous {
                    counts.ambiguous_aliases += 1;
                } else if let Some((id, rule)) = node.hit {
                    let strongest = hits.entry(id).or_insert(rule);
                    *strongest = (*strongest).max(rule);
                }
            }
        }
        let open = kind == FragmentKind::OpenTask;
        hits.retain(|id, _| {
            let allowed = open || self.lexicon.cards[*id].header.kind != Kind::OpenLoop;
            counts.requires_open_task += usize::from(!allowed);
            allowed
        });
        if hits.is_empty() {
            let fallback = if open {
                "epistemic/unresolved"
            } else {
                "epistemic/novelty"
            };
            if let Some(card) = self.lexicon.cards.get(fallback)
                && (open || card.header.kind != Kind::OpenLoop)
            {
                hits.insert(fallback, Rule::Fallback);
            }
        }
        hits
    }
}
