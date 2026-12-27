-- Kinesis effects, second set (Refactor 12, D69): Slide in and the side it comes from, Shake and Scroll long lines, with
-- the mockup's values. Each is turned on by its In Synapse switch (kinesis_in_synapse), and Leave the same way is only
-- that switch. No Kinesis has them on yet.

ALTER TABLE kineses ADD COLUMN slide_in REAL NOT NULL DEFAULT 0.5;
-- 'left', 'right', 'top' or 'bottom'.
ALTER TABLE kineses ADD COLUMN slide_from TEXT NOT NULL DEFAULT 'left';
ALTER TABLE kineses ADD COLUMN shake REAL NOT NULL DEFAULT 2;
ALTER TABLE kineses ADD COLUMN scroll_long REAL NOT NULL DEFAULT 60;
