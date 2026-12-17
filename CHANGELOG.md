# Changelog

## Unreleased

- Recorded [three real Codex sparks](docs/M7C_LINKED.md) with accepted feedback, three voluntary notes and no lexicon changes. One note affected subsequent scores.
- Added a [controlled memory-only study](docs/REPLAY.md#controlled-delivery-with-linked-memory) to exercise the full Codex delivery path with deliberately linked observations.
- Added [separately pinned setup prompts](docs/REPLAY.md#choosing-a-setup-brief) for an M7c study with at least 128 phrase aliases, including an option for shorter phrases.
- Fixed M7c supervision continuing after a gateway exited and left its socket file behind.
- Recorded the [128-phrase studies](docs/M7C_LEXICON_128.md). The complete short-phrase week matched three feed origins and no memory changes.
- Added [synthetic week replay](docs/REPLAY.md), paired observation and isolated scripted consumers. Synthetic feed support requires explicit delivery permission and independent memory.
- Added Linux stand-in rehearsal, a separately authorized study supervisor, exact card review, interrupted-run controls and [offline verification results](docs/M7_READINESS.md).
- Added [private session recording](docs/REPLAY.md#private-records), pinned standalone Codex helpers and an optional [first-party ChatGPT adapter](docs/REPLAY.md#isolated-codex-chatgpt-adapter) for the supervised study.
- Fixed an overly strict content-type check that [stopped the first M7c study](docs/M7C_RESULTS.md). The gateway now validates the complete event stream and reported model before forwarding a response. A separate live check passed.
- Recorded a [full supervised week](docs/M7C_WEEK.md) with no proposals and added a synthetic test for tied evidence selecting the same origin for two cards.

## [0.0.1](https://github.com/catwalks/reverie-d/releases/tag/v0.0.1) — 2026-12-15

**Experimental developer preview.** Reverie-d explores how an agent can revisit a question of its own across sessions. [Unattended operation is still undergoing qualification](docs/QUALIFICATION.md).

- Added `reverie sim` for offline comparisons and `reverie dry-run` for read-only Markdown previews.
- Added observation of approved notes, local feed snapshots and RAM usage. The daemon defaults to observation only.
- Added private review, local writer coordination and opt-in supervised Codex sessions.
- Added recovery controls and experimental login services.
- Documented [permissions and data boundaries](SECURITY.md#permission-model) and added a RustSec dependency audit to CI and release checks.
- Added [binary packages](docs/releases/v0.0.1.md) for Linux, Windows and macOS with installation notes, third-party notices, archive smoke tests, checksums and GitHub build provenance.
