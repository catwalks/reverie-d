# Reverie-d developer guide

[Documentation](../README.md) · [User guide](../user/README.md) · [Contributing](../../CONTRIBUTING.md) · [Security](../../SECURITY.md)

Start with the [roadmap](ROADMAP.md) for implementation status. The [architecture and protocol draft](ARCHITECTURE.md) describes the wider design. The [CLI reference](../user/CLI.md) lists the commands in the release.

## Trace a decision

1. [Markdown projection](../user/PROJECTION.md) turns approved fragments into observations. The [Rust core](../../crates/reverie-core/src/lib.rs) operates on supplied data and time. The [CLI](../../crates/reverie-cli/src/main.rs) owns files, clocks, processes and reports.
2. The [simulation reference](SIMULATION.md) explains the scoring rules and the [mixed comparison](MIXED.md) isolates the effects of feeds and physical readings. The [recurrence investigation](RECURRENCE.md) shows when the same issue can return.
3. Follow an [observation](../user/OBSERVATION.md) through [local claims and feedback](../user/DELIVERY.md), then check the [harness process tests](../user/HARNESS.md#verify). See [platform qualification](QUALIFICATION.md) for recovery and resource measurements.

## Reproduce an experiment

Start with the [offline replay commands](REPLAY.md#offline-commands). Live studies require separate approval. Keep raw records out of Git and review only synthetic or explicitly authorized inputs.

| Question | Design and method | Evidence |
| --- | --- | --- |
| Can the agent write a useful message for its next session? | [Spark contracts](SPARK_CONTRACTS.md) · [M9 plan](M9_PLAN.md) · [Linux rehearsal](REPLAY.md#agent-authored-sparks) | [Two delivered sparks and a control with the rule disabled](M9_RESULTS.md) |
| Can a voluntary note affect later decisions? | [M7 plan](M7_PLAN.md) · [Readiness checks](M7_READINESS.md) · [Blank review worksheet](M7_REVIEW.md) | [Three controlled deliveries](M7C_LINKED.md) |
| Why did earlier studies stay quiet? | [Evidence selection](M7C_EVIDENCE.md) | [Interrupted setup](M7C_RESULTS.md) · [First full week](M7C_WEEK.md) · [128-phrase studies](M7C_LEXICON_128.md) |
| Would a wake help in practice? | [Paired observation and private review](EXPERIMENT.md) · [Trial against a routine](TRIAL.md) | Field evaluation remains open. Synthetic replay does not establish real-world usefulness. |

## Maintain a release

Review the [release checklist](../../CONTRIBUTING.md#maintainer-release-checklist), [archive verification steps](../user/INSTALL.md#verify-a-download) and [changelog](../../CHANGELOG.md). Keep user instructions under `docs/user/` and design, test plans and reports under `docs/developer/`. Both directories are public.
