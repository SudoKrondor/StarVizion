**The Width and Height lock is in the plan, as slice 23f**

It is a small slice of its own, before Grids (24). It does not break anything already built. Three cases need your answer before we build it.

**Please send the new mockups.** The Engram-Mockup.html and StarVizion_Graph_Editor.html we have do not show the chain.

**How it fits what is built**

- **Which shapes get it:** Ellipse, Rectangle, Triangle, Polygon, Bracket corners, and the familiar shapes made from them, such as Circle and Square. Trapezoid has a Bottom width and a Top width, and Heart has a Size and a ratio, so they get no chain.
- **Custom shapes:** a custom shape made from one of those keeps its Width, Height and lock.
- **The StarCalc text follows the lock too.** Typing `Width = 50` there also changes Height. While Height follows Width's formula, a `Height = ...` line is refused, with a message that says to unlock first.
- **Selected Node** gets the chain too, because it has the same boxes.

**Three questions.** Reply like `1A 2A 3A`. We would build your other suggestions as you wrote them.

**1. A locked Circle, and a Synapse drives only its Width**

- **A.** Height stays as it is, so the circle becomes an oval. The user drives both, or unlocks and types `Width` as Height's formula, which already follows a Synapse today. *(our pick, and your suggestion: a Synapse changes only what its rows name)*
- **B.** Height follows, so it stays a circle, unless Height is driven too.

**2. A locked size goes to 0**

- **A.** The lock remembers its proportion, so both go to 0 and both come back. Only if a size is already 0 when you lock is there no proportion, and then only the edited box changes. *(our pick: dragging a box down to 0, or typing `0.5` in StarCalc, passes through 0, and the proportion would be lost)*
- **B.** As you suggested: only the edited box changes, and the proportion is lost.

**3. A formula in one box that reads the other, such as `Height * 2` in Width**

This works today. With the lock on, each size would depend on the other.

- **A.** The chain is greyed out while that formula is there, because the formula already ties the two together. *(our pick: formulas that work today keep working)*
- **B.** The formula is refused while the chain is locked, with a message that says to unlock first.

---

## Alan's answers, 2026-12-27

As Krondor passed them on.

> Alan's answers on slice 23f, the Width and Height lock: 1A 2A 3A.
>
> 1. A. A Synapse changes only what its rows name. If it drives only Width, a locked Circle becomes an oval. To keep it round, the user drives Height too.
> 2. A. The lock remembers its proportion through 0, so both sizes go to 0 and both come back. Only if a size is already 0 when the chain is locked does the edited box change alone. This replaces our suggestion about 0.
> 3. A. While a formula in one box reads the other, the chain is greyed out and the formula keeps working. Rule from Alan: Width and Height must never end up in a loop, each depending on the other.
>
> Your notes on which shapes get the chain, custom shapes, the StarCalc text and Selected Node are fine to build as you wrote them. Our other suggestions stand.
>
> One more suggestion of ours, already in the mockup: unlocking turns the box that was following into a plain number at its current size.
>
> The new Engram-Mockup.html and StarVizion_Graph_Editor.html, with the chain, are in docs/mockups once Alan has pushed them. Where a mockup and these answers disagree, follow these answers.

---

## Alan's request, 2026-12-27

As Krondor passed it on. Recorded as D87 in [DECISIONS.md](../DECISIONS.md).

> New feature from Alan: an aspect ratio lock between Width and Height on the Engram. Please add it to the refactor plan, in whichever slice fits best, and update the plan's Engram section to match.
>
> Why: a user resizing a circle should be able to keep it a circle without entering the same thing twice.
>
> What it does:
>
> - A small chain sits on a line joining the Width and Height boxes. Click it to lock or unlock.
> - Locked, with plain numbers: changing Width or Height changes the other in the same proportion. A 20 x 20 Circle becomes 50 x 50 when you type 50 in Width. A 40 x 20 shape becomes 80 x 40 when you type 80 in Width.
> - Locked, with a formula in one box: the other box responds to the same formula, keeping the proportion. If a Circle's Width has a formula, its Height always gets the same result. For a 40 x 20 shape, Height is always half of what Width's formula gives. It works the same way when the formula is in Height.
> - Each box has its own formula: the chain is greyed out and does nothing.
> - Unlocked: the two boxes are separate, as they are now.
> - It appears on every shape that has both Width and Height, on the Engram node in both the graph editor and the Engram editor.
>
> See it in docs/mockups: Engram-Mockup.html and StarVizion_Graph_Editor.html. The mockups are out of date on one point: there, the chain goes faint as soon as either box has a formula. Follow this note instead.
>
> Our suggestions, not yet confirmed by Alan:
>
> - Circle and Square start locked. Every other shape starts unlocked.
> - The proportion is the one the two sizes had before the formula was entered, or when the chain was locked if that came later.
> - While one box follows the other's formula, it shows the result and cannot be typed in. To give it its own formula, unlock first.
> - Save the lock with the Engram, so it is still on when the Vizlet is reopened.
> - The lock only affects the Width and Height set on the Engram. It does not change what a Synapse does to them.
> - If either size is 0, there is no proportion to keep, so change only the box being edited.
>
> Before building, tell Alan if this conflicts with anything already built, and ask about any suggestion you would do differently.
