# StarVizion — UI Layout

StarVizion's main window holds its editor and management UI. All Vizlet windows themselves float outside the main window, directly on the desktop, as overlays or as capture windows that Desktop+ brings into VR and OBS captures ([Vizlet Windows](vr-overlay.md)).

## The 0.5 Layout

*Built 2026-12-25 (Refactor 26): the folding panes, the one-row toolbar with the buttons there are so far, tabs that can hold other
things than a Vizlet, the zoom, and the Vizlet Window tab.*

*Alan, 2026-12-22 to 2026-12-24 ([D58](DECISIONS.md#d58-version-05-what-it-is-for-and-the-ways-to-play) to [D62](DECISIONS.md#d62-settings-and-themes), [D76](DECISIONS.md#d76-starcalc-in-both-editors), [D80](DECISIONS.md#d80-rules-for-the-whole-interface)); the full text is in
[the refactor plan](StarVizion-Refactor-Plan.md), sections 1.1 to 1.7. This section is what gets built. The sections
after it describe the app as it is until the slice named in each is built.*

**Visual reference:** the four linked mockups in [mockups/device-nodes](mockups/device-nodes), starting at
[StarVizion_Start_Screen.html](mockups/device-nodes/StarVizion_Start_Screen.html). Open them in a browser; they work.
Where a mockup and the plan differ, the plan wins. The files directly in `mockups/` are older and kept for comparison.

**The window.** One main window with two tabs at the top, **LIBRARY** and **EDITOR**, swapped in place. The top bar has
"All changes saved", Undo, Redo, mute and the settings gear. The bottom bar has Output Log, Problems and the evaluations and
redraws per second.

**Start screen (LIBRARY).** Three columns: Vizlets as poster cards (a still picture, ON or OFF, a "···" menu, play, the
name), HoloFrames (in 0.5 since D84, 2026-12-26; slice 31), and the Library with its filters and search. A card's +, or dragging it out, makes the
user's own copy.

**Graph editor (EDITOR, a Vizlet's tab).**

- **Left: Input sources.** Devices and Plugins as icons with their names. Drag one onto the graph for its node. Clicking
  a streaming plugin's icon opens its connection and Try buttons.
- **Toolbar, one row:** + New Vizlet, + New Vizlet from template, then "Add to the graph:" + Engram, + Synapse, + Glia,
  + Kinesis, Make Cortex. The tabs sit below it.
- **+ New Vizlet from template** (*Refactor slice 30, 2026-12-30, [D60](DECISIONS.md#d60-the-start-screen)*) opens a list under itself with StarVizion's
  own templates: picture, name, and what each shows and needs. One click on one opens the user's own copy in a tab, its window on. A click elsewhere, Esc or the
  button again closes the list.
- **Right:** Library, Selected Node, Vizlet Window. It starts folded, because most editing is on the nodes. Selected Node
  shows the same rows and values as the node.
- **Zoom** from 20% to 150%, with a picker, − and +, and **Fit all** at the bottom right. The graph never moves or zooms
  by itself. It is fitted only the first time it is opened, and each Vizlet remembers its own zoom and place.
- **Signal wires** have moving dashes, which can be switched off and stop while the main window is hidden or does not have the focus.

**Engram and Synapse editors.** Edit on a node opens a tab beside the Vizlet's. The left pane then shows the shapes, or
what is attached to that Synapse, with Input sources folded to one line above. The right pane is hidden there. Both
editors have the same [StarCalc area](starcalc-expression-engine.md#starcalc-in-the-05-editors).

**The Synapse editor** (*built 2026-12-27, Refactor slices 25a to 25c, [D59](DECISIONS.md#d59-one-window-with-library-and-editor-engrams-and-synapses-open-in-tabs), [D76](DECISIONS.md#d76-starcalc-in-both-editors); our picks, for Alan to change*)**.**

- **Its tab** opens just after its Vizlet's, called by the Synapse's name, and closes, is kept and is undone in as an Engram's is.
- **The left pane** is **Attached**: "⏵ Input sources" on one line at the top, then a tile for each Signal, Engram, Synapse,
  Kinesis, Glia and Plugin plugged into this Synapse, in groups. × on a tile unplugs it, as on the node. A click on one shows its
  node's settings below, with their In Synapse switches; changed there, a setting changes the node itself. An Engram and a Synapse have
  Edit there, which opens their own tab.
- **In the middle** is the Synapse's node, with every row it has on the graph and at the right of each row its value now. A value
  changed on a row counts in this Synapse only (D88). A row that changes several Engrams shows the first one's value. A row whose
  formula fails shows its last good value in red. Which ƒ lines are open is apart from the graph's node; Filled only and the
  fold of GRADIENT are shared with it.
- **On the right is PREVIEW:** what this Synapse draws, with the real Signals, in one of two views, or three with many buttons (Place buttons, below). **In the Vizlet window** shows
  it where it is in the whole Vizlet. **Close up** fits what is drawn into the preview. The preview runs apart from the Vizlet's window, so `smooth()`, `rising()`, `spin()` and effects there
  are not disturbed, and it also works while the Vizlet is off. It runs only while its tab is in view, and counts in the evaluations
  of the bottom bar. *Since Refactor slice 18c, 2026-12-28 ([D70](DECISIONS.md#d70-glia-effects)),* it shows the Glia's glows, edge fade and
  blurs as the window does, and since slice 19 its blend mode where Engrams of the Synapse overlap.
- **The size and place of the Synapse are set in PREVIEW** (*Refactor slice 49, 2026-12-30, [D110](DECISIONS.md#d110-what-a-first-time-user-sees-has-to-work-as-it-looks)*). "This Synapse" is followed by W, H, X and Y, the same numbers as on its
  node, and what is changed there shows at once, in the Vizlet's window too. In "In the Vizlet window" the Synapse is dragged to its place, and by a corner to its size, up to the Vizlet's edge. A line over the
  picture says so. A drag is one Undo. What a Signal or a formula sets shows an ƒ and is not changed there.
- **Under PREVIEW is STARCALC:** the whole Synapse as [one text](starcalc-expression-engine.md#starcalc-in-the-05-editors), with what each
  line gives beside it, the first thing wrong under it with its line, and the pieces at the right. Pieces are dragged in or double-clicked:
  CHOICES (the options of the list the cursor's line sets), SIGNALS, PLUGINS, VARIABLES, ENGRAM, KINESIS, GLIA, COPIES, VIZLET AND TIME,
  FUNCTIONS and SIGNS. A group with nothing in it is left out. The text and the node's rows show the same formulas. Its height is dragged, and not saved.
- **ALL FORMULAS** is the tab beside STARCALC: every Variable, the copies while they are on, and every row, each with its formula and
  what it gives now or what is wrong with it. A click on a line goes to it in STARCALC. "+ Add a Variable" and the × of each are here.
  A piece can be dropped on a line, as on a row of the node.
- **BUTTONS** (*Refactor slice 40b, [D101](DECISIONS.md#d101-each-button-its-own-place-and-engram)*) is a third tab while there is a copy for each of many buttons. A line for each: its lamp, lit while the
  button is pressed or held in TRY IT, its name, a list of the Engrams on the Synapse, X, Y and its angle. A click picks a line, Ctrl or Shift more, and All every one; a change on a picked line is for
  all of them. Over the lines are Ring, Row, Column and Grid for the picked ones, with their numbers, and the Fit or Pixels button for all the places.
- **Place buttons** (*Refactor slice 40b, D101*) is a third view of PREVIEW, there while BUTTONS is: the whole Vizlet in its own size, all but this Synapse's drawing dimmed. A button is dragged to its
  place, with all the picked ones if it is one of them; a click picks as in BUTTONS. The button pressed on the device or held in TRY IT is boxed in green, with its name. The one picked has a handle that turns it.
- **TRY IT** is between PREVIEW and the tabs, while there is something to try: a slider for each axis on the rows and a button to hold for
  each button, a plugin's Try buttons, and with a Kinesis Play again and Hide. It reaches the preview only and is not saved.
  **Back to real** ends it.
- **Input sources**, opened at the top of the left pane, lists the Signals of the device clicked there. Dropped on a row of the node, a
  Signal is attached and gets its tile, and its device's node is put on the graph if it was not there.

**The Engram editor** (*built 2026-12-26, Refactor slice 23a, [D59](DECISIONS.md#d59-one-window-with-library-and-editor-engrams-and-synapses-open-in-tabs); our picks, for Alan to change*)**.**

- **Edit** sits on the second row of the Engram node's title bar, before Remove (*since 2027-01-01, [D123](DECISIONS.md#d123-the-title-bar-of-every-node-has-two-rows)*), and is first in the menu of a right-click on the node. It opens the Engram in a tab just
  after its Vizlet's, in the same pane, called by the Engram's name. Edit on an Engram already open goes to its tab. The tab
  closes with its Vizlet's tab, and when its Engram is taken off the graph or undone away. It is kept with the window's
  layout, so it is open again after a restart. Undo of a change made in it stays on it.
- **The left pane** is **Shapes**: "⏵ Input sources" on one line at the top, which a click opens there and folds again, then
  the tiles in three groups, up to five to a row: SHAPES (the 15), FAMILIAR NAMES (the 20) and TEXT, GRID, FORMULA AND SOUND (Text box, Text
  canvas, Grid, Dot grid, Polar grid, Radar, Custom formula, Audio, and Bitmap greyed, for later; the grids since slice 24, 2026-12-28, Audio since 44a, 2026-12-29). Each tile is its preset drawn
  by the app's own drawing, in one look, light grey at 85%, on the dark of a card in every theme; a text shape shows
  "Abc". Hovering one names it, with its shape and values for a familiar name ("Bar = Rectangle, Width 100, Height
  10"). The tile of the Engram's preset is outlined. A click gives the Engram that preset, as the node's shape picker
  does, and is one Undo step. The mockup's group subtitles and the note under the tiles are left out (D80, rule 2).
  All tiles are equally wide and grow and shrink with the pane; where five would be narrower than 48 px each, a row has
  fewer (*Alan, 2026-12-28; the 48 is ours*).
- **In the middle** is the Engram's node: its name and ENGRAM, then WHAT IT DRAWS, LOOK and STARCALC with the rows
  Selected Node has; STARCALC is read only there since slice 23b, as the StarCalc area has it. Its sections fold apart from
  the graph node's, and that is not saved.
  It is not dragged. Its width is dragged at its edge.
- **On the right is PREVIEW: the Engram alone** (*Alan, 2026-12-27, Refactor slice 23e, [D86](DECISIONS.md#d86-the-engram-editor-previews-the-engram-alone-and-an-engram-does-not-read-the-vizlets-size)*). There are no
  preview buttons and no window size, as the end result is the Vizlet's own window, open and live meanwhile. It shows what is set
  on the node and typed in StarCalc at once, fitted into the preview, up to 8 times its size, with a faint cross at its
  centre and "shown at 400%" under it (ours), which tells a large Engram from a small one. A Text canvas shows the word "Sample".
- **Placing points** (*built 2026-12-26, Refactor slice 23c, [D76](DECISIONS.md#d76-starcalc-in-both-editors); our picks, for
  Alan to change*)**.** In the preview, a Line's and a Path's points have handles: a circle on a point of two numbers, a
  square with ƒ on one with a formula, labelled 1, 2 and on, or S and E on a Line. A handle is dragged, to whole pixels, and
  only a coordinate that is a number moves; a point of two formulas is not dragged. The preview holds still while a point
  is dragged. On a Path a plain click adds a point at the end, Ctrl+click on a stretch puts one between its two ends (on
  the stretch that closes a Closed Path, last), and a right-click takes a point away while there are more than two. The
  points after one put in or taken away are renumbered, with their In Synapse switches, their Synapse rows and what
  formulas read of them (`engram.P5X`).
- **Bending** (*built 2026-12-26, Refactor slice 23d, [D76](DECISIONS.md#d76-starcalc-in-both-editors); our picks, for Alan
  to change*)**.** In the preview, each stretch of a Line or a Path has a diamond at its middle, filled where the stretch is
  bent. Dragging it bends that stretch only, by whole pixels, and less than 2 is straight; a right-click makes it straight.
  A Line's is its BendAmount, which is not dragged while it is a formula. Ctrl+click on a bent stretch follows its curve,
  and the point put there leaves the line about where it was. No diamond is shown across a break, and the stretch that
  closes a part has one while Closed is on and the part has three points or more.
- **Under PREVIEW is the StarCalc area** (*built 2026-12-26, Refactor slice 23b,
  [D76](DECISIONS.md#d76-starcalc-in-both-editors); our picks, for Alan to change*), under a row of small tabs with only
  STARCALC. Its height is dragged at its top edge. On the left is the text, with what each line's formula
  gives beside it (`= 40`) and the first thing wrong under it in red, with **Back to Star** there for a custom shape made
  from a preset. On the right is the pane of pieces: WHAT IT DRAWS, LOOK, FUNCTIONS and SIGNS, each piece coloured as
  a Signal of its type, its line shown on hover. A property dropped on an empty line, or below the last, writes
  `Width = 40`; dropped inside a formula, and any other piece, only its name. A double-click puts it at the cursor. A line
  and the property's box are one value: typing in either changes the other. A custom shape's text is its formula. For
  another shape it is the lines dropped in, which belong to the tab, over the preset's formula, or a Line's Start, End
  and BendAmount, or a Path's P1, P2 and on; changing the preset's formula makes a custom shape from it.
- **A Path's points in the StarCalc area** (*Refactor slice 23c*)**:** its point lines are its points, in their order.
  While typing, a line keeps the point it named when typing began, its switch and Synapse rows too; a line with a name
  the Path did not have, or a name used a second time, is a new point. Taking a point's line away takes the point
  away, with its rows. A point whose line does not read stays as it was, and the error line says how to write one
  (`write a point as P2 = (x, y), each a number or a formula`). Text with fewer than two points changes nothing. The
  names are put in order again once the text loses the cursor.
- **Bends and breaks in the StarCalc area** (*Refactor slice 23d*)**:** `Bend3 = 10` under a Path's point bends the stretch
  into P3, and `Break` on a line between two points parts them. `Bend1`, or that of the first point after a break, bends
  the stretch that closes its part. A line taken away makes the stretch straight, or joins the two points. Only a bend
  that is not 0 is shown. A bend is a number and no formula. The pane has a group BENDS AND BREAKS for a Path.

**Settings.** The gear opens a dialog with the theme first (dark, light, colour-blind friendly, high contrast), the
text size ([D115](DECISIONS.md#d115-small-text-is-larger-and-the-whole-application-has-a-text-size)), the switch for the moving dashes, the overall volume of sounds, from 0 to 100%, Updates and Backups ([below](#global-settings)).

**Rules for every screen** ([D80](DECISIONS.md#d80-rules-for-the-whole-interface)): choices are visible buttons, there are no explanatory notes, nothing opens over
the window except Settings, the colour picker, the second Kinesis or Glia question and the delete question, and every
number box can be typed in, dragged and stepped.

**Every node can be resized** by dragging its edges, with the resize cursor over them. The size is saved with the Vizlet and
changes only the node, never the drawing or the Vizlet's window (Alan, 2026-12-25,
[D82](DECISIONS.md#d82-every-node-on-the-graph-can-be-resized)).

## Two Views: Library and Editor

> **Replaced for 0.5** by [D59](DECISIONS.md#d59-one-window-with-library-and-editor-engrams-and-synapses-open-in-tabs) to [D61](DECISIONS.md#d61-the-graph-editor-input-sources-one-toolbar-row-a-folded-right-pane), in slices 26 to 28 of the [refactor brief](build-plan/refactor.md). What follows is how the app works until then. Do not build more of it. The v2 mockup linked here is no longer the reference.

*Decided by Alan, 2026-12-03 and 2026-12-04 ([D24](DECISIONS.md#d24-the-editor-library-and-graph-editor-autosave-no-menus)). The definitive mockup is [mockups/StarVizion_Mockup_v2_Graph.html](mockups/StarVizion_Mockup_v2_Graph.html); open it in a browser to click around. Built with egui (eframe) on wgpu, with egui-snarl for the graph ([D21](DECISIONS.md#d21-ui-and-rendering-egui-on-wgpu-egui-snarl-for-the-graph-redraw-only-on-change)).*

The main window has two views, switched at the top left: **Library** (the landing page) and **Editor**. This replaces the earlier Vizlets/HoloFrames navigation tabs, the poster-card library and the two-tab Vizlet Editor.

## Top Bar

- **No menus and no Save button.** Every change is saved the moment it is made: Vizlets, Synapses, Engrams, HoloFrames and window positions ([Vizlet Persistence](holoframes-and-persistence.md#vizlet-persistence)). The top bar shows "All changes saved", "Saving…" while a change waits to be written, or "Not saved" with the reason on hover when a write failed ([how files are written](holoframes-and-persistence.md#vizlet-persistence), *2026-12-05*).
- **A new version** (*Refactor slice 52, 2026-12-31, [D114](DECISIONS.md#d114-packages-releases-and-updates)*), right of EDITOR and only when there is one: "StarVizion 0.5.1 is here", **What is new**, which folds out under the top bar, and **Update and restart**. While it downloads there is the percentage in place of the button, and if it failed, **Try again**.
- **Undo / Redo** (Ctrl+Z / Ctrl+Y), history kept for the session: [below](#undo-and-redo).
- **Mute** (*Refactor slice 44b, [D105](DECISIONS.md#d105-a-sound-is-an-engram-and-its-file-is-starvizions-own-copy)*), left of the gear: 🔊, or 🔇 and lit while every sound is muted, Listen included. It is remembered after a restart.
- **Settings gear:** the [global settings](#global-settings) below.
- **Find** is Ctrl+F inside the graph, not a button: see [Finding a node](#document-tabs-and-the-graph-centre).

### Undo and Redo

*Built 2026-12-25 (Refactor slice 33, [D24](DECISIONS.md#d24-the-editor-library-and-graph-editor-autosave-no-menus)). That the arrows stay lit is Alan's; the rest is ours, so Alan can change it.*

- **The arrows are lit while there is something to undo or redo,** also after a save. Pointing at one says which Vizlet it
  changes. Ctrl+Z undoes; Ctrl+Y and Ctrl+Shift+Z redo. A new edit clears Redo.
- **One history for all Vizlets,** in the LIBRARY and the EDITOR. If the Vizlet's tab is open, it comes forward. The history
  has the last 500 steps and goes when StarVizion closes.
- **What it takes back:** every change to a Vizlet, its graph and its window settings; the names and icons of devices; and
  making, duplicating and deleting a Vizlet; and one thing put back from a backup, though not everything at once (Refactor slice 37b). A deleted one comes back with its picture, on if it was on, its tab closed.
- **One step** is one press of the mouse until it is let go, such as a whole drag, or one stay of the cursor in a text field.
- **In a text field** the keys undo the typing there. They do nothing during a drag or while a question is open.
- **Not in it:** folding, In use only and Filled only; where a window is dragged to on the desktop, though X and Y typed in
  StarVizion are; on and off, tabs, zoom, the selection, Settings and YouTube. Undo leaves all of these as they are, but for a Vizlet
  that follows its HoloFrames: after an Undo it is on or off as they are ([D125](DECISIONS.md#d125-a-vizlet-follows-its-holoframes-or-its-own-buttons)).
- **What it cannot bring back:** a deleted Vizlet that could not be read, and a node that could not be read of one that was
  deleted.

## Library View

> **Changed for 0.5** by [D60](DECISIONS.md#d60-the-start-screen). The three columns and the Vizlets are built (slice 27 of the [refactor brief](build-plan/refactor.md)), and so are the Library (slice 28) and the HoloFrames (slices 31a to 31c). What is below about HoloFrames follows [D113](DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them) (2026-12-31).

The landing page, in three equal columns: Vizlets, HoloFrames, Library.

### Vizlets (left)

*Built 2026-12-25 (Refactor slice 27, [D60](DECISIONS.md#d60-the-start-screen)); all of "How it is built" there is ours, so Alan can change it.*

**+ New Vizlet** and **Import…** at the top, then one poster card per Vizlet, by name:

- **Picture:** what the Vizlet last drew. It is a still, taken when the Vizlet is switched off, when LIBRARY is opened and when StarVizion closes. It has the Glia's glows, edge fade and blurs too (Refactor slice 18c, [D70](DECISIONS.md#d70-glia-effects)).
- **Badge** (top left): **ON** or **OFF**.
- **"···"** (top right): **Rename…**, **Duplicate**, **Save to Library**, **Export…** and **Delete…**, which asks first and names the HoloFrames the Vizlet is in. Rename turns the name into a field with the name selected: Enter or a click elsewhere keeps the new name, Escape keeps the old one.
- **On/Off** (bottom right): the same power button as on the Vizlet node. It opens the Vizlet's window, or closes it when it is on. Left of it is **Follow HoloFrame**: while that is green, the Vizlet's HoloFrames turn it on and off, and the power button is grayed out and only says whether it is on ([D125](DECISIONS.md#d125-a-vizlet-follows-its-holoframes-or-its-own-buttons)).
- **Name** along the bottom, cut short when it does not fit.

A click selects a card, and EDITOR then opens that Vizlet. A double-click opens it at once. Dragging a card onto a HoloFrame puts the Vizlet in it. The card has no pencil, no tags and no word about a missing device: a double-click opens it, and Problems lists devices.

Which Vizlets are on is in the database, and they come back on at the next start. A Vizlet set to open when StarVizion starts (a switch on the Vizlet node) opens at every start (*D49*). A HoloFrame has the same switch ([D120](DECISIONS.md#d120-a-power-button-turns-on-and-off-and-play-means-start-with-starvizion)), and for a Vizlet that follows its HoloFrames only theirs counts ([D125](DECISIONS.md#d125-a-vizlet-follows-its-holoframes-or-its-own-buttons)). The second round button on the Vizlet node, **On/Off**, opens and closes the window too, without leaving the graph ([D116](DECISIONS.md#d116-the-vizlet-node-has-an-onoff-button)). A new Vizlet is switched on when it is made; a duplicate is not.

### HoloFrames (middle)

*Built 2026-12-31 (Refactor slices 31a to 31e, [D113](DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them)).*

**+ New HoloFrame (or drop a Vizlet here)** at the top makes an empty one, or one with the Vizlet whose card is dropped on it. **Import…** is beside it. Below them is one wide card per [HoloFrame](holoframes-and-persistence.md#holoframes), by name:

- **ON** or **OFF,** and a **power** button that turns every Vizlet that follows the HoloFrame on or off ([D125](DECISIONS.md#d125-a-vizlet-follows-its-holoframes-or-its-own-buttons)). Several can be on at once.
- A **play** button, "Start this HoloFrame with StarVizion": while it is green, the HoloFrame is turned on at every start, with the Vizlets that follow it. A click opens or closes nothing now, and is one Undo ([D120](DECISIONS.md#d120-a-power-button-turns-on-and-off-and-play-means-start-with-starvizion)).
- **Hide,** while it is ON: the Vizlets that follow it become invisible, and their windows stay for OBS and Desktop+ ([Showing and Hiding](#showing-and-hiding-never-closes-a-window)). The card then says **ON, hidden**, and the button is **Show**. The buttons and the name stay where they are whatever the HoloFrame is ([D117](DECISIONS.md#d117-the-holoframe-editor-runs-from-left-to-right)). While its [trigger](#showing-and-hiding-by-a-state) hides it, Show is grey, and hovering over it says why. *Built in 31d and 31e.*
- **Name,** and **"···"** with **Edit**, **Rename…**, **Save to Library**, **Export…** and **Delete…**, which asks first and does not delete the Vizlets. If the HoloFrame is ON, the question says that windows close.
- **A chip for each Vizlet in it,** with a **×** that takes it out and does not delete it. An empty HoloFrame says "Drag Vizlets here".

A double-click on the card, or **Edit**, opens [the HoloFrame Editor](#the-holoframe-editor).

**Dragging a Vizlet's card onto a HoloFrame puts it in.** While it is dragged, every place that takes it is outlined, with a thicker line under the pointer. A HoloFrame that has it already is not outlined, and dropping it there does nothing. A Vizlet can be in several HoloFrames. A Vizlet's card from the Library is refused, with a message: it goes to Vizlets first. A HoloFrame's card from the Library, dropped anywhere on this column, makes a new HoloFrame with new Vizlets, off.

### Library (right)

*Built 2026-12-26 (Refactor slice 28, [D60](DECISIONS.md#d60-the-start-screen)); all of "How the Library is built" there is ours, so Alan can change it.*

What can be used again, as cards. The same panel is the first tab of the Editor's right pane, and all of that pane while no Vizlet is open.

- **Filters:** **Vizlets**, **Nodes** or **Cortexes**, and **Template** or **User**. **Search library…** finds a part of a name.
- **A card** shows the picture of a Vizlet, the shape of an Engram, or a line on what a Synapse, Kinesis or Glia does; its kind at the top left; and its name.
- **To use one,** click its **+**, double-click it, or drag it to where it goes. That always makes a separate copy. A Vizlet goes on the Vizlets column or into the Editor, a node onto a graph. Anywhere else a short message says where it goes.
- **"···"** on the user's own cards: **Rename…**, **Export…** (not for a Plugin node) and **Delete** (**Delete…** for a Vizlet or a HoloFrame, which asks first). Templates have no menu: they cannot be changed or deleted.
- **To save one,** use **Save to Library** in a Vizlet card's "···" menu, in Selected Node, or in the menu of a right-click on a node (*Refactor slice 42a, 2026-12-29*). That menu saves only the node clicked, and with the right pane folded a line above the graph says that it is saved. A Synapse is saved without its Signals.
- **Cortexes** (*Refactor slice 35, 2026-12-29*): **Save to Library** is in Selected Node and in the menu of a right-click on a Cortex. Its card shows what it draws, with a small piece and a count for each kind of node in it; one that draws nothing says it in words. Used on a graph it arrives closed and plugged in nowhere, with an empty place for each Signal that came from outside. There are no templates of Cortexes yet **(ours)**.
- **Template Vizlets** (*Refactor slice 29, 2026-12-29, [D60](DECISIONS.md#d60-the-start-screen)*): under Vizlets and Template there are ten, by name (eight until slice 32c). Resting the pointer on one says what it shows and what it needs, such as a throttle or YouTube. The copy's window opens where a new Vizlet's does, with its outline on.
- **HoloFrames** (*Refactor slice 31c, 2026-12-31, [D113](DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them)*): under Vizlets, with a HOLOFRAME tag. The card shows the pictures of up to four of its Vizlets, or how many are in it while there is no picture. Used, it makes a new HoloFrame with new Vizlets, which one Undo takes back: off with **+** or dropped on HoloFrames, and in the Editor in its own tab and on. Under Template there are two, **Flight Deck** and **Streaming**.
- **Plugins** (*Refactor slice 13b, 2026-12-26*): under Nodes and Template there is a card for each plugin StarVizion has, which adds that plugin's node as a new one starts. A Plugin node saved from Selected Node keeps its switches, numbers and folds. Its card says "Data from a program, read by name in formulas" **(ours)**.

Nothing done in the Library changes a Vizlet, and the other way round. Undo and Redo work here too.

A Vizlet's own settings are on the Vizlet node and in the [Vizlet Window panel](#vizlet-window-panel).

### Import and export

*Built 2026-12-30 (Refactor slice 36, [D78](DECISIONS.md#d78-after-05-export-import-and-backups)); the picks are ours, so Alan can change them.* What is in a file is under [Export and Import](holoframes-and-persistence.md#export-and-import).

- **Export…** in a card's "···" menu asks where to put the file, with the name of the item filled in.
- **Import…** is above the Vizlets, above the HoloFrames and beside the Library's filters. Either takes files of any kind, and several at once.
- **Files can be dropped anywhere on the main window,** also in the Editor. While they are held over it, it is outlined and says "Drop to import". On Linux this works only where the window runs through X11.
- **A line says how it went,** above the cards where it was asked for. For dropped files it is above the graph while the Editor is open. A Vizlet dropped there opens the LIBRARY screen with the new card selected, and a HoloFrame opens it with the line above the HoloFrames.

## Editor View

> **Changed for 0.5** by [D59](DECISIONS.md#d59-one-window-with-library-and-editor-engrams-and-synapses-open-in-tabs) and [D61](DECISIONS.md#d61-the-graph-editor-input-sources-one-toolbar-row-a-folded-right-pane): panels do not tear off onto another monitor in 0.5, and Edit opens the Synapse editor. Of D34 below, tearing off comes after 0.5, and a double-click on an empty part of a Synapse opens its editor ([D81](DECISIONS.md#d81-alans-answers-on-the-05-plan)).

Laid out like the Unreal Blueprint editor. *Alan, 2026-12-06 ([D34](DECISIONS.md#d34-panels-dock-tab-or-tear-off-the-synapse-editor-is-script-only)):* every panel (Input sources, Selected Node, the Synapse editor, Output Log, Problems) can dock, sit in tabs, or tear off as its own window onto another monitor. Panels dock in the main window or in any torn-off window, and the layout and window positions are remembered between sessions.

### Input Sources (left)

*Built 2026-12-25 (Refactor slice 3a, [D61](DECISIONS.md#d61-the-graph-editor-input-sources-one-toolbar-row-a-folded-right-pane), [D64](DECISIONS.md#d64-a-device-is-one-node)). It replaced the Signals panel, which had a tab for each device.*

- **DEVICES** shows every device seen since the start as an icon with its name under it, or its model while the user has not named it. A green dot says it is connected, a grey one that it is not. Dragged onto the graph, an icon makes that device's node. A click on it selects the device's node, if the graph has one. A device that comes back takes the place of the missing one its identity matches (the exact identity first, else the first with the same vendor, product and serial).
- **A controller Linux does not show to StarVizion** is under the icons with its name, "Linux does not show this controller to StarVizion. Run this once in a terminal:", the command and **Copy**. The command is a text field that cannot be changed: Ctrl+C and its right-click menu copy it too. The entry goes once the command has run. *Built 2026-12-31 (Refactor slice 53, [D114](DECISIONS.md#d114-packages-releases-and-updates)).*
- **Everything under the search box scrolls** when it does not fit (*Refactor slice 54, 2026-12-31*).
- **The icons are temporary**: left stick, right stick, throttle, pedals, wheel, gamepad, button box and something else. StarVizion guesses one from the words in the model, and the user can pick another under Device Info on the node.
- **The search box** finds devices by name and model, and Signals by name and number. The Signals found are listed with their device, at most eight.
- **PLUGINS** has the YouTube icon, made from its description. *Built 2026-12-26, Refactor slice 13a ([D71](DECISIONS.md#d71-one-plugin-node-described-by-the-plugin), [D83](DECISIONS.md#d83-the-plugins-description-and-its-names-in-formulas)):* dragged onto the graph, it makes the Plugin node; a click shows its connection and Try buttons under it, built from its description since slice 13b (below). The search box finds a plugin's items by their word, their id or their name in formulas, listed as `Author (YouTubeSuperchatAuthor) · YouTube`. The Simulator comes after 0.5, as an icon here. *2026-12-30, Refactor slice 32a ([D111](DECISIONS.md#d111-twitch-signed-in-with-five-kinds-of-event)):* the Twitch icon is beside it, purple with TW, and works the same.

What a device's Signals do now is on its node, and nowhere else.

### The Device Node

*Built 2026-12-25 (Refactor slice 3a, [D64](DECISIONS.md#d64-a-device-is-one-node)).*

- **Title:** the user's name for the device, or its model. A double-click names it, and a blank name takes the name away. **Remove** under it takes the node and its wires off this graph.
- **Under the title:** whether it is connected, its model, and **In use only**, which shows only the Signals with a wire, and leaves out AXES or BUTTONS while nothing in it has one. Only the user switches it on (*since 2026-12-30, [D110](DECISIONS.md#d110-what-a-first-time-user-sees-has-to-work-as-it-looks)*).
- **AXES:** each axis with a bar that fills from the middle, its value and its piece. Folded, the line shows every axis as a small bar.
- **BUTTONS:** each button with a lamp and its piece, in groups of eight that fold. A folded group has a lamp that is lit while a button in it is pressed. A hat's four directions are the last buttons. A new node has the first group open. *Refactor slice 40a, [D100](DECISIONS.md#d100-one-look-for-many-buttons):* at the right of BUTTONS and of each group is a piece that
  takes all of its buttons at once, to drag onto a Synapse. A single button and a missing device have none.
- **DEVICE INFO,** folded at first: device, VID, PID, serial, how many axes and buttons it has, and its icon.
- An axis with a wire always shows, also with AXES folded. Buttons fold away with their wires, which then start together at the line of their group, or of BUTTONS, and are drawn as one (*Refactor
  slice 40a, [D100](DECISIONS.md#d100-one-look-for-many-buttons)*). A right-click on it takes them all off. The line says how many are in use.
- A device that is not connected shows its last values, greyed.
- *Refactor slice 3b, 2026-12-25 ([D65](DECISIONS.md#d65-another-device-a-missing-device-an-unplugged-device)):*
  - **The picker** at the top puts another device on the node: those seen since the start, the same model first, and those the node
    had before. A device dropped on the node from Input sources does the same.
  - **The question mark** on the title says "unplugged", "missing" or "2 to match".
  - **MATCH SIGNALS** has a line for each Signal of the device before that has a wire: its old name, what it drives, a list to
    choose from, and **Move it** or **Press it**, which takes the next axis moved or button pressed (Escape stops). Folded, it shows
    only the lines still to match. A Signal's piece dropped on a line takes that line over.
  - **A missing device** shows only its Signals with a wire, each with "? axis" or "? button", and a Signal can be dropped on one.
  - A stick that may be the one that was here is asked about, with its axes as small bars and **Yes** and **No**.
- A device let go on a Synapse is refused with a message: it goes on the graph, and one of its Signals goes on the row.

### The YouTube Plugin in Input Sources

*Built 2026-12-26, Refactor slice 13b ([D83](DECISIONS.md#d83-the-plugins-description-and-its-names-in-formulas)):* what shows under a plugin's icon is built from what its description says its connection needs, so every streaming plugin gets the same panel and StarVizion hard-codes none of it. In order: the plugin's name, the status line, then **TRY WITHOUT A STREAM** with its Try buttons and **Type your own**, folded, with a button for each form and **Send**; then **Go live**, folded until wanted and open while connected, with the connection's boxes and **Connect** (or **Disconnect**). A secret box, such as the key, shows dots, with the eye button to show it. The boxes are locked while connected. Connect is enabled once the plugin says it is ready, and says why not when the mouse is over it; a box the plugin finds wrong says so under the boxes in red. A plugin's icon with no connection only drags. **Our picks, for Alan to change:** the line at the top ("Build a Vizlet offline…") is the connection's hint, shown when the mouse is over the icon, as rule 2 of the plan has no notes on screen; a membership's kind is three buttons, not a drop-down (rule 1); what is typed in a form is lost at a restart, as before. The key and the stream are still saved in `youtube.json` on Connect, and never logged. What follows is how it was before.

*Built 2026-12-05 (Krondor, [D31](DECISIONS.md#d31-youtube-live-chat-is-built-in-like-controller-input)):* a **YouTube** icon under PLUGINS (a tab until 2026-12-25), its dot green while connected. Clicked, it shows the YouTube Data API key (shown as dots, with an eye toggle) and the stream's address or video id; both are locked while connected and saved on Connect. Connect is enabled once both are filled in and the address names a video. A status line says where the connection is ("Looking up the stream's live chat…", "Reconnecting in 4 s: …", "The stream went offline."), and every problem, a wrong key included, shows there and in the Output Log. **Try Super Chat** and **Try membership** feed made-up events into the fields. *Until 2026-12-26 (slice 13a)*, every [YouTube field](signals-and-synapses.md#youtube-chat-signals) was listed below that, live, to drag on its own; the fields are now items on the Plugin node. *2026-12-21 ([D53](DECISIONS.md#d53-data-source-fields-are-signals-on-the-graph-an-event-lasts-through-age-and-showing)):* each field is dragged onto the graph, or onto a Synapse's row; a selected one shows its source and type, and a `showing` field's seconds, in the Selected Node panel. Under **Try without a stream**, **Try chat line**, **Try Super Chat** and **Try membership** each feed the next of a few made-up examples, and **Type your own** sends a chat line, Super Chat (amount and tier) or membership event with the text typed. Nothing is sent to YouTube. *Krondor, 2026-12-21: offline first.* A pilot builds and tries a Vizlet with no stream and no API quota spent, so nothing is greyed out while offline; it says so at the top, and lists the Try tools, then the fields, then **Go live** (the key, the stream and Connect, folded away until wanted).

### The Twitch Plugin in Input Sources

*Built 2026-12-30, Refactor slice 32a ([D111](DECISIONS.md#d111-twitch-signed-in-with-five-kinds-of-event)):* the same panel as YouTube's, built from Twitch's description: "Not connected.", then **TRY WITHOUT A STREAM** with **Try chat line**, **Try cheer**, **Try subscription**, **Try follow** and **Try raid**, and **Type your own** with a form for each of the five.

*Refactor slice 32b, 2026-12-30:* then **Go live**, folded until wanted and open while connected, with nothing to fill in. **Connect** opens Twitch's page in the browser the first time; until the user has allowed StarVizion there, the panel shows the page's code, **Open the page again** and **Cancel**. After that it says "Signed in as" and the account's name, with **Sign out**, and Connect goes straight through. The status line says where the connection is, and every problem shows there and in the Output Log.

### The Streaming Plugin in Input Sources

*Built 2026-12-30, Refactor slice 32c ([D111](DECISIONS.md#d111-twitch-signed-in-with-five-kinds-of-event)):* the chats of YouTube and Twitch as one, with a green icon with ST. Clicked, it says which of the two are connected, or to go live with their icons, then **TRY WITHOUT A STREAM** with **Try chat line**, whose lines come from both, and **Type your own**, where the platform is picked. It has no **Go live**, as it connects to nothing itself.

### Document Tabs and the Graph (centre)

> **Partly replaced for 0.5.** The tabs, the puzzle pieces, renaming on a piece and pulling pieces off stand. In the
> slices of the [refactor brief](build-plan/refactor.md) these change, so do not build more of them:
>
> - a deleted node staying in the User Library: it is gone unless it was saved there (3, [D77](DECISIONS.md#d77-everything-the-user-makes-is-in-one-database))

Each open Vizlet is a document tab, like a file in a code editor, with its own graph. "+ New Vizlet", above the tabs, creates one, and its window appears on the desktop at once. Double-clicking a tab renames it in a field beside that button. *Alan, 2026-12-14 ([D46](DECISIONS.md#d46-vizlet-tabs-split-and-float-the-window-layout-is-saved)):* a tab dragged to an edge of the graph area splits it, so two Vizlets show side by side; dragged out of the tab bar, it floats. The graph last clicked is in focus: the toolbar adds to it and the right panel shows it. The layout, with the main window's place and the panel sizes, is saved and comes back on the next start.

A tab dragged out of the tab bar floats, and dragging it back onto the tab bar docks it again. One tab is always docked:
the only tab does not stay floating, and a floating tab docks by itself when the last docked one is closed (2026-12-25,
Krondor found that the only tab could not be docked again).

Nodes are wired left to right: **Device → Synapse → Vizlet**, with **Engrams** (stored drawings, [D26](DECISIONS.md#d26-engrams-what-is-drawn-is-its-own-node-synapses-change-it-a-neuronode-is-a-blank-pane)) plugged into a Synapse. A Synapse's drawing goes into the Vizlet node or into another Synapse, so Synapses chain (XY Position → Edge Warning). An Engram that is not animated can also go straight into the Vizlet node ([D109](DECISIONS.md#d109-no-neuronodes-drawings-go-straight-into-the-vizlet), *2026-12-30*). The Vizlet node lists what is plugged into it, top to bottom, the top one in front. Wire colours show the type. Each node shows a one-line summary underneath, such as an Engram's preset. A loop in the wiring is refused with an error.

*Decided by Alan, 2026-12-12 ([D43](DECISIONS.md#d43-graph-connections-are-puzzle-pieces-a-pins-name-is-its-formula-name)), built 2026-12-16 (Render and editor slice 13c; renaming on the piece, slice 13d, 2026-12-17; dragging a pin into a formula dropped by [D48](DECISIONS.md#d48-the-synapse-node-engram-properties-box-outputs-box-fit-and-pixels)):* connections are puzzle pieces.

- **Pieces and slots.** A pin's name box is the piece (*Alan, 2026-12-16*): an output's nib sticks out of the right
  edge of its box, an input's box has the matching hole cut into its left edge, and wires attach at the nib's tip
  and in the hole. A piece's box is its colour taken well down, with the name in white; a filled hole shows the
  plugged piece's colour; an empty slot or a socket keeps its hole's outline, so it shows what fits. Nibs and colours, by what is carried: a Signal's number a
  round head in blue, on/off round in amber, text round in pink, a colour a teardrop in coral, an Engram a rounded
  square head in green, a Synapse's drawing a rounded arrow head in purple. A slot takes the nib of what is plugged in.
- **Names.** Every piece shows its name: a Signal's is the name formulas read (`Axis1`,
  `Roll`); an Engram and a Synapse's drawing carry the item's name. A slot for an Engram or a
  drawing shows what is plugged in, "Engram or Synapse" while empty; the Vizlet node's lines show the drawings plugged into it.
- **Sockets.** A Synapse ends in a drop zone, "drop here to attach" (*slice 41, [D102](DECISIONS.md#d102-the-synapse-node-one-drop-zone-and-copies-that-fold)*), which adds a notch for
  what is let go on it; the Vizlet node's list ends in "drop an Engram or Synapse here".
- **Lists** (*built 2026-12-25, Refactor slice 8, [D74](DECISIONS.md#d74-a-neuronode-takes-any-number-of-drawings); on the Vizlet node itself since slice 48, 2026-12-30, [D109](DECISIONS.md#d109-no-neuronodes-drawings-go-straight-into-the-vizlet)*)**.** The drawings plugged into
  the Vizlet node are a list, the top line in front. A line is dragged up or down on the node, outlined in orange, and the
  picture follows at once. Dragged off its node, it is pulled off. × unplugs it.
- **Plugging in.** Drag a wire from a nib, drag a piece by its name, or drag a plugin's icon from Input sources, and
  let go on a slot or socket: a socket always adds a pin, a slot takes the piece in place of what it held, except on the Vizlet node, whose list it joins (a plugin
  dropped on a Synapse's "drop here to attach" arrives as a new Plugin node left of the Synapse). One piece feeds any number of slots. A refused piece
  changes nothing; the reason shows above the graph.
- **The Plugin node** (*built 2026-12-26, Refactor slice 13a, [D83](DECISIONS.md#d83-the-plugins-description-and-its-names-in-formulas)*)**.** Orange, tagged PLUGIN,
  its piece, with a plug's two prongs, at the right end of its title bar's second row, folded or open. Under it are the plugin's groups, which fold; a folded one with items
  switched on says so, "CHAT (2 in Synapse)". Each item has a row: its word (hovered, its hint and its name in formulas),
  its value live, a box for a Showing's seconds or a history's lines, and its In Synapse switch. The seconds are also how long each Super Chat and
  membership has its turn while others wait ([D94](DECISIONS.md#d94-super-chats-and-memberships-take-turns-and-super-chats-are-in-the-chat-history)). The piece goes only into a
  Synapse's "drop here to attach"; each plugin plugged in has a notch above it,
  with ×, and another plugin dropped on a notch joins it. A second node of the same plugin on one Synapse is refused.
  The Synapse's formulas read the items switched on by name, such as `YouTubeChatAuthor`; they are not wired onto rows, but for a trigger.
  **A trigger** (*Refactor slice 43a, [D104](DECISIONS.md#d104-triggers-sound-and-a-plugin-that-reacts-to-an-event)*) is a Showing: at the right end of its row is a small piece with a button's nib and no name,
  dragged onto WHEN PRESSED or a row as a button is. While its group is folded, its wires start at the group's line. On a narrow node the values get less room.
  Under a Super Chat's Showing are **seven small squares** in the tiers' colours (*slice 43b*), on the node and in Selected Node: filled while that tier turns it on, an outline while
  it does not. A click switches one, and hovering says which tier it is. All are on in a new node.
  A node of a plugin StarVizion does not have says it is not installed and keeps its switches.
- **Pulling off.** Dragging a plugged piece's name off its slot pulls it off and leaves the slot empty, read as its
  default; let go on another slot or socket, it plugs in there. Right-clicking a slot also takes its piece off. × on a
  Synapse's slot removes the slot.
- **One "+ Synapse" button** adds an empty Synapse: its size and place, folded, the Vizlet's size and the socket.
- *Render and editor slice 13d, 2026-12-17 ([D48](DECISIONS.md#d48-the-synapse-node-engram-properties-box-outputs-box-fit-and-pixels)):*
  - **Kind tags.** After each node's title, in small spaced capitals as in Mockup E: DEVICE, SIGNAL (a YouTube
    field, until slice 13a made it PLUGIN), ENGRAM, SYNAPSE,
    VIZLET. They replace the PLAIN, MOTOR and SENSORY badges.
  - **Naming a new node.** + Synapse, + Engram, + Kinesis and + Glia open the new node's title for typing, its default
    name selected: typing replaces it, Enter or a click elsewhere keeps it, Escape keeps the default.
  - **Renaming on the piece.** A click on a piece's name (a drag still takes it or pulls it off) opens the name for
    typing, the same keys keeping or dropping it. A Signal's piece names the Signal on its device, a blank name giving it back its own (`Axis1`); an Engram's piece and a Synapse's drawing
    rename that item in this Vizlet (D44). A click on a
    filled slot renames the piece plugged into it.

The text below describes what slice 3 built; where it differs, the list above holds.

*Built 2026-12-05 (Render and editor slice 3, decided by Krondor):*

- **Opening.** Double-clicking a Vizlet's card in the LIBRARY opens it as a tab; × on a tab closes the tab, not
  the Vizlet. Until Vizlet windows are built (Render 4), the proof-of-concept Vizlet keeps a tab of its own.
- **Renaming.** Double-click a tab to type a new name: Enter or a click elsewhere keeps it, Escape drops it, and a
  blank name is ignored. The Vizlet node's Selected Node panel has the same name as an editable field. The file is
  renamed with it (*Krondor, 2026-12-05*).
  *Changed 2026-12-24 (Refactor slice 2):* a name that is blank, or that another Vizlet has, is refused wherever a
  Vizlet is renamed, and the old name stays. The reason shows above the graph, or above the cards in the LIBRARY,
  and in the Output Log. The Selected Node field keeps its name on Enter or a click elsewhere, not on every key.
  Capitals count: "Throttle" and "throttle" are two names (*Krondor*).
- **A new Vizlet** is called "New Vizlet 1", "New Vizlet 2" and so on, taking the lowest number no Vizlet has yet
  (*Krondor, 2026-12-05*), with a 300 × 300 window, always on top, not click-through,
  not locked, overlay on, capture window off, capture background transparent. Its author is empty until Global
  Settings exist. *Since Refactor slice 26c (2026-12-28, Alan, [D90](DECISIONS.md#d90-a-new-vizlet-opens-at-the-top-right-with-an-outline))* the window opens at the top right of the main
  monitor, 10 pixels in and clear of a taskbar, in place of (200, 200), and the next one further down and to the left while another is there. It has an
  outline, which the round button "Show outline" on the Vizlet node, the last one, switches off.
- **The toolbar's starting points:** **+ Synapse** is an empty Synapse (*since Render 13c; it replaced + Sensory
  Synapse and + Motor Synapse*); **+ Engram** is an orange Circle preset (20 across). New nodes are numbered within their Vizlet: "New Synapse", then "New Synapse 2"
  (*Krondor, 2026-12-24, Refactor slice 2*). Renaming a node to a name another node has is allowed. A node is added in the middle of the visible graph; a Signal where it is dropped.
- **The Vizlet node's lines are its layers**, the top one in front, with the socket under them. A Synapse let go on the node lands
  above the Engrams and under the other Synapses, an Engram at the bottom, whichever line it is let go on
  ([D74](DECISIONS.md#d74-a-neuronode-takes-any-number-of-drawings)). One that is there already is refused, and so are a Signal, a Kinesis, a Glia and a plugin. Taking a line off leaves its node on the graph.
- **Wires.** A wire the model refuses (wrong type, a loop) is never drawn: the reason shows
  above the graph and in the Output Log. *Since Render 13c an input already wired takes the new piece instead.* It is not listed in Problems, which holds only what still needs fixing.
  Right-clicking a pin, or clicking a wire twice, takes wires off.
- **Selecting.** A click selects a node and outlines it in orange; a click on empty graph space clears it.
  Ctrl+click adds a node or leaves it out, and a box dragged over the empty graph with Ctrl held adds the nodes it touches. Shift does the same
  (*Refactor slice 34a, 2026-12-29, [D75](DECISIONS.md#d75-cortexes-folding-part-of-a-graph-away)*). Dragging one of them moves them all. Selected Node shows the one picked last.
  A selected node lies in front of those that are not selected (*Krondor, 2026-12-29*). No node is moved aside for it, and a node being dragged stays in front until it is let go.
- **Cortexes** (*built 2026-12-29, Refactor slice 34a*)**.** Make Cortex, in the toolbar, puts the selected nodes under one name, which is open for typing. See [Cortexes](#cortexes).
- **Duplicate** (*built 2026-12-28, Refactor slice 38, [D97](DECISIONS.md#d97-a-node-can-be-duplicated-and-a-signal-dropped-on-another-takes-its-place)*)**.** Ctrl+D copies the selected nodes. A right-click on a node has
  Duplicate too, with Copy and Save to Library under it (*Refactor slices 42b and 42a*), and so has Selected Node, for one node. Above it that menu has Edit, for an Engram and a Synapse, and last Remove (*2027-01-01, [D123](DECISIONS.md#d123-the-title-bar-of-every-node-has-two-rows)*). Not a device or the Vizlet node. The copy lies just beside the original, is wired
  in the same way, and the copies are selected. A copied Synapse draws at once, 20 pixels to the right and down of the original.
  A Cortex is duplicated with all that is in it (*Refactor slice 34c, 2026-12-29*).
- **Copy and Paste** (*Refactor slices 34c, 2026-12-29, and 42b, 2026-12-30*) take a Cortex, or the selected nodes, to this Vizlet or another: Ctrl+C and Ctrl+V, Copy in the menu of a node or a Cortex, and Paste in the menu of the empty graph.
  For a Cortex see [Cortexes](#cortexes). Nodes keep their settings and the wires between them, and the device Signals that went into them come along, with the device's node if the Vizlet has none
  ([D97](DECISIONS.md#d97-a-node-can-be-duplicated-and-a-signal-dropped-on-another-takes-its-place)). What the first Vizlet showed goes in front in the other, in the order it had. An Engram, a Kinesis, a Glia or a plugin that was not selected stays
  behind, and a line above the graph names it. Not a device or the Vizlet node by itself.
- **The title bar** of every node has two rows, folded or open (*2027-01-01, [D123](DECISIONS.md#d123-the-title-bar-of-every-node-has-two-rows)*): the arrow, the name and the kind, and under them the buttons, with the node's piece at the right end.
  A node is as wide as its name needs until it is resized; made narrower, the name ends in "…" and the pointer on it shows it whole. The buttons are always there in full.
- **Remove** on the second row, and last in the node's menu, removes that node from this Vizlet's graph, with its wires
  ([D118](DECISIONS.md#d118-every-node-that-can-be-removed-has-a-cross)). Every node has one, folded or open, and so has a closed Cortex, which goes with all that is in it. The Vizlet node has none.
  A device and a plugin take their Signals off the Synapses too, as × on each does (*2027-01-01, [D124](DECISIONS.md#d124-the-signals-of-a-device-go-with-its-node)*). An unplugged controller keeps everything.
- **Delete** (or Backspace) does the same with the selected nodes. The Vizlet node cannot be deleted. Nothing in the User Library changes, but a node that was not
  saved there is gone once StarVizion closes. Until then [Undo](#undo-and-redo) brings it back, with its settings and wires. A line above the graph says so, except for a device, which has no settings to lose.
  *Alan, 2026-12-06 ([D35](DECISIONS.md#d35-build-picks-inputs-name-themselves-names-are-unique-files-carry-two-versions)):* items are deleted for good only in the Library view, and that is final once StarVizion closes ([Undo](#undo-and-redo) brings a Vizlet back until then); the
  Template Library can never be deleted or changed.
- **Zoom and place** (*built 2026-12-25, Refactor 26, [D61](DECISIONS.md#d61-the-graph-editor-input-sources-one-toolbar-row-a-folded-right-pane)*)**.** The zoom goes from 20% to 150%. Under the graph
  at the right are −, a picker that shows the zoom and sets it, + and **Fit all**. The mouse wheel moves the graph and Ctrl+wheel
  zooms ([D81](DECISIONS.md#d81-alans-answers-on-the-05-plan)); a tooltip on the zoom says so. A scroll bar shows while a node is out of view. Besides
  the user, only going to a node moves the graph (next point). It is fitted into view, at 100% at most, the first time it is opened, and again when the window
  changes size until the user moves it. Each Vizlet's zoom and place are kept in `ui-layout.json`.
- **Finding a node** (*built 2026-12-25, Refactor 26b, [D61](DECISIONS.md#d61-the-graph-editor-input-sources-one-toolbar-row-a-folded-right-pane)*)**.** Ctrl+F opens a field in the toolbar's row,
  for the graph in focus. It goes to the first node with the typed text in its name as the graph shows it, whatever the capitals, and
  says "2 of 5". Enter goes to the next one, Shift+Enter to the one before, round the end; Escape or × closes the field.
  Going to a node, from here or with "Show in graph" in Problems, selects it. The zoom stays. The graph moves only if a part of
  the node is out of view: the node then comes to the middle, or, if it is larger than the view, its top left corner shows.
  A node in a closed Cortex is found too: the Cortex opens, and stays open (*Refactor slice 34b, 2026-12-29*).
- Each Synapse shows its filled slots underneath (`colour = …`, then its setting slots, `Width = …`), an Engram the
  preset its shape was picked as (a Text box also its words).

**Every Vizlet has a live window.** There is no separate preview in the app: the Vizlet's own window on the desktop updates live as the user edits ("every change is reflected immediately; no OK, no Apply"). The mockup's "Vizlet Preview" view only simulates those windows, because a browser has no desktop.

### An Engram's Node

*Built 2026-12-24 (Refactor slice 4, [D67](DECISIONS.md#d67-an-engram-is-only-a-shape-and-its-look), [D80](DECISIONS.md#d80-rules-for-the-whole-interface)).*

- **Title bar** (*two rows since 2027-01-01, [D123](DECISIONS.md#d123-the-title-bar-of-every-node-has-two-rows)*)**:** its name and ENGRAM, and under them Edit, which opens the Engram's editor (*since Refactor
  slice 23a*), Remove, and its piece at the right end, folded or open. The node stays wide enough for these.
- **WHAT IT DRAWS:** Visible, the shape, its settings, and what only that shape has: for text the style (B, I), Direction (five picture buttons, *Refactor slice 46, 2026-12-31*), Lines align, Lines grow, whose
  arrows follow the Direction, and font, with the words on a Text box and only the Canvas switch on a Text canvas; a Line's end caps; a Grid's Style and Size, above
  its settings, of which only those they use are shown (*Refactor slice 24, 2026-12-28*).
- **LOOK:** Fill, Fill colour, Fill alpha, Outline, Outline thickness, Outline alignment, Outline style, Dash spacing, Outline colour
  (with "same as fill" once it has its own), Outline alpha.
- **Outline alignment and style** (*built 2026-12-26, Refactor slice 7a, [D67](DECISIONS.md#d67-an-engram-is-only-a-shape-and-its-look)*)**.**
  Alignment is three dots over a short upright line that stands for the edge, with the shape's inside shaded on its left: Inside,
  Centre and Outside, each named on hover. Style is three buttons, each with its line drawn on it: Solid, Dashed and Dotted. Dash
  spacing is a number box with its In Synapse switch. Alignment and style get theirs in slice 7b.
- **A click on a section's title folds it.** That is saved with the Vizlet. These two start open. With WHAT IT DRAWS folded, the
  shape's name and size are left.
- **STARCALC** (*built 2026-12-26, Refactor slice 22b, [D76](DECISIONS.md#d76-starcalc-in-both-editors)*)**:** the formula of the shape,
  read only, or a line that says why it has none. It starts folded. For a **Custom formula** the text is typed in Selected Node, and
  since slice 23b also in the StarCalc area of the Engram's tab; what is wrong stands under it in red, on the node too. The shape
  picker of a custom shape made from a preset says so: "Custom formula (from Star)".
- **Your value** (*slice 22b*)**,** the last row of a Custom formula's settings: type a name and press Add or Enter. The value gets a row
  with a box, a × that takes it away, and an In Synapse switch. A name that is taken or means something else is refused, with the reason.
- **Number boxes** are dragged left or right (2 points a step), stepped with the arrows at their end (held, they repeat) or the
  up and down keys, or clicked and typed in: Enter or a click elsewhere keeps the number, Escape the old one. A step is 1,
  or 0.05 for fractions; Shift makes it 10 times bigger, Alt 10 times finer.
- **Selected Node shows the same rows.** It also has what is not on the node: the effects. Overall
  opacity is on the Glia since Refactor slice 15a (2026-12-26), and the drop shadow since slice 15b.

- **Formulas in the boxes** (*built 2026-12-25, Refactor slice 6,
  [D67](DECISIONS.md#d67-an-engram-is-only-a-shape-and-its-look)*)**.** The numbers of WHAT IT DRAWS also take a formula on
  the Engram's other settings (`Radius * 2`, since slice 22a), and since slice 23e not on the Vizlet's size. The box then shows ƒ and the
  number it gives, red when the formula is wrong.
- **The chain between Width and Height** (*built 2026-12-27, Refactor slice 23f, [D87](DECISIONS.md#d87-a-lock-between-width-and-height-on-an-engram)*)**.** It sits on a line that joins the two
  boxes, on every shape that has both, and a click locks or unlocks them. Locked, a number typed in one changes the other in
  proportion, and a formula in one is followed by the other, whose box is then paler and cannot be typed in. It is grey while each box
  has a formula of its own, or one reads the other. Hovering it says which. The lines of the two in the StarCalc text do the same.
- **Points** (*built 2026-12-25, Refactor slice 22a, [D67](DECISIONS.md#d67-an-engram-is-only-a-shape-and-its-look)*)**.** A Line
  and a Path have a row for each point under their settings: Start and End, or P1, P2 and on, with a box for X, a box for Y and one
  In Synapse switch. Both boxes take formulas.
- **In Synapse** (*built 2026-12-25, Refactor slice 5,
  [D66](DECISIONS.md#d66-the-in-synapse-switch-and-the-synapse-properties-box)*)**.** Every property has a small switch at the
  end of its row, in a column with that heading. Settings picked from a list have one since slice 7b
  (2026-12-26): Outline alignment, Outline style, End caps, Lines align and Lines grow, since slice 24 a Grid's Style and Size, and since slice 46 a Text's Direction. A button on such a row in a Synapse
  gets the pickers Released and Pressed on a line under it.

### A Synapse's Node

*Built 2026-12-25 (Refactor slice 5, [D66](DECISIONS.md#d66-the-in-synapse-switch-and-the-synapse-properties-box),
[D72](DECISIONS.md#d72-one-kind-of-synapse-and-only-its-drawing-comes-out)).*

- **Title bar:** its name and SYNAPSE, and under them Edit, Remove, and its drawing's piece, the one thing that comes out. Edit opens the
  [Synapse editor](#the-05-layout), and so does a double-click on an empty part of the node. Until 2027-01-01 a node too narrow for Edit left it out
  (*slice 25a; ours*).
- **Synapse properties:** a row for each property the Synapse may change
  ([which, and what a Signal does there](signals-and-synapses.md#engrams-and-property-rows)). *Since slice 50b (2026-12-30, [D110](DECISIONS.md#d110-what-a-first-time-user-sees-has-to-work-as-it-looks))*
  the rows are in groups by the node they come from: the Engrams, the Kinesis, the Glia. Each is under a bar with that node's name and the colour of its title bar. A click folds the group; the bar then says what is in it and
  whether it is in use or has an error, and a Signal let go on it opens it. The Kinesis's folds by itself once, where a plugin and a Kinesis meet and no Signal is wired in. A row has its hole, its name in words
  (after it, on Position X and Y and Rotation a button that turns the Signal the other way, once there is one, and on Fill colour the colour), "New Square only" when it does not change every Engram,
  its first Signal, and at the right Fit / Pixels on Position X and Y and ƒ, which opens the formula. ƒ is red while the formula has
  an error. A colour row with an axis has the picked colour before ƒ, and one in degrees or
  pixels a box for how far the Signal goes (*[D95](DECISIONS.md#d95-a-signal-on-a-row-in-degrees-or-pixels-works-without-a-formula)*), which a node
  too narrow for it leaves out.
- **WHEN PRESSED** (*Refactor slice 39b, [D99](DECISIONS.md#d99-when-pressed-one-button-and-what-the-drawing-does)*): a group at the top that folds, there once an Engram is plugged in. Its row
  says "drop a button here", which a plugin's trigger is too (*slice 43a, D104*): Appear goes on with it first. With a button on it there are two small pictures, Released and Pressed, and six buttons, lit while on: Fill in, Change colour, Light up,
  Brighten, Grow, Appear. A grey one says why when pointed at. A row an effect fills says "when pressed" in place of a Signal, and has its Released and Pressed
  boxes. A button let go on the node beside the rows goes here too, and opens the group; an axis is refused. Folded, the title names the button.
  "Filled only" hides the group while it has no button. *Slice 44b ([D105](DECISIONS.md#d105-a-sound-is-an-engram-and-its-file-is-starvizions-own-copy)):* a trigger here plays the Audios on the Synapse. With only a controller's buttons
  there is a line under the effects, "⚠ Horn: stays silent". With only Audios on the Synapse the six are grey.
- **Many buttons on WHEN PRESSED** (*Refactor slice 40a, [D100](DECISIONS.md#d100-one-look-for-many-buttons)*): the row says "24 buttons" and is folded at first. Open, it has a line for each button, with its
  hole and its ×, which takes that button's copy along. More buttons are dropped on that row or anywhere on the node. The two pictures show one copy.
- **Arrange** (*Refactor slice 40a, [D100](DECISIONS.md#d100-one-look-for-many-buttons)*), under the six effects while there is a copy for each button: Ring, Row, Column and Grid, the one in use
  lit, and a line for each of its numbers: Radius; Spacing; Columns, Spacing across and Spacing down. A ring has the switch "Turn with the ring". Where the user typed an offset in the Multiplier box,
  or the buttons have places or Engrams of their own (D101), the four are grey and say why.
- **Released and Pressed** (*Refactor slice 39a, [D98](DECISIONS.md#d98-a-button-switches-a-row-between-a-released-and-a-pressed-value)*): a number, colour or list row that a button
  drives has two boxes on a line under it, or on two lines on a narrow node: number boxes with the unit, colour boxes or pickers. A value that follows the node
  is grey. Changed there, it counts in this Synapse only, and the × after Released puts the node's value back. The round button of Position X and Y
  swaps the two. Rotation, angles, bends and offsets keep their one box for how far the button goes.
- **DRAWING SIZE AND PLACE** (*Refactor slice 47, 2026-12-30, [D108](DECISIONS.md#d108-a-synapse-has-a-drawing-size-of-its-own)*) comes first under WHEN PRESSED, also without an Engram: Synapse Width, Synapse Height, Synapse X and Synapse Y, each with
  Fit or Pixels, and nine dots for the Anchor. *Since slice 49 ([D110](DECISIONS.md#d110-what-a-first-time-user-sees-has-to-work-as-it-looks))* it is open on a new Synapse, and shows also with "Filled only" on. A click on its title folds it (*2026-12-30, Alan and Krondor*). Selected Node has it too.
- **The Vizlet's size** (*Refactor slice 6; words since slice 49*) is under it, also with "Filled only" on: "The Vizlet is 600 x 300 pixels". What reads a number is in its tip. The number can be dragged onto an empty row, or its
  name typed in a formula. Nothing plugs into it. Selected Node has them under VIZLET SIZE.
- **Several Signals:** each further one has a line of its own under the row, with its hole and its ×.
- **Another Signal in its place** (*Refactor slice 38, [D97](DECISIONS.md#d97-a-node-can-be-duplicated-and-a-signal-dropped-on-another-takes-its-place)*)**:** a Signal of the same type dropped on the name of
  one, which gets a frame while it is dragged over, replaces it on every row of the Synapse, and the formula stays.
- **Nothing on the row:** the value from the Engram's node, in grey; several different ones with commas between. A row of the
  Kinesis or the Glia has the box of its node: a number box, the Glia's colour box, or the four buttons of Slide from. Changed
  there, the value counts in this Synapse only (*slice 17a, [D88](DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse)*):
  the row then says "only here", and a × puts the node's value back. A plain value typed as the formula shows
  the same way. A Signal, or the Vizlet's width or height, dropped on such a row takes its place.
- **GRADIENT** (*built 2026-12-27, Refactor slice 17c, [D88](DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse)*): with the
  Glia's gradient In Synapse, its rows are one group that folds, inside the Glia's and folded at the start: the bar, then Amount, Type, Angle, Stretch over (*slice 17d*) and the
  colours and places of the stops. On this bar a stop is dragged and its colour picked, for this Synapse only; it is not added or
  removed, and one with a Signal or a formula stays where the Glia has it. The folded title says "(in use)", or that a
  formula has an error. A Signal let go on it opens the group.
- **The Canvas row** (*built 2026-12-26, Refactor slice 14,
  [D72](DECISIONS.md#d72-one-kind-of-synapse-and-only-its-drawing-comes-out)*): under it, a button for each item switched on in
  the plugins plugged in, in its type's colour, or "Switch items on in the YouTube node to get their
  buttons here". Then "Canvas =" and its formula, open from the start, in a box of a few lines: a button let go there goes where it
  was let go, one let go on the row or clicked at the end. Under the box, what the running Vizlet shows now, or its error in
  red, or "Switch the Vizlet on to see what this gives".
  *Since 2026-12-30 (Refactor slice 50a, [D110](DECISIONS.md#d110-what-a-first-time-user-sees-has-to-work-as-it-looks)):* over the buttons stands "Click to add to the text", and a button is called "Chat History".
  Where a Text canvas and YouTube meet, an empty formula becomes `YouTubeChatHistory`. Without a formula the line says "Nothing to show yet: click a button above".
- **Filled only,** under the rows, shows only the rows with a Signal, a value or a formula, and no group without one. Clicked again it shows all. A
  piece let go beside the rows brings them all back.
- **Copies,** under that, once an Engram is plugged in (*2026-12-27, Refactor slice 20;
  [D73](DECISIONS.md#d73-copies-and-the-multiplier)*): a switch, and with it on the **Multiplier box**. A button for each Engram is
  dragged into the box or double-clicked, which starts a block, `Dot * 4`, with the 4 selected to type over. The buttons
  of the words (`copy`, `copies`, `column`, `columns`, `row`, `rows`, `spread`) go where they are let go, or to the cursor
  with a double-click. Enter starts the next line two spaces in. Under the box is what it gives, or the first mistake in
  red with its line number. Switched off with text in it, it says "off, the box is kept". Selected Node has the switch and the
  box under COPIES, without the buttons.
  *Since slice 41 ([D102](DECISIONS.md#d102-the-synapse-node-one-drop-zone-and-copies-that-fold))* it folds as the other sections do. Its title is the header, with the
  switch at the right end; folded, it says what the box gives, "10 Tunnel", or ⚠ and the mistake. Switching it on opens it, and buttons dropped on the
  Synapse leave it folded. Switched off there is only the title, without an arrow.
- **Under the box:** the notches of the Engrams and drawings, the Kinesis, the Glia and the plugins, each with a ×, and under
  them the drop zone, "drop here to attach" (*slice 41, D102*). An Engram, another Synapse's drawing, a Kinesis, a Glia or a
  plugin let go anywhere on it, by its name or as a wire, or a plugin's icon, joins the list in its place. A second Kinesis or Glia asks. A button or a trigger goes onto WHEN PRESSED,
  and an axis gets a row that moves the drawing, with a list on it: Left/right, Up/down or Rotation (*[D112](DECISIONS.md#d112-an-axis-on-the-drop-zone-gets-a-receptor)*). A card from the Library becomes a node on the graph, not attached.

### A Kinesis's Node

*Built 2026-12-25 (Refactor slice 9, [D69](DECISIONS.md#d69-kinesis-placing-and-moving)).*

- **Title bar:** its name and KINESIS, and under them Remove and its piece, in purple.
- **Its piece:** a cross, which goes into a Synapse. Anywhere else it is refused, with a message that says where
  it goes; so is an Engram dropped on a Kinesis.
- **TRANSFORM:** Position X and Y, each with "%" or "px" and its Fit / Pixels button, Rotation, Scale X and Y.
- **PIVOT:** nine dots, the pivot's lit, and X and Y to type, also outside the box. Then no dot is lit.
- **TRANSITIONS** and **ANIMATIONS** (*built 2026-12-26 and 2026-12-27, Refactor slices 11, 12 and 17a, [D88](DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse)*):
  Typewriter (letters/s), Fade in (s), Slide in (s), under it Slide from with the buttons L, R, T and B, and Leave same way, a
  tick box with no In Synapse switch; then Wave (px), under it Wave speed (per s), Shake (px) and Scroll long (px/s). An effect
  works by its value, 0 is off, and nothing is ever grey. Typewriter's and Scroll long's names say they work on text only when
  hovered. Each section has a line under it saying what it is for.
- Each number has its In Synapse switch, and the sections fold, as on an Engram's node. Selected Node shows the same rows.
- **A second Kinesis** let go on a Synapse asks "This Synapse already has a Kinesis. Reset it to defaults?", Yes or No. Escape is No.

### A Glia's Node

*Built 2026-12-26 (Refactor slices 15a and 15b, [D70](DECISIONS.md#d70-glia-effects)), with Opacity and the drop shadow, and 2026-12-27 with the gradient (slices 17b and 17c) the glow (slice 18a), the inner glow, the edge fade and the blurs (slice 18b), and 2026-12-29 with the blend mode, the tint, the pulse and the flicker (slice 19).*

*The names, percentages and order are Alan's of 2026-12-27 ([D89](DECISIONS.md#d89-outer-glow-and-inner-glow-one-side-each-0-to-100-and-the-order-of-the-glia)), built the same day (slice 18d).* The outer glow lights
only the outside of a shape and the inner glow only the inside, and every Engram has its own two, words too ([D92](DECISIONS.md#d92-every-engram-has-its-own-glows-and-words-have-both); *built 2026-12-28, slice 18e*). A Line, and a shape that is only a stroke, has no inner glow. The tooltip of Fill alpha on the Engram says that at 0 the shape has no fill, so without an outline it has no glow. A Synapse's rows of the Glia have the order of the groups below.

- **Title bar:** its name and GLIA, and under them Remove and its piece, in teal (the mockup's `#14514a`).
- **Its piece:** a diamond, which goes on a Synapse's "drop here to attach". Anywhere else it is refused, with a
  message that says where it goes; so is an Engram dropped on a Glia.
- **OPACITY AND BLENDING:** Opacity, as a percentage; 100% is solid. Under it Blend mode (*slice 19*), four buttons, two by two: Normal, Add, Screen and
  Multiply. On a Synapse the row is called Blend mode and has a list that opens.
- **OUTER GLOW** (*slice 18a, as GLOW*): Amount (0 to 100%; 0 is no glow), Colour and Size (px). Colour says "as Engram" until one is
  picked in its box, and the button "as Engram" goes back to that. On a Synapse the rows are called Outer glow, Outer glow colour and
  Outer glow size.
- **INNER GLOW** (*slice 18b*): Amount (0 to 100%; 0 is none), Colour (a colour box, with its alpha) and Size (px). On a
  Synapse the rows are called Inner glow, Inner glow colour and Inner glow size.
- **DROP SHADOW** (*slice 15b*): Alpha (a percentage; 0 is no shadow), then, set in under it, Offset X and Offset Y (px), Blur
  (px, *slice 18b*; 0 is sharp) and Colour (a colour box). On a Synapse the rows are called Shadow alpha, Shadow X, Shadow Y,
  Shadow blur and Shadow colour.
- **BLUR** (*slice 18b*): Amount (px; 0 is sharp), for the whole drawing but not its outer glow and its shadow. On a Synapse the row is
  called Blur.
- **GRADIENT** (*slice 17b*): Amount (a percentage; 0 is no gradient), the bar with its stops, Type (Linear, Radial), Angle in degrees and Stretch
  over (*slice 17d, [D103](DECISIONS.md#d103-a-gradient-can-lie-over-the-whole-vizlet)*): Shape, or Vizlet, where the gradient stays in place. A
  click on the bar adds a stop; a stop is dragged to move it, dragged down off the bar to remove it, and clicked to pick its
  colour. The start and the end stay. One In Synapse switch at the top
  of the group hands all of it to the Synapse (*slice 17c*). On hover a stop says its number, which formulas name it by.
- **EDGE FADE** (*slice 18b, its own group since 18d*): Amount (px; 0 is none). On a Synapse the row is called Edge fade, after the
  group GRADIENT.
- **COLOUR TINT** (*slice 19*): Amount (0 to 100%; 0 is none) and, set in under it, Colour (a colour box, with its alpha). On a Synapse the
  rows are called Tint amount and Tint colour.
- **PULSE AND FLICKER** (*slice 19*): Pulse amount (0 to 100%; 0 is none), set in under it Pulse speed (0 to 10 per s), and Flicker (0 to
  100%; 0 is none). The rows on a Synapse have the same names. The line under them warns that strong flicker and fast pulses can trigger seizures.
- **An effect works by its value** (*slice 17a, [D88](DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse)*),
  and nothing is ever grey. Each In Synapse switch only gives the Synapse a row. A new Glia has nothing switched on. All groups
  start folded, and a folded one says "(in Synapse)" while a switch in it is on.
- **A second Glia** let go on a Synapse asks "This Synapse already has a Glia. Reset it to defaults?", Yes or No, as a second
  Kinesis does. Yes puts its numbers back and keeps its switches. The one let go leaves the graph unless another Synapse has it.
- It can be resized as every node can (D82), saved to the Library as a "Glia" card ("Gives a drawing its effects"), and every
  change to it is undone with Undo. Selected Node shows the same rows and what it feeds.

### Right Panel: Selected Node

> **Replaced for 0.5** by editing on the node and in the Engram and Synapse editors ([D61](DECISIONS.md#d61-the-graph-editor-input-sources-one-toolbar-row-a-folded-right-pane), [D66](DECISIONS.md#d66-the-in-synapse-switch-and-the-synapse-properties-box) to [D70](DECISIONS.md#d70-glia-effects), [D76](DECISIONS.md#d76-starcalc-in-both-editors)), in slices 7, 9, 11, 15, 17, 22, 23 and 25 of the [refactor brief](build-plan/refactor.md). What follows is how the app works until then. Do not build more of it. The tab stays, shows the same rows and values as the node, and starts folded.

Edits whatever is selected on the graph:

- **Signal:** read-only. Source, Signal number, type, range (−1..1 or off/on) and live value.
- **Synapse:** *since 2026-12-25 (Refactor slice 5):* its name, its **Variables**, and one formula field for each property row. The lists of pins are gone. *Before:* a Synapse with an Object pin has **What it changes**: one formula field each for X and Y (*on the Kinesis since Refactor slice 9*; each with a Units dropdown: Normalised or Pixels; *called Fit and Pixels, a button on the X and Y rows, from Render 13e, D48*), Rotation, Colour, Glow, Opacity and Text, then one for each setting of the shapes on its Object pins (*D33, 2026-12-06*), showing "keeps Engram value" while blank. *Krondor, 2026-12-21:* Text is a field only while a Text Engram reaches the Synapse (or its slot holds a formula); otherwise the row says that only a Text Engram draws words. On the Synapse node, a Text Engram's Text row is a main row after X, Y and Colour, never behind "+ More". Below it, an optional **Script**, run before the slots. Both follow [Expression Editing Design](#expression-editing-design) below. **Double-clicking a Synapse** opens the **Synapse editor** for longer scripts (the Synapse's locals, D29); simple formulas stay typed on the node or in this panel. *Alan, 2026-12-06 ([D34](DECISIONS.md#d34-panels-dock-tab-or-tear-off-the-synapse-editor-is-script-only)):* the Synapse editor is **script only** (no Visual mode). It shows the inputs with their live values, the locals and slot formulas in large boxes with syntax colouring and error marks, the live result of each line, and a side list of **blocks** (functions and snippets with short descriptions); double-clicking a block or dragging it in inserts it at the text cursor with fill-in placeholders (`clamp(value, min, max)`).
- **Engram:** **What it draws** (shape, picked from the preset library, with its settings and, for advanced users, its formula; a Path's points placed in a small drawing area: *D33, 2026-12-06*), **Used by** (the Synapses it feeds, read-only), **Look** (fill, outline thickness, colour or a gradient, opacity, shown; the gradient editor is a bar with up to 5 stops, whose arrows are clicked to pick a colour, dragged to move and deleted to remove: *D33*) and **Effects** (glow, glow colour, edge fade, edge line, edge colour). These are base values; it has no pins. *Since Refactor slice 18a (2026-12-27)* there are no Effects here: they are on the Glia.
- **Plugin** (*Refactor slice 13b, 2026-12-26*): the plugin's name and version, then the same groups and rows as on its node (each item's value live, a Showing's seconds or a history's lines, and its In Synapse switch), changed there too, and **Save to Library**. A plugin StarVizion does not have says it is not installed.
- **Vizlet node:** its name (editable), the drawings plugged into it top to bottom, and a link to the Vizlet Window tab.

*Built 2026-12-05 (Render and editor slice 10, decided by Krondor). What it says of outputs and of editing the pins in this
panel went with Refactor slice 5; an input is renamed or removed on the node:*

- **An input has a label and a variable.** The label is any text and is what the node shows; the variable is the
  StarCalc name the Synapse's formulas read it by ([Synapses](signals-and-synapses.md#synapses)). A new input's
  variable is made from its label as one word with capitals ("Left Stick X" → `LeftStickX`; *Alan, 2026-12-06,
  D33 and his build Pick 2*; Render 10 built camel case, `leftStickX`, and Model slice 5 changed it on 2026-12-11), with a number added if the name
  is taken or reserved. *Alan, 2026-12-06 ([D35](DECISIONS.md#d35-build-picks-inputs-name-themselves-names-are-unique-files-carry-two-versions)):* wiring a Signal onto the Synapse creates the input with
  the Signal's label, and renaming the label renames the variable until a formula uses it; slice 10 built the
  variable as fixed from the start, which is to change. Outputs have a label only: nothing reads an
  output by name, a wire carries it. Locals have one name, which is their variable.
- **Every field is checked as it is typed:** an input's variable (the StarCalc name rules), its default (a value of
  the input's type, which may name nothing), each local and each output, the error shown under the field. Slots are
  checked the same way, against the Engrams that reach the Synapse (2026-12-12, Render slice 5a).
- **Variables** are listed as rows, `name = expression`, each able to use the inputs and the Variables above it. The
  Synapse editor comes later (D34: script only, no Visual switch).
- **Removing a pin, or changing its type, takes its wires off.** Only this Vizlet uses the Synapse
  ([D44](DECISIONS.md#d44-nothing-is-shared-live-between-vizlets)). Removing the last Object pin also takes off the Draw output's wires. A new type resets
  an input's default to that type's unset default.
- *Replaced by [D33](DECISIONS.md#d33-engram-shapes-are-formulas-synapses-drive-their-settings) (no Bar type, no fill slot): shape settings show for the shapes that reach the Synapse.* **The fill slot** shows while a Bar Engram reaches one of the Synapse's Object pins (straight, or through other
  Synapses' Draw outputs), and also while it holds a formula, so a stored formula never disappears.
- **Colours** open the [Colour Picker](#colour-picker) (since Refactor 7c, 2026-12-26; before, egui's own colour
  button).

*Built 2026-12-11 (Model slice 5, Krondor), until the Engram editor (a Render slice). Since Refactor slice 5 the slots listed
are the Synapse's own five and the properties switched on:*

- **A Synapse's slots:** X and Y, each with its Units dropdown, Rotation, Colour, Glow, Opacity and Text, then
  **Shape settings**: `Fill` and every setting of the Engrams reaching its Object pins (straight or through other
  Synapses' Draw outputs), each name once, plus any setting slot that holds a formula, so a stored formula never
  disappears.
- **An Engram's What it draws:** a list of every preset; picking one switches the shape. Below it, one row per
  setting by its formula name (a number or an on/off box), a Text box's words, the font and alignment of text, a Line's end caps.
  Each number field has a range (*code-integrity review, 2026-12-12*): counts 3 to 100 (Tick marks 0 to 100; a Grid's columns, rows and rings 1 to 100, spokes 0 to 100, subdivisions 0 to 20),
  angles −360 to 360, Top point position −1 to 1, Width-to-height ratio 0.05 to 20, Top offset and Bend amount
  −10,000 to 10,000, every other length 0 to 10,000; a value that is not finite is refused. **Look:** the rows of [the Engram's node](#an-engrams-node) (*before Refactor slice 17b* also a gradient's stop
  colours, which are on the Glia now), opacity. Visible is the first row of What it draws. **Anchors** are shown read-only until the 9-dot grid.

### Vizlet Window Panel

*For 0.5 this tab stays, in the folded right pane, and was completed on 2026-12-25 (Refactor 26). The list of HoloFrames was added on 2026-12-31 (31b), "Showing and hiding" (31d) and "When to show" (31e) the same day. File name goes with the files (slice 3).*

The window itself (the same panel as in the Library):

- **Identity:** name, tags; ID and file name read-only.
- **Size and position.** Position also changes when the window is dragged on the desktop (unless locked). Size is set here and on the Vizlet node; Vizlet windows have no OS resize handles.
- **Window kinds:** only **Capture window** has a switch: a Vizlet has one window, so one for Overlay would do nothing (Alan, [D81](DECISIONS.md#d81-alans-answers-on-the-05-plan)). Before that it was two switches, **Overlay** and **Capture window**, either or both, per [Vizlet Windows](vr-overlay.md#two-kinds-of-vizlet-window) (D18). With Capture window on: its background, transparent (for Desktop+) or a solid colour (black by default, for keying in OBS). On Linux, with Always on top on as well, a line under the switch says that a game filling the screen covers the window, and the Vizlet node's Always on top tooltip says so too ([D52](DECISIONS.md#d52-on-linux-windows-open-through-xwayland-an-always-on-top-overlay-has-no-window-manager)).
- **Behaviour:** always on top; **click-through**, a state (the mouse passes through to the game; turn it off here to drag or right-click the window); **locked**, a position property (the window cannot be moved). Two separate switches (*Alan, 2026-12-04*). Each round button on the node is green while it is on and white while it is off. Before them and a line are **Follow HoloFrame** and **Open when StarVizion starts** (D49), which is grayed out while the Vizlet follows its HoloFrames ([D125](DECISIONS.md#d125-a-vizlet-follows-its-holoframes-or-its-own-buttons)). Also **Show outline** (*Refactor slice 26c, 2026-12-28*): a thin line just inside the window's edge, over everything in it, which OBS and the headset show too. The pictures on cards do not have it.
- **Member of:** a list of all HoloFrames, those this Vizlet is in ticked. A click puts it in or takes it out, and the list stays open. "No HoloFrame" when it is in none. **+ New HoloFrame…** at the end makes one with this Vizlet in it, and the user stays in the editor. While the Vizlet follows a HoloFrame with a show/hide trigger, that and "When to show" both have to say "show" ([D113](DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them)).
- *Built 2026-12-12 (Render and editor slice 5a, Alan):* always on top, click-through and locked; the rest is slice 11.
- **Showing and hiding** (*31d, 2026-12-31*): how the Vizlet goes when it is hidden and comes back: **None**, **Fade** or **Slide**, and for Slide the side, **Left**, **Right**, **Top** or **Bottom**. **Seconds** is how long it takes each way, 0.1 to 5. **Try** hides the Vizlet and shows it again, and is grey while the Vizlet is OFF.
- **When to show** (*31e, 2026-12-31*): **Always**, **Show while** or **Hide while**, and for the last two a tick box for each lasting state of each plugin ([Showing and Hiding by a State](#showing-and-hiding-by-a-state)). While none is ticked, a line says so, and the Vizlet is always shown.

### The HoloFrame Editor

*Krondor, 2026-12-31 ([D113](DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them)). Built 2026-12-31 (Refactor slices 31b and 31e).*

A HoloFrame has an editor of its own, similar to the Vizlet Editor: a tab in EDITOR with a graph. A double-click on the HoloFrame's card opens it, or **Edit** in the card's "···" menu. There are no devices, Synapses, Engrams or other nodes in it, so the toolbar's buttons for those are grey.

- **The HoloFrame's node,** on the right, as the graph runs from left to right ([D117](DECISIONS.md#d117-the-holoframe-editor-runs-from-left-to-right)): on its title bar its name, which a double-click renames, and the badge **OFF** or **ON**, with **hidden** beside ON while it is hidden. On the bar's second row are the same buttons as on the card: power, play, and **Hide** or **Show** ([D123](DECISIONS.md#d123-the-title-bar-of-every-node-has-two-rows)). Below the bar is how many Vizlets are in it, and, while a plugin is in it, **Show while** and **Hide while**. It cannot be removed.
- **A node for each of its Vizlets,** left of the HoloFrame's and joined to it by a plain line: the Vizlet's picture and name, and **Remove**. A double-click opens that Vizlet's own tab. What is on the graph is in the HoloFrame.
- **A node for each plugin in it,** left of the HoloFrame's and joined to it by a plain line: the plugin's name, a tick box for each of its lasting states, and **Remove**. The ticked states show or hide the HoloFrame's Vizlets ([Showing and Hiding by a State](#showing-and-hiding-by-a-state)). If it has only one state, that is ticked as it is put in.
- **The left pane, Plugins and Vizlets,** lists the plugins that have a lasting state, and below them all the user's Vizlets by name. Drag one onto the graph, and its node is where it was dropped, or click its **+**, and it goes below the others. One that is in the HoloFrame already has a ✔. There is no right pane.
- **Taking one out:** **Remove** on its node, the same as in a Vizlet's graph, or a click on the node and then Delete. The Vizlet is not deleted. A plugin's ticked states go with it, and a line above the graph says that Undo brings them back.
- **Nodes stay where they are dragged.** Putting in, taking out, renaming and each drag are one Undo each.
- **The tab** has the HoloFrame's name, which a double-click on it renames too. It closes when the HoloFrame is deleted, and is open again after a restart.

## Bottom Bar

**Output Log** and **Problems** each open the same drawer above the bar. The Library button and its drawer went in Refactor slice 27 ([D60](DECISIONS.md#d60-the-start-screen)).

- **Output Log.** A time-stamped record: devices found or lost, plugins loaded, HoloFrames switching on game mode, saves, errors. It shows what StarVizion logs through `tracing` (D19). *Built 2026-12-04:* every `tracing` event at INFO or above, the same lines the console shows, with the time of day in UTC; the last 1000 lines are kept, errors and warnings coloured.
- **Problems.** Only what needs fixing now, each with "Show in graph": a device a Vizlet uses is unplugged *(built 2026-12-25, Refactor slice 3b: one quiet line for each device, naming the Vizlets that are on and use it)*, a plugin failed to load, a StarCalc script has an error (the Synapse keeps its last good output until fixed). The button shows a count. *Built 2026-12-12 (Render and editor slice 5a, Alan):* a plain list of the StarCalc errors in the Vizlets that are on, each with its Vizlet, Synapse and field, and the count; *"Show in graph" built 2026-12-25 (Refactor slice 26b):* it opens the Vizlet's tab, selects the node and brings it into view. An unplugged device has one button for each Vizlet that uses it. A node that could not be read is not on the graph, so its button only opens the tab. A line with nothing to open, such as a device's name that could not be read, has no button. Plugins come with the Plugin node.
- **Readout.** On the right: Synapse evaluations and window redraws in the last second.

### Live Vizlet Context Menu

Right-clicking an active Vizlet's own overlay window — the floating window itself, on the desktop, not anything in StarVizion's main window — opens a small context menu: **Edit** (opens the Vizlet as a document tab in the Editor), **Lock/Unlock** (same state as the Vizlet Window panel's Locked switch above — a locked overlay can't be dragged), and **Close** (deactivates it, same as the on/off button on its Library card). This is the live window's own menu, separate from the Library card's "more" menu — the two happen to share Edit and Close, but the card's "more" menu also has Delete (removing the Vizlet entirely), which has no place on the live window's menu since deleting a Vizlet that's still running isn't a sensible action from that surface.

*Built 2026-12-05 (Render and editor slice 4):* Edit opens the Vizlet's tab, switches to the Editor and brings the main window forward. Closing the window from the operating system (Alt+F4) switches the Vizlet off, like Close. *Since 2027-01-02 neither does for a Vizlet that follows its HoloFrame, and Close is grayed out ([D125](DECISIONS.md#d125-a-vizlet-follows-its-holoframes-or-its-own-buttons)).* A dragged window's position is saved, except on Linux without XWayland, where a window can neither place itself nor learn where it is (D52).

## Expression Editing Design

*Since Refactor slice 5 (2026-12-25) "locals" are called **Variables**, a Synapse has no outputs, and "slots" are its property rows ([D66](DECISIONS.md#d66-the-in-synapse-switch-and-the-synapse-properties-box), [D72](DECISIONS.md#d72-one-kind-of-synapse-and-only-its-drawing-comes-out)). The larger editing surface is the StarCalc area in the Engram and Synapse editors ([D76](DECISIONS.md#d76-starcalc-in-both-editors)). The two principles stand.*

This applies wherever StarCalc is typed: a Synapse's Variables and property rows, in the right panel's Selected Node tab and the Synapse editor.

Expression editing in StarVizion is designed around two principles, both drawn from the graphing-calculator UX pattern popularized by Desmos:

1. **Every field is live.** Typing in an expression field immediately evaluates and updates the Vizlet. There is no submit action. Invalid expressions are flagged inline (a visual error indicator) without disrupting other fields or closing anything.
2. **Expressions build on each other.** A Synapse's Variables appear as a vertical list above its property rows, matching a model where values are defined in one row and referenced in the next. The layout reads top to bottom — Variables first, then property rows — and each row can reference anything defined above it.

The expression editor is not a modal dialog — it is a persistent panel within the editor UI that does not block interaction with the rest of the editor and does not dismiss when the user clicks elsewhere. Whether it is docked, floating, or collapsible is an implementation detail; what is required is that it stays open without the user having to fight it.

Each expression field has a control that expands the field into a larger editing surface with: the expression text in a larger input area; a clickable list of all available variables (inputs, Variables, time variables and, in a property row, `engram.` values); a clickable list of available functions; a live current-value readout; and a valid/invalid indicator. The specific layout of this expanded surface (inline expansion, side panel, or popover) is an implementation detail.

## Colour Picker

*Built 2026-12-26 (Refactor 7c), with the saved swatches first.*

*Alan, 2026-12-05 (D29).* Clicking any colour box opens one dialog:

- a **palette** of saved colours, to pick from at once
- **one** way to dial a colour: a colour wheel with a brightness bar, plus RGB, HSL and hex fields
- **Add to palette**, which saves the dialled colour
- **OK**, which applies the colour to whatever was being edited (Cancel leaves it as it was).

Colours are stored as `#RRGGBBAA` (D29); the picker hides that.

**How it is built** (Refactor 7c, plan approved by Krondor, 2026-12-26; all **(ours)**, so Alan can change it):

- **Every colour box opens it:** fill, outline, the stops of a Glia's gradient, the colour picked on a Synapse's colour row, a capture
  window's background, and the Glia's glow colour (*slice 18a*), inner glow colour (*slice 18b*) and shadow colour (*slice 15b*), on its node, in Selected Node and on
  their Synapse rows.
- **Nothing changes until OK.** The Vizlet is not changed while a colour is dialled; the dialog shows the new colour over
  the one it had. Escape and a click beside the dialog are Cancel. OK is one step of Undo.
- **The palette** is a line of saved colours at the top, there even while empty so the dialog does not move when the first
  is added. A click dials a saved colour; a double-click picks it and closes the dialog. **Add to palette** becomes
  **Remove from palette** while the colour dialled is saved, which is how a colour is taken out. The palette is the user's
  own, the same in every Vizlet, and kept in `settings.json` beside the theme, not in the database (D77).
- **The wheel** has the hue around it, red to the right, and saturation from its middle out; the bar beside it is the
  brightness. RGB are 0 to 255, H is 0 to 360 and S and L 0 to 100, each in the number box the nodes have ([D80](DECISIONS.md#d80-rules-for-the-whole-interface)). The
  hex field takes `#RRGGBB`, with or without `#`.
- **Alpha:** where a colour has its own alpha box (fill and outline, slice 4, and the capture background, which is opaque),
  the picker leaves the alpha alone and saves colours to the palette without one. A colour with no alpha box (the stops of a
  Glia's gradient, its glow and its inner glow) gets an A field, 0 to 255, and the hex takes `#RRGGBBAA`. The Glia's shadow colour has
  Alpha as its box (*slice 15b*), so the picker leaves its alpha alone.
- A grey or black keeps the hue that was dialled, so the wheel's marker does not jump.

## Global Settings

*Built 2026-12-25: for 0.5 the dialog holds the theme and the switch for the moving dashes, kept in `settings.json` (slice 26a, [D62](DECISIONS.md#d62-settings-and-themes)), which also keeps the colour picker's palette (slice 7c), the overall volume and mute (slice 44b), and how many backups are kept (slice 37a). The two storage folders go with the files (slice 3, [D77](DECISIONS.md#d77-everything-the-user-makes-is-in-one-database)). The rest is not part of 0.5.*

**Text size** (*Refactor slice 54, 2026-12-31, [D115](DECISIONS.md#d115-small-text-is-larger-and-the-whole-application-has-a-text-size)*), under the theme: seven buttons from 90 to 150%, 120% at first. It enlarges everything in the main window, and changes neither the window's own size nor what a Vizlet's window shows. Ctrl and + or − go one step and Ctrl and 0 goes back to 120%, wherever the pointer is. What does not fit in the dialog scrolls, with **Close** and the × beside the title, which does the same (*Alan, 2027-01-01*), always in view. At 100%, small text is 13 points and all other text 14 (*since 2027-01-01, [D122](DECISIONS.md#d122-text-on-the-nodes-is-larger-and-its-grays-are-lighter)*).

**Updates** (*Refactor slice 52, 2026-12-31, [D114](DECISIONS.md#d114-packages-releases-and-updates)*), above Backups: the version you have, **Look for a new version at start**, and **Also offer beta versions**, which is grey while the first is off. A change counts at once. A StarVizion that was built by hand has no such section.

**Statistics** (*2027-01-01, [D119](DECISIONS.md#d119-starvizion-counts-its-installations)*), between Updates and Backups: **Count this installation**, on at first. Resting the pointer on it says what is sent. A StarVizion that was built by hand, or was started with a data folder of its own, has no such section.

**Backups** (*Refactor slice 37a, 2026-12-29, [D78](DECISIONS.md#d78-after-05-export-import-and-backups); the picks are ours, so Alan can change them*). A section of the dialog, not a window of its own, by [D80](DECISIONS.md#d80-rules-for-the-whole-interface):

- **Automatic:** how many of the backups StarVizion makes by itself are kept, 1 to 99, 7 at first.
- **Back up now** makes one of the user's own. It is grey while one is being made, while nothing is saved, and while the user has made nothing.
- **The list,** newest first: when, automatic or yours, and its size. One the user gave another name shows that name. Resting the pointer on a line says where the file is, and a click opens it.
- **One that could not be made** is said here and in Problems, with why.
- **A backup opened** (*Refactor slice 37b, 2026-12-29*) takes the place of the settings in the dialog, with **‹ Back**. It lists the Vizlets, what is in the Library, and the names of devices as one line.
  Each has **Put back**, or **Put back a copy** if it is still there. What was put back, or why it was not, is said above the list.
- **Put back** on a HoloFrame asks on the same page if windows that are on would close, and names them.
- **Put everything back…** asks on the same page. The dialog cannot be closed until it is done. The tabs of Vizlets that are in the backup too stay open.

Opened from the settings gear in the top bar: Vizlet storage folder (default: StarVizion's per-user application data folder), keyboard capture opt-in (off by default, [D5](DECISIONS.md#d5-keyboard-capture-is-opt-in)), theme, default node opacity, and an attribution name that appears as the `author` field in new Vizlet files. Grid snapping and alignment guides, which served the old editor's canvas, are dropped (*Alan, 2026-12-04*); Vizlets do not snap on the desktop ([Vizlets and the Node System](vizlet-and-node-system.md#user-interaction-with-a-live-vizlet)).

---

## Showing and Hiding by a State

*Called Mode-Based Visibility until 2026-12-31. Built that day (Refactor slice 31e, [D113](DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them)). OFF means there is no window. Shown and hidden are about a Vizlet that is ON ([the words](holoframes-and-persistence.md#holoframes)). This is about show/hide triggers, not about events such as a raid, which play an animation inside a Vizlet.*

A lasting state from a plugin, such as "on the star map", can hide a Vizlet that is ON and show it again. It is set for one Vizlet in the [Vizlet Window panel](#vizlet-window-panel), and for a HoloFrame in [its editor](#the-holoframe-editor). It is not a setting of a node in a Vizlet.

- **Show while:** shown while any of the ticked states is on, and hidden otherwise. **Hide while:** the other way round.
- **Both have to agree.** A Vizlet with a trigger of its own that follows HoloFrames is shown when its own says "show" and at least one HoloFrame that is ON does.
- **The user's Hide wins** over a HoloFrame's trigger, until they click Show.
- **A change counts once it has lasted a quarter of a second,** so that nothing flickers when a state comes and goes. What is turned ON while it is to be hidden is hidden from the start.
- **Why it is hidden:** hovering over "ON, hidden" on a Vizlet's card names its own trigger or the HoloFrames that hide it.

### Where States Come From

StarVizion itself knows nothing about any game. Every on/off item of a plugin that lasts is a state, and the plugin's description names it ([Plugin Development](plugin-development.md)). Today that is only **Connected**, of YouTube and of Twitch. Without a signal, such as without the plugin, everything that is ON is shown.

### Elite Dangerous Modes (v1, via the Elite Intel plugin)

*Since 2026-12-31 (D113): Elite Intel and FrameShift Command will have the game's state, and a small Elite Dangerous plugin of its own will send it, so that neither is needed. The table is from before and is checked again when that plugin is made.*

Mode detection starts with one game, Elite Dangerous: Odyssey, from its journal events:

| Mode | Detection Method |
|---|---|
| Ship — Normal Flight | Journal load event with no other mode active |
| Ship — FSS Scanner | Journal jump/FSS-mode-entry event |
| Ship — Detailed Surface Scanner | Journal surface-scan-complete context |
| SRV | Journal touchdown/SRV-launch events |
| On Foot | Journal disembark event |
| Docked / Station | Journal docked event |
| Supercruise | Journal supercruise-entry event |

**Modes Alan wants as per-Vizlet checkboxes** (*Alan, 2026-12-05, D29*), wherever Elite Intel can detect them:

- Main modes: **Ship, SRV, On foot**.
- Also: SRV turret, Multi-crew, Camera mode, Galaxy map, System map, FSS, DSS, Colonisation placement, Supercruise
  vs normal flight, Hyperspace jump, Analysis vs combat, Docked and landed (at a station, and on a planet if
  detectable).
- Not wanted: Fighter (it is the same as a ship), looking at panels, General.
- To check: which modes apply in a fighter, the Nomad and the Rhino (multi-crew).

Each state is saved by its plugin's id and its own, exactly as the plugin gives them; StarVizion never names a game
mode itself (D29).

Mode detection is best-effort. If the plugin stops reporting, or the mode is ambiguous, Vizlets that are on are shown.

### Showing and Hiding Never Closes a Window

*Krondor and Alan, 2026-12-31 ([D113](DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them)).* This is for a Vizlet that is ON and is shown or hidden: by its [HoloFrame](holoframes-and-persistence.md#holoframes), which the user hides with its **Hide** button (built 2026-12-31, Refactor slice 31d), or by a state from a plugin, its HoloFrame's or its own (31e, the same day). The user turning it on or off is something else: that opens or closes the window at once.

- **The window stays open, with the same size and place.** Closing or resizing it would make OBS and Desktop+ lose what they capture.
- **Hidden is completely transparent,** and click-through is on for as long, also when it is off in the Vizlet's settings. The setting itself does not change **(ours)**. OBS and Desktop+ still have the window.
- **It can be animated:** a fade in and out, or a slide to one of the four sides, set on the Vizlet ([Vizlet Window Panel](#vizlet-window-panel)). A HoloFrame only says "show" or "hide". A slide moves the drawing, its background and its outline inside the window **(ours)**.
- **A hidden Vizlet is silent** (Krondor, 2026-12-31): its sounds fade out and in with its picture, over the same time, and go on unheard in between.
- **Nothing is drawn while it is hidden.** Shown again, it shows what is true then.
- **Every Vizlet's window has a title of its own,** the Vizlet's name, as OBS and Desktop+ find a window by its title. So capitals do not make a different name for a Vizlet, and none can be called "StarVizion", as the main window is.

### Turning It On or Off by Hand

The user can turn a Vizlet on or off at any time, whatever the state is: with its HoloFrame while it follows one, and otherwise with its own button ([D125](DECISIONS.md#d125-a-vizlet-follows-its-holoframes-or-its-own-buttons)).

## Cortexes

*Alan, 2026-12-22 and 2026-12-23 ([D75](DECISIONS.md#d75-cortexes-folding-part-of-a-graph-away)). They replace the groups of [D27](DECISIONS.md#d27-graph-groups), and have no relation to CortexUnit, which stays dropped (D23).*

A Cortex is a part of a graph under one name. It draws nothing itself and has no settings, so making one or taking it away changes nothing in the Vizlet.

- **Making one** (*built, Refactor slice 34a*)**.** Select two nodes or more and press **Make Cortex**, which says how many it would take. The Vizlet node stays outside. A node is in one Cortex at most, and a Cortex is not in another.
- **Its frame** (*built, 34a*) lies behind its nodes and goes around them as they move and grow. Its title bar has the name, which a double-click renames, and under it **Collapse** (*34b*) and **Ungroup**, which takes the frame away and leaves the nodes and their wires. A drag on the bar moves all its nodes.
- **Delete** on a selected Cortex deletes its nodes too.
- **Closed** (*built 2026-12-29, Refactor slice 34b*)**,** by Collapse or a double-click on the frame's bar, it is one box in place of its nodes: its name, a small live picture of what goes out of it, and how many of each kind of node are in it. **Expand**, or a double-click on its bar, shows the nodes again, laid out as they were. It has no settings, and is moved and resized as any node; moving it moves its nodes along. If a device in it is missing or unplugged, or Signals wait for a match, the title says so, such as "1 missing".
- **Its pieces:** each wire that passes its edge has one, in on the left and out on the right. One at the left is named after the node it goes to, and the property row if that node takes several: "Move Marker: Position X". A Signal dropped on it takes the old one's place; pulled off, the wire and the piece go. One at the right plugs in wherever the piece on its own node could go. A drawing that is plugged in nowhere has a piece too.
- **Something let go on the box beside its pieces** opens it, and a line says to drop it where it goes.
- **An empty place** (*built 2026-12-29, Refactor slice 34c*) in a closed one has a dashed piece at the left, with the same name as before: an input of a Synapse that nothing feeds, which counts as 0 or off and keeps its formula, or a notch without an Engram. A Signal or an Engram dropped on it fills it.
- **Copying one** (*34c*)**.** A right-click on its title bar, open or closed, has **Duplicate**, **Copy** and **Save to Library**. That of a closed one also has **Remove**, last. Duplicate, or Ctrl+D, puts a copy beside it with the same wires from outside. Copy, or Ctrl+C, takes only what is in it. **Paste**, by a right-click on the empty graph, or Ctrl+V, puts it into this Vizlet or another, closed and plugged in nowhere, with an empty place for each Signal that came from outside. Anything else that was plugged in from outside stays behind, and a line above the graph names it.
- **Saving one** (*built 2026-12-29, Refactor slice 35*)**.** **Save to Library**, in the same menu and in Selected Node, puts a separate copy of what is in it into the [Library](#library-right), to be used in any Vizlet. As with Copy, a line above the graph names what stays behind.
