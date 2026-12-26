-- Every node on the graph can be resized (Refactor 9a, D82). The Vizlet node is not in `nodes`.

-- NULL until it is dragged that way: the node then fits what it shows.
ALTER TABLE vizlets ADD COLUMN node_width REAL;
ALTER TABLE vizlets ADD COLUMN node_height REAL;
