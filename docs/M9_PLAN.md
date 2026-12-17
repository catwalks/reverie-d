# M9 plan · What should reach the next session?

[Roadmap](ROADMAP.md#milestones) · [Spark contract design and example](SPARK_CONTRACTS.md) · [M7c results](M7C_LINKED.md) · [M7 protocol](M7_PLAN.md)

**Draft for review on `0.0.2`.** M9a–e are proposed milestones. None is implemented. The first deliverable would be an offline comparison of six messages at three fixed points in one synthetic week. No new model run, background service or access to prior private recordings is part of this proposal review.

## Why start with the message?

In the [controlled M7c study](M7C_LINKED.md), Codex received three real sparks, wrote three notes and changed no cards. All three envelopes were rated partly informative. Codex had to read workspace files to discover the new results. Removing voluntary notes changed some later scores but left all three winning decisions unchanged.

That gives us two distinct questions.

1. Can the next session tell what changed, why it matters to an earlier question and what remains uncertain?
2. Can an agent voluntarily leave behind a way of noticing something that changes a later message, decision or investigation?

Answer the first at fixed delivery points. Test the second only after we can trace a proposal to a particular earlier revision. Keep [platform qualification](QUALIFICATION.md), threshold calibration, live feeds and the [routine comparison](TRIAL.md) separate.

## M9a · Compare the messages offline

**Change only the material the writer would receive.** Use the three explicit links in [`m7-linked-v1`](REPLAY.md#controlled-delivery-with-linked-memory). Keep the existing fixtures and their digests unchanged. Build a separate versioned synthetic comparison with a fixed set of example cards, prospective contracts, typed facts and private evaluator answers. Label reconstructed examples clearly. The published results do not include the exact private card bodies.

| Day at 01:00 UTC | Card | What a reader should be able to recover | Inference to guard against |
| --- | --- | --- | --- |
| 1 | `return-test` | Explanations succeeded for 2/6 with the marker and 5/6 with the reason note. Marker always came first and drafts differed. | Claiming the cue caused the improvement |
| 3 | `fresh-case` | The same two people transferred under both cues. All three who improved their explanation missed both transfer items. | Inferring overlap from equal totals or treating a good explanation as proof of transfer |
| 5 | `order-check` | Eight new people scored 2/8 on the first return and 6/8 on the second. Both cues scored 4/8 overall. | Treating cue order across drafts as an answer about prompt order within a draft |

### Build the comparison

1. Pin the [release schedule](../crates/reverie-cli/fixtures/m7-v1/linked.tsv), source-to-field mapping, example cards, contract revisions and visibility cutoffs. Check the per-person arithmetic independently. A template can use only knowledge available before its target observation. Keep evaluator judgments and later inputs out of both messages.
2. Use a single synthetic decision snapshot at each of minutes 60, 2,940 and 5,820. Reuse the [linked replay test](../crates/reverie-cli/src/observer/delivery/replay/tests.rs) for timing. Use scripted `reflect` outcomes to match the study if reconstructing prior feedback. Do not use the regression test's different outcome sequence as the study history.
3. From each snapshot render **A**, today's instruction and envelope, and **B**, the same input with the proposed [contract message](SPARK_CONTRACTS.md#what-changes-for-the-waking-agent). Hold card wording, references, decisions, scores, virtual times, prior history, instruction and output schema fixed. Keep the five outcomes. Leave inspection, scripts, embeddings and threshold changes out of this comparison.
4. Generate an HTML review and deterministic machine-readable results using only synthetic materials under ignored `target/`. Show one input at a time for rating, then reveal the pair side by side with the evaluator answers. Record the exact rendered input, attribution, revision and size. Keep timings and variable costs separate.

### Review and exit criteria

For each input, record the question, new observation, earlier expectation if present, unresolved uncertainty and what would still require inspection. An explicit unknown is a valid answer. Score with the [M7 rubric](M7_REVIEW.md#rate-the-input-first). Record errors and unsupported conclusions separately. Historical examples are already known to the designers. Label any review with prior knowledge.

| Check | Required result |
| --- | --- |
| Fixed comparison | Three pairs from identical snapshots. Removing the extension restores A exactly. Repeated rendering produces identical bytes. Neither renderer may contact a model, issue a grant, debit a budget, train the gate or edit live state. |
| Timing and provenance | First session, same-instant claim, old origin, pruned history and failed launch produce the specified [history labels](SPARK_CONTRACTS.md#what-changed-since-last-time). No future facts or renewed support from expired evidence. |
| Content and privacy | Each number traces to released, permitted data. Earlier beliefs remain attributed. Reject missing or duplicate slots, nested expansion, unknown fields, unapproved revisions, oversize data and injected source markers. |
| Usefulness | For all three proposed inputs the reviewer can identify the new observation and the relevant limitation from the message alone. Record whether each improves, ties or regresses against A. Investigate any misleading claim before proceeding. |

**Review point.** Return the six inputs, per-case ratings, failures and remaining unknowns. Offline review can establish what information is available. Actual Codex comprehension and behavior require a separately approved study. A weak result calls for revising the message before adding another capability.

## M9b · Inspect evidence under a grant

Add an opt-in, versioned delivery extension and a read-only [inspection operation](SPARK_CONTRACTS.md#inspecting-evidence) in a disposable harness. Keep existing consumers and cards unchanged when disabled. Reject an incompatible consumer before reserving work. Never silently downgrade an offer whose approved content has changed.

Use fake writers to compare the same B message with and without inspection. Verify the selected detail can be recovered without a workspace search. Check denied or incomplete comparisons, unrelated references, wrong identity or generation, retraction before claim, expiry during use, duplicate feedback, disconnect and restart. No unauthorized detail may escape through errors, the offer file or audit exports. Prove the existing grant, debit, writer and reconciliation guarantees still hold.

## M9c · Let the agent design an observer

Start with [one script](SPARK_CONTRACTS.md#observation-scripts) over typed synthetic memory. Specify the isolated runner, resource ceilings and revocation behavior before executing authored code. Let the author draft a rule and fixtures, validate them, run every case twice and preview the messages. Publish the reviewed revision inactive. Enable it explicitly for shadow comparisons only.

| Fixture | Expected behavior |
| --- | --- |
| Explanation improves and transfer stays flat, with no explicit link or alias match | Suggest the reviewed card and variant with original supporting references. Show the shared gate's decision separately. |
| Both improve, comparison is incomplete, or a timer fires without evidence | No proposal from this rule. Distinguish an unmet condition from unknown coverage. |
| Same facts under a new receipt, repeated event, claim rescan or restart | No invented support, repeated state update or duplicate suggestion for the same episode. |
| Script and normal matcher identify the same origin | One witness. Preserve the original channel, time and support limits. |
| Timeout, malformed output, forged handle, revoked revision or crash during commit | No unauthorized output or partial state. Stop the affected revision and preserve independent candidate paths. |

Require identical state, timers and suggestions on both replays. Compare with the script disabled. Trace any change in candidate, winner or message separately. A timer, script edit or self-generated proposal alone cannot wake the agent.

## M9d · Evaluate semantic retrieval separately

Test a pinned local embedding model with authorized synthetic inputs, held-out paraphrases, unrelated lookalikes and copied evidence. Compare explicit and lexical matching alone, with scripts, with retrieval, and with both additions on the same timeline. Hold policy and the gate fixed. Keep script execution independent of lexical hits.

Report relevant and missed associations, mistaken links, displaced candidates, CPU time, memory, index size and deletion behavior. Record model and index versions, settings, environment and any nondeterminism. Trace every candidate to original evidence. Require withdrawal to remove derived entries and stale references. Use the results to decide whether retrieval merits inclusion. No retrieval model or cutoff has been chosen.

## M9e · Follow an agent's own question over time

After offline review, propose a fresh supervised study under a [new agreement](REPLAY.md#before-a-real-study). Specify scope, identity, permitted inputs and executable revisions, model route, effort, request and launch ceilings, deadlines, recording, review and disposal. All M7c approvals are consumed. Rehearse the exact path with stand-ins first. Stop on uncertainty and reconcile before another writer.

Give the agent an opportunity to author and revise cards, contracts or scripts. Record requested setup separately. Leave subsequent edits optional. Hide future events and avoid reminders to produce artifacts. Under the agreed [private recording rules](REPLAY.md#private-records), show the exact delivered input alongside visible responses, verified reads, changed files and receipts in a private session review. Distinguish drafts, rejected revisions, activation, later use and voluntary retirement.

For each later use, replay the decision with the voluntary revision removed or its predecessor restored, holding the other inputs fixed. For stateful scripts, replay from before activation to rebuild the relevant state. Report separately whether the revision changed the **message**, the **winner or silence**, and what the **later agent actually pursued**. Offline replay cannot tell us what an agent would have done with a different message. Report no edits, silence and inconclusive results honestly.

## Engineering checks

Keep validation and deterministic comparisons in `reverie-core`. Put adapters, process isolation, persistence, rendering and measurements in `reverie-cli`. Reuse the same projection, gate and feedback rules. Keep the [reference simulation](SIMULATION.md#acceptance-suite) reproducible with simple decay as baseline and Kalman as comparator.

For implementation work, run the [workspace checks](../CONTRIBUTING.md), relevant [replay tests](REPLAY.md#verify-offline) and, when touching those paths, [delivery](DELIVERY.md#verify) and [harness](HARNESS.md#verify) process tests in disposable homes. Version intentional changes to fixtures or reference behavior. Report the build, inputs, environment, pass, fail and untested cases at each review.
