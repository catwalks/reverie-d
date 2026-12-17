# M7c private review worksheet

[Protocol](M7_PLAN.md#how-to-judge-the-result) · [Operator guide](REPLAY.md) · [Offline results](M7_READINESS.md)

**Blank template for a separately approved study.** Work in a private copy outside the repository. Only the owner and designated operator may review the run. Use local identifiers in this worksheet. Keep the exact approved wording in its original envelope. Exclude paths, raw evidence, upstream IDs, private reasoning, credentials, grant proofs and transcripts.

## Conditions and coverage

- Record the reviewed build and fixture digests, approval revision, CLI version and hash, model, effort, provider limits, permitted artifacts, reviewer and deletion deadline.
- Identify the starting lexicon digest, approved and rejected setup cards, initial notes and relationships. Keep setup changes separate from post-spark work. Record differences from the [fixed offline lexicon](../../crates/reverie-cli/fixtures/m7-v1/offline.json).
- Record mixed permission, start and end UTC, actual elapsed and paused seconds, scheduled scans out of 10,080, virtual coverage out of 604,800 seconds and last trustworthy scan. List any incomplete periods and each observation-only interval with its cause.
- Count reserved requests, completed responses and failures separately. If recording is approved, compare per-request usage in `response-K.jsonl` to CLI session totals. Use a single source for each sum. Mark unavailable quantities, including charges, unknown.
- Link the applicable [offline decision checks](M7_READINESS.md) by revision. For a new failure give the smallest sequence, expected and actual behavior, severity and disposition. Stop on a timing, authorization, identity, accounting, isolation or writer-safety breach.

## Rate the input first

Use `envelope-N.json` before inspecting the outcome when possible. Do not send the rating to the actor or the feedback channel. Record whether the score was given before or after seeing the outcome. Distinguish what the actor could see from the hidden schedule, publication metadata and evaluator labels.

| Generation | Issue, approved cards and wording reference | Score / threshold | Channels, opaque refs and freshness | Clear question? | Why now? | Distinguishable from an old spark? | Usable next step? | Rating and timing | Missing detail |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| | | | | | | | | | |

Use **actionable**, **partly informative**, **insufficient** or **unclear**. A repeated claim scan can make every reference look old. Judge what was actually conveyed. An available input file does not prove that it was read.

## One row per reservation

Use `report.json`, the private timeline and post-stop `replay inspect`. When available, cross-check `recordings/N/input.json` against the exact envelope and `output.json` against the stopped workspace. Link visible messages and tool results to their generation and request numbers. Leave the private text in place. Link virtual offset, offer, spark and generation. Include initialization separately. Explicitly identify a failed start, lost confirmation or missing result. If the actor never ran, leave action evidence unknown. Keep duplicate receipt attempts separate from accepted feedback.

| Generation and virtual time | Offer / spark | Trigger and input rating | Debit and daily spend | Launcher / confirmed start / exit | Observed work or unchanged | Outcome / receipt | Effective changes | Later use |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| | | | | | | | | |

Count silent scans, proposals, changed or repeated issues, suppressed candidates by reason, expired offers, grants, actual starts, failures, timeouts, receipt retries and any limit violations. Verify one initialization at most, at most seven spark reservations, at most two each UTC day and one debit per spark grant. Check initialization and spark receipts separately.

## Trace later use

For each post-setup change, identify the originating generation and changed note or approved card. Record additions, edits, closures, removals, changed relationships, reviewer disposition and effective time. Separate no draft, rejected draft, unreviewed draft, activated revision and later match. Distinguish automated syntax counts from observed pursuit.

| Originating generation / change | Later candidate / reference | Winner with edit | Winner with previous revision | Linked grant | Evidence of later follow-up |
| --- | --- | --- | --- | --- | --- |
| | | | | | |

Use the one-edit replay in `reuse`. A changed winner at fixed prior state establishes dependence at that decision. It does not reconstruct an entire alternative history. Mark a read or action unknown unless there is independent evidence. The outcome `explore` by itself is insufficient.

## Conclusions and disposal

For each question choose **observed**, **absent under tested conditions** or **inconclusive**. Cite the relevant rows and identify uncertainty. A run with no real spark leaves live delivery unestablished.

1. Did a real spark grant reach Codex and return verified feedback?
2. Did a subsequent gate evaluation apply that feedback?
3. Did a voluntary note or approved card revision change a later decision?
4. Did a later session pursue the same question?

Document the last writer status, reconciliations, provider effects, absence of scheduled work and disposal confirmation. Follow the [closeout procedure](REPLAY.md#stop-and-closeout), including private copies and gateway retention. Keep only explicitly permitted conclusions. One identity cannot establish frequency, general usefulness or long-term reliability.
