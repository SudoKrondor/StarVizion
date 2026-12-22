# Answers: the Synapse node, Engram properties and Outputs boxes (13d to 13f)

*Alan, 2026-12-17, answering [Questions-for-Alan-13d.md](Questions-for-Alan-13d.md). Recorded as [D48](../DECISIONS.md#d48-the-synapse-node-engram-properties-box-outputs-box-fit-and-pixels). The visual reference is [Mockup E, now the StarVizion graph editor mockup](../mockups/StarVizion_Graph_Editor.html), which replaces Mockup C; its nib shapes, colours and the `* 200` are stand-ins, and the app keeps its own nibs and notches.*

Alan's text, as given:

Alan's answers to docs/Questions-for-Alan-13d.md (2026-12-17). Record them in docs (an answers file plus a DECISIONS entry, your call where), then build 13d, 13e, 13f in that order, each built, checked (fmt, clippy, tests) and committed before the next. The visual reference is now **Mockup E**: E:\StarVisionProject\Mockups\Synapse-Mockup-E.html (open it in a browser and use it). It replaces Mockup C. Its nib shapes, colours and the `* 200` are stand-ins: keep the app's current nibs and notches exactly as they are.

**1 = A.** An unwired row leaves each Engram with its own value (same as blank slots today). The chip reads "not wired".

**2 = A, plus a red mark.** Graphical wiring never warns: a row driving a property an Engram lacks just skips that Engram. A typed formula that is wrong (for example it reads a setting the Engram lacks) gets a Problems entry AND the formula itself turns red where it was typed.

**3 = B.** Each X and Y row gets its own small square bevelled units button, beside ƒ but with a little gap so it reads as separate. Rename "Normalised" to **Fit** everywhere in the UI (1 = edge of the NeuroNode). The Fit icon is a frame with 8 arrows pointing out from the centre to the edges and corners. Pressing it switches to Pixels, and the icon becomes a 4×4 dot grid (not 3×3, so it doesn't look like an app-launcher icon). The tooltip names the state: "Fit: 1 = edge of NeuroNode" or "Pixels: 1 = 1 pixel from centre". The formula text doesn't change; the formula view may add "(fit)" or "(px)".

**4 = B.** A Signal on a colour row: a button flips between each Engram's own colour (off) and the picked colour (on), and an axis blends from own (−1) to picked (1). With nothing picked, the "on" colour is the Engram's own. The other looks (darker shade, two picked colours) come only from typed formulas. NEW: plugin Signals CAN carry a colour (for example Elite Intel sends a colour to say "look at this"). A colour Signal on a colour row sets the colour directly. Signals still never carry text style or font.

**5a = A.** A Synapse's drawing plugs into another Synapse's Engram notches, and its Engrams add their rows to the box ("only" notes as usual). One Engram may feed several Synapses, including both ends of a chain. That draws it twice (once moved by the first Synapse, once plain), and that is wanted.

**5b = A.** A Synapse output piece drops onto a property row of another Synapse, like a Signal. There is no extra-inputs spot (see 9).

**5c, outputs (changed by Mockup E).** Every Synapse has an **Outputs** box on the right half of the node. The node is split 50/50: the Engram properties box and the Outputs box are the same width. Output rows are the same height as property rows. Each output row has:
- a round bevelled button at the start that depends on the type: **number** picks the number kind (Decimal, Whole number, Time shown as 1:30, Percent, Angle); **on/off**: the button IS the switch, starting Off, dark when On; **colour**: the button shows the colour and opens the picker (swatches plus "Any colour", a full colour chooser); **text** (A): opens a style flyout with bold, italic, underline, strikethrough, font family and size. There is no font colour. The row's box previews the font and style but never grows.
- ONE text box holding `name = value or formula`, for example `timer = 60`. The part before = is the user's own name for the output and becomes the pull-off piece's name; renaming it updates every row it is plugged into. The part after = is a value or a formula.
- ƒ right beside the pull-off piece, opening a bigger formula editor for the same text.
- the pull-off piece on the right edge, with × inside it on the left (× deletes the output).
Under the Outputs box, "+ output here" holds four round bevelled buttons: #, ⏻, a colour wheel and A. Clicking one adds an output of that type, named Out1, Out2 and so on. Gradient outputs: undecided, don't build.

**6a = A.** A Motor Synapse has the same box. A row driven by a typed formula shows the formula's start ("ƒ time * 90") in place of the Signal chip.

**6b.** A Synapse with no Engram shows NO Engram properties box and no draw piece (there is nothing to draw), only "drop an Engram here" on the left and the Outputs side on the right. Keep the plain Synapse as built today: with only outputs it is a **constants** Synapse (Alan's word), for example `AxesMultiplier = 200`. A plain Synapse takes no Signals. Title kinds: no Engram = SYNAPSE, Engram only = MOTOR SYNAPSE, Engram + a Signal = SENSORY SYNAPSE.

**7 = keep the panel.** The Selected Node panel stays exactly as it is today and shows the same things in the same way. What is wired on the Synapse node (Signals on rows, outputs and so on) fills into it, and the two stay in step. Reason: the user can still see the long list of everything added to the selected node.

**8 = A.** 13d, 13e and 13f all come before 5b.

**9 = one Signal per row.** No stacking and no "use in formula" notch. To bring extra values into formulas, plug a constants Synapse (number outputs) into another Synapse's "drop an Engram here" socket. Its output names can then be read in any row formula of that Synapse, for example `X = LateralThrust * AxesMultiplier`, so changing the value once updates every formula. Otherwise a formula reads only the Signals on that Synapse's rows.

**10 = A, plus spacing (13f).** Every Engram gets an outline colour separate from the fill, a line style (solid, dashed, dotted) and the dash spacing. The outline picker has thickness, colour, dashes and spacing, and the Synapse has rows for them. Old files can just break: no compatibility work before release.

**11.** The ants always march while the main window (graph) is open and visible, and cost nothing when the main window is hidden or minimised and only Vizlets show. If that still costs too much, fall back to dashed wires that don't move. Report what it costs.

**× (confirmed).** × on a property row unplugs its Signal and the row stays. × on an Engram notch removes that Engram, and if it was the last one, the Engram properties box goes too. × on an output piece deletes the output.

**Also in scope from the brief:** name on creation (a new node's title opens for typing with the text selected; Escape keeps the default name), rename on the piece, kind tags in title bars, and the Vizlet's empty slot reading "drop a NeuroNode here".

**Gap to note:** there is no Undo yet (Ctrl+Z / Ctrl+Y were planned in D24). Say where it fits in the plan; don't build it in these slices unless it is small.

Never adopt your own recommendation by default: put any new question in docs/Questions-for-Alan-<slice>.md with options and your recommendation, and wait for Alan.
