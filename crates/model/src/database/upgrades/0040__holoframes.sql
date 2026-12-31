-- HoloFrames, which are items of the kind 'holoframe' in the section 'mine' (Refactor slice 31a, D113).

CREATE TABLE holoframes (
    item_id TEXT    PRIMARY KEY NOT NULL REFERENCES items (id) ON DELETE CASCADE,
    is_on   INTEGER NOT NULL DEFAULT 0 CHECK (is_on IN (0, 1))
) STRICT;

-- The Vizlets in each, in the order they were put in. Deleting a Vizlet takes it out.
CREATE TABLE holoframe_vizlets (
    item_id  TEXT    NOT NULL REFERENCES holoframes (item_id) ON DELETE CASCADE,
    vizlet   TEXT    NOT NULL REFERENCES items (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    PRIMARY KEY (item_id, vizlet)
) STRICT;

CREATE INDEX holoframe_vizlets_by_vizlet ON holoframe_vizlets (vizlet);

-- Whether the user turned the Vizlet on, and not a HoloFrame. Until now only the user could.
ALTER TABLE shown_vizlets ADD COLUMN by_user INTEGER NOT NULL DEFAULT 1 CHECK (by_user IN (0, 1));
