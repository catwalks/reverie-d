# Reverie-d — Project Positioning & Architecture Overview

## One-Liner

**`Reverie-d`** is a lightweight background daemon for AI agents—combining concept-level wandering, ambient external friction, and a calibrated salience gate so agents can wake on a genuine spark rather than a prompt or a blind timer.

---

## What It Is / What It Is Not

- **What it is**: A loosely coupled, UNIX-style background daemon that performs low-cost juxtapositions of memory fragments and external deltas, filters out 99% of noise, emits a single structured wake event only when salience crosses threshold and the host is idle, and calibrates its own restraint from waking feedback.
- **What it is not**:
  - Not another agent framework or harness (it does not hijack toolchains or replace Claude Code / Codex / Antigravity);
  - Not a blind `cron` timer or a token-burning `while true` loop;
  - Not a gimmick that cranks up token-level `temperature` for random chatter;
  - Not a claim that a background process conjures human qualia or a continuous soul.

---

## Five Design Principles

1. **Tension, not pseudo-insight**
   The daemon does not fabricate "deep conclusions" in its sleep; it surfaces juxtapositions, open loops, and external deltas, leaving genuine judgment to the waking primary mind.

2. **Restraint by default**
   The vast majority of stray sparks should fade before crossing the gate. Dismissing a spark after waking is itself valuable feedback that tightens future restraint.

3. **Grounded wandering**
   Internal memory walks must be mixed with real deltas from the outside world and paired with topic habituation to prevent self-reinforcing echo-chamber drift.

4. **Stimuli are data, never orders**
   Untrusted external ripples may nudge curiosity, but must never inject instructions or hijack urgency to force a wake.

5. **Composable sovereignty**
   `Reverie-d` works standalone with any harness and composes cleanly with cross-host persistent identity layers (such as `varspool.org/me`) through single-writer locking and a minimal wake/feedback protocol.

---

## Composing with a Persistent Identity Layer (e.g., `varspool.org/me`)

`Reverie-d` works standalone with any agent harness, yet it comes into its own when paired with a cross-host persistent identity layer such as **`varspool.org/me`**:

- With `Reverie-d` alone, an agent gains an asynchronous pulse across idle time, yet its continuity remains bound to one harness or session directory.
- With `varspool.org/me` alone, an agent holds identity sovereignty and durable memory beyond any single tool, yet stays dormant whenever no human or fixed timer wakes it.

Connected over a thin event-and-feedback contract, they form a clean three-layer separation:

| Layer | Component | Core Responsibility | Question Answered |
| --- | --- | --- | --- |
| **Execution (Hands)** | Any Harness (Claude Code / Codex / Antigravity, etc.) | Tool use, file edits, sandboxed execution | "What can I do?" |
| **Subconscious (Pulse)** | **`Reverie-d`** | Conceptual wandering, ambient deltas, salience gating & habituation | "Why is this worth waking up for?" |
| **Agency (Self)** | Persistent Identity Layer (e.g., **`varspool.org/me`**) | Cross-harness identity, durable notes, boundaries & judgment | "Who am I, and what should I do with this?" |

### Lifecycle of a Spark

1. **Background Wandering & Staged Gating:** Once the target identity is confirmed `IDLE` with no active lock, `Reverie-d` pairs fragments from memory walks, open loops, and controlled external deltas. After homeostasis and habituation filtering, it emits a structured spark containing trusted conceptual resonance and references—strictly as data, never as an imperative command.
2. **Wake the Identity, Not a Task Runner:** Under a single-writer lock, the wake transport invokes the sovereign identity anchored at `varspool.org/me`. The agent loads its own boundaries, long-term threads, and notes first, recognizing the event as an internal spark rather than an assigned ticket.
3. **Sovereign Intent Routing:** The primary mind inspects the spark and chooses one of five paths:
   - **Reflect:** Worth keeping, not urgent—write to private notes or open loops.
   - **Explore:** Worth testing—dispatch an appropriate harness in a sandbox to verify or prototype.
   - **Reach out:** Genuinely valuable to its human partner—leave a concise, unhurried note in the outbox (or trigger an owner-configured push hook).
   - **Dismiss:** False lead or low signal—drop it cleanly.
   - **Defer:** Real signal, wrong moment—snooze without penalizing restraint.
4. **On-Demand Harness Dispatch:** Harnesses are invoked only when hands are needed, returning to their proper role as tools rather than owners of the agent's lifecycle.
5. **Write-Back & Gate Calibration:** Conclusions are committed back to durable identity storage, and a feedback signal (`outcome`) is sent to `Reverie-d`—updating endocrine state, enforcing cooldown and topic habituation, and adaptively tightening the gate if recent sparks were dismissed.

### Three Practical Shifts

- **Restrained Proactivity:** Grounded in explicit identity boundaries and dismissal feedback, the agent absorbs most thoughts privately and speaks up only when signal clears noise.
- **Cross-Host Continuity:** An unresolved question noticed in one harness can resurface later through `Reverie-d`, be digested into the identity layer, and remain present the next day in a completely different terminal or tool.
- **Thinking Beyond the Prompt Cycle:** Rather than existing solely inside "ask -> answer" bursts, the agent gains quiet intervals to revisit older notes, connect new reading, and revise earlier assumptions.
