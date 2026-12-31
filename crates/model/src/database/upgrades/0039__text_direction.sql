-- Text has a direction of its own (Refactor slice 46, D107): NULL for any other shape. Every Text there is stays horizontal.

ALTER TABLE engrams ADD COLUMN direction TEXT CHECK (direction IN ('horizontal', 'upside_down', 'up', 'down', 'upright'));
UPDATE engrams SET direction = 'horizontal' WHERE shape IN ('text_box', 'text_canvas');
