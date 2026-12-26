-- Another device in the place of the one a Vizlet was made with (Refactor 3b, D65). A wire of an old Signal has
-- the port 'old_signal' and the Signal's id as its pin, and never changes. Which Signal does its job now is here,
-- once for every node of the device in the Vizlet.

-- One device that was there before, the first one at position 0.
CREATE TABLE replaced_devices (
    item_id     TEXT    NOT NULL REFERENCES items (id) ON DELETE CASCADE,
    replacement INTEGER NOT NULL,
    position    INTEGER NOT NULL,
    vendor_id   INTEGER NOT NULL,
    product_id  INTEGER NOT NULL,
    serial      TEXT,
    path        TEXT    NOT NULL,
    model       TEXT    NOT NULL,
    name        TEXT    NOT NULL,
    axes        INTEGER NOT NULL,
    buttons     INTEGER NOT NULL,
    PRIMARY KEY (item_id, replacement, position)
) STRICT;

-- One of its Signals that had a wire, as it was numbered and named.
CREATE TABLE replaced_signals (
    item_id     TEXT    NOT NULL,
    replacement INTEGER NOT NULL,
    position    INTEGER NOT NULL,
    signal      INTEGER NOT NULL,
    kind        TEXT    NOT NULL,
    number      INTEGER NOT NULL,
    name        TEXT    NOT NULL,
    -- The number of the Signal that does its job on the device there now; NULL while it is to match.
    now         INTEGER,
    PRIMARY KEY (item_id, replacement, signal),
    FOREIGN KEY (item_id, replacement, position)
        REFERENCES replaced_devices (item_id, replacement, position) ON DELETE CASCADE
) STRICT;

-- The replacement a device's node belongs to; NULL for the device the Vizlet was made with.
ALTER TABLE device_nodes ADD COLUMN replacement INTEGER;
