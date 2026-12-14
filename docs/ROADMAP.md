# Reverie-d roadmap

[Positioning](POSITIONING.md) · [Architecture](ARCHITECTURE.md) · [Simulation](SIMULATION.md) · [Projection](PROJECTION.md)

**M1 through M4 are implemented. M5 is next.** The simulator, preview, observer and local fake writers share one gate. The next step is to choose one opt-in harness and verify that both interactive and background work respect the lease for a test identity.

Simple decay remains the baseline. Keep the scalar Kalman model as a comparator. The synthetic suite establishes reproducibility and checks specific failure modes. Real-world calibration remains open.

## Milestones

| Stage | Deliverable | Evidence needed to finish |
| --- | --- | --- |
| **M1 · Implemented** | Offline `reverie sim` | Both estimators pass the [eight scenarios](SIMULATION.md#acceptance-suite). Repeated decision traces agree. |
| **M2 · Implemented** | `reverie init` and read-only `reverie dry-run` | Authorized Markdown produces explainable observations and a safe preview. Copies, revoked inputs and unapproved cards cannot supply extra support. |
| **M3 · Implemented** | [Observation-only `reverie daemon` and `reverie status`](OBSERVATION.md) | Bounded history, elapsed-time decay and replay survive restarts. No agent is launched. |
| **M4 · Implemented** | [Local claims, leases, delivery and feedback with fake writers](DELIVERY.md) | Races, crashes and late replies preserve a single writer, one budget debit per grant and one update per accepted outcome. |
| **M5 · Next** | One opt-in harness integration | A cooperating interactive session and a background consumer can share one identity safely on one machine. |
| **M6 · Planned** | Optional external and physical channels | Source authority, evidence lineage and emergency eligibility hold under mixed input. Measure each channel’s contribution independently. |
| **M7 · Open** | Calibration on representative, consented activity | Compare useful wakes, misses, dismissals, human interruptions and cost against the memory-only baseline. |

The order describes dependencies. Dates and the first harness are deliberately open. Commands for real harnesses, reference resolution and external actions remain proposals.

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

**M5 — Close the loop.** Choose one harness with a usable presence signal and sandbox. Start with a test identity and local outbox. Verify all five handling outcomes, including issue-specific deferral, and confirm that an interactive lease suppresses wakes. Keep credentials with the adapter. Concurrent writers on different hosts remain outside v0.1.

**M6 — Add sources independently.** Test a bounded external feed and a direct physical metric separately before combining them. Reading a feed grants no automatic permission to wake from external input alone. Text matching a sensor card cannot authorize an emergency. Compare against the same memory-only scenarios with each channel disabled.

**M7 — Measure usefulness.** Start with private, consented observation-only traces and review a sample of suppressed opportunities as well as delivered sparks. Keep labels independent of the gate. Compare against decay with the same owner limits and exposure time. Track notifications separately from private reflection. Trial learned edges, endocrine modulation or different estimators one change at a time. Adopt a change only when the measured benefit justifies the extra cost and interruptions.
