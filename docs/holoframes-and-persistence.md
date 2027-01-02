# StarVizion — HoloFrames and Persistence

## HoloFrames

*Written anew 2026-12-31 after Krondor and Alan's discussion ([D113](DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them)), which also lists what is open and what is our reading. **Built so far** (Refactor slice 31a, 2026-12-31): making, filling, renaming, deleting and turning on and off, the HoloFrame Editor (31b, the same day), and HoloFrames in the Library, in files and out of a backup (31c, the same day), hiding and showing one by hand (31d, the same day), and the show/hide triggers (31e, the same day).*

A **HoloFrame** is a named group of Vizlets that are turned on and off, and shown and hidden, together. These words are used throughout, and never for each other:

| | Its window | In OBS and Desktop+ | What changes it |
|---|---|---|---|
| **OFF** | Does not exist | Lost, and not picked up again when it comes back | Only the user |
| **ON, shown** | Shows the Vizlet | The drawing | The HoloFrame's Hide button, or a show/hide trigger |
| **ON, hidden** | In the same place and size, but completely transparent, and the mouse goes through it | An empty panel, still captured | The HoloFrame's Show button, or a show/hide trigger |

**What it holds:** which Vizlets and plugins are in it, where their nodes are in its editor, and its show/hide trigger. The Vizlets stay on their own: a HoloFrame does not control their position, size, kind of window or anything else in them. Each remembers its own position.

**On and off:** the user starts a HoloFrame much as a Vizlet. That turns on every Vizlet that follows it, whatever each one's own settings say. Turning the HoloFrame off turns all of them OFF, not hidden, however they were turned on. One that is in another HoloFrame that is on stays on until the last of them is off.

