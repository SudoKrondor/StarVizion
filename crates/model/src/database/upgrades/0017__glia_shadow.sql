-- The Glia's drop shadow (Refactor 15b, D70): DROP SHADOW, turned on by the switch of its alpha (glia_in_synapse
-- 'ShadowAlpha'); its offsets and colour wait for that switch. A Glia made before has it off, with the values a new one
-- starts with (D55's): 2 right, 2 down, black, alpha 0.6.

ALTER TABLE glias ADD COLUMN shadow_alpha REAL NOT NULL DEFAULT 0.6;
ALTER TABLE glias ADD COLUMN shadow_x REAL NOT NULL DEFAULT 2;
ALTER TABLE glias ADD COLUMN shadow_y REAL NOT NULL DEFAULT 2;
ALTER TABLE glias ADD COLUMN shadow_colour TEXT NOT NULL DEFAULT '#000000FF';

-- The drop shadow leaves the Engram. It is not carried over to a Glia (Krondor, 2026-12-26: Vizlets so far are test
-- data).
ALTER TABLE engrams DROP COLUMN shadow_x;
ALTER TABLE engrams DROP COLUMN shadow_y;
ALTER TABLE engrams DROP COLUMN shadow_colour;
