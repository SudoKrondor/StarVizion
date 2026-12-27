-- A Path's stretches can be bent, and breaks part it into several lines (Refactor 23d, D76). A Line's points have neither.

-- How far the middle of the stretch into this point is moved, 0 for straight.
ALTER TABLE engram_points ADD COLUMN bend REAL NOT NULL DEFAULT 0;
-- 1 for a point that starts a part of its own.
ALTER TABLE engram_points ADD COLUMN after_break INTEGER NOT NULL DEFAULT 0;
