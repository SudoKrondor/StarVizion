*Answered by Alan, 2026-12-30: 1A 2A 3A, and the right end works as a pivot too. Alan's words are in [Answers-2026-12-30.md](Answers-2026-12-30.md).*

**Turned text: you are right, it is a bug. It is in the plan as slice 45, with three questions**

**What goes wrong.** StarVizion works out the lines of a text as if it were not turned, and turns the result afterwards. So the room for the words is always the Vizlet's width, 30 in your narrow one. And when Position X moves the text to the left, the words are held back so they stay inside the window. After the turn, "held back to the right" has become "pushed up". That is the slide you see, by exactly as much as it goes left.

**What will change, whatever you answer.** At Rotation -90 or 90, a text gets the Vizlet's height as its room, 200 in yours. "Pitch: 0%" then reads upwards on one line in a 30 x 200 Vizlet, and Position X moves it only sideways. Text that isn't turned stays as it is. Scroll long lines runs along the turned text, from one edge of the Vizlet to the other.

**Where it fits.** Slice 45, in round 15, after New Vizlet from template (30) and before Export and import (36). No other slice waits for it. It starts when you have answered.

**Three questions,** because some of the suggestions conflict with how text works now, or with something you decided earlier. Reply like `1A 2A 3A`.

**1. You move a turned text along its own length (Position Y at -90). Does it stop at the Vizlet's edge?**

The suggestions say "as with a Bar", and a Bar goes over the edge. Text that isn't turned does not: its words always stay inside. With Wrap Width 0 its room is the whole window, so moving it left does nothing, and moving it right makes its room smaller.

- **A.** The same as text that isn't turned, but along its own length. The words stay inside. Pivot X at the left end makes the text start at its position; with Wrap Width 0 the right end does the same as the middle. With a Wrap Width set, the text moves with its position and Pivot X picks which end, until it reaches the edge. *(our pick: one rule for all text, and nothing jumps when you turn it)*
- **B.** Exactly as a Bar, over the edge too, and Pivot X always works. But then a text that is off the centre jumps when it starts to turn, because text that isn't turned keeps the old rule.

**2. A text turns while you watch, for example with your roll. When do its lines change?**

- **A.** Only when it passes 45 degrees. Closer to level, its room is the Vizlet's width; closer to upright, the height. *(our pick: the words stay still while it rocks. A long text at a slant can still stick out of the window, as today)*
- **B.** All the time, from the exact room at each angle. The words fit better, but they can jump from line to line while it turns.

**3. A later Synapse turns the text. Does it get new lines then?**

The suggestions say yes. But you decided that a drawing from another Synapse turns as one piece.

- **A.** No, it turns as one piece, as now. To make a text read upwards, turn it in its own Synapse, as in your screenshots. *(our pick: a label on a panel stays where you put it on the panel)*
- **B.** Yes, it wraps again for the new direction. Then a label can shift on its panel when the whole panel is turned.
