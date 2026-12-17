# M9 · Codex wrote the rule that brought it back

[Plan](M9_PLAN.md) · [Contract design](SPARK_CONTRACTS.md) · [Run guide](REPLAY.md#agent-authored-sparks) · [Earlier linked study](M7C_LINKED.md)

**2026-12-17 · Passed in supervised Linux replay.** Codex wrote two research cards, two messages, one observation script and five tests. On day 3 the script recognized a pattern in the released scores. The ordinary gate selected the agent's question. With the script disabled, the same decision produced silence. Codex checked the supplied reference, read its earlier work, wrote a second research note and returned a valid outcome.

The [setup task](../../crates/reverie-cli/fixtures/m9-v1/brief.md) specified the research problem and the condition to recognize. Codex wrote the program and chose the wording. The transfer session explicitly requested inspection. Both notes and both outcome choices were voluntary. The study demonstrates that the mechanism works for this directed task. Whether an agent will choose its own question and create an observer spontaneously remains open.

## What did Codex receive?

In [M7c](M7C_LINKED.md#what-arrived-and-was-it-meaningful) the writer had to search the workspace to learn what had changed. In M9 the envelope carried the agent's own question, its earlier expectation and verified counts. I rated both inputs actionable before reading the responses. I knew the fixture. These ratings are operator judgments from one study.

| Session | What reached the agent | What Codex did |
| --- | --- | --- |
| Setup | A research brief and the [authoring guide](../../crates/reverie-cli/fixtures/m9-v1/guide.md). No score sheets, future events or example solution. | Drafted two independent epistemic cards and the contract bundle. Its preview passed five cases covering flat, declining, improving, unchanged and missing results. I checked the exact drafts, tests, rendered examples and pins before activation. |
| Day 1, 01:00 UTC | The default `return-test` message asked about reconstructing an argument. It showed 2/6 successful explanations with a marker and 5/6 with a reason note. The script stayed quiet with transfer data missing. | Read the cards, bundle and released link. Wrote a note identifying practice and draft difficulty as confounds. It correctly observed that aggregate counts alone cannot identify individual changes. Returned `reflect`. |
| Day 3, 01:00 UTC | The script selected `fresh-case`. The message reported that the same two people succeeded on the new example under both cues. All three whose explanations improved missed both transfer items. | Read the day-1 note and transfer card. Called `/spark inspect` on the winning reference and learned that the cue was hidden. Wrote and reread a note distinguishing explanation from application. It identified the untested condition with cues visible and retained the earlier caveats. Returned `reflect`. |

Cue visibility appeared only in the inspection result. The earlier wording asked about it. Both claims correctly reported `fresh=false` after a same-instant poll. The new history labels were `no_prior_spark` on day 1 and `new` on day 3. Both claims scored 0.800 against 0.700. Each consumed one slot and produced one accepted receipt. The following scan was in cooldown in both cases.

**Maintenance.** Codex added two notes after setup. It proposed no post-setup card, contract or script changes. The approved revisions stayed constant. Reading and using an earlier note was observable. The second wake depended on the setup program.

## Why did the second spark fire?

The [typed fixture](../../crates/reverie-cli/fixtures/m9-v1/observations.json) preserves the same participant order for both measurements. The explanation difference was +3 and the transfer difference was 0. The approved rule required a complete comparison, a positive explanation difference and a nonpositive transfer difference.

The first observation carried an explicit card link. The second had no link or prose for lexical matching. The earlier scores had expired as evidence and remained separately available as comparison context. Only the new memory origin supplied the experimental signal of 0.80. The script had no control over that weight, the threshold or the grant.

The supervisor projected the day-3 decision again from the same pre-poll history and feedback with the program disabled. The typed observation remained present. There was no supporting trace and no winner. This explains why the question resurfaced. The comparison cannot predict how Codex would have responded to a different message.

## Coverage and closeout

One fresh identity ran the opt-in `m9-v1` fixture on branch `0.0.2` with local changes based on `b61dfdc`. The host was x86-64 Ubuntu 24.04.3 under WSL2, Rust 1.100.1, Python 3.12.3 and standalone Codex CLI 0.178.0. The isolated ChatGPT companion verified 14 completions as `gpt-6.2-sol` at requested medium effort. The study allowed synthetic memory only, 64 requests, one initialization, at most seven sparks with two per virtual day, 180 real seconds per invocation and one real hour overall.

| Session | Requests | Input tokens | Output tokens | Recorded session time |
| --- | ---: | ---: | ---: | ---: |
| Setup | 5 | 54,027 | 1,149 | 38.027 s |
| Day 1 | 4 | 44,917 | 401 | 21.001 s |
| Day 3 | 5 | 56,410 | 584 | 27.068 s |
| **Total** | **14** | **155,354** | **2,134** | **86.096 s** |

The 157,488 tokens include 15,616 cached input tokens and 109 reasoning tokens. Charges were unavailable. The supervisor measured 157.593 seconds overall including 104.659 seconds paused for execution and review. All 2,942 scheduled minutes ran exactly once. There were 2,940 silent decisions, two proposals, two grants and two confirmed spark starts. The ledger also contains the separate initialization release. There were no blocked proposals, repeat grants, retries or missing receipts.

The private audit matched the actual prompts to the approved templates and released facts, checked the 14 provider completions against the request meter and reconciled 11 visible tool calls with results. The recorder excluded 25 events outside the visible format. Hidden reasoning, authentication headers and raw streams were excluded. The private HTML includes all three sessions. The supervisor and gateway exited, the socket was removed and inspection found no active or uncertain writer. The agreement is consumed. Private materials are due for deletion by **2026-12-24 09:00 UTC**, earlier on withdrawal. No background cleanup job was scheduled.

| SHA-256 | Digest |
| --- | --- |
| Release binary | `8e1a156b1b86c4dc0feb42691acc70f965e50168b50971304ee62408b88f8acd` |
| Fixture manifest | `5b7e355e80252a7bbf5a315f42658de359fe32c86ca3d8908154703d218163e9` |
| Two identical final offline rehearsals | `861a04e707f0aa49551293af4d5568aea1081f9e98100d9c08ee54ed050c466e` |

## Offline verification

Formatting and Clippy passed. The locked workspace passed 239 tests with 15 ignored by default. Separate release runs passed the full-week regression and 15 replay process cases including the 180-second timeout. The hour-long stand-in was excluded. All 11 gateway tests and five isolated CLI scenarios with synthetic replies passed, including the [M9 path and private HTML](REPLAY.md#agent-authored-sparks). The M9 rehearsal and live study used separate disposable identities. The fixed stand-in supplied the example program only for rehearsal.

The checks cover invalid templates, unsupported actions, incomplete comparisons, timer and state limits, duplicate scans, changed offers, revision retirement, expired leases, wrong identities, receipt retries and recovery fencing. The first stand-in exposed escaped newline handling in the shell peer. Testing the standalone CLI exposed a preview failure with temporary sandbox entries. The fixes preserve JSON bytes and restrict preview reads to draft files. The post-exit workspace check remains strict.

The worked resume example passed. Two full default-horizon runs with both estimators and seed 42 reproduced the existing [simulation digest](ROADMAP.md#completion-demonstration). The M7 mixed replay also matched its prior report byte for byte. This study covers supervised synthetic replay. It provides no unattended platform qualification or evidence about real-world discovery rates.
