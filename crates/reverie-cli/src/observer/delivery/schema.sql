-- Additive, in the first opt-in transaction. Never replaces M3 evidence.
CREATE TABLE coordinator (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    state TEXT NOT NULL,
    frame TEXT,
    dirty INTEGER NOT NULL CHECK (dirty IN (0,1))
) STRICT;
CREATE TABLE receipts (
    generation INTEGER PRIMARY KEY,
    proof_hash TEXT NOT NULL,
    spark INTEGER,
    completion TEXT NOT NULL,
    completed_at INTEGER NOT NULL
) STRICT;
CREATE TABLE delivery_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at INTEGER NOT NULL,
    event TEXT NOT NULL,
    outbox INTEGER NOT NULL CHECK (outbox IN (0,1))
) STRICT;
PRAGMA user_version=2;
