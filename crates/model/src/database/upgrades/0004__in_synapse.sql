-- In Synapse switches and Synapse properties (Refactor 5, D66, D72): an Engram says which of its properties the
-- Synapses may change, and a Synapse no longer sends values to other Synapses.

-- One property whose In Synapse switch is on. A property that is not here is off.
CREATE TABLE engram_in_synapse (
    item_id  TEXT    NOT NULL,
    node     INTEGER NOT NULL,
    property TEXT    NOT NULL,
    PRIMARY KEY (item_id, node, property),
    FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
) STRICT;

-- What a new Engram has on.
INSERT INTO engram_in_synapse SELECT item_id, node, 'Colour' FROM engrams;
INSERT INTO engram_in_synapse SELECT item_id, node, 'Text' FROM engrams WHERE shape = 'text';

-- And every property in use on a Synapse the Engram reaches, straight or through other Synapses, so nothing
-- drawn changes. The other properties a formula could change until now have no switch.
INSERT OR IGNORE INTO engram_in_synapse
WITH RECURSIVE reached (item_id, engram, synapse) AS (
    SELECT wires.item_id, wires.from_node, wires.to_node
    FROM wires
    JOIN engrams ON engrams.item_id = wires.item_id AND engrams.node = wires.from_node
    JOIN synapses ON synapses.item_id = wires.item_id AND synapses.node = wires.to_node
    WHERE wires.from_port = 'fixed'
    UNION
    SELECT wires.item_id, reached.engram, wires.to_node
    FROM reached
    JOIN wires ON wires.item_id = reached.item_id AND wires.from_node = reached.synapse
    JOIN synapses ON synapses.item_id = wires.item_id AND synapses.node = wires.to_node
    WHERE wires.from_port = 'fixed'
),
used (item_id, synapse, property) AS (
    SELECT item_id, node, property FROM synapse_formulas
    UNION
    SELECT item_id, node, property FROM synapse_rows
)
SELECT reached.item_id, reached.engram, used.property
FROM reached
JOIN used ON used.item_id = reached.item_id AND used.synapse = reached.synapse
WHERE used.property = 'Fill'
   OR EXISTS (
       SELECT 1 FROM engram_settings
       WHERE engram_settings.item_id = reached.item_id AND engram_settings.node = reached.engram
         AND engram_settings.name = used.property
   );

-- The inputs another Synapse's output fed go, with their wires and rows, and the formula StarVizion made for the
-- row. A formula the user typed stays, and says which name it no longer finds.
CREATE TABLE fed_by_outputs AS
SELECT wires.item_id, wires.to_node AS node, wires.to_pin AS pin, synapse_inputs.name
FROM wires
JOIN synapses ON synapses.item_id = wires.item_id AND synapses.node = wires.from_node
JOIN synapse_inputs ON synapse_inputs.item_id = wires.item_id AND synapse_inputs.node = wires.to_node
    AND synapse_inputs.pin = wires.to_pin
WHERE wires.from_port = 'pin';

DELETE FROM synapse_formulas WHERE EXISTS (
    SELECT 1 FROM synapse_rows
    JOIN fed_by_outputs AS fed
        ON fed.item_id = synapse_rows.item_id AND fed.node = synapse_rows.node AND fed.pin = synapse_rows.pin
    WHERE synapse_rows.item_id = synapse_formulas.item_id AND synapse_rows.node = synapse_formulas.node
      AND synapse_rows.property = synapse_formulas.property
      AND synapse_formulas.formula IN (
          fed.name, '-' || fed.name, fed.name || ' > 0',
          '(' || fed.name || ' ? 1 : 0)', '-(' || fed.name || ' ? 1 : 0)'
      )
);
DELETE FROM synapse_rows WHERE (item_id, node, pin) IN (SELECT item_id, node, pin FROM fed_by_outputs);
DELETE FROM synapse_inputs WHERE (item_id, node, pin) IN (SELECT item_id, node, pin FROM fed_by_outputs);
DELETE FROM wires WHERE from_port = 'pin';
DROP TABLE fed_by_outputs;
DROP TABLE synapse_outputs;

-- "+ More" went: a row is there because its switch is on.
UPDATE nodes SET rows_view = 'all' WHERE rows_view = 'usual';
