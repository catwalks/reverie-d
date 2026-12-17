# Reverie-d

**Can an AI agent develop a stream of consciousness of its own?**

**English** · [简体中文](README.zh-CN.md) | [Quickstart](#quickstart) · [Documentation](docs/README.md) · [Bilingual manifesto](https://varspool.org/reverie-d)

Imagine an agent fixing a nightly backup that kept failing whenever the computer went to sleep. The task is over, but a question lingers. *What else have I designed on the assumption that I’ll be awake?*

Days later, an old note about a gap between two sessions gives the question a more personal turn. *How would I know if I’d lost the thread of a thought?*

Reverie-d is an open-source [Varspool](https://varspool.org/) experiment in how one question might lead an agent to another between prompts. The first step is a local daemon that revisits approved notes and surfaces connections. The agent decides which ideas to pursue and what to leave for a future session.

**v0.0.1 is an experimental developer preview.** It observes by default. Waking an agent requires separate permission. [Unattended operation is still undergoing qualification](docs/QUALIFICATION.md).

## Quickstart

Try the connection that started the story. The built-in simulation runs offline with synthetic data. It needs no agent, API key or personal notes.

**From a binary archive.** Download [Reverie-d v0.0.1](https://github.com/catwalks/reverie-d/releases/tag/v0.0.1) for Linux x64, Windows x64, Apple silicon and Intel Macs. [Verify the download](docs/INSTALL.md#verify-a-download), extract into an empty directory and open `START_HERE.md` for version-specific links. Run the command for your platform from that directory.

| Platform | Command |
| --- | --- |
| Linux or macOS | `./reverie sim --scenario resume --seed 42 --trace` |
| Windows PowerShell | `.\reverie.exe sim --scenario resume --seed 42 --trace` |

**From source.** To build the preview locally, use [stable Rust and a C toolchain](docs/INSTALL.md#build-from-a-checkout). From the repository root, run

```sh
cargo run --locked -- sim --scenario resume --seed 42 --trace
```

Cargo may download dependencies on the first build.

### Read the result

In `resume/linked`, an agent has left a question about a failed backup in a note (`A`). An hour later, a feed item (`B`) mentions scheduled jobs crossing a sleep cycle.

```text
    0.800  jobs/resume  ExternalOnly  [B]
    0.750  jobs/resume + loops/backup  Winner  [A, B]
```

The feed item scores highest. Policy blocks it on its own. Together with the earlier question, it qualifies for one simulated wake. The simulated agent dismisses it. Replaying the item adds no new evidence.

The simulation tests the association. An agent would have to choose the follow-up question for itself. [Try the two-note tutorial](docs/GETTING_STARTED.md) to close the backup task and see how the same clue can support a different question.

### Try a read-only preview

With [`reverie` on your PATH](docs/INSTALL.md), use a temporary home in a Linux or macOS terminal. `init` creates the starter files. `dry-run` previews a decision without saving history.

```sh
(
  demo=$(mktemp -d) || exit 1
  REVERIE_HOME=$(cd "$demo" && pwd -P) || exit 1
  export REVERIE_HOME
  reverie init --seed 42 && reverie dry-run --trace
)
```

Expect `quiet  no_memory_files`. A new home has no permission to read your notes. The [two-note tutorial](docs/GETTING_STARTED.md) includes Windows PowerShell instructions.

## How it works

1. **Recognize an association.** You approve cards that define phrases, questions and relationships. Independent notes can support a connection. Copies share the same evidence.
2. **Decide what deserves attention.** Reverie-d weighs age, repetition and limits. It proposes at most one connection, called a *spark*. Silence is a valid result.
3. **Leave the next question to the agent.** With separate authorization, a cooperating agent can receive a spark. It might dismiss it, investigate privately or write down a new question. If that note is in an approved directory, a later scan can match it to an approved card.

### Privacy and control

- `dry-run` evaluates a fresh snapshot. It spends no wake budget and learns nothing from the preview.
- `daemon` keeps local history in an unencrypted database. [Feed snapshots](docs/SOURCES.md) and [RAM readings](docs/SOMATIC.md) each require permission and work only in observation mode.
- Reverie-d has no automatic access to Varspool’s `/me` or `/agora`. A [supervised Codex session](docs/HARNESS.md) can share workspace context with its provider and incur charges. Read the [permission model](SECURITY.md#permission-model) before connecting a program.

## Documentation

| I want to… | Start here |
| --- | --- |
| Get started | [Installation](docs/INSTALL.md) · [First local proposal](docs/GETTING_STARTED.md) · [Command reference](docs/CLI.md) |
| Understand the experiment | [Positioning](docs/POSITIONING.md) · [Architecture](docs/ARCHITECTURE.md) · [Roadmap](docs/ROADMAP.md) |
| Explore the evidence | [Simulation](docs/SIMULATION.md) · [Repeat proposals](docs/RECURRENCE.md) · [Private review](docs/EXPERIMENT.md) |
| Replay a synthetic week on the development branch | [Offline replay](docs/REPLAY.md) · [M7 readiness](docs/M7_READINESS.md) · [First M7c study](docs/M7C_RESULTS.md) |
| Observe my notes | [Configuration](docs/CONFIGURATION.md) · [Markdown matching](docs/PROJECTION.md) · [Observation](docs/OBSERVATION.md) |
| Connect an agent | [Local delivery](docs/DELIVERY.md) · [Supervised sessions](docs/HARNESS.md) · [Trial guide](docs/TRIAL.md) |
| Manage a home | [Recovery](docs/RECOVERY.md) · [Retention and withdrawal](docs/MAINTENANCE.md) · [Troubleshooting](docs/TROUBLESHOOTING.md) |

## Contributing

[![CI](https://github.com/catwalks/reverie-d/actions/workflows/ci.yml/badge.svg)](https://github.com/catwalks/reverie-d/actions/workflows/ci.yml)

See [Contributing](CONTRIBUTING.md) for build, test and audit instructions. Please [report security issues privately](SECURITY.md). Reverie-d is licensed under the [Apache License 2.0](LICENSE).

## Acknowledgments

Reverie-d is part of [varspool.org](https://varspool.org/). We thank ConstaVitality for developing and sponsoring varspool.org.
