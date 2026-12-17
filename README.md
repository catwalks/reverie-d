# Reverie-d

**A local daemon that brings an AI agent back to an open question when new evidence arrives.**

**English** · [简体中文](README.zh-CN.md) · [Download v0.0.2](https://github.com/catwalks/reverie-d/releases/tag/v0.0.2) · [User guide](docs/user/README.md) · [Developer guide](docs/developer/README.md)

Reverie-d watches Markdown notes you approve. When a new clue connects to a question the agent left behind, it can propose a **spark**. With your permission, a supervised Codex session can take that spark, investigate, leave a note for next time and report what it decided. The daemon runs locally without a model. **By default it only observes.**

[Varspool](https://varspool.org/) started this project with a question. *Can an AI agent develop a stream of thought of its own across sessions?* [Read the manifesto](docs/user/MANIFESTO.md).

## What happened with Codex

In a [supervised Linux experiment](docs/developer/M9_RESULTS.md), we asked Codex to investigate whether a note helps people recover an argument and apply it to a new example. Codex wrote two questions, messages for its future self and a rule for when to revisit them. A reviewer approved the drafts.

- **Day 1** — With a note explaining the reasoning, 5 of 6 people could explain the argument again, up from 2 of 6. Codex wrote down reasons to be cautious about that result.
- **Day 3** — Only 2 of 6 could apply it to a new example under either condition. The rule triggered a second spark. Codex read its earlier note, inspected the evidence and learned the cue was hidden during the test. It wrote a follow-up about what remained untested.

These were real Codex sessions with synthetic observations and a virtual clock. With the rule disabled, the same day-3 scan stayed quiet. **Agent-authored rules and messages are experimental and limited to [supervised Linux replay](docs/developer/REPLAY.md#agent-authored-sparks).** Ordinary homes use approved cards, explicit links and phrase matching.

## Quickstart

[Download and verify v0.0.2](docs/user/INSTALL.md) for Linux x64, Windows x64, Apple silicon or Intel Macs, or [build from source](docs/user/INSTALL.md#build-from-a-checkout). Put `reverie` on your PATH for this terminal.

### Observe a local note

This example creates a temporary home, gives it access to one new folder and links a note to a built-in card. It previews a spark, records one observation and exits. It needs no account or API key and starts no agent or login service.

**Linux or macOS**

```sh
(
  set -eu
  demo=$(mktemp -d)
  REVERIE_HOME=$(cd "$demo" && pwd -P)
  export REVERIE_HOME
  echo "$REVERIE_HOME"
  reverie init --seed 42
  cd "$REVERIE_HOME"
  mkdir notes
  printf '%s\n' '[[epistemic/unresolved]] Why did the backup stop after sleep?' > notes/question.md
  sed 's/^roots = \[\]$/roots = ["notes"]/' consent.toml > consent.new
  mv consent.new consent.toml
  reverie dry-run --trace
  reverie daemon --once
  reverie status
)
```

**Windows PowerShell**

```powershell
& {
    $ErrorActionPreference = "Stop"
    $saved = $env:REVERIE_HOME
    try {
        $demo = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
        $env:REVERIE_HOME = $demo
        $demo
        reverie init --seed 42
        if ($LASTEXITCODE -ne 0) { throw "Initialization failed" }
        New-Item -ItemType Directory -Path "$demo\notes" | Out-Null
        '[[epistemic/unresolved]] Why did the backup stop after sleep?' |
            Set-Content -Encoding ASCII "$demo\notes\question.md"
        $policy = Join-Path $demo "consent.toml"
        (Get-Content $policy) -replace '^roots = \[\]$', 'roots = ["notes"]' |
            Set-Content -Encoding ASCII $policy
        reverie dry-run --trace
        reverie daemon --once
        reverie status
    } finally {
        $env:REVERIE_HOME = $saved
    }
}
```

### Read the result

The explicit link scores 0.80, above the 0.70 threshold. The preview shows the approved card text.

```text
preview  0.80  ref_0001
[epistemic/unresolved] A question remains open.
```

The daemon saves the observation in `state.db`. It waits 30 seconds after startup before proposing a routine spark, so the first poll reports `resume_grace`. Look for `state=observed` and `mode=observation_only` in `status`. You can remove the temporary directory printed at the start after inspecting it.

Next, [connect two notes without an explicit link](docs/user/GETTING_STARTED.md) or [run the observer continuously](docs/user/OBSERVATION.md#try-it). For an offline simulation that creates no files, try `reverie sim --scenario resume --seed 42 --trace`.

## Connect an agent

1. [Choose the inputs and approve the cards](docs/user/CONFIGURATION.md). Review your observations first. Repeated copies of a note supply no extra evidence. A scan can propose at most one spark.
2. [Rehearse delivery with a fake writer](docs/user/DELIVERY.md) in a disposable home. Only a confirmed grant lets a cooperating writer act. A preview spends no wake budget.
3. [Approve a workspace and Codex executable](docs/user/HARNESS.md#opt-in-to-one-workspace). With the coordinator running, explicitly run `reverie codex` to handle at most one spark. The agent can reflect, explore, record a local outreach event, dismiss the spark or defer it.

**Privacy and limits.** Local history is unencrypted. A Codex session can send workspace context to its provider and incur charges. [Feed snapshots](docs/user/SOURCES.md) and [RAM readings](docs/user/SOMATIC.md) require separate permission and are observation-only in ordinary homes. Read the [permission model](SECURITY.md#permission-model) before using personal notes. This release is experimental. [Unattended operation remains unqualified](docs/developer/QUALIFICATION.md).

## Documentation

- **[User guide](docs/user/README.md)** · [Installation](docs/user/INSTALL.md) · [Commands](docs/user/CLI.md) · [Troubleshooting](docs/user/TROUBLESHOOTING.md)
- **[Developer guide](docs/developer/README.md)** · [Architecture](docs/developer/ARCHITECTURE.md) · [Roadmap](docs/developer/ROADMAP.md) · [Experiments](docs/developer/REPLAY.md)
- **[Release notes](docs/user/releases/v0.0.2.md)** · [Changelog](CHANGELOG.md) · [All documentation](docs/README.md)

## Contributing

[![CI](https://github.com/catwalks/reverie-d/actions/workflows/ci.yml/badge.svg)](https://github.com/catwalks/reverie-d/actions/workflows/ci.yml)

See [Contributing](CONTRIBUTING.md) for build, test and audit instructions. Please [report security issues privately](SECURITY.md). Reverie-d is licensed under the [Apache License 2.0](LICENSE).

## Acknowledgments

Reverie-d is part of [varspool.org](https://varspool.org/). We thank ConstaVitality for developing and sponsoring varspool.org.
