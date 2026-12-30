-- NeuroNodes are gone (Refactor slice 48, D109): nodes.layer is now a Synapse's or an Engram's place in the Vizlet's
-- list, the one in front first. What was made before is not carried over: a Vizlet with NeuroNodes keeps its other
-- nodes, and its list is empty.
DELETE FROM items WHERE kind = 'neuronode';
DELETE FROM nodes WHERE kind = 'neuronode';
DROP TABLE neuronodes;
