# StarCalc slice 5: Alan's answers to the slot questions (2026-12-06)

For Krondor and his Claude. These settle the five open questions in the StarCalc 5 brief.

## 1. Naming inside formulas
- A formula uses an input pin's **variable name** as a plain name: `Axis1`, `Axis2`. No `in.`, `signal.` or other prefix on inputs.
- The only dotted name for slots is `engram.<property>` (`engram.size`, `engram.colour`, ...) = the Engram this Synapse is changing.
- A formula never names the Signal itself, only the pin. Rewiring a pin must not break its formulas.

## 2. Position is separate X and Y slots (Unreal-style)
- Position is shown and stored as **two slots: X and Y**, each its own formula (e.g. X = `Axis1`, Y = `Axis2`). No point/pair type is needed in StarCalc.
- Blank slot keeps the Engram's own value, so filling only X (or only Y) locks movement to one direction. Alan needs this for planned Vizlets.
- Signals are always separate pins; this is only about the slots.
- Size is likewise split into **separate Width and Height slots** (blank keeps the Engram's value).
- 2D only. Z / 3D is a possible far-future idea, not part of this work.
- All Engrams on a Synapse's Object pins get the same slot changes. Different movement = separate Synapses.

## 3. Add the missing functions
Yes, add all three: `length(x, y)` (distance from centre), `rising(onoff)` (true only on the off-to-on moment), `dark(colour)` (darker shade).

## 4. No self-remembering locals
- **No.** Locals stay pure calculations; a local cannot read its own last value. The Toggle example (`on = rising(Press) ? !on : on`) is dropped.
- Reason: controller buttons are momentary. Pressed = held, released = gone; StarVizion shows the input, it doesn't toggle things.
- Where memory is needed it lives in the **source**: e.g. a chat feed is a text Signal that keeps a rolling last-N lines (new at bottom, old roll off the top). The source/plugin keeps that state, not the Synapse.
- Time-based memory (e.g. `smooth()`, a short linger after release) stays inside built-in functions, not user locals.

## 5. Position units: both, user's choice
Each Position slot gets a **coordinate space** switch (small Units dropdown next to the box), saved with the Synapse:
- **Normalised** (default): 1 = the edge of the NeuroNode, -1 = the opposite edge, 0 = centre. Each axis maps to its own edge, so a non-square NeuroNode (e.g. 400x200) turns a circular stick motion into an oval. That is intended (e.g. an Elite-radar-style flat ellipse).
- **Pixels**: 1 = one pixel from the centre. The user scales it, e.g. X = `Axis1 * 200`, Y = `Axis2 * 200`, leaving room for labels or other design inside a larger NeuroNode.
- Engram size stays in pixels (earlier decision).

## Parked (not for slice 5)
- How a Synapse draws text coming from a Signal (font, size, colour) when there is no Text Engram. Text Engrams are fixed labels (placed by a Motor Synapse); live text arrives as a text Signal on a Synapse input. Revisit with YouTube / Elite Intel / Frameshift Command.
- Whether the YouTube input (D31) offers a "recent lines" field. Krondor to work out; Alan wants Kick added as a source in the chat-pooling tool.
