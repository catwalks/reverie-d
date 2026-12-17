# Security and privacy

## Report a vulnerability

[Report privately on GitHub](https://github.com/catwalks/reverie-d/security/advisories/new). Include the version or commit, platform, permission you expected to hold, what happened and the smallest reproduction you can make with synthetic data. Leave private notes, paths, credentials, lease proofs, databases and raw logs out of the report. Keep security details out of public issues and pull requests.

**v0.0.1 is an experimental developer preview.** Try it with a disposable home and an offline example first. [Unattended operation is still undergoing qualification](docs/QUALIFICATION.md). [Verify a downloaded archive](docs/INSTALL.md#verify-a-download) before running it.

## Permission model

The owner controls a local directory called `REVERIE_HOME`. Keep it outside the repository, on a local filesystem, accessible only to the owner. Use mode `0700` on Unix or restrict the directory to your account on Windows. Each home belongs to one identity.

A new home reads **no notes or feeds**, samples no RAM and enables no delivery or login job. The owner grants access in [`consent.toml`](docs/CONFIGURATION.md). The approved card revisions in `lexicon/approved.toml` determine what can match and what wording can appear. Source text is data. It cannot authorize a new input, launch or exception.

| Capability | What permits it | What it can do |
| --- | --- | --- |
| Offline simulation | Run [`sim`](docs/SIMULATION.md) | Uses synthetic data and a simulated consumer. No home or agent is needed. |
| Read notes | Set `[memory].roots` and [approve card revisions](docs/PROJECTION.md#approved-card-revisions) | `dry-run` previews local Markdown. It saves no history, trains no model and spends no wake budget. Review the entire contents of a directory before granting access. |
| Keep history | Start the [observer](docs/OBSERVATION.md) | `daemon --once` commits one poll. `daemon` repeats. A proposal grants no permission to act. |
| Observe other inputs | List [local feed files](docs/SOURCES.md) in `[external]` or enable [RAM sampling](docs/SOMATIC.md) in `[somatic]` | The observer never fetches feeds. External evidence alone is ineligible. Testing emergency priority requires a separate `[somatic.emergency]` policy and direct readings. |
| Collect judgments | Opt into a [paired experiment](docs/EXPERIMENT.md) or separately agree to a [delivery trial](docs/TRIAL.md) | Stores private review records. A rating does not train the gate or authorize a launch. |
| Coordinate writers | Configure [fake writers](docs/DELIVERY.md) **or** a [harness](docs/HARNESS.md) | A confirmed grant is required. Even fake clients can spend real local budget and change feedback history. Use a separate test home. |
| Launch a program | Approve the workspace and each executable in `[harness]`, then explicitly invoke `wrap` or `codex` | `wrap` starts the approved interactive program with the caller’s privileges. The Codex adapter requests read-only access by default. `workspace_write` separately requests write access. |
| Record outreach | Enable `[delivery].outbox` and accept a `reach_out` outcome | Writes a local event without a message body. Reverie-d has no outgoing notification service. |
| Restart observation | Configure and arm [managed recovery](docs/RECOVERY.md). [Login registration](docs/SERVICE.md) is separate. | Permits observation within the agreed limits. Installing a binary starts no process and registers no service. |

Feed and RAM observation, paired experiments and managed recovery cannot be combined with delivery in this preview. The [policy reader](crates/reverie-cli/src/home.rs) rejects incompatible modes.

### Synthetic studies on the development branch

[Replay](docs/REPLAY.md) has no ordinary home, service registration or launch retries. `check` uses internal consumers. `rehearse` uses only the embedded Linux stand-in. Both work offline. Only a separate `supervise` invocation with a pinned owner agreement can use a model provider. It can disclose synthetic workspace content and approved cards and incur charges. Synthetic feed support requires a separate opt-in and selected memory evidence.

Keep the study directory and authenticated provider adapter private. The approval hash detects a changed agreement. It does not authenticate the person invoking the command. The supervisor trusts the host account, the reviewer and the pinned executable. The agreement pins the local socket path. Approve the adapter program and upstream hostname separately, including when using the [optional foreground gateway](docs/REPLAY.md#optional-foreground-gateway). A request count cannot bound tokens or currency. Review the [provider boundary](docs/REPLAY.md#provider-boundary), verify limits and agree to [disposal](docs/REPLAY.md#stop-and-closeout) before any live run. Never publish a study database, workspace or recording.

[Expanded session recording](docs/REPLAY.md#private-records) is off by default. Visible responses, commands, tool output and file snapshots can disclose private data. The raw CLI and HTTP streams are discarded. Keep records outside the repository with the same access and deletion deadline as the study. The optional [ChatGPT companion](docs/REPLAY.md#isolated-codex-chatgpt-adapter) uses the existing file-backed sign-in only in a separate trusted process. Pin it independently and keep the login, socket and process outside the writer’s namespaces.

## Trust and data boundaries

- **Protect the account.** A process with the owner's file permissions can change policy, approval pins or executables. A hash detects a changed card only while the approval list stays trusted. Use separate OS accounts or an independently protected workspace if a program must be prevented from changing these files.
- **Keep results private.** The unencrypted `state.db` holds [fingerprints, IDs, times, scores and decisions](docs/OBSERVATION.md#reading-status-and-protecting-history). It can also hold measurements and judgments. Delivery receipts persist for the life of the database. Terminal output, local exports, backups and service registrations can also reveal private information.
- **Review what a consumer sees.** A [spark](docs/DELIVERY.md#what-grants-authority) carries approved card wording and IDs, fixed labels, numbers and opaque references. Raw source prose, paths, URLs and upstream IDs stay out of the envelope and audit exports. Never put secrets in a card. Keep lease credentials private.
- **Review what a program can access.** Local observation needs no Varspool account and has no automatic access to `/me` or `/agora`. A launched program can use its own credentials and access its workspace. A [Codex session](docs/HARNESS.md#consume-one-spark) can send approved wording and workspace context to its provider and incur charges. Review its permissions separately.
- **Use one coordinator.** The lease protects cooperating writers for one identity on one host. It cannot control an unrelated process, a copied home or another machine. After an uncertain grant, verify that the writer and its children stopped before [reconciling](docs/DELIVERY.md#controls).

## Stop collection or withdraw access

A pause can suppress proposals while collection continues. To stop the daemon durably, run `reverie lifecycle stop` and check `reverie health --json` for `"lock_held": false`. Check active writers separately. A stop leaves explicit previews and retained history available.

[Remove input permissions](docs/CONFIGURATION.md#pause-stop-or-withdraw-access) to prevent future reads. Ordinary history is pruned on successful scans. Stopping the daemon or deleting the executable leaves the database in place. Review [maintenance and withdrawal](docs/MAINTENANCE.md) for pinned or disposable studies. Original notes, backups and copies held by other programs have their own retention rules.
