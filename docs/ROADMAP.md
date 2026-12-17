# Reverie-d roadmap

[Documentation](README.md) · [First local proposal](GETTING_STARTED.md) · [Positioning](POSITIONING.md) · [Architecture](ARCHITECTURE.md) · [Simulation](SIMULATION.md) · [Projection](PROJECTION.md)

The [long-term question](POSITIONING.md) is whether an agent can develop a self-directed stream of thought across sessions. The milestones below test how associations surface, when they help and how to keep the agent and owner in control. Measuring how a line of inquiry develops across sessions remains open.

**v0.0.1 is an experimental developer preview.** It includes M1 through M7a, the M7c trial tools and M8a–d recovery controls. Both M7b observation rounds ended early. On branch `0.0.2`, the owner approved development and offline verification of the [revised M7 plan](M7_PLAN.md). The [readiness report](M7_READINESS.md) covers the synthetic checks. The [first supervised study](M7C_RESULTS.md) stopped during initialization. Two full supervised weeks ran without a spark, one with [four cards](M7C_WEEK.md) and one with [128 short phrases](M7C_LEXICON_128.md). A [controlled study](M7C_LINKED.md) then delivered three real sparks using explicit memory links. Further [platform qualification](QUALIFICATION.md) is deferred.

**Next proposal for review · [M9](M9_PLAN.md).** Let an agent describe what it would want to know when a question resurfaces. Start by comparing the current and proposed messages at the same three M7c delivery points. The [design](SPARK_CONTRACTS.md) also lets an agent draft a program to recognize developments between sessions. No M9 capability is enabled or implemented.

