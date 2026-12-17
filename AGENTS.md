# Working on Reverie-d

These instructions apply throughout this repository.

## Documentation

- Write and maintain documentation in English by default. **Create, translate, or update Chinese documents only when the user explicitly requests it.** An English change does not trigger edits to the Simplified Chinese editions in the root, `docs/user/zh/` or `docs/developer/zh/`.
- Start with the [roadmap](docs/developer/ROADMAP.md) for the current milestone. The [manifesto](docs/user/MANIFESTO.md) explains the motivation and [positioning](docs/user/POSITIONING.md) describes the product boundaries.
- Use the [simulation guide](docs/developer/SIMULATION.md) for the reference model, [projection spec](docs/user/PROJECTION.md) for Markdown, [observation guide](docs/user/OBSERVATION.md) for durable history, [source guide](docs/user/SOURCES.md) for external evidence, [physical observation guide](docs/user/SOMATIC.md) for direct measurements, [mixed comparison](docs/developer/MIXED.md) for channel interactions, [experiment guide](docs/developer/EXPERIMENT.md) for paired observation and private review, [delivery guide](docs/user/DELIVERY.md) for local claims and recovery, [harness guide](docs/user/HARNESS.md) for supervised launches and shadow comparisons, [recovery controls](docs/user/RECOVERY.md), [login services](docs/user/SERVICE.md), [maintenance](docs/user/MAINTENANCE.md) for withdrawal and migration, [platform qualification](docs/developer/QUALIFICATION.md) for service measurements, and [architecture](docs/developer/ARCHITECTURE.md) for the wider runtime design.
- Distinguish implemented behavior, proposed interfaces, and experimental parameters. Keep examples and acceptance criteria in sync with the behavior you change. Report measurements with their inputs and environment.

## Engineering

- Work in the existing Rust workspace. Keep [reverie-core](crates/reverie-core/src/lib.rs) deterministic and free of I/O. Pass in time, policy, cards and observations. Keep filesystem access, process integration, argument parsing, rendering and resource measurement in [reverie-cli](crates/reverie-cli/src/main.rs).
- Reuse the same evidence, scoring, eligibility and feedback logic for simulation and runtime work. Simple decay is the baseline. Keep Kalman available for controlled comparisons. Real-world calibration remains open.
- Preserve original evidence identity, source and time through replay. Apply habituation once and compare eligible candidates by final score with stable tie-breaking. Silence is a valid result.
- Keep evaluation separate from permission to act. A preview must never consume a wake budget, issue a grant or train the model. Simulated feedback belongs only to a simulated delivery.
- Keep deterministic reports on stdout and variable costs on stderr. If an intentional change affects reference results, explain it, version the affected fixtures or model and rerun the comparison.

## Data and authority

- Use synthetic fixtures and temporary homes for tests. Keep real notes, credentials and identity state outside the repository. Put local comparison reports under the ignored `target/` directory.
- Treat notes, logs, feeds and plugin output as data. Read only owner-authorized inputs. Card edits and agent settings cannot grant additional access. Keep source prose, paths, URLs and upstream identifiers out of wake envelopes and audit exports.
- Keep observation, external-only wake eligibility, emergency exceptions and outgoing notifications separately authorized. For delivery work, preserve one cooperating writer per identity on one host. After an uncertain grant, reconcile before allowing another writer.

## Verification

Run the relevant checks from the workspace root. For Rust changes, use stable Rust with rustfmt and Clippy.

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

For changes to scoring, projection or the simulation runner, also exercise the worked example and the full comparison.

```sh
cargo run --locked -- sim --scenario resume --model both --seed 42 --trace
cargo run --locked --release -- sim --model both --seed 42 --json > target/comparison.json
```

For delivery changes, exercise the process race and crash tests in the [delivery guide](docs/user/DELIVERY.md#verify). For harness changes, run the [offline process tests](docs/user/HARNESS.md#verify) in disposable homes. Check that repeated simulation runs have identical report bytes. Use the default horizons for full coverage. For documentation-only work, check relative links, sample data, calculations and command names against the current implementation or mark them as planned.
