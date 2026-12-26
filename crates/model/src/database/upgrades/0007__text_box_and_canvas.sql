-- Text box and Text canvas (Refactor 10, D68): the one Text shape is two now. A Text made before is a Text box, with
-- its words. A Text canvas has no words of its own, so its text is NULL.
UPDATE engrams SET shape = 'text_box', preset = 'Text box' WHERE shape = 'text';
