# Observation service qualification

[Documentation](README.md) · [Roadmap](ROADMAP.md) · [User services](../user/SERVICE.md) · [Recovery](../user/RECOVERY.md) · [Maintenance](../user/MAINTENANCE.md)

M8e tests observation in the owner's login session. **No platform has completed unattended qualification.** Native macOS and Windows are the primary targets. Linux and WSL2 use the same user unit, with separate availability checks for WSL2. Login-independent operation, launching an agent, notifications and machine wake remain outside this test. Use disposable test homes for qualification. Further qualification is deferred. The [M7 replay](REPLAY.md) does not exercise host reliability.

## Verify

The default workspace suite never installs an OS job. Run the [accelerated week](../../crates/reverie-cli/src/observer/lifecycle/tests.rs) and the [measurement checks](../../crates/reverie-cli/examples/qualify.rs) separately with

```sh
cargo test --locked -p reverie-cli --bin reverie a_week_of_hourly_readings
cargo test --locked -p reverie-cli --example qualify
```

The week test runs 168 real poll transactions in a separate process. A test-only clock supplies the wall time for permissions, maintenance, readings and commits. The test inserts eight missed hours after poll 12 and starts a fresh session every 24 polls. The unchanged fragment expires after one day and retains only its digest. At exhaustion the ledger still records 168 commits, with 24 decisions and 16 experiment polls left. Returning an hour after the deletion deadline clears observation data and preserves the debit. This exercises logical time. It cannot measure leaks, OS scheduling or battery use over a week.

### Measure a real service

**Use a disposable login with a working native manager.** The following commands temporarily register a real job and deliberately interrupt its worker. Use a trusted local build and an executable private temporary directory. Build the CLI and the example together. In PowerShell append `.exe` to the example path.

```sh
cargo build --locked --release -p reverie-cli --bin reverie --example qualify
./target/release/examples/qualify --service --seconds 45 --interval 60 --interrupt
./target/release/examples/qualify --service --seconds 360 --interval 1 --interrupt
```

The required `--service` flag authorizes registration. The driver creates its own home and executable copy. It ignores an inherited `REVERIE_HOME` for every CLI call. Use `--seconds 86400 --interval 60` for a proposed day-long check while continuously logged in. Omit `--interrupt` to measure without forcing a crash. The example accepts 1–604800 seconds and intervals of 1–1800 seconds. The defaults are 300 seconds and a one-second interval.

