-- What a Glia's gradient is stretched over (Refactor 17d, D103): 'shape', each drawing by itself as on every Glia made
-- before, or 'vizlet', the whole Vizlet, where it stays.

ALTER TABLE glias ADD COLUMN gradient_over TEXT NOT NULL DEFAULT 'shape';
