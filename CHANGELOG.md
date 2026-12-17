# Changelog

## [0.0.2](https://github.com/catwalks/reverie-d/releases/tag/v0.0.2) — 2026-12-17

[Download and verify the CLI](docs/user/INSTALL.md) · [Release notes](docs/user/releases/v0.0.2.md)

- Added [agent-authored sparks](docs/developer/REPLAY.md#agent-authored-sparks) to supervised Linux replay. A reviewer can approve exact message templates and a bounded observation rule. During a grant, the agent can inspect the evidence behind the selected question.
- Verified [two real Codex deliveries](docs/developer/M9_RESULTS.md) with synthetic observations. Codex read its earlier note and wrote a follow-up. Replaying the second decision with its rule disabled produced silence.
- Added an offline [private HTML review tool](crates/reverie-cli/examples/m9_review.py) for completed, unexpired recorded studies.
- Split the documentation into [user guides](docs/user/README.md) and [developer references](docs/developer/README.md). Updated the English and Simplified Chinese quickstarts to observe a local note.
- Added [offline week replay](docs/developer/REPLAY.md#offline-commands), paired observations and independent scripted consumers on every release platform. The Linux supervisor adds a stand-in, single-use agreements, exact review, [private recordings](docs/developer/REPLAY.md#private-records) and an optional isolated ChatGPT adapter.
- Compared [a quiet week](docs/developer/M7C_WEEK.md), [128-phrase setups](docs/developer/M7C_LEXICON_128.md) and [three delivered sparks](docs/developer/M7C_LINKED.md) with linked memory. One voluntary note affected later scores.
- Fixed the gateway response check that [interrupted the first study](docs/developer/M7C_RESULTS.md). Supervision also stops if a gateway exits and leaves its socket behind.

## [0.0.1](https://github.com/catwalks/reverie-d/releases/tag/v0.0.1) — 2026-12-15

**Experimental developer preview.** Reverie-d explores how an agent can revisit a question of its own across sessions. [Unattended operation is still undergoing qualification](docs/developer/QUALIFICATION.md).

- Added `reverie sim` for offline comparisons and `reverie dry-run` for read-only Markdown previews.
- Added observation of approved notes, local feed snapshots and RAM usage. The daemon defaults to observation only.
- Added private review, local writer coordination and opt-in supervised Codex sessions.
- Added recovery controls and experimental login services.
- Documented [permissions and data boundaries](SECURITY.md#permission-model) and added a RustSec dependency audit to CI and release checks.
- Added [binary packages](docs/user/releases/v0.0.1.md) for Linux, Windows and macOS with installation notes, third-party notices, archive smoke tests, checksums and GitHub build provenance.
