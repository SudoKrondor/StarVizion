-- One Plugin node per plugin (Refactor 13a, D71, D83): the plugin describes its items, and the node has them as rows
-- with In Synapse switches. It takes the place of a node for each YouTube field. Those nodes go, with their wires:
-- every Vizlet so far is test data (Krondor, 2026-12-26). A wire into a Synapse from a plugin has the port 'plugin'.

DELETE FROM nodes WHERE kind = 'source_field';
DROP TABLE source_fields;

-- The node's name is the plugin's name when it was saved, for when the plugin is not installed.
CREATE TABLE plugin_nodes (
    item_id TEXT    NOT NULL,
    node    INTEGER NOT NULL,
    -- The plugin's id, which never changes: 'youtube'.
    plugin  TEXT    NOT NULL,
    PRIMARY KEY (item_id, node),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

-- One item whose In Synapse switch is on, or that has a number the user set. An item that is not here is off, with
-- its plugin's first number.
CREATE TABLE plugin_node_items (
    item_id    TEXT    NOT NULL,
    node       INTEGER NOT NULL,
    item       TEXT    NOT NULL,
    in_synapse INTEGER NOT NULL CHECK (in_synapse IN (0, 1)),
    -- NULL: the plugin's first number.
    number     INTEGER CHECK (number > 0),
    PRIMARY KEY (item_id, node, item),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

-- One folded group of the plugin's. A group that is not here is open.
CREATE TABLE folded_plugin_groups (
    item_id      TEXT    NOT NULL,
    node         INTEGER NOT NULL,
    plugin_group TEXT    NOT NULL,
    PRIMARY KEY (item_id, node, plugin_group),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;
