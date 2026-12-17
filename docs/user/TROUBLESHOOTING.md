# Troubleshooting

[Documentation](README.md) · [Command reference](CLI.md) · [Configuration](CONFIGURATION.md)

First check that this terminal uses the [intended home](CONFIGURATION.md#choose-the-home). For an existing home, start with read-only checks.

```sh
reverie --version
reverie health --json
reverie status --json
```

`health` reports whether the observer is running or blocked. `status` shows the last committed decision and can include sensitive card, evidence and writer details. Neither scans your notes. A successful command can report a blocked observer or a quiet decision.

## Why is the preview quiet?

Run `reverie dry-run --trace` if the current Markdown inputs are authorized. Check the `files` and `origins` counts, then read the matches and candidate reasons in the [trace](PROJECTION.md#6-preview-and-diagnostics). The preview ignores saved evidence, feed files and RAM.

- **`no_memory_files`** — Expected after `init`. Check `[memory].roots` and look for lowercase `.md` files directly inside the listed directories.
- **`zero_cap`** — The memory signal cap is zero. Verify the owner intended to admit signals from this source.
- **`no_evidence`** — Check `unresolved_links`, `ambiguous_aliases`, `checked` and `requires_open_task`. A fallback match is diagnostic only. Markdown block quotes and code are excluded.
- **`below_threshold`** — A single phrase can score 0.65 against a 0.70 threshold. Check the [two-note example](GETTING_STARTED.md#try-one-note-then-two) for a related pair.
- **`same_origin` or `conflict`** — Both matches may come from one fragment, or the approved cards may conflict. Copying a fragment cannot supply the second origin.
- **`paused`, `quiet_hours`, `daily_budget` or `absolute_cap`** — Inspect the owner’s gate settings and the `PAUSED` entry. A high score cannot override a block.

## Setup and input errors

An error during a scan means the CLI could not complete the evaluation. A previous successful observation may still be visible. Check its timestamp.

- **`invalid_home` or `incomplete_initialization`** — Verify the selected path, ownership and permissions. Check for symlinks, reparse points and conflicting files. For an existing home, review policy, profile and pins before retrying.
- **`invalid_consent`** — Check for repeated TOML keys or tables, unknown fields, invalid limits and [incompatible modes](CONFIGURATION.md#choose-a-mode). Edit the existing generated tables in place.
- **`invalid_temperament`** — Compare the profile with a new disposable home created by the same version and seed. Version 1 accepts fixed parameters.
- **`invalid_approved_snapshot`** — Check each approved ID against its path and YAML header. Verify the digest covers the complete file, including line endings. Restore the reviewed bytes or [review the new revision](PROJECTION.md#approved-card-revisions) and replace its old digest.
- **`incomplete_scan`** — Check that each root exists and is readable, that roots are disjoint and that files are regular, single-link UTF-8 inputs within the [scan limits](PROJECTION.md#owner-consent). A missing directory differs from an empty one.

## Why does the daemon disagree with the preview?

- **`unobserved` after a preview.** Only a committed poll creates observation history. If persistence is intended, run `reverie daemon --once`. A successful poll uses one slot in a bounded study.
- **`resume_grace` on every invocation.** Every `--once` starts a fresh process. In a manual observation-only home, keep `reverie daemon` in the foreground through the next poll. The default interval is 60 seconds and startup grace is 30 seconds. Use Ctrl+C to exit.
- **Old result after editing a note.** `status` reflects the last successful poll. Wait for the next one. `needs_scan` means the stored decision cannot be shown under current settings or retention. Check [what status validates](OBSERVATION.md#reading-status-and-protecting-history).
- **Repeated proposals or falling scores.** An unchanged note retains its original age. Observation alone supplies no feedback. See [decay and replay](OBSERVATION.md#evidence-and-time) and [repeat grants](../developer/RECURRENCE.md).
- **A proposal with no agent launch.** The default observer stops at a decision. Only an explicitly authorized client can claim work. Rehearse [local delivery](DELIVERY.md) in a disposable home before connecting an agent.

## Startup and shutdown problems

- **`daemon_already_running`** — Check `lock_held` in `health` and, for a registered service, `reverie service status`. A lock file can remain after exit. Leave it in place.
- **`stop_requested` or `not_armed`** — Check the intended policy and owner authorization. [Arming while idle](RECOVERY.md#owner-controls) approves settings and can clear a durable stop.
- **`blocked`, `stale`, `retry_exhausted` or `repair_required`** — Inspect `reason`, `last_poll_at` and any `failure` details in health. Follow [retries and repair](RECOVERY.md#retries-and-repair). Preserve the original database and binding.
- **Service enabled but idle** — Check the login session, supervisor, collection window and remaining polls. See [service status](SERVICE.md#read-status) and [host requirements](SERVICE.md#platform-behavior).
- **`cleanup_due` or `incomplete_migration`** — Follow the [maintenance procedure](MAINTENANCE.md). Preserve the binding and withdrawal files.

**An uncertain writer blocks new writers.** Check `reverie status --json` for the generation. Verify that the writer and its children have stopped and establish any destination effects before [reconciling](DELIVERY.md#try-an-uncertain-writer). Leave the grant unresolved if the effects remain unknown.

## Report a problem

Reproduce with a disposable home and synthetic notes when possible. Include the CLI version, platform, command, expected behavior and observed reason in a [bug report](https://github.com/catwalks/reverie-d/issues/new?template=bug.md). Omit private paths, notes, card details, database files, credentials, grant proofs and review records. [Report security issues privately](../../SECURITY.md).
