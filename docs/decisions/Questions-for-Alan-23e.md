**Questions for Alan: the Engram editor, through a Synapse (Refactor slice 23e)**

This is the last part of the Engram editor. Four questions before we build it. Reply like `1A 2A 3A 4A`, and add a line where you want something changed.

**What slice 23e does.** The preview gets its third button, **Through a Synapse**. Under it, beside STARCALC, comes the small tab **INTO A SYNAPSE**: a row for each property with In Synapse on, where you pick a demo driver and see the Engram move. As in your mockup, a number can be driven by Axis 1 (a demo stick that moves by itself), Time, VizletWidth or VizletHeight, an on/off by Button 1, a colour by Axis 1 (it blends to red), and a text by Chat text. The drivers are only for trying things out: they are not saved and change nothing in the Vizlet.

**1. What does the tab INTO A NEURONODE hold?**

In your mockup it has an explanation of what happens when an Engram goes straight into a NeuroNode, and for a Grid two recipes with "Show me" buttons. The app has no explanatory notes (your rule), so without them the tab would be empty.

- **A.** No such tab. The small tabs are INTO A SYNAPSE and STARCALC. *(our pick: the preview button "Straight into a NeuroNode" already shows how it looks, with W and H to try)*
- **B.** The tab stays, only for a Grid, with one button that makes the grid fill the window (Width = VizletWidth, Height = VizletHeight). It would come with the grids, slice 24.
- **C.** The tab stays and holds something else. Tell us what.

**2. A driver for settings picked from a list, such as Outline style**

The mockup has none there, only "a typed formula can pick". In the app a button can now drive such a setting, with Off = and On =.

- **A.** They get Button 1, which switches between the option the Engram has and the first other one. *(our pick: it shows what a real button does there)*
- **B.** No driver, as in the mockup.

**3. A number that is 0**

In the mockup Axis 1 and Time make a number bigger and smaller by a part of itself, so a number that is 0, such as a straight line's bend or a point's X in the centre, does not move at all.

- **A.** A number that is 0 swings by a fixed amount: 40 pixels, or 0.6 for an alpha and for TopPointPosition. *(our pick: every driver then shows something)*
- **B.** It stays still, as in the mockup.

**4. The "Ideas for this shape" text**

The mockup's INTO A SYNAPSE tab ends with ideas for each shape, such as "Sweep ← throttle: a gauge that fills".

- **A.** Leave it out. *(our pick: your rule is no explanatory notes in the app; the ideas can go into the user guide)*
- **B.** Keep the ideas as an exception to the rule.
- **C.** Show them only as a tooltip on the tab.
