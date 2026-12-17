# Observation as a user service

[Documentation](README.md) · [Roadmap](../developer/ROADMAP.md) · [Recovery and health](RECOVERY.md) · [Observation](OBSERVATION.md)

M8c adds an experimental login service for one local observation home. It can start an armed observer immediately and at subsequent logins. Installation is a separate owner action. `init`, `lifecycle arm`, manual observation and upgrades never register a job. The service has no delivery, harness, writer, notification or machine wake permission. Both [M7b pilot rounds](../developer/ROADMAP.md#revised-m7-experiments) have stopped. Do not register or restart their observers.

## Install and check

Use a private, local `REVERIE_HOME`, a stable absolute path to a trusted executable and the same OS account throughout. The examples assume that executable is on PATH as `reverie`. Avoid installing from a build directory that another build or cleanup could replace. Keep the binary, account and home in place until removal.

1. Initialize the home if needed. Review the approved inputs, cards, profile and [recovery policy](RECOVERY.md#owner-controls). Choose `resume` or `bounded` in `consent.toml`. Manual homes cannot install a service.
2. With the observer idle, arm the reviewed configuration. Arming also clears a CLI stop and resets poll failures. Skip this step for an already armed, healthy home.
3. Install the service and check both the manager and the worker. Installation can consume the first authorized poll immediately.

```sh
reverie lifecycle arm
reverie service install
reverie service status --json
reverie health --json
```

A successful install reports `service_start_requested`. Startup is asynchronous. A future bounded window reports `waiting` until its inclusive start. Waiting holds the supervisor lock, leaves the daemon lock free and reads no observation sources. The usual deadline, poll limit, persistent stop, writer check, database binding and [poll retry budget](RECOVERY.md#retries-and-repair) apply to every worker. A new service approval is needed if the armed configuration or enrollment changes.

### Read status

`reverie service status` and its JSON form omit paths, names of native jobs, tickets and observations. For example, a running Windows registration can report

```json
{"manager":"task_scheduler","registered":true,"enabled":true,"native":"enabled","supervisor_running":true,"last_state":"observing","crashes":0}
```

- `registered` means the local installation receipt exists. `enabled` is the local permission to start. A durable `lifecycle stop` independently vetoes observation.
- `native` describes the manager registration or LaunchAgent file. It can be `enabled`, `disabled`, `missing`, `unavailable` or `conflict`. Restore the original user session and configuration directory after a manager failure. Inspect conflicts locally. The CLI refuses to overwrite a different definition.
- `supervisor_running` checks the live lock. `last_state` is the most recently saved state, or null before installation. A dead supervisor can leave `observing`, `waiting` or `backoff` behind. `ready` means a start has yet to record progress. `stopped`, `finished`, `blocked` and `exhausted` describe terminal outcomes.
- Use [`reverie health --json`](RECOVERY.md) for the actual observer lock, poll freshness, timing, stop, failure and remaining budget. A busy home can belong to a foreground observer. A blocked service never evicts it.

### Disable, restart or remove

```sh
reverie service disable
reverie service status
reverie service remove
```

Disable first revokes the service's local approval under the poll commit lock. A worker in a read can finish reading. It cannot commit after revocation. Disable waits up to eight seconds for the supervisor, then disables automatic starts. On `service_stopping` or a manager error, the veto stays in place. Check health, resolve the cause and retry. If necessary, `reverie lifecycle stop` blocks **all** daemon starts, including foreground ones, independently of service state.

Remove can be called directly. It also removes the native definition and local service metadata. Both commands work with broken consent or an unavailable database. Neither clears a stop, kills a foreground daemon, changes policy, deletes history or refunds polls. Empty lock files can remain in `leases/`. Keep the private receipt until removal succeeds.

To restart after review, wait for the supervisor and worker to exit. Repair and re-arm if needed, then run `reverie service install` again. An install while active refuses. Remove the old registration before changing the executable path.

## How recovery works

The manager starts a single supervisor with the registered home as its working directory. The supervisor launches the same executable as an observation-only recovery worker. It supplies the home explicitly, discards child streams and issues a fresh per-launch ticket. The worker uses the existing daemon lock, checks the live supervisor and ticket, and revalidates the approval before source access and commit. Loss of the supervisor invalidates the worker. The next login or explicit install can start a new supervisor.

An unexpected worker exit, including a crash between polls, spends one of **four losses per installation**. The supervisor waits 1, 2 and 4 seconds before replacements. Counts and delays survive logins. A fourth loss leaves `exhausted` until an explicit reinstall. This conservative experimental limit accumulates across successful polls. It is separate from the failed-poll count, which a successful commit clears. Ordinary refusals, stops and completed windows do not trigger a crash retry. Each replacement reacquires the original home lock and resumes from committed history under grace.

The private `service.json` holds the random job identifier, exact paths and approval fingerprint. `service-run.json` holds the latest ticket, state and crash count. Both use reserved atomic replacement files. They contain no observation history. The OS registration necessarily exposes paths to the local manager. Treat the owner account and its configuration as trusted. Do not edit, copy or move an installation to another home.

## Platform behavior

| Host | Registration and availability |
| --- | --- |
| Native macOS | A [LaunchAgent](https://developer.apple.com/library/archive/documentation/MacOSX/Conceptual/BPSystemStartup/Chapters/CreatingLaunchdJobs.html) in `~/Library/LaunchAgents` uses the owner's GUI login, `RunAtLoad` and no keep-alive. Disable unloads the job and marks its plist disabled. A GUI session is required for changes. |
| Native Windows | Windows PowerShell invokes Task Scheduler with a current-user [logon trigger](https://learn.microsoft.com/en-us/windows/win32/taskschd/logontrigger) and an [interactive token](https://learn.microsoft.com/en-us/windows/win32/taskschd/taskfolder-registertaskdefinition) at limited privilege. No password is stored. Paths containing `%` or `$(` are rejected to avoid expansion. |
| Linux | A [systemd user unit](https://www.freedesktop.org/software/systemd/man/latest/systemd.service.html) in the user's systemd configuration directory uses `default.target` and `Restart=no`. Startup requires a visible login session and [lingering](https://www.freedesktop.org/software/systemd/man/latest/loginctl.html) off. The CLI never changes login settings. |
| WSL2 | The Linux binary uses that same unit and reports `systemd_user_wsl`. An external Windows session or process such as an open `wsl.exe` shell must keep the distribution available. [Systemd services alone do not keep WSL running](https://devblogs.microsoft.com/commandline/systemd-support-is-now-available-in-wsl/). No Windows task starts or keeps the distribution alive. |

Use one manager per home. For an [upgraded observation home](MAINTENANCE.md), the supervisor can enter `maintaining` after observation stops. It can prune expired rows and clear a disposable study at the agreed deadline. Disable or removal ends this background work. Login-independent operation and unattended qualification remain future work.

## Verify

Default tests use synthetic homes without registering a service.

```sh
cargo test --locked -p reverie-cli --bin reverie observer::service
cargo test --locked -p reverie-cli --test service
```

The [supervisor test](../../crates/reverie-cli/src/observer/service/supervisor/tests.rs) interrupts four sleeping workers after their commits, checks the persisted limit, loses a supervisor, changes approval and stops a future window. The [CLI tests](../../crates/reverie-cli/tests/service.rs) cover status privacy and refusal paths. The following **opt-in test temporarily changes the real user manager**. Run it in a test login with a disposable home. It registers a unique job, checks observation and restart, then removes it.

```sh
cargo test --locked -p reverie-cli --test service native_login_manager -- --ignored
```

M8c smoke checks used seed 42, empty input roots and resume mode in temporary homes. A native Windows x86-64 executable and Ubuntu 24.04 under WSL2 with a running user manager both observed, disabled, restarted, honored a durable stop and removed the job. The macOS x86-64 adapter was cross-checked with Clippy and the generated plist parsed offline. See [M8e qualification](../developer/QUALIFICATION.md) for later boot, session and interruption tests and the limits of this evidence.
