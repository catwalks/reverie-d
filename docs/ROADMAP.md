# Reverie-d roadmap

[Positioning](POSITIONING.md) · [Architecture](ARCHITECTURE.md) · [Simulation](SIMULATION.md) · [Projection](PROJECTION.md)

**M1 through M7a are implemented.** The simulator, preview, observer, fake writers and supervised Codex CLI integration share one gate. The daemon defaults to observation only. Before unattended operation, compare shadow results with a consented routine and review the [recurrence findings](RECURRENCE.md).

Simple decay remains the baseline. Keep the scalar Kalman model as a comparator. The synthetic suite establishes reproducibility and checks specific failure modes. Real-world calibration remains open.

## Milestones

| Stage | Deliverable | Evidence needed to finish |
| --- | --- | --- |
| **M1 · Implemented** | Offline `reverie sim` | Both estimators pass the [eight scenarios](SIMULATION.md#acceptance-suite). Repeated decision traces agree. |
| **M2 · Implemented** | `reverie init` and read-only `reverie dry-run` | Authorized Markdown produces explainable observations and a safe preview. Copies, revoked inputs and unapproved cards cannot supply extra support. |
| **M3 · Implemented** | [Observation-only `reverie daemon` and `reverie status`](OBSERVATION.md) | Bounded history, elapsed-time decay and replay survive restarts. No agent is launched. |
| **M4 · Implemented** | [Local claims, leases, delivery and feedback with fake writers](DELIVERY.md) | Races, crashes and late replies preserve a single writer, one budget debit per grant and one update per accepted outcome. |
| **M5 · Implemented** | [Interactive wrapper, supervised Codex CLI and shadow report](HARNESS.md) | A cooperating interactive session and a background consumer can share one identity safely on one machine. |
| **M6a · Implemented** | [External observation](SOURCES.md) | Bounded local RSS and Atom snapshots preserve publication time, channel and origin through replay. Delivery remains disabled. |
| **M6b · Implemented** | [Direct RAM measurements](SOMATIC.md) | Separate emergency permission, freshness and duration are checked in observation. The simulator checks debits and debounce. |
| **M6c · Implemented** | [Mixed-channel evaluation](MIXED.md) | Compare memory alone, memory with each optional channel and all three together under identical owner limits. |
| **M7a · Implemented** | [Paired observation and private review](EXPERIMENT.md) | One scan evaluates the authorized configurations. Reviewers can label proposals and suppressed opportunities without training the gate. |
| **M7b · Planned** | Consented observation pilot | Compare paired proposals, sampled judgments, repeat frequency, coverage and cost within each participating home. |
| **M7c · Planned** | Supervised wake experiment | With separate permission, compare delivered usefulness, misses, dismissals and human interruptions with the existing routine. |

The order describes dependencies. Dates remain open. Additional harnesses, reference resolution and external actions remain proposals.

## M2 · From notes to a proposal

[Projection v1](PROJECTION.md) specifies the inputs, arithmetic and controls. The [core](../crates/reverie-core/src/projection/mod.rs) projects one bounded snapshot and calls the shared [gate](../crates/reverie-core/src/gate.rs). The simulator continues to a grant for its fake consumer. A dry run returns at evaluation.

### Completion demonstration

Run the [CLI acceptance tests](../crates/reverie-cli/tests/projection.rs) from the repository root.

```sh
cargo test --locked -p reverie-cli --test projection
```

The fixtures initialize temporary homes with no memory access. With two approved cards and two independent notes, each singleton scores 0.65 and the pair scores 0.85. Closing the task or withdrawing consent restores silence. Editing a pinned revision without review fails the scan. The tests compare file contents and modification times before and after each dry run, including the error cases.

On Linux x86-64 with stable Rust 1.100.1, the full default-horizon `sim --model both --seed 42 --json` report was byte-identical before and after the gate split and on repeat. The SHA-256 was `ca8aa76f3dee94428245df85f32ec259d7cdc9b037526d6a1aadb337d1c420f7`.

[CI](../.github/workflows/ci.yml) covers formatting, Clippy, tests and release builds on Linux, macOS and Windows. Linux was exercised locally. The macOS and Windows targets passed cross-target checks and Clippy. Native filesystem and build results on those two platforms remain to be verified in CI.

## After projection

**M3 — Observe over time.** The [observation guide](OBSERVATION.md) describes the SQLite snapshot, replay rules and measured costs. The [core tests](../crates/reverie-core/src/projection/tests.rs) cover suspend, clock rollback, sampling and expiry. The [CLI tests](../crates/reverie-cli/tests/observation.rs) exercise restarts, read-only status, deletion, revocation, pruning, lock contention and transaction rollback.

**M4 — Authorize one writer.** The [delivery guide](DELIVERY.md) covers opt-in operation and recovery. The [process tests](../crates/reverie-cli/tests/delivery.rs) race two subscribers, an inbox reader, an interactive client and a fake hook. They also check late claims, a surviving client, duplicate feedback and export repair. [Child-process crash tests](../crates/reverie-cli/src/observer/delivery/tests.rs) interrupt transactions before and after commit. An unclaimed offer can expire freely. An uncertain grant blocks all new writers until reconciled.

**M5 — Close the loop.** The earlier Codex CLI and Antigravity trials used temporary clients. The [Codex integration](HARNESS.md) now has separate owner permissions for `reverie wrap -- <cmd>` and a supervised single-spark `reverie codex`. Credentials stay with the adapter. The [process tests](../crates/reverie-cli/tests/harness.rs) cover a surviving child, lease renewal, competing writers, all five outcomes, local outreach and a lost receipt after exit. The [supervised trial](HARNESS.md#verify) used a disposable identity. Concurrent writers on different hosts remain outside v0.1.

`reverie shadow` compares retained observation-only polls with supplied routine timestamps. Tests use synthetic times. A representative comparison remains open. Keep scheduled duties independent of discretionary sparks.

**M6a — Observe external sources.** [Source policy and examples](SOURCES.md) cover approved local feed files. [Process tests](../crates/reverie-cli/tests/sources.rs) exercise ingestion, replay, echo suppression, policy changes and schema migration. `sim --scenario sources` compares notes, linked articles and articles alone. The eight-scenario reference report remained byte-identical on Linux x86-64 with Rust 1.100.1, both models, seed 42 and default horizons. Feed acquisition over the network remains open.

**M6b — Evaluate direct physical measurements.** [Physical observation](SOMATIC.md) samples an explicitly authorized RAM ratio. Routine card signals and direct emergency thresholds are evaluated separately. In `sim --scenario somatic` both models delivered two simulated emergencies only with sustained direct readings and permission. The [observer tests](../crates/reverie-cli/src/observer/somatic/tests.rs) use synthetic readings. Native host measurements and real-world calibration remain open.

**M6c — Evaluate the combination.** [Four controls](MIXED.md) share one timeline and three labels in `sim --scenario mixed`. With both sources, decay spent the last routine slot on an unlabeled connection and missed a later memory pair. Kalman matched all three labels. The daemon accepts both sources together for observation only. External-only proposals stay blocked and only direct readings count toward emergency eligibility.

**M7a — Prepare the field experiment.** [The comparison](EXPERIMENT.md) preserves origin and timing across configurations and applies the trace limit independently in each. `reverie shadow --channels` compares proposals. `reverie review` records judgments separately from delivery feedback. [Synthetic tests](../crates/reverie-cli/tests/experiment.rs) cover private review, concurrent answers and withdrawal. No participants have been enrolled through this work.

**M7b and M7c — Measure usefulness.** Start with consenting agents on their existing routines. Review sampled proposals and suppressed opportunities before considering supervised deliveries. Keep labels independent of the gate. Compare against decay with the same owner limits and exposure time. Track notifications separately from private reflection. Trial learned edges, endocrine modulation or different estimators one change at a time. Adopt a change only when the measured benefit justifies the extra cost and interruptions.

## Completed investigation · Recurrence and replay

- [x] Investigate the two questions from the M4 Antigravity trial using synthetic fixtures, temporary homes and the unchanged decay baseline. The [report and reproduction steps](RECURRENCE.md) cover 23 timelines with three subscriber policies. The [tests](../crates/reverie-cli/src/observer/delivery/tests/recurrence.rs) verify the actual grants and receipts.

- [x] Add [`reverie shadow --issue`](RECURRENCE.md#issue-shadow) to compare the same decisions without changing eligibility. It records proposed polls and granted sparks separately. All 69 synthetic reports stayed identical.

| Question | Finding |
| --- | --- |
| Can a forgotten origin cause a duplicate wake? | Yes. An absent scan at expiry or exhaustion of the identity cache can lead to new IDs and a new grant for old text. Trace pruning retained the original IDs. Missing history also obscures genuine recurrences. |
| Can replay alone cause a repeat wake? | The same handled pair stayed blocked. A second card pairing for the same question won on exactly the same origins after cooldown, including across restart. Independent support and expired deferrals also produced legitimate grants. |

**Follow-up.** Review a consented sample of flagged and unflagged grants with independent usefulness labels before changing eligibility. Keep first grants after grace and explicit deferrals possible. Preserve owner retention limits. [Source identifiers](SOURCES.md#evidence-lineage) help with feed replay. A returning unmarked note can still be ambiguous.
