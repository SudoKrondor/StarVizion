-- The still picture on a card: what the Vizlet last drew (Refactor slice 27, D60, D77). In a table of its own, so saving
-- the Vizlet never touches it. A PNG.
CREATE TABLE pictures (
    item_id TEXT PRIMARY KEY REFERENCES items (id) ON DELETE CASCADE,
    png     BLOB NOT NULL
) STRICT;
