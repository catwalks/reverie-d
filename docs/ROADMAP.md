# Reverie-d roadmap

[Positioning](POSITIONING.md) · [Architecture](ARCHITECTURE.md) · [Simulation](SIMULATION.md) · [Projection](PROJECTION.md)

**M1 is complete. M2 is next.** The simulator tests the gate with card IDs, source identities and signal strengths supplied by fixtures. The next question is whether the daemon can derive useful observations from ordinary notes while respecting the owner’s permissions.

Simple decay remains the baseline. Keep the scalar Kalman model as a comparator. The synthetic suite establishes reproducibility and checks specific failure modes. Real-world calibration remains open.

## Milestones

| Stage | Deliverable | Evidence needed to finish |
| --- | --- | --- |
| **M1 · Implemented** | Offline `reverie sim` | Both estimators pass the [eight scenarios](SIMULATION.md#acceptance-suite). Repeated decision traces agree. |
| **M2 · Next** | `reverie init` and read-only `reverie dry-run` | Authorized Markdown produces explainable observations and a safe preview. Copies, revoked inputs and unapproved cards cannot supply extra support. |
| **M3 · Planned** | `reverie daemon` and `reverie status` in observation-only mode | Bounded history, elapsed-time decay and replay survive restarts. No agent is launched. |
| **M4 · Planned** | Local claims, leases, delivery and feedback with fake writers | Races, crashes and late replies preserve a single writer, one budget debit per grant and one update per accepted outcome. |
| **M5 · Planned** | One opt-in harness integration | A cooperating interactive session and a background consumer can share one identity safely on one machine. |
| **M6 · Planned** | Optional external and physical channels | Source authority, evidence lineage and emergency eligibility hold under mixed input. Measure each channel’s contribution independently. |
| **M7 · Open** | Calibration on representative, consented activity | Compare useful wakes, misses, dismissals, human interruptions and cost against the memory-only baseline. |

The order describes dependencies. Dates and the first harness are deliberately open. All commands after M1 are proposed.

## M2 · From notes to a proposal

The first demonstration uses two approved cards and two local notes. Each note should fall below the gate alone. The connection should pass when the notes are independent, and disappear when one note is removed. [Projection v1](PROJECTION.md) specifies the input, arithmetic and controls.

### Implementation sequence

1. **Separate evaluation from delivery.** Today [the gate](../crates/reverie-core/src/gate.rs) calls `deliver` while deciding. Extract candidate evaluation, a grant step and feedback handling. Keep the simulator’s fake consumer on that same path. Compare the complete M1 JSON before and after the refactor.
2. **Initialize an isolated home.** Generate a restrictive `consent.toml`, a reproducible `temperament.toml` and the nine editable basal cards. Preserve existing owner files. Test fresh, repeated and interrupted initialization in temporary directories.
3. **Load approved inputs.** Validate card revisions, aliases, graph edges and owner limits. Read bounded Markdown from explicitly allowed directories. Recognize open and completed tasks. Assign evidence identity before projecting onto cards.
4. **Project and explain.** Implement the deterministic English and Chinese matching rules in the pure core. Feed the existing decay gate. Expose the result through `reverie dry-run`, `--trace` and `--json`. Keep previews separate from delivery records.
5. **Exercise the whole path.** Check the [projection acceptance cases](PROJECTION.md#acceptance-cases) using temporary files, including altered permissions and sensitive markers. Run formatting, Clippy, tests and a build on Linux, macOS and Windows in CI. Record platform gaps explicitly.

The workspace already has a pure core and a CLI. Add modules and dependencies as these steps need them. M2 needs no daemon service, SQLite database, network access, live sensors, IPC, model calls or harness credentials.

### Completion demonstration

From a disposable home, initialize the defaults and show silence. Add a reviewed pair of cards and authorize a small notes directory. Show the match evidence, individual scores, pair score and proposed payload. Then close the task, withdraw consent and change a card revision in separate runs. Each run must explain the resulting silence or validation error. Compare the home before and after each dry run to demonstrate that it stayed unchanged.

## After projection

**M3 — Observe over time.** Introduce SQLite for durable evidence and model state. Revisit permitted memories under bounded sampling and retention limits. Track source age independently of scan time. Test restart, sleep, clock changes, deletion, revocation and pruning. Report rejected as well as selected proposals so an owner can inspect quiet periods. Collect cost measurements here, before live delivery.

**M4 — Authorize one writer.** Implement the [delivery state machine](ARCHITECTURE.md#delivery). Race an interactive wrapper, subscriber, inbox reader and hook. Inject failure before and after every durable transition. An unclaimed offer can expire freely. An uncertain grant blocks further writers until reconciled. Test duplicate feedback, stale consumers and repair of exported views.

**M5 — Close the loop.** Choose one harness with a usable presence signal and sandbox. Start with a test identity and local outbox. Verify all five handling outcomes, including issue-specific deferral, and confirm that an interactive lease suppresses wakes. Keep credentials with the adapter. Concurrent writers on different hosts remain outside v0.1.

**M6 — Add sources independently.** Test a bounded external feed and a direct physical metric separately before combining them. Reading a feed grants no automatic permission to wake from external input alone. Text matching a sensor card cannot authorize an emergency. Compare against the same memory-only scenarios with each channel disabled.

**M7 — Measure usefulness.** Start with private, consented observation-only traces and review a sample of suppressed opportunities as well as delivered sparks. Keep labels independent of the gate. Compare against decay with the same owner limits and exposure time. Track notifications separately from private reflection. Trial learned edges, endocrine modulation or different estimators one change at a time. Adopt a change only when the measured benefit justifies the extra cost and interruptions.
