# StarVizion Data Flow: Signal to Vizlet

*For Alan and Krondor's sit-down, 2026-12-03. Draft written from Alan's decisions of 2026-12-02/03; UI notes and
softened transport added later on 2026-12-03; section 9 rewritten for the graph editor mockup the same day. This is a
proposal, not yet agreed with Krondor. His docs are linked for depth; this doc does not repeat them.*

**Status 2026-12-04.** Alan's decisions here are now written into the design docs: [DECISIONS.md](DECISIONS.md)
D20 to D24, [signals-and-synapses.md](signals-and-synapses.md), [ui-layout.md](ui-layout.md) and the node, StarCalc,
HoloFrame and window docs. Where this doc and a design doc differ, the design doc wins. This doc stays as the record
of why. The 0.01 build slices are in the [build plan](build-plan/README.md#path-to-001); what changed is listed in
[Alignment-Changes-2026-12-04.md](decisions/Alignment-Changes-2026-12-04.md).

**Status 2026-12-24.** The [0.5 design](DECISIONS.md#the-05-design-d58-to-d80) replaces much of what is below: Sensory and
Motor Synapses, a node for each Signal, the Signals panel, the Library drawer, separate files, and the v2 mockup in
section 9. This doc is a record. Do not build from it; build from the [refactor brief](build-plan/refactor.md).

**Status 2026-12-30.** NeuroNodes are gone: drawings go straight into the Vizlet, and their order in its list is the layers
([D109](DECISIONS.md#d109-no-neuronodes-drawings-go-straight-into-the-vizlet)).
What is said of NeuroNodes below, in section 4 above all, is only the record.

**How to read this.** Each section starts with a short **TLDR**, then the detail. **Decided** means Alan has settled
it. **⚠ Conflict** means it changes something Krondor has written. **❓ Open** means it still needs an answer, and
every open question is collected again at the end.

Related: [signals-and-synapses.md](signals-and-synapses.md) (the design doc these decisions became; it replaced the
earlier Synapse-Doc-Additions.md proposal, deleted 2026-12-04) and
[Socket-Questions-for-Krondor.md](decisions/Socket-Questions-for-Krondor.md) (the socket questions).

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
  Krondor's [Input Capture](vizlet-and-node-system.md) covers enumeration, hot-plug and opt-in keyboard (D5). The
  library that reads them is decided below (D20).

**Decided (Alan, 2026-12-04): controllers are read with SDL3.**

- **[SDL3](https://wiki.libsdl.org/SDL3/CategoryJoystick)** through the Rust **`sdl3`** crate, using SDL's
  **joystick** layer only. Never the gamepad (game controller) layer, which remaps devices onto an Xbox-pad layout.
- The joystick layer enumerates every device generically as numbered axes, buttons and hats, which is exactly the
  generic box in 2.1. Hats are split into one button per direction at the door (2.3).
- It reports **vendor ID, product ID, serial and device path** for identity (2.2), and sends **hot-plug events**
  (device added / removed), so replug is event-driven rather than polled.
- SDL3 does the per-OS work itself (Windows, Linux, macOS), so StarVizion does not write its own per-OS readers.
  It still sits behind the one interface in `crates/input`, so nothing above the input layer knows SDL is there.
- **hidapi** is kept only as a possible fallback for an odd device SDL reads badly. Not planned unless one turns up.

**✓ Resolved (D13 → D20, 2026-12-04).** D13 said StarVizion reads controllers through hand-written raw per-OS backends (HID and
DirectInput-class on Windows with XInput for Xbox pads, evdev on Linux), with the crates "settled in the Input
brief". SDL3 replaces those hand-written backends. It keeps D13's reasons: D13 only rejects SDL's
**game-controller** API (and `gilrs`) for forcing an Xbox layout, and the joystick layer does not do that; raw
identity (VID/PID, serial, path) is still available. D13's "one interface in `crates/input`" and the Linux udev rule
(D6) still apply. D13 now carries that note, and D20 records the decision.
- **Apps.** Elite Intel and Frameshift Command send their data to StarVizion. Whatever the transport, small
  messages sent when a value changes are the goal.

**❓ Open (transport, Krondor's call).** Alan is not sure socket vs file-watch vs plugin is right and wants
Krondor to decide what is best. If a socket is part of it: transport, who is the server, message format,
handshake and naming, rates, two-way traffic and
what each app sends in v1. All 17 questions are in [Socket-Questions-for-Krondor.md](decisions/Socket-Questions-for-Krondor.md).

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

**Picked 2026-12-04, to confirm:** **−1.0 to 1.0**, the range Krondor's StarCalc doc already uses, so StarCalc and
the mockup need no change. Alan's decision only says "one standard range"; confirm at the sit-down.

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

### 2.9 Seeing Signals live

**Decided.** Every Signal from every attached controller and input plugin is listed live in the **Signals panel**
on the left of the Editor (section 9). Dragging a Signal from it onto the graph is one way to wire it; it is not the
only way. There is no separate Signal Inspector window (dropped 2026-12-04, it repeated the Signals panel). This
replaces Krondor's Device Input Monitor in [UI Layout](ui-layout.md).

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
- **Three kinds**, worked out automatically from what is plugged into the Synapse, never set by hand
  ([D43](DECISIONS.md#d43-graph-connections-are-puzzle-pieces-a-pins-name-is-its-formula-name)):
  - **Sensory Synapse:** at least one Signal reaches it, directly or through another Synapse. Data-driven.
  - **Motor Synapse:** an Engram is plugged in, but no Signal. Script-only effects such as glow, breathe or
    brightness wash.
  - **Plain Synapse:** neither; it may still compute outputs from time and constants for other Synapses.
- **Many inputs, even from different devices.** Two axes make an XY position, three make a 3D position. A stick on
  one device and a twist rudder on another can feed the same Synapse.
- **Synapses can feed Synapses**, so processing is built up in steps. A loop is an error caught in the editor.
- **Where they live:** in StarVizion-wide libraries, to be reused: one cleaned-up value can feed many NeuroNodes of a
  Vizlet, and another Vizlet uses a copy ([D44](DECISIONS.md#d44-nothing-is-shared-live-between-vizlets); section 8).

**Where StarCalc is today.** On `main`, only slice 1 of 7 is built: the lexer and parser
([build-plan/starcalc.md](build-plan/starcalc.md)). Slices 2 to 4 don't depend on any decision
here. Slice 5 ("NeuroNode evaluation") is the one to agree on before it is built, because Synapses and change-driven
evaluation reshape it.

❓ **Open** (listed in [signals-and-synapses.md](signals-and-synapses.md#open)): keep NeuroNode locals beside Synapses or move all reusable maths into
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

**Decided (Alan and Krondor, 2026-12-04): the UI and render stack.**

- **[egui](https://github.com/emilk/egui)**, run through its app framework **eframe**, for all of StarVizion's own UI:
  Signals panel, document tabs, right panel, library drawer.
- **[wgpu](https://wgpu.rs)** as the graphics backend underneath egui, and for drawing Vizlet layers. Static layers
  can be cached as wgpu textures and composited with the Live ones.
- **[egui-snarl](https://github.com/zakarumych/egui-snarl)** for the Blueprint-style node graph (section 9): nodes,
  typed pins and wires.

Still to confirm while building: each Vizlet as its own native window (egui supports several viewports), and that
transparent, always-on-top and click-through windows behave on Windows, including for Desktop+ capture.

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
| **Template Library** | Ships with StarVizion, read-only. Template Synapses, NeuroNodes and Vizlets |
| **User Library** | Copies of templates the user has used, plus everything they build themselves |

- **Using a template makes a copy** in the User Library. Copying a Vizlet template copies the NeuroNodes and Synapses
  inside it too. The template never changes.
- **The usual path:** start from a Vizlet template, tweak a few NeuroNodes and the Synapses feeding them.
- **Templates also teach:** opening one shows a new user how the pieces fit.
- **Who builds them:** Alan, Krondor and Domo, as they test StarVizion. That includes replicas of the Elite Intel and
  Frameshift Command displays, fed by those apps' data.

**✓ Resolved (Alan, 2026-12-03).** CortexUnit is dropped: the two libraries cover it (D23). It is removed from the
roadmap. Plugin-shipped Vizlet templates (D8/D11) appear in the Template Library.

❓ **Open:** which Elite Intel and Frameshift Command displays come first (Q10); can users share their own templates
beyond export/import (Q11).

---

## 9. UI: building it inside StarVizion

> **TLDR:** Two views, switched at the top left: **Library** (the landing page: Vizlets, HoloFrames, properties) and
> **Editor**. The Editor is a node graph, laid out like the Unreal Blueprint editor. Signals panel on the left,
> the graph in the middle, a properties panel on the right. Each Vizlet is a document tab with its own graph, and
> every Vizlet has its own live window on the desktop from the moment it is created. Mockup:
> [mockups/StarVizion_Mockup_v2_Graph.html](mockups/StarVizion_Mockup_v2_Graph.html).

**Decided (Alan, 2026-12-03).** The earlier idea of library columns (Signals | Vizlets | HoloFrames, then Signals |
Synapses | NeuroNodes) is replaced by a graph editor. Open the mockup in a browser to click around; the values are
faked so it feels live.

- **Everything happens inside StarVizion.** Signals, Synapses, NeuroNodes and Vizlets are all built and wired in one
  editor.
- **Library view (decided 2026-12-04), the landing page, in thirds:**
  - **Vizlets (left).** One card per Vizlet: a live mini preview, an on/off button for its window, an edit button
    (or double-click) that opens it as a document tab in the Editor, a "more" menu (duplicate, delete), its status
    (ON, OFF or Device missing) and the HoloFrames it belongs to. Header buttons: **Import**, **Export**, **+ New
    Vizlet**.
  - **HoloFrames (middle).** One card per group: on/off for the whole group, member chips (× removes a member, never
    the Vizlet), and badges for auto-switch game modes and window kind override. Drag a Vizlet card onto a group to
    add it, or onto "+ New HoloFrame" to start a group with it. Header buttons: **Import**, **Export**, **+ New
    HoloFrame**. A HoloFrame only lists Vizlet IDs, so one Vizlet can be in several groups
    ([HoloFrames and Persistence](holoframes-and-persistence.md)).
  - **Properties (right).** A selected Vizlet shows the same Vizlet Window panel as the Editor. A selected HoloFrame
    shows members, on/off, auto-switch by game mode, window kind override, export and delete (delete keeps the
    Vizlets).
  - **Import and export** follow Krondor's [Export and Import](holoframes-and-persistence.md#export-and-import):
    - *Export Vizlet* writes the selected Vizlet (or several, if more than one card is selected) to a file with
      the images its Bitmap layers use, and the Synapses it uses, so it works on another PC.
    - *Export HoloFrame* writes one archive: a manifest of the group, every member Vizlet's file, and their images.
      The same action is on the HoloFrame's properties panel.
    - *Import* (either pane) takes a Vizlet file or a HoloFrame archive. An invalid file is rejected with a clear
      error. A name clash asks rename, overwrite or cancel. Imported Vizlets start **off**, so nothing pops up on
      screen by surprise. Importing a HoloFrame also imports its member Vizlets and adds the group.
    - Exports leave out device-specific identifiers, so device bindings that don't match on the importing PC are
      flagged (they show in Problems) and the user remaps them by hand. These rules follow Krondor's
      holoframes-and-persistence.md.
    - Dropping a file onto the matching pane does the same as Import.
- **Signals panel (left).** One tab per attached device (Device 1, Device 2, ...) and one tab per loaded input plugin
  (Elite Intel, Frameshift Command). A tab shows where the source comes from (USB vendor/product ID and serial for a
  device; plugin status for a plugin), a connected/missing dot, and every Signal live: Axis 1..N with a value bar,
  Button 1..N as on/off. Device Signals are numbered only. Plugin Signal names come from the plugin. It grows out of
  the live Signal list (2.9).
- **Document tabs (top of the centre).** Each open Vizlet is a tab, like a file in a code editor, with its own graph.
  "+ New Vizlet" creates one.
- **Graph (centre).** Nodes wired left to right: Signal → Sensory Synapse (or a Motor Synapse, which takes no data) →
  NeuroNode → the Vizlet node, whose input pins are its layers top to bottom. Every connection is a jigsaw
  piece whose nib and colour show the type (D43). Drag a Signal from the left panel onto the graph, or onto a
  Synapse's socket, to add it. Toolbar buttons add Synapses, Engrams and NeuroNodes. A NeuroNode shows LIVE only when a Sensory Synapse feeds it (section 4).
- **Right panel, two tabs.**
  - **Selected Node:** edits whatever is selected. A Signal is read-only (source, type, range, live value). A Synapse
    has editable input and output pins and its StarCalc script, with a Script/Visual view switch (same engine). A
    NeuroNode has Layer (type, Live/Static, shown), Shape (the primitive's own properties; the layer always fills the window), Appearance (colour, opacity, size or text) and
    Pin defaults for unwired pins.
  - **Vizlet Window:** the window itself: name, tags, file; size and position; always on top, transparent,
    click-through, locked; background colour and opacity; output (Desktop, or Desktop+ capture window for OBS, per
    D18); and when to show it (always, or only in chosen game modes reported by a plugin).
- **Every Vizlet has a live window.** In the real app there is no separate preview: a Vizlet gets its window the
  moment it is created, and the window updates live as the user edits. The mockup simulates those windows in a
  "Vizlet Preview" view only because a browser has no desktop.
- **No menus, no Save button (decided 2026-12-04).** Every change is saved the moment it is made: Vizlets,
  NeuroNodes, Synapses, HoloFrames, window positions. The top bar shows "All changes saved", **Undo / Redo**
  (Ctrl+Z / Ctrl+Y, history kept for the session) and a **settings gear** (storage folders, theme, keyboard capture
  opt-in, author name). **Find** is Ctrl+F inside the graph (jump to a node by name), not a button. File / Edit /
  View / Window / Help menus are dropped.
- **Bottom bar:** Library, Output Log, Problems. Each opens the same drawer under the graph.
  - **Library drawer.** Two sources: **Template Library** (ships with StarVizion, read-only) and **User Library**
    (the user's own). Filters: **All, Synapses, NeuroNodes, Vizlets**; a filter only narrows the list. Dragging a
    template onto the graph copies it into the User Library and uses the copy; the template never changes.
    Dragging a User Library item uses it directly. A Synapse lands as a node on the graph, a NeuroNode as a layer
    node, a Vizlet opens as a new document tab (its own window appears at once). Section 8 has the library rules.
  - **Output Log.** A running, time-stamped record of what StarVizion did: devices found or lost (SDL3), plugins
    loaded, HoloFrames switching on game mode, saves, and errors. For finding out what happened and when.
  - **Problems.** Only the things that need fixing now, each with where it is and a "Show in graph" jump: a device
    a Vizlet uses is unplugged, a plugin failed to load, a StarCalc script has an error (the Synapse keeps its last
    good output until fixed). The button shows a count and stays quiet when there are none.
- The Signal Inspector is dropped (see 2.9).
- **Built with (decided 2026-12-04):** egui via eframe for the panels and tabs, egui-snarl for the node graph,
  wgpu for drawing (section 6). The Signals panel's device tabs come from SDL3's joystick layer (section 1).
- **Krondor's plugins as the grouping.** Krondor's `.svplugin` plugins (D8, D12) are the natural source of the
  plugin tabs: one plugin, one tab.

The mockup's example graphs: **Right Stick** (Device 1 Axis 1 and 2 → XY Position Synapse → Stick Dot, Live; a
Breathe Motor Synapse drives the glow of the dot and of a Static Radial Grid) and **Button Light** (Device 1
Button 3 → Toggle Synapse → Lamp, Live, plus a Static Label).

❓ **Open (UI):** how a tab shows when its device is unplugged or its plugin is not running (the mockup shows a
"missing" dot and keeps the Signals listed); whether BindForge friendly names (2.6) show beside the numbers; ~~where HoloFrames are managed~~ (answered: the Library view's
middle pane and properties panel); how a Vizlet's window is shown while it is being
edited for a game mode it is normally hidden in.

---

## 10. Where this changes Krondor's design

> **TLDR:** StarCalc itself barely changes. What changes is where formulas live (in shared Synapses, not only inside
> one node), when they run (on change, not every frame), and what makes a node Live. That wording is now in
> [signals-and-synapses.md](signals-and-synapses.md) and the design docs.

### Conflicts

| # | Krondor's current design | New design | Where |
|---|---|---|---|
| C1 | Expressions evaluated per frame; Live nodes update every frame | Change-driven: re-evaluate and redraw only when an input changes | StarCalc doc, NeuroNode Modes, CODING_STANDARD |
| C2 | Bindings go straight from a device input or provider field to a NeuroNode | Inputs publish Signals; NeuroNodes take Synapse outputs (direct binding stays as a shortcut) | Binding a NeuroNode, Input Variables |
| C3 | Locals are the only reusable maths, scoped to one NeuroNode; "Vizlet-wide shared locals" on the roadmap | Synapses are the reusable unit, shared across the nodes of a Vizlet and copied into others ([D44](DECISIONS.md#d44-nothing-is-shared-live-between-vizlets)) | Local Expressions, roadmap |
| C4 | Provider fields are a "future" telemetry feature | App data is just another Signal | Telemetry Expressions (Future) |
| C5 | Hat expansion and inputs bound per NeuroNode | Same expansion, done once in the input layer and published as Signals | Input Variables |
| C6 | Any binding makes a node Live | Only data (a Sensory Synapse up the chain) makes it Live | NeuroNode Modes |
| C8 | Our apps' data arrives through bundled `.svplugin` plugins; a direct socket is "maybe later" | *No longer a conflict:* transport is Krondor's call (plugin, socket or file-watch); plugins may also be the UI's source groups | D8, D12 |
| C9 | Device identity is VID/PID plus port path | VID/PID plus serial, port path as tie-break | Multi-Device Identity |
| C10 | Hand-written raw per-OS input backends (HID/DirectInput/XInput, evdev) | SDL3 joystick layer via the `sdl3` crate does the per-OS work; hidapi only as a fallback (decided 2026-12-04) | D13 |

C7 (CortexUnit vs libraries) is removed: CortexUnit is dropped (D23). C1 to C6, C9 and C10 are now written into
Krondor's docs (D20, D22 and the design docs), pending his review.

What stays as is: the StarCalc language, its types, functions and error rules; primitives; window kinds (D18);
hot-plug and disconnect behavior; "StarCalc knows no game" (D7); the render-thread rules.

### Open questions for the sit-down

1. **App transport (Krondor's call):** plugin, socket, file-watch or a mix (C8). If a socket is used, the 17
   questions in [Socket-Questions-for-Krondor.md](decisions/Socket-Questions-for-Krondor.md).
2. **Axis range:** confirm the one standard range (−1..1 or 0..1).
3. **App data types:** do app Signals use all four StarCalc types, or only button and axis?
4. **Trackpads:** per-finger X/Y plus touch? Check real device data first.
5. **Friendly names:** what BindForge would need to export.
6. **Render stack:** decided (D21). Left open: native windows per Vizlet, transparency and click-through, proved
   in Render and editor slice 4.
7. **Locals vs Synapses** (Q2).
8. **Naming a Synapse output directly in an expression** (Q3, lexer change).
9. **First stateful helpers** (Q4).
10. **Script-to-graph round trip without loss** (Q5).
11. **Performance warning thresholds** (Q6).
12. **First replica displays; user sharing** (Q10, Q11). CortexUnit is dropped (D23).
13. **StarCalc slice 5:** agree its new shape (Synapse and NeuroNode evaluation, change-driven, dependency order)
    before it is built.
14. **UI:** graph editor layout, Signals panel tabs, right panel, live window per Vizlet (section 9 and the
    mockup). Review together.

---

## What Krondor can build first once signed off

> **TLDR:** The Signal layer. It is the bottom of the chain, depends on nothing still open except the axis range, and
> everything above it needs it.

**The Signal layer** in `crates/input`, through SDL3's joystick API (D20). The full ordered plan for a runnable 0.01
is in the [build plan](build-plan/README.md#path-to-001).


1. Enumerate each controller from its USB/HID self-description into axis 1..N and button 1..N. No per-brand code.
2. Identify it by VID/PID + serial, port path as tie-break; recognise it again on replug.
3. Normalize every axis from the device's min/max to the agreed standard range.
4. Expand each hat into one button per direction (centered = none pressed).
5. Publish each change as a numbered Signal, so only changes travel up the chain.
6. A minimal live Signal list (the start of the Signals panel) to see it working.

StarCalc slices 2 to 4 can carry on in parallel, since they don't depend on these decisions. App input waits for
Krondor's transport choice; Synapses wait for slice 5 to be agreed.
