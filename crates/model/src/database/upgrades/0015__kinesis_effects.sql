-- Kinesis effects, first set (Refactor 11, D69): Typewriter, Fade in and Wave are on the Kinesis, each turned on by its
-- In Synapse switch (kinesis_in_synapse). A new Kinesis has the mockup's values with every effect off.

ALTER TABLE kineses ADD COLUMN typewriter REAL NOT NULL DEFAULT 20;
ALTER TABLE kineses ADD COLUMN fade_in REAL NOT NULL DEFAULT 0.5;
ALTER TABLE kineses ADD COLUMN wave REAL NOT NULL DEFAULT 4;
ALTER TABLE kineses ADD COLUMN wave_speed REAL NOT NULL DEFAULT 1;

-- The typewriter leaves the Text shapes. It is not carried over to a Kinesis (Krondor, 2026-12-26: Vizlets so far are
-- test data); its two settings go, so the Texts saved with them still load.
DELETE FROM engram_settings WHERE name IN ('TypeWriter', 'TypeWriterSpeed');
DELETE FROM engram_in_synapse WHERE property IN ('TypeWriter', 'TypeWriterSpeed');
