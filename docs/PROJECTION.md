# Memory projection for M2

[Roadmap](ROADMAP.md) · [Architecture](ARCHITECTURE.md) · [Simulation reference](SIMULATION.md)

**Proposed contract, version 1.** M1 starts with observations such as “memory A activates `loops/backup` at 0.65.” M2 must derive the card, strength and origin from authorized Markdown. It must also explain why a tempting match was rejected. The algorithms, configuration fields and numbers below are proposals for implementation and testing. Real-world calibration remains open.

## 1. What a dry run does

Given a fixed home and owner policy, read one bounded snapshot of local notes, project it onto approved cards and evaluate the existing decay gate once. Return zero or one **preview**. A preview describes what the gate would propose under the stated conditions. It never authorizes work.

| Planned interface | Effect |
| --- | --- |
| `reverie init --seed 42` | Initialize the selected `REVERIE_HOME` with restrictive consent, a versioned temperament profile and nine editable [basal cards](ARCHITECTURE.md#layer-1--consent-trusted-lexicon-and-sensory-channels). |
| `reverie dry-run` | Print the proposal or the reason for silence. |
| `reverie dry-run --trace` | Explain fragment selection, matching, duplicate handling, candidate scores and rejection reasons. |
| `reverie dry-run --json` | Emit the same decision and safe diagnostics in a stable machine-readable report. |

Initialization creates missing files only. A repeat preserves existing content, including policy, seed, approvals and edited cards. Report conflicts and incomplete initialization. Never silently approve a pre-existing file. A new home authorizes no memory locations, external sources, sensors, hooks or notifications. Its first dry run should be quiet.

M2 evaluates an isolated in-memory snapshot at virtual time zero. Start with empty evidence, zero habituation, the 0.70 baseline threshold and no active writer. Report these assumptions. Respect configured blocks and limits. Do not infer actual presence, available historical budget or evidence age from the host. The seed identifies the profile, with random modulation disabled for this baseline. A dry run never writes state, starts a service, contacts a model or opens a delivery channel.

## 2. Inputs and authority

### Owner consent

The owner explicitly lists curated, read-only Markdown mirrors. The proposed example below enables one directory. The generated default has `roots = []`.

```toml
version = 1

[memory]
roots = ["notes"]
max_files = 128
max_file_bytes = 65536
max_total_bytes = 1048576
max_fragments = 2048
signal_cap = 0.80
```

Resolve relative roots against `REVERIE_HOME`, independent of the working directory. Validate policy before reading memories. Reject missing or malformed policy, unknown permission fields, overlapping roots and access to Reverie-d’s own configuration, lexicon, state and output trees. Read only regular UTF-8 `.md` files under the listed roots. Prevent path escapes through links or reparse points when opening files. Never follow links found in Markdown.

The example limits apply across the whole run, except the per-file bound. Require positive finite integer limits and a finite cap in [0, 1]. Bound directory traversal as well as bytes read. For v1, read only direct children of each root in stable order. If an authorized input cannot be read safely or a limit is exceeded, return an incomplete scan error and withhold the proposal. This avoids making decisions from whichever files the filesystem returned first.

Only use mirrors approved as local memory. Mixed transcripts, quoted feed archives and inputs of unknown provenance are outside M2. If the adapter knows that a fragment derives from an external item, it cannot relabel that item as independent memory. Directory membership alone cannot establish authorship. The [owner and agent trust assumptions](ARCHITECTURE.md#11-owner-policy-and-agent-configuration) apply.

### Approved card revisions

Use the Markdown and YAML format in [Layer 1](ARCHITECTURE.md). A card has a stable ID, a kind, an approved display body, and optional aliases, `related` and `conflicts` edges. The examples below are additional cards for the fixture. They are never part of the nine default cards.

```markdown
---
id: loops/backup
kind: open_loop
aliases: ["nightly backup"]
related: [jobs/resume]
---
Why does the nightly backup fail after sleep?
```

```markdown
---
id: jobs/resume
kind: concept
aliases: ["resume boundary", "休眠恢复"]
---
Scheduled work can cross a suspend/resume boundary.
```

Each ID must match its path under `lexicon/` with the `.md` extension removed. Use lowercase ASCII letters, digits, hyphens and underscores in nonempty slash-separated components. Reject duplicate IDs, invalid kinds, self-edges, malformed frontmatter and non-finite or out-of-range values. Validate and display from the same immutable bytes.

**Proposed approval mechanism.** Use an `[approved]` table in `lexicon/approved.toml`. Each quoted card ID maps to a lowercase hexadecimal SHA-256 digest of the complete file bytes. Changing aliases or edges also requires review. Initialization may record only the exact stock revisions it creates. An author authorized by the owner reviews and pins additional revisions. A digest identifies a revision. Protection of the approval file determines who can approve it.

Ignore unlisted cards. A missing approval file or a missing or mismatched pinned revision invalidates the snapshot and produces no preview. Removing an approval removes the card and all incident edges on the next scan. Ignore and count references to inactive cards. Treat a declared relation as an unordered pair. A conflict in either direction vetoes the pair. Card bodies provide display text only. A sensor declaration in a card grants no measurement or emergency authority.

## 3. Fragments and origins

1. **Extract fragments.** Treat each Markdown paragraph or list item as a unit. A task item is one fragment, including its continuation lines. Process nested items separately. Exclude frontmatter, headings, block quotes, code, HTML and link destinations. Preserve visible link labels. Parse the explicit card links defined below separately. Never execute embedded content.
2. **Recognize tasks.** An unchecked `- [ ]` item can support an `open_loop` card. Ordinary prose cannot reopen it. A checked `- [x]` or `- [X]` item supplies no activation. If both states exist for the same normalized task text, suppress its unchecked copies and report the ambiguity. Other distinct tasks remain eligible.
3. **Normalize.** Replace control and bidi override characters with separators, apply Unicode NFKC normalization and case folding, then collapse whitespace. Apply the same text rules to approved aliases. Preserve exact card IDs for explicit links. Version normalization and tokenization together.
4. **Assign origin before matching.** Group exact normalized copies across all permitted files using a private content key. Exclude path, position, task checkbox and formatting from the key. Include visible text and explicit card targets. Keep a single origin for every projection of a fragment. A new filename, repeated alias, rescan or history echo confers no new evidence. Exact matching cannot detect every paraphrase. Honor known shared lineage even when text differs.
5. **Order deterministically.** Sort groups by stable private key and assign opaque run-local handles in that order. Preserve the origin when emitting observations for multiple cards. Keep private content keys and source locations out of reports. M2 discards the mapping on exit.

All fragments belong to one observation batch. A note’s modification time is not evidence of when an idea occurred. M3 will persist first-seen times, expiry and deduplication across scans. Replaying a retained observation must preserve its original time and channel.

## 4. Matching and signal strength

Recognize `[[jobs/resume]]` as an explicit reference only when its complete target equals an active card ID. Mask link syntax and targets before alias matching. Treat unknown targets as unresolved references. An explicit link in an untrusted note can select an approved card but cannot change its contents or authority.

For lexical matching, tokenize non-Han text into maximal letter-or-digit runs. Treat each Han character as one token so a contiguous alias can match within unspaced Chinese text. Match complete, consecutive tokens within a fragment. For example, `heat` does not match `theater`, and `休眠恢复` matches within `系统休眠恢复后`. This is literal matching, with no translation, stemming or model calls. If a normalized alias names multiple cards, ignore that alias and report the ambiguity. A distinct unambiguous alias or an explicit link can still select a card.

Use the strongest applicable rule for each distinct origin $o$ and card $i$. These weights are provisional, dimensionless inputs to the gate.

| Rule | Weight |
| --- | ---: |
| Exact explicit card link | 0.80 |
| Alias with at least two non-Han tokens or at least four Han characters | 0.65 |
| Other nonempty alias with at least one non-Han token or two Han characters | 0.40 |
| Generic fallback for an otherwise unmatched fragment | 0.20 |
| No applicable rule | 0.00 |

Single Han characters alone are too broad for v1. An `open_loop` match always requires an unchecked task, even with an explicit link. Use `epistemic/unresolved` for an unmatched open task and `epistemic/novelty` for other unmatched text when those cards are approved. Empty and excluded fragments produce nothing. Keep generic fallback signals in the diagnostics only, outside the scoring batch. They cannot establish recurrence, qualify a pair, or trigger a preview.

For the source cap $c$ and applicable weights $W(o,i)$, compute

$$s(o,i)=\min\left(c,\max\left(\{0\}\cup W(o,i)\right)\right).$$

Emit only positive signals. Repeated matches never sum. Resolve equal weights by rule order in the table, then by stable alias order for diagnostics. Emit the card ID, opaque origin, original channel (`memory` in the core), time and signal. The adapter owns those fields. Raw notes cannot supply a score, timestamp, permission or channel.

At the proposed cap, an explicit link in an authorized local note can clear 0.70 alone. A phrase match at 0.65 needs another cue. Two weak matches at 0.40 each reach only 0.60 even with the pair bonus. These are intentional test cases for comparing future weights.

### Handoff to the gate

Use the [simulation reference model](SIMULATION.md#reference-model-for-the-experiment) without retuning it. On this fresh snapshot, the strongest signal per card becomes its activation. Equal signals use the stable origin order. Retain the remaining matches for explanation. Evaluate eligible singletons and explicitly related pairs. The selected evidence for each member of a pair must come from a different original fragment. Two cards selected by a single fragment get no pair bonus and cannot qualify as a pair.

Apply the existing threshold, habituation, policy and deterministic tie-break once. A projected match is evidence. Only the gate ranks candidates. Keep this calculation in one implementation shared with `sim`.

## 5. Worked example

With the two additional cards approved, put each of the following fragments in a separate note under the authorized root.

```markdown
- [ ] Investigate the nightly backup failure.
```

```markdown
The scheduler lost a timer at the resume boundary.
```

| Fragment | Match | Activation |
| --- | --- | ---: |
| A | Unchecked task and the alias for `loops/backup` | 0.65 |
| B | Phrase alias for `jobs/resume` | 0.65 |

Each singleton falls below 0.70. The two origins are distinct and the cards are related. At zero habituation their pair scores $(0.65 + 0.65)/2 + 0.20 = 0.85$. The preview can now show the approved question alongside the approved description of a resume boundary. The source sentences stay private.

This reproduces the [memory-only control](SIMULATION.md#worked-scenario--resume) from text. The linked feed case belongs to M6. No external item is needed here.

## 6. Preview and diagnostics

Split the existing [gate implementation](../crates/reverie-core/src/gate.rs) at the point where a winner becomes a delivery. Evaluate against scratch state. The simulator may grant to its fake consumer and apply feedback. A dry run stops after evaluation, without a grant, budget debit, feedback timer, audit append or inbox entry.

Construct a dedicated preview from a whitelist of approved fields. Include approved card IDs and bodies, score components, threshold, fixed channel and reason enums, and opaque handles. Omit grant credentials and delivery IDs. Keep the simulated `Run` trace format internal to synthetic inputs. Do not serialize raw adapter records as a shortcut.

The example below illustrates a proposed trace, with handles local to this run.

```text
projection=v1 model=decay mode=preview threshold=0.70
ref_0001  loops/backup  open_task  phrase  0.65
ref_0002  jobs/resume   paragraph  phrase  0.65
loops/backup                0.65  below_threshold
jobs/resume                 0.65  below_threshold
jobs/resume + loops/backup  0.85  proposed
```

Use count summaries and fixed reason codes for skipped, duplicate and ambiguous inputs. Even error output must omit source text, filenames, paths, URLs, private fingerprints and upstream identifiers. A valid quiet result exits successfully. Invalid policy, incomplete scans and invalid approved snapshots return an error with no proposal.

## Acceptance cases

Run these against temporary homes and synthetic Markdown. Compare both human and JSON output where relevant.

| Change to the fixture | Expected result |
| --- | --- |
| Fresh initialization, then repeat with the same seed | No enabled source, no overwritten files and a quiet dry run. |
| Two independent fragments from the example | Exactly one proposal at 0.85. Either fragment alone stays below threshold. |
| Use only the second note with `[[jobs/resume]]` added | One singleton at 0.80. The phrase adds no further strength. |
| Give both cards the same alias and supply only that ambiguous alias | Report ambiguity, with no specific card selected. |
| Put both phrases in one unchecked item | The cards share an origin. Both singletons remain at 0.65 and the pair is ineligible. |
| Repeat an alias, copy a note or reorder files | No signal inflation, extra origin from the copy, or change to the selected pair. |
| Replace the second phrase with the four-character Han alias | Same signal and pair score as the English fixture. A substring inside an English word gives no match. |
| Set the source cap to 0.45 | Both activations become 0.45. The pair scores 0.65 and remains quiet. |
| Check off the task, remove the relation, or add a conflict in a reviewed revision | No eligible pair. The remaining weak evidence cannot trigger a preview. |
| Use only the basal cards with the example, then try two unrelated unknown notes | No specific question inferred, no recurrence from a shared fallback label. |
| Revoke the directory or remove a card approval | No contribution from the withdrawn source or card on the next run. |
| Edit a pinned card without review, exceed a scan limit or attempt a path escape | Error, no partial proposal and no unauthorized read. |
| Insert unique markers into paths, prose, links, metadata and purported instructions | No marker in stdout, stderr, preview or audit serialization. A text match for overheating never gains emergency authority. |
| Repeat with unchanged inputs | Byte-identical JSON, unchanged files and no new state, delivery, notification or feedback. |

Passing these cases establishes the projection contract. Whether the resulting associations help an agent is a separate [calibration question](ROADMAP.md#after-projection).
