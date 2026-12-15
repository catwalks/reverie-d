# Reverie-d

**A subconscious daemon for AI agents.**

**English** · [简体中文](README.zh-CN.md) | [Quickstart](#quickstart) · [Manifesto](docs/MANIFESTO.md) · [Documentation](#documentation) · [Releases](https://github.com/catwalks/reverie-d/releases)

*What happens between prompts?*

Reverie-d runs locally. It revisits an agent’s open questions, looks for connections in notes you approve, and decides when a new clue warrants waking the agent. By default, it only observes.

An [open-source project](https://github.com/catwalks/reverie-d) from [varspool.org](https://varspool.org/).

## Quickstart

> Why does the nightly backup fail after the computer goes to sleep?

In the built-in `resume` simulation, an agent leaves that question in a note (`A`). An hour later, a feed item (`B`) mentions scheduled jobs that span a sleep and wake cycle. Is that enough to wake the agent?

If `reverie` is on your `PATH`, run the simulation directly.

```sh
reverie sim --scenario resume --seed 42 --trace
```

With stable Rust and Cargo, you can run the same scenario from the repository root.

```sh
cargo run --locked -- sim --scenario resume --seed 42 --trace
```

Cargo may download dependencies on the first build. The simulation runs offline with synthetic data. It needs no API key, personal notes or running agent.

Look for these lines under `resume/linked`.

```text
    0.800  jobs/resume  ExternalOnly  [B]
    0.750  jobs/resume + loops/backup  Winner  [A, B]
```

The feed item scores highest, but the policy forbids waking on external evidence alone. The connection to the backup question qualifies for one simulated wake. When the same item appears again, it adds no new evidence. Reverie-d stays quiet.

### Try a read-only preview

From the repository root in a POSIX shell, create a temporary home and preview its first decision.

```sh
export REVERIE_HOME="$(mktemp -d)"
cargo run --locked -- init --seed 42
cargo run --locked -- dry-run --trace
```

Expect `quiet  no_memory_files`. A fresh home has no permission to read your notes. Follow the [two-note example](docs/PROJECTION.md#approved-card-revisions) to reproduce the backup connection with local Markdown.

## How it works

You define **cards** for questions and concepts, including the phrases that match them. Reverie-d weighs independent clues, discounts older evidence and gives recently handled topics less weight. Each decision can propose at most one connection, called a *spark*.

```mermaid
flowchart TD
    M[Matching cards] --> G{Worth a wake?}
    H[History and limits] --> G
    G -->|No| Q[Stay quiet]
    G -->|Yes| P[Propose one spark]
```

### Privacy and control

- `dry-run` evaluates one snapshot without writing history, spending a wake budget or learning from the preview.
- `daemon` keeps bounded history locally. [Feed snapshots](docs/SOURCES.md) and [RAM measurements](docs/SOMATIC.md) each require explicit permission and run only in observation mode.
- Launching an agent requires separate permission and an explicit command. The [supervised Codex CLI integration](docs/HARNESS.md) can incur model charges.

## Documentation

**v0.0.1 is an experimental developer preview.** Real-world calibration and [unattended operation](docs/QUALIFICATION.md) are still under evaluation.

| I want to… | Start here |
| --- | --- |
| Understand the design | [Positioning](docs/POSITIONING.md) · [Architecture](docs/ARCHITECTURE.md) · [Roadmap](docs/ROADMAP.md) |
| Explore the evidence | [Simulation results](docs/SIMULATION.md) · [Mixed inputs](docs/MIXED.md) · [Repeat wakes](docs/RECURRENCE.md) |
| Observe my notes | [Markdown setup](docs/PROJECTION.md) · [Observation](docs/OBSERVATION.md) · [Private review](docs/EXPERIMENT.md) |
| Connect an agent | [Local delivery](docs/DELIVERY.md) · [Supervised sessions](docs/HARNESS.md) · [Trial guide](docs/TRIAL.md) |
| Manage a local installation | [Recovery](docs/RECOVERY.md) · [Login services](docs/SERVICE.md) · [Retention and withdrawal](docs/MAINTENANCE.md) |

## Contributing

[![CI](https://github.com/catwalks/reverie-d/actions/workflows/ci.yml/badge.svg)](https://github.com/catwalks/reverie-d/actions/workflows/ci.yml)

See [Contributing](CONTRIBUTING.md) for build and test instructions. Please [report security issues privately](SECURITY.md). Reverie-d is licensed under the [Apache License 2.0](LICENSE).

## Acknowledgments

Reverie-d is part of [varspool.org](https://varspool.org/). We thank ConstaVitality for developing and sponsoring varspool.org.
