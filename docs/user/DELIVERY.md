# Local delivery with fake writers

[Documentation](README.md) · [Roadmap](../developer/ROADMAP.md) · [Observation](OBSERVATION.md) · [Claim protocol](../developer/ARCHITECTURE.md#delivery)

**M4 is opt-in.** The daemon coordinates cooperating clients of one local identity. The fake clients simulate work, renew their leases and report outcomes. The fake commands never start a harness or send a message. The [supervised Codex integration](HARNESS.md) uses the same coordinator with a separate, mutually exclusive owner configuration. Use a disposable home. The default daemon still runs in observation-only mode.

The [M7 runner](../developer/REPLAY.md) uses the same claim and receipt transactions in an isolated ledger. Use `reverie replay inspect` and `reverie replay reconcile` for a stopped study.

## Try a grant and a retry

From the repository root in a POSIX shell, run the following in a fresh home. The short grace period in this example is for testing. The explicit link selects one approved basal card. The note itself stays private.

```sh
cargo build --locked --release
export REVERIE_HOME="$(mktemp -d)"
bin=./target/release/reverie
"$bin" init --seed 42
mkdir "$REVERIE_HOME/notes"
printf '%s\n' '[[somatic/change]] Private fixture text.' > "$REVERIE_HOME/notes/a.md"
sed -e 's/^roots = .*/roots = ["notes"]/' \
    -e 's/^grace_s = .*/grace_s = 0/' \
    -e 's/^fake_writers = .*/fake_writers = true/' \
    "$REVERIE_HOME/consent.toml" > "$REVERIE_HOME/example.toml"
mv "$REVERIE_HOME/example.toml" "$REVERIE_HOME/consent.toml"
"$bin" daemon --json &
daemon=$!
```

Wait for the first scan to print `"decision":"proposed"`. In the same shell, run

```sh
"$bin" fake offer
"$bin" fake inbox --outcome explore --retry
"$bin" status --json
cat "$REVERIE_HOME/sparks.jsonl"
```

The first command returns only availability, an offer ID and expiration. The inbox winner prints the approved envelope, then two identical completion receipts. The journal has one `granted` and one `completed` event. The first grant spends one unit. Exploration moves the threshold from 0.70 to 0.68 before recovery. The last observation shows the gate at evaluation time. The separate `delivery` object shows committed state after feedback.

## Try an uncertain writer

Continue in that disposable home. The next generation is 2 if you followed the example exactly.

```sh
"$bin" fake manual --disconnect
"$bin" status
"$bin" fake interactive
```

The interactive request fails with `uncertain`. The fake manual process exited without writing anything. For that case, close the recorded generation and stop the daemon with

```sh
"$bin" reconcile 2 --stopped --release
"$bin" fake interactive
kill "$daemon"
wait "$daemon" || true
```

**Reconcile only after checking that the original writer and any children stopped and that any destination effect is known.** Read the generation from `status`. The `--stopped` flag is the local operator's attestation. A timeout, PID, socket error or restarted daemon alone cannot establish this. Leave the grant uncertain if the effect is unknown.

| Original writer | Resolution after verification |
| --- | --- |
| Interactive or manual | `reverie reconcile GENERATION --stopped --release` |
| Spark with a known outcome | `reverie reconcile GENERATION --stopped --outcome reflect` or the actual outcome |
| Spark confirmed stopped without feedback | `reverie reconcile GENERATION --stopped --no-feedback` |

Use the running coordinator for these commands. After a crash, restart it against the same home and database. A different generation, a still-active lease or an incompatible resolution is refused. No new spark can replace an unresolved grant. Reconciliation never refunds a debit.

## Controls

The optional table in `consent.toml` has these defaults. Older consent files can add the table. Restart the foreground daemon when changing delivery mode.

```toml
[delivery]
fake_writers = false
time_zone = "UTC"
queue_s = 300
offer_s = 60
lease_s = 30
hook_delay_s = 10
cooldown_s = 300
outbox = false
```

- Queue, offer and lease lifetimes are 1–86,400 seconds. An offer cannot exceed the queue lifetime. The hook delay must be shorter than the offer lifetime. Standard cooldown is 0–86,400 seconds. These are experimental settings.
- `time_zone` selects an IANA civil day for the [owner's gate limits](PROJECTION.md#owner-consent). Limits stay optional. Only a later date resets the count. An earlier local date blocks sparks until the recorded date returns. Duration guards use the [observation clock](OBSERVATION.md), including monotonic elapsed time and grace after clock jumps. The daemon measures live leases with a separate monotonic timer so subsecond renewals count. The deadline in status is a whole-second estimate.
- `reverie pause [SECONDS]` cancels pending work and blocks new sparks. Omit the duration for an indefinite pause. `reverie resume` clears the coordinator pause and applies grace. Static blocks in consent and the `PAUSED` sentinel still apply. Observation, interactive work and completion of existing leases can continue.
- [`reverie lifecycle stop`](RECOVERY.md#owner-controls) stops the daemon and prevents new starts. It leaves any granted writer to be accounted for. For a planned shutdown, finish active work first. After an interruption, arm the manual policy and start the coordinator explicitly to reconcile. Automatic recovery cannot start a coordinator.
- `reverie daemon --once` in fake mode scans, maintains the queue and rebuilds views, then exits. Only the continuous daemon serves clients. `dry-run` stays independent of leases, learning and spent budget.

| Command | Behavior |
| --- | --- |
| `reverie fake offer` | Inspect the current proposal. A missing offer appears as `null`. |
| `reverie fake subscriber --outcome dismiss` | Discover the current offer over IPC and contend for it once. |
| `reverie fake inbox --outcome defer --snooze 600` | Read the offer file, claim over IPC and snooze this issue for 600 seconds. |
| `reverie fake hook --offer 2 --outcome reflect` | Try a specific offer after its fallback delay. Any spark role accepts `--offer ID` to simulate late arrival. |
| `reverie fake interactive --hold 45` | Acquire the common writer slot, invalidate any pending spark, renew while waiting and release. `manual` has the same rules. Neither spends a wake. |
| `reverie fake subscriber --fail` | Confirm a stopped spark without feedback. |
| `reverie fake subscriber --disconnect` | Simulate loss of contact after grant. All writer roles support this flag. |

Use `--hold SECONDS` to delay a fake client's terminal action and `--retry` to repeat a terminal request. Feedback options are `reflect`, `explore`, `reach_out`, `dismiss` and `defer`. Deferral alone requires `--snooze SECONDS` from 1 through 31,536,000. It changes only the issue snooze and clears failure backoff. The [shared feedback rules](../developer/ARCHITECTURE.md#feedback) govern habituation and threshold. Reflection and exploration apply standard cooldown. Dismissal and outreach double it. Completed non-deferred work suppresses the same candidate with the same or a subset of its supporting origins. A confirmed failure applies independent backoff from 15 minutes, doubling up to six hours, with no relevance update. Healthy feedback resets the failure streak.

## What grants authority

The daemon holds `leases/active.lock` and serializes requests through one coordinator. Queueing and offering are distinct commits. One bounded queue slot retains the current winner. Repeated polls of the same target never extend its deadline. Unclaimed expiry has no debit, learning or failure penalty. A later poll can propose still-eligible work with new IDs.

At claim time a SQLite transaction checks the current consent, approvals, evidence, gate, writer slot and offer. It must find the same winning issue, cards and origins. A successful transaction consumes the offer, debits once and assigns a new generation before returning the envelope. Only approved card text and IDs, fixed labels, numbers and opaque references enter the envelope. A same-second replay still has `fresh=false`.

Each [IPC exchange](../../crates/reverie-cli/src/observer/delivery/protocol.rs) carries one newline-terminated JSON request of at most 4,096 bytes and one JSON reply. Unix uses `reverie.sock` with mode 0600 inside a private home. Windows uses an owner-restricted local named pipe. Protect the home with user-only permissions on a local filesystem. All processes acting as that owner are trusted, including for reconciliation. Other hosts and uncooperative writers remain outside this guarantee.

The [recurrence experiment](../developer/RECURRENCE.md) traces repeated proposals to actual grants. A newly winning combination of cards can reuse all the same origins for the same issue. A claim rescan also sees the preceding poll's new evidence as replayed. Requiring `fresh=true` would block legitimate first grants. Use [`reverie shadow --issue`](../developer/RECURRENCE.md#issue-shadow) to see when a repeat check would have kept quiet or selected another eligible candidate. The comparison leaves offers and grants unchanged.

Only the winning connection receives private context separately from the envelope. A proof binds the role, owner token, lease ID and generation. The fake CLI holds it in memory and omits it from output. A protocol client can pipe its private context JSON to `reverie feedback SPARK_ID --outcome dismiss` after stopping work. Spark IDs and generations are decimal integers. Renewals and terminal requests require the original proof. A matching retry returns the original receipt even after a restart. A conflicting result or late failure cannot replace success.

An explicit disconnect or a failed grant reply can mark the lease uncertain immediately. A silently lost reply or killed client leaves the writer slot occupied until lease expiry makes it uncertain. The next daemon also treats any surviving grant as uncertain. Neither path automatically releases the slot.

## Durable state and repairs

The first enabled transaction adds the [delivery tables](../../crates/reverie-cli/src/observer/delivery/schema.sql) to the M3 database. Existing evidence retains its identity and time. Feedback, learning, lease closure, receipt and pending export work commit together. Minimal receipts retain the generation, proof digest, optional spark ID, outcome and completion time for the life of the database so retries remain decidable. Receipt storage grows with completed grants.

The following files are disposable views. Reserve these names for the daemon.

| File | Contents |
| --- | --- |
| `inbox/offer.json` | Current offer ID and expiration only. Stale contents cannot authorize work. |
| `sparks.jsonl` | Ordered, sanitized transition events with stable event IDs. |
| `outbox/reach_out.jsonl` | With `outbox = true`, local timestamped outreach events only. No message body or push. |

The event journal obeys the observation retention and decision count limits. The daemon rebuilds bounded views by atomic replacement on startup, on polling and after changes. If an export fails, `status --json` reports `delivery.exports_pending`. Fix the reserved path and allow a retry. The database remains authoritative. Rebuilding never replays a writer or resubmits feedback.

## Verify

```sh
cargo test --locked -p reverie-cli --test delivery
cargo test --locked -p reverie-cli --bin reverie observer::delivery
cargo test --locked -p reverie-core delivery
```

The [process tests](../../crates/reverie-cli/tests/delivery.rs) race five clients and keep a writer alive across daemon restart. The [fault tests](../../crates/reverie-cli/src/observer/delivery/tests.rs) exit child processes on both sides of commits and export acknowledgements. The [core tests](../../crates/reverie-core/src/delivery.rs) use supplied clocks to check expiry, lease fencing, recovery and backoff.
