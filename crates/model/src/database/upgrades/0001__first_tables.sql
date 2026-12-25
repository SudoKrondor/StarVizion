-- The first tables (Refactor slice 3, D77). docs/build-plan/refactor.md, The database, says what each is for.
--
-- What only one kind of node has is in a table of its own, in columns, so a later script can change it with plain SQL.
-- Every table of a node hangs on `nodes`, and every table of an item on `items`: deleting either deletes the rest.
-- Colours are "#RRGGBBAA". `position` is a place in a list; 0 is the top or the first.

CREATE TABLE about (
    one         INTEGER PRIMARY KEY CHECK (one = 1),
    app_version TEXT    NOT NULL,
    layout      INTEGER NOT NULL
) STRICT;

CREATE TABLE items (
    id         TEXT PRIMARY KEY,
    section    TEXT NOT NULL CHECK (section IN ('mine', 'library', 'template')),
    kind       TEXT NOT NULL,
    name       TEXT NOT NULL,
    created_at TEXT NOT NULL,
    changed_at TEXT NOT NULL,
    UNIQUE (section, kind, name)
) STRICT;

CREATE TABLE vizlets (
    item_id    TEXT PRIMARY KEY REFERENCES items (id) ON DELETE CASCADE,
    author     TEXT    NOT NULL,
    visibility TEXT    NOT NULL CHECK (visibility IN ('always', 'visible_in', 'hidden_in')),
    -- Where the Vizlet node itself sits in the graph.
    node_x     REAL    NOT NULL,
    node_y     REAL    NOT NULL,
    next_node  INTEGER NOT NULL
) STRICT;

