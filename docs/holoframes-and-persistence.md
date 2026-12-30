# StarVizion — HoloFrames and Persistence

## HoloFrames

*HoloFrames come after 0.5 (slice 31), saved in the database and not as files. Alan wants to talk them through first; where their settings go is open.* *In 0.5 since 2026-12-26 (Krondor and Alan, D84).*

*(Named VizLoadout in earlier design generations — renamed for clarity; same underlying concept.)*

A **HoloFrame** is a named group of Vizlets that can be activated together as a set with a single action — the equivalent of switching a control loadout in a game, but for the player's visual overlay configuration.

**What it contains:** a list of Vizlet IDs. It records which Vizlets belong to the group and does not store those Vizlets' content — each Vizlet owns its own definition. A HoloFrame is a grouping mechanism only, not a container.

**Activating/deactivating:** activating a HoloFrame shows all member Vizlets in their saved screen positions. Deactivating it hides them all. Neither ever closes a member Vizlet's window — see [UI Layout — Hiding Never Closes a Window](ui-layout.md#hiding-never-closes-a-window). Individual Vizlets can be added to or removed from a HoloFrame at any time: by dragging a Vizlet card onto a HoloFrame card in the Library, with × on a member chip, or from the "Member of" list on the Vizlet Window panel. Because a HoloFrame only lists Vizlet IDs, one Vizlet can be in several HoloFrames ([UI Layout — Library View](ui-layout.md#library-view)).

**Multiple HoloFrames:** a user may have several — one for ship flight, one for on-foot, one for SRV. **Automatic HoloFrame switching, based on the same provider-detected game mode used for per-Vizlet Mode-Based Visibility, is a v1 requirement** — earlier drafts of this documentation called this a future direction; it's since been confirmed as needed for v1. Manual activation remains available regardless of whether a HoloFrame has a mode assignment.

### Mode-Based HoloFrame Switching

