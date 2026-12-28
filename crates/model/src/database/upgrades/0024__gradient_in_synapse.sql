-- The gradient in the Synapse (Refactor 17c, D88). Its one switch is 'Gradient' in glia_in_synapse, off on every Glia there
-- is. Each stop between the ends gets a number, from 1, that its name in formulas has (GradientStop2Place) and that stays
-- when another stop is added or removed.

ALTER TABLE glia_gradient_stops ADD COLUMN number INTEGER NOT NULL DEFAULT 0;
UPDATE glia_gradient_stops SET number = position + 1;
CREATE UNIQUE INDEX gradient_stop_numbers ON glia_gradient_stops (item_id, node, number);

-- The rows of a gradient are one group on a Synapse, folded at the start as on a new one.
INSERT OR IGNORE INTO folded_sections (item_id, node, section) SELECT item_id, node, 'gradient' FROM synapses;
