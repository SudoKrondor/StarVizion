-- Audio (Refactor 44a, D105): the name of its file in the `sounds` folder. NULL while none is picked, and for any
-- other shape. Its volume is a setting, in engram_settings.

ALTER TABLE engrams ADD COLUMN sound_file TEXT;
