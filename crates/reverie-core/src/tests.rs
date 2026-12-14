use crate::evidence::{Admission, Channel, Edit, Observation};
use crate::gate::{Batch, Emergency, FeedbackStatus, Gate, Outcome, Policy, Reason};
use crate::scenarios::{HEAT, card, memory};
use crate::{DAY, Model, run};

fn inputs(observations: Vec<Observation<'static>>) -> Batch<'static> {
    Batch {
        observations,
        ..Batch::default()
    }
}

fn gate(model: Model) -> Gate<'static> {
    Gate::new(model, &[card("a"), card("b"), card(HEAT)], &[], &[]).unwrap()
}

fn feedback(t: u64, outcome: Outcome) -> Batch<'static> {
    Batch {
        feedback: vec![(t, outcome)],
        ..Batch::default()
    }
}

#[test]
fn same_tick_measurement_and_winner_ties_are_order_invariant() {
    let mut samples = vec![
        memory("b", "Y", 0.9),
        memory("a", "Z", 0.9),
        memory("a", "A", 0.9),
        memory("a", "B", 0.3),
    ];
    for _ in 0..samples.len() {
        let d = gate(Model::Kalman)
            .decide(0, inputs(samples.clone()))
            .unwrap();
        assert_eq!(d.winner.unwrap().issue, "a");
        assert_eq!(d.state["a"].evidence.len(), 1);
        assert_eq!(d.state["a"].evidence[0].origin, "A");
        assert!((d.state["a"].estimate.activation - 0.72).abs() < 1e-12);
        assert!((d.state["a"].estimate.variance.unwrap() - 0.008).abs() < 1e-12);
        samples.rotate_left(1);
    }
}

#[test]
fn invalid_measurements_and_time_are_rejected() {
    for s in [f64::NAN, f64::INFINITY, -0.1, 1.1] {
        assert!(
            gate(Model::Decay)
                .decide(0, inputs(vec![memory("a", "A", s)]))
                .is_err()
        );
    }
    let mut g = gate(Model::Kalman);
    g.advance(20).unwrap();
    assert!(g.advance(10).is_err());
    assert!(run("time", Model::Decay, 0, Some(u64::MAX)).is_err());
}

#[test]
fn copies_do_not_change_either_moment_or_authority() {
    let mut control = gate(Model::Kalman);
    let mut copies = gate(Model::Kalman);
    let original = Observation {
        channel: Channel::External,
        ..memory("a", "A", 1.0)
    };
    for g in [&mut control, &mut copies] {
        g.decide(0, inputs(vec![original])).unwrap();
    }
    let expected = control.decide(10, Batch::default()).unwrap();
    let observed = copies
        .decide(
            10,
            inputs(vec![
                memory("a", "A", 1.0),
                Observation {
                    channel: Channel::Replay,
                    ..original
                },
            ]),
        )
        .unwrap();
    assert_eq!(observed.state, expected.state);
    assert_eq!(observed.candidates[0].reason, Reason::ExternalOnly);
    assert_eq!(observed.state["a"].evidence[0].at, 0);
}

#[test]
fn expiration_and_revocation_restore_the_remaining_estimate() {
    let mut g = gate(Model::Kalman);
    let weak = memory("a", "weak", 0.5);
    let strong = Observation {
        expires: Some(2),
        ..memory("a", "strong", 1.0)
    };
    g.decide(0, inputs(vec![weak, strong])).unwrap();
    let d = g
        .decide(2, inputs(vec![memory("a", "strong", 1.0)]))
        .unwrap();
    assert_eq!(d.inputs[0].admission, Admission::Duplicate);
    let mut control = gate(Model::Kalman);
    control.decide(0, inputs(vec![weak])).unwrap();
    assert_eq!(d.state, control.decide(2, Batch::default()).unwrap().state);
    let d = g
        .decide(
            3,
            Batch {
                edits: vec![Edit::Revoke("weak")],
                observations: vec![weak],
                ..Batch::default()
            },
        )
        .unwrap();
    assert_eq!(d.inputs[0].admission, Admission::Revoked);
    assert!(d.candidates.is_empty());
    assert_eq!(d.state["a"].estimate.variance, Some(0.04));
}

