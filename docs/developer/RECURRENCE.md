# Can old notes wake an agent twice?

[Documentation](README.md) · [Roadmap](ROADMAP.md) · [Observation](../user/OBSERVATION.md) · [Delivery](../user/DELIVERY.md) · [Reproducible experiment](../../crates/reverie-cli/src/observer/delivery/tests/recurrence.rs)

**Yes, through two different paths.** A returning copy can receive a new origin after the observer forgets it. Even with both original identities intact, a different pair of cards can win for the same question on exactly the same support. Both paths produced a second committed grant with the default grace period, retention and cooldown. An unchanged, already handled pair stayed blocked through cooldown and restart.

**Recommendation.** Keep the current gate and review [issue shadow](#issue-shadow) disagreements with the owner. A second interpretation of the same evidence can be useful. Avoid requiring a fresh reference or retaining fingerprints beyond the owner's retention period.

## What counted

On 2026-12-14, the test ran 23 synthetic timelines in each of three modes on Linux x86-64 under WSL2 with Rust 1.100.1 and bundled SQLite. Each run had a new temporary home and database. A fake subscriber exercised the [production transactions](../../crates/reverie-cli/src/observer/delivery/broker.rs) through publication, claim, re-evaluation, grant, feedback and receipt. No harness ran. A **wake** in this report means a committed spark grant. One grant costs one budget unit even when the process would subsequently fail.

The driver supplies both clocks. A restart reopens persisted state with no previous monotonic reading. Each broker transaction opens SQLite afresh. Separate [process tests](../../crates/reverie-cli/tests/delivery.rs) cover OS process loss. Time below is in seconds from Unix time 1,700,000,000. The tests check generation, exact selected references, score, debit and receipt count. Daily spending can reset between grants, so the table counts receipts across days.

The default explicit pair is an open question `a` and a related clue `b`, each at 0.80. The pair bonus is 0.20. A second related clue `c` can match a two-word phrase at 0.65. Card `d` is independent. Unless stated otherwise, the first grant receives `reflect`, cooldown is 300 seconds, retention is 86,400 seconds and the threshold is 0.70. Most fixtures set grace to zero to isolate one boundary. `grace`, `default_return` and `shared_restart` use 30 seconds.

## What happened

### A first grant can legitimately use only replayed evidence

In `grace` both origins first appeared at second 0. Startup grace blocked a score of 1.000000. Polls at 30 and 60 proposed the pair at 0.995392 and 0.990811. Both showed offer 2 and neither was claimed. At 90 the offer had expired. Its replacement, offer 4, produced the **first** grant at 0.986256. The next polls reported `cooldown`, then `handled` at 390. A restart at 400 brought grace, then `handled` at 430. Three proposed polls, two offer IDs, one grant.

All confirmed envelopes in this experiment had `fresh=false` on every reference, even when the preceding poll had just admitted new evidence. The [envelope](../../crates/reverie-core/src/projection/mod.rs) describes the claim's own rescan. The poll already assigned the origins. A blanket freshness requirement would have rejected every grant in this sample.

### The scan during an absence matters

In `after_expiry` the pair disappeared at 120. An empty scan at 86,400 discarded its remaining identity records. An identical return at 86,401 got IDs 3 and 4, both dated 86,401. After one day the habituation from `reflect` had fallen from 0.35 to approximately `0.35 × 2^(-1/2)`. The newly admitted explicit pair scored 0.752514 and earned a second grant.

In `no_intervening_scan` the same pair disappeared and returned at the same times. The empty scan at 86,400 was omitted. The next scan still found the expired records, retired them in place and produced no evidence. A genuine recurrence with identical wording would be missed. Both paths follow the [history implementation](../../crates/reverie-core/src/projection/history.rs). Expiration alone does not decide what the observer can remember.

Trace pruning preserved identity. Exceeding the **absent identity** limit had a different effect. With `max_fragments = 2`, two neutral replacements at 10 disappeared at 20, displacing the two earlier records. The observer withheld all unknown fragments until 86,400. This hid a genuine short-lived observation at 300. In a separate run, the old pair returned at 300 and remained in place. On the first scan at the end of suppression, both received new IDs and a second grant despite no further edit. Raising the limit to four avoided both failures on this workload. More churn can exhaust the larger limit too.

### Old support can win again under a different pairing

In `shared_support` origin 1 supported `a` and origin 2 supported both `b` and `c`. Both edges were approved from the beginning. The pair `ab` initially beat `ac` by 1.000000 to 0.925000. The [handled check](../../crates/reverie-core/src/delivery.rs) requires the same issue, the same cards and a subset of the original support. At second 300 it blocked `ab` but left `ac` eligible. Only `a` of that second pair had habituated. Under the [decay gate](../../crates/reverie-core/src/gate.rs) the second score was

```text
(0.725 × 2^(-300/3600) + 0.20) × (1 − 0.175 × 2^(-300/172800)) = 0.729741
```

The second grant reused IDs 1 and 2, both still dated 0. No note, approval or relationship changed. In `shared_restart` the first grant occurred at 60 and restart at 360 brought a fresh grace period. At 420, `ac` still won at 0.716880.

By contrast, `distinct_support` gave `c` an independent third origin already present at 0. Its score was **identical** to `shared_support` at 300. Suppressing every old reference, or relying on the score alone, would lose that independent connection.

## Results by timeline

Each row starts with one grant. The last column gives **total grants** under the current subscriber, the issue check and the digest check, in that order. `1/1/1` means no second grant. The time and score describe the decisive baseline poll. `1,2 @ 0` means selected origin IDs 1 and 2 were first seen at second 0. A dash means the poll had no supporting candidate. `D` is 86,400 seconds.

| Fixture | Time | Selected support | Decision and score | Grants |
| --- | ---: | --- | --- | --- |
| `grace` | 430 | 1,2 @ 0 | `ab` handled 0.609129 | 1/1/1 |
| `before_expiry` | 300 | 1,2 @ 0 | Restored `ab` handled 0.621217 | 1/1/1 |
| `continuous` | D+1 | — | Continuously present, expired | 1/1/1 |
| `after_expiry` | D+1 | 3,4 @ D+1 | `ab` wins 0.752514 | 2/2/1 |
| `default_return` | D+60 | 3,4 @ D+60 | `ab` wins 0.752513 after grace | 2/2/1 |
| `edited_copy` | D+1 | 3,4 @ D+1 | Punctuation changed, `ab` wins 0.752514 | 2/2/2 |
| `no_intervening_scan` | D+1 | — | Expired on return | 1/1/1 |
| `removed_after_expiry` | D+2 | 3,4 @ D+2 | Removed at D+1, `ab` wins 0.752515 | 2/2/1 |
| `late_copy` | 2D | 3,4 @ 2D | `ab` wins 0.825000 | 2/2/2 |
| `weak_copy` | D+1 | 3,4 @ D+1 | Two phrase matches, below threshold 0.639637 | 1/1/1 |
| `new_text` | D+1 | 3,4 @ D+1 | New incident, `ab` wins 0.752514 | 2/2/2 |
| `trace_pruning` | 300 | 1,2 @ 0 | Restored `ab` handled 0.621217 | 1/1/1 |
| `cache_pressure` | D | 5,6 @ D | Suppression ends, `ab` wins 0.752513 | 2/2/1 |
| `room_for_copies` | D | — | Same churn with four slots, expired | 1/1/1 |
| `lost_novelty` | 300 | — | Unknown `d` suppressed, gone at 360 | 1/1/1 |
| `room_for_novelty` | 300 | 5 @ 300 | Four slots, `d` wins 0.800000 | 2/2/2 |
| `shared_support` | 300 | 1,2 @ 0 | `ab` handled, `ac` wins 0.729741 | 2/1/1 |
| `shared_restart` | 420 | 1,2 @ 0 | `ab` handled, `ac` wins 0.716880 | 2/1/1 |
| `distinct_support` | 300 | 1,3 @ 0 | `ac` wins 0.729741 | 2/2/2 |
| `new_support` | 300 | 1 @ 0, 3 @ 300 | `ac` wins 0.744793 | 2/2/2 |
| `deferred` | 300 | 1,2 @ 0 | Snoozed at 299, `ab` wins 0.813518 | 2/2/2 |
| `failure` | 900 | 1,2 @ 0 | After `no_feedback` backoff, `ab` handled even at 0.872717 | 1/1/1 |
| `withdrawal` | D+1 | 3,4 @ D+1 | Roots cleared, later reauthorized, `ab` wins 0.752514 | 2/2/2 |

## Two bounded comparisons

Only a test subscriber withheld claims. All three modes ran the same broker, with 95 polls and 39 proposals per mode. They produced 37, 35 and 31 committed grants respectively. A skipped offer could still be claimed by another subscriber in a live system. These figures measure the tested decision to claim. A production gate would also need to consider other eligible candidates and recheck at claim time.

- **Issue check.** Reuse one unexpired handled target for the same issue when it already covers all selected origins, even if the cards differ. No new stored data. This prevented both repeated pairings. It cannot recognize new IDs after forgetting. It can suppress a worthwhile reinterpretation.
- **Digest check.** Remember the issue and exact sorted set of selected, database-salted fragment fingerprints as one SHA-256 digest per completion. Omit deferrals. Keep at most 16 entries for 48 hours from completion, evict oldest first and clear on a consent or approval fingerprint change. The test subscriber retains this in memory across broker restarts. It writes no cache to disk. The payload is at most `16 × (64 hex bytes + 8 deadline bytes) + 64 scope bytes = 1,216 bytes` before container overhead. This adds a day of linkability beyond normal evidence retention. Anyone with access to the salt and suspected content could test guesses. A durable version would require explicit owner permission and deletion rules. The check failed on a punctuation edit and at the exact 48-hour deadline.

### How much depends on what the author meant?

The experiment labels the *second* opportunity. It treats an old copy or another pairing of the same issue from exactly the same fragments as redundant. It asks for a second wake in `no_intervening_scan` (a genuine identical incident), `new_text`, both novelty tests, `distinct_support`, `new_support` and `deferred`. Withdrawal is an authority check and receives no usefulness label.

| Claim policy | False wakes among 15 redundant cases | Misses among 7 useful cases | Alternative false wakes among 13 | Alternative misses among 9 |
| --- | ---: | ---: | ---: | ---: |
| Current | 8 | 2 | 6 | 2 |
| Issue | 6 | 2 | 5 | 3 |
| Digest | 2 | 2 | 2 | 4 |

The alternate labels treat `after_expiry` as a genuine incident with identical text and `shared_support` as a useful second insight. Only those two judgments change. The observed inputs and grants stay identical. These are deliberately selected failure cases and controls. The counts cannot estimate frequency in real use.

### What to retain

Once identity records are gone, matching Markdown alone cannot tell whether a copy returned or an incident happened again. Currently the observer can assign the time of rediscovery. It cannot recover the original occurrence time from a receipt. On a successful scan with `roots = []` the test verified empty origin and evidence sets and an empty experimental cache. The coordinator can still have its independent budget, habituation, handled targets and receipts. Reauthorization must never use withdrawn text as evidence.

For M6, preserve independently authorized source occurrence IDs where available. Keep ambiguous memory-only returns visible in diagnostics. Test issue-level suppression with independent human judgments before enabling it. Treat exhaustion of the identity cache as a separate capacity problem. Increasing that bound costs more retained identities and still leaves a finite limit.

## Issue shadow

On a home already using [fake writers](../user/DELIVERY.md#controls) or the [supervised harness](../user/HARNESS.md), the daemon now compares each poll and successful spark claim with an issue-level rule. Read the retained results even after the daemon stops.

```sh
reverie shadow --issue
reverie shadow --issue --json
```

**The existing gate always decides.** The comparison uses the same ranked candidates and the handled history from just before the decision. It cannot change an offer, grant, debit, cooldown or feedback. Only the experimental subscribers above withheld claims. There is no enforcement switch.

A winner is flagged when **one** unexpired handled target for the same approved `open_loop` already covers every selected origin, even if the paired clue has changed. All cards on that earlier target must still be approved. The check never combines partial matches from different grants. One new selected origin is enough to keep the winner. A deferral adds no handled target. A completed `no_feedback` grant does. The rule cannot link a forgotten origin to a new ID.

| Report field | How to read it |
| --- | --- |
| `polls` | All sampled coordinator polls, including quiet ones. |
| `proposals.total` | Polls with a winner. Repeated polls of one offer count separately. |
| `grants.total` | Committed spark grants after the claim rescan. A denied claim, interactive lease, renewal or feedback retry adds none. |
| `would_suppress` | The winner matched and no eligible alternative remained. |
| `would_replace` | The winner matched and another eligible candidate would win. The report gives the highest remaining score using the gate's tie order. |

Review `grants` to estimate how many actual wakes merit inspection. A single wake can also appear under `proposals`. Never add the two counts. Each `disagreements` entry gives the stage, Unix wall time, original score, number of selected origins and proposed action, newest first. Use a grant's `generation` to find it in the local journal. A replacement score describes one decision with the actual history held fixed. The comparison cannot predict later feedback or total wakes under a different policy.

The daemon tags existing [bounded decision summaries](../user/OBSERVATION.md#owner-controls) with the private scope fingerprint, stage, grant generation when applicable and any difference. It adds no origin IDs, card names, note text or longer-lived cache. The query only reads summaries matching the current consent and approvals. It never scans notes, starts an agent or creates state. Older untagged history and observation-only homes yield no samples. Zero samples tell us nothing about agreement. Use `--wake` and `--window` separately for the [routine timing report](../user/HARNESS.md#compare-before-launching).

In the 23 baseline timelines, only `shared_support` and `shared_restart` flagged a second proposal and grant. Both would have gone quiet. The other two subscriber policies withheld those claims, so shadow recorded only the proposed polls there. All 69 original experiment reports reproduced byte for byte with comparison active. The [CLI tests](../../crates/reverie-cli/tests/issue_shadow.rs) also exercise a replacement that leaves the actual winner in place.

## Reproduce

From the workspace root in a POSIX shell, run

```sh
mkdir -p target
cargo test --locked -p reverie-cli --test issue_shadow
cargo test --locked -p reverie-cli --bin reverie recurrence:: -- --nocapture > target/recurrence.log
sed -n 's/^recurrence //p' target/recurrence.log > target/recurrence.jsonl
wc -l target/recurrence.jsonl
```

Expect 69 JSON records. Each records the case, mode, primary and alternate labels, grants and ordered scans. `origins` contains `[serial, first_seen, present]`. Zero serial with a null time is a retired digest. `traces` contains `[serial, first_seen, card, selected]`. Each scan includes candidate scores and gate reasons, offer, subscriber veto, grant, receipt count and current daily spending. The report excludes note text, paths, private digests and lease proofs.
