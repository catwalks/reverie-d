# Observing memory over time

[Documentation](README.md) · [Roadmap](../developer/ROADMAP.md) · [Projection](PROJECTION.md) · [Simulation](../developer/SIMULATION.md) · [Architecture](../developer/ARCHITECTURE.md)

**Observation only is the default.** This guide describes the M3 behavior with [fake writers](DELIVERY.md) disabled and no [harness](HARNESS.md) configured. The daemon measures the evidence and decisions that the decay gate produces over time. A proposal stays local. There is no claim, grant, budget charge, agent launch, feedback, notification or delivery queue.

The optional [external observation guide](SOURCES.md) adds bounded local RSS and Atom snapshots to these commands. Feed evidence uses publication time and a separate signal cap. [Physical observation](SOMATIC.md) samples one direct RAM metric. Enable either source or [both together](../developer/MIXED.md) with separate owner consent for each. Both require delivery to be disabled.

## Try it

If you have already [created the two-note example](GETTING_STARTED.md#save-one-observation), keep that home and skip the setup below. Run `reverie daemon` in the same terminal with the task unchecked. Wait for the next poll after grace, then press Ctrl+C. [Check the decision](#reading-status-and-protecting-history) with `reverie status`.

Use a disposable home and the release binary from the repository root. In a POSIX shell, run

```sh
cargo build --locked --release
export REVERIE_HOME="$(mktemp -d)"
./target/release/reverie init --seed 42
./target/release/reverie status
./target/release/reverie daemon --once
./target/release/reverie status --json
```

The first status is `unobserved`. The first scan creates `state.db` and records `no_memory_files` because no root is enabled. To supply evidence, use the [two approved cards](PROJECTION.md#approved-card-revisions) and [two notes](PROJECTION.md#5-worked-example) in the projection guide. Use only owner-authorized local mirrors. Starting the daemon enables local persistence for those inputs. Use `dry-run` for a transient preview.

| Command | Behavior |
| --- | --- |
| `reverie daemon` | Scan immediately, then wait after each successful commit. Runs in the foreground until stopped with Ctrl+C or an error. |
| `reverie daemon --once` | Commit one scan and exit. Each invocation starts a new process and enters startup grace. |
| `reverie daemon --json` | Write one JSON object per committed scan. Can be combined with `--once`. |
| [`reverie daemon --recover`](RECOVERY.md) | Start an explicitly armed observation under the same bounds as a foreground start. Retry temporary failures unless `--once` is set. Manual homes refuse this flag. |
| [`reverie lifecycle stop`](RECOVERY.md#owner-controls) | Request a persistent stop, even while offline. Use `reverie lifecycle arm` after reviewing the policy to permit another start. |
| [`reverie health --json`](RECOVERY.md#health) | Check lock, last poll time and lifecycle state without showing evidence or private reviews. |
| `reverie status` | Show the process lock, last committed evidence, candidates and earlier summaries without opening notes or creating state. |
| [`reverie shadow`](HARNESS.md#compare-before-launching) | Compare retained observation-only decisions with optional routine wake times without launching or granting. |
| [`reverie shadow --channels`](../developer/EXPERIMENT.md) | Compare authorized configurations on the same polls with explicit experiment consent. |
| [`reverie review`](../developer/EXPERIMENT.md#instructions-for-the-reviewer) | List pending local review questions or submit a private judgment. |
| [`reverie shadow --issue`](../developer/RECURRENCE.md#issue-shadow) | Review possible repeats in retained coordinated polls and spark grants. |
| `reverie status --json` | Return `running`, `state`, `last` and `recent`. Earlier summaries appear newest first. |

With default settings, the first scan of the example scores the pair at 0.85 and reports `resume_grace`. Leave the foreground daemon running. After roughly 60 seconds, the next poll evaluates the same evidence at about 0.843. The pair clears 0.70. Mark the task complete and wait one more poll. The remaining singleton falls below threshold. To test the scores immediately with separate `--once` commands, set `grace_s = 0` in the disposable home.

## Owner controls

The following optional table in `consent.toml` shows the defaults. Existing M2 policies work unchanged. The [memory and gate controls](PROJECTION.md#owner-consent) apply on every scan. An existing `PAUSED` entry or the static gate blocks can suppress proposals while observation continues. Remove memory roots to stop collection.

```toml
[observation]
interval_s = 60
retention_s = 86400
sample_size = 128
max_traces = 2048
max_decisions = 128
grace_s = 30
```

All values are integers. The interval is 1–86,400 seconds. Grace is 0–86,400 seconds. Retention and count limits must be positive. The defaults are experimental. The seed has no effect on M3 sampling or scoring.

- **Input limits** bound directory entries, files, bytes and fragments on every poll. A complete scan is needed to notice deletion and checked tasks, including copies in other notes. An incomplete scan leaves the previous snapshot intact. Only continuous [managed recovery](RECOVERY.md#retries-and-repair) can retry a temporary failure.
- **`sample_size`** limits newly admitted origins per poll. Pending origins are considered oldest first, with stable normalized order for simultaneous arrivals. The first scan that saw a fragment sets its age, even if its first match is delayed. Previously admitted origins are revalidated each poll.
- **`max_traces`** bounds retained origin–card measurements. Newer measurements take priority, then stronger signals, lower origin numbers and card ID. When space becomes available a still-present fragment can contribute again at its original age.
- **`retention_s`** sets an exclusive evidence deadline from first sight. Tightening the window shortens existing deadlines. Increasing it never extends an existing deadline. Expired evidence contributes nothing.
- **`max_decisions`** counts the latest decision and prior summaries together. Each commit also removes summaries older than the retention window. Earlier summaries contain time, counters, rejection reasons and optional proposed score. For comparison, the database tags observation-only polls, coordinated polls and successful spark claims with a private configuration fingerprint. Coordinated samples include the stage, grant generation when applicable and any issue-level disagreement. These summaries contain no card or origin IDs.

## Evidence and time

The [history implementation](../../crates/reverie-core/src/projection/history.rs) assigns each normalized fragment a database-local number and presents it as an opaque reference. A private SHA-256 digest covers a per-home random salt, a version tag and length-delimited normalized text and explicit targets. Renames, formatting changes and exact copies preserve the origin. Paraphrases can look new. No file timestamp establishes the age of an idea.

Rebuild the evidence from currently approved matches at their original observation times. The [shared gate](../../crates/reverie-core/src/gate.rs) processes those batches in time order, keeps the strongest signal per card per timestamp and applies the [decay model](../developer/SIMULATION.md#reference-model-for-the-experiment). No repeated measurement is added for a rescan. Changes to approval, graph edges, task state or signal cap take effect on the next successful scan. A withdrawn revision loses its support. Reapproving a match against a continuously visible fragment preserves the original observation time.

For example, an explicit link at 0.80 falls to 0.40 after an hour. Reading another copy then leaves activation at 0.40. An independent 0.65 signal at that time instead updates it to `0.40 + (1 − 0.40) × 0.65 = 0.79`.

Time is measured in whole seconds. The logical time starts at the Unix wall clock. During a process it advances to the later of the wall reading and the previous logical time plus monotonic elapsed time. After a restart it uses the later of the wall reading and the last committed time. This avoids double-counting sleep and prevents rollback from making evidence younger. Across a restart with a reversed wall clock, the actual downtime is unknowable. Logical time can stand still until a reliable reading advances it.

Startup, restart, a backward jump, a wall/monotonic disagreement over two seconds or a gap over twice the polling interval plus two seconds starts grace. A large forward correction can expire evidence. The daemon evaluates one scan after a gap and skips missed polls. It never simulates intervening samples.

## Reading status and protecting history

- `running` probes the OS lock on `leases/active.lock`. The file can remain after the process exits. A competing daemon exits with `daemon_already_running`.
- `observed` shows the last committed scan **as of its timestamp**. The status reader checks current consent, profile and approved revisions, replays stored evidence and verifies the resulting activations. It never scans the mirrors. Note edits become visible after the next successful scan.
- `unobserved` means no scan has committed. `needs_scan` withholds the cached result after a policy or approval change or when evidence has reached its deadline. Invalid authority, unknown database versions and inconsistent state return errors.
- `selected` on evidence means the gate used that measurement for its card and timestamp. Candidate reasons explain what happened next. `proposed` means the candidate passed the observation gate. With no feedback or grant, an eligible pairing can appear again as it decays.

[SQLite](../../crates/reverie-cli/src/observer/schema.sql) stores current evidence, activations, private identities and bounded summaries. Each successful poll replaces the current snapshot and prunes history in [one transaction](../../crates/reverie-cli/src/observer/store.rs). Policy and approval revisions are checked again before writing. Protect the home and use a local filesystem. The database is unencrypted and its fingerprints, scores and approved IDs are sensitive. Raw notes, locations, URLs, aliases and card bodies are excluded.

Deletion removes support on the next scan. To avoid counting reappearing copies as fresh, the database can retain a deleted fragment’s identity until its original deadline. It holds at most `memory.max_fragments` current identities plus as many absent ones. If more absent identities need protection, the observer conservatively suppresses unknown fragments until the discarded identities would have expired. The `suppressed` counter reports this. Changing the root list clears absent identities. A continuously present expired fragment keeps only a digest to prevent reactivation. It is dropped when the fragment disappears.

The [recurrence experiment](../developer/RECURRENCE.md) shows why timing matters. After deletion, an absent scan at the original deadline can discard the record. If the next scan instead sees the fragment back, the expired record can still retire it in place. Under high churn, suppression can also hide an unrelated new fragment. A first-seen timestamp records what the observer can establish from its retained history.

By default, pruning runs on successful scans. A stopped daemon leaves the last database on disk. [Optional maintenance](MAINTENANCE.md) can prune independently and supports irreversible withdrawal for disposable studies. The following configuration changes apply to homes without a pinned maintenance agreement. To clear current evidence and private identities, set `roots = []`, remove any `[external]`, `[somatic]` and `[somatic.emergency]` tables and run one successful scan. Bounded, anonymous decision summaries expire independently. Remove any `[experiment]` table and complete a scan to clear [experiment records and judgments](../developer/EXPERIMENT.md#storage-and-withdrawal). SQLite can retain allocated free pages.

## Verification and cost

Run the [process and database tests](../../crates/reverie-cli/tests/observation.rs) and [controlled-clock tests](../../crates/reverie-core/src/projection/tests.rs) with

```sh
cargo test --locked -p reverie-cli --test observation
cargo test --locked -p reverie-core history_tests
```

For each successful poll, stderr reports elapsed microseconds and peak Rust heap growth from authority loading through commit. This excludes process startup, initial lock acquisition, output rendering and SQLite’s native allocations. JSON on stdout excludes variable costs.

These measurements used a release build with Rust 1.100.1 on Ubuntu 24.04, Linux x86-64 under WSL2, AMD Ryzen AI 9 HX 370. Each row used a separate temporary home, default limits, seed 42 and 21 repeated `daemon --once --json` processes after warmup. The two-file case used one paragraph per file. The 128-file case used 16 paragraphs per file. Each paragraph was `[[somatic/change]] example i-j` with distinct file and paragraph numbers. Warmup was one run for the smaller cases and 16 runs to admit all 2,048 origins for the larger one.

| Files | Traces | Median poll | Maximum Rust heap growth | Final database size |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 0 | 13.434 ms | 21,233 B | 57,344 B |
| 2 | 2 | 11.253 ms | 23,374 B | 57,344 B |
| 128 | 2,048 | 32.406 ms | 1,329,244 B | 462,848 B |

Filesystem latency varies. These are local synthetic observations. They establish neither a runtime budget nor real-world usefulness. Native macOS and Windows runs remain to be verified in [CI](../../.github/workflows/ci.yml).
