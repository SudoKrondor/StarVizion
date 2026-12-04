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
| `crates/model/Cargo.toml`, `src/lib.rs` | Crate manifest (no dependencies) and crate doc | scaffold |
| `crates/model/src/device.rs` | `DeviceIdentity` and its matching rule (D25); slice 1 adds serde to it | Input 1 |

## Open questions

None open. The device identity type lives here (`DeviceIdentity`, D25), added by Input slice 1.

## Slices

Hand-off notes, newest first:

- 2026-12-04: brief written from the aligned design docs (no code yet). Slices 1 and 2 are on the path to the 0.01
  prototype (see the README's "Path to 0.01").

### 1. Types and graph rules: **next**

Produces: typed, serde-ready data for a Synapse (id, name, typed inputs, locals, typed outputs, StarCalc source per
entry), a NeuroNode (id, name, primitive chosen once (Dot, Bar and Text for now), input pins, property expressions,
pin defaults, shown) and a Vizlet (id, name, tags, author, created, window settings: size, position, always on top,
click-through, locked, overlay on, capture window on, capture background; and its graph: Signal nodes by device
identity and Signal number, the Synapses and NeuroNodes it uses by id, wires from output pin to input pin, node
positions as plain numbers). Pin types: number, on/off, colour, text, layer. Pure functions: Synapse kind (Sensory
if any input traces to a Signal, else Motor), NeuroNode mode (Live if data reaches it, else Static), wire checks (type
match, one wire per input, no loops, with an error naming the nodes) and evaluation order (topological).

Done when: tests for Sensory/Motor and Live/Static (including a Motor-only NeuroNode staying Static and a Live one
with a Motor input), loop and type mismatch refused, evaluation order. New dependencies to approve: `serde`,
`uuid` (v4, serde).

### 2. Files and autosave: todo

Produces: one JSON file per Synapse (`{Name}-{ID}.synapse.json`), per NeuroNode (`{Name}-{ID}.neuronode.json`) and per
Vizlet (`{Name}-{ID}.vizlet.json`) in the User Library folder (per-user data folder by default), renamed when the
item is renamed. Everything is loaded into memory once at start; a missing or malformed referenced file is logged and
reported, the rest loads. In the app (`crates/starvizion`): every edit marks the item dirty and a saver thread writes
it after a short debounce, atomically (temp file, then rename), never on the render thread. A failed write is
reported, never dropped.

Done when: tests for save/load round trip across the three kinds, rename renames the file, a missing referenced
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