CREATE TABLE vizlet_tags (
    item_id  TEXT    NOT NULL REFERENCES items (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    tag      TEXT    NOT NULL,
    PRIMARY KEY (item_id, position)
) STRICT;

-- The game modes `vizlets.visibility` is about.
CREATE TABLE vizlet_modes (
    item_id  TEXT    NOT NULL REFERENCES items (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    mode     TEXT    NOT NULL,
    PRIMARY KEY (item_id, position)
) STRICT;

CREATE TABLE windows (
    item_id            TEXT PRIMARY KEY REFERENCES items (id) ON DELETE CASCADE,
    x                  REAL    NOT NULL,
    y                  REAL    NOT NULL,
    width              REAL    NOT NULL,
    height             REAL    NOT NULL,
    on_top             INTEGER NOT NULL CHECK (on_top IN (0, 1)),
    click_through      INTEGER NOT NULL CHECK (click_through IN (0, 1)),
    locked             INTEGER NOT NULL CHECK (locked IN (0, 1)),
    overlay            INTEGER NOT NULL CHECK (overlay IN (0, 1)),
    capture_window     INTEGER NOT NULL CHECK (capture_window IN (0, 1)),
    -- NULL is transparent.
    capture_background TEXT,
    open_at_start      INTEGER NOT NULL CHECK (open_at_start IN (0, 1))
) STRICT;

-- The Vizlets that are on, in the order they were switched on.
CREATE TABLE shown_vizlets (
    item_id  TEXT PRIMARY KEY REFERENCES items (id) ON DELETE CASCADE,
    position INTEGER NOT NULL
) STRICT;

-- The boxes around nodes, which the program still calls groups.
CREATE TABLE cortexes (
    item_id TEXT    NOT NULL REFERENCES items (id) ON DELETE CASCADE,
    number  INTEGER NOT NULL,
    name    TEXT    NOT NULL,
    is_open INTEGER NOT NULL CHECK (is_open IN (0, 1)),
    x       REAL    NOT NULL,
    y       REAL    NOT NULL,
    PRIMARY KEY (item_id, number)
) STRICT;

CREATE TABLE nodes (
    item_id   TEXT    NOT NULL REFERENCES items (id) ON DELETE CASCADE,
    number    INTEGER NOT NULL,
    kind      TEXT    NOT NULL,
    -- The Synapse's, Engram's or NeuroNode's own id. NULL for a Signal or a data source's field.
    part_id   TEXT UNIQUE,
    name      TEXT    NOT NULL,
    x         REAL    NOT NULL,
    y         REAL    NOT NULL,
    -- NULL until the node is resized.
    width     REAL,
    height    REAL,
    rows_view TEXT    NOT NULL,
    -- The NeuroNode's place in the Vizlet's list. NULL when it is not in it.
    layer     INTEGER,
    -- The number of the Cortex the node is in, if any.
    cortex    INTEGER,
    PRIMARY KEY (item_id, number)
) STRICT;

CREATE TABLE wires (
    item_id   TEXT    NOT NULL REFERENCES items (id) ON DELETE CASCADE,
    position  INTEGER NOT NULL,
    -- NULL: the Vizlet node itself.
    from_node INTEGER,
    from_port TEXT    NOT NULL,
    from_pin  INTEGER,
    to_node   INTEGER NOT NULL,
    to_port   TEXT    NOT NULL,
    to_pin    INTEGER,
    PRIMARY KEY (item_id, position),
    FOREIGN KEY (item_id, from_node) REFERENCES nodes (item_id, number) ON DELETE CASCADE,
    FOREIGN KEY (item_id, to_node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;
CREATE INDEX wires_from ON wires (item_id, from_node);
CREATE INDEX wires_to ON wires (item_id, to_node);

CREATE TABLE signals (
    item_id    TEXT    NOT NULL,
    node       INTEGER NOT NULL,
    vendor_id  INTEGER NOT NULL,
    product_id INTEGER NOT NULL,
    serial     TEXT,
    -- Tells two alike devices without a serial apart.
    path       TEXT    NOT NULL,
    kind       TEXT    NOT NULL,
    number     INTEGER NOT NULL,
    PRIMARY KEY (item_id, node),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

CREATE TABLE source_fields (
    item_id         TEXT    NOT NULL,
    node            INTEGER NOT NULL,
    source          TEXT    NOT NULL,
    field           TEXT    NOT NULL,
    showing_seconds INTEGER,
    history_lines   INTEGER,
    PRIMARY KEY (item_id, node),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

CREATE TABLE neuronodes (
    item_id TEXT    NOT NULL,
    node    INTEGER NOT NULL,
    shown   INTEGER NOT NULL CHECK (shown IN (0, 1)),
    PRIMARY KEY (item_id, node),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

CREATE TABLE synapses (
    item_id  TEXT    NOT NULL,
    node     INTEGER NOT NULL,
    x_units  TEXT    NOT NULL,
    y_units  TEXT    NOT NULL,
    next_pin INTEGER NOT NULL,
    PRIMARY KEY (item_id, node),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

CREATE TABLE synapse_inputs (
    item_id       TEXT    NOT NULL,
    node          INTEGER NOT NULL,
    position      INTEGER NOT NULL,
    pin           INTEGER NOT NULL,
    name          TEXT    NOT NULL,
    value_type    TEXT    NOT NULL,
    unwired_value TEXT    NOT NULL,
    PRIMARY KEY (item_id, node, position),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

-- The pins that take an Engram.
CREATE TABLE synapse_objects (
    item_id  TEXT    NOT NULL,
    node     INTEGER NOT NULL,
    position INTEGER NOT NULL,
    pin      INTEGER NOT NULL,
    PRIMARY KEY (item_id, node, position),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

-- The Script view's named values.
CREATE TABLE synapse_locals (
    item_id  TEXT    NOT NULL,
    node     INTEGER NOT NULL,
    position INTEGER NOT NULL,
    name     TEXT    NOT NULL,
    formula  TEXT    NOT NULL,
    PRIMARY KEY (item_id, node, position),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

CREATE TABLE synapse_outputs (
    item_id    TEXT    NOT NULL,
    node       INTEGER NOT NULL,
    position   INTEGER NOT NULL,
    pin        INTEGER NOT NULL,
    name       TEXT    NOT NULL,
    value_type TEXT    NOT NULL,
    formula    TEXT    NOT NULL,
    PRIMARY KEY (item_id, node, position),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

-- What the Synapse changes on its Engrams: a formula for each property it drives, such as X or Width.
CREATE TABLE synapse_formulas (
    item_id  TEXT    NOT NULL,
    node     INTEGER NOT NULL,
    position INTEGER NOT NULL,
    property TEXT    NOT NULL,
    formula  TEXT    NOT NULL,
    PRIMARY KEY (item_id, node, property),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

-- The property rows with a Signal or a value plugged onto them.
CREATE TABLE synapse_rows (
    item_id  TEXT    NOT NULL,
    node     INTEGER NOT NULL,
    position INTEGER NOT NULL,
    property TEXT    NOT NULL,
    pin      INTEGER NOT NULL,
    inverted INTEGER NOT NULL CHECK (inverted IN (0, 1)),
    PRIMARY KEY (item_id, node, position),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

CREATE TABLE engrams (
    item_id           TEXT    NOT NULL,
    node              INTEGER NOT NULL,
    shape             TEXT    NOT NULL,
    preset            TEXT    NOT NULL,
    anchor_x          REAL    NOT NULL,
    anchor_y          REAL    NOT NULL,
    -- Both NULL while the rotation pivot follows the size anchor.
    pivot_x           REAL,
    pivot_y           REAL,
    fill              INTEGER NOT NULL CHECK (fill IN (0, 1)),
    outline_thickness REAL    NOT NULL,
    -- NULL when the colour is a gradient, in engram_gradient_stops.
    colour            TEXT,
    opacity           REAL    NOT NULL,
    shown             INTEGER NOT NULL CHECK (shown IN (0, 1)),
    glow              REAL    NOT NULL,
    glow_colour       TEXT    NOT NULL,
    edge_fade         REAL    NOT NULL,
    edge_line         REAL    NOT NULL,
    edge_colour       TEXT    NOT NULL,
    -- All three NULL without a shadow.
    shadow_x          REAL,
    shadow_y          REAL,
    shadow_colour     TEXT,
    -- A Line only.
    end_caps          TEXT,
    -- A Text only. A NULL font is the bundled one.
    text              TEXT,
    font              TEXT,
    alignment         TEXT,
    grows             TEXT,
    PRIMARY KEY (item_id, node),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

-- The shape's own settings, such as Width: a number, or on/off.
CREATE TABLE engram_settings (
    item_id TEXT    NOT NULL,
    node    INTEGER NOT NULL,
    name    TEXT    NOT NULL,
    number  REAL,
    is_on   INTEGER CHECK (is_on IN (0, 1)),
    PRIMARY KEY (item_id, node, name),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE,
    CHECK ((number IS NULL) <> (is_on IS NULL))
) STRICT;

-- A Line's two points, or a Path's.
CREATE TABLE engram_points (
    item_id  TEXT    NOT NULL,
    node     INTEGER NOT NULL,
    position INTEGER NOT NULL,
    x        REAL    NOT NULL,
    y        REAL    NOT NULL,
    PRIMARY KEY (item_id, node, position),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

CREATE TABLE engram_gradient_stops (
    item_id  TEXT    NOT NULL,
    node     INTEGER NOT NULL,
    position INTEGER NOT NULL,
    -- 0.0 is the left of the shape, 1.0 the right.
    at       REAL    NOT NULL,
    colour   TEXT    NOT NULL,
    PRIMARY KEY (item_id, node, position),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

-- The devices the user has named something on.
CREATE TABLE devices (
    id         INTEGER PRIMARY KEY,
    vendor_id  INTEGER NOT NULL,
    product_id INTEGER NOT NULL,
    serial     TEXT,
    path       TEXT    NOT NULL,
    name       TEXT    NOT NULL
) STRICT;

-- Two devices can each have a Signal with the same name (D64), so `name` is not UNIQUE.
CREATE TABLE signal_names (
    device_id INTEGER NOT NULL REFERENCES devices (id) ON DELETE CASCADE,
    kind      TEXT    NOT NULL,
    number    INTEGER NOT NULL,
    name      TEXT    NOT NULL,
    PRIMARY KEY (device_id, kind, number)
) STRICT;
