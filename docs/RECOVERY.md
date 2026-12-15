# Observation recovery and health

[Roadmap](ROADMAP.md) · [Observation](OBSERVATION.md) · [Delivery](DELIVERY.md)

M8a defines which daemon starts are allowed. A person can exercise the recovery entry point from a terminal. No service, timer, retry loop or background agent is installed. Future user services will start in the owner's session. Native macOS and Windows come first. WSL2 will use the Linux service path once the host starts the distribution.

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

Only bounded mode accepts these three required integers. Times are nonnegative Unix seconds. The start is inclusive and the end is exclusive. The poll limit must be positive. It counts committed observations in both `resume` and `bounded` modes since enrollment, independently of the [experiment history limit](EXPERIMENT.md). Neither re-arming nor a period in manual mode resets this count. Use a fresh home for a new independent study.

You can arm a future window in advance. Starting early returns `before_window`. The worker exits when it exhausts its slots or reaches the deadline. Failed and missed polls consume no slots. There is no catch-up burst or extension. Bounded runs block if the wall clock moves behind a recorded arming or commit time. Absolute deadlines still depend on a trustworthy host clock.

- **Arm** with `reverie lifecycle arm` while the daemon is down. Review the home, policy, profile and approved cards first. Arming records that authority without scanning notes, feeds or sensors. A changed configuration needs a new explicit arm. A temporary `PAUSED` still suppresses proposals while observation continues. To return to manual operation, remove the table or set `mode = "manual"` and arm again.
- **Start** with `reverie daemon` or exercise a supervisor start with `reverie daemon --recover`. Either accepts `--once` and `--json`. The daemon acquires the same exclusive home lock. An automatic start cannot enter delivery, wrap an interactive writer or run a harness. A surviving writer must be [reconciled](DELIVERY.md#controls) before arming recovery.
- **Stop** with `reverie lifecycle stop`. This persists an independent stop request, even with invalid consent or an unreadable database. A sleeping worker checks at least once per second while scheduled. A poll already reading inputs may finish reading. The final commit and stop are serialized. Check health for lock release before changing the home. A stop never kills another process, cancels a granted writer, erases data or confirms an outcome.
- **Restart after a stop** by checking the policy and running `reverie lifecycle arm` again. This clears the CLI's stop request without starting a worker. Ctrl+C or process death releases the lock without requesting a durable stop. [Pause and resume](DELIVERY.md#controls) govern spark delivery separately. A stop leaves explicit previews, status, private reviews and reconciliation data available.

## Durable state and compatibility

The first managed arm creates or upgrades `state.db`. A single recovery row holds the approved configuration fingerprint, cumulative count and latest recorded wall time. The [observer](../crates/reverie-cli/src/observer/store.rs) updates the counter in the same SQLite transaction as the poll, including any paired study results. History pruning cannot refund a slot. Keep normal daemon output private even when using `--recover`.

The private `recovery.id` binds the local path to the database salt. A missing database, a mismatched copy or a missing binding blocks recovery. Preserve these files together. If arming was interrupted after the database commit but before creating the binding, verify the original home and run `lifecycle arm` again. The binding cannot detect restoration of an older backup of the same database.

Enrollment sets bit `0x100` in SQLite's schema version while preserving the existing feature versions. Older binaries reject enrolled databases, including after a return to manual mode. Manual homes that have never enrolled retain their existing schema. The independent `STOPPED` entry requires a lifecycle-aware binary. Any entry there blocks startup. Arming clears only a valid, single-link stop file created in the CLI format.

## Health

`reverie health` and `reverie health --json` inspect local operational metadata without creating files, scanning sources or replaying evidence. They validate the owner configuration and approved cards. Output excludes private paths, source text, identifiers, decisions, grants and judgments. Use [status](OBSERVATION.md#reading-status-and-protecting-history) for a private decision trace.

| State | Meaning |
| --- | --- |
| `running` | The daemon lock is held and no stale or blocked condition was detected. |
| `stale` | The lock is held but the last poll is older than twice the interval plus two seconds, or its wall time is in the future. |
| `stopped` | The daemon is idle or a durable stop is in effect. Check the lock separately during shutdown. |
| `blocked` | A local check failed, the window is closed, the poll budget is exhausted or the approved configuration needs attention. |

Inspect `state` and `reason` in the report. The command can successfully report a blocked home. `lock_held` reflects the daemon lock at inspection time. `stop_requested` takes precedence over other reasons. `last_poll_at` is the wall timestamp of the latest committed observation. `polls_remaining` applies to an armed bounded policy. Unavailable fields are null in JSON.

Health is a point-in-time diagnostic. It cannot certify that a later scan will succeed. M8b will add retry and persistent fault reporting. Automated retention cleanup and upgrade procedures belong to M8d. Keep the existing M7b one-launch homes on their agreed policy and binary.

## Verify

```sh
cargo test --locked -p reverie-core recovery
cargo test --locked -p reverie-cli --test recovery
```

The [process tests](../crates/reverie-cli/tests/recovery.rs) use disposable homes and real subprocesses. They race a stop against a blocked start, change consent during a transaction, force a failed counter update and check that two competing observers cannot spend the same final slot. The [policy tests](../crates/reverie-core/src/recovery.rs) supply exact times at the window and staleness boundaries.
