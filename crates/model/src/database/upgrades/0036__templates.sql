-- The Vizlets that come with StarVizion (Refactor slice 29, D60, D77): items in the section 'template', put there all
-- together by the app and never changed after that.

-- What a template is for and what it needs, shown on its card. Empty for everything of the user's.
ALTER TABLE items ADD COLUMN description TEXT NOT NULL DEFAULT '';

-- Which set of templates is there; 0 is none yet.
ALTER TABLE about ADD COLUMN templates INTEGER NOT NULL DEFAULT 0;
