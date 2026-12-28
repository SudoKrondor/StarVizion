**Answers on the outer and inner glow (Refactor slice 18e), 2026-12-28**

Alan's answers to the two questions that stood under "Ask Alan if the plan needs it" at slice 18e in
[refactor.md](../build-plan/refactor.md), as Krondor passed them on. Recorded as D92 in [DECISIONS.md](../DECISIONS.md).

## Alan's answers

> Alan's answers for slice 18e, the outer and inner glow. These are the two questions under "Ask Alan if the plan needs it" in docs/build-plan/refactor.md.
>
> Words get the inner glow too. Each letter is a shape with a fill, so the light starts at the edge of the letter and fades in towards the middle of its strokes, on top of the letter's colour. The hole in a letter such as "O" counts as outside, so it gets the outer glow. On thin or small letters the light from both edges may meet in the middle; that is fine.
>
> When Engrams overlap, each Engram has its own inside and gets its own glows.
>
> One Synapse does the same thing to every Engram in it. So with a Glia on the Synapse, every Engram gets its own outer glow and its own inner glow, whether it has a fill or only an outline.
> Overlapping does not change what counts as inside. Engrams are layered as they are today, in a Synapse and in a NeuroNode, and that order decides what covers what.
> This changes D70, where several Engrams of one Synapse share one glow.
> Our reading: each Engram is drawn together with its glows before the next one in front. So the outer glow of the one in front falls on the one behind it, and the one in front covers the glow of the one behind.

## The pictures

Two came with the message, without a word on what they show. They are in [glow-screenshots-2026-12-28](glow-screenshots-2026-12-28):

1. Two buttons, SECONDARY FIRE and PRIMARY FIRE: white words in a rounded rectangle with only an orange outline, no glow.
2. The same two with an orange fill, a red outline and a yellow glow around the rectangle. There is no glow around the words.

By the answer above, words that are to stay without a glow, as in the second picture, need a Synapse other than the one with the Glia.

## The nine picks for slice 18e

Our picks where the answers above say nothing, sent to Alan with the plan of the slice. Krondor passed on Alan's answer the same day:
**"yes to all"**. So these are Alan's decisions.

1. **Strength.** The inner glow gets the outer glow's strength, so at the same Amount both are equally strong at a shape's edge. The outer
   glow stays as it is. In screenshot 3 of 2026-12-27 (Size 25) the solid band goes from about 14 px to about 8 px.
2. **Chains.** A Glia on a later Synapse gives each Engram in the drawing its own glows. Its Edge fade and Blur stay on the whole picture.
3. **Copies.** Each copy has its own glows. Engrams too far apart to touch each other's light are drawn in one go, with the same result.
4. **Shadows** stay as they are: under all the glows and drawings that share the effects.
5. **Dashed and dotted outlines** count as a whole line, so the light follows the shape's edge and not each dash.
6. **Opacity and Fade in** dim the light as much as the drawing.
7. **Fill alpha at exactly 0** is no fill.
8. **Edge fade or Blur with an outer glow:** the light goes on under the softened edge, so there is no dark ring.
9. **Shapes that are only a stroke** (Crosshair, Tick marks, Bracket corners) are as a Line: an outer glow only. The hole in a full Arc is
   outside, as the hole in an "O" is.

With the answer came:

- On 1: "the two glows act the same, so the inner glow gets the outer one's strength. The outer glow stays as it is now."
- On 7: "fine. Our suggestion: say in the Fill alpha tooltip that at 0 the shape has no fill, so without an outline it has no glow."
