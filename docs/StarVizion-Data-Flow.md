# StarVizion Data Flow: Signal to Vizlet

*For Alan and Krondor's sit-down, 2026-12-03. Draft written from Alan's decisions of 2026-12-02/03; UI notes and
softened transport added later on 2026-12-03; section 9 rewritten for the graph editor mockup the same day. This is a
proposal, not yet agreed with Krondor. His docs are linked for depth; this doc does not repeat them.*

**How to read this.** Each section starts with a short **TLDR**, then the detail. **Decided** means Alan has settled
it. **⚠ Conflict** means it changes something Krondor has written. **❓ Open** means it still needs an answer, and
every open question is collected again at the end.

Related planning notes, same folder (`docs/`):
[Synapse-Doc-Additions.md](Synapse-Doc-Additions.md) (proposed wording for Krondor's docs) and
[Socket-Questions-for-Krondor.md](Socket-Questions-for-Krondor.md) (the socket questions).

---

## The whole chain at a glance

> **TLDR:** Data comes in from controllers and apps, becomes numbered Signals, gets shaped by Synapses written in
> StarCalc, is drawn by NeuroNodes, and NeuroNodes sit inside Vizlet windows. Nothing is drawn unless something changed.

```
 Sources            Controllers (USB/HID)          Apps: Elite Intel, Frameshift Command
                          │                              │  input plugin, socket or file-watch (Krondor's call)
                          ▼                              ▼
 Signals            button 1..N (on/off)   axis 1..N (number, one standard range)   + app values
                          │
                          ▼
 Synapses           StarCalc: Sensory (data-driven) or Motor (time-only)
                    built by drag-and-wire or typed script, one engine; Synapses can feed Synapses
                          │
                          ▼
 NeuroNodes         canvas layers: Live (fed by a Sensory Synapse) or Static (picture, grid, Motor-only)
                          │
                          ▼
 Vizlet             a window holding one or many NeuroNodes; redrawn whole, only when something changed
```

Templates for every level ship in a read-only Template Library and are copied into the user's own User Library
(section 8).

---

## 1. Sources

> **TLDR:** Two kinds of source: controllers, and other apps (Elite Intel, Frameshift Command). How app data gets
> in (a `.svplugin` input plugin, a local socket, watching a file, or a mix) is Krondor's call.

**Decided.** StarVizion takes data from:

- **Controllers.** Anything that describes itself over standard USB/HID: sticks, throttles, pedals, button boxes,
  gamepads. Keyboard and mouse fit the same shape (keys and mouse buttons are buttons, mouse X/Y and wheel are axes).
  Krondor's input design already covers this: [D13 raw per-OS backends](DECISIONS.md) and
  [Input Capture](vizlet-and-node-system.md) (enumeration, frame-rate polling, hot-plug, opt-in
  keyboard per D5).
- **Apps.** Elite Intel and Frameshift Command send their data to StarVizion. Whatever the transport, small
  messages sent when a value changes are the goal.

**❓ Open (transport, Krondor's call).** Alan is not sure socket vs file-watch vs plugin is right and wants
Krondor to decide what is best. If a socket is part of it: transport, who is the server, message format,
handshake and naming, rates, two-way traffic and
what each app sends in v1. All 17 questions are in [Socket-Questions-for-Krondor.md](Socket-Questions-for-Krondor.md).

**❓ Open (how app data arrives).** Krondor's [D8 and D12](DECISIONS.md) route Elite Intel and
FrameShift data through bundled `.svplugin` WebAssembly plugins, and D8 lists "apps feeding StarVizion directly over a
local socket" as a possible later second tier. An earlier draft of this doc recommended the socket as the main path;
that is now withdrawn and left to Krondor. Plugins also fit the UI well, since each plugin can be its own group of
sources (section 9). Questions for Krondor: plugin only, socket only, or a plugin that opens the socket (D8 already
plans to prove WASI socket access in a plugin)? Is file-watch needed at all?

---

## 2. Signals

> **TLDR:** Every input becomes a Signal. Controllers are read generically from what they say about themselves,
> never with brand-specific code. There are only two kinds: button (on/off) and axis (a number). Signals are just
> numbered; any meaning like "pitch" is added by the user later.

### 2.1 Generic controllers, never per-brand

**Decided.** StarVizion never has code for a particular brand or model. Each controller is enumerated from its
standard USB/HID self-description into a generic box: **axis 1..N** and **button 1..N**. A Virpil stick, a
Thrustmaster throttle and a no-name button box all look the same to everything above the input layer. This matches
Krondor's D13, which rejects gamepad libraries that force every device into an Xbox layout.

### 2.2 Device identity

**Decided.** A device is identified by **vendor ID + product ID + serial number**, with the **port path** as the
tie-break when serials are missing or identical. Krondor's D13 and
[Multi-Device Identity](vizlet-and-node-system.md) already cover device reading, identical twin
sticks (VID/PID plus port path) and replug. **Small change:** add the serial number ahead of the port path, so a
stick moved to another USB port is still recognised.

*Note:* on `main`, `crates/input` is still a stub and the Input section of the build plan is "not started", so this
is design agreement, not existing code.

### 2.3 Two types only: button and axis

**Decided.**

| Type | Value | Covers |
|---|---|---|
| **Button** | on / off | buttons, keys, switch positions, each hat direction |
| **Axis** | a number in one standard range | every stick, throttle, pedal, slider, rotary, mouse axis |

**Hats are buttons.** Each hat direction is its own button. Centered means none of them is pressed. There is no
separate hat or POV type. (Krondor's docs already say exactly this; the expansion from the hardware's 4-bit value
happens once, in the input layer.)

### 2.4 Every axis is treated the same

**Decided.** No special case for throttles, pedals or anything else. Each axis is normalized at the door, from the
device's own reported min/max to **one standard range**. Where the center is, or whether there is one, is the user's
choice inside a Synapse. A springless throttle and a centered stick produce the same kind of Signal.

❓ **Open:** which standard range. Krondor's StarCalc doc and the Synapse proposal use **−1.0 to 1.0**; the decision
only says "one standard range". Confirm −1..1 (or 0..1) at the sit-down.

### 2.5 Signals carry no meaning

**Decided.** A Signal is numbered only: "Throttle-device axis 6", never "throttle" or "pitch". A label like "pitch"
exists only if the user puts it on a NeuroNode. StarVizion never guesses what an axis is for.

### 2.6 Friendly names (idea)

**Idea, not decided.** StarVizion could ask BindForge for the user's device map and bind names, so "axis 6" can be
shown as "right controller slider" in the editor. This only changes what the user sees; the Signal stays numbered.
BindForge would need to export that data first. ❓ **Open:** what BindForge would export, and in what form.

### 2.7 Trackpads

❓ **Open (TBD).** Likely each finger becomes an X/Y position (two axes) plus a touch button. To be checked against
what real devices report before deciding.

### 2.8 App data as Signals

App values (however they arrive) are Signals too, used the same way as a controller axis (this keeps Krondor's D7 rule
that StarCalc knows no game). ❓ **Open:** controller Signals have only two types, but app data may include text
(a system name) or colors. Does app data use StarCalc's full set of types (number, boolean, color, text)? This is
socket question 8.

### 2.9 Signal inspector

**Decided.** An inspector lists every Signal from every attached controller (and app), live. Dragging a Signal from
the inspector into a Synapse is one way to wire it; it is not the only way. This sits naturally beside Krondor's
Device Input Monitor in [UI Layout](ui-layout.md). The UI direction for this panel is in section 9.

---

## 3. Synapses

> **TLDR:** Synapses are where Signals get shaped: smoothing, deadbands, combining, toggles, warnings. They are
> written in StarCalc, Krondor's formula language, and can be built visually or typed, with one engine underneath.
> Sensory Synapses read data; Motor Synapses only animate over time. StarCalc is at step 1 of 7.

**Decided.**

- **StarCalc is the only place behavior lives.** Every Synapse is StarCalc. There are no animation or behavior
  settings anywhere else. Language details stay in Krondor's
  [StarCalc Expression Engine](starcalc-expression-engine.md).
- **Two ways to build, one engine.** Visual drag-and-wire (blocks and wires) or typed script. Each block is a
  StarCalc function or operator, so both compile to the same thing.
- **Two kinds**, worked out automatically from what the Synapse reads, never set by hand:
  - **Sensory Synapse:** reads at least one Signal, directly or through another Synapse. Data-driven.
  - **Motor Synapse:** reads no data, only time and constants. Script-only effects such as glow, breathe or
    brightness wash.
- **Many inputs, even from different devices.** Two axes make an XY position, three make a 3D position. A stick on
  one device and a twist rudder on another can feed the same Synapse.
- **Synapses can feed Synapses**, so processing is built up in steps. A loop is an error caught in the editor.
- **Where they live:** in StarVizion-wide libraries, not inside one Vizlet, so one cleaned-up value can feed many
  NeuroNodes and Vizlets (section 8).

**Where StarCalc is today.** On `main`, only slice 1 of 7 is built: the lexer and parser
([build-plan/starcalc.md](build-plan/starcalc.md)). Slices 2 to 4 don't depend on any decision
here. Slice 5 ("NeuroNode evaluation") is the one to agree on before it is built, because Synapses and change-driven
evaluation reshape it.

❓ **Open** (from Synapse-Doc-Additions.md): keep NeuroNode locals beside Synapses or move all reusable maths into
Synapses (Q2); can an expression name a Synapse output directly, which needs a lexer change (Q3); which stateful
helpers ship first, e.g. `deadband`, `toggle`, `hysteresis` (Q4); must every typed Synapse convert to a graph and back
without loss (Q5).

---

## 4. NeuroNodes

> **TLDR:** A NeuroNode is one canvas layer inside a Vizlet. It is Live only when a Sensory Synapse feeds it;
> otherwise it is Static. Animation alone never makes a layer Live.

**Decided.**

- A NeuroNode is a **canvas layer** in a Vizlet. A Vizlet has one or many, stacked in Z-order. Primitives (dot, bar,
  arc, text, bitmap, parametric and so on) stay as Krondor designed them in
  [Vizlets and the Node System](vizlet-and-node-system.md).
- **Live** only when fed by a **Sensory Synapse** (real data, somewhere up the chain).
- **Static** otherwise: a picture, a grid, a frame, or a layer that only uses Motor Synapses.
- **Hard wall** between the two. A pulsing glow does not make a layer Live.
- **Motor Synapses work on Live nodes too**, so a Live throttle bar can also pulse.
- A raw Signal bound straight to a NeuroNode can stay as a shortcut; it behaves like a pass-through Sensory Synapse.

**⚠ Conflict.** Krondor's rule is "any binding makes a node Live". The new rule is "only data makes it Live", worked
out by following the Synapse chain.

---

## 5. Vizlets

> **TLDR:** A Vizlet is a window that holds NeuroNodes. Nothing about Krondor's window design changes.

**Decided.** A Vizlet is a window holding one or many NeuroNodes. Window kinds (overlay, and capture window for
Desktop+ and OBS), disconnect behavior and HoloFrames stay as Krondor wrote them:
[D18](DECISIONS.md), [Vizlet Windows, VR and Streaming](vr-overlay.md),
[HoloFrames and Persistence](holoframes-and-persistence.md).

---

## 6. Rendering

> **TLDR:** When anything in a Vizlet changes, redraw the whole Vizlet. When nothing changes, draw nothing. Cache
> Static layers. Smoothness comes from frame rate and vsync, not from how much is redrawn.

**Decided.**

- **Event-driven, whole-Vizlet redraw.** A change in any of a Vizlet's inputs redraws that whole Vizlet. If nothing
  changed, nothing is drawn, and the Vizlet costs almost nothing.
- **Static layers are cached.** They are drawn once (and again on resize) and reused, so a full redraw is mostly
  compositing cached layers plus redrawing the Live ones.
- **Blur and judder** come from frame rate and vsync, not from redrawing everything. Redrawing the whole Vizlet is
  not the problem to avoid.
- Time-driven things (Motor Synapses, an unsettled `smooth()`) redraw every frame while they are animating, then stop.

**⚠ Conflict.** Krondor's docs say expressions are "evaluated per frame" and Live nodes "update every frame"
([StarCalc](starcalc-expression-engine.md),
[NeuroNode Modes](vizlet-and-node-system.md),
[CODING_STANDARD, Render Loop](CODING_STANDARD.md)). His rules about never blocking the render
thread and no per-frame allocation still apply unchanged.

❓ **Open: the Rust render stack.** On `main`, `crates/render` is a stub with no dependencies, and the roadmap says the
UI toolkit is not chosen yet. Which graphics and window stack will Krondor use? The answer affects how layer caching
and transparent, click-through windows are done.

---

## 7. Performance

> **TLDR:** No hard limits anywhere. A performance readout and soft warnings instead.

**Decided.** No caps on Synapses, chain depth, NeuroNodes per Vizlet or Vizlets. The editor shows a performance
readout (for example time per Synapse and per Vizlet, and how many things are animating) and gives soft warnings when
something is expensive.

❓ **Open:** what triggers a warning (Q6).

---

## 8. Libraries and templates

> **TLDR:** StarVizion ships a read-only Template Library. Using a template copies it into the user's User Library,
> where they change it freely. Most users start from a Vizlet template. This is decided, even though it conflicts
> with Krondor's roadmap.

**Decided.**

| Library | What it holds |
|---|---|
| **Template Library** | Ships with StarVizion, read-only. Template Synapses (Sensory and Motor), NeuroNodes and Vizlets |
| **User Library** | Copies of templates the user has used, plus everything they build themselves |

- **Using a template makes a copy** in the User Library. Copying a Vizlet template copies the NeuroNodes and Synapses
  inside it too. The template never changes.
- **The usual path:** start from a Vizlet template, tweak a few NeuroNodes and the Synapses feeding them.
- **Templates also teach:** opening one shows a new user how the pieces fit.
- **Who builds them:** Alan, Krondor and Domo, as they test StarVizion. That includes replicas of the Elite Intel and
  Frameshift Command displays, fed by those apps' data.

**⚠ Conflict.** Krondor's roadmap has reusable templates as **CortexUnit**, confirmed low priority and not designed
([roadmap.md](roadmap.md)). Alan has decided templates are going ahead regardless; plugin-shipped
Vizlet templates (D8/D11) already fit and stay. If Krondor objects, it is discussed, not silently reversed.

❓ **Open:** does this replace CortexUnit (Q9); which Elite Intel and Frameshift Command displays come first (Q10);
can users share their own templates in the first release (Q11).

---

## 9. UI: building it inside StarVizion

> **TLDR:** StarVizion's editor is a node graph, laid out like the Unreal Blueprint editor. Signals panel on the left,
> the graph in the middle, a properties panel on the right. Each Vizlet is a document tab with its own graph, and
> every Vizlet has its own live window on the desktop from the moment it is created. Mockup:
> [mockups/StarVizion_Mockup_v2_Graph.html](mockups/StarVizion_Mockup_v2_Graph.html).

**Decided (Alan, 2026-12-03).** The earlier idea of library columns (Signals | Vizlets | HoloFrames, then Signals |
Synapses | NeuroNodes) is replaced by a graph editor. Open the mockup in a browser to click around; the values are
faked so it feels live.

- **Everything happens inside StarVizion.** Signals, Synapses, NeuroNodes and Vizlets are all built and wired in one
  editor.
- **Signals panel (left).** One tab per attached device (Device 1, Device 2, ...) and one tab per loaded input plugin
  (Elite Intel, Frameshift Command). A tab shows where the source comes from (USB vendor/product ID and serial for a
  device; plugin status for a plugin), a connected/missing dot, and every Signal live: Axis 1..N with a value bar,
  Button 1..N as on/off. Device Signals are numbered only. Plugin Signal names come from the plugin. It grows out of
  the Signal inspector (2.9).
- **Document tabs (top of the centre).** Each open Vizlet is a tab, like a file in a code editor, with its own graph.
  "+ New Vizlet" creates one.
- **Graph (centre).** Nodes wired left to right: Signal → Sensory Synapse (or a Motor Synapse, which takes no data) →
  NeuroNode → the Vizlet node, whose input pins are its layers top to bottom. Wire colours show the type: number,
  on/off, or layer. Drag a Signal from the left panel onto the graph to add it. Toolbar buttons add Sensory Synapses,
  Motor Synapses and NeuroNodes. A NeuroNode shows LIVE only when a Sensory Synapse feeds it (section 4).
- **Right panel, two tabs.**
  - **Selected Node:** edits whatever is selected. A Signal is read-only (source, type, range, live value). A Synapse
    has editable input and output pins and its StarCalc script, with a Script/Visual view switch (same engine). A
    NeuroNode has Layer (type, Live/Static, shown), Placement in window, Appearance (colour, opacity, size or text) and
    Pin defaults for unwired pins.
  - **Vizlet Window:** the window itself: name, tags, file; size and position; always on top, transparent,
    click-through, locked; background colour and opacity; output (Desktop, or Desktop+ capture window for OBS, per
    D18); and when to show it (always, or only in chosen game modes reported by a plugin).
- **Every Vizlet has a live window.** In the real app there is no separate preview: a Vizlet gets its window the
  moment it is created, and the window updates live as the user edits. The mockup simulates those windows in a
  "Vizlet Preview" view only because a browser has no desktop.
- **Bottom bar.** Library drawer (Template Library, read-only, and User Library, filtered by Synapses, NeuroNodes or
  Vizlets; section 8), the Signal Inspector, and an output log.
- **Krondor's plugins as the grouping.** Krondor's `.svplugin` plugins (D8, D12) are the natural source of the
  plugin tabs: one plugin, one tab.

The mockup's example graphs: **Right Stick** (Device 1 Axis 1 and 2 → XY Position Synapse → Stick Dot, Live; a
Breathe Motor Synapse drives the glow of the dot and of a Static Radial Grid) and **Button Light** (Device 1
Button 3 → Toggle Synapse → Lamp, Live, plus a Static Label).

❓ **Open (UI):** how a tab shows when its device is unplugged or its plugin is not running (the mockup shows a
"missing" dot and keeps the Signals listed); whether BindForge friendly names (2.6) show beside the numbers; where
HoloFrames are managed now that the old library screen is gone; how a Vizlet's window is shown while it is being
edited for a game mode it is normally hidden in.

---

## 10. Where this changes Krondor's design

> **TLDR:** StarCalc itself barely changes. What changes is where formulas live (in shared Synapses, not only inside
> one node), when they run (on change, not every frame), and what makes a node Live. Full proposed wording is in
> Synapse-Doc-Additions.md.

### Conflicts

| # | Krondor's current design | New design | Where |
|---|---|---|---|
| C1 | Expressions evaluated per frame; Live nodes update every frame | Change-driven: re-evaluate and redraw only when an input changes | StarCalc doc, NeuroNode Modes, CODING_STANDARD |
| C2 | Bindings go straight from a device input or provider field to a NeuroNode | Inputs publish Signals; NeuroNodes take Synapse outputs (direct binding stays as a shortcut) | Binding a NeuroNode, Input Variables |
| C3 | Locals are the only reusable maths, scoped to one NeuroNode; "Vizlet-wide shared locals" on the roadmap | Synapses are the reusable unit, shared across nodes and Vizlets | Local Expressions, roadmap |
| C4 | Provider fields are a "future" telemetry feature | App data is just another Signal | Telemetry Expressions (Future) |
| C5 | Hat expansion and inputs bound per NeuroNode | Same expansion, done once in the input layer and published as Signals | Input Variables |
| C6 | Any binding makes a node Live | Only data (a Sensory Synapse up the chain) makes it Live | NeuroNode Modes |
| C7 | Reusable templates (CortexUnit) are low priority | Template Library and User Library are a first-release feature | roadmap.md |
| C8 | Our apps' data arrives through bundled `.svplugin` plugins; a direct socket is "maybe later" | *No longer a conflict:* transport is Krondor's call (plugin, socket or file-watch); plugins may also be the UI's source groups | D8, D12 |
| C9 | Device identity is VID/PID plus port path | VID/PID plus serial, port path as tie-break | Multi-Device Identity |

What stays as is: the StarCalc language, its types, functions and error rules; primitives; window kinds (D18);
hot-plug and disconnect behavior; "StarCalc knows no game" (D7); the render-thread rules.

### Open questions for the sit-down

1. **App transport (Krondor's call):** plugin, socket, file-watch or a mix (C8). If a socket is used, the 17
   questions in [Socket-Questions-for-Krondor.md](Socket-Questions-for-Krondor.md).
2. **Axis range:** confirm the one standard range (−1..1 or 0..1).
3. **App data types:** do app Signals use all four StarCalc types, or only button and axis?
4. **Trackpads:** per-finger X/Y plus touch? Check real device data first.
5. **Friendly names:** what BindForge would need to export.
6. **Render stack:** which Rust graphics and window stack.
7. **Locals vs Synapses** (Q2).
8. **Naming a Synapse output directly in an expression** (Q3, lexer change).
9. **First stateful helpers** (Q4).
10. **Script-to-graph round trip without loss** (Q5).
11. **Performance warning thresholds** (Q6).
12. **Templates vs CortexUnit; first replica displays; user sharing** (Q9 to Q11).
13. **StarCalc slice 5:** agree its new shape (Synapse and NeuroNode evaluation, change-driven, dependency order)
    before it is built.
14. **UI:** graph editor layout, Signals panel tabs, right panel, live window per Vizlet (section 9 and the
    mockup). Review together.

---

## What Krondor can build first once signed off

> **TLDR:** The Signal layer. It is the bottom of the chain, depends on nothing still open except the axis range, and
> everything above it needs it.

**The Signal layer** in `crates/input`, following his D13 backends:

1. Enumerate each controller from its USB/HID self-description into axis 1..N and button 1..N. No per-brand code.
2. Identify it by VID/PID + serial, port path as tie-break; recognise it again on replug.
3. Normalize every axis from the device's min/max to the agreed standard range.
4. Expand each hat into one button per direction (centered = none pressed).
5. Publish each change as a numbered Signal, so only changes travel up the chain.
6. A minimal Signal inspector to see it working.

StarCalc slices 2 to 4 can carry on in parallel, since they don't depend on these decisions. App input waits for
Krondor's transport choice; Synapses wait for slice 5 to be agreed.
