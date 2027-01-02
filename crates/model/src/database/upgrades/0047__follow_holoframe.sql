-- A Vizlet follows the HoloFrames it is in, or is on by its own buttons (D125). Every one that was in a HoloFrame until
-- now follows it, also in the Library and the templates.

ALTER TABLE holoframe_vizlets ADD COLUMN follows INTEGER NOT NULL DEFAULT 1 CHECK (follows IN (0, 1));

-- Who turned a Vizlet on does not count any more.
ALTER TABLE shown_vizlets DROP COLUMN by_user;
