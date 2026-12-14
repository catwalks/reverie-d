# First milestone — `reverie sim`

[Positioning](POSITIONING.md) · [Architecture](ARCHITECTURE.md) · [简体中文](zh/SIMULATION.zh-CN.md)

**Status — proposed acceptance contract.** The first deliverable is a deterministic, offline experiment. Can the gate surface a useful connection, explain its choice, and stay quiet when the apparent connection is only an echo? Can a scalar Kalman estimator improve on simple decay enough to justify its cost?

## Run one experiment

These are planned commands. No binary exists yet.

```sh
reverie sim --scenario resume --seed 42 --model both
reverie sim --scenario silence --days 30 --seed 42
```

Use built-in, versioned scenarios. Default to the full suite, the scenario’s own duration and the `decay` model. `--days` sets a horizon of N × 86,400 seconds from the start. A partial run reports its coverage and cannot certify the suite. `--model both` runs `decay` and `kalman` from separate initial states with identical inputs and the same feedback script.

The CLI supplies a virtual clock, seed, initial cards, owner policy and timestamped events to an I/O-free core. Use synthetic projected observations. No real notes, sensors, network, LLMs, system clock, persistent home, IPC, hooks or notifications. A fake consumer records decisions and returns scripted feedback only for sparks it receives. Labels are available only to the evaluator.

## Worked scenario — `resume`

Two approved cards link an open question (`loops/backup`, “Why does the nightly backup fail after sleep?”) and a concept (`jobs/resume`, “Scheduled work can cross a suspend/resume boundary.”). The event IDs below are fixture aliases. The wake contains approved text and opaque references.

| Virtual time | Input | Expected decision under the decay baseline |
| --- | --- | --- |
| 0 s | Memory A activates `loops/backup` at 0.60 | Single score 0.60 falls below 0.70. |
| 3,600 s | Independent external item B activates `jobs/resume` at 0.80 | A has decayed to 0.30. The linked pair scores (0.30 + 0.80) / 2 + 0.20 = **0.75**. The 0.80 external singleton lacks permission. Offer the pair. |
| 3,601 s | The fake consumer returns `dismiss` for the pair | Increase both habituation values to 0.75 and the threshold to 0.75 once. |
| 3,602 s | Duplicate B and a history echo of B | Both keep B’s origin. No new support, precision or fresh timestamp. No second wake. |
| 3,603 s | Two unrelated unknown items | Both can map to `epistemic/novelty`. No topic recurrence or eligible pair. |

Label the linked pair as one opportunity at 3,600 s. The scripted dismissal tests learning independently of the evaluator’s label. Run two separate controls from fresh state.

- **Memory only.** At 0 s, two distinct local notes activate the two linked cards at 0.65 each. Both singletons fall short. The pair clears the gate under both models (0.85 with decay, 0.72 with Kalman). Label the pair at 0 s.
- **Initial vocabulary only.** Keep the original timing and opportunity. With only the nine basal cards, project A to `epistemic/unresolved` and B to `epistemic/novelty`. Neither card identifies the specific question or subject. Record a miss.

## Reference model for the experiment

These constants make the example reproducible. They are experiment parameters, open to revision after comparison. The [runtime design](ARCHITECTURE.md) defines the policy constraints that every model must respect.

