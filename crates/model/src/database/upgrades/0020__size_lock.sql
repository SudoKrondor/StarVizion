-- The lock between an Engram's Width and Height (Refactor 23f, D87). Every Engram there is stays unlocked.

ALTER TABLE engrams ADD COLUMN sizes_locked INTEGER NOT NULL DEFAULT 0 CHECK (sizes_locked IN (0, 1));
-- The proportion that is kept; both NULL while unlocked, or when a size was 0 as it was locked.
ALTER TABLE engrams ADD COLUMN locked_width REAL;
ALTER TABLE engrams ADD COLUMN locked_height REAL;
-- 'Width' or 'Height': the size that follows the other's formula.
ALTER TABLE engrams ADD COLUMN following_size TEXT;