#[test]
fn conflicts_override_relations_and_zero_cannot_supply_corroboration() {
    let mut g = gate(Model::Decay);
    let d = g
        .decide(
            0,
            Batch {
                edits: vec![Edit::Relate("b", "a"), Edit::Conflict("a", "b")],
                observations: vec![memory("a", "A", 0.65), memory("b", "B", 0.65)],
                ..Batch::default()
            },
        )
        .unwrap();
    assert!(d.winner.is_none());
    assert!(d.candidates.iter().any(|c| c.reason == Reason::Conflict));
    let mut g = gate(Model::Decay);
    g.decide(0, inputs(vec![memory("a", "zero", 0.0)])).unwrap();
    let d = g
        .decide(
            1,
            inputs(vec![Observation {
                channel: Channel::External,
                ..memory("a", "X", 1.0)
            }]),
        )
        .unwrap();
    assert_eq!(d.candidates[0].reason, Reason::ExternalOnly);
}

#[test]
fn feedback_is_bound_to_deliveries_and_applied_once() {
    let mut g = gate(Model::Decay);
    assert!(g.decide(0, feedback(0, Outcome::Reflect)).is_err());
    g.decide(1, inputs(vec![memory("a", "A", 1.0)])).unwrap();
    let d = g.decide(2, feedback(1, Outcome::Dismiss)).unwrap();
    assert_eq!(d.threshold, 0.75);
    let retry = g.decide(3, feedback(1, Outcome::Dismiss)).unwrap();
    assert_eq!(retry.feedback[0].status, FeedbackStatus::Duplicate);
    assert!(retry.state["a"].habituation < 0.75);
    assert!(g.decide(4, feedback(1, Outcome::Explore)).is_err());
}

#[test]
fn snooze_expiry_rechecks_strength() {
    let mut g = gate(Model::Decay);
    g.decide(0, inputs(vec![memory("a", "A", 1.0)])).unwrap();
    let d = g
        .decide(1, feedback(0, Outcome::Defer { until: DAY }))
        .unwrap();
    assert_eq!(d.threshold, 0.70);
    assert_eq!(d.state["a"].habituation, 0.0);
    assert_eq!(d.candidates[0].reason, Reason::Snoozed);
    let later = g.decide(DAY, Batch::default()).unwrap();
    assert!(later.winner.is_none());
    assert_eq!(later.candidates[0].reason, Reason::BelowThreshold);
}

#[test]
fn daily_and_absolute_caps_are_independent_of_routine_eligibility() {
    let mut g = gate(Model::Decay);
    g.policy.absolute_limit = Some(1);
    g.decide(DAY - 2, inputs(vec![memory("a", "A", 1.0)]))
        .unwrap();
    let d = g
        .decide(DAY - 1, inputs(vec![memory("b", "B", 1.0)]))
        .unwrap();
    assert!(d.candidates.iter().all(|c| c.reason == Reason::AbsoluteCap));
    let d = g.decide(DAY, Batch::default()).unwrap();
    assert_eq!(d.winner.unwrap().issue, "b");
    assert_eq!(d.budget_used.routine, 1);
}

fn sensor_policy() -> Policy<'static> {
    Policy {
        emergency: Some(Emergency {
            metric_card: HEAT,
            minimum: 0.9,
            sustain_s: 4,
            freshness_s: 3,
            debounce_s: 30,
            daily_limit: 2,
            waive_quiet: false,
        }),
        daily_limit: Some(0),
        ..Policy::default()
    }
}

