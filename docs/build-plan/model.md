# Model and files

## Goal

`crates/model` holds what the user builds as plain data: Synapses, NeuroNodes, Vizlets (with their window settings
and graph) and HoloFrames. It works out what the design derives (Sensory or Motor, Live or Static, graph errors,
evaluation order) and reads and writes the user's files: one file per Synapse, per NeuroNode and per Vizlet, so each
can be shared on its own. It knows nothing about rendering, devices or windows.

## Sources

- `docs/holoframes-and-persistence.md`: Vizlet Persistence, HoloFrames, Export and Import.
- `docs/signals-and-synapses.md`: Synapses, Sensory and Motor, Where Synapses live, Libraries and templates.
- `docs/vizlet-and-node-system.md`: NeuroNode Modes, Primitives, Binding a NeuroNode.
- `docs/ui-layout.md`: Editor View (what the graph holds), Vizlet Window Panel (window settings).
- `docs/DECISIONS.md`: D9 (formats change freely before 1.0), D18 (window kinds), D22, D23, D24 (autosave).
- `docs/CODING_STANDARD.md`: typed serde structs, `#![forbid(unsafe_code)]`, dependencies point towards `model`.

## Built

| Path | What it is | Slice |
|---|---|---|
| `crates/model/Cargo.toml`, `src/lib.rs` | Crate manifest (`serde`, `uuid`, `jiff`) and crate doc | scaffold, 1 |
| `crates/model/src/device.rs` | `DeviceIdentity` and its matching rule (D25); serde, an empty stored serial loading as none | Input 1, 1 |
| `crates/model/src/id.rs` | `SynapseId`, `EngramId`, `NeuroNodeId`, `VizletId`: v4 UUIDs | 1 |
| `crates/model/src/signal.rs` | `SignalKind` (moved from `input`, which re-exports it) and `Signal`: a graph's Signal node | 1 |
| `crates/model/src/color.rs` | `Rgba`, stored as `"#RRGGBBAA"` | 1 |
| `crates/model/src/synapse.rs` | `Synapse` with stable `PinId`s: value inputs with literal defaults, Object pins, locals (the Script view), outputs, `Slots` (seven, `fill` for Bars) | 1 |
| `crates/model/src/engram.rs` | `Engram`: `Shape` (Circle, `Bar`, `Text`) and `Look` | 1 |
| `crates/model/src/neuronode.rs` | `NeuroNode`: id, name, shown | 1 |
| `crates/model/src/vizlet.rs` | `Vizlet` (created as a `jiff::Timestamp`), `WindowSettings`, `WindowSize` (checked, also on load), `CaptureBackground`, `ModeVisibility`, `GameModeId` | 1 |
| `crates/model/src/library.rs` | `Library`: Synapses, Engrams and NeuroNodes in memory by id | 1 |
| `crates/model/src/graph.rs` | `Graph`: nodes, wires (`Endpoint`, `Port`), layer list, groups; `add_node`, `connect`, `set_layers`, `add_group` refuse what the rules forbid with a `GraphError` naming the nodes | 1 |
| `crates/model/src/analysis.rs` | `Graph::analyse` → `Analysis`: evaluation order, `SynapseKind`, `NeuroNodeMode` | 1 |
| `crates/model/tests/graph_rules.rs` | The graph rules on the mockup's Stick Dot chain | 1 |

## Open questions

None open. The device identity type lives here (`DeviceIdentity`, D25), added by Input slice 1.

## Slices

Hand-off notes, newest first:

