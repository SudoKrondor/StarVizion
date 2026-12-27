-- The gradient goes from the Engram to the Glia (Refactor 17b, D70, D88): GRADIENT, off at an amount of 0. A Glia made
-- before has the one a new Glia starts with: red, amber, green and blue, left to right.

ALTER TABLE glias ADD COLUMN gradient_amount REAL NOT NULL DEFAULT 0;
ALTER TABLE glias ADD COLUMN gradient_kind TEXT NOT NULL DEFAULT 'linear';
-- Degrees: 0 is right, 90 down.
ALTER TABLE glias ADD COLUMN gradient_angle REAL NOT NULL DEFAULT 0;
ALTER TABLE glias ADD COLUMN gradient_start TEXT NOT NULL DEFAULT '#FF3B3BFF';
ALTER TABLE glias ADD COLUMN gradient_end TEXT NOT NULL DEFAULT '#3D9BFFFF';

-- The stops between the start and the end, in the order they were added.
CREATE TABLE glia_gradient_stops (
    item_id  TEXT    NOT NULL,
    node     INTEGER NOT NULL,
    position INTEGER NOT NULL,
    -- 0.0 is the start of the gradient, 1.0 its end.
    at       REAL    NOT NULL CHECK (at BETWEEN 0.01 AND 0.99),
    colour   TEXT    NOT NULL,
    PRIMARY KEY (item_id, node, position),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

INSERT INTO glia_gradient_stops SELECT item_id, node, 0, 0.3, '#FFB31AFF' FROM glias;
INSERT INTO glia_gradient_stops SELECT item_id, node, 1, 0.65, '#3DD68CFF' FROM glias;

-- An Engram has one colour: the first of its gradient, if it had one. The gradient itself is not kept (Alan, D88).
-- engrams.colour can still be NULL as far as SQLite knows, which cannot take that back, but nothing writes one any more.
UPDATE engrams SET colour = (
    SELECT colour FROM engram_gradient_stops AS stops
    WHERE stops.item_id = engrams.item_id AND stops.node = engrams.node ORDER BY position LIMIT 1
) WHERE colour IS NULL;
DROP TABLE engram_gradient_stops;