A HoloFrame can optionally be assigned to one or more game modes, using the same mode list as [per-Vizlet Mode-Based Visibility](ui-layout.md#mode-based-visibility) (Ship — Normal Flight, Ship — FSS Scanner, Ship — Detailed Surface Scanner, SRV, On Foot, Docked / Station, Supercruise). When the detected game mode changes, StarVizion automatically deactivates whichever mode-assigned HoloFrame no longer matches and activates whichever one now does. Motivation: the information relevant on foot is genuinely different from the information relevant in a ship, so switching the whole visible set together is worth doing automatically rather than leaving the player to manage each Vizlet's own visibility individually.

**Precedence over a member Vizlet's own individual mode setting:** while a Vizlet belongs to a mode-assigned HoloFrame, the HoloFrame's own mode assignment governs that Vizlet's visibility — the Vizlet's individual Mode-Based Visibility setting is not consulted while it's a member of one. A Vizlet not currently in any mode-assigned HoloFrame continues to use its own individual setting exactly as before. This keeps the mental model simple: the group's rule wins whenever one applies.

A HoloFrame with no mode assignment behaves exactly as it always has — manual activate/deactivate only, no automatic switching.

### Window Kind Override

A HoloFrame can optionally set which [kinds of window](vr-overlay.md#two-kinds-of-vizlet-window) its members show as — overlay, capture window, or both — for every member Vizlet uniformly (D18, 2026-11-27). This follows the same precedence pattern as Mode-Based HoloFrame Switching above: while a Vizlet belongs to a HoloFrame with a window kind override set, that override governs which windows the Vizlet shows, and its own individual setting is not consulted. A HoloFrame with no override leaves each member's own setting untouched. A typical use: one HoloFrame of capture windows for a VR session through Desktop+, another of overlays for flying on a monitor.

This is deliberately whole-group, not per-member — a HoloFrame is the grouping of Vizlets, so its settings apply to the group as a set. A player who wants some Vizlets in what they think of as one set to show differently than others splits that into two HoloFrames rather than expecting mixed behaviour inside one; the same answer already applies to visibility.

**Deleting a HoloFrame:** removes the grouping only, with confirmation. Since a HoloFrame never owns Vizlet content — it only references Vizlet IDs — deleting one never deletes the member Vizlets themselves; they remain in the Vizlet library, untouched, just no longer grouped under the deleted HoloFrame.

**Storage:** HoloFrames are stored as individual document files in a user-configurable folder, defaulting to StarVizion's per-user application data folder, named the same way Vizlets are — see the filename convention below.

## The Database (0.5)

*Alan, 2026-12-23, and Krondor, 2026-12-24 ([D77](DECISIONS.md#d77-everything-the-user-makes-is-in-one-database), [D78](DECISIONS.md#d78-after-05-export-import-and-backups)). Built in slice 3 of the
[refactor brief](build-plan/refactor.md#the-database) (2026-12-24), which describes the tables. The full text is in [the refactor plan](StarVizion-Refactor-Plan.md), sections 1.6a and 1.6b.*

- **One SQLite database** holds the Vizlets with all their parts, the Library, and the templates in a read-only section.
- **Every part belongs to one** Vizlet, Library item or template. Using or copying makes new parts, and deleting a node
  deletes it, unless it was saved to the Library.
- **Saving stays as it is:** no Save button, within half a second, never holding up the drawing. A change is saved whole
  or not at all.
- **The drawing runs from memory.** The database is read when a Vizlet is turned on or opened, and only those are loaded
  in full.
- **A new layout converts the database, after making a copy.** Nothing stored before the database is kept, and no
  importer is written.
- **A damaged database** is reported, left where it is, and never replaced without asking. Starting a new one renames
  the old one and keeps it.
- **Where it is:** `StarVizion/starvizion.db` in the per-user data folder (`~/.local/share` on Linux, `%APPDATA%` on
  Windows). The YouTube key (`youtube.json`), the settings (`settings.json`) and the window layout (`ui-layout.json`) are outside it, in `StarVizion` in
  the per-user config folder.
- **After 0.5:** export and import to files, without serial numbers, and automatic and manual backups. *In 0.5 since 2026-12-26 (Krondor and Alan, D84).*
- **Backups** (*Refactor slice 37a, 2026-12-29, [D78](DECISIONS.md#d78-after-05-export-import-and-backups)*): one on the first start of a day, and one whenever the user clicks **Back up now** in Settings.
  Each is one `.svb` file, a zip with the database and the sound files it uses, in `backups` next to the database. One thing in it can be put back, or everything (slice 37b), from the same place.

## Vizlet Persistence

> **Replaced for 0.5** by [the database](#the-database-05), in slice 3 of the [refactor brief](build-plan/refactor.md), 2026-12-24. What follows is how the app worked before, and the code for it is gone. That there is no unsaved state, that writes happen off the render thread, and that names are unique per kind in the Library only stand.

Every Vizlet is stored as its own document file. There is no unsaved state — edits are written immediately (with debouncing to avoid excessive disk writes). This file is the single source of truth for that Vizlet.

*2026-12-05 (Render and editor slice 4):* whether a Vizlet's window is switched on is not part of its file. It is kept in `shown-vizlets.json` in StarVizion's per-user config folder, beside `youtube.json`, so a Vizlet shared with someone else never arrives switched on. *2026-12-18 (D49):* except one set to open when StarVizion starts: that setting is in its file, and it opens at the receiver's next start. The user's names for devices and Signals are in one `{Name}-{VID}_{PID}_{serial}.svdevice` file per device, in `Devices` in the same folder (D45) (*2026-12-13, Render slice 13a*); a file that cannot be read is reported and never written over.

**Conceptual contents of a saved Vizlet:**
- **ID** — a stable identifier, generated once when the Vizlet is created and never changed afterward. This is what HoloFrames actually reference, what import conflict-detection keys off, and what every internal lookup uses — never the Name, and never the filename.
- Descriptive metadata: name, author, creation timestamp, version, tags
- Window properties: size, position, window kinds (overlay, capture window, capture background), always-on-top, click-through, locked, mode-based visibility
- Its graph ([UI Layout — Editor View](ui-layout.md#editor-view)): the Signal nodes it uses (each by device identity, VID/PID + serial + path, and Signal number), the Synapses it uses, the wires between them, and each node's position on the graph
- *D29:* the graph holds **every wire**, the Draw wire into each NeuroNode included, as links between stable pin ids; each node's position, so the graph reopens exactly as it was left; the **layer order** as an ordered list of NeuroNode ids, first = top; and its groups. A Synapse, Engram or NeuroNode is in a graph at most once: to use one twice, duplicate it (Alan, Model slice 1 question 2; Engrams included by Krondor, 2026-12-05: one Engram node still feeds any number of Synapses). Signal nodes are stored in the graph itself, and every node has an id within its graph
- The NeuroNodes it uses (each in its own file, referred to by ID). A NeuroNode file stores nothing about what feeds it. *Changed 2026-12-04 by [D26](DECISIONS.md#d26-engrams-what-is-drawn-is-its-own-node-synapses-change-it-a-neuronode-is-a-blank-pane):* a NeuroNode is a blank pane, so it no longer holds a primitive type, pin defaults or property expressions
- The Engrams it uses (each in its own file, `{Name}-{ID}.svengram`, referred to by ID): shape and base look; a Bitmap Engram also refers to its image in the resource folder
- The groups in its graph (name, members, collapsed or not); a group saved to the Library is its own file

Edits are saved as they happen, with no Save button ([D24](DECISIONS.md#d24-the-editor-library-and-graph-editor-autosave-no-menus)); Undo/Redo covers the session. Writes happen off the render thread. **One file per item** (*Alan, 2026-12-04*): every Synapse (`{Name}-{ID}.svsynapse`), Engram (`{Name}-{ID}.svengram`, added with D26), NeuroNode (`{Name}-{ID}.svneuronode`) and Vizlet (`{Name}-{ID}.svvizlet`) is its own file in the User Library, JSON inside (*extensions since Alan, 2026-12-14, [D45](DECISIONS.md#d45-our-own-file-extensions-one-file-per-device-names-unique-in-the-library-only)*; a group saved to the Library will be `.svgroup`), so each can be shared on its own. A Vizlet's file holds its window settings and its graph, and refers to the Synapses, Engrams and NeuroNodes it uses by ID, the same way a HoloFrame refers to Vizlets. *Planned (D45, Model slice 7):* a Vizlet holds its own pieces inside its file, and the Library only what the user saves to it. All files are loaded into memory once at start and written when something changes, so rendering never touches a file. A NeuroNode has no position or size of its own (it always fills the window), so a copy of it in a Vizlet of another size simply fills that one. *Alan, 2026-12-13 ([D44](DECISIONS.md#d44-nothing-is-shared-live-between-vizlets)):* an item is used by one Vizlet at most; using it in another makes a copy, and files that share one are separated at load.

**Format version and dates** ([D28](DECISIONS.md#d28-files-one-shared-format-version-dates-as-sortable-utc-timestamps)): every file carries the shared format version, so an old file is upgraded on load and a newer one is refused with a message. Dates (such as a Vizlet's created date) are UTC timestamps, year-month-day-hour-minute-second (ISO 8601).

**Filename convention:** `{Name}-{ID}.svvizlet` — a sanitized, filesystem-safe version of the Vizlet's current Name, followed by its ID (a GUID). The Name portion exists purely so the file is recognizable to a human browsing the folder directly; nothing in StarVizion depends on it staying fixed. **Renaming a Vizlet silently renames its file to match**, transparent to the user — this is safe precisely because every reference to the Vizlet (HoloFrame membership, import conflict checks) resolves through the ID embedded in the filename and stored inside the file, never through the filename string as a whole. HoloFrames use the same `{Name}-{ID}.svholoframe` pattern for the same reason.

Malformed node entries are logged and skipped on load; other nodes in the same Vizlet continue to load normally. A fully Static node with no input bindings — for example, a fixed background shape defined entirely by constant expressions — is a completely ordinary Vizlet entry; no separate "static node type" exists (see [Vizlets and the Node System](vizlet-and-node-system.md#node-system)).

**Storage location:** a user-configurable folder, defaulting to StarVizion's per-user application data folder.

**How the files are read and written** (*Krondor, 2026-12-05, Model slice 2*; built in `crates/model`, `files.rs` and `autosave.rs`):

- **One flat folder.** The User Library is a single folder, `StarVizion/User Library` in the per-user data folder (`~/.local/share` on Linux, `%APPDATA%` on Windows); the file extension tells the kinds apart. Other files in it are left alone. Changing the folder waits for Global Settings.
- **File names.** The name part replaces every character Windows or Linux refuses (`<>:"/\|?*` and control characters) with `_`, is cut to 64 characters, and is `Unnamed` when blank. Renaming moves the old file to the new name before writing, so a crash leaves one file, never two.
- **Atomic writes.** A file is written to `<file>.tmp` beside it, synced, then renamed over the old one: a crash leaves the old file or the new one, never half of one.
- **Two version stamps** (*Alan, 2026-12-06, [D35](DECISIONS.md#d35-build-picks-inputs-name-themselves-names-are-unique-files-carry-two-versions)*). Every file carries the StarVizion version that saved it (`"starvizion": "0.01"`) and its format version. *Not built yet; Model slice 2 writes the format only.*
- **Format version.** Files are written as format 2 (*Krondor, 2026-12-11, [D37](DECISIONS.md#d37-file-format-2-d33s-engram-shapes-and-synapse-slots)*: D33's Engram shapes and Synapse slots). Format 1 is upgraded on load: *Alan, 2026-12-07, [D36](DECISIONS.md#d36-engrams-into-neuronodes-native-presets-old-engram-files-dropped):* Engrams saved as format 1 (with a Bar type and a size) are dropped, not upgraded: each is reported as a load problem in the log and the rest loads. A format-1 Synapse loads without its Position, Size and Fill slots, each one that held a formula reported; NeuroNodes, Vizlets and the app's settings files read as they are. Until the first release, compatibility is not kept (D9). A file with no format version, or 0, is reported as malformed; a newer one is refused, naming both versions. An Engram whose settings are not exactly its shape's (one missing, extra or of another type), or whose anchor or gradient is out of range, is malformed.
- **What is reported, and the rest still loads:** a file that cannot be read (skipped); two files holding the same id (the one whose name sorts first is kept; *changed by Alan, 2026-12-06, [D35](DECISIONS.md#d35-build-picks-inputs-name-themselves-names-are-unique-files-carry-two-versions): the newcomer gets a fresh id instead, since a duplicate can only come from outside StarVizion*); a malformed graph node (skipped, **and every wire, layer entry and group membership that names it is dropped too**, each reported, so the rest of the graph can still be evaluated); a Synapse, Engram or NeuroNode a Vizlet uses that did not load (the node stays in the graph); a graph that cannot be ordered (a loop). On load, the next node id and next pin id move past every stored id, so a hand-edited file never makes a new node or pin reuse an id. A Synapse input stored without a variable (written before inputs had one, *2026-12-05, Render 10*) takes its label as its variable; a label that is not a valid StarCalc name shows as an error in the editor. The format stays 1, since such files still load. The app logs each problem; the Problems panel will list them. **A file that loaded only in part** (a node skipped, a wire, layer entry or group membership dropped, a format-1 slot dropped) is copied to `<file name>.bak` before StarVizion first overwrites it, so what was left out can be recovered by hand; an earlier backup is never overwritten (the next is `<file name>.2.bak`), and if the backup cannot be made the file is not overwritten either (*Alan, 2026-12-12, code-integrity review*).
- **Ids and names** (*Alan, 2026-12-06, [D35](DECISIONS.md#d35-build-picks-inputs-name-themselves-names-are-unique-files-carry-two-versions)*). Every saved item (Vizlet, Synapse, Engram, NeuroNode, template, group) has a generated UUID. **Names are unique per kind:** a Synapse, an Engram, a NeuroNode, a Vizlet and a Signal may share a name ("Throttle"), but two items of one kind in the Library never do. *Alan, 2026-12-14, [D45](DECISIONS.md#d45-our-own-file-extensions-one-file-per-device-names-unique-in-the-library-only):* this holds in the Library only; a copy inside a Vizlet keeps its name. Naming, renaming and saving refuse a taken name, and new items number themselves ("New Synapse 2"), as new Vizlets already do.
- **Autosave.** Each change hands the item to a saver thread, which writes everything changed **500 ms after the first unsaved change**, so a dragged slider is saved at most twice a second and never waits longer. What is unsaved is written when StarVizion closes. A failed write is logged, shown in the top bar ("Not saved", with the reason on hover), and kept: it is tried again with the next change. *Alan, 2026-12-18, [D51](DECISIONS.md#d51-a-delete-that-cannot-be-done-yet-is-owed-until-it-is):* a deleted item whose file cannot be removed is listed in `pending-deletes.json` in the User Library folder; it never loads again, its file is removed with the next save or at the next start, and the top bar shows "Not deleted" until it is.

**Corrupt or missing files:** if a Vizlet's file is missing or unreadable when a HoloFrame is activated, that specific Vizlet is skipped and logged; other Vizlets in the HoloFrame load normally, and the editor shows a warning badge on the affected entry.

## Export and Import

> **After 0.5**, now in 0.5 (D84, 2026-12-26) (slice 36, [D78](DECISIONS.md#d78-after-05-export-import-and-backups)), and changed: a device arrives as a node marked as missing, not as placeholder Signals ([D65](DECISIONS.md#d65-another-device-a-missing-device-an-unplugged-device)). A name that is taken gets a number. The serial number is left out.

### Exporting a Vizlet

Any Vizlet can be exported from the Vizlet library as a standalone file. The export includes all node definitions, input bindings, expressions, static properties, metadata, and a copy of every Synapse the Vizlet uses, so it works on another PC. It does not include device-specific identifiers that would only make sense on the exporter's machine — device Signals become placeholder Signals, which the importer maps to their own hardware.

### Exporting a HoloFrame

A HoloFrame export is a single archive containing a manifest listing the included Vizlets, all referenced Vizlet files, and any custom image assets referenced by Bitmap nodes (embedded). The export archive format is distinct from the plain document format StarVizion uses to store a HoloFrame locally.

### Importing

Import is initiated via a file picker or drag-and-drop onto the Vizlet library.

- The file is validated against the expected structure; invalid files are rejected with a clear error.
- Name conflicts prompt the user: rename, overwrite, or cancel.
- Imported Vizlets are not automatically activated — the user must activate them manually.

**Binding remapping on import:** import always succeeds even if the importing machine does not have the hardware referenced by the Vizlet's input bindings. An export replaces every device Signal with a **placeholder Signal** (type and a hint label, no device identity), and on import each placeholder is listed in Problems. The Vizlet loads and renders — Static-mode nodes work fully; anything fed by a placeholder rests at its pin defaults. The user drops one of their own Signals onto each placeholder in the graph (or feeds it from the Signal Simulator to try it first). There is no automatic remapping. See [Placeholder Signals](signals-and-synapses.md#placeholder-signals) (*Alan, 2026-12-04*).

### Community Sharing

There is no built-in sharing or marketplace in v1. Export/import serves manual community sharing (forums, Discord, code-hosting sites). A community HoloFrame library is a possible future direction.
