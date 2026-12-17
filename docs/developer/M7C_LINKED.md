# M7c · What Codex did with three real sparks

[Controlled study](M7_PLAN.md#controlled-delivery-study) · [Setup brief](../../crates/reverie-cli/fixtures/m7-v1/brief-linked.md) · [Synthetic observations](../../crates/reverie-cli/fixtures/m7-v1/linked.tsv) · [Earlier weeks](M7C_LEXICON_128.md)

**2026-12-17 · Three sparks reached Codex. It wrote three research notes, returned three accepted `reflect` outcomes and left the lexicon unchanged.** In later sessions Codex read its earlier work and used it to question an apparent improvement. Its first voluntary note also changed a later score. All three wakes still occurred at the same times when I replayed the week without the voluntary notes.

This was a controlled delivery test. Each observation linked explicitly to one of three approved research cards. The model supplied the questions and chose how to respond. The experiment established that a later session can continue an investigation. It did not establish that the agent can cause its own next wake or that the matcher can discover a topic unaided.

## What arrived, and was it meaningful?

The [standard spark instruction](../../crates/reverie-cli/src/observer/delivery/harness/codex.rs) gave Codex a choice of five outcomes. Each envelope contained one of the writer’s approved questions with a proposed method, an issue ID, a virtual timestamp, a score of 0.800, a threshold of 0.700 and one opaque memory reference. The new results were available separately in the read-only workspace. No later prompt asked for a note, a card revision or a particular outcome.

I rated all three envelopes **partly informative** before the corresponding output files existed. The questions gave Codex something concrete to investigate. The envelopes did not explain what had changed. In each case the poll had just seen the new origin. The [claim](../../crates/reverie-cli/src/observer/delivery/replay/mod.rs) evaluated it again at the same virtual time, so the [envelope](../../crates/reverie-core/src/projection/mod.rs) reported `fresh=false`. On the third wake Codex searched for the opaque reference along with the card ID and topic words. The reference itself had no match in the workspace. The writer then inspected the files.

**The workspace made the difference.** For each wake, the tool results contain the complete text of every note, draft and released document available at its start. The private review puts the delivered wording, source observations, exact prompt, response, commands, file changes and operator assessment together by session. The findings below summarize that record without reproducing the private workspace.

## What did Codex actually do?

The setup session read the synthetic history, started a notebook on recovering an argument after an interruption and drafted three independent epistemic cards. It used `python3` to check them after `python` was unavailable. I reviewed and approved all three exact revisions. Each had one alias and no relationships. These requested setup edits are excluded from voluntary work.

| Virtual UTC and trigger | Question delivered | Verified work and result | Receipt and later use |
| --- | --- | --- | --- |
| Day 1, 01:00 · `return-test` | Can someone explain an argument after finding the right passage? | Read the six paired observations. Calculated median navigation times of 8.5 seconds with a marker and 15 with a reason note. Explanations succeeded for 2/6 and 5/6 respectively. Flagged fixed cue order and different drafts as confounds. Wrote, reread and revised a note proposing a common bookmark, random cue assignment and blinded scoring. | `reflect` accepted. The note linked to the question, affected subsequent scores and was read on both later wakes. |
| Day 3, 01:00 · `fresh-case` | Does the reasoning transfer to a new example? | Read the first note and the new scores. Identified the same two successes under each cue. All three people who gained an explanation point missed both transfer items. Added a note with an open task combining the earlier navigation control with two cases that differ on a crucial premise. | `reflect` accepted. The next session read the note. The task remained open. |
| Day 5, 01:00 · `order-check` | Does writing a summary before answering a challenge change the answer? | Read the earlier work and the counterbalanced follow-up. Calculated 2/8 explanation successes on the first return and 6/8 on the second, with 4/8 for either cue overall. Distinguished cue order across drafts from prompt order within a draft. Wrote a note proposing a time-matched control and left the narrower question unresolved. | `reflect` accepted. No further wake occurred. |

The third result is a useful limit on what a strong match means. The linked card asked about prompt order, while the observation varied cue order. Codex noticed the difference and avoided claiming that the experiment answered the card. The counts above describe synthetic examples only.

## Did it maintain its lexicon?

**No.** All three post-setup sessions read the cards. There were zero draft additions, edits, removals or relationship changes, and thus no revisions awaiting approval or rejected by the reviewer. The approved lexicon digest stayed constant. The writer added three notes and one unchecked task, closed no task and linked the first new note back to an existing card. Linking a note uses the lexicon without changing it.

## What fed back into later decisions?

- **Delivery and feedback were observed.** The three grants each caused one debit, one confirmed invocation and one accepted receipt. `reflect` preserved the threshold at 0.700 and increased habituation on the selected card by 0.35. All three next scans were in cooldown. The second and third next scores were 0.51409.
- **Voluntary writing affected evaluation.** At day 1, 01:01 the first new note added a distinct memory origin to the same card. The score reached 0.62289 with that note, compared with 0.51409 without it. The existing [one-edit comparison](../../crates/reverie-cli/src/observer/delivery/replay/review.rs) attributed the new evidence to the note and recorded no change in winner.
- **No voluntary edit caused another grant.** I independently replayed all 10,080 polls with the recorded workspace changes, simulated delivery and recorded `reflect` outcomes. Poll summaries, thresholds, evidence, candidates and offers matched. Repeating with only the setup note changed candidate scores or availability on 1,440 scans. The same cards won on minutes 60, 2,940 and 5,820 with the same scores. Both replays ran offline.
- **Continuity was observed in the work.** The second session carried forward the earlier design and the third reconsidered the first result. The observations that brought Codex back were scheduled independently.

A useful design question for the next iteration is how to explain why a card resurfaced without disclosing private source text. One possibility is a trusted indication that a new observation was released since the previous session. It would need a separate definition from freshness at the claim scan. No such change was made here.

## Coverage and verification

A fresh identity ran the [linked memory schedule](REPLAY.md#controlled-delivery-with-linked-memory) on branch `0.0.2` at `f67b2cd`. The initial notebook and three observations were synthetic. The schedule used no feeds and no pacing sleeps. The same real clock, one-hour maximum, 180 seconds per invocation, one setup, seven sparks maximum, two per virtual day, 64 requests and exact independent review applied. No previous study was resumed.

The host ran Ubuntu 24.04.3 under x86-64 WSL2 with Rust 1.100.1, Python 3.12.3 and standalone Codex CLI 0.178.0. The isolated first-party companion used the existing ChatGPT sign-in. The gateway verified 23 completions as `gpt-6.2-sol` at requested medium effort. Total measured usage was 257,921 input and 4,104 output tokens, including 7,808 cached input tokens and 488 reasoning tokens respectively. Charges were unavailable.

| Session | Model requests | Total tokens | Process time |
| --- | ---: | ---: | ---: |
| Setup | 7 | 79,785 | 61.200 s |
| Day 1 | 7 | 79,882 | 40.428 s |
| Day 3 | 4 | 44,839 | 22.346 s |
| Day 5 | 5 | 57,519 | 27.859 s |
| **Total** | **23** | **262,025** | **151.833 s** |

The supervisor measured 454.034 seconds including 175.424 paused for execution and review. Host timestamps span 07:54:55 to 08:02:21 UTC, about seven seconds shorter than the elapsed clock. No boot-clock gap, authorization failure or timeout was reported. Every scheduled minute of January 7–13, 2030 UTC ran once with dispatch enabled.

| Decision | Scans |
| --- | ---: |
| No matching evidence | 5,759 |
| Already handled | 2,870 |
| Below threshold | 1,436 |
| Cooldown | 12 |
| Proposed and delivered | 3 |
| **Total** | **10,080** |

There were no repeated issues, suppressed proposals, failed starts, missing receipts, retries or limit violations. The three sparks have IDs 1, 3 and 5 because [the coordinator](../../crates/reverie-core/src/delivery.rs) allocates separate serial numbers for a queued spark and its offer. The ledger includes one additional release receipt for setup. The audit reconciled all 19 model tool calls and results. The recorder excluded 42 events outside the visible event format. Credentials, raw provider streams and private reasoning were excluded.

| SHA-256 pin | Value |
| --- | --- |
| Release binary | `dca69e94245cd19a3cc5726b6de7174b3ab649fefa68958b5c03d83d84767377` |
| `m7-linked-v1` materials | `e62bfb578a2eb20db80cac13749a2e70df874a8c26c0000e856de8d113f07188` |
| Initial and final lexicon | `4f74bc0d07771db7fcae428f190e3765e6b58abcecc72509bf9b42f7faa8eeee` |

The [offline case matrix](M7_READINESS.md#decision-checks) applies with its recurrence limitation. Formatting and Clippy passed. The locked workspace passed 231 tests with 15 ignored. Separate release checks passed 15 replay tests including the 180-second timeout, the full-week regression, 11 gateway tests and four isolated CLI scenarios with synthetic provider replies. The hour-long stand-in was excluded. The linked CLI rehearsal needed a longer offline test allowance for 10,080 durable scans. It passed with three grants. The [controlled regression](../../crates/reverie-cli/src/observer/delivery/replay/tests.rs) also verifies silence for an unapproved target and threshold recovery after feedback. Repeated mixed reference reports matched each other and the preceding build byte for byte.

Both foreground processes exited successfully. Inspection found no active or uncertain writer, outstanding request, provider socket or scheduled work. The approval is consumed. Private records are outside version control and due for removal by **2026-12-24 07:00 UTC** or earlier on withdrawal. No disposal job was scheduled.
