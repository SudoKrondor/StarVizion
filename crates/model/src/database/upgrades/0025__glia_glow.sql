-- The glow goes to the Glia (Refactor 18a, D70, D88): GLOW, off at an amount of 0. A Glia made before has the one a new
-- Glia starts with. glow_colour is NULL while the glow has the colour of what is drawn.

ALTER TABLE glias ADD COLUMN glow REAL NOT NULL DEFAULT 0;
ALTER TABLE glias ADD COLUMN glow_colour TEXT;
ALTER TABLE glias ADD COLUMN glow_size REAL NOT NULL DEFAULT 8;

-- Folded at the start, as every group of a new Glia.
INSERT OR IGNORE INTO folded_sections (item_id, node, section) SELECT item_id, node, 'glow' FROM glias;

-- Glow, edge fade and edge line leave the Engram, which never drew them, and are not carried over (Vizlets so far are test
-- data). Edge fade comes back on the Glia; edge line does not (Alan, D67). A Synapse's Glow formula stays, as a row for a
-- property nothing has until a Glia with Glow on is plugged in.
ALTER TABLE engrams DROP COLUMN glow;
ALTER TABLE engrams DROP COLUMN glow_colour;
ALTER TABLE engrams DROP COLUMN edge_fade;
ALTER TABLE engrams DROP COLUMN edge_line;
ALTER TABLE engrams DROP COLUMN edge_colour;
