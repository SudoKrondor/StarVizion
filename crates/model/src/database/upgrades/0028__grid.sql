-- The Grid (Refactor 24, D86 and D91): what it is made of, and whether it fills the window. Both NULL for any other shape.

ALTER TABLE engrams ADD COLUMN grid_style TEXT CHECK (grid_style IN ('lines', 'dots', 'polar'));
ALTER TABLE engrams ADD COLUMN grid_size TEXT CHECK (grid_size IN ('fill', 'pixels'));
