# Supervised wake trials

[Documentation](README.md) · [Roadmap](ROADMAP.md) · [Observation study](EXPERIMENT.md) · [Harness](../user/HARNESS.md) · [Delivery](../user/DELIVERY.md)

The trial compares two ways of waking the same identity. The coordinator records discretionary spark grants and their eventual outcomes. A reviewer records actual wakes from the existing routine and judges usefulness and human interruptions. Independently sampled opportunities let both approaches miss the same worthwhile moment.

**The tooling is implemented and tested offline.** A live trial still needs its own agreement with the owner and participant. Both M7b observation rounds have ended. Keep those homes stopped. The separately gated [accelerated Codex experiment](M7_PLAN.md#m7c-supervised-codex-loop) uses a new synthetic identity and does not measure an existing routine.

## Try the offline example

Run this from the repository root with Python 3. It uses the existing fake subscriber in a temporary home. The routine event and judgments are scripted. No Codex account, live schedule, host measurement or participant is involved.

```sh
cargo build --locked --release
python3 - <<'PY'
from pathlib import Path
import json, os, subprocess as sp, tempfile

binary = Path("target/release/reverie").resolve()
with tempfile.TemporaryDirectory() as tmp:
    home = Path(tmp)
    env = dict(os.environ, REVERIE_HOME=tmp)
    def run(*args):
        return sp.check_output([binary, *args], env=env, text=True)
    def pending():
        return json.loads(run("trial", "pending", "--json"))

    run("init", "--seed", "42")
    (home / "notes").mkdir()
    (home / "notes/example.md").write_text("[[somatic/change]] Synthetic question.")
    path = home / "consent.toml"
    config = path.read_text().replace('roots = []', 'roots = ["notes"]')
    config = config.replace("fake_writers = false", "fake_writers = true")
    config = config.replace("grace_s = 30", "grace_s = 0")
    config = config.replace("interval_s = 60", "interval_s = 1")
    path.write_text(config + """
[trial]
retention_s = 3600
max_events = 128
review_every = 1
window_s = 2
""")
    daemon = sp.Popen([binary, "daemon", "--json"], env=env, stdout=sp.PIPE)
    try:
        first = json.loads(daemon.stdout.readline())["summary"]["clock"]["wall"]
        offer = json.loads(run("fake", "offer"))["offer"]["offer_id"]
        run("fake", "subscriber", "--offer", str(offer), "--outcome", "dismiss", "--retry")
        wake = next(q for q in pending() if q["kind"] == "wake")
        run("trial", "answer", wake["id"], "--label", "unhelpful", "--interrupted", "no")
        run("trial", "routine", "--at", str(first), "--card", "somatic/change",
            "--dismissed", "no")
        for q in pending():
            if q["kind"] == "wake":
                run("trial", "answer", q["id"], "--label", "useful", "--interrupted", "yes")
            elif q["wall"] == first:
                run("trial", "answer", q["id"], "--label", "useful")
        while json.loads(daemon.stdout.readline())["summary"]["clock"]["wall"] < first + 2:
            pass
    finally:
        daemon.terminate()
        daemon.wait()
    print(run("trial", "report", "--routine-complete"))
PY
```

With the grant inside the two-second window and continuous coverage, expect one confirmed spark despite the retry, one routine wake and one comparable opportunity under `both`. Both matched the topic. The scripted reviewer found only the routine wake useful and reported that it interrupted a human. The spark received a dismissal. These measurements answer different questions. The example exercises the accounting and provides no evidence about which method is better.

## Agree on the trial

1. Agree on one identity, one local coordinator, its authorized memory mirror and pinned cards. Choose the duration, review schedule, opportunity window, authority to record the existing routine, budget and stop procedure before collecting anything. Specify who can see the private report and when it must be deleted.
2. Use a fresh private home. Configure either [fake writers](../user/DELIVERY.md#controls) for testing or the separately authorized [Codex adapter](../user/HARNESS.md#opt-in-to-one-workspace) for supervised use. All actual writers must cooperate with the lease. Leave scheduled duties independent. The trial cannot coordinate an out-of-band writer.
3. Add the following table to that home's `consent.toml`. This is an illustrative setting for seven days, a 60-second poll interval, about four sampled opportunities per day and a five-minute window.

```toml
[trial]
retention_s = 777600
max_events = 12000
review_every = 360
window_s = 300
```

All fields are required. `retention_s` is 2–2,678,400 seconds. `window_s` is positive and strictly shorter than retention. `max_events` is 2–50,000 across polls, spark grants and routine wakes combined. `review_every` is 1–50,000 regular poll transactions per sample. Leave room for wakes in addition to polls, and time for final review before the earliest records expire. These settings bound history. The operator must separately enforce start, stop and cleanup deadlines.

The table cannot grant delivery authority. An interactive wrapper alone is insufficient. The observation-only `[experiment]`, external source and somatic tables remain incompatible with delivery. Simple decay and the existing coordinator's budget, eligibility, cooldown, uncertainty and feedback rules apply. A trial measures their combined behavior including the operator's decisions.

## Supervise a wake

Start the authorized daemon with its private output drained. In a real harness trial, inspect `reverie status --json` and select a currently available `delivery.offer.offer_id`. To authorize that one launch, run `reverie codex --offer ID` with the chosen decimal ID. Omitting the ID fails before a claim. The coordinator still rechecks eligibility, scope and the lease. Allowing an offer to lapse is a valid choice. The CLI requirement helps the operator select deliberately. It cannot authenticate human intent on a trusted local account.

The grant and its trial entry commit together. Only a matching durable completion receipt confirms a wake for this analysis. A successful completion recovered by [reconciliation](../user/DELIVERY.md#controls) also counts. A grant may incur a debit without a verified result. Pending grants, uncertain grants and `no_feedback` closures remain visible separately and cannot be rated as confirmed wakes. A reviewed spark is timed at its grant, a proxy for the start of work. Actual delivery feedback still affects the model. Trial answers never do.

## Record the existing routine

Use `reverie trial routine --at UNIX_SECONDS --card ID --dismissed no` for an actual routine wake. Supply `--card` twice for a pair. Omit the option for an unknown topic. Only approved card IDs are allowed. Enter `yes`, `no` or `unknown` for dismissal. Do not infer a wake from a scheduled time, a wrapper acquisition or an unclaimed offer.

Wait for a poll at or after the wake. The timestamp must fall between the first and last visible polls. One routine wake per Unix second is supported. An identical submission is idempotent, including a reversed pair. Conflicts fail. If the routine cannot be represented faithfully, leave the log unconfirmed. Recording a routine wake never runs a command, claims a writer or updates the gate.

## Review privately

Use `reverie trial pending --limit 8 --json` during ordinary sessions. The default limit is 8 and the maximum is 100. Review before seeing aggregate results. The queue shows a home-local ID, Unix time, question kind and approved card IDs. It withholds wake source, scores, decisions and receipts. Personal recall and the timing of the wake may reveal its source.

| Question | Judgment | Example |
| --- | --- | --- |
| `opportunity` | Would a wake on that topic have been worthwhile then, given the context at that time? An empty card list asks about any worthwhile topic. | `reverie trial answer ID --label useful` |
| `wake` | Was the wake actually useful, and did it interrupt a human? Empty cards mean the routine topic is unknown. | `reverie trial answer ID --label unsure --interrupted unknown` |

Use `useful`, `unhelpful` or `unsure`. An unanswered question remains missing. Only wakes take the required `--interrupted yes|no|unknown`. A private reflection or a local `reach_out` request alone does not establish an interruption. Record the actual effect. Matching retries are safe. Conflicting, foreign, expired or out-of-scope answers fail. Local IDs are correlation handles and provide no reviewer authentication.

## Interpret the report

`reverie trial report --json` produces an aggregate with no raw times, paths, card names, review IDs or receipt identifiers. Use `reverie trial report --routine-complete --json` only when the routine log is complete for the retained period, including a verified period with zero routine wakes. This assertion applies to that report call alone.

- `grants` counts retained spark grants. `pending` includes unresolved grants. `no_feedback` counts closures without a verified outcome.
- `spark` and `routine` describe their own wakes. `useful_per_decided` divides useful ratings by useful plus unhelpful ratings. Inspect `unsure` and `unrated` separately. Dismissal and interruption rates each use their own known denominator. A missing denominator gives JSON `null`.
- One question is selected on every Nth poll. A salted deterministic ordering samples among supported targets, including suppressed choices, independently of which won. A poll with no supported target still gets a question. Claim rescans do not advance this cadence. A useful open question with no mapped topic counts in `useful_without_target`.
- A useful target is covered by a wake with the same sorted card set from the poll second through `window_s` seconds later, inclusive. One wake can cover multiple repeated samples. The comparison measures topic coverage. Separate ratings measure whether the delivered wake helped. A matching unresolved grant, a matching closure without feedback or a routine wake with no topic leaves coverage unknown unless a confirmed match already establishes it.
- Require a later poll closing the window. Intervals crossing a discontinuity or a gap longer than twice the poll interval plus two seconds are excluded. `covered_s` sums the retained regular intervals. Idle time is unknown. If coordinator records are reordered by wall time, the report withholds comparison and credits no elapsed coverage.
- `comparable` counts useful targets with full windows and known coverage on both sides. `spark_misses` equals `routine_only + neither`. `routine_misses` equals `spark_only + neither`. Both are `null` without a denominator. Inspect `incomplete_window` and `unknown_coverage` before interpreting differences.

These are descriptive measurements. Repeated topics, operator selection, delayed feedback, missed reviews and interactions with the routine can all affect them. They cannot establish causal benefit or recall across unsampled opportunities.

## Storage and withdrawal

The first coordinated trial scan transactionally upgrades [SQLite](../../crates/reverie-cli/src/observer/trial.sql) to version 10. Older binaries reject it. The local database is unencrypted. Trial rows contain timing, a scope fingerprint, counters, generation links, salted topic handles and optional judgments. The report is private even without identifiers.

Removing the trial table from consent disables trial commands immediately. The next successful scan clears the trial rows. A successful trial poll or grant also removes previous scopes. Until a clearing scan, restoring an earlier configuration may expose still-retained rows. Expired records disappear from reads, and writes prune by age and event count. Stopping a daemon leaves files in place.

Removing `[trial]` alone leaves the separately configured delivery permission intact. To withdraw, stop offering and claiming work, account for every active or uncertain writer under the [recovery procedure](../user/HARNESS.md#failure-and-recovery), stop collection and revoke the corresponding launch permissions. Complete agreed cleanup only after writers have stopped. Never discard a coordinator needed to reconcile an outstanding grant.

## Verify

```sh
cargo test --locked -p reverie-core projection::trial
cargo test --locked -p reverie-cli --test trial
cargo test --locked -p reverie-cli --test harness trial_requires_an_exact_offer
cargo test --locked -p reverie-cli --bin reverie trial_grant_and_measurement
```
