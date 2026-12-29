-- The box of a closed Cortex can be resized, as every node (Refactor 34b, D75, D82).

-- NULL until it is dragged that way: the box then fits what it shows.
ALTER TABLE cortexes ADD COLUMN width REAL;
ALTER TABLE cortexes ADD COLUMN height REAL;
