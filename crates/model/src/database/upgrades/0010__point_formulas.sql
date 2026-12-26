-- A coordinate of a Line's or Path's point can be a formula (Refactor 22a, D76).

-- NULL for a plain number. `x` or `y` is then what it last gave.
ALTER TABLE engram_points ADD COLUMN x_formula TEXT;
ALTER TABLE engram_points ADD COLUMN y_formula TEXT;
