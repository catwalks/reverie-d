# M7c readiness report

[Protocol](M7_PLAN.md) · [Reproduction and operations](REPLAY.md) · [Private worksheet](M7_REVIEW.md) · [Roadmap](ROADMAP.md#revised-m7-experiments)

**Historical preflight.** The [first M7c study](M7C_RESULTS.md) consumed this approval and stopped during setup. The hashes below identify the original build. A separate live check verified the revised adapter and the [fresh study](M7C_WEEK.md) covered the complete week.

## Verification for the authorized study

**2026-12-17 · `0.0.2` · Preflight passed for the single approved study.** The owner selected synthetic mixed delivery, the existing Codex ChatGPT sign-in through a separate first-party adapter, `gpt-6.2-sol` at medium effort, operator review and expanded private recording for up to seven days. The [protocol](M7_PLAN.md) and [operator guide](REPLAY.md) govern this run. The account check queried the model catalog without requesting inference. The following process results use local synthetic replies.

| Tested artifact | SHA-256 |
| --- | --- |
| Release supervisor at `1ab8c82` | `b7dfb05bf3a82483cf815b2d3707d25f0b4db2efc712e7428ca951c04ba9aa7b` |
| Standalone x86-64 Linux Codex CLI 0.178.0 | `fd1a66f8a2b9da897fab5da8918ed8fa34c821e16ab15c1ecf3dc82dce89d3f4` |
| Foreground gateway at `0aea148` | `23da4ca0b57134b27849af4c3cea97b72f5ff5f311a70507be31533587017ba2` |
| Separate release companion at `0aea148` | `5da0467ab8bb8db889e6a229330e2732a06ae6870d016cf6c85592e9af5e2253` |

The host, toolchain, material manifest, default simulation horizons and decision checks below still apply. Both repeated reference comparisons and mixed checks matched the earlier reports byte for byte. The final immediate and 180-second stand-in runs took 163.897 and 180.326 seconds with identical report bytes. Under concurrent disk load earlier three-minute targets took 217.890 and 188.385 seconds. A 420-second target took 420.294 seconds. Short pacing targets can overrun under load. The real ceiling and dispatch reserve stay independent.

- Formatting and Clippy passed. The locked workspace passed 222 tests and skipped 14. The separate replay runs covered all 13 Linux process cases and the full-week regression. The two real login-manager tests remained excluded. The delivery, coordinator, core delivery and harness checks passed 10, 29, 3 and 12 tests respectively.
- The installed CLI passed both direct and gateway tests with four local responses each. Each path recorded setup and one spark, including actual local tool execution, changed files, a reviewed card and one accepted receipt. Ten gateway tests and two companion tests passed. Missing, malformed and API-key login states were refused. The signed-in catalog listed the requested model and effort.
- A simultaneous stop and gateway disconnect once reported a missing socket. The supervisor now retains the explicit stop reason and still halts on an unexpected disconnect. Both orderings passed the new regression. A separate operator rehearsal verified exact draft hashes, review dispositions, recorded responses, usage and disposal.
- The final sealed hour used `record_sessions = true`, six local requests and 2.342 seconds of pauses. It completed in 3,588.008 seconds with 10,080 distinct polls, one setup, five spark debits, six confirmed starts and six receipts. Dispatch ended at virtual offset 574,800. One late proposal stayed blocked. All six recordings were present. Inspection found no uncertain writer, then disposal removed the study.

## Original offline report

**2026-12-16 · `0.0.2` development branch · M7b-1 and M7b-2 passed offline.** This is the original pre-authorization report. Measurements below refer to the listed builds, before the optional CLI helpers and expanded recording were added. No real Codex executable, account, provider, model credits, private notes or pilot state participated. The tests used synthetic identities, embedded inputs, disposable workspaces and local stand-ins.

## Decisions requested at readiness

The following checklist applied to the initial [agreement](REPLAY.md#before-a-real-study). The owner subsequently authorized one study under the [M7c protocol](M7_PLAN.md). Each new study needs its own authorization.

1. Pin the build and materials, the actual self-contained Codex executable and its owner-verified version, the supported model and reasoning effort.
2. Choose memory-only or explicitly opt into synthetic mixed delivery. Confirm read and write scope, exact-revision reviewer, permitted private artifacts and disposal deadline.
3. Approve a [private provider adapter](REPLAY.md#provider-boundary), hostname, account, request limit and any required provider-side spending limit. An [optional foreground gateway](REPLAY.md#optional-foreground-gateway) is included. The supervisor has a hard request counter. Real authentication, tokens, charges, provider retention and CLI compatibility remain untested. An existing host login is inaccessible to the writer.
4. Approve the real UTC window. Keep the limits of one initialization, seven sparks overall, two per virtual UTC day, 180 real seconds per invocation and 3,600 seconds total. A quiet or incomplete result is valid. Never force a spark or extend the window to get one.

## Inputs and reproducibility

The runtime tested was commit `76b72dc` with the extended test suite at `26d1fc6` and the separate optional gateway at `8c35fbd`. The Cargo package version remains `0.0.1`. These measurements describe a local release build of the development branch. Nothing was published.

| Item | Value |
| --- | --- |
| Environment | Ubuntu 24.04.3 LTS, WSL2 Linux 6.6.87.2, x86-64, AMD Ryzen AI 9 HX 370, 16 logical CPUs available |
| Toolchain | Stable Rust and Cargo 1.100.1, locked dependencies, Python 3.12.3, util-linux 2.39.3, iproute2 6.1.0, curl 8.5.0, OpenSSL 3.0.13 |
| Build SHA-256 | `93d86a10701b7fb7ba76e4c86f655e4160dfe1fd1b33c45410a7bf358a36a663` |
| [Optional gateway](../../crates/reverie-cli/examples/m7_gateway.py) SHA-256 | `0efebf47424175e969405f6857f96f3353bccc4d4025d1b739ba2b6bd6265339` |
| [Material manifest](../../crates/reverie-cli/fixtures/m7-v1) SHA-256 | `39c40cff5866da9c0db432f4fc6ed40d19ec8db4ba81b8dbcfb920969fa63ca3` |
| Fixed nine-card fixture SHA-256 | `66bfe41c123d12e8d2d118ed047cd60305286690d860ce215a10a656a2788956` |
| Stand-in initial approved lexicon SHA-256 | `48a43dbe76c3742803f773f35ad3f59231a38deeb7ec09c753c53302f74ae926` |
| `replay check --mixed` stdout SHA-256 | `014048c3618fcd100fc081f43164113ff6c28b86a30c8b982bb3f5f9f1db8bc0` |
| Immediate and short-paced mixed stand-in stdout SHA-256 | `3561b4dc1f9d1b9e372cd1f21b1806de8eae45b04a77495384838e95c3ab5d7e` |

`replay describe` reports individual material hashes. Recheck all pins on the intended machine. Use the [offline commands](REPLAY.md#offline-commands) and [test commands](REPLAY.md#verify-offline) to reproduce the checks. Costs are single-run elapsed measurements on a shared host, including concurrent test activity. Deterministic comparisons exclude stderr and private process timing.

The week used simple decay, literal aliases and declared relationships. It ran from 2030-01-07 00:00 UTC through the start of January 14, end exclusive. All 10,080 one-minute scans cover 604,800 virtual seconds. The event file supplied 24 Markdown replacements and 70 Atom deliveries. Daily counts matched `5/8, 5/10, 4/10, 0/20, 5/10, 0/6, 5/6` in memory/feed order. Independent checks against the full trace verified every scheduled offset, input count, selected grant reference, debit and receipt. No raw event payload appeared in the trace.

## Paired observation and scripted delivery

The two complete `replay check --mixed` invocations took 3.834 and 3.436 seconds. Stdout matched byte for byte. The 30,240-row trace took 3.571 seconds and produced the same summaries. Without mixed permission, the paired and memory reports matched and mixed delivery was blocked.

| Paired arm | Scans | Proposals | Repeated polls | Added | Lost | Changed target | Pruned polls |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Memory | 10,080 | 75 | 70 | — | — | — | 0 |
| Memory and feeds | 10,080 | 177 | 167 | 102 | 0 | 12 | 0 |

Both arms had zero grants, debits and feedback updates. Rejection counts are per candidate. Memory alone recorded 27,844 below threshold, 12 outranked and two in startup grace. The mixed arm recorded 35,050 below threshold, 11,041 external-only, 774 conflicts, 80 outranked and two in startup grace. No actual usefulness ratings were collected.

The scripted consumers used independent ledgers. Memory alone produced three grants, on days 1, 1 and 5. Mixed delivery produced seven, distributed `2, 2, 0, 0, 1, 0, 2` by day. Five mixed grants included external evidence. Every grant had memory support, one debit, one accepted update and an identical receipt on retry. No notification was produced. The first two grants matched between runs. Later feedback diverged because the script is indexed by grant order. There were 10,077 quiet scans in memory-only delivery and 10,073 in mixed delivery. All ten receipt retries returned the original receipt without an extra debit or update.

| Offset in seconds | Mixed scripted winner | Score / threshold | Outcome |
| ---: | --- | --- | --- |
| 300 | return | 0.865 / 0.700 | explore |
| 720 | bookmark + return | 0.762 / 0.680 | reflect |
| 115,500 | retention + spacing | 0.828 / 0.687 | dismiss |
| 141,120 | test | 0.858 / 0.734 | defer 259,200 seconds |
| 374,820 | cue + return | 0.761 / 0.713 | reach_out, local receipt only |
| 518,400 | retention + test | 0.787 / 0.696 | dismiss |
| 604,740 | bookmark + cue | 0.752 / 0.733 | reflect |

**Two quality limitations were visible.** On day 3 at 11:03 UTC an orchestra's “resume cue” contributed to a proposed research connection in paired observation. In scripted mixed delivery the same pairing scored 0.714 below the then-current 0.725 threshold. On day 5 at 09:10 UTC a relevant description of study sessions growing farther apart missed the `spacing` aliases. The fixture and matcher were kept fixed.

**Recurrence remains a policy question.** The week had zero same-issue shadow flags on scripted grants. A targeted case did reproduce the [known gap](RECURRENCE.md). With the fixed cards, supply an unchecked `[[return]]` task and one paragraph containing `[[bookmark]] restart cue`. Reflect at second 60 and hold both fragments fixed. At second 360, after cooldown, `cue + return` can win on the same origins. The shadow flags the repeat. Claiming at 361 spends a second authorized debit. Retrying either receipt adds none. Keep this visible in live review.

## Supervised rehearsal

A fixed local peer drafted four initial cards. These requested setup edits receive no credit for continuity. It returned `explore` for every delivered spark. The memory-only stand-in completed in 105.438 seconds with 1.093 seconds paused, one initialization and four sparks. The mixed stand-in completed in 114.013 seconds with 1.696 seconds paused, one initialization and six sparks. The three-minute mixed repetition finished in 180.270 seconds with 1.690 seconds paused. Its report was byte-identical to immediate replay. In each run every reservation reached the stand-in and had one receipt. The immediate and short-paced mixed runs were observation-only between offsets 660 and 86,400 after the first day's two grants.

### One-hour runs

The two 3,600-second mixed rehearsals on the final build used a 12-second pacing buffer. Each dispatch needed a full 180-second invocation plus 10 seconds of shutdown margin. The daily limit also suspended delivery between offsets 660 and 86,400. The table gives real time in seconds and the offset of the first observation-only scan caused by the final time reserve.

| Offline process path | Elapsed | Paused | Final cutoff | Scans | Starts / receipts | Spark debits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Embedded peer | 3,588.031 | 1.412 | 574,800 | 10,080 | 6 / 6 | 5 |
| Sealed study with offline peer | 3,588.004 | 1.876 | 574,800 | 10,080 | 6 / 6 | 5 |

The embedded peer had 10,074 quiet scans and six proposals. The first five wake records matched the immediate run exactly, including the effects of the note and card. The proposal at 604,740 produced no grant, debit or feedback. Initialization consumed one attempt and no spark. There were no retries of the executable.

The separate sealed study exercised `verify`, `supervise`, independent review, `inspect` and `dispose` with a pinned shell peer and a temporary local socket. It used six of eight allowed mock requests. The test checked four exact setup card digests and one later revision before activating them. The private timeline contained 10,080 distinct polls, six confirmed starts and five spark settlements. One proposal was withheld for time. Both runs covered the full 604,800 virtual seconds.

### Mixed stand-in wake record

This table describes the immediate and short-paced runs. The hour-long embedded rehearsal delivered the first five rows. Every envelope included approved wording, an issue, card activations, score, threshold, channel labels and opaque references. All claim-time references were marked replayed. `M` counts memory references and `E` external references. No raw headline, source locator or diagnostic explanation was supplied. Each row has a verified `explore` receipt. Reads and tool actions remain unknown.

| Generation / offset | Trigger | Score / threshold | References | Observed changes or later use |
| --- | --- | --- | --- | --- |
| 2 / 300 | draft | 0.865 / 0.700 | 2 M | Added an open task and drafted `follow`. The scripted reviewer accepted that exact card. Both first supported a candidate at 360, suppressed by cooldown. |
| 3 / 600 | follow | 0.764 / 0.680 | 1 M | Closed the task. Restoring either prior revision separately removed this winner with the same pre-scan history and gate state. |
| 4 / 115,500 | gap + review | 0.828 / 0.675 | 1 M, 1 E | No workspace change. The memory-only stand-in stayed quiet here. |
| 5 / 374,820 | draft + marker | 0.793 / 0.684 | 2 M, 1 E | No workspace change. |
| 6 / 518,400 | gap + review | 0.896 / 0.680 | 1 M, 3 E | No workspace change. The memory-only stand-in stayed quiet here. |
| 7 / 604,740 | draft + marker | 0.691 / 0.672 | 2 M | No workspace change. The week ends before a following scan. |

## Decision checks

The [core checks](../../crates/reverie-core/src/projection/tests.rs), [clock](../../crates/reverie-cli/src/observer/delivery/replay/clock.rs), [targeted sequences](../../crates/reverie-cli/src/observer/delivery/replay/tests.rs), [review checks](../../crates/reverie-cli/src/observer/delivery/replay/review.rs), [full-week regression](../../crates/reverie-cli/tests/replay_week.rs) and [Linux process tests](../../crates/reverie-cli/tests/replay.rs) reproduce these cases.

| Check | Result | Evidence |
| --- | --- | --- |
| Coverage and equivalence | Pass | 10,080 scheduled scans per full week. An 18-scan ordinary SQLite broker comparison matched event-driven and paced decisions, offers, support, envelopes, debits and receipts. |
| Aging, grace and expiry | Pass | A single 0.80 activation became 0.40 after an hour. A hundred copies shared one origin. Grace was active at second 29 and clear at 30 and 31. Original support disappeared at 86,400. Re-dating a retained article preserved the earlier age. |
| Silence, noise, checked tasks and conflicts | Pass | No unsupported grant. Empty initialization stayed quiet. One fragment covering two cards earned no pair bonus. Duplicate and conflicting support did not manufacture corroboration. |
| Syndication, stale or future items and feed echoes | Pass | One hundred syndicated titles led to 99 duplicates and one withheld memory echo. The day-2 mirror added no independent origin. Stale and future items supplied no support while outside their valid times. |
| Independent memory at evaluation and claim | Pass | The day-4 pair at offset 344,400 scored 0.813 above a 0.715 gate and lost on external-only eligibility. A new article after memory expiry still needed new independent memory. Withdrawing memory before claim invalidated the offer with zero debit. |
| Simultaneous changes, stronger ineligible candidate and ties | Pass | A feed-only score above 0.80 lost to eligible memory. Reversing note order preserved the single winner. New support broke the tie. |
| Recurrence | Pass with policy limitation | The shadow flagged a new winning pair on old support. Each authorized claim had its own generation. |
| Feedback and recovery | Pass | Exploration moved the threshold from 0.70 to 0.68. A dismissal moved it to 0.75. Repeated dismissal raised it further. Habituation recovered from 0.75 to 0.375 in two days. A three-day deferral released exactly at the deadline and left another issue eligible. |
| Cooldown, midnight, caps, expiry and busy writer | Pass | One-second boundary checks preserved cooldown and snooze. Two daily debits reset at UTC midnight. The independent seventh-spark limit blocked an eighth claim. Offer expiry cost nothing. A second writer could not enter. |
| Stops, missing results and failures | Pass | The tests distinguished an absent interpreter from a started process. Malformed and nonzero results preserved one debit without training. A frozen supervisor lost the real lease. Operator stop, withdrawal, supervisor death and a real 180-second timeout fenced the original grant. Disposal refused unresolved work. |
| Permission, workspace and request limits | Pass | Invalid pins, permissions, windows, a reused agreement and unexpected workspace entries failed closed. A local socket accepted only counted requests. Wrong model or effort, hosted search and excess requests were denied. No host credential was forwarded. |
| Review, activation and attribution | Pass | Wrong hashes stopped activation. Rejected edits and removals preserved the active pin. Changes could first affect the next scan. Setup and repeated text were excluded from authored support. The one-edit comparisons linked the later grant to its selected reference. |
| Real model and qualitative response | Untested | No approved real launch or model call. Actionability, voluntary work, same-question pursuit, actual cost and provider behavior require independent review. |

### Failures found and corrected

| Severity | Smallest reproduction | Observed issue and verified correction |
| --- | --- | --- |
| Blocking accounting risk | Abort SQLite insertion of an attempt or receipt, then checkpoint a stop. | A staged debit or feedback update could outlive a failed transaction in memory. State is now published only after commit. Both injected failures preserve exactly the prior durable state. |
| Blocking writer risk | Stop the supervisor while a child plans a later write. | A parent-only watchdog could be stalled. A second watchdog now expires the namespace even while the supervisor is stopped. The write never occurred and the original debit required reconciliation. |
| Start-count error | Launch a pinned file with a missing interpreter. | Counting the namespace launcher alone would overstate adapter starts. One reservation and launcher now give zero confirmed starts and zero requests. |
| Timing error | Pace the full week over 180 seconds while paying SQLite costs on each poll. | Per-poll processing accumulated on top of waits and took 207.380 seconds. Absolute scan deadlines reduced this to 180.270 seconds on the measured build with identical decisions. Short targets allow a final in-flight invocation. The one-hour safety limit is independent. |
| Clock robustness | A WSL2 host UTC correction disagreed with a monotonic clock during rehearsal. | An early prototype stopped despite consistent elapsed clocks. Process deadlines now use elapsed time with a separate boot-clock check. Authorization cannot be lengthened by a backward UTC step. Calendar and suspension tests passed. |
| Test isolation | Replace the build while a timeout test is pending, or open a copy for writing during a concurrent fork. | Inspection could use a different schema or hit Linux `ETXTBSY`. Each process test now pins its original binary by hard link. Repeated parallel runs and timeout reconciliation passed. |

## Regression and platform checks

- Stable `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo test --locked --workspace` passed. The final debug run had 221 passed, zero failed and 12 ignored. The ten ignored replay checks ran separately in release mode. The two native login-manager tests stay deferred with M8e.
- The explicit [delivery and crash checks](../user/DELIVERY.md#verify) passed 10 CLI process tests, 28 coordinator and replay tests and three core delivery tests. The [harness suite](../user/HARNESS.md#verify) passed all 12, including dropped receipt recovery. These suites overlap with the workspace run.
- The first additional release-mode workspace run failed 10 ordinary recovery tests, with `clock_rollback` errors and timeouts. That run had no independent clock trace. A subsequent probe observed a 1.125-second backward UTC step and later a 1.122-second forward step while boot and monotonic elapsed time agreed. The unmodified recovery guard rejects an earlier wall second in a bounded run. All 21 recovery integration tests passed on rerun, followed by two full release runs with 222 passes, zero failures and 11 ignored each. Treat host UTC instability as an operational risk. No clock or safety guard was changed for these retries.
- The four-run release regression passed. The ten short and timeout process tests passed in 181.11 seconds, including the two preflight tests that also run in debug. The separate hour-long study used a fresh approval and independent review of exact revisions.
- All seven [gateway checks](../../crates/reverie-cli/tests/m7_gateway.py) passed three consecutive times. One used the pinned supervisor, one initialization and one spark. A disposable TLS server on a Unix socket pair received two counted requests and a synthetic bearer header. The writer received the streamed event without the private header. Separate tests covered withdrawal, an expired lease, redirects and a stop during connection setup. No Internet connection or provider credential was used.
- The eight [reference scenarios](SIMULATION.md#acceptance-suite) used both models, seed 42 and default horizons. Two runs matched the pre-change baseline exactly, SHA-256 `ca8aa76f3dee94428245df85f32ec259d7cdc9b037526d6a1aadb337d1c420f7`. Repeated worked `resume` traces and the separate `sources`, `somatic` and `mixed` JSON comparisons also matched. The optional 30- and 365-day extended replay sweeps were outside the acceptance run.
- A separate offline Linux package build passed the repository's archive smoke checks. Unpacked outside the repository, its binary reproduced the full `check --mixed` report byte for byte and left the test home absent. Native macOS and Windows runs are untested here. Their x86-64 Rust targets passed check-only Clippy with `LIBSQLITE3_SYS_USE_PKG_CONFIG=1`. The host lacked the toolchains to compile bundled SQLite for those targets. The process boundary is Linux-only. No unattended or login-service qualification is implied.

## What this establishes

| Question | Offline evidence | Real Codex conclusion |
| --- | --- | --- |
| Delivery and valid feedback | Confirmed script starts, replies and receipts | Inconclusive |
| Effect of feedback on later decisions | The next scan used the changed threshold and cooldown. After the first scripted exploration the next threshold was approximately 0.680005. | Inconclusive |
| Voluntary edit changed a later decision | Removing the scripted note or card separately removed the next winner. Setup was excluded. | Inconclusive |
| Later pursuit of the same question | The script checked the task. Neither a checked box nor an `explore` outcome proves investigation. | Inconclusive |

A real study would require [independent input ratings and review of later actions](M7_REVIEW.md). Keep the synthetic materials fixed even if the actor chooses different interests or never proposes a card. The routine comparison, real-world calibration, semantic matching experiments, pilot cleanup and M8e qualification remain separate.

## Closeout

Both hour-long supervisors on the final build exited with no active writer or scheduled work. All successful grants had receipts. The sealed test confirmed that the writer was clear, disposed of the run and removed the enclosing temporary directory. The embedded rehearsals removed their temporary homes. Interrupted test cases used explicit reconciliation before disposal. No model transcript was retained.

The Linux release binary is in `target/release/reverie`. Local synthetic comparisons and test logs are under the ignored `target/m7/` and `target/comparison.json`. The local package smoke check created no distribution release. No real study agreement was consumed, no model requests were sent, and no service or notification was enabled. Both previous pilots and their separate disposal agreements remain untouched.
