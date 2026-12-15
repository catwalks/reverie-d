# Reverie-d

[![CI](https://github.com/catwalks/reverie-d/actions/workflows/ci.yml/badge.svg)](https://github.com/catwalks/reverie-d/actions/workflows/ci.yml)

Reverie-d explores when a connection between memories or outside changes is worth waking an idle agent for. The CLI can run eight reference scenarios and three optional channel experiments, preview a local Markdown snapshot, observe authorized notes over time and coordinate cooperating writers on one host. Observation is the default. Launching an agent requires a separate owner opt-in and an explicit client command.

## Try a read-only preview

From the repository root with stable Rust installed, use a disposable home. In a POSIX shell, run

```sh
export REVERIE_HOME="$(mktemp -d)"
cargo run --locked -- init --seed 42
cargo run --locked -- dry-run --trace
cargo run --locked -- dry-run --json
```

The first result is `quiet  no_memory_files`. Initialization creates a restrictive policy, a fixed decay profile and nine editable basal cards. Each dry run evaluates one fresh snapshot and exits without writing state or waking an agent.

Follow the [projection guide](docs/PROJECTION.md) to approve two cards and authorize a notes mirror. To run the example and its revocation checks entirely in a test fixture, use `cargo test --locked -p reverie-cli --test projection reproducible_pair_and_retractions`.

## Observe over time

Using the same disposable home, run

```sh
cargo run --locked -- daemon --once
cargo run --locked -- status --json
```

The daemon writes bounded history to `$REVERIE_HOME/state.db`. A fresh home has no authorized notes. For continuous observation, run `cargo run --locked -- daemon` in the foreground and use Ctrl+C to stop it. Each process starts with a 30-second grace period, including `--once`. [The observation guide](docs/OBSERVATION.md) covers sampling, replay, privacy and a worked example.

Run `cargo run --locked -- health --json` for local operational health. Homes default to manual starts. [Recovery controls](docs/RECOVERY.md) add a persistent stop and an opt-in, observation-only restart path. You can bound a run by an absolute time window and a cumulative poll limit. A continuous `daemon --recover` retries temporary outages with [bounded backoff](docs/RECOVERY.md#retries-and-repair). Health reports the latest timing gap and any unresolved failure. The experimental [user service](docs/SERVICE.md) can start an armed observer at login. Installation is separate and optional. [Observation maintenance](docs/MAINTENANCE.md) adds offline pruning, withdrawal, fixed deletion deadlines for disposable studies and a rollback path for other upgraded observation homes. The [qualification log](docs/QUALIFICATION.md) lists tested environments and the remaining checks before unattended use.

To compare external observations with memory alone, try `cargo run --locked -- sim --scenario sources --model both --seed 42 --trace`. The [M6a guide](docs/SOURCES.md#try-two-local-mirrors) runs a local RSS and Atom example. Feed observation requires explicit permission and runs only with delivery disabled.

To test sustained physical measurements without sampling the host, run `cargo run --locked -- sim --scenario somatic --model both --seed 42 --trace`. The [M6b guide](docs/SOMATIC.md) explains opt-in RAM observation, separate emergency thresholds and the difference between a proposal and a simulated grant.

Run `cargo run --locked -- sim --scenario mixed --model both --seed 42` to compare memory alone, memory with feeds, memory with RAM and all three together. The [M6c results](docs/MIXED.md) show how an extra wake can use a slot needed later. The daemon can observe both optional sources together with separate permission for each. Delivery stays disabled.

## Compare proposals privately

An opt-in [field experiment](docs/EXPERIMENT.md) evaluates memory alone and each authorized channel combination during the same observation. Use `reverie review` to judge sampled opportunities, including ones the gate passed over. Use `reverie shadow --channels` to compare the results. Reviews never change eligibility or start an agent. [Try the offline example](docs/EXPERIMENT.md#try-it-offline) in a disposable home.

## Exercise local delivery

The [M4 guide](docs/DELIVERY.md) walks through a grant, a feedback retry and recovery from an uncertain writer in a disposable home. The coordinator shares one writer slot across interactive, manual, subscriber, inbox and hook stand-ins. It never runs a real hook or sends a notification.

To run the process race and crash tests in isolated homes, use

```sh
cargo test --locked -p reverie-cli --test delivery
cargo test --locked -p reverie-cli --bin reverie observer::delivery
```

## Try a supervised identity

The [M7c trial guide](docs/TRIAL.md) includes a disposable offline comparison. Use `reverie trial` to record routine wakes, review confirmed sparks and sampled opportunities, and compare usefulness, misses, dismissals and human interruptions. This requires a separate opt-in from the observation study.

The [M5 guide](docs/HARNESS.md) starts with a disposable workspace. Use `reverie shadow` to compare observation-only proposals with routine wake times. For homes already using local delivery, [`reverie shadow --issue`](docs/RECURRENCE.md#issue-shadow) flags possible repeats without changing which sparks run. With owner approval, `reverie wrap -- codex` holds the interactive lease and `reverie codex` competes for that same slot to handle at most one spark. The daemon never starts a session automatically. Codex can use a model provider and incur charges.

Run `cargo test --locked -p reverie-cli --test harness` to exercise the integration offline with a local stand-in.

## Try the simulator

From the repository root with stable Rust and Cargo installed, run the worked example and then the full comparison.

```sh
cargo run --locked -- sim --scenario resume --model both --seed 42 --trace
cargo run --locked --release -- sim --model both --seed 42 --json > target/comparison.json
cargo test --locked --workspace
```

Cargo fetches build dependencies on the first build. The simulator runs offline. The JSON contains deterministic decisions and metrics. Timing and peak heap measurements go to standard error.

See the [simulation guide and results](docs/SIMULATION.md) · [仿真说明与结果](docs/zh/SIMULATION.zh-CN.md).

[Roadmap](docs/ROADMAP.md) · [Manifesto](docs/MANIFESTO.md) · [Positioning](docs/POSITIONING.md) · [Architecture](docs/ARCHITECTURE.md)

## Project resources

See [Contributing](CONTRIBUTING.md) for development and release instructions,
[Releases](https://github.com/catwalks/reverie-d/releases) for published builds,
and [Security](SECURITY.md) for private vulnerability reporting.

Reverie-d is licensed under the [Apache License 2.0](LICENSE).
