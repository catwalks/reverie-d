# Observation maintenance and withdrawal

[Documentation](README.md) · [Recovery](RECOVERY.md) · [User services](SERVICE.md) · [Experiments](../developer/EXPERIMENT.md) · [Roadmap](../developer/ROADMAP.md)

M8d is an explicit migration for an already armed, observation-only home. Existing homes keep their current schema and behavior until the owner upgrades them. A home with a delivery coordinator or trial history is ineligible. Keep both M7b pilot rounds stopped and honor their disposal agreements.

**Use a separate home for each disposable study.** Adding a deletion deadline commits the entire observation history in that home to disposal, including records collected before the upgrade. Do not enroll a shared archive. The CLI never schedules removal of source directories, agent files or the home itself.

## Choose the agreement

| Owner action | Effect |
| --- | --- |
| `reverie lifecycle stop` | Stops collection durably. Retained history remains available within its existing limits. |
| `reverie lifecycle upgrade` | Pins the armed configuration and enables pruning without a successful scan. This form supports rollback. |
| `reverie lifecycle upgrade --delete-at UNIX_SECONDS` | Also marks the observation history disposable. Requires a bounded policy and an opted-in experiment. The fixed deletion time must be in the future and at or after the exclusive end of collection. |
| `reverie lifecycle cleanup` | Applies due retention or finishes a pending withdrawal. Safe to repeat. It never reads observation sources, requests a grant or consumes a poll. |
| `reverie lifecycle withdraw` | Immediately closes a disposable study and attempts to clear it. This is permanent. |
| `reverie lifecycle rollback` | Returns an upgraded home without a deletion agreement to the M8a–c recovery schema. |

Choose the upgrade form once. The CLI refuses to change a pinned deadline or approve a different configuration by re-arming. A non-disposable home can roll back before adopting a new agreement. Use a fresh home for another disposable study.

## Try a disposable study offline

The following POSIX example uses the repository root, a temporary home, seed 42 and no external inputs. It leaves one minute for collection and a further minute for private review. It then demonstrates early withdrawal. No service is installed.

```sh
cargo build --locked --release
export REVERIE_HOME="$(mktemp -d)"
bin=./target/release/reverie
"$bin" init --seed 42
start=$(date +%s)
end=$((start + 60))
delete=$((end + 60))
cat >> "$REVERIE_HOME/consent.toml" <<EOF

[recovery]
mode = "bounded"
start_at = $start
end_at = $end
max_polls = 1

[experiment]
retention_s = 600
max_polls = 10
review_every = 1
EOF
"$bin" lifecycle arm
"$bin" lifecycle upgrade --delete-at "$delete"
"$bin" daemon --recover --once
"$bin" health --json
"$bin" lifecycle withdraw
"$bin" lifecycle cleanup
"$bin" health --json
```

Expect one poll, zero remaining slots, then `cleared=true` and zero further rows removed on repeat cleanup. A stopped, exhausted or expired collection needs no additional poll to finish deletion. Review and export never extend either window.

## When cleanup runs

The [login service](SERVICE.md) checks for overdue work on return. After collection finishes or stops, the supervisor can report `maintaining`. It waits for pending expirations without holding the observer lock or starting another worker. This phase can survive a collection stop, a spent poll limit and invalid consent. Disable or remove the service to end that background work. Removal preserves the agreement and does not delete study data.

A running foreground observer also checks retention during waits. Once it exits, a foreground-only home has no scheduler. When the host, session or storage is unavailable, deletion can be late. Run `reverie lifecycle cleanup` on return or let the enabled service handle it. Daemon startup, arming and service installation check pending cleanup before admitting observation. An inaccessible, incompatible or mismatched database cannot be replaced to satisfy the check.

The deadline uses host Unix time and takes effect at equality. Health is read-only. For upgraded homes, inspect `maintenance` and, where applicable, `delete_at` in `reverie health --json`, even when `stop_requested` is true.

