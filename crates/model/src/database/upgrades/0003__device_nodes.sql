-- A device is one node, with its Signals as pull-offs (Refactor 3a, D64). It takes the place of the node for
-- each Signal. Those nodes go, with their wires: nothing made before the first release is kept (D77).

DELETE FROM nodes WHERE kind = 'signal';
DROP TABLE signals;

-- The user's name for the device is the node's name. A wire from it has the port 'axis' or 'button', and the
-- Signal's number as its pin.
CREATE TABLE device_nodes (
    item_id     TEXT    NOT NULL,
    node        INTEGER NOT NULL,
    vendor_id   INTEGER NOT NULL,
    product_id  INTEGER NOT NULL,
    serial      TEXT,
    -- Tells two alike devices without a serial apart.
    path        TEXT    NOT NULL,
    model       TEXT    NOT NULL,
    axes        INTEGER NOT NULL,
    buttons     INTEGER NOT NULL,
    in_use_only INTEGER NOT NULL CHECK (in_use_only IN (0, 1)),
    PRIMARY KEY (item_id, node),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

-- The names of the Signals in use, for someone who does not have the device.
CREATE TABLE device_node_signals (
    item_id TEXT    NOT NULL,
    node    INTEGER NOT NULL,
    kind    TEXT    NOT NULL,
    number  INTEGER NOT NULL,
    name    TEXT    NOT NULL,
    PRIMARY KEY (item_id, node, kind, number),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

-- One open group of eight buttons; group 0 is buttons 1 to 8. A group that is not here is folded.
CREATE TABLE open_button_groups (
    item_id      TEXT    NOT NULL,
    node         INTEGER NOT NULL,
    button_group INTEGER NOT NULL,
    PRIMARY KEY (item_id, node, button_group),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

-- From now on every device seen is here, not only those with a name.
ALTER TABLE devices ADD COLUMN model TEXT NOT NULL DEFAULT '';
-- NULL while StarVizion guesses it.
ALTER TABLE devices ADD COLUMN icon TEXT;
