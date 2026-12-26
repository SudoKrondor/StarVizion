-- Kinesis (Refactor 9, D69): a node of its own places, turns and resizes the drawings of the Synapses it is plugged
-- into. The Synapse's X, Y and Rotation, its Fit or Pixels and the Engram's two anchors move there. A wire into a
-- Synapse from its Kinesis has the port 'kinesis'.

CREATE TABLE kineses (
    item_id    TEXT    NOT NULL,
    node       INTEGER NOT NULL,
    x_units    TEXT    NOT NULL,
    y_units    TEXT    NOT NULL,
    position_x REAL    NOT NULL,
    position_y REAL    NOT NULL,
    rotation   REAL    NOT NULL,
    scale_x    REAL    NOT NULL,
    scale_y    REAL    NOT NULL,
    -- -1 to 1 is the drawing's own box, and it may lie outside.
    pivot_x    REAL    NOT NULL,
    pivot_y    REAL    NOT NULL,
    PRIMARY KEY (item_id, node),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

-- One property whose In Synapse switch is on. A property that is not here is off.
CREATE TABLE kinesis_in_synapse (
    item_id  TEXT    NOT NULL,
    node     INTEGER NOT NULL,
    property TEXT    NOT NULL,
    PRIMARY KEY (item_id, node, property),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

-- The size anchor of the topmost Engram straight on a Synapse that had one off its centre: that end of the drawing
-- stayed where it was as it grew, which is what the pivot does now.
CREATE TABLE old_anchors AS
SELECT item_id, synapse, anchor_x, anchor_y FROM (
    SELECT wires.item_id, wires.to_node AS synapse, engrams.anchor_x, engrams.anchor_y,
           row_number() OVER (PARTITION BY wires.item_id, wires.to_node ORDER BY objects.position) AS place
    FROM wires
    JOIN engrams ON engrams.item_id = wires.item_id AND engrams.node = wires.from_node
    JOIN synapse_objects AS objects
        ON objects.item_id = wires.item_id AND objects.node = wires.to_node AND objects.pin = wires.to_pin
    WHERE wires.to_port = 'pin' AND (engrams.anchor_x <> 0 OR engrams.anchor_y <> 0)
) WHERE place = 1;

-- Every Synapse that placed or turned something gets a Kinesis that does it now.
CREATE TABLE new_kineses AS
SELECT nodes.item_id, nodes.number AS synapse,
       row_number() OVER (PARTITION BY nodes.item_id ORDER BY nodes.number) AS place,
       vizlets.next_node - 1 + row_number() OVER (PARTITION BY nodes.item_id ORDER BY nodes.number) AS node
FROM nodes
JOIN vizlets ON vizlets.item_id = nodes.item_id
JOIN synapses ON synapses.item_id = nodes.item_id AND synapses.node = nodes.number
WHERE synapses.x_units <> 'fit' OR synapses.y_units <> 'fit'
   OR EXISTS (
       SELECT 1 FROM synapse_formulas AS formulas
       WHERE formulas.item_id = nodes.item_id AND formulas.node = nodes.number
         AND (formulas.property IN ('X', 'Y', 'Rotation') OR instr(formulas.formula, 'engram.X') > 0
              OR instr(formulas.formula, 'engram.Y') > 0 OR instr(formulas.formula, 'engram.Rotation') > 0)
   )
   OR EXISTS (
       SELECT 1 FROM synapse_rows AS on_rows
       WHERE on_rows.item_id = nodes.item_id AND on_rows.node = nodes.number
         AND on_rows.property IN ('X', 'Y', 'Rotation')
   )
   OR EXISTS (
       SELECT 1 FROM old_anchors
       WHERE old_anchors.item_id = nodes.item_id AND old_anchors.synapse = nodes.number
   );

-- Left of the Synapse and below, where there is most often room. Its id is a random (v4) UUID, as for any part.
INSERT INTO nodes (item_id, number, kind, part_id, name, x, y, rows_view, cortex)
SELECT new.item_id, new.node, 'kinesis',
       lower(hex(randomblob(4)) || '-' || hex(randomblob(2)) || '-4' || substr(hex(randomblob(2)), 2) || '-'
             || substr('89AB', 1 + (random() & 3), 1) || substr(hex(randomblob(2)), 2) || '-' || hex(randomblob(6))),
       CASE new.place WHEN 1 THEN 'New Kinesis' ELSE 'New Kinesis ' || new.place END,
       nodes.x - 300, nodes.y + 300, 'all', nodes.cortex
FROM new_kineses AS new
JOIN nodes ON nodes.item_id = new.item_id AND nodes.number = new.synapse;

INSERT INTO kineses
SELECT new.item_id, new.node, synapses.x_units, synapses.y_units, 0, 0, 0, 1, 1,
       coalesce(old_anchors.anchor_x, 0), coalesce(old_anchors.anchor_y, 0)
FROM new_kineses AS new
JOIN synapses ON synapses.item_id = new.item_id AND synapses.node = new.synapse
LEFT JOIN old_anchors ON old_anchors.item_id = new.item_id AND old_anchors.synapse = new.synapse;

INSERT INTO kinesis_in_synapse SELECT item_id, node, 'PositionX' FROM new_kineses;
INSERT INTO kinesis_in_synapse SELECT item_id, node, 'PositionY' FROM new_kineses;
INSERT INTO kinesis_in_synapse
SELECT new.item_id, new.node, 'Rotation' FROM new_kineses AS new
WHERE EXISTS (
    SELECT 1 FROM synapse_formulas AS formulas
    WHERE formulas.item_id = new.item_id AND formulas.node = new.synapse AND formulas.property = 'Rotation'
) OR EXISTS (
    SELECT 1 FROM synapse_rows AS on_rows
    WHERE on_rows.item_id = new.item_id AND on_rows.node = new.synapse AND on_rows.property = 'Rotation'
);

INSERT INTO wires (item_id, position, from_node, from_port, to_node, to_port)
SELECT new.item_id,
       (SELECT coalesce(max(position), -1) FROM wires WHERE wires.item_id = new.item_id) + new.place,
       new.node, 'fixed', new.synapse, 'kinesis'
FROM new_kineses AS new;

UPDATE vizlets SET next_node = next_node
    + (SELECT count(*) FROM new_kineses WHERE new_kineses.item_id = vizlets.item_id);

UPDATE synapse_formulas SET property = 'Position' || property WHERE property IN ('X', 'Y');
UPDATE synapse_rows SET property = 'Position' || property WHERE property IN ('X', 'Y');
UPDATE synapse_formulas SET formula = replace(replace(replace(formula,
    'engram.X', 'kinesis.PositionX'), 'engram.Y', 'kinesis.PositionY'), 'engram.Rotation', 'kinesis.Rotation');

DROP TABLE new_kineses;
DROP TABLE old_anchors;
ALTER TABLE synapses DROP COLUMN x_units;
ALTER TABLE synapses DROP COLUMN y_units;
ALTER TABLE engrams DROP COLUMN anchor_x;
ALTER TABLE engrams DROP COLUMN anchor_y;
ALTER TABLE engrams DROP COLUMN pivot_x;
ALTER TABLE engrams DROP COLUMN pivot_y;
