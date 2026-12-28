**New Vizlets that are easy to find are in the plan, as slice 26c**

It is a small slice of its own. The outline and its button fit what is built. The place on the screen has one conflict, so we ask before building it. We also have a question about how strong a glow is.

**How it fits what is built**

- **The outline is part of the Vizlet's window,** so OBS and the headset show it too, until it is switched off.
- **The switch is also in the Vizlet Window tab,** with the other switches of the window. A duplicate of a Vizlet has the outline on or off as the original does.
- **The still pictures on the Library cards** do not show the outline.
- **Your suggestions** we would build as you wrote them: the next new Vizlet a little further down and to the right, the main monitor, clear of a taskbar, a thin line inside the edge, saved with the Vizlet, off for Vizlets that already exist.

**Two questions.** Reply like `1A 2A`.

**1. A new Vizlet at 10, 10, while StarVizion's own window is there**

A new Vizlet is 300 x 300, stays on top and takes the mouse. With StarVizion maximised on the main monitor, it covers LIBRARY and EDITOR, the "+ New Vizlet" button and the top of Input sources until it is dragged away.

- **A.** It opens at the top left, unless StarVizion's window is under that place. Then it opens at the top right of the same monitor, also 10 pixels in. *(our pick: that covers less that you need while building: the settings gear, the folded right pane and a corner of the graph)*
- **B.** Always at the top left, as you wrote. The user drags it away.

**2. How strong a glow is at 100%**

You had to turn it up a lot, and we can see why. At 100% and Size 8, the light is half as strong as the drawing right at its edge, and nearly gone 8 pixels out. Around a thin line it is only about a fifth. In your mockup a new Glia's glow is 1.6 times as strong as our 100%.

- **A.** Make 100% as strong as 250% is now. The box still goes to 400%, so a glow can also get stronger than it can today. Inner glow is already at full strength at the edge at 100%, but it is narrow, so it starts at Size 8 instead of 4 on a new Glia. *(our pick: a glow should show clearly at 100%)* Glows you already made get brighter.
- **B.** Leave it as it is.

If you remember them, please also send the Amount and Size at which each glow looked right, and what it was on: a shape, a line or text.

---

## Alan's answers, 2026-12-27

As Krondor passed them on. Recorded as D89 and D90 in [DECISIONS.md](../DECISIONS.md). The screenshots they mention are in
[glow-screenshots-2026-12-27](glow-screenshots-2026-12-27).

> Alan's answers on slice 26c and the glow strength, plus how the outer and inner glow should work and the order of the Glia.
>
> Alan made a set of screenshots showing the problems with Glow and Inner glow. They come with this message. If you don't see them, ask Alan for them before you build point 3.
>
> 1. Neither A nor B: a new Vizlet always opens at the TOP RIGHT of the main monitor, 10 pixels down and 10 pixels in from the right edge, wherever StarVizion's own window is. Always the main monitor, so it can never open off the user's screen. This replaces the top left in the first write-up.
>    - Our suggestion: if a new Vizlet is already there, the next one opens a little further down and to the LEFT, so it stays on the screen.
>    - The rest of slice 26c is fine as you described it. The outline does show in OBS and the headset; Alan wants that.
>
> 2. Neither A nor B: the Amount of BOTH glows, outer and inner, becomes a true percentage, from 0 to 100%.
>    - 100% is as strong as 400% is now, and it is the maximum. So today's 250% becomes 62.5%, and today's 100% becomes 25%.
>    - The reason: the user should know what the number means, and the two glows should act the same.
>    - Glows that already exist do not need converting. Until 0.5 is out, breaking what Alan has built is fine.
>
> 3. Outer glow and inner glow each do one side only.
>    What Alan sees now:
>    - Fill on, only Glow on: light on the outside only. This is right.
>    - Fill off, Outline on, only Glow on: light on BOTH sides of the outline, although Inner glow is off.
>    - Fill off, Outline on, Inner glow on: only the outline's colour changes. There is no light inside.
>
>    What Alan wants:
>    - Outer glow: light only on the outside of the shape, with a fill or with only an outline.
>    - Inner glow: light only on the inside of the shape, bleeding from its edge inwards, with a fill or with only an outline.
>    - Both on, with only an outline: light on both sides. That is the look Glow gives by itself today, and Alan likes it, so it must stay possible this way.
>    - A glow needs a fill or an outline to build on. With both off, there is no glow.
>
> 4. Names and order on the Glia.
>    - "Glow" is renamed "Outer glow".
>    - The order, from the top: Opacity, Blend mode, Outer glow, Inner glow, Drop shadow, Blur, Gradient.
>    - More effects will probably be added later, so keep the list easy to add to.
>
> Our suggestions, for Alan to change:
>
> - With an outline, the outer glow starts at the outline's outside edge and the inner glow at its inside edge. The outline keeps its own colour and is drawn on top of both.
> - With a fill and no outline, both start at the shape's edge, and the inner glow is drawn over the fill.
> - The fill's alpha does not change this: a see-through fill does not let the outer glow show inside, and does not weaken the inner glow.
> - A shape with no inside, such as a Line or an open Path, gets the outer glow all the way around its stroke, and no inner glow. Words get the outer glow around each letter, as today. If you see a better way, ask Alan.
> - Inner glow starts at Size 8 on a new Glia, as you suggested.
> - A new Glia still starts with every glow at 0, by the rule in D88.
> - In a formula or from a Signal, 1 means 100%, and anything above that stays at 100%.
> - The names in formulas follow the new name, such as glia.OuterGlow, so the row and the formula match.
> - Any other effects on the Glia come after Gradient, in the order they have now. The Glia's rows on a Synapse use the same order as the Glia.
>
> What looked right to Alan: outer glow at 250% on today's scale is a strong glow Alan likes. At 100% and Size 8 it is barely noticeable. Alan did not say what it was on.
>
> Please update the plan and the docs to match.

(The numbers 1 to 4 were lost in the pasted message and are put back here.)
