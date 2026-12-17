use super::*;

fn add(lexicon: &mut Lexicon, id: &str, fields: &str) {
    let source = format!("---\nid: {id}\n{fields}\n---\nApproved body");
    lexicon.approve(id, &revision(&source), &source).unwrap();
}

fn pair() -> Lexicon {
    let mut l = Lexicon::default();
    add(
        &mut l,
        "loops/backup",
        "kind: open_loop\naliases: [nightly backup, backup]\nrelated: [jobs/resume]",
    );
    add(
        &mut l,
        "jobs/resume",
        "kind: concept\naliases: [resume boundary, heat, 休眠恢复, 睡眠, 我, Straße]",
    );
    l
}

fn project(l: &Lexicon, note: &str) -> Report {
    l.project(&[note.into()], 128, 0.8, Blocks::default())
        .unwrap()
}

#[test]
fn one_origin_cannot_supply_a_pair_even_with_continuations() {
    for note in [
        "- [ ] nightly backup at the resume boundary",
        "- [ ] nightly **backup**\n  resume boundary",
        "- [ ] nightly backup\n\n  resume boundary",
    ] {
        let r = project(&pair(), note);
        assert_eq!(r.counts.origins, 1);
        assert!(r.preview.is_none());
        assert_eq!(r.matches.len(), 2);
        assert_eq!(r.matches[0].origin, r.matches[1].origin);
        assert!(
            r.candidates
                .iter()
                .any(|c| c.reason == Reason::SameOrigin && c.pair_bonus == 0.0)
        );
    }
    let r = project(&pair(), "- [ ] nightly backup\n  - resume boundary");
    assert_eq!(r.counts.fragments, 2);
    assert_eq!(r.matches[1].fragment, FragmentKind::ListItem);
    assert!((r.preview.unwrap().candidate.score - 0.85).abs() < 1e-12);
}

#[test]
fn checkbox_and_formatting_do_not_create_evidence() {
    let l = pair();
    let r = project(
        &l,
        "- [ ] NIGHTLY **backup**\n- [X] nightly  backup\n- [x] [[jobs/resume]]",
    );
    assert_eq!(r.counts.checked, 2);
    assert_eq!(r.counts.ambiguous_tasks, 1);
    assert_eq!(r.counts.duplicates, 1);
    assert!(r.matches.is_empty());
    let r = project(&l, "nightly backup [[loops/backup]]");
    assert_eq!(r.counts.requires_open_task, 1);
    assert!(r.matches.is_empty());
    let r = project(
        &l,
        "- [X] nightly backup\n- [ ] different nightly backup\n- resume boundary",
    );
    assert!(r.preview.is_some());
}

