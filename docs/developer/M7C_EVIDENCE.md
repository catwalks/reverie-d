# M7c · Why did the week stay quiet?

[Supervised week](M7C_WEEK.md) · [Subsequent 128-phrase studies](M7C_LEXICON_128.md) · [Gate rules](../user/PROJECTION.md#handoff-to-the-gate) · [Offline tests](../../crates/reverie-cli/src/observer/delivery/replay/tests/selection.rs)

**Offline investigation · 2026-12-17.** Keep the 0.700 threshold for now. The four approved cards recognized only two new origins in the scheduled week. Both supported the same card, more than eight hours apart. Changing how ties are resolved would only have resurfaced setup material. Lowering the threshold to 0.650 would have let one new memory trigger a proposal on its own.

All seven model requests in the supervised week belonged to one setup session. Reverie-d ran the 10,080 scans locally. It never sent Codex another prompt. This investigation made no model requests, issued no grants and changed no runtime behavior.

## Why the setup did not trigger a spark

The [selector](../../crates/reverie-core/src/evidence.rs) uses one strongest signal per card and timestamp. Equal signals are ordered by origin. In a fresh Markdown scan, the order of the normalized fragments affects assignment of those origins. The [gate](../../crates/reverie-core/src/gate.rs) rejects a pair supported by only one selected origin, even at a lower threshold.

The only linked pair had three equally strong memory fragments in one setup note. Each check below denotes a 0.650 match at virtual minute zero. The descriptions summarize the review without reproducing the private text.

| Fragment in selection order | Card A | Card B | Review |
| --- | --- | --- | --- |
| 1 | ✓ | ✓ | Proposed a way to resume unfinished work |
| 2 | ✓ | | Retold an earlier difficulty |
| 3 | ✓ | ✓ | Applied the proposal to a hypothetical repair |

Both cards selected fragment 1. At minute one, after startup grace, each scored 0.64253. They received no pair bonus. The same choice persisted until expiry at 24 hours.

**Would choosing different fragments help?** Three choices for A and two for B give six assignments. Two use the same fragment twice, leaving four with distinct origins. I tested all four on each of the 1,439 day-1 scans after startup grace. On a temporary copy I masked competing ties for those two slots and ran the ordinary scorer again. The signal, time, expiry, channel and activation of each card stayed fixed.

| Selection at 0.700 | First score after grace | Proposal minutes | Distinct windows |
| --- | ---: | ---: | ---: |
| Current rule | 0.64253 | 0 | 0 |
| Accept any two different top fragments | 0.84253 | 22 | 1 |
| Require an independently verified second observation | 0.64253 | 0 | 0 |

The last row applies a reviewer judgment. All four alternatives combined material from the same setup session. The remembered difficulty had no independent second result to corroborate it. I could not verify independent support for any assignment. Sharing a file alone would be insufficient grounds for rejection.

All 5,756 trials agreed within each minute. The 0.20 bonus would have produced one continuous window on day 1 from 00:01 through 00:22 UTC. No later input contributed. Removing just fragment 1 from a scratch replay produced the same window under the current rule. Removing just 2 or just 3 kept the week quiet. This shows sensitivity to the order of the matches. It does not establish a missed useful wake.

In separate synthetic tests, a second trial, a paraphrase of the first trial and an unrelated musical cue all produced **the same 0.84253** when different fragments were enough. A cutoff based on that score cannot separate them. Normalized copies, weaker alternatives, conflicting cards and mirrored feed copies supplied no qualifying alternative.

## Why the later clues did not combine

After setup, the 24 memory changes and 70 feed arrivals produced just two new matching origins. The day-4 feed at 23:40 UTC was ineligible on its own. The memory at 08:07 on day 5 matched the same card. At that point the other three cards had no support. No choice between tied fragments remained.

The feed was 507 minutes old. With a 60-minute half-life, its contribution to the final score was only 0.000651. The combined score was `0.65 + 0.35 × 0.65 × 2^(−507/60) = 0.6506505…`. Removing both setup notes left the same later evidence and still gave zero proposals at 0.700.

Two synthetic controls isolated the effects of time and card coverage.

- **Same card.** A 0.650 feed followed by a 0.650 memory reached 0.70009 when separated by 131 minutes and 0.69951 at 132 minutes. Simultaneous matches produced one 0.650 update.
- **Related cards.** Keeping the 507-minute gap, then adding a separate matching observation for the related card one minute later, produced a pair at 0.84659. This extra observation existed only in the control.

## What lowering the threshold would change

I varied the threshold alone with the original selector. The three card columns give **proposal minutes / windows**. A window is a run of consecutive minutes with the same winning cards. A gap or change of winner starts a new window. A real grant could change later decisions through deduplication, cooldown, habituation and feedback.

| Threshold | Four approved cards, mixed | Four approved cards, memory only | Nine reference cards, mixed | Minutes with the misleading cue in the reference winner |
| ---: | ---: | ---: | ---: | ---: |
| 0.750 | 0 / 0 | 0 / 0 | 122 / 10 | 13 |
| **0.700** | **0 / 0** | **0 / 0** | **177 / 10** | **22** |
| 0.675 | 0 / 0 | 0 / 0 | 210 / 11 | 26 |
| 0.651 | 0 / 0 | 0 / 0 | 246 / 11 | 31 |
| 0.6505 | 1 / 1 | 0 / 0 | 246 / 11 | 31 |
| **0.650** | **1 / 1** | **1 / 1** | **254 / 19** | **31** |
| 0.645 | 1 / 1 | 1 / 1 | 262 / 19 | 32 |
| 0.640 | 3 / 2 | 3 / 2 | 279 / 20 | 33 |
| 0.600 | 14 / 2 | 13 / 2 | 381 / 20 | 41 |
| 0.550 | 29 / 2 | 29 / 2 | 501 / 21 | 53 |
| 0.500 | 45 / 2 | 45 / 2 | 646 / 23 | 66 |

**Every proposal with the four approved cards was a single card.** At 0.650 the only one was the day-5 memory at 08:07. Even without feeds it met the threshold exactly. Only a narrow interval above 0.650 through 0.6506505… makes this particular proposal depend on the feed. Choosing that interval from this one example would overfit its timing. At 0.640 the second window came from setup. Lower thresholds prolonged the same two windows.

The [reference cards](../../crates/reverie-cli/fixtures/m7-v1/offline.json) provide a separate control on the [same events](../../crates/reverie-cli/fixtures/m7-v1/events.tsv). They recognized the [misleading headline](../../crates/reverie-cli/fixtures/m7-v1/labels.tsv) on day 3 at 11:03. Removing that headline and its mirror reduced proposal minutes from 177 to 155 at 0.700 and from 254 to 223 at 0.650. This is one known false association. The remaining windows have no general usefulness rating.

### How much did the choice of cards matter?

I ran each card set with and without the setup notes, holding the released history, schedule and 0.700 cutoff fixed.

| Cards | Without setup notes | With setup notes |
| --- | ---: | ---: |
| Four approved during M7c | 0 / 0 | 0 / 0 |
| Nine reference cards | 177 / 10 | 181 / 10 |

The card set had a large effect with either notebook. The two sets differ in topic, alias wording, size and declared relationships. This comparison alone cannot establish which difference mattered.

### Does phrase choice matter at the same vocabulary size?

Yes, on the reference week. Six of the nine reference cards list two aliases. I kept only the first listed phrase on each card, then only the last, keeping the three single-alias cards intact. Both runs kept the same nine cards, relationships, mixed inputs, empty setup notebook and 0.700 cutoff. I used temporary copies of the public fixture.

| Phrases retained | Phrase count | Proposal minutes / windows | Minutes with the misleading cue |
| --- | ---: | ---: | ---: |
| First on each card | 9 | 115 / 7 | 22 |
| Last on each card | 9 | 27 / 2 | 0 |
| All | 15 | 177 / 10 | 22 |

I also removed each of the 12 phrases on two-alias cards individually, starting from all 15 each time. Results ranged from 7 to 10 windows. Dropping just the phrase “resume cue” removed the misleading window and left nine. This is a retrospective test on a known sequence. It cannot show that removing the phrase would help on new inputs.

## Recommendation

Keep the current selection rule and 0.700 baseline for now. A different fragment ID cannot certify independent evidence. The present tie rule also remains sensitive to wording. Record that limitation when interpreting silence.

For a future comparison, test **alias coverage on unseen inputs**. Freeze the cards, relationships, weights and threshold. Prepare a second set of equivalent phrases before seeing a separate test sequence. Include independent observations, repeated descriptions of one event and unrelated uses of the same phrase. Measure new useful windows and new false associations separately. Keep setup-only windows separate from opportunities driven by later inputs.

## Verification and scope

- Used `0.0.2` at `a96a611` with [test-only code](../../crates/reverie-cli/src/observer/delivery/replay/tests/selection.rs) in `75cd3aa` on x86-64 WSL2, Ubuntu 24.04.3, stable Rust 1.100.1. The [original study](M7C_WEEK.md#what-ran) identifies the frozen materials and approved lexicon. All variations were temporary. Production code, approved cards, gate defaults and versioned fixtures stayed unchanged.
- A network-isolated local process read the approved synthetic snapshots through a pipe and ran the original timeline and simple decay model. The baseline matched all 10,080 saved poll summaries, evidence selections, candidate lists and thresholds. All 65 private file checksums stayed unchanged.
- Each threshold used an empty feedback history with no deliveries. A second calculation filtered the already ranked eligible candidates in the saved study. All 11 counts and window totals agreed. The reference test similarly checks every cutoff against the best eligible candidate at the minimum threshold.
- The public tests use invented paragraphs and the versioned fixture. They reproduce the tie, negative controls, timing boundaries and reference sweep without the private study. The exact four-card replay requires the private snapshots and remains subject to the [original deletion deadline](M7C_WEEK.md#conclusions-and-closeout).

```sh
cargo test --locked --release -p reverie-cli --bin reverie 'tests::selection::'
cargo test --locked --release -p reverie-cli --test replay_week
```
