-- Blend mode, tint, pulse and flicker on the Glia (Refactor 19, D70, D88). A Glia made before has what a new one starts
-- with: Normal, and the others off at 0.

ALTER TABLE glias ADD COLUMN blend_mode TEXT NOT NULL DEFAULT 'normal';
ALTER TABLE glias ADD COLUMN tint_amount REAL NOT NULL DEFAULT 0;
ALTER TABLE glias ADD COLUMN tint_colour TEXT NOT NULL DEFAULT '#FF7F6BFF';
ALTER TABLE glias ADD COLUMN pulse_amount REAL NOT NULL DEFAULT 0;
ALTER TABLE glias ADD COLUMN pulse_speed REAL NOT NULL DEFAULT 1;
ALTER TABLE glias ADD COLUMN flicker REAL NOT NULL DEFAULT 0;

-- Folded at the start, as every group of a new Glia.
INSERT OR IGNORE INTO folded_sections (item_id, node, section) SELECT item_id, node, 'tint' FROM glias;
INSERT OR IGNORE INTO folded_sections (item_id, node, section) SELECT item_id, node, 'pulse' FROM glias;
