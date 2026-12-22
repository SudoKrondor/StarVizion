# Model slice 1: Alan's answers

*Alan, 2026-12-04. Answers to Krondor's questions before Model slice 1 (Types and graph rules). Kept in
`docs/` as the record; revise it here if anything changes.*

**The short version:** while answering question 5, Alan reworked what a NeuroNode draws. That gives two new node
ideas, **Engrams** and **Synapse slots** (D26), plus **graph groups** (D27). A third decision, **D28**, covers files
and dates. Together they reshape Model slices 1 and 2 and Render slices 3 and 4. The briefs in `docs/build-plan/`
are already updated to match.

## The new design in one minute (D26, D27, D28)

- **Engram:** a new node kind holding one stored drawing: a shape (Circle, Square, Line, Arc, Bar, Text, grids,
  Bitmap, or a Parametric shape written in StarCalc) plus its **base look** (size, colour, opacity, glow, glow colour,
  edge fade, edge line).
  - It has **no input pins**. It never reads data, time or position.
  - It has one output, a visual object.
  - Alan sees the Parametric Engram as an open capability that can grow with StarCalc.
- **Synapses do all the changing.**
  - A Synapse takes Signals, plus Engrams on **Object** pins.
  - It has one **slot** per drawable property: position, size, colour, glow, opacity and rotation. Each slot holds
    one StarCalc formula, and a blank slot keeps the Engram's own value. Example:
    `colour = (in.Axis + 1) / 2 > 0.9 ? red : engram.colour`.
  - For bigger jobs it can hold a StarCalc script instead: its pins are the variables and its results fill the slots.
  - Its **Draw** output is the changed Engram.
- **Chaining:** a Synapse's Draw output can feed another Synapse before it reaches a NeuroNode, e.g.
  XY Position → Edge Warning → Stick Dot. One Engram can feed several Synapses, and each changes its own copy.
- **NeuroNode = blank pane.** It is the size of the Vizlet window and has a single **Draw** pin. It has no
  primitive, no property expressions and no pin defaults.
- **Motor Synapses** stay as they are. They feed a slot the same way: Breathe goes into the Glow slot. There is no
  "effect" Synapse kind and there are no modifier nodes.
- **Node kinds:** Signal, Synapse (Sensory or Motor), Engram, NeuroNode, Vizlet.
- **The graph is data flow only:** no events and no flow control. Conditions live inside StarCalc (`a ? b : c`).
- **Graph groups (D27):**
  - Select nodes and box them into a named group.
  - A group can be collapsed to one node, whose pins are the wires crossing its edge, and copied.
  - It can be saved to the Library, where a "Groups" filter lists it.
- **Files (D28):** every file carries one shared format version, and every date is a sortable UTC timestamp
  (details under question 7).
- **Where to see it:** the v2 mockup has new changes. See the next section.

## The mockup has new changes: what to look at

Open `docs/mockups/StarVizion_Mockup_v2_Graph.html` in a browser, from this branch. It shows the design above working.

- **Editor > Right Stick tab: the chain.**
  - Axis 1 and Axis 2 go into **XY Position**. The Orange Circle and Blue Halo Engrams plug into its Object pins, and
    Breathe goes into its Glow pin.
  - XY Position feeds **Edge Warning**, which feeds the **Stick Dot** NeuroNode.
  - The Radial Grid Engram goes straight into the Grid Layer NeuroNode, which stays Static.
- **Click Edge Warning or XY Position: the Synapse panel.**
  - **What it changes** has the six slots, showing "keeps Engram value" while blank.
  - Below it is the optional **Script** box.
- **Click Orange Circle: the Engram panel.** It shows the base look only (What it draws, Look, Effects), plus
  **Used by**. Note that it has no pins.
- **Click Stick Dot: the NeuroNode panel.** It is a blank pane and shows **Drawn by**.
- **Graph groups.** The dashed box "Stick Dot with Halo" has **Collapse**, **Copy** and **Save group to Library**.
  Collapse it to see one node with the edge pins.
- **Throttle Bar tab: a second chain.** Throttle Position feeds **Throttle Warning** (red above 90%), which feeds
  Throttle Fill.
- **Vizlet Preview tab.** Push the right stick (Device 1, Axes 1 and 2) past 90% and both circles turn red.
- **Library drawer (bottom bar, Library).** The new **Engrams** and **Groups** filters, with template Engrams and
  groups.
- **Screenshots** (sent with this file):
  - `StarVizion_v2_Engram_Chain.png`
  - `StarVizion_v2_Throttle_Warning.png`
  - `StarVizion_v2_Group_Expanded.png`
  - `StarVizion_v2_Group_Collapsed.png`

## The questions

### 1. Where wiring and layer order live

- **Krondor recommended:** keep wiring and layer order in each Vizlet's graph. The NeuroNode would keep only its pins
  and pin defaults, and Sensory/Motor and Live/Static would be worked out per Vizlet.
- **Alan:** **differs.**
  - The Vizlet stores only the **layer order**.
  - The NeuroNode stores **what feeds it**. Under D26 that is simply what is wired into its Draw pin.

