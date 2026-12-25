-- Properties on the Engram node (Refactor 4): the outline gets a switch, a colour and an alpha of its own,
-- the fill an alpha, and a node remembers which of its sections are folded.

ALTER TABLE engrams ADD COLUMN fill_alpha REAL NOT NULL DEFAULT 1;
ALTER TABLE engrams ADD COLUMN outline INTEGER NOT NULL DEFAULT 0 CHECK (outline IN (0, 1));
-- NULL while the outline has the fill's colour.
ALTER TABLE engrams ADD COLUMN outline_colour TEXT;
ALTER TABLE engrams ADD COLUMN outline_alpha REAL NOT NULL DEFAULT 1;

-- Until now a shape was drawn as its outline exactly when it was not filled.
UPDATE engrams SET outline = 1 - fill;

-- Until now the alpha was the last two digits of the one colour, #RRGGBBAA.
UPDATE engrams SET fill_alpha =
    ((instr('0123456789ABCDEF', upper(substr(colour, 8, 1))) - 1) * 16
     + instr('0123456789ABCDEF', upper(substr(colour, 9, 1))) - 1) / 255.0
WHERE colour IS NOT NULL;
UPDATE engrams SET outline_alpha = fill_alpha, colour = substr(colour, 1, 7) || 'FF' WHERE colour IS NOT NULL;

-- One folded section of a node. A section that is not here is open.
CREATE TABLE folded_sections (
    item_id TEXT    NOT NULL,
    node    INTEGER NOT NULL,
    section TEXT    NOT NULL,
    PRIMARY KEY (item_id, node, section),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;
