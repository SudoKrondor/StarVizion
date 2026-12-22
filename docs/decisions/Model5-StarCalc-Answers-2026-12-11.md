# Model slice 5 and StarCalc: Alan's answers (2026-12-11)

Alan's reply on Matrix: `1A 2A 3A 4A 5A 6A 7A 8A 9A 10A`. Every pick was ours.

Part 1 confirms the calls Krondor made while building Model slice 5
([D37](../DECISIONS.md#d37-file-format-2-d33s-engram-shapes-and-synapse-slots)). Part 2 settles the StarCalc brief's
two open questions ([D39](../DECISIONS.md#d39-rising-and-dark-the-details-starcalc-slices-4-and-5-needed)).

## Part 1: calls made in Model slice 5

1. **File version: A.** All files go to format 2, so old and new files are told apart by the number.
2. **Old Synapses: A.** The Synapse stays. Only its Position, Size and Fill slots are dropped, and each dropped
   formula is listed in the Output Log.
3. **Driving Fill: A.** A slot named `Fill`, beside the shape's own settings, reaches every Engram.
4. **Preset formulas: A.** The formula an advanced user edits comes with StarCalc slice 6, when it can be run and
   tested.
5. **The other shapes: A.** Render slice 12 draws the other 12 shapes and gradients before 0.01.
6. **Starting values: A.** They stay as they are for now (Starting values, in `vizlet-and-node-system.md`, Shape
   Presets).

## Part 2: StarCalc

7. **`rising()` on its first frame: A.** It is false, even if the button is already held. It fires only when it sees
   the button go from off to on.
8. **`rising()` in the unused half of `a ? b : c`: A.** It stops watching until its half is used again, the same rule
   as `smooth()`. If the button was pressed meanwhile and is still held, it fires when its half is used.
9. **How `dark(colour, amount)` darkens: A.** It blends toward black: red, green and blue are each multiplied by
   `1 - amount`, and alpha is unchanged.
10. **`amount` below 0 or above 1: A.** It is clamped: below 0 leaves the colour unchanged, and above 1 is black.