#[test]
fn markdown_structure_hides_non_memory_text_and_keeps_labels() {
    let note = r#"---
title: "[[jobs/resume]]"
---
# [[jobs/resume]]

> resume boundary
> - [ ] nightly backup

    [[jobs/resume]]

```md
resume boundary
```

<script>[[jobs/resume]]</script>

An `[[jobs/resume]]` and <span>resume boundary</span>.

[label](https://example.org/heat) <https://example.org/heat> ![heat](image)

https://example.org/resume-boundary https://example.org/[[jobs/resume]] www.example.org/heat
"#;
    let r = project(&pair(), note);
    assert!(r.counts.excluded_blocks >= 6);
    assert!(r.matches.is_empty(), "{r:?}");
    let r = project(&pair(), "[resume **boundary**](https://example.org/heat)");
    assert_eq!(r.matches[0].rule, Rule::Phrase);
}

#[test]
fn matching_is_literal_normalized_and_token_aligned() {
    for (note, signal) in [
        ("ＲＥＳＵＭＥ\u{202e}boundary", 0.65),
        ("resume\tBOUNDARY", 0.65),
        ("系统休眠恢复后", 0.65),
        ("进入睡眠", 0.4),
        ("STRASSE", 0.4),
        ("heat, heat, heat!", 0.4),
        ("heat then resume boundary", 0.65),
        ("heat [[jobs/resume]] resume boundary", 0.8),
    ] {
        let r = project(&pair(), note);
        assert_eq!(r.matches.len(), 1, "{note}");
        assert_eq!(r.matches[0].signal, signal, "{note}");
    }
    assert!(project(&pair(), "theater 我").matches.is_empty());
    let r = project(&pair(), "[[heat]] [[JOBS/resume]] [[jobs/resume|heat]]");
    assert_eq!(r.counts.unresolved_links, 3);
    assert!(r.matches.is_empty());
    let r = project(&pair(), "- [ ] backup\n- heat");
    assert!(r.preview.is_none());
    assert!((r.candidates[0].score - 0.6).abs() < 1e-12);
}

#[test]
fn ambiguous_alias_does_not_block_a_distinct_match() {
    let mut l = pair();
    add(
        &mut l,
        "other",
        "kind: value\naliases: [ＲＥＳＵＭＥ-Boundary, another phrase]",
    );
    let r = project(&l, "Resume boundary");
    assert_eq!(r.counts.ambiguous_aliases, 1);
    assert!(r.matches.is_empty());
    let r = project(&l, "resume boundary and another phrase [[jobs/resume]]");
    assert_eq!(r.matches.len(), 2);
    assert_eq!(r.preview.unwrap().candidate.cards, ["jobs/resume"]);
}

#[test]
fn only_the_selected_origin_can_corroborate() {
    let l = pair();
    let r = project(
        &l,
        "- [ ] a nightly backup resume boundary\n- b resume boundary",
    );
    assert_eq!(r.matches.len(), 3);
    assert!(!r.matches[2].selected);
    assert!(r.preview.is_none());
    let r = project(
        &l,
        "- [ ] a nightly backup resume boundary\n- b [[jobs/resume]]",
    );
    assert!(!r.matches[0].selected);
    assert_eq!(r.preview.unwrap().candidate.cards.len(), 2);
}

#[test]
fn conflicts_work_in_either_direction_and_revoked_edges_are_ignored() {
    for conflict in [false, true] {
        let mut l = Lexicon::default();
        let field = if conflict { "conflicts: [b]" } else { "" };
        add(
            &mut l,
            "a",
            &format!("kind: concept\naliases: [alpha beta]\nrelated: [b, inactive]\n{field}"),
        );
        let field = if conflict { "" } else { "conflicts: [a]" };
        add(
            &mut l,
            "b",
            &format!("kind: concept\naliases: [gamma delta]\nrelated: [a]\n{field}"),
        );
        let r = project(&l, "alpha beta\n\ngamma delta");
        assert!(r.preview.is_none());
        assert_eq!(r.counts.inactive_edges, 1);
        assert_eq!(r.candidates.len(), 3);
        assert!(
            r.candidates
                .iter()
                .any(|c| c.reason == Reason::Conflict && c.pair_bonus == 0.0)
        );
    }
}

#[test]
fn fallback_cannot_corroborate_even_with_an_approved_relation() {
    let mut l = pair();
    add(
        &mut l,
        "epistemic/novelty",
        "kind: epistemic\nrelated: [jobs/resume]",
    );
    let r = project(&l, "one\n\ntwo\n\nresume boundary");
    assert_eq!(r.counts.fallbacks, 2);
    assert_eq!(r.candidates.len(), 1);
    assert!(r.preview.is_none());
    assert!(
        r.matches
            .iter()
            .filter(|m| m.rule == Rule::Fallback)
            .all(|m| !m.selected)
    );
}

#[test]
fn validate_complete_card_revisions_before_use() {
    let mut l = Lexicon::default();
    for id in ["", "a//b", "/a", "../a", "A", "a.b", "a\\b", "a/", " a"] {
        assert!(!valid_id(id));
    }
    for source in [
        "id: card\nkind: concept",
        "---\nid: another\nkind: concept\n---\nbody",
        "---\nid: card\nkind: concept\n---\n ",
        "---\nid: card\nkind: concept\n---\nbody\u{1b}[0m",
    ] {
        assert!(l.approve("card", &revision(source), source).is_err());
    }
    for field in [
        "kind: unknown",
        "kind: concept\nkind: value",
        "kind: concept\nvalence: .NaN",
        "kind: concept\nvalence: -1.1",
        "kind: concept\nrelated: [card]",
        "kind: concept\nconflicts: [../bad]",
        "kind: concept\naliases: [\"\"]",
        "kind: concept\naliases: unparsed",
        "kind: concept\nemergency: true",
        "kind: somatic\nsensors: [{metric: t, above: .inf, gain: 1}]",
        "kind: somatic\nsensors: [{metric: t, above: 3, gain: -0.1}]",
    ] {
        let source = format!("---\nid: card\n{field}\n---\nbody");
        assert_eq!(
            l.approve("card", &revision(&source), &source),
            Err(Error::InvalidCard),
            "{field}"
        );
    }
    let crlf = "---\r\nid: card\r\nkind: concept\r\n---\r\nbody\r\n";
    assert_eq!(
        l.approve("card", &revision(&crlf.replace('\r', "")), crlf),
        Err(Error::InvalidRevision)
    );
    l.approve("card", &revision(crlf), crlf).unwrap();
    assert_eq!(
        l.approve("card", &revision(crlf), crlf),
        Err(Error::InvalidRevision)
    );
}

mod history_tests {
    use super::*;
    use history::{Cycle, History, Limits, Reading, Scan, Timing};

    struct Fixture {
        history: History,
        limits: Limits,
        lexicon: Lexicon,
        cap: f64,
        max_fragments: usize,
        roots_changed: bool,
    }

    impl Fixture {
        fn new() -> Self {
            Self {
                history: History::default(),
                limits: Limits {
                    grace_s: 0,
                    ..Limits::default()
                },
                lexicon: pair(),
                cap: 0.8,
                max_fragments: 128,
                roots_changed: false,
            }
        }

        fn tick(&mut self, wall: u64, elapsed: Option<u64>, note: &str) -> Cycle {
            self.scan(wall, elapsed, note, None)
        }

        fn scan(
            &mut self,
            wall: u64,
            elapsed: Option<u64>,
            note: &str,
            feeds: Option<&sources::FeedBatch>,
        ) -> Cycle {
            self.history
                .observe(
                    &self.lexicon,
                    Scan {
                        notes: &[note.into()],
                        feeds,
                        somatic: None,
                        max_fragments: self.max_fragments,
                        signal_cap: self.cap,
                        blocks: Blocks::default(),
                        limits: self.limits,
                        salt: &[42; 32],
                        roots_changed: self.roots_changed,
                    },
                    Reading { wall, elapsed },
                )
                .unwrap()
        }
    }

    fn article(namespace: &str, id: &str, published: u64) -> sources::Item {
        sources::Item {
            namespace: namespace.into(),
            id: id.into(),
            title: "resume boundary".into(),
            published,
            link: None,
        }
    }

    fn batch(items: Vec<sources::Item>) -> sources::FeedBatch {
        sources::FeedBatch {
            items,
            signal_cap: 0.65,
        }
    }

    #[test]
    fn mixed_writer_requires_explicit_synthetic_path_and_selected_memory() {
        use crate::delivery::Frame;
        let mut f = Fixture::new();
        let frame = Frame::default();
        let clock = history::Clock::advance(
            None,
            Reading {
                wall: 200,
                elapsed: None,
            },
            f.limits,
        );
        let items = batch(vec![article("one", "a", 170), article("one", "b", 180)]);
        let notes = ["- [ ] nightly backup".into()];
        let scan = || Scan {
            notes: &notes,
            feeds: Some(&items),
            somatic: None,
            max_fragments: 128,
            signal_cap: 0.8,
            blocks: Blocks::default(),
            limits: f.limits,
            salt: &[42; 32],
            roots_changed: false,
        };
        assert!(
            f.history
                .observe_at(&f.lexicon, scan(), clock, None, Some(&frame))
                .is_err()
        );
        assert!(
            f.history
                .synthetic_mixed(
                    &f.lexicon,
                    Scan {
                        feeds: None,
                        ..scan()
                    },
                    clock,
                    &frame
                )
                .is_err()
        );
        let mut observation = History::default()
            .observe_at(&f.lexicon, scan(), clock, None, None)
            .unwrap();
        observation.mode = "synthetic_mixed";
        assert!(f.lexicon.envelope(&observation, 1).is_none());
        assert!(
            f.lexicon
                .replay(
                    observation.evidence,
                    clock,
                    Blocks::default(),
                    history::Caps {
                        memory: 0.8,
                        external: Some(0.65),
                        somatic: None
                    },
                    Default::default(),
                    Some(&frame)
                )
                .is_err()
        );

        let first = f
            .history
            .synthetic_mixed(&f.lexicon, scan(), clock, &frame)
            .unwrap();
        assert_eq!(first.summary.decision, Decision::Proposed);
        assert!(first.evidence.iter().all(|e| e.first_observation));
        let claim = f
            .history
            .synthetic_mixed(&f.lexicon, scan(), clock, &frame)
            .unwrap();
        let env = f.lexicon.envelope(&claim, 1).unwrap();
        assert!(env.refs.iter().all(|r| !r.fresh));
        assert!(env.refs.iter().any(|r| r.channel == "memory"));
        assert!(env.refs.iter().any(|r| r.channel == "external"));
        assert_eq!(claim.evidence[0].at, 170);
        // A note elsewhere in the snapshot cannot qualify this strong article-only candidate.
        let removed = f
            .history
            .synthetic_mixed(
                &f.lexicon,
                Scan {
                    notes: &["some unrelated text".into()],
                    ..scan()
                },
                clock,
                &frame,
            )
            .unwrap();
        assert!(removed.candidates[0].score > removed.threshold);
        assert_eq!(
            removed.summary.decision,
            Decision::Rejected(Reason::ExternalOnly)
        );
        assert!(f.lexicon.envelope(&removed, 2).is_none());
    }

    #[test]
    fn unchanged_and_redated_mirrors_expire_at_the_original_deadline() {
        let mut f = Fixture::new();
        f.limits.retention_s = 100;
        let mut items = batch(vec![article("mirror", "m", 140), article("one", "a", 100)]);
        let first = f.scan(150, None, "", Some(&items));
        assert_eq!(first.evidence.len(), 1);
        let original = &first.evidence[0];
        assert_eq!(
            (original.at, original.expires, original.channel),
            (100, 200, Channel::External)
        );
        assert_eq!(
            first.summary.decision,
            Decision::Rejected(Reason::ExternalOnly)
        );
        items.items.reverse();
        let reversed = f.scan(151, None, "", Some(&items));
        assert_eq!(reversed.evidence[0].id, original.id);
        items.items.remove(0);
        items.items[0].published = 195;
        let later = f.scan(199, None, "", Some(&items));
        assert_eq!(later.evidence[0].id, original.id);
        assert_eq!(later.evidence[0].at, 100);
        assert!(
            (later.activations["jobs/resume"] - 0.65 * (-99.0f64 / 3600.0).exp2()).abs() < 1e-12
        );
        assert!(f.scan(200, None, "", Some(&items)).evidence.is_empty());
        assert_eq!(f.history.external.len(), 1);
        assert!(
            f.history
                .external
                .values()
                .all(|t| t.serial == 0 && t.at == 0 && t.title == [0; 32])
        );
        f.limits.retention_s = 1000;
        assert!(f.scan(201, None, "", Some(&items)).evidence.is_empty());
        f.scan(202, None, "", Some(&batch(vec![])));
        assert!(f.history.external.is_empty());
    }

    #[test]
    fn a_new_occurrence_survives_mirroring_and_shares_the_trace_limit() {
        let mut f = Fixture::new();
        let mut items = batch(vec![article("one", "a", 100), article("mirror", "m", 110)]);
        let first = f.scan(140, None, "", Some(&items));
        items.items.push(article("one", "b", 150));
        f.limits.max_traces = 1;
        let later = f.scan(160, None, "", Some(&items));
        assert_eq!(later.summary.activity.pruned, 1);
        assert_ne!(later.evidence[0].id, first.evidence[0].id);
        assert_eq!(later.evidence[0].at, 150);
        f.limits.max_traces = 3;
        let mixed = f.scan(161, None, "- [ ] nightly backup", Some(&items));
        assert_eq!(mixed.evidence.len(), 3);
        assert_eq!(mixed.evidence[0].id, first.evidence[0].id);
        assert_eq!(mixed.summary.decision, Decision::Proposed);
        assert!(f.lexicon.envelope(&mixed, 1).is_none());
    }

    #[test]
    fn feed_capacity_and_ambiguous_revisions_never_displace_retained_ids() {
        let mut f = Fixture::new();
        let mut edited = article("one", "a", 100);
        edited.title = "another title".into();
        let conflict = batch(vec![article("one", "a", 100), edited]);
        let c = f.scan(100, None, "", Some(&conflict));
        assert_eq!(c.summary.activity.external.unwrap().withheld, 2);
        assert!(c.evidence.is_empty());
        assert!(f.history.external.is_empty());
        // Distinct, live occurrence IDs with a single shared title and time
        // consume identity slots but still contribute only one measurement.
        for offset in (0..sources::MAX_IDENTITIES).step_by(sources::MAX_ITEMS) {
            let items = batch(
                (offset..offset + sources::MAX_ITEMS)
                    .map(|n| article("one", &n.to_string(), 100))
                    .collect(),
            );
            let c = f.scan(100, None, "", Some(&items));
            assert_eq!(c.evidence.len(), 1);
            assert_eq!(c.evidence[0].id, 1);
        }
        let next = batch(vec![article("one", "new", 101), article("one", "0", 100)]);
        let c = f.scan(101, None, "", Some(&next));
        assert_eq!(c.summary.activity.external.unwrap().withheld, 1);
        assert_eq!(c.evidence.len(), 1);
        assert_eq!(c.evidence[0].id, 1);
        assert_eq!(f.history.external.len(), sources::MAX_IDENTITIES);
    }

    #[test]
    fn old_memory_is_not_destroyed_by_a_matching_headline() {
        let mut f = Fixture::new();
        let memory = f.tick(10, None, PAIR);
        let mixed = f.scan(20, None, PAIR, Some(&batch(vec![article("one", "a", 20)])));
        assert_eq!(mixed.summary.activity.external.unwrap().memory_echoes, 1);
        assert_eq!(mixed.evidence.len(), 2);
        assert_eq!(mixed.evidence[1].channel, Channel::External);
        let after = f.tick(30, None, PAIR);
        let mut baseline = Fixture::new();
        baseline.tick(10, None, PAIR);
        let control = baseline.tick(30, None, PAIR);
        assert_eq!(after.activations, control.activations);
        assert_eq!(after.summary.proposed_score, control.summary.proposed_score);
        assert_eq!(after.evidence[1].id, memory.evidence[1].id);
        assert_eq!(after.evidence[1].at, 10);
        assert!(f.history.external.is_empty());
    }

    #[test]
    fn issue_shadow_requires_one_unexpired_approved_target_covering_all_support() {
        use crate::delivery::{Frame, Target};
        let mut f = Fixture::new();
        let cycle = f.tick(100, None, PAIR);
        let winner = Target::winner(&cycle).unwrap();
        let mut old = winner.clone();
        old.cards = vec![winner.issue.clone()];
        let compare = |handled| {
            f.lexicon.issue_shadow(
                &cycle,
                &Frame {
                    handled,
                    ..Frame::default()
                },
            )
        };
        let mut left = old.clone();
        let mut right = old.clone();
        left.origins.remove(0);
        right.origins.pop();
        assert_eq!(compare(vec![left.clone()]), None);
        assert_eq!(compare(vec![left, right]), None);
        assert_eq!(
            compare(vec![Target {
                until: 100,
                ..old.clone()
            }]),
            None
        );
        assert_eq!(
            compare(vec![Target {
                issue: "another".into(),
                ..old.clone()
            }]),
            None
        );
        assert_eq!(
            compare(vec![Target {
                cards: vec!["withdrawn".into()],
                ..old.clone()
            }]),
            None
        );
        old.origins.push("another".into());
        let change = compare(vec![old]).unwrap();
        assert_eq!(change.support_count, 2);
        assert_eq!(change.replacement_score, None);
        assert_eq!(Target::winner(&cycle), Some(winner));
    }

    #[test]
    fn an_ordinary_concept_id_is_not_an_open_question() {
        use crate::delivery::{Frame, Target};
        let mut f = Fixture::new();
        let cycle = f.tick(100, None, LINK);
        let mut prior = Target::winner(&cycle).unwrap();
        prior.cards.push("loops/backup".into());
        let frame = Frame {
            handled: vec![prior],
            ..Frame::default()
        };
        assert_eq!(f.lexicon.issue_shadow(&cycle, &frame), None);
    }

    const LINK: &str = "[[jobs/resume]]";
    const PAIR: &str = "- [ ] nightly backup\n\nresume boundary";

    #[test]
    fn restart_and_suspend_decay_once_preserving_original_channel_and_time() {
        for elapsed in [None, Some(2), Some(3600)] {
            let mut f = Fixture::new();
            let first = f.tick(100, None, LINK);
            let later = f.tick(3700, elapsed, &format!("{LINK}\n\n{LINK}"));
            assert_eq!(first.summary.decision, Decision::Proposed);
            assert_eq!(
                later.summary.clock.timing,
                if elapsed.is_none() {
                    Timing::Restart
                } else {
                    Timing::Resume
                }
            );
            assert_eq!(later.summary.clock.elapsed_s, 3600);
            assert_eq!(later.activations["jobs/resume"], 0.4);
            assert_eq!(later.summary.counts.duplicates, 1);
            assert_eq!(later.summary.activity.replayed, 1);
            assert_eq!(later.summary.activity.first_seen, 0);
            assert_eq!(later.evidence.len(), 1);
            let t = &later.evidence[0];
            assert_eq!(t.origin, first.evidence[0].origin);
            assert_eq!(t.channel, Channel::Memory);
            assert_eq!(t.at, 100);
            assert_eq!(t.expires, first.evidence[0].expires);
            assert_eq!(
                later.summary.decision,
                Decision::Rejected(Reason::BelowThreshold)
            );
        }
    }

    #[test]
    fn startup_rollback_and_resume_observe_grace_without_rejuvenation() {
        let mut f = Fixture::new();
        f.limits.grace_s = 10;
        let start = f.tick(1000, None, LINK);
        assert_eq!(
            start.summary.decision,
            Decision::Rejected(Reason::ResumeGrace)
        );
        let next = f.tick(1010, Some(10), LINK);
        assert_eq!(next.summary.decision, Decision::Proposed);
        let rollback = f.tick(800, Some(2), LINK);
        assert_eq!(rollback.summary.clock.timing, Timing::Rollback);
        assert_eq!(rollback.summary.clock.at, 1012);
        assert!(rollback.activations["jobs/resume"] < next.activations["jobs/resume"]);
        assert_eq!(
            rollback.summary.decision,
            Decision::Rejected(Reason::ResumeGrace)
        );
        let restart = f.tick(900, None, LINK);
        assert_eq!(restart.summary.clock.at, 1012);
        assert_eq!(restart.activations, rollback.activations);
        let resumed = f.tick(1120, Some(1), LINK);
        assert_eq!(resumed.summary.clock.timing, Timing::Resume);
        assert_eq!(
            resumed.summary.decision,
            Decision::Rejected(Reason::ResumeGrace)
        );
        assert_eq!(resumed.summary.clock.grace_until, 1130);
    }

    #[test]
    fn resampling_and_deferred_sampling_are_not_new_measurements() {
        let mut f = Fixture::new();
        f.limits.sample_size = 1;
        let one = f.tick(0, None, PAIR);
        assert_eq!(one.summary.activity.pending, 1);
        assert_eq!(one.evidence.len(), 1);
        let two = f.tick(3600, None, PAIR);
        assert_eq!(two.summary.activity.pending, 0);
        assert_eq!(two.summary.activity.first_seen, 0);
        assert_eq!(two.evidence.len(), 2);
        assert!(two.evidence.iter().all(|t| t.at == 0));
        assert!((two.candidates[0].score - 0.525).abs() < 1e-12);
        let echo = f.tick(3600, Some(0), PAIR);
        assert_eq!(echo.activations, two.activations);
        assert_eq!(echo.summary.activity.replayed, 2);
    }

    #[test]
    fn same_time_tie_then_fresh_observation_then_retraction() {
        let mut f = Fixture::new();
        let initial = f.tick(0, None, "a resume boundary\n\nb resume boundary");
        assert_eq!(initial.activations["jobs/resume"], 0.65);
        assert!(initial.evidence[0].selected);
        assert!(!initial.evidence[1].selected);
        let next = f.tick(3600, None, "b resume boundary\n\nc heat");
        let predicted = 0.65 / 2.0;
        assert!(
            (next.activations["jobs/resume"] - (predicted + (1.0 - predicted) * 0.4)).abs() < 1e-12
        );
        assert_eq!(next.summary.activity.removed, 1);
        assert_eq!(next.evidence[0].origin, initial.evidence[1].origin);
        let removed = f.tick(3600, Some(0), "c heat");
        assert_eq!(removed.activations["jobs/resume"], 0.4);
        let restored = f.tick(3601, Some(1), "a resume boundary");
        assert_eq!(restored.evidence[0].at, 0);
        assert_eq!(restored.evidence[0].origin, initial.evidence[0].origin);
    }

    #[test]
    fn expiry_is_exclusive_and_continuous_presence_cannot_rearm_it() {
        let mut f = Fixture::new();
        f.limits.retention_s = 10;
        f.tick(20, None, LINK);
        assert!(f.tick(29, Some(9), LINK).summary.traces == 1);
        let expired = f.tick(30, Some(1), LINK);
        assert_eq!(expired.summary.activity.expired, 1);
        assert!(expired.evidence.is_empty());
        f.limits.retention_s = 1000;
        assert!(f.tick(100, None, LINK).evidence.is_empty());
        assert_eq!(f.history.origins.len(), 1);
        assert_eq!(f.history.origins.values().next().unwrap().id, 0);
        f.tick(101, None, "");
        assert!(f.history.origins.is_empty());
        assert_eq!(f.tick(102, None, LINK).evidence[0].at, 102);
        f.limits.retention_s = 1;
        assert!(f.tick(103, None, LINK).evidence.is_empty());
    }

    #[test]
    fn bounded_trace_selection_and_identity_churn() {
        let mut f = Fixture::new();
        f.limits.max_traces = 1;
        f.tick(4, None, LINK);
        let newest = f.tick(5, Some(1), "[[jobs/resume]]\n\n- [ ] nightly backup");
        assert_eq!(newest.summary.activity.pruned, 1);
        assert_eq!(newest.evidence.len(), 1);
        assert_eq!(newest.evidence[0].card, "loops/backup");
        assert_eq!(f.tick(6, Some(1), LINK).evidence[0].at, 4);
        let mut f = Fixture::new();
        f.max_fragments = 1;
        for i in 0..10 {
            f.tick(i, Some(1), &format!("{i} heat"));
            assert!(f.history.origins.len() <= 2);
        }
        assert!(f.tick(10, None, "0 heat").evidence.is_empty());
    }

    #[test]
    fn consent_and_review_changes_rebuild_without_inventing_a_fresh_origin() {
        let mut f = Fixture::new();
        let event = f.tick(2, None, PAIR);
        assert_eq!(event.summary.decision, Decision::Proposed);
        let checked = f.tick(3, None, &PAIR.replace("[ ]", "[x]"));
        assert_eq!(checked.evidence.len(), 1);
        f.cap = 0.45;
        let capped = f.tick(4, None, PAIR);
        assert!(
            capped
                .evidence
                .iter()
                .all(|t| t.signal == 0.45 && t.at == 2)
        );
        f.lexicon.cards.remove("jobs/resume");
        let revoked = f.tick(5, None, PAIR);
        assert_eq!(revoked.evidence.len(), 1);
        assert_eq!(revoked.summary.counts.inactive_edges, 1);
        f.roots_changed = true;
        let withdrawn = f.tick(6, None, "");
        assert!(withdrawn.evidence.is_empty());
        assert!(f.history.origins.is_empty());
    }
}

#[test]
fn authored_changes_count_questions_task_closure_and_relationship_edits() {
    let before = ["- [ ] Earlier work\n- [ ] Removed\n\nWhy?\n".to_owned()];
    let after =
        ["- [x] Earlier **work**\n- [ ] New work\n\nWhy?\n\nWhat next?\n\nWhat next?".to_owned()];
    assert_eq!(
        note_changes(&before, &after, 32).unwrap(),
        NoteChanges {
            new_questions: 1,
            new_open_tasks: 1,
            closed_tasks: 1
        }
    );
    let ambiguous = ["- [x] Earlier work\n- [ ] Earlier work".to_owned()];
    assert_eq!(
        note_changes(&before, &ambiguous, 32).unwrap().closed_tasks,
        0
    );
    assert_eq!(note_changes(&before, &after, 1), Err(Error::FragmentLimit));
    let mut changed = Lexicon::default();
    add(
        &mut changed,
        "loops/backup",
        "kind: open_loop\nconflicts: [jobs/resume]",
    );
    assert_eq!(pair().relation_changes(&changed), (1, 1));
    assert_eq!(pair().relation_changes(&pair()), (0, 0));
}
