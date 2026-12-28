# Render and editor

## Goal

`crates/starvizion` is the app: an eframe (egui on wgpu) main window with the Library and Editor views, the Signals
panel, the egui-snarl node graph, the right panel, autosave and Undo/Redo. It runs change-driven evaluation from
Signals through Synapses to NeuroNodes. `crates/render` draws a Vizlet's layers from plain, already-evaluated values
into its own window. Every Vizlet has its own frameless, transparent window from the moment it is created, redrawn
only when something it shows changed.

## Sources

- `docs/ui-layout.md`: all of it (Two Views, Top Bar, Library View, Editor View, Right Panel, Vizlet Window Panel,
  Bottom Bar, Live Vizlet Context Menu, Expression Editing Design).
- `docs/vr-overlay.md`: Two Kinds of Vizlet Window, Rendering Pipeline, Open.
- `docs/signals-and-synapses.md`: When things run, Failures, Performance.
- `docs/vizlet-and-node-system.md`: The Vizlet, NeuroNode Modes, Primitives, Device Disconnect Behaviour, Redraw and
  Performance.
- `docs/DECISIONS.md`: D16, D18, D19, D21 (egui/eframe, wgpu, egui-snarl, redraw on change), D22, D24.
- Mockups: the four in `docs/mockups/device-nodes` (D58). `StarVizion_Mockup_v2_Graph.html` is what the slices below were
  built from.

## Built

