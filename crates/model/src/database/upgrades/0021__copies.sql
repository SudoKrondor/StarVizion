-- Copies on a Synapse (Refactor 20, D73): whether it draws its Engrams several times, and the text of its Multiplier
-- box, which stays while they are off. Every Synapse there is draws each Engram once.

ALTER TABLE synapses ADD COLUMN copies_on INTEGER NOT NULL DEFAULT 0 CHECK (copies_on IN (0, 1));
ALTER TABLE synapses ADD COLUMN copies_text TEXT NOT NULL DEFAULT '';
