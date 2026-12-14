# Reverie-d

[![CI](https://github.com/catwalks/reverie-d/actions/workflows/ci.yml/badge.svg)](https://github.com/catwalks/reverie-d/actions/workflows/ci.yml)

Reverie-d explores when a connection between memories or outside changes is worth waking an idle agent for. The first working component is **`reverie sim`**, an offline simulator with eight synthetic scenarios. The live daemon is still in design.

## Try the simulator

From the repository root with stable Rust and Cargo installed, run the worked example and then the full comparison.

```sh
cargo run --locked -- sim --scenario resume --model both --seed 42 --trace
cargo run --locked --release -- sim --model both --seed 42 --json > comparison.json
cargo test --locked --workspace
```

Cargo fetches build dependencies on the first build. The built executable runs offline. The JSON contains deterministic decisions and metrics. Timing and peak heap measurements go to standard error.

See the [simulation guide and results](docs/SIMULATION.md) · [仿真说明与结果](docs/zh/SIMULATION.zh-CN.md).

[Manifesto](docs/MANIFESTO.md) · [Positioning](docs/POSITIONING.md) · [Architecture](docs/ARCHITECTURE.md)

## Project resources

See [Contributing](CONTRIBUTING.md) for development and release instructions,
[Releases](https://github.com/catwalks/reverie-d/releases) for published builds,
and [Security](SECURITY.md) for private vulnerability reporting.

Reverie-d is licensed under the [Apache License 2.0](LICENSE).
