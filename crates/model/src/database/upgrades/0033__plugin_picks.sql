-- The kinds of event that do not start a trigger of a plugin's node, such as a Super Chat's cheapest tiers (Refactor 43b,
-- D104). A pick that is not here is on, so a node made before has them all on.

CREATE TABLE plugin_picks_off (
    item_id TEXT    NOT NULL,
    node    INTEGER NOT NULL,
    -- The item's id in the plugin's description: 'superchat.showing'.
    item    TEXT    NOT NULL,
    -- The pick's id there: '1'.
    pick    TEXT    NOT NULL,
    PRIMARY KEY (item_id, node, item, pick),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;
