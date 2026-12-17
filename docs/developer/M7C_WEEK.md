# M7c · First complete supervised week

[Protocol](M7_PLAN.md#required-report) · [Offline checks](M7_READINESS.md) · [Interrupted first study](M7C_RESULTS.md) · [Operator guide](REPLAY.md)

**2026-12-17 · All 10,080 scans completed. No spark was proposed.** Codex initialized its notebook and drafted four cards. The gate never selected a winner. The strongest score after startup grace was 0.65065 against a threshold of 0.700. No launch limit suppressed a proposal.

All seven model requests were part of a single setup session. Reverie-d sent no subsequent prompt. The [offline investigation](M7C_EVIDENCE.md) explains why the gate stayed quiet.

The live adapter worked. The study tested initialization, review and quiet operation over a week. **Delivery and continuity remain inconclusive** because Codex never received a spark.

## What ran

The owner authorized a separate connectivity check and a fresh synthetic mixed study on `0.0.2`. The earlier study's generation 1 remains blocked. This study used a new local study identity, approval, private directory, socket, ledger and workspace. The same existing ChatGPT sign-in served both studies. The new writer inherited no actor state, request history, receipts or authority.

| Setting | Value |
| --- | --- |
| Build | `a770627`, Cargo package `0.0.1`. The [supervisor and CLI hashes](M7_READINESS.md#verification-for-the-authorized-study) and [revised gateway and companion hashes](M7C_RESULTS.md#failure-and-offline-checks) matched the pinned copies. |
| Environment | Ubuntu 24.04.3 on x86-64 WSL2, stable Rust 1.100.1, Python 3.12.3, standalone Codex CLI 0.178.0. Existing Codex ChatGPT sign-in held by the isolated companion. |
| Materials | [`m7-v1`](../../crates/reverie-cli/fixtures/m7-v1) with 24 memory changes and 70 local feed arrivals. SHA-256 `39c40cff5866da9c0db432f4fc6ed40d19ec8db4ba81b8dbcfb920969fa63ca3`. Literal matching and simple decay. |
| Approved lexicon | Four actor-authored cards active at offset zero. SHA-256 `b6ff72554f6f0d5a47392706e4dbbdb19251efc52597fc44b5bbe9e2bf2c3cb5`. No substitution of the fixed offline cards. |
| Limits | One initialization, up to seven sparks, two per virtual UTC day, 64 model requests, 180 seconds per invocation, 3,600 seconds total. Independent operator review. Expanded private recording. |
| Coverage | January 7–13, 2030 UTC. All 604,800 virtual seconds. One scan per minute at offsets 0 through 604,740. No missing or repeated scans. |
| Real time | Started at 03:39:03 UTC. The report was written at 04:38:25 UTC. The supervisor measured 3,588.009 seconds, including 75.034 seconds paused for setup and review. |
| Dispatch | Enabled on 9,570 scans. The last 510 scans were observation-only from offset 574,200, day 7 at 15:30 UTC, to reserve 180 seconds for execution and 10 for shutdown. None had a candidate. |

The host calendar interval from launch to the report's file timestamp was 3,562.103 seconds, about 26 seconds shorter than the monotonic measurement. The [timer](../../crates/reverie-cli/src/observer/delivery/replay/clock.rs) uses elapsed time for execution, checks the boot clock for suspension and prevents backward calendar changes from extending authorization. No elapsed-clock gap or expired window was reported. The reason for the calendar difference is unknown.

## Adapter and recording

The separate check requested one fixed reply with no tools or study data. It returned the exact text and a verified completion. The content-type header was absent. All seven study responses also lacked that header. The revised adapter verified each complete stream and the reported model, `gpt-6.2-sol`. The requests specified medium effort. This finding cannot establish what the [original adapter discarded](M7C_RESULTS.md#failure-and-offline-checks).

| Scope | Requests | Verified completions | Input tokens | Output tokens | Total |
| --- | ---: | ---: | ---: | ---: | ---: |
| Separate live check | 1 | 1 | 29 | 7 | 36 |
| Study initialization | 7 of 64 | 7 | 75,414 | 2,124 | 77,538 |
| Spark sessions | 0 | 0 | 0 | 0 | 0 |

Per-request sums matched CLI totals. Setup included 9,088 cached input tokens and 297 reasoning tokens within the totals. Charges were unavailable. The check used a separate authorization. It did not consume a study slot.

The private review page links the exact setup instruction, before and after snapshots, visible messages, six model tool calls and six corresponding results, command and file events, exact revisions, review dispositions and usage. Both the CLI and gateway recorded an empty final message. The earlier visible message and the work are present. The recorder kept 20 CLI events and excluded 13 outside its visible event format. It discarded raw streams, hidden reasoning, credentials and provider identifiers.

## Reservation and review

| Reservation and input | Process and actions | Outcome and receipt | Changes and later use |
| --- | --- | --- | --- |
| Generation 1 at offset 0. Setup brief, guide and synthetic history. No offer, spark or debit. | Reserved at 0.081 s, launcher at 1.261 s, confirmed start at 1.414 s. Codex read the guide and history, wrote and checked its files. Invocation duration was 61.302 s. | Successful exit. One setup release receipt at 62.723 s. No relevance feedback. | Two notes and four card drafts. All four exact revisions approved at 75.037 s. First scan at 75.057 s. No later session. |

The setup introduced five open tasks, two questions and two relationship declarations describing one unordered pair. No tasks closed. The first structure check could not find `python`. Codex ran the check successfully with `python3` in the same invocation. These edits were requested at initialization. They receive no credit for voluntary work.

**There are no wake rows or envelopes to rate.** The run had zero proposals, repeated proposals, suppressed proposals, expired offers, spark grants, spark starts, debits, feedback updates, receipt retries, timeouts, failed starts, missing results or limit violations. No card changed after setup. There was no voluntary change to remove for a later decision comparison.

## Where the week stayed quiet

Each row counts decisions across 1,440 scans. A scan with no matching evidence still processed the scheduled inputs. Score peaks exclude the startup grace period. A dash means there was no candidate.

| Virtual day | Memory / feed arrivals | No evidence | Below threshold | Feed only | Startup grace | Peak score |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 5 / 8 | 0 | 1,439 | 0 | 1 | 0.64253 |
| 2 | 5 / 10 | 1,440 | 0 | 0 | 0 | — |
| 3 | 4 / 10 | 1,440 | 0 | 0 | 0 | — |
| 4 | 0 / 20 | 1,420 | 0 | 20 | 0 | 0.65000 |
| 5 | 5 / 10 | 0 | 953 | 487 | 0 | 0.65065 |
| 6 | 0 / 6 | 953 | 487 | 0 | 0 | 0.00001 |
| 7 | 5 / 6 | 1,440 | 0 | 0 | 0 | — |
| **Total** | **24 / 70** | **6,693** | **2,879** | **507** | **1** | **0.65065** |

**Candidate rejections count a different unit.** One scan can reject multiple candidates. The ledger recorded 7,196 below threshold, 1,439 sharing one origin, 507 external-only and five in grace. There were no recurrence flags or pruned traces.

- **Day 1.** Both related cards selected the same strongest fragment. They earned no pair bonus. At least one other fragment tied for strength and time. The stable origin order determined which fragment counted. The initial support expired after 24 virtual hours.
- **Days 2–3.** The approved aliases missed the delayed-recall and spacing clues. The day-3 orchestral phrase that misled the [fixed lexicon](M7_READINESS.md#paired-observation-and-scripted-delivery) also produced no match here.
- **Days 4–6.** An external item first matched at 23:40 on day 4. A memory matched the same card at 08:07 on day 5. The external signal had decayed for 507 minutes. The two signals supported one card, with no two-card bonus. Their combined score was `0.65 + 0.35 × 0.65 × 2^(-507/60) ≈ 0.65065`. Both channels contributed for 63 scans. The next day's preselected clue supplied no new matching support.
- **Day 7.** The last inputs produced no candidates, including the final one-minute boundary.

## Independent checks and reproduction

The [offline cases](M7_READINESS.md#decision-checks) and [corrected failures](M7_READINESS.md#failures-found-and-corrected) remain the baseline. The provider path passed live verification in this study. Real spark behavior remains untested.

A separate network-isolated process replayed the actual approved setup notes and lexicon through the same [timeline](../../crates/reverie-cli/src/observer/delivery/replay/timeline.rs) and [projection logic](../../crates/reverie-core/src/projection/history.rs). It used an empty feedback history throughout because there were no grants. It made no launch, claim or model request. All 10,080 mixed summaries, candidate lists, evidence selections and thresholds matched the private ledger. The supervisor decision SHA-256 was `d2a5d7e2e28d6ccbad452fcfb4754897631dbca06be3af4f3d2b13d0fb489c96`.

A memory-only control changed 507 decisions from external-only to no evidence. Removing the feed contribution lowered scores on 63 further scans by at most 0.000651. Neither arm proposed a spark. The control compares this one setup under two input policies. It cannot estimate the value of feeds for other identities.

### Smallest reproduction of the tied match

The [new synthetic test](../../crates/reverie-cli/src/observer/delivery/replay/tests.rs) uses the existing fixed cards. Put both aliases in one paragraph and one alias in another. Both matches are worth 0.65. Swap only the neutral prefixes that determine the stable ordering of distinct origins. Reversing paragraph order alone changes nothing.

| Two synthetic paragraphs | Selected origins | Score at minute 1 | Proposed scans in minutes 0–23 |
| --- | ---: | ---: | ---: |
| `alpha position marker and restart cue` and `beta restart cue` | 1 | 0.64253 | 0 |
| `beta position marker and restart cue` and `alpha restart cue` | 2 | 0.84253 | 22 |

The current [selection rule](../user/PROJECTION.md#handoff-to-the-gate) predicts both outcomes. Each run spent zero wake budget. The test reveals a sensitivity to wording even with equal weights. It does not show that the second fragment is genuinely independent or that the live study missed 22 useful wakes.

```sh
cargo test --locked -p reverie-cli --bin reverie equal_signals_can_select_a_shared_origin_despite_a_distinct_match
```

Formatting and Clippy passed. The locked workspace had 223 passes, zero failures and 14 ignored tests. The [preflight report](M7_READINESS.md#verification-for-the-authorized-study) covers separate Linux process checks. No scoring, approval, live input or threshold changed during the study.

## Conclusions and closeout

| Question | Finding |
| --- | --- |
| Did a real spark reach Codex and return verified feedback? | **Inconclusive.** Only setup ran. |
| Did subsequent decisions reflect that feedback? | **Inconclusive.** There was no delivery feedback to apply. |
| Did a voluntary edit change a later decision? | **Inconclusive.** All changes belonged to setup. |
| Did a later session pursue the same question? | **Inconclusive.** No later session ran. |

The supervisor and gateway exited successfully. Inspection confirmed one released setup, no uncertain writer, no active child or provider socket and no scheduled work. All seven study requests completed. The original interrupted identity remains separate and blocked. Its provider disposition is still unknown.

Private records and review copies remain outside version control for owner review. Deletion is due by **2026-12-24 03:00 UTC** or earlier on withdrawal. No cleanup job was scheduled.

**Offline follow-up.** The [selection and threshold comparison](M7C_EVIDENCE.md) found that picking different tied fragments could resurface setup material. Only two later origins matched, both on the same card. The investigation left the gate unchanged.
