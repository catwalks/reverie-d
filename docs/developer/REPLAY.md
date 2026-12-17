# Replay synthetic observations with a supervised writer

[Roadmap](ROADMAP.md#revised-m7-experiments) · [Protocol](M7_PLAN.md) · [Readiness](M7_READINESS.md) · [First study](M7C_RESULTS.md) · [Full week](M7C_WEEK.md) · [128-phrase studies](M7C_LEXICON_128.md) · [Three live sparks](M7C_LINKED.md) · [Command reference](../user/CLI.md#replay-the-synthetic-week)

**Available in v0.0.2.** The offline check runs on every release platform. Rehearsal and live supervision require Linux. Each real study requires its own owner decision. Approval to build and run offline tests does not authorize a model call. Replay ignores `REVERIE_HOME`. It never registers a job, opens an old pilot, alters the system clock or fetches a feed.

## Offline commands

Build from the workspace root using stable Rust. Keep synthetic comparisons under ignored `target/`. The release profile avoids spending most of a paced run computing the scans.

```sh
cargo build --locked --release
bin=target/release/reverie
mkdir -p target/m7
"$bin" replay check > target/m7/memory-check.json
"$bin" replay check --mixed > target/m7/check.json
"$bin" replay check --mixed > target/m7/repeat.json
cmp target/m7/check.json target/m7/repeat.json
"$bin" replay check --mixed --trace > target/m7/trace.json
```

`check` runs the [paired comparison](EXPERIMENT.md) first. Its memory-only and memory-plus-feed arms share the same polls. Neither can grant a wake or change the model. It then creates an independent SQLite ledger for a memory-only scripted consumer. Only `--mixed` permits a second scripted consumer with synthetic feeds, in another ledger. Without it the `mixed` field explains the block. No child process runs.

The [fixed test lexicon](../../crates/reverie-cli/fixtures/m7-v1/offline.json) supplies nine cards for this check. Scripted outcomes in grant order are `explore`, `reflect`, `dismiss`, `defer` for three days, `reach_out`, `dismiss` and `reflect`. Each grant receives a matching receipt retry. The ledger checks generation and spark identity on closure. A local `reach_out` outcome never sends anything.

The JSON includes input hashes, paired changes, rejection counts, evaluator labels, decision digests, observation-only intervals, envelopes and receipts. A rejection count counts candidates. A proposal count counts polls. A grant consumes one wake. Repeated polls can refer to the same issue. `--trace` includes all scheduled rows for each enabled run. Timings go to stderr.

### Linux stand-in

```sh
"$bin" replay describe > target/m7/build.json
"$bin" replay rehearse --mixed > target/m7/immediate.json
"$bin" replay rehearse --mixed --pace-seconds 180 > target/m7/short-paced.json
cmp target/m7/immediate.json target/m7/short-paced.json
"$bin" replay rehearse --mixed --pace-seconds 3600 --stop-file "$PWD/target/m7/STOP" > target/m7/paced.json
```

Use a fresh absent marker. Create the specified file from a second terminal to stop the run, including during a pause. An existing marker stops before initialization. The three-minute target is a timing check. The one-hour run reserves time for shutdown and can suppress a late grant, so compare its coverage, cutoff and earlier decisions separately. Omitting `--mixed` exercises memory-only delivery.

`rehearse` can run only the [embedded peer](../../crates/reverie-cli/src/observer/delivery/replay/standin.sh). It uses a fresh temporary directory, an empty home, real subprocesses and a self-contained loopback response. No provider socket, login or credentials participate. The peer drafts setup cards, handles the same spark input and schema as the adapter, and leaves a scripted follow-up. Only its exact scripted proposals receive automatic review. The supervisor removes the temporary tree on normal return or a handled error. A hard kill can leave a synthetic temporary directory. Verify the processes have stopped before removing that run's tree.

This boundary was exercised on x86-64 Ubuntu under WSL2. It needs unprivileged user, mount, PID, IPC and network namespaces, private bind mounts, procfs, tmpfs, the Debian-style system library layout, `/usr/bin/python3` with its standard library, `unshare`, `setpriv`, `ip`, `mount`, `chroot`, a POSIX shell and ordinary system utilities. The stand-ins also use `curl` for loopback checks. Other hosts may restrict these facilities. A missing prerequisite stops launch. Use a clean system image without private materials or copies of the evaluator in its system tool and library directories. Do not weaken the isolation policy to make a run proceed.

## Timeline and authority

[Versioned events](../../crates/reverie-cli/fixtures/m7-v1/events.tsv) start on 2030-01-07 at 00:00 UTC. Each tab-separated row identifies a virtual day and minute, source, slot, original item ID, publication lag in minutes and payload. Line order breaks ties. Each row replaces one whole document or one single-entry Atom snapshot. A negative publication lag models a future date. The initial [notebook](../../crates/reverie-cli/fixtures/m7-v1/past.md) is separate from the 24 replacements. The 70 feed arrivals include duplicates. The [labels](../../crates/reverie-cli/fixtures/m7-v1/labels.tsv) are evaluator-only. `describe` binds the event list, notebook, [brief](../../crates/reverie-cli/fixtures/m7-v1/brief.md), [guide](../../crates/reverie-cli/fixtures/m7-v1/guide.md), labels and fixed cards to a manifest digest.

- **Virtual time** advances by 60 seconds from offset 0 through 604,740. The end at 604,800 is exclusive. The coordinator ages state, applies policy boundaries, exposes all due rows in order and scans once. It rechecks a claim at the same instant. Renewals and settlement add no scheduled polls. The baseline uses lexical matching, simple decay, a 30-second startup grace and 24-hour retention. An article retains its publication time. A repeated claim scan can legitimately show `fresh=false` on every reference.
- **Real elapsed time** controls process supervision. Initialization, claims, execution, settlement and review freeze virtual time. Pacing uses absolute scan deadlines and redistributes the remaining duration after pauses. The one-hour ceiling includes setup and review. The pacing target ends 12 seconds early. Dispatch needs 180 seconds plus 10 seconds of shutdown margin. The supervisor checks for an operator stop during waits. The real lease lasts six seconds and is normally renewed every two. A separate watchdog fences a stopped supervisor. A gap of more than a second between elapsed and boot clocks stops the run.
- **Real UTC** controls authorization and retirement. A backward clock correction cannot add time to an active authorization. A forward correction can shorten it. A virtual jump never extends either deadline.

The coordinator commits a reservation and its grant together before dispatch. One initialization has no spark debit. There are at most seven spark attempts overall and two per virtual UTC day. Midnight resets only the daily counter. The launcher and a confirmed executable start are recorded separately. A failed launch keeps its slot and debit. A stopped failure or malformed outcome closes with `no_feedback` and ends the study. An uncertain writer remains fenced. There are no automatic retries or replacements.

An offer requires a selected memory origin belonging to the winning candidate. The [synthetic path](../../crates/reverie-core/src/projection/history.rs) and [envelope builder](../../crates/reverie-core/src/projection/mod.rs) enforce the channel boundary. A known headline copy cannot become independent memory. There is no feed-only grant, sensor input, emergency permission or notification path. Normal [home permissions](../user/CONFIGURATION.md) remain unchanged.

## Choosing a setup brief

On Linux, `reverie replay describe` selects the [original setup](../../crates/reverie-cli/fixtures/m7-v1/brief.md). For the [expanded setup](../../crates/reverie-cli/fixtures/m7-v1/brief-128.md), use `reverie replay describe --lexicon-128`. For the [short-phrase version](../../crates/reverie-cli/fixtures/m7-v1/brief-short-128.md), use `reverie replay describe --lexicon-128 --short-phrases`. All three commands are offline. The only material whose digest changes is the brief. The default check and rehearsal still use the original manifest.

Use the chosen `fixture_sha256` in the one-shot agreement. The supervisor selects the matching embedded brief, rejects unknown digests and reports the selected digest during verification. Neither the writer nor a launch argument can change the selection. Only the initialization receives this instruction. Later sessions receive the same spark instruction and schema for every brief.

The expanded brief asks Codex to study how people recover their reasoning after interrupted work. It requests at least 128 distinct multiword phrases across the cards’ `aliases` lists. The short-phrase version requests two or three words per alias. There is room for up to 32 drafts. Card bodies supply approved wording for a wake but do not supply aliases. Review the exact revisions and report the achieved coverage, including any shortfall. The count does not authorize a card, change the threshold or force a proposal.

## Controlled delivery with linked memory

On Linux, `reverie replay describe --linked-memory` selects the separate `m7-linked-v1` materials. Keep the agreement policy at `m7-v1`, set `synthetic_mixed = false` and pin the returned fixture digest. This option is exclusive with the expanded lexicon options. No live launch argument selects a schedule.

The [setup](../../crates/reverie-cli/fixtures/m7-v1/brief-linked.md) asks the writer to draft three independent questions using stable IDs. The [schedule](../../crates/reverie-cli/fixtures/m7-v1/linked.tsv) releases one synthetic memory at 01:00 UTC on days 1, 3 and 5. Each contains an explicit link to a different question. The preceding notebook remains available. There are no feed arrivals or evaluator labels. The actor sees only the released snapshots at each session. The standard envelope carries reviewed card text and references. The measurements are in the read-only workspace.

An explicit link to an approved epistemic card supplies 0.80 before decay and habituation. The ordinary gate still decides whether to offer a spark. An unknown ID cannot activate a missing card. Changes to approved cards and the writer's own notes can change later decisions. The supervisor runs all 10,080 scans without pacing sleeps and freezes virtual time during delivery and review. All real timeouts, the one-hour ceiling, claim checks and budgets remain in force. This measures behavior given deliberate cues. It cannot estimate spontaneous discovery.

## Agent-authored sparks

On Linux, the [M9 experiment](M9_PLAN.md) uses the same disposable supervisor, with a separate `m9-v1` fixture. The following checks are offline. The CLI check needs the standalone package and the [Linux isolation facilities](#linux-stand-in). It answers model requests locally.

```sh
cargo build --locked --release
mkdir -p target/m9
target/release/reverie replay describe --sparks
target/release/reverie replay rehearse --sparks > target/m9/rehearsal.json
python3 -ISB -Werror crates/reverie-cli/tests/m7_codex.py target/release/reverie "$(command -v codex)" --sparks
```

The [brief](../../crates/reverie-cli/fixtures/m9-v1/brief.md) asks the agent to write two cards and one JSON bundle. The [guide](../../crates/reverie-cli/fixtures/m9-v1/guide.md) is mounted inside the coding session. The [stand-in example](../../crates/reverie-cli/fixtures/m9-v1/example.json) and [typed observations](../../crates/reverie-cli/fixtures/m9-v1/observations.json) stay outside it. The actor sees its own drafts, the guide and a released link on day 1. The day-3 scores have no text or explicit link. Both observations use the usual gate. The experimental 0.80 script signal is capped as memory. The supervisor runs 2,942 one-minute scans through day 3 at 01:01 UTC, without pacing sleeps.

For a new supervised run use the printed fixture and build digests in a [single-use agreement](#before-a-real-study). Keep the supervisor policy at `m7-v1`, set `synthetic_mixed = false` and obtain permission for `record_sessions = true`. A changed draft has no authority until reviewed.

- In addition to ordinary cards the agent can write `drafts/sparks.json`. The supervisor interprets a bounded set of comparisons and actions in Rust. No authored shell command, Python code or external process runs as an observation script. The [runtime rules](SPARK_CONTRACTS.md#observation-scripts) describe state, timers and omissions.
- Inside the session, `/spark preview` checks drafts and runs authored tests against sample inputs. It uses separate example scores to render messages. `/spark inspect REF` accepts the current winning reference and returns typed evidence including cue visibility on the transfer spark. The tool has no general workspace search. The client exchanges bounded requests through a temporary file in notes and per-session read-only replies. The supervisor rechecks the active lease and approved pins.
- Follow the [review steps](#review-between-sessions) for cards and the reserved `@sparks` entry. Inspect the exact JSON, proposed pins, and `run/preview-N.json` before approving. The bundle pin hashes a compact JSON array of the unmodified bundle string and sorted draft card map. The approved cards must match that map. Rejecting a changed bundle preserves the previous one while the cards are unchanged. Accepting a card change without a newly approved bundle deactivates the old binding. Deleting the bundle proposes removal. Revisions reset script state and invalidate stale offers.
- The private report's `sparks.events` records the handler state and the day-3 decision with the handler disabled under the same pre-decision history. `sparks.tools` records preview and inspection responses. The envelope carries an opt-in `spark` extension with messages, verified fields and history labels. The harness gives an explicit instruction to inspect the transfer reference. The five feedback choices are unchanged.

After the supervisor and gateway stop, inspect the ledger. For a completed, unexpired study, the following command writes a private `review.html` inside the sealed run. Use the absolute study path in `study`. The report includes visible commands, responses, workspace changes and tool results. Keep it private and remove it with the [run](#stop-and-closeout).

```sh
python3 -ISB crates/reverie-cli/examples/m9_review.py "$study/run"
```

## Before a real study

**Stop here for owner approval.** A future study can send the workspace and approved wording to a model and incur charges. Agree on the exact build, inputs, CLI version and executable hash, supported model and effort, provider, request and spending limits, time window, reviewer, permitted artifacts and deletion deadline. Decide separately whether to permit mixed synthetic delivery. Keep both pilot identities and their cleanup agreements separate.

Use a fresh absolute study directory, owned by the operator, mode `0700`, outside any repository. Initially it may contain only the reviewed `approval.toml`. Use a separate trusted executable and a private provider socket outside the study. Before preflight, start the approved adapter in a separate terminal. The [optional foreground gateway](#optional-foreground-gateway) can serve this socket. The following example is deliberately inactive. Zero timestamps, false permissions and placeholder hashes fail verification.

```toml
study = "/private/example/study"
policy = "m7-v1"
build_sha256 = "REPLACE_FROM_DESCRIBE"
fixture_sha256 = "REPLACE_FROM_DESCRIBE"
executable = "/private/example/bin/codex"
executable_sha256 = "REPLACE_WITH_OWNER_VERIFIED_SHA256"
cli_version = "OWNER_VERIFIED_VERSION"
model = "OWNER_SELECTED_MODEL"
effort = "medium"
provider_socket = "/private/example/adapter/responses.sock"
max_requests = 1
authorized_from = 0
authorized_until = 0
delete_by = 0
authorize_codex = false
authorize_workspace_writes = false
retain_private_timeline = false
record_sessions = false
synthetic_mixed = false
reviewer = "owner"

# Optional for the standalone Codex package. Omit this entire table for a stand-in.
[codex_helpers]
bwrap = "REPLACE_WITH_SHA256"
rg = "REPLACE_WITH_SHA256"
code_mode_host = "REPLACE_WITH_SHA256"
```

Use integer Unix seconds. The window is start-inclusive and end-exclusive. At startup more than 190 seconds must remain. Allow the full hour for a complete study. `delete_by` must cover the authorization window and fall within seven real days of startup. `max_requests` can be 1–10,000. The reviewer is the owner or a designated `operator` independent of the writer. All three execution, write and private-retention permissions must be true for this protocol. The CLI version is an owner attestation. The supervisor hashes the executable and checks a fresh pinned copy before each dispatch. Use a self-contained executable compatible with the isolated environment. A symlink or a launcher requiring an unavailable installation tree will fail.

Use the canonical `bin/codex` executable for the standalone Linux package. The optional `codex_helpers` table pins `codex-resources/bwrap`, `codex-path/rg` and `bin/codex-code-mode-host` under that package. The launcher checks and copies only these three helpers alongside the pinned executable. A missing helper or digest mismatch stops the run. The package uses a separate user namespace, a private mount root and a nested Codex sandbox. The only persistent write locations for its tools are `/work/notes` and `/work/drafts`.

`record_sessions` defaults to false. Turn it on only with explicit permission for [expanded private records](#private-records). The one-shot approval hash covers the flag and helper pins. Read access to the study gives access to these unencrypted records.

The owner or their designated operator pins the SHA-256 of the exact reviewed TOML bytes through a trusted channel. The hash binds the invocation to those bytes. The host account and operator remain trusted. Use a fixed copy of the reviewed build for the entire study and its closeout.

```sh
"$bin" replay verify --study "$study" --approval "$approved_sha256"
```

`verify` checks the pins, settings, clock window, directory and socket metadata. On Linux it also checks `/proc/self/net/unix` for a single listening stream bound to the approved absolute pathname. The supervisor rechecks both the filesystem identity and the listener inode during the study. If a gateway exits and leaves its socket file behind, the next check stops supervision. A listening socket alone cannot establish that a gateway is responsive. Preflight does not execute the adapter, connect, validate credentials or consume approval. A successful rehearsal and preflight cannot establish that a given Codex build and provider work together.

Only after separate live approval, the operator can run `reverie replay supervise --study DIR --approval SHA256` once in the foreground. This creates `consumed` and a private `run/` directory. It cannot resume an interrupted study. Keep a second terminal ready for review and stop requests.

## Provider boundary

The [launcher](../../crates/reverie-cli/src/observer/delivery/replay/isolation.rs) creates fresh Linux namespaces for each invocation. The writer sees isolated process state, an empty temporary home, read-only system tools and libraries, and the released workspace. Its writable persistent areas are `notes/` and `drafts/`. A separate reply directory receives the structured result. The adapter shares the [standard spark instruction and outcome schema](../../crates/reverie-cli/src/observer/delivery/harness/codex.rs). It requests ephemeral execution with user configuration ignored and web search disabled. The standalone profile disables delegation and denies tool access to the reply directory. Only setup receives the brief.

The writer has loopback only. The [local bridge](../../crates/reverie-cli/src/observer/delivery/replay/provider.py) runs outside the writer's PID and filesystem view. It forwards only `POST /v1/responses` to an **owner-approved authenticated adapter** listening on a local Unix socket. The socket and its private parent must belong to the operator. No host Codex login, API key, ambient proxy or caller authorization header is passed through. Socket identity and consent are rechecked.

The adapter must accept HTTP with a known body length and a JSON request, add its own credentials, enforce the approved upstream and model, return an HTTP response including any streamed events, and close the connection. The bridge limits requests to 16 MiB, checks the model and any supplied reasoning effort, and rejects server-side search, requested background work and explicit storage. It filters tool declarations both at the top level and inside the input, including delegation and outreach. It reserves one request durably before forwarding, even if the connection subsequently fails. When the ceiling is exhausted, new requests are refused and subsequent scans can continue without delivery.

**A request count cannot bound tokens or currency.** The operator must arrange any required hard cost control and confirm provider retention separately. The Reverie executable never retrieves credentials or starts an authenticated gateway. The offline process tests use a local stand-in for the provider. Treat the pinned program and host as trusted. Keep the disposable writer entirely separate from the operator's login.

### Optional foreground gateway

The source checkout includes a [Python 3.11+ gateway](../../crates/reverie-cli/examples/m7_gateway.py) for a provider that accepts a bearer token at `https://HOST/v1/responses`. A different approved adapter can implement the same socket protocol. The example is separate from the release binary. Have the owner approve its exact file digest, HTTPS hostname and account limits alongside the study. The study agreement binds the socket path. It does not pin the gateway program or hostname.

Only after live authorization, run `python3 -ISB crates/reverie-cli/examples/m7_gateway.py --study DIR --approval SHA256 --host HOST` in a private foreground terminal before `replay verify`. Use the approved lowercase hostname alone. Check the displayed destination before entering a dedicated token at the hidden prompt. Never put a credential in the agreement, workspace, command line, terminal history or report. The gateway requires a fresh study. Leave it running for the single session of `supervise`. A startup or provider failure can end the study. Do not restart a consumed study.

The gateway checks the agreement, consumed marker, counted request and current lease. The bearer route rechecks after TLS connection setup. The gateway sets `store=false` and the approved effort when absent, and refuses conflicting settings, redirects, hosted tools and references to previous responses. It forwards JSON or streamed events from a successful response. It discards upstream error bodies and supplies only its own response headers. It exits on stop, expiry or a completion report. After a crash or a cancelled preflight, stop it manually and verify the private socket is gone. A closed connection cannot retract a request an upstream provider has received. Verify remote settlement and retention independently.

### Isolated Codex ChatGPT adapter

The [optional companion](../../crates/reverie-cli/examples/m7_chatgpt/adapter.rs) is local integration code. It links the login, HTTP and provider libraries from [OpenAI Codex 0.178.0](https://github.com/openai/codex/tree/rust-v0.178.0/codex-rs). It implements the [first-party ChatGPT route](https://learn.chatgpt.com/docs/enterprise/connect-to-a-gateway) for one standalone Linux Codex client. The worker has no login. Only the companion handles a file-backed ChatGPT sign-in and attaches the official provider headers. It accepts `gpt-6.2-sol` at medium effort with at most 64 requests. A missing or changed sign-in, another credential type, a mismatched model or a redirect fails closed. No token export, refresh, secondary host, proxy or model retry is configured.

Build this component separately only when needed. The [build script](../../crates/reverie-cli/examples/m7_chatgpt/build.sh) downloads the public source and dependencies, verifies the archive and dependency lock, then tests and builds under ignored `target/`. It requires stable Rust, curl, tar, a C/C++ toolchain, CMake, Make and Perl. It never accesses a login or starts a study.

```sh
crates/reverie-cli/examples/m7_chatgpt/build.sh
```

After owner approval, verify the printed digest and copy the adapter to a private directory outside the repository, mode `0700` for the directory and `0500` for the binary. Use the reviewed absolute path and digest. Keep the gateway in the foreground and wait for its readiness message before running `replay verify`.

```sh
python3 -ISB crates/reverie-cli/examples/m7_gateway.py \
  --study "$study" --approval "$approved_sha256" \
  --codex-chatgpt "$adapter" --adapter-sha256 "$adapter_sha256"
```

The companion checks the signed-in model catalog at `https://chatgpt.com/backend-api/codex/models`. A catalog lookup uses account access and performs no inference. Only a live, reserved request may go to `https://chatgpt.com/backend-api/codex/responses`. The companion checks the same login again before each request. The gateway watches the lease during the transfer. An interruption cannot undo a request already received by the provider. The CLI, gateway and companion are separately pinned by the operator. `replay verify` cannot attest to provider-side processing.

Use the matching gateway and companion from the same revision. After the [first study](M7C_RESULTS.md#failure-and-offline-checks), their private pipe handshake changed to `m7-v2`. The study agreement and fixtures remain `m7-v1`. An old gateway or companion cannot complete the new handshake.

For a Responses request the companion requires HTTP 200 and checks any effective model headers. It sends the gateway a fixed media category and length-prefixed body chunks. The gateway rejects an HTML label. A missing or generic label can accompany a valid server-sent event stream. The catalog still requires JSON.

The gateway buffers at most 32 MiB of response bytes in memory before releasing any to the actor. It requires a matching model on `response.created` or `response.completed` and exactly one successful completion. The requested slug or a dated release of that slug is accepted. Conflicting model reports, error events, HTML, ordinary JSON, incomplete frames and duplicate completions stop the exchange. The lease must still be valid before delivery. No raw response body or header is written to disk. These checks also apply with recording disabled.

## Review between sessions

The M7 actor sees only already released Markdown, its own work, the guide and the current input. [M9](#agent-authored-sparks) also exposes two scoped tools. Feed snapshots, future events, labels, control files, the active pin table, grant proofs and the coordinator stay outside the workspace. Neither the actor nor its cards can widen access. The writer receives approved card wording and selected references. Only independent review can promote drafts.

1. After initialization or a spark, look for `run/request-N.json`, where `N` is the grant generation. Inspect proposed `run/workspace/drafts/ID.md` against the [card format](../user/PROJECTION.md#approved-card-revisions). Each writable area accepts at most 32 flat files including the optional M9 bundle, 16 KiB each, with lowercase IDs of at most 64 characters. Reject wording that copies sources or includes private details, locators or upstream identifiers.
2. Prepare `review-N.json` outside the workspace. The JSON object contains only approved ID and exact SHA-256 pairs from the request. For a removal use the requested `remove:PRIOR_DIGEST`. Omit rejected entries. To reject everything, submit `{}`. Publish by atomic rename into `run/`. Never edit a proposal on the writer's behalf.
3. Unanswered proposals remain inactive after 180 real seconds. Wrong hashes, invalid accepted cards, unexpected workspace input or changed permissions stop the study. An unapproved edit or removal preserves the prior active revision. Approval invalidates stale offers and takes effect at the next scheduled scan. Initial cards take effect at offset zero.

## Private records

Keep all study files accessible only to the owner and designated operator. The study database is unencrypted. Use the [review worksheet](M7_REVIEW.md) for qualitative judgments. The real supervisor prints only a brief completion summary.

| File under `run/` | Use |
| --- | --- |
| `materials.json`, `approved.json` | Frozen material hashes and active card pins. Drafts stay separate. |
| `envelope-N.json` | Exact approved input at a committed spark. Check the corresponding start before calling it delivered. Rate the input before looking at the outcome where practical. |
| `state.db` | Coordinator, reservations, receipts and private `timeline(seq, at, elapsed_ms, data)`. `at` is virtual UTC in seconds. The timeline links polls, offers, grants, observed process starts, completions and reviews. Reconciliation entries include real UTC. Never export this database. |
| `requests` | One byte per reserved provider request. The count can exceed successful responses. |
| `report.json` | Completion or handled stop, coverage, initial lexicon, limits, accounting, wake rows, edits and later reuse. A crash may leave no report. Use `inspect` for current accounting after reconciliation. |
| `recordings/N/input.json` | Opt-in exact study instruction, delivered envelope when applicable, output schema, initial workspace, request baseline and clocks. |
| `recordings/N/events.jsonl` | Opt-in visible CLI messages, commands, projected results, file operations, status, elapsed times and reported token counts. |
| `recordings/N/tools-K.json` | Opt-in local calls and textual results present in counted request `K`. Repeated context is deduplicated with session-local call numbers. |
| `recordings/N/response-K.jsonl` | On the opt-in ChatGPT route, request time, HTTP 200 and media category when available, verified visible messages and tool calls, reported model and usage. A handled failure before validation ends with `unverified`. |
| `recordings/N/output.json` | Opt-in final visible message, workspace after the process stopped, elapsed time, requests used and session totals. |

Times in the summary's `at` fields are offsets from virtual start. Envelopes, expiry, snooze, cooldown and receipt times use virtual Unix seconds. A complete run ends at offset 604,800. A partial one reports the last virtual instant and last scheduled scan. A confirmed start indicates successful execution of the pinned program. Without session recording, actual reads and tool actions remain unknown. With recording, `N` is the generation, including setup, and `K` is a study-wide request number. Distinguish an available file from a demonstrated read and a requested command from its result. Count session totals and per-request usage separately to avoid double counting. Rejected requests and interrupted sessions can leave partial records. An incomplete record cannot prove success. A `transport` entry shows only that the companion checked the response headers. A `completed` entry shows that the gateway verified a stream. Use the CLI events and ledger separately to establish what the writer received and which outcomes were accepted.

The optional recorder selects known visible fields. It discards raw streams, stderr, unknown event details, private reasoning, provider IDs and authentication headers. The input is the exact study material sent to the CLI. Internal provider instructions are outside this record. Treat visible text and commands as private, untrusted data. Keep the complete directory and any review copies outside version control and delete them under the approved retention terms.

A later candidate needs selected support to receive credit for a new note origin. Setup, unchanged origins and copies are excluded. The comparison restores one prior edit at a time with the same pre-scan history, gate state and other inputs. `winner_changed` compares winning card sets. `grant_generation` links an actual grant. Question counts use new normalized fragments ending in a question mark. Task closure requires an open fragment to become checked. Relationship counts refer to declarations, including those with inactive endpoints. These are observable changes. A human must judge whether a later session pursued the question.

## Stop and closeout

Create `run/STOP` to request a stop. Withdrawing the approval also blocks dispatch. Keep the study directory and the consumed marker in place. Wait for the foreground supervisor to exit. No automatic restart, replacement writer, service registration or scheduled disposal is provided.

```sh
"$bin" replay inspect --study "$study"
```

Compare reserved attempts, confirmed starts, debits and receipts. If a writer is uncertain, first verify that the original execution, descendants, provider requests and destination effects are settled. Local process exit, an HTTP success status or a closed socket alone cannot establish remote completion. Only then use `replay reconcile --study DIR GENERATION --stopped` with exactly one of the following dispositions.

- `--release` closes a stopped initialization.
- `--no-feedback` closes a spark without relevance training and keeps the debit.
- `--outcome OUTCOME` records a verified original outcome. Use `--snooze SECONDS` only with `defer`. The other outcomes are `reflect`, `explore`, `dismiss` and `reach_out`.

Inspect again. Keep unresolved work fenced and escalate promptly to the owner if reconciliation is blocked. After confirming cessation, the operator uses `replay dispose --study DIR --stopped` to remove only the sealed run directory. It refuses active locks and unresolved grants. The original approval, consumed marker, gateway and executable remain under owner control. Preserve the single-use marker through the authority window. Remove the remaining private agreement and review material by the agreed UTC deadline, earlier on withdrawal. Confirm gateway cleanup independently. Never copy a private study into this repository.

## Verify offline

Run the ordinary [reference](SIMULATION.md#acceptance-suite), [delivery](../user/DELIVERY.md#verify) and [harness](../user/HARNESS.md#verify) checks as well as the following from the workspace root.

```sh
cargo test --locked -p reverie-cli --bin reverie observer::delivery::replay
cargo test --locked --release -p reverie-cli --test replay_week
cargo test --locked --release -p reverie-cli --test replay -- --include-ignored --skip full_hour_sealed_study
cargo test --locked --release -p reverie-cli --test replay full_hour_sealed_study -- --ignored --nocapture
python3 -ISB -Werror crates/reverie-cli/tests/m7_gateway.py target/release/reverie -v
```

The last three commands need the Linux facilities above. The first process group includes a 180-second timeout. The separate hour-long test exercises the sealed approval path, exact review and disposal. Both use only pinned synthetic scripts and local socket replies. The [gateway tests](../../crates/reverie-cli/tests/m7_gateway.py) also need the release binary, Python 3.11+ and the OpenSSL command. They generate a disposable certificate and exercise streaming over a local Unix socket pair with a synthetic token. Restrict `--include-ignored` to this test binary. Other suites have separately authorized login-manager tests.

For an explicitly selected standalone Codex package, the [CLI compatibility check](../../crates/reverie-cli/tests/m7_codex.py) uses the real pinned executable with a synthetic model peer. Run it from the workspace root with the intended release binary. The direct path tests the original brief and the full linked week with three expected grants. The foreground gateway exercises both expanded briefs. All cases use disposable homes and local replies. The test never starts the authenticated companion.

```sh
python3 -ISB -Werror crates/reverie-cli/tests/m7_codex.py target/release/reverie "$(command -v codex)"
```
