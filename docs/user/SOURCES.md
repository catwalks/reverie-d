# Observing local RSS and Atom snapshots

[Documentation](README.md) · [Roadmap](../developer/ROADMAP.md) · [Observer](OBSERVATION.md) · [Recurrence](../developer/RECURRENCE.md) · [Simulation](../developer/SIMULATION.md)

## Owner contract

The foreground observer polls owner-maintained RSS and Atom snapshots on the same clock as local notes. The owner controls how the snapshots are acquired. Reverie reads only the named files. It makes no network requests, follows no links and runs no source programs. An empty installation reads no feeds.

Add this table to `consent.toml` in an observation-only home to read `feeds/bulletin.xml` and `feeds/mirror.xml` beneath that home.

```toml
[external]
feeds = [
    { name = "bulletin", namespace = "publisher" },
    { name = "mirror", namespace = "publisher" },
]
max_total_bytes = 262144
max_items = 128
signal_cap = 0.65
```

A name selects one file. A namespace identifies the system that assigns item IDs. Give two mirrors the same namespace only when their IDs refer to the same occurrences. Never let the document select its namespace. Use lowercase ASCII letters, digits, underscores and hyphens for both names. Publish complete snapshots by atomic replacement.

This permission is for observation only. Feed configuration can be [combined with physical measurements](../developer/MIXED.md). Keep fake writers and harnesses disabled. External-only candidates remain blocked. A feed needs independent memory or physical evidence selected for the same routine candidate. Even a winning proposal cannot issue a grant, change the budget, train the model, authorize an emergency or send a notification. `dry-run` retains its M2 meaning as a fresh memory-only preview. Use `daemon --once --json` to evaluate the authorized inputs and `status --json` to inspect the committed result.

The separate [synthetic replay](../developer/REPLAY.md) uses only embedded Atom snapshots. An explicit experiment permission lets external references accompany selected memory support. It cannot enable delivery for this table.

## Feed profile

Accept UTF-8 RSS 2.0 or Atom 1.0 XML. Each item needs a stable RSS `guid` or Atom `id`, a plain title and an original publication time (`pubDate` or `published`). Keep the original time when mirroring. `updated` and the time of retrieval cannot establish occurrence time. The matching input is the title alone. Descriptions, embedded markup, scripts, instructions, task syntax, card directives and links grant no authority. Title words can match approved aliases. A feed cannot open a task.

Read direct fields from RSS `channel/item` or Atom `feed/entry` in the matching namespace. Atom titles must have type `text` or omit the type. Use RFC 2822 dates for RSS and timestamps with an explicit offset for Atom. The observer takes whole Unix seconds. Supply plain, nonempty values of at most 1,024 bytes for IDs, 2,048 for titles and 128 for dates.

| Bound | Allowed values |
| --- | --- |
| Files | 1–8 distinct names with 1–64 characters per name or namespace |
| `max_total_bytes` | 1–1,048,576 across all files per poll |
| `max_items` | 1–256 across all files, including duplicates, before matching |
| `signal_cap` | 0–0.65 inclusive, independent of the memory cap |
| XML nodes | At most 16,384 per document |
| Retained external identities | At most 2,048 per home, including mirror IDs |

All four policy fields are required. Unsafe paths, missing files, invalid XML, DTD entities, incomplete required fields or exceeding a document or batch limit abort the poll. The prior commit remains available. To remove every current item from a feed, publish a valid empty channel or feed. Remove its configuration entry to withdraw read access.

The source cap further limits the standard alias and phrase weights. The daemon keeps the strongest applicable rule per card and occurrence. External and memory measurements share the trace limit, expiry policy, decay model and ranked gate. Neither observation nor source count increases a signal on replay.

## Evidence lineage

A source namespace and stable item ID identify an occurrence. Keep the original channel, age and opaque reference through replay and restart. A mirror is another route to that occurrence. A new ID with a different original publication time can describe a genuine recurrence, even with an identical headline. Inputs do not prove the truth of a publisher's claims.

1. Rebuild support from currently present items. Sort by publication second and source fields. Withhold conflicting titles for the same ID in one batch. For repeated IDs, preserve the accepted time. A change to the normalized title or a date earlier than the accepted time withholds that revision. Keep stable IDs immutable.
2. For new IDs, check exact HTTP(S) article links, matching normalized headlines with the same publication second, and matching headlines from a different namespace. A single consistent match shares the original reference and deadline. Conflicting titles for a link or ambiguous matches to multiple retained occurrences withhold the incoming item. A repeated headline in its original namespace can contribute again with a different ID, distinct publication time and no matching link.
3. Normalize title text using the [Markdown normalization rules](PROJECTION.md) and remove bare URL tokens. Match approved aliases as ordinary paragraph text. One occurrence can match several cards. It cannot supply two independent roots for a pair.
4. Expire support at the publication second plus `observation.retention_s`. Future dates and expired articles contribute no measurements. A re-dated mirror loses support at the original deadline. A continuously visible retired ID keeps only a salted fingerprint to prevent reactivation. A missing entry loses support immediately. Its identity can survive absence up to the deadline. At capacity the observer withholds unknown IDs.

These checks are conservative. A shared title can hide independent reports. A rewrite with a different ID, title and link can look independent. After an expired ID disappears, the observer cannot detect a newly assigned date for a copy. Keeping the original publication time prevents that copy from becoming fresh under the same retention policy.

