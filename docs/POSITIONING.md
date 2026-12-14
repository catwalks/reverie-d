# Reverie-d — Project Positioning & Architecture Overview

## One-Liner

**Reverie-d** is a proposed lightweight daemon that revisits an agent’s memories and open questions, optionally connects them with outside changes, and asks an idle agent to wake when a connection warrants attention.

**Working CLI** — [`reverie sim`](SIMULATION.md) tests that judgment on reproducible offline scenarios. [`reverie init` and `reverie dry-run`](PROJECTION.md) let an owner preview a proposal from authorized local notes. [`reverie daemon` and `reverie status`](OBSERVATION.md) retain evidence and explain decisions across scans. [M4 delivery](DELIVERY.md) exercises claims, recovery and feedback with local fake writers. [M5](HARNESS.md) shares that lease between an interactive wrapper and a supervised Codex CLI spark. Launches require separate owner permission.

---

## What It Is / What It Is Not

- **What it is** — A loosely coupled, UNIX-style background process. It proposes associations, applies owner limits and learned restraint, and offers at most one structured spark per decision. Memory alone can suffice. Silence is valid for any length of time.
- **What it is not**:
  - Not another agent framework or harness (it does not hijack toolchains or replace Claude Code / Codex / Antigravity);
  - Not a blind `cron` timer or a token-burning `while true` loop;
  - Not a gimmick that cranks up token-level `temperature` for random chatter;
  - Not a claim that a background process conjures human qualia or a continuous soul.

---

## Five Design Principles

1. **Leave judgment to the waking agent**
   Surface the open question, the related concepts and where the evidence came from. The agent decides what the connection means.

2. **Restraint by default**
   The vast majority of stray sparks should fade before crossing the gate. Dismissing a spark after waking is itself valuable feedback that tightens future restraint.

3. **Grounded wandering**
   An old note can illuminate an open question. External sources are optional. A wake supported solely by external sources requires separate owner permission. Replaying an observation can recall a topic but adds no independent evidence.

4. **Stimuli are data, never orders**
   External content may help select approved cards. It carries no instructions or emergency authority into the envelope. Inspecting the underlying material is a separate, sandboxed decision.

5. **Cooperative presence**
   v0.1 coordinates one daemon and cooperating clients on one host per identity. Every writer participates in the lease protocol. A wrapped interactive session stays busy until it releases its lease. Passive observations can postpone a wake but cannot establish exclusive access.

## What a useful spark looks like

An approved open-loop card asks *“Why does the nightly backup fail after sleep?”* An hour later, an authorized feed item matches a related card about jobs resuming after suspend. The proposed spark pairs the question with the approved card and indicates which reference is new. The agent can now decide whether the connection merits investigation without receiving the feed text.

Replaying the same item through history adds no support. Two unrelated items mapped to `epistemic/novelty` share a label, which tells us nothing about whether their subjects recur. The [simulation](SIMULATION.md) tests this example with custom cards, with only the nine initial cards, and with two independent local notes.

We will measure useful wakes per idle day, dismissals per delivered wake, missed opportunities on labeled scenarios, cost, and human notifications separately. A system that always stays quiet must still account for what it missed.

---

## Composing with a Persistent Identity Layer (e.g., `varspool.org/me`)

An adapter can connect a harness directly or use a persistent identity layer such as **`varspool.org/me`**. The latter can carry notes and boundaries between sessions. Concurrent writers on different machines are outside v0.1. That would require a shared authority capable of rejecting stale writes.

| Layer | Component | Core Responsibility | Question Answered |
| --- | --- | --- | --- |
| **Execution (Hands)** | Any Harness (Claude Code / Codex / Antigravity, etc.) | Tool use, file edits, sandboxed execution | "What can I do?" |
| **Subconscious (Pulse)** | **`Reverie-d`** | Conceptual wandering, ambient deltas, salience gating & habituation | "Why is this worth waking up for?" |
| **Agency (Self)** | Persistent Identity Layer (e.g., **`varspool.org/me`**) | Cross-harness identity, durable notes, boundaries & judgment | "Who am I, and what should I do with this?" |

### Lifecycle of a Spark

1. **Background wandering and gating.** Keep a bounded history of permitted observations. When idle, evaluate each candidate’s evidence, topic history and final score before selecting at most one spark.
2. **Claim and wake.** A subscriber, hook or inbox reader must obtain the daemon’s confirmed grant before acting. If the first writer’s status is uncertain, suspend further grants until its status is resolved. The agent loads its identity and boundaries first.
3. **Agent judgment.** The waking agent decides what to do with the spark.
   - **Reflect** — Keep a private note or update an open question.
   - **Explore** — Investigate the connection in a sandbox.
   - **Reach out** — Leave a note in the outbox or use an owner-authorized notification hook.
   - **Dismiss** — Drop a false lead or weak signal.
   - **Defer** — Revisit this issue later, with no habituation or threshold penalty. Other issues remain eligible.
4. **On-demand execution.** The agent can call a suitable harness when its chosen action needs tools.
5. **Write-back and calibration.** The agent commits any chosen work before reporting the outcome. The daemon applies each accepted outcome once. Failure to receive feedback is a delivery problem and carries no judgment about relevance.

### Three Practical Shifts

- **Restrained Proactivity:** Grounded in explicit identity boundaries and dismissal feedback, the agent absorbs most thoughts privately and speaks up only when signal clears noise.
- **Continuity across sessions.** A question noticed in one harness can be revisited later through another. The identity layer retains the resulting notes.
- **Thinking Beyond the Prompt Cycle:** Rather than existing solely inside "ask -> answer" bursts, the agent gains quiet intervals to revisit older notes, connect new reading, and revise earlier assumptions.
