# Model slice 1 plan: Alan's answers

*Alan, 2026-12-05. Replies to Krondor's "Model slice 1 plan, after D26 to D28". Kept in `docs/` as the record and
revised here if anything changes.*

**The short version:** yes to all nine. Alan adds four things: a Synapse must be able to drive a Bar's fill
(decision 2), a Synapse code editor (4), a colour picker (5) and the game-mode list (6). These are recorded as
**D29** in `DECISIONS.md`, and the Model brief is updated to match.

---

### 1. Where the wires are stored

- **Krondor recommended:** every wire lives in the Vizlet's graph, the Draw wire included. "Drawn by" is read from
  that graph.
- **Alan:** **yes. This replaces his earlier answer to question 1.** The Vizlet is the storehouse for its graph:
  - which nodes are in it
  - each node's position on the graph, so the graph reopens exactly as it was left
  - which pin ids are wired to which
  - its groups

  There is no separate NeuroNode graph: every graph is a Vizlet graph. HoloFrames only list Vizlets.

### 2. What an Engram's "size" means

- **Krondor recommended:** "size" is each shape's main measure (a Circle's radius, a Bar's length, a Text's font
  size). The shape's other values sit beside it.
- **Alan:** **yes,** with one addition. A Synapse must be able to drive a shape's own values too, above all a
  **Bar's fill**. Alan's picture of a throttle bar:
  - The Engram is a rectangle of a fixed size, empty.
  - The Synapse fills it from an axis, either from one end or from the centre in either direction.
  - The fill colour can change with the amount, e.g. green to red.

  Alan wants to try both approaches when Vizlets can be built: your settled Bar (fill and fill origin as values),
  and fill driven from a Synapse slot. For now the model should let a Synapse set a Bar's fill, not only the six
  look slots. *Your call how:* a seventh "fill" slot, or shape-specific slots that appear for the shape.

### 3. How dates are written

- **Krondor recommended:** the `jiff` library.
- **Alan:** **yes,** use `jiff`. Read the computer's clock as it is; a wrong clock on the user's PC is the user's
  problem.

### 4. What a Synapse "script" is

- **Krondor recommended:** the Script view is the Synapse's locals, shown as text.
- **Alan:** **yes,** StarCalc is your area. He wants it easy, fluid, and able to shape things with formulas that
  are easy to build. He adds:
  - **A Synapse editor.** Simple formulas are typed right on the node or in the right panel. **Double-clicking a
    Synapse opens a bigger editor**, in its own tab or window, for deeper scripts (think After Effects scripting).
  - **Goal: simple but powerful.** Users who want to go deep can; nobody has to.

  The editor is UI work, not this slice.

### 5. How colours are stored

- **Krondor recommended:** `"#RRGGBBAA"`.
- **Alan:** **yes,** storage is your call. What he cares about is the **colour picker**: clicking a colour box opens
  a dialog with
  - a **palette** of saved colours
  - **one** way to dial a colour: a colour wheel with a brightness bar, plus RGB, HSL and hex fields (one method is
    enough)
  - an **"Add to palette"** button
  - **OK**, which applies the colour to whatever was being edited.

  This is also UI work, not this slice.

### 6. How game modes are named in a Vizlet file

- **Krondor recommended:** an opaque id, exactly as the provider reports it.
- **Alan:** **yes.** For when the provider API defines modes, here is the list Alan wants as per-Vizlet checkboxes,
  wherever Elite Intel can detect them:
  - **Main modes:** Ship, SRV, On foot.
  - **Also:**
    - SRV turret
    - Multi-crew
    - Camera mode
    - Galaxy map
    - System map
    - Full Spectrum Scanner (FSS)
    - Detailed Surface Scanner (DSS)
    - Colonisation placement
    - Supercruise vs normal flight
    - Hyperspace jump
    - Analysis vs combat
    - Docked and landed, at a station and on a planet if that can be detected
  - **Struck:** Fighter (same as a ship), looking at panels, and General.
  - **To check later:** which modes apply in a fighter, the Nomad and the Rhino (e.g. multi-crew).

### 7. Defaults for colour and text Synapse inputs

- **Krondor recommended:** white and empty text.
- **Alan:** **yes.**

### 8. The Vizlet node's layer pins

- **Krondor recommended:** an ordered list of NeuroNodes, top = frontmost, drawn as wires by the editor.
- **Alan:** **yes.** The first NeuroNode id in the list is the top layer, and it goes down from there.
  - **Every part of a graph has an id:** the Vizlet, its NeuroNodes, Synapses, Engrams and Signals.
  - **Hand-edited files:** if someone breaks a file by editing it, that's their problem. A message in Problems is
    fine; no extra guarding needed.

### 9. Groups

- **Krondor recommended:** a node is in at most one group, groups don't nest, and a collapsed group stores one
  position.
- **Alan:** **yes.**

---

### Found in the mockup, for later

Alan didn't answer these separately. On StarCalc syntax his standing answer is "whatever Krondor wants", but please
show him what you pick and why:

- slot syntax (plain pin names, `engram.` as the only dotted name)
- pairs for position and size
- `length()`, `rising()`, `dark()`
- a local that reads its own last value (the Toggle)
- slot units

## Where it is written

- **Decisions:** `docs/DECISIONS.md` D29.
- **Design docs:**
  - `docs/signals-and-synapses.md`: script = locals, Synapse editor, input defaults, Bar fill.
  - `docs/vizlet-and-node-system.md`: Engram size, Bar fill from a Synapse.
  - `docs/holoframes-and-persistence.md`: wires, positions, layer order and groups in the Vizlet.
  - `docs/ui-layout.md`: Synapse editor, colour picker, game-mode list.
- **Brief:** `docs/build-plan/model.md`, note at the top of the slices.
- **Change log:** `docs/decisions/Alignment-Changes-2026-12-04.md`.
