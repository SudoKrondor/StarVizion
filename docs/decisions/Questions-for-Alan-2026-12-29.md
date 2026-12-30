*Answered by Alan, 2026-12-30: 1A 2A 3A 4A 5A 6A. Alan's words are in [Answers-2026-12-30.md](Answers-2026-12-30.md).*

**Everything that waits for you: 6 questions**

Reply like `1A 2A 3A 4A 5A 6A`. If you don't like any of the choices, just say what you want instead.

---

**TURNED TEXT**

You are right, it is a bug. StarVizion works out the lines as if the text were not turned, and turns the result afterwards. So the room for the words is always the Vizlet's width. And what holds the words inside the window on the left becomes a push upwards after the turn.

We will fix this whatever you answer: at Rotation -90 or 90 the room is the Vizlet's height. In a 30 x 200 Vizlet, "Pitch: 0%" then reads upwards on one line, and Position X moves it only sideways. Three things are open, because they conflict with how text works now or with something you decided earlier.

**1. You move a turned text along its own length (Position Y at -90). Does it stop at the Vizlet's edge?**

A Bar goes over the edge. Text that isn't turned doesn't: its words always stay inside.

- **A.** It stops, like text that isn't turned. With Wrap Width 0 the text has the whole length of the window, so there is little to move. Set a Wrap Width and it moves until it reaches the edge, and the Pivot picks which end you place. *(our pick: one rule for all text)*
- **B.** It goes over the edge, like a Bar. But then a text that is off the centre jumps when it starts to turn, because text that isn't turned keeps the old rule.

**2. A text turns while you watch, for example with your roll. When do its lines change?**

- **A.** Only when it passes 45 degrees. *(our pick: the words stay still while it rocks. A long text at a slant can stick out of the window, as today)*
- **B.** All the time, to fit each angle. The words can jump from line to line while it turns.

**3. A later Synapse turns the text. Does it get new lines then?**

- **A.** No. The drawing turns as one piece, as you decided for Kinesis. To make a text read upwards, turn it in its own Synapse, or use the new Direction setting below. *(our pick: a label on a panel stays where you put it)*
- **B.** Yes, as in the suggestions. A label can then shift on its panel when the whole panel is turned.

---

**TEXT DIRECTION: no question, it goes in as you wrote it**

It comes right after turned text, and your answer to question 1 counts for vertical text too. We filled in a few things. Tell us if you want any of them different:

- **Lines grow** still decides which line stays in place. Its arrows turn with the direction.
- **Pivot Y** places vertical text along its length, and Pivot X does nothing. For horizontal text it is the other way round, as now.
- **Upright:** each letter is centred in its column, a space is a gap, and Left means the top.
- **Scroll long lines** goes along the text. Reading up, a long line comes in at the top; reading down and upright, at the bottom.
- **In formulas:** `Direction = VizletHeight > VizletWidth ? Up : Horizontal`

---

**A SYNAPSE SMALLER THAN THE VIZLET (Krondor's idea)**

Today everything a Synapse draws has the whole Vizlet. Krondor wants to give a Synapse its own size and place inside it. Words then wrap and scroll inside that area, and what goes past its edge is cut off. So a chat can stay inside a rounded frame, and several Synapses can sit side by side or on top of each other in one Vizlet. A Synapse you don't change keeps the whole Vizlet, as now.

**4. Where do its width, height, X and Y go on the Synapse node?**

- **A.** In a section of their own that folds, "Size and place", under Vizlet Width and Vizlet Height. It starts folded and says "whole Vizlet" until you change something. *(our pick: the node stays short, and most Synapses never need it)*
- **B.** As four rows that always show, under Vizlet Width and Vizlet Height.

---

**COPY TO ANOTHER VIZLET**

**5. You copy a Synapse and paste it into another Vizlet. What comes along?**

Copy takes the nodes you selected, with their settings and the wires between them. The question is about what was wired in from nodes you did not select. For a Cortex you decided that a copy takes only what is inside it.

- **A.** The device Signals come along, and the device's node is added to the other Vizlet if it is not there. So the copy works with your stick at once. An Engram, Kinesis, Glia or plugin you did not select stays behind. *(our pick: the stick is the same one in every Vizlet)*
- **B.** Only what you selected, as with a Cortex. You plug the Signals in again.
- **C.** Everything that goes into the Synapse comes along, also what you did not select.

---

**BUTTONS ON A DEVICE**

**6. You fold the BUTTONS on a device's node. What happens to the ones that have a wire?**

They used to stay visible. This is already built the new way, because a stick with 24 wired buttons made the node very long.

- **A.** They fold away too, and share one wire that starts at the folded line. Axes with a wire still show. *(our pick, and how it works now)*
- **B.** They stay visible, as before.

---

**Two things to talk about with Krondor, not to answer here:** how HoloFrames should work and where their settings go, and how Elite Intel sends its data to StarVizion.
