# StarVizion — Vizlets and the Node System

## The Vizlet

A **Vizlet** is the fundamental unit of StarVizion. It is a single overlay window composed of stacked NeuroNodes.

### Window Properties

- Frameless — no title bar, no border, no window chrome
- Transparent background by default (the user's nodes determine what is visible)
- Always-on-top — renders above other windows including the game
- Not resizable by OS window handles — resized only through the StarVizion editor
- Position and size are persisted across sessions

### User Interaction With a Live Vizlet

- **Left-click drag** — moves the Vizlet to a new position (unless locked)
- **Right-click** — opens a context menu with three options:
  - **Edit** — opens the Vizlet's editor panel inside StarVizion
  - **Lock / Unlock** — toggles whether left-click drag is active
  - **Close** — removes the Vizlet window from the screen

Vizlets are not dockable and do not snap to other Vizlets, monitors, or desktop edges. They float freely.

### Device Disconnect Behaviour

> **Replaced for 0.5** by [D65](DECISIONS.md#d65-another-device-a-missing-device-an-unplugged-device), in slice 3b of the [refactor brief](build-plan/refactor.md), built 2026-12-25. When a device is
> unplugged, the drawing **freezes where it was and carries on when the device is back**. The windows stay open, and
> Problems gets one quiet line. A device the user does not have is something else: its node stays, marked with a question
> mark, and the user picks another device on it. Closing the windows, described below, was never built. Do not build it.

**On first startup** — if a device referenced by a saved Vizlet is not present, a warning is shown in the editor. The Vizlet still loads; affected nodes are flagged with a warning indicator.

**During a session** — if a device disconnects while Vizlets are active:
- StarVizion shows a notification (non-blocking, dismissable)
- All Vizlets with nodes bound to the disconnected device perform a soft save (write current state to disk, in case it was not already saved)
- Those Vizlets close their overlay windows
- When the device reconnects, the user re-activates the Vizlets manually

StarVizion finds the affected Vizlets by following the Synapses that use the device's Signals downstream. The device appears in the Editor's Problems panel with a jump to the Synapse or node that uses it.

This behaviour is intentionally simple. Players who need visual confirmation of their controls rarely run without their HOTAS connected, so over-engineering reconnection logic is not warranted.

---

## The 0.5 Nodes

*Alan, 2026-12-22 to 2026-12-24 ([D63](DECISIONS.md#d63-what-plugs-into-what-the-engram-is-the-drawing-the-kinesis-how-it-moves) to [D75](DECISIONS.md#d75-cortexes-folding-part-of-a-graph-away)); the full text is in
[the refactor plan](StarVizion-Refactor-Plan.md), section 1.4. This section is what gets built. The older sections after
it say which slice of the [refactor brief](build-plan/refactor.md) replaces them.*

| Node | What it is | Plugs into |
|---|---|---|
| **Device** | A stick, throttle or other controller, its Signals as pull-offs | property rows on Synapses |
| **Plugin** | Data from a program, its items as rows; the plugin describes the node | a Synapse |
| **Engram** | Only a shape and its look (fill, outline, their colours and alphas). No position, pivot or effects | a Synapse or a NeuroNode |
| **Kinesis** | Position, Rotation, Scale, Pivot, transitions and animations | a Synapse, one each |
| **Glia** | Opacity, blend mode, outer glow, inner glow, drop shadow, blur, gradient, edge fade, tint, pulse and flicker | a Synapse, one each |
| **Synapse** | Where they come together and are changed | a NeuroNode or another Synapse |
| **NeuroNode** | A canvas with any number of Engrams and Synapses, in one list, top in front | the Vizlet |
| **Vizlet** | The window, with its NeuroNodes in a list | nothing |

- **Shapes:** the 15 shapes and their familiar names, **Text box** (labels) and **Text canvas** (text from a plugin),
  **Grid** (lines, dots, polar), and a user's own as a **Custom formula**, a **Path** (which can have breaks) or a
  **Closed outline**.
- **An Engram reads only its own settings:** its shape's numbers take a formula on them (*built 2026-12-25, Refactor slice
  22a*). It does not know the Vizlet's size; a Synapse does (*Alan, 2026-12-27, [D86](DECISIONS.md#d86-the-engram-editor-previews-the-engram-alone-and-an-engram-does-not-read-the-vizlets-size)*).
- **Its Width and Height can be locked together,** on a shape that has both (*built 2026-12-27, Refactor slice 23f, [D87](DECISIONS.md#d87-a-lock-between-width-and-height-on-an-engram)*). A new
  Circle and a new Square start locked, every other shape unlocked. A Synapse still changes only the one its row names.
- **With no Kinesis** a drawing sits in the centre and grows from its own centre, the Bar preset too.
- **The effects of a Glia and a Kinesis work by their value** (*Alan, 2026-12-27, [D88](DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse); built in Refactor slice 17a*):
  0 is off, 100% for Opacity. An In Synapse switch only hands a value to the Synapse. A new Glia or Kinesis has no effect.
- **A Glia's opacity** (*built 2026-12-26, Refactor slice 15a*): every Engram on its Synapse is that
  see-through. In a chain of Synapses the opacities multiply. An Engram has no opacity of its own any more. How it is built
  is in [D70](DECISIONS.md#d70-glia-effects).
- **A Glia's drop shadow** (*built 2026-12-26, Refactor slice 15b*): with an Alpha above 0, every Engram on its Synapse
  has the same shadow: the drawing again behind it, in the Glia's colour, Offset X right and Offset Y down. In a chain of
  Synapses the shadow of the Glia nearest the NeuroNode counts. An Engram has no shadow of its own any more. How it is built is in
  [D70](DECISIONS.md#d70-glia-effects).
- **A Glia's gradient** (*built 2026-12-27, Refactor slice 17b*): with an Amount above 0, every Engram on its Synapse is drawn in it, each
  by itself: areas, lines, words, and an outline that is "same as fill". It is linear at an angle, or radial, with any number of
  stops. In a chain the gradient of the Glia nearest the NeuroNode counts. With its one In Synapse switch on, a Synapse can change all
  of it (*slice 17c*). An Engram has one colour. How it is built is in
  [D88](DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse). Stretched over the Vizlet (*slice 17d*) it
  lies over the whole window and stays there, and each Engram shows the part it is on top of
  ([D103](DECISIONS.md#d103-a-gradient-can-lie-over-the-whole-vizlet)).
- **A Kinesis's effects** (*built 2026-12-26, Refactor slice 11*): Typewriter and Fade in bring a drawing in, Wave keeps
  it moving. On a text
  they work letter by letter, on a shape on the whole drawing. They play when the drawing appears and when its words change,
  and nothing redraws once they have arrived unless a Wave moves. *Refactor slice 12, 2026-12-27:* Slide in brings the whole
  drawing in from outside the window; Leave the same way plays the arrival backwards when Visible goes off or a text runs out of
  words, and the drawing stays until it has left; Shake makes it jump about; Scroll long lines lets a line too long for the window
  go by instead of wrapping. How they are built is in [D69](DECISIONS.md#d69-kinesis-placing-and-moving).
- **A Cortex** folds nodes that come before a NeuroNode into one box, and can be saved and used again. It has no
  relation to CortexUnit, which stays dropped (D23). *Built so far: making one, its open frame and Ungroup (Refactor slice 34a, 2026-12-29), the closed box with a piece for each wire that passes its edge (34b, 2026-12-29), and copying one, also to another Vizlet (34c, 2026-12-29).*
- **Vizlets that adapt:** a formula compares the width and the height (`VizletWidth > VizletHeight ? 90 : 0`), so one
  gauge can stand up or lie down. The formula is in a Synapse.

## Node System

> **Replaced for 0.5** by [The 0.5 Nodes](#the-05-nodes), in slices 3a, 5, 8 and 9 of the [refactor brief](build-plan/refactor.md). What follows is how the app works until then. Do not build more of it. The blank pane, filling the window, and shapes keeping their proportions stand.

A Vizlet is built from stacked **NeuroNodes**. Every node occupies the full Vizlet window size and contributes to the final visual output. A NeuroNode never has a position or size of its own inside the Vizlet: it is always exactly the size of the window and resizes with it. A NeuroNode used in two Vizlets of different sizes fills each of them (*Alan, 2026-12-04*). A NeuroNode is a **blank pane**: it has no shape and no look of its own. What is drawn on it is an [Engram](#engrams) (a stored drawing), usually moved and changed by a Synapse, plugged into the NeuroNode ([D26](DECISIONS.md#d26-engrams-what-is-drawn-is-its-own-node-synapses-change-it-a-neuronode-is-a-blank-pane)).

**Shapes keep their proportions** (*Alan, 2026-12-04*). A circle drawn in a square Vizlet is still a circle in a rectangular one, never stretched into an oval. The one exception is a polar Grid set to Fill, whose rings stretch to all four edges (*Alan, 2026-12-28, [D91](DECISIONS.md#d91-a-grids-cells-and-a-polar-grid-that-fills-the-window); Refactor slice 24*). *Since D33 (Alan, 2026-12-06):* a shape's settings (radius, length, font size) are in logical pixels and do not scale with the window. Positions follow the window: a Synapse's X and Y are measured from the centre, Fit (to each edge; Normalised before D48) or in Pixels ([Engrams and property rows](signals-and-synapses.md#engrams-and-property-rows)). Example: a Circle of radius 10 drawn at the centre is the same round dot, centred, in a 300 × 300 and a 300 × 100 window. Nodes are ordered by Z-order (higher values render on top). Multiple nodes can coexist within a single Vizlet.

There is exactly one layer type: **NeuroNode**. There is no separate static layer type: a grid Engram wired straight into a NeuroNode is still a NeuroNode, just one that no data reaches. The graph's node kinds are Signal, Synapse (Sensory, Motor or plain, [D43](DECISIONS.md#d43-graph-connections-are-puzzle-pieces-a-pins-name-is-its-formula-name)), Engram, NeuroNode and Vizlet.

### NeuroNode Modes

*Since 2026-12-25 a Synapse is no longer called Sensory or Motor (Refactor slice 5, [D72](DECISIONS.md#d72-one-kind-of-synapse-and-only-its-drawing-comes-out)). Live and Static are worked out the same way.*

NeuroNodes operate in one of two modes, determined by whether the node has input bindings — named **Live** and **Static** (earlier design generations called these "Reactive mode" and "Decoration mode"; same concepts, renamed):

**Live mode** — data reaches the node: at least one of its drawings comes through a **Sensory Synapse** (a Synapse that reads a Signal somewhere up its chain). The Synapse's slots drive what is drawn from those values. It re-evaluates and redraws when one of them changes, not every frame ([D22](DECISIONS.md#d22-signal-synapse-neuronode-vizlet-one-chain-evaluated-on-change)). This is how moving indicators and live readouts are built.

**Static mode** — no data reaches the node: an Engram wired straight in, or one changed only by Synapses no Signal reaches (**Motor Synapses**, fed time and constants, by themselves or by plain Synapses), so a Static node can animate (a glow, a breathe, a brightness wash) or size itself relative to the window, but it cannot react to a joystick, a button or game data. A Static node that reads no time is drawn once and cached; one that reads time is redrawn every frame while it animates. This is how tick marks, axis lines, centre markers, end stops, background gradients, pictures and frames are built.

The mode is not an explicit setting. A NeuroNode is Live if any value it uses comes from data: a Signal, or a Synapse that reads a Signal anywhere up its chain. Otherwise it is Static, even if it animates with time or uses Motor Synapses. Animation alone never makes a layer Live (*Alan, 2026-12-03; replaces the earlier rule that any binding makes a node Live*). Motor Synapses can be used on Live layers too, so a Live throttle bar can also pulse. StarCalc, in Synapse slots and scripts, is the only place behaviour lives: there are no animation settings outside it. The editor shows the mode on the node (see [UI Layout — Editor](ui-layout.md#editor-view)).

### Authoring Workflow: NeuroNode-First, Bind-on-Demand

*For 0.5: read "copied from the Template Library" as straight into the Vizlet ([D60](DECISIONS.md#d60-the-start-screen), [D64](DECISIONS.md#d64-a-device-is-one-node)).*

A Vizlet is authored **layer-first**, not input-first. The user creates a Vizlet, adds a NeuroNode and an Engram, and designs how the Engram looks — the layer starts in Static mode by default, with no input source chosen yet. Only when the user decides a specific layer needs to react to something does the editor require them to choose an input source for it; making that choice is what turns the layer Live. There is no upfront step where the user must pick a controller, axis, or button before they can start building a Vizlet's visuals.

This deliberately generalizes "input source" beyond just a physical controller — see [Binding a NeuroNode](#binding-a-neuronode) below for the full set of source types a Live NeuroNode can call out to.

When a layer needs to react, the user wires it in the Editor's node graph: a Signal of a Device node and the Engram into a Synapse (picked from the User Library, copied from the Template Library, or built new), and the Synapse's Draw output into the NeuroNode. Processing (smoothing, deadbands, combining inputs) belongs in Synapses, so several layers of a Vizlet can share one cleaned-up value instead of repeating the same maths; another Vizlet gets its own copy ([D44](DECISIONS.md#d44-nothing-is-shared-live-between-vizlets)). See [Signals and Synapses](signals-and-synapses.md) and [UI Layout](ui-layout.md).

### Engrams

> **Replaced for 0.5** by [D67](DECISIONS.md#d67-an-engram-is-only-a-shape-and-its-look), with the anchors as one Pivot on Kinesis ([D69](DECISIONS.md#d69-kinesis-placing-and-moving)) and gradient, opacity, glow, edge fade and drop shadow on Glia ([D70](DECISIONS.md#d70-glia-effects)), in slices 4, 9, 11, 15, 17, 18 and 22 of the [refactor brief](build-plan/refactor.md). What follows is how the app works until then. Do not build more of it. Edge line and its colour are dropped. Shapes with named settings and the preset library stand.

*Alan, 2026-12-04 ([D26](DECISIONS.md#d26-engrams-what-is-drawn-is-its-own-node-synapses-change-it-a-neuronode-is-a-blank-pane)). Replaces "a primitive chosen once on each NeuroNode". Reshaped by Alan, 2026-12-06 ([D33](DECISIONS.md#d33-engram-shapes-are-formulas-synapses-drive-their-settings)): shapes are formulas, and Engrams have no size or position of their own.*

> Since slice 9 (2026-12-25) the anchors and the slots X, Y and Rotation are gone: position, rotation, scale and one pivot are on the [Kinesis](DECISIONS.md#d69-kinesis-placing-and-moving).

An **Engram** is a stored drawing: a **shape** plus its **base look**. It has **no input pins**: it never reads data, time or position, and its values are set in the editor. A Synapse moves and changes it through its slots ([Engrams and property rows](signals-and-synapses.md#engrams-and-property-rows)); an Engram wired straight into a NeuroNode is drawn as stored, at the centre. That is for a completely static drawing, such as a background; anything animated or scripted goes Engram → Motor Synapse → NeuroNode (*Alan, 2026-12-07, [D36](DECISIONS.md#d36-engrams-into-neuronodes-native-presets-old-engram-files-dropped)*). One Engram can feed several Synapses. Engrams live in the Template and User Libraries like Synapses.

**A shape is a formula with settings.** The shape is a path its formula draws, and the formula reads the shape's named **settings**: an Ellipse's Width and Height, a Polygon's number of Sides, a Text's font and type-writer effect. There is no generic size, width or height: an Engram is not a box, and its settings say how big it is. Settings are in logical pixels (they follow the OS display scaling). A Synapse drives a setting by name (`Width = Throttle * 200`), so a horizontal bar, a Rectangle 10 high and 0 wide anchored at its left end, grows as the axis moves. *Alan, 2026-12-06.*

**Shape kinds:** Points/Line (Line is strictly two points, Start and End; Path is a line through any number of points, closed or not), Formula (StarCalc, see [Parametric Primitive](#parametric-primitive)), Text, Audio (*since 2026-12-29*, see [Audio](#audio)) and, later, Bitmap. Text has two shapes (*since 2026-12-25, Refactor slice 10*): a **Text box** is a label, its words typed on it or driven by a Synapse's Text row; a **Text canvas** has only the formatting (font, colour, effects, alignment), and its words come from a Synapse's Canvas row.

**The shape picker is a library of presets.** It lists the shapes and the familiar names as presets that set a shape's values: Circle is an Ellipse with equal sides, Hexagon a Polygon with 6 sides, Chevron an Arrow with no shaft, Ring an Arc (*Alan, 2026-12-06*). Picking one puts the formula that draws it, and its settings, into the Engram. Users see that every shape is a formula without having to write one; an advanced user can change the formula, as with After Effects expressions. The shapes and their settings are listed in [Shape Presets](#shape-presets). A bar is a Rectangle: there is no Bar type. Moving single points of a shape from a Synapse comes later.

**Two anchors** (*Alan, 2026-12-06; replaced by the Kinesis's Pivot on 2026-12-25, Refactor slice 9*). An Engram has no position of its own: Synapses place it with their X and Y slots. It has a **size anchor**, the point it grows from as its Width and Height change, which is the point X and Y place, and a **rotation pivot**, the point it turns around under the Rotation slot. Each is picked with a 9-dot grid on the shape's box (4 corners, 4 edge midpoints, the centre), as in GIMP, and stored as an X and Y from −1 to 1 on that box, 0, 0 being the centre, so points between the dots are possible later. The pivot follows the size anchor until the user moves it. Anchors are set on the Engram only; Synapses have no anchor slots.

*Built 2026-12-24 (Refactor slice 4, [D67](DECISIONS.md#d67-an-engram-is-only-a-shape-and-its-look)):* the fill and the outline each have a switch, a colour and an alpha, and both can be on. The outline has the fill's colour until another is picked. Lines and words take the fill's colour and alpha and have no outline. Shown is called Visible.

*Since Refactor slice 7a (2026-12-26) the outline also lies inside, on or outside the edge, and is whole, dashed or dotted, with
the gap between ([D67](DECISIONS.md#d67-an-engram-is-only-a-shape-and-its-look), "How the outline is built").*

**Base look:** fill (on/off), outline thickness, colour, opacity (*on the Glia since Refactor slice 15a, 2026-12-26*; before, its resting value, which a Synapse's Opacity slot changed live), shown, and effects: glow (amount and colour), edge fade, edge line (amount and colour) (*the glow is on the Glia since Refactor slice 18a, 2026-12-27; edge fade follows in 18b, and edge line is gone*). **Colour** is a single colour (*since Refactor slice 17b, 2026-12-27; the gradient is on the Glia*). Before, it was that or a **gradient** across the shape, left to right, with up to 5 stops: a start, an end and up to 3 movable middle stops. In the gradient editor, a stop's arrow is clicked to pick its colour, dragged to move it, and deleted to remove it. The gradient lives on the Engram only: a Synapse never changes it, though its Colour slot can replace it with a plain colour (*Alan, 2026-12-06*).

**Changed by Synapse slots** (*before slice 9; X, Y and Rotation are now the Kinesis's, and Opacity the Glia's since slice 15a and Glow since 18a*)**:** X, Y, Rotation, Colour, Glow, Opacity and Text on every Synapse, plus the settings of its Engrams' shapes, by name, and `Fill`, which reaches every Engram ([D37](DECISIONS.md#d37-file-format-2-d33s-engram-shapes-and-synapse-slots)). A blank slot keeps the Engram's value. *D33 replaces Krondor's fill slot of 2026-12-05 (Model slice 1) and D29's "size is each shape's main measure".*

**Switching an Engram's shape** (*Krondor, 2026-12-05, Render and editor slice 10*) keeps its look and gives the new shape's own values their starting points. Switching back starts the old shape afresh. *Built 2026-12-11 (Model slice 5):* picking a preset keeps the look and takes the preset's settings (*until slice 9, 2026-12-25, its size anchor too*). The starting values are in [Shape Presets](#shape-presets).

### Shape Presets

*For 0.5 the shapes, their settings, starting values and native drawing stand. What changes: the anchors went to Kinesis, so the Bar grows from its centre (slice 9, built 2026-12-25); gradients went to Glia (slice 17b, built 2026-12-27); settings picked from a list, such as End caps, can be driven (slice 7); single points can be driven (slice 22a, built 2026-12-25); Grid is there too (slice 24, built 2026-12-28).*

*Alan, 2026-12-06 ([D33](DECISIONS.md#d33-engram-shapes-are-formulas-synapses-drive-their-settings)).* **Every shape** has Fill (on/off), Outline thickness, Colour, Glow and Anchor X/Y. Fifteen shapes cover the familiar ones through their settings (Alan folded his first list of 31 into 14 the same evening, then split Path from Line):

| Shape | Its own settings | Covers |
|---|---|---|
| Ellipse | Width, Height | Circle (equal) |
| Rectangle | Width, Height, Rounded corners (on/off), Corner radius | Square (equal), rounded rectangle, capsule (the largest radius), bar |
| Triangle | Width, Height, Top point position | Equal-sided triangle (centre), right triangle (at an edge) |
| Polygon | Sides, Width, Height, Start angle, Corner radius | Diamond (4 sides), hexagon (6) |
| Trapezoid | Bottom width, Top width, Height, Top offset | Parallelogram (equal widths and an offset) |
| Star | Point count, Outer radius, Inner radius, Start angle | |
| Line | Start, End, Thickness, Bend amount, Dashed (on/off), Dash length, Gap length, End caps | Curve (bend), dashed line |
| Path | Its points, a bend for each stretch, breaks between points (*since 2026-12-26, Refactor slice 23d*), Thickness, Closed (on/off), Dashed (on/off), Dash length, Gap length; the rest to come | Polyline, closed outline |
| Arc | Radius, Start angle, Sweep, Thickness | Half circle (180), ring (360), pie wedge (full thickness), arc band |
| Cross | Arm length, Arm thickness, Angle | X (45) |
| Arrow | Length, Head width, Head length, Shaft (on/off), Shaft thickness, Angle (*since 2026-12-28, [D96](DECISIONS.md#d96-an-arrow-has-an-angle-and-points-up-and-the-shape-list-is-from-a-to-z)*) | Chevron (no shaft) |
| Crosshair | Arm length, Thickness, Centre gap, Centre dot (on/off) | |
| Tick marks | Count, Radius, Tick length, Thickness, Start angle, Sweep | |
| Bracket corners | Width, Height, Corner arm length, Thickness | |
| Heart | Size, Width-to-height ratio | |
| Grid (*since 2026-12-28, Refactor slice 24*) | Grid style (Lines, Dots, Polar), Grid size (Fill, Pixels), Border (on/off); in Pixels Width, Height; Lines: Columns, Rows, Subdivisions, Thickness, Centre lines (on/off); Dots: Columns, Rows, Dot size; Polar: Rings, Spokes, Start angle, Thickness, Centre lines (on/off) | Dot grid, polar grid, radar |

**How presets are drawn** (*Alan, 2026-12-07, [D36](DECISIONS.md#d36-engrams-into-neuronodes-native-presets-old-engram-files-dropped)*): natively in Rust first, but only if their settings still work as settings (rounded corners, star points, polygon sides). A preset that cannot support its settings natively is drawn through its StarCalc formula instead.

**Starting values** (*Krondor, 2026-12-11, Model slice 5; confirmed by Alan the same day, [D37](DECISIONS.md#d37-file-format-2-d33s-engram-shapes-and-synapse-slots)*). A user starts from something visible and adjusts it. Settings are named as formulas read them; lengths are logical pixels, angles degrees.

| Shape | Settings and starting values |
|---|---|
| Ellipse | `Width` 20, `Height` 20 |
| Rectangle | `Width` 40, `Height` 40, `RoundedCorners` off, `CornerRadius` 6 (cut to half the shorter side, so the largest makes a capsule) |
| Triangle | `Width` 40, `Height` 40, `TopPointPosition` 0 (−1 over the left edge, 0 the centre, 1 the right edge, like an anchor's X) |
| Polygon | `Sides` 6, `Width` 40, `Height` 40, `StartAngle` 270 (a point at the top), `CornerRadius` 0 |
| Trapezoid | `BottomWidth` 60, `TopWidth` 30, `Height` 30, `TopOffset` 0 |
| Star | `PointCount` 5, `OuterRadius` 20, `InnerRadius` 8, `StartAngle` 270 |
| Line | Start (−30, 0) and End (30, 0); `Thickness` 2, `BendAmount` 0, `Dashed` off, `DashLength` 6, `GapLength` 4; End caps Round (Flat, Round or Square; since Refactor slice 7b a Synapse can drive it) |
| Path | Points (−30, 10), (0, −10), (30, 10); `Thickness` 2, `Closed` off, `Dashed` off, `DashLength` 6, `GapLength` 4 |
| Arc | `Radius` 20, `StartAngle` 0, `Sweep` 270, `Thickness` 4 |
| Cross | `ArmLength` 20, `ArmThickness` 4, `Angle` 0 |
| Arrow | `Length` 40, `HeadWidth` 16, `HeadLength` 12, `Shaft` on, `ShaftThickness` 4, `Angle` 270 (up) |
| Crosshair | `ArmLength` 12, `Thickness` 2, `CentreGap` 4, `CentreDot` off |
| Tick marks | `Count` 9, `Radius` 40, `TickLength` 6, `Thickness` 2, `StartAngle` 135, `Sweep` 270 (a gauge) |
| Bracket corners | `Width` 60, `Height` 40, `CornerArmLength` 10, `Thickness` 2 |
| Heart | `Size` 30, `WidthToHeightRatio` 1 |
| Grid | Lines and Fill; `Width` 120, `Height` 120, `Columns` 6, `Rows` 6, `Subdivisions` 0, `Rings` 4, `Spokes` 8, `StartAngle` 270, `Thickness` 1, `DotSize` 2, `Border` on, `CentreLines` off. Only those its style and size use are shown |
| Custom formula | `Steps` 240 (3 to 1000), `Closed` on, `Thickness` 2 (used when it is open), and values that can be taken off: `Size` 40, `Wobble` 0.25, `Petals` 6 |
| Text box, Text canvas | `FontSize` 16, `Bold` off, `Italic` off, `WrapWidth` 0; the font family and alignment, and a Text box's words, are set on the Engram. The Typewriter is on Kinesis since Refactor slice 11 |

The familiar names change only what differs: **Circle** (an Ellipse), **Square** (a Rectangle), **Rounded rectangle** (60 × 30, corner radius 8), **Capsule** (60 × 20, corner radius 10), **Bar** (a Rectangle 100 × 10; it grows from its centre, or from the pivot of its Kinesis), **Equal-sided triangle** (height 35), **Right triangle** (top point position −1), **Diamond** (4 sides, 30 wide), **Hexagon** (a Polygon), **Parallelogram** (both widths 50, top offset 15), **Curve** (bend 20), **Dashed line**, **Polyline** (a Path), **Closed outline**, **Half circle** (start 180, sweep 180), **Ring** (sweep 360), **Pie wedge** (start 270, sweep 90, thickness 20), **Arc band** (sweep 120, thickness 10), **X** (a Cross at 45) and **Chevron** (an Arrow with no shaft). Counts (`Sides`, `PointCount`, `Count`) are stored as numbers and rounded when drawn, at least 3 sides or points. A new Engram's look is filled, fully opaque, shown, with an outline thickness of 2 and no effects. The grids (*slice 24*): **Dot grid** (Dots, 8 columns, 8 rows), **Polar grid** (Polar) and **Radar** (Polar, in Pixels, 160 × 100, 3 rings, 12 spokes, centre lines on).

**Drawn as stored** (*Krondor, 2026-12-11*): an Engram wired straight into a NeuroNode, or reached through Synapses without a Kinesis, is drawn with the centre of its box at the window's centre. A Text is placed at the centre by its alignment instead, since its box is known only once its words are laid out. Model slice 5 drew Ellipse, Rectangle and Text; Render slice 12 (2026-12-12) draws the other shapes and gradients ([D37](DECISIONS.md#d37-file-format-2-d33s-engram-shapes-and-synapse-slots)).

**Drawn natively** (*Alan, 2026-12-12, Render slice 12, answering Krondor's plan: 1A 2A 3A 4A 5A 6A 7a+b*). Every shape at every setting is drawn natively, so StarCalc 6 stays off the Path to 0.01 (D36).
- **The shape's box**, which the pivot is a point of: Width × Height for Ellipse, Rectangle, Triangle, Polygon and Bracket corners; Heart is `Size` high and `Size` × `WidthToHeightRatio` wide. Round shapes use the full circle around their centre, so they stay centred when they turn: Star (2 × `OuterRadius` across), Arc and Tick marks (2 × `Radius`), Cross (2 × `ArmLength`) and Crosshair (2 × (`CentreGap` + `ArmLength`)). Trapezoid, Arrow, Line and Path use the bounding box of what is drawn (a Line's and Path's of their points).
- **Polygon:** its corners lie on the ellipse that fills its box, so 6 sides in 40 × 40 is a regular hexagon (a little narrower than 40 when a point is at the top). `CornerRadius` rounds each corner with an arc, cut so it never takes more than half a side.
- **Fill:** Triangle, Polygon, Trapezoid, Star, Arc, Cross, Arrow and Heart are areas: filled, or outlined with the outline thickness when Fill is off. Line, Path, Crosshair, Tick marks and Bracket corners are strokes, always drawn at their own `Thickness`; Fill does not change them, except that a **closed Path** with Fill on also has its inside filled, each part between its breaks by itself (a part inside another is not a hole). A Crosshair's centre dot is always filled.
- **Line:** `BendAmount` moves the curve's middle that many pixels to the left of Start → End (a quadratic curve), so the Curve preset arches upward; a negative bend goes the other way. Each stretch of a Path bends the same way (*Refactor slice 23d, [D76](DECISIONS.md#d76-starcalc-in-both-editors)*). Dashes run along the curve, and the end caps go on every dash, as in SVG. A Path's ends and dashes are flat.
- **Arc:** `Thickness` runs inward from `Radius` (a pie wedge is the full thickness); a `Sweep` of 360 or more is a full ring, and a negative sweep runs anticlockwise.
- **Arrow** points where its `Angle` says, right at 0° and up at 270°: `Length` from tail to tip, the head `HeadLength` long at the tip. With no shaft it is the head alone, a filled triangle. **Cross:** each arm reaches `ArmLength` from the centre, turned clockwise by `Angle`. **Crosshair:** each arm runs from `CentreGap` to `CentreGap` + `ArmLength`; the centre dot is twice `Thickness` across. **Tick marks** run inward from `Radius` by `TickLength`, spread evenly over `Sweep` with both ends included (with a sweep of 360 or more the last does not repeat the first); a `Count` below 1 draws none. **Trapezoid:** a positive `TopOffset` moves the top edge right. **Bracket corners:** each arm is cut to half its side.
- **Grid** (*2026-12-28, Refactor slice 24, [D91](DECISIONS.md#d91-a-grids-cells-and-a-polar-grid-that-fills-the-window)*): its box is the window in Fill, and `Width` × `Height` in Pixels. It is only lines or dots, always drawn whatever Fill (the look's) says, and the outline does nothing on it. `Columns` and `Rows` divide the box evenly, 1 to 100 of each; `Subdivisions`, up to 20, puts that many lines in each cell, half as thick and at 35%. Dots are `DotSize` across, one wherever two lines would cross. `Rings`, 1 to 100, are evenly apart, ovals if the box is not square; `Spokes`, up to 100, run from the middle to the edge at 60%, the first at `StartAngle`. `Border` is the lines, dots or ring along the edge; in Fill they lie wholly inside the window. `CentreLines` is a cross through the middle, twice as thick. It is for plain backgrounds; repeating a drawing is the Multiplier's job.
- **Gradient** (*a Glia's since Refactor slice 17b*): over the box of what is drawn, at an angle or from its centre out, exact at every stop. Left to right is as it was on the Engram. A Text's letters are cut at the stops as shapes are, so words are drawn in it too. Stretched over the Vizlet (*slice 17d*) it goes over the window's box instead, and each corner is coloured for the place it ends up at.
- **Glow** (*a Glia's since Refactor slice 18a*), and **inner glow, edge fade, blur and shadow blur** (*slice 18b*): drawn on the graphics card, in the Vizlet's window ([D70](DECISIONS.md#d70-glia-effects)). Edge line is gone.
- **Blend mode, tint, pulse and flicker** (*a Glia's, Refactor slice 19, 2026-12-29*): a blend mode mixes each Engram with what the same Vizlet has behind it, on the graphics card, and never with the game. A tint changes the colours before they are drawn. A pulse and a flicker make the drawing more see-through and back, and only while one is above 0 does the window keep drawing ([D70](DECISIONS.md#d70-glia-effects)).
- *Krondor, 2026-12-12, guards added while building; the count limit set to 100 by Alan the same day:* a count above 100 is drawn as 100; dashes whose dash and gap together are under 1 pixel, or that would cut a line into more than 10,000 dashes, or on a line that is not finite, are drawn as a solid line; so a setting a Synapse drives out of range cannot stall a window's drawing. The Selected Node panel keeps each setting in a range (`ui-layout.md`, Right Panel), and a setting never holds infinity or not-a-number. A closed Path whose edges cross itself fills only the part that can be cut into triangles; its edges are still drawn.

**Every area has a formula to look at** (*built 2026-12-26, Refactor slice 22b, [D76](DECISIONS.md#d76-starcalc-in-both-editors)*): Ellipse, Rectangle, Triangle, Polygon, Trapezoid, Star, Arc, Cross, Arrow and Heart show the formula that gives the same outline, under STARCALC. It is only shown: the shape keeps its built-in drawing. Rounded corners are not in it. The shapes of points, of separate lines and of text have none, and say so.

A Path's points are placed in a small drawing area in the Engram editor. Text (font and its attributes, a type-writer effect with its speed; see [Text Properties](#text-properties)) and, later, Bitmap are shape kinds of their own, not formula shapes. **Grid** is one too, drawn in the app's own way (*since Refactor slice 24, 2026-12-28*).

**Settled with Alan, 2026-12-06** ([Shape-Answers-2026-12-06.md](decisions/Shape-Answers-2026-12-06.md)):
- **Names in formulas** are the setting's label in one word with capitals, the same rule as input variables: "Outer radius" is `OuterRadius`, read as `engram.OuterRadius`.
- **Angles are degrees** wherever a user types one, in Engram settings and in slots: 0 points right, 90 down, 180 left, 270 up (clockwise). StarCalc's `sin()` and the rest stay in radians; `deg()` and `rad()` convert.
- **On/off settings can be driven** by a Synapse (Fill, Rounded corners, Dashed, Closed, Shaft, Centre dot), so shapes can animate. End caps is a choice set on the Engram only. *Since Refactor slice 7b (2026-12-26) End caps, Lines
  align, Lines grow and the outline's alignment and style can be driven too, by their options' names
  ([D66](DECISIONS.md#d66-the-in-synapse-switch-and-the-synapse-properties-box)).*

### Parametric Primitive

*Built 2026-12-26 as the **Custom formula** shape (Refactor slice 22b, [D76](DECISIONS.md#d76-starcalc-in-both-editors)). It starts as a flower.*

The user writes where the outline is, `x` and `y`, as `t` goes from 0 to 1, and StarVizion joins the points. What a formula can say is in [Parametric Evaluation](starcalc-expression-engine.md#parametric-evaluation).

- **`Closed`** on: the outline goes back to its start and is filled and outlined as the other shapes are. Off: it is a line, `Thickness` wide.
- **Values of the user's own,** such as `Spike`, are added by name. Each has a box and an In Synapse switch, so a Signal can drive it.
- **Where it sits:** its box is what it draws, so without a Kinesis its middle is in the window's centre, wherever the formula puts it.
- **An outline that crosses itself** is filled only in part, as a closed Path is.

*Alan expects this shape to draw a great deal more than the fixed shapes (D26). How far it goes is worked out as StarCalc grows.* For pictures that no formula describes there is Bitmap.

### Bar Fill Options

*Superseded by [D33](DECISIONS.md#d33-engram-shapes-are-formulas-synapses-drive-their-settings) (no Bar type, no fill); the Bar was removed from the code by Model slice 5 (2026-12-11). A bar is now the Bar preset, a Rectangle.*

The Bar primitive's fill can originate from the midpoint (extends outward in both directions — suitable for bidirectional axes resting at centre), the low end (suitable for values ranging from zero to maximum, e.g. throttle), or the high end (reverses the direction — full value looks empty, suitable for countdown-style readouts).

### Bar and Bitmap Properties

*Settled by Krondor, 2026-12-04, Render and editor slice 9 (proof of concept):*

*The Bar bullet is superseded by D33, like Bar Fill Options above; the rest still holds.*

- **Bar:** centre position, length, thickness, rotation (0° points right, 90° down, like a Line), fill, colour,
  opacity, visible. The fill origin (above) is a choice, not an expression. From the low or high end, fill runs from
  0.0 (empty) to 1.0 (full); from the midpoint it runs from −1.0 to 1.0, so an axis can be fed straight in. Values
  outside are clamped. The bar's whole length is drawn as a faint track (its colour at 20%), so an empty bar still
  shows where it is.
- **Bitmap:** centre position, size, rotation, opacity, visible. Size is the image's longer side, so the image keeps
  its proportions. It turns about its own centre. It has no colour of its own: a theme does not tint
  images ([D81](DECISIONS.md#d81-alans-answers-on-the-05-plan)).
- **Fixed defaults** (what a property shows when its expression has never succeeded, per
  [StarCalc — Error Handling](starcalc-expression-engine.md#error-handling)): 0 for positions, sizes, rotation and
  fill; opacity 1; visible true; colour white.
- **Window variables are in egui points:** a Vizlet's `width` and `height` are its window's size in logical pixels,
  which are screen pixels at 100% display scaling.

### Text Properties

*Since 2026-12-25 (Refactor slice 10, [D68](DECISIONS.md#d68-text-box-and-text-canvas)) there are two shapes for text, **Text box** and **Text canvas**. What follows says "a Text" for both; only a Text box has words of its own. The type-writer went to Kinesis in slice 11 (2026-12-26, [D69](DECISIONS.md#d69-kinesis-placing-and-moving)); the drop shadow went to Glia in slice 15b (2026-12-26). Fonts, wrapping, alignment and Lines grow stand for both.*

*D33, 2026-12-06:* a Text Engram is the text's formatting; its words are fixed, or filled by a Synapse's Text slot from a text Signal. Alan adds a **type-writer effect** (on/off, with a speed).

Content (which can itself be a StarCalc expression producing a formatted string), font family, font size, bold, italic, color, and horizontal alignment. StarVizion ships one bundled fallback font used when a Vizlet references a system font not installed on the current machine — the import does not fail; the editor flags which nodes had their font substituted so the user can update them.

*Krondor, 2026-12-21 ([D55](DECISIONS.md#d55-a-text-engram-is-drawn-in-an-installed-font-with-bold-italic-a-drop-shadow-and-a-type-writer)):* the font family is picked from the installed fonts; a font not installed here is drawn in the bundled font and the Selected Node panel says so under the font. Bold and italic use the font's own faces, and are faked where it has none (always for the bundled font). Every Engram could have a drop shadow (offset and colour); *since Refactor slice 15b* it is the Glia's. The type-writer shows new words a character at a time; words that only add to the old ones carry on, other words start again, and a speed of 0 or less shows the whole text at once.

*Krondor, 2026-12-21 ([D56](DECISIONS.md#d56-a-chat-history-field-texts-of-several-lines-and-events-that-last-up-to-ten-minutes)):* a Text draws a line for each line break, each line set by its alignment, and its **Lines grow** (up, both ways, down) says which way more lines go from its X and Y: up keeps the newest line of a chat history in place. A type-writer on a scrolling history types only the new line.

*Krondor, 2026-12-21 ([D57](DECISIONS.md#d57-a-text-has-a-box-the-window-or-its-wrapwidth-its-lines-aligned-and-wrapped-inside-it-a-setting-a-shape-gains-loads-with-its-default)):* a Text has a box, as wide as its **WrapWidth** setting or the window when that is 0, placed by the position and Pivot X of its Kinesis (Pivot Y does nothing for a Text). Its lines are aligned left, centre or right inside the box and wrap at its edges.

### Bitmap Asset Handling

When a user adds a Bitmap node and selects an image file, StarVizion copies that file into its own managed resource folder. The Vizlet's saved data stores the relative path to the copy, not the original location — moving, renaming, or deleting the original file afterward does not break the Vizlet. When exporting a Vizlet or HoloFrame, the resource file is included in the export package. If a referenced resource file is later missing (a manual deletion, a corrupted export), the node renders as an empty placeholder and flags a warning in the editor.

### Audio

*Krondor, 2026-12-29 ([D105](DECISIONS.md#d105-a-sound-is-an-engram-and-its-file-is-starvizions-own-copy)), Refactor slices 44a and 44b.* An Engram whose shape is **Audio** is a sound: a file, WAV, MP3, Ogg Vorbis or FLAC of at most 10 MB, and a **Volume** from 0 to 1. It draws nothing and has no look. **Choose file** opens the system's window; StarVizion checks the file and copies it into its `sounds` folder, and the Engram keeps the copy's name. **Listen** plays it once. A file that is missing or damaged stays linked, and is said on the node and in Problems. A plugin's event, such as a Super Chat, on WHEN PRESSED of its Synapse plays it once; a controller's button does not. It plays to its end, unless its Vizlet is switched off or sounds are muted in the top bar.

### Binding a NeuroNode

*Since 2026-12-25 (Refactor slice 8, [D74](DECISIONS.md#d74-a-neuronode-takes-any-number-of-drawings)).* A NeuroNode takes **any number of drawings, in one list, the top one in front**. A drawing is a Synapse's drawing (the usual case) or an Engram wired straight in (drawn as stored, centred: a completely static drawing such as a background, confirmed by Alan on 2026-12-07, [D36](DECISIONS.md#d36-engrams-into-neuronodes-native-presets-old-engram-files-dropped)). It has no other inputs, no property expressions and no pin defaults. A Signal never goes straight into a NeuroNode: even one that only moves something goes through a Synapse that fills just the position slot (the template XY Position).

The sources a Synapse can read are listed in [Signals and Synapses](signals-and-synapses.md): controller axes and buttons (hat directions are buttons), keyboard keys, mouse axes and buttons, simulator and placeholder Signals, and fields from a provider or plugin through `starvizion-provider-api`.

A line is dragged up or down to change what is in front, an Engram above a Synapse included. A new Synapse lands just above the topmost Engram, and a new Engram at the bottom. The same drawing is on one NeuroNode once; to draw one Engram twice, send it through two Synapses. The NeuroNodes on the Vizlet node are a list of the same kind, and a new one lands in front.

### Redraw and Performance

A Vizlet is redrawn, whole, only when something it shows changed ([D21](DECISIONS.md#d21-ui-and-rendering-egui-on-wgpu-egui-snarl-for-the-graph-redraw-only-on-change)). Static layers are cached as textures and redrawn only when they change or the window is resized, so a redraw is mostly compositing cached layers plus drawing the Live ones. There is no hard cap on NeuroNodes per Vizlet; the editor shows a performance readout and soft warnings instead.

### Multiple NeuroNodes

A single Vizlet can contain any number of NeuroNodes, each bound to a different input or data source. All render simultaneously, stacked by Z-order, producing a composite visual — for example, a stick-grip Vizlet combining a circle moved by the stick's X/Y axes, a bar filled by a throttle axis, four circles each lit by a face button, and a text readout showing a computed value.

---

## Input Capture

StarVizion reads input from connected devices. Input capture has two distinct concerns handled differently:

**Device enumeration** — discovering available devices, establishing identity, detecting hot-plug events. StarVizion owns this itself, in its input layer (`crates/input`), on Windows and Linux, through **SDL3's joystick API** via the `sdl3` crate ([D20](DECISIONS.md#d20-controllers-are-read-through-sdl3s-joystick-layer)). Never SDL's gamepad API, which remaps devices to an Xbox layout. Nothing above `crates/input` knows SDL is there. It does not depend on any other application's device service.

**Reading values** — axis values and button states come from SDL's joystick events on StarVizion's own input thread, never the render thread. The input layer publishes each change as a [Signal](signals-and-synapses.md#signals), so only changes travel up the chain and nothing is evaluated or redrawn while inputs are still.

**Generic, never per-brand.** Every device is enumerated from what it reports about itself into one generic shape: axis 1..N and button 1..N. A Virpil stick, a Thrustmaster throttle and a no-name button box look the same to everything above the input layer. Every axis is normalized from the device's own min/max to −1.0..1.0; whether it has a centre is the user's choice in a Synapse.

### Supported Input Sources

- Analog game controllers — HOTAS, throttles, sticks, pedals, rudders, wheels, rotaries, sliders — any HID-class game controller the operating system exposes
- Gamepads — both analog axes and digital buttons
- Keyboard — any key, any combination, subject to the focus-scope caveat below
- Mouse — X/Y axes, scroll wheel, all buttons

Multiple devices can be active simultaneously. A single Vizlet may contain nodes bound to different devices.

**Hat switches** are treated as buttons at the input capture layer. Each hat direction is exposed as a separate boolean (pressed / not pressed). StarVizion does not treat hat switches as axes or POV values under any circumstances.

The hardware itself reports one 4-bit value rather than booleans (confirmed 2026-09-06 — see
[StarCalc](starcalc-expression-engine.md#input-variables)), so "the input capture layer" is precisely where the
expansion has to happen. It is not free, and nothing downstream should assume the device handed it flags.

### Latency Requirement

A change must reach the Vizlets that use it by the next frame, with no measurable latency added to the game's own input processing. Reading input never blocks the render thread. StarVizion only reads: it never opens a device exclusively.

### Multi-Device Identity

When the user has two physically identical controllers (e.g., dual identical HOTAS sticks), StarVizion must distinguish them. Device identity is established by StarVizion's input layer using vendor ID, product ID and **serial number**, with the device (port) path as the tie-break when serials are missing or identical (*Alan, 2026-12-02*). The serial keeps a stick recognised when it moves to another USB port; the path is still required when two identical-model devices report no serial or the same one, since VID/PID alone cannot tell them apart (some games' own binding files, such as Elite Dangerous's `.binds`, have the same limitation). Vizlet data stores that identity so Vizlets reload correctly across sessions.

### Hot-Plug

*Since 2026-12-25 the windows do not close, and the drawing carries on by itself when the device is back (Refactor slice 3b, [D65](DECISIONS.md#d65-another-device-a-missing-device-an-unplugged-device)).*

Connect and disconnect events come from SDL3's device-added and device-removed events and are surfaced by StarVizion's input layer, so replug is event-driven, not polled. What a Vizlet does then is in [Device Disconnect Behaviour](#device-disconnect-behaviour) above.

### Keyboard Capture — Global, Opt-In, v1

Input APIs generally only report keyboard state while the capturing application's own window has focus. True global (focus-independent) keyboard capture is a separate, harder problem, requiring a platform-native low-level input hook. This is a confirmed, well-diagnosed limitation from prior research on this exact feature — a prior prototype's keyboard-visualization Vizlet never worked, and even once its immediate cause was fixed, focus-scoping would have remained a second, unresolved problem.

**Confirmed for the first release: a platform-native global keyboard hook, not focus-scoped-only capture.** A HUD meant to stay visible while the game has focus is useless if it can only see keystrokes while its own window is focused instead, so focus-scoped-only was never a real option for v1. A low-level global hook only *observes* keystrokes — it does not consume or intercept them, so the game continues receiving every keystroke completely normally; nothing is stolen from it, the same way a screen recorder can see the screen without blocking anything else from also seeing it. It lives in StarVizion's own input layer alongside frame-rate polling. It is **off until the user turns it on** (see [Decisions — D5](DECISIONS.md#d5-keyboard-capture-is-opt-in)): on Linux it needs evdev access the user must grant, and keylogger-shaped access should be explained, not assumed.
