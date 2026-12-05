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

**On first startup** — if a device referenced by a saved Vizlet is not present, a warning is shown in the editor. The Vizlet still loads; affected nodes are flagged with a warning indicator.

**During a session** — if a device disconnects while Vizlets are active:
- StarVizion shows a notification (non-blocking, dismissable)
- All Vizlets with nodes bound to the disconnected device perform a soft save (write current state to disk, in case it was not already saved)
- Those Vizlets close their overlay windows
- When the device reconnects, the user re-activates the Vizlets manually

StarVizion finds the affected Vizlets by following the Synapses that use the device's Signals downstream. Each affected Vizlet shows **Device missing** on its Library card, and the device appears in the Editor's Problems panel with a jump to the Synapse or node that uses it.

This behaviour is intentionally simple. Players who need visual confirmation of their controls rarely run without their HOTAS connected, so over-engineering reconnection logic is not warranted.

---

## Node System

A Vizlet is built from stacked **NeuroNodes**. Every node occupies the full Vizlet window size and contributes to the final visual output. A NeuroNode never has a position or size of its own inside the Vizlet: it is always exactly the size of the window and resizes with it. A NeuroNode used in two Vizlets of different sizes fills each of them (*Alan, 2026-12-04*). A NeuroNode is a **blank pane**: it has no shape and no look of its own. What is drawn on it is an [Engram](#engrams) (a stored drawing), usually moved and changed by a Synapse, wired into the NeuroNode's **Draw** pin ([D26](DECISIONS.md#d26-engrams-what-is-drawn-is-its-own-node-synapses-change-it-a-neuronode-is-a-blank-pane)).

**Shapes keep their proportions** (*Alan, 2026-12-04*). A circle drawn in a square Vizlet is still a circle in a rectangular one, never stretched into an oval. Sizes (radius, thickness, length, font size) scale with the window's **shorter side**, `min(width, height)`; positions follow the window, usually measured from its centre (`centerX`, `centerY`). The leftover space along the longer side stays empty (transparent). Templates are written this way, and the editor's default expressions for a new shape use it. Example: a Circle Engram of size 10 drawn at the centre is the same round dot, centred, in a 300 × 300 and a 300 × 100 window. Nodes are ordered by Z-order (higher values render on top). Multiple nodes can coexist within a single Vizlet.

There is exactly one layer type: **NeuroNode**. There is no separate static layer type: a grid Engram wired straight into a NeuroNode is still a NeuroNode, just one that no data reaches. The graph's node kinds are Signal, Synapse (Sensory or Motor), Engram, NeuroNode and Vizlet.

### NeuroNode Modes

NeuroNodes operate in one of two modes, determined by whether the node has input bindings — named **Live** and **Static** (earlier design generations called these "Reactive mode" and "Decoration mode"; same concepts, renamed):

**Live mode** — data reaches the node: what is wired into its Draw pin comes through a **Sensory Synapse** (a Synapse that reads a Signal somewhere up its chain). The Synapse's slots drive what is drawn from those values. It re-evaluates and redraws when one of them changes, not every frame ([D22](DECISIONS.md#d22-signal-synapse-neuronode-vizlet-one-chain-evaluated-on-change)). This is how moving indicators and live readouts are built.

**Static mode** — no data reaches the node: an Engram wired straight in, or one changed only by **Motor Synapses** (time and constants only), so a Static node can animate (a glow, a breathe, a brightness wash) or size itself relative to the window, but it cannot react to a joystick, a button or game data. A Static node that reads no time is drawn once and cached; one that reads time is redrawn every frame while it animates. This is how tick marks, axis lines, centre markers, end stops, background gradients, pictures and frames are built.

The mode is not an explicit setting. A NeuroNode is Live if any value it uses comes from data: a Signal, or a Synapse that reads a Signal anywhere up its chain. Otherwise it is Static, even if it animates with time or uses Motor Synapses. Animation alone never makes a layer Live (*Alan, 2026-12-03; replaces the earlier rule that any binding makes a node Live*). Motor Synapses can be used on Live layers too, so a Live throttle bar can also pulse. StarCalc, in Synapse slots and scripts, is the only place behaviour lives: there are no animation settings outside it. The editor shows the mode on the node (see [UI Layout — Editor](ui-layout.md#editor-view)).

### Authoring Workflow: NeuroNode-First, Bind-on-Demand

A Vizlet is authored **layer-first**, not input-first. The user creates a Vizlet, adds a NeuroNode and an Engram, and designs how the Engram looks — the layer starts in Static mode by default, with no input source chosen yet. Only when the user decides a specific layer needs to react to something does the editor require them to choose an input source for it; making that choice is what turns the layer Live. There is no upfront step where the user must pick a controller, axis, or button before they can start building a Vizlet's visuals.

This deliberately generalizes "input source" beyond just a physical controller — see [Binding a NeuroNode](#binding-a-neuronode) below for the full set of source types a Live NeuroNode can call out to.

When a layer needs to react, the user wires it in the Editor's node graph: a Signal from the Signals panel and the Engram into a Synapse (picked from the User Library, copied from the Template Library, or built new), and the Synapse's Draw output into the NeuroNode. Processing (smoothing, deadbands, combining inputs) belongs in Synapses, so several layers and Vizlets can share one cleaned-up value instead of repeating the same maths. See [Signals and Synapses](signals-and-synapses.md) and [UI Layout](ui-layout.md).

### Engrams

*Alan, 2026-12-04 ([D26](DECISIONS.md#d26-engrams-what-is-drawn-is-its-own-node-synapses-change-it-a-neuronode-is-a-blank-pane)). Replaces "a primitive chosen once on each NeuroNode".*

An **Engram** is a stored drawing: one of the shapes below plus its **base look**. It has **no input pins**: it never reads data, time or position, and its properties are plain values set in the editor. A Synapse moves and changes it through its slots ([Engrams and slots](signals-and-synapses.md#engrams-and-slots)); an Engram wired straight into a NeuroNode is drawn as stored, centred. One Engram can feed several Synapses. Engrams live in the Template and User Libraries like Synapses.

**Base look (all shapes):** size, colour, opacity, shown, and effects: glow (amount and colour), edge fade, edge line (amount and colour). Sizes scale with the window's shorter side, so shapes keep their proportions.

The shapes are the earlier primitives, now chosen on the Engram:

| Shape | Description | Typical Use |
|---|---|---|
| Circle (was Dot) | Circle, sized by its radius. | Axis position indicator, button state |
| Square, Triangle | Filled shapes, sized like a Circle. *Added in the mockup, 2026-12-04.* | Markers, warning shapes |
| Bar | Filled linear bar. | Throttle, slider, progress |
| Line | Line drawn from an origin point at a given angle and length. Supports tick mark sub-properties. | Axis line, crosshair, scale marks |
| Arc | Circular arc, defined by centre, radius, and angle range. Supports tick mark sub-properties. | Radial gauge, heading ring |
| Text | Text string, static or expression-driven. | Numerical readout, label |
| Grid | Repeating grid pattern across the node area. Supports multiple types: square, circle, radial, hexagon, triangle, and others. | Background guide, alignment reference, radar overlay |
| Bitmap | User-supplied image file. | Cockpit art, custom overlay, complex shapes |
| Parametric | User-defined parametric shape — the user writes x(t) and y(t) expressions; the system evaluates them across a parameter range and draws the resulting path. | Any mathematically-defined shape, custom gauges, live geometry |

The Grid primitive covers the common named grid types (square, circle, radial, hexagon, triangle) as a direct configuration option — no math required. For truly custom or mathematical grid patterns not covered by these types, the Parametric primitive is the appropriate tool.

**Changed by Synapse slots:** position, size, colour, glow, opacity, rotation, and **fill** (Bars only). A blank slot keeps the Engram's value. *Settled by Krondor, 2026-12-05, Model slice 1:* a Bar's fill is a seventh slot, the same on every Synapse, rather than slots that change with the shape; it acts on Bar Objects only, and the editor shows it only when a Bar is wired in. A fill colour that changes with the amount is the colour slot's job (`lerp(#00FF00, #FF0000, X)`). Whether a Text's content gets a slot the same way is settled when Synapse evaluation is built. *Render 10, 2026-12-05:* the fill slot also shows while it holds a formula, so a stored formula never disappears when its Bar is unwired.

**Switching an Engram's shape** (*Krondor, 2026-12-05, Render and editor slice 10*) keeps its size and look and gives the new shape's own values these starting points: a Bar is 2 thick, filled 0.5 from the low end; a Text reads "Text" in the bundled font, not bold or italic, centred. Switching back starts the old shape afresh.

**Size** (*D29*) is each shape's main measure: a Circle's radius, a Bar's length, a Text's font size. *Render and editor slice 4, 2026-12-05 (Krondor; to confirm with Alan):* it is in egui points, so a Circle of size 10 has a 10-point radius in any window; keeping proportions across window sizes is done by Synapse formulas such as `size = min(width, height) * 0.05`. The other values sit beside it: a Bar's thickness, fill and fill origin; a Text's content, font family, bold, italic and alignment. A Synapse must be able to drive a Bar's fill: a fixed, empty rectangle filled from an axis, from one end or from the centre, its colour changing with the amount (green to red). Both ways, fill as an Engram value and fill driven from a Synapse, are tried once Vizlets can be built.

### Parametric Primitive

*The Parametric Engram is an open capability (D26): Alan expects it to draw a great deal more than the fixed shapes, and how far it goes is worked out as StarCalc grows.*

The general-purpose, expression-defined drawing tool. Rather than selecting a pre-defined shape, the user writes two StarCalc expressions — one for x, one for y — and the system evaluates them repeatedly across a parameter range, connecting the resulting points into a path.

A parameter sweeps from a start value to an end value in a set number of evenly-spaced steps. At each step, the x and y expressions are evaluated with the parameter injected as a variable alongside all standard StarCalc variables (input bindings, window variables, time). The resulting points are connected as a continuous path. If the "closed" property is set, the last point connects back to the first, allowing a fill color.

This primitive is the creative escape hatch for geometry — anything expressible as a mathematical path can be drawn with it. For raster art and images that cannot be described mathematically, the Bitmap primitive fills the same role.

### Tick Mark Sub-Properties (Line and Arc)

The Line and Arc primitives support an optional set of tick-mark properties in Static mode: how many ticks, their length, their thickness, their color, and an optional "every Nth tick is larger" major-tick setting. These draw evenly-spaced marks perpendicular to the Line or radially outward from the Arc, without requiring a separate node per mark. For tick marks that need to be Live or mathematically defined, the Parametric primitive is the appropriate tool.

### Bar Fill Options

The Bar primitive's fill can originate from the midpoint (extends outward in both directions — suitable for bidirectional axes resting at centre), the low end (suitable for values ranging from zero to maximum, e.g. throttle), or the high end (reverses the direction — full value looks empty, suitable for countdown-style readouts).

### Bar and Bitmap Properties

*Settled by Krondor, 2026-12-04, Render and editor slice 9 (proof of concept):*

- **Bar:** centre position, length, thickness, rotation (0° points right, 90° down, like a Line), fill, colour,
  opacity, visible. The fill origin (above) is a choice, not an expression. From the low or high end, fill runs from
  0.0 (empty) to 1.0 (full); from the midpoint it runs from −1.0 to 1.0, so an axis can be fed straight in. Values
  outside are clamped. The bar's whole length is drawn as a faint track (its colour at 20%), so an empty bar still
  shows where it is.
- **Bitmap:** centre position, size, rotation, opacity, visible. Size is the image's longer side, so the image keeps
  its proportions. It turns about its own centre. It has no colour of its own: whether images are tinted by the theme
  is open ([D11](DECISIONS.md#d11-starvizion-owns-colour-plugins-name-colour-roles)).
- **Fixed defaults** (what a property shows when its expression has never succeeded, per
  [StarCalc — Error Handling](starcalc-expression-engine.md#error-handling)): 0 for positions, sizes, rotation and
  fill; opacity 1; visible true; colour white.
- **Window variables are in egui points:** a Vizlet's `width` and `height` are its window's size in logical pixels,
  which are screen pixels at 100% display scaling.

### Text Properties

Content (which can itself be a StarCalc expression producing a formatted string), font family, font size, bold, italic, color, and horizontal alignment. StarVizion ships one bundled fallback font used when a Vizlet references a system font not installed on the current machine — the import does not fail; the editor flags which nodes had their font substituted so the user can update them.

### Bitmap Asset Handling

When a user adds a Bitmap node and selects an image file, StarVizion copies that file into its own managed resource folder. The Vizlet's saved data stores the relative path to the copy, not the original location — moving, renaming, or deleting the original file afterward does not break the Vizlet. When exporting a Vizlet or HoloFrame, the resource file is included in the export package. If a referenced resource file is later missing (a manual deletion, a corrupted export), the node renders as an empty placeholder and flags a warning in the editor.

### Dot, Line, Arc, Grid Properties

- **Circle (Dot)** — radius, fill color, optional border (color, thickness, independent opacity).
- **Line** — length, angle (0 = right, 90 = down), thickness, color. Originates from the node's position and extends in the direction of the angle.
- **Arc** — radius, start angle, sweep (angular extent — 360 produces a full circle), thickness, color. Centred on the node's position.
- **Grid** — pattern type (square, circle, radial, hexagon, triangle), color, spacing (or ring radius for circle/radial), thickness, and an optional dashed/dotted line style with configurable dash length and gap.

### Binding a NeuroNode

*Changed 2026-12-04 by D26.* A NeuroNode has one input, **Draw**, which takes a visual object: a Synapse's Draw output (the usual case) or an Engram wired straight in (drawn as stored, centred). It has no other pins, no property expressions and no pin defaults. A Signal never goes straight into a NeuroNode: even one that only moves something goes through a Synapse that fills just the position slot (the template XY Position).

The sources a Synapse can read are listed in [Signals and Synapses](signals-and-synapses.md): controller axes and buttons (hat directions are buttons), keyboard keys, mouse axes and buttons, simulator and placeholder Signals, and fields from a provider or plugin through `starvizion-provider-api`.

Whether one NeuroNode can take several Draw inputs, or each drawn thing gets its own layer, is open. The mockup draws two Engrams on one pane through one Synapse with two Object pins.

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

Connect and disconnect events come from SDL3's device-added and device-removed events and are surfaced by StarVizion's input layer, so replug is event-driven, not polled. When a bound device disconnects, the affected Vizlets soft-save and close (see [Device Disconnect Behaviour](#device-disconnect-behaviour) above). When the device reconnects, the user re-activates the affected Vizlets manually. There is no automatic resumption.

### Keyboard Capture — Global, Opt-In, v1

Input APIs generally only report keyboard state while the capturing application's own window has focus. True global (focus-independent) keyboard capture is a separate, harder problem, requiring a platform-native low-level input hook. This is a confirmed, well-diagnosed limitation from prior research on this exact feature — a prior prototype's keyboard-visualization Vizlet never worked, and even once its immediate cause was fixed, focus-scoping would have remained a second, unresolved problem.

**Confirmed for the first release: a platform-native global keyboard hook, not focus-scoped-only capture.** A HUD meant to stay visible while the game has focus is useless if it can only see keystrokes while its own window is focused instead, so focus-scoped-only was never a real option for v1. A low-level global hook only *observes* keystrokes — it does not consume or intercept them, so the game continues receiving every keystroke completely normally; nothing is stolen from it, the same way a screen recorder can see the screen without blocking anything else from also seeing it. It lives in StarVizion's own input layer alongside frame-rate polling. It is **off until the user turns it on** (see [Decisions — D5](DECISIONS.md#d5-keyboard-capture-is-opt-in)): on Linux it needs evdev access the user must grant, and keylogger-shaped access should be explained, not assumed.
