# StarVizion refactor: design and build plan

> **READY TO BUILD (2026-12-24).** Alan has read the design, is satisfied with it, and hands this plan to Krondor to build version 0.5. Alan only looked through the build part, Part 2, quickly. So if something in a slice does not add up, ask, and do not take it as checked by Alan.

> **Changed since (Krondor and Alan, 2026-12-30):** there are no NeuroNodes any more. Synapses and Engrams go straight into the Vizlet, and their order in its list is the layers ([D109](DECISIONS.md#d109-no-neuronodes-drawings-go-straight-into-the-vizlet)). Where this plan says NeuroNode, read the Vizlet's own list.

*Updated 2026-12-24. Decided by Alan. To be built by Krondor and Krondor's Claude Code, slice by slice.*

**If you are the Claude Code building this:** this file stands on its own, together with the repo. Read all of it before slice 1, then sections 2.2 to 2.3a, your slice, and the parts of Part 1 it touches before every other slice. "We" and "ours" mean Alan's planning Claude, not Alan and not you.

## Summary

**What this is.** The plan to take StarVizion from what it is today to the four mockups. Part 1 is the design. Part 2 is the build, in 40 slices, four of which are for after 0.5. **The other 36 together are version 0.5, the version Alan can fly Elite Dangerous with, in VR, without breaking any other way people play.**

**What changes.**

- A **Device** is one node, and its Signals are pull-offs on it. There is no longer a node for each Signal.
- An **Engram** is only a shape and its look.
- **Kinesis** places, turns and moves a drawing, and **Glia** adds effects to it. Both plug into a Synapse. A **Plugin** node brings in data such as YouTube chat.
- A **Synapse** is where an Engram, a Kinesis and a Glia come together and are changed by Signals, plugins or time. It can also draw many copies of an Engram.
- **StarCalc** is in both the Engram and the Synapse editor, with pieces to drag in.
- A **Cortex** folds part of a graph into one box that can be used again.
- **Vizlets and all their parts are saved in a database** on the user's computer, and no longer as a lot of separate files.
- **Edit** on an Engram or a Synapse opens it in a tab beside the Vizlet's tab.
- A new start screen, a Settings dialog with themes, and a Library with templates that show people simple ways to build things.

**The order.** Section 2.3a has the table. The app keeps working after every slice.

**What is still needed from Alan.** Nothing before slice 1. During the build Alan answers questions, looks at the trial of glow and blur (slice 16), and does the checks in VR.

**What waits on purpose.** HoloFrames, until there are enough Vizlets to build them from, and Twitch, which is Krondor's to build. Version 0.5 does not wait for either (Alan, 2026-12-22). *Amended (Krondor and Alan, 2026-12-26, D84): HoloFrames, Twitch, export and import, and backups are all in 0.5. 0.5 is tested by Krondor (Linux, OBS) and Alan (Windows, OBS, VR), then by selected testers in the Matrix community, and once stable becomes 1.0, the first public release.* Export and import, and backups, also come after 0.5 (Alan, 2026-12-23). Merging the line shapes into one Path is noted for after 0.5, in section 2.8.

## How to read the marks

| Mark | Meaning |
|---|---|
| no mark | Alan decided it, or it is in the mockups made to Alan's instructions |
| **(ours)** | A detail we chose. Alan was told that everything not talked about is built as in the mockups, and did not object. So build it this way, but it is not Alan's own decision, and Alan can change it at any time. Alan has read the design but has not gone through these one by one |

**The visual reference** is the four linked mockups in **`docs/mockups/device-nodes`** (Alan, 2026-12-23: the version with devices as nodes is the mockup now). They replace `StarVizion_Mockup_v2_Graph.html` and the older set directly in `docs/mockups`. Open them in a browser; they work. Where a mockup and this plan differ, the plan wins. Where the plan is silent, follow the mockup.

| File | Screen |
|---|---|
| `StarVizion_Start_Screen.html` | Start screen, with the LIBRARY and EDITOR tabs |
| `StarVizion_Graph_Editor.html` | The graph editor, shown inside the EDITOR tab |
| `Engram-Mockup.html` | The Engram editor |
| `Synapse-Editor-Mockup.html` | The Synapse editor |
| `StarVizion_Library.js` | The template list the first two share |
| `StarVizion_Common.js` | The Settings dialog, themes and number boxes the pages share |
| `StarVizion_Shapes.js` | The shapes the pages share |

The files directly in `docs/mockups`, `StarVizion_Mockup_Graph_Krondor.html` included, are older and kept for comparison only. Explanatory notes on the mockup pages are for the mockup and do not go into the app.

---

# Part 1. The design

## 1.1 How the screens connect

- The app has one main window with two tabs at the top, **LIBRARY** and **EDITOR**. Clicking one swaps the middle of the window in place. The top bar and bottom bar stay, and each tab keeps its state.
- Double-clicking a Vizlet in the Library opens it in the EDITOR tab **(ours, and how the app works today)**. Clicking EDITOR opens the selected Vizlet, or the editor as it was left, or a blank graph **(ours)**.
- **Edit** on an Engram node, or in a Synapse's title bar, opens its editor **in a new tab beside the Vizlet's tab**, inside the EDITOR, like opening another document (Alan, 2026-12-23). It does not take over the whole window. Clicking the Vizlet's tab goes back to the graph, which is as it was left.
- **How the tabs behave (ours):** each tab has an ×. Edit on something that is already open goes to its tab. Closing a Vizlet's tab closes its Engram and Synapse tabs too. Nothing is lost by closing a tab, because every change is saved as it is made.
- **The same thing shows the same values in every tab.** A change in an Engram's tab shows at once on the graph, in the Synapse's tab and in the Vizlet's own window **(ours)**.
- Links and Edit never open a popup or a new window. A tab inside the EDITOR is how something else is opened.
- **After 0.5, these tabs are what gets pulled off onto other screens,** so that an Engram, a Synapse and the Vizlet can be edited at the same time (Alan, 2026-12-23). For 0.5 everything stays in the one window. What the tabs can do today stays (D46): they can be put side by side and float inside the main window. The panes then follow the tab that was clicked last **(ours)**. Build each tab so that it does not depend on where it sits or on which other tab is showing, so that this stays possible.

## 1.2 Start screen

- **Top bar:** LIBRARY, EDITOR, "All changes saved", Undo, Redo, settings gear. *Since slice 44b (2026-12-29) also mute, beside the gear ([D105](DECISIONS.md#d105-a-sound-is-an-engram-and-its-file-is-starvizions-own-copy)).*
- **The Undo and Redo arrows stay lit for as long as there is something to undo or redo.** Saving a change does not turn them off.
- **Three columns:** Vizlets, HoloFrames, Library. The Properties column is gone, and so is the second STARVIZION label.
- **Vizlets** are poster cards: a still picture of the last thing the Vizlet drew (Alan, 2026-12-23), ON or OFF badge, a "···" menu, a play button at bottom right, and the name along the bottom edge. A click selects.
- **HoloFrames** list each group with its member Vizlets.
- **Library** has filter buttons Vizlets, Nodes, Cortexes and Template, User, plus a search box. Each card has its kind and a +. Using a card always makes the user's own copy.
- **A card can be dragged out of the Library.** Dropping a Vizlet card on the Vizlets column makes that Vizlet there, as the user's own copy, and a double-click then opens it in the EDITOR (Alan, 2026-12-23, for 0.5). The + does the same.
  - A HoloFrame card dropped on the HoloFrames column makes that HoloFrame (Alan, 2026-12-23). This comes with HoloFrames, after 0.5. *In 0.5 since 2026-12-26 (Krondor and Alan, D84).*
  - A card dropped on a column where it does not belong, such as an Engram on Vizlets, is refused with a short message **(ours)**.
- **Under Nodes** there are cards for Engrams, Synapse, Kinesis, Glia, Plugin and NeuroNode. There is one Synapse card, not a Sensory and a Motor one (Alan, 2026-12-23).
- HoloFrame templates appear under the Vizlets filter with their own tag **(ours)**. Using one makes the HoloFrame and its member Vizlets **(ours)**.
- **Bottom bar:** Output Log and Problems, both closed at start, and the evaluations and redraws per second. The Library button is gone from it.
- **Templates that must ship** (all in 0.5 since D84, Krondor and Alan, 2026-12-26): YouTube chat, Twitch chat, combined streaming chat, one or two template HoloFrames, and a **throttle gauge**. The gauge works out from the Vizlet's shape whether to stand up or lie down, to show what formulas can do (Alan, 2026-12-22). There is also a second, simpler throttle gauge that does not adapt to the Vizlet's shape **(ours)**. The other cards in the mockup are examples.
- **Templates are there to teach.** Alan wants many of them, so the community has examples of simple ways to build things, without a graph full of lines (Alan, 2026-12-22).

## 1.2a Settings

- The gear at the top right, under the window's close button, opens a **Settings dialog** (Alan, 2026-12-22).
- It holds the **theme** first: dark, light, one that is friendly to colour-blind users, and high contrast, as in the mockup. High contrast is **(ours)**. In the last two, each kind of wire also has its own line pattern **(ours)**. It also has the switch for the moving dashes on wires (section 1.3). More settings can join it later. *Since slice 44b (2026-12-29) it has the overall volume of sounds ([D105](DECISIONS.md#d105-a-sound-is-an-engram-and-its-file-is-starvizions-own-copy)).*
- Dark is the default **(ours)**. A theme changes StarVizion's own screens and never what a Vizlet draws **(ours)**.

## 1.3 Graph editor

- **One graph is one Vizlet.** Everything in it belongs to that Vizlet and to no other, NeuroNodes included. Using a template makes a copy of it, so two Vizlets made from the same template have nothing to do with each other afterwards.
- **Left pane, on a Vizlet's tab: Input sources** (Alan, 2026-12-23). Below that title are two sections, **Devices** and **Plugins**, each with its things as icons. Every icon has its name underneath, like a desktop icon: the user's name for a device, or the plugin's name. Drag an icon onto the graph and it becomes the right node, a Device or a Plugin. The pane has a search box and folds away, as in the mockup.
  - **Clicking a streaming plugin's icon opens its connection under it** (Alan, 2026-12-23): for YouTube the key, the stream's address, Connect, and the Try buttons for trying it without a stream. It works without a node on the graph. Every streaming plugin has this, Twitch too. Until it is clicked, there is only the icon and its name.
  - **StarVizion guesses a device's icon, and the user can change it** in Device Info on the device's node (Alan, 2026-12-23). The choice is kept with the device's names, so it is the same in every Vizlet **(ours)**. A device it cannot guess gets a plain controller icon **(ours)**.
  - **The icons in 0.5 are temporary** (Alan, 2026-12-23): generic sticks, throttles, pedals and the like. YouTube is a red button with YT, and Twitch a purple one with TW. A plugin brings its own icon **(ours)**. The real set comes later (section 2.8).
  - The pane does not show a device's VID, PID or serial number. Those are on the device's node (section 1.4).
- **The left pane changes with the tab** (Alan, 2026-12-23):

| Tab | Left pane | Input sources |
|---|---|---|
| Vizlet | Input sources | Open |
| Engram | The shapes (section 1.5a) | Folded to one line at the top |
| Synapse | Only what is attached to that Synapse, and the settings of the one picked (section 1.6) | Folded to one line at the top. It opens, and picking a device there shows its Signals, to drag another one onto a property row |

- **Toolbar, one row** (Alan, 2026-12-23): + New Vizlet, + New Vizlet from template, then the words "Add to the graph:" with + Engram, + Synapse, + Glia, + Kinesis, + NeuroNode and Make Cortex. The tabs sit below it. On a tab that is not a graph, the "Add to the graph" buttons are greyed **(ours)**.
- **Right pane:** Library, Selected Node, Vizlet Window, in that order. It folds away to a strip on the edge. It is hidden on an Engram's and a Synapse's tab, where the preview and StarCalc need the room, and it is back as the user left it on the Vizlet's tab **(ours)**.
- **The Selected Node tab stays, and the pane starts folded against the side** (Alan, 2026-12-23), to keep the screen calm. Most editing is on the nodes. If the pane turns out to be needed more than that, Alan may want it open at the start later.
  - It shows everything the selected node has, the same rows and values as on the node, and the two stay in step. For a Synapse that includes its Multiplier and its Variables, which are lines the user adds to work something out once and use in several formulas (explained in 1.4, Synapse). The older lists of input pins and Object pins, with "+ add input" and "+ add Object", go, because property rows and sockets do that now **(ours)**.
  - Clicking the strip opens the pane. Selecting a node does not. After that it stays the way the user left it **(ours)**.
- **Moving dashes on Signal wires** show which way the data flows (Alan, 2026-12-23). A Plugin's wire has them too, as in the mockup **(ours)**. A switch in Settings turns them off, and they are on at the start **(ours)**. They stop while the main window is hidden or minimised, so they cost nothing during a flight **(ours)**.
- **Zooming and moving the graph:**
  - The wheel moves the graph and Ctrl+wheel zooms, as in the app today and not as in the mockup. A small tooltip says so (Alan, 2026-12-24).
  - It zooms from 20% to 150%, with a picker that shows the zoom and sets it (Alan, 2026-12-06, D35). It sits at the bottom right of the graph with − and + beside it, as in the mockup **(ours)**.
  - **The graph never zooms or moves by itself** while the user clicks, drags a node, or folds or opens something, also when that changes how big the graph is **(ours)**.
  - **Fit all** is always visible beside the picker and brings the whole graph into view, nodes that were dragged far away included **(ours)**. It replaces double-clicking empty space, which does this in the app today and is easy to do by accident **(ours)**.
  - Scroll bars show when a part of the graph is out of view **(ours)**.
  - Each Vizlet remembers its own zoom and place, also after its tab was closed and after a restart. This is kept with the window's layout and not in the database **(ours)**. The first time a Vizlet's graph is opened, all of it is fitted into view, at 100% at most as today. Until the user zooms or moves the view, it is fitted again when the window changes size, as in the mockup **(ours)**.
- **No Vizlet open:** a blank graph with the pane open on the Library tab.
- **Where previews are:** in the Engram and Synapse editors, on cards, and on a closed Cortex. The graph editor has no preview of the Vizlet, because the Vizlet's real window is one. While a Vizlet is being edited, its real window is open on the screen and shows every change at once (Alan, 2026-12-23).

## 1.4 The nodes

A drawing can reach a NeuroNode in two ways (Alan, 2026-12-23):

```
1. Engram ─────────────────► NeuroNode     fixed, in the centre
2. Engram ──► Synapse ─────► NeuroNode     placed, moved, given effects, or driven
                 ▲
   Kinesis, Glia, Plugin, Signals from a Device

NeuroNode ──► Vizlet
```

**The Engram is the drawing. The Kinesis is how it can move. They come together in a Synapse.**

| Piece | Plugs into |
|---|---|
| Engram | A Synapse or a NeuroNode. **Never a Kinesis** |
| Kinesis | A Synapse only. Nothing plugs into a Kinesis |
| Glia | A Synapse only |
| Signal, a pull-off on a Device node | A property row on a Synapse, or as many property rows on as many Synapses as you like |
| Plugin | A Synapse |
| Synapse | A NeuroNode, or another Synapse |
| NeuroNode | The Vizlet |

Dropping a piece where it does not belong is refused, with a short message that says where it goes **(ours)**.

### Device: a stick, throttle or other controller (new node)

- **A device is one node, and its Signals are the pull-offs on it** (Alan, 2026-12-23). This replaces the node for each Signal and keeps the graph much cleaner.
- **There is no limit on wires.** Any number of a device's Signals can be used, and one Signal can go to any number of property rows on any number of Synapses (Alan, 2026-12-23).
- **AXES** and **BUTTONS** are two folding sections. The buttons are in folding groups of eight: 1 to 8, 9 to 16, and so on, for as many as the device has. They are folding groups, not tabs (Alan, 2026-12-23). A hat is four buttons, up, right, down and left, after the device's own buttons, as today (D20).
- **They show what the device does now** (Alan, 2026-12-23): a bar and a number for each axis, a light for each button. A group has a light too, which is on while any button in it is pressed, also when the group is folded **(ours)**.
- **A folded section or group still shows the Signals that have a wire,** so no wire ends in nothing **(ours)**.
- **In use only** is a switch on the node. It makes the node small by showing only the Signals that have a wire (Alan, 2026-12-23).
- **The device's details are in a folding section at the bottom, Device Info** (Alan, 2026-12-23): its icon, model, VID, PID, serial number and the like. It is folded at the start **(ours)**.
- **Names.** Double-clicking the title names the device, and double-clicking a Signal names the Signal, as in the mockup. The names belong to the device, so every node of it shows them, in every Vizlet. They are kept in the database, once for each device (section 1.6a), in place of the `.svdevice` files. A Signal's name is what formulas use, so spaces are left out, and renaming one changes the formulas that use it. The rules for names stay as they are today (D43, D45). A name that is already taken gets `_2`. Two Signals the user has not named can both be called `Axis1`. When both are used in one Synapse, StarVizion puts the device's id in front of them there, such as `D3344_080E2000_Axis1`.
- **The same device can stand in a graph more than once,** to keep wires short or to have one inside a Cortex **(ours)**. Each wire belongs to one of them. The × on a node takes it off the graph together with its wires. They do not move to another node of the same device (Alan, 2026-12-23).
- **Every device node has a device picker,** to choose another device for that node (Alan, 2026-12-24). See "Choosing another device for a node" below.
- **A Device and a Plugin look different on purpose.** A Device has a pull-off for each Signal. A Plugin has one piece, and its items are switched on with In Synapse. *Since slice 43a (2026-12-29, [D104](DECISIONS.md#d104-triggers-sound-and-a-plugin-that-reacts-to-an-event)) each Showing has a piece too, a trigger.*
- **How it is saved (ours):** each device node is saved with its Vizlet, with the device's identity and details, its name, its place in the graph, and what is folded. Each wire says which device node it comes from and which axis or button number. The names of the Signals in use are saved too, so that someone without the device can see what they were. After another device is chosen, the node also keeps what the matching list needs: for each old Signal in use, its device's model, VID and PID, its type, its number and its name.

### The In Synapse switch

This switch decides what can be changed in a Synapse, and most of the design depends on it. Engram, Kinesis, Glia and Plugin nodes list their own properties, each with an **In Synapse** switch. A property switched on becomes a **property row**: a row in the box **Synapse properties**, on the Synapse that node is plugged into. In this plan, "property row" always means one of those. A property switched off keeps the value set on its own node. Switching it off also takes the Signal and the formula off its property row, as in the mockup. Only a text canvas keeps its formula for when it is switched on again. The node has one pull-off piece for the whole node, and none for its separate properties.

**The rule for every node** (Alan, 2026-12-27, [D88](DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse)). It wins wherever this plan says something else:

- **Off:** the setting stays as it is on its node, and it applies to the drawing. An effect on a Glia or a Kinesis works too, without the switch.
- **On:** the Synapse gets control of the setting. It starts from the node's value, and what the Synapse says overrides the node, in that Synapse only.
- **An effect is turned off by its value:** 0 is no effect, 100% for Opacity, Normal for Blend mode. Every effect on a new Glia or Kinesis starts there.

**What is switched on in a new node,** as in the mockup: on an Engram the Fill colour, and also Text on a Text box and Canvas on a Text canvas. On a Kinesis, Position X and Position Y. On a Glia, Glow. Everything else starts off.

**Settings picked from a list have the switch too,** such as outline style: a button can turn a solid outline dashed (Alan, 2026-12-23). In a formula an option is written by its name, such as `OutlineStyle = Fire ? Dashed : Solid` (Alan, 2026-12-23), without quotation marks. The mockup's formulas have them, and that is not how to build it. **A button dropped on such a property row needs no formula:** the property row gets two pickers, such as Off = Solid and On = Dashed, and the user chooses both. Off starts on the option the Engram has now, and On on the first other one, as in the mockup. The choice of shape itself, such as Circle or Star, has no switch, so a Signal cannot swap a circle for a star. It can change the shape's settings, such as its radius, or the values in a custom formula (Alan, 2026-12-23).

### Engram: what is drawn

- **Line under the title:** Visible with its In Synapse switch, the Edit button, and the pull-off piece.
- **WHAT IT DRAWS:** the shape and its settings.
- **Visible** is the setting that is called Shown in the app today. **Fill colour** is today's Colour, and its name in formulas stays `Colour`, as in the mockup.
- **LOOK:** Fill on/off, Fill colour, Fill alpha; Outline on/off, thickness, alignment (Inside, Centre, Outside, shown as dots over an edge line), style (Solid, Dashed, Dotted, as three buttons), dash spacing, Outline colour, Outline alpha.
- **STARCALC:** the shape's formula, read only on the node. A Text has none, and says so. This section comes with slice 22, because the app has no shape formulas before that **(ours)**.
- An Engram has **no** glow, drop shadow, gradient, overall opacity or text effects. Those are on Glia, and the text effects, such as Typewriter, are on Kinesis.
- **An Engram has no position of its own** (Alan, 2026-12-22). Plugged straight into a NeuroNode, it sits in the centre. To place it anywhere else, it goes through a Synapse with a Kinesis.
- **An Engram has no pivot.** The pivot, the point a shape grows and turns around, is a setting on Kinesis (Alan, 2026-12-22). With no Kinesis, a shape grows from its centre.
- **An Engram does not know the Vizlet's size** (Alan, 2026-12-27, D86; this replaces the rule that its formulas may read it). `VizletWidth` and `VizletHeight` are only for a Synapse, which is where a drawing is fitted to the Vizlet. A Grid set to Fill covers the window without a Synapse.
- **Width and Height can be locked together** (Alan, 2026-12-27, [D87](DECISIONS.md#d87-a-lock-between-width-and-height-on-an-engram); slice 23f). A small chain sits on a line joining the two boxes, and a click locks or unlocks them. It is on every shape that has both a Width and a Height.
  - **Locked, with plain numbers:** changing one changes the other in proportion. A 20 x 20 Circle becomes 50 x 50 by typing 50 in Width, a 40 x 20 shape 80 x 40 by typing 80.
  - **Locked, with a formula in one box:** the other box gives the same result in proportion, whichever of the two has the formula. A 40 x 20 shape's Height is always half of what Width's formula gives.
  - **A formula of its own in each box:** the chain is greyed out and does nothing.
  - **Unlocked:** the two boxes are separate.
  - `Engram-Mockup.html` and `StarVizion_Graph_Editor.html` in `docs/mockups` show the chain. Where they differ from this section, as with a size of 0, this section wins (Alan).
  - **A Synapse changes only what its rows name** (Alan). If it drives only Width, a locked Circle becomes an oval; to keep it round, the user drives Height too.
  - **The lock remembers its proportion through 0** (Alan): both sizes go to 0 and both come back. Only if a size is already 0 when the chain is locked does the edited box change alone.
  - **Width and Height never depend on each other in a loop** (Alan). While a formula in one box reads the other, such as `Height * 2` in Width, the chain is greyed out and the formula keeps working.
  - Circle and Square start locked, every other shape unlocked. The proportion is the one from before the formula was entered, or from when the chain was locked if that came later. A box that follows the other's formula shows the result and cannot be typed in until the chain is unlocked. Unlocking turns it into a plain number at its current size. The lock is saved with the Engram **(ours)**.
  - A line in the StarCalc text follows the lock as its box does, and a line for a box that follows a formula is refused, with a message that says to unlock first. A custom shape made from a shape with a Width and a Height keeps them and the lock. Trapezoid and Heart have no such pair, so no chain **(ours)**.

### Making your own shapes

- **The presets stay as they are built**: quick, easy and drawn by the app's own code (Alan, 2026-12-23).
- **Two ways to make your own**, both already in the Engram editor mockup:
  - **Custom formula:** a formula draws the shape.
  - **Path, or Closed outline:** points joined by lines. A Path can have breaks, so one Path can draw something made of several separate lines, such as an I-beam with its tick marks (Alan, 2026-12-22). Each point can be a formula. A Closed outline can be filled.
- The same shape, such as a flower, can be made in either way. The user picks whichever is easier.
- **A Signal can change a shape while it is drawn,** through the Synapse: the number of points, size, radius, bend, and so on (Alan, 2026-12-23).
- **Each Path point has its own In Synapse switch,** so a Signal can move a single point (Alan, 2026-12-23). A point switched on gives two property rows, one for X and one for Y **(ours)**.
- **The user can add their own names to a custom shape's formula,** such as `Spike`, and drive them with a Signal. The name belongs to the shape. It gets a box for its own value and an In Synapse switch like any other setting, and any Signal, such as Throttle, can then go on its property row (Alan, 2026-12-23).

### Text box and Text canvas

Two separate shapes with the same text settings. A setting has the same name on screen and in formulas: Font Size is `FontSize`, Wrap Width is `WrapWidth` (Alan, 2026-12-23).

| | Text box | Text canvas |
|---|---|---|
| For | Labels | Text from a plugin, such as chat |
| Words typed on the Engram | Yes, a Text field with In Synapse | No Text field, only a Canvas property row, In Synapse on by default |
| Where words come from | The Text field, or its Synapse property row | Only a formula in the Synapse, which **starts empty** |
| Straight into a NeuroNode | Yes | It would be blank |

Text typed in a Text box never appears in a canvas. Switching shape keeps the size and width and clears the canvas formula **(ours)**.

### Kinesis: placing and moving (new node)

- **A Kinesis plugs into a Synapse and nowhere else, and no Engram plugs into it** (Alan, 2026-12-23). It gives the Synapse the ability to transform, pivot, transition and animate.
- **One Kinesis per Synapse** (Alan, 2026-12-23). A Kinesis cannot be plugged into another Kinesis. Dropping a second one on a Synapse asks a question, described under Glia below.
- **It acts on every Engram on that Synapse.** Two Engrams that need different places need two Synapses.
- **When a Synapse has several Engrams, each one turns around its own pivot** (Alan, 2026-12-23), and grows around it too **(ours)**. To turn several as one picture, their Synapse plugs into a second Synapse that has its own Kinesis. Alan agreed to this for 0.5 and wants it tested on purpose, to see whether it is too clumsy.
- **A drawing that comes from another Synapse turns as one piece** (Alan, 2026-12-23). It turns around the centre of the Vizlet, which is where an Engram sits when nothing has placed it. That point does not shift when parts of the drawing move, so the picture does not wobble **(ours)**.
- **A drawing stops at the Vizlet's edge** (Alan, 2026-12-23), as in the app today (D42). When Synapses are chained, only the final position stops there. In between it may be further out, also as today. It is the drawing's pivot that stops at the edge, not its outline. So half of a circle can be seen when it is at an edge, and a quarter of it in a corner. **Copies may go past the edge** (Alan, 2026-12-23): the position from Kinesis stops at the edge, and a copy's `OffsetX` and `OffsetY` are added after that, so a stick stops the original at the edge while the other copies can hang over it.
- **A drawing needs a Synapse only when something is done to it:** it is placed, moved, copied, changed by a Signal, or given an effect. Anything else goes straight into a NeuroNode. Take a throttle gauge. The I-beam behind it is made of several lines, but it stays in the centre and no Signal drives it. So it is one Path Engram, with breaks between its lines, plugged straight into a NeuroNode, and not an Engram for each line. The marker moves with the throttle, so it is a second Engram, in a Synapse with a Kinesis that places it.
- **The Fit / Pixels button is next to Position X and Position Y in both places,** on the Kinesis and on the Synapse's property rows, so the user never has to hunt for it. Position X and Position Y each have their own button, so X can be in Fit while Y is in Pixels, as today. The button on the Kinesis and the one on the Synapse's property row are the same setting: pressing either changes both. Fit is the default (Alan, 2026-12-23).
- **In Fit, positions are measured from the centre to the Vizlet's edge.** A stick's axis gives −1 to 1, and in a formula 1 is the edge. So a stick dropped on Position X moves the drawing from one edge to the other without a formula (Alan, 2026-12-23). `StickX / 2` moves it only halfway to each edge.
- **In Pixels, positions are measured in pixels.** A stick without a formula moves the drawing only 1 pixel each way, so the user multiplies: `StickX * 100` moves it 100 pixels each way, and no further. Fit and Pixels both work like this in the app today, and stay as they are (Alan, 2026-12-23).
- **A number box in Fit shows a percentage:** 0% is the centre, 100% the edge, −100% the opposite edge. Alan wants Fit to be a percentage (2026-12-23). In a formula, 50% is written as 0.5, as in Excel **(ours)**.
- **Switching between Fit and Pixels changes a plain number so that the drawing stays where it is** (Alan, 2026-12-23). In a Vizlet 250 pixels wide, 50% becomes 62.5 pixels, and back. A formula is not converted. The user has to change something like `StickX * 60` by hand **(ours)**.
- **TRANSFORM:** Position X, Position Y, Rotation, Scale X, Scale Y.
- **PIVOT** (moved here from the Engram, Alan, 2026-12-22): the point a shape moves, turns and grows around. A 9-dot picker plus typed X and Y, each with In Synapse. −1 to 1 is the Engram's own box, and values may go outside it. For example, a bar that fills from its left end needs its pivot at that end. The pivot is on Kinesis, so such a bar goes through a Synapse with a Kinesis.
- **TRANSITIONS**, how a drawing arrives and leaves: Typewriter (text only), Fade in, Slide in from left, right, top or bottom, Leave the same way.
- **Leave the same way** plays when Visible goes off, or when a plugin item's time is up. The drawing stays until the effect has finished (Alan, 2026-12-23).
- **Slide in and out are for shapes as well as text,** and may start and end outside the Vizlet's edge. A drawing's position always stops at the edge. Only copies and Kinesis's transitions and animations may take it further (Alan, 2026-12-23).
- **ANIMATIONS**, what it keeps doing: Wave, Shake, Scroll long lines (text only).
- **Effects combine.** Several can be on at once.
- The arriving effects play when a drawing appears and when its words change (Alan, 2026-12-23). The Typewriter keeps its rule of today (D55, D56): when words are only added at the end, or a chat history loses its first line, it types only what is new. What the other effects do with a chat history is part of what Krondor decides in slice 21.
- **Switching an effect on or off never hides or shows anything on the Kinesis, so the node stays the same length** (Alan, 2026-12-23). Each effect is one line on the Kinesis with its value always showing, such as Fade in and its seconds. The value is greyed out until the line's **In Synapse** switch is on. That switch is what turns the effect on, and there is no separate tick box.
  - *Replaced (Alan, 2026-12-27, [D88](DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse)):* the value turns the effect on and off, not the switch, and it is not greyed out by the switch. Leave the same way is a plain on/off setting. Of the lines below, the ones that say what a switch turns on no longer hold.
  - An effect with two values, such as Wave with a height and a speed, has one switch. Both values always show, laid out as in the mockup **(ours)**.
  - A Signal on the effect's property row in the Synapse drives its value, such as the seconds or the height. It does not turn the effect on or off **(ours)**.
  - To let a button start and stop Shake or Wave, make the value 0 when the button is up: `Shake = Button1 ? 5 : 0`. At 0 there is no movement **(ours)**.
  - Leave the same way has no value, only its switch **(ours)**.

### Glia: effects (new node)

- **Glia plugs into a Synapse only.** It needs a drawing to work on, so a Glia on a Synapse with no drawing plugged in does nothing (Alan, 2026-12-23). This means that a drawing that never moves still needs a Synapse if it has an effect. For example, a label can go straight into a NeuroNode. To give that label a drop shadow, the label and a Glia both go into a Synapse, and the Synapse goes into the NeuroNode.
- **One Glia per Synapse. It holds every effect,** so for glow and a drop shadow the user switches both on in the same Glia (Alan, 2026-12-23).
- **Dropping a second Kinesis or Glia asks a question** (Alan, 2026-12-23): "This Synapse already has a Glia. Reset it to defaults?" with Yes and No. Yes sets the one that is there back to its defaults. No leaves it as it was. Either way the second one disappears from the graph (Alan, 2026-12-23), unless it is also plugged in somewhere else **(ours)**.
- **Glia's switches work like the Kinesis's** (Alan, 2026-12-23). Turning on the switch of an effect's main value, such as Glow Amount, turns the effect on. No Signal is needed: with the property row left empty, the glow has the amount set on the Glia.
  - *Replaced (Alan, 2026-12-27, [D88](DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse)):* an effect works as soon as its value says so, without a switch. The lines below that say what a switch turns on no longer hold. Glow Colour is "same as Engram" until the user picks one, with a button to go back.
  - The effect's other values, such as Glow Size, come along from the Glia. Each gets a property row of its own only when its own switch is on (Alan, 2026-12-23).
  - A glow uses the Engram's own colour unless Glow Colour is switched on (Alan, 2026-12-23).
  - Every other effect follows the same pattern **(ours)**. The main values are, as in the mockup: Glow, Opacity, Blend mode, Edge fade, Inner glow, the shadow's alpha, Blur, the tint's amount, the gradient's amount, the pulse's amount, and Flicker.
- Groups, each folding, in this order (Alan, 2026-12-27, [D89](DECISIONS.md#d89-outer-glow-and-inner-glow-one-side-each-0-to-100-and-the-order-of-the-glia); the mockups have the older one): Opacity and Blend mode; Outer glow; Inner glow; Drop shadow; Blur; Gradient; then Edge fade; Colour tint; Pulse and flicker. More effects will probably be added.
- **Outer glow and inner glow** (Alan, 2026-12-27, D89). "Glow" is now called "Outer glow", also where this plan still says Glow.
  - The Amount of both goes from 0 to 100%, and 100% is the strongest there is. In a formula 1 is 100%.
  - The outer glow lights only the outside of a shape and the inner glow only the inside, with a fill or with only an outline. Both on, with only an outline, light both sides. With neither fill nor outline there is no glow.
  - Every Engram has its own outer and inner glow, also when Engrams of one Synapse overlap. Words have both: each letter is a filled shape, and the hole in an "O" is outside (Alan, 2026-12-28, [D92](DECISIONS.md#d92-every-engram-has-its-own-glows-and-words-have-both)). Copies each have their own too, and so do the Engrams of a drawing that comes from another Synapse. Both glows are equally strong at the same Amount.
- **Drop shadow is only on Glia.** In the app today it is on the Engram. It is removed there when Glia is built.
- **Gradient is only on Glia:** start, end and any number of middle stops on a bar (click adds, drag moves, drag down removes, click picks the colour), linear or radial, angle, amount.
  - *Alan, 2026-12-27 ([D88](DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse)):* one In Synapse switch for the whole gradient. On, every stop's colour and place, the type, the angle and the amount are in the Synapse, starting as on the Glia. An outline that is "same as fill" and words get the gradient. What is not changed in the Synapse follows the Glia. In a chain of Synapses the Glia nearest the NeuroNode counts, for the shadow too, and the Kinesis nearest it for its effects.

### Plugin: data from a program (new node)

- One **type** of node per plugin: YouTube, Twitch, Elite Intel, Frameshift Command. A graph can have more than one node of the same type, such as two YouTube nodes.
- Its items are rows in folding groups with In Synapse switches, like an Engram. No pull-off per item, *but for a Showing since slice 43a (2026-12-29, [D104](DECISIONS.md#d104-triggers-sound-and-a-plugin-that-reacts-to-an-event)): its piece goes wherever a button goes*.
- **The plugin tells StarVizion what its node looks like:** its features, how they are grouped, how to use them, and what kind of effect they have. A streaming plugin also says what its connection needs, such as a key and an address, and which Try buttons it has **(ours)**. StarVizion must not hard-code any plugin's list.
- YouTube has Chat, Super Chat and Membership. Every YouTube field the app has today stays available as an item, also those the mockup leaves out: `connected`, `status` and the three `age` fields. How many lines a history keeps (1 to 50) and how long a Showing lasts (1 second to 10 minutes) are set on the node, as today (D53, D56). The Twitch list in the mockup is a guess **(ours)**.
- **Showing**, on chat, Super Chat and membership, is how long each stays on the screen (Alan, 2026-12-23).
- **Names in formulas** (Alan, 2026-12-26, D83): every plugin's items have its name in front, YouTube's too: `YouTubeChatAuthor`, `TwitchChatAuthor`. This replaces keeping today's YouTube names. Several plugins plug into one Synapse, but not two nodes of one plugin; the plugin says whether it can be used more than once.
- **The description is a draft** (Alan, 2026-12-26, D83) until Alan and Krondor have talked about how Elite Intel sends its data ([Plugin-Answers-2026-12-26.md](decisions/Plugin-Answers-2026-12-26.md)). Frameshift Command is left alone for now, and Twitch gets a plugin like YouTube's (Krondor, 2026-12-26).
- **Krondor decides how YouTube is shown** (Alan, 2026-12-23): how chat history looks, what happens when several Super Chats arrive together, and whether Super Chats and memberships get a special look like the one they have on YouTube. The words themselves are plain text.
  - *Decided (Krondor, 2026-12-28, [D94](DECISIONS.md#d94-super-chats-and-memberships-take-turns-and-super-chats-are-in-the-chat-history)):* one block of text; Super Chats and memberships take turns; a Super Chat has its tier's colour as an item. *Since slice 43b (2026-12-29) the Super Chats are not in the block of text, and the node picks which tiers start the Super Chat's trigger ([D104](DECISIONS.md#d104-triggers-sound-and-a-plugin-that-reacts-to-an-event)).*
- A starting point for Krondor, from earlier talks and not binding: history as one block of text, and Super Chats that wait in line, each for its full time, with a count of how many are waiting.

### Synapse: where things change

- The box is called **Synapse properties** (it was "Engram properties"). Kinesis, Engram and Glia all feed it. The Synapse has no property rows of its own besides the Vizlet's width and height.
- **Vizlet Width and Vizlet Height are always the first two property rows.** Unused, they are empty slots. Width and height are the only facts about the Vizlet that a formula can use. Its place on the screen, for example, cannot be read.
- **A Signal is dropped on a Synapse property row. A property row can take several Signals**, each with its own × (Alan, 2026-12-22). Alan does not see much use for this yet, so it must not make the usual case, one Signal on a property row, any harder:
  - A property row with one Signal looks and works just as it does today.
  - A second Signal is listed under the first and changes nothing until the formula uses it **(ours)**.
  - The case that needs it is a dial needle that points where a stick is pushed: `Rotation = deg(atan2(StickY, StickX))`. Rotation is one property row, and it needs both Signals.
- **What can go on a property row,** and what it does before the user types a formula. It is as in the mockup and D48, except where marked:

| Property row | Axis, or a number | Button, or on/off | Text | Colour |
|---|---|---|---|---|
| Number | The value as it is | 1 when on, 0 when off | Refused | Refused |
| On/off | On when above 0 | As it is | Refused | Refused |
| Text | Written with two decimals **(ours)** | The word on or off **(ours)** | As it is | Refused |
| Colour | Blends: at −1 the node's own colour, at 1 the picked colour | Off is the node's own colour, on is the picked colour | Refused | Used as it is |
| Picked from a list | Refused | The two pickers, Off = and On = | Refused | Refused |

  - This is for the first Signal on a property row. A second or later one can be of any type, because only a formula reads it **(ours)**.
  - Dropping another Signal on a property row that has one adds the new one beside it. In the app today it replaces the first, and that changes. × takes one off. When the last one goes, a formula StarVizion made goes with it. A formula the user typed stays, with an error that names what is missing **(ours)**.
- **A property row belongs to the Engrams whose switch is on.** With two Engrams on a Synapse and Width switched on in both, there is one Width property row and it changes both. With Width switched on in only one, the property row says which, such as "Dot only", and the other Engram keeps its own width. While the property row is empty, each Engram keeps its own value. This is as in the mockup.
- An unwired property row shows the value it takes from its node. A property row from a Kinesis or a Glia has the same number box there as on the node: one value in two places, and changing either changes both (Alan, 2026-12-23). A Signal or a formula on the property row takes over in that Synapse only **(ours)**.
  - *Replaced (Alan, 2026-12-27, [D88](DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse)):* a number changed on a Kinesis's or Glia's property row counts in that Synapse only, and the node keeps its own.
- The Synapse has sockets: "drop an Engram here", and one each for Kinesis, Glia and Plugin. Any number of Engrams, one Kinesis, one Glia. Each plugged-in item has its own notch with ×.
  - *Replaced in slice 41 (Alan, 2026-12-29, [D102](DECISIONS.md#d102-the-synapse-node-one-drop-zone-and-copies-that-fold)):* one drop zone under the list takes them all.
- **One Synapse does the same thing to all its Engrams.** Different behaviour, or a different place, needs a separate Synapse (Alan, 2026-12-17). Copies can differ from each other through the Multiplier.
- **Only the drawing comes out of a Synapse.** In the app today a Synapse can also send out values, such as a number, a text, a colour or on/off, from its Outputs side. All of those are removed in this refactor, and nothing replaces them for now (Alan, 2026-12-23). Alan may come back to the idea after 0.5, see "Wanted next" in 2.8.
- **Variables.** A Variable is a line the user adds to a Synapse's formulas to work something out once and then use it in several property rows. For example, with a Throttle Signal on the Synapse, the user adds `Half = Throttle / 2`, and then writes `Width = Half * 100` and `Height = Half * 40`. To change both, the user changes the one line. The app has these today and calls them Locals. They stay **(ours)**, and are called Variables from now on (Alan, 2026-12-23). Only the Synapse a Variable is in can use it. Another Synapse cannot see it, so it is not an output. The older docs also use the word "variable" for the name a formula has for a Signal. In this plan, Variable means only the lines described here.
- **There is one kind of Synapse** in the Library (Alan, 2026-12-23). The node's title says SYNAPSE too, not Motor or Sensory.
- **Building text from a plugin:** the plugin's switched-on items show as buttons at the Canvas property row. Dragging them in builds "Canvas =". Only switched-on items get a button. Several are joined with " + ", and the live result shows underneath (Alan, 2026-12-23). The Canvas property row is there when a Text canvas Engram is plugged in.
- **What comes out of a Synapse is a drawing, just as with an Engram** (Alan, 2026-12-23). That is why both can go into a NeuroNode, and why a Synapse can go into another Synapse, which can change it further. They can be chained as long as the user likes.
- **A Synapse can change the Engrams inside a drawing it gets from another Synapse** (Alan, 2026-12-23). It works as in the app today (D48). The example is a dot in Synapse 1, which moves it with the stick, and Synapse 1's drawing plugged into Synapse 2:
  - The dot gives its property rows to Synapse 2 as well, for every setting whose In Synapse switch is on, and not only for the colour. A button on Fill colour in Synapse 2 turns the dot red while Synapse 1 keeps moving it. With several Engrams in the drawing, a property row changes the ones whose switch is on, as in any Synapse.
  - A property row left empty in Synapse 2 changes nothing: what Synapse 1 made of that setting goes through.
  - When both set the same setting, Synapse 2 wins, because it comes later. In its formulas, `engram.Colour` is the fill colour as it came from Synapse 1, so Synapse 2 can also build on it. The docs have it this way (`signals-and-synapses.md`, "Formula names").
  - In the same way, "the Engram's own colour" on a colour property row in Synapse 2 is the colour that came from Synapse 1 **(ours)**.
  - Synapse 2's own Kinesis and Glia work on the whole drawing as one picture. Its Kinesis moves the picture from where Synapse 1 put it, and does not replace that place **(ours)**. The two glows are the exception: its Glia gives each Engram in the drawing its own (Alan, 2026-12-28, [D92](DECISIONS.md#d92-every-engram-has-its-own-glows-and-words-have-both)).
  - The mockup shows this too.
- The **Edit** button is in the title bar, to the left of the pull-off piece for the drawing.

**Copies and the Multiplier**

- A Synapse with an Engram in it has a **Copies** switch. Switched on, it shows the **Multiplier** box, with a button for every Engram plugged in (Alan, 2026-12-22). From slice 41 it folds as the other sections do (Alan, 2026-12-29, [D102](DECISIONS.md#d102-the-synapse-node-one-drop-zone-and-copies-that-fold)).
- Drag an Engram in and say how many. Under it, write what differs from copy to copy:

```
New Circle * 4
  Width = VizletWidth * copy / copies
  Height = VizletHeight * copy / copies

Dot * (5, 3)
  OffsetX = spread(column, columns, VizletWidth)
  OffsetY = spread(row, rows, VizletHeight)
```

- The box uses the Engrams' names. Renaming an Engram changes its name in the box too. Two Engrams on one Synapse cannot have the same name there, so the second gets a number, such as "New Circle 2" **(ours)**.
- The count is a typed number, or `(across, down)` for a grid, up to 100 copies of each Engram.
- `copy` and `copies` say which copy this is and how many there are. `column`, `columns`, `row` and `rows` do the same for a grid. All count from 1. A plain `* 4` is one row of four.
- `spread(which, how many, distance)` spaces copies evenly over a distance, centred.
- `OffsetX` and `OffsetY` are pixels, added to the place Kinesis gives, so all the copies still move together. Every other line takes the place of the Engram's own value for that copy.
- **Any property that is switched on can differ per copy**, Glow included.
- Only Engrams can be copied, not a whole Cortex or another Synapse's drawing (Alan, 2026-12-23, for 0.5).
- An Engram that is not in the box is drawn once. A mistake is explained under the box, with its line number.
- In the Synapse editor the same text sits **inside the StarCalc text**, not on a tab of its own (Alan, 2026-12-22).
- The exact spelling above follows the mockup. The details Alan has not picked out are **(ours)**.

| To draw | Use |
|---|---|
| A plain background of evenly spaced lines or dots, or a polar grid | The **Grid** Engram. One Engram, no Synapse |
| Many of a drawing you made, or copies that differ, move or follow a Signal | The **Multiplier** |
| A few lines that belong together, like the I-bar | One **Path** |

### NeuroNode: where drawings come together

- **A NeuroNode is a canvas,** and the canvases are layered in the Vizlet (Alan, 2026-12-23).
- Takes **any number of Synapses and any number of Engrams**, also those inside a Cortex.
- **They are one list, and the list is the drawing order.** The top one is in front. The user drags a connection up or down to change it, in any order, an Engram above a Synapse included (Alan, 2026-12-23).
- A new Synapse lands above the Engrams but under the Synapses already there, so it is not hidden. A new Engram lands at the bottom **(ours)**.
- A NeuroNode only shows drawings. It has no settings that change how they look or move, and it cannot read the Vizlet's size. Anything like that is done in a Synapse.
- **A mark in its title says LIVE or STATIC.** It is LIVE when a Signal or a plugin drives something in it, and STATIC when nothing does. The mark is only information, as today: a STATIC NeuroNode can still have effects that run on time, and it is redrawn while they do.

### Vizlet node

- The window's switches, its place on the screen, width and height, and the NeuroNodes in a list that is dragged up or down in the same way (Alan, 2026-12-23). A new NeuroNode lands in front **(ours)**. The window's place on the screen is set on this node and on no other.
- Width and height are number boxes. They have no pull-off pieces, because every Synapse already has a property row for each.

### Cortexes

- **A Cortex holds nodes from inside one Vizlet:** Devices, Plugins, Engrams, Synapses and the nodes that feed them. NeuroNodes and the Vizlet node are not in it (Alan, 2026-12-22).
- **What it is for:** folding away part of a graph, and saving that part so it can be used again in another Vizlet.
- **Closed,** it is a box with its name, a small preview, and some sign of which parts are inside. A Cortex with little to show may be just a box with a name. **Open,** its nodes show in the graph.
- **No settings on the box**, only open and close. The parts are edited by opening it. Nothing is edited in the Library or in a HoloFrame.
- **Making one:** Ctrl+click nodes or drag a box around them, then press Make Cortex. Its frame has Collapse and Ungroup. A node can be in one Cortex only, and a Cortex cannot hold another (Alan, 2026-12-23). A drawing from one Cortex can still be wired into another Cortex next to it.
- **A Cortex is only a grouping. It has no drawing of its own** (Alan, 2026-12-23). Its ins and outs belong to the nodes inside it, so a piece on its box goes wherever that node's own piece could go.
- **Every wire that crosses its edge gets its own piece on the closed box** (Alan, 2026-12-23). There can be several in and several out.
  - Wires coming in, such as from a Device left outside, are on the left, one piece for each wire and not one for the whole device. Each is named after the node inside that it feeds. If one node takes several, the piece also says which property row, such as "Move Marker: Position X" **(ours)**.
  - Wires going out, such as from a Synapse to a NeuroNode, are on the right (Alan, 2026-12-23).
  - A Device inside the Cortex that also feeds a Synapse outside has a piece on the right for each of those wires **(ours)**.
  - One drawing that goes to two NeuroNodes gets two pieces **(ours)**. A drawing inside that is not plugged in anywhere yet gets a piece too **(ours)**.
  - Dropping another Signal on a piece puts it in the old one's place on every row of that Synapse the old one is on **(ours)**. *Krondor, 2026-12-29 (slice 34b), as D97 has it; it was "that one property row only".*
- **Saved or copied, a Cortex takes only what is inside it** (Alan, 2026-12-23). Whatever is wired in from outside, such as a Device, is left behind.
  - The place it was wired into stays, empty, and the user attaches a new Signal there (Alan, 2026-12-23). On the closed box that place shows as an empty spot on the left, with the same name as before **(ours)**.
  - Until then the place counts as 0, or as off. A formula on that property row stays, and the Signal dropped there takes over the old one's name in it **(ours)**.
  - An Engram, a Kinesis, a Glia or a plugin left outside stays behind, and the rows it gave a Synapse go with it. A line names it **(ours)**. *Krondor, 2026-12-29 (slice 34c).*
  - To take a device along, put its node inside the Cortex first. A second node of the same device does it, if the first one is needed outside.
- **Open, a Cortex shows the wires between the nodes inside it** (Alan, 2026-12-23).
- **Cortexes and HoloFrames are different things.** A HoloFrame holds Vizlets only.
- **The name is Cortex** (Alan, 2026-12-22). It was "group" in earlier docs. **It has no relation to the old CortexUnit idea**, a plan for shareable Vizlet templates that was dropped on 2026-12-03 (D23) and stays dropped. The docs must say so wherever Cortex is introduced.
- **A Cortex cannot be turned on its box.** The Synapse inside it can plug into another Synapse outside, and a Kinesis there turns or moves the whole drawing. For a simple case, editing a copy of the Cortex is easier. It is the user's choice (Alan, 2026-12-22).

**Everything is copied, nothing is linked.** A Cortex, NeuroNode or any other node copied from one Vizlet to another has no connection back. Editing one never changes the other. Alan called this very important.

### A device the user does not have

A shared Vizlet may use a device the new user does not own. So may a Cortex, if the device's node was inside it.

- **The device's node stays, with everything it had before**: its name, its details, the Signals that were in use, and their wires. It is marked with a question mark, so the user knows to put in their own (Alan, 2026-12-23).
- **The user picks one of their own devices on the node,** and then matches its Signals with the ones the Vizlet was made with (Alan, 2026-12-24). The next part says how. The question mark goes away once a device is picked. Signals still waiting for a match have a mark of their own **(ours)**.
- **A single Signal can be replaced too:** drop any Signal of your own on one line of the marked node. It has to be the same type, an axis for an axis or a button for a button **(ours)**. It may come from another device, so two devices can take the place of one. The marked node goes away when its last wire is taken over this way **(ours)**.
- Until then its Signals count as 0, or as off, so the drawing shows but does not move **(ours)**.
- A closed Cortex with one inside says so in its title, such as "? 1 missing" **(ours)**. If only Signals are still waiting for a match, it says "1 to match" **(ours)**.

### Choosing another device for a node

When a Vizlet goes from one user to another, the new user has to be able to choose their own device on the device's node, and say which of its Signals do the work of the ones used before. All of this happens inside the node (Alan, 2026-12-24).

- **The picker is on every device node,** on a missing device and also on one the user owns, for example after buying a new stick **(ours)**. On a missing device it is open already, and on the user's own device a **Change device** button opens it, as in the mockup **(ours)**. It shows the user's devices as icons with their names, as in Input sources. A device of the same model as the old one comes first **(ours)**.
- **Picking a device changes this node only.** The node becomes the new device: its name, its axes and buttons, and its details. Other nodes of the old device, in this Vizlet or another one, stay as they are **(ours)**. StarVizion never changes a node's device by itself.
- **A matching list, Match Signals, then opens inside the node.** It has one line for each Signal of the old device that has a wire, and no lines for the others **(ours)**. Each line shows:
  1. the old Signal, with its number and its name, such as "Axis 3, ForwardThrust",
  2. what it drives, such as "Move Marker: Position Y",
  3. a picker for the Signal of the new device that takes its place.
- **The wires and the formulas follow the match.** All wires of the old Signal move to the new one, and the formulas use the new Signal's name. It works at once, without an OK button, as everywhere in StarVizion **(ours)**.
- **How a match is made (all ours):**
  - Signals with the same number and type are filled in at the start: axis 1 for axis 1, button 24 for button 24. That is a first guess, because another make of stick may use axis 1 for something else, so the list opens even when everything is filled in.
  - Only the same type can be picked, an axis for an axis and a button for a button.
  - Two old Signals cannot get the same new one. If the user picks one that another line already has, the two lines trade places, as in the mockup. A line that said "to match" then gets the Signal, and the other line says "to match".
  - Instead of picking from the list, the user can press a button on the line and then move the axis, or press the button, on the new device. An axis counts once it has moved about half its way, so a stick that trembles is not picked by accident. Escape stops waiting.
  - A Signal the new device does not have stays in the list as "to match". Its wires stay on the node, it counts as 0 or off, and formulas keep its old name until it is matched. The node's title says how many are left.
- **The list can be closed at any time and opened again later (ours).** It still shows the old Signals, also after a second change of device, and changing a line moves the same wires again. Picking the first device again puts every wire back where it was. Wires the user makes after the change are ordinary wires. They get a line only when the device is changed again.
- **Dropping a device's icon from Input sources on a device node does the same as picking it (ours).** So there is one way in which it works, and not two.
- In the mockup, a click on a Signal stands in for moving the axis or pressing the button, because a web page cannot read the device. In the app the device itself does it.
- **Example:** a throttle gauge was made with axis 3 and button 24 of a friend's throttle. The user picks their own throttle, which has 6 axes and 20 buttons. Axis 3 is filled in, but on this throttle that is a slider. The user presses the button on that line, pushes the throttle, and the line changes to axis 1. Button 24 does not exist here, so it says "to match" until the user picks button 5.

### A device that is unplugged

- **The drawing freezes where it was, and carries on when the device is plugged back in** (Alan, 2026-12-23). No crash, no big error message, and the Vizlet's window stays open. This replaces the answer of 2026-12-04, that the windows close.
- Only what that device drives freezes. Effects that run on time go on **(ours)**.
- One quiet line in Problems says which device is gone, and it goes away when the device is back **(ours)**.
- An unplugged device is not the same as a device the user does not have. Its node gets no question mark. Only the dot on the node shows that it is not connected **(ours)**. If the device was not plugged in when StarVizion started, there is no last value, so its Signals count as 0, or as off, until it is **(ours)**.

### Vizlets that adapt to their own shape

This is where Alan wants the design to go (2026-12-22), and the reason Vizlet Width and Height are always at hand. A formula compares the two and lays the parts out to suit:

- In a Synapse: `Rotation = VizletWidth > VizletHeight ? 90 : 0`
- On a Path's point that is switched on, also in the Synapse: `P5Y = VizletHeight / 2` *(not in the Engram since 2026-12-27, D86)*

A throttle gauge built this way stands up in a tall window. Copy the Vizlet, make the copy wider than it is tall, and the I-bar lies down and the triangle points the right way by itself. So:

- the choice sign `? :` works in both editors,
- a Path's points can be switched on, so the Synapse can set them, and
- the parts follow while the window is being resized. This also holds in a NeuroNode marked STATIC, although no Signal drives anything in it.

### Previews on templates

| Saved thing | Its card shows |
|---|---|
| Vizlet | A preview, like any other Vizlet |
| Engram | The shape it draws |
| Cortex | A small preview, its name, and which parts are in it |
| Anything with little to show | A box with its name, and perhaps a line on what it does |

### Puzzle pieces

Every connection keeps the puzzle-piece look (D43). Glia's piece is a diamond. Alan has agreed to that for now and may change it. The cross for Kinesis and the round orange piece for Plugin are **(ours)**.

## 1.5 The StarCalc area, in both editors

The Engram editor and the Synapse editor have the same StarCalc area: the text, its live result, and a pane of draggable pieces on its right (Alan, 2026-12-22). It is always there, whichever Engram or Synapse is open and whatever is plugged in. The label is **StarCalc** in both, not "Formula" or "Canvas". It is one part of the app used twice, offering different pieces **(ours)**.

| Piece | Engram editor | Synapse editor |
|---|---|---|
| What it is for | Making shapes. **No animation** | Changing things over time and from input |
| Own properties | Yes, everything on the Engram | Yes, the values of what is plugged in |
| Vizlet Width and Height | No (Alan, 2026-12-27, D86) | Yes |
| Signals and plugin items | No | Yes, those plugged in |
| Time | No | Yes |
| Maths functions, such as sin, cos, tan, atan2, deg | Yes, to bend and twist shapes | Yes |
| `smooth()`, `rising()` and `spin()` | No, they need time or input **(ours)** | Yes |
| Signs | Yes | Yes |

## 1.5a Engram editor

- It opens in a tab of its own (section 1.1). **The shapes are in the left pane,** where Input sources is on a Vizlet's tab, and Input sources is folded to one line above them. The Engram's node is in the middle, and the preview is on the right, as in the mockup (Alan, 2026-12-23). Under the preview is only StarCalc: a tab that holds nothing in the app is not shown (Alan, 2026-12-27, D86; before, there were also Into a Synapse and Into a NeuroNode).
- Tiles: the 15 shapes and 20 familiar names the app has, Text box, Text canvas, Grid, Dot grid, Polar grid, Radar, Custom formula, Audio (*since 44a, 2026-12-29*), and Bitmap greyed out for later. All tiles in the pane are equally wide and grow and shrink with it, five to a row, or fewer where the pane is too narrow for five (Alan, 2026-12-28).
- **One preview: the Engram alone,** with no preview buttons and no W and H (Alan, 2026-12-27, D86). In this editor the Engram is built, not the end result, which is the real Vizlet window, open and live while you edit. The preview shows everything set on the node and typed in StarCalc as soon as it changes. A Text box shows its own words, a Text canvas sample text. Under it stands how large the Engram is shown **(ours)**. Trying things out with a pretend stick or button belongs in the Synapse editor's Try it.
- **StarCalc is edited here.** Editing a preset's formula turns it into a custom shape; the preset itself stays as it is. "Back to" the preset is **(ours)**. A list of pieces beside the formula is dragged in or double-clicked.
- **Everything on the Engram is also a piece beside StarCalc, for every shape** (Alan, 2026-12-22): what it draws and its look. Dragging one into the text writes `BendAmount = 20`, with the value from its box on the node, and the value can be changed there.
- **A line can do maths on the Engram's own settings**, such as `Width = Radius * 2` (Alan, 2026-12-22). The box on the node then shows the result with an ƒ, and typing a number there replaces the formula **(ours)**. Two settings that depend on each other are an error **(ours)**.
- **It is one value shown in two places.** Changing the text changes the box, and changing the box changes the text **(ours)**. With In Synapse on, a Signal can drive it as usual.
- Dropped inside a formula, a piece writes only its name. Setting a value this way does not turn a preset into a custom shape; changing how the shape is drawn does. Both **(ours)**.
- **A Path's points can be typed in the StarCalc area** as well as dragged in the preview, so they can be exact (Alan, 2026-12-22). A gauge's line can then run from exactly 0 to 100, which is hard to hit with the mouse. A point can be a formula, such as `P5 = (0, Thickness * 10)`. A coordinate that is a formula does not change when its point is dragged, only one that is a number does **(ours)**. The text and the preview always show the same points.
- **A plain click adds a point at the end. Ctrl+click on the edge between two points inserts one there** (Alan, 2026-12-23), for Path and Closed outline.
- **A Path can have breaks** (Alan, 2026-12-22), so one Engram can hold several separate lines, such as a gauge's I-bar and its tick marks. In the text, a break is a line of its own between two points, and Closed joins up each part by itself **(ours)**.
- **A Line's bend shows in the StarCalc area and can be edited there**, not only in its BendAmount box (Alan, 2026-12-22). The box and the text always show the same number. A Line's two points can be typed there too **(ours)**.
- A Path has a bend for each stretch between two points, dragged in the preview or typed on its own line, such as `Bend3 = 10` for the stretch that ends at P3, as in the mockup **(ours)**. In the app today, a Path's stretches are always straight.
- The other shapes the app draws directly, such as Crosshair, Text and Grid, have no drawing formula to change **(ours)**. Their properties can still be dragged in and edited like any other shape's.
- **Grid** has Lines, Dots or Polar, with settings for each, and a choice, **Fill or Pixels** (Alan, 2026-12-27, D86). **Fill:** the grid covers the whole window and the user sets columns and rows, so 5 by 5 makes each cell 20% of the window's width and height, also with the Grid plugged straight into a NeuroNode. **Pixels:** the grid has the size in pixels that the user sets, and the user sets its columns and rows too, not the size of a cell (Alan, 2026-12-28, [D91](DECISIONS.md#d91-a-grids-cells-and-a-polar-grid-that-fills-the-window)). **A polar Fill grid** stretches into ovals, so its outer ring touches all four edges of the window; for round rings the window is made square or Pixels is used (Alan, D91). In the preview a Fill grid is drawn in a square. Only the Grid has this choice for now.

## 1.6 Synapse editor

- It opens in a tab of its own (section 1.1), and looks like the Synapse editor mockup (Alan, 2026-12-23). Edit opens it, and so does a double-click on an empty part of the Synapse node. A double-click on the title renames it (Alan, 2026-12-24).
- The Synapse's node with a live value on every property row, a preview, a **Try it** area, and two tabs: StarCalc and All formulas. No outputs.
- **StarCalc:** one text for the whole Synapse, one `Name = formula` line for each property, with its result at the right. Any other name makes a Variable. Copies are written here too. Inserted functions leave gaps to fill in. The single text is **(ours)**.
- **A value changed here changes only what this Synapse draws**, not the Engram's own box, because one Engram can feed several Synapses. A line that has not been changed here keeps showing the value from the Engram's box, also when that box changes (Alan, 2026-12-23).
- **All formulas:** a list of every Variable and every property row with its formula. Every Synapse has this tab, and it has the same pane of pieces to drag in as the StarCalc tab.
- **The left pane shows only what is attached to this Synapse** (Alan, 2026-12-23): a tile for each Signal, Engram, Kinesis, Glia and Plugin. Below the tiles are the settings of the one that is picked, with their In Synapse switches. An earlier version of the mockup also had tiles for things that were not attached. Those are not in the app.
- **Input sources is folded to one line at the top of that pane.** It opens, and a Signal can be dragged from it onto a property row (Alan, 2026-12-23). Picking a device there shows its Signals, because the graph is not in view **(ours)**. The Signal is then attached, so it gets a tile. If its device is not on the graph yet, its node appears there too **(ours)**.
- Try it has sliders for the Signals, test chat lines, Super Chats and memberships, Play again and Hide **(ours)**.
- **A value set on a node is written with the node's kind and the property row's full name, without the space** (Alan, 2026-12-23): `kinesis.PositionX`, `kinesis.ScaleX`. A plain `X` would not say whether it is the position or the scale. The mockups show the exact name of every property row. So a Position X that the throttle pushes further is `PositionX = kinesis.PositionX + Throttle / 2` in Fit, or `+ Throttle * 100` in Pixels. Glia works the same way, such as `glia.OuterGlow`, and so does the name on the left of a line **(ours)**. The Engram's own values stay `engram.Width`.
- A Signal on a colour property row goes between the Engram's colour and a colour the user picks: a button switches from one to the other, and an axis blends between them. The mockup always uses red as the second colour. In the app the user picks it. A plugin may also send a colour, which sets it directly.
- Property rows for a setting picked from a list can be driven too, with the option's name in the formula (section 1.4).

## 1.6a How everything is saved

- **Everything the user makes is in one database on the user's computer** (Alan, 2026-12-23): the Vizlets with all their parts, and the Library. Alan's reasons: moving a user's Vizlets from one version of StarVizion to the next has to be easy, and separate files for every part would become lots and lots of files. Krondor suggested it.
- **The templates are in the same database, in a section of their own** (Alan, 2026-12-23). They are read only. StarVizion brings them along, and a new version replaces that section **(ours)**.
- It is probably SQLite **(ours)**. Krondor chooses the library.
- **Deleting a node takes it out of the database,** unless it was saved to the Library, which is a separate copy. Today a deleted Synapse or Engram stays behind as a file. There is no more use for that, since every part belongs to one Vizlet **(ours)**.
- **Vizlets still share nothing.** Every part in the database belongs to one Vizlet, one thing in the Library, or one template. Using or copying something makes new parts.
- **The YouTube key stays outside the database, or Krondor encrypts it** the way Elite Intel does with its AI keys (Alan, 2026-12-23). StarVizion's own settings, such as the theme and the layout of the window, stay outside it too **(ours)**.
- **Saving works as it does now:** there is no Save button, a change is saved within half a second and never holds up the drawing, and the top bar says so when something could not be saved. A change is saved whole or not at all, so a crash never leaves half a Vizlet **(ours)**.
- **A flight does not depend on the database (ours).** It is read when a Vizlet is turned on or opened, and written when something is changed. The drawing runs from memory. So the number of saved Vizlets does not slow down the game. The number that are **on** at once can, and that is to be tested in 0.5.
- **Only what is in use is loaded in full (ours):** the Vizlets that are on, and those open in the EDITOR. For all others, only the name and the picture are read.
- **Going to a new version:** the database knows which version of StarVizion wrote it and which layout it has. A new version that changes the layout converts the database, **and makes a copy of it first** (Alan, 2026-12-23). That copy is built together with the first conversion. Alan wants to bring the gauges made in 0.5 into 1.0. There is **no** rule that every later version must open everything older: Alan turned that down.
- **If the database cannot be read,** StarVizion says so, leaves the damaged one where it is, and does not start with an empty one before the user agrees **(ours)**.

### After 0.5: export, import and backups

*In 0.5 since 2026-12-26 (Krondor and Alan, D84).*

Alan wants these, but not before 0.5 is built and tested (2026-12-23). They are slices 36 and 37.

- **Export and import.** A Vizlet or a part of one is exported to a file for a friend, and importing it makes a separate copy. The file types `.svvizlet`, `.svengram`, `.svsynapse` and `.svcortex` are for that only **(ours)**.
- **What an exported file says about a device:** its name, model, VID and PID, the numbers of its axes and buttons, and the names of its Signals, so the other person can see that something was meant for, say, forward thrust. **The serial number is left out** (Alan, 2026-12-23).
- **Automatic backups:** the first time StarVizion starts on a day, it makes one. At a limit, such as 7 or 30, the oldest automatic one goes when a new one is made. The user sets the limit.
- **Backups the user makes** with a button are never removed by StarVizion.
- **A backup holds everything the user made,** but not the templates. All of it can be put back, or single parts.
- *Krondor, 2026-12-29:* **a backup is one file, `.svb`,** a compressed archive with the database and the sound files it uses. How they are made (slice 37a) and put back (37b) is under [D78](DECISIONS.md#d78-after-05-export-import-and-backups).

### The tables

Alan sketched a table for Vizlets, one for each kind of node, the Library, the template library, and the Cortexes with what they are made of, and is not sure of the layout. This is a proposal that starts from that sketch. Alan has looked at it and agrees with it as the starting point, and is happy with whatever way works best (2026-12-23). The columns and an example are in section 1.6b. Slice 3 begins by going through it with Krondor, who may change it, as long as the rules above hold.

| Table | One row is | What it holds |
|---|---|---|
| `about` | The database itself | Which StarVizion version wrote it, and the number of its layout |
| `items` | One Vizlet, one thing saved in the Library, or one template; since slice 31c (2026-12-31) also each Vizlet of a saved HoloFrame, whose `inside` says which | Id, name, kind (Vizlet, Cortex, Engram, Synapse and so on), section (mine, library or template), the still picture, a short description, when it was made and changed |
| `windows` | The window of one Vizlet | Which item, its place and size, on top, click-through, locked, open at start, the outline, and whether it was on when StarVizion last closed |
| `nodes` | One node in a graph | Id, which item it belongs to, kind, name, place in the graph, which Cortex it is in if any, and its settings |
| `wires` | One wire | Which item, from which node and which of its pull-offs, the old Signal if another device was chosen, to which node and which property row, and its place in the list |
| `cortexes` | One Cortex in a graph | Id, which item, name, open or closed, place in the graph |
| `devices` | One device the user has had plugged in | Id, VID, PID, serial number, model, the user's name for it, its icon |
| `signal_names` | One Signal the user has named | Which device, axis or button, its number, the name |
| `holoframes`, `holoframe_members` | Slice 31a, 2026-12-31; the second one is called `holoframe_vizlets` | A HoloFrame, and which Vizlets are in it |

**Why it looks like this:**

- **All nodes are in one table, and not in one for each kind.** What every node has, such as its name and place, is in columns. What only its kind has, such as a circle's radius, is in `settings` as JSON text. A new kind of node or a new setting then needs no new table and mostly no conversion, and a Vizlet is loaded with a few simple reads. The price is that the database cannot check those settings by itself. StarVizion does that when it reads and writes them.
- **A Plugin node needs this most.** StarVizion cannot know a plugin's fields in advance, so it cannot have a table for them. The node's settings hold the plugin's name and version, and for each item, by its own name, whether it is on and what its values are. If the plugin is not installed or no longer has an item, the node and its wires stay, marked as missing, and nothing is thrown away.
- **The Library and the templates use the same tables as the Vizlets.** The section says which is which. A saved Engram is an item with one node, and a Cortex is an item with several. Using one is copying its rows with new ids. Sorting, searching and copying are then built once.
- **A Cortex does not need a list of its parts,** because a node can be in one Cortex only. The node says which.
- **The order of drawings** in a NeuroNode, of NeuroNodes in the Vizlet, and of Signals on a property row is the wire's place in the list.
- **A Device node also keeps the device's details and the names of its Signals in its own settings.** So a template or an imported Vizlet still shows them when the user has never had that device.
- **Deleting an item deletes its nodes, wires and Cortexes with it,** in one step.

## 1.6b The database in detail **(ours)**

Where the questions at the end of this section come out differently, the answers win over this section. We tried these tables and the example below in SQLite: making the Vizlet, copying it to the Library, exporting and importing it, and deleting it all worked.

### The columns

```sql
CREATE TABLE about (
  app_version TEXT NOT NULL,      -- "0.5.0"
  layout      INTEGER NOT NULL    -- goes up when the tables change
) STRICT;

CREATE TABLE items (
  id          TEXT PRIMARY KEY,   -- made once, never changes
  section     TEXT NOT NULL CHECK (section IN ('mine', 'library', 'template')),
  kind        TEXT NOT NULL,      -- vizlet, cortex, engram, synapse, kinesis, glia, plugin, neuronode
  name        TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  picture     BLOB,               -- the still on the card
  created_at  TEXT NOT NULL,      -- "2026-12-24T05:00:00Z"
  changed_at  TEXT NOT NULL,
  UNIQUE (section, kind, name)
) STRICT;

CREATE TABLE windows (
  item_id       TEXT PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
  x INTEGER NOT NULL, y INTEGER NOT NULL,
  width INTEGER NOT NULL, height INTEGER NOT NULL,
  on_top INTEGER NOT NULL, click_through INTEGER NOT NULL, locked INTEGER NOT NULL,
  open_at_start INTEGER NOT NULL,
  is_on         INTEGER NOT NULL  -- was it on when StarVizion last closed
) STRICT;

CREATE TABLE cortexes (
  id      TEXT PRIMARY KEY,
  item_id TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
  name    TEXT NOT NULL,
  is_open INTEGER NOT NULL,
  x REAL NOT NULL, y REAL NOT NULL
) STRICT;

CREATE TABLE nodes (
  id        TEXT PRIMARY KEY,
  item_id   TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
  kind      TEXT NOT NULL,        -- device, plugin, engram, kinesis, glia, synapse, neuronode, vizlet
  name      TEXT NOT NULL,
  x REAL NOT NULL, y REAL NOT NULL,
  cortex_id TEXT REFERENCES cortexes(id) ON DELETE SET NULL,
  settings  TEXT NOT NULL CHECK (json_valid(settings))
) STRICT;
CREATE INDEX nodes_by_item ON nodes(item_id);

CREATE TABLE wires (
  id        TEXT PRIMARY KEY,
  item_id   TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
  from_node TEXT REFERENCES nodes(id) ON DELETE CASCADE,  -- an empty place has no wire at all (slice 34c)
  from_port TEXT NOT NULL,        -- "axis 1", "button 24", "drawing"; "to match" while it waits
  old_signal TEXT,                -- the old Signal this wire was made with, after another device was chosen; else empty
  to_node   TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
  to_port   TEXT NOT NULL,        -- "row PositionX", "engram", "kinesis", "list"
  position  INTEGER NOT NULL      -- its place in the list; 0 is the top
) STRICT;
CREATE INDEX wires_by_item ON wires(item_id);

CREATE TABLE devices (
  id     TEXT PRIMARY KEY,
  vid    INTEGER NOT NULL, pid INTEGER NOT NULL,
  serial TEXT,                    -- empty when the device has none
  model  TEXT NOT NULL,
  name   TEXT NOT NULL,           -- the user's name for it
  icon   TEXT NOT NULL
) STRICT;

CREATE TABLE signal_names (
  device_id TEXT NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
  kind      TEXT NOT NULL CHECK (kind IN ('axis', 'button')),
  number    INTEGER NOT NULL,
  name      TEXT NOT NULL UNIQUE,
  PRIMARY KEY (device_id, kind, number)
) STRICT;
```

What this makes the database take care of by itself:

- Deleting an item deletes its window, nodes, wires and Cortexes. Taking a node off the graph deletes its wires, as the × on a Device node has to. In SQLite this only works when `PRAGMA foreign_keys` is switched on each time the database is opened.
- Two things of one kind in one section cannot have the same name. Two Synapses inside two Vizlets can, because those are nodes and not items.
- A hat's four directions are buttons, with the numbers the app gives them today. So `signal_names` needs no kind of its own for them.
- Text that is not valid JSON is refused as settings. Whether the settings make sense, such as a radius being a number, is checked by StarVizion.
- *Not used since 2026-12-29 (slice 34c): an empty place is an input of a Synapse without a wire, which keeps its row, name and formula.* A wire with nothing in `from_node` was to be the empty place a saved Cortex keeps for a Signal that was left outside.
- **Choosing another device** (section 1.4) changes the node's settings and `from_port` of its wires. Each wire also gets `old_signal`, the key of one entry in the node's settings, such as `"old_signals": {"a": {"model": "Right flight stick", "vid": 4617, "pid": 2, "signal": "axis 1", "name": "Roll"}}`. The matching list is made from the two together. A wire keeps its `old_signal` when the device is changed again, so the list always shows what the Vizlet was first made with, and the first device can be put back. The serial number of the old device is kept there as well, and left out of an exported file as everywhere.

### An example: a dot that follows the stick's roll

The Vizlet "Roll Gauge" is a white dot that moves half as far as the stick. It is one row in `items`, one in `windows`, six in `nodes` and five in `wires`. Ids are shortened here.

**`nodes`** (the settings are shortened too)

| id | kind | name | settings |
|---|---|---|---|
| n1 | device | Right stick | `{"vid": 4617, "pid": 2, "serial": "B07", "model": "Right flight stick", "signals": {"axis 1": "Roll"}, "in_use_only": true}` |
| n2 | engram | Dot | `{"shape": "Circle", "Width": 20, "Height": 20, "look": {"fill": true, "colour": "#ffffff", "alpha": 1}, "in_synapse": []}` |
| n3 | kinesis | Dot Moves | `{"PositionX": 0, "PositionY": 0, "Rotation": 0, "unit": "fit", "in_synapse": ["PositionX"]}` |
| n4 | synapse | Roll Dot | `{"formulas": {"PositionX": "Roll / 2"}, "steps": [], "copies": false}` |
| n5 | neuronode | Dot Layer | `{}` |
| n6 | vizlet | Roll Gauge | `{}` |

**`wires`**

| from_node | from_port | to_node | to_port | position |
|---|---|---|---|---|
| n1 | axis 1 | n4 | row PositionX | 0 |
| n2 | drawing | n4 | engram | 0 |
| n3 | kinesis | n4 | kinesis | 0 |
| n4 | drawing | n5 | list | 0 |
| n5 | layer | n6 | list | 0 |

- **Changing the dot's width** writes one field in one row, n2.
- **Opening the Vizlet** reads its row in `items`, and every row in `nodes`, `wires` and `cortexes` with its id.
- **A YouTube node** would be one more row, with settings such as `{"plugin": "youtube", "version": "1", "items": {"chat.message": {"in_synapse": true}, "chat.showing": {"seconds": 5}}}`. StarVizion does not need to know those names in advance.
- **All settings are written, also those the user never changed.** Otherwise a later version with another default would change how an old gauge looks.

### How export uses this later (slice 36)

*Replaced (Krondor, 2026-12-30, [D78](DECISIONS.md#d78-after-05-export-import-and-backups)): the file is not JSON but a zip with a small database, so that a file from 1.0 can be imported in every later version, with the scripts that upgrade the user's own database. What is said below about ids, names and what is left out still holds.*

Alan's idea (2026-12-23), from Krondor's tables in Elite Intel: the settings are JSON in a field already, so exporting is mostly taking them out as they are. That holds. An exported file is one JSON text:

```json
{
  "starvizion": "0.6.0",
  "layout": 1,
  "item": { "kind": "vizlet", "name": "Roll Gauge", "description": "" },
  "window": { "width": 250, "height": 250, "on_top": 1 },
  "cortexes": [],
  "nodes": [
    { "id": "n1", "kind": "device", "name": "Right stick", "x": 20, "y": 20,
      "settings": { "vid": 4617, "pid": 2, "model": "Right flight stick", "signals": { "axis 1": "Roll" } } }
  ],
  "wires": [
    { "from_node": "n1", "from_port": "axis 1", "to_node": "n4", "to_port": "row PositionX", "position": 0 }
  ]
}
```

(Only the first node and wire are shown.)

- **Export** takes the item's rows from each table and puts each node's settings in unchanged, except that serial numbers are left out, also the ones of old devices. Whether the Vizlet is on is left out too.
- **Import** gives everything a new id, changes the wires to match, and adds a number to a name that is taken.
- Saving to the Library, using a template and duplicating a Vizlet do the same steps without the file. They are built in slices 3 and 28, so most of export is done by then.
- The layout number tells an importing StarVizion whether to convert the file first, with the same steps that convert the database.

### The questions for Krondor, before slice 3 is built

Krondor's Claude Code asks these one at a time, each with what it recommends and why, until nothing is left open.

1. **Elite Intel.** How are the tables there set up, and which fields hold JSON? What worked well, what was a nuisance, and what would you do differently now? Is there code or a way of working we should follow?
2. **The library.** SQLite through `rusqlite`, which is MIT licensed and can build SQLite into the program, or what Elite Intel uses? How does it build on Windows and Linux?
3. **One table for all nodes.** Does it hold up for a graph with hundreds of nodes? Which settings deserve a column of their own, because we search or sort by them?
4. **Checking the JSON.** What happens when a setting is missing, unknown or of the wrong type when it is read: a default, a line in Problems, or the node marked as damaged?
5. **Renaming a Signal.** Formulas use its name, also in Vizlets that are not loaded. Does renaming change the text in every formula in the database, or does the database store something that never changes and show the name in its place?
6. **Saving.** On which thread, and are changes gathered for half a second as now? What does the user see when the disk is full, or when another program holds the database?
7. **Two StarVizions at once.** Is a second one refused, or does it open the same database?
8. **Undo.** Does Undo (slice 33) stay in memory as planned, or would the database help?
9. **Pictures.** Are the stills in the database, or beside it, with hundreds of Vizlets? How large are they, and when is a new one made?
10. **Migration.** How is a layout change numbered, written and tested? Are the changes to tables and the changes inside the JSON handled in the same way? Where does the copy go, and when is it removed?
11. **Templates.** How do they get into their section at the first start, and how does a new version replace them?
12. **The YouTube key.** Does it stay outside the database, or is it encrypted as in Elite Intel?

## 1.7 Rules for the whole interface

1. Show choices as visible buttons. Do not hide them in dropdowns. Only a long list, such as a device's Signals, the fonts or the zoom levels, opens from a picker, as in the mockups **(ours)**.
2. No explanatory notes in the app. Tooltips come later.
3. Never a popup or new window from a link or Edit. Edit opens a tab inside the EDITOR. The only things that do open over the window are the Settings dialog, the colour picker (D29), the question when a second Kinesis or Glia is dropped on a Synapse, and the question before a Vizlet is deleted.
4. Anything that causes an effect goes through a Synapse.
5. Nothing is shared live between Vizlets. Everything used from the Library, or copied from another Vizlet, is a separate copy.
6. StarVizion never hard-codes what a plugin or a controller offers.
7. Everything on an Engram can also be set in StarCalc.
8. Every number box can be changed three ways: typing, dragging left or right, and small up and down buttons. This holds on the nodes and in both editors (Alan, 2026-12-22). A box that holds a formula does not drag; typing a number replaces the formula **(ours)**. Shift makes bigger steps and Alt finer ones, as in the mockup **(ours)**.
9. Nothing needs to be built to bring over what was made before the database (slice 3). Only Alan and Krondor use StarVizion.
10. Every node on the graph, of every kind, can be resized by dragging its edges, and its size is saved with the Vizlet. This changes only the node, never the drawing or the Vizlet's window (Alan, 2026-12-25, [D82](DECISIONS.md#d82-every-node-on-the-graph-can-be-resized)).

## 1.7a Windows and Linux: who decides

- **What Alan has said about how Vizlet windows behave is about Windows** (Alan, 2026-12-24): how they are drawn, stay on top, let clicks through, are captured, and work together.
- **Krondor decides the Linux side** (Alan, 2026-12-24). When something does not work on Linux, Krondor can change it as needed, without asking Alan. The one condition is that nothing on Windows breaks.
- **When the two cannot both be right,** Krondor and Alan work it out together (Alan, 2026-12-24). Claude Code does not pick one.
- What a user sees on Linux may differ from this plan where Linux needs it. Krondor records it in `docs/DECISIONS.md` as a decision for Linux, so nobody takes it for a mistake later (Alan, 2026-12-24).
- A change made for Linux in code that Windows uses too is checked on Windows before it counts as done, and the other way round (Alan, 2026-12-24).

**What is different on Linux today, and stays unless Krondor changes it:**

| On Linux | Where |
|---|---|
| Windows open through XWayland, or X11 itself. Without either they are plain Wayland windows, which cannot stay on top, be dragged or reopen in their place, and the Output Log warns about it | D52 |
| A Vizlet that is always on top, and is not a capture window, has no window manager. So it stays above everything and is in no taskbar, and StarVizion drags it itself. A capture window, or one that is not on top, is a normal window that OBS can list | D52 |
| Switching Always on top or Capture window makes the window anew in the same place | D52 |
| The main window is drawn with wgpu, where Windows uses OpenGL. The Vizlets are drawn with OpenGL on both | D32, D47 |
| A system that cannot do see-through OpenGL windows shows the Vizlet with a solid background and a warning, and StarVizion goes on | D47 |

## 1.8 Left for later

These wait on purpose. Version 0.5 does not wait for HoloFrames or Twitch, nor for the templates that need them: Twitch chat, combined streaming chat and the HoloFrame templates (Alan, 2026-12-22). *Amended (Krondor and Alan, 2026-12-26, D84): everything in this table is in 0.5: HoloFrames (31), Twitch and its two templates (32), export and import (36), backups (37).*

| | What | When it comes back |
|---|---|---|
| HoloFrames | The settings of a HoloFrame were in the start screen's Properties column, which is gone, so they need a new place. Its card also does not show yet whether it is on or off. The Vizlet Window tab also has to list the HoloFrames a Vizlet belongs to (Alan, 2026-12-23: later). *Talked through by Krondor and Alan, 2026-12-31 ([D113](DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them)): it has ON or OFF, and an editor of its own, where its trigger is set.* | When there is a good set of Vizlets to build them from, and Alan wants to talk them through. Slice 31 |
| Export and import, and backups | Section 1.6a | Slices 36 and 37, once 0.5 is built and tested (Alan, 2026-12-23) |
| Twitch | There is no Twitch code in the app, nobody has checked what Twitch offers now, and it is not settled whether it is built in, as YouTube is, or a separate plugin. | Krondor's to build, as most plugins will be (Alan). Slice 32. *In 0.5, built in like YouTube (Krondor and Alan, 2026-12-26, D84)* |

**Older question files this answers.** `Proposal-for-Alan-Reusable-Pieces.md`: a fixed drawing of several lines is one Path (1); a group has a preview and no settings (3), is not turned itself (4), has a piece for every wire that crosses its edge (5) and is called a Cortex (6). The app gets a choice of themes, a Path can have breaks, and a property row can take several Signals. `Questions-for-Alan-Copies.md`: all of it was about an older design and no longer applies.

## 1.9 Earlier decisions this replaces

**Do not build the left column.**

| Old way | Where it is written | New way |
|---|---|---|
| "Engram properties" box, with a fixed set of property rows and the rest under "+ More" | D48, Render 13e | "Synapse properties": two Vizlet property rows, then whatever is switched on |
| X, Y, Rotation, Colour, Glow, Opacity and Text are the Synapse's own slots | D33, D48 | The Synapse has none of its own. They come from Kinesis, Engram and Glia |
| Glow, edge fade, edge line and overall opacity on the Engram | D26, D33, D37 | Glia. Edge line and colour dropped |
| Gradient on the Engram, five stops at most, never changed by a Synapse | D33, D41 | Glia, any number of stops, can be driven |
| Drop shadow on every Engram | D55 | Glia only |
| Typewriter on the Text Engram | D55 | Kinesis |
| One Text shape | D55 to D57 | Text box and Text canvas |
| Two anchors, for size and rotation, both on the Engram only | D33 | One Pivot, on Kinesis, which can be driven |
| The Bar preset grows from its left end by itself | D33, Shape Presets | It grows from its centre, unless a Kinesis sets the pivot |
| An Engram never reads any data | D26 | Still true, except the Vizlet's width and height |
| One node per plugin field | D53 | One Plugin node with its items as rows |
| StarVizion's built-in list of each source's fields | D53 | The plugin describes itself |
| "Drop a Signal or value here" socket | D54 | Removed. Signals go on property rows |
| Width and height pull-off pieces on the Vizlet node | D50 | First two property rows of every Synapse |
| Exactly one drawing per NeuroNode | D43 | Any number of Synapses and Engrams, in one list the user orders |
| A Synapse has an Outputs side, and its values can go into other Synapses | D43, D48, Render 13e | Only the drawing comes out. All value outputs are removed (Alan, 2026-12-23) |
| Everything about a Synapse is edited in the right panel's Selected Node tab, StarCalc included | D24, `roadmap.md` | On the node, and in the Synapse's own tab |
| Three kinds of Synapse: plain, Motor and Sensory | D43, D48 | One, in the Library and on the node |
| A number box in Fit shows 0 to 1 | D48, `signals-and-synapses.md` | It shows a percentage, 0% to 100%. In formulas 1 is still the edge |
| `engram.X` and `engram.Glow` in formulas | D33, D48 | `kinesis.PositionX`, `glia.OuterGlow` |
| Anything picked from a list cannot be driven by a formula | D33 | It can, by the option's name |
| Unplugging a device closes the windows of the Vizlets that use it, and the user turns them on again by hand | `vizlet-and-node-system.md`, Device Disconnect Behaviour; Render 5b | The drawing freezes and carries on when the device is back. The windows stay open |
| A shared Vizlet's Signals become empty placeholders | `signals-and-synapses.md`, Placeholder Signals | The device's node stays with its information, marked as missing |
| One node in the graph for each Signal | D31, D43, D53, `signals-and-synapses.md`, `ui-layout.md` | One node for each device, with its Signals as pull-offs |
| A Signals panel with a tab for each device and plugin, from which single Signals are dragged | D24, `ui-layout.md` | Input sources: devices and plugins as icons, from which the whole node is dragged |
| One Signal on a property row, and a Signal dropped on a filled place takes the place of the old one | D43, D48 | A property row can take several. Dropping one adds it, and × takes one off |
| A Synapse with only outputs, plugged into another one to give it constants | D48 | Variables inside the Synapse that needs them |
| The lines a user adds to a Synapse's formulas are called Locals | D29, `signals-and-synapses.md`, `ui-layout.md` | They are called Variables. How they work does not change |
| Reading `engram.Colour` from an Engram with a gradient keeps the gradient | D41 | No use any more. The gradient is on Glia |
| A deleted node's Synapse, Engram or NeuroNode stays in the User Library | D35, `ui-layout.md` | It is gone, unless the user saved it to the Library |
| Double-clicking empty graph space, and opening a graph, fit it into view | `ui-layout.md` | Fit all does it. A graph is fitted only the first time it is opened |
| A template dragged onto the graph is first copied into the User Library | `ui-layout.md`, Library drawer | The copy goes straight into the Vizlet |
| How long a Showing lasts and how many lines a history keeps are set in the Selected Node panel | D53, D56 | On the Plugin node, and in the panel |
| A Copies number, for the whole Synapse or on each Engram's row | `Plan-Synapse-Copies.md`, `Questions-for-Alan-Copies.md` | The Copies switch and the Multiplier box |
| Start screen with a Properties column, a Library button in the bottom bar and Vizlets as a plain list | D24, `ui-layout.md` | Section 1.2 |
| Everything about an Engram edited in the Selected Node panel | D26, Render 10 | On the node and in the Engram editor. The panel shows the same values and starts folded |
| "Group", saved as `.svgroup` | D27, D45 | Cortex. In the database, and `.svcortex` when it is exported (the file ending is **(ours)**) |
| One file for each Vizlet, Synapse, Engram and NeuroNode in a User Library folder, or later one file for each Vizlet | D28, D30, D45, `holoframes-and-persistence.md`, Model 7 | One database. Files are only for export and import |
| One `.svdevice` file for each device | D45, Render 13a | In the database |
| A list of deletes that are still owed, because a file could not be removed | D51 | Not needed. The database deletes in one step |
| Which windows were on at the last quit is in `shown-vizlets.json` | D49, `holoframes-and-persistence.md` | In the database, and left out of an export |
| "Open when StarVizion starts" is in the Vizlet's file | D49 | It is saved with the Vizlet, and travels with it when it is exported |
| Any nodes can go in a group, and a closed group is a node with pins | D27, `ui-layout.md` | Only nodes that come before a NeuroNode. Closed, it is a box with a name and a preview |
| The v2 mockup is the definitive look | D24 | The four linked mockups in `docs/mockups/device-nodes` |
| A shape's own formula may read inputs, Variables and time | `starcalc-expression-engine.md`, Parametric Evaluation | Only its own properties, the Vizlet's width and height, functions and signs. Anything that moves goes through a Synapse |
| Editable shape formulas are not needed yet | D36, `build-plan/starcalc.md` | Needed for the Engram editor |

Still standing: a drawing is moved off the centre only by a Synapse (D26, D33), and stops at the Vizlet's edge (D42). Signals carry no meaning, wires are kept, the puzzle-piece look, Vizlet windows as they work today (D47), NeuroNodes always fill the window, a Library item is copied when used (D44).

## 1.10 What is open

**For Alan:** three questions since 2026-12-30, in [Questions-for-Alan-2026-12-30.md](decisions/Questions-for-Alan-2026-12-30.md): what the pivot does for vertical text (slice 46, built as answer A, to be tried by Krondor and Alan), whether a new Text canvas starts with its lines on the left, and whether a later Synapse's text effects still work on letters. Nothing on turned text (45), a Synapse's own size (47), copying to another Vizlet (42b) and folded wired buttons (40a) any more: answered on 2026-12-30 ([Answers-2026-12-30.md](decisions/Answers-2026-12-30.md)). Nothing on `spin()` any more: the three questions were answered on 2026-12-29 ([D93](DECISIONS.md#d93-spin-adds-up-over-time)). Nothing on the glows any more: both questions and the nine picks were answered on 2026-12-28 ([D92](DECISIONS.md#d92-every-engram-has-its-own-glows-and-words-have-both)). Nothing on the Grid either: both questions were answered on 2026-12-28 ([D91](DECISIONS.md#d91-a-grids-cells-and-a-polar-grid-that-fills-the-window)). Every earlier question has been answered too ([D81](DECISIONS.md#d81-alans-answers-on-the-05-plan)), and the answers are part of the design above.

What is left for Krondor to decide is how the database is built (section 1.6a), in slice 3, and how YouTube is shown (section 1.4, Plugin), in slice 21. Krondor also decides the Linux side (section 1.7a).

---

# Part 2. The build plan

## 2.1 Goal

**0.5 is the version Alan can fly Elite Dangerous with, in VR** (Alan, 2026-12-22 and 2026-12-24): Alan builds gauges in the new graph, sees them in the headset while flying, and finds them again the next day.

**It is for everybody, and not only for VR** (Alan, 2026-12-24). People play in many different ways, and making one way work must never break another. This is what 0.5 promises for each:

### The ways to play

| Way to play | What 0.5 promises |
|---|---|
| **VR** | Desktop+ captures each Vizlet's own window and places it in the cockpit. The Vizlet is see-through there and keeps moving while the game has focus and while another window covers it. Desktop+ remembers the place |
| **Borderless** | The Vizlet lies over the game, see-through and on top, and moves while the game has focus. With click-through on, the mouse goes to the game |
| **Windowed,** the game in a window with a border | The same as borderless. A Vizlet can also stand beside the game's window |
| **Exclusive fullscreen** | The Vizlets are on another monitor, and move there while the game has focus. 0.5 does not draw them over the game **(ours)**. Alan hopes that this will be possible one day |
| **Streaming with OBS** | Each Vizlet is a source of its own, see-through, and keeps moving while another window covers it |

- **This table is about Windows.** On Linux, Krondor decides what each way needs and how it is done (section 1.7a).
- **One Vizlet window serves all of these** (D32). Always on top, click-through and locked stay switches on each Vizlet, so the user sets it up for their own way to play. A fix for one way may not take away a switch, or change what it does, for another **(ours)**.
- StarVizion has no VR code of its own, and does not need any for this (D18). The limit with exclusive fullscreen is only about a monitor: in VR nothing has to lie over the game's window.
- **What is known to work today:** Alan tested VR, borderless and OBS on Windows, on 2026-12-14 and 2026-12-15 (`vr-overlay.md`). The docs have no test of windowed or of exclusive fullscreen with a second monitor. Those two are checked before slice 3 changes anything, so that we know what works now **(ours)**. On Linux, VR is not part of 0.5, because nobody has been able to try it yet (D18). The rest stays there as it is today, until Krondor changes it.

**What that takes:** the app looks and works like the four mockups, following Part 1. When every slice is done except HoloFrames (31), Twitch (32), export and import (36) and backups (37), that is 0.5. It does not wait for those four (Alan). *Amended (Krondor and Alan, 2026-12-26, D84): all four are in 0.5; 0.5 is every slice.* Section 2.8 says what comes next. The slices go in an order that leaves the app working after every one.

**The last check before it is called 0.5 (ours).** Every way in the table is tried once with Elite Dangerous. Alan does the one in VR, because Alan is the one with a headset. The others can be done by Alan or Krondor. This check is on Windows. What is checked on Linux, and when it is good enough there, Krondor decides.

1. In VR: a flight with several Vizlets in the cockpit: a gauge that follows a stick, a throttle gauge, YouTube chat, and one with a glow and an effect that moves. Then the same Vizlets on a monitor in the other ways, and in OBS.
2. They are see-through, with no black or white box behind them and no edge around a glow or a shadow.
3. They keep moving while the game has focus and while StarVizion's main window is minimised, and in VR and OBS also while another window covers them.
4. The game stays smooth with them on. How many can be on before it does not is written down, for VR and for a monitor.
5. The next day, after everything has been restarted, the same Vizlets are there again, without building or placing anything anew.

**Branch:** `v1.0-graph-refactor`, version 0.5.0.

## 2.2 How to work

- These follow `docs/build-plan/README.md`: one slice per session, exactly one marked **next**, in the order of section 2.3a, hand-off notes newest first, decisions recorded with who and when.
- "Done when" always includes the format check, clippy and the full test run, and Alan's or Krondor's own check of what is on screen.
- Anything marked **(ours)** is built as written, and the hand-off note says so, so that Alan can change it.
- **Stop and ask Alan when:**
  - the plan and the mockups do not say what to do, and the answer would change what a user sees or can do
  - something cannot be built as described, two parts of the plan disagree, or the plan and the code disagree (see "Protecting what already works")
  - something would break one of the rules in `CLAUDE.md`
  - something would make Vizlets work less well than today in one of the ways to play on Windows (section 2.1), also when it helps another
  - the slice is one of these: **3** (only if a rule of Alan's in 1.6a gets in the way), **13** (show the plugin description before building it), **16** (show the trial and the report), **31**, **32**, **36** and **37** (after 0.5)
- **Ask Krondor, not Alan,** how the database is built (slice 3), how YouTube is shown (slice 21), and **everything that is only about Linux** (section 1.7a). That goes before the list above: if one of those reasons comes up on Linux only, it is Krondor's to decide, and the slice does not wait for Alan.
- **Ask both** when Linux and Windows need different things and one of them would lose something. Write the question file for the two of them.
- **How to ask:** write `docs/decisions/Questions-for-Alan-<slice>.md`, with the choices, what each means for the user, and what you recommend. Alan decides; a recommendation is not an answer. Then go on with the next slice that does not depend on it.
- **Do not stop for** code structure, names inside the code, tests, or anything Part 1 already answers.
- **Checks on screen** can be collected. A slice waiting only for one is marked "built, to be checked", and the next slice can start **(ours)**.
- Claude Code does not commit. Alan and Krondor do.
- Once slice 33 is in, every later slice makes its own new changes undoable, and its tests check that.
- Something leaves its old place only in the slice that builds its new place, so nothing disappears in between.
- The order and the size of the slices are **(ours)**. Krondor may split one that is too big for a session.

### Protecting what already works

Alan does not want anything that works today to break, and does not want the wrong thing built (2026-12-23). So this holds for every slice:

- **Only what the slice names changes.** Everything the plan does not name stays exactly as it is, in what the user sees and in how it is saved.
- **Each slice says three things.** "Produces" is what it adds or changes. "Removes or replaces" is what goes on purpose, and nothing else may go. "Must keep working" is what is closest to the change and easiest to break. That list does not hold everything. The table below holds for every slice, and so does the table in section 1.7a, with what is different on Linux on purpose.
- **Before building, compare the slice with the current code.** This plan was written from the docs and the mockups, and not from the code. Show, together with the sources table:
  1. what the code does today in the places the slice touches,
  2. each place where that differs from what the slice says under "Today",
  3. what could break, and which test would show it. Where there is no test, write one first, on the code as it is.
- **Stop when the plan and the code disagree** in a way that changes what is built or what would be lost. Ask, and do not pick one of the two. A name or a path that has moved is no reason to stop.
- **After building,** run all the tests, and go through "Must keep working" one line at a time. The hand-off note says how each was checked.
- **A test may only be removed or changed** when it tests something the slice removes on purpose. The hand-off note lists each one.
- **No way to play may break another** (Alan, 2026-12-24). A slice that touches the Vizlet windows, how they are drawn, their see-through background, or drawing while a game has focus names "the ways to play" under "Must keep working". That means the whole table in section 2.1. The hand-off note lists what has to be looked at for each way. Claude Code cannot see into a headset or over a game, so it says "not checked yet" for each until Alan or Krondor has done it. Windows and Linux are listed apart. A fix for Linux must not change Windows, and what is only about Linux goes to Krondor (section 1.7a). Until then the slice is "built, to be checked". Only Alan can check VR **(ours)**.
- **A Vizlet made after slice 3 always opens.** When a later slice moves or removes a setting, the Vizlet loads without it, and the Output Log says what was left out **(ours)**.

| Works today | Where it is described |
|---|---|
| Vizlet windows: frameless, see-through, on top, dragged unless locked, their right-click menu, click-through, drawing on while the main window is minimised or a game has focus. They work in all the ways to play in section 2.1 | D18, D32, D47, D52, `vr-overlay.md` |
| Nothing is evaluated or redrawn while nothing changes, and both counters in the bottom bar show 0 | D21, D22, Render 5a |
| Sticks are read while a game has focus, found again after a replug or a restart, also without a serial number, and two alike sticks are told apart | D20, D25, `signals-and-synapses.md` |
| StarVizion only reads controllers and never sends anything to a game | `CLAUDE.md` |
| Formulas: everything StarCalc can do now, `smooth()` and `rising()` remembering for each Engram, a failed formula keeping its last good value, and its error in Problems | D39 to D41, `starcalc-expression-engine.md` |
| Synapses in a chain, each passing its drawing to the next, with the property rows of the Engrams in it (not values: those go in slice 5), one Engram feeding several Synapses, and wires that would make a loop refused | D43, D48 |
| Pieces dragged on and pulled off, names typed in place, Escape keeping the old name, Delete, zoom, and a Synapse resized by its edges | D43, D48, `ui-layout.md` |
| Saving by itself within half a second, and "All changes saved" in the top bar | D30, `ui-layout.md` |
| Vizlet tabs side by side or floating, and the window opening as it was closed | D46 |
| All 15 shapes and Text, drawn as they are now, with the ranges of their settings | D33, D37, `vizlet-and-node-system.md` |
| YouTube: connecting, reconnecting, every field, and the Try buttons | D31, D53, D56 |

## 2.3 The order at a glance

The stages group the slices by subject. Section 2.3a gives the order to build them in.

| Stage | Slices | What you get |
|---|---|---|
| A. Foundation | 1 to 8, 3a and 3b | The design in the docs, the database, the new Engram and Synapse boxes |
| B. New nodes | 9 to 21 | Kinesis, text shapes, Plugin, Glia, copies |
| C. Editors | 22 to 26a | Engram editor, grids, Synapse editor, editor layout, Settings |
| D. Library and start screen | 27 to 33, 36 and 37 | Library, start screen, templates, HoloFrames, Twitch, Undo |
| E. Cortexes | 34 and 35 | Folding part of a graph away, and saving it to use again |

## 2.3a The order to build in

**Go through the table row by row, each row from left to right.** Slice numbers are names, not the order. The order is **(ours)**, worked out from what each slice needs. Slice 25 is three sessions: 25a, 25b and 25c.

The slices in one row do not depend on each other, so Krondor can also run a row side by side in separate branches. That is optional.

| Round | Branch A | Branch B | Branch C |
|---|---|---|---|
| 1 | 1 Design in the docs | 2 Names and ids | 16 Glow and blur trial |
| 2 | 3 The database, **alone** | | |
| 3 | 4 Engram node | 26 Editor layout | 3a Device nodes |
| 4 | 5 Synapse properties | 8 NeuroNode list | |
| 5 | 3b Choosing another, missing and unplugged devices | 26a Settings and themes, then 26b Problems and Ctrl+F | |
| 6 | 6 Vizlet Width and Height | 10 Text box and canvas | 27 Start screen |
| 7 | 33 Undo and Redo, **alone** | | |
| 8 | 9 Kinesis | 22 Shape formulas | 28 Library |
| 9 | 13 Plugin node | 7 Outline and list settings | 11 Kinesis effects, first |
| 10 | 15 Glia | 23 Engram editor | 12 Kinesis effects, second |
| 11 | 20 Copies | 23f Width and Height lock, then 24 Grids | 17 Gradient |
| 12 | 14 Plugin items | 25a Synapse editor: tab, live values, preview | 18 Glow and blur: a, b, d, e, then c |
| 13 | 21 Chat history | 25b Synapse editor: StarCalc, then 25c: All formulas, Try it, then 22c `spin()`, then 26c New Vizlets easy to find | 19 Blend modes and the rest |
| 13a | 38 to 44, and 17d: in [the brief](build-plan/refactor.md#the-order) | | |
| 14 | 34 Cortexes in the graph | 29 Templates | |
| 15 | 35 Cortexes in the Library | 30 New from template | |

**Only when running a row side by side:**

- Each branch has its own copy of the repo folder and its own Claude Code session, told which slice number to do.
- A round starts from the merged result of the round before. Merge one branch at a time and run all the tests after each merge.
- Slices 3 and 33 touch almost everything, so nothing else that will be merged runs beside them.
- Only one slice in a round adds a new kind of node or reworks how a Synapse runs.
- A session writes only in its own slice's entry in the brief. A new decision gets its number when the branch is merged, so two branches never use the same one.
- Small conflicts are still likely between 4 and 3a, 26 and 3a (both change the left pane; merge 26 first), 5 and 8 (merge 8 first), 7 and 13, 15 and 23, and 30 and 35.

**What moved to make this work:** the layout (26) comes before the new nodes, so each new node's slice adds its own toolbar button, theme colours and Library card. The trial (16) is thrown away afterwards, so it can start at once.

**What Alan should know:** Vizlets made before slice 3 are not carried over. Until slice 17 is in, a slice that moves or removes something (3a, 5, 6, 9, 10, 11, 13, 15 and 17) can mean setting that part up again on Vizlets already made. So it is best not to build Vizlets meant to last before then.

## 2.4 Slices

### Stage A. Foundation

#### 1. Put the design in the docs: **next**

**Today:** the docs describe the old design in several places, and D57 is the last decision.
**Produces:** Part 1 recorded as new decisions from D58 on, with the replaced ones in 1.9 marked as replaced; `ui-layout.md`, `signals-and-synapses.md`, `vizlet-and-node-system.md` and `holoframes-and-persistence.md` brought into line; who decides about Windows and Linux (1.7a) in `docs/build-plan/README.md` and `vr-overlay.md` as well; this plan as a brief in `docs/build-plan`; the older briefs' slices moved or closed as in 2.5. No code.
**Removes or replaces:** Nothing in the app. Old decisions are marked as replaced and not deleted.
**Must keep working:** Every decision that 1.9 does not name stays in force. If Part 1 seems to contradict one that is not in 1.9, ask and do not mark it as replaced.
**Done when:** no doc still tells a reader to build something in 1.9's left column, and each new decision says who made it.
**Depends on:** nothing. Alan agreed to Part 1 on 2026-12-24.

#### 2. Names and ids: todo

**Today:** planned as Model 6, for separate files.
**Produces:** the parts of Model 6 that do not depend on files: names unique per kind in the Library, with new items numbered ("New Synapse 2"), checked wherever something is named, renamed or saved. The version stamps go to slice 3, and a fresh id for a clash goes to import, slice 36.
**Removes or replaces:** Nothing.
**Must keep working:** A copy inside a Vizlet keeps its name, so two Vizlets can each have an "XY Position" (D45). Vizlets that exist keep their names. Names of Signals follow their own rules (1.4, Device) and are not part of this. The title of a Vizlet's window, which is how a capture program such as Desktop+ or OBS can list it.
**Done when:** a name that is taken is refused within its kind and allowed across kinds, and new items are numbered.
**Depends on:** nothing. It can run beside slice 1.

#### 3. The database: todo

**Today:** Synapses, Engrams, NeuroNodes and Vizlets are separate files in one folder, and each device has a file for its names.
**Produces:** what section 1.6a says, up to "After 0.5": the database with its tables (section 1.6b), the version and layout number in it, the three sections (mine, library, template), saving as changes are made, and loading only what is in use. The template section stays empty until slice 29. The code that reads and writes the separate files goes, and so do the `.svdevice` files. What was made before is not carried over. This replaces Model 7. No export, import or backups.
**Before anything is built, question Krondor about the database** (Alan, 2026-12-23), with the list at the end of section 1.6b and anything else that comes up. Write the answers in `docs/DECISIONS.md`, bring section 1.6b in the brief into line with them, and build from that. What Alan decided in 1.6a is not up for change here. If one of those rules gets in the way, write it up for Alan (section 2.2) and wait.
**Removes or replaces:** The separate files for Vizlets, Synapses, Engrams and NeuroNodes, the `.svdevice` files, `shown-vizlets.json` and `pending-deletes.json`. StarVizion stops reading and writing them. **It does not delete them:** the old folder stays on the disk as it is **(ours)**.
**Must keep working:** Everything a user can build and see today, saved in the new way: each window's place, size and switches, the windows that were on coming back, and "Open when StarVizion starts"; the names of devices and Signals; a stick found again when its serial number was not known at first. `ui-layout.json` and `youtube.json` stay as they are, apart from what Krondor decides about the YouTube key. The drawing and the graph editor do not change in this slice. The titles of the windows. The ways to play (2.1).
**Done when:** a Vizlet survives a restart; two Vizlets can each have their own "XY Position", and changing one leaves the other; a deleted Vizlet stays deleted, and none of its parts are left in the database; closing StarVizion by force in the middle of a change leaves a whole Vizlet; a damaged database is reported and not replaced without asking; nothing is read from or written to the database while Vizlets are only being shown; and with 500 Vizlets saved and two of them on, starting up and memory use are measured and written in the hand-off note. **To check on screen:** all the ways to play, before the slice and after it. In VR, a Vizlet placed with Desktop+ is in the same place after a restart.
**Depends on:** 2. It comes early so that the new kinds of node are only ever saved in one way.

A later slice that has to change the layout of the tables also converts the database, after making a copy of it, so that the Vizlets Alan tests with survive. If that is not worth the work, the hand-off note says so before Alan starts the new build **(ours)**.

#### 3a. Device nodes: todo

**Today:** each Signal is a node of its own, and the left panel has a tab for each device with its Signals.
**Produces:** the Device node in 1.4: its Signals as pull-offs, the axes, the folding groups of eight buttons, live bars and lights, In use only, Device Info at the bottom, names, and the way it is saved. The left pane becomes Input sources with the devices as icons with their names underneath, temporary ones, guessed and changeable, and dropping one on the graph makes its node. The node for a single Signal goes. Plugins stay as they are in the pane until slice 13.
**Removes or replaces:** The node for a single device Signal, and the device tabs in the left panel. **The YouTube tab and the nodes for single YouTube fields stay** until slice 13.
**Must keep working:** Live values, search, renaming a device or a Signal, hats as four buttons, a name with a device's id in front when two clash, formulas following a new name, and a device found again after a replug. Signals still go onto a Synapse's property rows as they do today.
**Done when:** a stick dragged from its icon gives a node with the right number of axes and buttons; moving the stick moves the bars, and pressing a button in a folded group lights that group; one axis drives property rows on three Synapses at once, and ten Signals of one device are in use together; In use only and folding never hide a wire's Signal; a name given to a Signal shows in the formulas that use it and after a restart; an icon changed in Device Info shows in the pane and after a restart; the same device works from two nodes, and taking one off removes its wires and leaves the other's alone; and with the stick still, the app does not redraw.
**Depends on:** 3.

#### 3b. Choosing another device, missing and unplugged devices: todo

**Today:** not planned before. Start by checking what the app does now with a device it has never seen.
**Produces:** the marked node of a missing device; the device picker and the matching list on every device node, with setting a match by moving an axis or pressing a button, and what is saved for them; and dropping a single Signal on one line of a marked node. All of it as in 1.4. Also what 1.4 says about a device that is unplugged, which takes the place of Render 5b.
**Removes or replaces:** Render 5b's plan to close the windows, which was never built.
**Must keep working:** Today a device that is unplugged leaves its last values in place (Render 5a). That is what Alan wants, so check it and keep it. One alike stick must never quietly take the place of another. Reading the devices for a match changes nothing for the Vizlets that are on, and nothing is sent to a game. The window of a Vizlet stays open when a stick is unplugged, so Desktop+ and OBS do not lose it.
**Done when:** a Vizlet made with another device opens with that node marked and still draws; picking a device on it, and dropping one on it, both open the list with the same numbers filled in, and what that device lacks says "to match"; changing a line moves all wires of that Signal and the names in the formulas, and nothing else; picking a Signal that another line has makes the two trade places; moving an axis or pressing a button sets a line, an axis is refused for a button's line, and a stick that only trembles sets nothing; the list opens again after a restart with the old names in it; after two changes, picking the first device puts every wire back; another node of the old device stays as it was; it works in the same way for a device the user owns; a single axis dropped on one line takes over that one, and a button is refused there with a short message; a known device that is only unplugged is not marked; and pulling a stick's cable while its Vizlet is on freezes the drawing, leaves the window open and puts one line in Problems, and plugging it back in makes the drawing carry on by itself.
**Depends on:** 3a, 5.

#### 4. Properties on the Engram node: todo

**Today:** the node shows a title and a piece. Everything is edited in the Selected Node panel.
**Produces:** the folding sections WHAT IT DRAWS and LOOK on the node, and Visible under the title. Number boxes that can be typed in, dragged and stepped, for every node from here on. Fill alpha, Outline alpha and Outline colour are new. The two anchors, overall opacity, shadow, gradient and typewriter stay where they are until slices 9, 11, 15 and 17.
The Selected Node panel shows the same values, here and in every later slice that changes a node.
**Removes or replaces:** Nothing on the Engram is removed. The one Colour of today becomes the Fill colour, and is also the Outline colour until the user picks another **(ours)**.
**Must keep working:** Every shape looks the same as before the slice. All settings keep their ranges. The font list, bold, italic, Wrap Width, alignment and Lines grow on a Text. The Selected Node panel can still change everything it can now.
**Done when:** every shape can be set up on its node without the panel, a change in one shows in the other, and sections fold and remember it.
**Depends on:** 3.

#### 5. In Synapse switches and Synapse properties: todo

**Today:** the "Engram properties" box has fixed property rows and "+ More".
**Produces:** a switch per Engram property; the renamed box, whose property rows are what is switched on; an unwired property row showing the value from its node; "Filled only", a button on the box that shows only the property rows with a Signal or a formula. What each kind of Signal does on each kind of property row, and which Engrams a property row changes, is in 1.4. The Synapse's own X, Y and Rotation property rows stay until slice 9, Opacity until slice 15 and Glow until slice 18. Property rows for settings picked from a list come in slice 7. The Outputs side goes, and the title says SYNAPSE for every Synapse. The panel's lists of input pins and Object pins go. Locals are called Variables everywhere the user sees the word. A property row can take several Signals, each with its own ×.
**Removes or replaces:** The fixed property rows and "+ More"; the Synapse's own Colour and Text property rows, which now come from the Engram's switches; the Outputs side with every value output (number, text, colour, on/off and any other the code has), their pull-off pieces and the wires from them, and with it Synapses that only hold constants. The drawing's own pull-off piece stays. Also removed: the words MOTOR and SENSORY in the title; the lists of input pins and Object pins in the panel; the word Locals on screen. The Synapse's own X, Y, Rotation, Glow and Opacity property rows **stay** for now, as does "drop a Signal or value here" (until slice 6).
**Must keep working:** The Variables (Locals in the app today), in the panel: only their name on screen changes. Invert and Fit / Pixels on X and Y. A drawing going from one Synapse into another, and the next one still changing the Engrams in it. Resizing the node. On a Vizlet made after slice 3, a property whose property row was in use gets its switch turned on by itself, so the drawing does not change **(ours)**. What makes a NeuroNode LIVE is still worked out the same way.
**Done when:** switching a property on adds its property row at once, switching it off removes the property row and the Engram's own value applies, a Signal on a number property row drives the drawing, a needle follows a stick from two Signals on its Rotation property row, a property row with one Signal looks as it does today, a dot moved by one Synapse is turned red by a button on the Fill colour property row of a second one, and with that property row empty it keeps the colour it came with; and a Signal on a colour property row goes between the Engram's colour and one picked beside it (the mockup refuses this, and the plan wins); a Synapse has one pull-off piece, its drawing, and no way to send a value to another Synapse; the word Locals is nowhere on screen, and Variables made before the change still work; with two Engrams and a property switched on in one of them, the other does not change.
**Depends on:** 4.

#### 6. Vizlet Width and Height in every Synapse: todo

*Amended (Alan, 2026-12-27, D86):* an Engram no longer reads `VizletWidth` and `VizletHeight`; only a Synapse does.

**Today:** the Vizlet node has two pull-off pieces for them, and Synapses have a socket for loose Signals and values.
**Produces:** the two property rows first in every Synapse; the names `VizletWidth` and `VizletHeight` readable in an Engram's number boxes and in a Synapse's formulas (a shape's own formula follows in slice 22); the Vizlet node's two pieces and the D54 socket removed.
**Removes or replaces:** The two pull-off pieces on the Vizlet node, and the socket "drop a Signal or value here" with its list of other inputs.
**Must keep working:** The boxes for X, Y, width and height and the switches on the Vizlet node. A drawing still follows a resize while the window is being resized. Reading the size does not make a NeuroNode LIVE. What went through the socket before, such as a chat line and its author in one formula, now works by dropping both on the Text property row.
**Done when:** an Engram set to the Vizlet's width follows the window as it is resized, with and without a Synapse, and a property row that compares the two switches as the window goes from tall to wide.
**Depends on:** 5. Its property rows take several Signals, which is the way in once the socket is gone.

#### 7. The new outline, and settings picked from a list: todo

**Today:** an outline with a thickness only. StarCalc cannot name the options of a list.
**Produces:** outline alignment, style and spacing. Takes over the outline part of Render 13f. An In Synapse switch on every setting picked from a list, except Shape, and option names in StarCalc. The colour picker Alan decided on earlier (D29, D48): saved swatches first, then any colour, with Add to palette. It is used wherever a colour is picked. That it comes in this slice is **(ours)**. Until then the colour button of today stays.
**Removes or replaces:** Nothing. The outline of today becomes Centre, Solid.
**Must keep working:** Thickness, and how an outline looks now with nothing changed. The Line's and the Path's own Dashed settings stay as they are, since merging the line shapes is for after 0.5. When a Line or a Path has both, its own Dashed setting is used **(ours)**.
**Done when:** each alignment and style looks right on a circle, a star and a line; a button turns a solid outline dashed, with the two pickers and with a formula; a colour saved to the palette is there after a restart; and a mistyped option name gives a message that lists the real ones.
**Depends on:** 5.

#### 8. A NeuroNode's list of drawings: todo

**Today:** exactly one drawing.
**Produces:** any number of Synapses and Engrams in one NeuroNode, in one list with a socket for the next one; dragging a connection up or down to change what is in front; new ones landing as in 1.4; the same dragging for the NeuroNodes on the Vizlet node; LIVE or STATIC shown.
**Removes or replaces:** The rule that a NeuroNode takes one drawing, and that a new one takes the place of the old.
**Must keep working:** A NeuroNode with one drawing looks as before. Its name and its Visible switch. The order of the NeuroNodes on the Vizlet. The same Engram can be drawn twice, through two Synapses.
**Done when:** three Engrams and two Synapses draw in one layer in the order of the list, dragging any of them changes the picture at once, an Engram can be put above a Synapse, the order survives a restart, and unplugging one leaves the rest.
**Depends on:** 4.

### Stage B. New nodes

#### 9. Kinesis with Transform: todo

**Today:** Position and Rotation are the Synapse's own property rows. There is no scale. The Engram has two anchors.
**Produces:** the Kinesis node with its piece, plugging into a Synapse only, one per Synapse, with no socket for an Engram; Position, Rotation, Scale and one Pivot (9 dots and typed numbers, may lie outside the box) with switches; the Engram's two anchors gone; the Synapse's own X, Y and Rotation property rows gone. The Fit / Pixels button on the Kinesis and on the Synapse's property rows, always in step, with a percentage in the number box while in Fit. The names `kinesis.PositionX` and so on in formulas. Invert stays on the position property rows. The stop at the Vizlet's edge now applies to the new pivot.
**Removes or replaces:** The Synapse's own X, Y and Rotation property rows, the Engram's size anchor and rotation pivot, and the names `engram.X`, `engram.Y` and `engram.Rotation`. The Bar grows from its centre unless a Kinesis sets the pivot (1.9).
**Must keep working:** How Fit and Pixels work out a place, the stop at the edge, and Invert. A Text keeps its box (D57): its words wrap at Wrap Width or at the window and never run off it. An Engram with no Kinesis sits in the centre. The ways to play (2.1).
**Done when:** dropping a second Kinesis asks whether to reset the first, and No changes nothing, and the second one is gone from the graph; pressing Fit / Pixels on the Kinesis changes it on the Synapse, and the other way round, and the drawing does not move; 100% in Fit is the edge in a window of any size; a stick alone on Position X goes edge to edge in Fit, half as far with `/ 2`, and 1 pixel each way in Pixels; a dot follows a stick, and is half visible when the stick pushes it to the edge; an Engram sits off-centre through a Synapse with a Kinesis and no Signal; two Engrams on one Synapse each turn around their own pivot; the same two turn as one picture through a second Synapse, and **Alan has tried that and said whether it is too clumsy**; a bar fills from its left end; a needle turns around a point outside itself; Scale grows a drawing around its pivot; and dropping an Engram on a Kinesis, or a Kinesis on a NeuroNode, is refused with a message.
**Depends on:** 5.

#### 10. Text box and Text canvas: todo

**Today:** one Text shape.
**Produces:** the two shapes as in 1.4, with the same setting names on screen and in formulas.
**Removes or replaces:** The one Text shape. A Text that exists becomes a Text box **(ours)**.
**Must keep working:** Both shapes keep all of today's Text: installed fonts with the bundled one when a font is missing, bold, italic, Font Size, Wrap Width, alignment, Lines grow, and several lines (D55 to D57). Numbers in text through `format()`. The ways to play (2.1).
**Done when:** a Text box shows its words straight into a NeuroNode, a new canvas is blank with an empty formula, and typed words never reach a canvas.
**Depends on:** 5.

#### 11. Kinesis effects, first set: todo

**Today:** Typewriter is a setting on the Text Engram.
**Produces:** the way effects run and combine; the effects' lines on the node as in 1.4, with the value always showing and the In Synapse switch turning the effect on; Typewriter moved to Kinesis; Fade in; Wave.
**Removes or replaces:** Typewriter and its speed on the Text Engram.
**Must keep working:** The Typewriter's rules (D55, D56): letters that are not there yet keep their place, so the words never jump, and with a chat history only the new line is typed. The ways to play (2.1).
**Done when:** the node is the same length with effects on and off, a value is grey until its switch is on, a Wave whose height is 0 does not move or redraw, a button starts and stops it through a formula, all three run together on one text, they replay when the words change, and nothing keeps redrawing once they finish, apart from Wave. **To check on screen, in all the ways to play:** a Wave and a Fade in run smoothly while the game has focus.
**Depends on:** 9, 10.

#### 12. Kinesis effects, second set: todo

**Produces:** Slide in, Leave the same way, Shake, Scroll long lines.
**Removes or replaces:** Nothing.
**Must keep working:** The effects from slice 11, alone and combined. Text does not wrap again while it slides past the edge **(ours)**. A Vizlet's window still closes at once when it is switched off. The ways to play (2.1).
**Done when:** each works alone and with the others, on a shape and on text; a drawing leaves when Visible goes off or its plugin item ends, and stays up until it has finished leaving; and Slide in starts outside the window.
**Depends on:** 11, 13. The list of effects is as in 1.4.

#### 13. Plugin node, with YouTube describing itself: todo

**Today:** each YouTube field is its own node, from a list inside StarVizion.
**Produces:** one description a plugin fills in (items, groups, types, how to use them, kind of effect, and what its connection needs); YouTube filling it in; the Plugin node built from it; the plugins as icons under Plugins in Input sources, and the node made by dragging one onto the graph; the connection opening under a streaming plugin's icon when it is clicked, in place of today's YouTube tab; the one-node-per-field nodes removed.
**Removes or replaces:** The nodes for single YouTube fields, the YouTube tab in the left pane, and the list of fields inside StarVizion.
**Must keep working:** The connection, its messages and reconnecting; all of today's fields, with YouTube's name in front in formulas (D83); the seconds of a Showing and the lines of a history, set on the node; the Try buttons and typing your own; the key, which is never logged. The public plugin interface is only added to, never changed in a way that breaks a plugin (`CLAUDE.md`).
**Done when:** a made-up test plugin with different items gets a correct node with no change to StarVizion's own code, two YouTube nodes work in one graph, and YouTube can be connected and tried from its icon with no node on the graph.
**Depends on:** 3a, 5. The description affects the public plugin interface, so the plan is shown to Alan and Krondor before it is built.

#### 14. Plugin items in the Synapse: todo

**Produces:** the switched-on items as buttons at the Canvas property row, dragged or double-clicked into the formula, with the live result under it.
**Removes or replaces:** Nothing.
**Must keep working:** Typing a formula by hand on the Canvas property row, `format()`, and joining texts with `+`.
**Done when:** "author: message" can be built without typing a name, and shows a live chat line in the Vizlet.
**Depends on:** 10, 13.

#### 15. Glia with opacity and drop shadow: todo

**Today:** opacity and shadow are on the Engram, and the Synapse has its own Opacity property row.
**Produces:** the Glia node with its piece, plugging into a Synapse only, and folding groups; overall opacity; drop shadow. Both leave the Engram and the Synapse.
**Removes or replaces:** Opacity and drop shadow on the Engram, and the Synapse's own Opacity property row with the name `engram.Opacity`. Glow, edge fade and gradient on the Engram stay until slices 17 and 18.
**Must keep working:** How a shadow and opacity look now. Fill alpha and Outline alpha stay on the Engram. A Vizlet with a see-through background stays see-through. The ways to play (2.1).
**Done when:** turning on the shadow's main switch shows it with no Signal on the property row; its other values come from the Glia; a number typed on the property row also changes on the Glia; dropping a second Glia asks whether to reset the first, and the second one is gone from the graph; one Glia gives two Engrams on a Synapse the same shadow, and a Signal can drive the opacity. **To check on screen, in all the ways to play:** a drop shadow and a half see-through drawing look right, without a box or an edge around them.
**Depends on:** 5, 9, whose question about a second one it uses too.

#### 16. Trial: can we draw glow, blur and blending: todo

**Today:** none of these has ever been drawn.
**Produces:** a throwaway trial and a short report: glow, blur and the blend modes in a see-through Vizlet window on Windows and Linux, and in every way to play from section 2.1, with what each costs. What cannot be done well on Windows is brought to Alan, and on Linux to Krondor.
**Removes or replaces:** Nothing. No part of the trial goes into the app.
**Must keep working:** The app is not touched.
**Done when:** Alan has seen the trial on the desktop **and in the headset**, with Elite Dangerous running, and has seen the report. The effects have to be see-through in every way to play, OBS included, with no box around them, and must not make the game stutter. Slices 18 and 19 use only what passed in all of them. If something works in one and not in another, that goes to Alan. What works on Linux, and what to do there if it does not, Krondor decides.
**Depends on:** nothing. It is thrown away afterwards, so it can start early.

#### 17. Gradient on Glia: todo

*Split 2026-12-27 into 17a (the rule of [D88](DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse) on what is built), 17b (the gradient on the Glia) and 17c (the gradient in the Synapse), as in the [refactor brief](build-plan/refactor.md), which says what each does. Where this entry differs, D88 wins.*

**Today:** on the Engram, five stops at most.
**Produces:** the gradient bar as in 1.4, linear and radial, any number of stops; angle and amount driven from a Synapse; the Engram's gradient removed.
**Removes or replaces:** The gradient on the Engram, and the rule about reading `engram.Colour` from an Engram with a gradient (D41), which has no use after this.
**Must keep working:** A gradient from left to right looks as it does today. An Engram's one colour. The ways to play (2.1).
**Done when:** stops can be added, moved, removed and coloured on the bar, and an axis can drive the amount.
**Depends on:** 15.

#### 18. Glow, inner glow, blur and edge fade: todo

*Split into 18a to 18e; [the brief](build-plan/refactor.md) has them. 18a, 18b, 18d and 18e are built. 18d and 18e are Alan's changes to the glows of 2026-12-27 and 2026-12-28 ([D89](DECISIONS.md#d89-outer-glow-and-inner-glow-one-side-each-0-to-100-and-the-order-of-the-glia), [D92](DECISIONS.md#d92-every-engram-has-its-own-glows-and-words-have-both)), and win over what follows.*

**Produces:** those four on Glia, built the way slice 16 found best. The Synapse's own Glow property row goes.
**Removes or replaces:** The Synapse's own Glow property row and the name `engram.Glow`. Glow, edge fade, edge line and edge colour on the Engram, which can be set today but were never drawn. Edge line and edge colour do not come back.
**Must keep working:** Shapes without a Glia look the same and cost the same to draw as before. The ways to play (2.1).
**Done when:** each looks right on a shape, a line and text, a glow with no colour of its own takes the Engram's colour, and a Signal can drive the glow. **To check on screen, in all the ways to play:** a glow, a blur and a faded edge look right, without a box or an edge around them.
**Depends on:** 15, 16.

#### 19. Blend modes, tint, pulse and flicker: todo

**Produces:** the rest of Glia.
**Removes or replaces:** Nothing.
**Must keep working:** The effects of slices 15, 17 and 18, alone and combined. Opacity. The ways to play (2.1).
**Done when:** each works alone and with a glow, and an idle Vizlet with no pulse does not redraw. **To check on screen, in all the ways to play:** a blend mode, a tint and a pulse look right. A blend mode blends only with what is in the same Vizlet, and never with the game behind it **(ours)**.
**Depends on:** 16, 18.

#### 20. Copies and the Multiplier: todo

**Today:** not built. `Plan-Synapse-Copies.md` describes an older design and must not be built.
**Produces:** the Copies switch and the Multiplier box on the Synapse, as in 1.4; the count lines, the six words and `spread()` in StarCalc; `OffsetX` and `OffsetY`; an Engram's new name following in the box; a clear message with its line number for a mistake, more than 100 copies included. It copies Engrams only.
**Removes or replaces:** Nothing in the app.
**Must keep working:** A Synapse with Copies off draws exactly as before. Several Engrams on one Synapse keep their order. The ways to play (2.1).
**Done when:** four circles make range rings that follow the window; `Dot * (5, 3)` makes an even grid; a Kinesis moves all the copies together; when the Kinesis position reaches the Vizlet's edge it stops, while copies spaced further out go over it; one property that Glia adds, such as opacity, differs per copy; switching Copies off draws each Engram once and keeps the text.
**Depends on:** 9, 15.

#### 21. Chat history and the Super Chat queue: todo

**Today:** chat history exists as a field. Super Chats replace each other.
**Produces:** history as an item in the Chat group with its number of lines; each item's Showing deciding how long it stays; and what Krondor decides for how history looks, for Super Chats that arrive together, and for any special look of Super Chats and memberships. Start by asking Krondor those three.
**Removes or replaces:** How Super Chats replace each other today, if Krondor decides on a queue. In the mockup, Super Chats are in the chat history too. In the app they are not (D56). Krondor decides that as well.
**Must keep working:** Every field from slice 13. The time a Showing lasts. A quiet stream costs nothing.
**Done when:** several past chat lines show at once, an item leaves when its Showing time is up, and three Super Chats sent together behave as Krondor decided.
**Depends on:** 13, and Krondor's answers. It does not wait for a mockup.

### Stage C. Editors

#### 22. Editable shape formulas: todo

*Amended (Alan, 2026-12-27, D86):* an Engram no longer reads `VizletWidth` and `VizletHeight`; only a Synapse does.

**Today:** planned as StarCalc 6.
**Produces:** the read-only STARCALC section on the Engram's node (1.4). What StarCalc 6 describes, with `VizletWidth` and `VizletHeight` readable in a shape's formula, and lines such as `BendAmount = 20` that set an Engram's own properties, with maths on its other settings such as `Width = Radius * 2`, the choice sign `? :`, and formulas in a Path's points. An In Synapse switch for each Path point. Names the user adds to a custom shape's formula, each with a box and an In Synapse switch. Untouched presets keep their built-in drawing. Time, Signals, `smooth()` and `rising()` are refused in an Engram, with a message that says to use a Synapse.
**Removes or replaces:** Nothing. An untouched preset keeps its built-in drawing.
**Must keep working:** All presets look the same before and after. Formulas on Synapses, with time, `smooth()` and `rising()`, work as before.
**Done when:** StarCalc 6's tests pass, the node of every shape that has a formula shows it, a stick moves one point of a Path and leaves the others, a name such as `Spike` in a custom shape changes the drawing from its box and from a Signal, a shape can follow the Vizlet's size, a Path's points can switch from an upright to a lying layout, and a property set in the text is the same value as on the node.
**Depends on:** 5, 6.

#### 22c. `spin()`: built 2026-12-29

*Asked for by Alan, 2026-12-28 ([D93](DECISIONS.md#d93-spin-adds-up-over-time)). [The brief](build-plan/refactor.md) has the slice, and
[Questions-for-Alan-22c.md](decisions/Questions-for-Alan-22c.md) Alan's three answers.*

#### 23. Engram editor: todo

**Produces:** the shared StarCalc area in 1.5, offering an Engram's pieces, and the editor in 1.5a around it, in a tab opened by Edit on the node, without the grid tiles.
**Removes or replaces:** Nothing. The Engram can still be changed on its node and in the panel.
**Must keep working:** The Vizlet's tab, its graph and its zoom. The Vizlet's window shows every change at once. An Engram that feeds two Synapses changes in both.
**Done when:** Edit opens it in a tab beside the Vizlet's, with the shapes in the left pane and Input sources folded above them; the Vizlet's tab still shows the same spot on the graph; pressing Edit again goes to the open tab; every tile gives a correct preview; an I-bar can be drawn as one Path by placing points, then made exact by typing them in the StarCalc area, with a clear message for a mistyped point; Ctrl+click on an edge inserts a point between its two ends, and a plain click adds one at the end; a flower can be made both as a custom formula and as a filled Closed outline; ~~the preview's window can be made tall or wide to test formulas~~ (dropped, D86); every property of every shape is in the list beside StarCalc, and dragging it in gives its name and value, which then changes the same way from its box and from the text; one stretch of a Path can be bent without the others; one Path with breaks holds an I-bar and its tick marks; editing a preset's formula makes a custom shape.
**Depends on:** 4, 7, 10, 22, 26.

#### 23f. A lock between Width and Height: todo

*Added by Alan, 2026-12-27 ([D87](DECISIONS.md#d87-a-lock-between-width-and-height-on-an-engram)).*

**Today:** Width and Height are two separate boxes. A formula on one can read the other, such as `Width` in Height.
**Produces:** the chain between the Width and Height boxes, as in section 1.4, Engram, on the Engram's node in the graph editor and the Engram editor, and in Selected Node **(ours)**; the lock and its proportion saved with the Engram.
**Removes or replaces:** Nothing.
**Must keep working:** Unlocked, the two boxes are separate, as now. Formulas on an Engram's own settings, and an error for a circle. A box and its line in the StarCalc text are one value. What a Synapse does to Width and Height. All presets look the same.
**Done when:** a locked 20 x 20 Circle becomes 50 x 50 by typing 50 in Width, and a locked 40 x 20 shape 80 x 40 by typing 80; with a formula in either box, the other gives the same result in proportion; with a formula of its own in each, the chain is grey and does nothing; the same works from the StarCalc text; one Undo takes back both sizes; the lock is still on when the Vizlet is reopened; a locked size taken to 0 and back brings the other back with it; a Synapse that drives only Width leaves Height alone; with `Height * 2` in Width the chain is grey and the formula still works; unlocking leaves the box that followed a plain number at its size; a Trapezoid and a Heart have no chain.
**Answered by Alan** (2026-12-27): [Questions-for-Alan-23f.md](decisions/Questions-for-Alan-23f.md).
**Depends on:** 22a, 23b.

#### 24. Grids: todo

**Produces:** the Grid shape in Lines, Dots and Polar, and the four grid tiles.
**Removes or replaces:** Nothing.
**Must keep working:** The other shapes and their tiles.
**Done when:** a Grid set to Fill covers the Vizlet with no Synapse and follows a resize, 5 by 5 giving cells of 20% each way; one set to Pixels keeps its size, with the columns and rows the user sets; a polar Fill grid in a window that is not square has oval rings, the outer one touching all four edges; in the preview a Fill grid is a square, whatever the Vizlet's size (Alan, 2026-12-27 and 2026-12-28, D86, D91). It is for plain backgrounds; repeating a drawing is the Multiplier's job.
**Depends on:** 6, 23.

#### 25. Synapse editor: built 2026-12-27, as 25a, 25b and 25c (see the [refactor brief](build-plan/refactor.md))

**Produces:** the editor in 1.6, in a tab opened by Edit in the title bar or by a double-click on an empty part of the node (Alan, 2026-12-24), with its left pane, using slice 23's StarCalc area with a Synapse's pieces. Likely two sessions: first the StarCalc tab, live values and preview, then All formulas and Try it.
**Removes or replaces:** Nothing. Formulas can still be typed on the node's property rows and in the panel.
**Must keep working:** Variables keep their order, and each can use the ones above it. Errors show where they are typed. A formula with an error keeps the last good value in the Vizlet.
**Done when:** a formula can be built by dragging and by double-clicking, copies can be written in the same text and match the box on the node, an error says what is wrong, the StarCalc area and its pieces are there on a Synapse with nothing plugged in, the preview's window can be made tall or wide, Try it never changes the real Signals, the left pane lists what is attached and nothing else, and a Signal dragged from the folded Input sources onto a property row is attached here, and its device is on the graph.
**Depends on:** 3a, 7, 9, 13, 15, 20, 23, 26.

#### 26. Editor layout: todo

**Today:** close to this already, without folding panes, the Library tab, the one-row toolbar, or tabs for anything but Vizlets.
**Produces:** the layout in 1.3, with a row of tabs that can hold other things than a Vizlet, each with its own left pane, ready for the Engram and Synapse editors (slices 23 and 25); the zoom controls and the rules for zooming in 1.3. The Library tab and "+ New Vizlet from template" are added by slices 28 and 30.
**Removes or replaces:** The older arrangement of buttons and panels, but nothing that can be done with them. Double-clicking empty graph space no longer fits the graph, because Fit all does. Opening a graph no longer fits it each time, only the first time.
**Must keep working:** Tabs side by side and floating, and the whole layout coming back at the next start (D46), the main window moving to a screen that is there included. Renaming a tab with a double-click. × on a tab closes the tab and not the Vizlet. Output Log, Problems and the two counters. Always on top, click-through and locked. This slice does not touch the windows of the Vizlets.
**Done when:** the right pane starts folded, both panes fold and remember it, no open Vizlet gives a blank graph, and a test tab with its own left pane can be opened beside a Vizlet's, closed, and closes with it; the right pane is hidden on that tab and comes back as it was on the Vizlet's; clicking, dragging nodes and folding a tall node leave the zoom and the place as they were, also with a node far outside the view; Fit all brings every node into view; scroll bars show when something is outside it; two Vizlets each keep their own zoom, also after a restart. Vizlet Window has what Render 11 lists, with two exceptions: the list of HoloFrames waits for slice 31, and "When to show" waits until a plugin reports game modes **(ours)**.
**Depends on:** 3. Later node slices add their own toolbar buttons.

#### 26a. Settings dialog and themes: todo

**Today:** the gear does nothing, and the app has one dark theme.
**Produces:** the Settings dialog in 1.2a, with the four themes: dark, light, colour-blind friendly and high contrast. The other items that `ui-layout.md` lists under Global Settings are not part of this slice. The moving dashes on Signal wires, with their switch. Report what the dashes cost.
**Removes or replaces:** The gear that does nothing.
**Must keep working:** The dark theme looks as the app does now. The bottom bar's counters still go to 0 when nothing changes: the dashes redraw only the main window, never a Vizlet, and are not counted **(ours)**.
**Done when:** a theme applies at once and is remembered; every screen, node and puzzle piece is readable in all four; in the colour-blind friendly one, nothing depends on telling two colours apart; Vizlets look the same in each; and the dashes run from the Signal to the property row, can be switched off, and stop while the main window is hidden.
**Depends on:** 26. It comes before the start screen, so the new screens are built with themes in mind.

#### 26b. Problems with "Show in graph", and Ctrl+F: todo

*Alan, 2026-12-24: in 0.5, as its own small slice ([D81](DECISIONS.md#d81-alans-answers-on-the-05-plan)).*

**Today:** Problems is a plain list, and a node is found by looking for it.
**Produces:** "Show in graph" on a problem, which opens the Vizlet's tab and selects the node; Ctrl+F, which jumps to a node by its name. This is the one time the graph moves without the user moving it.
**Removes or replaces:** Nothing.
**Must keep working:** The list of problems and the count on its button. The zoom and place of every other graph.
**Done when:** a formula error appears in Problems and "Show in graph" selects its node, also in a Vizlet that is not open and for a node far outside the view; Ctrl+F finds a node by a part of its name.
**Depends on:** 26, 26a.

#### 26c. New Vizlets easy to find: todo

*Added by Alan, 2026-12-27 ([D90](DECISIONS.md#d90-a-new-vizlet-opens-at-the-top-right-with-an-outline)).* A new Vizlet opens at the top right of the main monitor, 10 pixels in, with an outline that a button on the Vizlet node switches off. [The brief](build-plan/refactor.md) has the whole slice.

### Stage D. Library and start screen

#### 27. Start screen: todo

**Today:** three panes with a plain list of Vizlets.
**Produces:** the layout in 1.2 with poster cards. The HoloFrames and Library columns are empty until slices 28 and 31.
**Removes or replaces:** The plain list, the Properties column, and the Library button in the bottom bar.
**Must keep working:** StarVizion asks before it deletes a Vizlet, as Render 6 planned. Turning a Vizlet on and off, opening it with a double-click, the names of new Vizlets, and which windows come back at the next start. What the Properties column was for stays reachable on the Vizlet node and the Vizlet Window tab. The ways to play (2.1).
**Done when:** a Vizlet can be made, turned on, renamed, duplicated, deleted and opened from its card, and LIBRARY and EDITOR swap in place and keep their state.
**Depends on:** 3, 26a.

#### 28. The Library: todo

**Today:** not built.
**Produces:** saving Vizlets and nodes to the User Library, read-only templates, previews as in 1.4, filters and search, in both the start screen's column and the editor's tab. Using an item makes a copy, with the + or by dragging the card. The Cortexes filter waits for slice 35.
**Removes or replaces:** Nothing.
**Must keep working:** + Engram, + Synapse and the other buttons still make an empty new node, not a copy from the Library. Deleting something in the Library never touches a Vizlet, and the other way round.
**Done when:** a Vizlet card dragged from the Library onto the Vizlets column makes a Vizlet there, which a double-click opens in the EDITOR; an Engram card dropped there is refused with a message; changing a copy never changes the Library's item, and templates cannot be changed or deleted.
**Depends on:** 2, 3, 26, 27. One Synapse card. Cards for Kinesis, Glia and Plugin are added by slices 9, 15 and 13, whichever come after this one.

#### 29. Vizlet templates, including YouTube chat: todo

**Produces:** the templates that ship, in the template section of the database. YouTube chat and the throttle gauge are required. The others come from the mockup's list, plus the simpler throttle gauge, range rings and a dot grid **(ours)**. Each is built with as few nodes and wires as it can be, since people will copy how it is made.
**Removes or replaces:** Nothing.
**Must keep working:** Vizlets of the user are never changed when the templates are added or replaced.
**Done when:** the throttle gauge's I-bar is one Path and its marker goes through a Synapse; it lies down when its window is made wider than it is tall, with the triangle pointing the right way; each template works on a clean install, one that needs a device shows it as a missing device, and one that needs a plugin says so.
**Depends on:** 3b, 14, 20, 22, 23, 24, 28.

#### 30. New Vizlet from template: todo

**Produces:** the toolbar button and its list.
**Removes or replaces:** Nothing.
**Must keep working:** + New Vizlet still makes an empty one, whose window opens at once.
**Done when:** picking a template opens the user's own copy in the editor.
**Depends on:** 29.

#### 31. HoloFrames: **blocked** (after 0.5, once there are Vizlets to build them from) *In 0.5 since 2026-12-26 (Krondor and Alan, D84).*

**Today:** not built (Model 3).
**Produces:** making a HoloFrame, also by dragging its card from the Library onto the HoloFrames column, dragging Vizlets into it, turning it on and off, and one or two HoloFrame templates.
**Removes or replaces:** Nothing.
**Must keep working:** A Vizlet that is in no HoloFrame works as before.
**Done when:** a Vizlet in two HoloFrames behaves as the HoloFrame doc says, and a template makes the HoloFrame and its Vizlets.
**Depends on:** 27, 29, and that talk, which also settles where the settings go. No other slice waits for it.

#### 32. Twitch, and combined streaming chat: **blocked** (left for later, section 1.8) *In 0.5 since 2026-12-26 (Krondor and Alan, D84).*

**Today:** there is no Twitch code in the app.
**Produces:** Twitch as a plugin that describes itself, then the Twitch chat and streaming chat templates.
**Removes or replaces:** Nothing.
**Must keep working:** YouTube, alone and beside Twitch.
**Done when:** a live Twitch line shows in the template, and the combined one shows both.
**Depends on:** 13, 29, and a decision on whether Twitch is built in. It is Krondor's to build (Alan). It starts by checking what Twitch offers now, and Alan agrees the list. No other slice waits for it.

#### 33. Undo and Redo: todo

**Today:** not built (Render 7). The two arrows in the top bar are always off and do nothing. Alan expected them to work.
**Produces:** what Render 7 describes, covering everything built so far. The arrows stay lit for as long as there is something to undo or redo, also after the change has been saved.
**Removes or replaces:** Nothing.
**Must keep working:** A change is still saved by itself. Undo saves the older state again like any other change. Keys such as Ctrl+Z in a text field undo the typing there.
**Done when:** Render 7's tests pass; a deleted Vizlet comes back; and after a change has been saved and the app left alone for a minute, Undo is still lit and still undoes it.
**Depends on:** 3, 5, 8. It comes early, right after the new Engram, Synapse and NeuroNode boxes, so that Alan can test with it. The exact place is **(ours)**.

#### 36. Export and import: **after 0.5** (Alan) *In 0.5 since 2026-12-26 (Krondor and Alan, D84).*

**Today:** not built (Model 4).
**Produces:** saving a Vizlet, a Cortex, an Engram or a Synapse to a file without serial numbers, and bringing such a file in, by a button or by dropping it on the window. What comes in is always a new, separate copy, with fresh ids, and a name that is taken gets a number. A device arrives as a marked node (section 1.4).
**Removes or replaces:** Nothing.
**Must keep working:** Vizlets that are there already never change when a file is brought in.
**Done when:** a Vizlet exported on one computer opens on another with everything in it, and its marked device shows its name, model, numbers and Signal names; the file has no serial number in it; importing the same file twice gives two separate Vizlets; and a damaged file, or one from a newer version, is refused with a clear message and changes nothing.
**Depends on:** 3, 3b, 28, 35.

#### 37. Backups, and putting things back: **after 0.5** (Alan) *In 0.5 since 2026-12-26 (Krondor and Alan, D84).*

**Today:** not built.
**Produces:** what section 1.6a says about backups: one a day by itself, a limit the user sets, a button for the user's own, and putting back everything or single parts.
**Removes or replaces:** Nothing.
**Must keep working:** Saving goes on while a backup is made, and a flight is not disturbed.
**Done when:** a second start on the same day makes no second backup; at the limit only the oldest automatic one goes, and the user's own ones stay; and one deleted Vizlet can be put back without changing the others.
**Depends on:** 3.

### Stage E. Cortexes

#### 34. Cortexes in the graph: todo

**Today:** a graph can store groups, but the editor cannot make them.
**Produces:** the rename from group to Cortex in the program; selecting nodes and making a named Cortex; opening and closing it; the closed box with its name, preview and sign of its parts; a piece for every wire that crosses its edge, in on the left and out on the right, as in 1.4; the wires inside it shown while it is open; copying it within a Vizlet and to another. Trying to include a NeuroNode or the Vizlet node is refused with a clear message.
**Removes or replaces:** The word group, in the program and in what is saved.
**Must keep working:** The drawing does not change when a Cortex is made, opened, closed or ungrouped, and neither does the order in a NeuroNode. Nodes keep their names, settings and wires.
**Done when:** a Device, a Synapse and an Engram fold into one box and still draw through a NeuroNode; two Signals from a Device left outside get a named piece each, and two drawings going out get one each; opening it gives back the same layout; the Synapse inside the closed Cortex plugs into another Synapse from its piece on the box, and a Kinesis there turns its drawing; and editing a copy in another Vizlet leaves the first unchanged; and that copy does not bring the two outside Signals along, but keeps an empty place for each that takes a new one.
**Depends on:** 3a, 8, 9, 13, 15. It does not need the Library, so it can move earlier.

#### 35. Cortexes in the Library: todo

**Today:** not built.
**Produces:** saving a Cortex to the User Library, the Cortexes filter, its card as in 1.4, and dragging it onto a graph as a separate copy.
**Removes or replaces:** Nothing.
**Must keep working:** The Library from slice 28, with its Vizlets and nodes.
**Done when:** a throttle Cortex saved from one Vizlet works in another once a Signal is dropped on its empty place; one that has an unknown device inside it shows that device as missing, and works once another device is picked and its Signals are matched; and changing either never changes the other or the saved one.
**Depends on:** 3b, 28, 34.

## 2.5 What happens to the slices already planned

| Planned slice | What happens |
|---|---|
| Render 13e, waiting for Alan's check | No separate check of the box. Slice 5 replaces it |
| Render 13f | The outline and the colour picker go to slice 7, and colour property rows to slice 5. Output flyouts are dropped, since a Synapse has no outputs. The moving dashes on wires (marching ants) go to slice 26a |
| Render 5b, unplugged devices | Replaced by slice 3b. The windows no longer close |
| Render 6, Library view | Replaced by slices 27 and 28 |
| Render 7, Undo | Slice 33 |
| Render 8, Signal Simulator | After this plan. It becomes an icon under Input sources |
| Render 11, Vizlet Window and Problems | Vizlet Window goes to slice 26. Problems with "Show in graph" and Ctrl+F are slice 26b, after 26a (Alan, 2026-12-24) |
| Model 3, HoloFrames | Slice 31, saved in the database |
| Model 4, export and import | Slice 36, on top of the database. A device stays as a marked node with its information, not as an empty placeholder (slice 3b) |
| Model 6 | Names go to slice 2, version stamps to slice 3, fresh ids for a clash to slice 36 |
| Model 7 | Replaced by slice 3, the database |
| StarCalc 6 | Slice 22 |
| Synapse Copies plan | Dropped. Slice 20 has the new design |

## 2.6 Out of scope

Changes to the line shapes (section 2.8), bitmap Engrams, tooltips and user documentation, the Excel-style formula helper, 3D, any action but sound (sound is slices 44a and 44b since 2026-12-29, [D105](DECISIONS.md#d105-a-sound-is-an-engram-and-its-file-is-starvizions-own-copy)), Elite Intel and Frameshift Command plugins (slice 13 prepares for them), and pulling editors off onto another monitor (Alan wants it after 0.5).

## 2.7 The prompts, for Krondor to paste

Before the first one, this file is in the repo as `docs/StarVizion-Refactor-Plan.md`, and the seven mockup files listed under "How to read the marks" are committed. Work in the StarVision repo, on `v1.0-graph-refactor`.

**Slice 1:**

```
Read CLAUDE.md, docs/build-plan/README.md and docs/StarVizion-Refactor-Plan.md in full.

Do slice 1 of that plan, "Put the design in the docs". It changes documents only. Do not change any code.

1. Record Part 1 in docs/DECISIONS.md as new decisions, starting at the next free number. Say who decided each and when.
   Anything marked "(ours)" was chosen for the plan. Alan has not gone through those one by one. Record them as that,
   and not as Alan's own decisions.
2. For every row in section 1.9, mark the old decision as replaced and point to the new one. Do not delete old text.
3. Bring docs/ui-layout.md, docs/signals-and-synapses.md, docs/vizlet-and-node-system.md and
   docs/holoframes-and-persistence.md into line with Part 1, and what docs/CODING_STANDARD.md says about Library files,
   and make the four mockups in docs/mockups/device-nodes the visual reference. Do the same for any other doc that still
   tells a reader to build something in the left column of section 1.9.
4. Make Part 2 a brief in docs/build-plan in the same format as the others, and update the other briefs as section 2.5
   says. The order is the table in section 2.3a, and slice 2 is marked next. Put section 2.8 in docs/roadmap.md.
5. Record section 1.7a as a decision of Alan's: Krondor decides the Linux side, as long as Windows does not break. Put
   it in docs/build-plan/README.md and docs/vr-overlay.md too, so that every later session reads it.
6. Every decision that section 1.9 does not name stays in force. Do not mark any other decision as replaced.

Before you edit anything, show me the list of files you will change and any place where the plan disagrees with the
docs in a way it does not mention. Wait for my OK. Do not commit.
```

**Every slice after that,** each in a new session, with the slice's number filled in:

```
Read CLAUDE.md, docs/build-plan/README.md and docs/StarVizion-Refactor-Plan.md.

Do slice <number> of that plan and nothing else, following the routine in docs/build-plan/README.md and sections
2.2 and 2.3a of the plan. Open the mockups the slice is about before you plan it.

Nothing that works today may break, except what the slice says it removes. Before you plan, read the current code the
slice touches and follow "Protecting what already works" in section 2.2. Tell me what the code does now, where that
differs from the slice's "Today", what could break, and which test covers it. If the plan and the code disagree, stop
and ask me. Do not choose between them, and do not change anything the slice does not name.

People play in VR, borderless, windowed, in exclusive fullscreen with a second monitor, and stream with OBS. No way may
break another; section 2.1 has the table. If the slice touches the Vizlet windows or how they are drawn, tell me what
has to be looked at for each. Do not say that one works before Alan or I have checked it.

If the slice says to question me about something first, do that before you plan, one question at a time, each with what
you recommend and why.

Show me that comparison, the sources table and your plan first, and wait for my OK. If you hit one of the reasons to
ask Alan in section 2.2, write the question file and tell me. Do not guess.

What the plan says about Vizlet windows is about Windows. I am Krondor, and I decide the Linux side (section 1.7a), so ask
me about anything that is only about Linux, and not Alan. A fix for Linux must not change how Windows works. If the two
cannot both be right, stop: Alan and I work that out together.

When the slice is done, run all the tests, go through its "Must keep working" line by line and tell me how you checked
each. Then mark it, write the hand-off note, name the next slice in the order of section 2.3a, and give me a commit
message. Do not commit.
```

## 2.8 After version 0.5

*Amended (Krondor and Alan, 2026-12-26, D84):* HoloFrames, export and import, and backups below moved into 0.5. After our own
tests, 0.5 goes to selected testers in the Matrix community; their bug fixes, improvements and a feature here and there make
it 1.0, the first public release. Being talked about for later, not decided: for 2.0, maybe controlling OBS, with code from
Krondor's YouTubeVocalizer (its Android app takes the place of a Stream Deck, runs OBS and reads chat aloud); and animating
V-tuber avatars. StarVizion's goal is a studio for gamers and streamers of all sorts, to animate things on OBS, in VR and
elsewhere.

**First, make it work and test it.** Use it in all sorts of ways, in all the ways to play, and build a lot of Vizlets and Cortexes with it. Find out how many Vizlets can be on at once before it slows down StarVizion or the game (Alan, 2026-12-23). Then Alan sets the next goals (Alan, 2026-12-22).

### Wanted next

- **Pulling editor tabs off** onto other screens, so that an Engram, a Synapse and the Vizlet can be edited at the same time (Alan, 2026-12-23).
- **HoloFrames**, with the list of HoloFrames a Vizlet belongs to.
- **Export and import** (slice 36), and **backups** with putting single parts back (slice 37). Section 1.6a says how Alan wants them.
- **The real icon set** for devices and plugins. Alan has ideas and wants to look into what is available first (Alan, 2026-12-23).
- **Themes for Vizlets and HoloFrames** (Alan, 2026-12-25, ideas and not yet decided). Users build themes for both. A Vizlet has a "Follow theme" toggle on its node, beside the others. In time the user themes the whole app, and a Vizlet can be set to follow that theme. The idea Alan likes most is a HoloFrame theme that sets the colours of the Vizlets inside it.
- **Keyboard and mouse as inputs** (Alan, 2026-12-24). First it has to be settled how StarVizion is not taken for a keylogger, and so for malware.
- **Maybe: a Vesicle node, and sharing values between Synapses again** (Alan, 2026-12-23). This is an idea, and Alan has not decided to build it.
  - The outputs in the app today are removed in slice 5, because Alan thinks sending out a value from a Synapse was probably the wrong idea. If sharing values comes back, it is designed again from the start.
  - The idea for it is a node called Vesicle. It would hold one Variable, worked out from the Signals wired into it, with a pull-off that can go to any number of Synapses. The Variables in 1.4 stay inside their own Synapse.
  - The reason for it is that Alan is concerned about how much goes into one Synapse. Whether it is needed shows once Alan has built Vizlets with 0.5 and seen how full the Synapses get.

### To revisit: lines, Path and freehand

*Alan, 2026-12-22. These are ideas to come back to. Nothing here is built for 0.5, and every preset stays as it is until then.*

- **One Path instead of many line shapes.** Line, Path, Curve, Dashed line, Polyline and Arrow are one family. A dashed line is a line with dashes on, and a curve is a line with a bend. They could all become Path, and anything one of them can do, all of them could do: more points, bends, dashes, end caps, breaks and fill.
- **Arrow heads** with a choice of shape, such as triangle, diamond or circle.
- **Joining two points** to close a shape so that it can be filled, as Illustrator does. For 0.5, Closed outline does this job (Alan, 2026-12-23).
- **A Freehand object**, which might be better than putting every line into Path.
- **A custom shape that does it all:** points, connections, bends and formulas together. For 0.5, Path, Closed outline and Custom formula are the tools (Alan, 2026-12-23).
- **Turning one shape into another,** such as a circle into a star, through its formula. Possible with a custom formula in 0.5, and Alan may want to come back to it.

Ellipses, rectangles, polygons, stars and the like are a different family and are not part of this.
