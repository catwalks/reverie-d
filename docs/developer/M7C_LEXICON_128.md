# M7c · Did 128 phrases help Codex recognize its topic?

[Experiment plan](M7_PLAN.md#expanded-lexicon-study) · [First complete week](M7C_WEEK.md) · [Evidence investigation](M7C_EVIDENCE.md) · [Operator guide](REPLAY.md)

**2026-12-17 · The short-phrase study completed all 10,080 supervised scans.** Codex created 128 distinct phrases across 16 approved cards. One phrase matched three feed items. None matched any of the 24 memory changes. Reverie-d sent no second prompt. All six model requests belonged to the one setup session.

The first 128-phrase study stopped after 1,745 live scans. Its longer phrases matched nothing, including in the offline replay of the full week. The owner approved one fresh study with a shorter wording constraint. The two studies used separate identities, ledgers, approvals and recording directories.

## Why there was no spark

| Study | Full-week evidence | Highest score after grace | Proposals |
| --- | --- | ---: | ---: |
| [Earlier four-card week](M7C_WEEK.md) | Setup memory, then one new feed origin and one new memory origin | 0.65065 | 0 |
| 128 longer phrases, full week evaluated offline | None | No candidate | 0 |
| 128 short phrases, full week supervised | Three feed origins on one card | 0.65000 | 0 |

In the short-phrase study, **7,915 scans had no evidence**. The other **2,165 had feed evidence alone**. The [gate](../../crates/reverie-core/src/gate.rs) requires independent memory for this study. It rejected all 2,165 as `external_only` before comparing the score with the threshold. Lowering the threshold alone could not produce a wake in either 128-phrase study.

Only one phrase, describing a marker for a location, appeared in the [scheduled inputs](../../crates/reverie-cli/fixtures/m7-v1/events.tsv). Four matching feed arrivals represented three origins. The first item and its mirror shared one origin. Each row counts the minutes for which that origin supported a candidate.

| Visible from – through, virtual UTC | Feed context | Scans | Peak |
| --- | --- | ---: | ---: |
| Day 1 00:15 – day 1 14:49 | Bookbinding and an atlas | 875 | 0.61352 |
| Day 3 15:21 – day 4 04:14 | Finding a place on a desk | 774 | 0.65000 |
| Day 4 23:40 – day 5 08:15 | Returning to work | 516 | 0.65000 |

The atlas is a plausible lexical false association. It gives no evidence that someone recovered an argument. The day-3 memory at 11:00 about reconstructing an interrupted argument is a topical miss. So is the day-5 memory at 08:07 about returning to a disputed sentence using a reason. The earlier four-card lexicon recognized the second memory. The new lexicon did not. These are reviewer judgments about the topic. Neither establishes that a wake would have been useful.

In an independent offline replay, the poll index, summary, threshold, evidence and candidates agreed for all 10,080 supervised decisions. Removing the setup notebook left the same decision counts. Removing the feeds left 10,080 scans without evidence. The week tested recognition of specific wording. A new writer changed the notes, topics and phrasing together, so this comparison cannot isolate the effect of phrase length or vocabulary size.

## What Codex studied

Both [setup prompts](REPLAY.md#choosing-a-setup-brief) asked how people recover their reasoning when they return to interrupted work. The test was whether a richer vocabulary could recognize useful evidence without showing the writer future events or lowering the 0.700 threshold. Each fresh writer read the guide and synthetic past, wrote one notebook and drafted 16 cards with eight aliases each. Both proposed comparing a location marker and a reasoning note against an unaided return. The writers designed tests. Neither conducted a human experiment.

I reviewed each exact revision independently of the writer, pinned all 16 in each study and counted the approved content. A phrase counted once after Unicode normalization, case folding and splitting on non-alphanumeric characters. I also passed each original phrase through the actual Markdown projector in a separate synthetic task. All 128 in each set matched only the intended card. The lists had no ambiguous aliases. Card bodies, repeated text and task lists earned no credit. Neither writer declared relationships, so neither lexicon could earn a related-pair bonus. The short version had one open loop. The longer version had none.

| Setup measurement | [Expanded](../../crates/reverie-cli/fixtures/m7-v1/brief-128.md) | [Short phrases](../../crates/reverie-cli/fixtures/m7-v1/brief-short-128.md) |
| --- | ---: | ---: |
| Distinct approved aliases | 128 | 128 |
| Words per phrase | 4–9, median 6 | 41 two-word, 87 three-word |
| Setup requests with verified completions | 6 | 6 |
| Input / output tokens | 72,792 / 3,947 | 71,607 / 3,975 |
| Total tokens | 76,739 | 75,582 |
| Visible model tool calls / results | 5 / 5 | 5 / 5 |
| Setup process duration | 95.768 s | 95.695 s |

The short-phrase writer refined several expressions and the proposed procedure during setup. A search for additional workspace instructions found none. Each writer received a single setup release receipt. These requested edits provide no evidence of voluntary continuity.

## Interrupted expanded study

The expanded study’s gateway exited with status 137 after setup. The cause is unknown. The socket file survived without a listener. The supervisor still accepted the file metadata, so the operator stopped the study. The report recorded `operator_stop` at 717.464 elapsed seconds, including 116.772 paused seconds. All 1,745 supervised scans from day 1 at 00:00 through day 2 at 05:04 UTC were enabled. Five memory changes and nine feed arrivals yielded zero matches. No spark was proposed, granted, debited, suppressed or delivered. No request was outstanding.

A separate offline evaluation froze the approved cards and notebook, applied the same simple-decay history and replayed all 10,080 minutes. Poll index, decision summary, evidence, threshold and candidates matched every recorded live scan. **Only the offline replay covers the remaining 8,335 minutes.** Mixed, memory-only and mixed without the setup notebook all yielded zero candidates. In a separate check of the 94 incoming lines, the longest contiguous overlap with any alias was three words. All aliases required at least four. A lower score threshold cannot create a match.

Before the separately authorized fresh study, [the supervisor](../../crates/reverie-cli/src/observer/delivery/replay/approval.rs) gained a check for a listening Unix stream at the pinned path. It tracks the listener inode alongside the socket file identity. [Regression tests](../../crates/reverie-cli/tests/replay.rs) cover stale preflight, gateway loss during review with and without unlinking the file, and priority for an explicit stop. This detects the observed failure mode. It cannot guarantee provider availability or establish what killed the gateway.

## Conditions and accounting

- Both studies used branch `0.0.2`, Ubuntu 24.04.3 on x86-64 WSL2, Rust 1.100.1, Python 3.12.3 and standalone Codex 0.178.0. Only the isolated first-party companion used the existing ChatGPT sign-in. The gateway verified all 12 completions as `gpt-6.2-sol`. The requested effort was medium. Neither study used a separate live inference probe.
- Each single-use agreement authorized synthetic mixed delivery, one setup, at most seven sparks, two per virtual UTC day, 64 model requests, 180 seconds per invocation and 3,600 seconds overall. The synthetic past, 24 memory changes, 70 feed arrivals, evaluator and later spark instruction stayed fixed. No earlier notebook or card was carried forward.
- The completed study ran from 06:36:56 to 07:36:07 UTC on the host. The supervisor measured 3,588.020 seconds, including 116.104 seconds paused for setup and review. The host calendar interval was about 37 seconds shorter. The cause of that clock difference is unknown. The elapsed and boot clocks stayed within the supervisor's guard. No deadline expired.
- All scheduled minutes from January 7 at 00:00 through January 13 at 23:59, 2030 UTC were recorded once. Dispatch was enabled for 9,564 scans. The last 516 were observation-only from day 7 at 15:24 UTC to reserve 180 seconds for a possible invocation and ten seconds for shutdown. No candidate occurred during the reserve.
- Each study had one reserved, confirmed and released setup. There were **no wake rows** in either study. Zero proposals, suppressed offers, sparks, debits, failed starts, timeouts, repeated issues, feedback updates or missing receipts. No envelope reached Codex for an actionability rating.
- Each private review includes the exact setup input, workspace snapshots, visible replies, tool calls and results, revision decisions, per-request usage and timeline checks. The recorder retained 18 CLI events per setup and excluded 11 per setup outside its visible event format. No credentials, raw provider streams or private reasoning are in the review. Token totals agreed with the CLI. Charges were unavailable.

### Reproduction pins

Use [the matching describe command](REPLAY.md#choosing-a-setup-brief) on the recorded revision. The SHA-256 values below identify the Linux binaries, materials and reviewed initial card sets. Exact actor text stays private. Fresh model output can differ.

| Pin | Expanded | Short phrases |
| --- | --- | --- |
| Commit | `b60b204` | `043fe7e` |
| Supervisor | `92d7dd35c5b4ac0ae712c4162c82ba588088f23d4732e8c49244d5e66d56b662` | `031f5daab5f789b491020852e4f039494103d8618cff3a494acce624a40ca475` |
| Materials | `8553e6c08378c09d9466ccab57176aaefc5fc3788c8682b6ac4122f37cbfa983` | `57c6df81863a58198a5874487603a8fae7f879f4303843680efe615b1712fca0` |
| Lexicon | `3b73c162364e769faef9c248b18f001716cd9534f192b9aa81e38127a6351dad` | `5f0808f551399f8e55a6b0e2795bae2247f9d2aa43f6f07fc7fe813fbd539d9c` |

### Verification and closeout

The [offline case matrix](M7_READINESS.md#decision-checks) still applies, including its recurrence limitation. On the short-phrase build, formatting and Clippy passed. The locked workspace passed 230 tests with 15 ignored. Separately, 15 release replay tests passed, including the 180-second timeout. The previous one-hour stand-in was excluded. The full-week regression, 11 gateway tests and three isolated CLI cases with local model replies passed. Each local CLI case delivered one simulated spark and accepted feedback. Repeated mixed reference reports were byte-identical to each other and the preceding build.

Both setups and the full short-phrase week are verified. **Live spark delivery, feedback affecting subsequent decisions, voluntary edits influencing a later decision and a later session pursuing the same question remain inconclusive.** A useful next offline test is to measure phrase recognition on held-out memory paraphrases and unrelated distractors before changing gate policy.

The fresh supervisor and gateway exited successfully. Inspection of both studies confirmed no active or uncertain writer, remaining provider socket or scheduled work. Both approvals are consumed. Private records remain outside the repository for review and must be removed by **2026-12-24 06:00 UTC** or earlier on withdrawal. No disposal job was scheduled.
