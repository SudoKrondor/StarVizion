-- A thin line around the window's edge (Refactor 26c, D90). Off for the Vizlets there were before.

ALTER TABLE windows ADD COLUMN outline INTEGER NOT NULL DEFAULT 0 CHECK (outline IN (0, 1));
