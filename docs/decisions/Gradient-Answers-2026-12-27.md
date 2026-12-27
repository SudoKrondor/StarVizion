**Answers on the gradient (Refactor slice 17), and a rule for every node, 2026-12-27**

Alan's answers to the plan of slice 17, as Krondor passed them on. Recorded as D88 in [DECISIONS.md](../DECISIONS.md).

## Alan's answers

> Alan's answers on slice 17, Gradient on Glia, plus an addendum with a rule for every node. The rule changes a few things in the plan, so please read it first.
>
> **ADDENDUM: how nodes and Synapses work together**
>
> Alan has finally flipped the switch in his brain, and it is now clear to him how the nodes and the Synapse work in tandem. This is the rule from here on, and it wins wherever the plan says something else.
>
> - Whatever plugs into a Synapse brings its own settings: Engram, Glia, Kinesis, Plugin, and the drawing from another Synapse. Device Signals are wired in as they are today.
> - In Synapse OFF: the setting stays as it is on its own node, and it still applies to the drawing.
> - In Synapse ON: the Synapse gets control of that setting. It starts from the node's value, and Signals and formulas can change it from there. What the Synapse says overrides the node.
>
> Example: a Circle is 20 x 20. Turn on In Synapse for Width and Height, put Signals on them, and an axis changes its size. That is how a bar is made too.
>
> What this changes in the plan:
>
> - a. Effects no longer need In Synapse to work. A glow set on a Glia shows as soon as it is plugged in. The switch only hands control to the Synapse. This replaces "the main value's switch turns the effect on", for Glia and for the Kinesis effects.
> - b. An effect is turned off by its value: 0 means no effect. There is no extra on/off switch. Alan expects a few may need adjusting.
> - c. Every effect on a new Glia or Kinesis starts at "no effect". For Opacity that is 100%, and for Blend mode it is Normal.
> - d. "Leave the same way" has no number, so it gets a plain on/off setting on the Kinesis. Our suggestion: it starts off.
> - e. A number changed in the Synapse overrides a Glia or Kinesis setting in that Synapse only, and the node keeps its own number, as with Engrams. This replaces "one value in two places".
>
> Some of this may already be built. Please check first, tell Alan what has to change and in which slice you would do it, and break nothing else.
>
> **SLICE 17: GRADIENT**
>
> One In Synapse switch for the whole gradient. This replaces your pick and the separate switches for amount and angle in the plan and mockup.
>
> - Off: the gradient made on the Glia applies to the drawing as it is.
> - On: the whole gradient goes into the Synapse, starting as an exact match of the one on the Glia: every stop with its colour and place, the type, the angle and the amount. All of it can then be changed there, by hand, with Signals or with formulas.
> - Example: one stop moves back and forth with an axis, and the rest stays put.
> - If a driven stop passes another one, the gradient is drawn in the order of their places.
>
> Our suggestions, not yet confirmed by Alan:
>
> - The Synapse shows the same gradient bar as the Glia, folded into one group so it does not fill the node.
> - Each stop has its own name in formulas, and adding or removing a stop never renames the others.
> - The start and end stay at 0% and 100% in the Synapse too. Their colours can be driven.
>
> If this is too big for slice 17, build the gradient on the Glia first and the Synapse part right after, and tell Alan.
>
> Outline: your pick. An outline set to "same as fill" gets the gradient. An outline with its own colour keeps it.
>
> Words: your pick, do it in this slice.
>
> Your other picks are fine, with two changes:
>
> - Folding: every group on a new Glia starts folded, not only GRADIENT.
> - Chained Synapses: "nearest" means nearest to the NeuroNode. If Synapse 1 plugs into Synapse 2 and both have a gradient, Synapse 2's shows. If Synapse 2 has no gradient, Synapse 1's goes through. If the shadow works differently today, tell Alan before building.
>
> Old Engram gradients do not need to be kept or converted.
>
> Please update the plan and the docs to match, and record the rule as a decision.

Alan added: "i have been struggling with why we need glia's and kinesis nodes. the gradient thing made it click in my head."

## The picks Alan is answering

The ones Alan calls "fine", apart from the two changes above:

- Linear at any angle (0 is right, 90 is down) and Radial, from the centre of what is drawn to its farther side. Angle does
  nothing on Radial. The gradient turns with its shape.
- Amount goes from the drawing's own colour (0%) to the full gradient (100%). A driven one is kept between 0 and 1.
- The start and end stops stay at 0% and 100% and cannot be removed. A new stop takes the nearest stop's colour.
- Each stop has an alpha of its own, and Fill alpha still applies on top.
- A new Glia has the mockup's four stops: red, amber, green and blue. *Its Amount was 100% with the switch off; with rule c it
  starts at 0%.*
- *Replaced by the answers:* no switch for the stops; the Glia nearest the Engram counts in a chain.

## Alan's answers to the four questions

To [Questions-for-Alan-17.md](Questions-for-Alan-17.md), 2026-12-27: `1A 2A 3A 4A`.

> 1. A. For Kinesis effects in a chain, the one nearest the NeuroNode wins, as with Glia. An effect it does not have goes through from the earlier one. This is about effects only. Position, Rotation and Scale keep working as they do today.
> 2. A. A setting that is In Synapse on Synapse 2 is Synapse 2's, also at 0. With the switch off and the value at "no effect", the earlier Synapse's effect goes through.
> 3. A. What was not changed in the Synapse follows the Glia. What was changed there stays.
> 4. A. Glow colour is "same as Engram" until the user picks one, with a button to go back. It follows the Engram's colour as drawn, so if a Synapse changes that colour, the glow changes too.
>
> Your two small picks are fine:
>
> - An effect's other values are never grey, and their switches do not wait for the main one.
> - Fit / Pixels stays one setting for the Kinesis and its Synapse rows. Our suggestion: when it is switched, a number changed in a Synapse is converted too, so nothing jumps on the screen.
>
> The order 17a, 17b, 17c is fine. Vizlets made before this do not need converting.