### 2. The same Synapse or NeuroNode twice in one Vizlet

- **Krondor recommended:** no, at most once per Vizlet; to use one twice, duplicate it.
- **Alan:** **agrees.** It's one layer per NeuroNode per Vizlet. Duplicate to reuse.

### 3. How a wire refers to a pin

- **Krondor recommended:** give every pin a stable id that wires use, so renaming or reordering never breaks a wire.
- **Alan:** **agrees.** Use hidden, stable pin ids.

### 4. Default for an unwired Synapse input

- **Krondor recommended:** store only the input's name and type for now, and decide defaults in StarCalc slice 5.
- **Alan:** **decided now.**
  - **Number and on/off inputs:** every Synapse input has a **default the user sets**. If it isn't set, it's 0 or off.
    The input reads its default when nothing is wired into it.
  - **Placeholder Signals:** the same default applies when an input is fed by a placeholder Signal. Exporting or
    sharing replaces device Signals with placeholders, because a friend's stick is a different device. Each input
    reads its default until the receiver drops their own Signal on the placeholder.
  - **Look slots:** a blank look slot keeps the Engram's value (D26).

### 5. Primitives for 0.01

- **Krondor recommended:** Dot, Bar and Text now, Bitmap later.
- **Alan:** **the question changes shape.** Shapes no longer belong to the NeuroNode. They are **Engram kinds** (D26).
  - **For 0.01:** Circle (was Dot), Bar and Text, with Bitmap later, which matches your timing.
  - **Carried over:** your settled Bar and Bitmap properties become Engram properties.
  - **The proof of concept** (Render slice 9) can keep its primitive-on-a-layer design. It's a throwaway check of
    windows and StarCalc, not the model.

### 6. Where Signal kind (axis or button) is defined

- **Krondor recommended:** move it into `model`, as with the device identity (D25).
- **Alan:** **agrees.**
  - Alan's standing rule: show him every recommendation and its reason, even on small coding details. He may see
    something that isn't on paper yet.

### 7. Smaller things

- **Pin defaults as StarCalc literals with their type** (`0.5`, `true`, `#FF0000`, `"text"`):
  - **Krondor recommended:** yes.
  - **Alan:** **agrees.** Saved defaults are written exactly the way they are typed in a formula, so one parser reads
    both.
- **Created date:**
  - **Krondor recommended:** Unix seconds.
  - **Alan:** **differs.** Every date StarVizion stores is a sortable UTC timestamp, year-month-day-hour-minute-second
    (ISO 8601, `2026-12-04T23:24:00Z`), so dates sort chronologically as text.
- **File format version number:**
  - **Krondor recommended:** leave it until after 0.01.
  - **Alan:** **differs: it's in 0.01.** Every file StarVizion writes carries one **shared format version**: Synapse,
    Engram, NeuroNode, Vizlet, HoloFrame, saved group, and the export packages with their placeholder Signals.
  - All files from one release carry the same number.
  - An older file is upgraded on load. A newer one is refused with a clear message, never half-read.
- **Per-Vizlet mode-based visibility:**
  - **Krondor recommended:** leave it until after 0.01.
  - **Alan:** **differs: it's in 0.01.** Each Vizlet gets a checkbox per known game mode, because not everyone builds
    a HoloFrame. While a Vizlet belongs to a mode-assigned HoloFrame, the HoloFrame's assignment wins.

## Flags for Krondor

- **Dots in slot formulas.** The design writes slot formulas with `in.X` and `engram.colour`, but StarCalc names
  can't contain `.` today. Either the lexer allows it, or slots use plain names such as `X` and `engramColour`.
  Krondor's call: tell Alan which one you'd pick and why.
- **Units in look slots.** Synapses can't read window variables, so a position or size slot is probably in window-free
  units (−1..1 from the centre) that the NeuroNode scales by `min(width, height)` when it draws. The mockup works this
  way; confirm when Synapse evaluation is built.
- **Still open (Alan):** whether the file format version simply follows StarVizion's own version or moves on its own.
- **Also open:**
  - Whether one NeuroNode can take several Draw inputs (the mockup draws two Engrams through one Synapse onto one pane).
  - How far the Parametric Engram goes.

## Where it is written

- **Decisions:** `docs/DECISIONS.md`, D26, D27 and D28.
- **Design docs:**
  - `docs/signals-and-synapses.md`: Engrams and slots, input defaults, Placeholder Signals.
  - `docs/vizlet-and-node-system.md`: Engrams, Binding a NeuroNode.
  - `docs/ui-layout.md`: Editor panels, Graph Groups.
  - `docs/holoframes-and-persistence.md`: `.engram.json` files, format version, dates.
- **Briefs:**
  - `docs/build-plan/model.md`: slices 1 and 2 rewritten.
  - `docs/build-plan/render.md`: note on slices 3 and 4, mode visibility in 0.01.
- **Change log:** `docs/decisions/Alignment-Changes-2026-12-04.md`.
