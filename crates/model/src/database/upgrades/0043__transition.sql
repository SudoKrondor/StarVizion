-- How a Vizlet goes when it is hidden and comes back when it is shown again (Refactor 31d, D113). The Vizlets there
-- were before fade, as a new one does.

ALTER TABLE windows ADD COLUMN transition TEXT NOT NULL DEFAULT 'fade'
    CHECK (transition IN ('none', 'fade', 'left', 'right', 'top', 'bottom'));
ALTER TABLE windows ADD COLUMN transition_seconds REAL NOT NULL DEFAULT 0.3
    CHECK (transition_seconds BETWEEN 0.1 AND 5);
