*Answered by Alan, 2026-12-30: 1A, as 5A of [Questions-for-Alan-2026-12-29.md](Questions-for-Alan-2026-12-29.md). Alan's words are in [Answers-2026-12-30.md](Answers-2026-12-30.md).*

**Your requests of 29 December are in the plan. One question, about Copy**

**Your bar can be made today, but it takes formulas**

You are right that the gradient is stretched over the shape. The Synapse can work the colours out again as the bar grows, so they seem to stay in place. We tested these formulas against a fixed gradient, and the colours match.

- **Engram:** a Rectangle, with In Synapse on for Height.
- **Kinesis:** In Synapse on for Position Y, in Fit, with the Pivot in the middle.
- **Glia:** the gradient's In Synapse switch on, Type Linear. Drag the green stop, the second of the two between the ends, off the bar, so that only the first is left.
- **The Synapse:** your stick's axis on it. Then these lines in its editor, under STARCALC, with your Signal's name in place of `Pitch`:

```
Reach = abs(Pitch)
Height = Reach * VizletHeight / 2
PositionY = Pitch / 2
GradientAmount = 1
GradientAngle = Pitch > 0 ? 90 : -90
GradientStartColour = #2ECC40
GradientStop1Colour = lerp(#2ECC40, #FFD21A, min(Reach * 2, 1))
GradientStop1Place = 0.5 / max(Reach, 0.5)
GradientEndColour = Reach < 0.5 ? lerp(#2ECC40, #FFD21A, Reach * 2) : lerp(#FFD21A, #FF3B3B, Reach * 2 - 1)
```

If it grows the wrong way, put a minus before both: `PositionY = -Pitch / 2` and `GradientAngle = Pitch > 0 ? -90 : 90`.

Nobody should have to write that for a bar, so "Stretch over" is in the plan too.

**Where everything fits**

- **`spin()` and `deadzone()`, slice 22c:** your answers are recorded, and it is the next slice.
- **"Stretch over: Shape / Vizlet", slice 17d:** as you wrote it. Nothing conflicts. The gradient does not turn when the shape turns, and all copies share the one gradient.
- **One drop zone, and Copies that fold, slice 41:** both as you wrote them. Nothing conflicts. A second Kinesis or Glia asks whether to reset the one there, as today. Several plugins can still be attached. When you drop a whole stick's buttons on a Synapse, StarVizion turns Copies on by itself, and then we leave it folded.
- **The right-click, slice 42:** Duplicate is already built, also as Ctrl+D (slice 38). "Save to Library" joins it there; today it is only in Selected Node.
- **Copy is the open one,** below.

**One question.** Reply like `1A`.

**1. You copy a Synapse and paste it into another Vizlet. What comes along?**

Copy takes the nodes you selected, with their settings and the wires between them. The question is about what was wired in from nodes you did not select. Duplicate, in the same Vizlet, wires the copy to the same things. But for a Cortex you decided that a copy takes only what is inside it, and that the places of wires from outside stay, empty.

- **A.** The device Signals come along, and the device's node is added to the other Vizlet if it is not there. So the copy works with your stick at once. An Engram, Kinesis, Glia or plugin you did not select stays behind. *(our pick: the stick is the same one in every Vizlet, so there is nothing to choose)*
- **B.** Only what you selected, as with a Cortex. You plug the Signals in again.
- **C.** Everything that goes into the Synapse comes along, also what you did not select.
