# Reverie-d documentation

How might a question an agent chooses today shape what it wonders about in a later session? The [Varspool manifesto](https://varspool.org/reverie-d) describes the ambition. [Positioning](POSITIONING.md) explains which parts you can test.

**v0.0.1 is an experimental developer preview.** The local observer looks for connections between an agent’s open questions and evidence you approve. It proposes at most one connection, called a **spark**, per decision. A proposal grants no permission to act. [Unattended operation is still undergoing qualification](QUALIFICATION.md).

**[Install the CLI](INSTALL.md) · [Try two local notes](GETTING_STARTED.md) · [Look up a command](CLI.md) · [Troubleshoot](TROUBLESHOOTING.md)**

## Where to start

| If you want to… | Follow this path |
| --- | --- |
| See a decision without setting anything up | Run the [offline example](../README.md#quickstart). The [simulation guide](SIMULATION.md#worked-scenario--resume) explains why the highest score can lose. |
| See one question lead to another | Start with [two synthetic notes](GETTING_STARTED.md), close the task and [try a follow-up question](GETTING_STARTED.md#follow-a-new-question). |
| Use my own notes | Review the [permission model](../SECURITY.md#permission-model), then [choose a private home and authorize inputs](CONFIGURATION.md). Check the [Markdown matching rules](PROJECTION.md) before adding cards. |
| Watch decisions change over time | Run the [foreground observer](OBSERVATION.md) and [compare proposals with your existing schedule](HARNESS.md#compare-before-launching). Keep scheduled work independent. |
| Test an agent integration | Rehearse a grant and a lost connection with [fake writers](DELIVERY.md) in a disposable home. Review [supervised sessions](HARNESS.md) before giving an executable access to a workspace. |
| Operate an observer | Learn how to [stop, inspect and restart](RECOVERY.md) before considering an [experimental login service](SERVICE.md). Check [platform results](QUALIFICATION.md) and [retention and withdrawal](MAINTENANCE.md). |

## How a decision works

Consider the question *Why does the nightly backup fail after sleep?*

1. A **card** holds the approved wording of the question. Another card describes scheduled work across a sleep cycle. A relation links the two.
2. **Projection** matches notes to those cards. Each distinct fragment has an **origin**. Copying a note gives the same clue a second location and adds no independent support.
3. The **gate** checks scores, evidence and owner limits. It can select a single card, a related pair or silence. A **preview** shows that choice on a fresh snapshot. An **observation** records a decision with history.
4. With delivery enabled, a client can claim an **offer**. Only a confirmed **grant** authorizes a writer. A **lease** keeps cooperating writers from overlapping on one host. A completed spark can supply feedback.
5. The agent can choose what to remember. A new note in an authorized directory can provide evidence for a future association. The daemon leaves writing that note to the agent or owner.

[Read the worked calculation](PROJECTION.md#5-worked-example) or [trace the claim protocol](DELIVERY.md#what-grants-authority).

## Experiments and evidence

- **What should an agent tell its next session?** Read the [proposed spark contract and day-3 example](SPARK_CONTRACTS.md), then the [M9 plan](M9_PLAN.md). The first comparison holds three delivery points fixed. Evidence inspection, observation scripts and semantic retrieval are later proposals.
- **Can a note left after a spark change a later decision?** [Replay the synthetic week](REPLAY.md) on the `0.0.2` branch. The [offline readiness report](M7_READINESS.md) covers scripted results. The [first attempt](M7C_RESULTS.md) stopped during setup. The [first full week](M7C_WEEK.md) and a [week with 128 short phrases](M7C_LEXICON_128.md) ran without a spark. In the [controlled delivery study](M7C_LINKED.md), Codex wrote three notes. One affected later scores without changing the winner.
- **Which inputs help?** Compare [local feed snapshots](SOURCES.md), [direct RAM measurements](SOMATIC.md) and [both together](MIXED.md). The live observer requires separate permission for each source. These inputs are observation-only.
- **Can the same question come back?** The [recurrence study](RECURRENCE.md) separates a repeated proposal from a second grant and explains what changes when history expires.
- **Would a wake have helped?** [Paired observation and private review](EXPERIMENT.md) samples proposals and missed opportunities. A [supervised trial](TRIAL.md) measures actual outcomes under a separate agreement.

## Project and development

The [manifesto](MANIFESTO.md) explains the motivation. [Positioning](POSITIONING.md) describes how Reverie-d fits alongside an agent and its identity. The [architecture draft](ARCHITECTURE.md) includes proposed interfaces. Its v0.1 design label is separate from the [v0.0.1 developer preview](releases/v0.0.1.md). See the [roadmap](ROADMAP.md#milestones) for implementation status and the [changelog](../CHANGELOG.md) for releases.

The [Rust core](../crates/reverie-core/src/lib.rs) evaluates supplied evidence and time. The [CLI](../crates/reverie-cli/src/main.rs) handles files, processes and reports. See [Contributing](../CONTRIBUTING.md) for workspace checks and [Security](../SECURITY.md) for private reports.

Simplified Chinese editions are available for the [project overview](../README.zh-CN.md), [manifesto](zh/MANIFESTO.zh-CN.md), [positioning](zh/POSITIONING.zh-CN.md) and [architecture](zh/ARCHITECTURE.zh-CN.md).
