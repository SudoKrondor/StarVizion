-- A Synapse has a size and a place of its own (Refactor slice 47, D108). Every one there is stays as large as its
-- Vizlet, in the middle of it.

-- In fit, 1 is the Vizlet's width or height; for x and y, half of it.
ALTER TABLE synapses ADD COLUMN width REAL NOT NULL DEFAULT 1;
ALTER TABLE synapses ADD COLUMN width_units TEXT NOT NULL DEFAULT 'fit';
ALTER TABLE synapses ADD COLUMN height REAL NOT NULL DEFAULT 1;
ALTER TABLE synapses ADD COLUMN height_units TEXT NOT NULL DEFAULT 'fit';
ALTER TABLE synapses ADD COLUMN x REAL NOT NULL DEFAULT 0;
ALTER TABLE synapses ADD COLUMN x_units TEXT NOT NULL DEFAULT 'fit';
ALTER TABLE synapses ADD COLUMN y REAL NOT NULL DEFAULT 0;
ALTER TABLE synapses ADD COLUMN y_units TEXT NOT NULL DEFAULT 'fit';
-- Which point of it x and y place: -1 is its left or top edge, 0 its middle, 1 its right or bottom edge.
ALTER TABLE synapses ADD COLUMN anchor_x INTEGER NOT NULL DEFAULT 0 CHECK (anchor_x IN (-1, 0, 1));
ALTER TABLE synapses ADD COLUMN anchor_y INTEGER NOT NULL DEFAULT 0 CHECK (anchor_y IN (-1, 0, 1));

-- Its section on the node starts folded, as on a new one.
INSERT OR IGNORE INTO folded_sections (item_id, node, section) SELECT item_id, node, 'area' FROM synapses;
