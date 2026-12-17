# Command reference

[Documentation](README.md) · [Install](INSTALL.md) · [Configuration](CONFIGURATION.md) · [Troubleshooting](TROUBLESHOOTING.md)

Use `reverie --help` to list commands, `reverie --version` to check the build and `reverie COMMAND --help` for exact arguments. For nested commands, try `reverie trial answer --help`. Replace uppercase placeholders with values. Square brackets in command syntax mark optional arguments.

## Simulate or preview

| Command | Effect |
| --- | --- |
| [`reverie sim`](../developer/SIMULATION.md) | Runs eight offline reference scenarios with synthetic inputs, simple decay and a fake consumer. Ignores the local home. |
| [`reverie init [--seed N]`](GETTING_STARTED.md#create-a-disposable-home) | Creates missing policy, profile, cards and approval files in the selected home. Preserves existing files. |
| [`reverie dry-run`](PROJECTION.md#1-what-a-dry-run-does) | Reads authorized Markdown once. Evaluates with empty history, no active writer and no budget spent. Leaves files unchanged. |

- Use `--trace` for a readable explanation or `--json` for a machine-readable report with `sim` and `dry-run`. Choose one. A quiet result is successful. In a quiet preview, `preview` is null and `decision` explains why.
- For `sim`, select a fixture with `--scenario resume` or compare estimators with `--model both`. The extra `sources`, `somatic` and `mixed` scenarios each require explicit selection. Use the default durations for a full comparison. `--days N` can shorten coverage.
- `sim` and `init` record `--seed N` (default 0). The current fixtures and profile use fixed parameters. The live observer uses decay.

## Replay the synthetic week

The [replay runner](../developer/REPLAY.md) ships in v0.0.2. It ignores `REVERIE_HOME`. Only `check` is portable. The remaining commands require Linux.

| Command | Effect |
| --- | --- |
| `reverie replay check [--mixed] [--trace]` | Compare paired observation, then exercise an independent memory-only consumer. `--mixed` adds the synthetic mixed consumer. `--trace` includes every poll. |
| `reverie replay describe` | Print build and fixture digests and execution limits. Add `--lexicon-128` for the [expanded setup brief](../developer/REPLAY.md#choosing-a-setup-brief) and optionally `--short-phrases` to request two or three words per alias. |
| `reverie replay describe --linked-memory` | Print the [controlled delivery](../developer/REPLAY.md#controlled-delivery-with-linked-memory) manifest for three explicitly linked observations. Memory only, with no pacing sleeps. |
| `reverie replay describe --sparks` | Print the [M9 manifest](../developer/REPLAY.md#agent-authored-sparks) for two typed observations and the contract tools. |
| `reverie replay rehearse --sparks [--stop-file PATH]` | Exercise the M9 authoring, delivery and inspection path with a fixed, isolated stand-in. |
| `reverie replay rehearse [--mixed] [--pace-seconds N] [--stop-file PATH]` | Run the built-in stand-in with immediate replay or a pacing target of 1–3,600 seconds. No provider contact. |
| `reverie replay verify --study DIR --approval SHA256` | Check unused [study approval](../developer/REPLAY.md#before-a-real-study) and pins without launching or connecting. |
| `reverie replay supervise --study DIR --approval SHA256` | **Real execution can incur charges.** Requires fresh authorization for one study. |
| `reverie replay inspect --study DIR` | Read stopped study accounting without reading the workspace. |
| `reverie replay reconcile --study DIR GENERATION --stopped` | Resolve an uncertain generation. Also supply `--release`, `--no-feedback` or `--outcome OUTCOME` and any required `--snooze SECONDS`. |
| `reverie replay dispose --study DIR --stopped` | [Delete the sealed run](../developer/REPLAY.md#stop-and-closeout) after checking all work has stopped and all grants are reconciled. |

## Observe and inspect

| Command | When to use it |
| --- | --- |
| [`reverie daemon --once`](OBSERVATION.md#try-it) | Commit one poll and exit. Each invocation starts a new grace period. A committed poll counts toward any configured poll limit. |
| [`reverie daemon`](OBSERVATION.md) | Scan now and keep polling in the foreground. Only continuous operation serves local writer clients when delivery is enabled. |
| [`reverie daemon --recover`](RECOVERY.md#retries-and-repair) | Start previously armed observation with bounded retries. Adding `--once` disables retries for that invocation. |
| [`reverie status`](OBSERVATION.md#reading-status-and-protecting-history) | Inspect the last committed decision, recent history and any delivery state. Does not rescan sources. Keep the result private. |
| [`reverie health`](RECOVERY.md#health) | Inspect the lock, stop request, last poll and operational problems without showing evidence or decisions. A successful check can report `blocked`. |

`daemon`, `status` and `health` support `--json`. The daemon writes one JSON object per committed poll. For simulation and observation, timing and heap measurements go to stderr. Keep stderr separate when parsing stdout.

## Compare and review

| Command | Effect |
| --- | --- |
| [`reverie shadow [--wake UNIX_SECONDS] [--window SECONDS]`](HARNESS.md#compare-before-launching) | Compare retained observation polls with routine timestamps. Repeat `--wake` for each time. The default window is 300 seconds on either side. |
| [`reverie shadow --channels`](../developer/EXPERIMENT.md#interpret-the-report) | Compare authorized combinations of inputs and private judgments for the same polls. Requires `[experiment]`. |
| [`reverie shadow --issue`](../developer/RECURRENCE.md#issue-shadow) | Check possible repeat proposals and grants in coordinated history. Leaves eligibility unchanged. |
| [`reverie review`](../developer/EXPERIMENT.md#instructions-for-the-reviewer) | List pending questions. Use `reverie review ID --label LABEL` to record `useful`, `unhelpful` or `unsure`. |
| [`reverie trial`](../developer/TRIAL.md) | In a separately authorized delivery trial, `routine` records an actual wake, `pending` lists questions, `answer` saves a rating and `report` compares outcomes. |

Shadow reports are read-only. Review and trial ratings stay separate from feedback that changes future scores.

## Coordinate a writer

These commands need an opted-in home and a **running coordinator**. Use one home and one host for all cooperating writers. An offer can expire. Only a confirmed grant authorizes work.

| Command | Effect |
| --- | --- |
| [`reverie fake ROLE`](DELIVERY.md#controls) | Inspect an `offer` or exercise a `subscriber`, `inbox`, `hook`, `manual` or `interactive` writer. Fake clients can create real local debits, receipts and feedback. Use a disposable home. |
| [`reverie wrap -- COMMAND [ARGS]`](HARNESS.md#wrap-an-interactive-session) | Acquire the writer lease and run the approved interactive program in its workspace. Spends no spark budget. |
| [`reverie codex [--offer ID]`](HARNESS.md#consume-one-spark) | Claim at most one spark and supervise Codex CLI. The offer ID is required for a trial. A launch can send approved content and workspace context to a model provider and incur charges. |
| [`reverie pause [SECONDS]`](DELIVERY.md#controls) | Cancel pending spark work and pause new sparks. Observation and existing leases can continue. |
| [`reverie resume`](DELIVERY.md#controls) | Clear the coordinator pause and begin grace. Owner blocks still apply. |
| [`reverie feedback SPARK_ID --outcome OUTCOME`](DELIVERY.md#what-grants-authority) | Submit a stopped spark’s outcome using private grant context on stdin. A matching retry returns the original receipt. |
| [`reverie reconcile GENERATION --stopped`](DELIVERY.md#try-an-uncertain-writer) | Resolve uncertainty **only after verifying the writer, its children and destination effects**. Also supply the appropriate `--release`, `--outcome OUTCOME` or `--no-feedback`. |

Valid outcomes are `reflect`, `explore`, `reach_out`, `dismiss` and `defer`. Supply `--snooze SECONDS` for `defer` and omit it for every other outcome. A private review label cannot close a lease.

## Stop, restart and maintain

| Command | Effect |
| --- | --- |
| [`reverie lifecycle stop`](RECOVERY.md#owner-controls) | Request a durable stop, including while offline. Check `health` for lock release. An existing writer still needs to be accounted for. |
| [`reverie lifecycle arm`](RECOVERY.md#owner-controls) | Approve the reviewed configuration while idle and clear a CLI stop or failure. Does not start a worker. |
| [`reverie service`](SERVICE.md) | `install` registers an observation job and can start it immediately. `status` inspects registration, `disable` revokes service permission and `remove` unregisters the job. |
| [`reverie lifecycle upgrade`](MAINTENANCE.md#choose-the-agreement) | Pin an armed observation policy and enable independent retention. Adding `--delete-at UNIX_SECONDS` permanently commits an eligible disposable study to deletion. |
| [`reverie lifecycle cleanup`](MAINTENANCE.md#when-cleanup-runs) | Apply due retention or finish pending disposal without scanning sources. |
| [`reverie lifecycle withdraw`](MAINTENANCE.md#what-is-retained) | Permanently close a disposable study and attempt to clear its observation history. |
| [`reverie lifecycle rollback`](MAINTENANCE.md#upgrade-and-rollback) | Remove the maintenance extension from an eligible home without a disposal agreement. |

For a foreground session, Ctrl+C ends the process. Use `lifecycle stop` when future daemon starts must also be blocked. [Login services remain experimental](../developer/QUALIFICATION.md).
