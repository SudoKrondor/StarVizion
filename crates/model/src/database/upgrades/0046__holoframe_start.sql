-- A HoloFrame can be turned on whenever StarVizion starts (D120). None did until now.

ALTER TABLE holoframes ADD COLUMN open_at_start INTEGER NOT NULL DEFAULT 0 CHECK (open_at_start IN (0, 1));
