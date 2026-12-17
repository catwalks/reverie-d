# Observation recovery and health

[Documentation](README.md) · [Roadmap](../developer/ROADMAP.md) · [Observation](OBSERVATION.md) · [Delivery](DELIVERY.md)

M8a defines which daemon starts are allowed. M8b adds bounded retries inside a running observation worker and keeps track of interrupted polls across process restarts. All examples here run from a terminal. M8c adds an optional [login service](SERVICE.md) for native macOS, Windows and Linux, including an already running WSL2 distribution. Arming alone never registers a service.

## Try it offline

From the repository root in a POSIX shell, use a fresh disposable home.

```sh
cargo build --locked --release
export REVERIE_HOME="$(mktemp -d)"
bin=./target/release/reverie
"$bin" init --seed 42
"$bin" health --json
printf '\n[recovery]\nmode = "resume"\n' >> "$REVERIE_HOME/consent.toml"
"$bin" lifecycle arm
"$bin" daemon --recover --once
"$bin" lifecycle stop
"$bin" health --json
"$bin" lifecycle arm
"$bin" daemon --recover --once
```

Expect an idle manual home, a first observation, a persistent stop and a restart under grace. No memory roots are authorized in this example.

## Owner controls

Use one optional `[recovery]` table in `consent.toml`. Keep the home private and on a local filesystem. Changing this table never grants access to an input.

| Mode | Allowed starts |
| --- | --- |
| `manual` (default, including existing homes) | Explicit `reverie daemon` only. `--recover` refuses to run. |
| `resume` | After arming, both explicit and recovery starts can observe. |
| `bounded` | After arming, both starts must pass the same window and poll checks. |

For example, a one-hour window beginning at 00:00 UTC on January 1, 2030 with at most 60 committed polls uses

```toml
[recovery]
mode = "bounded"
start_at = 1893456000
end_at = 1893459600
max_polls = 60
```

Only bounded mode accepts these three required integers. Times are nonnegative Unix seconds. The start is inclusive and the end is exclusive. The poll limit must be positive. It counts committed observations in both `resume` and `bounded` modes since enrollment, independently of the [experiment history limit](../developer/EXPERIMENT.md). Neither re-arming nor a period in manual mode resets this count. Use a fresh home for a new independent study.

You can arm a future window in advance. Starting early returns `before_window`. The worker exits when it exhausts its slots or reaches the deadline. Failed and missed polls consume no slots. There is no catch-up burst or extension. Bounded runs block if the wall clock moves behind a recorded arming or commit time. Absolute deadlines still depend on a trustworthy host clock.

