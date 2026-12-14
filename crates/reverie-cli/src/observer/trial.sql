-- v10 is coordinated only. A generation joins the unique durable receipt.
-- A row with neither poll nor generation represents a reported routine wake.
CREATE TABLE trial_events (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    scope TEXT NOT NULL,
    wall INTEGER NOT NULL,
    expires INTEGER NOT NULL,
    poll INTEGER,
    continuous INTEGER NOT NULL DEFAULT 0 CHECK(continuous IN (0,1)),
    generation INTEGER UNIQUE,
    dismissed INTEGER CHECK(dismissed IN (0,1)),
    question TEXT,
    rating TEXT,
    CHECK(poll IS NULL OR generation IS NULL),
    CHECK(question IS NOT NULL OR poll IS NOT NULL)
) STRICT;
CREATE INDEX trial_time ON trial_events(wall, sequence);
CREATE INDEX trial_polls ON trial_events(poll) WHERE poll IS NOT NULL;
CREATE UNIQUE INDEX trial_routine ON trial_events(scope, wall)
    WHERE poll IS NULL AND generation IS NULL;
