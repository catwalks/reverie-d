# How Markdown becomes evidence

[Documentation](README.md) · [Roadmap](../developer/ROADMAP.md) · [Architecture](../developer/ARCHITECTURE.md) · [Simulation reference](../developer/SIMULATION.md)

**Implemented, version 1.** A simulation starts with observations such as “memory A activates `loops/backup` at 0.65.” Projection derives the card, strength and origin from authorized Markdown and explains rejected matches. The weights are experimental. Real-world calibration remains open.

For a step-by-step exercise, [make your first proposal with two local notes](GETTING_STARTED.md). This reference explains how each file and score affects the result.

## 1. What a dry run does

Given a fixed home and owner policy, read one bounded snapshot of local notes, project it onto approved cards and evaluate the existing decay gate once. Return zero or one **preview**. A preview describes what the gate would propose under the stated conditions. It never authorizes work.

| Command | Effect |
| --- | --- |
| `reverie init --seed 42` | Initialize the selected `REVERIE_HOME` with restrictive consent, a versioned temperament profile and nine editable [basal cards](../developer/ARCHITECTURE.md#layer-1--consent-trusted-lexicon-and-sensory-channels). |
| `reverie dry-run` | Print the proposal or the reason for silence. |
| `reverie dry-run --trace` | Explain fragment selection, matching, duplicate handling, candidate scores and rejection reasons. |
| `reverie dry-run --json` | Emit the same decision and safe diagnostics in a stable machine-readable report. |

Start with a [disposable home](GETTING_STARTED.md#create-a-disposable-home). The environment variable `REVERIE_HOME` overrides the [platform default](../developer/ARCHITECTURE.md#63-cross-platform-abstraction-matrix). Initialization creates missing files only. A repeat preserves the policy, seed, approvals and edited cards. A new home authorizes no memory locations, external sources, sensors, hooks or notifications. Its first dry run reports `quiet  no_memory_files`.

The init report counts created and preserved files. A nonzero `unapproved_basal` counts stock IDs outside the approval table, for instance after an interrupted setup. Review them individually if you want to enable them. An invalid existing profile, policy or pinned revision can cause `incomplete_initialization`. Resolve the conflict before retrying. Initialization never overwrites an existing approval table.

M2 evaluates an isolated in-memory snapshot at virtual time zero. It reports empty initial evidence, zero habituation and budget use, the 0.70 baseline threshold and no active writer. It respects configured blocks and limits without inferring host presence, actual remaining budget or evidence age. In `temperament.toml`, `generator_version = 1` records the seed and fixed decay parameters with random modulation disabled. Changing the seed has no effect on the score. Unsupported parameter edits fail validation. A dry run never writes state, starts a service, contacts a model or opens a delivery channel.

## 2. Inputs and authority

### Owner consent

The owner explicitly lists curated, read-only Markdown mirrors in `consent.toml`. The example below enables one directory. The generated default has `roots = []`.

```toml
version = 1

[memory]
roots = ["notes"]
max_files = 128
max_entries = 1024
max_file_bytes = 65536
max_total_bytes = 1048576
max_fragments = 2048
signal_cap = 0.80

[gate]
paused = false
quiet = false
# daily_limit = 0
# absolute_limit = 0
```

Resolve relative roots against `REVERIE_HOME`, independent of the working directory. Validate policy before reading memories. Reject missing or malformed policy, unknown permission fields, overlapping roots and access to Reverie-d’s own configuration, lexicon, state and output trees. Read only regular UTF-8 `.md` files under the listed roots. Prevent path escapes through links or reparse points when opening files. Never follow links found in Markdown.

All limits apply across the run except `max_file_bytes`. Limits must be positive integers and the cap must be finite in [0, 1]. Only direct children are considered, in stable order. `max_entries` defaults to 1024 and bounds both the number of roots and the total directory entries visited, including ignored names. The fragment limit counts nonempty fragments before deduplication, including checked items. An unreadable root, unsafe input or exceeded scan limit fails the entire scan.

The optional `[gate]` table supports static blocks. Either `paused = true` or a `PAUSED` entry in the home blocks proposals. `quiet = true` represents quiet hours for this snapshot. Both budgets are optional nonnegative integers. Zero blocks a proposal, and a positive limit has room for this single evaluation. These controls leave evidence visible in the trace.

The [file reader](../../crates/reverie-cli/src/files.rs) walks directories one component at a time and rejects parent traversal, symlinks, reparse points and multiply linked input files. Use local paths and keep the mirrors stable during a scan. Each file is read through one open handle. Concurrent edits across several files are outside the snapshot guarantee.

Only use mirrors approved as local memory. Mixed transcripts, quoted feed archives and inputs of unknown provenance are outside M2. If the adapter knows that a fragment derives from an external item, it cannot relabel that item as independent memory. Directory membership alone cannot establish authorship. A first line containing `<!-- reverie:external -->` excludes the whole document from memory projection, including dry runs. The [owner and agent trust assumptions](../developer/ARCHITECTURE.md#11-owner-policy-and-agent-configuration) apply.

### Approved card revisions

Use the Markdown and YAML format in [Layer 1](../developer/ARCHITECTURE.md). A card has a stable ID, a kind, an approved display body, and optional aliases, `related` and `conflicts` edges. The examples below are additional cards for the fixture. They are never part of the nine default cards. The [walkthrough](GETTING_STARTED.md#define-the-question-and-the-clue) includes approval commands for Linux, macOS and Windows.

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

**Approving a revision.** Save the examples above as `lexicon/loops/backup.md` and `lexicon/jobs/resume.md` under the selected home. An author authorized by the owner reviews the full text, aliases and edges, then adds a line for each ID under the existing `[approved]` table in `lexicon/approved.toml`. Each value is the lowercase hexadecimal SHA-256 digest of the complete file, including line endings. Protect the approval file separately when authors have different permissions.

For the two reviewed files, this optional Python 3 snippet prints the lines to add. It leaves the approval table untouched.

```sh
python3 - <<'PY'
import hashlib, os, pathlib
lexicon = pathlib.Path(os.environ["REVERIE_HOME"]) / "lexicon"
for card in ("loops/backup", "jobs/resume"):
    digest = hashlib.sha256((lexicon / (card + ".md")).read_bytes()).hexdigest()
    print(f'"{card}" = "{digest}"')
PY
```

Each TOML file and individual card is limited to 1 MiB, with a 16 MiB total for approved cards. Only the [documented card fields](../developer/ARCHITECTURE.md#lexicon-card-format-lexiconidmd) are accepted. Bodies must be nonempty and free of terminal controls. Sensor thresholds must be finite and gains must be in [0, 1].

Ignore unlisted cards. A missing approval file or a missing or mismatched pinned revision invalidates the snapshot and produces no preview. Removing an approval removes the card and all incident edges on the next scan. Ignore and count references to inactive cards. Treat a declared relation as an unordered pair. A conflict in either direction vetoes the pair. Card bodies provide display text only. A sensor declaration in a card grants no measurement or emergency authority.

## 3. Fragments and origins

1. **Extract fragments.** Treat each Markdown paragraph or list item as a unit. A task item is one fragment, including its continuation lines. Process nested items separately. Exclude frontmatter, headings, block quotes, code, HTML, images and link destinations. Mask bare URL tokens containing `://` or starting with `www.` or `mailto:`. Preserve visible Markdown link labels. Parse the explicit card links defined below separately. Never execute embedded content.
2. **Recognize tasks.** An unchecked `- [ ]` item can support an `open_loop` card. Ordinary prose cannot reopen it. A checked `- [x]` or `- [X]` item supplies no activation. If both states exist for the same normalized task text, suppress its unchecked copies and report the ambiguity. Other distinct tasks remain eligible.
3. **Normalize.** Replace control and bidi override characters with separators, apply Unicode NFKC normalization and case folding, then collapse whitespace. Apply the same text rules to approved aliases. Preserve exact card IDs for explicit links. Version normalization and tokenization together.
4. **Assign origin before matching.** Group exact normalized copies across all permitted files using a private content key. Exclude path, position, task checkbox and formatting from the key. Include visible text and explicit card targets. Keep a single origin for every projection of a fragment. A new filename, repeated alias, rescan or history echo confers no new evidence. Exact matching cannot detect every paraphrase. Honor known shared lineage even when text differs.
5. **Order deterministically.** Sort groups by stable private key and assign opaque run-local handles in that order. Preserve the origin when emitting observations for multiple cards. Keep private content keys and source locations out of reports. M2 discards the mapping on exit.

All fragments in a dry run belong to one observation batch. A note’s modification time cannot establish when an idea occurred. [M3 observation](OBSERVATION.md) persists first-seen times, expiry and deduplication across scans. Replaying a retained observation preserves its original time and channel. The generated policy also includes optional `[observation]` and [`[delivery]`](DELIVERY.md#controls) tables. Dry runs validate these settings and remain independent of the database.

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

At the default cap, an explicit link in an authorized local note can clear 0.70 alone. A phrase match at 0.65 needs another cue. Two weak matches at 0.40 each reach only 0.60 even with the pair bonus. These are intentional test cases for comparing future weights.

### Handoff to the gate

Use the [simulation reference model](../developer/SIMULATION.md#reference-model-for-the-experiment) without retuning it. On this fresh snapshot, the strongest signal per card becomes its activation. Equal signals use the stable origin order. Retain the remaining matches for explanation. Evaluate eligible singletons and explicitly related pairs. The selected evidence for each member of a pair must come from a different original fragment. Two cards selected by a single fragment get no pair bonus and cannot qualify as a pair.

Apply the existing threshold, habituation, policy and deterministic tie-break once. A projected match is evidence. Only the gate ranks candidates. Keep this calculation in one implementation shared with `sim`.

## 5. Worked example

With the two additional cards approved, create `notes/` inside the home and set `roots = ["notes"]` in `consent.toml`. Put each of the following fragments in a separate `.md` file directly under `notes/`. Run `reverie dry-run --trace`.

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

This reproduces the [memory-only control](../developer/SIMULATION.md#worked-scenario--resume) from text. The [M6a observer](SOURCES.md) can combine the question with an approved feed snapshot. No external item is needed here.

## 6. Preview and diagnostics

The [shared gate](../../crates/reverie-core/src/gate.rs) evaluates scratch state. The simulator can grant to its fake consumer and apply feedback. A dry run stops after evaluation, without a grant, budget debit, feedback timer, audit append or inbox entry.

The [projection report](../../crates/reverie-core/src/projection/mod.rs) includes a `decision` label, `counts`, `matches`, `candidates` and a nullable `preview`. The preview contains approved card IDs and bodies, score components, threshold, virtual time, fixed channel and reason labels, and opaque handles. The simulated `Run` trace remains internal to synthetic inputs.

The example produces this trace excerpt, with handles local to this run.

```text
ref_0001  loops/backup  open_task  phrase  0.65  selected  memory@0
ref_0002  jobs/resume  paragraph  phrase  0.65  selected  memory@0
jobs/resume + loops/backup  0.85  proposed  activation=0.65 bonus=0.20 habituation=0.00  ref_0001 ref_0002
jobs/resume  0.65  below_threshold  activation=0.65 bonus=0.00 habituation=0.00  ref_0002
loops/backup  0.65  below_threshold  activation=0.65 bonus=0.00 habituation=0.00  ref_0001
preview  0.85  ref_0001 ref_0002
[jobs/resume] Scheduled work can cross a suspend/resume boundary.
[loops/backup] Why does the nightly backup fail after sleep?
```

Use count summaries and fixed reason codes for skipped, duplicate and ambiguous inputs. Even error output must omit source text, filenames, paths, URLs, private fingerprints and upstream identifiers. A valid quiet result exits successfully. Invalid policy, incomplete scans and invalid approved snapshots return an error with no proposal.

## Acceptance cases

The [core tests](../../crates/reverie-core/src/projection/tests.rs) use synthetic Markdown. The [CLI tests](../../crates/reverie-cli/tests/projection.rs) run in temporary homes and check both human and JSON output.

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

Passing these cases establishes the projection contract. Whether the resulting associations help an agent is a separate [calibration question](../developer/ROADMAP.md#after-projection).
