# Reverie-d v0.1 — Architecture and protocol draft

[Documentation](README.md) · [Positioning](../user/POSITIONING.md) · [Simulation](SIMULATION.md) · [简体中文](zh/ARCHITECTURE.zh-CN.md)

**v0.1 labels this design draft.** The [v0.0.2 release](../user/releases/v0.0.2.md) implements part of it. Read the [permission model](../../SECURITY.md#permission-model) for current boundaries. The agent chooses whether a proposed association becomes a new line of inquiry.

**Status — local integration and supervised trial tooling.** [`reverie sim`](SIMULATION.md) exercises the gate with synthetic inputs and a fake consumer. [`reverie init` and `reverie dry-run`](../user/PROJECTION.md) support a bounded Markdown snapshot. [`reverie daemon` and `reverie status`](../user/OBSERVATION.md) persist observation history locally. [Opt-in local delivery](../user/DELIVERY.md) exercises claims, leases, recovery and feedback. [Supervised Codex CLI](../user/HARNESS.md) shares that local coordinator with an interactive wrapper. [M6a](../user/SOURCES.md) observes approved local RSS and Atom snapshots. [M6b](../user/SOMATIC.md) samples a direct RAM metric with separate emergency eligibility. [M6c](MIXED.md) combines these inputs in observation and compares them against memory alone in simulation. [M7a](EXPERIMENT.md) adds same-poll comparisons and private reviewer judgments. [M7b replay](REPLAY.md) exercises seven synthetic days and rehearses the M7c supervisor offline. The separate [routine trial](TRIAL.md) measures delivery and routine wake outcomes in an opt-in home. [M8a](../user/RECOVERY.md) adds persistent stops, local health and opt-in recovery for observation. [M8b–c](../user/SERVICE.md) bound retries and add opt-in login services. [M8d](../user/MAINTENANCE.md) pins study retention and supports explicit withdrawal and controlled migration. [M8e](QUALIFICATION.md) exercises login services and measures their resource use in synthetic homes. Network acquisition remains planned.

**Supervised M9 experiment.** [M9](M9_PLAN.md) combines [agent-authored spark contracts](SPARK_CONTRACTS.md), bounded observation scripts and scoped evidence inspection in [opt-in Linux replay](REPLAY.md#agent-authored-sparks). The wider design for ordinary homes remains proposed.

**Scope.** One host and one coordinating daemon per identity, with cooperating writers. A month of silence is valid. Memory alone may warrant a wake. External observation, external-only wakes, emergency exceptions and outbound notifications each require separate owner permission. When delivery is uncertain, prefer a missed spark to a repeated effect.

---

## 0. System Overview

| Layer | Decision | Output |
| --- | --- | --- |
| 1. Consent and projection | What may enter, and where did it originate? | Observations tied to approved cards, provenance and opaque references |
| 2. Working history | Which independent observations and associations remain relevant? | Supported candidates and their evidence |
| 3. Salience | Which candidates are eligible and worth interrupting for? | Zero or one proposal after final scoring |
| 4. Delivery | May a specific consumer start work now? | One confirmed local grant and a restricted spark envelope |
| 5. Judgment | What does the waking agent choose? | One accepted outcome, optional agent-authored changes and calibrated restraint |

The simulator supplies Layer 1 observations directly and substitutes scripted consumers for Layers 4–5. The memory adapter derives observations from approved local inputs. Both use the same gate for candidate generation, eligibility and scoring. A dry run stops before Layer 4.

---

## Layer 1 — Consent, trusted lexicon and sensory channels

### 1.1 Owner policy and agent configuration
- **Owner policy in `consent.toml`.** Deny unlisted sources, paths and executables. Specify limits, timeouts, retention, quiet hours, budgets and delivery permissions. Only the owner can widen these limits. Invalid policy blocks collection and grants. Revalidate queued work on policy changes.
- **Agent configuration in `lexicon/*.md` and `temperament.toml`.** The waking agent or human can author cards and tune behavior within policy. The daemon reads approved revisions and never edits cards. Agent settings may tighten a limit.
- **Trust assumption.** A user-writable policy is a cooperative agreement if the agent has the same filesystem rights. Deployments requiring enforcement against that agent must protect the policy and approved executables independently. Treat plugins as trusted executable code unless separately isolated.

### 1.2 The Semantic Projection Firewall (`lexicon/*.md`)
At the wake boundary, allow only approved card text and IDs, fixed enums, bounded numeric fields, daemon timestamps and daemon-generated opaque handles. Keep source text, file paths, URLs, source-supplied IDs, previews and free-form hints out of the envelope and permanent audit metadata. Selection of a card conveys no permission to use tools.

Trust attaches to a reviewed card revision. Authors must deliberately approve text for display under owner policy. Editing a card invalidates that approval until the new revision is accepted. Treat copied excerpts as untrusted even inside a local note. Validate card IDs, references and numeric bounds before activating a snapshot.

- **Basal archetypes for new installations**
  - Upstream `Reverie-d` must **not** inject author-biased hobbies, domains, or ideologies as universal "base genes."
  - `reverie init` writes nine domain-independent templates as editable Markdown. Projection loads only the revisions approved on disk. The owner can edit and reapprove a card or withdraw its approval.
    - *Somatic / Homeostatic Primitives*: `somatic/strain`, `somatic/stillness`, `somatic/change`
    - *Epistemic / Structural Primitives*: `epistemic/unresolved`, `epistemic/contradiction`, `epistemic/resonance`, `epistemic/recurrence`, `epistemic/novelty`, `epistemic/decay`
  - Unknowns may share `epistemic/novelty`. A shared label never establishes topic recurrence, independent support or eligibility by itself. An empty installation can stay quiet. The [resume scenario](SIMULATION.md) measures what additional cards contribute.
  - The waking agent can draft a new card within its permitted workspace. Approval is a separate step. [Scoped reference inspection](SPARK_CONTRACTS.md#inspecting-evidence) is available in M9.

#### Lexicon Card Format (`lexicon/<id>.md`)
Each entry is a readable Markdown file with YAML frontmatter that encodes both semantic anchors and pre-cortical tendencies:

```markdown
---
id: somatic/strain
kind: somatic                 # somatic | epistemic | concept | value | open_loop
aliases: ["overheat", "high-load", "thermal-throttle"]
valence: -0.7                 # Pre-cortical tendency [-1.0 aversive/alert .. +1.0 attractive/calm]
related: [epistemic/unresolved]
conflicts: [somatic/stillness]
sensors:                      # Optional declarative physical trigger rules
  - metric: cpu_temp_c
    above: 85
    gain: 0.8
  - metric: fan_rpm_ratio
    above: 0.85
    gain: 0.5
---
The host substrate is experiencing sustained thermal or compute strain.
This may signal a runaway background job or a poor moment to launch heavy exploration.
```

- `id`: Stable logical identifier defining one dimension of the $N$-dimensional Lexicon activation space.
- `valence`: Pre-cortical directional tendency attached before the signal reaches the primary mind (analogous to warmth vs. pain).
- `related` / `conflicts`: Explicit excitatory (`+`) and inhibitory (`-`) edges consumed by Layer 2's lateral competition dynamics.

### 1.3 Five Stimulus & Modulation Channels
Four channels produce observations. Endocrine state modulates them. A projected record might look like this.

```json
{
  "channel": "somatic",
  "origin_id": "evt_01J8B",
  "origin_channel": "somatic",
  "lexicon_id": "somatic/strain",
  "signal": 0.72,
  "valence": -0.7,
  "noise_r": 0.15,
  "ref_id": "ref_01J8C",
  "ts": "2026-12-11T11:10:00Z"
}
```
The adapter assigns origin, trust, signal cap and optional positive noise variance under owner policy. A replay retains the original event ID, channel and observation time. Track all contributing roots for derived observations. Never infer independence from a new channel name.

1. **Physical / Somatic Sensors (`somatic`) — Owner Opt-In**
   - [M6b](../user/SOMATIC.md) observes `memory_used_ratio` on an approved somatic card. A separate owner rule evaluates emergency priority on a continuous series of direct readings. Only the simulator grants an emergency.
   - Further options include CPU temperature, load, fan speed, disk I/O and capacity, battery or AC state, network connectivity and host idle time.
   - Maps numeric readings via declarative `lexicon/` sensor rules into pre-cortical valence & activation pulses (`comfort`, `stillness`, `strain`, `alert`).
   - **Privacy Red Line for High-Sensitivity Ambient Sensors**: If a machine owner explicitly opts into optional ambient hardware (e.g., microphone, camera, light sensor), Layer 1 plugins **must perform local, real-time extraction of low-dimensional scalar features only** (e.g., ambient dB envelope, average luminance, frame motion energy). Raw audio/video frames are **never persisted to disk and never sent to any LLM**.

2. **Endocrine / Global Neuromodulators (`endocrine`)**
   - Rather than carrying specific topic text, slow-moving endocrine variables modulate global channel gains, baseline excitability, recombination bias, and gate thresholds across Layers 2 and 3 (`restlessness`, `satiety`, `strain`, `circadian`, `generativity`).
   - Driven by elapsed idle time, local clock/circadian curves, sustained somatic stress, accumulated Lexicon/trace density, and waking feedback outcomes (`reflect` / `explore` / `reach_out` / `dismiss`).

3. **Stochastic Noise × Memory Echo (`noise_memory`) — Owner Opt-In**
   - Periodically samples random slices from owner-authorized agent history (past context transcripts, harness logs such as Claude Code / Codex / Antigravity, local notes, and `open_loops`).
   - Match locally using aliases, links or bilingual retrieval. Sampling is bounded by the source budget. Resampling a fragment can recall an association without supplying new evidence.
   - Supports natural Markdown conventions for `open_loops` (e.g., unchecked `- [ ]` items automatically resonate with `epistemic/unresolved` until checked off).

4. **Limbic Working History (`limbic_history`)**
   - `reveried` retains a rolling internal subconscious buffer of sub-threshold activations, recent somatic trends, and partial cross-channel hits.
   - When idle, the daemon may revisit these traces to propose an association. Replays preserve the original evidence and its age.

5. **External Ambient Deltas (`external`) — Owner Opt-In**
   - [M6a](../user/SOURCES.md) reads bounded, named local snapshots in observation-only homes. It matches plain titles and never follows article links.
   - Planned extensions include built-in lightweight pollers (e.g., RSS/Atom) plus cross-platform `exec` source plugins (stateless script emitting minimal JSONL to `stdout`, receiving `REVERIE_SINCE` env hint, bounded by hard timeout & `max_items_per_poll`).
   - Store the mapping from opaque handle to locator in a private cache with an owner-defined TTL. Cache bounded excerpts only with separate consent. Expired handles return an explicit unavailable result.

### 1.4 Data handling

Use approved read-only mirrors that exclude credentials. Restrict resolved paths to those roots, reject link escapes and cap input size before matching. Filename globs are defense in depth. Strip control and bidi overrides. Start source plugins with an allowlisted environment. Keep raw hook output out of logs by default.

On revocation, stop collection, invalidate references, remove affected support and pending exports, and rebuild derived state from still-authorized data. Keep only permitted audit metadata under its own retention policy.

### 1.5 Proposed spark contracts

The [M9 design](SPARK_CONTRACTS.md#who-controls-the-message) extends the display boundary with separately reviewed wording and typed observations. A contract binds an approved card revision to a versioned view and message template. Keep it outside the current Markdown grammar. Pin the exact wording, declared fields and disclosure permissions. A contract can express a hypothesis or question. It cannot grant tools, change policy, admit a new source or serve as supporting evidence.

The runtime supplies only bounded, verified fields from authorized observations. The previous agent's wording remains attributable and the evidence stays distinguishable from that wording. Treat both as data. Never render arbitrary script text, raw observations or source locators. Keep private comparisons, scripts and messages out of permanent audit exports.

---

## Layer 2 — Working history and candidate generation

### 2.1 Evidence and replay

M3 implements [bounded local Markdown replay](../user/OBSERVATION.md) with a complete scan for withdrawals and deterministic sampling of new fragments. [Mixed observation](MIXED.md) shares the same trace limit across memory, articles and physical readings. Random walks, presence detection and learned edges remain experiments.

Keep a bounded pool of observations with original event ID, channel, timestamp, affected cards, provenance, signal, valence and opaque reference. Start with a configurable time window and trace count. Enforce both limits. A checked-off loop loses its unresolved support. Remove expired or revoked inputs and recompute affected estimates. Keep replay and deduplication metadata for the whole interval in which a source can be replayed.

An idle pass may revisit weak traces or follow a bounded number of `related` links. An active session can collect permitted observations without proposing wakes. Idle time may increase the chance of revisiting an association. It never refreshes its evidence. Two paths to the same event count once. Treat overlapping or uncertain origins conservatively. Repeated labels, aliases, copied feed items and number of plugin reports cannot establish independent corroboration.

### 2.2 Estimation under test

Use [the simulation reference models](SIMULATION.md) to compare exponential decay with a scalar Kalman approximation under identical policy and feedback rules. Concept match scores are heuristic signals. Keep eligibility independent of noise tuning. In particular, high measurement noise cannot enforce a hard source restriction. A low variance around zero activation supplies no positive evidence of interest.

For later sensor fusion, combine independent, unbiased measurements of the same quantity in the same units only. With finite positive variances $R_k$, the inverse-variance estimate is

$$z=\frac{\sum_k s_k/R_k}{\sum_k 1/R_k},\qquad R_{\rm eff}=\frac{1}{\sum_k 1/R_k}.$$

Skip the update when no valid measurement exists. Never add a historical estimate as a fresh independent measurement. If an experimental gate uses surprise, bound the measurement’s positive contribution $\max(0,K(z-x^-))$ and set it to zero on prediction-only steps. No raw innovation or certainty bonus in the first milestone.

### 2.3 Optional competition and learning

Start with explicit associations. Later experiments may add lateral inhibition, excitation and learned Hebbian edges. Learn once per accepted outcome on the surfaced pair, cap and decay implicit weights, and store them separately from authored cards. Explicit conflicts take precedence. Negative learned weights cannot create support.

If activation spreads, predict all entries from one snapshot. For $a_i=2^{-\Delta t/T_i}$ with half-life $T_i>0$, constrain the **final** positive input weights after all gains to

$$\sum_j\max(0,w_{ij}^{\rm final})\leq\rho(1-a_i),\qquad 0\leq\rho<1.$$

Recompute after elapsed time, graph edits, learning and modulation. Use a fixed integration step for this experiment and test behavior across step sizes. Clipping bounds activation. Convergence and useful behavior still require measurement. For uncertain coupled states the linear covariance prediction is $P^-=FPF^\top+Q$. A diagonal approximation discards correlations and needs separate error checks.

### 2.4 Optional sensor trends

For a continuous measurement, model level in the sensor’s units and velocity per second. With damping rate $k>0$ and elapsed seconds $d$, use the integrated transition

$$F(d)=\begin{bmatrix}1&(1-e^{-kd})/k\\0&e^{-kd}\end{bmatrix},\qquad H=\begin{bmatrix}1&0\end{bmatrix}.$$

Specify time-scaled process noise, range checks, normalization and a freshness deadline per sensor. Damping alone permits overshoot. Missing or stale samples cannot sustain emergency eligibility.

### 2.5 Output

Return supported singletons and coherent combinations with member IDs, source roots, original times and references. Keep alternatives for Layer 3. A single high preliminary activation must never hide an eligible runner-up or a physical emergency.

### 2.6 Proposed observation scripts

After assigning origin and time, make permitted observations available to [isolated scripts](SPARK_CONTRACTS.md#observation-scripts) independently of explicit links and lexical matches. The CLI would run the handlers. The deterministic core would validate the returned associations against supplied evidence and policy before using the shared gate.

A script could select a card, a reviewed variant and supporting handles, update bounded state, request a recheck or stay quiet. A timer, program state or second path to an existing origin supplies no independent support. Preserve the original channel and age. Enforce expiry and withdrawal across every path. An eligible candidate from an approved script can reach supervised delivery under the same policy as any other candidate.

---

## Layer 3 — Salience, policy and feedback

The first milestone uses the [reference score](SIMULATION.md). The five modulators below are hypotheses for later experiments. Compare them individually against the baseline before enabling them. Keep the default gate deterministic with zero model calls.

### 3.1 Five experimental modulators in $[0,1]^5$

| Hormone | Biological Analogue | Drivers | Global Modulation Effect |
| --- | --- | --- | --- |
| **`restlessness`** | Boredom | Rises with idle time and resets on interaction or productive wakes | May lower the routine threshold within limits. Creates no evidence and imposes no deadline to wake. |
| **`satiety`** | Endorphin / post-action calm | Spikes after `reflect`, `explore`, or `reach_out`; decays over hours | Creates a soft refractory period and raises threshold after meaningful engagement |
| **`strain`** | Cortisol / acute stress | Sustained negative `somatic` signals or severe `epistemic/unresolved` backlog; decays faster once cleared | Boosts aversive/alert (`valence < 0`) entries while suppressing idle wandering and `generativity` |
| **`circadian`** | Melatonin / sleep pressure | Smooth local-clock rhythm (customizable or zero-amplitude in `temperament.toml`) | Significantly elevates routine wake threshold during rest hours |
| **`generativity`** | Sex hormones / creative drive | Rises with accumulated Lexicon richness, Hebbian graph density, and unexpressed `reflect` backlog; **suppressed by `strain`**; discharges on outward creation (`explore`, `reach_out`, or Lexicon expansion) | Boosts cross-cluster excitatory spreading in Layer 2 and adds a synthesis bonus to multi-concept clusters ($\ge 2$ distinct concepts), nudging maturity toward creation rather than mere maintenance |

### 3.2 Seed-Derived Individualized Temperament (`temperament.toml`)
Seeded profiles are optional. The same seed and generator version should reproduce the same parameters.

- **Deterministic Genesis & Reseeding**:
  - `reverie init --seed <seed>` and `reverie temperament reseed --seed <new_seed>` would sample bounded time constants, sensitivities, circadian phase and base threshold from a versioned deterministic generator.
  - All derived concrete numbers, along with `seed` and `generator_version`, are written transparently into `temperament.toml` so they remain inspectable, reproducible, and manually overridable.
  - Updating the seed regenerates endocrine temperament parameters cleanly without wiping `lexicon/` or `state.db` memories.
- Validate generated and edited profiles under the same bounds. Neither can widen owner permissions or override a hard limit.

### 3.3 Habituation and adaptive threshold

Apply habituation **once**, during candidate scoring. Between events decay each $h_i$ exponentially in elapsed time. Clamp the updated habituation level to [0, 1]. Never subtract an entire habituation level on every prediction. The [feedback matrix](#feedback) defines experimental increments.

Relax the threshold toward its baseline over time so a quiet system can recover without feedback. Before clipping and relaxation, the proposed feedback increments balance when dismissals are 2/7 of `dismiss`, `explore` and `reach_out` combined. This arithmetic describes the rule only. Measure useful wakes, missed opportunities, cost and interruptions independently.

<a id="gate-order"></a>

### 3.4 Gate order

1. **Block all wakes** on pause, active or uncertain writer, startup/resume grace, workspace churn, unavailable policy or an exhausted absolute owner cap. A wrapped session remains busy for its lifetime.
2. **Check emergencies separately.** Disabled by default. Require fresh direct measurements satisfying the owner’s metric, duration and threshold rules, an independent debounce and a small emergency budget. A card, learned edge, text match or replay cannot confer this authority. Quiet hours still apply unless expressly waived for emergencies. A qualifying emergency takes priority and uses its own budget.
3. **Check routine eligibility.** Enforce hard quiet hours independently of soft circadian effects, daily budget, cooldown, issue snooze, freshness and actual supporting origins. External-only wakes need separate consent even after repeated sightings.
4. **Score every eligible candidate.** Apply habituation and any enabled modulation before ranking. Use the simulator’s deterministic tie-break. Without a qualifying routine candidate or emergency, stay silent. A future optional L1 check may only veto the selected proposal. Default `l1 = "none"`.
5. **Recheck before granting.** Reevaluate current policy, card revisions, evidence, presence, eligibility and budget. Invalidate a stale offer. Charge the relevant budget exactly once at grant, including a subsequent failed launch. Use the owner’s configured local civil day and zone. Clock rollback cannot reopen a spent day. Measure duration guards with monotonic time and enforce grace after ambiguous jumps. Decay over elapsed time without replaying missed polls.

---

<a id="delivery"></a>

## Layer 4 — Presence, claims and crash recovery

M4 implements the [local protocol](../user/DELIVERY.md) with fake writers. The subscriber checks for one offer at a time. Interactive, manual and hook clients simulate their roles. M5 adds [interactive wrapping and a supervised one-spark Codex client](../user/HARNESS.md). An automatic executable hook remains a design proposal.

### 4.1 One local coordinator

A single daemon holds the OS lock on `leases/active.lock` for its lifetime. It serializes logical leases for `interactive`, `manual` and `spark` clients in SQLite. CLI processes request leases over local IPC. Bind renew, release and feedback to a unique lease ID, owner and increasing grant generation. A PID is a diagnostic hint only.

`reverie wrap -- <cmd>` acquires before starting the harness, renews until it exits, and releases after the writer stops. `IDLE` means no active or unresolved cooperating writer. Passive activity checks may delay a wake. An unwrapped writer is outside this guarantee. Hosts with separate local locks cannot coordinate concurrent access to one identity.

`reverie pause [duration]`, `reverie resume` and the `PAUSED` sentinel control new wake grants. Require a quiet workspace and a grace interval after startup or resume. An expired deadline, lost connection or restarted daemon alone cannot establish that a previous writer stopped.

### 4.2 Spark envelope draft

The [implemented envelope](../../crates/reverie-core/src/projection/mod.rs) uses a numeric spark ID, epoch seconds, a core ID and a flat array of approved cards. Ordinary delivery includes only memory references. The separate [synthetic mixed experiment](REPLAY.md#timeline-and-authority) can include external support alongside selected memory. Only the confirmed consumer receives the actionable delivery. Grant credentials travel separately and never appear in audit or inbox exports. `fresh` marks evidence first observed during this decision. Channel records the original source even after replay.

**Current format, synthetic example.** This illustrates the day-3 decision from the [linked week](M7C_LINKED.md) with example card wording and a synthetic reference. The [Codex adapter](../../crates/reverie-cli/src/observer/delivery/harness/codex.rs) sends the fixed instruction followed by compact JSON. The expanded formatting below is for readability.

```json
{
  "protocol": "reverie/v0.1",
  "spark_id": 3,
  "emitted_at": 1894150800,
  "wake_kind": "routine",
  "core": "fresh-case",
  "cards": [
    {
      "lexicon_id": "fresh-case",
      "kind": "epistemic",
      "activation": 0.8,
      "card_text": "Does the reasoning transfer to a new example? Compare the same people under both cues."
    }
  ],
  "score": 0.8,
  "effective_threshold": 0.7,
  "refs": [
    {
      "ref_id": "ref_0000000000000000007",
      "lexicon_id": "fresh-case",
      "channel": "memory",
      "fresh": false
    }
  ],
  "allowed_outcomes": ["reflect", "explore", "reach_out", "dismiss", "defer"]
}
```

**M9 replay extension.** Add an attributed [message and typed evidence](SPARK_CONTRACTS.md#what-changes-for-the-waking-agent) to the envelope under a versioned opt-in protocol. Preserve `fresh` and distinguish it from [first observation since the previous completed spark](SPARK_CONTRACTS.md#what-changed-since-last-time). Render the reviewed template once. Bind the variant, content and authority to the grant after rechecking the underlying facts. Keep the offer limited to its ID and expiry. Existing consumers retain their current format.

### 4.3 One claim protocol for all transports

| State | Rule |
| --- | --- |
| `queued` | A bounded, expiring proposal. No writer, budget charge, feedback deadline or failure backoff. |
| `offered` | Offer only an ID and expiry. A claim requests ownership. Neither receipt nor an ACK permits work. An expired offer may return to the queue. |
| `granted` | In one transaction recheck the gate and absence of other writers, consume the offer, debit budget and assign one grant. Commit before confirming it to the winning consumer. Reject late and concurrent claims. |
| `completed` | Accept a matching outcome once. An identical retry returns the stored result. Reject conflicting or stale changes. A later exit signal cannot replace success. |
| `uncertain` | After a grant, a missing confirmation, timeout or disconnect can leave a live writer. Block further writers. Reconcile against the original grant and any external commit before closing it. Never automatically redeliver that spark. |
| `expired` | Discard stale, unclaimed work without learning or backoff. |

Subscribers and CLI clients use NDJSON over a user-restricted Unix socket or Windows named pipe. An inbox file is a discoverable proposal. Pull consumers must claim it through the daemon. A subscription conveys no authority.

A future fallback to the owner’s explicit `argv` hook would be allowed only while unclaimed. The daemon must win the same transaction for the hook before spawning it. Supply the envelope on stdin, with a private grant context for renewal and feedback. Bound execution by timeout and supervise the child process tree. Never invoke an implicit shell.

### 4.4 Persistence and failure handling

SQLite is authoritative for proposal, grant, budget, model state and outcome. A matching feedback transaction records the outcome, updates the model, closes the logical lease and records pending export work together. Export sanitized JSONL, inbox and outbox views separately by event ID. Repair partial writes and reconcile exports on restart. An external identity commit or notification lies outside that transaction.

Stop writing before submitting terminal feedback. If a consumer may still be writing, keep the grant unresolved until the old writer is known to have stopped or the destination rejects stale generations. Where possible, deduplicate destination actions by spark ID. Require operator reconciliation when the effect cannot be determined. After a confirmed failure without feedback, close with `no_feedback` and apply independent backoff (15 minutes doubling to 6 hours, reset by healthy feedback). Never train on a transport failure.

**Readiness check before live use.** Race two subscribers, an inbox reader, an interactive client and a late hook fallback. Crash at every transition, lose a grant response, retry feedback, and simulate a surviving child. Require at most one authorized writer, at most one budget debit per grant, one model update per accepted outcome, recoverable exports and no automatic retry of an uncertain effect.

---

## Layer 5 — Agent judgment and feedback

M4 and M5 accept all five outcomes from fake writers or a supervised Codex session. The optional outbox records a local event with no message body. See the [implemented adapter](../user/HARNESS.md) for current limits. The [M7 supervisor](REPLAY.md#review-between-sessions) also supports independent review of card drafts. M9 adds reference resolution, contract and script review to supervised replay. Authored outbox notes and pushes remain future work.

### 5.1 Wake cycle

1. Confirm the grant, load the identity and its boundaries, then inspect the approved cards and structured evidence in the envelope.
2. Choose `reflect`, `explore`, `reach_out`, `dismiss` or `defer`. During an active grant the M9 [inspection operation](SPARK_CONTRACTS.md#inspecting-evidence) returns a permitted, bounded view for a winning reference. Renew the grant during long work.
3. The agent or human may propose a new card. M9 also allows optional drafts of contracts and observation scripts. Review exact revisions separately from feedback. On reload retain unaffected state by stable card ID, invalidate pending work tied to old versions and drop dangling edges.
4. Finish any identity commit and stop all writing before submitting feedback. The daemon uses the accepted grant to determine the affected cards. External actions and local feedback are separate commits.

### 5.2 Proposed `reach_out` outbox extensions
`Reverie-d` core never bundles third-party IM, email, or notification SDKs:
- A future outbox could hold dated notes for the next interactive session.
- An active push would require an additional owner-approved hook. M5 supports only the optional local event.

<a id="feedback"></a>

### 5.3 Feedback and calibration

[Observation reviews](EXPERIMENT.md) describe a hypothetical wake. They never count as delivery feedback, change thresholds or mark evidence handled.

The M4 CLI reads the active consumer’s private grant context as JSON on stdin. A spark ID alone is insufficient. In this example the client supplies the context through a private pipe for spark 1.

```sh
reverie feedback 1 --outcome dismiss
```

The first simulation uses only the habituation and threshold columns plus issue-specific snoozing. Both delivery modes also apply configurable cooldowns. All numeric choices are provisional. The remaining columns describe later experiments. A proposed `--created` flag would report an authored contribution. `no_feedback` is a daemon result, never an agent choice.

| Outcome | `restlessness` | `satiety` | `generativity` | Cluster `habituation` | Threshold $\theta$ | Implicit Hebbian $w^{\text{hebb}}$ | Cooldown |
| --- | --- | --- | --- | --- | --- | --- | --- |
| **`reflect`** | Resets / drops sharply | Moderate rise (`+0.4`) | Accumulates gently (discharges if `--created`) | Moderate (`+0.35`) | Steady | Mild boost (`+Δ`) | Standard |
| **`explore`** | Resets | High rise (`+0.7`) | **Discharges** | Moderate (`+0.35`) | Gentle relax (`-0.02`) | Boost (`+2Δ`) | Standard |
| **`reach_out`** | Resets | Highest rise (`+0.9`) | **Discharges** | Elevated (`+0.50`) | Gentle relax (`-0.02`) | Boost (`+2Δ`) | **Extended** (anti-spam) |
| **`dismiss`** | Slight dip only | Steady | Steady | **Strong penalty (`+0.75`)** | **Tightens (`+0.05`)** | **Weakens (`-2Δ`)** | Extended |
| **`defer`** | Steady | Steady | Steady | Steady | Steady | Steady | This issue only (`--snooze`) |
| **`no_feedback`** | Steady | Steady | Steady | Steady | Steady | Steady | **Exponential backoff** |

### 5.4 Reference Integration with `varspool.org/me` (Zero Core Coupling)
An adapter for a persistent identity would own credentials, maintain a separate `$REVERIE_HOME` and expose a vetted read-only notes mirror. Its hook starts a sandboxed agent under a confirmed local grant, resumes the identity, commits any changes and submits feedback. Interactive sessions use `reverie wrap` on that same host. The daemon needs no identity secret. Verify the adapter’s commit and recovery behavior before enabling writes.

### 5.5 Inspection & Debugging CLI Surface

See the [command reference](../user/CLI.md) for v0.0.2. The v0.1 design also includes the planned commands below.

Available offline

- [`reverie init --seed <seed>`](../user/PROJECTION.md) creates missing files, including the fixed v1 profile and approvals for newly created stock cards.
- [`reverie dry-run [--trace | --json]`](../user/PROJECTION.md) previews a fresh memory snapshot without persistent changes or delivery.
- [`reverie daemon [--once] [--json]`](../user/OBSERVATION.md) observes approved local memory and commits a bounded SQLite snapshot.
- [`reverie lifecycle arm` and `reverie lifecycle stop`](../user/RECOVERY.md) control daemon starts. `reverie daemon --recover` requires armed observation authority. `reverie health` reports local operational state without disclosing decisions.
- [`reverie lifecycle` maintenance commands](../user/MAINTENANCE.md) manage retention, withdrawal, upgrade and rollback for eligible observation homes.
- [`reverie service`](../user/SERVICE.md) manages an opt-in observation job for the current login.
- [`reverie status [--json]`](../user/OBSERVATION.md) reads the latest committed decision, supporting evidence and recent summaries.
- [`reverie sim`](SIMULATION.md) runs the offline acceptance suite.
- [`reverie replay`](REPLAY.md) uses an embedded week, independent ledgers and a separate clock. Only its explicitly authorized synthetic mixed path can carry external references into a memory-supported grant.
- [`reverie shadow`](../user/HARNESS.md#compare-before-launching) compares retained observation-only polls with routine wake times.
- [`reverie shadow --channels`](EXPERIMENT.md#interpret-the-report) compares configurations at the same polls under explicit experiment consent.
- [`reverie review`](EXPERIMENT.md#instructions-for-the-reviewer) lists private questions and accepts judgments for that comparison.

Available with [local delivery](../user/DELIVERY.md#controls)

- [`reverie shadow --issue`](RECURRENCE.md#issue-shadow) reports when issue-level deduplication would have changed a proposal or spark grant.
- `reverie fake` exercises offer discovery, claims, renewal and completion in fake mode.
- `reverie pause [SECONDS]` and `reverie resume` control new sparks.
- `reverie status --json` also reports the current lease, budget, gate state and pending export work.
- `reverie feedback` accepts a private grant context. `reverie reconcile` resolves an uncertain generation after verification.
- [`reverie trial`](TRIAL.md) records routine wakes and private ratings for a separately authorized comparison.

Available with [owner-approved launches](../user/HARNESS.md)

- `reverie wrap -- <cmd>` coordinates interactive presence.
- `reverie codex [--offer ID]` claims at most one spark and supervises the process through feedback.

Planned runtime commands

- `reverie temperament reseed --seed <new_seed>`: Regenerates endocrine temperament parameters deterministically without touching `lexicon/` or `state.db`.
- Future status fields include endocrine state and optional learned edges.
- `reverie ref show <ref_id>` is a possible CLI for the proposed read-only `inspect(ref)` operation. A reference alone would convey no authority.

---

## Section 6 — Proposed stack and workspace

The sections below describe the proposed v0.1 design. For the current build, see the [core](../../crates/reverie-core/Cargo.toml) and [CLI](../../crates/reverie-cli/Cargo.toml) dependencies, [release targets](../user/INSTALL.md#use-a-release-archive) and [configuration files](../user/CONFIGURATION.md).

### 6.1 Target Platforms
- **First-class v0.1 targets**: **Linux**, **macOS**, and **Windows** (pre-built per-platform single binaries so any desktop/server agent can self-deploy with zero runtime dependencies).
- **Explicitly deferred**: Mobile platforms (Android / iOS) are out of scope for v0.1 due to fundamentally different background execution models.

### 6.2 Implementation Language & Compile-Time Safety: **Rust**
- **Single multi-role binary** (`reverie` / `reverie.exe`, with `reverie daemon` subcommand and optional `reveried` alias/symlink).
- **Projection boundary.** Distinguish `UntrustedRaw`, `TrustedLexiconCard` and `OpaqueRef` with private constructors. Validate loaded data before constructing trusted values. Types constrain how data flows. Origin checks and card approval decide what qualifies.
- **Packaging goal.** Bundle SQLite with FTS5 and use Rustls for TLS. Verify each release artifact on its target platform.

### 6.3 Cross-Platform Abstraction Matrix

| Subsystem | Linux / macOS | Windows | Rust Crate / Strategy |
| --- | --- | --- | --- |
| **Local Real-Time IPC** | Unix Domain Socket (`reverie.sock`, `0600`) | Named Pipe (`\\.\pipe\reverie-<hash>`, user DACL) | `interprocess` (shared NDJSON protocol) |
| **Daemon instance lock** | `flock` | `LockFileEx` | `fs4` or standard library lock |
| **Somatic Sensors** | `/sys/class/hwmon`, `/proc`, SMC/IOKit | WMI / Performance Counters | `sysinfo` + **graceful degradation** (missing metrics log once and skip cleanly) |
| **Process / Plugin Execution** | Unix process groups + signals | Win32 Job Objects + Ctrl-C handler | Explicit `argv` arrays (`std`/`tokio::process`), never implicit `sh -c` |
| **Default `$REVERIE_HOME`** | `~/.local/share/reverie-d` / `~/Library/Application Support/reverie-d` | `%LOCALAPPDATA%\reverie-d` | `directories` (`$REVERIE_HOME` env always overrides) |
| **Service Hosting** | `systemd --user` / `launchd` LaunchAgent | Windows Task Scheduler | Optional [`reverie service`](../user/SERVICE.md) for observation |

### 6.4 Minimal Core Crate Stack
- **Async & CLI**: `tokio` (minimal features), `clap` (derive)
- **Storage** — `rusqlite` with `bundled`. Test creating an FTS5 table on each target.
- **Serialization & Config**: `serde`, `serde_json`, `toml`, lightweight YAML frontmatter parser
- **Cross-Platform OS Layer**: `sysinfo`, `interprocess`, `fs4`, `directories`
- **External feeds** — M6a uses `roxmltree` and `jiff` on local snapshots. A network adapter could use `reqwest` with Rustls, plus `feed-rs`. Pin compatible versions and verify feature names when introducing dependencies.
- **Reproducibility** — Version the generator and stable ordering rules. Test seeded traces on each target. Keep live grant IDs separate from simulation randomness.
- **Dynamics** — Implement the two reference models and shared decision logic first.

### 6.5 Repository layout

```text
reverie-d/
├── crates/
│   ├── reverie-core/     # Deterministic gate, projection, rules and simulation
│   └── reverie-cli/      # CLI, observation, delivery, fixtures and examples
└── docs/
    ├── user/             # Usage guides, release notes and translations
    └── developer/        # Design, plans, test reports and translations
```

### 6.6 Release matrix

The [native build workflow](../../.github/workflows/build.yml) packages four targets. See [installation](../user/INSTALL.md) for archive names, compatibility and verification. Packaging a CLI does not qualify a host for unattended operation.

- Linux GNU — `x86_64-unknown-linux-gnu`
- macOS — `aarch64-apple-darwin`, `x86_64-apple-darwin`
- Windows — `x86_64-pc-windows-msvc`

---

## Local State Layout (`$REVERIE_HOME`)

Each identity runs with an isolated `$REVERIE_HOME`:

```text
$REVERIE_HOME/
├── consent.toml      # Owner-controlled sensory, history, external, and wake_hook permissions
├── temperament.toml  # Agent-controlled seed-derived endocrine constants & gate config
├── lexicon/          # Agent-deployed & continuously evolved trusted concept cards (*.md)
├── state.db          # Observations and optional delivery, study and recovery state
├── sparks.jsonl      # Recoverable, sanitized audit export
├── reverie.sock      # Local NDJSON IPC (named pipe on Windows)
├── inbox/            # Discoverable offers, no grant credentials
├── outbox/           # Optional M4 reach_out event view
├── leases/           # Daemon lock and short-lived lifecycle commit lock
├── STOPPED           # Optional persistent daemon stop
├── recovery.id       # Enrollment, optional maintenance policy and current attempt
├── WITHDRAWN         # Permanent closure of a disposable study
├── service.json      # Optional login registration and approval
├── service-run.json  # Latest supervisor state and crash budget
└── logs/             # Bounded operational diagnostics
```

---

## Implementation order

1. **[Offline simulation](SIMULATION.md) — implemented.** Both estimators pass the synthetic suite. Simple decay remains the baseline.
2. **[Projection and policy](../user/PROJECTION.md) — implemented for one snapshot.** Validate consent, pin card revisions and check that private markers stay out of reports.
3. **[Observation over time](../user/OBSERVATION.md) — implemented.** Preserve origin, source age and revocation through replay and restarts.
4. **[Local delivery](../user/DELIVERY.md) — implemented with fake writers.** Exercise the [claim and recovery tests](#delivery) before connecting a real identity.
5. **[Supervised integration](../user/HARNESS.md) — implemented for Codex CLI.** Verify packaging, real resource use and native process supervision on each target. Evaluate additional models only against measured baselines.
6. **[External observation](../user/SOURCES.md) — implemented for local snapshots.** Test feed lineage and revocation independently.
7. **[Physical observation](../user/SOMATIC.md) — implemented for one RAM metric.** Verify sustained direct measurements independently of card gains. Live emergency delivery remains disabled.
8. **[Mixed observation](MIXED.md) — implemented.** Test each source combination against the same memory timeline. Track displaced opportunities and distinguish emergency grants from routine grants.
9. **[Field experiment infrastructure](EXPERIMENT.md) — implemented.** Both M7b pilot rounds ended early. The [revised M7 plan](M7_PLAN.md) reached [offline verification](M7_READINESS.md) and [three supervised deliveries](M7C_LINKED.md). All study approvals are consumed.
10. **[Observation lifecycle](../user/RECOVERY.md) — implemented.** Enforce durable stops and owner-approved recovery on the foreground daemon. Bound retries across process restarts and resolve interrupted attempts against SQLite. The [user service](../user/SERVICE.md) can launch a recovery worker at login and bounds unexpected exits outside a poll. [Maintenance](../user/MAINTENANCE.md) can finish due cleanup before restarting.
11. **[Agent-authored sparks](M9_PLAN.md) — implemented in supervised replay.** Test contracts, scripts and inspection with Codex as both the author and the recipient.