*Refactor slice 3 (2026-12-24) removed the files of the User Library and everything that read them (`files.rs`,
`user_library.rs`, `.svdevice` and `shown-vizlets.json`). Rows here that name them describe how it was; what replaced
them is in the Built table of [refactor.md](refactor.md#built).*

| Path | What it is | Slice |
|---|---|---|
| `crates/starvizion/src/main.rs` | Starts logging (`tracing-subscriber`, to stderr), builds the winit event loop and runs eframe inside it with `eframe::create_native` (D47), the main window on wgpu on Linux and OpenGL (glow) on Windows (D32); no console window in Windows release builds | 1, 4, D47 |
| `crates/starvizion/src/own_window.rs` | `Host`: the winit application, eframe for the main window and the Vizlet windows between its events; `OwnWindow`: a Vizlet's winit window with its own OpenGL context and egui context, drawn on StarVizion's timer (at most 120 frames a second, nothing when idle), never waiting for `WM_PAINT`; the only `unsafe` in the app (OpenGL setup) | D47 |
| `crates/starvizion/src/app.rs` | `StarVizionApp`: starts input (repaint on each batch); in `logic` drains input and YouTube chat, carries out what was done in Vizlet windows (Edit, Lock, Close, moved) and updates them; top bar, bottom bar, the drawer, the current view; fills each part of the Editor; hands every edited item to autosave | 1, 2, 9, 3, 10, 4 |
| `crates/starvizion/src/shell.rs` | `Shell`, `View`, `RightTab`, `Drawer`: what the main window shows and which side panes are folded, as tested plain data; saved with the layout | 1, D46, Refactor 26 |
| `crates/starvizion/src/ui_layout.rs` | `Layout`, `LayoutFile`: the main window's place and size, panel sizes, view, the tabs' dock layout and where each graph's view was left, in `ui-layout.json`, saved when something moves | D46, Refactor 26 |
| `crates/starvizion/src/library_view.rs` | The start screen's three columns, the Vizlets as cards (`LibraryView`, `LibraryAction`) | 1, 3, 4, Refactor 27 |
| `crates/starvizion/src/editor_view.rs` | The Editor's layout: the left pane, which goes with the tab, the centre, and the right pane with its two tabs; both fold to a strip. One closure fills each `EditorPart`, the right pane before the centre | 1, 9, 3, 10, Refactor 26 |
| `crates/starvizion/src/graph_editor/node_resize.rs` | Every node resized by dragging its edges and corners, as a window is (D82; only a Synapse until Refactor 9a): grips 5 points inside the frame (12 at corners), the size kept in the graph and saved with it, a left or top edge moving the node's corner. Its title bar and rows share one width (`Viewer::node_width`), a Synapse's never narrower than 180 or the title (the Outputs side went in Refactor 5); names and chips are cut short with "…" | Alan's priorities, 2026-12-18 |
| `crates/starvizion/src/graph_editor/window_controls.rs` | The Vizlet node's window controls. Drawn with its first slot, so they stay just under the title: switches (Always on top, Click-through, Locked, Open when StarVizion starts, D49, and since Refactor 26c Show outline, D90), round buttons dark while on, the tooltip naming each and saying on or off, then X and Y. Drawn with its last slot (the socket), so they stay at the bottom: W and H, each beside its output piece (`VizletWidth`, `VizletHeight`, D50). Number boxes are kept on Enter or a click away, Escape or a size not above zero putting them back. They change the same `WindowSettings` as the Vizlet Window tab, saved with the Vizlet (`Edits::window_changed`) | Alan's priorities, 2026-12-18 |
| `crates/starvizion/src/graph_view.rs` | `GraphNode`, `Source`, `Kind` (the title's kind tag), `PinRole`, `Nib`, `Socket`, `Piece`, `NameOf` (what a piece's name renames): a Vizlet's graph as egui-snarl shows it, every pin a named piece, slot or socket; `sync` (model → snarl, keeping snarl ids), `read_positions`, `piece`, `drop_edit` (plug, add a pin, place a layer or refuse), `unwire`, `place_layer`, `remove_layer` | 3, 13c, 13d |
| `crates/starvizion/src/pieces.rs` | `show_field`: the piece with its name being typed (13d); `show_within`: a pin's name box as the piece, its nib sticking out on the right or its hole cut into the left, by `Nib` and `PinState`, the box dragged to take or pull off the piece; `PieceLook` (egui-snarl's `SnarlPin`), the wire's anchor at the nib's tip or in the hole; the dashed socket; `paint_dragged` | 13c, 13d |
| `crates/starvizion/src/graph_editor.rs` | `GraphEditor`: document tabs in an egui_dock area, split or floating, the graph last clicked in focus (D46), "+ New Vizlet" reported by `take_new_vizlet_asked` (before Refactor 26c by `take_created`), the toolbar (+ Engram, + Synapse, + NeuroNode, in that order since 2026-12-18), the snarl viewer (pieces, kind tags, badges, summaries), names typed in place (`Naming`: a new node's title, a piece's name after a click) and `rename` (13d), pieces and Signals dropped on slots and sockets (`add_pin`), pulled off by their name, × on a slot, click selection, Delete; `selected_node` (the Selected Node tab, returning `PanelEdits`), a removed pin's wires taken off in its own Vizlet (D44); `vizlet_changed` keeps an open document in step with a change made outside the editor, such as dragging its window | 3, 10, 4, 13d |
| `crates/starvizion/src/node_panel.rs` | The Selected Node tab for a Signal, Synapse, Engram, NeuroNode or the Vizlet node; `removed_ports`, `fields_reaching`, `properties_taken`, `fed_by`, `feeding` as plain data; the drop shadow's controls. An Engram's shape and look rows, with the font picker, are in `engram_rows.rs` (Refactor 4) | 10, Model 5, D55 |
| `crates/starvizion/src/synapse_check.rs` | `build`: a Synapse compiled to run, with a `SynapseCheck` of each input's name and default, local and slot; `EngramField`, what slots read and drive; `CheckCache`, `formula_name` and `suggest_name` (one word with capitals), `starcalc_type` | 10, Model 5, 5a, 13b |
| `crates/starvizion/src/pin_names.rs` | `sync`: each wired input named after its source (`vizlet_output_name`: `VizletWidth`, `VizletHeight`), clashes given the device ID in front, the formulas following; `rename_in_formulas`; `piece_name`, a Signal piece's name | 13b, 13c |
| `crates/starvizion/src/signal_table.rs` | `SignalTable`, `DeviceEntry`: devices in tab order with live values; a replugged device takes back its missing tab; a Signal's value by identity (`tab_of`, `value`) | 2, 9 |
| `crates/starvizion/src/signals_panel.rs` | *Replaced by `input_sources.rs` in Refactor 3a.* The Signals panel: device tabs then the YouTube tab, header with the device's name, search, axis bars and button states; device rows are drag sources carrying `DraggedSignal` (a device Signal or a data source field, D53), renamed with a double-click | 2, D31, 13a, D53 |
| `crates/starvizion/src/device_names.rs` | `DeviceNames`: the user's names for devices and Signals by device identity, one `.svdevice` file per device in `Devices` (D45); `signal_title`, a Signal node's title | 13a |
| `crates/starvizion/src/youtube_chat.rs`, `youtube_tab.rs` | `YouTubeChat` (settings in `youtube.json`, the connection, the fields on its own clock, the Try examples it cycles through, the typed `TestEvent`) and the Signals panel's YouTube tab, whose field rows are drag sources (`DraggedSignal::Source`). *Refactor 13b, 2026-12-26: `youtube_tab.rs` and `TestEvent` are replaced by `plugin_connection.rs`, built from the plugin's description* | D31, D53 |
| `crates/starvizion/src/sources.rs` | `SourceFeeds`: what a data source field reads now (a `showing` for its node's seconds) and whether it is still changing with time, so the runtime keeps evaluating it | D53 |
| `crates/starvizion/src/settings_file.rs` | The app's own settings files in the per-user config folder: format version first, written atomically, owner-only; `LatestSave`, which writes off the render thread and always ends with the latest value | D31, 4 |
| `crates/starvizion/src/vizlet_windows.rs` | `VizletWindows`: which Vizlets are shown (`shown-vizlets.json`, and at start those set to open when StarVizion starts, D49), the window each should have (title, size, position, always on top, click-through) handed to `own_window.rs` (D47), each window's frames-per-second readout, redrawn only when its `Picture` or lock changed; left-drag unless locked, right-click Edit / Lock / Close, moves reported back as `WindowAction`s; a saved position the window did not report itself was typed in, and moves it (`OpenWindow::follow`) | 4 |
| `crates/starvizion/src/vizlet_picture.rs` | `DrawnEngram` (an Engram as its Synapses left it, with X, Y and rotation); `picture`: those Engrams as layers, the size anchor stopped at the window's edge and turned around the pivot; every shape's settings read into a `Form` (counts rounded, at most 100), placed by its size anchor on its box; the Glia's gradient mixed into its colours (Refactor 17b); a Text's `TextFont`, the drop shadow, the layers with a Kinesis's effects (`Playing`, since Refactor 11); the capture background | 4, Model 5, 12, 5a, D55 |
| `crates/starvizion/src/fonts.rs` | `SystemFonts`: the installed font families, looked for on a thread at start (`fontdb`), faces read on first use; `face`: the face a Text's font is drawn in, in a window's egui context, added to it the first time | D55 |
| `crates/starvizion/src/effects.rs` | `Player`: how far each drawing with a Kinesis's effects has arrived each frame, starting again for other words and carrying on for added ones. Was `typewriter.rs` (`TypeWriters`) until Refactor slice 11 | D55, Refactor 11 |
| `crates/starvizion/src/runtime.rs` | `Runtime`: each shown Vizlet's graph as steps in evaluation order, run only where a change reaches or something ticks; its `Picture`; the `Problem`s in it. A wire from the Vizlet node reads its window's width or height (`InputSource::Number`, D50) | 5a |
| `crates/starvizion/src/synapse_step.rs` | `Step`: one Synapse node running: its inputs, the Engrams coming in, its slots' values written to the Engrams going out, its errors | 5a |
| `crates/starvizion/src/per_second.rs` | `PerSecond`: the bottom bar's evaluations and redraws per second | 5a |
| `crates/starvizion/src/window_panel.rs` | The Vizlet Window tab: name, tags and ID; size and position; always on top, click-through, locked, open at start; Capture window and its background; the window's frames per second and ms per frame | 5a, D47, Refactor 26 |
| `crates/starvizion/src/output_log.rs` | `OutputLog` and its `tracing` layer: the last 1000 log lines for the Output Log drawer | 2 |
| `.run/*.run.xml` | Shared RustRover run configurations: Run starvizion, Test StarVizion, Signals example | 1 |
| `crates/render/Cargo.toml`, `src/lib.rs` | Crate doc and re-exports; depends on `eframe` for egui's types (a documented choice) | scaffold, 9 |
| `crates/render/src/layer.rs` | `Layer` (primitive, `Paint`, opacity, `Turn`: an angle around a pivot, `Shadow`), `Primitive` (Ellipse, Rectangle, Text with its `TextFont` and type-writer `shown` count, Figure), `Outline` (its thickness and paint, over the fill; Refactor 4), `Paint` (solid or gradient), `Face` (the egui family a font is drawn in, bold and italic faked where it has no face); `paint` draws any layer, its shadow first (a Text in the face `face_of` gives, its letters in a gradient too since Refactor 17b; a gradient by tessellating in white and recolouring) | 9, 4, Model 5, 12, D55 |
| `crates/render/src/form.rs` | `Form`: the 13 shapes beyond Ellipse, Rectangle and Text from their settings; `figure` (what it draws, moved to an origin) and `bounds` (the box its anchors sit on); `Form::Outline`, the area of a closed Custom formula | 12, Refactor 22b |
| `crates/render/src/figure.rs` | `Figure` (areas, a closed Path's inside, strokes), `Caps`, `Dashes`; areas cut into triangles by ear clipping with a feathered rim; dashes and end caps | 12 |
| `crates/render/src/gradient.rs` | `Gradient`, `GradientStop`, `Spread` (at an angle, or radial); a mesh or the letters of a Text recoloured, each triangle cut at the stops so every stop is exact, for radial first into wedges | 12, Refactor 17b |

## Open questions

- **Where the runtime lives.** Change-driven evaluation (slice 5) starts in `crates/starvizion`; whether it moves to
  its own crate is settled when a second user of it appears.
- **egui viewports as Vizlet windows** (transparent, frameless, always on top, click-through, captured by Desktop+
  and OBS): transparency on Windows settled by D32 (OpenGL there); click-through and covered windows still to be
  checked (possible since slice 5a), findings in `vr-overlay.md`.

## Slices

Hand-off notes, newest first:

- 2026-12-24 (Refactor slice 1, docs only). The [refactor brief](refactor.md) takes over from this one until 0.5. Of the
  slices below: 13e gets no separate check (slice 5 replaces it), 13f is split over slices 5, 7 and 26a with the output
  flyouts dropped, 5b becomes 3b, 6 becomes 27 and 28, 7 becomes 33, 11's Vizlet Window goes to 26, and 8 comes after
  0.5. No slice here is next.

- 2026-12-21 (Krondor's request, not a slice): a Text has a box, its lines aligned and wrapped inside it
  ([D57](../DECISIONS.md#d57-a-text-has-a-box-the-window-or-its-wrapwidth-its-lines-aligned-and-wrapped-inside-it-a-setting-a-shape-gains-loads-with-its-default)). `vizlet_picture::text_box` gives the box's edges (the new `WrapWidth` setting or
  the window, placed by the size anchor, stopped at the window); `drawn_layer` sets the Text's anchor to the box's
  left edge, middle or right edge by its alignment, and `Primitive::Text`'s new `wrap` (egui's
  `LayoutJob::wrap.max_width`) to the box's width. Engram files missing a setting the shape has gained load with its
  default (`model/src/engram.rs`, `TryFrom<StoredEngram>`). The Synapse's formula fields were 40 px wide in their
  grid (a grid cell caps a field's width at last frame's column); each now has a minimum width
  (`node_panel::formula_field`).

- 2026-12-21 (Krondor's request, not a slice): a basic chat box ([D56](../DECISIONS.md#d56-a-chat-history-field-texts-of-several-lines-and-events-that-last-up-to-ten-minutes)).
  - `chat.history` is kept by `ChatFeed` as one text of the latest 50 lines (`feed.rs`, `History`), so a node's
    line count is a slice of it, with nothing built per frame. The node's count is `SourceSignal::history_lines`,
    set in the Selected Node panel (`node_panel::SourceEdit`).
  - A Text of several lines: `render::paint` sets each line by the horizontal alignment (egui's `LayoutJob::halign`,
    which lays centred lines around x = 0, so the galley's own corner is taken off), and the Text's `TextGrowth` is
    the vertical part of its `Align2` (`vizlet_picture::text_alignment`).
  - The type-writer's carry-on also takes whole lines off the front of the old words (`typewriter::carried_over`).
  - `showing` and `age` go to ten minutes; `showing_seconds` is now a `NonZeroU16` (the file stores a number, so old
    files load).
  - To check (Krondor, Linux): Try chat lines fill a chat box growing up; its type-writer types only the new line;
    a Super Chat shown above it for a few minutes with `superchat.showing` set to 180 s.

- 2026-12-21 (Krondor's request, not a slice): a Text Engram is drawn in its font, bold and italic, with a drop
  shadow and the type-writer ([D55](../DECISIONS.md#d55-a-text-engram-is-drawn-in-an-installed-font-with-bold-italic-a-drop-shadow-and-a-type-writer)).
  - New dependency `fontdb` (approved by Krondor): the installed fonts, found once on a "fonts" thread at start
    (`fonts.rs`). Each Vizlet window's egui context gets a face the first time it draws it (`fonts::face`), and draws
    that Text in the bundled font for that one frame. `render::paint` now takes a `face_of` function, as only the
    window knows its fonts.
  - The type-writer is `typewriter.rs`, run by the runtime every frame after the picture: it sets each Text's
    `shown` count, and `Runtime::ticks` stays true while a Text is typing. The hidden characters are laid out
    see-through, so the text never moves. *(Since Refactor slice 11 it is `effects.rs`, and a Text has `Letters`
    in place of the `shown` count.)*
  - Found: glow, edge fade and edge line are still not drawn. A faked bold is two copies, so at partial opacity
    their overlap is a little denser. Reading a large font file (a CJK collection) happens on the window's frame
    the first time, once.
  - To check (Krondor, Linux, and Alan, Windows): the font list shows the installed fonts; a Text in an installed
    font, bold and italic, with a shadow, in a Vizlet window and in OBS; the type-writer on a Try chat line.

- 2026-12-18 (code-integrity review of 43f3d10, not a slice). **Fixed now** (Alan's picks, items 1 and 11):
  - A Vizlet deleted for good never comes back
    ([D51](../DECISIONS.md#d51-a-delete-that-cannot-be-done-yet-is-owed-until-it-is)). A file that cannot be
    removed is listed in `pending-deletes.json` in the User Library folder (`model/src/files/pending_deletes.rs`):
    the item does not load at the next start, its file is removed again with every save and when the saver starts,
    and the top bar shows "Not deleted" until it is gone. A change to a deleted item still on its way is never
    written.
  - CI's MSRV check runs on Windows as well as Linux.
  - **Left for the next slice:** the reserved `NodeId::VIZLET` id is not guarded at load or in `add_node` (item 2),
    and the graph view is rebuilt every frame (item 10). The review's other items are still open.

- 2026-12-17, slice 13d built (to be checked by Alan).
  - Decided (Alan, 2026-12-17, answering `docs/decisions/Questions-for-Alan-13d.md`): the Synapse node of Mockup E, recorded in
    [D48](../DECISIONS.md#d48-the-synapse-node-engram-properties-box-outputs-box-fit-and-pixels) and `docs/decisions/Synapse-Answers-2026-12-17.md`; 13d, 13e and 13f all come before 5b. The old 13d's "drag a pin
    onto a slot box" is dropped. Notes added to `ui-layout.md` and `signals-and-synapses.md`. Mockup E is in
    `docs/mockups/StarVizion_Graph_Editor.html` (was Mockup E, then Synapse-Mockup.html). Undo (slice 7) is not in these slices; proposed after 5b (question 4).
  - Built that way: kind tags (`graph_view::Kind`) replace the PLAIN, MOTOR and SENSORY badges; a NeuroNode keeps
    LIVE or STATIC after its tag (question 1 of the new ones). Each pin carries `name_of`, what clicking its name
    renames; a filled slot's is the plugged piece's. The click opens `pieces::show_field` in place of the name; a
    drag still takes or pulls off the piece. A new node from the toolbar opens its title (`Document::name_new_node`).
    Typed names come back as `Edits::renamed` and `graph_editor::rename` gives them to the Signal's `.svdevice`
    (blank: back to `Axis1`), the item, the output (as a StarCalc name) or an unwired input (`node_panel::rename_input`,
    formulas following). Pieces now have stable ids per Vizlet, so the tests click them.
    `GraphEditor::show` takes the device names mutably.
  - Not done, waiting for Alan (`docs/decisions/Questions-for-Alan-13d.md`, "New questions"): the NeuroNode's tag, a name the
    Library already has (allowed today, as in the panel), renaming a title after creation (only in the panel and on
    the piece today).
  - To check (Alan): + Synapse, + Engram, + NeuroNode open their titles with the name selected, Escape keeps it; click
    a Signal's piece and rename it, and the Signals panel shows the name; click an Engram, a Synapse's drawing, a
    NeuroNode's layer and an output; a drag still pulls a piece off; the kind tags; "drop a NeuroNode here".

- 2026-12-16, slice 13c built (look to be checked by Alan).
  - Decided (Alan, 2026-12-16, answering the D43 questions again): the Engram socket and a NeuroNode's slot take an
    Engram or a Synapse; a Synapse's value output dropped on a Synapse makes a named input; one "+ Synapse" button,
    plain until an Engram makes it Motor or a Signal Sensory. Recorded in D43, `ui-layout.md` and
    `signals-and-synapses.md`. Settled while building, in D43: the Layer nib is a gold double bump; an Engram,
    drawing or layer piece shows its item's name; a piece is pulled off by dragging its name.
  - Built that way: `Graph::plug` (model) replaces what a slot holds and puts it back if the new piece is refused;
    `Graph::output_type` is public for it. `SynapseKind::Plain` in `analysis.rs`: Motor when a wire comes from an
    Engram or a Synapse's drawing. Sockets are snarl input pins with `PinRole::Socket`; a dropped piece goes through
    `graph_view::drop_edit`, whether it came as a wire from a nib, by its name (`DraggedPiece`, our own egui
    drag-and-drop, sensing click and drag so 13d's click-to-rename still fits) or from the Signals panel. A new
    input is named with `suggest_name`, then `pin_names::sync` names it after its source as before. Nibs are drawn
    from convex parts, since egui fills only convex shapes, and stroked along the whole outline.
  - Not done: refusal messages still name a Signal by number; "New Synapse", like "New Engram" and "New NeuroNode",
    is not numbered yet (D35 Pick 8 wants "New Synapse 2"; the Library has no list of Synapses to number from).
    The old `wire_edit`, `PinKind` and `GraphPinLook` are gone.
  - Changed after Alan's first look (2026-12-16): the name box is the piece, the nib sticking out of its right edge
    and the hole cut into its left edge, no separate pin shape; wires attach at the nib's tip and in the hole
    (`PieceLook::pin_rect` around that point); dark fills with white names (a test keeps the contrast at 7:1 or
    more); empty slots and sockets keep their hole's outline. Necks narrowed a little.
  - To check (Alan): the look (nibs, colours, sockets); build the two-axis dot by dropping pieces only: + Synapse,
    + Engram, + NeuroNode, the Engram on "drop an Engram or Synapse here", two axes from the Signals panel on
    "drop a Signal or value here", X and Y typed, the Synapse's drawing on the NeuroNode, its layer on the Vizlet
    node; pull an axis off and drop another; × a slot.

- 2026-12-14, slice 13b built (checks pending).
  - Decided (Alan, all A): characters StarCalc cannot read are dropped and a leading digit gets `_`; a wired input's
    name is read-only until 13d; output names are StarCalc names; a name a local has gets `_2`; no conversion code.
  - Built that way: `starcalc::rename_names` renames whole names in source text without the lexer, so a formula with
    an error is still renamed; never `engram.<name>`, quoted text, numbers or colours; all renames at once.
    `pin_names::sync` runs each frame in `App::logic` on the shown and open Vizlets, like `save_serials`; it changes
    nothing when names are right. Names typed in the panel (`committed_name`) take effect on Enter or a click away,
    not per keystroke, so formulas are never renamed through half-typed names. StarCalc's own words are lower case and
    names from sources start with a capital, so they cannot clash; `is_allowed` still guards.
  - Fixed (Alan's bug): adding a local let the Selected Node panel grow until it covered the graph. The row guessed
    the × button's width and came out a few pixels wider than the panel; a resizable panel widens to fit what it holds,
    so it grew every frame. The × is now laid out first from the right, and a test runs the Editor layout for 20 frames.
  - Not done: refusal messages still name a Signal by number; a new Synapse still starts with `In1` (13c makes it
    empty).
  - To check (Alan): rename the axis that drives X in the Signals panel; the dot keeps moving and the X formula shows
    the new name.

- 2026-12-16 (code-integrity review of d3656a0, not a slice). **Fixed now** (Alan: all of the review's items 1 to 15):
  - `own_window.rs`: on Linux a transparent OpenGL configuration is preferred, not required, so a system without one
    opens the Vizlet window opaque, with a warning, instead of panicking. Windows still asks WGL for one in its query
    (it lists at most 256 formats). A failure to turn vsync off is logged. A failed frame is logged once until one
    draws again; a window that loses its OpenGL context, or cannot open, is closed and logged once, and tried again
    when switched off and on. The frame pacing is `draw_time`, with tests. The `unsafe` calls are all in `create_gl`
    (`#[expect(unsafe_code)]` on it alone); `main.rs` keeps `deny(unsafe_code)`.
  - A name already taken gets `_2` everywhere (D43), also when typed or suggested: `Axis1_2`, not `Axis12`
    (`synapse_check::numbered_name`).
  - `app.rs`: input names are synced only after the library, the device names, the connected devices or the loaded
    Vizlets changed (`PinNameSources`). The layout's cheap fields are compared every frame, the tabs only after a
    click or a drag ends or code opened a tab (`ui_layout::Placement`, `GraphEditor::take_dock_touched`).
  - The main window is moved onto the primary monitor when it opens with less than 100 × 100 pixels on any
    (`ui_layout::onto_a_screen`, monitors from `Host::resumed`).
  - Also: the dead close check in `vizlet_windows::draw`, `rename.rs` using the lexer's name rules,
    `pin_names::renamed` and `GraphEditor::show` split, an enum for the tab-rename field, and the stale doc names.
  - Not done: the review's earlier and older items (one `SAFETY` per arm in `sdl.rs`, older long functions, the
    Problems list built every pass, serials saved twice, the `youtube` build script, unused dependencies,
    `provider-api`'s `forbid(unsafe_code)`, "scaffold" in the README).
  - To check (Alan): on Windows, a Vizlet window is still transparent; unplug a second monitor with StarVizion on it,
    restart, and the main window opens on the primary one.

- 2026-12-14 (code-integrity review of 465cc6f, not a slice). **Fixed now** (Alan's picks 1 to 7):
  - `device_names.rs`: a device's old file is renamed to its new name, then written, so changing only the case of a
    name no longer deletes the file on Windows; free file names are compared ignoring case. A failed write keeps the
    old file, and the save is tried again 5 s later. A save trims a copy, so a name being typed keeps its spaces.
  - `hid_serial.rs`: a device missing from SDL's HID list is looked up once more, then logged as a warning.
  - `app.rs`: only egui's first pass ticks the clock, so a repeated pass cannot hide a `rising()`.
  - `settings_file.rs`: `LatestSave` replaces `save_in_background`, so two quick saves of the shown Vizlets or the
    YouTube settings no longer race.
  - Tests added for each, and for an Engram switched off and a loop in a hand-edited graph.
  - Not done (Alan): a Problems warning for old-style files. Only Alan and Krondor have used StarVizion, so no
    compatibility handling of any kind is needed before the first release.
  - **Left for slices 13b to 13d:** the review's items 8 to 16 (one `SAFETY` per `unsafe` arm in `sdl.rs`, `WHY`s
    on long functions, stale names in the docs and `.claude/skills-context`, the Problems list built every pass,
    serials saved twice for a Vizlet shown and open, the `youtube` build script's `unsafe`, two unused dependencies,
    `provider-api`'s `forbid(unsafe_code)`, the README and `Cargo.toml` comments).

- 2026-12-14 (not a slice): device names moved from `device-names.json` to one
  `{Name}-{VID}_{PID}_{serial}.svdevice` file per device in `StarVizion/Devices`
  ([D45](../DECISIONS.md#d45-our-own-file-extensions-one-file-per-device-names-unique-in-the-library-only)), and
  the Library files to `.svvizlet` and the like. `DeviceNames::plan_save` names each file and works out what to
  remove; `Save::run` writes before it removes. Alan's files were backed up to `StarVizion-backup-2026-12-14` in
  `%APPDATA%` and renamed by hand. Checks still pending for 13a and 5a.

- 2026-12-13, slice 13a built. *Checked by Alan, 2026-12-14: all four checks pass.*
  - Decided (Alan): nothing is shared live between Vizlets
    ([D44](../DECISIONS.md#d44-nothing-is-shared-live-between-vizlets)), so a pin follows its own source; renaming a
    filled slot renames the piece plugged in (13b, 13d). The defaults for clashes, hats and "loaded" are in D43.
  - Built that way: names are looked up live by device, never stored in a Vizlet. For 13b, `DeviceNames::signal_name`
    is the source's name. `Library::separate_vizlets` runs once at start, before any window opens.
  - Found: egui's `dnd_drag_source` makes every press a drag, so nothing in it can be clicked. `signals_panel.rs`
    senses both and waits for the pointer to move; the pieces of 13c and 13d need the same.
  - A Vizlet saved with serials does not find its stick in a build from before this slice.
  - Not done: the model's refusal messages still name a Signal by number ("Axis 3 (3344:83f4)").

- 2026-12-12 (design only, not a slice): Alan's puzzle-piece connections ([D43](../DECISIONS.md#d43-graph-connections-are-puzzle-pieces-a-pins-name-is-its-formula-name))
  are planned as slices 13a to 13d, after 5a and before 5b. Alan answered the open questions on 2026-12-13, which
  added 13a (serials and device names) and moved the others down one letter. Found
  in egui-snarl 0.13: a `SnarlPin` gives its own grab area (`pin_rect`) and draws itself, so tabs, dents and sockets
  need no fork and no new dependency. Checked on Windows with both VIRPIL sticks: `SDL_GetJoystickSerial` is null,
  `SDL_hid_enumerate` gives 080E2000 (83F4) and 080E2100 (03F5), with paths equal to the joysticks' but for case. It
  took 79 ms, so it runs on the input thread. The T-Rudder has no serial; vJoy reports "2.1.9", its version.

- 2026-12-12, slice 5a built (checks pending).
  - Decided (Alan, [D42](../DECISIONS.md#d42-live-positions-stop-at-the-window-edge-and-engramx-is-in-the-readers-units)): the final X and Y stop at the window's edge; `engram.X` and `engram.Y` are in the units
    of the slot that reads them; slice 5 is split, 5b (unplugged devices) being low priority; the Always on top,
    Click-through and Locked switches and a plain Problems list come forward from slice 11.
  - Built that way: `synapse_check::build` compiles a Synapse once for both the editor's errors and the runtime, so
    they cannot disagree. Each shown Vizlet is a `Program` of `Step`s, one per Synapse node, since the same Synapse is
    wired differently in each Vizlet. An edit rebuilds only Vizlets whose graph or items changed, and a Synapse that
    did not change keeps what `smooth()` and `rising()` remember. Evaluation runs in `App::logic`, so also while the
    main window is minimised; ticking Synapses run once per frame. `time` starts when the window is switched on.
  - Not built: glow (a slot runs but nothing shows it), edge fade and edge line; a Text turns around the point X and
    Y place, not its own rotation pivot, as its box is only known once egui lays it out; Static-layer caching.
  - To check (Alan, Windows): a stick moves a dot, also while a game has focus; both counters fall to 0 with the
    stick still; click-through over a game; a covered window keeps moving in OBS and Desktop+ (slice 4's open checks;
    findings into `vr-overlay.md`). *Checked 2026-12-14 (Alan): all pass but click-through, which freezes the window
    (winit makes it a layered window; see `vr-overlay.md`).*
  - For slice 11: `Runtime::problems` gives the text but not the node to jump to; `Step` would need its node id.
    `window_panel.rs` is where the rest of the Vizlet Window tab goes.

- 2026-12-12 (code-integrity review of 94e7102, not a slice). **Fixed now:** a Rectangle of negative size no
  longer panics (`render::layer`); a dashed line that is not finite or would take more than 10,000 dashes is drawn
  solid (`render::figure`); the Selected Node panel keeps each setting in a range and goes through
  `Setting::set`, which refuses infinity and not-a-number (`ui-layout.md`, Right Panel); the "not drawn yet" line
  is gone; counts are capped at 100 (Alan). **Left for the slice that next touches each file:**
  - *Fixed 2026-12-14 (`LatestSave`):* `crates/starvizion/src/settings_file.rs:74`: `save_in_background` saves can race; use one saver thread and the
    model's `write_atomically` shared, not a second copy.
  - `crates/youtube/build.rs`: drop its `unsafe` environment write for `prost_build::Config::protoc_executable`.
  - Vizlet names: the blank and trim rule lives in more than one place; see the Model brief, slice 6.
  - `crates/render/src/figure.rs`: `Figure`'s fields `pub(crate)`, built only by `Form`.
  - Long functions need a `// WHY:` on their cohesion or a split; split `graph_editor.rs`'s document tabs and
    `selected_node`.
  - Stale text: the README's "Status: scaffold", the `Cargo.toml` comment at line 55 (the egui-snarl comment sits
    under the eframe one). The README's
    `sdl3` versus `sdl3-sys` is in the Input brief.
  - Remove the unused `starvizion-plugin-elite-intel` dependency from `crates/starvizion/Cargo.toml` (the plugin's
    own unused `starvizion-provider-api` waits for the Elite Intel plugin's brief; see the build plan's README).

- 2026-12-12, slice 12 built (checks pending: Alan looks at each preset in a Vizlet window).
  - Decided (Alan, answering Krondor's plan, all recommendations): the shape's box for each shape, Polygon corners
    on the ellipse filling its box, which shapes are areas and which are strokes (a closed Path also filled with
    Fill on), BendAmount to the left of Start → End, the small conventions (Arrow points right, Cross arms,
    Crosshair gap and dot, Tick marks spacing, Trapezoid offset, Heart box, caps on every dash), our own ear
    clipping (no new dependency), Text gradients and effects left out. All in `vizlet-and-node-system.md`, Shape
    Presets, "Drawn natively". **Every preset is drawn natively, so StarCalc 6 stays off the Path to 0.01** (D36).
  - Added while building, **to confirm with Alan** (same section): counts capped at 1000 (Alan: 100, done 2026-12-12); a dash and gap under 1
    pixel together draw solid; a self-crossing closed Path fills only what ear clipping can cut.
  - Built that way: `render::Form` builds each shape around its own origin; `vizlet_picture` reads settings into
    it and places its origin so the size anchor on `Form::bounds` lands at the centre. `render::shapes` is private
    now: `paint` is the one way to draw a layer. A gradient tessellates the layer's shapes in white with egui's
    `Tessellator`, then cuts every triangle at the stops' x and multiplies in the colour, so stops are exact and
    the anti-aliased edges keep their fade. Areas egui cannot fill (anything not convex) are triangulated here
    with a 1-point feathered rim outside the edge.
  - Found: a Chevron is an Arrow with no shaft, which as specified is a filled triangle head, not a stroked "›"
    (Alan may want a stroked chevron; that would be a setting or a preset change in `crates/model`). Round caps
    are filled circles over the line's ends, so a translucent line shows slightly darker ends.
  - Not built: glow, edge fade, edge line; a Text drawn in a gradient; rotation (slice 5 turns shapes around
    `Anchors::pivot()`: rotate the figure's points about the pivot on `Form::bounds` before drawing).
  - For slice 5: slot values change an Engram's settings; build the `Form` from the changed values exactly as
    `vizlet_picture::form` does now, and place it with `origin_for` at the evaluated X and Y instead of the centre.

- 2026-12-11 (from Model slice 5, not a Render slice): Engrams are D33's presets with settings and anchors, and
  slots are X/Y with Units, Rotation, Colour, Glow, Opacity, Text and setting slots by name (Model brief, slice 5
  hand-off). What it changed here:
  - `render::Primitive` is Ellipse, Rectangle and Text with a `Style` (filled or outlined); the Bar, its fill and
    `BarOrigin` are gone. `vizlet_picture` places each Engram's size anchor at the window's centre.
  - **New slice 12** draws the other 12 shapes natively, plus gradients, before slice 5 on the Path to 0.01
    ([D37](../DECISIONS.md#d37-file-format-2-d33s-engram-shapes-and-synapse-slots)). Effects (glow, edge fade, edge line) are still not drawn and could join it.
  - The Selected Node panel is moved over (`ui-layout.md`, "Built 2026-12-11"): a preset list, settings by name, a
    Text's words, a Line's end caps, read-only anchors, X/Y Units dropdowns and setting slots for the shapes that
    reach a Synapse. The full Engram editor (9-dot anchors, gradient stops, Path points) still needs a slice here.
  - Input variables are now suggested with capitals (`In1`, `LeftStickX`); the toolbar's Sensory Synapse starts with
    `In1`.
  - For slice 5: slots apply to an Engram through `Slots::settings_for`; X and Y place the size anchor, Rotation
    turns around `Anchors::pivot()`.

- 2026-12-06 (docs, not a slice): Alan's `docs/decisions/Shape-Answers-2026-12-06.md`.
  - **[D34](../DECISIONS.md#d34-panels-dock-tab-or-tear-off-the-synapse-editor-is-script-only)**: every panel docks, tabs or tears off onto another monitor, and the layout is remembered. The
    Synapse editor is script only (no Visual mode), with live values per line and insertable blocks. Both need
    slices of their own here, not yet written. Checked for Alan: multiple viewports already work with OpenGL on
    Windows (every Vizlet window is one), but egui_dock tears tabs off only into floating windows inside the main
    window, and 0.22 is its release for our egui 0.37. Tearing onto another monitor is ours to build; see D34.
  - Input variables are suggested with capitals (`LeftStickX`), not camel case as slice 10 built (`leftStickX`).
    Change it with the Engram rework or the next slice that touches `node_panel.rs`.
  - **Alan's report, settled:** the Engram's Effects (Glow, Glow colour, Edge fade, Edge line, Edge colour) do
    nothing because they are not drawn yet (slice 4, "Not built"). Look Colour and Opacity work. Not a bug.
  - Tear-off is real (Alan, D34): a torn-off panel is its own OS window on any monitor, panels dock in the main
    window or any torn-off one, and window positions are remembered.
  - [D35](../DECISIONS.md#d35-build-picks-inputs-name-themselves-names-are-unique-files-carry-two-versions) (Alan's other build picks), for the slices that touch them: wiring a Signal onto a Synapse creates
    the input, and the variable follows label edits until a formula uses it (changes slice 10's `node_panel.rs`);
    zoom runs 20% to 150% (200% on 4K-class screens if easy) with a readout that picks a level (changes slice 3);
    deleting for good is in the Library view only, final, and never for Template Library items (slice 6); names are
    unique per kind, so naming and renaming in the panels refuse a taken name.

- 2026-12-06 (docs, not a slice): [D33](../DECISIONS.md#d33-engram-shapes-are-formulas-synapses-drive-their-settings) (Alan) reshapes Engrams and slots. Engrams are now shape presets with
  their own settings and two anchors, and have no Bar, size or position. Slots are X and Y (each with Units), Rotation,
  Colour, Glow, Opacity, Text and the shape settings. Model slice 5 builds the types and moves the Selected Node panel
  and `vizlet_picture` onto them. The full Engram editor (preset picker, settings, 9-dot anchor) and the Units
  dropdowns are still to place in a slice here. Slice 5 now also waits for Model slice 5.

- 2026-12-06: Alan answered Krondor's eight build picks, the Engram shape and anchor questions, the D28 file-version
  question and D32 ([answers](../decisions/Build-Pick-Answers-2026-12-06.md)).

- 2026-12-05, slice 4 built (Krondor's plan; checks below are pending).
  - Decided (Krondor and Alan, **D32**): Windows draws with OpenGL (eframe's glow), Linux keeps wgpu. wgpu's DX12
    surfaces are opaque on the Windows desktop (white), its DirectComposition mode made things worse, and glow passed
    Alan's test: transparent on the desktop, in OBS and in VR through Desktop+ and SteamVR. **One window per Vizlet**
    serves the desktop, VR and OBS; the Overlay and Capture-window switches are settled with their controls in slice
    11. Findings in `vr-overlay.md`, Open.
  - Decided (Krondor): the proof of concept is removed (its tab, `PocLayer`, `layer_panel.rs`, `bitmap.rs`, the
    Bitmap primitive and the `image` dependency). Which Vizlets are shown is kept in `shown-vizlets.json` in the
    config folder, not in the Vizlet file, so a shared Vizlet does not arrive switched on; until slice 6 the Library
    list's play button switches them. An Engram's size is in egui points (to confirm with Alan:
    `vizlet-and-node-system.md`, Engrams).
  - Built that way: `vizlet_picture::picture` follows each layer's Draw wire back through Synapses' Object pins to
    its Engrams; slots are not applied until slice 5, so everything is drawn as stored and centred. A window keeps
    the position it opened at in its `ViewportBuilder`: egui sends `OuterPosition` whenever the builder's position
    changes, which would fight a drag. A move is read back from `viewport().outer_rect` and saved; on Wayland that is
    `None`, so positions are not saved or restored there. The window's title is the Vizlet's name, which is how OBS
    and Desktop+ list it. `youtube_settings.rs` became the shared `settings_file.rs`.
  - Not built: glow, edge fade and edge line; a Text's bold, italic and font family (the bundled font only);
    closing windows for a missing device (slice 5); Overlay and Capture-window switches as two windows; the window
    settings' controls (slice 11).
  - To check (Krondor, Linux): + New Vizlet opens its window at once; play opens and closes windows; an Engram
    edit shows in its window at once; Lock stops dragging; Close and Alt+F4 switch the Vizlet off; the shown set
    survives a restart. (Alan, Windows): the same, plus position surviving a restart, always on top over a game,
    click-through once slice 11 gives it a switch, and Desktop+ and OBS capture of a new Vizlet's window.
  - For slice 5: replace `vizlet_picture::layer`'s centred, stored values with the evaluated slot values; the
    window side (`VizletWindows::update` comparing frames) already redraws only on change.

- 2026-12-05, slice 10 done (checked by Krondor on Linux: renaming a Synapse and adding a pin shows in the graph,
  an output's error shows and clears, removing or retyping a wired pin takes its wire, Engram and NeuroNode edits,
  edits surviving a restart, Delete and Backspace typing into a focused field without deleting the node).
  - Decided (Krondor): **an input has a label and a variable** (`signals-and-synapses.md`, Synapses; `ui-layout.md`,
    Right Panel: Selected Node): the label is any text, the variable a StarCalc name suggested from the label and
    never changed by renaming it; outputs have a label only. Also in `ui-layout.md`: every field checked as typed,
    locals as `name = expression` rows, removing or retyping a pin takes its wires off in every Vizlet that uses the
    Synapse, the fill slot also shown while it holds a formula, egui's colour button until the Colour Picker. Shape
    switching values are in `vizlet-and-node-system.md`, Engrams; reading older Synapse files (no variable: the label
    is used) in `holoframes-and-persistence.md`. The toolbar's Sensory Synapse starts with `in1`.
  - Built that way: each panel function edits a clone of the item; `GraphEditor::selected_node` compares it with the
    library's copy, puts it back and returns it to be saved. The right panel is drawn before the graph, so an edit
    shows in the graph the same frame; a repaint is requested after an edit so the panel shows the new errors. A
    Synapse is compiled only when it changed (`CheckCache`), and the compiled form is thrown away. `crates/model`
    gained `Synapse::input_mut`, `output_mut`, `remove_pin`, `ValueInput::variable`, private pin ids with `id()`,
    and `Graph::remove_pin_wires`.
  - Found: `editor_view::show` took one closure per part, which cannot work once the graph and the right panel both
    edit the graph editor and the library; it now takes one closure called with an `EditorPart`. Synapse files saved
    by slice 3 have input "In 1", which loads as variable "In 1" and shows an error until renamed. `cargo clippy`
    prints two unused-dependency warnings from manifests (`starvizion-plugin-elite-intel` in `crates/starvizion`,
    `starvizion-provider-api` in the plugin); they were there before and do not fail the check.
  - Not built: the Script / Visual switch and the Synapse editor (double-click); the expanded expression editor
    (variables and functions lists, live value readout, which needs slice 5); D29's Colour Picker; Engram shapes
    beyond Circle, Bar and Text; slots are stored, not checked (StarCalc slice 5).
  - For slice 11: `synapse_check::check` gives each StarCalc error by field, ready for Problems; "Show in graph"
    sets the document's `selected` (`Document::selected`) and the right tab. The Vizlet node's button already asks
    for the Vizlet Window tab (`PanelEdits::open_window_tab`); the tab itself is `EditorPart::VizletWindow` in
    `app.rs`, a placeholder outside the proof of concept. Slice 4 (on the path to 0.01) can run before or after 11;
    its click-through and locked switches live in 11's tab, so 11 first gives them a place.

- 2026-12-05, slice 3 done (checked by Krondor on Linux: building the Stick Dot chain, refused wires, Delete,
  unwiring, Signal drops, and the graph surviving a restart).
  - **Split:** the old slice 3 was written before D26 and was more than one session. It is now slice 3 (Graph
    canvas, done), slice 10 (Selected Node panel) and slice 11 (Vizlet Window tab, Problems and Ctrl+F), all
    approved by Krondor.
  - Decided (Krondor, recorded in `ui-layout.md`, Document Tabs and the Graph): opening by double-click in the
    Library view, a new Vizlet's name and window defaults, the toolbar's starting points, the Vizlet node's layer
    pins, refused wires shown above the graph and in the Output Log (not Problems), click selection, Delete
    removing a node from the Vizlet only, zoom 20% to 100%. The proof-of-concept Vizlet keeps its own tab until
    slice 4 (option ii).
  - Built that way: the model is the only source of truth; `graph_view::sync` brings egui-snarl's graph in line
    with it before every frame and keeps each node's snarl id, so egui-snarl's selection never moves to another
    node. A document holds a working copy of its Vizlet; each change is copied into the library and handed to
    autosave. `Graph::disconnect`, `remove_node` and `move_node` were added to `crates/model`.
  - Found (egui-snarl 0.13): it selects only with Shift (click or box), so the editor tracks its own click
    selection (`Document::selected`); `final_node_rect` gives the node's rect in graph space; the response
    `SnarlWidget::show` returns does not count as under the pointer while a node is, and its rect is not in screen
    space, so the editor uses the area it gave the graph; on first show it fits the nodes into view up to 200%
    unless `max_scale` is set; labels must be unselectable or they take the header drag. The headless tests in
    `graph_editor.rs` (egui `Context::run_ui` with simulated pointer events) are the way to check such behaviour
    without a window.
  - Not built: nodes cannot be renamed or edited (slice 10); the Vizlet's window settings are not editable
    (slice 11); groups are stored but not drawn; deleting a node never deletes its item's file; a wire to a pin a
    Synapse no longer has stays in the model but is not drawn.
  - For slice 10: the selected node is `Document::selected` (a `graph_view::Source`). An edit to a Synapse,
    Engram or NeuroNode goes into the library and is returned as an `Item` from `GraphEditor::show`, like a new
    node is now; the graph picks up new pins and names on its next `sync`. Slot formulas are stored, not compiled,
    until StarCalc slice 5 settles the slot syntax (StarCalc brief, hand-off of 2026-12-05).

- 2026-12-05: slice 3 is no longer blocked. StarCalc 2 and Model 1 and 2 are done, so slice 3 is **next** (on the
  path to 0.01) and slice 8 goes back to todo. For slice 3, start from the Model brief's slice 2 hand-off note
  (`StarVizionApp::library`, `Autosave::mark_dirty`).

- 2026-12-04 (Alan, D26 and D27, design only): **Engrams change slices 3 and 4.** Slice 3's graph gets an Engram
  node (shape and base look, no pins) and a visual-object pin type; a Synapse with an Object pin gets the "What it
  changes" slots (position, size, colour, glow, opacity, rotation) in the right panel; a NeuroNode has only a Draw pin
  and no type, property expressions or pin defaults; groups (box, collapse, copy, save to Library) can come later.
  Slice 4 draws Engrams (Circle, Bar, Text) on the NeuroNode panes with the values the Synapse slots produced. The
  proof of concept (slice 9) keeps its primitive-on-a-layer design: it is a throwaway check of windows and
  StarCalc, not the model. See [Engrams and property rows](../signals-and-synapses.md#engrams-and-property-rows) and the v2 mockup.
- 2026-12-04, slice 9 done (checked by Krondor on Linux: the dot follows the stick; Alan checked it on Windows).
  - Decided (Krondor, recorded in `vizlet-and-node-system.md`, Bar and Bitmap Properties): Bar and Bitmap
    properties, the Bar's track, Bitmap size as its longer side, fixed defaults for properties that never succeeded,
    and window variables in egui points. Findings on egui viewports are in `vr-overlay.md`, Open.
  - Found: eframe 0.37 makes a viewport's surface transparent only if the main window's is, so the main window is
    created transparent and `clear_color` is fully transparent. `App::logic` runs even while the main window is
    minimised, so evaluation lives there, not in `ui`. A deferred viewport (`show_viewport_deferred` plus
    `request_repaint_of`) redraws on its own, so the Vizlet window repaints only when its layer changed. StarCalc
    gained `CompiledExpr::reads_time()` (renamed `ticks()` by StarCalc slice 4, 2026-12-11): while a shown field reads
    time, the main window repaints every frame too.
  - Not built: click-through, the live window's right-click menu, Lock, saving anything. Desktop+ and OBS capture
    and covered windows are untested.
  - For slice 4: `VizletWindow`, `starvizion_render::Layer` and `paint` are the starting point; slice 4 takes one
    viewport per Vizlet from the model and adds what is not built above. `PocLayer` and `layer_panel.rs` are
    replaced by the graph editor (slice 3) and live evaluation (slice 5).
  - Next: slice 3 still waits for Model slices 1 and 2, so `/next-slice model` is the next step on the path to
    0.01. Slice 8 (Signal Simulator) stays next here; it is not on that path.
- 2026-12-04, slice 2 done (checked by Krondor on Linux with three devices: live values, search, unplug and replug
  into the same tab, Output Log lines, idle CPU near zero).
  - Decided: tab numbering, replug matching, the drag payload (`DraggedSignal`: identity + kind + number) and the
    Output Log (a `tracing` layer, INFO and above, UTC time, last 1000 lines) are recorded in `ui-layout.md`
    (Signals Panel, Bottom Bar). If input cannot start, the app runs on and shows the error in the Signals panel and
    the Output Log.
  - Found: egui 0.37 deprecates `Id::new`; use `ui.make_persistent_id`. `DeviceKey::new` in `crates/input` is now
    public (documented as for tests) so the app's tests can build events.
  - **What comes next for the proof of concept:** every remaining slice on that path waits for StarCalc. Slice 9
    (Proof-of-concept Vizlet) needs StarCalc 2 and 3, and slice 3 (Graph editor) needs StarCalc 2 and Model 1 and 2.
    So the next session should be `/next-slice starcalc`. Slice 8 (Signal Simulator) is the only Render slice not
    blocked, so it is marked next here, but it is not on the proof-of-concept path.
  - For slice 9 and slice 3: `DraggedSignal` is the payload to accept on drop (`ui.dnd_drop_zone` or
    `response.dnd_release_payload::<DraggedSignal>()`); current values are read from `SignalTable::devices()`.

- 2026-12-04, slice 1 done (checked by Krondor on Linux: views, tabs, drawer, idle CPU near zero, clean exit).
  - Decided: eframe **0.37**, not the newest 0.38, because egui-snarl 0.13 is built on egui 0.37; workspace
    `rust-version` raised to **1.95** (README, Building). The drawer spans the window above the bottom bar, in both
    views. Release builds on Windows have no console window. Log lines go to stderr, without colour codes when
    stderr is not a terminal.
  - Found: egui 0.37 renamed panels to `egui::Panel::left/right/top/bottom` shown inside a `Ui`, and eframe's
    `App::ui(&mut self, ui, frame)` replaces `update`. The app cannot open a window from inside Claude Code's
    sandbox (no display access); run it from RustRover or a normal terminal.
  - Not done here: colours are egui's default dark theme, not the mockup's palette (theme belongs to Global
    Settings); the gear and Undo/Redo do nothing yet (Render 7 for Undo/Redo).
  - For slice 2: put the Signal table in the app state next to `Shell`, start `InputThread` in `main.rs` with a wake
    that calls `egui::Context::request_repaint` (take the `Context` from eframe's creation context), and fill the
    Editor's Signals panel in `editor_view.rs`.

- 2026-12-04: brief written from the aligned design docs (no code yet). Slices 1 to 5 are the path to the 0.01
  prototype (see the README's "Path to 0.01"). Several are blocked on other sections; slice 1 is not.

### 1. App shell: **done** 2026-12-04

Produces: eframe with the wgpu renderer (no glow); the `tracing` subscriber (console in debug builds, D19); the
LIBRARY | EDITOR switch; the Editor as titled empty panels (Signals left, document tabs and graph centre, right panel
with Selected Node | Vizlet Window tabs, bottom bar Library / Output Log / Problems opening one drawer); the Library
as three empty panes; a top bar with "All changes saved" and a settings gear, and no menus and no Save button.
Repaint only on input or request, never in a loop.

Done when: `cargo run` opens the window and switching views works; idle CPU is near zero (the user checks). New
dependencies to approve: `eframe` (default features off, `wgpu` on; pick the newest release the newest `egui-snarl`
supports), `tracing`, `tracing-subscriber`.

### 2. Signals panel: **done** 2026-12-04

Produces: the app starts `crates/input` with a wake callback that requests a repaint, drains its events at the start
of each frame without blocking into a Signal table it owns, and shows one tab per device (name, VID/PID, serial or
"no serial", connected or missing dot, Axis 1..N value bars, Button 1..N lamps, a search box). An unplugged device
keeps its tab, greyed; replugged, it returns to the same tab. Each Signal row is a drag source carrying its Signal id.
Device added/removed lines appear in the Output Log.

Done when: the user sees live values, unplug and replug; with the stick still the app does not repaint; tests for the
Signal table (add, change, remove, re-add keeps its tab). Depends on slice 1 and Input slice 1.

### 3. Graph canvas: **done** 2026-12-05

*Rewritten 2026-12-05 for D26 and split: the right panel moved to slice 10, the Vizlet Window tab, Problems and
Ctrl+F to slice 11.*

Produces: one document tab per open Vizlet ("+ New Vizlet" makes one; double-click in the Library view opens one);
an egui-snarl graph converted to and from the model (the model never sees egui-snarl types); Signal, Synapse,
Engram, NeuroNode and Vizlet nodes with typed pins and coloured wires; the toolbar's + Sensory Synapse, + Motor
Synapse, + Engram, + NeuroNode; Signals dropped from the Signals panel; NeuroNodes wired into the Vizlet node's
layer pins; wrong-type wires, a second wire into one input and loops refused with a message; SENSORY/MOTOR and
LIVE/STATIC badges; moving nodes, unwiring, selecting and Delete. Every edit is autosaved.

Done when: the user builds a graph by hand (two axes → a Synapse with an Engram → a NeuroNode → the Vizlet) and it
survives a restart; tests for the model ↔ graph conversion. New dependency: `egui-snarl` (approved).

### 4. Vizlet windows: **done** 2026-12-05 (checks pending)

Produces: one egui viewport per Vizlet, opened when it is created or switched on: frameless, transparent, always on
top, its saved size and position, no OS resize handles. Click-through follows its switch; locked stops dragging;
when not click-through, left-drag moves it (position saved) and right-click gives Edit, Lock/Unlock, Close. `render`
draws Dot, Bar and Text from plain evaluated values with egui's `Painter` (a deliberate, documented use of an egui
type in `render`'s API), in Z-order. A window repaints only when marked dirty. Values come from pin defaults and
constant expressions until slice 5. Replaces the proof of concept's tab, `PocLayer` and `layer_panel.rs`.

Done when: a new Vizlet's window appears at once; editing a Dot updates it at once; position survives a restart; the
user confirms transparency, always-on-top and click-through on Windows, and Desktop+ capture with transparency
(findings into `vr-overlay.md`); tests for the layer-to-shape mapping on plain data.

### 5a. Live evaluation: **done** 2026-12-12 (checks pending)

*Split from slice 5 (Alan, 2026-12-12, D42).*

*2026-12-12:* how to hand a Synapse its Engrams and read its slots (`add_engram_field`, `add_slot`,
`EngramValue`, `SynapseState::slot`) is in the StarCalc brief's hand-off note for slice 5b.

Produces: a runtime that holds each shown Vizlet's compiled Synapses and the graph's evaluation order;
each frame it takes the changed Signals, re-evaluates only what they reach in order, stops where an output did not
change, and repaints only the Vizlets that changed. Anything that reads time ticks every frame while its window is
open. A missing device leaves its last values; failures keep the last good value and show in Problems. A tiny
readout of evaluations and redraws per second in the bottom bar. The Always on top, Click-through and Locked
switches in the Vizlet Window tab.

Done when: with a real stick, two axes through a Synapse move a Dot in its window, also while a game has focus (the
user confirms); with the stick still and nothing ticking, both counters read 0; tests on plain data for propagation,
stop-on-unchanged, ticking and failure fallback.

### 5b. Unplugged devices: **replaced** by [Refactor 3b](refactor.md)

*Do not build: the windows no longer close ([D65](../DECISIONS.md#d65-another-device-a-missing-device-an-unplugged-device)).*

*Split from slice 5 (Alan, 2026-12-12, D42).* Produces: a missing device closes the Vizlet windows that use it, as
`vizlet-and-node-system.md` describes (Device Disconnect Behaviour), and shows in Problems and as "Device missing".
Depends on slice 5a.

Done when: the user unplugs a stick and its Vizlet's window closes, and comes back as that section says; tests on
plain data. **This slice completes 0.01.**

### 6. Library view: **replaced** by [Refactor 27 and 28](refactor.md)

Produces: the Library as the landing page: a card per Vizlet with name, status (ON, OFF, Device missing), on/off,
edit and double-click to open its tab, a "more" menu (Duplicate, Delete with confirmation); "+ New Vizlet"; the
selected Vizlet's Vizlet Window panel on the right. Depends on slice 4.

Done when: on/off opens and closes windows; Delete removes the files after confirmation; tests for duplicate.

### 7. Undo and redo: **moved** to [Refactor 33](refactor.md)

*Refactor 33 builds what this describes, for everything built by then.*

*Proposed (Claude, 2026-12-17; Alan to confirm, `docs/decisions/Questions-for-Alan-13d.md`): after 5b, before release. The 13d to
13f slices do not need it, and every edit they add goes through `Edits`, where a history would take its snapshots.*

Produces: a session edit history (snapshots of the changed item are fine at first), Ctrl+Z / Ctrl+Y and the top-bar
buttons, keystrokes in a StarCalc field grouped into one step, Vizlet create and delete undoable. Depends on slice 3.

Done when: tests on the history (order, a new edit clears redo, grouping, undoing a delete).

### 8. Signal Simulator: todo (after 0.5)

*It becomes an icon under Input sources, not a tab ([D61](../DECISIONS.md#d61-the-graph-editor-input-sources-one-toolbar-row-a-folded-right-pane)). A missing device replaces the placeholder Signal ([D65](../DECISIONS.md#d65-another-device-a-missing-device-an-unplugged-device)).*

Produces: a built-in Simulator tab in the Signals panel, shown like an input plugin: the user adds virtual axes
(sliders, −1.0..1.0) and buttons (toggle or press-and-hold), names them, and wires them like any Signal; they can
also feed a placeholder Signal ([Simulator Signals](../signals-and-synapses.md#simulator-signals)). The Simulator's
axes and buttons are saved with the user's settings. Depends on slice 2. Not needed for 0.01.

Done when: a Vizlet can be driven from the Simulator with no device attached; tests for the Simulator's Signal table.

### 9. Proof-of-concept Vizlet: **done** 2026-12-04

*Added 2026-12-04 for the proof of concept (README, "Proof of concept"). Runs before slice 3; numbered last so the
other slice numbers stay put.*

Produces: one Vizlet held in memory (nothing saved), one window for it as an egui viewport: frameless, transparent,
always on top, draggable. One layer at a time, primitive chosen from Dot, Bar and Bitmap (a PNG file, rotated about
its own centre). The right panel shows the layer's inputs (a name, plus a Signal dropped from the Signals panel or
picked from a list) and its properties (position, size, rotation, opacity, visible, colour, Bar fill) as StarCalc
fields compiled on every keystroke, with the error shown inline. Each frame the app evaluates the properties from the
current Signal values and window variables, and repaints the Vizlet window only when a value changed.

Done when: the user binds `wheel` to a stick axis, types `rotation = wheel * 450` on a Bitmap, and the image turns
with the stick in a transparent window that stays on top while another app has focus; a typo shows inline and the
layer keeps its last good value; with the stick still, nothing repaints. The user reports how transparency,
always-on-top and dragging behave on Windows and Linux (findings into `vr-overlay.md`). Tests for mapping property
values to shapes on plain data. New dependency to approve: an image decoder for PNG (`image`, PNG only). Depends on
slice 2 and StarCalc slice 3.

### 10. Selected Node panel: **done** 2026-12-05

*Split from slice 3, 2026-12-05.* Produces: the right panel's Selected Node tab for the selected graph node
(`docs/ui-layout.md`, Right Panel: Selected Node): a Signal read-only with its live value; a Synapse's name, input
pins (name, type, default) and output pins, add, rename and remove, each output and local compiled on every keystroke
with its error inline; its "What it changes" slots (shown "keeps Engram value" while blank; stored, not compiled
until StarCalc slice 5); an Engram's name, shape (Circle, Bar, Text), size, the shape's own values, look and effects;
a NeuroNode's name, shown, mode and what draws on it; the Vizlet node's layers. Every edit autosaved and seen in the
graph at once. Depends on slice 3.

Done when: the user renames a Synapse and adds a pin, and the node changes in the graph; a typo in an output shows
inline and clears when fixed; edits survive a restart; tests for adding, renaming and removing pins (a wire to a
removed pin goes too).

### 11. Vizlet Window tab, Problems and Ctrl+F: **split**

*The Vizlet Window tab goes to [Refactor 26](refactor.md). Problems with "Show in graph" and Ctrl+F are Refactor 26b,
built 2026-12-25.*

*Split from slice 3, 2026-12-05.* Produces: the Vizlet Window tab for the open Vizlet (`docs/ui-layout.md`, Vizlet
Window Panel): name, tags, ID and file name; size and position; Overlay and Capture window with its background
(always on top, click-through and locked are built, slice 5a); "When to show" with a checkbox per known game mode. Problems lists StarCalc
errors and load problems with "Show in graph", which opens the tab and selects the node; the button shows a count.
Ctrl+F jumps to a node by name. Depends on slice 10.

Done when: settings survive a restart; a StarCalc error appears in Problems and "Show in graph" selects its node;
tests for the Problems list.

### 12. Native shapes: **done** 2026-12-12 (checks pending)

*Added 2026-12-11 by Model slice 5 ([D37](../DECISIONS.md#d37-file-format-2-d33s-engram-shapes-and-synapse-slots)).* Produces: the shapes Model slice 5 left undrawn, drawn natively in
`render` from their settings (`vizlet-and-node-system.md`, Shape Presets, with its starting values): Triangle,
Polygon (corner radius), Trapezoid, Star, Line (bend, dashes, end caps), Path (closed, dashes), Arc, Cross, Arrow,
Crosshair, Tick marks, Bracket corners and Heart, filled or outlined; counts rounded, at least 3 sides or points;
an Engram's gradient across the shape, left to right. A shape whose settings cannot all work natively is reported to
Alan before it is drawn through its formula, which would put StarCalc 6 on the Path to 0.01 (D36).

Done when: each preset at its starting values appears in a Vizlet window as its name says (the user checks);
tests on plain data for each shape's outline points at a known size, a non-convex Star filled correctly and a
gradient's stops. Depends on Model slice 5.

### 13a. Serials and device names: **done** 2026-12-13 (checks pending)

*Added 2026-12-13 (Alan, [D43](../DECISIONS.md#d43-graph-connections-are-puzzle-pieces-a-pins-name-is-its-formula-name)).* Produces: devices read with their USB serial on Windows, through
SDL's own HID list matched by path; a Vizlet saved while its stick had "no serial" still finds that stick, and is
saved with the serial once loaded; the device name database, one file in the per-user config folder; a name field for
a device and for each of its Signals, shown in the Signals panel and on Signal nodes.

Done when: both VIRPIL sticks show their serials, the saved two-axis dot still moves and a name survives a restart
(the user checks); tests for matching an identity stored without a serial (one device, two alike, another model), for
a shared serial, and for the database's round trip and a damaged file.

### 13b. One name per pin: **done** 2026-12-14 (checks pending)

Produces: an input has one name, which formulas read, and the "variable" box goes; the name comes from what is wired
in and follows it when the source is renamed, updating the Synapse's locals, outputs and slots; clashes get the
device ID in front; a Vizlet that loads with an old name is updated and saved once. *Changed (Alan, 2026-12-14):* no
upgrade of files with a label and a variable; Alan's own files are converted by hand. Depends on 13a.

Done when: renaming an axis used in X keeps the dot moving and changes the formula (the user checks); tests for
renaming in formulas (whole names only, never `engram.<name>`, a formula with an error in it, two names swapped), for
clashes coming and going, and for loading older files.

### Between 13b and 13c: Vizlet tabs side by side, layout saved (D46): **done** 2026-12-14 (checks pending)

Asked for by Alan while testing click-through on two Vizlets. The graph tabs are an `egui_dock` area: split side by
side or floating, the graph last clicked in focus for the toolbar and right panel. `ui-layout.json` keeps the main
window, panel sizes, view and the tab layout between starts. Tests: two graphs drawn side by side, a click moving
the focus, a closed tab taking its document, a saved layout reopening without a Vizlet that is gone, a layout with
undrawn panes loading again, a maximised window keeping its earlier place. *Found while building:* egui_dock keeps
infinite rectangles for panes not yet drawn, which JSON cannot hold, so they are saved as empty.

### 13c. Puzzle pieces and drop sockets: **done** 2026-12-16 (look to be checked)

Produces: the jigsaw outlines, nibs and colours of D43 on pieces and slots; the dashed sockets; dropping a piece, or a
Signal straight from the Signals panel, on a socket (adds), an empty slot (fills and renames) or a filled slot
(replaces); pulling a piece off leaves the slot, × removes it; one drawing per NeuroNode; one "+ Synapse" button, an
empty new Synapse, and the plain, Motor and Sensory kinds. Depends on 13b.

Done when: the user builds the two-axis dot by dropping pieces only and likes the look; tests, on the headless graph
bench, for each piece on each socket, accepted and refused, for replace and pull-off, and for the three kinds.

### 13d. Names: **done** 2026-12-17 (to be checked)

*Replaces the earlier 13d (Alan, 2026-12-17, [D48](../DECISIONS.md#d48-the-synapse-node-engram-properties-box-outputs-box-fit-and-pixels)): dragging a pin onto a slot box is dropped.* Produces: kind
tags in title bars (SIGNAL, ENGRAM, SYNAPSE, MOTOR SYNAPSE, SENSORY SYNAPSE, NEURONODE, VIZLET); a new node's title
open for typing with its name selected, Escape keeping the default; clicking a piece's name renames it in place, and
on a filled slot the piece plugged in (a Signal in its `.svdevice`, an Engram, Synapse or NeuroNode in this Vizlet);
the Vizlet's socket reading "drop a NeuroNode here". Depends on 13c.

Done when: the user names nodes as they are made and renames pieces by clicking them (the user checks); tests for a
click (rename) against a drag (pull off), Enter and Escape, and what each piece's name renames.

### 13e. The Engram properties box and the Outputs box: **built** 2026-12-17, no separate check

*[Refactor 5](refactor.md) replaces the box and removes the Outputs side.*

Produces (D48, Mockup E): the Synapse node split 50/50; the Engram properties box (one row per property, "only"
notes, a Signal or a Synapse's value per row, "not wired" (since 2026-12-18 "No Signal Connected"), "ƒ formula" in place of the chip, X and Y with Inverted,
ƒ and the Fit / Pixels button, × on a row and on an Engram notch, the draw piece); the Outputs box (type button,
"name = value or formula", ƒ, the pull-off piece with ×, "+ output here"); "drop an Engram here" without a box when
no Engram is plugged; a constants Synapse's outputs read in another's formulas; a wrong typed formula red where it
was typed and in Problems; the Selected Node panel kept in step. The Signal socket goes. Depends on 13d, and on
Alan's answers to the new 13d questions where they touch it.

Done when: the user builds the two-axis dot on rows only and a constants Synapse feeds a formula (the user checks);
tests on the headless graph bench for rows, outputs, × and the kinds.

As built: `Plan-13d-13f.md`, "13e as built"; open questions in `docs/decisions/Questions-for-Alan-13e.md`.

### 13f. Pickers, outline and ants: **moved**

*Do not build from here. The outline and the colour picker are in [Refactor 7](refactor.md), colour property rows in 5, the moving dashes
in 26a. Output flyouts are dropped.*

Produces (D48): the fill colour picker (swatches, then "Any colour"), a Signal on a colour row (button, axis and a
plugin's colour Signal), the outline picker (thickness, colour, dashes, spacing) with an Engram's outline colour,
line style and dash spacing in the model, the output type flyouts (number kinds, text style), marching ants while the
main window is visible (their cost reported), icons for the rows under "+ More". Depends on 13e.

Done when: the user checks the pickers and the ants; tests for the colour blend, the outline in the model and the
ants stopping while the main window is hidden.

## Out of scope

- HoloFrames, export and import in the UI: later slices once Model slices 3 and 4 exist. Per-Vizlet mode-based
  visibility is in 0.01 (Alan, 2026-12-04): its checkboxes belong in slice 3's Vizlet Window tab; hiding by mode
  needs game modes from the Elite Intel plugin.
- Capture windows as a separate kind, Static-layer texture caching (D21), Grid, Bitmap and formula-drawn shapes, live mini
  previews on Library cards, the Visual view inside a Synapse, plugin tabs in the Signals panel: later slices.
- Packaging: its own section (D6).
