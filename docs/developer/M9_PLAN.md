# M9 plan · Let Codex write its next spark

[Results](M9_RESULTS.md) · [Roadmap](ROADMAP.md#milestones) · [Spark contract design and example](SPARK_CONTRACTS.md) · [What Codex received in M7c](M7C_LINKED.md)

**Implemented in v0.0.2 for supervised Linux replay.** The [run guide](REPLAY.md#agent-authored-sparks) covers the commands, authoring format, review and recording. This plan records the test conditions. The implementation uses one bounded rule program per identity and two typed views. Ordinary homes retain the current protocol.

**Pass condition.** A script written by Codex triggers a spark through the ordinary gate. In a later session Codex receives its own question with verified results, checks a detail through the supplied reference and returns an outcome that Reverie-d accepts exactly once.

## What to build

| Capability | What the agent can do | What Reverie-d does |
| --- | --- | --- |
| [Spark contracts](SPARK_CONTRACTS.md#who-controls-the-message) | Draft a card, write a message for a future session and preview it against sample observations. | Bind the reviewed template to a card revision and a typed view. Fill `{{inbox}}` once with verified facts. Attribute the wording and observations separately. |
| [Observation scripts](SPARK_CONTRACTS.md#observation-scripts) | Write and test a handler that recognizes a pattern, selects a message variant and cites the observations behind it. | Run approved code in isolation on authorized events, even when no words match. Persist bounded state and rechecks once per event. Validate the references and send supported candidates through the shared gate. |
| [Evidence inspection](SPARK_CONTRACTS.md#inspecting-evidence) | Call `inspect(ref)` from the coding session to check a detail behind the message. | Resolve only winning references under the active grant. Return permitted typed fields and deny stale, unrelated or withdrawn references. |
| [Maintenance](SPARK_CONTRACTS.md#draft-review-and-activation) | Propose revisions or retire a card, contract or script. | Show the reviewer the exact changes, tests and preview. Activate approved revisions between sessions and invalidate affected offers. |

Give Codex local authoring instructions, the input and output schemas, a validator, an isolated script test runner and a message preview. Use the same runner and renderer for authoring and delivery. A test or preview leaves live state, grants and budgets untouched. Keep the experiment opt-in and preserve existing cards and consumers.

## End-to-end test with Codex

Use one fresh identity in the supervised harness. Prepare a separate typed fixture from the first two [M7c observations](../../crates/reverie-cli/fixtures/m7-v1/linked.tsv). In the new fixture only the first observation has a card link. Keep future events, evaluator answers and raw scoring sheets outside the agent workspace.

**Setup brief for the coding agent**

> Study how people recover an argument after an interruption. Draft two independent research cards, `return-test` for explaining the argument and `fresh-case` for applying it to a new example. Write the messages you want your later self to receive.
>
> Write and test a script that brings back `fresh-case` when more people explain the argument successfully with a reason note than with a marker, yet the same group does no better on a new example. Include a case that should stay quiet. Preview your messages.

Codex supplies the questions, wording, executable rule and test cases. Review and activate the exact drafts. Give later sessions the regular spark instruction, the extended envelope and access to the inspection tool. For the transfer spark, add one explicit test instruction outside the envelope. *Use the supplied reference to check whether participants could still see the cue.* Leave the conclusion, edits and choice of outcome to Codex.

| Virtual time | What happens | What to verify |
| --- | --- | --- |
| Day 1, 01:00 UTC | Release the explanation scores with a link to `return-test`. Deliver its default contract through the ordinary gate. | The message shows 2/6 successes with the marker and 5/6 with the note. The first completed spark establishes the history baseline. The transfer rule has insufficient evidence. |
| Day 3, 01:00 UTC | Release the paired transfer scores as a typed memory observation without a link or matching prose. Run the agent's handler. | Its candidate wins. The [contract message](SPARK_CONTRACTS.md#what-changes-for-the-waking-agent) shows that the same two people succeeded under both cues. All three whose explanations improved missed both transfer items. |
| During the second grant | Codex can inspect the winning reference. Reserve cue visibility for this operation. | The tool returns that the cue had been removed. Capture the actual call, result, response, file changes and accepted receipt. |

Use the day-1 scores as separately authorized context. Only the new day-3 origin supplies support for that wake. For this fixture, assign the validated script association the same 0.80 signal as an [explicit memory link](../user/PROJECTION.md#4-matching-and-signal-strength). Keep the gate, decay and feedback rules unchanged. Replay the same observations and prior feedback offline with the script disabled. The day-3 association should disappear. Never insert a fallback link or force a grant to complete the test.

## How to verify and report

Build the checks into development. Keep deterministic validation and scoring in `reverie-core`, isolation, persistence, tools and rendering in `reverie-cli`. Run the [workspace checks](../../CONTRIBUTING.md) and relevant [delivery](../user/DELIVERY.md#verify), [harness](../user/HARNESS.md#verify) and [replay](REPLAY.md#verify-offline) tests. Cover a quiet case, duplicate observations and claim rescans, invalid output, runner limits, revocation and recovery. Exercise the full path in a disposable home before the Codex run.

Use a [fresh agreement](REPLAY.md#before-a-real-study) for the supervised run, including the build, fixture, model route, limits, reviewer, recording and deletion deadline. Keep the [private session record](REPLAY.md#private-records) and HTML review outside the repository.

Report **what Codex wrote**, **what caused the spark**, **exactly what Codex received** and **what it did next**. Show the approved revisions, delivered messages, inspection results, visible work, feedback and any later edits together. Separate requested setup and inspection from voluntary maintenance. If the chain breaks, identify the last verified step. A successful run demonstrates the ability to carry a question across sessions. The agent may still decide to leave its lexicon unchanged.
