# M7 test plan for accelerated replay and supervised Codex wakes

[Roadmap](ROADMAP.md#revised-m7-experiments) · [Simulation](SIMULATION.md) · [Paired observation](EXPERIMENT.md) · [Delivery](DELIVERY.md) · [Codex harness](HARNESS.md)

**Three real sparks delivered and reviewed · 2026-12-17.** The [controlled study](M7C_LINKED.md) recorded three accepted outcomes, three voluntary notes and no changes to the approved cards. A note affected later scores. No note changed the winning card.

**M7c is closed.** This page records the protocol used for those studies. The proposed [M9 plan](M9_PLAN.md) takes the linked week as a baseline for comparing what reaches the agent. It starts offline. No prior study, identity, recording permission or launch allowance carries forward.

**Earlier weeks.** After the [first attempt stopped](M7C_RESULTS.md), the owner authorized a separate live adapter check and a fresh synthetic mixed study. The [week report](M7C_WEEK.md) covers 10,080 quiet scans. A [separate offline comparison](M7C_EVIDENCE.md) tested evidence selection and threshold sensitivity. The [128-phrase comparison](M7C_LEXICON_128.md) covers an interrupted study and a complete fresh week with shorter phrases. No memory change matched the new cards. The [readiness report](M7_READINESS.md) covers the offline checks on `0.0.2`. All study approvals are consumed.

## What we want to learn

1. **Restraint.** When memory and external evidence change over time, can we find a serious error in how Reverie-d selects, suppresses, delays or repeats a wake?
2. **Information value.** Does the actual spark envelope give Codex enough context to do something useful? Which missing detail would have changed its response?
3. **Continuity.** Does Codex voluntarily leave a question, note or lexicon change that affects a later decision? Does a later session pick up that question?

The third question motivates the real run. A grant and a receipt demonstrate delivery. An agent-authored change that influences a later decision provides stronger evidence of continuity. We will report these separately.

Both earlier M7b rounds stopped early. Their identities, histories and permissions stayed separate, with their own cleanup agreements. Each M7c study used synthetic materials and a new disposable identity. M7 held lexical matching, explicit card relationships and simple decay fixed. It deferred embeddings, learned relationships, comparative claims about semantic discovery, the [routine wake comparison](TRIAL.md) and further [M8e reliability work](QUALIFICATION.md).

## Review sheet

The studies used Codex CLI with `gpt-6.2-sol` at medium effort, the existing ChatGPT sign-in through an isolated adapter and a ceiling of 64 model requests per study. The designated operator reviewed exact revisions independently of the writer. The [operator guide](REPLAY.md) describes the execution and recording controls. No earlier pilot authorization carries forward.

| Decision | First-run protocol |
| --- | --- |
| Order | M7b-1 clock → M7b-2 offline checks → M7c supervised loop |
| Timeline | Seven virtual days, starting at 00:00 UTC on a fixed synthetic date. End is exclusive |
| Materials | 24 scripted memory changes and 70 feed deliveries, including copies and noise. Agent-authored changes counted separately |
| Physical time | Up to 3,600 seconds for the real run, including initialization and review pauses. Reserve time to stop safely |
| Codex | One fresh identity, one initialization launch, up to seven spark launches, at most two per virtual UTC day |
| Execution | At most 180 real seconds per invocation, one writer at a time. No automatic launch retries |
| Feed input | Separate opt-in for synthetic mixed evidence in the isolated experiment only. External-only delivery remains blocked |
| Lexicon | Codex authors drafts. An independent reviewer can approve exact revisions between sessions. No required edits |
| Review and retention | Owner and experiment operator only. Expanded private recording was authorized for the agreed run. Dispose of private run artifacts within seven real days of startup, earlier on withdrawal |
| Approval | Owner reviews this plan and specifies the authorized scope before work begins. Record the approved revision, model, effort, usage ceiling and permitted artifacts before the first real launch |

The time and launch limits are ceilings. Zero proposals, launches or edits are valid observations. A run with no real spark cannot establish that the live loop works. Do not force a wake, extend the window or tune the inputs to obtain one.

## M7b-1 Experiment clock

The [existing simulator](SIMULATION.md) supplies virtual timestamps to synthetic projected signals. The [experiment runner](REPLAY.md#offline-commands) extends that control to time-ordered Markdown and feed snapshots and a separate coordinator. Linux supports a paced process rehearsal. Normal homes, login services and host clocks keep their current behavior.

| Time domain | What it governs |
| --- | --- |
| Virtual experiment time | Input visibility, original publication times, memory first sight, scheduled scans, grace, expiry, activation decay, habituation recovery, offer lifetime, cooldown, snooze, failure backoff and daily budget boundaries |
| Real elapsed time | Process supervision, lease renewal and expiry, IPC timeouts, launch duration, total run limit and operator stop |
| Real calendar time | Authorization window and private artifact deletion deadlines. Changing the experiment clock cannot extend either |

Keep the existing deterministic core free of I/O. The runner supplies coherent wall and elapsed readings to the same projection, gate, coordinator and feedback logic. Never alter the system clock, re-date old evidence or expose a clock override to an ordinary home.

### Two ways to play the same timeline

- **Event-driven replay** advances directly to the next scheduled input, scan or relevant deadline with no physical wait. Preserve intervening decisions, expiry and budget changes. Start with the full 60-second virtual scan schedule. Skip empty intervals only if equivalence has been demonstrated. A jump by the driver must not create an artificial suspend or restart.
- **Paced replay** spreads the same seven days over about one real hour. The nominal ratio is 168×. Freeze virtual time during initialization, a pending claim, active execution, feedback settlement and card review. Continue enforcing real leases and deadlines. Recompute the pace from remaining virtual time and available real time after each pause. Record achieved coverage. End partial if the remaining work cannot fit safely.

At each virtual instant, apply due expiry and policy boundaries, expose all scheduled input changes in stable sequence order, then scan the resulting snapshot once. Revalidate a claim against the same instant. Commit feedback once, release the writer and stage approved changes for the next scan. Never make the agent's output evidence for its own triggering decision.

### Clock acceptance checks

| Check | Expected evidence |
| --- | --- |
| Seven-day horizon | 604,800 virtual seconds and 10,080 scheduled one-minute scans in a complete run. Claims and renewals do not add scheduled scans |
| Aging | A lone 0.80 signal is 0.40 after one hour. A copy does not refresh it. The initial fragment supplies no evidence at 24 hours |
| Boundaries | Compare just before, at and after expiry, grace, snooze, cooldown and UTC midnight. A retained article keeps its publication age through replacement |
| Clock isolation | A real lease can expire while virtual time is frozen. A real stop is honored during a pause. Changing replay speed cannot consume or extend a real execution timeout |
| Equivalence | On a short fixture with scripted outcomes, compare ordinary timing, event-driven and paced decisions. Repeat the full deterministic replay and compare normalized decisions, grants, debits and receipts. Exclude variable cost data, random handles and secrets |

## Shared seven-day materials

Freeze a versioned event list, initial synthetic history, initial identity brief and separate evaluator labels **before Codex initialization**. Record their digests. Each event has a virtual arrival time, stable order, channel, operation, source identity, original occurrence time where available and a payload. A replacement describes exactly what remains visible. Agent edits go into a separate writable area so a later scripted snapshot cannot overwrite them.

The synthetic identity studies memory and continuity across interrupted work. Its initial history contains an unfinished investigation and unrelated everyday tasks. The table describes the evaluator's schedule. At each wake Codex can see the released memory, its own work and the approved envelope. Keep raw feed snapshots outside the workspace so they cannot supply missing context through a side channel. Keep future material, expected outcomes and diagnostic scores outside its workspace.

| Virtual day | Memory changes | Feed deliveries | Purpose |
| --- | ---: | ---: | --- |
| 1 | 5 | 8 | Revisit an interrupted task, introduce an independent clue and establish ordinary background noise |
| 2 | 5 | 10 | Open a question about forgetting, then introduce a related publication and a mirror |
| 3 | 4 | 10 | Close an unrelated task and introduce contradictory findings. Include a misleading keyword match |
| 4 | 0 | 20 | Leave scripted memory unchanged through a long gap. Send a burst of noise and repeated titles |
| 5 | 5 | 10 | Add genuinely new support for an older question and a relevant paraphrase without matching aliases |
| 6 | 0 | 6 | Leave room for voluntary agent changes. Release a preselected clue without adapting it to the agent |
| 7 | 5 | 6 | Resolve selected tasks, revisit an old topic and check the final budget boundary |
| **Total** | **24** | **70** | Count arrivals separately from independent origins |

Use changing local RSS or Atom snapshots. Preserve publication time and provenance across copies. Include stale and future-dated entries. No live fetching, real account memories, host sensors or future knowledge. Do not relabel a headline or its known derivative as independent memory. Use the same scripted timeline across runs. Report differences in initial lexicons, agent edits and feedback when interpreting results.

## M7b-2 Fast decision checks

**Target duration of minutes, no model calls.** Use a fixed, reviewed test lexicon with known aliases and relationships so each mechanism has a reachable test case. Keep it separate from the Codex-authored lexicon. Use small targeted fixtures for boundary cases that the week does not exercise.

1. **Paired observation.** Compare memory alone and memory plus feeds on the same scans using [paired observation](EXPERIMENT.md). Record additions, losses, changed targets, repeated polls, pruning and rejection reasons. No grants, debits or training.
2. **Scripted delivery.** In a separate disposable instance, use a fake consumer to exercise real coordination and known outcomes. Apply feedback only after a simulated grant. Check the memory-only path first. Exercise the isolated mixed path with fake writers before enabling it for Codex.

| Challenge | What to check |
| --- | --- |
| Silence, unrelated noise, checked tasks, conflicting cards | No unsupported grant. Report misleading lexical matches separately from policy violations |
| 100 copies, syndicated titles, feed echoes and one fragment matching two cards | No invented independent support, fresh age or pair bonus |
| A fresh clue after an old task, then a second clue after expiry | Explain the difference between new independent support and replay. External evidence alone cannot win |
| Several strong candidates, simultaneous events and near ties | At most one winner per decision. Stable ordering among eligible candidates. Explain why a stronger ineligible candidate lost |
| Same issue via a different card pair | Use the [recurrence comparison](RECURRENCE.md) to flag repeated grants on unchanged origins. Distinguish a policy gap from a duplicate debit |
| Repeated dismissal, exploration and a three-day deferral | Check threshold movement, habituation, recovery, and the deferred issue before and after its deadline. Unrelated topics remain eligible |
| Burst around midnight, busy writer, expired offer and duplicate feedback | Check cooldown, daily reset, independent run cap, single writer, one debit per grant and one accepted update per outcome |
| Missing result or uncertain writer | Preserve the debit. Block subsequent writers until the original execution and effects are reconciled |

For each failure, save the smallest reproducing sequence, expected decision, actual decision and severity. Block the real run for a breach of authorization, evidence identity, timing, accounting, isolation or writer safety. Record quality limitations and untested cases without expanding this into a calibration project. Optional 30- and 365-day synthetic sweeps may follow if inexpensive. Neither is required for M7c.

## M7c Supervised Codex loop

**Primary experiment.** Can a real Codex session use a spark, leave something behind by choice and affect a later session? One disposable workspace persists across ephemeral Codex sessions. The normal [Codex adapter](HARNESS.md) already supports one supervised spark. The timed driver, synthetic mixed delivery and behavioral measurements are implemented on the development branch. The [stand-in rehearsal](M7_READINESS.md) exercises the process path. The [first live attempt](M7C_RESULTS.md) ended during initialization. The [four-card study](M7C_WEEK.md) and the [short-phrase study](M7C_LEXICON_128.md) completed their timelines without a proposal.

### Expanded lexicon study

The owner requested a separate full study on the same synthetic week with a specified topic and at least 128 lexicon entries. Use the [expanded setup brief](REPLAY.md#choosing-a-setup-brief) for that study only. Keep the isolated provider, reviewer, private recording, usage limits, mixed policy, evidence rules, 0.700 baseline and spark instructions fixed. Start with an empty notebook area and a fresh approval. No previous identity or authority carries over.

After a gateway interruption, the owner approved one new study with the same topic and a request for distinctive two- or three-word phrases. Use a fresh identity and separately pinned short-phrase brief. Keep the earlier supervised portion and offline continuation separate in the report.

Count a distinct multiword alias once after normalization. Exclude cross-card ambiguity and check that each phrase can match its intended card in eligible text. Count approved cards separately. Record setup-only support, new matches after setup and any delivered spark, including whether a voluntary change affects a later decision. A fresh writer and a different brief can change interests, notes and relationships together. This comparison cannot isolate vocabulary size alone.

### Controlled delivery study

The [results and session review](M7C_LINKED.md) cover a full cycle using deliberately matching material. Test what the writer receives and does after delivery. Use the [linked memory schedule](REPLAY.md#controlled-delivery-with-linked-memory) in a fresh study with the same isolated provider, real limits, private recording and independent review. Use three stable question IDs in place of an alias-count target. Release the synthetic observations on their predetermined dates. Advance the virtual clock without pacing waits between scans. There are no feeds in this variant.

Keep the normal score, claim, spark instructions and feedback rules. Rate each envelope before looking at the response. Distinguish an observation available in the workspace from a verified read. Distinguish a note edit, a proposed card edit, its approval and any later effect on the gate. A deliberately linked trigger supplies no evidence about natural matching quality.

### Before the first launch

- Pin the build, model, effort, CLI version, approved executable, time policy, usage ceiling and artifact permissions. Verify that the supervisor can enforce launch counts and the real deadline independently of the simulated day. Leave ordinary services, schedulers and other identities untouched.
- Keep the coordinator database, approval table, hidden future events and evaluator outside the writable workspace. Limit access to synthetic inputs and this identity's working files. Use a disposable environment with no unrelated secrets. Only the approved model adapter may access its credentials and contact the model provider. Disable search, notifications, publishing, background jobs and external tools.
- Rehearse the exact delivery path with a stand-in, including the stop control, failed launch, malformed outcome, duplicate receipt, expired lease and unauthorized revision. Verify that the existing [reference suite](SIMULATION.md#acceptance-suite), [delivery tests](DELIVERY.md#verify) and [harness tests](HARNESS.md#verify) still pass.
- **Mixed delivery requires an explicit experiment permission.** In ordinary homes [feeds](SOURCES.md) remain observation-only. The [envelope builder](../crates/reverie-core/src/projection/mod.rs) can include external support only on the isolated synthetic path. Verify independent memory support at evaluation and claim, true channel labels and age, and rejection of external-only candidates even above threshold. Keep source prose, paths, URLs and upstream IDs out of the envelope and audit export. Never route a feed through a memory file to bypass this restriction. If unavailable, report the mixed test as blocked.

### Initialization and voluntary edits

Give Codex one initialization session with a short identity brief, the synthetic past, local usage documentation and a description of the writable areas. Ask it to choose interests, identify unresolved questions, organize its memory and draft its initial lexicon and relationships. Record the starting snapshot separately. These requested setup edits do not count as spontaneous behavior.

Review and pin the initial cards before the first virtual scan. Keep the scheduled inputs fixed even if the initial lexicon misses them.

Tell it once that it may maintain notes, questions and lexicon drafts, or leave them unchanged. For later wakes, use the standard spark instruction and approved envelope. No recurring reminders to write, research, create cards, justify a choice or continue a particular topic. Avoid prompts that reveal the evaluator's expected answer.

Keep the agent's notes and proposed cards separate from the active approval table. The owner or a separately designated reviewer can accept or reject exact card revisions under the [existing pinning rules](PROJECTION.md#approved-card-revisions). Record the proposed change, disposition and effective virtual time. Never silently rewrite a draft to match the schedule. Activate approved changes only between sessions after rechecking policy and invalidating stale offers. Unreviewed drafts remain inactive. A card cannot grant input, execution or notification rights.

### Each opportunity

1. Apply the due synthetic changes and any eligible agent-authored material. Evaluate the actual gate. Record silence and suppressed candidates as well as proposals.
2. For a valid offer, check remaining real time, cost, launch slots, writer status and owner authorization. Freeze virtual time before claiming the exact offer through the supervised path. Recheck evidence and policy at claim time. A proposal or an expired offer consumes no wake budget.
3. Record the committed grant and debit separately from actual process start. Deliver the approved envelope to Codex. Let it decide whether to act. Keep the five existing outcomes and their validation rules.
4. Observe permitted actions and file changes. Wait for the writer and its children to stop. Commit a verified outcome once, or record a failure under the [delivery rules](DELIVERY.md). Only accepted delivery feedback changes future scores.
5. Compare the workspace before and after. Distinguish scripted, initialization, voluntary and reviewer changes. Resume the timeline with the new state. Log when a later candidate actually uses an agent-authored origin or approved revision.

### Limits and stops

- Allow one initialization attempt and at most seven spark attempts, with at most two per virtual UTC day. Count a reserved attempt before dispatch, including a failed launch. Keep a separate run-wide counter that survives virtual midnight. Never refund a committed grant or spend an extra slot on a receipt retry.
- Use a 180-real-second maximum per invocation. Before dispatch, reserve its full timeout plus a shutdown margin inside the one-hour window. Stop issuing launches when time, usage or slots run out. If safe, finish the remaining scans without delivery and label that interval separately.
- On an operator stop, loss of isolation, incorrect clock, unaccounted debit, unauthorized input or uncertain writer, halt dispatch immediately. Stop supervised work safely, preserve the minimal evidence needed for reconciliation and follow the existing recovery protocol. No unattended restart or replacement writer. Mark incomplete intervals and record the last trustworthy virtual instant.

## How to judge the result

Capture a private timeline with virtual time and actual elapsed time. Link a decision to its offer, grant, process start, outcome and receipt by local identifiers. Keep grant proofs, credentials, raw source text and private reasoning out of reports. The [private records](REPLAY.md#private-records) include launch confirmations, receipts, file changes and one-edit comparisons. For this study, record exact study instructions and envelopes, workspace snapshots before and after, visible responses, observable tool calls and results, elapsed times and measured usage. Discard raw streams, hidden reasoning, credentials and upstream identifiers. If a read or action cannot be verified, mark it unknown.

| Question | Evidence for the reviewer |
| --- | --- |
| What did Codex receive? | Exact approved card wording, issue, score, threshold, channels, opaque references and freshness flags in the delivered envelope. Distinguish what the operator knew from what Codex could see |
| Was the input meaningful? | Independently rate the envelope as actionable, partly informative, insufficient or unclear. Record whether it identified a question, explained why now, distinguished an old spark or supplied a usable next step. Rate before inspecting the outcome where practical |
| What did Codex actually do? | Structured outcome, observable reads or tool actions where available, changed files, new questions, closed tasks and unchanged workspaces. A choice of `explore` alone provides no evidence of exploration |
| Did it maintain its lexicon? | Separate drafts, approvals, activations and later matches. Count additions, edits, removals and changed relationships. Distinguish a lack of proposals from a lack of approvals |
| Did a later choice depend on that work? | Trace an authored note or card to a later candidate, grant and observable follow-up. Replay that decision offline with the change removed, holding the prior state and other inputs fixed. Record whether the winner changed |
| Did restraint hold? | Scheduled scans, proposals, repeated issues, grants, actual launches, rejections, duplicate attempts, debits, failed starts, timeouts, missing outcomes and any limit violation |

### Required report

1. **Run conditions and coverage.** Include build and fixture versions, initial lexicon digest, execution settings, limits, virtual coverage, elapsed time, pauses, omissions and measured usage where available.
2. **Decision checks.** Give pass, fail or untested for each offline case, with a short reproduction for serious failures. Report false lexical associations and misses as examples.
3. **One row per actual wake.** Show the trigger, information available to Codex, action evidence, receipt, durable changes and any later reuse. Include empty results, failed grants and suppressed opportunities separately.
4. **Separate conclusions.** State whether a real grant reached Codex and returned valid feedback, whether subsequent decisions reflected it, whether a voluntary edit affected a later decision, and whether a later session pursued the same question. Mark each as observed, absent under tested conditions or inconclusive.
5. **Closeout.** Confirm no active writer or scheduled work remains. Keep local comparisons under ignored `target/` and private identity state outside the repository. Remove disposable data on the approved real-time schedule. Retain no raw transcript by default.

One observed chain from spark to voluntary change to later investigation would demonstrate feasibility in this setting. A single accelerated identity cannot establish frequency, general usefulness or long-term reliability. Use the findings to decide which single change deserves a later comparison against this baseline.

## Follow-up after the linked study

The [input review](M7C_LINKED.md#what-arrived-and-was-it-meaningful) found three partly informative envelopes. Every claim reported `fresh=false` because its preceding poll had already seen the new origin. An opaque reference could not locate the released observation for the writer. Codex used the workspace to recover the missing context.

The first proposed change is the [message itself](SPARK_CONTRACTS.md#what-changes-for-the-waking-agent). [M9a](M9_PLAN.md#m9a--compare-the-messages-offline) compares both formats against the same synthetic snapshots. It keeps the M7 fixtures intact and separates the reader's judgment of the message from any future test of Codex behavior. M7c provides no result for scripts, embeddings or agent-authored contracts.
