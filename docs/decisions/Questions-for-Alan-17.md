*Answered by Alan, 2026-12-27: 1A 2A 3A 4A, in [Gradient-Answers-2026-12-27.md](Gradient-Answers-2026-12-27.md).*

**The rule for every node (D88): what is already built, what changes, and four questions**

The rule is recorded as D88 and the plan follows it. We checked the code, and nothing has been built or changed yet.

**Already as you want it**

- **Engrams:** off, the node's own value applies; on, the Synapse can override it, and the node keeps its own.
- **Position, Rotation, Scale and Pivot on a Kinesis** apply with the switch off.
- **Plugins:** nothing to change. Their items are data to read, not settings of a drawing, so the switch still says which items a Synapse can use.

**What has to change**

- **Effects only work with their switch on:** Opacity and Drop shadow on Glia; Typewriter, Fade in, Slide in, Wave, Shake and Scroll long on Kinesis.
- **A new Glia or Kinesis has effect values waiting behind the switch,** such as a shadow of 60% and a Typewriter of 20. They become "no effect".
- **Leave same way** is turned on by its In Synapse switch. It gets a plain on/off, off at the start.
- **A number changed on a Synapse row also changes the Glia or Kinesis.** It will count in that Synapse only.
- **The shadow does work differently today, as you asked us to check:** in a chain the shadow nearest the Engram wins. It becomes the one nearest the NeuroNode.
- **The groups on a new Glia** start open. They will start folded.

**In which slice**

- **17a:** the rule, for everything listed above. First, so the gradient is built on it.
- **17b:** the gradient on the Glia, with words, and gone from the Engram.
- **17c:** the gradient in the Synapse, right after. All of it is too big for one slice, so we split it as you said.
- **18 and 19** (glow, blur, blend modes and the rest) are built to the rule from the start.

**Vizlets you have now:** a Kinesis or Glia made before may start showing effects that were switched off, because their values are still there. We would not convert them, as they are test data.

**Four questions.** Reply like `1A 2A 3A 4A`. 1 and 2 are for 17a, 3 is for 17c and 4 is for 18.

**1. Kinesis effects in a chain.** Today the Kinesis nearest the Engram wins, as with the shadow.

- **A.** Turn it round too, so the one nearest the NeuroNode wins. An effect it does not have goes through from the earlier one. *(our pick: one rule for Glia and Kinesis)*
- **B.** Leave it as it is.

**2. Synapse 2 drives its shadow or gradient with an axis, and the axis reaches 0.** Synapse 1 has one too.

- **A.** Nothing shows at 0. A setting that is In Synapse on Synapse 2 counts as Synapse 2's, also at 0. *(our pick: otherwise Synapse 1's suddenly appears when yours has faded out)*
- **B.** 0 means Synapse 2 has none, so Synapse 1's shows.

**3. The gradient is in the Synapse, and you then change it on the Glia.**

- **A.** What you did not change in the Synapse follows the Glia. What you did change stays. *(our pick: every other setting works like this)*
- **B.** The Synapse took a copy when you switched it on, and no longer follows the Glia.

**4. Glow colour.** The plan says a glow takes the Engram's colour until Glow colour's In Synapse switch is on. By the new rule a switch no longer does that.

- **A.** Glow colour is "same as Engram" until you pick one, with a button to go back, as Outline colour has "same as fill". *(our pick)*
- **B.** A glow always has a colour of its own, picked on the Glia.

**Two small picks, tell us if you want them different**

- An effect's other values, such as Shadow X, are no longer grey, and their switches no longer wait for the main one.
- Fit / Pixels stays one setting for the Kinesis and its Synapse rows. Only the number differs.