The simulator, preview, observer, fake writers and supervised Codex CLI integration share one gate. The daemon defaults to observation only. Before unattended operation, compare shadow results with a consented routine and review the [recurrence findings](RECURRENCE.md).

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
| **M7b · Pilot stopped** | Two observation-only rounds | Both ended early. Keep their histories separate and honor their disposal agreements. No conclusion about delivered usefulness. |
| **M7b-1 · Implemented** | [Experiment clock](M7_PLAN.md#m7b-1-experiment-clock) | Reproduce timed decisions under both event-driven and paced replay. Keep process limits on real time. |
| **M7b-2 · Implemented** | [Fast decision checks](M7_PLAN.md#m7b-2-fast-decision-checks) | Replay changing notes and feed snapshots. Check restraint, budgets, expiry and duplicate handling before any real launch. |
| **M7c · Three real deliveries reviewed** | [One Codex identity over seven virtual days](M7_PLAN.md#m7c-supervised-codex-loop) | Trace real launches, receipts, voluntary edits and later decisions within about one real hour. The [routine comparison tools](TRIAL.md) already exist. |
| **M8a · Implemented** | [Observation lifecycle and health](RECOVERY.md) | Enforce a durable stop, reviewed restart authority, absolute deadlines and a cumulative poll limit across processes. |
| **M8b · Implemented** | [Failure handling and recovery](RECOVERY.md#retries-and-repair) | Retry temporary outages within a persistent limit, preserve committed state across crashes and report clock gaps and faults. |
| **M8c · Implemented** | [User services](SERVICE.md) | Register, inspect, disable and remove an observation service. Bound worker relaunches across logins. |
| **M8d · Implemented** | [Observation maintenance](MAINTENANCE.md) | Apply retention without a scan, honor irreversible withdrawal and deletion deadlines, recover interrupted migrations and refuse unsafe downgrades. |
| **M8e · Deferred** | [Platform qualification](QUALIFICATION.md) | Exercise native host recovery, sustained reliability and resource usage on each platform. |
| **M9a · Proposed** | [Agent-authored spark contracts](M9_PLAN.md#m9a--compare-the-messages-offline) | Compare three pairs of inputs offline. Can a reader identify the new fact, earlier question and remaining uncertainty? |
| **M9b · Proposed** | [Scoped evidence inspection](M9_PLAN.md#m9b--inspect-evidence-under-a-grant) | Verify a permitted comparison under an active grant. Reject stale or unrelated handles without revealing private data. |
| **M9c · Proposed** | [Agent-authored observation scripts](M9_PLAN.md#m9c--let-the-agent-design-an-observer) | Replay approved rules in isolation. Trace a suggestion to real supporting origins and check quiet, duplicate and failure cases in shadow. |
| **M9d · Proposed** | [Semantic retrieval](M9_PLAN.md#m9d--evaluate-semantic-retrieval-separately) | Measure which associations local embeddings add, miss or displace with the gate held fixed. Verify withdrawal and resource limits. |
| **M9e · Proposed** | [Continuity across sessions](M9_PLAN.md#m9e--follow-an-agents-own-question-over-time) | In a separately authorized study, trace voluntary revisions to later messages, decisions and observable follow-up. |

M9 builds on the supervised M7 work and can proceed independently of M8e. Dates remain open. Additional harnesses and external actions remain proposals.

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

**M7a — Prepare the field experiment.** [The comparison](EXPERIMENT.md) preserves origin and timing across configurations and applies the trace limit independently in each. `reverie shadow --channels` compares proposals. `reverie review` records judgments separately from delivery feedback. [Synthetic tests](../crates/reverie-cli/tests/experiment.rs) cover private review, concurrent answers and withdrawal.

### Revised M7 experiments

**M7b — Why the pilot stopped.** Both rounds observed proposals without waking an agent. The second round refreshed external snapshots, but the pilot supplied no continuing stream of new memory. An unchanged memory fragment loses support 24 hours after first observation under the pilot policy. Once all memory support expires, fresh headlines alone cannot win. A longer run with static notes would tell us little about how an agent responds to a spark.

**M7b-1 and M7b-2 — Test timing and restraint.** [Replay](REPLAY.md) processes 10,080 one-minute scans of changing Markdown and local Atom snapshots. It preserves the lexical matcher and simple decay. `reverie replay check --mixed` compares paired observation and exercises two separate scripted consumers. A Linux stand-in rehearses the timed supervisor in a disposable workspace. [Offline results and limitations](M7_READINESS.md) include the recurrence finding.

**M7c — Follow a spark across sessions.** Start with one fresh Codex identity. Let it build a lexicon, then observe what it chooses to do with each delivered spark. Look for a later decision that depends on something the agent chose to leave behind. The [protocol](M7_PLAN.md) defines the launch limits, review questions and stop conditions. After the [first study](M7C_RESULTS.md) stopped during setup, the revised adapter passed a live check. The [complete week](M7C_WEEK.md) produced no proposals. The [offline investigation](M7C_EVIDENCE.md) found that both new matches supported one card. With the gate held fixed, phrase choice changed how many proposals the reference week produced. In the [128-phrase studies](M7C_LEXICON_128.md), shorter phrases recognized three feed origins and no memory changes. In the [controlled delivery study](M7C_LINKED.md), Codex read earlier work, added three notes and left all cards unchanged. One voluntary note influenced later scores. All three grants still depended on the planned observations. Another study requires [a fresh agreement](REPLAY.md#before-a-real-study). Only the isolated experiment accepts explicitly authorized synthetic mixed delivery. Ordinary homes still restrict feeds to observation.

A [comparison with an existing routine](TRIAL.md) remains a separate field study. The accelerated exercise cannot estimate real-world usefulness, human interruption rates or unattended reliability.

### From M7c to M9

All three [delivered envelopes](M7C_LINKED.md#what-arrived-and-was-it-meaningful) brought back a question. The workspace supplied the new results. The first [M9 comparison](M9_PLAN.md#m9a--compare-the-messages-offline) asks whether a message written in advance by the agent and filled with verified facts can explain why the question matters now. Keep the trigger, score, instructions and response choices fixed. Review the messages before adding tools or changing candidate generation.

Later, [observation scripts](SPARK_CONTRACTS.md#observation-scripts) could recognize patterns the agent anticipates. Semantic retrieval could surface connections it never thought to specify. Both would use the same evidence and gate. The final study would ask whether an earlier choice changed what reached the next session and what the agent chose to pursue.

## M8 · Recovery and unattended operation

The [observer](OBSERVATION.md) already preserves committed state across manual restarts. M8 adds lifecycle management. Automatic recovery is opt-in and covers observation only. Services run in the owner's login session. Login-independent operation needs a future, separate opt-in. The first M7b round permitted one launch per home. Those homes stay stopped. Recovery applies only to separately enrolled homes under their own approved limits.

| Stage | Deliverable |
| --- | --- |
| **M8a** | [Durable lifecycle controls](RECOVERY.md), manual, resumable and bounded observation, persistent stop and read-only health. |
| **M8b** | Fault injection, bounded retries and persistent failure reporting, clock discontinuities, unavailable storage and repair. |
| **M8c** | [User service](SERVICE.md) installation, status, disable and removal. Native macOS and Windows are the primary targets. Linux and WSL2 share a systemd user unit. Qualify WSL host availability separately. |
| **M8d** | [Withdrawal and deadline cleanup](MAINTENANCE.md), migration, interrupted upgrades and safe rollback. |
| **M8e** | [Lifecycle and resource checks](QUALIFICATION.md) with disposable services, real manager transitions and an accelerated week of observation. Platform sign-off remains open. |

The [process tests](../crates/reverie-cli/tests/recovery.rs) exercise competing starts, revocation during a transaction, a blocked startup, a surviving grant and a budget that outlives history pruning. M8b adds temporary outages, invalid input and durable retry exhaustion. [Crash tests](../crates/reverie-cli/src/observer/lifecycle/tests.rs) interrupt both sides of a poll commit and force a SQLite capacity error. The foreground worker handles failed polls. The [M8c supervisor tests](SERVICE.md#verify) interrupt workers between polls and verify that the relaunch limit survives another start. The [M8d tests](MAINTENANCE.md#verify) exercise late cleanup, protected inputs, withdrawal during observation, incompatible schemas and interrupted upgrades. The [qualification log](QUALIFICATION.md#results) distinguishes host tests from simulated time and lists the remaining gaps. The acceptance tests below cover the full milestone.

| Failure or transition | Acceptance test |
| --- | --- |
| Reboot, logout, service crash or WSL termination | Provide opt-in user service installation, status, disable and removal. Test a cold boot, an absent login session and loss of the WSL instance. Identify which host process keeps the runtime available. Where restart is allowed, reacquire the home lock and resume once from the last committed poll. Bound retries and expose a persistent failure. |
| Stop, withdrawal or changed permissions while offline | Persist stop requests independently of the worker. Recheck the home, consent, card revisions, inputs, launch window, remaining budget and poll limit before reading any source. Race startup against revocation and a second supervisor. Only one authorized observer can proceed. |
| Sleep, hibernation or a clock correction | Report the gap and the last successful commit. Preserve evidence ages and absolute deadlines across boots. Reapply resume grace and break continuous sensor evidence. Never invent polls, deliver a catch-up burst or extend a study to replace lost time. |
| Process death during a commit or grant | Inject failures before and after commit. Preserve origin identity, judgments, debits and idempotency. Reconcile uncertain grants and surviving children under the [delivery rules](DELIVERY.md) before another writer can start. |
| Full disk, corrupt state, unavailable mount or invalid source | Preserve the last valid snapshot, distinguish missing inputs from genuine silence and expose an actionable local error. Test bounded storage, atomic replacement, repair and recovery without silently initializing a new home. |
| Upgrade, rollback or incompatible schema | Rehearse migrations and interrupted updates in disposable homes. Refuse unsafe downgrades. Preserve pinned policy and honor deletion deadlines for recovery copies. |
| Host unavailable at a deadline | Stop independently of review and export. On return, enforce overdue withdrawal, retention and cleanup before any restart. Verify that only disposable study state is removed and that protected source files survive. |

Exercise these cases with synthetic homes, controlled clocks and real process interruption. Verify the service lifecycle on each supported platform before claiming unattended support there. Local health checks should distinguish running, stale, stopped and blocked states without revealing note text or individual reviews. Measure idle CPU, memory, disk growth and recovery time. Keep alerts separately authorized.

## Completed investigation · Recurrence and replay

- [x] Investigate the two questions from the M4 Antigravity trial using synthetic fixtures, temporary homes and the unchanged decay baseline. The [report and reproduction steps](RECURRENCE.md) cover 23 timelines with three subscriber policies. The [tests](../crates/reverie-cli/src/observer/delivery/tests/recurrence.rs) verify the actual grants and receipts.

- [x] Add [`reverie shadow --issue`](RECURRENCE.md#issue-shadow) to compare the same decisions without changing eligibility. It records proposed polls and granted sparks separately. All 69 synthetic reports stayed identical.

| Question | Finding |
| --- | --- |
| Can a forgotten origin cause a duplicate wake? | Yes. An absent scan at expiry or exhaustion of the identity cache can lead to new IDs and a new grant for old text. Trace pruning retained the original IDs. Missing history also obscures genuine recurrences. |
| Can replay alone cause a repeat wake? | The same handled pair stayed blocked. A second card pairing for the same question won on exactly the same origins after cooldown, including across restart. Independent support and expired deferrals also produced legitimate grants. |

**Follow-up.** Review a consented sample of flagged and unflagged grants with independent usefulness labels before changing eligibility. Keep first grants after grace and explicit deferrals possible. Preserve owner retention limits. [Source identifiers](SOURCES.md#evidence-lineage) help with feed replay. A returning unmarked note can still be ambiguous.