- `active` means the maintenance agreement is in force.
- `cleanup_due` means the deadline or withdrawal blocks access and erasure has yet to be confirmed.
- `cleared` confirms the terminal SQLite transaction. The home cannot be re-armed.

Withdrawal persists a binding-specific `WITHDRAWN` veto under the same lock used for poll commits before attempting erasure. An in-flight read may finish. A later commit cannot pass the veto. If cleanup fails, restore access to the original database and retry cleanup. Keep the binding and veto in place. Changed consent or a missed review cannot cancel the request.

## What is retained

At upgrade, the reviewed age and count limits also apply to earlier rows. A shorter existing expiry stays in force. Upgrading after removing experiment consent clears the old experiment rows. Ordinary maintenance removes expired experiment polls with their judgments, decisions, evidence and sensor readings. It invalidates stale activations and keeps minimal replay information such as continuously present fragment digests and the last observation clock. Expiry cannot make an old note new again or return a poll slot.

Terminal cleanup clears the local observation tables, including memory and feed identities, activations, decisions, readings, paired results and answers. It retains the empty schema, database identity, monotonic counters, policy fingerprint, recovery controls and a completion record. The owner configuration, cards, approved mirrors, unrelated files and native registration stay in place. Remove the service separately when it is no longer needed.

This is logical deletion in SQLite with secure deletion enabled. The file can retain allocated pages. The tool creates no independent backup database. User-created backups, filesystem snapshots, terminal output and exported reports remain the owner's responsibility. An older copy of the same home cannot reliably be distinguished from a full restoration. Never restore an expired study.

## Upgrade and rollback

Use a compatible binary at a stable path. Disable a registered service and wait for the observer to exit before switching binaries. Review health and the existing armed policy. Upgrading does not arm, clear a stop, reset retry state, migrate a writer or grant new inputs. Resume a service with an explicit install after verification.

The [migration](../../crates/reverie-cli/src/observer/lifecycle/maintenance.rs) checks the home identity, application and feature versions, recovery ledger and SQLite integrity. It adds a maintenance row and schema bit `0x200` alongside the existing recovery bit `0x100`. The binding records the approved policy and deadline before the database transaction commits. The database stores a matching digest. Previous binaries reject the new binding and schema.

An interrupted transition can leave `incomplete_migration`. Repeat the exact upgrade command, including the same deadline, or repeat an interrupted rollback with the new binary. The CLI blocks ordinary starts until both sides agree. Never clear the schema flags or edit `recovery.id` by hand.

Rollback prunes due rows and removes only the maintenance extension in place. It preserves current judgments, counters, recovery attempts and stop requests. SQLite transaction recovery handles interruption without restoring a stale copy of the data. A disposable agreement permanently forbids downgrade, including after cleanup.

## Verify

```sh
cargo test --locked -p reverie-cli --test maintenance
cargo test --locked -p reverie-cli --bin reverie observer::lifecycle
```

The [process tests](../../crates/reverie-cli/tests/maintenance.rs) exercise missing storage, withdrawal, stale policy, deadline enforcement, replay and protected inputs. [Fault injection](../../crates/reverie-cli/src/observer/lifecycle/tests.rs) exits immediately before and after migration, rollback and cleanup commits.

The following opt-in test temporarily registers a real job under the current login. It uses a synthetic home with a one-poll limit and a 12-second deletion deadline.

```sh
cargo test --locked -p reverie-cli --test service native_cleanup_after_last_poll -- --ignored
```

With seed 42, the WSL2 Ubuntu 24.04 user manager and a native Windows x86-64 Task Scheduler run both cleared a one-poll study despite a persistent stop and invalidated consent. The Windows smoke check used an 18-second deadline. Both jobs were removed. An M8c → M8d → M8c executable check on WSL2 preserved three committed polls and rejected old-binary observation during the upgrade. See [M8e qualification](../developer/QUALIFICATION.md) for subsequent lifecycle checks and open platform tests.
