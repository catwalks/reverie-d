//! Observation only. None of the alternate selections reach the coordinator.
use reverie_core::projection::history::{Caps, Cycle, Trace};
use reverie_core::projection::{Lexicon, Score, sources::MAX_SIGNAL};
use reverie_core::{Channel, PARAMETERS, Reason};

// This experiment is limited to M7 snapshots with no prior grants or feedback.
// For each shared memory origin, enumerate assignments of two distinct, equally
// strong top matches. Preserve both timestamps, channels and expiry exactly.
pub(super) fn visit_ties(
    lexicon: &Lexicon,
    cycle: &Cycle,
    mut visit: impl FnMut([u64; 2], &Score),
) {
    assert_eq!(cycle.threshold, PARAMETERS.baseline);
    for pair in &cycle.candidates {
        if pair.reason != Reason::SameOrigin {
            continue;
        }
        let [a, b] = pair.cards.as_slice() else {
            unreachable!();
        };
        let choices = |card: &str| {
            let top = cycle
                .evidence
                .iter()
                .find(|e| e.selected && e.card == card)
                .unwrap();
            cycle
                .evidence
                .iter()
                .filter(|e| {
                    e.card == top.card
                        && e.channel == Channel::Memory
                        && top.channel == Channel::Memory
                        && e.signal == top.signal
                        && e.at == top.at
                        && e.expires == top.expires
                })
                .collect::<Vec<_>>()
        };
        let right = choices(b);
        for left in choices(a) {
            for &other in &right {
                if left.id == other.id {
                    continue;
                }
                // Mask competing matches for these two card/time slots on a
                // scratch copy only. Let the ordinary gate score and rank again.
                let keep = |e: &Trace| {
                    [left, other].iter().all(|pick| {
                        e.card != pick.card
                            || e.at != pick.at
                            || e.signal != pick.signal
                            || e.id == pick.id
                    })
                };
                let trial = lexicon
                    .replay(
                        cycle.evidence.iter().filter(|e| keep(e)).cloned().collect(),
                        cycle.summary.clock,
                        cycle.gate,
                        Caps {
                            memory: 0.8,
                            external: cycle.summary.activity.external.as_ref().map(|_| MAX_SIGNAL),
                            somatic: None,
                        },
                        (cycle.summary.counts.clone(), cycle.summary.activity.clone()),
                        None,
                    )
                    .unwrap();
                assert_eq!(cycle.activations, trial.activations);
                let candidate = trial
                    .candidates
                    .iter()
                    .find(|c| c.cards == pair.cards)
                    .unwrap();
                assert_eq!(candidate.origins.len(), 2);
                visit([left.id, other.id], candidate);
            }
        }
    }
}

#[test]
fn removing_one_match_can_add_a_proposal() {
    use super::{STEP, fixture};

    // Two paragraphs match both cards. A third matches just one. Use
    // alphabetical order to reproduce the tie without any study material.
    let hits = [
        "A position marker and restart cue could help.",
        "Finding my place failed without a position marker.",
        "Perhaps a position marker could serve as a restart cue.",
    ];
    for (skip, assignments, proposed) in [
        (None, 4, 0),
        (Some(0), 0, 22),
        (Some(1), 2, 0),
        (Some(2), 1, 0),
    ] {
        let notes = hits
            .iter()
            .enumerate()
            .filter_map(|(i, &s)| (Some(i) != skip).then_some(s))
            .collect::<Vec<_>>()
            .join("\n\n");
        let mut run = fixture();
        let mut proposals = 0;
        for minute in 0..=23 {
            let cycle = run.tick(minute * STEP, &notes);
            proposals += usize::from(cycle.summary.proposed_score.is_some());
            let mut trials = 0;
            visit_ties(&run.book.lexicon, &cycle, |_, candidate| {
                trials += 1;
                assert_eq!(candidate.reason == Reason::Winner, minute <= 22);
            });
            assert_eq!(trials, if minute == 0 { 0 } else { assignments });
            assert_eq!(run.ledger.state.frame().spent, 0);
        }
        assert_eq!(proposals, proposed);
    }
}

#[test]
fn different_fragments_do_not_establish_independence() {
    use super::{STEP, fixture};

    let joint = "A position marker doubled as a restart cue in trial one.";
    // Separately observed result, restatement, unrelated sense. The three
    // alternatives look identical to the selector after lexical projection.
    for extra in [
        "In trial two, a restart cue recovered the missing argument.",
        "In trial one, that mark was also the restart cue.",
        "The orchestra waited for a restart cue.",
    ] {
        let mut run = fixture();
        let text = format!("{joint}\n\n{extra}");
        run.tick(0, &text);
        let cycle = run.tick(STEP, &text);
        assert!(cycle.summary.proposed_score.is_none());
        let mut alternatives = Vec::new();
        visit_ties(&run.book.lexicon, &cycle, |_, candidate| {
            assert_eq!(candidate.reason, Reason::Winner);
            alternatives.push(candidate.score);
        });
        assert_eq!(alternatives.len(), 1);
        assert!((alternatives[0] - 0.8425341132293824).abs() < 1e-12);
    }
}

