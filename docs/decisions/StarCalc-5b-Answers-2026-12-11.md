# StarCalc slice 5b (Engram slots): Alan's answers (2026-12-11)

Alan's reply on Matrix: `1A 2A 3B`. Recorded in
[D41](../DECISIONS.md#d41-engram-slots-memory-per-engram-a-missing-setting-fails-one-engram-a-gradient-is-kept).

1. **`smooth()` and `rising()` in a slot: A.** Each Engram gets its own memory for the slot's `smooth()` and
   `rising()`, so `X = smooth(Axis1, 3)` works the same with one Engram on the Object pins or five.
2. **Reading a setting the Engram does not have: A.** That slot fails for that Engram only: it keeps its own value,
   the other Engrams are changed, and Problems shows a warning.
3. **`engram.Colour` on an Engram with a gradient: B.** The slot keeps the Engram's own colour for that Engram,
   gradient included, quietly, without counting as an error. `Colour = fire ? #FF0000 : engram.Colour` shows red
   while firing and the gradient otherwise. The catch: `dark(engram.Colour, 0.3)` leaves a gradient unchanged until
   StarCalc can work on gradients.

**Every slot, not only Colour (Alan, 2026-12-12, `1A`):** answer 3 was built for every slot, and Alan confirmed it
in his next questions. Any slot that reads `engram.Colour` on a gradient Engram keeps that slot's own value for that
Engram, with no warning: `Glow = engram.Colour == #FF0000 ? 1 : 0` leaves the Glow alone.
