PRAGMA application_id = 0x52565244;
PRAGMA user_version = 1;

CREATE TABLE meta (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    salt BLOB NOT NULL CHECK (length(salt) = 32),
    scope TEXT NOT NULL,
    roots TEXT NOT NULL,
    serial INTEGER NOT NULL,
    suppress_until INTEGER NOT NULL
) STRICT;
INSERT INTO meta VALUES (1, randomblob(32), '', '', 0, 0);

-- A retired, continuously present fragment retains only its digest.
CREATE TABLE origins (
    fingerprint BLOB PRIMARY KEY CHECK (length(fingerprint) = 32),
    serial INTEGER NOT NULL,
    first_seen INTEGER NOT NULL,
    expires INTEGER NOT NULL,
    sampled INTEGER NOT NULL,
    present INTEGER NOT NULL
) STRICT;
CREATE UNIQUE INDEX live_origin ON origins(serial) WHERE serial > 0;

CREATE TABLE evidence (
    origin INTEGER NOT NULL,
    card TEXT NOT NULL,
    channel TEXT NOT NULL CHECK (channel = 'memory'),
    at INTEGER NOT NULL,
    expires INTEGER NOT NULL CHECK (expires > at),
    signal REAL NOT NULL CHECK (signal > 0 AND signal <= 1),
    valence REAL NOT NULL CHECK (valence BETWEEN -1 AND 1),
    PRIMARY KEY (origin, card)
) STRICT;

CREATE TABLE activations (
    card TEXT PRIMARY KEY,
    activation REAL NOT NULL CHECK (activation BETWEEN 0 AND 1)
) STRICT;

-- Fixed labels and counts only. No cards, references or locations.
CREATE TABLE decisions (
    sequence INTEGER PRIMARY KEY,
    at INTEGER NOT NULL,
    summary TEXT NOT NULL
) STRICT;