#[test]
fn no_alternative_from_copies_weaker_matches_conflicts_or_syndication() {
    use super::{STEP, feed, fixture};
    for (text, syndicated, rejection) in [
        (
            "position marker and restart cue\n\nPOSITION MARKER AND RESTART CUE",
            false,
            Reason::SameOrigin,
        ),
        (
            "[[bookmark]] and [[cue]]\n\nrestart cue",
            false,
            Reason::SameOrigin,
        ),
        (
            "a position marker in a blank margin\n\nother blank margin",
            false,
            Reason::Conflict,
        ),
        ("position marker and restart cue", true, Reason::SameOrigin),
    ] {
        let mut run = fixture();
        if syndicated {
            let mut copy = feed("second", text, 0);
            copy.namespace = "mirror".into();
            run.timeline.feeds.items = vec![feed("first", text, 0), copy];
        }
        run.tick(0, text);
        let cycle = run.tick(STEP, text);
        assert!(
            cycle
                .candidates
                .iter()
                .any(|c| c.cards.len() == 2 && c.reason == rejection)
        );
        if syndicated {
            let stats = cycle.summary.activity.external.as_ref().unwrap();
            assert_eq!((stats.duplicates, stats.memory_echoes), (1, 1));
            assert!(
                cycle
                    .evidence
                    .iter()
                    .all(|e| e.channel == Channel::External)
            );
        }
        visit_ties(&run.book.lexicon, &cycle, |_, _| {
            panic!("invalid alternative")
        });
    }
}

#[test]
fn age_of_matching_feed_and_new_memory_have_different_effects() {
    use super::{STEP, feed, fixture};

    for (gap, expected, proposed) in [
        (0, 0.65, false), // One estimate update per card and timestamp.
        (1, 0.87488694, true),
        (131, 0.70008787, true),
        (132, 0.69951256, false),
        (507, 0.65065055, false),
    ] {
        let mut run = fixture();
        run.tick(0, "");
        run.timeline.feeds.items = vec![feed("a", "Restart cue study", STEP)];
        if gap > 0 {
            assert!(run.tick(STEP, "").summary.proposed_score.is_none());
        }
        let note = "A restart cue restored the missing argument.";
        let t = (1 + gap) * STEP;
        let cycle = run.tick(t, note);
        assert!((cycle.activations["cue"] - expected).abs() < 1e-8);
        assert_eq!(cycle.summary.proposed_score.is_some(), proposed);
        if gap == 507 {
            let both = format!("{note}\n\nIn a separate trial a position marker saved a minute.");
            let next = run.tick(t + STEP, &both);
            let score = next.summary.proposed_score.unwrap();
            assert!((score - 0.84658859).abs() < 1e-8);
        }
        assert_eq!(run.ledger.state.frame().spent, 0);
    }
}

#[test]
#[cfg_attr(debug_assertions, ignore = "full reference week, run in release mode")]
fn fixed_week_threshold_sensitivity() {
    use super::{Frame, Run, SCANS, START, STEP};

    // With empty feedback history the threshold only cuts off the ranked
    // winner. Sweep above the minimum without reimplementing eligibility.
    let mut run = Run::scripted(true, false).unwrap();
    let frame = Frame {
        threshold: PARAMETERS.min_threshold,
        ..Frame::default()
    };
    let mut winners = vec![];
    for i in 0..SCANS {
        let offset = i * STEP;
        run.timeline.expose(offset);
        let clock = run.ledger.advance(offset).unwrap();
        let cycle = run.evaluate(clock, &frame).unwrap();
        let winner = cycle.candidates.iter().find(|c| c.reason == Reason::Winner);
        winners.push(winner.map(|c| {
            // Day 3 at 11:03 UTC is the frozen misleading headline.
            let misleading = cycle.evidence.iter().any(|e| {
                e.selected
                    && e.channel == Channel::External
                    && e.at == START + 3543 * STEP
                    && c.cards.contains(&e.card)
            });
            (c.cards.clone(), c.score, misleading)
        }));
    }
    assert_eq!(run.ledger.state.generation, 0);
    for (threshold, expected) in [
        (0.750, [122, 10, 13]),
        (0.700, [177, 10, 22]),
        (0.675, [210, 11, 26]),
        (0.651, [246, 11, 31]),
        (0.6505, [246, 11, 31]),
        (0.650, [254, 19, 31]),
        (0.645, [262, 19, 32]),
        (0.640, [279, 20, 33]),
        (0.600, [381, 20, 41]),
        (0.550, [501, 21, 53]),
        (0.500, [646, 23, 66]),
    ] {
        let mut counts = [0; 3];
        let mut last = None;
        for winner in &winners {
            let current = winner.as_ref().filter(|(_, score, _)| *score >= threshold);
            if let Some((cards, _, misleading)) = current {
                counts[0] += 1;
                counts[1] += usize::from(last != Some(cards));
                counts[2] += usize::from(*misleading);
            }
            last = current.map(|(cards, _, _)| cards);
        }
        assert_eq!(counts, expected, "{threshold}");
    }
}
