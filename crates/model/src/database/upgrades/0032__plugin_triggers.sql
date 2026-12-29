-- The items of a plugin's node with a piece of their own, which goes wherever a button goes (Refactor 43a, D104). A wire
-- from one has the port 'trigger', with the item's position here as its pin. A node made before gets them once its
-- Vizlet is open and the plugin is there.

CREATE TABLE plugin_triggers (
    item_id  TEXT    NOT NULL,
    node     INTEGER NOT NULL,
    -- From 0, without gaps. It never changes.
    position INTEGER NOT NULL CHECK (position >= 0),
    -- The item's id in the plugin's description: 'superchat.showing'.
    item     TEXT    NOT NULL,
    PRIMARY KEY (item_id, node, position),
    UNIQUE (item_id, node, item),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;
