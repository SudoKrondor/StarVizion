**Answers on the Engram editor (Refactor slice 23e), 2026-12-27**

Alan's answers to [Questions-for-Alan-23e.md](Questions-for-Alan-23e.md), as Krondor passed them on. Recorded as D86 in
[DECISIONS.md](../DECISIONS.md).

## Alan's answers

> Alan's answers on slice 23e, the Engram editor through a Synapse. Alan has simplified it, so please do not build 23e as described.
>
> Why: in the Engram editor you build the Engram, not the end result. The end result is the real Vizlet window, which is open and live while you edit. An Engram does not know or care about the Vizlet's size.
>
> What the Engram editor should have:
>
> - One preview: the Engram alone. Remove the "Straight into a NeuroNode" button and do not add "Through a Synapse". With one preview, no preview buttons are needed.
> - Remove the W and H boxes above the preview.
> - The preview shows everything set on the Engram node and everything typed in StarCalc, as soon as it changes.
> - A Text box shows its own words. A Text canvas shows sample text, so the preview is not blank.
> - Under the preview, only StarCalc. No INTO A SYNAPSE tab and no INTO A NEURONODE tab. Rule from Alan: a tab that holds nothing in the app is not shown.
>
> VizletWidth and VizletHeight:
>
> - They are no longer available in an Engram's settings, points or formulas. They stay available in a Synapse, which is where the user fits a drawing to the Vizlet. This replaces the plan's earlier rule.
>
> Grid (slice 24):
>
> - A Grid has a choice: Fill or Pixels.
> - Fill: the grid covers the whole window and the user sets columns and rows. 5 by 5 makes each cell 20% of the window's width and height. It must also work with the Grid plugged straight into a NeuroNode, with no Synapse.
> - Pixels: the grid has the size in pixels that the user sets.
> - In the preview, a Fill grid is drawn in a square, whatever the Vizlet's size is.
> - Only the Grid gets this choice for now.
>
> Your questions:
>
> 1. A, no INTO A NEURONODE tab. The INTO A SYNAPSE tab goes too.
> 2. No demo button for list settings. Picking an Outline style on the node changes the preview, and that is enough.
> 3. No longer needed, because the Engram editor has no demo drivers.
> 4. A, leave the "Ideas for this shape" text out.
>
> Our suggestion: trying things out with a pretend stick or button belongs in the Synapse editor, as with "Try it" in the Synapse editor mockup.
>
> This replaces what the plan and Engram-Mockup.html show for these parts. Please update the plan to match, and tell Alan if anything here conflicts with what is already built.

## The note back to Alan

What conflicts, and two questions for slice 24, answered on 2026-12-28 (below):

---

**Slice 23e is built the way you simplified it**

The Engram editor now has one preview, the Engram alone, with only StarCalc under it. `VizletWidth` and `VizletHeight` work only in a Synapse.

**Conflicts with what was already built**

- **Engrams that already use the Vizlet's size have to be changed.** Move that formula into a Synapse. Until then it is red and listed in Problems. A number keeps the value it had when it was typed. A custom shape whose drawing reads the size draws nothing. Krondor has none; please check yours.
- **Only a Fill grid will fill the window without a Synapse.** A frame needs `Width = VizletWidth` in a Synapse. The gauge that stands up or lies down gets its points there too, for example `P5Y = VizletHeight / 2`, with In Synapse on for that point.
- **A Text box with Wrap Width 0 still wraps at the window's edge.** We left that as it is. The preview shows its lines unwrapped.

**Two small things we added** (change them if you like)

- Under the preview it says "shown at 400%". The preview always fits the Engram, so without it a Square of 100 and one of 200 look the same.
- A Text canvas shows the word "Sample" in the preview, as in your mockup.

**Two questions for the Grid, slice 24.** Reply like `1A 2A`.

**1. In a Pixels grid, what sets the cells?**

- **A.** The user sets the grid's width and height in pixels, and columns and rows, as with Fill. *(our pick: the only difference from Fill is then the size)*
- **B.** The user sets the grid's width and height, and the size of one cell in pixels.

**2. A polar grid set to Fill, in a window that is not square**

- **A.** The rings stay round, and the largest one touches the nearest edges. *(our pick: your rule is that a circle is never stretched into an oval)*
- **B.** The rings stretch into ovals and reach all four edges.
- **C.** The rings stay round and go on past the nearest edges, until the corners are covered.

---

## Alan's answers on the Grid, 2026-12-28

As Krondor passed them on: 1A 2B. Recorded as D91 in [DECISIONS.md](../DECISIONS.md).

> A. In a Pixels grid the user sets the number of columns and rows, not the size of one cell.
>
> B. A polar Fill grid stretches into ovals, so its outer ring touches all four edges of the window. The reasons:
>
> - Fill already stretches a square grid to the window, so both kinds work the same way.
> - In Fit, a stick moves a dot all the way to every edge. With ovals, full stick straight up, down, left or right lands on the outer ring.
> - Someone who wants round rings makes the window square or uses Pixels.

The same message reported that the shape tiles in the Engram editor were not equally wide. Fixed the same day; see the hand-off
notes in [refactor.md](../build-plan/refactor.md).
