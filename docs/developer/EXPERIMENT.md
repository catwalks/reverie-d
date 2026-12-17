# Paired observation and private review

[Documentation](README.md) · [Roadmap](ROADMAP.md) · [Observer](../user/OBSERVATION.md) · [Mixed simulation](MIXED.md) · [Routine timing](../user/HARNESS.md#compare-before-launching)

The experiment asks which opportunities each configuration would propose to the same agent at the same time. A reviewer can judge both proposed and suppressed opportunities. **Participation is off by default.** The experiment cannot grant a wake, launch an agent, change the gate, spend budget or send a notification.

[M7 replay](REPLAY.md#offline-commands) runs this comparison over a fixed synthetic week. It gives each scripted delivery run a separate coordinator and feedback history.

## Try it offline

Use a POSIX shell, Python 3 and a disposable home. This example authorizes one synthetic note and no optional sources. It sets zero grace and samples every poll so the first question is immediately available.

```sh
cargo build --release --locked
bin=./target/release/reverie
export REVERIE_HOME="$(mktemp -d)"
"$bin" init --seed 42
mkdir "$REVERIE_HOME/notes"
printf '%s\n' '[[somatic/change]] Synthetic fixture.' > "$REVERIE_HOME/notes/example.md"
python3 - <<'PY'
import os
from pathlib import Path
policy = Path(os.environ['REVERIE_HOME']) / 'consent.toml'
text = policy.read_text().replace('roots = []', 'roots = ["notes"]').replace('grace_s = 30', 'grace_s = 0')
policy.write_text(text + """
[experiment]
retention_s = 86400
max_polls = 128
review_every = 1
""")
PY
"$bin" daemon --once > /dev/null
"$bin" review
id=$("$bin" review --json | python3 -c 'import json,sys; print(json.load(sys.stdin)[0]["id"])')
"$bin" review "$id" --label useful
"$bin" review "$id" --label useful
"$bin" shadow --channels --json
```

Expect one question about `somatic/change`. The scripted answer is for this example only. The commands print `recorded` and `duplicate`. The report shows one poll, one answer and one `useful_proposed` under `memory_only`. The other configurations are absent because this home has no permission to use them.

## Owner controls

For a field study, get consent from the owner and participating agent. Use a separate private `REVERIE_HOME` for each identity. Keep the agent's existing routine independent. Enable only inputs the owner authorizes. Add the following table to the observation-only home's `consent.toml` if its retention and review cadence fit the study.

```toml
[experiment]
retention_s = 1209600
max_polls = 20160
review_every = 60
```

All three fields are required. The table is incompatible with fake writers and a supervised harness. It grants no access to notes, feeds or RAM. At a 60-second interval the example covers up to 14 days and samples roughly one poll an hour. The observer waits after each commit, so elapsed time varies.

Plan a separate review window within the approved retention limits. At the exact age limit, the oldest polls disappear from review and reporting even if the daemon has stopped. Keep the approved cards and policy stable through export. Use a new agreement and a separate home for a [supervised wake trial](TRIAL.md).

| Field | Meaning |
| --- | --- |
| `retention_s` | Experiment record lifetime in seconds, 1–2,678,400. Independent of the evidence lifetime. |
| `max_polls` | Maximum poll count per home, from 1 to 50,000. The bound includes the attached judgments. |
| `review_every` | Sample every Nth committed experiment poll, 1–50,000. Sampling uses the local experiment sequence, independent of gate decisions. |

Use `reverie daemon` in the foreground. Keep its normal diagnostic output private and away from the reviewer. It prints total poll time and peak Rust heap to stderr. Never run a second daemon against the same home. Separate `--once` processes restart grace and break RAM continuity.

### Compare the same inputs

| Configuration | Required optional tables |
| --- | --- |
| `memory_only` | None |
| `memory_feed` | [external](../user/SOURCES.md#owner-contract) |
| `memory_ram` | [somatic](../user/SOMATIC.md#authorize-a-measurement) |
| `combined` | Both |

All configurations use the authorized [memory roots](../user/PROJECTION.md#owner-consent), including an empty list. With both optional tables, each successful scan compares all four. The optional [emergency rule](../user/SOMATIC.md#authorize-the-emergency-check-separately) applies only to configurations with direct measurements.

The [core](../../crates/reverie-core/src/projection/experiment.rs) shares one clock, owner policy, approved revisions, note scan, feed batch and at most one physical reading. It assigns origins and withholds known feed copies once. Removing a channel from scoring cannot turn an identified copy into independent memory. This compares the contribution of each channel given the same provenance information.

Each configuration selects its own traces up to `observation.max_traces`, rebuilds activation with simple decay and evaluates the same gate. Feed traffic can displace older measurements from the combined view. An extra bounded RAM series for `memory_ram` lives only in the running daemon. A restart, discontinuity or scope change resets it. A missing measurement breaks continuity and the remaining inputs still count. An invalid feed aborts the entire poll. The richest authorized configuration supplies the ordinary daemon and status result.

## Instructions for the reviewer

During an existing session, run `reverie review --limit 8` or `reverie review --json`. Review before consulting the observer's diagnostics or aggregate results. The queue shows a local question ID, Unix timestamp, approved card IDs and whether to consider emergency priority. Use the approved descriptions and your own context at that time. The queue withholds scores, configurations, ranking and the gate decision. A card name or an emergency flag may still suggest a source.

For each question, consider whether waking at that moment would have been worthwhile. An empty card list asks whether there was any worthwhile opportunity then. Submit one judgment with `reverie review ID --label useful`, substituting the displayed ID. Choose `unhelpful` if staying quiet would have been preferable, or `unsure` if you lack enough context. You may leave any question unanswered.

- Sampled polls include each distinct proposed target once and at most one additional supported candidate that no configuration selected. A target is the sorted card set and routine or emergency classification. The same judgment applies across configurations. When no candidate has support, one open question covers silence.
- Pending questions are listed by poll, with order within a poll independent of scores. The default limit is 8 and the maximum is 100. Repeated reads leave the database unchanged.
- A matching retry is idempotent. Conflicting, foreign, expired and out-of-scope answers fail. A review ID identifies a question within a trusted local home. It confers no delivery authority or reviewer authentication. Use one independent reviewer per home.
- Answers are stored separately from poll decisions. They never become training feedback. The [delivery feedback command](../user/DELIVERY.md) still requires a real grant context.

## Interpret the report

Run `reverie shadow --channels` or `reverie shadow --channels --json`. The aggregate omits reviewer IDs, cards, evidence, source text and locations. Treat times and counts as private. Use [routine timing](../user/HARNESS.md#compare-before-launching) separately for comparisons with an existing schedule.

| Field | Interpretation |
| --- | --- |
| `polls`, `first_wall`, `last_wall` | Paired coverage of the retained current configuration. Check for downtime and clock changes before comparing agents. |
| `ram_samples`, `ram_unavailable`, `ram_unapproved` | Physical coverage. An enabled RAM configuration can have no usable measurements. |
| `sampled_polls`, `questions`, `answered` | Review coverage. Unanswered questions contribute no judgment. |
| `proposals`, `emergencies` | Proposed polls and their emergency subset. |
| `repeated`, `pruned_polls` | Same target as the preceding reported poll, and polls where the trace limit removed evidence. New support can produce the same target. |
| `added`, `lost`, `changed` | Relative to memory alone, a proposal during silence, silence during a proposal, or a different proposed target. |
| `useful_proposed`, `unhelpful_proposed`, `unsure_proposed` | Judgments for the target proposed by that configuration. |
| `useful_missed` | Reviewed targets marked useful that this configuration did not propose. Includes useful judgments on empty polls. A poll may have several useful targets. |

These are counts of polls and sampled judgments. A high-scoring connection can appear on many polls. The observer evaluates zero spending and never starts a cooldown or emergency debounce. Use [the simulator](MIXED.md) to test budget competition. Sampled misses alone cannot establish recall. Actual usefulness, human interruptions, learning and effects on subsequent activity require separate consented trials.

## Storage and withdrawal

The first successful opted-in poll upgrades [SQLite](../../crates/reverie-cli/src/observer/experiment.sql) to version 7, or 8 for a home with a coordinator. Older binaries reject the upgraded home. The database is unencrypted. Experiment records contain timestamps, a private configuration fingerprint, numeric results, fixed labels and salted handles. The records exclude source text and individual input traces. An emergency proposal score equals the direct ratio and can remain visible in private storage for the experiment lifetime. The reviewer resolves card handles against the current approved lexicon.

Only matching consent and approved revisions are visible. Older settings can become visible again if restored within retention. Count and age limits cover all configurations in the home. Reads exclude expired records. A successful poll prunes old records and commits results together with the ordinary snapshot. For a home without [pinned maintenance](../user/MAINTENANCE.md), removing `[experiment]` disables access immediately and clears all experiment records and judgments on the next successful scan. Stop the daemon to stop collection. An opted-in maintenance service can prune during a collection stop. Use `lifecycle withdraw` to terminate a disposable study before its deletion deadline. Other [observation history](../user/OBSERVATION.md#reading-status-and-protecting-history) follows its own controls.

## Local cost check

A synthetic two-configuration check used a release build with Rust 1.100.1 on Linux x86-64 under WSL2, AMD Ryzen AI 9 HX 370. Two temporary homes used seed 42, zero grace, one explicit open task and one Atom title matching the related resume card from the [feed example](../user/SOURCES.md#try-two-local-mirrors). Both homes observed the same note and article. Only the second enabled the experiment, with the offline example's policy and every poll sampled.

After one warmup each, 31 pairs of `daemon --once --json` runs alternated order. The table reports medians from stderr. Database size includes the warmup.

| Observation | Poll time | Peak Rust heap | Database after 32 polls |
| --- | ---: | ---: | ---: |
| Memory and feed, experiment off | 5.677 ms | 32,811 B | 81,920 B |
| Memory and feed, experiment on | 6.122 ms | 34,977 B | 151,552 B |

Memory alone proposed the explicit task. Adding the article selected the linked pair on all 32 polls, so `changed` was 32 and `added` was zero. This small fixture exercises two configurations. Measure the actual workload and RAM sampling separately during any pilot.

## Verify

```sh
cargo test --locked -p reverie-cli --test experiment
cargo test --locked -p reverie-cli --bin reverie observer::somatic::tests::mixed::experiment
```

The [process tests](../../crates/reverie-cli/tests/experiment.rs) exercise reviews, authority, migration and rollback. The [paired observer tests](../../crates/reverie-cli/src/observer/somatic/tests/mixed.rs) inject clocks and synthetic readings into disposable homes. No live agents or schedules participate.