- Seed 42, simple decay, one Markdown file, two static fragments on separate approved cards, no external or physical sources. Each poll records a paired experiment. Decisions and experiment history are each limited to 32 rows with one-day retention.
- The bounded window and deletion agreement end 180 seconds after the requested duration measured from setup. The independent budget is `floor(seconds / interval) + 120`. No delivery policy is enabled.
- After the first commit, the driver samples the supervisor and worker once per second. CPU is the change in summed process CPU milliseconds divided by elapsed monotonic milliseconds, expressed as a percentage of one core. Resident bytes sum both processes, using working sets on Windows. Shared pages can count twice. Manager, driver and CLI probe costs are excluded. Peaks are sampled. Database bytes are logical `state.db` length, excluding journals, filesystem overhead, binaries and logs.
- The longest observed interval without a count advance includes the first and final partial intervals. It measures sampling gaps, so it can differ from the underlying commit spacing. A regressing count, process loss during measurement or a gap exceeding the [stale threshold](../user/RECOVERY.md#health) fails the run.
- After sampling, `--interrupt` checks the private executable path and parent-child relationship again. At short intervals it waits for another commit before interrupting the child. The elapsed time runs from the kill request to seeing the next commit, checked every 25 ms. It includes supervisor backoff. The driver checks one new debit, a changed worker under the original supervisor, one charged crash, restart grace and no new origins. Expired evidence can leave no candidate during grace.
- The driver disables the job, checks both locks, SQLite integrity, history limits and identities, withdraws the study and removes the registration. The final count can include commits after sampling. Success prints `qualification_passed` on stdout. The last stderr line is the measurement JSON. Keep the preceding private directory diagnostic local.

If the driver is interrupted, keep the directory named on stderr until removal succeeds. Set `REVERIE_HOME` to its `synthetic` subdirectory and run `./observer-lab service remove` from the printed directory. On Windows its name is `observer-lab.exe`. Check `service status --json` for `registered=false` before deleting the disposable directory. A deadline limits collection and study retention. It does not unregister a native job.

## Host transitions

Run these separately from the timed driver. Use a disposable machine or VM for power transitions. A second WSL distribution can share host state with the first. During this test its start and termination temporarily disrupted Windows executable launching from the existing distribution. Use a dedicated Windows test host for future WSL termination runs.

1. Use a stable local release executable in a fresh login. Set `REVERIE_HOME` to a new private directory that will survive a reboot. Run `reverie init --seed 42`. Leave input roots empty. Keep the default 60-second interval. Append this table to `consent.toml`, substituting a near-term exclusive Unix end before arming.

   ```toml
   [recovery]
   mode = "bounded"
   start_at = 1
   end_at = 2000000000
   max_polls = 50
   ```
2. Run `reverie lifecycle arm`, `reverie lifecycle upgrade` and `reverie service install`. Record `reverie service status --json` and `reverie health --json` after the first commit and immediately before each transition. Identify the job only from the private installation receipt. Keep its paths, ticket and job identifier out of reports.
3. Log out completely. From another account verify the absence of an owner session and both test processes after the manager exits. Repeat after a cold boot before the first owner login. On WSL2 close only the test distribution or terminate that exact disposable instance and confirm it is absent. Record which Windows process opens and keeps it alive.
4. Log in again without reinstalling. Restore the same home variable for inspection. Within one interval check one supervisor, one observer lock and a single new commit. Expect `last_timing=restart` after a long gap. For a short interruption inspect any [clock skew](#clock-skew). Compare remaining polls against the last count before loss. A long gap must spend only one slot at restart. Never count the first successful health probe as the exact time of recovery.
5. Repeat with a durable `lifecycle stop`. Expect the same remaining count, no observer lock and a persistent stop. An upgraded supervisor can still be `maintaining`. Exercise the [overdue deadline](../user/MAINTENANCE.md#verify) separately in a disposable study.
6. On an active service test real sleep and hibernation across several intervals. Record elapsed wall time, the next poll and the remaining count. Expect one fresh evaluation, preserved ages, grace and no catch-up burst. A process pause alone cannot demonstrate power-state behavior.
7. Run `reverie service disable`, `reverie service remove` and confirm removal before disposing of the account. Record OS version, architecture, manager, build, duration and failures. Keep open any check that could not be observed.

## Results

Local runs on 2026-12-15 used the M8d observer (`e8a43f9`), stable Rust 1.100.1 release builds, x86-64 and the synthetic fixtures above. Windows build 10.0.26300 and WSL 2.6.3 shared an AMD Ryzen AI 9 HX 370. The WSL2 measurement guest ran Ubuntu 24.04.3, kernel 6.6.87.2, systemd 255, with 16 logical processors. The Linux VM ran Ubuntu 24.04.5, kernel 6.8.0-155, systemd 255, two emulated CPUs and 1536 MiB RAM under QEMU TCG without a network adapter. Guest times and CPU costs reflect emulation. Builds, other tests and VM activity overlapped. Treat these numbers as individual observations. No production resource limits have been set.

### Transitions

| Platform | Observed | Still open |
| --- | --- | --- |
| Native macOS | Cross-target Clippy and offline plist checks only. | LaunchAgent in a live GUI session, resources, interruption and all host transitions. |
| Native Windows | Task Scheduler installed a limited user job. Stopping that task released the lock with 49 polls left. Running the existing task again produced one restart after a 9 s gap, leaving 48. After a persistent stop another activation only maintained the study. | Actual sign-out, boot without login, logon trigger, power transitions and long run. |
| Linux guest | With lingering off a witness saw no owner session or owner processes after logout. On owner login one restart spent one poll after 68 s. After syncing the disk and abruptly ending the VM, a cold boot on the same disk again left the observer absent before owner login. One restart after 330 s left 47 of 50 polls. Stop survived another login. | Physical sleep and hibernation, longer observation and hardware resource checks. |
| WSL2 | An isolated Ubuntu 24.04.5 distribution with a live `wsl.exe` client disappeared from the running list on termination. Reopening it produced one restart after a 20 s gap, leaving 48 of 50 polls. A durable stop survived a second termination and reopening. In a separate one-second test a 7 s worker pause produced `stale`, then exactly one `resume` commit under grace. | Windows reboot and login availability, physical sleep and a long run. |

The transition tests used seed 42, empty roots and the bounded configuration above. The pause test used the two-fragment input. The test distribution was unregistered. After restoring the shared [Windows executable registration](https://wsl.dev/technical-documentation/interop/), both `wsl.exe` and PowerShell launched successfully from the original session. The Windows task and Linux registrations were removed. No host reboot, host logout or shutdown of the existing WSL distribution was required.

### Measurements

“Polls” shows the ledger at the first and last sample, before interruption. “Recovery” measures the next commit after worker interruption. Memory shows start / sampled peak / end in MiB. The database started at 48 KiB before observation and 84 KiB at the first sample.

| Manager | Sample / interval (s) | Polls | CPU ms (% core) | Memory (MiB) | End DB (KiB) | Recovery (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Task Scheduler | 45.183 / 60 | 1 → 1 | 63 (0.14%) | 22.58 / 22.58 / 22.48 | 84 | 1713 |
| Task Scheduler | 360.354 / 1 | 1 → 340 | 17515 (4.86%) | 22.59 / 23.50 / 22.42 | 144 | 1793 |
| Task Scheduler | 360.246 / 1 | 1 → 341 | 11766 (3.27%) | 22.58 / 23.34 / 22.88 | 144 | 1820 |
| Linux VM | 45.525 / 60 | 1 → 1 | 130 (0.29%) | 17.98 / 17.98 / 17.98 | 84 | 1916 |
| Linux VM | 75.842 / 5 | 1 → 15 | 1930 (2.54%) | 18.01 / 18.19 / 18.19 | 108 | 1476 |
| WSL2 | 45.034 / 60 | 1 → 1 | 0 (below resolution) | 18.00 / 18.00 / 18.00 | 84 | 1044 |
| WSL2 | 75.054 / 1 | 1 → 74 | 500 (0.67%) | 17.75 / 17.88 / 17.88 | 144 | 1048 |
| WSL2 | 100.078 / 1 | 1 → 98 | 550 (0.55%) | 18.00 / 18.12 / 18.12 | 144 | no interruption |
| WSL2 | 360.272 / 1 | 1 → 349 | 2280 (0.63%) | 17.88 / 18.00 / 18.00 | 144 | 1020 |

All one-second runs in the table measured 140 KiB at the first sample with at least 64 commits. They ended at 144 KiB with both history tables capped at 32 rows. The worker waits from completion, so a one-second interval plus scan and commit time yields fewer than 360 new polls in six minutes. Short samples cannot establish a long-term memory or disk bound.

### Clock skew

Two earlier six-minute WSL2 runs failed the driver's restart assertion. The original driver required the literal timing label `restart`. It did not save the clock pair on failure, so the cause of those two results remains unconfirmed. The table includes only successful measurements.

A separate WSL2 run with the same two fragments and one-second interval reproduced a false rejection. After commit 125 the logical evidence time was two seconds ahead of wall time. The test interrupted the worker. At commit 126 wall time had advanced one second. The [observation clock](../../crates/reverie-core/src/projection/history.rs) correctly reported `rollback`, held evidence time fixed, applied another 30 seconds of grace and counted zero new origins. The bounded ledger spent one poll. The actual wall timestamp never went backward.

The driver now checks the whole clock against a new session computed from the previous committed clock and the fresh wall reading. It reports the classification in `recovery_timing`. A decreasing wall timestamp, rejuvenated evidence, missing grace, an extra debit or a proposal during grace still fails the check. The observer and its scoring rules are unchanged.