- 2026-12-05, slice 1 done.
  - Decided (Krondor): a Bar's fill is a seventh slot on every Synapse, acting on Bars only (recorded in
    `vizlet-and-node-system.md`, Engrams, and `signals-and-synapses.md`, Engrams and slots); an Engram, like a Synapse
    or NeuroNode, is in a graph at most once (`holoframes-and-persistence.md`, Vizlet Persistence); `SignalKind` moved
    into `model` (D25's follow-on note).
  - Built that way: a wire end is an `Endpoint` (node + `Port::Fixed` for the one fixed pin, or `Port::Pin(PinId)`
    for a Synapse's own pins). The layer pins are the list `Graph::layers`, so there is no "layer" wire type, and the
    Vizlet node is implied (its position is `Graph::vizlet_node_position`). A Synapse's Draw output exists exactly
    when it has an Object pin. Every fallible graph operation takes the `Library` so its error can name the nodes
    (`Graph::label`). `Graph::analyse` works out order, kinds and modes in one pass.
  - Not built (Render 3 adds what it needs): removing nodes, disconnecting, moving nodes, collapsing groups,
    renaming or removing pins. No default window settings for a new Vizlet: Render 3 decides them. Engram size
    units are still open (Render 4, with the slot units question in `signals-and-synapses.md`).
  - Not tested yet: `analyse` on a stored graph with a loop or a wire to a missing node; only a file can hold one,
    so slice 2 tests it with `serde_json`.
  - For slice 2: everything derives serde. `Rgba` is written `"#RRGGBBAA"`, `created` as `2026-12-04T23:24:00Z`,
    enums in snake_case; `WindowSize` and `DeviceIdentity` are checked on load. Add the format version.

- 2026-12-04 (Alan, D26 and D27): **Engrams change slice 1.** What is drawn moved off the NeuroNode into a new
  Engram node (shape and base look, no pins); Synapses change it through per-property slots and chain; a NeuroNode
  is a blank pane with one Draw pin. Slices 1 and 2 below are rewritten to match. This answers question 5 (shapes
  are Engram kinds; Circle, Bar and Text for 0.01, Bitmap later) and question 4: a blank look slot keeps the Engram's value, and every Synapse input has a default
  the user sets (0 / off unless set), read when nothing is wired or a placeholder feeds it (Alan, 2026-12-04). Alan's answers so far
  to the other questions: 1, the Vizlet stores only the layer order and the NeuroNode stores what feeds it (now: what
  feeds its Draw pin); 2, at most once per Vizlet, duplicate to reuse; 3, yes, stable pin ids. 6, yes: the Signal kind
  (axis or button) type moves into `model`, as with the device identity (D25). Question 7 is still open. Alan's
  rule: never adopt a recommendation by default, even on small coding details; show Alan what is suggested and why,
  so he can decide.
- 2026-12-05 (Alan, D29): **all nine decisions of Krondor's slice 1 plan accepted**
  ([answers](../Model-Slice-1-Plan-Answers-2026-12-05.md)). Every wire, the Draw wire included, lives in the Vizlet
  graph (replaces Alan's earlier question 1 answer); Engram size = main measure, and a Synapse must also drive a
  Bar's fill (how is Krondor's call); `jiff` for dates; script = locals; `#RRGGBBAA`; opaque mode ids; white and
  empty text defaults; layer order = ordered NeuroNode list, first = top; groups don't nest. The slice text below is
  read with these applied.
- 2026-12-04 (Alan, question 7): pin defaults stored as StarCalc literals with their type: yes. **Dates are not Unix
  seconds:** every date StarVizion stores is a plain, sortable UTC timestamp, year-month-day-hour-minute-second
  (ISO 8601, `2026-12-04T23:24:00Z`), so files sort chronologically (Alan's call over the recommendation). **File
  format version is in 0.01:** every file StarVizion writes carries one shared format version number. **Per-Vizlet
  mode visibility is in 0.01:** a checkbox per known game mode on each Vizlet, overridden while the Vizlet is in a
  mode-assigned HoloFrame. Slices 1 and 2 below include all three.
- 2026-12-04: brief written from the aligned design docs (no code yet). Slices 1 and 2 are on the path to the 0.01
  prototype (see the README's "Path to 0.01").

### 1. Types and graph rules: **done** 2026-12-05

Produces: typed, serde-ready data for a Synapse (id, name, typed inputs including visual-object (Object) inputs,
locals, typed outputs, StarCalc source per entry, an optional script, and look slots: position, size, colour, glow,
opacity, rotation, each an optional StarCalc source, blank meaning "keep the Engram's value"), an Engram (id, name,
shape (Circle, Bar and Text for 0.01), base look: size, colour, opacity, shown, glow, glow colour, edge fade, edge
line, edge colour, plus the shape's own values such as text or Bar fill; no pins), a NeuroNode (id, name, shown; one
Draw input) and a Vizlet (id, name, tags, author, created (UTC timestamp, ISO 8601), window settings: size, position, always on top,
click-through, locked, overlay on, capture window on, capture background, mode-based visibility (always, visible in
or hidden in the checked game modes, from the known mode list; the HoloFrame's assignment wins while it is a member of
a mode-assigned HoloFrame); and its graph: Signal nodes by device
identity and Signal number, the Synapses and NeuroNodes it uses by id, wires from output pin to input pin, node
positions as plain numbers). Pin types: number, on/off, colour, text, visual object, layer. A
visual-object wire runs from an Engram or a Synapse's Draw output to a Synapse Object pin or a NeuroNode's Draw pin.
Groups (D27: name, member node ids, collapsed) are stored in the Vizlet's graph. Pure functions: Synapse kind (Sensory
if any input traces to a Signal, else Motor), NeuroNode mode (Live if data reaches it, else Static), wire checks (type
match, one wire per input, no loops, with an error naming the nodes) and evaluation order (topological).

Done when: tests for Sensory/Motor and Live/Static (including a Motor-only NeuroNode staying Static, a Live one
with a Motor input, an Engram never making a Synapse Sensory, and a chain Synapse → Synapse → NeuroNode staying Live), loop and type mismatch refused, evaluation order. New dependencies to approve: `serde`,
`uuid` (v4, serde).

### 2. Files and autosave: **next**

Produces: every file starts with the shared **format version** (`"format": 1`) (D28); a
file with an older version is upgraded on load, a newer one is refused with a clear message, never half-read. One JSON file per Synapse (`{Name}-{ID}.synapse.json`), per Engram (`{Name}-{ID}.engram.json`), per NeuroNode (`{Name}-{ID}.neuronode.json`) and per
Vizlet (`{Name}-{ID}.vizlet.json`) in the User Library folder (per-user data folder by default), renamed when the
item is renamed. Everything is loaded into memory once at start; a missing or malformed referenced file is logged and
reported, the rest loads. In the app (`crates/starvizion`): every edit marks the item dirty and a saver thread writes
it after a short debounce, atomically (temp file, then rename), never on the render thread. A failed write is
reported, never dropped.

Done when: tests for save/load round trip across the four kinds, rename renames the file, a missing referenced
Synapse is reported, a malformed node entry is skipped. In the app, a change survives a restart (checked with Render
and editor slice 3). New dependencies to approve: `serde_json`, `directories`, `tracing`. Depends on slice 1.

### 3. HoloFrames: todo

Produces: HoloFrame data and `{Name}-{ID}.holoframe.json` files, membership by Vizlet id (a Vizlet in several),
mode assignment and window kind override as plain data. Not needed for 0.01.

### 4. Export and import: todo

Produces: Vizlet export with the Synapses, NeuroNodes and images it uses, every device Signal replaced by a
placeholder Signal (type plus a hint label, no device identity); HoloFrame archive; import with name-clash handling
and every placeholder reported so the app can list it in Problems; replacing a placeholder with a Signal of the same
type keeps the wiring ([Placeholder Signals](../signals-and-synapses.md#placeholder-signals)). Not needed for 0.01.

Done when: tests for an export holding no device identity, a placeholder accepting only its type, and the wiring
kept after replacement.

## Out of scope

- Evaluating anything: StarCalc and the app's runtime.
- Undo history: Render and editor.
- Template Library contents: built by the team over time.
