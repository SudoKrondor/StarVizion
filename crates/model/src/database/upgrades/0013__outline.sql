-- The new outline (Refactor 7a): where it lies on the edge, a whole line, dashes or dots, and the gap between them.
-- An outline made before lies on the edge, in the middle, and is a whole line, as it was drawn.

ALTER TABLE engrams ADD COLUMN outline_align TEXT NOT NULL DEFAULT 'centre'
    CHECK (outline_align IN ('inside', 'centre', 'outside'));
ALTER TABLE engrams ADD COLUMN outline_style TEXT NOT NULL DEFAULT 'solid'
    CHECK (outline_style IN ('solid', 'dashed', 'dotted'));
ALTER TABLE engrams ADD COLUMN dash_spacing REAL NOT NULL DEFAULT 4;

-- An ellipse's outline was drawn wholly outside its edge, as egui strokes one, and every other shape's on it.
-- Centre is now on the edge for every shape, so the ellipses saved before lie outside, and look as they did
-- (Krondor, 2026-12-26).
UPDATE engrams SET outline_align = 'outside' WHERE shape = 'ellipse';
