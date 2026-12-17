# Observing RAM usage

[Documentation](README.md) · [Roadmap](../developer/ROADMAP.md) · [Observer](OBSERVATION.md) · [Gate order](../developer/ARCHITECTURE.md#34-gate-order) · [Simulation](../developer/SIMULATION.md)

**Observation only.** The daemon can sample the fraction of physical RAM in use and report when a sustained reading would qualify for emergency priority. This feature is off by default. A proposal cannot grant a lease, spend a wake budget, launch an agent, train the model or notify anyone. Treat the thresholds below as experimental.

## Try the offline experiment

From the repository root, run

```sh
cargo run --locked -- sim --scenario somatic --model both --seed 42 --trace
```

The simulator uses a virtual clock, synthetic ratios and a fake consumer. It never samples the host. Routine delivery has a zero budget in all three controls so that the emergency decision is visible.

| Control | Direct readings | Emergency permission | Simulated emergency grants |
| --- | --- | --- | ---: |
| `text_only` | None | Yes | 0 |
| `unarmed` | Yes | No | 0 |
| `sustained` | Yes | Yes | 2 |

Both estimators gave these results at seed 42 with default horizons on Linux x86-64 under WSL2 and Rust 1.100.1. The last control requires a ratio of at least 0.90 for four seconds, with gaps of at most three seconds. A low sample at 2 s and a replay at 6 s prevent the earlier samples from forming a continuous run. Direct readings resume at 8 s. Quiet hours block the eligible run at 12 s. The first grant occurs at 14 s. A six-second debounce blocks 16 s and 18 s. A new reading at 20 s permits the second grant. At 22 s the emergency budget is exhausted. The routine budget stays untouched.

## Authorize a measurement

Only add the following table to `consent.toml` if the machine owner wants this metric collected and stored. Use a disposable home initialized with `reverie init --seed 42`. The stock `somatic/strain` card is sufficient. The observer accepts authorized memory and [optional feed snapshots](../developer/MIXED.md) alongside the metric. Keep fake writers and the supervised harness disabled.

```toml
[somatic]
metric = "memory_used_ratio"
card = "somatic/strain"
above = 0.80
signal_cap = 0.40
```

The four fields are required. The metric is fixed to `memory_used_ratio`. The card must be approved with `kind: somatic` for the sampler to run. A card or note alone cannot start collection. The [adapter](../../crates/reverie-cli/src/observer/somatic.rs) requests only RAM statistics from `sysinfo` once per poll. It accepts no paths, commands, plugin readings or environment overrides.

The ratio is `(total − available) / total` using OS-reported physical memory. It describes the OS view, which can vary across hosts and virtual machines. It does not predict an imminent failure. Zero total, zero available, available greater than total or failure to obtain a reading yields `unavailable`. The observer skips this source, breaks continuity and continues evaluating other authorized inputs. No previous number is substituted.

For routine scoring, both `above` and `signal_cap` are finite fractions from 0 to 1. A ratio strictly above `above` supplies a signal of `min(signal_cap, ratio × gain)`. The gain defaults to 1 when the approved card has no sensor declarations. If declarations exist, take the highest gain among matching metric rules whose own `above` is also strictly exceeded. With no applicable rule the gain is zero. Signals of zero add no routine evidence. Multiple rules never supply multiple origins. The cap limits each pulse. Repeated independent measurements can still accumulate through the [ordinary decay model](../developer/SIMULATION.md#reference-model-for-the-experiment).

## Authorize the emergency check separately

To evaluate emergency eligibility, also add

```toml
[somatic.emergency]
minimum = 0.95
sustain_s = 120
freshness_s = 90
debounce_s = 1800
daily_limit = 2
waive_quiet = false
```

| Field | Meaning |
| --- | --- |
| `minimum` | Inclusive threshold on the direct ratio, greater than 0 and at most 1. The routine signal, card gain, memory and learned activation cannot satisfy it. |
| `sustain_s` | Positive elapsed seconds between first and last qualifying readings, shorter than `observation.retention_s`. |
| `freshness_s` | Maximum age and gap in seconds, at least the poll interval and at most 86,400. |
| `debounce_s` | Minimum separation between emergency grants, 1–86,400 seconds. Reusing the last granted measurement is forbidden. |
| `daily_limit` | Separate grant budget from 0 to 8. Zero blocks every emergency proposal. |
| `waive_quiet` | Optional, defaults to false. Only overrides quiet hours for a qualifying emergency. |

Use at least two trace slots. Allow enough room for the entire run alongside memory and feed traces. At the default 60-second interval the example needs at least three uninterrupted readings. Pruning can remove the start of a run. This delays eligibility.

The [shared gate](../../crates/reverie-core/src/gate.rs) checks the direct series independently of the strongest conceptual observation. A low reading breaks the run even when its routine signal is zero. The gate uses elapsed monotonic seconds for duration. A gap beyond the freshness limit on either clock breaks continuity. A restart, a resume, a backward clock adjustment, a missing measurement, a non-advancing tick or a change to consent or approvals starts a new series. No catch-up measurements are made.

An eligible emergency takes priority over routine candidates. Pause, grace and the absolute cap still apply. The shared gate also blocks a busy or uncertain writer. The routine daily budget and routine cooldown cannot spend or disable the separate emergency budget.

**Only the simulator makes emergency grants.** The daemon evaluates a zero-spend history. Repeated eligible polls can each report a proposal. No debounce starts and no budget is spent from observation or status reads. The simulator exercises actual debits and debounce against its virtual deliveries.

## Inspect and revoke

Run `reverie daemon --json` in the foreground and inspect `reverie status --json` from the same home. Repeated `daemon --once` invocations restart the series each time. `dry-run` still previews memory alone. `status` replays the committed snapshot without polling the OS. With an emergency rule, a snapshot outside the freshness window or from a later wall time returns `needs_scan`.

- `summary.activity.somatic` reports `sampled`, `unavailable` or `unapproved`.
- `evidence[].sample.ratio` is a direct reading. `signal` and `selected` describe routine scoring. An unselected reading can still matter to emergency eligibility.
- `summary.proposed_emergency` is true only when an emergency wins. On a candidate with `emergency: true`, the score is the latest qualifying direct ratio, or zero if no reading qualifies. Its origins identify the current qualifying sequence. `reason: proposed` identifies the winner. Inspect all candidates because a rejected emergency can leave an eligible routine proposal.

The first successful opt-in scan upgrades SQLite to version 5, or 6 for homes with a coordinator. Older binaries reject these versions. A failed transaction restores the prior schema and snapshot. [Direct readings](../../crates/reverie-cli/src/observer/somatic.sql) have separate rows with opaque serials, timestamps, expiry, monotonic offsets and normalized ratios. They share the existing trace and retention limits with memory. The database is unencrypted. Protect it and any saved output.

Remove both tables from `consent.toml` and complete one successful poll to clear the series and its derived activations. Earlier bounded decision summaries, including any proposed scores, follow the [decision history limits](OBSERVATION.md#owner-controls). A stopped daemon cannot prune data.

## Verify

```sh
cargo test --locked -p reverie-cli --bin reverie observer::somatic
cargo test --locked -p reverie-cli --test somatic
```

The [observer tests](../../crates/reverie-cli/src/observer/somatic/tests.rs) inject measurements and clocks inside the test executable. The [CLI process tests](../../crates/reverie-cli/tests/somatic.rs) exercise denied access, policy errors, simulation reproducibility and schema rollback. Neither test suite collects host RAM readings.
