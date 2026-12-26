-- A shape drawn by a formula the user types, which may read values the user adds (Refactor 22b, D76).

-- NULL for any other shape.
ALTER TABLE engrams ADD COLUMN formula TEXT;

-- The values the user added are shown in the order added. A shape's own settings have an order of their own.
ALTER TABLE engram_settings ADD COLUMN position INTEGER NOT NULL DEFAULT 0;

-- An Engram's node has a third section, which starts folded.
INSERT OR IGNORE INTO folded_sections (item_id, node, section)
SELECT item_id, number, 'starcalc' FROM nodes WHERE kind = 'engram';
