# Configure a local home

[Documentation](README.md) · [First local proposal](GETTING_STARTED.md) · [Command reference](CLI.md) · [Troubleshooting](TROUBLESHOOTING.md)

Start with a private local directory for one identity. The owner chooses which sources Reverie-d can read and which programs it can run. A note can match a card. Neither a note nor a card can expand those permissions. Review the [permission model](../../SECURITY.md#permission-model) before connecting a real workspace.

## Choose the home

Set `REVERIE_HOME` to an absolute path before running `reverie init`. Use the same value in each terminal for that identity. If the variable is unset, the CLI uses the platform’s local data directory.

| Platform | Default |
| --- | --- |
| Linux, including WSL | `$XDG_DATA_HOME/reverie-d` when an absolute data directory is set, otherwise `~/.local/share/reverie-d` |
| macOS | `~/Library/Application Support/reverie-d` |
| Windows | `%LOCALAPPDATA%\reverie-d` |

Keep the home outside your repository and limit access to the owner. On Unix use mode `0700` for the home. Use a local filesystem and paths without symlinks or reparse points. For the [two-note tutorial](GETTING_STARTED.md), use its temporary directory instead.

A second `reverie init` creates missing files and preserves existing ones. It will not reset a policy or approve an edited card. A fresh home has these settings.

| File | What to review |
| --- | --- |
| `consent.toml` | The owner’s input directories, limits and permissions. Starts with `roots = []` and delivery off. |
| `temperament.toml` | The seed and fixed parameters for profile version 1. Random modulation is disabled. Unsupported parameter edits fail validation. |
| `lexicon/<id>.md` | The card ID, kind, aliases, relations and approved display text. Nine general-purpose cards are included. |
| `lexicon/approved.toml` | The exact SHA-256 revision accepted for each active card. Keep approval authority separate if other authors can change cards. |

## Authorize a small set of notes

1. Create a directory named `notes` inside the home. Put only selected, owner-approved copies of local memory there. Keep transcripts of uncertain origin, feed archives and credentials out.
2. In the generated `consent.toml`, change the existing `roots` entry under `[memory]` to `roots = ["notes"]`. Leave the other settings intact. Relative roots resolve against the home, regardless of where you run the CLI.
3. Save regular UTF-8 `.md` files directly in the directory. The reader skips subdirectories. It rejects overlapping roots, links, unsafe files and scans that exceed the [input limits](PROJECTION.md#owner-consent).
4. Decide which concepts may appear in a proposal. [Review and pin custom cards](GETTING_STARTED.md#define-the-question-and-the-clue) for your vocabulary. Include only wording suitable for display to a potential consumer.
5. Run `reverie dry-run --trace`. Check the counts, matches and reasons before allowing persistence. Use `reverie daemon --once` only when ready to store a poll. Follow the [observation guide](OBSERVATION.md) for continuous operation.

**How matching works.** An explicit `[[epistemic/contradiction]]` link selects that approved card. An alias matches a literal sequence of tokens. A card’s display text alone supplies no alias. An `open_loop` needs an unchecked task. See [fragments and origins](PROJECTION.md#3-fragments-and-origins) for exclusions, copies and checked tasks.

## Choose a mode

The generated file contains `[memory]`, `[gate]`, `[observation]` and `[delivery]`. Edit existing entries in place. The other tables below are optional. Unknown fields and incompatible combinations can make the entire policy invalid.

| Goal | What to review in `consent.toml` |
| --- | --- |
| [Limit proposals](PROJECTION.md#owner-consent) | `[gate]` controls pauses, quiet hours and budgets. A pause still allows collection. |
| [Keep bounded history](OBSERVATION.md#owner-controls) | `[observation]` defaults to a 60-second interval, 30 seconds of grace and 86,400 seconds of evidence retention. Count limits also apply. |
| [Read local feed snapshots](SOURCES.md#owner-contract) | `[external]` names the files you supply. The observer never fetches URLs. |
| [Sample RAM](SOMATIC.md#authorize-a-measurement) | `[somatic]` permits measurement. `[somatic.emergency]` separately permits testing emergency eligibility on direct readings. |
| [Compare channels and collect ratings](../developer/EXPERIMENT.md#owner-controls) | `[experiment]` enables paired observation. Source permissions remain separate. |
| [Allow recovery](RECOVERY.md#owner-controls) | `[recovery]` defaults to manual. Managed modes require explicit arming. [Service registration](SERVICE.md) is another step. |
| [Test delivery](DELIVERY.md#controls) | Under `[delivery]`, enable `fake_writers = true` in a disposable home with no harness. Fake clients exercise the actual local ledger. |
| [Supervise a program](HARNESS.md#opt-in-to-one-workspace) | In `[harness]`, authorize `interactive` and `codex` separately. Leave fake writers off. Each launch needs an explicit command. |
| [Measure delivered wakes](../developer/TRIAL.md#agree-on-the-trial) | `[trial]` requires fake writers or the Codex adapter. Use a separate home and agreement. |

**Feeds, RAM, paired observation and managed recovery are observation-only.** You can combine them in an observer. Leave them disabled in a delivery home. Restart the daemon when switching delivery modes. For a managed or pinned home, follow [recovery](RECOVERY.md#owner-controls) and [migration rules](MAINTENANCE.md#upgrade-and-rollback) before editing its policy.

## What stays on disk

- **Preview.** `dry-run` writes no history. Its output can show approved card text, IDs and scores. Treat terminal logs and redirected reports as private.
- **Observation.** `state.db` is an unencrypted SQLite database. It holds private identifiers, measurements, decisions and any opted-in study records. Raw note text and source paths stay out of observation history. Keep the database and any recovery binding together.
- **Delivery.** The coordinator adds grants, debits and receipts to the database. The [local views](DELIVERY.md#durable-state-and-repairs) include an offer file, an audit journal and optional outreach events. An outreach event sends no notification. A [supervised Codex session](HARNESS.md#consume-one-spark) can share approved wording and workspace context with its provider.
- **Account access.** Processes running as the owner can have the same filesystem rights. Protect policy, approvals and executables independently if the agent must be prevented from changing them.

## Pause, stop or withdraw access

| Intent | Action |
| --- | --- |
| Keep observing while suppressing routine proposals | Set `paused = true` under `[gate]` or place a `PAUSED` file in the home. For a running coordinator, `reverie pause` controls new sparks separately. |
| Prevent daemon starts | Run `reverie lifecycle stop` and check that `reverie health --json` reports `false` for `lock_held`. This leaves history and explicit previews available under their own permissions. |
| Remove a note directory from ordinary observation | Remove its entry from `roots`. Use `roots = []` for all memory roots. The [next successful scan](OBSERVATION.md#reading-status-and-protecting-history) drops withdrawn support. Summaries have separate retention. |
| Stop a login job | [Disable or remove the service](SERVICE.md#disable-restart-or-remove). Check for any separate foreground worker. |
| End a disposable study permanently | Review the [withdrawal agreement](MAINTENANCE.md#what-is-retained) before using `lifecycle withdraw`. It applies only to an enrolled disposable study. |

A stopped ordinary observer leaves the last database on disk. A maintenance agreement can still require cleanup. Removing a root or withdrawing a study leaves the original source files in place.
