# One supervised Codex CLI identity

[Documentation](README.md) · [Roadmap](../developer/ROADMAP.md) · [Observation](OBSERVATION.md) · [Local delivery](DELIVERY.md) · [Architecture](../developer/ARCHITECTURE.md#delivery)

M5 gives one owner two independent ways to use the same local writer lease. `reverie wrap -- codex` starts a requested interactive session. `reverie codex` asks for one discretionary spark. The daemon never launches an agent by itself. Both permissions default to off.

Use a disposable identity on one machine. Every writer for that identity must cooperate with the same daemon and home. The protocol cannot fence a second home, a direct launch, a scheduler that writes outside the lease or a writer on another host. Leave existing scheduled duties independent of spark decisions.

## Compare before launching

In a POSIX shell at the repository root, create a fresh observation-only home. This synthetic example shortens grace to zero and uses a built-in approved card.

```sh
cargo build --locked --release
bin=./target/release/reverie
export REVERIE_HOME="$(mktemp -d)"
"$bin" init --seed 42
mkdir "$REVERIE_HOME/notes"
printf '%s\n' '[[somatic/change]] Private fixture text.' > "$REVERIE_HOME/notes/a.md"
sed -e 's/^roots = .*/roots = ["notes"]/' \
    -e 's/^grace_s = .*/grace_s = 0/' \
    "$REVERIE_HOME/consent.toml" > "$REVERIE_HOME/example.toml"
mv "$REVERIE_HOME/example.toml" "$REVERIE_HOME/consent.toml"
now=$(date +%s)
"$bin" daemon --once --json
"$bin" shadow --wake "$now" --wake "$((now - 600))" --window 300 --json
```

With one prompt scan, expect one proposed poll, one routine wake near a proposal and one wake with no nearby poll. Both routine times here are synthetic. For an actual comparison, leave the observation-only daemon running in a separate disposable home and supply previously recorded routine times as repeated `--wake UNIX_SECONDS` arguments. Omit them for a summary of the polls alone. The command reads local history without opening notes, invoking a schedule, creating grants or training the gate.

- Each distinct wake timestamp counts once. A match requires a wall-clock difference at most `--window` seconds in either direction, default 300. A proposal may overlap multiple wakes and vice versa.
- `wakes_near_proposal` counts routine times with any proposed poll nearby. `wakes_without_poll` counts times with no observation nearby. Subtract both from `routine_wakes` to find routine times covered only by quiet polls.
- `proposed_polls` lists the wall times of all proposed polls. `proposals_near_wake` counts the subset near any routine time. Repeated polls of one unchanged issue can all qualify. This comparison measures timing and coverage. It cannot establish useful wakes, duplicate grants or misses.
- The report uses retained observation-only scans tagged with the current consent and approval fingerprint. Older untagged scans, other settings and delivery scans are excluded. The [history bounds](OBSERVATION.md#owner-controls) still apply. Collect the report before changing policy. Clock corrections can distort wall-time comparisons.

For a paired comparison with agent judgments, the [field experiment](../developer/EXPERIMENT.md) adds `reverie shadow --channels` and `reverie review`. Remove the experiment configuration before enabling delivery.

For a separately approved [supervised trial](../developer/TRIAL.md), add `[trial]` to a fresh delivery home. In this mode `reverie codex --offer ID` requires the operator to select a specific offer. Use `reverie trial` to log actual routine wakes and review outcomes.

Once delivery is enabled, [`reverie shadow --issue`](../developer/RECURRENCE.md#issue-shadow) reviews possible repeats in coordinated polls and committed grants. This separate report uses the handled history available at each decision. It leaves all choices and feedback with the original gate and consumer.

## Opt in to one workspace

The [M7 experiment](../developer/REPLAY.md) has its own isolated supervisor and approval. Its stand-in and study commands ignore this home and the installed CLI login.

Continue in the same shell. The installed Codex executable must be trusted, and the account running it must already have its own Codex login. The following example assumes ordinary absolute POSIX paths without TOML metacharacters.

```sh
workspace="$(mktemp -d)"
program="$(command -v codex)"
printf '%s\n' 'Disposable test identity. Stay local. No external actions.' > "$workspace/AGENTS.md"
printf '%s\n' 'A desk clock shifted during a demonstration. No follow-up is due.' > "$workspace/MEMORY.md"
cat >> "$REVERIE_HOME/consent.toml" <<TOML

[harness]
workspace = "$workspace"
interactive = "$program"
codex = "$program"
timeout_s = 300
workspace_write = false
TOML
"$bin" daemon --json &
daemon=$!
```

Wait for a scan with `"mode":"harness"` and `"decision":"proposed"`. Check the live offer with `"$bin" status --json`. Keep the foreground daemon's output draining. Only a continuous daemon serves IPC.

| Owner setting | Effect |
| --- | --- |
| `workspace` | Existing absolute directory separate from `REVERIE_HOME`. Neither can contain the other. Use a private home, mode 0700 on Unix. |
| `interactive` | Absolute executable for `wrap`. Omit to disable wrapping. The caller can select its exact configured path or basename and supply arguments. The wrapper runs the configured program directly in the workspace and inherits the terminal and ordinary environment, with `REVERIE_HOME` removed. |
| `codex` | Absolute Codex CLI executable for one background spark. Omit to disable spark offers and this adapter. The resolved executable for either role must be outside the workspace. Windows requires an `.exe`. |
| `model` and `effort` | Optional Codex model identifier and one of `minimal`, `low`, `medium`, `high` or `xhigh`. Choose a combination supported by the installed CLI and account. Omit to use CLI defaults. |
| `timeout_s` | Background runtime limit in seconds, 1–86,400, default 300. Interactive work has no runtime cap. |
| `workspace_write` | Defaults to false. Selects Codex `read-only` or, when explicitly enabled, `workspace-write` for background work. Interactive arguments and permissions remain the operator's responsibility. |

Supply at least one executable. Keep `[delivery].fake_writers = false`. Enabling both modes is invalid. The [lease, cooldown and budget controls](DELIVERY.md#controls) still apply. Set `outbox = true` under `[delivery]` before startup to retain a local `outbox/reach_out.jsonl` event for an accepted `reach_out`. No message body or external notification is produced. Stop and restart the daemon when switching modes.

## Consume one spark

The next command can use the configured Codex account, send approved cards and workspace context to its model provider and incur usage charges. Run it only for an authorized workspace.

```sh
"$bin" codex
"$bin" status --json
cat "$REVERIE_HOME/sparks.jsonl"
```

An empty offer returns `{"status":"available","offer":null}` and starts nothing. Use `codex --offer ID` to require an exact offer. The coordinator rechecks policy, evidence, eligibility and the writer slot before it grants and debits once. A late or losing claim cannot run the executable. The client renews and rechecks authority before spawning. It never relaunches to recover a missing reply.

The adapter sends fixed instructions and the [approved envelope](../developer/ARCHITECTURE.md#delivery) on stdin. It invokes `codex exec` with an ephemeral session, `--ignore-user-config`, web search disabled and a structured output schema. The child gets a limited environment including home, Codex home, PATH, locale and temporary-directory settings. The daemon needs no Codex credentials. The adapter keeps the lease proof in memory. It discards child stdout and stderr. A private temporary directory under the home holds the schema and final answer until normal cleanup. A crash can leave that directory behind.

The agent may read its own workspace instructions and memory. Treat the CLI, its installation and the local account as trusted. Read-only execution can still read files accessible to the account. A local lease and a prompt do not isolate hostile code. Keep unrelated secrets, private mirrors and other identities out of the agent's accessible environment. M5 has no reference resolver, remote identity publishing or notification hook.

The final answer must fit in 4 KiB and contain exactly two fields. For example, `{"outcome":"defer","seconds":600}` snoozes the granted issue for ten minutes. Deferral requires 1–31,536,000 seconds. `reflect`, `explore`, `reach_out` and `dismiss` require zero. After a successful process exit the adapter validates the choice and submits feedback. Only a receipt appears on stdout. A lost terminal reply permits one retry with the identical proof and choice. See the [feedback rules](../developer/ARCHITECTURE.md#feedback) for the model effects.

## Wrap an interactive session

While the same daemon is running, try the version check first. Replace `--version` with the desired interactive arguments to open a session.

```sh
"$bin" wrap -- codex --version
"$bin" status --json
kill "$daemon"
wait "$daemon" || true
```

The wrapper acquires before launch, invalidating any pending offer. It spends no spark budget. The next eligible scan can offer again after release. Arguments pass through without an implicit shell or PATH search. The wrapper preserves normal exit codes in the portable 0–255 range. Termination by Unix signal `N` returns `128 + N`.

## Failure and recovery

- Both clients renew approximately every third of the lease interval. They wait for the supervised process tree to stop before submitting a normal completion. Linux adopts orphaned descendants. Other Unix platforms track the process group. Windows uses a job object. Cooperating children must stay in the supervised tree and avoid detached jobs. On Unix, keep interactive work in the foreground.
- A confirmed launch failure, nonzero Codex exit or invalid final answer closes a stopped spark with `no_feedback`, retains the debit and applies failure backoff without a relevance update. A stopped interactive process releases even after a nonzero exit.
- On timeout or lost renewal the background supervisor attempts to stop its process group or job. The interactive wrapper waits for its writer to exit on lease loss. A crash, timeout or daemon restart can leave a grant uncertain. All new writers remain blocked. Killing a supervisor alone cannot prove that its child stopped.
- Use `reverie status --json` to identify the writer and generation. Check for surviving processes, partial edits and other effects. After verifying the stop, use `reverie reconcile GENERATION --stopped --release` for interactive work or `reverie reconcile GENERATION --stopped --no-feedback` for a spark with no verified result. The [recovery guide](DELIVERY.md#controls) also covers verified outcomes. Preserve the database through recovery.

## Verify

```sh
cargo test --locked -p reverie-cli --test harness
cargo test --locked -p reverie-cli --test delivery
cargo test --locked -p reverie-cli --bin reverie observer::delivery
```

The [harness tests](../../crates/reverie-cli/tests/harness.rs) compile a local stand-in and use temporary homes. They need no login or network. On Unix a relay drops the first committed feedback receipt to exercise the real retry path.

A supervised Linux x86-64 WSL2 trial used Codex CLI 0.177.4, `gpt-6.2-sol`, medium effort, read-only mode, a six-second lease, zero grace and the synthetic clock example above. One 12.48-second spark chose `dismiss`. The coordinator recorded one debit, moved the threshold from 0.70 to 0.75 and cleared the writer. The choice and latency are observations from one run.

In a separate Linux pseudo-terminal check, the Codex CLI startup screen stayed open for 2.6 seconds with a two-second lease. A competing spark using the earlier offer received `busy`. Closing the interactive session cleared the writer and left the budget untouched. This tested terminal supervision without a model turn. Real-world calibration and comparison with a consented daily routine remain open.