- **Arm** with `reverie lifecycle arm` while the daemon is down. Review the home, policy, profile and approved cards first. Arming records that authority without scanning notes, feeds or sensors. A changed configuration needs a new explicit arm. A temporary `PAUSED` still suppresses proposals while observation continues. To return to manual operation, remove the table or set `mode = "manual"` and arm again.
- **Start** with `reverie daemon` or exercise a supervisor start with `reverie daemon --recover`. Either accepts `--once` and `--json`. The daemon acquires the same exclusive home lock. An automatic start cannot enter delivery, wrap an interactive writer or run a harness. A surviving writer must be [reconciled](DELIVERY.md#controls) before arming recovery.
- **Stop** with `reverie lifecycle stop`. This persists an independent stop request, even with invalid consent or an unreadable database. A sleeping worker checks at least once per second while scheduled. A poll already reading inputs may finish reading. The final commit and stop are serialized. Check health for lock release before changing the home. A stop never kills another process, cancels a granted writer, erases data or confirms an outcome.
- **Restart after a stop** by checking the policy and running `reverie lifecycle arm` again. This clears the CLI's stop request without starting a worker. Ctrl+C or process death releases the lock without requesting a durable stop. [Pause and resume](DELIVERY.md#controls) govern spark delivery separately. A stop leaves explicit previews, status, private reviews and reconciliation data available within their own retention and withdrawal limits.

## Retries and repair

A continuous recovery worker waits and retries automatically, whether started by `reverie daemon --recover` or the login service. A foreground start without that flag and any `--once` invocation return on the first error. All starts of a managed home respect the same retry limits. An existing manual home keeps its original behavior. No retry can launch an agent or resolve a writer.

The initial experimental limit is **four consecutive failed attempts**. Wait 1 second after the first, 2 after the second and 4 after the third. A successful commit clears the streak. A replacement worker inherits any remaining delay and failure count. Starting during a delay cannot spend another attempt. The worker keeps the daemon lock during waits and checks for a stop and the exclusive end of the study. Each retry revalidates authority, the original home, the database binding and the remaining poll budget. Failed attempts leave the last committed evidence and judgments in place.

| Diagnostic | Operator action |
| --- | --- |
| `input_unavailable` | Restore the approved directory or feed at its original location. An absent source aborts the poll. An accessible, empty mirror is valid input. |
| `storage_busy`, `storage_unavailable` | Resolve contention or restore the original local volume. Recovery never creates a replacement for an enrolled database. |
| `interrupted` | The previous worker disappeared during an attempt. Start the recovery worker again when permitted. |
| `invalid_input` | Check the approved mirror, file types, limits and feed syntax. Publish corrected content atomically. |
| `storage_full` | Free space outside the home. Preserve the database and its rollback journal. |
| `invalid_state`, `corrupt_state`, `unsupported_state_schema`, `invalid_lifecycle_control` | Keep the worker down. Verify the original home, binding, database and compatible binary. Preserve damaged files for offline recovery. |
| `clock_rollback` | Check the host clock. A retry cannot start before the failure time. |
| `authority_changed`, `writer_unresolved` | Review permissions or follow [writer reconciliation](DELIVERY.md#controls). No automatic retry is allowed. |

The first three rows are transient. Invalid input, a full SQLite database and invalid state during a scan require attention immediately. If health reports `repair_required` or `retry_exhausted`, correct the cause, review the policy, then run `reverie lifecycle arm` while idle. Arming checks SQLite with `quick_check`, validates the stored history and binding, and resets the failure count. It also approves the current configuration and clears a CLI stop. It cannot reconstruct damaged data, test a source without reading it or replenish the observation budget. Use `reverie daemon --recover --once` to verify a repair only when a real poll is authorized. A successful check consumes one slot.

An unavailable home or a filesystem that cannot persist the attempt record stops the worker. In that case the diagnostic may only reach stderr. The retry limit covers unsuccessful observation attempts. The [login supervisor](SERVICE.md#how-recovery-works) separately limits relaunches after unexpected worker exits, including crashes between polls. A foreground worker needs a manual restart.

## Gaps and clock changes

The worker compares elapsed monotonic time with the wall clock during normal waits. A backward step or disagreement over two seconds ends that wait for one fresh evaluation. The [observation clock](OBSERVATION.md#evidence-and-time) preserves evidence ages, applies resume grace and interrupts continuous RAM evidence on a discontinuity. After a failed poll the next successful sample starts under restart grace and cannot complete a sensor run from before the failure. Time spent retrying counts against the original window. Missed intervals never produce synthetic polls.

## Durable state and compatibility

The first managed arm creates or upgrades `state.db`. A single recovery row holds the approved configuration fingerprint, cumulative count and latest recorded wall time. The [observer](../../crates/reverie-cli/src/observer/store.rs) updates the counter in the same SQLite transaction as the poll, including any paired study results. History pruning cannot refund a slot. Keep normal daemon output private even when using `--recover`.

The private `recovery.id` binds the local path to the database salt. A missing database, a mismatched copy or a missing binding blocks recovery. Preserve these files together. If arming was interrupted after the database commit but before creating the binding, verify the original home and run `lifecycle arm` again. The binding cannot reliably detect restoration of an older backup of the same database.

Before accessing sources, a managed worker atomically replaces the binding with a record containing the same identity, the previous committed count and the attempt number and time. The record is limited to 512 bytes and uses one reserved temporary file, `.recovery.id.pending`. A crash with an unchanged count leaves an interrupted attempt. An increase of one proves the transaction committed, even if the worker died before clearing the record or printing a report. A different count blocks recovery. If SQLite is inaccessible, a recorded storage outage can still survive independently. Keep both files private.

Enrollment sets bit `0x100` in SQLite's schema version while preserving the existing feature versions. Older binaries reject enrolled databases, including after a return to manual mode. Manual homes that have never enrolled retain their existing schema. An optional [maintenance upgrade](MAINTENANCE.md#upgrade-and-rollback) pins the policy in the binding and adds schema bit `0x200`. The independent `STOPPED` entry requires a lifecycle-aware binary. Any entry there blocks startup. Arming clears only a valid, single-link stop file created in the CLI format.

## Health

`reverie health` and `reverie health --json` inspect local operational metadata without creating files, scanning sources or replaying evidence. They validate the owner configuration and approved cards. Output excludes private paths, source text, identifiers, decisions, grants and judgments. Use [status](OBSERVATION.md#reading-status-and-protecting-history) for a private decision trace.

| State | Meaning |
| --- | --- |
| `running` | The daemon lock is held and no stale or blocked condition was detected. |
| `stale` | The lock is held but the last poll is older than twice the interval plus two seconds, or its wall time is in the future. |
| `stopped` | The daemon is idle or a durable stop is in effect. Check the lock separately during shutdown. |
| `blocked` | A local check failed, the window is closed, the poll budget is exhausted or the approved configuration needs attention. |

Inspect `state` and `reason` in the report. The command can successfully report a blocked home. `lock_held` reflects the daemon lock at inspection time. `stop_requested` takes precedence over other reasons. `last_poll_at` is the wall timestamp of the latest committed observation. `polls_remaining` applies to an armed bounded policy. Unavailable fields are null in JSON.

When available, `last_commit_at` gives the wall second recorded while saving the last successful managed decision. `last_timing` and `elapsed_s` describe the clock transition and logical gap leading to that observation. A rollback can make actual downtime unknowable. During a failure, `failure` includes only `kind`, `consecutive` and `at`. `retry_at` gives the next eligible Unix second if one remains inside the window. `retry_wait` blocks an early attempt. `retry_due` means an idle worker can be started again. Optional details are omitted when unavailable.

Health is a point-in-time diagnostic. It cannot certify that a later scan will succeed. For an upgraded home the optional `maintenance` and `delete_at` fields report [retention and disposal](MAINTENANCE.md#when-cleanup-runs) separately from the stop flag. Both M7b pilot rounds have ended. Leave their homes stopped.

## Verify

```sh
cargo test --locked -p reverie-core recovery
cargo test --locked -p reverie-cli --test recovery
cargo test --locked -p reverie-cli --bin reverie observer::lifecycle
```

The [process tests](../../crates/reverie-cli/tests/recovery.rs) use disposable homes and real subprocesses. They race a stop against a blocked start, change consent during a transaction, force a failed counter update and check that two competing observers cannot spend the same final slot. The [policy tests](../../crates/reverie-core/src/recovery.rs) supply exact times at the window and staleness boundaries.

The [fault injection tests](../../crates/reverie-cli/src/observer/lifecycle/tests.rs) terminate worker processes immediately before and after commit. They also constrain SQLite's page count to induce `SQLITE_FULL` without filling a host volume. The process suite temporarily moves a mirror and a database, holds a SQLite write lock, corrupts a feed, interrupts retries and verifies that repair preserves committed history. Fault injection exists only in the unit-test binary.
