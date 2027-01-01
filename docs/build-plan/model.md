# Model and files

## Goal

`crates/model` holds what the user builds as plain data: Synapses, NeuroNodes, Vizlets (with their window settings
and graph) and HoloFrames. It works out what the design derives (Sensory or Motor, Live or Static, graph errors,
evaluation order) and reads and saves them in one database
(since [Refactor 3](refactor.md#the-database); before that, one file per Synapse, per NeuroNode and per Vizlet). It knows nothing about rendering, devices or windows.

## Sources

- `docs/holoframes-and-persistence.md`: Vizlet Persistence, HoloFrames, Export and Import.
- `docs/signals-and-synapses.md`: Synapses, Live and Static, Where Synapses live, Libraries and templates.
- `docs/vizlet-and-node-system.md`: NeuroNode Modes, Primitives, Binding a NeuroNode.
- `docs/ui-layout.md`: Editor View (what the graph holds), Vizlet Window Panel (window settings).
- `docs/DECISIONS.md`: D9 (formats change freely before 1.0), D18 (window kinds), D22, D23, D24 (autosave).
- `docs/CODING_STANDARD.md`: typed serde structs, `#![forbid(unsafe_code)]`, dependencies point towards `model`.

## Built

*Refactor slice 3 (2026-12-24) removed the files of the User Library and everything that read them (`files.rs`,
`user_library.rs`, `.svdevice` and `shown-vizlets.json`). Rows here that name them describe how it was; what replaced
them is in the Built table of [refactor.md](refactor.md#built).*

| Path | What it is | Slice |
|---|---|---|
| `crates/model/Cargo.toml`, `src/lib.rs` | Crate manifest (`serde`, `serde_json`, `uuid`, `jiff`) and crate doc | scaffold, 1, 2 |
| `crates/model/src/device.rs` | `DeviceIdentity` and its matching rule (D25); serde, an empty stored serial loading as none | Input 1, 1 |
| `crates/model/src/id.rs` | `SynapseId`, `EngramId`, `NeuroNodeId`, `VizletId`: v4 UUIDs | 1 |
| `crates/model/src/signal.rs` | `SignalKind` (moved from `input`, which re-exports it) and `Signal`: a graph's Signal node | 1 |
| `crates/model/src/source.rs` | `SourceSignal` (a data source's field on the graph, `NodeKind::Source`, with a `showing` field's seconds and a `history` field's lines), `DataSource`, `SourceField`, `DATA_SOURCES` (YouTube's fields and types) | D53, D56 |
| `crates/model/src/color.rs` | `Rgba`, stored as `"#RRGGBBAA"` | 1 |
| `crates/model/src/synapse.rs` | `Synapse` with stable `PinId`s: value inputs (a label, a StarCalc variable, a literal default), Object pins, locals (Variables on screen), `Slots` (X and Y with `Units`, Rotation, Colour, Glow, Opacity, Text, `SettingSlot`s by name; `set_setting`; `rows`, the Signals on each property row); `input_mut`, `remove_pin`. No outputs since Refactor 5 (D72) | 1, Render 10, 5 |
| `crates/model/src/engram.rs` | `Engram`: `Shape` (the 15 shapes and Text; `ShapeKind`), the preset name, `Setting`s (always the shape's own, checked on load; one the shape gained since is added with its default, D57), `Look` with `Paint` (solid or a `Gradient` of 2 to 5 stops) and an optional `Shadow` (D55, left out of the file when off), a `Text`'s `TextGrowth` (D56), `Anchors` (size anchor, pivot following it until moved); `apply_preset`; which properties are switched on for the Synapses (`in_synapse`, D66); a Custom formula's text and the values the user added (`custom_formula`, `add_value`, `remove_value`) | 1, 5, Refactor 5, 22b |
| `crates/model/src/preset.rs` | `Preset`, `PRESETS`: the shape picker's library, each shape's settings with starting values and the familiar names; the Custom formula and the flower it starts as | 5, Refactor 22b |
| `crates/model/src/neuronode.rs` | `NeuroNode`: id, name, shown | 1 |
| `crates/model/src/vizlet.rs` | `Vizlet` (created as a `jiff::Timestamp`), `WindowSettings`, `WindowSize` (checked, also on load), `CaptureBackground`. `ModeVisibility` and `GameModeId` went in Refactor slice 31e, for `ShowWhen` in `show_when.rs` | 1 |
| `crates/model/src/library.rs` | `Library`: Synapses, Engrams, NeuroNodes and Vizlets in memory by id; `separate_vizlets` gives each Vizlet its own copies (D44) | 1, 2, Render 13a |
| `crates/model/src/graph.rs` | `Graph`: nodes, wires (`Endpoint`, `Port`; the Vizlet node's width and height outputs at `NodeId::VIZLET`, `Port::VizletWidth` / `VizletHeight`, read only, D50), layer list, groups; `add_node`, `connect`, `set_layers`, `add_group` refuse what the rules forbid with a `GraphError` naming the nodes | 1 |
| `crates/model/src/analysis.rs` | `Graph::analyse` → `Analysis`: evaluation order (the Vizlet node left out, D50), `NeuroNodeMode` | 1 |
| `crates/model/tests/graph_rules.rs` | The graph rules on the mockup's Stick Dot chain | 1 |
| `crates/model/src/files.rs` | `LibraryFolder` (open, save), `Item`, `ItemId`, `OpenedLibrary`, `FileError`, `LoadProblem`: one `{Name}-{ID}.sv<kind>` file per item (D45), `"format": 2` (format 1 upgraded: old Engrams dropped, old slots dropped and reported), atomic writes, rename with the item | 2, 5 |
| `crates/model/src/autosave.rs` | `Autosave` (`mark_dirty`, `status`), `SaveStatus`, `SaveFailure`: the debounced saver thread | 2 |
| `Graph::disconnect`, `remove_node`, `move_node` | Take a wire off an input; take a node out with its wires, layer and group membership; move a node | Render 3 |
| `Graph::set_rows_view`, `Node::rows_view`, `RowsView` | Which property rows a Synapse node shows: all, or only those in use ("Filled only"), saved with the graph (two views since Refactor 5) | Alan's priorities, 2026-12-18 |
| `Graph::resize_node`, `Node::size` | The size a node was dragged to by its edges (`GraphSize`, inside its frame), saved with the graph; its width and height are each `None` until dragged. Every kind of node since Refactor 9a (D82), the Vizlet node in `Graph::vizlet_node_size` | Alan's priorities, 2026-12-18 |
| `Graph::remove_pin_wires` | Take every wire off one pin of a Synapse, after the pin was removed or retyped | Render 10 |
| `Graph::repair`, `Synapse::repair` (crate-private) | On load: drop references to missing nodes, move next ids past stored ones; an input without a variable takes its label | 2, Render 10 |
| `crates/model/tests/files.rs`, `tests/autosave.rs`, `tests/common/mod.rs` | Round trip (an Engram with an edited setting, a gradient and both anchors; slots with units and a setting slot), file names, rename, missing and malformed entries, format version and the format-1 upgrade, duplicates; autosave writes and failures | 2, 5 |
| `crates/starvizion/src/user_library.rs` | Opens the default folder at start, logs what loaded and every problem, starts `Autosave`; the top bar shows its status, the Library view lists Vizlet names | 2 |

## Open questions

None at the moment.

The device identity type lives here (`DeviceIdentity`, D25), added by Input slice 1.

## Slices

Hand-off notes, newest first:

- 2026-12-24 (Refactor slice 1, docs only). The [refactor brief](refactor.md) takes over from this one until 0.5. Slice 6's
  names go to slice 2 there, its version stamps to 3 and a fresh id for a clash to 36. Slice 7 is replaced by the database
  (3), slice 3 becomes 31, and slice 4 becomes 36. No slice here is next.

- 2026-12-14 (not a slice): Alan chose our own extensions
  ([D45](../DECISIONS.md#d45-our-own-file-extensions-one-file-per-device-names-unique-in-the-library-only)):
  `.svsynapse`, `.svengram`, `.svneuronode`, `.svvizlet`, JSON inside, ID still in the name; `.svgroup` and
  `.svholoframe` come with the slices that save them. `file_safe_name` is now public, for the `.svdevice` files.
  Names are unique per kind in the Library only (slice 6). Slice 7 added: a Vizlet holds its own pieces.

- 2026-12-12 (code-integrity review of 94e7102, not a slice). **Fixed now:** `Setting::set` replaces
  `SettingValueMut` and refuses a changed type or a number that is not finite, and a stored Engram with one is
  malformed; a file that loaded only in part is copied to `<file name>.bak` before it is first overwritten (Alan;
  `holoframes-and-persistence.md`). **For slice 6:** put the Vizlet name rule (blank refused, trimmed) in one
  place in `crates/model`; today the app checks it in more than one.

- 2026-12-11, slice 5 done.
  - Decided (Krondor, approving the plan; [D37](../DECISIONS.md#d37-file-format-2-d33s-engram-shapes-and-synapse-slots), confirmed by Alan 2026-12-11): the format goes to **2**; format-1 Engrams
    are dropped (D36) and a format-1 Synapse loses its Position, Size and Fill slots, each reported
    (`LoadProblem::OldEngram`, `DroppedSlot`). A `Fill` setting slot reaches every Engram. Preset formulas wait for
    StarCalc 6. Native drawing of the other 12 shapes is split off into **Render 12**, now before Render 5 on the
    Path to 0.01. The starting values of every shape and preset, the size anchor at the window's centre when drawn
    as stored, End caps (Flat, Round, Square, on the Line itself, not a setting) and counts rounded when drawn are in
    `vizlet-and-node-system.md`, Shape Presets.
  - Built that way: an `Engram` holds its `Shape` (data only where a shape has values that are not settings: a
    Line's two points and end caps, a Path's points, a Text's words, font and alignment), the preset name, and its
    settings as `Setting { name, value }` with `SettingValue` Number or OnOff (written untagged: `"value": 20.0`).
    The settings change only with the shape (`apply_preset`) and are edited in place through `SettingValueMut` (`Setting::set` since 2026-12-12), so
    their names and types never drift; a stored Engram whose settings are not exactly its shape's is malformed.
    `Anchor` and `Gradient` are checked on construction and on load. `Slots::settings` keeps only filled setting
    slots, in the order added.
  - In the app: `vizlet_picture` draws Ellipse, Rectangle (rounded corners, cut to half the shorter side) and Text,
    filled or as an outline; the Selected Node panel lists every preset, the settings by name, the setting slots of
    the shapes that reach a Synapse (`node_panel::settings_reaching`, which replaced `bar_reaches`; since split into `fields_reaching` and
    `settings_of`) and the Units
    dropdowns. New input variables are suggested with capitals (`LeftStickX`, render.md's hand-off).
  - Not built: the formula field, gradient stop positions, editing anchors and Path points (the Engram editor),
    the type-writer effect. Krondor's own User Library loses its format-1 Engrams on the first start: the Vizlets
    that used them report the missing Engram and keep their nodes.
  - For slice 6: `LoadProblem` is where a fresh-id duplicate is reported; the `"starvizion"` stamp goes beside
    `"format"` in `files.rs`'s `Envelope` and in `settings_file.rs`.

- 2026-12-07 (docs, not a slice): Alan answered slice 5's three open questions,
  [D36](../DECISIONS.md#d36-engrams-into-neuronodes-native-presets-old-engram-files-dropped).
  - An Engram can go straight into a NeuroNode's Draw pin, for a completely static drawing (a background), drawn
    exactly as stored. Signals still cannot. Anything animated or scripted goes Engram → Motor Synapse → NeuroNode.
    This reverses Pick 4's "Synapses only" (D35); the graph already allows it.
  - Presets are drawn natively in Rust first, as long as rounded corners, star points and polygon sides still work
    as settings; a preset that cannot is drawn through its StarCalc formula. Tell Alan about any such preset before
    StarCalc 6 goes on the Path to 0.01.
  - Engrams saved as `"format": 1` (a Bar type and a size) are dropped, not upgraded: reported as a load problem in
    the log, no crash (D9).

- 2026-12-06 (docs, not a slice): [D33](../DECISIONS.md#d33-engram-shapes-are-formulas-synapses-drive-their-settings) (Alan) **reshapes Engrams and Synapse slots**, so slice 5 is added
  before HoloFrames and is next, because 0.01 needs it and HoloFrames does not. Recorded in `vizlet-and-node-system.md`
  (Engrams, Shape Presets), `signals-and-synapses.md` (Engrams and property rows) and `starcalc-expression-engine.md`.
  - Replaces Krondor's slice 1 fill slot and D29's Engram size: there is no Bar type, no size and no position on an
    Engram. A shape is a preset (a formula with named settings), with two anchors.
  - `Slots` becomes X and Y, each with a Units choice, then Rotation, Colour, Glow, Opacity and Text, plus the shape
    settings by name.
  - Later the same night Alan answered the shape questions (`docs/decisions/Shape-Answers-2026-12-06.md`): 15 shapes (Path split
    from Line), familiar names as presets, names with capitals (`OuterRadius`), angles in degrees, on/off settings
    drivable, two anchors (size anchor and rotation pivot), Opacity on every Engram, and a gradient of up to 5 stops
    that lives on the Engram only. All are in `vizlet-and-node-system.md` (Engrams, Shape Presets) and D33.
  - Alan's other build picks are recorded in [D35](../DECISIONS.md#d35-build-picks-inputs-name-themselves-names-are-unique-files-carry-two-versions) and `holoframes-and-persistence.md`, Vizlet Persistence.
    For this crate: a duplicate id gives the newcomer a fresh id (slice 2 kept the first file), names are unique per
    kind, and every file also carries the StarVizion version that saved it. Those are slice 6. One Engram node per
    graph (Pick 4) is how slice 1 built it.

- 2026-12-05, slice 2 done.
  - Decided (Krondor, all as recommended): the folder code and the saver thread live in `model` (**D30**); the
    rest (flat `StarVizion/User Library` folder, file-name rules, atomic write, rename by moving first, no upgrade
    code until format 2, a malformed node also drops its wires, layer entry and group membership, duplicate ids keep
    the first file by name, 500 ms after the first unsaved change, failed writes kept and retried with the next
    change, next ids raised on load) is in `holoframes-and-persistence.md`, Vizlet Persistence, "How the files are
    read and written". The top bar's three states are in `ui-layout.md`, Top Bar.
  - Built that way: a file is checked for its format as a `serde_json::Value`, the Vizlet's bad nodes are removed
    there, then the whole item is read as its typed struct. `model` returns `LoadProblem`s and does not log;
    `crates/starvizion/src/user_library.rs` logs them (warnings) and logs failed saves (errors). Loading runs once
    on the UI thread before the first frame (not the render loop), which is fine for now; a large library may want
    it moved to a thread later.
  - Changed from the plan: names are trimmed of spaces at both ends, but trailing dots are not removed, because
    `-{ID}.<kind>.json` (`.sv<kind>` since D45) always follows the name, so the name part never ends a file name.
  - Deleting: built 2026-12-17 for a Vizlet (`Library::remove_vizlet` takes it and its own items, D44;
    `LibraryFolder::delete` and `Autosave::delete` remove their files on the saver thread).
  - Not built: choosing the folder in
    Global Settings, listing load problems in the Problems panel (Render 3 or the Problems slice), stale `.tmp` files
    are left alone. Duplicate node ids inside one graph, or one Synapse twice in a graph, are not checked on load.
  - For Render 3: start with `self.library` and `self.autosave` in `StarVizionApp`; after every edit, call
    `autosave.mark_dirty(Item::Vizlet(vizlet.clone()))` (and the same for a changed Synapse, Engram or NeuroNode),
    and keep `self.library` in step. The brief's "a change survives a restart" check is done there.

- 2026-12-05, slice 1 done.
  - Decided (Krondor): a Bar's fill is a seventh slot on every Synapse, acting on Bars only (recorded in
    `vizlet-and-node-system.md`, Engrams, and `signals-and-synapses.md`, Engrams and property rows); an Engram, like a Synapse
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
  (axis or button) type moves into `model`, as with the device identity (D25). Question 7 was answered later that
  day (the entry below, D28). Alan's
  rule: never adopt a recommendation by default, even on small coding details; show Alan what is suggested and why,
  so he can decide.
- 2026-12-05 (Alan, D29): **all nine decisions of Krondor's slice 1 plan accepted**
  ([answers](../decisions/Model-Slice-1-Plan-Answers-2026-12-05.md)). Every wire, the Draw wire included, lives in the Vizlet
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

### 2. Files and autosave: **done** 2026-12-05

Produces: every file starts with the shared **format version** (`"format": 1`) (D28); a
file with an older version is upgraded on load, a newer one is refused with a clear message, never half-read. One JSON file per Synapse (`{Name}-{ID}.synapse.json`), per Engram (`{Name}-{ID}.engram.json`), per NeuroNode (`{Name}-{ID}.neuronode.json`) and per
Vizlet (`{Name}-{ID}.vizlet.json`) (*since D45:* `.svsynapse`, `.svengram`, `.svneuronode`, `.svvizlet`) in the User Library folder (per-user data folder by default), renamed when the
item is renamed. Everything is loaded into memory once at start; a missing or malformed referenced file is logged and
reported, the rest loads. In the app (`crates/starvizion`): every edit marks the item dirty and a saver thread writes
it after a short debounce, atomically (temp file, then rename), never on the render thread. A failed write is
reported, never dropped.

Done when: tests for save/load round trip across the four kinds, rename renames the file, a missing referenced
Synapse is reported, a malformed node entry is skipped. In the app, a change survives a restart (checked with Render
and editor slice 3). New dependencies to approve: `serde_json`, `directories`, `tracing`. Depends on slice 1.

### 5. Engram shapes and Synapse slots: **done** 2026-12-11

*Added 2026-12-06 for D33.* Produces: an `Engram` with a shape kind (Points/Line, Formula, Text; Bitmap later), the
preset it came from, its formula source and its named settings; the look every shape has (fill on/off, outline
thickness, colour or a gradient of up to 5 stops, glow, opacity, shown, effects) and two anchors, the size anchor
and the rotation pivot (each an X and Y from −1 to 1; the pivot follows the size anchor until moved). An Engram can
be wired straight into a NeuroNode's Draw pin (D36).
It has no size, no position and no Bar. `Slots` holds X and Y, each with its Units (Fit or Pixels; called Normalised before D48), plus
Rotation, Colour, Glow, Opacity and Text, and the shape settings by name (one word with capitals, `OuterRadius`;
angles in degrees). The 15 shapes and the familiar-name presets, as data: each one's name, formula and settings with
their starting values (`vizlet-and-node-system.md`, Shape Presets). The app keeps building: the Selected Node panel and the window
drawing move to the new types, and presets are drawn natively in Rust while their settings still work as settings
(rounded corners, star points, polygon sides), through their formula otherwise (D36). The full Engram editor (preset
picker, settings, 9-dot anchor) is Render's. *Changed by D37 (2026-12-11):* no formula source yet (StarCalc 6
adds it), and only Ellipse, Rectangle and Text are drawn here; the other shapes are Render 12's.

Done when: tests for a round trip of an Engram with settings and both anchors, slots with units, a setting slot reaching
only the Engrams whose shape has that setting, and an Engram saved as `"format": 1` dropped and reported as a load
problem while the rest loads (D36).

### 6. Ids, names and version stamps: **moved** to [Refactor 2, 3 and 36](refactor.md)

*Added 2026-12-06 for D35.* Produces: on load, an item whose id another file already holds gets a fresh id (and the
graphs that named it keep the one they loaded first), reported as a load problem; a name check per kind that naming,
renaming, saving and import use, with new items numbered ("New Synapse 2"); and the `"starvizion"` version stamp
written beside `"format"` in every file.

*Changed by D45 (2026-12-14):* names are unique per kind in the Library only; a copy inside a Vizlet keeps its
name. Groups saved to the Library (`.svgroup`) count as a kind.

Done when: tests for two files with one id both loading, a taken name refused per kind but allowed across kinds,
numbering of new items, and the stamp written and read.

### 7. A Vizlet holds its own pieces: **replaced** by the database, [Refactor 3](refactor.md)

*Do not build ([D77](../DECISIONS.md#d77-everything-the-user-makes-is-in-one-database)).*

*Added 2026-12-14 (Alan, D45). Planned, not to build yet.* Produces: a Vizlet's Synapses, Engrams and NeuroNodes
stored inside its `.svvizlet`, so one file is a whole Vizlet to share; the User Library holds only what the user
saves to it (Synapses, Engrams, groups as `.svgroup`), whose file names can then drop the ID; Vizlets of the old
layout converted once. Depends on slice 6. Must come before using a Library item in a Vizlet (a copy, D44) is built.

Done when: tests for a round trip of a Vizlet with its pieces inside, two Vizlets each with their own "XY Position",
and a Library item copied into a Vizlet without changing the Library's file.

### 3. HoloFrames: **moved** to [Refactor 31](refactor.md), in 0.5 since D84

*Saved in the database, not as files, and without the window kind override ([D113](../DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them)).*

Produces: HoloFrame data and `{Name}-{ID}.svholoframe` files, membership by Vizlet id (a Vizlet in several),
mode assignment and window kind override as plain data. Not needed for 0.01.

### 4. Export and import: **moved** to [Refactor 36](refactor.md), in 0.5 since D84

*A device stays as a marked node, not as placeholder Signals ([D65](../DECISIONS.md#d65-another-device-a-missing-device-an-unplugged-device)).*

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
