# Comparing notes, feeds and RAM together

[Documentation](README.md) · [Roadmap](ROADMAP.md) · [Simulation](SIMULATION.md) · [Observer](../user/OBSERVATION.md) · [Feeds](../user/SOURCES.md) · [Physical measurements](../user/SOMATIC.md)

**Adding a source can displace a later opportunity.** In this synthetic experiment, a feed and a low RAM reading together make a weak memory connection strong enough for simple decay to spend the last routine slot. Each additional source helps on its own. The combined result depends on when the gate spends its budget.

## Run the offline comparison

From the repository root, run

```sh
cargo run --locked -- sim --scenario mixed --model both --seed 42 --trace
cargo run --locked --release -- sim --scenario mixed --model both --seed 42 --json > target/mixed.json
```

The [fixture](../../crates/reverie-core/src/scenarios.rs) filters one timeline into four versions. All have the same cards, links, memory inputs, decision times, owner policy and three labels over one idle day. Each starts with empty history and budgets of two routine grants and one emergency grant. There is no feedback. The fake consumer accepts each winning proposal. The simulator never opens a home or samples the host.

The following results use the default horizon, seed 42, scenario and model version 1, and Rust 1.100.1 on Linux x86-64 under WSL2. Times are seconds from the start. A match requires the labeled issue, cards, time and grant type. In JSON, `opportunities[].emergency` distinguishes routine and emergency labels in this experiment.

| Inputs | Model | Grant times | Matches out of 3 | Missed at | Unmatched at |
| --- | --- | --- | ---: | --- | --- |
| `memory_only` | Both | 160 | 1 | 2, 84 | — |
| `memory_feed` | Both | 2, 160 | 2 | 84 | — |
| `memory_ram` | Both | 84, 160 | 2 | 2 | — |
| `combined` | Decay | 2, 8, 84 | 2 | 160 | 8 |
| `combined` | Kalman | 2, 84, 160 | 3 | — | — |

### Why the decisions differ

- **2 s** — An article links a resume boundary to the open backup question from 0 s. The external singleton is blocked. The pair qualifies. A duplicate and a replay at 4 s preserve the original reference and age.
- **8 s** — A cache question and a headline about RAM each supply 0.40 at 6 s. A direct reading supplies another 0.40 on the RAM card at 8 s. With either optional source alone, the decay pair scores about 0.60. With both, RAM activation reaches 0.640 and the pair scores **0.720** after the 0.20 bonus. This exceeds the 0.70 threshold. Kalman scores **0.538**. There is no label for this connection.
- **84 s** — Earlier evidence has expired under the fixture's 60-second retention. Quiet hours cover 80 s and 82 s. Three direct readings of 0.95 at 80, 82 and 84 s satisfy the 0.90 threshold, four-second duration and three-second maximum gap. Only direct readings can qualify. With feeds alone, three headlines drive decay activation to 0.957, yet the routine candidate remains `external_only` and the emergency has no qualifying readings. With RAM enabled, emergency priority uses the separate budget.
- **160 s** — Two fresh local notes support the backup pair. It scores 0.85 with decay and 0.72 with Kalman in all four versions. Only combined decay has already spent both routine slots. A [control test](../../crates/reverie-core/src/simulation.rs) raises that limit to three. All earlier winners and activation states stay identical, and the final memory pair wins.

The labels are synthetic. The extra wake at 8 s could be useful in a different setting. Keep simple decay as the baseline and the existing owner limits unchanged. [M7a](EXPERIMENT.md) can collect judgments for proposed and suppressed targets on the same observation. Measuring the effects of real deliveries remains open.

## Observe all three channels locally

Use a disposable, observation-only home. Configure authorized Markdown [roots and cards](../user/PROJECTION.md), add the [feed table](../user/SOURCES.md#owner-contract) and [RAM table](../user/SOMATIC.md#authorize-a-measurement) to the same `consent.toml` only with owner permission. Supply the named feed files. The optional [emergency table](../user/SOMATIC.md#authorize-the-emergency-check-separately) controls a separate eligibility check. Fake writers and a harness are incompatible with either optional source.

Run `reverie daemon --json` in the foreground. Inspect `reverie status --json` from the same home. The daemon uses simple decay. A poll can propose one candidate. It never grants a wake, consumes a slot, learns from feedback, launches an agent or sends a notification. The spending comparison above uses simulated deliveries. `dry-run` remains a memory-only preview.

- Check `summary.activity.external` and `summary.activity.somatic` together. Match candidate origins to `evidence[].origin`. Each channel keeps its own cap and original time. The strongest signal per card and second supplies routine evidence. A feed needs independent selected support from memory or a physical measurement to participate in a routine proposal. An unrelated reading, an unselected reading or a copied headline cannot provide that support.
- Emergency eligibility uses the retained direct ratios, including samples with `selected: false`. All channels share `observation.max_traces`. A burst of articles can prune the start of a qualifying series and delay eligibility. Check `summary.activity.pruned`. A missing measurement breaks the series. A malformed feed aborts the entire poll.
- The first combined commit uses the [M6b database format](../user/SOMATIC.md#inspect-and-revoke). Status replays the committed snapshot without reading files from the input channels or polling RAM. Removing either permission drops that source on the next successful poll. A policy change restarts the physical series. Retained feed identities keep their age when the feed list is unchanged.

## Verify

```sh
cargo test --locked -p reverie-core simulation::tests
cargo test --locked -p reverie-cli --test sim --test somatic
cargo test --locked -p reverie-cli --bin reverie observer::somatic::tests::mixed
```

The [observer tests](../../crates/reverie-cli/src/observer/somatic/tests/mixed.rs) use real Markdown, Atom and SQLite in temporary homes with synthetic measurements and clocks. They reproduce the 8 s score, check emergency origins when stronger headlines win routine scoring, and exercise replay, withdrawal, pruning and failed transactions.
