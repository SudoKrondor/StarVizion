-- Glow is called Outer glow, and the amounts of both glows end at 1, which is as strong as 4 was (Refactor 18d, D89). They are
-- not converted: a glow made before is stronger, and one above 1 is at 1. A formula that names glia.Glow is an error.

ALTER TABLE glias RENAME COLUMN glow TO outer_glow;
ALTER TABLE glias RENAME COLUMN glow_colour TO outer_glow_colour;
ALTER TABLE glias RENAME COLUMN glow_size TO outer_glow_size;
UPDATE glias SET outer_glow = min(outer_glow, 1), inner_glow = min(inner_glow, 1);
DELETE FROM glia_in_synapse WHERE property IN ('Glow', 'GlowColour', 'GlowSize');

-- Edge fade has a group of its own, folded at the start, as every group of a new Glia.
UPDATE folded_sections SET section = 'outer_glow' WHERE section = 'glow';
INSERT OR IGNORE INTO folded_sections (item_id, node, section) SELECT item_id, node, 'edge_fade' FROM glias;