1. **Advance time.** Start idle with zero activation and habituation, threshold 0.70 and external-only wakes disabled. Unless a fixture says otherwise, there are no blocked hours, cooldowns or binding budget limits. Timestamps are nonnegative integer seconds. At each event time, first decay state, apply policy, presence, card changes and due feedback, then batch observations and evaluate once. Explicit decision events can request reevaluation. Sampling a diagnostic snapshot never causes a decision.
2. **Count evidence.** Keep one record per original event and card, with its original time and channel. Copies, aliases and replay preserve lineage across ticks. For each card at a timestamp use the strongest new, authorized signal in [0, 1], breaking ties by stable event ID. Additional origins remain available for explanation. An echo may propose a pairing but contributes no new measurement. Remove expired, revoked or resolved support before evaluating. Suppress already handled combinations of issue and evidence until there is new support or a snooze expires.
3. **Estimate activation.** With elapsed seconds $d$, let $a=2^{-d/3600}$ and $x^-=a x$. For `decay`, a fresh signal $s$ gives $x'=x^-+(1-x^-)s$. Without a fresh signal keep $x^-$. All cards use the same prior snapshot.
4. **Build candidates.** Consider each supported card and each explicitly related pair once. Require distinct original evidence for the two members of a pair. Exclude conflicts, resolved issues and generic fallback labels alone. Apply source eligibility to the candidate’s actual evidence. A memory echo of an external item remains external. Require a separate owner permission for an external-only candidate.
5. **Score and select.** Decay each card’s habituation $h$ with a 48-hour half-life. Score each candidate as $S=\min(1,\bar x+0.20\,I_{\rm pair})(1-\bar h)$, where bars are arithmetic means and the indicator is one for a qualifying pair. Apply the [gate rules](ARCHITECTURE.md#gate-order) and keep the highest eligible score at or above threshold. Break ties by ascending sorted card ID tuple. Emit at most one spark. Record each loser’s reason. An empty set produces silence.
6. **Learn once.** Use the feedback increments in [Layer 5](ARCHITECTURE.md#feedback). Cap habituation at 1. Bound the threshold to [0.50, 0.90] and decay its offset from 0.70 with a 48-hour half-life. `defer` snoozes only the named issue until the supplied deadline, then checks current evidence again. No automatic wake. Disable additional endocrine, learned-edge and random temperament effects for this comparison.

### Kalman comparison

Keep all other rules fixed. For each card initialize $P=0.04$, then predict $P^-=a^2P+(1-a^2)0.04$. On a fresh measurement use $R=0.01$, $K=P^-/(P^-+R)$, $x'=x^-+K(s-x^-)$ and $P'=(1-K)P^-$. Otherwise keep the prediction. There is no stochastic coupling between cards in this experiment. This is a heuristic for normalized concept signals.

In `resume`, the two first observations each have gain 0.80. At 3,600 s the two levels are 0.24 and 0.64. The pair scores **0.64** and misses the threshold. That difference is an expected result worth measuring. Do not replay the dismissal into a run that never delivered the pair.

## Acceptance suite

| Scenario | Required observation |
| --- | --- |
| `silence` | Thirty idle days without evidence produce zero wakes, including across a suspend/resume gap. |
| `resume` | Reproduce the arithmetic, both controls and the differing model decisions above. |
| `echo` | A duplicate and replay add zero support. Only independent evidence can qualify as corroboration. External-only permission changes eligibility without changing provenance. |
| `competition` | Initialize two unrelated memory cards at levels 0.90 and 0.80. The first has habituation 0.75 and scores 0.225. The second has zero habituation and wins at threshold 0.70. Shuffle input order and retain the decision. |
| `time` | Replacing a gap with subdivisions containing only diagnostic snapshots leaves state within $10^{-9}$ absolute error and decisions identical. |
| `feedback` | Repeated dismissals tighten the gate. A duplicate outcome has no second effect. After silence the threshold relaxes toward baseline. A snoozed question leaves unrelated topics eligible. |
| `lexicon` | Add, remove and resolve cards while retaining unrelated state. A deleted card cannot win through a dangling edge. |
| `policy` | Simulate pause, a busy writer, quiet hours, budget exhaustion and resume grace. Text matching “overheat” and stale readings never qualify for emergency authority. Test an authorized fresh sustained sensor condition separately. |

## Evidence required to close the milestone

- Record scenario and model versions, seed, parameters, ordered evidence IDs, candidate components, rejection reasons, winner, feedback and resulting state. Fixed fixtures need no random draws. Record the generator version for any seeded variation.
- Repeating a run with the same inputs must reproduce its decision trace. Report actual runtime and memory separately from the deterministic trace. Fail the suite on invalid or non-finite state, broken policy invariants or a mismatched expected decision.
- Give each labeled opportunity an issue ID, expected cards and a time window. Match the first delivery of those cards for that issue in the window, at most once per opportunity and per delivery. Report useful matches per 86,400 idle seconds, unmatched opportunities and deliveries, dismissals per delivered wake, simulated human notifications and cost per run. Report zero denominators as unavailable. Keep private reflections distinct from notifications.
- Publish a side-by-side comparison on identical labeled scenarios. Explain misses and false wakes. Prefer the simpler model unless measured results justify the added complexity. Synthetic success says little about real-world usefulness until tested with representative, consented traces.

Live delivery has a separate readiness check in [Layer 4](ARCHITECTURE.md#delivery). A passing simulation grants no authority to launch a real consumer.
