-- The show/hide triggers of Vizlets and HoloFrames: states of plugins that show and hide them (Refactor slice 31e,
-- D113). `visibility` says how: 'visible_in' is shown while any of the states is on, 'hidden_in' is hidden then.

CREATE TABLE show_states (
    item_id  TEXT    NOT NULL REFERENCES items (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    plugin   TEXT    NOT NULL,
    state    TEXT    NOT NULL,
    PRIMARY KEY (item_id, plugin, state)
) STRICT;

-- It held only the names of game modes, and nothing ever set or read them.
DROP TABLE vizlet_modes;
UPDATE vizlets SET visibility = 'always';

ALTER TABLE holoframes ADD COLUMN visibility TEXT NOT NULL DEFAULT 'hidden_in'
    CHECK (visibility IN ('always', 'visible_in', 'hidden_in'));

-- The plugins in the HoloFrame Editor, and where the node of each is.
CREATE TABLE holoframe_plugins (
    item_id  TEXT    NOT NULL REFERENCES holoframes (item_id) ON DELETE CASCADE,
    plugin   TEXT    NOT NULL,
    position INTEGER NOT NULL,
    x        REAL    NOT NULL,
    y        REAL    NOT NULL,
    PRIMARY KEY (item_id, plugin)
) STRICT;
