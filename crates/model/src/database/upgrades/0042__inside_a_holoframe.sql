-- A HoloFrame in the sections 'library' and 'template' has Vizlets of its own, which are items in the same section
-- (Refactor slice 31c, D113). They are deleted with it, and nothing lists them by themselves.

ALTER TABLE items ADD COLUMN inside TEXT REFERENCES items (id) ON DELETE CASCADE;
-- What such a Vizlet is called. Its `name` is its id, as two HoloFrames can each have a Vizlet with the same name.
ALTER TABLE items ADD COLUMN name_inside TEXT;

CREATE INDEX items_by_inside ON items (inside);
