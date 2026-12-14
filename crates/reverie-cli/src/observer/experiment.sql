-- No input text, raw card names, locators, receipts or additional readings.
-- Monotonic poll numbers keep a stale review from addressing a later poll.
CREATE TABLE experiment_polls (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    scope TEXT NOT NULL,
    at INTEGER NOT NULL,
    wall INTEGER NOT NULL,
    expires INTEGER NOT NULL,
    data TEXT NOT NULL,
    answers TEXT NOT NULL DEFAULT '{}'
) STRICT;
CREATE INDEX experiment_expiry ON experiment_polls(expires);
CREATE INDEX experiment_start ON experiment_polls(at);
