-- The direct stream is separate from the generic memory and feed rows.
-- Only a completed observer transaction may replace the current series.
CREATE TABLE somatic_readings (
    origin INTEGER PRIMARY KEY CHECK (origin > 0),
    at INTEGER NOT NULL UNIQUE,
    expires INTEGER NOT NULL CHECK (expires > at),
    tick INTEGER NOT NULL CHECK (tick >= 0),
    ratio REAL NOT NULL CHECK (ratio BETWEEN 0 AND 1)
) STRICT;