Keep local memory curated. Mark a derived Markdown document with `<!-- reverie:external -->` on its own first line to exclude it from memory projection. The observer also withholds exact normalized headline copies. A paraphrase with no provenance can look independent. Do not authorize feed archives, raw agent transcripts or unmarked derivatives as memory.

A known headline match withholds that memory fragment, including any explicit card targets in the fragment. An existing memory identity keeps its original age and can return when the conflict clears. A newly encountered copy stays excluded while continuously present. A memory-only dry run ignores feeds and history, so it can only honor explicit provenance markers.

## Storage and revocation

The first successful feed scan upgrades [local SQLite storage](../../crates/reverie-cli/src/observer/sources.sql) in the same transaction as the snapshot. Versions 1 and 2 become 3 and 4 respectively for feeds alone. With physical observation the combined schema is version 5 or 6. Older binaries will reject the upgraded home. A prior coordinator keeps its budget, receipts and lease history. It cannot use feed observations for a claim.

The database stores local serials, salted identity and title digests, optional link digests, channel, timing, approved card IDs and numeric measurements. Consent and the configured feed list have private configuration fingerprints. Source text, URLs, filenames and upstream IDs stay out of database rows, reports and exports. Treat this unencrypted state as private.

Changing the feed list or namespaces rebuilds feed identities from the newly authorized snapshots. Opaque handles can change. Changing only the cap or approved cards preserves identity. Remove the entire `[external]` table and run one successful poll to drop external evidence and source identities. The [bounded summary log](OBSERVATION.md#owner-controls) expires separately. A stopped daemon cannot prune state. `status` reports `needs_scan` on a consent change and never opens the feed files.

## Offline experiment

```sh
cargo run --locked -- sim --scenario sources --model both --seed 42 --trace
```

Compare a memory-only control with a linked feed, its republication, a memory echo and a genuine follow-up. This optional experiment consumes synthetic projected observations. The eight reference scenarios and their default report stay fixed. The adapter tests exercise the same questions starting from XML.

On Linux x86-64 under WSL2 with Rust 1.100.1, seed 42 and default horizons, the two models agreed on these synthetic controls.

| Variant | Simulated deliveries | Missed labels | Unmatched deliveries |
| --- | ---: | ---: | ---: |
| `notes` | 0 | 2 | 0 |
| `syndication` | 2 | 0 | 0 |
| `unaccompanied` | 0 | 0 | 0 |

The memory question arrives at 0 s. The first article at 1 s and a follow-up at 60 s each match a label in the paired case. A re-poll at 2 s, a mirror at 3 s and a derived note at 4 s add no evidence. With external evidence alone, both models remain quiet. Under simple decay, the external-only rule still blocks the follow-up even when combined activation exceeds the threshold. This comparison uses a simulated consumer.

Run the offline checks from the repository root.

```sh
cargo test --locked -p reverie-cli --test sources
cargo test --locked -p reverie-core history_tests
```

## Try two local mirrors

This POSIX example needs Python 3 and a fresh disposable home. It creates a synthetic approved clue, an independent memory question and two routes to one occurrence. Grace is zero for the demonstration.

```sh
cargo build --locked --release
export REVERIE_HOME="$(mktemp -d)"
bin=./target/release/reverie
"$bin" init --seed 42
python3 - <<'PY'
import datetime, hashlib, os
from email.utils import format_datetime
from pathlib import Path

home = Path(os.environ["REVERIE_HOME"])
for folder in ("feeds", "notes", "lexicon/jobs", "lexicon/loops"):
    (home / folder).mkdir()
def approve(card, header, body):
    text = f"---\nid: {card}\n{header}\n---\n{body}\n"
    (home / "lexicon" / (card + ".md")).write_bytes(text.encode())
    with (home / "lexicon/approved.toml").open("a") as pins:
        print(f'"{card}" = "{hashlib.sha256(text.encode()).hexdigest()}"', file=pins)
approve("loops/backup", "kind: open_loop\nrelated: [jobs/resume]", "Why did the backup fail?")
approve("jobs/resume", "kind: concept\naliases: [resume boundary]", "Check sleep and resume.")
(home / "notes/a.md").write_text("- [ ] Investigate [[loops/backup]]")
published = datetime.datetime.now(datetime.timezone.utc).replace(microsecond=0)
(home / "feeds/bulletin.xml").write_text(f"""<rss version="2.0"><channel><item>
<guid>event-1</guid><pubDate>{format_datetime(published)}</pubDate>
<title>Timer at resume boundary</title></item></channel></rss>""")
(home / "feeds/mirror.xml").write_text(f"""<feed xmlns="http://www.w3.org/2005/Atom">
<entry><id>event-1</id><published>{published.isoformat()}</published>
<title>Timer at resume boundary</title></entry></feed>""")
policy = home / "consent.toml"
text = policy.read_text().replace("roots = []", 'roots = ["notes"]').replace("grace_s = 30", "grace_s = 0")
policy.write_text(text + """
[external]
feeds = [{name = "bulletin", namespace = "publisher"}, {name = "mirror", namespace = "publisher"}]
max_total_bytes = 262144
max_items = 128
signal_cap = 0.65
""")
PY
"$bin" daemon --once --json
"$bin" daemon --once --json
"$bin" status --json
```

Inspect `summary.activity.external`. Expect two raw items, one duplicate, one admission on the first poll and one replay on the second. `stale` counts future and expired items. `withheld` counts unusable or conflicting identities and capacity exclusions. `memory_echoes` counts excluded normalized memory groups. With prompt scans the pair scores about `(0.80 + 0.65) / 2 + 0.20 = 0.925`. The external singleton reports `external_only`. No writer runs.
