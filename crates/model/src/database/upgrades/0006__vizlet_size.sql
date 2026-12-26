-- Vizlet Width and Height in every Synapse (Refactor 6, D66, D67): formulas read VizletWidth and VizletHeight
-- without a wire, an Engram's numbers can be formulas, and every Signal of a Synapse is on one of its rows.

-- NULL for a plain number. `number` is then what it last gave.
ALTER TABLE engram_settings ADD COLUMN formula TEXT CHECK (formula IS NULL OR number IS NOT NULL);

-- An input fed by the Vizlet's size. StarVizion named them itself: each row of a Synapse had one of its own, called
-- VizletWidth_2, _3 and on after the first. Its formulas now read the one name, and the input goes with its place
-- on a row and its wire. So does an input left without its wire that has a name formulas now keep for the size.
CREATE TABLE fed_by_size (
    item_id TEXT    NOT NULL,
    node    INTEGER NOT NULL,
    pin     INTEGER NOT NULL,
    name    TEXT    NOT NULL,
    size    TEXT    NOT NULL
) STRICT;
CREATE TRIGGER read_the_size AFTER INSERT ON fed_by_size
BEGIN
    UPDATE synapse_formulas SET formula = replace(formula, NEW.name, NEW.size)
    WHERE item_id = NEW.item_id AND node = NEW.node;
    UPDATE synapse_locals SET formula = replace(formula, NEW.name, NEW.size)
    WHERE item_id = NEW.item_id AND node = NEW.node;
    DELETE FROM synapse_rows WHERE item_id = NEW.item_id AND node = NEW.node AND pin = NEW.pin;
    DELETE FROM synapse_inputs WHERE item_id = NEW.item_id AND node = NEW.node AND pin = NEW.pin;
END;
-- The longest names first, so VizletWidth_1 is never taken for the start of VizletWidth_10.
INSERT INTO fed_by_size
SELECT synapse_inputs.item_id, synapse_inputs.node, synapse_inputs.pin, synapse_inputs.name,
       iif(synapse_inputs.name GLOB 'VizletWidth*', 'VizletWidth', 'VizletHeight')
FROM synapse_inputs
LEFT JOIN wires ON wires.item_id = synapse_inputs.item_id AND wires.to_node = synapse_inputs.node
    AND wires.to_port = 'pin' AND wires.to_pin = synapse_inputs.pin
WHERE (wires.from_port = 'vizlet_width' AND synapse_inputs.name GLOB 'VizletWidth*')
   OR (wires.from_port = 'vizlet_height' AND synapse_inputs.name GLOB 'VizletHeight*')
   OR (wires.from_port IS NULL AND synapse_inputs.name IN ('VizletWidth', 'VizletHeight'))
ORDER BY length(synapse_inputs.name) DESC;
DROP TABLE fed_by_size;
DELETE FROM wires WHERE from_port IN ('vizlet_width', 'vizlet_height');

-- An input on no row ("Other inputs") goes onto the first row whose formula reads it, by itself or through
-- Variables. One no row reads goes, with its wire.
CREATE TABLE on_no_row AS
SELECT item_id, node, pin, name FROM synapse_inputs
WHERE NOT EXISTS (
    SELECT 1 FROM synapse_rows
    WHERE synapse_rows.item_id = synapse_inputs.item_id AND synapse_rows.node = synapse_inputs.node
      AND synapse_rows.pin = synapse_inputs.pin
);
CREATE TABLE new_places AS
WITH RECURSIVE read_as (item_id, node, pin, name) AS (
    SELECT item_id, node, pin, name FROM on_no_row
    UNION
    SELECT read_as.item_id, read_as.node, read_as.pin, synapse_locals.name
    FROM read_as
    JOIN synapse_locals ON synapse_locals.item_id = read_as.item_id AND synapse_locals.node = read_as.node
    WHERE ' ' || synapse_locals.formula || ' ' GLOB '*[^A-Za-z0-9_.]' || read_as.name || '[^A-Za-z0-9_]*'
)
SELECT read_as.item_id, read_as.node, read_as.pin, min(synapse_formulas.position) AS formula_position
FROM read_as
JOIN synapse_formulas ON synapse_formulas.item_id = read_as.item_id AND synapse_formulas.node = read_as.node
WHERE ' ' || synapse_formulas.formula || ' ' GLOB '*[^A-Za-z0-9_.]' || read_as.name || '[^A-Za-z0-9_]*'
GROUP BY read_as.item_id, read_as.node, read_as.pin;

-- After the Signals already on the rows, so none of those stops being its row's first.
INSERT INTO synapse_rows (item_id, node, position, property, pin, inverted)
SELECT new_places.item_id, new_places.node,
       (SELECT coalesce(max(position), -1) FROM synapse_rows AS there
        WHERE there.item_id = new_places.item_id AND there.node = new_places.node)
           + row_number() OVER (PARTITION BY new_places.item_id, new_places.node ORDER BY new_places.pin),
       synapse_formulas.property, new_places.pin, 0
FROM new_places
JOIN synapse_formulas ON synapse_formulas.item_id = new_places.item_id
    AND synapse_formulas.node = new_places.node AND synapse_formulas.position = new_places.formula_position;

DELETE FROM on_no_row WHERE (item_id, node, pin) IN (SELECT item_id, node, pin FROM new_places);
DELETE FROM synapse_inputs WHERE (item_id, node, pin) IN (SELECT item_id, node, pin FROM on_no_row);
DELETE FROM wires WHERE to_port = 'pin' AND (item_id, to_node, to_pin) IN (SELECT item_id, node, pin FROM on_no_row);
DROP TABLE new_places;
DROP TABLE on_no_row;
