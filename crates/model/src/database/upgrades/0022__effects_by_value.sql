-- An effect works by its value, not by its In Synapse switch (Refactor 17a, D88). Leave the same way has no number, so it
-- gets a column of its own, off, and its switch goes. The other values stay as they are: Vizlets so far are test data.

ALTER TABLE kineses ADD COLUMN leave_same_way INTEGER NOT NULL DEFAULT 0 CHECK (leave_same_way IN (0, 1));
DELETE FROM kinesis_in_synapse WHERE property = 'LeaveSameWay';
