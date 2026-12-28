-- Inner glow, edge fade, blur and the shadow's blur on the Glia (Refactor 18b, D70, D88), each off at 0. A Glia made before
-- has what a new one starts with, but for its shadow, which stays as sharp as it was.

ALTER TABLE glias ADD COLUMN edge_fade REAL NOT NULL DEFAULT 0;
ALTER TABLE glias ADD COLUMN inner_glow REAL NOT NULL DEFAULT 0;
ALTER TABLE glias ADD COLUMN inner_glow_colour TEXT NOT NULL DEFAULT '#FFFFFFFF';
ALTER TABLE glias ADD COLUMN inner_glow_size REAL NOT NULL DEFAULT 4;
ALTER TABLE glias ADD COLUMN shadow_blur REAL NOT NULL DEFAULT 0;
ALTER TABLE glias ADD COLUMN blur REAL NOT NULL DEFAULT 0;

-- Folded at the start, as every group of a new Glia.
INSERT OR IGNORE INTO folded_sections (item_id, node, section) SELECT item_id, node, 'inner_glow' FROM glias;
INSERT OR IGNORE INTO folded_sections (item_id, node, section) SELECT item_id, node, 'blur' FROM glias;
