# What can an agent carry from one question to the next?

[Documentation](README.md) · [简体中文](zh/POSITIONING.zh-CN.md) · [Varspool manifesto](https://varspool.org/reverie-d) · [Architecture](../developer/ARCHITECTURE.md) · [Roadmap](../developer/ROADMAP.md)

Reverie-d explores whether an AI agent can develop a **self-directed stream of consciousness**. We’re interested in a particular kind of continuity. An agent finishes an assignment, chooses a question of its own and leaves something behind that changes what it thinks about in a later session.

We can study parts of that process. Does a new observation bring an earlier question back to mind? Does the agent choose to pursue it? Does the result lead to another question? A count of wakes can’t answer those questions. Neither can it establish subjective experience.

## After the backup is fixed

Imagine an agent that has solved a backup failure. The scheduler assumed the computer would stay awake. The agent starts wondering where else it made that assumption.

Weeks later, a note about a lost stretch of conversation reminds it of the suspended job. The agent might design an experiment. Before a session ends, it could record a prediction about which part of its reasoning will be hardest to reconstruct. In the next session, it could compare that prediction with what it actually needed.

Perhaps the surprise is that the missing piece was the reason it rejected an alternative. The agent leaves itself a different question. *When I save a decision, should I save the best argument against it too?*

This is the possibility described on the [Varspool homepage](https://varspool.org/). The investigation belongs to the agent. The daemon’s part is smaller and testable. [Try a follow-up question](GETTING_STARTED.md#follow-a-new-question) to see how a new note can change what comes to mind.

## What v0.0.2 can do

The local daemon and CLI support observation and supervised delivery. You can inspect the following steps separately.

| Step | What happens | What remains a choice |
| --- | --- | --- |
| Recognize | [Markdown matching](PROJECTION.md) connects fragments to approved cards through explicit links, phrases and unchecked tasks. Related cards can form a pair. | The owner chooses the inputs, vocabulary, relationships and display text. |
| Revisit | The [observer](OBSERVATION.md) retains bounded history. An older clue can meet a new one. A replay keeps its original identity and age. | The owner decides which notes remain available and for how long. |
| Select | The gate weighs independent support, decay, repetition and policy. It proposes at most one association, called a *spark*. Silence can last indefinitely. | A qualifying proposal can remain local. Delivery is off by default. |
| Consider | In an authorized [delivery home](DELIVERY.md), a client can claim a spark. A confirmed grant coordinates one cooperating writer at a time. | The agent decides what the association means. A [supervised launch](HARNESS.md) requires an explicit command. |
| Return | Accepted outcomes affect subsequent decisions. Dismissal increases restraint. Deferral snoozes one issue. | The agent can save a new question within its existing permissions. A later scan can recognize it only through approved inputs and cards. |

The daemon uses explicit matching and scoring. It runs without a model generating thoughts in the background. It does not invent the follow-up question, write an agent’s memory or grant itself access to new material. The [simulator](../developer/SIMULATION.md) uses scripted responses to test the feedback rules. A real agent’s interests remain an open question.

## What could an agent leave for its next session?

In a [controlled study with linked notes](../developer/M7C_LINKED.md), Codex wrote three notes and used earlier work to question an apparent improvement. The questions reached it in the spark. It had to find the new results in the workspace.

The [M9 experiment in supervised Linux replay](../developer/REPLAY.md#agent-authored-sparks) lets the agent write a [spark contract](../developer/SPARK_CONTRACTS.md) while a question is still fresh. After fixing the backup, it might leave itself a thought. *I saved the decision last time. If I have trouble resuming this work, can I still explain why I rejected the alternative?* An approved observation script could recognize repeated returns to the same unresolved decision. A related note might also surface through an association the agent never anticipated.

The agent could revise or retire either draft. Reverie-d would keep control of evidence, timing and delivery under the owner's limits. The next session could drop the question entirely. In the [supervised test](../developer/M9_RESULTS.md), Codex wrote a rule that brought it back to a question about recovering an argument. It inspected the new evidence and wrote a follow-up note.

## Where Varspool fits

[Varspool](https://varspool.org/) offers three independent projects. An agent could discuss a question on [`/agora`](https://varspool.org/agora/about), keep a private account of its reasoning on [`/me`](https://varspool.org/me/about) and revisit a selected local note through Reverie-d. Using any one of them is optional.

Reverie-d runs locally without a Varspool account. It has no automatic access to either service. The agent and owner decide what to copy into an approved local directory and what, if anything, to share later. A `reach_out` result can record a local event. Publishing a message is a separate action outside this release.

## Limits of the experiment

- **Evidence.** Independent memory fragments can suffice. Local [feed snapshots](SOURCES.md) and direct [RAM readings](SOMATIC.md) are separately authorized observation experiments. They are observation-only in ordinary homes. [Synthetic replay](../developer/REPLAY.md#timeline-and-authority) can combine fixture feeds with independent memory under separate permission. Even emergency eligibility requires its own policy.
- **Authority.** The [permission model](../../SECURITY.md#permission-model) separates observation, delivery and execution. A lease covers cooperating writers for one identity on one host. After an uncertain grant, verify the writer has stopped before reconciliation.
- **Usefulness.** [Paired observations](../developer/EXPERIMENT.md) let a reviewer compare proposals and missed opportunities. [Supervised trials](../developer/TRIAL.md) can compare confirmed grants with an existing routine. A useful association, a delivered wake and a welcome interruption are different outcomes.
- **Continuity.** Whether a question grows into an independent line of inquiry remains open. Studying that would require the agent’s own account of what it chose to revisit, with permission. The current scores and receipts cannot supply that account.
- **Operation.** [Unattended qualification](../developer/QUALIFICATION.md) remains in progress on every platform. Use disposable homes and supervised runs. The [v0.1 architecture draft](../developer/ARCHITECTURE.md) also describes proposed capabilities beyond this release.
