-- The HoloFrame Editor runs from left to right (D117). A HoloFrame with a Vizlet beside it on the right, as all had
-- until now, goes to the right of its Vizlets, which stay where they are. Its plugins were where the Vizlets now
-- belong: they go under the lowest Vizlet. 280 and 200 are the steps `holoframe.rs` has.

UPDATE holoframe_plugins SET
    x = (SELECT MAX(x) FROM holoframe_vizlets WHERE item_id = holoframe_plugins.item_id),
    y = (SELECT MAX(y) FROM holoframe_vizlets WHERE item_id = holoframe_plugins.item_id)
        + 200.0 * (SELECT COUNT(*) FROM holoframe_plugins AS before
                   WHERE before.item_id = holoframe_plugins.item_id
                     AND before.position <= holoframe_plugins.position)
    WHERE (SELECT x FROM holoframes WHERE item_id = holoframe_plugins.item_id)
        <= (SELECT MAX(x) FROM holoframe_vizlets WHERE item_id = holoframe_plugins.item_id);

-- Last, as its place says which were the wrong way round.
UPDATE holoframes SET
    x = 280.0 + (SELECT MAX(x) FROM holoframe_vizlets WHERE item_id = holoframes.item_id)
    WHERE x <= (SELECT MAX(x) FROM holoframe_vizlets WHERE item_id = holoframes.item_id);