- **Follow HoloFrame** is a switch of each Vizlet in a HoloFrame ([D125](DECISIONS.md#d125-a-vizlet-follows-its-holoframes-or-its-own-buttons)), on from when it is put in. While it is on, the Vizlet's own power and play cannot be used. Turned off, those work, and the HoloFrame neither turns the Vizlet on or off nor hides it, though it stays in the HoloFrame. A Vizlet in several HoloFrames follows all of them or none.
- A Vizlet put into a HoloFrame that is on goes on at once. Put into one that is off, it goes off, unless another that is on has it. One taken out of its last HoloFrame stays as it is, so that OBS does not lose its window.
- HoloFrames that were on when StarVizion closed are on at the next start. One set to start with StarVizion is on at every start, also if it was off ([D120](DECISIONS.md#d120-a-power-button-turns-on-and-off-and-play-means-start-with-starvizion)). The own start setting of a Vizlet counts only while it does not follow a HoloFrame.

**Shown and hidden:** while a HoloFrame is on, its **Hide** button hides its Vizlets, and **Show** shows them again. That is not saved: turned on, also after a restart, it is shown. A state from a plugin can hide its Vizlets and show them again too, for example hide them while the user is on the star map. One the user hid stays hidden until they click Show, whatever the state is. While a state hides it, Show is grey. How a Vizlet does that is its own affair: see [Showing and hiding](ui-layout.md#showing-and-hiding-never-closes-a-window). The HoloFrame only sets the state. Without a signal its Vizlets are shown **(ours)**.

**Several at once:** any number of HoloFrames can be on, and none depends on another. Each follows its own trigger.

**Event triggers are something else.** A raid or a Super Chat plays an animation once, set on the Synapses inside a Vizlet. A HoloFrame never touches those. What comes while the Vizlet is hidden plays unseen and unheard, and is not played again.

**A Vizlet in several HoloFrames** that it follows stays shown until all of them signal it to hide. While one says "show", it is shown. A HoloFrame without a trigger says "show" unless the user hides it, and one that is off has no say. If the Vizlet has a show/hide trigger of its own, that has to say "show" too.

**The HoloFrame Editor:** a HoloFrame has an editor of its own, similar to the Vizlet Editor. The only things in it are its Vizlets and the plugins that have a lasting state. That is where its trigger is set ([UI Layout](ui-layout.md#the-holoframe-editor)).

**In the Library:** a HoloFrame is there as Vizlets are ([UI Layout](ui-layout.md#library-view)). A saved one has its own copies of its Vizlets, so nothing done to the user's Vizlets changes it. Using it makes a new HoloFrame and new Vizlets each time. If one of its Vizlets cannot be read, it is not saved, and the message names that Vizlet.

**Deleting a Vizlet** that is in a HoloFrame gives a warning. If the user agrees, it is deleted from its HoloFrames and from StarVizion. One Undo brings back both.

**Deleting a HoloFrame** asks first and deletes only the group. Its Vizlets stay. One that is on is turned off first, which closes the windows of the Vizlets that follow it and no other that is on. Undo brings it back off, and each Vizlet follows it or not as before.

**Storage:** in [the database](#the-database-05), not in files.

**The state comes from a plugin,** as StarVizion knows no game (D7). Elite Intel and FrameShift Command will have it, and a small Elite Dangerous plugin will send only that, so that neither is needed for it. These plugins come soon after the refactoring and are not part of it. Until then YouTube's and Twitch's Connected is the only such state.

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
- **After 0.5:** export and import to files, without serial numbers, and automatic and manual backups. *In 0.5 since 2026-12-26 (Krondor and Alan, D84), and both are built (slices 36 and 37).*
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
- *D29:* the graph holds **every wire** as links between stable pin ids; each node's position, so the graph reopens exactly as it was left; the **layer order** as an ordered list of the Synapses and Engrams plugged into the Vizlet, first = top (NeuroNodes until 2026-12-30, [D109](DECISIONS.md#d109-no-neuronodes-drawings-go-straight-into-the-vizlet)); and its groups. A Synapse or an Engram is in a graph at most once: to use one twice, duplicate it (Alan, Model slice 1 question 2; Engrams included by Krondor, 2026-12-05: one Engram node still feeds any number of Synapses). Signal nodes are stored in the graph itself, and every node has an id within its graph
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

*Built 2026-12-30 (Refactor slice 36). The rules and who decided them are under [D78](DECISIONS.md#d78-after-05-export-import-and-backups). Until then this section said that devices become placeholder Signals and that a taken name asks to rename, overwrite or cancel. Both were replaced before anything was built ([D65](DECISIONS.md#d65-another-device-a-missing-device-an-unplugged-device), D78).*

### Exporting

**Export…** in the "···" menu of a card writes one file with everything in it, so it works on another PC: all nodes, wires, formulas and settings, and the sounds of its Audio Engrams.

| What | File |
|---|---|
| Vizlet | `.svvizlet` |
| Cortex | `.svcortex` |
| Synapse | `.svsynapse` |
| Engram | `.svengram` |
| Kinesis | `.svkinesis` |
| Glia | `.svglia` |
| HoloFrame | `.svholoframe` |

The file is a zip with a small database, like a backup. It says a device's name, model, VID, PID, numbers and Signal names. It does not say its serial number or USB port, whether the Vizlet is on, or what its card showed.

### Importing

**Import…** above the Vizlets, above the HoloFrames or in the Library, or drop files anywhere on the main window.

- What arrives is always new and separate. Nothing that is there changes, and importing a file twice gives two. A taken name gets a number.
- An imported Vizlet is switched off, and so is a HoloFrame. Everything else goes to the Library.
- A device whose model is not on this PC is marked as missing, and the user picks another one on its node.
- A file that is damaged, is something else or is from a newer StarVizion is refused, with why.
- **A file exported by StarVizion 1.0 can be imported in every later version** (Krondor, 2026-12-30).

### Exporting a HoloFrame

*Built 2026-12-31 (Refactor slice 31c, [D113](DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them)).* One file with the HoloFrame, where its nodes are in its editor, all its Vizlets and their sounds. Imported, the HoloFrame is among the HoloFrames and its Vizlets are among the Vizlets, all switched off. Their windows keep their arrangement and open as one at the top right. If one of its Vizlets cannot be read, it is not exported, and the message names that Vizlet.

### Putting back one HoloFrame

*Built 2026-12-31 (Refactor slice 31c).* A backup's page in Settings lists its HoloFrames. One put back arrives off. The Vizlets the user still has go into it as they are now, and only the missing ones come back from the backup. If the HoloFrame itself is still there, a second one with a number is made.

### Community Sharing

There is no built-in sharing or marketplace in v1. Export/import serves manual community sharing (forums, Discord, code-hosting sites). A community HoloFrame library is a possible future direction.
