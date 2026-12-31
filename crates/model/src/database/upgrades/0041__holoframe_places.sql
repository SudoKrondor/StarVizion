-- Where the nodes in the HoloFrame Editor are: a HoloFrame's own, and that of each Vizlet in it (Refactor
-- slice 31b, D113).

ALTER TABLE holoframes ADD COLUMN x REAL NOT NULL DEFAULT 0;
ALTER TABLE holoframes ADD COLUMN y REAL NOT NULL DEFAULT 0;
ALTER TABLE holoframe_vizlets ADD COLUMN x REAL NOT NULL DEFAULT 0;
ALTER TABLE holoframe_vizlets ADD COLUMN y REAL NOT NULL DEFAULT 0;
