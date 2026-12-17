//! Bounded observation programs. The interpreter has no host functions, loops,
//! recursion, dynamic names or authority to construct facts, references or scores.
use crate::projection::{Lexicon, valid_id};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum View {
    ExplanationV1,
    PairedTransferV1,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub card: String,
    pub variant: String,
    pub view: View,
    pub template: String,
    #[serde(default)]
    pub default: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Program {
    pub contracts: Vec<Contract>,
    #[serde(default)]
    pub script: Option<Script>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Script {
    pub card: String,
    pub rules: Vec<Rule>,
    pub tests: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub when: String,
    pub propose: Option<String>,
    #[serde(default)]
    pub withdraw: bool,
    pub remember: Option<String>,
    pub recheck_s: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub explanation_gain: i32,
    pub transfer_gain: Option<i32>,
    pub expect: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scores {
    pub marker: Vec<u8>,
    pub reason_note: Vec<u8>,
}

#[derive(Serialize, Debug, PartialEq, Clone, Copy)]
pub struct Totals {
    pub marker: i32,
    pub reason_note: i32,
}

impl Scores {
    fn totals(&self) -> Result<Totals> {
        if !(1..=128).contains(&self.marker.len())
            || self.marker.len() != self.reason_note.len()
            || self.marker.iter().chain(&self.reason_note).any(|&x| x > 1)
        {
            return Err("invalid binary scores");
        }
        Ok(Totals {
            marker: self.marker.iter().map(|&x| i32::from(x)).sum(),
            reason_note: self.reason_note.iter().map(|&x| i32::from(x)).sum(),
        })
    }
}

#[derive(Serialize, Debug, PartialEq, Clone, Copy)]
pub struct Facts {
    pub paired_people: usize,
    pub explanation: Totals,
    #[serde(flatten)]
    pub comparison: Option<Comparison>,
}

#[derive(Serialize, Debug, PartialEq, Clone, Copy)]
pub struct Comparison {
    pub transfer: Totals,
    pub same_transfer_successes: &'static str,
    pub explanation_gainers: usize,
    pub gainers_missing_both_transfer_items: usize,
}

impl Facts {
    /// The caller must establish the same cohort in the same order before joining.
    pub fn paired(first: &Scores, second: Option<&Scores>) -> Result<Self> {
        let paired_people = first.marker.len();
        let explanation = first.totals()?;
        let comparison = if let Some(second) = second {
            if second.marker.len() != paired_people {
                return Err("incomplete cohort");
            }
            let transfer = second.totals()?;
            let gained = (0..paired_people).filter(|&i| first.marker[i] < first.reason_note[i]);
            Some(Comparison {
                transfer,
                same_transfer_successes: if second.marker == second.reason_note {
                    "yes"
                } else {
                    "no"
                },
                explanation_gainers: gained.clone().count(),
                gainers_missing_both_transfer_items: gained
                    .filter(|&i| second.marker[i] == 0 && second.reason_note[i] == 0)
                    .count(),
            })
        } else {
            None
        };
        Ok(Self {
            paired_people,
            explanation,
            comparison,
        })
    }

    pub fn input(self) -> Input {
        Input {
            explanation_gain: self.explanation.reason_note - self.explanation.marker,
            transfer_gain: self
                .comparison
                .map(|c| c.transfer.reason_note - c.transfer.marker),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub explanation_gain: i32,
    pub transfer_gain: Option<i32>,
}

#[derive(Default, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct State {
    pub last_event: Option<u64>,
    pub memory: Option<i32>,
    pub due: Option<u64>,
    pub pending: Option<String>,
}

impl Input {
    fn field(self, name: &str, state: &State, timer: bool) -> Result<Option<i32>> {
        Ok(match name {
            "complete" => Some(i32::from(self.transfer_gain.is_some())),
            "explanation_gain" => Some(self.explanation_gain),
            "transfer_gain" => self.transfer_gain,
            "state" => state.memory,
            "timer" => Some(i32::from(timer)),
            _ => return Err("unknown field"),
        })
    }

    fn matches(self, expression: &str, state: &State, timer: bool) -> Result<bool> {
        if expression.len() > 256 {
            return Err("condition too long");
        }
        let mut matched = true;
        for (i, term) in expression.split(" and ").enumerate() {
            let mut parts = term.split_ascii_whitespace();
            let (Some(field), Some(op), Some(rhs), None) =
                (parts.next(), parts.next(), parts.next(), parts.next())
            else {
                return Err("expected field operator integer");
            };
            if i >= 8 {
                return Err("too many conditions");
            }
            let n = rhs.parse::<i32>().map_err(|_| "expected integer")?;
            let value = self.field(field, state, timer)?;
            // No comparison, including !=, succeeds with a missing operand.
            matched &= match op {
                "==" => value == Some(n),
                "!=" => value.is_some_and(|x| x != n),
                "<" => value.is_some_and(|x| x < n),
                "<=" => value.is_some_and(|x| x <= n),
                ">" => value.is_some_and(|x| x > n),
                ">=" => value.is_some_and(|x| x >= n),
                _ => return Err("unknown comparison"),
            };
        }
        Ok(matched)
    }
}

impl Script {
    /// One immutable input and at most one outstanding timer per revision.
    /// A timer can reconsider its current event, never create a new origin.
    pub fn step(&self, prior: &State, input: Input, event: u64, now: u64) -> Result<State> {
        if self.rules.is_empty() || self.rules.len() > 16 {
            return Err("expected 1 to 16 rules");
        }
        let timer = prior.last_event == Some(event);
        if prior.last_event.is_some_and(|last| last > event)
            || (timer && prior.due.is_none_or(|due| now < due))
        {
            return Ok(prior.clone());
        }
        let mut next = State {
            last_event: Some(event),
            memory: prior.memory,
            due: None,
            pending: if timer { prior.pending.clone() } else { None },
        };
        for rule in &self.rules {
            if !input.matches(&rule.when, prior, timer)? {
                continue;
            }
            if let Some(name) = &rule.remember {
                next.memory = input.field(name, prior, timer)?;
            }
            if let Some(delay) = rule.recheck_s {
                if !(60..=86400).contains(&delay) {
                    return Err("invalid recheck interval");
                }
                next.due = Some(now.checked_add(delay).ok_or("invalid timer")?);
            }
            if rule.withdraw {
                next.pending = None;
            }
            if input.transfer_gain.is_some() && rule.propose.is_some() {
                next.pending.clone_from(&rule.propose);
            }
            break;
        }
        Ok(next)
    }
}

fn check_id(id: &str) -> bool {
    valid_id(id) && id.len() <= 64 && !id.contains('/')
}

impl Program {
    pub fn variant(&self, card: &str, name: Option<&str>) -> Option<&Contract> {
        self.contracts
            .iter()
            .find(|c| c.card == card && name.map_or(c.default, |v| c.variant == v))
    }

    pub fn validate(&self, lexicon: &Lexicon) -> Result<()> {
        if !(1..=16).contains(&self.contracts.len()) {
            return Err("expected 1 to 16 contracts");
        }
        let mut names = BTreeSet::new();
        let mut defaults = BTreeSet::new();
        for c in &self.contracts {
            if !lexicon.approved(&c.card)
                || !check_id(&c.card)
                || !check_id(&c.variant)
                || !names.insert((&c.card, &c.variant))
                || (c.default && !defaults.insert(&c.card))
            {
                return Err("invalid card or duplicate variant/default");
            }
            let Some((before, after)) = c.template.split_once("{{inbox}}") else {
                return Err("missing inbox slot");
            };
            if c.template.len() > 2048
                || (before.trim().is_empty() && after.trim().is_empty())
                || [before, after].iter().any(|s| {
                    s.contains(['{', '}', '/', '\\'])
                        || s.contains("www.")
                        || s.chars().any(|c| {
                            c != '\n'
                                && (c.is_control()
                                    || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
                        })
                })
            {
                return Err("invalid template");
            }
        }
        let Some(script) = &self.script else {
            return Ok(());
        };
        if !lexicon.approved(&script.card)
            || !(2..=16).contains(&script.tests.len())
            || !(1..=16).contains(&script.rules.len())
        {
            return Err("require approved target, 1 to 16 rules and 2 to 16 cases");
        }
        let sample = Input {
            explanation_gain: 0,
            transfer_gain: None,
        };
        for rule in &script.rules {
            sample.matches(&rule.when, &State::default(), false)?;
            if let Some(name) = &rule.remember {
                sample.field(name, &State::default(), false)?;
            }
            if rule.recheck_s.is_some_and(|n| !(60..=86400).contains(&n)) {
                return Err("invalid recheck interval");
            }
            if let Some(variant) = &rule.propose
                && (rule.withdraw
                    || self
                        .variant(&script.card, Some(variant))
                        .is_none_or(|c| c.view != View::PairedTransferV1))
            {
                return Err("expected a declared paired-transfer-v1 variant");
            }
        }
        let mut results = BTreeSet::new();
        for test in &script.tests {
            if test.explanation_gain.unsigned_abs() > 128
                || test.transfer_gain.is_some_and(|g| g.unsigned_abs() > 128)
            {
                return Err("invalid example gains");
            }
            let input = Input {
                explanation_gain: test.explanation_gain,
                transfer_gain: test.transfer_gain,
            };
            let result = script.step(&State::default(), input, 1, 0)?;
            if result.pending != test.expect {
                return Err("script case failed");
            }
            results.insert(result.pending.is_some());
        }
        if results.len() != 2 {
            return Err("include a proposal and a quiet case");
        }
        Ok(())
    }
}

pub fn since_last_spark(id: u64, baseline: Option<u64>) -> &'static str {
    match baseline {
        _ if id == 0 => "unknown",
        None => "no_prior_spark",
        Some(prior) if prior < id => "new",
        Some(_) => "already_observed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paired_facts_require_full_binary_rows_and_distinguish_equal_totals() {
        let a = Scores {
            marker: vec![0, 0, 1],
            reason_note: vec![0, 1, 1],
        };
        let mut b = Scores {
            marker: vec![0, 0, 1],
            reason_note: vec![1, 0, 0],
        };
        let facts = Facts::paired(&a, Some(&b)).unwrap();
        assert_eq!(facts.input().transfer_gain, Some(0));
        let comparison = facts.comparison.unwrap();
        assert_eq!(comparison.same_transfer_successes, "no");
        assert_eq!(comparison.gainers_missing_both_transfer_items, 1);
        assert_eq!(Facts::paired(&a, None).unwrap().input().transfer_gain, None);
        b.reason_note[2] = 2;
        assert!(Facts::paired(&a, Some(&b)).is_err());
        b.reason_note.pop();
        assert!(Facts::paired(&a, Some(&b)).is_err());
        b.marker.pop();
        assert!(Facts::paired(&a, Some(&b)).is_err());
    }

    #[test]
    fn missing_values_cannot_compare_true_or_run_code() {
        let i = Input {
            explanation_gain: 3,
            transfer_gain: None,
        };
        for op in ["==", "!=", "<", ">", "<=", ">="] {
            assert!(
                !i.matches(&format!("transfer_gain {op} 0"), &State::default(), false)
                    .unwrap()
            );
        }
        for expr in [
            "signal == 5",
            "state == state",
            "complete > 0 or timer == 1",
            "run()",
            "transfer_gain == 1 and ",
            "timer == 0;",
        ] {
            assert!(i.matches(expr, &State::default(), false).is_err());
        }
        assert!(
            i.matches(&["timer == 0"; 9].join(" and "), &State::default(), false)
                .is_err()
        );
        assert_eq!(since_last_spark(42, None), "no_prior_spark");
        assert_eq!(since_last_spark(42, Some(41)), "new");
        assert_eq!(since_last_spark(42, Some(42)), "already_observed");
        assert_eq!(since_last_spark(0, Some(41)), "unknown");
    }

    #[test]
    fn timers_and_state_advance_once_and_can_withdraw() {
        let rule = |when: &str, withdraw: bool| Rule {
            when: when.into(),
            propose: (!withdraw).then(|| "compare".into()),
            withdraw,
            remember: Some("explanation_gain".into()),
            recheck_s: (!withdraw).then_some(60),
        };
        let mut script = Script {
            card: "test".into(),
            tests: vec![],
            rules: vec![
                rule("timer == 1 and state == 2", true),
                rule("timer == 0", false),
            ],
        };
        let input = Input {
            explanation_gain: 2,
            transfer_gain: Some(0),
        };
        let saved = script.step(&State::default(), input, 1, 10).unwrap();
        assert_eq!(saved.pending.as_deref(), Some("compare"));
        assert_eq!(saved.due, Some(70));
        assert_eq!(script.step(&saved, input, 1, 69).unwrap(), saved);
        let next = script.step(&saved, input, 1, 70).unwrap();
        assert_eq!(next.pending, None);
        assert_eq!(next.due, None);
        assert_eq!(script.step(&next, input, 1, 70).unwrap(), next);
        assert_eq!(script.step(&next, input, 0, 100).unwrap(), next);
        script.rules[1].recheck_s = Some(0);
        assert!(script.step(&next, input, 2, 100).is_err());
        assert_eq!(next.memory, Some(2));
    }
}
