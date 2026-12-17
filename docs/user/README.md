# Reverie-d user guide

[Documentation](../README.md) · [Developer guide](../developer/README.md) · [Release notes](releases/v0.0.2.md) · [Changelog](../../CHANGELOG.md)

**[Install the CLI](INSTALL.md) · [Observe one note](../../README.md#quickstart) · [Try two notes](GETTING_STARTED.md) · [Look up a command](CLI.md) · [Troubleshoot](TROUBLESHOOTING.md)**

Reverie-d watches the Markdown folders you choose. It can surface one connection, called a **spark**, at each scan. The daemon keeps history locally. Only an explicitly authorized consumer can take a spark and act on it.

## Where to start

| If you want to… | Follow this path |
| --- | --- |
| See a decision without setting anything up | Run [the offline simulation](../developer/SIMULATION.md#run-one-experiment). The [simulation guide](../developer/SIMULATION.md#worked-scenario--resume) explains why the highest score can lose. |
| See one question lead to another | Start with [two synthetic notes](GETTING_STARTED.md), close the task and [try a follow-up question](GETTING_STARTED.md#follow-a-new-question). |
| Use my own notes | Review the [permission model](../../SECURITY.md#permission-model), then [choose a private home and authorize inputs](CONFIGURATION.md). Check the [Markdown matching rules](PROJECTION.md) before adding cards. |
| Watch decisions change over time | Run the [foreground observer](OBSERVATION.md) and [compare proposals with your existing schedule](HARNESS.md#compare-before-launching). Keep scheduled work independent. |
| Test an agent integration | Rehearse a grant and a lost connection with [fake writers](DELIVERY.md) in a disposable home. Review [supervised sessions](HARNESS.md) before giving an executable access to a workspace. |
| Operate an observer | Learn how to [stop, inspect and restart](RECOVERY.md) before considering an [experimental login service](SERVICE.md). Check [platform results](../developer/QUALIFICATION.md) and [retention and withdrawal](MAINTENANCE.md). |

## How a decision works

Consider the question *Why does the nightly backup fail after sleep?*

1. A **card** holds the approved wording of the question. Another card describes scheduled work across a sleep cycle. A relation links the two.
2. **Projection** matches notes to those cards. Each distinct fragment has an **origin**. Copying a note gives the same clue a second location and adds no independent support.
3. The **gate** checks scores, evidence and owner limits. It can select a single card, a related pair or silence. A **preview** shows that choice on a fresh snapshot. An **observation** records a decision with history.
4. With delivery enabled, a client can claim an **offer**. Only a confirmed **grant** authorizes a writer. A **lease** keeps cooperating writers from overlapping on one host. A completed spark can supply feedback.
5. The agent can choose what to remember. A new note in an authorized directory can provide evidence for a future association. The daemon leaves writing that note to the agent or owner.

[Read the worked calculation](PROJECTION.md#5-worked-example) or [trace the claim protocol](DELIVERY.md#what-grants-authority).

## Optional inputs

You can observe [local feed snapshots](SOURCES.md) and [direct RAM measurements](SOMATIC.md) with separate permissions. These options work in observation mode only. Ordinary delivery uses local memory.

## About the project

Read the [manifesto](MANIFESTO.md) and [project goals](POSITIONING.md) or follow a [real Codex session across two sparks](../developer/M9_RESULTS.md). The [developer guide](../developer/README.md) covers the design, reproducible experiments and their limits.

For the previous release, see the [v0.0.1 notes](releases/v0.0.1.md). The links there refer to the original tag.