fn sensor(id: &'static str, signal: f64) -> Observation<'static> {
    Observation {
        channel: Channel::Somatic,
        ..memory(HEAT, id, signal)
    }
}

#[test]
fn only_direct_sustained_measurements_can_bypass_routine_limits() {
    let mut g = gate(Model::Decay);
    g.policy = sensor_policy();
    let text = Observation {
        channel: Channel::External,
        ..memory(HEAT, "text", 1.0)
    };
    g.decide(0, inputs(vec![sensor("S1", 0.95)])).unwrap();
    g.decide(2, inputs(vec![text, sensor("S2", 0.95)])).unwrap();
    let d = g.decide(4, inputs(vec![sensor("S3", 0.95)])).unwrap();
    let w = d.winner.unwrap();
    assert!(w.emergency);
    assert_eq!(w.refs.len(), 3);
    assert!(w.refs.iter().all(|r| r.channel == Channel::Somatic));
    assert_eq!(d.budget_used.routine, 0);
    assert_eq!(d.budget_used.emergency, 1);
    let d = g.decide(6, inputs(vec![sensor("S4", 0.99)])).unwrap();
    assert_eq!(d.candidates[0].reason, Reason::Debounce);
}

#[test]
fn gaps_and_low_samples_break_an_emergency_run() {
    for interruption in [vec![], vec![sensor("low", 0.0)]] {
        let mut g = gate(Model::Decay);
        g.policy = sensor_policy();
        g.decide(0, inputs(vec![sensor("S1", 1.0)])).unwrap();
        g.decide(2, inputs(interruption)).unwrap();
        let d = g.decide(4, inputs(vec![sensor("S3", 1.0)])).unwrap();
        assert!(d.winner.is_none());
        assert_eq!(d.candidates[0].reason, Reason::InsufficientReadings);
    }
}

#[test]
fn emergency_respects_quiet_hours_and_absolute_blocks() {
    let mut g = gate(Model::Decay);
    g.policy = sensor_policy();
    g.policy.quiet = true;
    for (t, id) in [(0, "1"), (2, "2"), (4, "3")] {
        let d = g.decide(t, inputs(vec![sensor(id, 1.0)])).unwrap();
        assert_eq!(d.candidates[0].reason, Reason::QuietHours);
    }
    g.policy.emergency.as_mut().unwrap().waive_quiet = true;
    g.policy.busy = true;
    assert!(g.decide(5, Batch::default()).unwrap().winner.is_none());
    g.policy.busy = false;
    g.policy.absolute_limit = Some(0);
    assert!(g.decide(6, Batch::default()).unwrap().winner.is_none());
    g.policy.absolute_limit = None;
    assert!(
        g.decide(7, Batch::default())
            .unwrap()
            .winner
            .unwrap()
            .emergency
    );
}

#[test]
fn feedback_recovery_and_unlabeled_wakes_have_separate_metrics() {
    let report = run("feedback", Model::Kalman, 0, None).unwrap().remove(0);
    let m = report.metrics;
    assert_eq!(
        (
            m.deliveries,
            m.useful,
            m.unmatched,
            m.dismissals,
            m.notifications
        ),
        (5, 2, 3, 2, 1)
    );
    assert_eq!(m.dismissals_per_delivery, Some(0.4));
    let lexicon = run("lexicon", Model::Decay, 0, None).unwrap().remove(0);
    assert_eq!(lexicon.metrics.notifications, 0);
}

#[test]
fn a_new_budget_day_does_not_bypass_debounce_or_reuse_a_granted_sample() {
    let mut g = gate(Model::Decay);
    g.policy = sensor_policy();
    let rule = g.policy.emergency.as_mut().unwrap();
    rule.daily_limit = 1;
    rule.debounce_s = 5;
    rule.freshness_s = 10;
    g.decide(DAY - 5, inputs(vec![sensor("a", 0.9)])).unwrap();
    let first = g.decide(DAY - 1, inputs(vec![sensor("b", 0.9)])).unwrap();
    assert!(first.winner.unwrap().emergency);
    let rollover = g.decide(DAY, Batch::default()).unwrap();
    assert_eq!(rollover.budget_used.emergency, 0);
    assert_eq!(rollover.candidates[0].reason, Reason::Debounce);
    let replay = g.decide(DAY + 4, inputs(vec![sensor("b", 0.99)])).unwrap();
    assert_eq!(replay.inputs[0].admission, Admission::Duplicate);
    assert_eq!(replay.candidates[0].reason, Reason::InsufficientReadings);
    let fresh = g.decide(DAY + 5, inputs(vec![sensor("c", 0.9)])).unwrap();
    assert!(fresh.winner.unwrap().emergency);
    assert_eq!(fresh.budget_used.emergency, 1);
    assert_eq!(fresh.budget_used.routine, 0);
}
