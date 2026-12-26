-- Glia (Refactor 15a, D70): a node of its own gives the drawings of the Synapses it is plugged into their effects, each
-- turned on by its In Synapse switch (glia_in_synapse). Opacity is the first. A wire into a Synapse from its Glia has
-- the port 'glia'.

CREATE TABLE glias (
    item_id TEXT    NOT NULL,
    node    INTEGER NOT NULL,
    -- 0 see-through to 1 solid, while its switch is on.
    opacity REAL    NOT NULL,
    PRIMARY KEY (item_id, node),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

-- One property whose In Synapse switch is on. A property that is not here is off.
CREATE TABLE glia_in_synapse (
    item_id  TEXT    NOT NULL,
    node     INTEGER NOT NULL,
    property TEXT    NOT NULL,
    PRIMARY KEY (item_id, node, property),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

-- Opacity leaves the Engram. It is not carried over to a Glia (Krondor, 2026-12-26: Vizlets so far are test data). A
-- Synapse's Opacity formula stays, as a row for a property nothing has until a Glia with Opacity on is plugged in.
ALTER TABLE engrams DROP COLUMN opacity;
