**Your answers are in the plan. What you asked us, and 3 small questions**

Copy to another Vizlet, turned text and the Synapse's own size wait for nothing any more. Reply to the questions like `1A 2A 3A`.

---

**WHAT YOU ASKED US**

**Does the right end as a pivot conflict with 1A?** No, so there is nothing to choose. The words still stop at the Vizlet's edge. With Wrap Width 0 the right end now gets the room on its other side, just as the left end does today. Then you have your three:

- **Windmill:** Pivot in the center, and Lines align on Centre.
- **Needle:** Pivot at the left center, and Lines align on Left, so the words start at the pivot.
- **Needle held by its other end:** Pivot at the right center, and Lines align on Right.

For the needles, Position is where the needle is held. With both at the center of the Vizlet, a needle has half the Vizlet as its room, and longer text wraps there. A windmill turns around its own middle only while it is in the middle of the Vizlet, or has a Wrap Width.

One thing changes for text that is not turned: with the Pivot at the right end and Wrap Width 0, its words now end at its Position. Today they use the whole Vizlet. Otherwise the text would jump when it starts to turn.

**Do the size and place cover a margin?** Yes, and they do more. A margin keeps things away from the Vizlet's edges, but it treats the Vizlet as one block with everything centered in it. With a size and an X and Y of its own, a Synapse can be anywhere in the Vizlet: a chat at the bottom left, a Super Chat at the top right, each in its own frame. So there is no separate margin setting. If you only want some space around everything, make the Synapse a little smaller than the Vizlet.

**What is the edge in Fit?** The edge of the Synapse's own area, as you suggested. So 100% is the Synapse's edge, and words, shapes and positions all use it. Only the Synapse's own size and place are measured in the Vizlet.

**What it is called:** the section is "Drawing size and place", as the X and Y are in it too. Everything the Synapse draws is cut off at its edge: shapes, glows, shadows, copies, and Wave, Shake, Typewriter and Slide in.

**Does the Text canvas already work like a paragraph?** Mostly:

- **Wrapping:** yes. A line that is too long goes on on the next line.
- **Scrolling sideways:** off, unless you set Scroll long on the Kinesis.
- **"Below its own start":** only with Lines align on Left. A new Text canvas starts on Centre, so each line is centered. That is question 2.
- **Enter:** each chat message starts on a new line by itself. When you type the Canvas formula, Enter keeps the formula, and a new line is written as `"\n"`. In a Text box, Enter does not make a new line either. Tell us if you want Enter to do that while typing.

**What goes wrong in Krondor's example, then?** See the screenshot. It is a chat inside a rounded frame, with Scroll long on. The short lines sit inside the frame. The long line goes by from one edge of the Vizlet to the other, so it runs over both sides of the frame, because the text knows only the Vizlet. A Wrap Width does not help, as it turns the scrolling off. With a size and place of its own, the Synapse is put inside the frame, and the line comes in and goes out at the Synapse's edges.

**Text direction:** the upside-down button is in, as the fifth. In formulas it is `UpsideDown`. We build Direction from the two parts you describe, the way the line runs and the way the letters are turned, so the two settings can come later.

---

**1. Text direction: what does the Pivot still do for vertical text?**

You are right that it has nothing to do with the turning. A text with a Direction is turned in its own place, never around the Pivot. What is left is which part of the text sits at its Position.

- **A.** Pivot Y picks it: the top end, the middle or the bottom end. It is what Pivot X does for horizontal text. *(our pick: the same rule both ways. You notice it mostly with a Wrap Width, as without one the text has the whole height)*
- **B.** The Pivot does nothing there. The middle of the text sits at its Position. The Pivot counts only when a Kinesis turns the text.

**2. Does a new Text canvas start with Lines align on Left?**

- **A.** Yes. *(our pick: that is a paragraph, and a long chat message then continues below its own start. A Text box stays on Centre, as it is for labels)*
- **B.** No, it stays on Centre, and you click Left.

**3. A later Synapse has a Kinesis with Typewriter, Wave or Scroll long, and gets a text from an earlier Synapse. Does it still work on the letters?**

You said that what comes out of a Synapse is a picture, not text any more. But you also decided earlier that the Kinesis nearest the NeuroNode counts for its effects, and today those work on the letters.

- **A.** Yes, as now. "A picture" is about its place: a later Synapse moves, turns, scales and cuts it as one piece, and never gives it new lines. *(our pick: nothing you have made changes)*
- **B.** No. Wave moves the picture as a whole, and Typewriter and Scroll long do nothing there.
