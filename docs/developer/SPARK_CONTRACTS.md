# What would I want my next session to know?

[M9 plan](M9_PLAN.md) · [Roadmap](ROADMAP.md) · [Architecture](ARCHITECTURE.md) · [Three delivered sparks](M7C_LINKED.md)

**M9 in v0.0.2.** The [Linux experiment](REPLAY.md#agent-authored-sparks) implements the two synthetic views, agent-authored rules, review and scoped inspection. The general design below also describes future adapters. Ordinary homes retain their original Markdown, grants and permissions. The YAML and Python examples illustrate the design. The [runnable bundle](../../crates/reverie-cli/fixtures/m9-v1/example.json) uses JSON.

An agent finishes an investigation with a doubt. *Did the reason note help people recover an argument, or did it just give them a better explanation to repeat?* It can already leave that question on a card. We want it to be able to leave two more things.

- A **spark contract** describes what the agent would like to hear when the question resurfaces. It contains its own wording and names the observations that would make the message useful.
- An optional **observation script** recognizes a development the agent cares about. It can remember a comparison, wait for missing evidence or suggest a candidate while the model is asleep.

The two work independently. A normal card match can use a contract without any script. An agent with no contracts or scripts can still encounter an unexpected association. The waking agent decides whether its earlier question is worth pursuing.

## What changes for the waking agent

In [M7c](M7C_LINKED.md#what-arrived-and-was-it-meaningful), the [Codex adapter](../../crates/reverie-cli/src/observer/delivery/harness/codex.rs) sent a fixed instruction followed by the [JSON envelope](ARCHITECTURE.md#42-spark-envelope-draft). Day 3 brought back the approved question about transfer to a new example, a method, a score of 0.800 against 0.700 and one opaque memory reference with `fresh=false`. The results were in the workspace. Codex had to find and compare them.

Imagine that after day 1 an agent had drafted this contract for its existing `fresh-case` card. The wording is illustrative. The original writer left a research note and made no card revisions.

```yaml
card: fresh-case
variant: compare-transfer
view: paired-transfer-v1
template: |-
  I wondered whether the reason note made the explanation easier to repeat.
  If people recovered the argument, I would expect them to apply it after the cue was removed.

  {{inbox}}

  The marker always came first and the drafts differed.
  What would distinguish repeating a cue from recovering the reasoning?
```

Here is the proposed **message within the envelope** on day 3. The surrounding instruction, card, references, score and five outcome choices still travel with it.

```text
I wondered whether the reason note made the explanation easier to repeat.
If people recovered the argument, I would expect them to apply it after the cue was removed.

{
  "since_last_spark": "new",
  "paired_people": 6,
  "explanation": {"marker": 2, "reason_note": 5},
  "transfer": {"marker": 2, "reason_note": 2},
  "same_transfer_successes": "yes",
  "explanation_gainers": 3,
  "gainers_missing_both_transfer_items": 3
}

The marker always came first and the drafts differed.
What would distinguish repeating a cue from recovering the reasoning?
```

The earlier agent supplies the hypothesis and question. Reverie-d supplies the comparison. Attribute both parts explicitly in the envelope and link the comparison to its supporting references. A reader can challenge the hypothesis without having to guess which claims came from the measurements. A recorded `reflect` outcome alone tells us nothing about what the agent believed.

### Where the numbers come from

The [synthetic observations](../../crates/reverie-cli/fixtures/m7-v1/linked.tsv) give the two sets of scores in the same participant order. Three people improved their explanations. All three missed both transfer items. Matching totals alone would be insufficient to establish either the overlap or the identity of the successful participants.

For the [M9 test](M9_PLAN.md#end-to-end-test-with-codex), pin a separate typed fixture derived from the released rows. Check the cohort, order, denominators, binary scores and release times before computing aggregates. The day-1 row supplies historical context only while separately authorized for comparison. It has already aged out of the gate under the [24-hour replay policy](REPLAY.md#timeline-and-authority). Only the day-3 origin supports that wake. Never renew an older observation by including it in a message.

This fixture supplies typed measurements directly. General Markdown does not supply them automatically. A real input adapter would need a reviewed mapping from permitted fields to a specific view. With insufficient coverage, omit optional comparisons or mark them unknown. Withhold a variant that requires unavailable facts. Never treat absent scores as zero.

### What changed since last time

Keep the current `fresh` flag. It means first observed in this decision. A poll followed by a claim at the same instant can legitimately return `fresh=false`.

For each supporting origin, compare the sequence number of its first committed observation with the snapshot at the previous successfully completed spark for this identity. Use the snapshot from that grant, even if the question was different. Keep a separate label per origin in a multi-origin message.

| Proposed `since_last_spark` | When to use it |
| --- | --- |
| `no_prior_spark` | The identity has never completed a spark. Setup alone does not count. |
| `new` | The origin first appeared after the previous snapshot. The day-3 example assumes the comparison history is available. |
| `already_observed` | The origin was observed at or before that snapshot. |
| `unknown` | Missing or pruned history prevents a reliable comparison. |

A preview, poll, expired offer, failed launch or duplicate receipt cannot advance this baseline. The label describes observation history. It cannot establish that the agent read something or that the same facts have never appeared before.

## Who controls the message

The design borrows two ideas from FleeceTide's workspace daemons. An agent can write the rule that proposes a message and the template that frames it. A separate runtime binds the evidence and verifies that the proposal is still current. Reverie-d uses this pattern for open questions across sessions. Business operations, tool selection and automatic approval are outside the contract.

| Decision | Owner of the decision |
| --- | --- |
| What interests me, what do I expect, what would change my mind? | The agent can draft a card and one or more message variants. |
| Which data can be observed, compared, retained and disclosed? | Owner policy and the approved adapter define a bounded view. Permission to observe alone cannot authorize disclosure. |
| Which variant fits now? | A reviewed default for the card or an approved script can select a declared variant and evidence handles. |
| What facts can fill the template? | Reverie-d verifies identity, provenance, coverage, age and field bounds, then computes the view from authorized observations. |
| Should a writer start? | The existing gate and local coordinator retain eligibility, budgets, leases and grant authority. |
| What happens next? | The waking agent may disagree, investigate, draft a revision, defer or leave everything unchanged. |

### Draft, review and activation

Keep contracts separate from the [current card format](../user/PROJECTION.md#approved-card-revisions). Pin each contract to an approved card revision, a versioned view and an exact template. Bind scripts to the variants, input schemas and resource limits they may use. A draft cannot activate itself. Show the reviewer the wording, example rendered messages, evidence scope and replay results. Publish an immutable, inactive revision. Activate only after approval between sessions. On withdrawal or a change to any pin or permission, disable affected work and invalidate stale offers.

Treat the template as attributed content inside the envelope. The adapter keeps its own instructions and output schema. Require exactly one literal `{{inbox}}` slot. Insert one bounded JSON object once, with stable field order and escaping. Reject undeclared fields, other substitutions, excessive size and invalid values. Never interpret inserted data as a template or instructions. Only reviewed original wording may cross the boundary. Exclude source prose, filenames, paths, URLs, upstream IDs, private keys and arbitrary script output.

### From candidate to receipt

1. **Observe.** Assign original identity, channel and time before any matching. Explicit links, aliases and scripts can propose associations independently. Merge support by original roots. Script state and timers supply no extra witnesses.
2. **Select.** Use the shared gate, including habituation once, stable ranking, snooze and budget checks. Silence remains valid. Keep the default card path for cards without contracts. Previewing a message never grants work, trains the gate or changes live state.
3. **Prepare.** Privately bind the selected card, variant, view, evidence and policy revisions. Keep [`inbox/offer.json`](../user/DELIVERY.md#durable-state-and-repairs) limited to the offer ID and expiry. A message is visible to the writer only through a confirmed grant.
4. **Recheck.** At claim, revalidate the winning origins, authority, pins and projected facts. Withdraw resolved work. Hold unverifiable work. Invalidate changed content for a new evaluation. Bind the exact rendered message to the grant. An uncertain grant blocks another writer under the [existing protocol](../user/DELIVERY.md#what-grants-authority).
5. **Respond.** Keep `reflect`, `explore`, `reach_out`, `dismiss` and `defer`. Accept feedback once. Record voluntary edits separately. An approved edit can first affect a subsequent scan.

Use two separate comparisons. For repeated script proposals, compare the question, episode and relevant facts so that a new receipt or poll time alone cannot create novelty. For delivery, verify the exact approved revision and bound content. Preserve genuine new evidence, a deferred issue becoming due and the [known limits of recurrence tracking](RECURRENCE.md). Test suppression in shadow before changing eligibility.

### Inspecting evidence

In M9 the active writer calls `/spark inspect REF` to check a comparison without searching unrelated files. Bind resolution to the current identity, grant generation, winning references and authorized view. Recheck the lease, source version, retention and permission on every read. Return bounded typed details or an unavailable result. A guessed, stale, withdrawn or cross-identity handle reveals nothing. Never give the model a path, credential or general search capability through the handle.

Keep raw material, rendered messages, scripts and inspection results out of the permanent audit export. Apply deletion and withdrawal to derived views, state and indexes. Private study recording needs its own agreement and deadline.

## Observation scripts

An agent can describe a pattern that matters even when no alias matches. For example, it may want to revisit the transfer question only when explanations improve and performance on new examples does not. M9 accepts a bounded [rule language](../../crates/reverie-core/src/sparks.rs). The agent writes up to 16 ordered rules with up to eight comparisons per condition. The first match may save one integer, request a recheck, withdraw a suggestion or select a declared variant. The runtime binds the current supporting reference. The program cannot select arbitrary sources. Missing fields never compare true. The rule interpreter has no loops or host functions. It limits execution structurally and discards results that take over 100 ms. A fault disables the affected script. The [supervisor](../../crates/reverie-cli/src/observer/delivery/replay/m9.rs) checkpoints the pending suggestion, timer and state with the poll. A crashed study remains single-use.

The following pseudocode illustrates the rule in the [example](../../crates/reverie-cli/fixtures/m9-v1/example.json).

```python
def handle(ctx, event):
    result = event.comparison
    if not result.complete or not result.same_participants:
        return
    if result.explanation_gain > 0 and result.transfer_gain <= 0:
        ctx.propose(
            card="fresh-case",
            variant="compare-transfer",
            evidence=event.supporting_refs,
        )
```

The gain in each measure is the number of successes with the reason note minus the number with the marker for the same people. The example yields +3 and 0. A different agent might care just as much about improvement on both measures. It can author a different rule. Silence from one script leaves the other candidate paths available.

Run the handler on bounded authorized observations before lexical filtering. Supply logical time and revision-scoped state. Allow a bounded state update, a request to recheck later, withdrawal of its own suggestion or a candidate with declared references. A timer only asks for a recheck. Missing coverage cannot establish absence or recovery. Commit state and pending suggestions together once per event, including quiet updates. Replaying a claim must not execute the handler a second time.

In the M9 test an approved rule can associate an existing memory origin with one card. The runtime assigns a fixed experimental signal under the source cap, preserves the original observation time and merges duplicate paths before scoring. Pin the signal in the fixture. When a script and the ordinary matcher select the same card and origin, retain a single measurement and report both paths. Keep the selection of a message variant separate from the strength of the match.

Isolate the immutable program from the daemon, workspace, credentials, network, model, shell and arbitrary filesystem access. Bound CPU, elapsed time, memory, state, timers and output. Treat every return value as untrusted. Reject invented evidence, undeclared variants, free-form messages and requests to assign scores, start writers or perform effects. A failed invocation contributes no partial state or candidate. Stop using an unverified revision. Keep the ordinary observation path independent.
