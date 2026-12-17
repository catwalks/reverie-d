# Offline simulation with `reverie sim`

[Documentation](README.md) · [Positioning](../user/POSITIONING.md) · [Architecture](ARCHITECTURE.md) · [Try local notes](../user/GETTING_STARTED.md)

**Status — implemented, scenario and model version 1.** This deterministic offline experiment tests whether the gate can surface a useful connection, explain its choice, and stay quiet when the apparent connection is only an echo. It compares a scalar Kalman estimator with simple decay.

## Run one experiment

From the workspace root, build with stable Rust and Cargo. The first build may fetch dependencies.

```sh
cargo build --release --locked
./target/release/reverie sim --scenario resume --seed 42 --model both --trace
./target/release/reverie sim --scenario silence --days 30 --seed 42
./target/release/reverie sim --model both --seed 42 --json > target/comparison.json
```

Use `--trace` for readable decisions or `--json` for the complete report on stdout. Runtime and peak heap bytes go to stderr per scenario and model, including controls and checks. The fixed v1 fixtures record the seed (default 0) and use no random draws. Use `cargo test --locked --workspace` to run the unit and CLI tests.

Use built-in, versioned scenarios. Run the [feed experiment](../user/SOURCES.md#offline-experiment) with `--scenario sources`, the [physical measurement experiment](../user/SOMATIC.md#try-the-offline-experiment) with `--scenario somatic` or the [four-way comparison](MIXED.md) with `--scenario mixed`. Default to the eight reference scenarios, the scenario’s own duration and the `decay` model. `--days` sets a horizon of N × 86,400 seconds from the start. A partial run reports its coverage and cannot certify the suite. `--model both` runs `decay` and `kalman` from separate initial states with identical inputs and the same feedback script.

The CLI supplies a virtual clock, seed, initial cards, owner policy and timestamped events to an I/O-free core. Use synthetic projected observations. No real notes, sensors, network, LLMs, system clock, persistent home, IPC, hooks or notifications. A fake consumer records decisions and returns scripted feedback only for sparks it receives. Labels are available only to the evaluator.

## Version 1 results

Both estimators passed all eight scenario checks with seed 42. The controls bring the total to ten runs per model. The checks include expected misses. A match means the delivery met the fixture’s label, even if the scripted agent dismissed it.

| Full suite, default durations | Decay | Kalman |
| --- | ---: | ---: |
| Matched opportunities out of 12 | 11 | 10 |
| Missed opportunities | 1 | 2 |
| Deliveries without a matching label | 4 | 4 |
| Matched deliveries per idle day | 0.268 | 0.244 |
| Dismissals / deliveries | 4 / 15 | 3 / 14 |
| Simulated notifications | 1 | 1 |
| Wakes in 30 days without evidence | 0 | 0 |

The two models differed only on the linked backup question below. Neither could recover the connection with only basal cards. Both had four unmatched deliveries. One came from explicitly enabling external-only wakes in `echo`. The other three in `feedback` were the two dismissals and the first, premature offer of the deferred issue. The delayed offer matched its label.

In 31 release runs on x86-64 Linux under WSL2, stdout was byte-identical. Median sums of the eight per-scenario times were 181 µs for decay and 169 µs for Kalman. The largest measured peak heap increase for any one scenario was 51,360 bytes for each. These measurements include fixture construction, traces and acceptance checks. They exclude process startup and report formatting. The models always ran in the same order, and the timings varied substantially.

**Keep decay as the baseline.** Kalman missed one more labeled connection with the same number of unmatched deliveries. These small, constructed cases exercise correctness. Real-world calibration remains open.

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
- Give each labeled opportunity an issue ID, expected cards and a time window. A label may also require an emergency or routine grant. Match the first delivery that meets all those criteria, at most once per opportunity and per delivery. Report useful matches per 86,400 idle seconds, unmatched opportunities and deliveries, dismissals per delivered wake, simulated human notifications and cost per run. Report zero denominators as unavailable. Keep private reflections distinct from notifications.
- Publish a side-by-side comparison on identical labeled scenarios. Explain misses and false wakes. Prefer the simpler model unless measured results justify the added complexity. Synthetic success says little about real-world usefulness until tested with representative, consented traces.

Live delivery has a separate readiness check in [Layer 4](ARCHITECTURE.md#delivery). A passing simulation grants no authority to launch a real consumer.
