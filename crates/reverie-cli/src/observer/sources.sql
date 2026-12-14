-- Run only when replacing the whole snapshot in a successful feed transaction.
ALTER TABLE meta ADD COLUMN feeds TEXT NOT NULL DEFAULT '';
CREATE TABLE feed_origins (
    fingerprint BLOB PRIMARY KEY CHECK (length(fingerprint) = 32),
    serial INTEGER NOT NULL CHECK (serial >= 0),
    namespace BLOB NOT NULL CHECK (length(namespace) = 32),
    title BLOB NOT NULL CHECK (length(title) = 32),
    link BLOB CHECK (link IS NULL OR length(link) = 32),
    at INTEGER NOT NULL,
    expires INTEGER NOT NULL,
    CHECK ((serial = 0 AND at = 0 AND expires = 0) OR (serial > 0 AND expires > at))
) STRICT;

CREATE INDEX feed_serial ON feed_origins(serial);

DROP TABLE evidence;
CREATE TABLE evidence (
    origin INTEGER NOT NULL,
    card TEXT NOT NULL,
    channel TEXT NOT NULL CHECK (channel IN ('memory','external')),
    at INTEGER NOT NULL,
    expires INTEGER NOT NULL CHECK (expires > at),
    signal REAL NOT NULL CHECK (signal > 0 AND signal <= 1),
    valence REAL NOT NULL CHECK (valence BETWEEN -1 AND 1),
    PRIMARY KEY (origin, card)
) STRICT;
