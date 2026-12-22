# Questions for Alan: Synapse copies

*For `docs/Plan-Synapse-Copies.md`, 2026-12-18. Each has options and my recommendation. Your answers become D51.*

## 1. Can the count change while running?

- **A. A fixed number** typed in the Copies box. It changes only when you type a new one. *(Recommended.)*
- **B. A formula**, so a Signal or another Synapse's value output can drive it, for example a throttle adding rings.
  The number of Engrams then changes from frame to frame, everything downstream has to cope with a list that grows
  and shrinks, and memory for `smooth()` comes and goes with the copies.
- **C. A or B, chosen by what is typed:** a plain number is fixed, and a formula is live.

I recommend **A** now. It is what you asked for (one number), it keeps the program the same shape between edits, and
B can be added later without undoing anything: the box would simply start taking formulas.

## 2. Does `copy` start at 0 or 1?

- **A. From 1:** copies 1, 2, 3, 4. Your radar formula `VizletWidth * copy / copies` works as written, and the last
  copy is the full size. *(Recommended.)*
- **B. From 0:** copies 0, 1, 2, 3, as programmers count. The radar would need `(copy + 1)`, and the first ring would
  have no size without it. Spacing things evenly round a circle is a little neater: `360 * copy / copies`.

I recommend **A**. It matches your example and how people count rings. For a circle, `360 * copy / copies` still
works from 1: the last copy lands on 360, which is the same place as 0.

## 3. Where does the Copies box go on the node?

- **A. At the top of the Engram properties box**, above Position X, shown only when an Engram is plugged in
  (there is nothing to copy otherwise). *(Recommended.)*
- **B. In the title bar**, beside the draw piece. Always visible, but the title bar is already crowded and a narrow
  Synapse has no room.
- **C. Beside the More and Filled only buttons**, at the bottom of the box.

I recommend **A**: it sits with the rows it affects and reads first.

## 4. How many copies at most?

- **A. 100.** *(Recommended.)*
- **B. 1,000.**
- **C. No limit.**

Copies multiply down a chain: two Synapses with 100 each make 10,000 shapes, which will slow a Vizlet. I recommend
**A**, with a clear message when more is typed. It can be raised later.

## 5. With two Engrams plugged in, in what order are the copies drawn?

- **A. All copies of the first Engram, then all of the second.** The first Engram's copies are all on top, as the
  first Engram is today. *(Recommended.)*
- **B. Taking turns:** first Engram copy 1, second Engram copy 1, first Engram copy 2, and so on.

I recommend **A**: it keeps today's rule that the top Engram is drawn on top.

## 6. Can an output's formula read `copy`?

An output has one value for the whole Synapse, not one per copy.

- **A. No:** `copy` in an output or a local is an error, saying it is only for rows. `copies` is allowed, since it
  is one number. *(Recommended.)*
- **B. Yes**, reading the last copy's number. That is surprising and hides mistakes.

I recommend **A**.

## 7. Does a Synapse with copies count as Sensory or Motor any differently?

- **A. No:** Copies only changes how many Engrams go out, and kinds and tints stay as they are. *(Recommended.)*
- **B. A new tint or tag** on a Synapse whose Copies is more than 1, so it can be seen at a glance.

I recommend **A**, with the number box itself as the visible sign.
