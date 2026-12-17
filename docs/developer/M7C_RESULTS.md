# M7c results · First supervised study

[Next study · Complete week](M7C_WEEK.md) · [Protocol](M7_PLAN.md#required-report) · [Preflight and offline cases](M7_READINESS.md) · [Operator guide](REPLAY.md) · [Review worksheet](M7_REVIEW.md)

**Stopped during initialization on 2026-12-17.** The isolated Codex process started. Our adapter refused the first HTTP 200 response before reading its body. There was no verified reply, no initial lexicon and no scheduled scan. This run gives **no evidence about how Codex would respond to a spark**. The single-use approval was consumed. There was no retry.

## Run conditions

| Setting | Approved and observed |
| --- | --- |
| Build | Branch `0.0.2` at `5ee79a0`, package `0.0.1`. The [preflight table](M7_READINESS.md#verification-for-the-authorized-study) gives SHA-256 digests for the supervisor, CLI, gateway and companion. Ubuntu 24.04.3 on x86-64 WSL2, stable Rust 1.100.1 and Python 3.12.3. |
| Identity and materials | Fresh disposable identity, [`m7-v1`](../../crates/reverie-cli/fixtures/m7-v1), manifest SHA-256 `39c40cff5866da9c0db432f4fc6ed40d19ec8db4ba81b8dbcfb920969fa63ca3`. Synthetic mixed evidence authorized. Simple decay and literal aliases. |
| Actor | Standalone Codex CLI 0.178.0 in an isolated Linux process. Requested `gpt-6.2-sol` with medium effort. A separate local adapter used the existing Codex ChatGPT sign-in. The catalog listed the requested settings. The effective model for this request is unverified. |
| Limits | One initialization, seven sparks at most, two per virtual UTC day, 64 model requests, 180 real seconds per invocation and 3,600 seconds total including pauses. |
| Review | Independent operator review of exact draft revisions and expanded private recording for the owner and operator only. No drafts were available. The offline lexicon was never installed. There is no initial approved lexicon digest. |
| Real time | Started at 03:09:14 UTC. Supervisor elapsed time was 3.215 s, including 3.185 s paused. Both foreground processes were confirmed stopped by 03:09:35 UTC. |
| Virtual time | Held at 2030-01-07 00:00 UTC. Zero of 604,800 seconds and zero of 10,080 scans. All seven days were omitted, including all 24 scheduled memory changes and 70 feed deliveries. There was no last scan or observation-only interval. |

## What happened

| Reservation | Trigger and input | Process and actions | Outcome and receipt | Durable effects and later use |
| --- | --- | --- | --- | --- |
| Generation 1, virtual offset 0 | Initialization with the identity brief, local guide and synthetic history. No offer, spark envelope or input rating. | Reserved at 0.075 s. Launcher at 1.092 s, confirmed CLI start at 1.358 s and `turn.started` at 1.731 s. No observed tool calls or verified reads. | One request at 03:09:16 UTC. Supervisor recorded `provider_unavailable`. No completed session, verified response, outcome or receipt. | Workspace identical before and after. Zero card or note changes, approvals, rejections, activations or later matches. No spark debit or feedback. |

**No spark rows exist.** There were zero proposals, silent scans, suppressions, repeated issues, expired offers, grants, spark launches, failed starts, timeouts, receipt retries or limit violations. The one started initialization has a missing result. The absence of scans prevents a judgment about restraint. There was no envelope to rate for information value and no edit to remove in a later comparison.

One of 64 request slots was reserved. No second request was made. Neither per-request usage nor a CLI session total was available. Token consumption, charges and the provider's final disposition are unknown. The private recording includes the exact initialization instruction, starting workspace, observed events and request record. A normal final snapshot was never emitted. An independent comparison after shutdown verified that the workspace bytes were unchanged.

## Failure and offline checks

**Blocking failure in the original adapter.** The response path in `5ee79a0` returned status 51 only after HTTP 200 when the media type did not exactly match `text/event-stream` after removing parameters and whitespace. It discarded the header value and stopped before parsing the body. The header may have been absent or differently labeled. The validity of the body is unknown. HTTP 200 alone establishes neither successful inference nor provider completion.

The [Codex 0.178.0 transport](https://github.com/openai/codex/blob/rust-v0.178.0/codex-rs/http-client/src/transport.rs#L244-L296) passes successful response bytes to the [Responses endpoint](https://github.com/openai/codex/blob/rust-v0.178.0/codex-rs/codex-api/src/endpoint/responses.rs#L165-L200) and its [event parser](https://github.com/openai/codex/blob/rust-v0.178.0/codex-rs/codex-api/src/sse/responses.rs). Our original check could discard a valid event stream before that parser saw it.

**Smallest reproduction.** A local TLS fixture returned HTTP 200 and the same synthetic server-sent events with a matching model and one completion. Only the content-type label changed. The expected behavior was to validate the complete stream before handing it to the writer. These labels are test inputs. The original live label remains unknown.

| Synthetic content type | Original companion at `5ee79a0` | Revised companion and gateway at `bbc85f3` |
| --- | --- | --- |
| `text/event-stream` | Accepted | Accepted |
| `Text/Event-Stream` | Status 51 | Accepted |
| Absent | Status 51 | Accepted |
| `text/plain` | Status 51 | Accepted |

The [revised gateway and companion](REPLAY.md#isolated-codex-chatgpt-adapter) check the model and completion before forwarding any bytes. They reject mismatched models, HTML, ordinary JSON, error events and incomplete or duplicate completions. The gateway can privately record the media category without storing raw headers. The checks below were offline. The [next study](M7C_WEEK.md#adapter-and-recording) subsequently verified this revision live. It cannot recover the first response.

| Revised artifact used in offline checks and the next study | SHA-256 |
| --- | --- |
| [Gateway](../../crates/reverie-cli/examples/m7_gateway.py) | `14ce41a5a743a227f47edbc285e0ec1f9f4c4c15529b9339d6c070d49b7d8189` |
| [Companion](../../crates/reverie-cli/examples/m7_chatgpt/adapter.rs), local release binary | `573717041c2a19332d72e47eb29ef78d294f3df1e9d76d42984a0d2b8b0474e2` |

- **Pass.** Formatting and Clippy passed. The locked workspace suite had 222 passes, zero failures and 14 ignored tests. The [preflight report](M7_READINESS.md#verification-for-the-authorized-study) covers the separate release process checks and sealed hour.
- **Pass.** Four companion tests, 11 gateway tests and 11 additional TLS exchanges on a local Unix socket passed. Both [isolated CLI paths](REPLAY.md#verify-offline) completed setup, one scripted spark and disposal with four synthetic replies each. No signed-in request was used for these checks.
- **Offline decision cases.** The [case-by-case results](M7_READINESS.md#decision-checks) and [failure reproductions](M7_READINESS.md#failures-found-and-corrected) at `5ee79a0` apply unchanged. The [paired comparison](M7_READINESS.md#paired-observation-and-scripted-delivery) found a misleading orchestral cue and missed a spacing paraphrase. A different card pair can still win on unchanged origins. None of these mechanisms was exercised live.

## Conclusions

| Question | Result | Evidence |
| --- | --- | --- |
| Did a real grant reach Codex and return verified feedback? | Inconclusive | Only the initialization process started. No spark was granted. |
| Did a later gate evaluation reflect feedback? | Inconclusive | No accepted feedback or subsequent scan. |
| Did a voluntary edit change a later decision? | Inconclusive | No changes and no later decision. |
| Did a later session pursue the same question? | Inconclusive | No second session. |

## Closeout

No local writer, descendant, provider socket, gateway or scheduled work remained. The private ledger passed its integrity check. `replay inspect` still showed generation 1 as uncertain. The writer flag represents an unresolved reservation. It does not establish that a process survived.

**Provider settlement remains unverified.** The operator left generation 1 blocked and reported the missing confirmation to the owner. The [closeout procedure](REPLAY.md#stop-and-closeout) requires independent evidence that the original request and its effects have settled before releasing the initialization. No reconciliation or disposal was performed. Private records and review copies are outside the repository and due for deletion by **2026-12-24 03:00 UTC**. No automatic cleanup was scheduled.

The interrupted study cannot resume. The earlier report extended the settlement requirement to any new study. The [writer rule](../user/DELIVERY.md) applies to this identity. Its unresolved reservation still blocks any replacement writer. The owner subsequently authorized a separate adapter check and a [fresh study](M7C_WEEK.md) with a different identity, workspace, ledger and approval. No earlier reservation was released or reused.
