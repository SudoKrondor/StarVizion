# Refactor to 0.5

## Goal

Take StarVizion from what it is today to the four mockups in `docs/mockups/device-nodes`: one node per device, Kinesis,
Glia and Plugin nodes, an editor each for Engrams and Synapses, a Library with templates, and one database for everything
the user makes. When every slice is done, that is **version 0.5, the version Alan can fly Elite Dangerous with, in VR**,
without breaking any other way to play. The app works after every slice. *Krondor and Alan, 2026-12-26
([D84](../DECISIONS.md#d84-everything-is-in-05-and-05-becomes-10)): every slice is in 0.5, HoloFrames (31), Twitch (32), export and import (36)
and backups (37) too. Krondor tests it on Linux and with OBS, Alan on Windows with OBS and in VR; then it goes to selected
testers in the Matrix community, and once their feedback is in and it is stable, it becomes 1.0, the first public release.*

## Sources

- [The refactor plan](../StarVizion-Refactor-Plan.md): Part 1 is the design, Part 2 the build. **Section numbers in this
  brief, such as 1.4 or "section 2.2", are the plan's.** Before each slice, read 2.2 to 2.3a, the slice, and the parts of
  Part 1 it touches. Slice status is kept here, not in the plan.
- `docs/DECISIONS.md`: D58 to D88, and every older decision not marked as replaced.
- The mockups in `docs/mockups/device-nodes`. Where they and the plan differ, the plan wins.
- `docs/ui-layout.md`, `docs/signals-and-synapses.md`, `docs/vizlet-and-node-system.md`, `docs/holoframes-and-persistence.md`,
  `docs/starcalc-expression-engine.md`, `docs/vr-overlay.md`: each opens with the 0.5 design and marks what is older.

**Who to ask.** Alan about what a user sees or can do (write `docs/decisions/Questions-for-Alan-<slice>.md`). Krondor about
the database (slice 3), how YouTube is shown (slice 21) and everything that is only about Linux (D79). Both when Windows
and Linux need different things. Section 2.2 has the full list.

## Built

What exists is in the Built tables of [model.md](model.md), [render.md](render.md), [starcalc.md](starcalc.md) and
[input.md](input.md). What this brief's slices add goes here.

| Path | What it is | Slice |
|---|---|---|
| `crates/model/src/name.rs` | The name rule: `checked_name` (trimmed; blank or taken refused as a `NameError`) and `free_name` ("New Synapse 2"). Both take the names of one kind | 2 |
| `crates/model/src/library.rs` | `Library::new_name_of_vizlet`: the rule for a Vizlet, used by the tab, the Vizlet node, Selected Node and the Library view | 2 |
| `crates/model/src/library.rs` | `Library`: the loaded Vizlets with their parts, the others as a `VizletSummary`; `WholeVizlet`, `Item` | 3 |
| `crates/model/src/database.rs`, `database/` | `Database`: opens, upgrades, reads and saves; `DatabaseError`. `upgrades/` has the SQL scripts, `words.rs` the words for enums | 3 |
| `crates/model/src/autosave.rs` | `Autosave`: the thread that owns the database, saves after a delay, tries again, and reads Vizlets when asked | 3 |
| `crates/model/src/naming.rs` | `DeviceNaming`, `SignalNaming`: the user's names, as saved | 3 |
| `crates/model/tests/database.rs`, `tests/autosave.rs` | Round trips, a stop by force, a damaged or newer database, a node that cannot be read, retries | 3 |
| `crates/starvizion/src/storage.rs`, `folders.rs`, `notice.rs` | Opening at start; where things are, `--data-folder` and the lock; the window that says why StarVizion does not start | 3 |

| `crates/model/src/database/upgrades/0002__engram_look.sql` | The fill's alpha, the outline's switch, colour and alpha, and folded sections. `upgrades.rs` makes the copy before it and keeps the last three | 4 |
| `crates/model/src/graph.rs` | `Section`, `Node::folded`, `Graph::toggle_section`: which sections of a node are folded | 4 |
| `crates/render/src/layer.rs` | `Layer::filled` and `Outline`: the fill and the outline drawn apart, in a paint each | 4 |
| `crates/starvizion/src/number_box.rs` | `show` and `Numbers`: the number box that is dragged, stepped or typed in, for every node | 4 |
| `crates/starvizion/src/engram_rows.rs` | `EngramRows`: the rows of WHAT IT DRAWS and LOOK, the same on the node and in Selected Node (`Place`) | 4 |
| `crates/starvizion/src/graph_editor/engram_node.rs` | The Engram's node: Visible, its piece and the folding sections | 4 |
| `crates/starvizion/src/editor_tab.rs` | `EditorTab` and `LeftPane`: what a tab holds, which Vizlet it belongs to, and the left pane beside it. A test tab, in the tests only, stood in for the Engram and Synapse editors until slice 23a | 26 |
| `crates/starvizion/src/graph_editor/graph_place.rs` | `GraphView` and `Place`: a graph's zoom and place, the first fit, Fit all, the zoom controls and the scroll bars | 26 |
| `crates/model/src/device_node.rs`, `database/upgrades/0003__device_nodes.sql` | `DeviceNode`: what a graph keeps of a device; its tables, and the old Signal nodes removed | 3a |
| `crates/starvizion/src/devices.rs` | `Devices`: a device's name, Signal names, icon and values, whether StarVizion knows it or only its node does; which Signals a node shows | 3a |
| `crates/starvizion/src/device_icon.rs` | The temporary icons, drawn, and the guess from the model | 3a |
| `crates/starvizion/src/graph_editor/device_node.rs` | The device's node: axes, groups of buttons, Device Info | 3a |
| `crates/starvizion/src/input_sources.rs` | The Input sources pane, and `DraggedInput`: what is dragged out of it. Replaces `signals_panel.rs` | 3a |
| `crates/model/src/engram.rs` | `Engram::in_synapse`, `set_in_synapse`, `properties_in_synapse`, `has_property`; `LOOK_PROPERTIES`, the properties every shape has | 5 |
| `crates/model/src/database/upgrades/0004__in_synapse.sql` | The switches, on for what was in use; the value outputs and what they fed removed | 5 |
| `crates/starvizion/src/synapse_rows.rs` | `PropertyRow`, `RowSignal`: the property rows, their Signals and the formula each Signal gives; `set_picked`, `unplug_signal` | 5 |
| `crates/starvizion/src/synapse_check.rs` | `engram_takes`: which properties of an Engram a Synapse may change; `FieldKind`, every property a formula reads | 5 |
| `crates/model/src/graph.rs` | `Graph::unplug`: one wire off a list, such as a plugin off a Synapse. The list of drawings of slice 8 is the Vizlet's own since slice 48 | 8 |
| `crates/starvizion/src/graph_editor/list_drag.rs` | `ListDrag`: dragging a line of the Vizlet node into order, or off it | 8 |
| `crates/model/src/replacement.rs`, `database/upgrades/0005__replaced_devices.sql` | `Replacement`, `FormerDevice`, `OldSignal`: another device in the place of one, and which Signal does an old one's job; `Graph::change_device`, `set_match`, `take_over`, `device_moved`, `current` | 3b |
| `crates/input/src/usb_port.rs` | On Linux, the USB port as the path of a device's identity | 3b |
| `crates/input/src/unread.rs` | On Linux, the controllers SDL leaves out, each with the command for a udev rule. `SignalTable::unread` keeps them, `input_sources.rs` shows them | 53 |
| `crates/starvizion/src/signal_table.rs`, `devices.rs` | `OnPort`: whether only a device's own port will do; `Presence`: connected, unplugged or missing; `Devices::maybe`: the sticks a node asks about | 3b |
| `crates/starvizion/src/graph_editor/device_match.rs` | The picker, the question, MATCH SIGNALS and what is dropped on them | 3b |
| `crates/starvizion/src/unplugged.rs` | The lines of unplugged devices in Problems | 3b |
| `crates/starvizion/src/theme.rs` | `Theme`: the four themes. `Palette` and `palette(context)`: the colours StarVizion paints with itself; `shared_look`: what the Vizlet windows get too | 26a |
| `crates/starvizion/src/settings_dialog.rs` | `SettingsDialog` and `AppSettings`: the dialog, and `settings.json` | 26a |
| `crates/starvizion/src/graph_editor/wires.rs` | `Flow`: the moving dashes, and each kind of wire's line pattern | 26a |
| `crates/starvizion/src/problems.rs` | The lines of the Problems drawer, "Show in graph", and `InGraph`: where it goes | 26b |
| `crates/starvizion/src/graph_editor/find.rs` | Ctrl+F: the field, and the nodes with a text in their name | 26b |
| `crates/starvizion/src/graph_editor.rs`, `graph_editor/graph_place.rs` | `GraphEditor::show_node` and `GraphView::bring_into_view`: selecting a node and moving the view to it | 26b |

| `crates/starcalc/src/context.rs`, `engram_formula.rs` | `VizletSize`, and the names `VizletWidth` and `VizletHeight`, which only a Synapse reads since 23e; `EngramFormula`: a formula on one of an Engram's numbers | 6 |
| `crates/model/src/engram.rs` | `Setting::formula`, `set_formula`: a shape's number that comes from a formula | 6 |
| `crates/model/src/database/upgrades/0006__vizlet_size.sql` | Those formulas; the size's wires turned into names, and every Signal put on a row or unplugged | 6 |
| `crates/starvizion/src/engram_formulas.rs` | An Engram's formulas worked out (`resolved`), for what is drawn and what the nodes show | 6 |
| `crates/starvizion/src/number_box.rs` | `show_with_formula`: the number box that also takes a formula | 6 |
| `crates/model/src/engram.rs`, `database/upgrades/0007__text_box_and_canvas.sql` | `Shape::TextBox` and `Shape::TextCanvas`, both with a `Text`; `Shape::text`; a Text made before is a Text box | 10 |
| `crates/starvizion/src/synapse_rows.rs` | The Canvas row; `clear_canvas_on_shape_change` | 10 |
| `crates/starvizion/src/synapse_rows.rs` | `SizeRow`, `size_rows`, `drop_size`: the two rows every Synapse starts with; `move_or_unplug`: every Signal is on a row | 6 |
| `crates/starvizion/src/library_view.rs` | `LibraryView`: the start screen's three columns and the Vizlets' cards; `LibraryAction` | 27 |
| `crates/starvizion/src/still.rs` | `draw`: a small picture of what a Vizlet's window draws, made without the window; `to_png`, `from_png` | 27 |
| `crates/starvizion/src/card_pictures.rs` | `CardPictures`: the thread that draws and reads the pictures, and which are in memory | 27 |
| `crates/starvizion/src/theme.rs` | `POSTER`: the colours over a card's picture, the same in every theme | 27 |
| `crates/model/src/library.rs` | `WholeVizlet::copy`, `Library::duplicate_vizlet`: a separate Vizlet whose parts have ids of their own | 27 |
| `crates/model/src/autosave.rs`, `database/upgrades/0008__pictures.sql` | `picture_changed`, `load_picture`, `pictures`: the pictures, in a table of their own | 27 |
| `crates/starvizion/src/history.rs` | `History`: the steps of Undo and Redo, as plain data; `Gestures`: which changes are one step | 33 |
| `crates/starvizion/src/app.rs` | `By`: whether the user or StarVizion made a change; `go`, `put_back`, `remove_vizlet`: carrying out Undo and Redo | 33 |
| `crates/model/src/graph.rs` | `Graph::keep_folds_of`: a graph folded as another is | 33 |
| `crates/model/src/kinesis.rs`, `database/upgrades/0009__kinesis.sql` | `Kinesis`: its numbers, `Units` and switches; the old X, Y, Rotation and anchors turned into Kineses | 9 |
| `crates/model/src/graph.rs` | `Port::Kinesis`, `PinType::Kinesis`; `Graph::kinesis_on` and `synapses_of_kinesis` | 9 |
| `crates/render/src/transform.rs` | `Transform`: a layer turned and scaled around a point | 9 |
| `crates/starcalc/src/lexer.rs` | `FieldOwner`: what stands before the dot, `engram` or `kinesis` | 9 |
| `crates/starvizion/src/placement.rs` | `Placement` and `Moved`: where a Kinesis puts a drawing, and what a later one does to the picture | 9 |
| `crates/starvizion/src/kinesis_rows.rs` | `KinesisRows`: the rows of TRANSFORM and PIVOT, the same on the node and in Selected Node | 9 |
| `crates/starvizion/src/graph_editor/kinesis_node.rs` | The Kinesis's node, where it may be plugged in, and `SecondKinesis`: the question (since 15a `SecondOne` in `second_one.rs`) | 9 |
| `crates/starvizion/src/synapse_rows.rs` | `convert_typed_positions`: a number typed on a row, in its new units | 9 |
| `crates/starcalc/src/engram_formula.rs` | `EngramSettings`: the settings an Engram's formulas may read; `EngramFormula::reads` | 22a |
| `crates/model/src/point.rs`, `database/upgrades/0010__point_formulas.sql` | `Point` and `Coordinate`: a number or a formula; `point_of_coordinate`: `P5` for `P5X` | 22a |
| `crates/model/src/engram.rs` | `Engram::number`, `set_number`, `set_formula`, `set_result`: a setting or a coordinate by name; `points`, `point_name` | 22a |
| `crates/starvizion/src/engram_formulas.rs` | `EngramFormulas`: an Engram's formulas compiled once, in the order they need each other, and the circles; `worked_out` | 22a |
| `crates/starvizion/src/graph_editor/node_resize.rs` | Every node resized by its edges: `usual_width`, `smallest_width`, `Viewer::node_width`, `inner_width` | 9a |
| `crates/model/src/graph.rs`, `database/upgrades/0011__vizlet_node_size.sql` | `GraphSize`: a width and a height, each only once dragged; `Graph::vizlet_node_size` | 9a |
| `crates/starcalc/src/shape_formula.rs` | `ShapeFormula`: a custom shape's lines, compiled once and traced into an `Outline`; `shape_lines` | 22b |
| `crates/starcalc/src/functions.rs`, `evaluate.rs` | `walkx()` and `walky()` | 22b |
| `crates/model/src/engram.rs`, `preset.rs`, `database/upgrades/0012__custom_shape.sql` | `Shape::Custom`: the text, and the values the user adds, in their order; `Section::StarCalc` | 22b |
| `crates/render/src/form.rs` | `Form::Outline`: a filled area through many points | 22b |
| `crates/starvizion/src/custom_shape.rs` | `CustomShape`: the outline; `type_formula` and `follow_boxes`: the text and the boxes stay the same value; `formula` and `note`: what STARCALC shows for each shape | 22b |
| `crates/starvizion/src/engram_rows.rs` | `EngramRows::starcalc`, and the row "Your value" | 22b |
| `crates/model/src/user_library.rs` | `UserLibrary`: everything the user saved, by name (`SavedSummary`); `Saved`, one of them in full: a `WholeVizlet`, or a `Part`, which is one node; `Part::copy` | 28 |
| `crates/model/src/database.rs`, `autosave.rs` | `saved`, `read_saved`; `saved_changed`, `load_saved`, `loaded_saved`: the `library` section, and one thing in it read when it is used. `ItemId`: the id of a Vizlet or of a saved thing | 28 |
| `crates/starvizion/src/library_panel.rs` | `LibraryPanel`: the Library's filters, search and cards, and the templates made in code; `PanelAction` | 28 |
| `crates/starvizion/src/card.rs` | What every card has, on both sides of the start screen: the picture, the badge, the "···", the round button, renaming, the delete question | 28 |
| `crates/starvizion/src/app/user_library.rs` | Saving to the Library, using a card, renaming and deleting there, and Undo of each | 28 |
| `crates/starvizion/src/vizlet_picture.rs`, `card_pictures.rs` | `of_engram`: an Engram alone, as large as its card; `Shown`: a picture from the database, or a template's | 28 |
| `crates/starvizion/src/synapse_rows.rs` | `without_what_is_plugged_in`: a Synapse as it is saved to the Library | 28 |
| `crates/starvizion/src/history.rs` | `History::saved_changed`: a step can also change the Library | 28 |
| `crates/model/src/engram.rs`, `database/upgrades/0013__outline.sql` | `OutlineAlign`, `OutlineStyle` and `Look::dash_spacing`: where the outline lies, how it is drawn and the gap; `FIELD_DASH_SPACING`. The ellipses saved before become Outside | 7a |
| `crates/render/src/layer.rs`, `figure.rs` | `Outline` with its `align`, `style` and `spacing`; `edge` draws it inside, on or outside the edge, whole, dashed or dotted (`closed_edge`, `Figure::edge_contours`) | 7a |
| `crates/starvizion/src/engram_rows.rs` | `outline_align_row` and `outline_style_row`: the dots over the edge and the three buttons, the same on the node and in Selected Node | 7a |
| `crates/model/src/engram.rs`, `synapse.rs` | `LIST_PROPERTIES` and `list_options`: the five settings picked from a list and their options; `Engram::option`, `set_option`; each list's `OPTIONS`, `option_name` and `from_option`; `FIELD_OUTLINE_ALIGN` and the four others | 7b |
| `crates/starcalc/src/context.rs`, `compile.rs`, `synapse.rs`, `error.rs` | `SynapseBuilder::add_list_field`: a field of text whose row's formula names its options bare; `CompileErrorKind::UnknownOption`, which lists them; `EvalError::NotAnOption` | 7b |
| `crates/starvizion/src/synapse_check.rs`, `synapse_step.rs` | `FieldKind::List`: what each Engram has, what a formula reads and what is written onto the Engram | 7b |
| `crates/starvizion/src/synapse_rows.rs` | `ListRow`: a list row's options and the one it has now. The two options a button picks between are its `ButtonValues` since 39a | 7b |
| `crates/starvizion/src/graph_editor/synapse_node.rs` | The pickers under a list row, part of `values_lines` since 39a | 7b |
| `crates/starvizion/src/colour_picker.rs` | The colour picker: `button` and `see_through_button` (`Alpha`: whether the colour has an alpha box of its own), the dialog, the wheel and the bar, and the palette, handed between the app and every colour box by `set_palette` and `changed_palette`. Replaces `engram_rows::colour_button` and `see_through_colour_button` | 7c |
| `crates/starvizion/src/settings_dialog.rs` | `AppSettings::palette` and `SettingsDialog::set_palette`: the palette in `settings.json` | 7c |
| `crates/provider-api/src/lib.rs` | `Description`, `Group`, `Item`, `ValueType`, `Behaviour`, `NodeNumber`, `Unit`, `Icon`, `Uses`: what a plugin says about itself, a draft (D83); `Description::problems` | 13a |
| `crates/youtube/src/description.rs` | `description()` and `ID`: YouTube's description, from its feed's fields | 13a |
| `crates/model/src/plugin_node.rs`, `database/upgrades/0014__plugin_nodes.sql` | `PluginNode`: which plugin, its switches, numbers and folded groups, kept in the graph; `NodeKind::Plugin`, `Port::Plugin`, `PinType::Plugin`, `Graph::plugins_on`, `plugin_mut`, `GraphError::PluginTwice`. Replaces `source.rs` and `source_fields` | 13a |
| `crates/starvizion/src/plugins.rs` | `Plugin` and `Plugins`: the plugins StarVizion has this frame; `YouTube`, the feed as one; `new_node`, `formula_name`, `read_by`, `inputs_of`, `ReadItem`. A made-up `Weather` plugin in its tests. Replaces `sources.rs` | 13a |
| `crates/starvizion/src/graph_editor/plugin_node.rs` | The Plugin node: its groups, which fold, and each item's row with its value live, its number and its switch | 13a |
| `crates/starvizion/src/synapse_check.rs`, `synapse_step.rs` | `PluginInput`: an item a Synapse's formulas read, after its own inputs; `InputSource::Plugin` | 13a |
| `crates/provider-api/src/lib.rs` | `Connection`, `InputBox`, `BoxKind`, `Choice`, `TryButton`, `Form`; `Description::connection`: what a streaming plugin's connection needs, a draft (D83) | 13b |
| `crates/youtube/src/description.rs` | `connection_needs`: YouTube's key and stream, its three Try buttons and its three forms | 13b |
| `crates/starvizion/src/plugins.rs` | `Control`, `Status`, `State`: a plugin as Input sources drives it; `Answers`, `Answer`: what was typed in a form. The test plugin `Weather` has a connection too | 13b |
| `crates/starvizion/src/plugin_connection.rs` | `show`, `ConnectionState`, `shown_connected`: the panel under a plugin's icon, built from its description. Replaces `youtube_tab.rs` | 13b |
| `crates/starvizion/src/youtube_chat.rs` | `YouTubeChat` as a `Control`; `TestEvent` and `show_key` went | 13b |
| `crates/model/src/user_library.rs`, `database/words.rs` | `Part::Plugin`, `SavedPlugin`, `SavedKind::Plugin` (the word `plugin`), `Part::into_item`: a plugin's node saved by itself | 13b |
| `crates/starvizion/src/graph_editor/plugin_node.rs`, `node_panel.rs` | `groups`, `rows_place`, `not_installed`: a Plugin node's groups and rows, the same on the node and in Selected Node | 13b |
| `crates/starvizion/src/library_panel.rs` | `LibraryPanel::new`: a template card for each plugin | 13b |
| `crates/model/src/kinesis.rs`, `database/upgrades/0015__kinesis_effects.sql` | `Kinesis::typewriter`, `fade_in`, `wave`, `wave_speed`; `FIELD_TYPEWRITER` and the three others in `KINESIS_PROPERTIES`; `Section::Transitions`, `Section::Animations`. The Text's `TypeWriter` and `TypeWriterSpeed` went | 11 |
| `crates/render/src/layer.rs` | `Letters`, `Arriving`, `LetterWave`: how each letter of a Text shows, see-through and moved letter by letter after layout (in place of `shown`); `Motion` and `Layer::motion`: a whole layer moved and faded | 11 |
| `crates/starvizion/src/effects.rs` | `Effects`, `Wave`: a drawing's effects with what its Synapse drove, down a chain with `Effects::over` (17a); `Player`: each frame, how far each drawing has arrived, kept across a rebuild; `Playing`, `Drawing`: a layer with effects, and which drawing it is. Replaces `typewriter.rs` | 11 |
| `crates/starvizion/src/kinesis_rows.rs` | `KinesisRows::transitions` and `animations`: the effects' lines; `label` | 11 |
| `crates/model/src/glia.rs`, `database/upgrades/0016__glia.sql` | `Glia`: its opacity and switches, `reset`; `FIELD_OPACITY`; `NodeKind::Glia`, `Port::Glia`, `PinType::Glia`, `Graph::glia_on`, `synapses_of_glia`, `Section::Blending`, `SavedKind::Glia`, `Part::Glia`, `Item::Glia`. `Look::opacity` and the Synapse's `Slots::opacity` went | 15a |
| `crates/starcalc/src/lexer.rs`, `error.rs` | `FieldOwner::Glia`: `glia.` before the dot; `CompileErrorKind::NoGlia`, `UnknownGliaField` | 15a |
| `crates/starvizion/src/synapse_check.rs` | `PluggedNodes`: the Kinesis and the Glia of a Synapse, in place of a lone Kinesis; `FieldKind::Glia` | 15a |
| `crates/starvizion/src/synapse_rows.rs` | `OnNode`, `NodeOf`: a row's number on its Kinesis or Glia (in place of `OnKinesis`); `glia_on`, `plugged_on` | 15a |
| `crates/starvizion/src/synapse_step.rs`, `vizlet_picture.rs` | `glia_opacity`, `DrawnEngram::opacity`: how solid the Glias of its Synapses leave a drawing, multiplied down a chain | 15a |
| `crates/starvizion/src/glia_rows.rs`, `graph_editor/glia_node.rs` | `GliaRows`: OPACITY AND BLENDING, the same on the node and in Selected Node; the Glia's node, where it may be plugged in | 15a |
| `crates/starvizion/src/graph_editor/second_one.rs` | `SecondOne`, `OneEach`, `plug_one`: a second Kinesis or Glia on a Synapse, and the question. Replaces `SecondKinesis` | 15a |
| `crates/starvizion/src/pieces.rs`, `theme.rs`, `graph_editor/wires.rs` | `Nib::Glia`, a diamond; `Palette::glia` in the four themes; its wire's dashes | 15a |
| `crates/model/src/glia.rs`, `database/upgrades/0017__glia_shadow.sql` | `Glia::shadow_alpha`, `shadow_x`, `shadow_y`, `shadow_colour`, `colour`, `colour_mut`, `has`; `FIELD_SHADOW_ALPHA` and the three others; `Section::Shadow`. `Look::shadow` and the model's `Shadow` went | 15b |
| `crates/starvizion/src/glia_rows.rs`, `graph_editor/glia_node.rs`, `node_panel.rs` | DROP SHADOW on the node and in Selected Node; `row_label`: a Glia row's name on a Synapse. The Engram's `shadow_rows` went | 15b |
| `crates/starvizion/src/synapse_rows.rs`, `graph_editor/synapse_node.rs` | `NodeValue`: a row's value on its Kinesis or Glia, a number or a colour, with the Glia's colour box on the row; StarVizion's formula on a Glia colour row reads `glia.` | 15b |
| `crates/starvizion/src/synapse_check.rs`, `synapse_step.rs`, `vizlet_picture.rs` | `PluggedNodes::colour`; `glia_shadow`, `DrawnEngram::shadow`, `vizlet_picture::shadow`: the shadow of a Glia, with what its Synapse drives; since 17a the one nearest the NeuroNode | 15b |
| `crates/starvizion/src/graph_editor/canvas_row.rs` | `Viewer::canvas_buttons`, `canvas_formula`, `drop_item`; `DraggedItem`, `ITEM_GOES`: the buttons of a Synapse's plugin items under its Canvas row, the formula's box that takes one where it is let go, and the live result under it | 14 |
| `crates/starvizion/src/synapse_rows.rs` | `item_formula`, `put_in_formula`: what an item's button writes, put into a formula with ` + `; `model_type` is public | 14 |
| `crates/starvizion/src/synapse_step.rs`, `runtime.rs` | `CanvasNow`, `Step::canvas`, `Runtime::canvas`: what a Synapse's Canvas row gives in the running Vizlet, which `GraphEditor::show` now gets | 14 |
| `crates/starvizion/src/graph_editor/synapse_node.rs` | `SynapseUi::is_open`, `toggle`, `open`: which ƒ lines are open, the Canvas one from the start | 14 |
| `crates/starvizion/src/editor_tab.rs` | `EditorTab::Engram`, `LeftPane::Shapes`, `EditorTab::engram`, `is_on`: an Engram's tab, and whether its Engram is still on the graph. Replaces the test tab | 23a |
| `crates/starvizion/src/graph_editor/engram_editor.rs` | `EngramEditor`: the Engram's tab, its node and PREVIEW, the Engram alone since 23e; `tiles`, `Tile`, `Group`, `shape_tiles`: the shapes pane; `paint_fitted`: a picture drawn into a rectangle on a layer of its own | 23a |
| `crates/starvizion/src/graph_editor.rs` | `GraphEditor::open_engram`, `shapes`, `close_what_left_the_graph`; `bring_forward` stays on a tab of the same Vizlet | 23a |
| `crates/starvizion/src/graph_editor/engram_node.rs` | Edit on the line under the title; `engram_changed`: an Engram changed, with the Synapses whose Canvas formula went, on the node, in the editor and from a tile | 23a |
| `crates/starvizion/src/engram_rows.rs`, `input_sources.rs` | `Place::Editor`; `line_above_shapes`: Input sources folded above the shapes | 23a |
| `crates/starvizion/src/starcalc_area.rs` | `show`, `Area`, `Piece`, `Group`, `put`, `field_id`, `piece_id`: the shared StarCalc area, its text, results, error line and pane of pieces that are dragged in or double-clicked | 23b |
| `crates/starvizion/src/engram_starcalc.rs` | `properties`, `written`, `set`, `text`, `type_text`, `check`, `pieces`, `STEPS_FROM_A_PRESET`: an Engram's properties as lines, the area's text, a preset's formula edited into a custom shape | 23b |
| `crates/starvizion/src/graph_editor/engram_editor.rs` | `EngramEditor::starcalc`, `starcalc_id`: the STARCALC area under PREVIEW, with Back to | 23b |
| `crates/starvizion/src/custom_shape.rs` | `preset_formula`; a line setting the look is left out of the drawing; `follow_boxes` follows every property, the look's too | 23b |
| `crates/model/src/engram.rs`, `preset.rs`, `database/` | `Custom::made_from`, `Engram::make_custom`, `made_from`, `back_to_preset`, `CUSTOM_PRESET`; a preset's on/off setting as a custom shape's value; the preset kept in the `preset` column | 23b |
| `crates/starcalc/src/functions.rs` | `number_functions`: the functions an Engram's formulas may call | 23b |
| `crates/model/src/engram.rs`, `point.rs` | `Engram::set_path_points`: a Path's points given anew, each with the point it was, its switch moved along; `Renumbered`; `path_point` public | 23c |
| `crates/starcalc/src/rename.rs` | `rename_fields`: `engram.P5X` renamed, as `rename_names` renames names | 23c |
| `crates/starvizion/src/graph_editor/point_handles.rs` | `Handles`, `place`, `handle_id`: the handles of a Line's and a Path's points in Engram alone, dragged, added, put in and taken away | 23c |
| `crates/starvizion/src/graph_editor/engram_editor.rs` | `EngramEditor::show` returns what was renumbered; the fit held while a point is dragged; `preview_id` | 23c |
| `crates/starvizion/src/engram_starcalc.rs` | A Path's points as lines and pieces; `PointsTyped`, `Typed`: a line keeps the point it named when typing began | 23c |
| `crates/starvizion/src/synapse_rows.rs`, `pin_names.rs` | `renumber_points`: rows, slots and `engram.P5X` follow a Path's renumbered points; `rename_engram_fields` | 23c |
| `crates/starvizion/src/graph_editor.rs` | `Tabs::engram` renumbers the Synapses and takes off rows nothing takes, as the graph does | 23c |
| `crates/model/src/point.rs`, `engram.rs`, `database/upgrades/0018__path_bends_and_breaks.sql` | `Join`, `Path::new`, `Engram::joins`, `parts`, `set_join`: how each of a Path's points is joined to the one before it, a bend and a break; `set_path_points` moves them along | 23d |
| `crates/render/src/form.rs`, `figure.rs` | `PathPoint`, `curve`: a Path of parts with bent stretches; `Figure::inside` has an area for each closed part | 23d |
| `crates/starvizion/src/graph_editor/point_handles.rs` | `Dragged`, `bend_id`: the diamond of each stretch, dragged to bend it; a point put on a stretch follows its curve | 23d |
| `crates/starvizion/src/engram_starcalc.rs` | `Bend3 = 10` and `Break` lines of a Path, and the BENDS AND BREAKS pieces | 23d |

| `crates/model/src/kinesis.rs`, `database/upgrades/0019__kinesis_effects_second.sql` | `Kinesis::slide_in`, `slide_from`, `shake`, `scroll_long`; `SlideFrom`, a list of four; `has`, `option`, `set_option`; `list_options` knows `SlideFrom` | 12 |
| `crates/render/src/layer.rs` | `Slide`, `Side`, `Motion::slide`: a layer moved from outside the window by what it really draws; `LineScroll`, `Letters::scroll`: the lines too long for their room; `paint` says whether there is one | 12 |
| `crates/starvizion/src/effects.rs` | `SlideIn`, `Effects::leaves`, `shake`, `scroll`; `Stage`: a drawing there, leaving or gone; `Playing::here`; `Player::lines_go_by` | 12 |
| `crates/starvizion/src/vizlet_windows.rs`, `runtime.rs` | `VizletWindows::lines_go_by`, `Runtime::lines_go_by`: the window says a line is too long, and the main window is woken only when that changes | 12 |
| `crates/starvizion/src/kinesis_rows.rs`, `synapse_rows.rs` | `side_buttons`: L, R, T and B on the node and the row; `NodeValue::Option` | 12 |
| `crates/model/src/size_lock.rs`, `engram.rs`, `database/upgrades/0020__size_lock.sql` | `SizeLock`: the proportion kept and which `Size` follows; `Engram::sizes`, `lock_sizes`, `unlock_sizes`, `follow`, `stop_following`; `Preset::starts_locked` | 23f |
| `crates/starvizion/src/size_lock.rs` | `Chain`: what the chain shows and says; `click`, `set_number`, `set_formula`, `settle`, `largest`: what the lock does. The boxes and the StarCalc text set an Engram's numbers through it; a Synapse does not | 23f |
| `crates/starvizion/src/engram_formulas.rs` | `EngramFormulas::reads`, through other formulas too, and `is_wrong` | 23f |
| `crates/starvizion/src/engram_rows.rs`, `number_box.rs` | `EngramRows::chain`, `paint_chain`; `show_following`: a box that is only shown | 23f |
| `crates/starvizion/src/engram_starcalc.rs`, `starcalc_area.rs` | `size_line`, `with_sizes`, `Typed::text`: only the changed line of a locked size counts, and the other follows; `keep_cursor` | 23f |
| `crates/starcalc/src/copies.rs` | The text of the Multiplier box: `copy_blocks`, `CopyBlock`, `CopyCount`, `MOST_COPIES`, its mistakes (`CopiesErrorKind`); `rename_copied`, `rename_in_copies` | 20 |
| `crates/starcalc/src/synapse.rs`, `context.rs`, `functions.rs` | `SynapseBuilder::add_copies` and `add_copy_line`, `CopyTarget`, `CopyOf`, `CompiledSynapse::state_with_copies`, `SynapseState::copy_line`: lines run once for each copy; the six reserved words; `spread()` | 20 |
| `crates/model/src/synapse.rs`, `database/upgrades/0021__copies.sql` | `Copies`: the switch and the text | 20 |
| `crates/starvizion/src/multiplier.rs` | `Plan`: what each line gives its Engram, or what is wrong with it; `Status`; `box_names`, `follow_names`; what a button writes (`with_block`, `with_word`), `indented` | 20 |
| `crates/starvizion/src/synapse_step.rs`, `vizlet_picture.rs` | `with_copies`: a copied Engram comes in once for each copy; `Step::copies_failures`; `DrawnEngram::offset` | 20 |
| `crates/starvizion/src/graph_editor/copies_box.rs`, `node_panel.rs` | Copies on the node and in Selected Node; `pieces::button`, shared with the plugins' items | 20 |
| `crates/model/src/kinesis.rs`, `glia.rs`, `database/upgrades/0022__effects_by_value.sql` | Effects start at no effect; `Kinesis::leave_same_way`; a switch waits for no other. `Graph` folds a new Glia's groups | 17a |
| `crates/starvizion/src/effects.rs`, `synapse_step.rs` | `Effects::of` goes by the values; `Effects::over`: the later Synapse's effects, and what goes through from the earlier one; the same for the shadow | 17a |
| `crates/starvizion/src/synapse_rows.rs`, `graph_editor/synapse_node.rs` | `PropertyRow::only_here`, `set_only_here`: a plain value on a Kinesis's or Glia's row, for that Synapse only, with its × | 17a |
| `crates/model/src/gradient.rs`, `glia.rs`, `database/upgrades/0023__glia_gradient.sql` | `Gradient`, `GradientStop`, `GradientKind`, `StopAt`: the Glia's gradient, its middle stops in the order they were added; `Look::color` is one colour | 17b |
| `crates/starvizion/src/gradient_bar.rs`, `glia_rows.rs` | The bar with its stops; GRADIENT on the Glia; `colour_picker::pick`, the picker for anything drawn | 17b |
| `crates/render/src/gradient.rs`, `layer.rs` | Linear at any angle, radial, and on words (`apply_to_words`) | 17b |
| `crates/starvizion/src/synapse_step.rs`, `vizlet_picture.rs` | `DrawnEngram::gradient`: the one nearest the NeuroNode; `paint` mixes it into the drawing's colour by its amount | 17b |
| `crates/model/src/gradient.rs`, `glia.rs`, `database/upgrades/0024__gradient_in_synapse.sql` | `GradientProperty`: each part by its name in formulas; a stop's lasting number (`StopAt::Middle`); `FIELD_GRADIENT`, the one switch; `is_glia_property`, `Glia::properties` | 17c |
| `crates/starvizion/src/synapse_check.rs`, `synapse_step.rs` | `FieldKind::Gradient`; `glia_gradient`: the Glia's gradient with what the Synapse drives | 17c |
| `crates/starvizion/src/synapse_rows.rs`, `gradient_bar.rs`, `graph_editor/synapse_node.rs` | `gradient_on` and `set_on_bar`; `Editing`, what a bar lets the user change; the group GRADIENT on a Synapse, which folds | 17c |
| `crates/starvizion/src/graph_editor/synapse_editor.rs`, `synapse_preview.rs`, `editor_tab.rs` | `SynapseEditor`: the tab, its tiles, its node and live values; `Preview`; `EditorTab::Synapse`, `LeftPane::Attached` | 25a |
| `crates/starvizion/src/runtime.rs`, `synapse_step.rs`, `vizlet_picture.rs` | `Runtime::preview`: one Synapse and what feeds it, in a `Runtime` of its own; `Runtime::row`, `RowNow`; `extent`, for Close up | 25a |
| `crates/starvizion/src/synapse_starcalc.rs`, `graph_editor/synapse_text.rs` | The Synapse as one text: `text` writes it, `read` takes it apart, `apply` puts it in, `errors`, `pieces`; `SynapseText` keeps it between frames | 25b |
| `crates/starvizion/src/starcalc_area.rs` | Gaps, `‹value›`; a piece for a line of its own only (`Piece::inside` is `None`); `select` | 25b |
| `crates/starvizion/src/runtime.rs`, `synapse_check.rs`, `synapse_rows.rs`, `crates/starcalc/src/functions.rs` | `Runtime::variable`, `Runtime::copy_line`; `formula_messages`; `take_rows_off`; `functions`, every function with its `Arity` | 25b |
| `crates/starvizion/src/graph_editor/all_formulas.rs`, `synapse_text.rs`, `starcalc_area.rs` | ALL FORMULAS: `Entry`, `Is`, `Asked`; the two tabs; `pieces_at_right`, `take_dragged`, `at_the_end` | 25c |
| `crates/starvizion/src/graph_editor/try_it.rs`, `signal_table.rs`, `synapse_step.rs`, `plugins.rs`, `youtube_chat.rs` | `TryIt`; `TriedSignals`, `Readings::tried`; `Trial`, a plugin apart from the real one; `Chat` | 25c |
| `crates/starvizion/src/runtime.rs`, `vizlet_picture.rs` | `Runtime::play_again`, `hide`, `is_hidden`; `Picture::hide` | 25c |
| `crates/starvizion/src/input_sources.rs`, `devices.rs`, `graph_editor.rs`, `synapse_rows.rs`, `pieces.rs` | `show_with_signals`, `DraggedInput::Signal`; `node_of`; `drop_input` for a Signal, `drop_formula`; `put_piece`; `button`, moved from `canvas_row.rs` | 25c |
| `crates/model/src/glia.rs`, `database/upgrades/0025__glia_glow.sql` | `Glia::outer_glow`, `outer_glow_colour` (`None` is the drawing's own), `outer_glow_size`; `FIELD_OUTER_GLOW`, `FIELD_OUTER_GLOW_COLOUR`, `FIELD_OUTER_GLOW_SIZE`; `Section::OuterGlow` (named so since 18d). The glow and edge fields of `Look` and `Slots::glow` went | 18a |
| `crates/starvizion/src/gpu_effects.rs`, `own_window.rs` | `split`: which shapes have soft effects; `GpuEffects`: those effects on the graphics card, OpenGL (*the marks and the glows anew in 18e*). `Effects` in `own_window.rs` makes it when something first has any | 18a, 18b |
| `crates/render/src/layer.rs` | `Part`, `paint_part`: a layer's shadow and its drawing apart | 18a |
| `crates/starvizion/src/synapse_step.rs`, `vizlet_picture.rs` | `glia_soft_effects`, `nearest_soft_effects`; `SoftEffects` with `Glow`, `InnerGlow` and `Soft`, `DrawnEngram::soft`, `Picture::soft`, `Picture::runs`: the drawings that share them | 18a, 18b |
| `crates/starvizion/src/glia_rows.rs` | `alpha`: where a colour row's alpha is set | 18a |
| `crates/model/src/glia.rs`, `database/upgrades/0026__glia_soft_effects.sql` | `Glia::edge_fade`, `inner_glow` with its colour and size, `shadow_blur`, `blur` and their `FIELD_` names; `Section::InnerGlow`, `Section::Blur` | 18b |
| `crates/starvizion/src/glia_rows.rs` | `SOFT_SIZES` | 18b |
| `crates/model/src/glia.rs`, `database/upgrades/0027__outer_glow.sql` | `GLIA_GROUPS`: the groups and their properties in the one order; `glia_properties`, `GliaProperty`; `Section::EdgeFade`. `GLIA_PROPERTIES` went | 18d |
| `crates/starvizion/src/glia_rows.rs`, `synapse_step.rs` | `GliaRows::group`: any group, in place of a function for each; `GLOW_AMOUNTS` ends at 1; `STRONGEST_GLOW` | 18d |
| `crates/render/src/layer.rs`, `figure.rs` | `Part::Silhouette`, `Part::Inside`: the shape the glows go by; `Layer::shown_opacity`; `Figure::inside`, `whole_lines`, `has_lines` | 18e |
| `crates/starvizion/src/vizlet_windows.rs` | `paint_picture`: a picture with the marks that `gpu_effects.rs` needs | 18e |
| `crates/starvizion/src/gpu_effects.rs`, `own_window.rs` | `Mark`, `mark`, `split` into `Run`s of `Drawing`s; `batches`: Engrams whose light does not meet; `Needs`: which pictures the effects need, in place of `needs_edges`; `Together`: glows with an edge fade or a blur | 18e |
| `crates/starvizion/src/engram_rows.rs` | `FILL_ALPHA_HELP`, the tooltip of Fill alpha | 18e |
| `crates/starvizion/src/off_screen.rs` | `OffScreen`: a thread that draws pictures with soft effects and gives them back as images; `View`, which part of a picture and how large | 18c |
| `crates/starvizion/src/gpu_effects.rs`, `own_window.rs` | `Effects`, moved from `own_window.rs`, with `paint` for a window or a `Target`, a picture that is read back; `Host::open_hidden`, the window never shown; `Gl::with_current` | 18c |
| `crates/starvizion/src/graph_editor/synapse_preview.rs`, `still.rs`, `vizlet_picture.rs` | `Softened`: the preview's image, one drawn at a time; `draw_soft`, a card's; `SoftEffects::enlarged` | 18c |
| `crates/model/src/engram.rs`, `preset.rs`, `database/upgrades/0028__grid.sql` | `Shape::Grid` with `GridStyle` and `GridSize`, and its four presets; `Engram::uses_setting`, `used_settings`, `fills_window`; `drive_option`, `set_option` for a Synapse, which leaves the switches | 24 |
| `crates/render/src/form.rs`, `figure.rs` | `Form::Grid`, `Grid`, `GridPattern`; `Dot`; `Polyline::strength`: a line fainter than the others | 24 |
| `crates/starvizion/src/vizlet_picture.rs` | `sized_grid`: a Grid as big as its window, or its box | 24 |
| `crates/streaming/src/turns.rs` | `Turns`: the events of one kind that arrived, and whose turn it is at a time, for a number of seconds each. In `crates/youtube` until slice 32a | 21, 32a |
| `crates/youtube/src/feed.rs` | `ChatFeed`: its fields asked for with the seconds each event shows; `superchat.waiting`, `superchat.colour`, `membership.waiting`; Super Chats in `History` | 21 |
| `crates/starvizion/src/plugins.rs` | `Plugin::value` and `is_changing` take the node, not one number, so an item can depend on another's: `showing_seconds` | 21 |
| `crates/model/src/vizlet.rs`, `database/upgrades/0029__window_outline.sql` | `WindowSettings::outline`: the line around the window's edge | 26c |
| `crates/starvizion/src/main_screen.rs` | `free_area`: the main monitor without a taskbar or panel, in egui points, asked of Windows or the X server | 26c |
| `crates/starvizion/src/new_vizlet_place.rs` | `place`: where the next new Vizlet's window opens; `NEW_SIZE` | 26c |
| `crates/starvizion/src/vizlet_windows.rs`, `graph_editor/window_controls.rs`, `window_panel.rs` | `Frame::outline`, `paint_outline`; `Switch::Outline`; the checkbox and `OUTLINE_HELP` | 26c |
| `crates/starvizion/src/graph_editor.rs`, `app.rs` | `take_new_vizlet_asked`, in place of `take_created`: the app makes the Vizlet, as it knows the screen; `place_of_new_vizlet`, `MainWindowLink` | 26c |
| `crates/starvizion/src/graph_editor/duplicate.rs` | `duplicate`: copies of nodes, wired as their originals; Ctrl+D, a node's right-click menu, the button in Selected Node | 38 |
| `crates/starvizion/src/synapse_rows.rs` | `swap_signal`: another Signal in the place of one, on every row it is on; `shift`: moves what a Synapse draws, in that Synapse only | 38 |
| `crates/starvizion/src/graph_editor/synapse_node.rs`, `graph_editor.rs` | `swapped`, `swap_at`: the drop on a Signal's name; `plug_input`: a Signal from Input sources, its device's node added if missing | 38 |
| `crates/model/src/graph.rs`, `synapse.rs` | `Graph::show_like`: the size, folds and rows shown of another node; `Synapse::add_object_above` | 38 |
| `crates/starvizion/src/button_values.rs` | `ButtonValues`: a row's Released and Pressed value, what they start with, and how they are written into the formula and read back | 39a |
| `crates/starvizion/src/synapse_rows.rs` | `PropertyRow::values`, `now` and `numbers`: the two values, what the node has and what the box takes; `set_values` | 39a |
| `crates/starvizion/src/graph_editor/synapse_node.rs` | `values_lines`: Released and Pressed under a row a button drives, in place of Off = and On = | 39a |
| `crates/starvizion/src/when_pressed.rs` | `Effect`: the six effects of WHEN PRESSED; `state`, `turn_on`, `turn_off`, `plug`: read from and written into the Synapse's formulas | 39b |
| `crates/starvizion/src/graph_editor/when_pressed_box.rs` | The group on the node: its row, `Pictures` of Released and Pressed, the six buttons, and the Glia or Kinesis an effect adds | 39b |
| `crates/starvizion/src/graph_editor.rs`, `graph_view.rs` | `drop_off_row`: a button let go on a Synapse beside its rows; `PinRole::WhenPressed`, `DropEdit::WhenPressed` | 39b |
| `crates/model/src/engram.rs`, `graph.rs` | `Engram::has_inside`; `Section::WhenPressed` | 39b |
| `crates/starcalc/src/functions.rs`, `context.rs`, `synapse.rs` | `pick()`; `PRESSED`, the line of the Multiplier box that a property row can read, for which the box is worked out before the rows | 40a |
| `crates/starvizion/src/many_buttons.rs` | What StarVizion writes in the Multiplier box for many buttons, and reads back: `write`, `follow_lost`, `turn`, `clear`, `only_one`, `is_picking` | 40a |
| `crates/starvizion/src/when_pressed.rs` | `buttons_on`, `read_by`, `follow_lost_button`; `plug` takes any number of buttons | 40a |
| `crates/starvizion/src/graph_editor/device_node.rs`, `pieces.rs`, `graph_view.rs` | `pull_off_all`, `pieces::pull_off`: the piece on BUTTONS and on each group; `Piece::Buttons`, `DropEdit::Buttons` | 40a |
| `crates/starvizion/src/graph_editor/when_pressed_box.rs` | `button_list`: "24 buttons", which unfolds; `turn_with_the_ring` | 40a |
| `crates/starvizion/src/arrangement.rs`, `many_buttons.rs` | `Arrangement` and its `Kind`: Ring, Row, Column, Grid, as formulas and read back; `arranged`, `arrange`, `turn`, `stop_turning` | 40a |
| `crates/starvizion/src/graph_editor/arrange_box.rs` | Arrange in WHEN PRESSED | 40a |
| `crates/starvizion/src/graph_editor.rs`, `device_node.rs`, `wires.rs` | `folded_wires`, `drawn_as_one`, `drop_repeated`: one wire for buttons folded away | 40a |
| `crates/starvizion/src/button_blocks.rs` | `Blocks`, `Block`: the blocks for buttons in the Multiplier box, one for each Engram, read and written; `Placed`, `Turned`: by formula, a value for each, or the user's | 40b |
| `crates/starvizion/src/each_button.rs` | `read`, `change`, `set_units`: the place, the angle and the Engram of each button, without a window | 40b |
| `crates/starvizion/src/graph_editor/buttons_tab.rs` | BUTTONS in a Synapse's editor: `ButtonsTab`, `View`, `Asked` | 40b |
| `crates/starvizion/src/when_pressed.rs` | `show_on`: what the effects need on an Engram that gets its first button | 40b |
| `crates/starvizion/src/graph_editor/place_buttons.rs` | `Marker`, `Placing`: Place buttons in the preview, the box of each button, dragging it, and the handle that turns it | 40b |
| `crates/starvizion/src/graph_editor/synapse_preview.rs` | `Run`: a Vizlet run for the preview; a second one is the Vizlet behind the buttons, without this Synapse's drawing | 40b |
| `crates/starvizion/src/runtime.rs`, `synapse_step.rs`, `vizlet_picture.rs` | `Runtime::preview_window`; `copies`: which copy is which button's; `boxed`: the box around a drawing, also a hidden one | 40b |
| `crates/starcalc/src/functions.rs`, `compile.rs`, `evaluate.rs` | `spin()`, with an angle for each call in `Memory`, and `deadzone()` | 22c |
| `crates/starvizion/src/synapse_starcalc.rs` | `help`: a sentence on hover for a function whose name does not say enough | 22c |
| `crates/model/src/glia.rs`, `database/upgrades/0030__glia_blend_tint_pulse.sql` | `BlendMode`; `Glia::blend_mode`, `tint_amount`, `tint_colour`, `pulse_amount`, `pulse_speed`, `flicker`; `FIELD_BLEND_MODE` and the five others; `Section::Tint`, `Section::Pulse` | 19 |
| `crates/starvizion/src/gpu_effects.rs`, `vizlet_windows.rs` | `Mark::Blend`, `Blended`: an Engram that is mixed with what is behind it; `draw_blended`, `mix`; `paint_soft` | 19 |
| `crates/starvizion/src/vizlet_picture.rs`, `effects.rs`, `synapse_step.rs` | `SoftEffects::blend`; `Tint`, `DrawnEngram::tint`; `Dimming`, `Pulse`, played by `Player`; `glia_tint`, `glia_dimming` | 19 |
| `crates/starvizion/src/graph_view.rs`, `graph_editor.rs`, `pieces.rs` | `ATTACH`, `PinRole::Socket` and `DropEdit::Attach`: the one drop zone, in place of `DropEdit::AddPin` and the sockets; `attach`: where each kind goes; `show_zone`, `PieceLook::over` | 41 |
| `crates/starvizion/src/synapse_rows.rs`, `theme.rs` | `where_it_goes`: what a refused piece is told; `Palette::attach` | 41 |
| `crates/model/src/graph.rs`, `crates/starvizion/src/graph_editor/copies_box.rs`, `engram_node.rs` | `Section::Copies`; `copies_title`; `fold_line_of`: a folding title with anything on it | 41 |
| `crates/model/src/gradient.rs`, `database/upgrades/0031__gradient_over.sql` | `GradientOver`, `Gradient::over`, `GradientProperty::Over`; `option` and `set_option`: a gradient's lists by the names formulas have | 17d |
| `crates/render/src/gradient.rs`, `layer.rs` | `Gradient::over`: a box of the window it lies over; `apply_to_words_in_window`; `Placed::in_window`: where a letter ends up | 17d |
| `crates/starvizion/src/vizlet_picture.rs`, `glia_rows.rs` | `Colouring`: what a Glia lays over a drawing's colours, with the window's size; the buttons of Stretch over | 17d |
| `crates/starvizion/src/graph_editor/duplicate.rs`, `graph_editor.rs`, `app/user_library.rs` | Save to Library in a node's menu; `take_save_asked`; `say_done`: a line above the graph for what went well, without the ⚠ | 42a |
| `crates/model/src/plugin_node.rs`, `graph.rs`, `database/upgrades/0032__plugin_triggers.sql` | `TriggerId`, `PluginNode::triggers`: the items with a piece of their own; `Port::Trigger`, `Graph::trigger_at` | 43a |
| `crates/starvizion/src/plugins.rs`, `app.rs` | `triggers`: which items of a description are; `with_triggers`: pieces for those a node lacks; `read_by` without the ones wired in, `switched_on` with them; `first_number`, `input_name`: the name of a trigger's input | 43a |
| `crates/starvizion/src/graph_editor/plugin_node.rs`, `graph_view.rs` | `trigger_pieces`, `TriggerPlace`: the piece at the end of a Showing's row, and where its wire starts without one; `plugin_pins` | 43a |
| `crates/starvizion/src/signal_table.rs`, `graph_editor/try_it.rs`, `buttons_tab.rs` | `TriedSignals::hold_trigger`; `is_pressed` of a button or a trigger; `IsPressed` | 43a |
| `crates/provider-api/src/lib.rs`, `crates/youtube/src/description.rs`, `feed.rs` | `Pick`, `Item::picks`: the kinds of event a Showing can be set to; YouTube's seven tiers; `ChatFeed::pick`: which one the event on the screen is; the history without Super Chats | 43b |
| `crates/model/src/plugin_node.rs`, `database/upgrades/0033__plugin_picks.sql` | `PluginNode::is_picked`, `set_picked`: the picks switched off | 43b |
| `crates/starvizion/src/plugins.rs`, `graph_editor/plugin_node.rs` | `YouTube::is_picked`: a Showing stays off for a tier that is off; `pick_row`: the squares | 43b |
| `crates/sound` | `Sound`: a file that was read to its end; `SoundError`: why one cannot play; `Speaker`, `Playback`: the thread that plays them | 44a |
| `crates/model/src/engram.rs`, `sound_file.rs`, `database/upgrades/0034__audio.sql` | `Shape::Audio`, `Engram::is_drawn`, `sound_file`; `SoundFile`: a name in the `sounds` folder, never a path | 44a |
| `crates/starvizion/src/sounds.rs`, `folders.rs` | `Sounds`: chooses, copies and checks the files, Listen, and the Problems about them; `Folders::sounds` | 44a |
| `crates/starvizion/src/engram_rows.rs`, `vizlet_picture.rs`, `app.rs` | `sound_rows`; `sound_sign`: the loudspeaker; `keep_sounds`: which files are read, and when again | 44a |
| `crates/starvizion/src/runtime.rs`, `plugins.rs`, `synapse_step.rs` | `Runtime::sounds_due`, `Cue`: which Audios an event plays now; `Plugins::event`, `EventNow`: whether it is a new one; `Step::sounds` | 44b |
| `crates/starvizion/src/sounds.rs`, `settings_dialog.rs`, `app.rs` | `Sounds::play`, `play_only_in`, `set_volume`; `AppSettings::volume`, `is_muted`; the mute button of `top_bar` | 44b |
| `crates/starvizion/src/when_pressed.rs`, `many_buttons.rs` | `silent_sounds`: the Audios nothing plays; `copy_for_buttons`: copies for buttons that came while there was only a sound; `top_drawn` | 44b |
| `crates/model/src/graph.rs` | `Cortex`, `CortexId`, `Graph::add_cortex`, `cortex_of`, `rename_cortex`, `ungroup`, in place of `Group` | 34a |
| `crates/starvizion/src/graph_editor/selection.rs`, `stack.rs` | `Selection`, `Click`: the selected nodes; `drag_box`, `take_moves`: the box, and dragging several; `Stack::touching` | 34a |
| `crates/starvizion/src/graph_editor/cortex.rs`, `node_panel.rs`, `theme.rs` | `make_cortex`, `cortex_frames`, `parts`: Make Cortex, the open frame, what Selected Node says; `Palette::cortex` | 34a |
| `crates/model/src/cortex.rs`, `database/upgrades/0035__cortex_size.sql` | `Graph::close_cortex`, `open_cortex`, `move_cortex`, `resize_cortex`, `closed_cortex_of`; `ways_out`, `WayOut`: what passes a Cortex's edge | 34b |
| `crates/starvizion/src/graph_view/closed_cortex.rs`, `graph_view.rs` | `CortexView`: the names and hints of the box's pieces; `PinRole::Into`, `PinRole::Out`; `sync` with the closed ones as boxes, `sync_all_open` without | 34b |
| `crates/starvizion/src/graph_editor/cortex_box.rs`, `synapse_preview.rs`, `runtime.rs` | The box: Expand, its pieces, `CortexPictures`, what is in it, opening on a drop; `Run::paint_as_image`; `Draws`: what `Runtime::preview_of` runs | 34b |
| `crates/model/src/cortex.rs`, `library.rs`, `replacement.rs` | `WholeCortex`, `Graph::whole_cortex`: a Cortex by itself; `ways_in`, `WayIn`: the wires in and the empty places; `with_former_of`: a device copied to another graph | 34c |
| `crates/starvizion/src/graph_editor/duplicate.rs`, `copy_paste.rs` | `Originals::copy_to`, `Copies`: copies of nodes, on the same graph or another; `Copied`: what Copy took; Copy, Paste and their menus | 34c |
| `crates/starvizion/src/graph_editor/stack.rs` | `raise_selected`: a selected node goes in front of the others | 34c |
| `crates/model/src/user_library.rs`, `database.rs`, `database/upgrades/0036__templates.sql` | `Template`, `TemplateSummary`; `Database::templates`, `templates_number`, `replace_templates`: the section of its own | 29 |
| `crates/starvizion/src/templates.rs`, `storage.rs` | `NUMBER`, `all`: the eight templates, and which set they are; `picture`: one with example values; `up_to_date_templates`: replaces those of another number at the start | 29 |
| `crates/starvizion/src/library_panel.rs`, `app/user_library.rs`, `new_vizlet_place.rs` | `template_vizlets`: their cards and what they need; `use_vizlet`: where a copy opens; `place`, `area`: also for windows of other widths | 29 |
| `crates/model/src/backup.rs`, `database/for_backup.rs` | `Backups`: makes today's or the user's own, removes the oldest automatic ones, lists them; `copy_of_the_users`: the database without the templates; `sounds_used` | 37a |
| `crates/model/src/sound_folder.rs`, `autosave.rs` | `add_sound`: puts a file in the `sounds` folder, out of `take` in `sounds.rs`; `remove_unused_sounds`; `Autosave::save_now` | 37a |
| `crates/starvizion/src/backups.rs`, `settings_dialog.rs`, `storage.rs`, `folders.rs` | `BackupMaker`: the thread that makes them, and the Problem about one that failed; `backups_section`, `AppSettings::backups_kept`; `clear_up`; `Folders::backups` | 37a |
| `crates/model/src/backup/opened.rs` | `OpenedBackup`: a backup checked and opened, `contents`, `take` for one thing with its sounds, `take_everything`; `ReadyDatabase` | 37b |
| `crates/model/src/database.rs`, `library.rs`, `user_library.rs` | `Database::replace`, `remove`, `check_is_ours`, `rename_sounds`; `Library::add_old` and `UserLibrary::as_new`: something as it once was, beside what is there | 37b |
| `crates/starvizion/src/backup_page.rs`, `backups.rs`, `settings_dialog.rs` | The page about one backup; `Wanted`, `Taken`, `Opened`: what is asked of the thread and what it hands back; `SettingsAction` | 37b |
| `crates/starvizion/src/app/put_back.rs`, `device_names.rs`, `card_pictures.rs` | Putting it where it goes; `start_over`: the app with another database; `DeviceNames::take_over`; `CardPictures::give` | 37b |
| `crates/model/src/user_library.rs`, `cortex.rs`, `library.rs` | `Saved::Cortex`, `SavedCortex`, `SavedKind::Cortex` (the word `cortex`); `PartCounts`: how many nodes of each kind are in one; `WholeCortex::copy`, its parts with ids of their own; `Library::insert_part` | 35 |
| `crates/model/src/database/read.rs`, `write.rs` | `graph_rows` in both: the nodes, wires and Cortexes of an item, for a Vizlet and for a saved Cortex | 35 |
| `crates/starvizion/src/graph_editor.rs`, `copy_paste.rs`, `cortex.rs` | `ToSave`: a node or a Cortex; `GraphEditor::add_cortex`, `Document::add_whole`: one on a graph, for Paste and the Library; `counted`: the pieces and words for its parts | 35 |
| `crates/starvizion/src/app/user_library.rs`, `library_panel.rs`, `pieces.rs` | `save_from_graph`, `save_cortex`, `picture_of_cortex`, `use_cortex`; the filter Cortexes and its card; `paint_nib` | 35 |
| `crates/starvizion/src/graph_editor/loose_nodes.rs`, `copy_paste.rs`, `duplicate.rs` | `LooseNodes`: nodes taken with Copy, with the Signals of their devices and what the Vizlet showed of them; `put`: them on a graph. `Copied` is a Cortex or these; `Copies::draw_like` | 42b |
| `crates/model/src/graph.rs` | `Graph::only`: a graph with some of its nodes and the wires between them | 42b |
| `crates/model/src/graph.rs`, `database/upgrades/0037__no_neuronodes.sql` | `Graph::layers`: the Synapses and Engrams plugged into the Vizlet, the front one first; `add_layer` (the rule of D74), `move_layer`, `remove_layer`, `set_layers`. NeuroNodes taken out of a database from before | 48 |
| `crates/model/src/cortex.rs`, `crates/starvizion/src/graph_view.rs` | `WayOut::Vizlet`: a drawing in a Cortex that is on the Vizlet's list; `PinRole::Layer`, `PinRole::LayerSocket`, `DropEdit::Layer`, `Unwire::Layer`: the Vizlet node's lines | 48 |
| `crates/starvizion/src/graph_editor/duplicate.rs` | `Copies::show_like`: a copy on the Vizlet's list, just in front of its original | 48 |
| `crates/model/src/area.rs`, `database/upgrades/0038__synapse_area.sql` | `Area`, `Length`, `Anchor`: the size and place set on a Synapse; `AREA_PROPERTIES` | 47 |
| `crates/starcalc/src/context.rs`, `synapse.rs` | `SynapseArea`, `AreaPart`: `SynapseWidth` and the others, and the four formulas that are worked out first and cannot read them | 47 |
| `crates/render/src/cut.rs`, `layer.rs` | `Cut`: a shape with straight sides that a `Layer` is not drawn outside of | 47 |
| `crates/starvizion/src/synapse_area.rs`, `placement.rs`, `synapse_step.rs`, `vizlet_picture.rs` | `PlacedArea`: where a Synapse draws, always inside its Vizlet; `Sizes`: it and its Vizlet, for the buttons; `Laid`; `Lies`; `Runtime::area` | 47 |
| `crates/starvizion/src/gpu_effects.rs`, `vizlet_windows.rs` | `Mark::Apart`, `Mark::Together`, `draw_apart`: drawings with soft effects in a picture of their own, which is cut and mixed | 47 |
| `crates/starvizion/src/area_rows.rs`, `synapse_rows.rs`, `graph_editor/synapse_node.rs`, `synapse_preview.rs`, `node_panel.rs` | The four rows (`NodeOf::Synapse`), the Anchor, DRAWING SIZE AND PLACE, the line of the Vizlet's size, the dashed line in PREVIEW | 47 |
| `crates/starvizion/src/button_blocks.rs`, `engram_rows.rs` | `Blocks::read_in`: places in parts of the Synapse, also out of a box that has them in parts of the Vizlet; `Edge`: whose edge words wrap at | 47 |
| `crates/starvizion/src/graph_editor/place_synapse.rs`, `synapse_preview.rs` | `boxes`, `Dragging`: the Synapse's size and place set and dragged in its preview; `Changed`: what was asked for there | 49 |
| `crates/starvizion/src/synapse_area.rs` | `Held`, `PlacedArea::dragged`: the numbers that a drag makes | 49 |
| `crates/starvizion/src/when_met.rs` | `Apart`: where two nodes have not met on a Synapse, and what follows once they do: the first text of a Text canvas (50a), the Kinesis's rows folded (50b) | 50a, 50b |
| `crates/streaming/src/` | What YouTube and Twitch share: `Feed` (how the app reads both), `ChatLines` (the latest line and the history), `items` (the words for what every kind of event has) | 32a |
| `crates/twitch/src/` | Twitch: its `Event`s, the `ChatFeed` that keeps them, and its description | 32a |
| `crates/twitch/src/connection.rs`, `stream.rs`, `api.rs`, `message.rs` | The Twitch thread; signing in and keeping the connection open; what is asked over the web; how an `Event` is read. `stream/tests.rs` has a pretend Twitch | 32b |
| `crates/streaming/src/seen.rs` | `Seen`: which messages were shown already, for YouTube and Twitch | 32b |
| `crates/streaming/src/mixed_chat.rs`, `crates/starvizion/src/mixed_chat.rs` | `MixedChat`: the chats of both platforms as one, and its description; `StreamingChat`: its `Control` and made-up lines. `Streams::mix` hands it the lines | 32c |
| `crates/model/src/archive.rs` | `ArchiveError` and what a backup and an exported file share: writing and reading the zip, its database and its sounds | 36 |
| `crates/model/src/exported.rs`, `database/for_export.rs`, `replacement.rs` | `ItemFiles`: `export` and `import`; `file_name_for`; `open_from_outside`: a database from anybody, checked and brought up to date; `forget_which_devices`: without serial numbers and ports | 36 |
| `crates/render/src/stacked.rs`, `layer.rs` | `stacked`: the letters of a laid-out text put under each other; `Primitive::Text::stacked` | 46 |
| `crates/starvizion/src/direction_row.rs` | The five picture buttons of a Text's Direction, and the arrows of Lines grow | 46 |
| `crates/starvizion/src/vizlet_picture.rs` | `Written`: the quarters a Text's line and its letters are turned by | 46 |
| `crates/model/tests/files/` | A file from each version that changed what is in it. Every later version has to import them | 36 |
| `crates/starvizion/src/exchange.rs`, `app/share.rs` | `Exchange`: the thread for the files, and the system's window to choose one; where what is imported goes, dropped files, and the line that says how it went | 36 |
| `crates/starvizion/src/example_picture.rs` | A card's picture with made-up values, for templates (out of `templates.rs`) and for what is imported | 36 |
| `crates/starvizion/src/browser.rs` | `open`: a page in the user's own browser | 32b |
| `crates/starvizion/src/twitch_chat.rs`, `streams.rs` | `TwitchChat`: Twitch's made-up events and its `Control`; `Streams`: the plugins built in, in one place | 32a |
| `crates/starvizion/src/graph_editor/row_groups.rs` | The groups of a Synapse's rows under the bars of their nodes; `PropertyRow::group` in `synapse_rows.rs` | 50b |
| `crates/starvizion/src/graph_editor/template_list.rs`, `card.rs` | `Templates`, `button`: + New Vizlet from template and its list; `paint_poster`: a card's picture at any size | 30 |
| `crates/starvizion/src/app/user_library.rs` | `use_template`; `could_not_read`: said above the graph too | 30 |
| `crates/starvizion/src/vizlet_picture.rs` | `along_the_text`: the room a Text has along its own direction; `text_box` with the right end as a pivot; `Lies` without the window's place | 45 |
| `crates/render/src/layer.rs`, `cut.rs` | `Placed::cut_lines`, `cut_row`: a line that goes by is cut at its Text's box; `LineScroll` without `room` | 45 |
| `crates/starvizion/src/effects.rs` | `past_last_line`: what is new in a text whose beginning changed | 50a |
| `crates/starvizion/src/graph_editor/canvas_row.rs`, `plugins.rs`, `synapse_rows.rs` | Items added by a click, `button_label`, the space before an item | 50a |
| `crates/starvizion/src/graph_editor.rs` | `name_of_new_shape`: the name of a new Engram follows its shape | 50a |
| `crates/model/src/holoframe.rs`, `switched_on.rs` | `HoloFrame`: a name and its Vizlets in order; `SwitchedOn`: which Vizlets and HoloFrames are on, who turned each Vizlet on (`TurnedOnBy`, until D125), and what goes off with a HoloFrame. `Library` has all HoloFrames | 31a |
| `crates/starvizion/src/holoframe_cards.rs`, `app/holoframes.rs` | `HoloFrameCards`: the HoloFrames column, its cards and chips, and where a `DraggedVizlet` can be dropped; `HoloFrameAction` and what each does, with Undo. Its tests are in `app/tests/holoframes.rs` | 31a |
| `crates/starvizion/src/graph_editor/holoframe_editor.rs`, `editor_tab.rs` | `HoloFrameEditor`: the tab, its nodes and lines; its left pane is in `holoframe_pane.rs` since 31e; `EditorTab::HoloFrame`, `LeftPane::HoloFrame` | 31b |
| `crates/model/src/holoframe.rs`, `switched_on.rs` | `HoloFrameNode` and the place of each node; `SwitchedOn::put_into` and `taken_out_of` (until D125): a Vizlet taken out stays on | 31b |
| `crates/starvizion/src/window_panel.rs` | `member_of`: the list of HoloFrames in the Vizlet Window tab | 31b |
| `crates/model/src/holoframe.rs`, `library.rs`, `user_library.rs` | `WholeHoloFrame`: a HoloFrame with all its Vizlets, and `copy`; `Library::whole_holoframe`, `add_vizlets_of`; `Saved::HoloFrame`, `SavedSummary::pictured`: whose pictures a card shows | 31c |
| `crates/model/src/database/upgrades/0042__inside_a_holoframe.sql` | `items.inside` and `name_inside`: the Vizlets that belong to a saved HoloFrame, which go with it | 31c |
| `crates/model/src/backup/opened.rs` | `OpenedBackup::take_holoframe`, `TakenHoloFrame`: one HoloFrame out of a backup, with the Vizlets that are gone | 31c |
| `crates/starvizion/src/app/whole_holoframes.rs` | `with_whole_holoframe`: saving and exporting once all its Vizlets are loaded; using, importing and putting back a HoloFrame. Its tests are in `app/tests/holoframes/whole.rs` | 31c |
| `crates/starvizion/src/new_vizlet_place.rs`, `card.rs`, `templates.rs` | `place_together`: where the windows of a group open; up to four pictures on a card; `HOLOFRAMES`: the two templates | 31c |
| `crates/model/src/switched_on.rs`, `vizlet.rs`, `name.rs` | `SwitchedOn::hidden`: which Vizlets are hidden while HoloFrames say "hide"; `Transition`: None, Fade or Slide, and its seconds; `checked_title`: the rules for a Vizlet's name | 31d |
| `crates/model/src/database/upgrades/0043__transition.sql` | `windows.transition` and `transition_seconds` | 31d |
| `crates/starvizion/src/visible.rs`, `vizlet_windows.rs` | `Visible`: how visible a Vizlet is at a moment, from which its window and its sounds each work out their part; `HoloFrameState`, `hide_holoframe`, `try_transition`; the slide, and a window that lets the mouse through while it is hidden | 31d |
| `crates/starvizion/src/gpu_effects.rs` | `Fading`: leaves only a part of all that was drawn into a window | 31d |
| `crates/sound/src/speaker.rs`, `crates/starvizion/src/sounds.rs` | `Speaker::play_at`: a sound whose level is asked for while it plays; `Sounds::follow` | 31d |
| `crates/starvizion/src/window_panel.rs`, `holoframe_cards.rs` | "Showing and hiding" with Try; Hide and Show, and "ON, hidden". The tests are in `app/tests/holoframes/hidden.rs` | 31d |
| `crates/model/src/show_when.rs`, `holoframe.rs`, `vizlet.rs` | `ShowWhen`, `ShowKind`, `PluginState`: a show/hide trigger, on a Vizlet and on a HoloFrame; the plugins in a HoloFrame and the place of each one's node | 31e |
| `crates/model/src/database/upgrades/0044__show_when.sql` | `show_states`, `holoframe_plugins` and `holoframes.visibility`; `vizlet_modes` removed | 31e |
| `crates/starvizion/src/settled.rs`, `vizlet_windows.rs` | `Settled`: what a trigger says, once it has lasted; `hear_triggers`, `why_hidden`, `HoloFrameState::HiddenByTrigger` | 31e |
| `crates/starvizion/src/plugins.rs` | `states`, `Plugins::is_on`: which items of a plugin are lasting states, and whether one is on | 31e |
| `crates/starvizion/src/show_when_rows.rs`, `window_panel.rs` | The buttons and tick boxes of a trigger; "When to show" | 31e |
| `crates/starvizion/src/graph_editor/holoframe_pane.rs`, `holoframe_editor.rs` | The left pane with plugins and Vizlets; a plugin's node. The tests are in `app/tests/holoframes/triggers.rs` | 31e |
| `.github/workflows/release.yml`, `ci.yml` | A tag `v-X.Y.Z` makes a signed pre-release with both packages; CI runs for branches, and for a tag as part of the release | 51 |
| `packaging/appimage.sh`, `starvizion.desktop`, `starvizion.iss` | The AppImage, and the setup for one user on Windows | 51 |
| `packaging/notices.sh`, `about.toml`, `about.hbs`, `appimage-runtime-licences.txt` | The licence notices in both packages, and the licences StarVizion may contain | 51 |
| `packaging/release-notes.md` | What is new, and how to install: the text of the release. Its first line names the version | 51 |
| `crates/starvizion/build.rs` | The icon, name and version in the program file on Windows | 51 |
| `crates/starvizion/src/window_icon.rs`, `assets/icon` | The icons of StarVizion and of a Vizlet's window (Krondor) | 51 |
| `crates/updates` | `Source`: finds the newest version, downloads it and checks its signature. `Installed`: the AppImage or the setup, and how a new one takes its place | 52 |
| `crates/starvizion/src/updates.rs` | `Updates`: the thread that does it, the steps of an update, and `RestartLink`, which `main` starts at the end | 52 |
| `crates/starvizion/src/update_notice.rs` | The notice in the top bar, and what is new under it. The tests in the whole app are in `app/tests/updates.rs` | 52 |
| `crates/starvizion/src/settings_dialog.rs` | Updates: `look_for_updates` and `beta_versions` | 52 |
| `crates/starvizion/src/text_size.rs`, `settings_dialog.rs` | `TextSize`: the seven sizes and the keys; its buttons in Settings. The tests in the whole app are in `app/tests/text_size.rs` | 54 |
| `crates/starvizion/src/theme.rs` | `main_window_look`: small text of 11 points, in the main window only. `main_window_context` gives tests the same | 54 |
| `crates/starvizion/src/graph_editor/room.rs` | How the panes of the Engram and the Synapse editor share a small window | 54 |

## Open questions

**Three wait for Alan since 2026-12-30,** in [Questions-for-Alan-2026-12-30.md](../decisions/Questions-for-Alan-2026-12-30.md):

1. What the Pivot still does for vertical text. Slice 46 is built as answer A, for Krondor and Alan to try before they decide ([D107](../DECISIONS.md#d107-text-has-a-direction-of-its-own)).
2. Whether a new Text canvas starts with Lines align on Left ([D68](../DECISIONS.md#d68-text-box-and-text-canvas)). No slice waits for it, and none has it yet.
3. Whether a later Synapse's Typewriter, Wave and Scroll long still work on the letters of a text from an earlier one ([D106](../DECISIONS.md#d106-turned-text-has-its-room-along-its-own-direction)). They do until Alan answers, and no slice waits for it.

None on turned text (45), a Synapse's own size (47), copying to another Vizlet (42b) and wired buttons that fold away (40a) any more: Alan answered all six on 2026-12-30, in [Answers-2026-12-30.md](../decisions/Answers-2026-12-30.md).

**On buttons (slices 38 to 40b):** Krondor approved them on 2026-12-28, and all are built. They change what a user sees on a Synapse, as 39b did, so Alan may want a say in answers 2, 3 and 5 of 40a. That wired buttons fold away on a device's node is settled (Alan, 2026-12-30).

None on triggers (slices 43a and 43b, both built) any more: Krondor answered them on 2026-12-29 ([D104](../DECISIONS.md#d104-triggers-sound-and-a-plugin-that-reacts-to-an-event), [D94](../DECISIONS.md#d94-super-chats-and-memberships-take-turns-and-super-chats-are-in-the-chat-history)). None on sound (44a and 44b, both built) either ([D105](../DECISIONS.md#d105-a-sound-is-an-engram-and-its-file-is-starvizions-own-copy)).

None on `spin()` (slice 22c) any more: it is built. Alan answered the three on 2026-12-29, and Krondor what `deadzone()` gives at full stick ([D93](../DECISIONS.md#d93-spin-adds-up-over-time)).

None on the glows (slice 18e) any more: Alan answered both, and the nine picks of its plan, on 2026-12-28 ([D92](../DECISIONS.md#d92-every-engram-has-its-own-glows-and-words-have-both)).

None on the Grid (slice 24) any more: Alan answered both on 2026-12-28 ([D91](../DECISIONS.md#d91-a-grids-cells-and-a-polar-grid-that-fills-the-window)).

Alan answered the earlier ones on 2026-12-24 and 2026-12-25: [D81](../DECISIONS.md#d81-alans-answers-on-the-05-plan).

## The order

**Go through the table row by row, each row from left to right.** Slice numbers are names, not the order. The order is **(ours)**, worked out from what each slice needs. Slice 25 is three sessions, a to c. Round 13a was added on 2026-12-28 (Krondor): its slices all change the Synapse, so they go one after the other, and before the templates (29), which use them. 41, 17d, 42, 43 and 44 joined it on 2026-12-29, from [Alan's and Krondor's requests](../decisions/Requests-2026-12-29.md). Slice 18 is five, and 18c comes last, after 18d and 18e, so that it draws the glows as they will be.

The slices in one row do not depend on each other, so Krondor can also run a row side by side in separate branches. That is optional.

| Round | Branch A | Branch B | Branch C |
|---|---|---|---|
| 1 | 1 Design in the docs | 2 Names and ids | 16 Glow and blur trial |
| 2 | 3 The database, **alone** | | |
| 3 | 4 Engram node | 26 Editor layout | 3a Device nodes |
| 4 | 5 Synapse properties | 8 NeuroNode list | |
| 5 | 3b Choosing another, missing and unplugged devices | 26a Settings and themes, then 26b Problems and Ctrl+F | |
| 6 | 6 Vizlet Width and Height | 10 Text box and canvas | 27 Start screen |
| 7 | 33 Undo and Redo, **alone** | | |
| 8 | 9 Kinesis, then 9a Resizing every node | 22a Formulas on an Engram's values, then 22b Custom formula shape | 28 Library |
| 9 | 13a, then 13b Plugin node | 7a Outline, 7b list settings, 7c colour picker | 11 Kinesis effects, first |
| 10 | 15 Glia | 23a to 23e Engram editor | 12 Kinesis effects, second |
| 11 | 20 Copies | 23f Width and Height lock, then 24 Grids | 17a to 17c Gradient |
| 12 | 14 Plugin items | 25a Synapse editor: tab, live values, preview | 18a, 18b, 18d, 18e, then 18c Glow and blur |
| 13 | 21 Chat history | 25b Synapse editor: StarCalc, then 25c: All formulas, Try it, then 22c `spin()`, then 26c New Vizlets easy to find | 19 Blend modes and the rest |
| 13a | 38 Duplicate a node, then 39a Released and Pressed, then 39b When pressed, then 40a One look for many buttons, then 40b Each button its own place and shape, then 41 One drop zone, and Copies that fold, then 17d Gradient over the Vizlet, then 42a Save to Library in the node's menu, then 43a Triggers, then 43b A trigger only for some Super Chats, then 44a The Audio Engram, then 44b An event plays it, then 42b Copy to another Vizlet | | |
| 14 | 34a Making a Cortex, then 34b The closed box, then 34c Copying a Cortex | 29 Templates | 37a Making backups, then 37b Putting back |
| 15 | 35 Cortexes in the Library | 48 No NeuroNodes, then 47 A Synapse with a size and place of its own, then 49 A size that is one, then 50 A chat that shows at once, then 30 New from template, then 45 Turned text and 46 Text direction | 32a The Twitch plugin, then 32b Twitch live, then 32c Twitch Chat and Streaming Chat |
| 16 | 31a HoloFrames: made, filled, on and off, then 31b The HoloFrame Editor, then 31c HoloFrames in the Library, then 31d Hidden while it runs, then 31e Show/hide triggers | 36 Export and import | |
| 17 | 51 Packages, and a release from a tag, then 52 Updates, then 53 A controller StarVizion may not read, then 54 Text that can be read | | |

**Only when running a row side by side:**

- Each branch has its own copy of the repo folder and its own Claude Code session, told which slice number to do.
- A round starts from the merged result of the round before. Merge one branch at a time and run all the tests after each merge.
- Slices 3 and 33 touch almost everything, so nothing else that will be merged runs beside them.
- Only one slice in a round adds a new kind of node or reworks how a Synapse runs.
- A session writes only in its own slice's entry in the brief. A new decision gets its number when the branch is merged, so two branches never use the same one.
- Small conflicts are still likely between 4 and 3a, 26 and 3a (both change the left pane; merge 26 first), 5 and 8 (merge 8 first), 7 and 13, 15 and 23, and 30 and 35.

**What moved to make this work:** the layout (26) comes before the new nodes, so each new node's slice adds its own toolbar button, theme colours and Library card. The trial (16) is thrown away afterwards, so it can start at once.

**What Alan should know:** Vizlets made before slice 3 are not carried over. Until slice 17 is in, a slice that moves or removes something (3a, 5, 6, 9, 10, 11, 13, 15 and 17) can mean setting that part up again on Vizlets already made. So it is best not to build Vizlets meant to last before then.

## Slices

Hand-off notes, newest first:

- 2026-12-31, slice 54 done. Krondor approved the sources and the five picks, all in [D115](../DECISIONS.md#d115-small-text-is-larger-and-the-whole-application-has-a-text-size). fmt, clippy and all tests pass, but for those that are ignored.
  - **Looked at here** in pictures that a test drew of the whole app, at 120% and 150% in 1400 × 860, and of whole graphs in 2100 × 1300: the start screen, Settings, the template list, both side panes, the Engram and the Synapse editor, and the graphs of four templates. They showed what the tests did not: the label "Add to the graph:" broken into letters, PREVIEW over TRY IT, StarCalc without room for its text, and "Synapse Width" cut short. All four are fixed.
  - **Checked by Krondor on Linux,** in the real application: the nodes and their properties, and the text can be read everywhere.
  - **Still to check by hand** (Alan on Windows, where it is not even compiled yet; and on Linux whoever comes across it): each text size, also with the keys; that the window opens again with its size and place, also on a second monitor and with a screen scale that is not 100%; that Vizlet windows look as before.
  - **Alan has to be told:** everything is larger from the next version on, and 100% in Settings is the old size, but for the small text.
  - **The tests of the graph and the panes** now run with the main window's look (`theme::main_window_context`). Before, they had small text of 9 points, and would not have found that a Kinesis and a device's title had become too narrow.
  - **Left as it is:** the small window that says at the start why StarVizion cannot run (`notice.rs`) does not follow the text size. At 150% in a small window the StarCalc text is narrow; folding the left pane gives it room.
  - **No slice is next:** 54 is the last in the order. What is left of this brief is what its slices list to be checked by hand.

- 2026-12-31, slice 53 done. Krondor approved the sources and the five picks, all in [D114](../DECISIONS.md#d114-packages-releases-and-updates) under "How a controller that Linux does not show is named". fmt, clippy and all tests pass, but for those that are ignored.
  - **Found:** permission is only half of it. SDL looks only at a device that udev marks as a joystick, also if the user may read it. So the rule sets the mark and gives access.
  - **Checked by Krondor on Linux,** with a virtual handbrake of one axis made through `/dev/uinput`: it was named, its command was copied and run, and then it was there without a restart, and its axis moved on the graph. **Not checked:** a real controller that systemd leaves out, as nobody has one; and Windows, where nothing changes but CI has to compile it.
  - **Changed after Krondor tried it:** the command was in tiny letters and could only be copied with the button. It is a text field now, with Ctrl+C and a right-click menu.
  - **Not named, on purpose:** a button box that poses as a keyboard, and a controller that has the mark but may not be read (without systemd's login). If a tester has one of those, this is where to look: `crates/input/src/unread.rs`.
  - **Slice 54 is new** (Krondor): the text of the whole application is too small.
  - **Next is 54.**

- 2026-12-31, slice 52 built. Krondor approved the sources, the new crate `crates/updates`, `minisign-verify` and `semver`, and the eight picks, all in [D114](../DECISIONS.md#d114-packages-releases-and-updates) under "How updates are built". fmt, clippy and all tests pass, but for those that are ignored.
  - **Tried here, on Linux:** an AppImage of this code with the version 0.4.9, in an Arch container with a virtual screen, updated itself from GitHub to the published 0.5.0. The file was then exactly the published one, the Vizlet that was on was on again, and the named data folder was kept. Also while minimised, and in a folder it may not write to.
  - **Tried here, for Windows:** the setup's script, compiled with Inno Setup 6 and run under Wine with a small program in place of StarVizion: it waits for the old one, installs, and starts the new one with its data folder. `release.yml` now tries the same with the real StarVizion on every tag. **Not tried:** StarVizion's own side of it on Windows, which was not even compiled here; CI does that with the next push.
  - **"Must keep working":** without internet it starts as before, as looking is on a thread of its own (a test has no connection, and only a line is logged). Nothing closes a Vizlet before the click (`app/tests/updates.rs`).
  - **0.5.0 cannot update itself,** as it was published before this slice. Its testers install 0.5.1 by hand, and the first real update is from 0.5.1 to 0.5.2.
  - **To check by hand:** from 0.5.1 to 0.5.2 with the button, on Windows without an administrator (Alan) and on Linux (Krondor), with a Vizlet on and in OBS; the notice in every theme; and, once a release is the latest, that the beta switch off offers only that one.
  - **For the next release** (Krondor): what stands above "## Install it on Windows" in `packaging/release-notes.md` is what users read in StarVizion. Headings, points, bold, code and links are shown without their marks; a table or a picture would not be.
  - **Found, not changed:** clippy warns that the dependencies on the Elite Intel plugin and, in it, on `starvizion-provider-api` are not used. That was there before.
  - **Next is 53.**

- 2026-12-31, slice 51 built. Krondor approved the sources and the five picks, all in [D114](../DECISIONS.md#d114-packages-releases-and-updates) under "How the packages are made", and made the icons. fmt, clippy and all tests pass, but for those that are ignored.
  - **Tried here:** the AppImage, built in an `ubuntu:22.04` container as the workflow does, starts in containers of Ubuntu 22.04 and Arch with a virtual screen; signing and checking with a throwaway key; the workflows with `actionlint`. **Not tried:** anything on Windows, and the workflow itself. They run for the first time with the first tag.
  - **Before the first tag** (Krondor): the signing key, its public half as `packaging/update-key.pub`, and the GitHub environment `release` for `v-*` tags with the secret `UPDATE_KEY`. Without them nothing is published. How a release is made is in the [README](../../README.md#making-a-release).
  - **To check by hand:** the setup on Windows, without an administrator, also over a StarVizion that is running, and uninstalling it (Alan); the AppImage with a controller and sound on an older and on an Arch-based distribution (on Krondor's computer both work, 2026-12-31); the icons in the taskbar, the title bar and OBS on both systems.
  - **On Linux a Vizlet's window is named after the file that was started.** So the AppImage starts the program through a small script, `AppRun`, or OBS would list each Vizlet as "AppRun". 52 has to start StarVizion again through the AppImage, whose path is in the variable `APPIMAGE`.
  - **For 52:** the signed comment is `StarVizion VERSION FILE`, for example `StarVizion 0.5.1 StarVizion-Setup.exe`. What is new is the text of the release, and how to install follows it under "## Install it on Windows". The setup takes `/SILENT`, and does not start StarVizion after it then.
  - **Next is 52.** 53, a controller StarVizion may not read on Linux, was split off.

- 2026-12-31, docs only: Krondor decided how StarVizion is packaged, released and updated ([D114](../DECISIONS.md#d114-packages-releases-and-updates)), and added slices 51 and 52, in round 17. Both come before the testers get 0.5, as a build that cannot update itself has to be replaced by hand.
  - `cargo-packager`, the candidate in D6, makes the setup `.exe`, an AppImage and a `.deb`, and has an updater. It does not list `.rpm`. Whether it is used is for the plan of 51, as a new dependency.
  - **Next is 51.**

- 2026-12-31, slice 31e built, the last of slice 31. Krondor approved the sources and the picks, all in [D113](../DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them) under "How show/hide triggers are built". fmt, clippy and all tests pass, but for those that are ignored, which need a graphics card, the internet or measure. The ones for the graphics card were run and pass.
  - **To check by hand** (Krondor on Linux, Alan on Windows): a Vizlet and a HoloFrame with Show while and Hide while Connected, with the real YouTube or Twitch connected and disconnected, also in OBS; the new rows, the plugin's node and the grey Show in every theme. What 31a to 31d and the fix after them list is still to be checked too.
  - "Done when", by tests: with clicks in the whole app in `app/tests/holoframes/triggers.rs`, where YouTube is never connected; the rules in `vizlet_windows.rs`, with a made-up game that has two states; the quarter of a second in `settled.rs`; the database, the Library and files in `crates/model/tests`. No test opens a real Vizlet window.
  - **An older build cannot open this database** (layout 44). `tests/files` is as it was: files from before still import, and what is in them has no trigger.
  - **Templates are number 11,** as what they are made of has a trigger now. None has one set.
  - **For the Elite Dangerous plugin** (Krondor, 2026-12-31; later, not in this brief): it is the real test of this slice. Each state of the game is an on/off item that lasts in its description, and nothing else is needed for it to show and hide. It asks for the journal directory. The logic is in Elite Intel, in Java, where it hides the HUD. Elite Intel itself is another plugin, and needs changes to Elite Intel 2.1, to the protocol for its HUD cards.
  - **If a plugin has many states,** the tick boxes in the Vizlet Window tab wrap beside its name, and its node in the HoloFrame Editor grows tall. To be looked at with that plugin.
  - **No slice was left in this brief** (*since then 51 and 52 were added*). What is left for 0.5 besides them is what is marked "to be checked by hand", and Alan's open questions (above). Then it goes to the testers ([D84](../DECISIONS.md#d84-everything-is-in-05-and-05-becomes-10)).

- 2026-12-31, a fix between slices, found by Krondor: Vizlets were slow while StarVizion was minimised. It was there before 31d. The reason, the fix and what was measured are in [D47](../DECISIONS.md#d47-vizlet-windows-are-drawn-outside-eframe-on-starvizions-own-event-loop). It is `Host::update_minimized` in `own_window.rs`. No test covers it, as it needs a real window.
  - **To check by hand** (Alan on Windows): the same with a real stick, and that StarVizion comes back as it was when it is opened again.
  - **Next is still 31e.**

- 2026-12-31, slice 31d split into 31d and 31e (Krondor), and 31d built. Krondor decided that a hidden Vizlet is silent, and approved the sources and the other eight picks, all in [D113](../DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them) under "How showing and hiding is built". fmt, clippy and all tests pass, but for those that are ignored, which need a graphics card, the internet or measure. The ones for the graphics card were run and pass.
  - **To check by hand** (Krondor on Linux, Alan on Windows): **a hidden Vizlet in OBS and Desktop+,** which has to stay there as an empty panel and come back, with a transparent and with a solid background; that a click goes through it to the game while it is hidden, and not once it is shown; each transition, also with glows and blurs and on a slow computer; a long sound that fades out and in; the button and the new rows in every theme. What 31a to 31c list is still to be checked too.
  - "Done when", by tests with clicks in the whole app: `app/tests/holoframes/hidden.rs`. The rule is tested in `switched_on.rs`, what a window gets and draws in `vizlet_windows.rs`, the sound in `speaker.rs` and `sounds.rs`, and the fade on the graphics card in `gpu_effects.rs`. No test opens a real Vizlet window.
  - **An older build cannot open this database** (layout 43). `tests/files` is as it was: files of layout 42 still import.
  - **Templates are number 10,** as their Vizlets have a transition now.
  - **Renamed:** what was called "shown" in `vizlet_windows.rs` and meant ON is now `is_on`, `switched_on` and `switch`.
  - **For 31e:** `VizletWindows::hiding` has the HoloFrames the user hides; those that a trigger hides go into the same set given to `SwitchedOn::hidden`. A Vizlet's own trigger comes on top, in `show_and_hide`. What the Hide button does to a HoloFrame that has a trigger is to be settled. YouTube and Twitch have `connected`, an on/off item that lasts, to try a trigger with. A trigger has to be saved with the HoloFrame and the Vizlet, also in the Library, in a file and in a backup. `ModeVisibility` knows only game modes, as does "Mode-Based Visibility" in `ui-layout.md`, while D113 allows any plugin.
  - **Next is 31e.**

- 2026-12-31, slice 31c built. Krondor approved the sources and eight picks, all in [D113](../DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them) under "How HoloFrames in the Library are built". fmt, clippy and all tests pass, but for those that are ignored, which need a graphics card, the internet or measure.
  - **To check by hand** (Krondor on Linux, Alan on Windows): the new cards in every theme; a HoloFrame exported on one computer and imported on the other; where the windows of the two templates open, also on a small screen. What 31a and 31b list is still to be checked too.
  - "Done when", by tests with clicks and drags in the whole app: `app/tests/holoframes/whole.rs`. The file is tested in `crates/model/tests/exported.rs`, between two databases and not two computers. `tests/files` has a `.svholoframe` now.
  - **An older build cannot open this database** (layout 42).
  - **Templates are number 9.** A HoloFrame template is made of the template Vizlets by name, so a change to one of those changes it too.
  - **Not built:** Duplicate for a HoloFrame, as nobody asked for it. A card from the Library dropped on a HoloFrame's graph in the EDITOR does nothing, and nothing says why.
  - **For 31d:** a HoloFrame's show/hide trigger has to be saved with it, also in the Library, in a file and in a backup, and so has a Vizlet's own. `WholeHoloFrame` carries what is in `HoloFrame`, so a field there comes along once the database has it. What is saved changes, so `tests/files` is to be looked at.
  - **Next is 31d.** Points 3 to 5 in D113 are to be settled with Krondor first.

- 2026-12-31, slice 31b built. Krondor approved the plan and the rules for triggers, all in [D113](../DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them) under "The words, which are never mixed up", "Two types of trigger" and "How the HoloFrame Editor is built". fmt, clippy and all tests pass, but for those that are ignored, which need a graphics card, the internet or measure.
  - **To check by hand** (Krondor on Linux, Alan on Windows): the editor in every theme, with long names; dragging a Vizlet from the left pane; two tabs side by side. What 31a lists is still to be checked too.
  - "Done when", by tests with clicks and drags in the whole app: `app/tests/holoframes.rs`. The rules are tested in `switched_on.rs` and `holoframe.rs`, the places in `tests/database.rs`.
  - **An older build cannot open this database** (layout 41). A HoloFrame made before has all its nodes on one spot, until they are dragged apart or it is made again.
  - **Changed from 31a:** a Vizlet taken out of a HoloFrame that is on stays on. Its test says so now.
  - **For 31c:** a HoloFrame keeps the place of each node, so its copies, templates and export need them too.
  - **For 31d:** the words are OFF, "ON, shown" and "ON, hidden". `ModeVisibility` on a Vizlet knows only game modes, but its own show/hide trigger can come from any plugin in it. A plugin's node goes left of the HoloFrame's node, which has no place to plug it in yet. A Show/Hide button on a HoloFrame is our pick, point 5 in D113.
  - **Next is 31c.**

- 2026-12-31, slice 31 split into 31a to 31d (Krondor), and 31a built. Krondor approved the sources, five picks and our pick for after a restart, all in [D113](../DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them) under "How the first part is built". fmt, clippy and all tests pass, but for those that are ignored, which need a graphics card, the internet or measure.
  - **To check by hand** (Krondor on Linux, Alan on Windows): how the cards and chips look in every theme and with long names; dragging a card with the mouse, also while the Vizlets are scrolled; that the windows open where they were and close.
  - "Done when", by tests: the rules in `crates/model/src/switched_on.rs`, the database in `crates/model/tests/database.rs`, and the whole app with clicks and drags in `app/tests/holoframes.rs`.
  - **An older build cannot open this database** (layout 40). A Vizlet that was on in an older one counts as turned on by the user.
  - **What is on is one thing now,** `SwitchedOn`, in place of a list of Vizlets. `VizletWindows::set_shown` is the user's; anything else that turns something on or off goes through `VizletWindows::change_on`.
  - **For 31b:** a click on a HoloFrame's card does nothing yet, and nothing says it is selected. Four points in D113 are still open: the first two, what the editor looks like and which rule wins, belong to 31b, and the last two, sounds and motions, to 31d.
  - **For 31c:** putting everything back from a backup brings the HoloFrames too, but they are not in the list of single things to put back. A Vizlet put back by itself is in no HoloFrame.
  - **Next is 31b.**

- 2026-12-31, slice 46 built. Krondor approved the sources and five picks, all in [D107](../DECISIONS.md#d107-text-has-a-direction-of-its-own) under "How it is built". fmt, clippy and all tests pass, but for those that are ignored, which need a graphics card, the internet or measure.
  - **To check by hand:** Direction and Pivot Y together on a vertical Text, which is what Krondor and Alan decide the pivot on; how sharp turned and upright letters are on Linux (Krondor) and on Windows (Alan); the five pictures in every theme.
  - "Done when", by tests in `vizlet_picture.rs`, in `runtime.rs` (the formula that turns it as the window is resized) and in `tests/database.rs`. The letters under each other are tested in `render/src/stacked.rs` and `layer.rs`.
  - **An older build cannot open this database** (layout 39), nor import a file exported by this one.
  - The templates have the number 8, as their Engrams have a new property, so the app makes them again. They look as they did.
  - **Tests changed:** the list of an Engram's list settings in `synapse_check.rs` has Direction, and the templates' number and fingerprint are new.
  - **Next is 31 HoloFrames.** Five points in [D113](../DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them) are to be settled with Krondor at its start, each with our pick.

- 2026-12-31, docs only: Krondor and Alan talked HoloFrames through ([D113](../DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them)), so slice 31 no longer waits for Alan. Its entry below is written anew.
  - `holoframes-and-persistence.md`, `ui-layout.md`, `vr-overlay.md` and `plugin-development.md` follow it. `StarVizion-Data-Flow.md` and the mockups are records of their time and were not changed.
  - Krondor answered three more questions the same day: which Vizlets go off with a HoloFrame, and that a HoloFrame has an editor of its own. Five points are open in D113, each with our pick, to settle at the start of slice 31.
  - **Next is 46.** It waits for nothing any more: Krondor and Alan want to see Direction and Pivot together before they decide on the pivot of vertical text ([D107](../DECISIONS.md#d107-text-has-a-direction-of-its-own)).

- 2026-12-30, a small change between slices: DRAWING SIZE AND PLACE on a Synapse folds again (asked for by Alan, agreed by Krondor), open on every new Synapse ([D110](../DECISIONS.md#d110-what-a-first-time-user-sees-has-to-work-as-it-looks)).
  - The word `area` is back in `folded_sections`, without an upgrade of the database. **An older build cannot read a Synapse with it folded,** so update before opening the same database or importing a file from this build.
  - Slice 31 waits for Alan's answers on HoloFrames, and 46 for the one on the pivot of vertical text.

- 2026-12-30, slice 36 built. Krondor approved the sources and seven picks, chose a zip with an ending of our own over JSON, and added that what 1.0 exports has to be imported by 2.0. fmt, clippy and all tests pass, but for those that are ignored, which need a graphics card, the internet or measure.
  **Krondor has tried it in the app** (Linux): export, import, and dragging a file into the Library work.
  - Decided: "What 1.0 exports, every later version imports" and "How export and import work" under [D78](../DECISIONS.md#d78-after-05-export-import-and-backups). `holoframes-and-persistence.md` and `ui-layout.md` follow it. No new library, no upgrade of the database, and `starvizion-provider-api` is not changed.
  - **For every later slice, from 1.0 on:** no upgrade script is removed, changed or put together with another, and a change to a setting's name, a word in formulas or a plugin's item needs a script. When what is saved changed in a release, `make_a_file_for_later_versions` in `crates/model/tests/exported.rs` makes the file to keep.
    The one there now is from 0.5.0, which is not released.
  - "Done when", by tests, between two folders on one computer. Between two computers it is still to be tried.
  - In code: `BackupError` is `ArchiveError` now, as both kinds of file use it, and its messages say "the file" and not "the backup". The largest size of a window is `WindowSize::LARGEST`, out of `window_panel.rs`.
  - **Tests changed:** the words of a damaged backup in `app.rs`, and the new name in `putting_back.rs`. None were removed.
  - **For Alan to know:** the endings `.svkinesis` and `.svglia`, and the zip in place of his JSON idea.
  - **For 31:** a HoloFrame needs a file with several Vizlets. `check_about` and `read_only_item` in `exported.rs` refuse more than one item today.
  - **Next is 46,** which waits for Alan's answer on the pivot of vertical text. Without it, 31 HoloFrames, which starts with a talk with Alan.
  - **Still to check by hand:** Export…, Import… and dropping files on Windows; dropping a file while the Editor is open; a Vizlet with a sound, sent to Alan and back.

- 2026-12-30, slice 32c built. Krondor chose one mixed chat, of three ways, with four picks. fmt, clippy and all tests pass, but for those that are ignored, which need a graphics card, the internet or measure.
  **Nobody has seen it in the app yet.**
  - Decided: "How the two chats are one" under [D111](../DECISIONS.md#d111-twitch-signed-in-with-five-kinds-of-event), with a note at D60. No new library, no upgrade of the database, and `starvizion-provider-api` is not changed.
  - "Done when", by a test in `templates.rs` with lines tried on both platforms. With live chats it is still to be seen.
  - In code: `ChatLines` keeps the lines nobody has taken yet, at most 50, and `Streams::mix` takes them: after each frame's drain, and after Input sources. `Making::plugin` in `templates.rs` takes any description. `templates::NUMBER` is 7,
    so the templates are replaced at the next start; what the user made from one is not touched.
  - Found and fixed: the list of + New Vizlet from template was never higher than about 390 pixels, so the ninth and tenth template were out of sight without a sign of it (`template_list.rs`).
  - **Tests changed:** the number of templates, in two places, and their fingerprint; the one that a template says what it needs knows that Streaming needs YouTube or Twitch. None were removed.
  - **For Alan to know:** one Streaming node with a history, where his mockup has both nodes on one Synapse and only the latest line.
  - **Next is 46,** which waits for Alan's answer on the pivot of vertical text. Without it, 31 HoloFrames, which starts with a talk with Alan, or 36 Export and import can be done.
  - **To check by hand:** both templates from + New Vizlet from template; Try chat line on YouTube and Twitch, seen in Streaming Chat; the ST icon in every theme; with a test stream, both chats live.

- 2026-12-30, slice 32b built. Krondor approved the plan, two new libraries and six picks, and gave the Client ID. fmt, clippy and all tests pass, but for those that are ignored, which need a graphics card, the internet or measure.
  **Krondor has signed in and seen live chat lines in the app** (Linux). The other events wait for a test stream. Also checked with the real Twitch: it knows StarVizion's Client ID, gives a code to sign in with, and welcomes the connection for events
  (`twitch_gives_a_code_to_sign_in_with_and_welcomes_a_connection`, ignored as it needs the internet).
  - Decided: "How slice 32b is built" under [D111](../DECISIONS.md#d111-twitch-signed-in-with-five-kinds-of-event), with a note at D83. No upgrade of the database.
  - `starvizion-provider-api` got `Connection::signs_in`, an addition. In `plugins.rs`, `Control` got `account` and `sign_out`, which a plugin that types in a key does not need.
  - By tests, against a pretend Twitch on the computer (`crates/twitch/src/stream/tests.rs`): the first sign-in, one that ran out and one that was taken back, a drop, a move to another address, an event sent twice, and
    a refusal. How each event is read is tested with messages written from Twitch's documentation, **not with real ones**.
  - **Tests changed:** the one in `app.rs` that Twitch has no Connect now checks that trying it needs no account. YouTube's two on `Seen` moved with it. None were removed.
  - `ChatConnection` and `Publisher` in `crates/twitch` have the shape of YouTube's. They were not put in one place, as YouTube's can only be checked fully with a live stream.
  - **Found, not in this slice:** whether an announcement of a moderator also comes as a chat line is not in Twitch's documentation. If it does not, it is missing from the chat.
  - **Next is 32c.** Krondor chooses how the two chats are mixed.
  - **To check by hand,** with a test stream on Krondor's own channel: "/me waves"; a follow from another account; Disconnect and Connect without a browser; a restart; Sign out, and that StarVizion is gone
    from Connections in Twitch's settings. If they can be made to happen: a cheer, a subscription, a gift to several, a raid.

- 2026-12-30, slice 32a built. Krondor approved the split of 32, signing in as the way to connect, and six picks. fmt, clippy and all tests pass, but for those that are ignored, which need a graphics card, a live stream or measure.
  **Nobody has seen or used it in the app yet, on Linux or Windows.**
  - Decided: [D111](../DECISIONS.md#d111-twitch-signed-in-with-five-kinds-of-event). `signals-and-synapses.md` has the list of items, and `ui-layout.md` the panel. No new dependency from outside, no
    upgrade of the database, and `starvizion-provider-api` is not changed.
  - In code: `crates/streaming` has what was YouTube's own and is now shared; `Streaming` in `plugins.rs` is the one plugin for both, so what `YouTube::is_picked` did is `Feed::pick` now. What YouTube
    says of itself was compared before and after, and is the same to the letter.
  - "Done when", by tests: `twitch_chat.rs` tries every button and form; `graph_editor.rs` puts Twitch and YouTube on one Synapse, with a Text canvas; `app.rs` clicks the icon and "Try chat line".
  - **Tests changed:** the graph editor's bench has Twitch beside YouTube, and the one that reads every item of YouTube reads Twitch's too. None were removed.
  - **For Alan to know:** the list of what Twitch offers is in D111, for him to agree. "Author" stands for who did it in all five kinds.
  - **For 32b:** `TwitchChat` in `twitch_chat.rs` is where the connection goes, and `Streams::drain` has to drain it. A connection with boxes gets **Go live** by itself; signing in has no box to fill in, so the
    description may need something for it, which is an addition to `starvizion-provider-api`. `connected` and `status` are fixed in `ChatFeed::field` until then.
  - **Next is 32b,** which Krondor's Client ID is there for. 46 still waits for Alan.
  - **To check by hand:** the TW icon in every theme; Twitch dragged onto a graph and plugged into a Synapse with a Text canvas, then Try chat line; a raid's trigger plugged into a Synapse, then Try raid.

- 2026-12-30, slice 45 built. Krondor approved the sources and four picks. fmt, clippy and all tests pass, but for the 30 that are ignored, which need a graphics card or measure.
  **Krondor has seen Scroll long in the app** (Linux): a long chat line stays inside its frame, once the Chat Synapse is narrower than the frame. Turned text is still to be checked by hand.
  - Decided: "How it is built" under [D106](../DECISIONS.md#d106-turned-text-has-its-room-along-its-own-direction), with notes at D57 and D69. No new setting, no new dependency, no upgrade of the database, and `starvizion-provider-api` and the templates are not changed.
  - "Done when", by tests in `vizlet_picture.rs`: a quarter turn either way in 30 x 200 and 200 x 200, the windmill and both needles through a whole turn, and the lines while it rocks. In `runtime.rs`: a later Synapse that turns the Text or is smaller changes no line. In `layer.rs`: a line that goes by is not drawn outside its box.
  - **Tests changed:** `assert_in_the_windows_colours` in `layer.rs` allows a little more difference just at the end of the gradient, where a line that goes by is now cut in the middle of a letter. `LineScroll` has no `room` any more, so the five places in the tests that gave one do not. None were removed.
  - **Vizlets made before can look different** in three cases: a Text held by its right end with Wrap Width 0, a Text that a later Synapse moves or resizes, and Scroll long on a Text that does not start at the edge.
  - **Found, not in this slice:** with the pivot in the middle and Wrap Width 0, moving a Text left of the middle does nothing, as its box is already the whole room. A first-time user expects it to move (D110). It needs a slice of its own.
  - **Found, for Krondor to decide:** a Wrap Width turns Scroll long off (D69), so a text's own width cannot narrow the lines that go by; only the Synapse's Width can. Suggested: with both set, long lines go by inside the Wrap Width.
  - 46 waits for Alan's answer on the pivot of vertical text.
  - **To check by hand:** a Text box with "Pitch: 0%" at Rotation -90 in a 30 x 200 Vizlet, then Position X; Rotation dragged through a whole turn with the pivot in the middle, left and right.

- 2026-12-30, a fix between slices, asked for by Krondor: the buttons of a stick picked on a template's node could not be seen. fmt, clippy and all tests pass, but for the 30 that are ignored.
  **Nobody has seen it in the app yet.**
  - Decided: "Decided for a stick's buttons" under [D110](../DECISIONS.md#d110-what-a-first-time-user-sees-has-to-work-as-it-looks), with a note at D65. No upgrade of the database. A node that has In use only on already keeps it, until the user unticks it.
  - In code: `pick_device` in `graph_editor/device_match.rs`; `axes` and `buttons` in `graph_editor/device_node.rs`; the places in Throttle Gauge, Throttle Bar and Stick Radar, and `templates::NUMBER` 6.
  - **Tests changed:** the one on overlapping nodes also puts a stick with 100 buttons on every template; the number of the templates. None were removed.
  - **For Alan to know:** the automatic In use only was in his mockup.
  - **To check by hand:** Stick Radar from the template, then your own stick on its node: BUTTONS shows its groups, with 1 to 8 open, and one button is dragged onto a Synapse.

- 2026-12-30, slice 30 built. Krondor approved the sources and six picks. fmt, clippy and all tests pass, but for the 30 that are ignored, which need a graphics card or measure.
  **Nobody has seen or used it in the app yet, on Linux or Windows.**
  - Decided: "How + New Vizlet from template is built" under [D60](../DECISIONS.md#d60-the-start-screen), with a note at D80, whose four things that open over the window are five now. `ui-layout.md` follows.
    No new dependency, no upgrade of the database, and `starvizion-provider-api` and the templates are not changed.
  - "Done when", by tests in `app.rs`: a template picked in the list opens as the user's own, on, with its tab in front, and Undo takes it away; the list closes in each way without making anything; one that cannot be read says so above the graph.
    In `template_list.rs`: every description is whole beside its picture, and a small window has one column that scrolls.
  - "Must keep working": + New Vizlet was not touched, and its tests pass.
  - **Tests changed:** two in `graph_editor.rs` hand `GraphEditor::show` its new parameter. None were removed.
  - **For Alan to know:** one click and the descriptions, where his mockup has a double-click and only names.
  - **For slice 32:** its two templates come into this list by themselves.
  - **Next is 45,** Turned text, by the order table. Its brief has one thing to settle with Krondor first: the right end as a pivot.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): the list in every theme and in a small window, its pictures the first time it opens, and with several Vizlets open; the toolbar where it wraps to two rows.

- 2026-12-30, slice 50b built. Krondor approved the sources and seven picks. fmt, clippy and all tests pass, but for the 30 that are ignored, which need a graphics card or measure. Nothing in how a Vizlet is drawn was changed.
  **Nobody has seen or used it in the app yet, on Linux or Windows.**
  - Decided: "How slice 50b is built" under [D110](../DECISIONS.md#d110-what-a-first-time-user-sees-has-to-work-as-it-looks), with notes at D48, D66 and D88. `ui-layout.md` follows. No new dependency, no upgrade of the database, and `starvizion-provider-api` is not changed. A folded group is saved under a new word, which a build before this one cannot read.
  - "Done when", by tests: in `row_groups.rs` each row under the bar of its node, the names on the bar, a click that folds, a Signal let go on a folded bar, "Filled only", and the button that turns a Signal round; in `graph_editor.rs` a Kinesis and YouTube let go on a Synapse in either order, and a Kinesis that is in use.
  - **The order of the rows changed:** the Engrams' come first, then the Kinesis's, then the Glia's. The lines of a Synapse's STARCALC follow the same order.
  - The Synapse's node is up to about 80 pixels taller. In the template Throttle Gauge two of them overlapped, so the lower one stands further down and `templates::NUMBER` is 5. In a Vizlet of the user two Synapses close together can overlap now, and are dragged apart.
  - `first_text.rs` of 50a is `when_met.rs` now.
  - **Tests changed:** the order of the rows in `synapse_rows.rs` (3), `graph_view.rs` (2), `synapse_starcalc.rs` and `graph_editor.rs` (1 each), and the number in `templates.rs`. None were removed.
  - **For Alan to know:** the one list of rows (D66) is three groups.
  - **Next is 30,** New Vizlet from template.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): a chat Synapse with a Kinesis and a Glia; the bars in every theme and on a narrow node; the wires of a folded group; a stick on Position X, and the button after its name.

- 2026-12-30, slice 50 split and 50a built. Krondor approved the split, the sources and seven picks. fmt, clippy and all tests pass, but for the 30 that are ignored, which need a graphics card or measure. Nothing in how a Vizlet is drawn was changed.
  **Nobody has seen or used it in the app yet, on Linux or Windows.**
  - Decided: "How slice 50a is built" under [D110](../DECISIONS.md#d110-what-a-first-time-user-sees-has-to-work-as-it-looks), with notes at D56, D68, D69 and D72. The design docs follow. No new dependency, nothing new in the database, and `starvizion-provider-api` is not changed.
  - "Done when", by tests: in `graph_editor.rs` a Text canvas and YouTube let go on a Synapse in either order, and a text that is there or was emptied; in `app.rs` a circle made a Text canvas beside YouTube, one Undo and Redo; in `effects.rs` a history with the latest author before it that types only its new line; in `canvas_row.rs` the clicks, the space and the names of the buttons.
  - **Known limits:** with an author right before a history of one line, every message types the whole text again, as that is one line that changes. And where the last line stays the same and only a line above it changes, such as two Super Chats with the same words, nothing types.
  - Found: three hints of YouTube's items said "set it here", which is wrong on a button of the Synapse. They name the YouTube node now.
  - **Tests changed:** in `canvas_row.rs` the double-clicks are clicks, an item let go on the row has a space before it, and the empty line has its new words; in `app.rs` the double-click on an item is a click on "Chat Author"; in `effects.rs` the numbers of `carried_over` say how far the letters moved, so those taken off are below 0. None were removed.
  - **For Alan to know:** the canvas that no longer starts empty (D68).
  - **Next is 50b,** the rows by the node they come from.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): a new Vizlet with a Text canvas, a Synapse and YouTube, wired in any order, then a test chat; the same with a Typewriter on a Kinesis and Chat Author clicked in before the history; the buttons and the lines round them on a narrow node.

- 2026-12-30, slice 49 built, and slices 49 and 50 added before 30. Krondor tried slice 47 in the app on Linux and asked for both, as someone who sees the app for the first time. fmt, clippy and all tests pass, but for the 30 that are ignored, which need a graphics card or measure. Nothing in how a Vizlet is drawn was changed.
  **Nobody has seen or used it in the app yet, on Linux or Windows.**
  - Decided: [D110](../DECISIONS.md#d110-what-a-first-time-user-sees-has-to-work-as-it-looks), with notes at D68 and D108. `ui-layout.md` follows. No new dependency, and `starvizion-provider-api` is not changed.
  - **The database has to be wiped** if a build of slice 47 has opened it: a Synapse saved by that build notes a folded section that is gone, and cannot be read. Upgrade 0038 no longer writes it. As 47 was not released, there is no conversion.
  - "Done when", by tests: in `app.rs` a width typed at PREVIEW is the width in the real window, and a corner and then the whole Synapse dragged, each one Undo, with Redo and a restart; in `synapse_area.rs` the nine anchors, the Vizlet's edge, the smallest size and what a formula sets; in `synapse_node.rs` the rows without a click, also with Filled only.
  - **Found and fixed:** the Synapse's node is about four rows taller, and in the template Super Chat on Top the upper one reached over the lower. That one is lower now, `templates::NUMBER` is 4, and a new test in `graph_editor.rs` opens every template and looks for nodes that overlap. In a Vizlet of the user two Synapses close together can overlap now, and are dragged apart.
  - **Tests changed:** the one that typed another size of the Vizlet at PREVIEW (`app.rs`) now changes the Synapse. In `synapse_node.rs` the two on the folded section became one on rows that always show and one on a Signal dropped on such a row. In `area_rows.rs` the one on "whole Vizlet" went with those words. The nodes of the test graphs in `graph_editor.rs`, `copies_box.rs` and `loose_nodes.rs` stand further apart, and `buttons_tab.rs` clicks in the opened list.
  - **For Alan to know:** what D110 changes of his: the section that folds (D108), and trying another size of the Vizlet in PREVIEW (plan 1.6). With slice 50, the empty canvas (D68) and the one list of rows (D66).
  - **Next is 50,** a chat that shows at once.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): the Synapse dragged and resized in its preview, with the real window beside it; the same with an anchor in a corner and in pixels; the boxes at PREVIEW in a narrow pane; the node on the graph, which is taller.

- 2026-12-30, slice 47 built. Krondor approved the sources and eight picks, with one amendment: a Synapse is always wholly inside its Vizlet, whatever its size, X, Y or anchor say. fmt, clippy and all tests pass, and so do the 19 tests of the soft effects that need a graphics card, on Linux.
  **Nobody has seen or used it in the app yet, on Linux or Windows.**
  - Decided: "How it is built" under [D108](../DECISIONS.md#d108-a-synapse-has-a-drawing-size-of-its-own), with the amendment, and a line under D42, D66, D69 and D101. The design docs follow. No new dependency, and `starvizion-provider-api` is not changed. StarCalc has four new names.
  - The database gets new columns (upgrade 0038). Every Synapse there is stays as large as its Vizlet. *A database opened with a build of slice 47 has to be wiped for slice 49, see there.* The templates are made anew (`templates::NUMBER` is 3), as each now holds the new settings.
  - "Must keep working": **what each of the eight templates draws was written out before and after, and is the same to the last digit.** That was done once by hand and is not a test.
  - "Done when", by tests: in `runtime.rs` a chat and a Super Chat that wrap and are cut in frames of their own, in the order of the list; a long line going by and a slide in; a smaller Vizlet; a later Synapse that turns the area. In `synapse_area.rs` the nine anchors, and that it is always inside.
    In `still.rs` that no pixel is outside, also of words and turned; in `gpu_effects.rs` the same of a glow and a blend mode. In `app.rs` Undo, Redo and a restart, and in `crates/model/tests/database.rs` a duplicate.
    What the Library saves is read and written by the same code, and has no test of its own for this.
  - **For Alan to know:** the Vizlet's size is no longer the first two rows (D66), but one line under the Synapse's own. A Variable or a Signal called `SynapseWidth`, `SynapseHeight`, `SynapseX` or `SynapseY` is refused or gets `_2`.
  - Follows from the slice: a later Kinesis can move the picture of a smaller Synapse partly over the edge of its own Synapse, and it is cut there.
  - **Tests changed:** in `graph_view.rs` three count the four new rows; in `graph_editor.rs` those that look for the Vizlet's size, now one line with a new message, and a Synapse without an Engram, which now has those four rows; in `gpu_effects.rs` the marks have new names;
    in `button_blocks.rs`, `each_button.rs`, `buttons_tab.rs`, `copies_box.rs` and `multiplier.rs` `SynapseWidth` where new text said `VizletWidth`; the number in `templates.rs`. None were removed.
  - Found, not changed: cargo warns that `starvizion-plugin-elite-intel` is an unused dependency of the app, and `starvizion-provider-api` of that plugin. It did so before, and it is no error.
  - *Slices 49 and 50 were put before 30 the same day.*
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): a chat in a rounded frame, with older lines cut off at the top and a long line going by; a Synapse pushed against each edge, with different anchors, and the window made smaller and larger; a glow, a blur and a blend mode at the edge of a small Synapse; a small Synapse
    turned by a later one, with and without a glow; the section on a narrow node; and Place buttons in a small Synapse.

- 2026-12-30, slice 48 built. Krondor approved four picks and the wipe of the database, and says that Alan knows. fmt, clippy and all tests pass, but for the 30 that are ignored, which need a graphics card or measure.
  **Tried in the app on Linux by Krondor, 2026-12-30:** a Synapse and an Engram plugged straight into the Vizlet are drawn. The rest of the list below is still to be checked, and nothing has been on Windows.
  - Decided: "How it is built" under [D109](../DECISIONS.md#d109-no-neuronodes-drawings-go-straight-into-the-vizlet), with a line under D22, D26, D36, D40, D43, D74, D75, D97 and D105. The design docs, `README.md` and `CLAUDE.md` follow; the plan and `StarVizion-Data-Flow.md` have a note on top.
    No new dependency. StarCalc and `starvizion-provider-api` are not changed.
  - **The database is to be wiped,** as approved. One from before opens all the same: upgrade 0037 takes its NeuroNodes out, and its Vizlets then show nothing until their Synapses are plugged into the Vizlet node. The templates are made anew (`templates::NUMBER` is 2).
  - "Done when", by tests: dropped on the Vizlet node, drawn at once, and one dragged above the other in front (`graph_editor.rs`); the order after a restart and in a copied Vizlet (`crates/model/tests/database.rs`); a closed Cortex with its piece and its wire to the Vizlet (`graph_view.rs`, `cortex_box.rs`).
    No template has a NeuroNode. NeuroNodes are named only in upgrade scripts and their tests.
  - "Must keep working": **what each of the eight templates draws was written out before and after, with example values, and is the same to the last digit.** That was done once by hand and is not a test. The rest by the tests that were there.
  - Found by going through everything that goes by the wires: a Synapse that lost its last Engram in Selected Node or the editor went off the list without that being saved; the rest of the Vizlet behind Place buttons still had the buttons in it; and an Engram's "Used by" did not name the Vizlet. All three are right now, with tests.
  - Follows from the slice, for Krondor and Alan to know: a sound also plays when its Synapse is pulled off the Vizlet. To silence it, unplug the event or the Audio.
  - **Tests removed,** as what they test is gone: in `graph_rules.rs` six on Live and Static, and `layers_are_neuronodes_listed_once_top_first`; in `graph_view.rs` `placing_a_layer_moves_it_...`; in `graph_editor.rs` `a_new_neuronode_lands_in_front_...` (its dragging is in the test of the list).
    `a_sound_is_silent_while_every_neuronode_...` in `runtime.rs` now says that it plays, and `hidden_and_unlayered_neuronodes_...` became `what_is_not_on_the_vizlets_list_is_not_drawn`.
  - **Tests changed,** only to plug a drawing into the Vizlet in place of a NeuroNode, with one node, wire or name fewer: `graph_rules.rs`, `database.rs` and `common/mod.rs` of the model; `runtime.rs`, `templates.rs`, `graph_view.rs`, `app.rs`, `pieces.rs`, `graph_editor.rs`, and in `graph_editor/` `canvas_row.rs`, `collapse.rs`, `copy_paste.rs`,
    `cortex.rs`, `cortex_box.rs`, `duplicate.rs`, `glia_node.rs`, `kinesis_node.rs`, `loose_nodes.rs`, `selection.rs`, `stack.rs`, `synapse_preview.rs`, `wires.rs`. The bench of `graph_editor.rs` has a folded Glia where the NeuroNode was.
  - For 47: which Synapse is in front is `Graph::layers`. A place on it is not a wire, so look at both.
  - Found, not changed: [D80](../DECISIONS.md) is linked with an anchor that does not exist, and D-entries link `mockups/Synapse-Mockup.html`, which is not there. *Both fixed 2027-01-01.*
  - Seen by Krondor while trying it, not changed: an axis dropped on a Synapse without a Kinesis is told to go "onto the row it should drive", and there is no such row until a Kinesis is plugged in. *Changed 2026-12-31: it gets a row, [D112](../DECISIONS.md#d112-an-axis-on-the-drop-zone-gets-a-receptor).*
  - **Next is 47,** A Synapse with a size and place of its own, then 30.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): a Synapse and an Engram dropped on the Vizlet node, dragged into order, pulled off and unplugged with ×, with the window open; the Vizlet node with one line and with many, narrow and wide; a template used and changed; a closed Cortex that draws;
    Duplicate and Paste, whose copies must be in front; and a Super Chat with a sound and no drawing.

- 2026-12-30, slice 42b built, and with it slice 42 and round 13a. Krondor approved the sources and seven picks. fmt, clippy and all tests pass, but for the 30 that are ignored, which need a graphics card or measure: how things are drawn was not changed.
  **Nobody has seen or used it in the app yet, on Linux or Windows.**
  - Decided: "How copying nodes is built" under [D97](../DECISIONS.md#d97-a-node-can-be-duplicated-and-a-signal-dropped-on-another-takes-its-place), with a line under D75. `ui-layout.md` (Duplicate, Copy and Paste) follows. No new dependency and no upgrade of the database; StarCalc and
    `starvizion-provider-api` are not changed.
  - "Done when", by tests: a Synapse with its Engram, Kinesis and Glia pasted into an empty Vizlet has all its settings, the stick and a NeuroNode, and changing the copy leaves the first as it was; a Vizlet that has the stick gets no second node of it (`loose_nodes.rs`);
    and a Synapse with its Engram draws the same picture in another Vizlet, follows the stick at once, goes back in one Undo and is there after a restart (`app.rs`).
  - "Must keep working", by tests: Ctrl+C and Ctrl+V while a name is typed (`copy_paste.rs`), which formulas and the Multiplier box share, as no key goes to the graph while a text field has the focus; Duplicate, whose tests pass unchanged (`duplicate.rs`); a right-click on a wire (`wires.rs`).
    A right-click on a pin had no test; it was written on the old code first (`copy_paste.rs`). The menu on a node's name was not changed and has no test of its own for this.
  - Tests changed: `copy_takes_one_cortex_and_says_so_...` in `copy_paste.rs` said that nodes are refused, and now says it of a device, a NeuroNode and the Vizlet node alone. The one in `app.rs` on a pasted Cortex looks for the new words.
  - To ask Alan: the seven picks, above all where a pasted drawing goes.
  - **NeuroNodes go** (Krondor and Alan, 2026-12-30, after this slice was built): [D109](../DECISIONS.md#d109-no-neuronodes-drawings-go-straight-into-the-vizlet).
  - **Next is 48,** No NeuroNodes, then 47, then 30.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan), neither done yet: Ctrl+C and Ctrl+V between two Vizlets with the real clipboard, also after copying text elsewhere; a copy that follows a real stick at once; Copy and Paste in the menus; where the copies, the stick and the
    NeuroNode land on the graph, above all in a new Vizlet, whose own node may be in the way; and Ctrl+C in a formula and in the Multiplier box.

- 2026-12-30, Alan's answers recorded ([Answers-2026-12-30.md](../decisions/Answers-2026-12-30.md)). Only documents changed.
  - Decided: [D106](../DECISIONS.md#d106-turned-text-has-its-room-along-its-own-direction) (turned text), [D107](../DECISIONS.md#d107-text-has-a-direction-of-its-own) (text direction) and [D108](../DECISIONS.md#d108-a-synapse-has-a-drawing-size-of-its-own) (a Synapse's drawing size).
    What a copy takes along is in [D97](../DECISIONS.md#d97-a-node-can-be-duplicated-and-a-signal-dropped-on-another-takes-its-place). 17d, 41 and 40a's folded buttons are confirmed.
  - New for 45: the right end of the pivot, which also changes a Text that is not turned. New for 46: upside down as a fifth direction, kept as two parts. New for 47: the section's name, and that everything is cut at the edge.
  - 42b, 45 and 47 wait for nobody. 46 has one question left, on the pivot.
  - **Next is 42b,** as round 13a comes before round 15 in the order table, then 30.

- 2026-12-29, slice 35 built. Krondor approved the sources and the six picks. fmt, clippy and all tests pass, but for those that need a graphics card or measure, which were not run: how pictures are drawn was not changed.
  **Nobody has seen or used it in the app yet, on Linux or Windows.**
  - Decided: "How Cortexes are in the Library" under [D60](../DECISIONS.md#d60-the-start-screen). `ui-layout.md` (Library, Cortexes) follows. No new dependency and no upgrade of the database; StarCalc and `starvizion-provider-api` are not changed.
  - **For Alan's builds:** once a Cortex is saved in the Library, a build from before this slice cannot list the Library.
  - "Done when", by tests in `app.rs`: a throttle Cortex saved from one Vizlet, used in another, follows the stick once its empty place has a Signal; one with an unknown device shows "missing", and follows the stick once that device is changed and its line matched; and the first Vizlet, the copy and the saved one never change each other.
    The Signal and the device are set on the graph there. Dropping a Signal on the box's empty place, and matching with the mouse, are tested in `copy_paste.rs` and `device_match.rs`.
  - Also by tests: the database gives a Cortex back exactly, with every kind of node in it, and keeps a node it cannot read (`crates/model/tests/database.rs`); a Cortex put back from a backup brings its sound (`putting_back.rs`); Undo and Redo, renaming, deleting, the filter and the card (`app.rs`).
  - "Must keep working", by tests: the Library's own tests for Vizlets and nodes pass unchanged.
  - Tests changed: `the_menu_of_a_box_copies_it_...` in `copy_paste.rs` said that the box's menu has no Save to Library, and now says that it has. Two in `database.rs` have a Cortex among what is saved, so they count one more.
  - To ask Alan: whether there should be templates of Cortexes, and which; whether the filter is called Cortexes (plan) or Cortex (mockup); and the six picks.
  - For 30: templates of Vizlets are in `LibraryPanel::template_vizlets`, and `use_card` with `Place::Tab` opens a copy of one in the editor.
  - For 36: a saved Cortex is one `Saved`, with an id of its own beside its `WholeCortex`. `SavedCortex::new` makes the copy an import needs.
  - **Next is 30,** New Vizlet from template, by the order table. 42b still waits for Alan.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan), neither done yet: the card in the four themes, its small pieces on a light and a dark picture, with six kinds and with counts of two digits; a Cortex dragged from the Library onto a graph, and a Signal dropped on its empty place; one with a device of somebody else's in it; and the line about what stayed behind.
- 2026-12-29, slice 37b built, and with it all of 37. Krondor approved the sources and the picks. fmt, clippy and all tests pass, but for those that need a graphics card or measure, which were not run: nothing they draw was changed.
  **Nobody has seen or used it in the app yet, on Linux or Windows.**
  - Decided: "How things are put back" under [D78](../DECISIONS.md#d78-after-05-export-import-and-backups). `ui-layout.md` (Undo and Redo, Global Settings), `holoframes-and-persistence.md`, the roadmap and the plan's 1.6a follow. No new dependency and no upgrade of the database; StarCalc and `starvizion-provider-api` are not changed.
  - "Done when", by tests: a deleted Vizlet comes back with the other one unchanged, with Undo, Redo and a restart, and everything comes back, also after a restart (`app.rs`); damaged, empty, foreign and newer backups are refused, and an older one is upgraded in a copy (`crates/model/tests/putting_back.rs`).
  - "Must keep working", by tests: the one that saves while ten backups are made is unchanged; and when everything cannot be put back, the database from before is in use and is saved (`app.rs`). No test was changed or removed.
  - Changed from 37a: `Database::set_aside` gives a second one in the same second a number. It would have written over the first.
  - Found: section 2.2 of the plan still has 37 on the list of slices to stop and ask Alan about. The picks are Krondor's approval so far, for Alan to change.
  - Not built, for Krondor and Alan to ask for: a button for a `.svb` that is somewhere else, and offering the newest backup when the database is damaged. A backup copied into `backups` by hand under its automatic name counts as one of this computer's.
  - For 36: `OpenedBackup` shows how to read a zip from outside, and `add_sound` with `Engram::set_sound_file` how to bring its sounds in. An import always makes a copy (`Library::add_copy`), so it does not need `add_old`.
  - For 35: a Cortex in the Library needs its line in a backup too. `UserLibrary::as_new`, `Saved::engrams_mut` and `backup_page.rs` go by `Saved` and `SavedKind`.
  - **Next is 35,** Cortexes in the Library, by the order table. 42b still waits for Alan.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan), neither done yet: the page in the four themes, with long names and in a small window; one thing put back, its picture on its card, and Ctrl+Z after Settings is closed; a sound put back that plays; everything put back while Vizlets are on, whose windows then follow the backup.
    On Windows above all that last one, as a file still in use cannot be renamed there.

- 2026-12-29, slice 37 split into 37a and 37b (Krondor), and 37a built. Krondor approved the sources, the new crates and the picks, and decided that a backup is one archive, `.svb`, with the sounds in it. fmt, clippy and all tests pass, but for those that need a graphics card or measure, which were not run: nothing they draw was changed.
  **Nobody has seen or used it in the app yet, on Linux or Windows.**
  - Decided: the `.svb` file and "How backups are made" under [D78](../DECISIONS.md#d78-after-05-export-import-and-backups), with a line under D77 and D105. `ui-layout.md` (Settings, Global Settings), `holoframes-and-persistence.md`, the roadmap and the plan's 1.6a follow. No upgrade of the
    database; StarCalc and `starvizion-provider-api` are not changed.
  - New crates: `zip` 9.10, which brings `typed-path`, `constant_time_eq` and `zeroize_derive`; and `jiff-tzdb` with `jiff-tzdb-platform`, on Windows only. `nix` 0.32 is in `Cargo.lock` too, for systems StarVizion is not built for.
  - "Done when", by tests: a second start on the same day makes no second one, and at the limit only the oldest automatic one goes (`crates/model/tests/backup.rs`); the same through the app, with a restart (`app.rs`).
  - "Must keep working", by a test: changes are saved, one after the other, while ten backups are made (`backup.rs`). A backup of a copy of Krondor's database, 446 KB, took 55 ms in a debug build and is 59 KB.
  - Changed from the plan: Backups is a section of Settings, not a dialog of its own, because of D80.
  - Tests changed: the settings test has the new setting, and the one of `folders.rs` the new folder. No test was removed.
  - Found: `jiff` 1.1 calls its type `ZonedDateTime`, not `Zoned`.
  - **Next is 37b,** Putting back. What was approved and found for it is in its entry.
  - **Tell Alan before he starts this build:** at the start, files in the `sounds` folder that nothing uses are deleted, also one he put there by hand.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan), neither done yet: Settings with a long list of backups, in the four themes and in a small window; the first start of a day, and a second one; Back up now while a Vizlet is on and moves; that the time in the list is the clock's, above all on Windows, whose time zones come from the new crate;
    a `.svb` renamed to `.zip` opens; and a start with many large sounds.

- 2026-12-29, slice 29 built. Krondor approved the sources and five picks. fmt, clippy and all tests pass, but for those that need a graphics card or measure, which were not run: nothing they draw was changed.
  **Nobody has used the templates in the app yet, on Linux or Windows.** Their cards and graphs were looked at as pictures drawn by a test.
  - Decided: "How the template Vizlets are built" under [D60](../DECISIONS.md#d60-the-start-screen), with a line under D90 and D94. `ui-layout.md` (Library) and `signals-and-synapses.md` (Libraries and templates) follow. No new dependency;
    StarCalc and `starvizion-provider-api` are not changed.
  - "Done when", by tests: the I-bar is one Path and both it and the marker go through a Synapse; the gauge stands, and lies down in a wide window, with the marker beside the bar and pointing at it at each end; every template runs without a Problem with no device and no chat,
    its device shows as missing, and its description says what it needs (`templates.rs`).
  - "Must keep working": the user's Vizlets and Library are the same before and after the templates are replaced, and the old templates stay when replacing fails (`crates/model/tests/database.rs`, `app.rs`).
  - Tests changed: those of `new_vizlet_place.rs` give windows, not only places; the ones on older databases take the two new columns off again.
  - **When a template changes,** or a type it is made of, `a_template_that_changed_has_a_new_number` fails. Raise `NUMBER` in `templates.rs` and put the new number and fingerprint in the test. Without a higher number nobody who has started StarVizion before gets the change.
  - Found: `+` in StarCalc does not join a text and a number; `format(n, 0)` makes the number a text first.
  - **For slice 30:** `LibraryPanel::template_vizlets` has the names and descriptions for its list. `use_in_editor` with a card of one opens the user's own copy in the editor, where a new Vizlet opens and with the outline.
  - **For slice 32:** a new template is a function and a line in `TEMPLATES`; `youtube_chat::examples` shows how its card gets example lines.
  - **Next is 37,** Backups, by the order table, then round 15. A backup leaves the templates out. 42b still waits for Alan.
  - **Tell Alan before he starts this build:** the database is upgraded (`0036__templates.sql`), and an older build cannot open it after that.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan), neither done yet: the eight cards, and the text when the pointer rests on one; each template on screen and in OBS; a real throttle picked on Throttle Gauge and Throttle Bar, and a stick on Stick Radar and Button Lights, also when full throttle is the other
    way round; the gauge while its window is dragged from tall to wide; the two chats with YouTube's Try buttons and with a live chat, also in a narrow window.

- 2026-12-29, slice 34c built, and with it slice 34. Krondor approved the sources and seven picks. fmt, clippy and all tests pass, but for those that need a graphics card or measure, which were not run: nothing they draw was changed.
  **Nobody has seen or used it in the app yet, on Linux or Windows.**
  - Decided: "How copying is built" under [D75](../DECISIONS.md#d75-cortexes-folding-part-of-a-graph-away), with a note under D97. `ui-layout.md` (Selecting, Duplicate, Copy and Paste, Cortexes), `vizlet-and-node-system.md` and the plan's 1.4 and 1.6 follow. No new dependency and no upgrade of the
    database; StarCalc and `starvizion-provider-api` are not changed.
  - "Done when", by tests: a copy in another Vizlet has parts of its own, and changing them leaves the first as it was; it has no device, an empty place for each of the two Signals, and one of them takes a new Signal with the formula kept (`copy_paste.rs`).
  - "Must keep working": Ctrl+C and Ctrl+V while a name is typed do nothing to the graph (`copy_paste.rs`). The tests on making, closing and ungrouping pass as they were. That a row keeps its formula and counts as 0 once its device is gone had no test; it was written on the old code first (`runtime.rs`).
  - Also by tests: one Undo for a paste, and a restart (`app.rs`); a device inside that took another's place; pasting twice; both menus; Duplicate of a Cortex, open, closed and with a loose node (`duplicate.rs`).
  - Asked for besides (Krondor): **a selected node lies in front of those that are not** (`stack.rs`). egui-snarl keeps its drawing order to itself, so StarVizion has it think the node was clicked, the way a screen reader clicks. If egui-snarl ever offers a call for it, use that.
  - Tests changed: `ways_in` in place of `wires_into`, and `show_like` takes a node (both `graph_rules.rs`).
  - Found: the test bench of `graph_editor.rs` keeps only the edits of a frame's last pass, and egui draws a frame twice where sizes change. Let it settle before a key press. The app takes the edits of each pass.
  - **Next is 29,** Vizlet templates, then 37, by the order table. 42b still waits for Alan; what 34c built for it is in its entry, and what 35 needs is in that one.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan), neither done yet: Copy and Paste between two Vizlets with the real clipboard, also after copying text elsewhere; the dashed pieces in the four themes; dropping a real stick's Signal on one; Paste where the right-click was, also zoomed out; the picture on a
    pasted box; and a selected node coming to the front, by a click on its name, Ctrl+F, Ctrl+D and a box, with open and collapsed nodes over one another.

- 2026-12-29, slice 34b built. Krondor approved the sources, nine picks and the database script. fmt, clippy and all tests pass, but for those that need a graphics card or measure, which were not run.
  **Nobody has seen or used it in the app yet, on Linux or Windows.** The picture on the box is tested only as far as what is asked for, not how it looks.
  - Decided: "How the closed box is built" under [D75](../DECISIONS.md#d75-cortexes-folding-part-of-a-graph-away), with a line under D85. `ui-layout.md` (Finding a node, Cortexes), `vizlet-and-node-system.md` and the plan's 1.4 follow. No new dependency;
    StarCalc and `starvizion-provider-api` are not changed.
  - "Done when", by tests: a Device, a Synapse and an Engram draw the same loose, made a Cortex, closed, opened and ungrouped, through another Synapse whose Kinesis turns them (`runtime.rs`); a named piece for each of two Signals from outside and for each way a
    drawing goes, the same layout after opening, and the Synapse plugged into another from its piece (`cortex_box.rs`).
  - "Must keep working": nothing that draws a Vizlet reads the Cortexes. Closing and opening change no node, name or wire (`cortex_box.rs`, `app.rs`).
  - Changed besides: a Signal swapped on a Synapse's own row goes through the same `Viewer::swap_signal` as on the box. The editor of a Synapse in a closed Cortex still needs its node, so it has a graph of its own with every Cortex open (`sync_all_open`).
  - Tests changed: the ones on older databases take the two new columns off again (`crates/model/tests/database.rs`), and StickDot's Cortex there is closed.
  - **Ask Alan:** a stick outside with 24 buttons on a Synapse inside gives 24 pieces on the box, by his rule of one for each wire. Does he want one piece for them all?
  - **Next is 34c.** What was found for it is in its entry.
  - **Tell Alan before he starts this build:** the database is upgraded (`0035__cortex_size.sql`), and an older build cannot open it after that.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan), neither done yet: the picture on the box, sharp when zoomed, live with the window in front and still behind a game; long names and many pieces on a narrow box; its colours in the four themes;
    dropping, pulling off and dragging pieces with a real stick; Collapse and Expand with a big Cortex, where nodes come to lie on others; Ctrl+F to a node in a closed one.

- 2026-12-29, slice 34 split into 34a, 34b and 34c (Krondor), and 34a built. Krondor approved the sources and four picks. fmt, clippy and all tests pass, but for those that need a graphics card or measure, which were not run: nothing they draw was changed.
  **Nobody has seen or used it in the app yet, on Linux or Windows.**
  - Decided: "How it is built" under [D75](../DECISIONS.md#d75-cortexes-folding-part-of-a-graph-away). `ui-layout.md` (Selecting, Duplicate, and Cortexes in place of Graph Groups) and `vizlet-and-node-system.md` follow. No new dependency and no upgrade of the
    database; StarCalc and `starvizion-provider-api` are not changed.
  - "Done when" of 34a, by tests: a Cortex is made of the selected nodes, renamed, dragged by its bar, ungrouped and deleted (`cortex.rs`); each of making, Ungroup and Delete goes back in one step, and it is there after a restart (`app.rs`).
  - "Must keep working": Ungroup gives back exactly the graph from before Make Cortex, wires, names and order included (`app.rs`), and nothing that draws reads the Cortexes. Selecting with Shift, dragging, deleting and copying several nodes at once,
    and moving the graph by a plain drag had no tests; they were written on the old code first and pass on the new (`selection.rs`).
  - Changed on purpose: all copies are selected after Ctrl+D, not only a single one. Ctrl+click on a selected node, or a box with Ctrl held, used to leave nodes out; now the click switches one and the box only adds. Ctrl+click on the empty graph leaves
    the selection as it is.
  - Tests changed: `a_node_is_in_one_group_at_most` put a NeuroNode in a group, which is refused now, and has a new name; `removing_a_node_takes_its_wires_layer_and_group_membership_with_it` did too, and leaves that part to a new test (both `graph_rules.rs`).
  - Found: a node cannot be added to a Cortex that is there, nor taken out, but by Ungroup and making it again. Neither the plan nor the mockup has a way. Ask Alan if he misses it.
  - **Next is 34b.** What was found for it and for 34c is in their entries.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan), neither done yet: Ctrl+click and the box with Ctrl and with Shift, also zoomed out; wires pulled with Ctrl and with Shift from a filled place, as before; Shift on a number box in a
    node; the frame's colours in the four themes; dragging a Cortex with many nodes; typing its name.

- 2026-12-29, slice 44b built. Krondor approved the sources and six picks. fmt, clippy and all tests pass, but for those that need a graphics card or measure, which were not run: nothing they draw was changed.
  **Nobody has heard or used it in the app yet, on Linux or Windows.**
  - Decided: "How an event plays it" under [D105](../DECISIONS.md#d105-a-sound-is-an-engram-and-its-file-is-starvizions-own-copy), with a note under D100. `ui-layout.md`, `vizlet-and-node-system.md`, `signals-and-synapses.md` and the plan's 1.2 and 1.2a follow. No new dependency;
    the database, StarCalc, `crates/sound`, `crates/youtube` and `starvizion-provider-api` are not changed.
  - "Done when", by tests, but not by ear: Try Super Chat plays the Audio in the running app, mute and switching the Vizlet off stop it, and mute is there after a restart (`app.rs`); each Super Chat in the queue plays it as its turn
    begins (`runtime.rs`). **OBS is not checked.**
  - "Must keep working": the tests on triggers, tiers, many buttons and an idle stream pass as they were. New: with an Audio an idle stream still runs nothing (`runtime.rs`). Previews and Try it have no test of their own: they
    never ask for `sounds_due`. How smoothly the windows run while a sound plays was not measured.
  - Also by tests: the Volume a formula gives, copies, hidden NeuroNodes, a chain, an event already on, more seconds set, a tier switched on (`runtime.rs`); an Audio on top of many buttons, and alone (`when_pressed.rs`);
    an Audio is no Engram to pick for a button (`buttons_tab.rs`).
  - Tests changed: the settings test (`settings_dialog.rs`) has the two new settings, and `listen` in `sounds.rs` takes no volume any more. No test was removed.
  - **For later slices:** a template (29) can have an alert with a sound. Twitch's events (32) play sounds by being a Showing, with a Count in the same group so that two in a row are told apart.
  - **Next is 34,** Cortexes in the graph, the first of round 14. 42b still waits for Alan's answer.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan), neither done yet: Try Super Chat twice in a row with the Vizlet on, with a drawing and with an Audio alone; the Vizlet switched off, and mute, while a long sound
    plays; the volume in Settings; how 🔊 and 🔇 look, light and dark; the line "stays silent" with a stick's button; a chat line as the trigger in a fast chat; and a recording or a stream made with OBS.

- 2026-12-29, slice 44 split into 44a and 44b (Krondor), and 44a built. Krondor chose the design, an Engram and not a node, and approved the sources with the two new dependencies, `rodio` and `rfd`. fmt, clippy and all tests pass, but for
  those that need a graphics card or measure, which were not run. A test sound was played through the real output on Linux. **Nobody has used it in the app yet, and nothing was tried on Windows.**
  - **Tell Alan before he starts this build:** the database is upgraded (`0034__audio.sql`), and an older build cannot open it after that. On Linux, building now needs ALSA's headers (`libasound2-dev`); CI installs them.
  - Decided: [D105](../DECISIONS.md#d105-a-sound-is-an-engram-and-its-file-is-starvizions-own-copy). `vizlet-and-node-system.md`, `ui-layout.md` and the plan follow it. StarCalc, `crates/youtube` and `starvizion-provider-api` are not changed.
  - An Audio is the first shape without a look. `Engram::is_drawn` says so; what goes over all shapes has to ask it.
  - Found: `rodio` skips what it cannot decode without saying so, so `Sound::read` compares the length. Its default way to open an output tries every other one when the first fails, which is not used.
  - To check by hand: the window of Choose file on both systems, and Listen on Windows, also after changing the default output while it plays.
  - **Next is 44b.** What was found for it is in its entry.
- 2026-12-29, slice 43b built. Krondor approved the sources, and that a tier that is off turns Showing off everywhere. fmt, clippy and all tests pass, but for those that need a graphics card or measure, which
  were not run: nothing they draw was changed. **Nobody has seen or used it in the app yet.**
  - **Tell Alan before he starts this build:** the database is upgraded (`0033__plugin_picks.sql`), and an older build cannot open it after that. And Super Chats are gone from the chat history of Vizlets he has.
  - Decided: "Picking by a Super Chat's tier" under [D104](../DECISIONS.md#d104-triggers-sound-and-a-plugin-that-reacts-to-an-event), and the note under [D94](../DECISIONS.md#d94-super-chats-and-memberships-take-turns-and-super-chats-are-in-the-chat-history), whose title stays because of
    the links to it. `signals-and-synapses.md`, `ui-layout.md`, `plugin-development.md` and the plan follow. No new dependency; StarCalc is not changed.
  - **`starvizion-provider-api` is added to,** compatibly: `Pick`, `Item::picks` and `Item::pick`. Nothing that was there changed.
  - "Done when", by tests, but not in the app: with tiers 1 to 4 off, a small Super Chat on WHEN PRESSED draws nothing, costs nothing and has its turn, and a large one waiting behind it appears for its
    seconds (`runtime.rs`); every other item is the same with a tier off (`plugins.rs`); the history without Super Chats and memberships (`feed.rs`).
  - Also by tests: a square clicked in Selected Node, Undo, Redo, and the node saved to the Library and used after a restart (`app.rs`); the squares inside the node at its usual and its narrowest width
    (`when_pressed_box.rs`); the upgrade and the reading back (`tests/database.rs`).
  - Tests changed: two in `feed.rs` that expected Super Chats in the history now expect them out of it, and "each try is the next example" (`youtube_chat.rs`) looks at whose turn it is instead of the history.
    `BEFORE_PLUGINS` in `tests/database.rs` takes the new table back too. No test was removed.
  - **Good to know when trying it:** Try Super Chat goes through tiers 1, 2, 3, 5 and 7, so with only high tiers on the first clicks start nothing, and each still has its turn. "Type your own" has the tier.
  - **For later slices:** Twitch's bits (32) can have picks the same way; which pick an event is, is for its `Plugin` in `plugins.rs` to say, as `YouTube::is_picked` does.
  - **Next is 44,** which starts with a plan for Krondor and builds nothing before that is agreed.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan), neither done yet: how the squares look on the node and in Selected Node, light and dark, and whether an off one can be told from an on one;
    a click on a square on the node, also zoomed out; two YouTube nodes, one for the small tiers and one for the large, each starting its own drawing; a chat Vizlet with Super Chats coming in.

- 2026-12-29, slice 43 split into 43a and 43b (Krondor), and 43a built. Krondor approved the sources. fmt, clippy and all tests pass, but for those that need a graphics card or measure, which were not run: nothing they
  draw was changed. **Nobody has seen or used it in the app yet.**
  - **Tell Alan before he starts this build:** the database is upgraded (`0032__plugin_triggers.sql`), and an older build cannot open it after that. Plugin nodes made before get their pieces when their Vizlet is open.
  - Decided: "How a trigger is built" under [D104](../DECISIONS.md#d104-triggers-sound-and-a-plugin-that-reacts-to-an-event). The plan's 1.4, `ui-layout.md`, `signals-and-synapses.md` and `plugin-development.md` follow it. No new
    dependency; StarCalc, `crates/youtube` and `starvizion-provider-api` are not changed.
  - Appear goes on first with a trigger (Krondor confirmed it on 2026-12-29).
  - "Done when", by tests, but not in the app: a Super Chat on WHEN PRESSED appears, lights up and grows for its 3 seconds and goes by itself, with the plugin not plugged in (`runtime.rs`); its piece dragged from the node onto the
    Synapse, with the two pictures (`when_pressed_box.rs`); Try Super Chat reaches it in Try it (`try_it.rs`).
  - "Must keep working": the tests on items read by name, the plugin's own piece, WHEN PRESSED with buttons and an idle stream pass as they were. New: after a trigger goes off nothing runs any more; a formula
    typed with the item's name gives the same once the piece is wired too (`runtime.rs`); a second YouTube's trigger leaves that name alone (`pin_names.rs`).
  - **Found and fixed while building:** on a narrow Plugin node the rows already ran past its edge with 600 seconds set, and the piece would have lain on the switch. The values now get less room there, and the narrowest is 250 wide, not 230.
  - Tests changed: two helpers, for what they call: `seen_of` (`when_pressed_box.rs`) hands over the wire's start and not its Signal, and the lamp's test (`buttons_tab.rs`) is asked for an output of the graph. `BEFORE_PLUGINS`
    in `tests/database.rs` takes the new table back too, and `youtube_node` there has two triggers. No test was removed.
  - **For later slices:** Twitch's events (32) get their pieces by being a Showing in its description. `Graph::trigger_at` is to a trigger what `signal_at` is to a Signal: what looks at one mostly has to look at the other.
  - **Next is 43b,** whose questions Krondor answered on 2026-12-29. It also takes Super Chats out of the chat history.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan), neither done yet: how the small piece looks at the end of a row, on a node of the usual size and on a narrow one; dragging it, and a wire from its nib, onto WHEN PRESSED and
    onto a row; its group folded; Try Super Chat from Input sources with the Vizlet on, and in Try it; the seconds changed while it shows.

- 2026-12-29, slice 42 split into 42a and 42b (Krondor), and 42a built. Krondor approved the sources and three picks. fmt, clippy and all tests pass, but for those that need a graphics card, which were not
  run: nothing they draw was changed. **Nobody has used it in the app yet.**
  - Decided: under "How the Library is built" in [D60](../DECISIONS.md#d60-the-start-screen). `ui-layout.md` follows it. No new dependency; the database, StarCalc and `starvizion-provider-api` are not changed.
  - "Done when", by tests in `app.rs`: a node saved from its menu with the right pane folded and open, Undo, a restart; only the node clicked, with another one selected; and what is said when nothing can be saved.
  - **Found and fixed while building:** when the Library cannot be used, Save to Library said so only in the Library, which may be folded away or behind Selected Node. It now says so above the graph too.
  - **For later slices:** `say_done` (`graph_editor.rs`) is for something that went well where the user cannot see it.
  - **42b waits for Alan's answer.** What was found for it is in its entry: where a pasted drawing goes, and the clipboard.
  - **Next is 43.**
  - **To check by hand,** on Linux (Krondor) and Windows (Alan), neither done yet: a right-click on a node's name and on the rest of it, with the right pane folded and open.

- 2026-12-29, slice 17d built. Krondor approved the sources and five picks. fmt, clippy and all tests pass; so do the 18 tests that need a graphics
  card, on Krondor's Linux machine; those that measure were not run. **Nobody has used it in the app yet.**
  - **Tell Alan before he starts this build:** the database is upgraded (`0031__gradient_over.sql`), and an older build cannot open it after that. Krondor said he will.
  - Decided: "How it is built" under [D103](../DECISIONS.md#d103-a-gradient-can-lie-over-the-whole-vizlet). `ui-layout.md`, `signals-and-synapses.md` and `vizlet-and-node-system.md` follow it. No new
    dependency; StarCalc and `starvizion-provider-api` are not changed.
  - "Done when", by tests: Alan's bar from the stick to the pixels of its card, with the In Synapse switch on and off, and that nothing runs while the stick is still; a Signal on `GradientOver`, the window's
    size and the preview's; a chain and a later Kinesis; copies (`runtime.rs`); a shape with its outline, and words, still, moved, sliding, turned, larger, mirrored and slanted, and words that wave, go by
    and are bold (`layer.rs`); Linear and Radial over a box (`render/src/gradient.rs`); the buttons on the node and on the row (`glia_node.rs`); the upgrade (`tests/database.rs`).
  - **Not covered by a test:** the buttons in Selected Node, which draws the same rows as the node, and the gradient over the Vizlet together with a glow or a blend mode by their pixels.
  - **Tests changed,** none removed: the list of names in `model/src/gradient.rs` and the number of rows in `synapse_rows.rs` have one more; `BEFORE_BLEND` and `BEFORE_GRADIENT` also take back 0031, and the
    layout 29 test resets the new value.
  - **For later slices:** `Gradient::over` in `render` is any box of the window, in its coordinates. A new list on a gradient is one more arm in `option` and `set_option` (`model/src/gradient.rs`).
  - **Next is 42.** Its first part waits for nobody, its second for Alan's answer on Copy.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan), neither done yet: over a game, in OBS and in the headset:
    - Alan's bar with a real stick, In Synapse on and off, and whether the note under GRADIENT is clear.
    - Radial over the Vizlet, on a shape in a corner and on one that turns.
    - Words that wave or go by, and copies with an offset, some of them past the edge.
    - With a glow "as Engram" and with Add. Also the preview in the Synapse's editor, and the Vizlet's card.

- 2026-12-29, slice 41 built, as its approved plan says. fmt, clippy and all tests pass, but for those that need a graphics card, which were not run: nothing they draw was changed. **Nobody has used it in the app
  yet:** it ran only in tests, and the node was looked at in pictures a test drew, dark and light.
  - Decided: "How it is built" under [D102](../DECISIONS.md#d102-the-synapse-node-one-drop-zone-and-copies-that-fold), with Krondor's picks marked. `ui-layout.md` follows it. No new dependency; StarCalc and
    `starvizion-provider-api` are not changed, and the database needs no upgrade.
  - **Tell Alan:** a build older than this one cannot read a Synapse whose Copies is folded, so he should not go back to one.
  - "Done when", by tests: each of the five kinds in its place, near the zone's corner, and the zone still last; a wire; the question for a second Kinesis or Glia; an axis refused and a button on WHEN PRESSED
    (`graph_editor.rs`); the fold, its words, a mistake, a long one that leaves the node as wide, and that switching on opens it (`copies_box.rs`); buttons that leave it folded (`when_pressed_box.rs`); a
    duplicate (`duplicate.rs`); a restart (`tests/database.rs`).
  - **Tests changed,** none removed. In `graph_view.rs` the list of a Synapse's pins has no empty rows any more, and two tests about sockets have new names. In `graph_editor.rs` YouTube on the zone is no longer among
    what is refused, as it is attached. The words of the messages in `glia_node.rs`, `graph_editor.rs` and `app.rs`.
  - **Found, and left as it is:** the brief said cards from the Library go on the zone "as far as the sockets take those today", and the sockets never took them. A card let go on a Synapse becomes a loose node on
    the graph. If it should be attached, that is a slice of its own.
  - **For later slices:** a new kind that a Synapse takes is one more arm in `attach` (`graph_editor.rs`) and in `where_it_goes` (`synapse_rows.rs`), which has every "goes on" message.
  - **Next is 17d.**
  - **To check by hand,** on Linux (Krondor) and Windows (Alan), neither done yet:
    - all five kinds onto the zone by the name, by a wire from the nib, and YouTube's icon from Input sources; also in the Synapse's own editor, and on a narrow node.
    - a second Kinesis and a second Glia on it, Yes and No.
    - Copies folded, with a mistake in it, switched off and on again, and after a restart; and all the buttons of a stick dropped on a new Synapse.
    - whether the zone can be seen well enough in all four themes.

- 2026-12-29, slice 19 built, and with it all of Glia but 17d. Krondor approved the sources and four picks. fmt, clippy and all tests pass, and so do the tests that need a graphics
  card on Krondor's Linux machine. **Nobody has looked at it on a screen,** and none of it has run on Windows.
  - **Tell Alan before he starts this build:** the database is upgraded (`0030__glia_blend_tint_pulse.sql`), and an older build cannot open it after that.
  - Decided: "How the blend mode, the tint, the pulse and the flicker are built" under [D70](../DECISIONS.md#d70-glia-effects), **(ours)** for Alan to change, with the known limits.
    `ui-layout.md` and `vizlet-and-node-system.md` follow it. No new dependency; `starvizion-provider-api` is not changed.
  - "Done when", by tests: each alone, driven and in a chain, and that nothing ticks without a pulse or a flicker (`runtime.rs`); the pulse and the flicker over time (`effects.rs`); the
    tint on a fill, a gradient and an outline (`vizlet_picture.rs`); the node's boxes and the Synapse's rows (`glia_node.rs`); a formula with a mode's name (`synapse_check.rs`); Undo (`app.rs`);
    the upgrade (`tests/database.rs`). By pixel tests (`gpu_effects.rs`): each mode over a colour and over nothing, solid and see-through; overlapping copies; Add with a glow, a blur and an
    edge fade; Multiply with its own shadow.
  - **Not covered by a test:** a tinted glow "as Engram" and a tinted word by their pixels, and a blend mode in the preview and on a card.
  - "Must keep working": the pixel tests of slices 18a to 18e and of the preview pass unchanged. A picture without soft effects is drawn as before.
  - **Found and fixed while building:** four buttons side by side made the Glia's node wider, so that its switches lay under the Synapse beside it. They are two by two, as in the mockup.
  - **Tests changed,** none removed: `a_glias_rows_are_in_the_order_of_its_groups_the_edge_fade_after_the_gradient` is now `…_the_flicker_last`, as there are groups after it;
    `a_new_glia_opens_with_every_group_folded` has the two new groups; `BEFORE_GRADIENT` also takes back 0030, and the test that uses it resets the new values.
  - **What it costs** on that machine (RTX 3090), a release build, no game running, one frame at 300 × 300 (`what_blend_modes_cost`, `#[ignore]`d). Multiply costs what Add does, and
    1920 × 1080 about the same:

    | | No effects | Add | Outer glow, 8 px | Outer glow and Add |
    |---|---|---|---|---|
    | 20 dots on each other | 0.18 | 0.78 | 1.4 | 1.5 |
    | 100 dots on each other | 0.20 | 2.9 | 6.1 | 6.1 |
    | 100 large ones on each other | 0.26 | 3.1 | 6.9 | 6.9 |

  - **The trial stays:** `trials/effects` was to go now, but Alan's cost with Elite Dangerous running is still to be measured.
  - **For later slices:** a new list on a Glia needs its options in `list_options` (`engram.rs`), and more than two show as a list that opens on a Synapse's row. 17d changes the
    gradient, which the tint goes over (`paint` in `vizlet_picture.rs`).
  - **Next is 41,** in round 13a.
  - **To check by hand,** in all the ways to play: over a game, click-through, in OBS, and in the headset. **On Linux (Krondor): not checked yet. On Windows (Alan): not checked yet.**
    - Add, Screen and Multiply on an Engram over another one, and over nothing with the game behind: no box, and no glare.
    - Copies that overlap with Add, with a glow too, and whether the game stays smooth.
    - A tint over a gradient, over words with emoji, and with a glow "as Engram".
    - A pulse, its speed on an axis, and a light flicker. The Vizlet is idle again when both are at 0.
    - A button on Blend mode, and its two lists. The Glia's node, Selected Node and a narrow Synapse.
    - The card in LIBRARY of a Vizlet that pulses.

- 2026-12-29, slice 22c built, as its approved plan says. fmt, clippy and all tests pass. **Nobody has used it in the app yet:** it ran only in tests.
  - Decided: [D93](../DECISIONS.md#d93-spin-adds-up-over-time), with Krondor's answer that full stick stays full with `deadzone()`, and what is **(ours)**.
    `starcalc-expression-engine.md`, `signals-and-synapses.md` and `ui-layout.md` follow it. No new dependency; the database and `starvizion-provider-api` are not changed.
  - "Done when", by tests: the speed at 60 and 144 frames a second, half stick, the other way, standing still, past 360 and below 0, evenly after a day, a branch not
    taken, around `smooth()` and `deadzone()`, and `deadzone()` itself (`evaluate.rs`); each Engram and each copy by itself, in the Multiplier box too (`synapse.rs`);
    refused in an Engram (`engram_formula.rs`); a drawing that keeps turning, and starts again at 0 when its Synapse is changed (`runtime.rs`).
  - **Found and fixed in `runtime.rs`:** when egui ran a second pass in a frame and an input had changed, the time since the first pass was counted then and again at the
    next frame. `smooth()` hid it; `spin()` would have added it up. A second pass now counts as no time.
  - **Known, and left as it is:** a Synapse with `spin()` is worked out every frame, also while the stick is at 0, as one with `smooth()` is. The Vizlet is redrawn only when something changed.
  - **Next is 19,** the last slice of round 13. After it comes 41, in round 13a.
  - **To check by hand** (Krondor, and Alan with the tunnel of squares):
    - `Rotation = spin(Roll, 180)` with a real stick: half and full, both ways, and let go. Then with `deadzone(Roll, 0.05)` around it, hands off the stick.
    - `Position X = deadzone(Axis1, 0.05)`: the dot rests in the middle, and full stick still brings it to the edge.
    - `spin()` and `deadzone()` under FUNCTIONS in the Synapse editor, and whether their help on hover is clear.

- 2026-12-29, no slice built: Alan's answers on `spin()` and new requests of Alan and Krondor are in the plan ([Requests-2026-12-29.md](../decisions/Requests-2026-12-29.md)).
  - Decided: [D93](../DECISIONS.md#d93-spin-adds-up-over-time) is complete, so 22c waits for nobody; [D102](../DECISIONS.md#d102-the-synapse-node-one-drop-zone-and-copies-that-fold) and
    [D103](../DECISIONS.md#d103-a-gradient-can-lie-over-the-whole-vizlet) are new.
  - Also decided: [D104](../DECISIONS.md#d104-triggers-sound-and-a-plugin-that-reacts-to-an-event), Krondor's answers on triggers, and that StarVizion should play sound.
  - New slices, all in round 13a **(ours)**: 41, 17d, 42, 43 and 44. 42 waits for Alan's answer on Copy, though its first part does not. 44 starts with a plan for Krondor.
  - **Next is 22c,** which comes before 19 in round 13.

- 2026-12-28, slice 40b part 2 built, as its approved plan says. fmt, clippy and all tests pass. **Nobody has used it in the app yet:** it ran only in tests, and the view was looked at in a picture
  a test drew.
  - Decided: [D101](../DECISIONS.md#d101-each-button-its-own-place-and-engram), under "Place buttons", with Krondor's three picks marked. `ui-layout.md` and `signals-and-synapses.md` follow it. No new
    dependency; StarCalc, the database, the Vizlet windows and `starvizion-provider-api` are not changed.
  - By tests: a button dragged alone and several together, the edge, the handle with and without Shift, a hidden button, the user's lines, the button held in TRY IT, and the line about a later
    Synapse (`place_buttons.rs`); what is behind the buttons, that it runs only in this view and not while nothing changes, and what lies over what (`synapse_preview.rs`); one Undo for a drag, Redo
    and a restart (`app.rs`). No test was removed or changed.
  - **Found:** egui keeps layers in the order they are first made in, and the picture behind is there a frame later than the view. So all the layers of the view are made before any is painted on.
  - **Not covered by a test:** glows behind the buttons and on them, which are drawn off screen.
  - **Next is 19,** the last slice of round 13 that waits for nobody: 22c waits for Alan's answers.
  - **To check by hand** (Krondor), beside what part 1 and 40a have open below:
    - a real stick with its axes on the same Vizlet: Edit, Place buttons, press a button and drag the one that is marked, until all are where they are on the stick. Compare with the Vizlet's window.
    - several picked with Ctrl, in the picture and in BUTTONS; then the handle, with and without Shift.
    - whether what is behind is dimmed enough, and the boxes are not in the way, in a light theme too.
    - with a Glia that glows on the buttons, and on what is behind them.
    - with Appear on, that a released button can be found.

- 2026-12-28, slice 40b part 1 built, as its approved plan says. fmt, clippy and all tests pass. **Nobody has used it in the app yet:** it ran only in tests, and the tab was looked at in a picture
  a test drew.
  - Decided: [D101](../DECISIONS.md#d101-each-button-its-own-place-and-engram), with Krondor's four picks marked. `ui-layout.md` and `signals-and-synapses.md` follow it. No new dependency; StarCalc,
    the database and `starvizion-provider-api` are not changed.
  - By tests: a change on picked lines, another Engram, Arrange for some and for all, an angle, Fit, an Engram taken out, and the pictures of two shapes (`buttons_tab.rs`); every copy stays where it is
    when a ring becomes places, and lights with its own button (`runtime.rs`, 4 buttons); the user's lines stay (`each_button.rs`, `button_blocks.rs`); Undo, Redo and a restart (`app.rs`).
  - **Known, and left as it is:** a number is one Undo each time it is typed, also for many lines; and the tab does not follow the button that is pressed, it only lights its lamp.
  - **For part 2:** `each_button::change` with `Change::Place` sets one axis to one value for all the named buttons. Dragging several needs a move by a distance, which is to build. `ButtonsTab` keeps
    which buttons are picked; the picture has to share that.
  - **Next is part 2 of 40b.** 19 is still open in round 13, and 22c waits for Alan's answers.
  - **To check by hand** (Krondor), beside what 40a has open below:
    - a real stick on a Synapse with a Capsule and a Triangle: Edit, BUTTONS, pick four lines and give them the Triangle; then press them.
    - whether the lamps are enough to find a button in a list of 24, and whether the lines have room in a narrow window.
    - Fit, then resize the Vizlet's window.

- 2026-12-28, slice 40a part 2 built, as its approved plan says. fmt, clippy and all tests pass. **Nobody has used it in the app yet:** it ran only in tests, and the nodes were looked at in a picture
  a test drew.
  - Decided: [D100](../DECISIONS.md#d100-one-look-for-many-buttons), under "Arrange" and "One wire", with Krondor's four picks marked. It changes D64 for buttons. `ui-layout.md` and
    `signals-and-synapses.md` follow it. No new dependency; StarCalc, the database and `starvizion-provider-api` are not changed.
  - "Done when", by tests: each arrangement is read back from its formulas, and the user's lines stay (`arrangement.rs`, `many_buttons.rs`); the buttons, a number typed, the switch, and what is grey
    (`arrange_box.rs`); one wire, and the right-click (`wires.rs`); Undo and a restart (`app.rs`).
  - **Measured:** 24 lit copies cost 0.1 ms to work out and under 2 ms to draw, so neither needs work. What the graph costs with every button of a stick wired was not measured.
  - **Known, and left as it is:**
    - After buttons are taken off, a grid keeps its columns, so with fewer buttons than columns it is left of the middle.
    - An oval ring, made by typing another radius in one of the two lines, counts as the user's: Arrange is grey, and × on the last button leaves those lines.
  - **For 40b:** `Block::placed` in `many_buttons.rs` says whether the copies are where Arrange or the user put them. `OffsetX = pick(copy, ...)` would be a third answer; until then it counts as the user's.
    `Block::arranged` writes the lines, and `only_one` leaves out those `is_placing` knows.
  - **Next is 40b;** its plan has to be made and approved first. 19 is still open in round 13, and 22c waits for Alan's answers.
  - **To check by hand** (Krondor), beside what part 1 has open below:
    - BUTTONS of a real stick on a Synapse, then each of the four, and dragging a number while the Vizlet is in view.
    - folding a group and BUTTONS with wires on them: whether it is clear where a button went, and what the one wire stands for.
    - a right-click on that wire, then Undo.

- 2026-12-28, slice 40a part 1 built, as its approved plan says. fmt, clippy and all tests pass. **Nobody has used it in the app yet:** it ran only in tests, which draw the graph
  without a window.
  - Decided: [D100](../DECISIONS.md#d100-one-look-for-many-buttons), where what is not Krondor's is **(ours)**. `ui-layout.md`, `signals-and-synapses.md` and `starcalc-expression-engine.md` follow
    it. No new dependency; the database and `starvizion-provider-api` are not changed.
  - "Done when", by tests: one drag gives a copy for each button, in a ring that turns, with no formula typed (`when_pressed_box.rs`, 12 buttons); each copy lights with its own
    button only (`runtime.rs`, 4 buttons); 101 buttons are refused; × takes one copy along (`when_pressed.rs`); a new name comes into the box (`many_buttons.rs`); Undo and a restart
    (`app.rs`, 2 buttons). **24 at once was not drawn or measured:** that is in part 2.
  - **Known, and left as it is:**
    - If the top Engram is changed for another, the box keeps the old one's name and says so, as in D73.
    - The count is written anew when a button comes or goes, also where the user had typed a grid.
    - The radius is worked out when the ring is made. A larger Engram or another window size does not change it.
  - **For part 2:** `Block` in `many_buttons.rs` reads back which lines are StarVizion's; Arrange has to know its other forms there too. The folded list ends all its wires in one place
    already (`end_wires_at`), but each wire is still drawn. `Section::Buttons` is the fold.
  - **For 40b:** `only_one` takes the ring's lines out for the pictures, and would have to know lines such as `OffsetX = pick(copy, ...)`.
  - **Next is part 2 of 40a;** its plan is approved. 19 is still open in round 13, and 22c waits for Alan's answers.
  - **To check by hand** (Krondor), beside what 39a and 39b still have open:
    - a new Engram (Capsule), a new Synapse, and BUTTONS of a real stick dragged onto it: a ring in which each copy lights with its own button.
    - whether the piece at the right of BUTTONS is found by a person who has not read the docs, and is not in the way of folding.
    - how the graph and the Vizlet run with every button of the stick on one Synapse, with Light up on.
    - how 24 wires from one stick look in the graph, before part 2.

- 2026-12-28, slice 39b built, as its approved plan says. fmt, clippy and all tests pass. **Nobody has used it in the app yet:** it ran only in tests, and the node was looked at
  in a picture a test drew.
  - Decided: [D99](../DECISIONS.md#d99-when-pressed-one-button-and-what-the-drawing-does), where what is not Krondor's is **(ours)**. `ui-layout.md` and `signals-and-synapses.md` follow it. No new dependency; the
    database and `starvizion-provider-api` are not changed.
  - **Found and fixed in `off_screen.rs`:** a picture of only a part of the window came out empty if that part was farther from the window's corner than the image is large.
    The close-up in the Synapse editor's preview draws glows the same way. No test looked at such a part; one does now, but it needs a graphics card, so the build
    server does not run it.
  - "Done when", by tests: a drop and one click give an outline that fills and glows, and what is drawn on an idle, folded, collapsed or unseen node (`when_pressed_box.rs`); each
    effect on, off and on again, five effects on one wire, rows of the user's (`when_pressed.rs`); Undo and a restart (`app.rs`).
  - **Measured,** 24 Synapses in view, release build: 3.3 ms to work the pictures out after a change, about 25 ms to draw 48 on their own thread. While a number is dragged the first is
    paid each frame. The two tests that print it are `pictures_of_24_synapses` and `forty_eight_small_pictures`.
  - **Not there:** a wire pulled from a nib and let go on the Synapse's body, not on a hole, does nothing, as before. The button dragged by its name works.
  - **For slice 40a:** the button is one input on the row `WhenPressed`, and `button_on` gave the first. `plug` refused a second one, which is where many come in (since 40a: `buttons_on`).
  - **Next is 40a** in this branch; its plan has to be made and approved first. 19 is still open in round 13, and 22c waits for Alan's answers.
  - **To check by hand** (Krondor):
    - with a person who has not read the docs: a new Engram and Synapse, a button let go on it, then "make it glow too".
    - whether the pictures come in the app, and how the graph feels with many Synapses while a number is dragged.
    - Grow, whose Kinesis is a tall node, on a graph with little room left of the Synapse.
    - the light theme, and a node made narrow.

- 2026-12-28, slice 39a built. Krondor approved the plan of 39 and took all picks (1A 2A 3A 4A). fmt, clippy and all tests pass. **Nobody has used it in
  the app yet:** it ran only in tests, which draw the graph without a window. 38 was not committed yet when it was built.
  - Decided: [D98](../DECISIONS.md#d98-a-button-switches-a-row-between-a-released-and-a-pressed-value), where what is **(ours)** is marked. `ui-layout.md` and
    `signals-and-synapses.md` follow it. No new dependency; the database and `starvizion-provider-api` are not changed.
  - **Not said in the plan:** a pivot starts at 1 pressed, not 10, which is far outside the drawing. In Pixels a position starts at 50 px, as a row does not
    know the window's size. A start that is what the node has already becomes half of it. A piece added to such a formula from the StarCalc pane puts brackets around
    what was there, so that it counts for both values.
  - "Done when", by tests: 35% and 100% on an alpha, and every kind of start (`button_values.rs`); a rename, a swap, × and a second Signal, a formula made before,
    Fit and Pixels (`synapse_rows.rs`); the boxes and the way back (`glia_node.rs`); what is drawn (`runtime.rs`); Undo, Redo and a restart (`app.rs`).
  - "Must keep working": the tests of axes, the amount boxes of D95 and typed formulas pass; those that expected `(Button1 ? 1 : 0)` expect the two values now.
  - **For slice 39b:** its effects can fill rows through `ButtonValues::formula`. A row's values are read back only for the Signal on that row
    (`made_from`), so rows that read the button by name need their own way to be recognised.
  - **To check by hand** (Krondor):
    - a button on Opacity, on the outer glow and on Fill colour: whether Released and Pressed are found and understood without a manual.
    - whether grey reads as "follows the node", in the light and the dark theme.
    - the two boxes on a node made narrow, and the colour boxes, whose picker no test opened.

- 2026-12-28, slice 38 built. Krondor approved the plan and took both picks (1A 2A). fmt, clippy and all tests pass. **Nobody has used it in the
  app yet:** it ran only in tests, which draw the graph without a window.
  - Decided: [D97](../DECISIONS.md#d97-a-node-can-be-duplicated-and-a-signal-dropped-on-another-takes-its-place), where what is **(ours)** is marked.
    `ui-layout.md` and `signals-and-synapses.md` follow it. No new dependency; the database and `starvizion-provider-api` are not changed.
  - **Not as in the brief:** after several nodes selected with Shift are duplicated, the originals stay selected, not the copies. egui-snarl keeps
    that selection to itself and cannot be told another. One node by itself: its copy is selected.
  - "Done when", by tests: the copy looks the same and is its own, the wires, the place in a NeuroNode's list and in a later Synapse, several at
    once, the Multiplier box, Ctrl+D also while typing, the menu (`duplicate.rs`); the swap on every row and refused whole, the 20 pixels and
    the edge (`synapse_rows.rs`); the name in the formula after a swap, one Undo, Redo, and a restart (`app.rs`).
  - "Must keep working": the tests of Save to Library, Delete, several Signals on a row and the order in a NeuroNode pass unchanged.
  - **For slice 39:** `swap_signal` changes only wires, so what 39 writes into a formula stays through a swap.
  - **Next is 39** in this branch. 19 is still open in round 13, and 22c waits for Alan's answers.
  - **To check by hand** (Krondor):
    - a stick's button set up once, its Synapse duplicated with Ctrl+D, and the next button dropped on the name of the first.
    - whether the frame around the name is clear enough while a Signal is dragged over it, and whether adding a second Signal beside it is still easy.
    - the right-click on a title bar, on the name and on an empty part of a node.

- 2026-12-28, slice 26c built. Krondor approved the sources and the five picks, with `GetMonitorInfoW` for the taskbar on Windows. fmt, clippy and all tests
  pass. **Nobody has made a new Vizlet on a screen yet, and the Windows call has never been compiled for Windows or run there:** it was only type-checked on
  Linux, by itself. CI's Windows job is the first to build it.
  - **Tell Alan before starting this build:** the database is upgraded (`0029__window_outline.sql`), and an older build cannot open it after that.
  - Decided: "How it is built" under [D90](../DECISIONS.md#d90-a-new-vizlet-opens-at-the-top-right-with-an-outline), **(ours)** for Alan to change; D47 is amended for the third
    module with `unsafe` code; `ui-layout.md` follows it. A new dependency on Windows only, `windows-sys`, in a version eframe already builds.
    `starvizion-provider-api` is not changed.
  - **Changed from the brief:** the monitor is asked for when a Vizlet is made, not taken from `MonitorsLink`, which is as it was when StarVizion started.
    The button's icon is a square on the round button.
  - "Done when", by tests: the corner, the next one beside it, all places taken, a small screen (`new_vizlet_place.rs`); a taskbar at any edge, and
    several monitors (`main_screen.rs`); the outline is two pixels inside the edge at 100%, 150% and 200% (`vizlet_windows.rs`); its switch is undone, redone,
    duplicated and there after a restart, and a moved Vizlet comes back where it was left (`app.rs`); the button (`graph_editor.rs`).
  - "Must keep working": existing Vizlets have no outline (`tests/database.rs`, `a_window_of_layout_28_…`); only a change of the outline redraws an idle window
    (`vizlet_windows.rs`); dragging, Locked, Always on top and click-through were not touched, and their tests pass.
  - **Tests changed,** none removed: `BEFORE_LOCK` and `BEFORE_PLUGINS` also take back 0029; the tests that make a Vizlet say where.
  - **Found on Krondor's Linux machine** (Plasma, Wayland): the X server gives 3440 × 1396 of 1440, so the panel is left out.
  - **Known limit:** on Linux with several monitors a panel can be missed (D90).
  - **For slice 30:** `new_vizlet_place::place` is there for a Vizlet made from a template. Whether that one starts with the outline is still to settle; one from the
    Library has the outline and the place it was saved with.
  - **Next is 19,** the last slice of round 13 that waits for nobody: 22c waits for Alan's answers.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan):
    - two new Vizlets one after the other, from the EDITOR and from the LIBRARY, with StarVizion maximised and on another monitor; the taskbar at the top or the
      right; on Windows, monitors with different scaling.
    - the button and the checkbox, at once and after a restart; a moved Vizlet after a restart; the outline over a light and a dark game, and with a filled
      drawing up to the edge.
    - the ways to play, **not checked yet** on either system: borderless, windowed, on a second monitor, in OBS, and in VR (Alan).

- 2026-12-28, slice 21 built. Krondor approved the sources and took all five picks (1A 2A 3A 4A 5A). fmt, clippy and all tests pass. **Nobody has
  looked at it in a Vizlet's window, or with a live stream,** and nothing has run on Windows.
  - Decided: [D94](../DECISIONS.md#d94-super-chats-and-memberships-take-turns-and-super-chats-are-in-the-chat-history); `signals-and-synapses.md` and `ui-layout.md` follow it. No
    change to the database, the dependencies or `starvizion-provider-api`.
  - **Vizlets made before change:** Super Chats and memberships that come close together wait for each other, and Super Chats are in the chat history.
  - "Done when", by tests: past lines at once were there already (`runtime.rs`, `a_chat_history_fills_…`); three Super Chats sent together, each for its
    time and then nothing running (`runtime.rs`, `three_super_chats_sent_together_…`; `feed.rs`, `three_super_chats_sent_together_take_turns`). "An item
    leaves when its Showing time is up" holds for a Super Chat and a membership; a line of the history stays until newer ones push it out (2A).
  - "Must keep working": every field is still an item, by a test; a quiet stream runs nothing, also with the new items.
  - **Tests changed,** none removed: those that sent two Super Chats or memberships at once and expected the second, and the one that had
    Super Chats left out of the history.
  - **Known limits:** more seconds, set during a stream, can bring back a Super Chat that had its turn; `showing` has no gap between two turns, so a
    shape that fades in with it does so only for the first.
  - **For slice 29 (Templates):** Super Chat on top can use `YouTubeSuperchatColour` for its card and `YouTubeSuperchatWaiting` for "+ 2 waiting", as in the mockup.
  - **For slice 32 (Twitch):** `Turns` takes any event, but is inside `crates/youtube`. Twitch's bits and subs probably want the same.
  - **Next is 26c,** the other slice of round 13 that waits for nobody: 22c waits for Alan's answers.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): Try Super Chat clicked three times quickly, with the seconds at 5 and at 20; the same
    for Try membership; the new rows on the YouTube node and their hints; a shape with `Colour = YouTubeSuperchatColour` through all the examples; a
    history with the Typewriter while chat lines and Super Chats come in; the same in Try it; a live stream when there is one.

- 2026-12-28, slice 24 built. Krondor approved the sources and six picks. fmt, clippy and all tests pass, and so do the pixel tests of the
  effects and of drawing off screen on Krondor's Linux machine. The four grids were looked at as images, drawn alone and in a window of 480 × 200, but
  nobody has looked at one in a Vizlet's window, and **nothing has run on Windows.**
  - **Tell Alan before he starts this build:** the database is upgraded (`0028__grid.sql`), and an older build cannot open it after that. A custom
    shape with a value of its own called `Border`, `CentreLines`, `GridStyle` or `GridSize` is refused when it is read.
  - Decided: "How it is built" under [D91](../DECISIONS.md#d91-a-grids-cells-and-a-polar-grid-that-fills-the-window), all **(ours)** for Alan to change;
    `vizlet-and-node-system.md` and `ui-layout.md` follow it.
  - "Done when", by tests: a 5 by 5 straight into a NeuroNode at three window sizes, one after the other (`runtime.rs`, `a_grid_straight_into_…`); Pixels
    keeps its size, full stick on the outer oval at all four edges, and the square alone (`vizlet_picture.rs`). By others: a Synapse picks the style
    and the size and they go back (`runtime.rs`); a row goes with its setting (`synapse_rows.rs`); the buttons on the node (`engram_node.rs`); every style and
    size saved (`tests/database.rs`).
  - **Tests changed,** none removed, all for the new shape: the counts of shapes and tiles; `everything()` picks the last option of each list, as `GridSize` has two;
    `every_preset_is_drawn_as_before_kinesis` leaves the grids out; the test of the numbers on the node, and that of the StarCalc pieces, go by `uses_setting`;
    `BEFORE_LOCK` and `BEFORE_PLUGINS` also take back 0028.
  - **What the largest cost,** a release build on that machine, without the graphics card, at 1920 × 1080 (`what_a_large_grid_costs`, `#[ignore]`d): 100 by 100 cells with 20
    subdivisions 1.2 ms a frame, 100 by 100 dots 1.1, 100 rings and spokes 1.8. The dots turned by a Kinesis are the dear ones, 7.9.
  - **Known limit:** crossings are a little brighter in a see-through colour (D91).
  - **Known limit:** a wrong formula on a setting that is not shown stays in Problems until the style that shows it is picked again.
  - **For slice 19:** a Grid is lines and dots only, so it has an outer glow and no inside, as a Crosshair.
  - **To check by hand,** on Linux with OBS (Krondor) and on Windows, in OBS and in VR (Alan): each tile clicked; the window resized with a Fill grid in it; a stick's dot over a
    Polar grid in a window that is not square; the edge lines on all four sides; a Grid behind other drawings, click-through; the style changed with a Synapse row on Columns.

- 2026-12-28, slice 18c built, and with it slice 18. Krondor approved the sources and five picks. fmt, clippy and all tests pass, and so do the
  tests that need a graphics card on Krondor's Linux machine. Nobody has looked at a preview or a card with a glow on a screen, and
  **none of it has run on Windows.**
  - Decided: "How the preview and the cards show them" under [D70](../DECISIONS.md#d70-glia-effects), **(ours)** for Alan to change; `ui-layout.md` follows it. The
    database is not changed.
  - **Changed while building:** the plan was OpenGL without any window, by an EGL device on Linux and a pbuffer on Windows. On Windows a context
    needs a window with the same pixel format, so both systems have a small window that is never shown. The code is the same on both, and
    no third module needs `unsafe` (D47).
  - "Done when", by pixel tests (`off_screen.rs`): a square with both glows, an edge fade and a blur is the same off screen as in its window, within
    1 of 255; at twice and half the size its light is as much larger or smaller. `own_window.rs` tests the hidden window and the thread together. They are
    `#[ignore]`d: `cargo test --release -p starvizion -- --ignored --nocapture --test-threads=1`.
  - By other tests: a preview that does not change is drawn once, and the newest picture is next (`synapse_preview.rs`); a picture taken as StarVizion
    closes is saved with its glow, and without it if it cannot be drawn (`card_pictures.rs`).
  - "Must keep working": the 16 pixel tests of `gpu_effects.rs` pass unchanged. The app was started and closed once with an empty database: no warning, and
    the extra window was not shown. No test was changed, but for the arguments of `CardPictures::start` and the app's links.
  - **What it costs** on that machine (RTX 3090): starting takes 80 ms longer. An image of 200 × 200 takes the thread 0.7 ms, one of 800 × 600 1.4. The main
    window then takes the image in, 0.7 ms at 800 × 600, measured with OpenGL; with wgpu it was not measured. Many glowing copies cost as in 18e, off the main thread.
  - **Known limit:** the preview shows a moving drawing with effects a frame or so late.
  - **For slice 19:** what is added to `gpu_effects.rs` and `SoftEffects` shows in previews and on cards by itself. A new size goes into `SoftEffects::enlarged`. Pulse and
    flicker move, so `still.rs` (`settled`) has to say which moment a card shows.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): a glow, a blur and a blurred shadow in the preview beside the Vizlet's window, in both views, moving and
    still; words with a glow; the pane resized; the card after LIBRARY is opened and after a restart; the Output Log without a warning; on Windows, no
    extra window in the taskbar, Alt+Tab or OBS's list.

- 2026-12-28, slice 18e built. Alan said yes to the nine picks of its plan. fmt, clippy and all tests pass, and so do the pixel tests on Krondor's
  Linux machine. Nobody has looked at it in a Vizlet's window.
  - **No change to the database.** Glows look different, though: an inner glow is half as strong as before, and nothing lights both sides of an outline
    by itself.
  - Decided: Alan's answers, and how it is built, are under [D92](../DECISIONS.md#d92-every-engram-has-its-own-glows-and-words-have-both); the picks in full are in
    [Glow-Answers-2026-12-28.md](../decisions/Glow-Answers-2026-12-28.md).
  - "Done when", by pixel tests in `gpu_effects.rs` (`on_the_card`): Alan's six pictures and both glows at once; a fill at 35%; neither fill nor outline;
    a letter and the hole in an "O"; a Line and a closed Path; dashes and dots; two Engrams on each other; Opacity and Fade in; a shadow; Edge fade and
    Blur with a glow. They are `#[ignore]`d, as they need a graphics card:
    `cargo test --release -p starvizion gpu_effects -- --ignored --nocapture --test-threads=1`.
  - **Tests changed,** as the slice changes on purpose what they looked at or how the shapes are marked:
    - `what_glows_is_found_between_its_marks_in_its_place` is now `each_engram_that_glows_is_found_with_its_own_parts_in_its_place`.
    - `a_glow_is_light_around_the_drawing_in_its_colour_or_the_one_picked` is now `a_glow_is_even_all_round_in_its_colour_or_the_drawings_own`. It checks the same.
    - `an_inner_glow_a_fade_and_a_blur_go_by_the_edges_however_solid_the_drawing_is` is now `a_fade_and_a_blur_go_by_…`, with the same numbers for those two. The
      inner glow's part is in `a_see_through_fill_changes_neither_glow_and_what_is_not_seen_has_none`, with its new strength.
    - `thin_lines_and_words_stay_with_every_effect_and_nothing_is_brighter_than_it_is_solid` and the others in that file paint layers in place of
      egui's own shapes. `what_glows_cost` has new layouts, below.
    - `one_glia_gives_its_synapses_drawings_one_glow_with_no_switch_on` (`runtime.rs`) has only a new name: "…all its synapses drawings the same glow…".
    - `a_blurred_shadow_is_drawn_apart_from_its_drawing_and_before_it` in `vizlet_windows.rs` reads the new `Run`.
  - **What it costs** on that machine (RTX 3090), no game running, one frame at 300 × 300, sizes of 8 px. The same day before this slice, 100 dots with one
    shared glow took 0.52 ms and with all four effects 0.63.

    | | No effects | Outer glow | Both glows | Both, Edge fade and Blur |
    |---|---|---|---|---|
    | 1 dot | 0.27 | 0.31 | 0.46 | 0.69 |
    | 100 dots, 10 by 10 | 0.37 | 4.5 | 6.8 | 7.0 |
    | 20 dots on each other | 0.20 | 2.5 | 4.2 | 4.4 |
    | 100 dots on each other | 0.30 | 10.8 | 17.1 | 17.5 |

    An outer glow of 100 px on the 10 by 10 takes 12.9. At 1920 × 1080 the 10 by 10 has more room between the dots, so it is cheaper: 2.1 and 3.0.
  - **Known limit:** many glowing copies close together are now dear. 100 on each other with both glows take more than the 11 ms a headset at 90 Hz has
    for a frame, on a fast card. Nothing warns the user. If Alan runs into it, the ways out are fewer copies, smaller glows, or one glow for all copies as a choice.
  - **Known limit:** a glow is cut off at the window's edge, as before.
  - **For slice 18c:** `paint_picture` paints a whole picture with its marks, and `split` gives the runs with each Engram's silhouette, inside and drawing.
    The shaders and their order are in `gpu_effects.rs`. The preview's note is still in `synapse_preview.rs`.
  - **For slice 19:** a tint has to colour the drawing and, with "as Engram", its silhouette too, as the outer light takes its colour from that.
  - **`spin()`, a request of Alan's** that came with the answer, is slice 22c, not built. It waits for three answers.
  - **To check by hand,** on Linux (Krondor) and on Windows, in VR and in OBS (Alan): the six pictures of the slice; words with both glows, large and small; two
    Engrams that overlap; copies with a glow, and whether the game stays smooth; Edge fade and Blur with a glow; the tooltip of Fill alpha.

- 2026-12-28, bug fixed: the shape tiles in the Engram editor were not equally wide (reported by Alan, with a screenshot). Each tile took a
  fifth of the room left in its row, not of the whole row, so they got narrower from left to right. No slice of its own.
  - `engram_editor::tile_columns` now works out the row once for the whole pane: up to five tiles, all equally wide, growing and shrinking with
    the pane. A pane too narrow for five has fewer in a row, as Alan suggested. A tile is never narrower than it is high, 48 px **(ours)**.
  - By test: `every_tile_is_as_wide_as_the_others_and_a_narrow_pane_has_fewer_in_a_row`, which failed before the fix. No test was changed.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): the pane dragged from narrow to wide.

- 2026-12-27, slice 18d built. Krondor approved the sources and the picks. fmt, clippy and all tests pass. Nobody has looked at it on a screen.
  - **Tell Alan before he starts this build:** the database is upgraded (`0027__outer_glow.sql`), and an older build cannot open it after
    that. Glows made before are four times as strong, up to 100%. Krondor knows and will start the database over.
  - Decided: "How the names, the percentage and the order are built" under [D89](../DECISIONS.md#d89-outer-glow-and-inner-glow-one-side-each-0-to-100-and-the-order-of-the-glia), all **(ours)** for Alan to
    change; `ui-layout.md` follows it.
  - "Done when", by tests: 62.5% gives the graphics card what 250% did, and 1 and 2 from a Signal both 100% (`runtime.rs`); the names and rows
    (`glia_node.rs`); the order (`glia.rs`, `synapse_rows.rs`); an old name is a problem, in a formula and as a row (`runtime.rs`); the upgrade
    (`tests/database.rs`).
  - "Must keep working": `gpu_effects.rs` was not touched, and its pixel tests pass on Krondor's Linux machine. The tests of the chain, "as
    Engram", the switches and the other effects pass.
  - **Tests changed,** none removed: those of the glows for the new names, range and Size; `a_new_glia_opens_with_every_group_folded` for the
    order; the one that types the values on the node opens one group at a time, as EDGE FADE was below the screen. `BEFORE_GRADIENT` also
    takes back 0027.
  - **For a new effect (slice 19):** its place is in `GLIA_GROUPS`. Its box, label and note are in `glia_rows.rs`.
  - **For slice 18e:** the two glows are not equally strong at the same Amount; `STRONGEST_GLOW` in `synapse_step.rs` is the 4 for both. What
    words get from the inner glow, and what is inside when Engrams lie on each other, Alan answered on 2026-12-28 ([D92](../DECISIONS.md#d92-every-engram-has-its-own-glows-and-words-have-both)).
  - **To check by hand:** both glows at 25%, 62.5% and 100%, and the order on the node, in Selected Node and on a Synapse.

- 2026-12-27, slice 18b built. Krondor approved the sources and the picks. fmt, clippy and all tests pass. Nobody has looked at it in a
  Vizlet's window; Krondor asks Alan to test it on Windows and in VR.
  - **Tell Alan before he starts this build:** the database is upgraded (`0026__glia_soft_effects.sql`), and an older build cannot open it
    after that.
  - Decided: "How the inner glow, the edge fade and the blurs are built" under [D70](../DECISIONS.md#d70-glia-effects), all **(ours)** for Alan to
    change; `ui-layout.md` follows it.
  - **Changed while building:** the plan was to measure the inner glow as the edge fade is. On words that lit only the ends of the
    strokes, so Krondor picked the trial's way, corrected for how solid the drawing is.
  - "Done when", by tests: Signals drive all of them, the chain, and a shadow's blur goes with the shadow (`runtime.rs`); the node's boxes and the
    Synapse's rows (`glia_node.rs`); a shadow and its drawing are marked apart (`vizlet_windows.rs`). On Krondor's Linux machine
    (NVIDIA RTX 3090), off screen, tests read the pixels of a square, a line and words, solid and see-through. They are `#[ignore]`d as they
    need a graphics card: `cargo test --release -p starvizion gpu_effects -- --ignored --nocapture --test-threads=1`.
  - "Must keep working": the glow's own pixel test passes unchanged, and it costs what it did. A window without effects is still not split.
  - **What it costs** there, no game running, one frame of 100 dots at 300 × 300, effects of 8 px, as one picture / as 20: inner glow 0.25 / 1.4
    ms, edge fade 0.29 / 1.7, blur 0.24 / 1.2, all of them with a glow 0.47 / 2.8. At 1920 × 1080 all four are 1.3 / 3.5.
  - **Known limit:** at a large size an edge fade takes off the ends of a letter's strokes, and an inner glow colours small words altogether.
  - **Known limit:** a blur is cut off at the window's edge, as a glow is.
  - **For slice 18c:** the shaders are in `gpu_effects.rs`; `Picture::runs` and `SoftEffects::of_shadows` / `of_drawings` say what to draw in which order.
    The preview's note is in `synapse_preview.rs`. A shadow is shown sharp there and on cards until then.
  - **For slice 19:** the tint comes before the inner glow in the mockup, and the glow is then the tinted drawing's.
  - **Alan tried it,** 2026-12-27: blur, drop shadow and opacity work. Glow and inner glow work too, but at first neither was
    seen, and both had to be turned up a lot. With only an outline, Glow lights both sides and Inner glow only colours the outline. Alan's answer to
    both is [D89](../DECISIONS.md#d89-outer-glow-and-inner-glow-one-side-each-0-to-100-and-the-order-of-the-glia), built in slices 18d and 18e. Edge fade was not mentioned, nor what the effects were tried over.
  - **Still open from the trial:** Alan's word that Edge fade was seen on Windows, and the cost with Elite Dangerous running.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan), over a game, click-through and in OBS: each of the four on a shape, a line and
    text, small and large, with no box or dark edge; with a glow, a gradient, Opacity at 50% and Fade in; a blurred shadow behind text; a
    Vizlet made before, whose shadow is still sharp; the window resized. In the headset (Alan).

- 2026-12-27, slice 18a built. Krondor approved the sources, the picks, the split of 18 into 18a, 18b and 18c, and a second module with
  `unsafe` OpenGL code (D47). fmt, clippy and all tests pass. Nobody has looked at it on a screen.
  - **Tell Alan before he starts this build:** the database is upgraded (`0025__glia_glow.sql`), and an older build cannot open it after
    that. The glow and edge values on Engrams, which were never drawn, are gone.
  - Decided: "How the glow is built" under [D70](../DECISIONS.md#d70-glia-effects), all **(ours)** for Alan to change; `ui-layout.md` follows it.
  - "Done when", by tests: a Signal drives it, the chain, one glow for a picture (`runtime.rs`, `…glow…`); the Engram's colour until
    one is picked (`glia_node.rs`, `a_glow_has_…`). On Krondor's Linux machine (NVIDIA RTX 3090), off screen, a test reads the pixels: the light is in
    the right colour, even on all sides, premultiplied, with nothing far away and no dim strip at the window's edge. It is
    `#[ignore]`d as it needs a graphics card: `cargo test -p starvizion a_glow_is_light -- --ignored`. It draws a square; a line and text
    are still to be looked at.
  - **What it costs** on that machine, no game running, one frame of 100 dots at 300 × 300 (`what_glows_cost`, a release build): 0.24 ms
    without a glow, 0.26 with one glow, 1.2 with 20 different ones, 4.2 with 100 (5.6 at 100 px). At 1920 × 1080 about the same.
  - **Known limit:** copies with a glow of their own cost about 0.04 ms each there, so 100 of them in a moving Vizlet are heavy. Copies
    that glow alike share one glow and cost no more than one.
  - **Known limit:** two drawings of one Synapse share a glow only when they lie on each other in the layers, with nothing in between.
  - **Known limit:** a glow is cut off at the window's edge.
  - **Known limit:** the pictures off screen are as large as the window and stay until it closes, also after the glow is turned off.
  - Tests that used the Synapse's always-there Glow row now use Fill alpha or another property. No test was removed. `tests/database.rs`'s
    `BEFORE_GRADIENT` also takes back 0025.
  - **For slice 18b:** an effect needs its own values beside `Glow` in `vizlet_picture.rs`, and its step in `GpuEffects::draw`, which has the drawing
    and its blurred picture already. `begin` marks what glows; a drawing with any effect will need that mark. Shadow blur needs the
    shadows in a picture of their own, which `Part::Shadow` allows.
  - **Still open from the trial:** the cost with Elite Dangerous running, Alan's word on every effect, and Linux over a game.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan), over a game, click-through and in OBS: a glow on a shape, a line and text,
    small and large, with no box around it; a picked colour and "as Engram", also with a gradient; a glow with a shadow; a glow with
    Fade in and Leave the same way; the window resized while it glows; several Vizlets glowing. In the headset (Alan).

- 2026-12-27, slice 25c built, and with it slice 25. Krondor approved the sources and eight picks. fmt, clippy and all tests pass.
  Nobody has looked at it on a screen. The database is not changed.
  - Decided: "How All formulas, Try it and dragging a Signal are built" under [D76](../DECISIONS.md#d76-starcalc-in-both-editors), all **(ours)**
    for Alan to change; `ui-layout.md` follows it.
  - "Done when", by tests: Try it leaves the stick, the window and the real chat alone (`app.rs`, `a_slider_in_try_it_…`; `try_it.rs`,
    `a_made_up_event_…`); a Signal dropped on a row is attached, its device on the graph once (`app.rs`, `a_signal_dragged_…`).
  - **Also built, left over from 25b:** a piece dropped on a row of the node.
  - **Known limit:** Back to real runs the preview from the start, so `time`, `smooth()` and a Kinesis's transitions start again there.
  - **Known limit:** a Signal dropped on the folded GRADIENT title opens the group and has to be dropped again, as a piece from the graph.
  - **For slice 21 (Chat history):** a made-up event in Try it goes through `Chat` in `youtube_chat.rs`, as the real one does, so what
    21 adds to the feed is in Try it too.
  - **For slice 32 (Twitch):** its plugin needs `Plugin::trial` for its Try buttons to show in Try it.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): the sliders and hold buttons with a real stick plugged in; Hide and
    Play again with a Fade in and Leave the same way; Try it, the preview and the tabs on a small window; a stick with many buttons
    in the list of Signals; where a new device's node lands on the graph; the four themes.

- 2026-12-27, slice 25b built. Krondor approved the sources and seven picks. fmt, clippy and all tests pass. Nobody has looked at it on
  a screen. The database is not changed.
  - Decided: "How the Synapse's StarCalc text is built" under [D76](../DECISIONS.md#d76-starcalc-in-both-editors), all **(ours)** for Alan to
    change; `ui-layout.md` and `starcalc-expression-engine.md` follow it.
  - "Done when", by tests in `app.rs`: `pieces_dragged_and_double_clicked_…`, `copies_typed_in_a_synapses_text_…`, `a_line_taken_away_…`; with
    nothing plugged in: `synapse_starcalc.rs`, `with_nothing_plugged_in_…` (the pieces, not the drawn tab).
  - **Found:** a formula that does not compile gives the node's value, not its last good one, on a row too. The text holds it back
    while typing; a row does not.
  - **Found:** the Multiplier box takes its lines however far in they are, the text does not. The text of an older box is shown with its lines
    further in, and is saved so only when its copies are changed there.
  - **Found:** a value in the Multiplier box that no line below uses is an error, so in the text it is held back until a line uses it.
  - **Left out:** dropping a piece from the pane onto a row of the node. It fits 25c.
  - **For slice 25c:** STARCALC is a label over the area in `synapse_text.rs`; it becomes a tab when All formulas joins it. Live values come
    from the preview's `Runtime` (`Preview::runtime`), which is where Try it can put its own Signals.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): dragging and double-clicking pieces; the gaps, typed over; Enter under an Engram;
    clicking away with a wrong line; Undo after leaving the text; the area's height on a small window; the four themes.

- 2026-12-27, slice 25a built. Slice 25 was too big for two sessions, so Krondor approved splitting it in three, and approved the
  sources and five picks. fmt, clippy and all tests pass. Nobody has looked at it on a screen. The database is not changed.
  - Decided: "How the Synapse editor is built, first part" under [D76](../DECISIONS.md#d76-starcalc-in-both-editors), all **(ours)** for Alan to change;
    `ui-layout.md` follows it.
  - "Done when", by tests: the tiles, W, and the window left as it was (`app.rs`: `a_synapses_tab_shows_…`,
    `the_cross_on_a_tile_…`; `runtime.rs`: `a_preview_runs_beside_the_window_…`).
  - **Other than planned:** the settings under the tiles are Selected Node's own (`Place::Panel`), as that pane never shows beside
    an editor's tab. A node too narrow for Edit leaves the button out, so that it can still be made as narrow as before.
  - **Unplugging the last Engram also takes the Synapse's Draw wire off,** from a tile as from the node; that was so already.
  - **For slice 25b:** three things to decide with Krondor. Taking away a line whose Signal is on the row: `set_row_formula` gives the
    Signal's formula back, so perhaps unplug it when the text loses the cursor. The order of the lines is not saved. A line dropped
    in but not changed keeps following the node (Alan, 1.6).
  - **Also for 25b, to build:** gaps to fill in after an inserted function, and StarCalc's list of all functions a Synapse can use. A property
    whose In Synapse switch is off needs an error that says to switch it on.
  - **For slice 25c:** `DraggedInput` in the left pane has only a device or a plugin, so dragging a single Signal is to build.
    `InputSourcesState` has one fold for both editors' line.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): the live values with a stick; `smooth()` in the window while the
    preview is open; Close up with something that moves; the pane's tiles in each theme; Edit and the double-click at several zooms.

- 2026-12-27, slice 17c built. Krondor approved the sources and seven picks. fmt, clippy and all tests pass. Nobody has looked at it on a
  screen.
  - **Tell Alan before starting this build:** the database is upgraded (0024), and an older build cannot open it afterwards. A custom shape
    with a value called as a part of the gradient, such as `GradientAngle`, no longer loads.
  - Decided: "How the gradient in the Synapse is built" under [D88](../DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse), all **(ours)** for Alan to change;
    `ui-layout.md`, `signals-and-synapses.md` and `vizlet-and-node-system.md` follow it.
  - "Done when", by tests in `runtime.rs`: one stop moved by an axis, also past another (`an_axis_moves_one_stop_…`), and the amount
    (`an_axis_drives_the_gradients_amount_…`).
  - "Must keep working", how each was checked: switched on with nothing on its rows, by `a_gradient_in_the_synapse_with_nothing_…`, which
    also has the chain at 0; the Glia's own bar and the other rows, by the tests there were; the Multiplier box, by
    `the_multiplier_box_gives_each_copy_a_gradient_…`.
  - **The ways to play, not checked yet:** Linux and OBS (Krondor), Windows, OBS and VR (Alan).
  - **Changed tests:** those that named a stop by its place in the list name it by its number; `tests/database.rs`'s `BEFORE_GRADIENT` also
    takes 0024 back.
  - **Known limit:** the bar on a Synapse does not move with a Signal. As with every row (17a), dragging on it makes the Synapse again
    each frame, so a `smooth()` on another row starts again.
  - **For slice 18:** a part of a Glia with a fixed name goes into `GLIA_PROPERTIES`; `GradientProperty` is only for the gradient. Whether
    Glow's switch starts on in a new Glia is still to be asked (17a's note).
  - **For slice 25:** the group and its bar are drawn by `gradient_group` in `graph_editor/synapse_node.rs`; the editor's left pane needs its
    own place for them.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): the group in each theme and on a narrow node; a wire into a folded
    row ending at the title; dragging a stop on the Synapse's bar and one Undo taking it back; picking a colour there; an axis on a place
    and on the amount.

- 2026-12-27, slice 17b built. Krondor approved the sources, four places where the docs disagreed, and six picks. fmt, clippy and all
  tests pass. Nobody has looked at it on a screen.
  - **Tell Alan before starting this build:** the database is upgraded (0023), and an older build cannot open it afterwards.
  - Decided: "How the gradient on the Glia is built" under [D88](../DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse), all **(ours)** for Alan to change;
    `ui-layout.md`, `vizlet-and-node-system.md`, `signals-and-synapses.md` and `starcalc-expression-engine.md` follow it.
  - "Done when", by tests: added, moved past another and removed on the bar (`glia_node.rs`: `a_click_on_the_bar_adds_a_stop_…`), the picker
    for a stop (`a_click_on_a_stop_opens_…`), with nothing switched on (`runtime.rs`: `a_glias_gradient_shows_…`), an outline
    (`vizlet_picture.rs`: `an_outline_has_the_gradient_…`), words (`layer.rs`: `words_are_in_the_gradient_…`). A line has no test of its
    own: it goes the way of a fill.
  - "Must keep working", how each was checked: left to right as before, by a test of a whole layer written and passed on the old code
    first (`layer.rs`: `a_gradient_goes_over_the_fill_…`); an Engram's one colour, by the tests there were.
  - **The ways to play, not checked yet:** Linux and OBS (Krondor), Windows, OBS and VR (Alan).
  - **Removed tests,** of the Engram's gradient: `a_gradient_has_two_to_five_stops_…` (`engram.rs`),
    `a_gradient_stays_with_an_axis_…` (`runtime.rs`), `reading_a_gradient_colour_…` (`crates/starcalc/src/synapse.rs`).
    **Changed:** `a_gradient_keeps_its_stops` became `a_gradient_is_mixed_into_the_own_colour_…` (`vizlet_picture.rs`); the no-allocation
    test and the saved Engram of the model's tests have no gradient; the tests of `gradient.rs` and of a new Glia's folds follow the new
    types; the scripts in `tests/database.rs` also take 0023 back.
  - **Known limit:** radial is the dearest to draw. In a release build here, 100 copies took about 10 ms a redraw at 120 px across and
    34 ms at 600 px; linear took 2 to 4 ms.
  - **For slice 17c:** `StopAt::Middle` is a place in the list, so it shifts when an earlier stop is removed: a name in formulas needs a
    lasting number for each stop, saved in `glia_gradient_stops`. `Gradient::in_order` already draws a stop past another in its
    place. The chain is in `synapse_step.rs`, beside the shadow's; there the switch must count at Amount 0 too. `gradient_bar::show` takes
    any `Gradient`, so the Synapse can use it.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): the bar in each theme, on a narrow node and zoomed; dragging a stop, and one
    Undo taking it back; a see-through stop; both types on a big shape and on words, looking for fine lines where it is cut.

- 2026-12-27, slice 17a built. Krondor approved the sources and five picks. fmt, clippy and all tests pass. Nobody has looked at it
  on a screen.
  - **Before starting this build:** the database is upgraded (0022), and an older build cannot open it afterwards. Krondor tells Alan
    to delete the Vizlets there are and test from scratch, as effects that were switched off may show on them.
  - Decided: "How the rule is built" under [D88](../DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse), all **(ours)** for Alan to
    change; `ui-layout.md`, `signals-and-synapses.md` and `vizlet-and-node-system.md` follow it.
  - "Done when", by tests: with no switch on (`runtime.rs`: `a_glias_shadow_shows_with_no_switch_on_…`; `effects.rs`:
    `an_effect_plays_by_its_value_…`); new nodes (`runtime.rs`: `a_new_glia_and_a_new_kinesis_change_nothing`); a number on a row
    (`kinesis_node.rs`: `a_number_typed_on_a_row_stays_in_that_synapse_…`; `synapse_rows.rs`: `a_value_set_on_a_row_is_its_formula_…`);
    the chain, also at 0 (`runtime.rs`: `in_a_chain_the_shadow_…` and `in_a_chain_the_wave_…`).
  - "Must keep working", how each was checked: how effects look and play, Engrams, and position, rotation, scale and pivot in a chain,
    by the tests there were; Fit / Pixels on a row, by the first `kinesis_node.rs` test above; a typed formula kept when a Signal
    is dropped, by `a_signal_or_a_size_dropped_…` (`synapse_rows.rs`); nothing redraws at 0, by the wave test above.
  - **The ways to play, not checked yet:** Linux and OBS (Krondor), Windows, OBS and VR (Alan).
  - **Changed tests:** those that said a switch turns an effect on, that a second value waits, that a row changes its node, or that the
    Glia or Kinesis nearest the Engram counts now say the new rule. `tests/database.rs`'s `BEFORE_PLUGINS` and `BEFORE_LOCK` also take
    0022 back.
  - **Known limit:** while a value is dragged on a row the Synapse is made again each frame, as when a formula is typed, so a
    `smooth()` on another of its rows starts again.
  - **For slice 17b:** the gradient's amount starts at 0 on a new Glia, and its group must be added to the folded ones in `Graph`'s adding
    of a node. In a chain it goes as the shadow does in `write_outgoing` (`synapse_step.rs`).
  - **For slice 18:** the refactor plan has Glow's switch on in a new Glia. By D88 a switch only makes a row, so ask whether it should
    start on; D70 has nothing on.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): "only here" and its × on a row, in each theme and on a narrow node, also
    on a position, which has its unit too; dragging a number on a row and one Undo taking it back; the tick box of Leave same way;
    raising a shadow's Alpha and a Wave from 0 on the node.

- 2026-12-27, slice 17 planned and split; **no code written.** Alan answered the plan with a rule for every node ([D88](../DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse)). Alan
  answered the four questions that followed (1A 2A 3A 4A), so nothing is open for 17a to 18. All of it is in
  `docs/decisions/Gradient-Answers-2026-12-27.md`.
  - **Checked in the code, for 17a.** The switch gates the effects in `Effects::of` (`effects.rs`), and in `glia_opacity` and
    `glia_shadow` (`synapse_step.rs`). A Synapse's row writes to the node in `resting` (`graph_editor/synapse_node.rs`); a plain number
    as the row's formula already counts in one Synapse only, so nothing new needs saving. The chain is `incoming.shadow.or_else` and
    `Effects::or`, both nearest the Engram first. Starting values are in `Glia::new` and `Kinesis::new`, folding in `Graph`'s adding
    of a node (`graph.rs`).
  - Leave same way needs a column of its own, as it is now only a switch. Old values are not converted, so a Kinesis or Glia made
    before may show effects that were off.
  - **For 17b:** the approved picks are in the answers file. The shape's mesh is cut at the stops today (`crates/render/src/gradient.rs`);
    Radial can cut it into narrow wedges and colour each the same way, without textures. First comes a test that a whole layer, left to right, looks as today.

- 2026-12-27, slice 20 built. Krondor approved the sources, four places where the docs disagreed, and nine picks. fmt, clippy and
  all tests pass, but for one test that fails now and then and did before (below). Nobody has looked at Copies on a screen.
  - **Tell Alan before starting this build:** the database is upgraded (0021, two new columns), and an older build cannot open it
    afterwards. Copies are off on every Synapse made before.
  - Decided: "How it is built" under [D73](../DECISIONS.md#d73-copies-and-the-multiplier), all **(ours)** for Alan to change;
    `starcalc-expression-engine.md`, `signals-and-synapses.md` and `ui-layout.md` follow it.
  - **New reserved names:** `copy`, `copies`, `column`, `columns`, `row` and `rows`. A Variable, or a line of a custom shape, with one
    of them now shows an error.
  - "Done when", by tests in `runtime.rs`: range rings that follow the window (`four_copies_make_range_rings_…`); the grid, and a Kinesis
    that moves all of it (`five_by_three_makes_an_even_grid_…`); the stop at the edge (`kinesis_stops_at_the_edge_…`); opacity per copy, and
    off with every Engram once (`opacity_differs_from_copy_to_copy_…`); the text kept (`copies_box.rs`: `the_switch_shows_the_box_…`). A new
    name followed, with Undo and Redo (`app.rs`: `a_renamed_engram_is_followed_…`); 120 copies refused with the line
    (`what_is_wrong_in_the_box_…`).
  - "Must keep working", how each was checked: Copies off, by the runtime tests there were, unchanged; the order of several Engrams, by a
    new test (`several_engrams_on_one_synapse_are_drawn_the_top_one_last`).
  - **The ways to play, not checked yet:** Linux and OBS (Krondor), Windows, OBS and VR (Alan). **To check:** 100 copies of a shape with a
    Signal on a line run smoothly while the game has focus. No test measures that.
  - **Changed tests:** `tests/database.rs`'s `BEFORE_PLUGINS` and `BEFORE_LOCK` also take 0021 back, and its full Vizlet has Copies on;
    the input-naming test in `pin_names.rs` and the no-allocation test in StarCalc also have a box; `engram_node.rs`'s call of `edit_node`
    has its new argument; the test bench of node sizes (`one_of_each_kind`) moves its spare Synapse away, as the Synapse node is 24 px
    taller with the Copies line and overlapped it. None was removed.
  - **Found, not fixed:** `a_colour_saved_to_the_palette_is_there_after_a_restart` (`app.rs`) fails about once in ten runs, before this
    slice too (2 of 14 on the commit before). Its `restart` reads `settings.json` before the old app has finished saving it. Only the
    test's order does that.
  - **Known limits:** when the points of a Path are renumbered, `P5X = …` follows under every Engram in the box, another Path's too; and
    a line of a point that was deleted stays. A Signal taken off its last row goes even while the box reads it, and the box then
    shows a mistake.
  - **For slice 17 (Gradient):** a new Glia property is allowed in the box as soon as it is in `GLIA_PROPERTIES` and `engram_fields`.
  - **For slice 25 (Synapse editor):** the box is already a text of its own form, `copy_blocks`, so the editor can put the same text into
    the StarCalc text. `Synapse::copies` stays where it is saved.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): the look of the switch, the buttons and the box in each theme and on a
    narrow node; dragging a button into the box while zoomed in and out; a long line, scrolled; typing a block of several lines; an
    Engram renamed on its node and in Selected Node while the box is in view.

- 2026-12-27, slice 23f built, before 20, as Krondor chose. Krondor approved the sources and six picks. fmt, clippy and all tests pass.
  Nobody has looked at the chain on a screen.
  - **Tell Alan before he starts this build:** the database is upgraded (0020, four new columns), and an older build cannot open it
    afterwards. Engrams made before stay unlocked.
  - Decided: [D87](../DECISIONS.md#d87-a-lock-between-width-and-height-on-an-engram), with "How it is built", all **(ours)** for Alan to
    change. `ui-layout.md` and `vizlet-and-node-system.md` follow it.
  - "Done when", by tests: numbers, 0, formulas either way, the grey chain and the loop (`size_lock.rs`); from the text
    (`engram_starcalc.rs`: `with_both_locked_sizes_in_the_text_…`, `a_custom_shape_made_from_a_circle_…`); on the node
    (`engram_node.rs`: `the_chain_locks_and_unlocks_…`); Undo (`app.rs`: `one_undo_takes_back_both_locked_sizes_…`); reopened
    (`tests/database.rs`: `a_lock_and_what_follows_read_back_…`); only Width driven (`runtime.rs`:
    `a_synapse_that_drives_one_locked_size_…`).
  - "Must keep working", how each was checked: unlocked boxes, formulas on settings, circles, and a box and its line as one value, by
    the tests there were, unchanged; the presets, whose numbers did not change; every shape still fits its node at its narrowest, by the
    test of slice 9a.
  - **The ways to play:** how a window is drawn did not change. Nothing to check there.
  - **Changed tests:** `tests/database.rs`'s `BEFORE_PLUGINS` also takes 0020 back, and two in `model`'s `engram.rs` name the new field.
    None was removed.
  - **Known limit:** in Selected Node's plain field for a custom formula, a line of a size that follows goes back to its number without
    a message. The Engram's editor says why.
  - **For slice 24 (Grids):** a Pixels grid with settings called `Width` and `Height` gets the chain by itself.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): the look of the chain in each theme, locked, unlocked and grey, on the
    node, in the Engram's editor and in Selected Node; its tooltips; dragging a locked size to 0 and back; typing with both lines in the
    StarCalc text.

- 2026-12-27, slice 12 built. Krondor approved the sources and nine picks. fmt, clippy and all tests pass. Nobody has looked at the
  effects on a screen: they were only tried by tests.
  - **Tell Alan before he starts this build:** the database is upgraded (0019, four new columns), and an older build cannot open it
    afterwards. No Kinesis has a new effect on.
  - Decided: "How the second set of effects is built" under [D69](../DECISIONS.md#d69-kinesis-placing-and-moving), all **(ours)** for Alan to
    change, and a line in D57; `ui-layout.md`, `vizlet-and-node-system.md`, `signals-and-synapses.md` and
    `starcalc-expression-engine.md` follow it. One detail differs from the approved pick: a line goes by when it does not fit
    its **box**, not only when it is wider than the window, so a text off its centre is not cut off.
  - "Done when", by tests: alone and together, on a shape and on text (`effects.rs`: `a_shape_and_a_text_slide_in_…`,
    `a_shape_leaves_as_it_came_…`, `a_text_untypes_…`, `a_shake_jumps_…`, `long_lines_go_by_…`); leaving when Visible goes off, and
    staying until it has left (`runtime.rs`: `drawings_leave_when_visible_goes_off_and_stay_until_they_have_left`); a plugin item's
    end as words that become empty (`vizlet_picture.rs`: `one_that_leaves_as_it_came_…`, with `a_text_untypes_…`), **not** with a real
    chat line; Slide in starting outside on each side, turned and with a shadow (`layer.rs`:
    `a_slide_starts_wholly_outside_the_window_…`).
  - "Must keep working", how each was checked: slice 11's effects, by its tests, unchanged but for the new fields; no new wrapping
    while sliding (`a_text_sliding_past_the_edge_keeps_its_line_breaks`); a hidden NeuroNode gone at once, in the test of leaving.
    A Vizlet switched off still closes its window at once: that code did not change, and no test was added.
  - **The ways to play, not checked yet:** Linux and OBS (Krondor), Windows, OBS and VR (Alan). **To check:** a Slide in, a Shake and a
    long line run smoothly while the game has focus.
  - **Changed tests:** `kinesis.rs`'s two on every property skip Slide from and Leave same way, which are no numbers; the database
    tests' `BEFORE_PLUGINS` and the one on layout 14 also take 0019 back, and `with_a_kinesis` switches the new effects on; the test
    bench of node sizes folds TRANSFORM on its Kinesis, which with every row is now taller than its screen. None was removed.
  - **Also changed:** a Kinesis's node can be made no narrower than 274, not 250, as "Leave same way" and "letters/s" need it. Its usual
    width stays 288.
  - **Known limits:** a Wave now counts from when the drawing appeared, also when words carry on, so it does not jump. Whether a line is
    too long is known per window, one frame late: the first frame shows it just outside, so nothing flashes. When words carry on in
    one text while another in the same window already goes by, a line that has just become too long can start partway. A still of a
    Vizlet leaves out what is on its way out, and shows a long line cut off at the window's edge.
  - **For slice 20 (Copies):** `Drawing` tells two drawings of one Engram apart by `nth`, which copies will need too; Shake goes by the
    layer's number, so each copy would shake its own way.
  - **For slice 21 (Chat history):** a message that leaves does so only when the whole text becomes empty. One line of a history leaving
    by itself is not built.
  - **For slice 25 (Synapse editor):** a preview that draws with `render::paint` has to hand what it returns to `Player::lines_go_by`, or
    long lines stand still outside it.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): the new lines on the Kinesis's node and in Selected Node, in each
    theme, grey and then not; Slide from on the node and on the Synapse's row; `Visible = Fire` with Slide in and Leave same way,
    also let go halfway; a chat line with Typewriter, Slide in and Leave same way, with Try chat line; a long text with Scroll long,
    then with a Wrap Width; Undo of each; the bottom bar's counters at 0 once everything is still.

- 2026-12-27, slice 23e built, as Alan simplified it. Krondor approved the sources, and that the preview says how large it shows the
  Engram. fmt, clippy and all tests pass. Nobody has looked at the preview on a screen.
  - **Tell Alan before he starts this build:** an Engram whose formula reads `VizletWidth` or `VizletHeight` has to be set up again: move
    that formula into a Synapse. Until then it is red and in Problems; a number stays what it was when it was typed, and a custom shape
    whose drawing reads the size draws nothing. Krondor's database has none. The database is not changed.
  - Decided: [D86](../DECISIONS.md#d86-the-engram-editor-previews-the-engram-alone-and-an-engram-does-not-read-the-vizlets-size). His text and what is still open are in `docs/decisions/Engram-Editor-Answers-2026-12-27.md`; `ui-layout.md`,
    `starcalc-expression-engine.md`, `vizlet-and-node-system.md` and the plan follow it. **(ours), so Alan can change it:** "shown at
    400%" under the preview, as it always fits the Engram, so a larger number would otherwise change nothing there; and "Sample", the
    mockup's word, in the Engram's own look and not dimmed.
  - "Done when", by tests: the scale follows the size and a very large Engram still fits
    (`the_preview_says_how_large_it_shows_and_input_sources_opens_above_the_shapes`); the words
    (`a_text_box_is_previewed_with_its_own_words_and_a_text_canvas_with_sample_ones`); the size refused in an Engram and followed in a
    Synapse (`a_frame_fills_the_window_through_a_synapse_and_an_engram_cannot_read_its_size`, `engram_formula.rs`, `shape_formula.rs`).
  - "Must keep working", how each was checked: the size in a Synapse, by the tests of slice 6, unchanged but for the one named below;
    formulas on settings, by `engram_formulas.rs`; points, bends and the window following a change, by the app tests of 23a to 23d.
  - **Found and fixed:** `vizlet_picture::of_engram`, which the preview and the Library's cards share, cut off a point farther than about
    5000 from the centre, and did not count the lines a Text wraps into or that Lines grow puts them all on one side
    (`a_wrapped_text_a_growing_one_and_a_very_large_shape_alone_are_not_cut_off`). So a card of such a Text can look smaller.
  - **The ways to play:** how a window is drawn did not change. Nothing to check there.
  - **Changed tests:** those with an Engram's formula on the size now use a setting: in `engram_formula.rs`, `shape_formula.rs`,
    `evaluation_does_not_allocate.rs`, `engram_formulas.rs`, `custom_shape.rs`, `engram_starcalc.rs`, `number_box.rs`, `engram_node.rs`,
    `point_handles.rs`, `app.rs`, and `model`'s `engram.rs`, `tests/database.rs` and `tests/common`. `runtime.rs`'s
    `an_engrams_own_formula_follows_the_window_with_and_without_a_synapse` became `a_frame_fills_the_window_through_a_synapse_and_an_engram_cannot_read_its_size`,
    its test of a user's value takes the size from the Synapse, and `a_synapse_reads_the_number_an_engrams_formula_gives` no longer
    resizes. The preview's W and H test became the one on its scale, and `the_preview_window_fits_and_is_not_enlarged_past_its_size`
    became `a_fitted_window_is_enlarged_at_most_so_much`. None was removed otherwise.
  - **Known limits:** a Text box with Wrap Width 0 still wraps at the edge of the real window, and is shown unwrapped in the preview. An
    Engram's card in the Library is still drawn without working out its formulas first, as slice 23a found.
  - **For slice 24 (Grids):** the two questions for Alan are answered ([D91](../DECISIONS.md#d91-a-grids-cells-and-a-polar-grid-that-fills-the-window)). A Fill grid has to be sized where the window is known,
    in `vizlet_picture::drawn_layer` (`half`), not by a formula; `of_engram` calls it with a square.
  - **For slice 25 (Synapse editor):** its preview keeps W and H, and Try it is where a pretend stick or button goes (Alan). `Fitted` in
    `engram_editor.rs` fits a window into a rectangle. The VIZLET pieces went from `engram_starcalc::pieces`; the Synapse editor lists its own.
  - **For slice 29 (Templates):** the throttle gauge that lies down sets its points in a Synapse (`P5Y = VizletHeight / 2`), so its I-bar
    needs In Synapse on for those points.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): the preview of each kind of shape while its boxes and its text change;
    "shown at" in each theme; a very large number; a Text box with a small Wrap Width and each Lines grow; a Text canvas; dragging a point.

- 2026-12-26, slice 23d built. Krondor approved the sources and the seven picks. fmt, clippy and all tests pass. Nobody has looked at
  the diamonds or a bent Path on a screen: they were tried by tests that drag, click and type.
  - **Tell Alan before he starts this build:** the database is upgraded (`0018__path_bends_and_breaks.sql`), after a copy of it is
    made, and an older build cannot open it afterwards. Vizlets stay as they are; nothing to redo.
  - Decided while building: "How bends and breaks in a Path are built" in [D76](../DECISIONS.md#d76-starcalc-in-both-editors);
    `ui-layout.md` (The Engram editor: Bending, Bends and breaks in the StarCalc area), `vizlet-and-node-system.md` (Shape
    Presets) and `starcalc-expression-engine.md`. **All (ours), so Alan can change it:** the seven picks. One differs from his
    mockup: a point put on a bent stretch leaves the line about where it was, where the mockup halves the bend. Beyond the
    picks: a closed Path's many bent stretches get fewer points each, so filling stays under 1 ms.
  - "Done when", by tests: an I-bar and its tick as one Path with three breaks, typed, drawn as four lines in the Vizlet's window,
    then one stretch bent by its diamond while the others stay, straightened by a right-click, each one Undo step
    (`one_path_with_breaks_is_an_i_bar_and_its_ticks_and_one_stretch_of_it_is_bent`). The text both ways and its messages
    (`a_path_with_breaks_and_a_bend_is_typed_and_reads_back`), bends and breaks kept with their points
    (`a_paths_bends_and_breaks_go_with_their_points`), saved and read back (the layout 9 test in `tests/database.rs`), drawn
    (`form.rs`) and the diamonds, the closing stretches and a Line's bend (`point_handles.rs`).
  - "Must keep working" (the parts of slice 23's list this touches), how each was checked: a Path without bends or breaks drawn as
    before, by `a_path_without_bends_or_breaks_is_one_line_through_its_points_alone`, whose checks also passed on the code before
    this slice; placing, typing and renumbering points, by the 23c tests; an open custom shape, by its old tests; the Vizlet's
    window following each change, by the app test above.
  - **The ways to play:** how a Path is drawn changed; the windows did not. A bent Path with breaks, closed and filled too, has to be
    looked at: on Linux, on the desktop, over a game and in OBS (Krondor), not checked yet; on Windows, the same (Alan), not
    checked yet; in VR (Alan; Krondor asks), not checked yet.
  - **Changed tests:** `form.rs`'s `only_a_closed_path_has_an_inside` and `app.rs`'s flower test read a Path's parts and its list of
    insides; `point_handles.rs`'s `a_stretch_is_found_near_it_and_the_closing_one_only_when_closed` reads the place from the
    stretch, with the same values; `tests/database.rs`'s `BEFORE_PLUGINS` also takes back 0018. No test was removed.
  - **Known limits:** a point's handle can cover a diamond, as where an I-bar's upright ends on the middle of its top; that
    stretch is bent by typing. A plain click adds its point to the last part, and a new part starts only by typing `Break`. A
    bend stays with its point when the point before it goes, so it then bends the longer stretch.
  - **For slice 23e:** ask Alan first (`docs/decisions/Questions-for-Alan-23e.md`, written 2026-12-26, answered 2026-12-27). A Path's bends have no switch, so
    they have no demo driver.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): drag a diamond on a Path and a Line, up, down and back to straight;
    right-click it; Ctrl+click on a bent stretch and see that the line stays; a Closed Path of two parts, filled, with the closing
    stretch of each bent; dashes on a bent Path; type and drop `Break` and `Bend3`; Undo and Redo of each; restart and see the same
    Path; each theme.

- 2026-12-26, slice 23c built. Krondor approved the sources and the five picks. fmt, clippy and all tests pass. Nobody has looked at
  the handles on a screen: they were tried by tests that click, Ctrl+click, right-click and drag them.
  - **Tell Alan before he starts this build:** nothing to redo. The database is not changed.
  - Decided while building: "How placing a Path's points is built" in [D76](../DECISIONS.md#d76-starcalc-in-both-editors);
    `ui-layout.md` (The Engram editor: Placing points, A Path's points in the StarCalc area) and `starcalc-expression-engine.md`
    (StarCalc in the 0.5 Editors). **All (ours), so Alan can change it:** the five picks. Beyond them: a point typed during one go
    keeps being the same point from key to key; a point taken away and typed again in the same go comes back without its switch
    and rows; Ctrl+click reaches 10 points on screen from a stretch, as in the mockup, and a handle 7.
  - "Done when", by tests: an I-bar drawn as one Path by a plain click (a point at the end), a Ctrl+click between P1 and P2, a drag
    of P1 and a right-click, then pasted exact with `P4 = (0, VizletHeight / 4)`; a Synapse's `P3X` slot follows to `P4X`; the typing
    is one Undo step (`an_i_bar_is_drawn_as_one_path_by_placing_points_then_made_exact_by_typing`); a mistyped point's message on
    screen and a flower of 12 points as a filled Closed outline in the Vizlet's window
    (`a_mistyped_point_says_how_to_write_one_and_a_flower_is_a_filled_closed_outline`); the messages and keeping points by name
    (`engram_starcalc.rs`), the stretches found and a formula coordinate staying (`point_handles.rs`), switches moved
    (`engram.rs`), rows and formulas renumbered and a point's rows taken off with its Signal unplugged (`synapse_rows.rs`),
    `engram.P5X` renamed (`rename.rs`).
  - "Must keep working", how each was checked: a Line's points and bend typed, by its 23b test, unchanged; every property of every
    shape as a piece setting it as it is, now with a Path's points, by its 23b test, unchanged; the Engram on its node and in
    Selected Node, the Vizlet's window following and both Synapses, by the 23a and 23b app tests, which pass unchanged.
  - The ways to play: the Vizlet windows and how they are drawn were not changed. Nothing to check there.
  - **Found and fixed:** a change in the Engram's tab never took off the Synapse rows nothing takes any more, so a switch turned
    off there left its row and formula until the graph next changed. The tab now does what the graph does
    (`a_switch_turned_off_in_the_engrams_tab_takes_its_row_off_the_synapses`, which fails without it).
  - **Changed tests:** `vizlet_picture.rs`'s preset test and `engram_starcalc.rs`'s `typed` helper call the new `type_text`. No test
    was removed.
  - **Known limits:** while typing, the `= (x, y)` results and an error beside a point line read the point by its number now, which
    can be another one until the text loses the cursor. A Synapse that two Paths reach renumbers its one `P5X` row for the Path that
    changed. A formula that read a point taken away (`engram.P2X`) reads the point that took its number.
  - **For slice 23d (bends and breaks):** `Engram::set_path_points` is where a bend has to move with its point (a bend belongs to
    the stretch coming into a point, as in the mockup's `insertPt`, which halves the bend of the stretch a point is put into).
    `point_handles::Handles::edge_at` measures straight stretches; with bends it must follow the curve. A break is a line of its
    own in `engram_starcalc::type_points`, which now reads only `Pn = (x, y)` lines for a Path; any other line is an error there.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): drag a point of a Path and of a Line, one with a formula on X,
    one with formulas on both; click to add, Ctrl+click on a stretch and on the closing stretch of a Closed Path, right-click
    with three points and with two; a point switched on with a Signal on its row, then a point put in before it; type a Path's
    points, a mistyped one, and delete a line; Undo and Redo of each; each theme.

- 2026-12-26, slice 23b built. Krondor approved the sources and the seven picks. fmt, clippy and all tests pass. Nobody has looked at
  the area on a screen: it was tried by tests that drag a piece into it, type and use the box.
  - **Tell Alan before he starts this build:** nothing to redo. The database's layout is not changed; a custom shape made from a
    preset keeps that preset's name in the `preset` column. An older build shows such an Engram's picker as that preset, and
    refuses one that kept an on/off setting (an Arrow's `Shaft`).
  - Decided while building: "How the StarCalc area is built" in [D76](../DECISIONS.md#d76-starcalc-in-both-editors); `ui-layout.md`
    (The Engram editor; An Engram's Node) and `starcalc-expression-engine.md` (StarCalc in the 0.5 Editors). **All (ours), so Alan
    can change it.** Beyond the seven picks: a piece let go below the last line goes on a line of its own; a preset's text with
    every formula line taken away leaves the preset as it is, and does not make a custom shape; a font that this computer does not
    have is refused while the fonts are known; the look's numbers are kept in their boxes' ranges.
  - "Done when", by tests: every property of every shape in the pane, its line `Name = value` setting it back as it is
    (`every_property_of_every_shape_is_a_piece_whose_line_sets_it_as_it_is`); dragging Width in gives `Width = 20`, typing 55 there
    and 70 in its box change both, and Undo stays on the tab (`a_piece_dragged_into_starcalc_gives_its_line_which_changes_like_its_box`);
    a line and its box both ways, `Width = Height * 2` with `= 40` beside it (`a_line_of_a_property_and_its_box_are_one_value_both_ways`);
    a flower typed as a custom formula (`a_flower_is_made_as_a_custom_formula`); editing the Star's formula makes a custom shape from
    it (`editing_a_presets_formula_makes_a_custom_shape_from_it`); every preset made custom draws its preset's outline and goes back
    to the same Engram (`a_preset_made_custom_draws_its_presets_outline_and_goes_back_to_it`); a Line's points and bend
    (`a_lines_points_and_bend_are_typed_with_numbers_or_formulas`); wrong lines (`a_wrong_value_says_what_the_line_takes_and_leaves_the_property`).
    The model's `make_custom` and `back_to_preset`, an on/off value carried and read back, and the database round trip have tests of
    their own, and so has the Arrow's `Shaft` staying one on/off row on a Synapse.
  - "Must keep working", how each was checked: the Engram changed on its node and in Selected Node, by their old tests, which pass
    unchanged, `custom_shape.rs`'s typing and box tests included; the Vizlet's window following each change and both Synapses, by
    the 23a app test; every preset looking as before, by slice 9's painting test. The Vizlet's tab, graph and zoom were not touched.
  - The ways to play: the Vizlet windows and how they are drawn were not changed. Nothing to check there.
  - **Changed tests:** `custom_shape.rs`'s `a_box_changes_the_line_that_sets_the_same_setting_and_no_other` gives `follow_boxes` the
    Engram as it was, not its settings. No test was removed.
  - **Changed on purpose:** a custom formula's line that names a look property, such as `Fill = 2`, sets that property and is not a
    value for the lines below any more. The node in the Engram's tab no longer has the plain field; Selected Node keeps it.
  - **Known limits:** the text is not coloured as code. An option piece (`OutlineStyle`) is coloured as text, as StarCalc reads
    options as text. A setting typed in the text is not kept in its box's range, as in 22b; the look's numbers are.
  - **For slice 23c:** `engram_starcalc::set_point` and `split_at_comma` read `Start = (x, y)`; a Path's points need `properties` to
    list them (it lists only a Line's now) and the `Body::Native` case for a Path to become one of points, with its own message for a
    mistyped point. `starcalc_area::put` and the drop below the last line are what a point typed after the others needs.
  - **For slice 23e:** the small tabs' row is the label above the area in `EngramEditor::preview`.
  - **For slice 25 (Synapse editor):** `starcalc_area::show` takes any `Group`s of `Piece`s; what a line means is the editor's, as
    `engram_starcalc::type_text` is the Engram's.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): drag each kind of piece in, on an empty line, inside a formula and
    below the last line; double-click one with and without a cursor; type a wrong value and a wrong formula; change the Star's formula
    and press Back to Star; a Line's Start as a formula; the pane and the area's height dragged; each theme; Undo and Redo of each.

- 2026-12-26, slice 23a built. Slice 23 was too big for one session, so Krondor split it into 23a to 23e (written under slice
  23) and approved the sources and the five picks. fmt, clippy and all tests pass. Nobody has looked at the tab, the tiles or
  the preview on a screen: they were tried only by tests that click them.
  - **Tell Alan before he starts this build:** nothing to redo. The database is not changed. A window layout saved before
    still opens. An older build cannot read a layout saved while an Engram's tab was open: it logs that and starts with the
    built-in layout (the main window's place, the panes and the tabs), as for any layout it cannot read.
  - Decided while building: "How the Engram's tab is built" under
    [D59](../DECISIONS.md#d59-one-window-with-library-and-editor-engrams-and-synapses-open-in-tabs), and `ui-layout.md`
    (The 0.5 Layout, The Engram editor; An Engram's Node). **All (ours), so Alan can change it.** Beyond the five picks:
    the tiles are drawn on the dark of a card in every theme, as light grey would not show on the light theme's pane; a text
    tile shows "Abc" at 22; Engram alone is enlarged up to 8 times and has a faint centre cross, but **not the mockup's
    dashed box**, which needs the shape's own box and was left out; Straight into a NeuroNode is never enlarged; the
    group of the text shapes is TEXT AND FORMULA, with Bitmap in it, until slice 24 adds the grids.
  - "Done when", by tests: Edit opens it beside the Vizlet's, with SHAPES and "⏵ Input sources" in the left pane and the
    preview there, a tile changes the Engram and both Synapses it feeds draw it at once, Undo stays on the tab, the graph is
    where it was, and Edit again goes to the open tab
    (`edit_opens_the_engram_in_a_tab_whose_tiles_change_it_in_both_synapses`); W typed as 900 with Straight into a NeuroNode,
    and Input sources opened above the shapes
    (`the_preview_window_can_be_made_tall_or_wide_and_input_sources_opens_above_the_shapes`); the tab just after the
    Vizlet's in its pane, once, closing alone and with its Vizlet (`an_engrams_tab_opens_beside_its_vizlets_once_and_closes_with_it`);
    the Engram taken off the graph (`an_engram_taken_off_the_graph_takes_its_tab`); after a restart, only while its Engram is
    there (`an_engrams_tab_opens_again_only_while_its_engram_is_on_the_graph`); every tile drawing its preset, in its group,
    and its hint (`engram_editor.rs`). "Every tile gives a correct preview" is checked as "each is drawn by the app's own
    drawing and draws something"; that it looks right is for the check by hand.
  - "Must keep working", how each was checked: the Vizlet's graph and zoom, by `the_vizlets_graph_is_where_it_was_after_its_engrams_tab`
    and the app test above; the window showing a change at once and an Engram in two Synapses, by the app test above (both
    layers change); an older layout, by `a_vizlets_tab_is_saved_as_its_id_alone_and_an_engrams_as_both_ids`. The Engram's node
    on the graph changes through the same `engram_changed` as before, and its tests pass unchanged.
  - The ways to play: the Vizlet windows and how they are drawn were not changed. Nothing to check there.
  - **Changed tests:** the test tab went, so `a_tab_that_is_no_graph_opens_beside_a_vizlets_and_closes_with_it` became
    `an_engrams_tab_opens_beside_its_vizlets_once_and_closes_with_it`, and `editor_view.rs`'s
    `a_tab_that_is_no_graph_has_its_own_left_pane_and_no_right_pane` uses an Engram's tab. No test was removed otherwise.
  - **Found:** an Engram's card picture (`card_pictures::drawing_of`) is drawn without working out its formulas first, so a
    number with a formula shows what it gave when it was typed. Not changed here. `a_colour_saved_to_the_palette_is_there_after_a_restart`
    failed once more in a full run and passed alone and in the next full run, as slice 14 found.
  - **Known limits:** words in the preview and on the tiles are a little soft when enlarged, as on the graph above 100%. The
    preview of a text shape lays out its words for W, so a long Text box wraps there as in the window.
  - **For slice 23b (StarCalc area):** the bottom of PREVIEW is where the small tabs go, StarCalc first; `EngramEditor::preview`
    takes all the room under the W and H line now. Rows in the editor are `Place::Editor`, which acts as `Place::Panel`; the
    custom formula's plain field is there until the StarCalc area replaces it. `EngramEditor::size` is what the text's
    `VizletWidth` reads.
  - **For slice 23c:** `paint_fitted` and `Fitted` give the transform from the window to the screen, which dragging points
    needs the other way round.
  - **For slice 24 (Grids):** a grid tile is a preset in `PRESETS`; `engram_editor::group_of` puts it in a group, which needs
    its title changed to TEXT, GRID AND FORMULA.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): Edit on a node, in each theme; the tab's place beside the
    Vizlet's, also with two Vizlets side by side and one floating; the tiles at the left pane's widths, their outline and hints,
    and a click on each kind (a Text canvas on a Synapse with a Canvas formula clears it, as the node's picker does); Input
    sources opened above them; the node's rows and the custom formula's field; Engram alone and Straight into a NeuroNode at
    a tall and a wide W and H, with a formula on `VizletWidth`; the Vizlet's window following each change; Undo and Redo of
    a tile; closing the tab, its Vizlet's tab, and deleting the Engram; a restart with the tab open.

- 2026-12-26, slice 14 built, taken before slice 23 at Krondor's request (his chat Vizlet showed nothing, as nothing told him
  the items' names). Krondor approved the sources and eight picks. fmt, clippy and all tests pass. Nobody has looked at the
  buttons or the formula's box on a screen: they were tried only by tests that click and drag them. **Slice 23 stays next.**
  - **Tell Alan before he starts this build:** nothing to redo. The database is not changed, and a Canvas formula typed before
    stays as it was.
  - Decided while building: "How the plugin items' buttons are built" under
    [D72](../DECISIONS.md#d72-one-kind-of-synapse-and-only-its-drawing-comes-out); also `ui-layout.md` (A Synapse's Node) and
    `signals-and-synapses.md` (Text and Canvas). **All (ours), so Alan can change it:** a button named as formulas name the item
    and coloured by its type, none for a colour item; a number writes `format(Name, 2)` and an on/off item `(Name ? "on" :
    "off")`, as a Signal does on a text row; ` + ` added beside a name, words or a bracket, never inside either; let go in the
    box where it is let go, on the row or double-clicked at the end, refused on any other row; the Canvas formula open from the
    start, a box of a few lines, Enter keeps it; the line under it from the running Vizlet, lines joined with " · " (the font has
    no "↵"), and "Switch the Vizlet on to see what this gives" while it is off; the line "Switch items on in the YouTube node to
    get their buttons here".
  - "Done when", by tests: "author: message" built with two double-clicks and `": "` typed, then a chat line drawn in the Vizlet
    and shown under the formula (`author_and_message_are_built_without_typing_a_name_and_show_a_live_chat_line`).
  - "Must keep working", how each was checked: typing a formula by hand on the Canvas row, with `format()` and `+`, by
    `a_formula_typed_by_hand_on_the_canvas_row_is_kept`, written first on the code as it was, and passing on both; the runtime's
    canvas tests, unchanged. Also: a button let go at the start of the formula, on the row and on another row
    (`a_button_let_go_in_the_formula_goes_where_it_was_let_go_and_on_another_row_is_refused`); the hint; where a piece is joined;
    what each type writes; the line under the box in each case; what the runtime says a Canvas row gives, with its error; Undo
    and Redo of a double-click (`an_item_double_clicked_into_the_canvas_formula_goes_back_in_one_step`).
  - The ways to play: the Vizlet windows and how they are drawn were not changed. Nothing to check there.
  - **Changed tests:** none in what they check. The graph editor's `row` and `Bench::row_rect` are `pub(super)` for the new tests,
    its bench has a `Runtime`, and the two tests that call `GraphEditor::show` give it an empty one. No test was removed.
  - **Found:** 13a asked whether the code that puts a text Signal on a Text or Canvas row goes. It stays: it is the rule that a
    Signal of the row's type goes on as it is, for every type, and the rules for a number or a button on a text row are in use.
    `a_colour_saved_to_the_palette_is_there_after_a_restart` failed once in a full run and passed in the next two and alone; it
    was not touched.
  - **Known limits:** no buttons in Selected Node, at a Text box's Text row, or while Filled only hides an empty Canvas row. The
    line under the box shows the last update of the running Vizlet, a frame behind a change.
  - **For slice 21 (chat history):** the history's button writes `YouTubeChatHistory`; a Super Chat queue's items get theirs
    from the description with no change here.
  - **For slice 25 (Synapse editor):** its pane of pieces can use `synapse_rows::item_formula` and `put_in_formula`, and the live
    result `Runtime::canvas`; Selected Node's Canvas field could too.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): the buttons under the Canvas row in each theme and at the
    Synapse's smallest width, where they wrap; a button's hint with its value; a button dragged into the middle of the formula,
    onto the row and onto another row; a double-click; Enter and Escape in the box, and a long formula wrapping; Try chat line
    with the Vizlet on, and the line under the box; the same with it off; the hint with nothing switched on; Undo of each.

- 2026-12-26, slice 15b built. Krondor approved the sources and seven picks, with DROP SHADOW starting open. fmt, clippy and all
  tests pass. Nobody has looked at DROP SHADOW, its colour boxes or a shadow on a screen: the node was tried only by tests that
  click it, and the shadow by tests of what each frame draws.
  - **Tell Alan before he starts this build:** the database is upgraded (`0017__glia_shadow.sql`), after a copy of it is made,
    and an older build does not open it any more. **An Engram's drop shadow is not carried over:** to give a drawing one, plug a
    Glia into its Synapse and switch Alpha on in DROP SHADOW. A new shadow is the old one: 2 right, 2 down, black at 60%. A
    drawing that goes straight into a NeuroNode has no shadow; it needs a Synapse. **No wipe is needed.**
  - Decided while building: "How the drop shadow is built" in [D70](../DECISIONS.md#d70-glia-effects), and D55's note; also
    `ui-layout.md` (A Glia's Node, A Synapse's Node, Selected Node, the colour picker), `vizlet-and-node-system.md`,
    `signals-and-synapses.md` and `starcalc-expression-engine.md` (`glia.ShadowAlpha` and the others). **(ours), so Alan can
    change it:** DROP SHADOW open at the start (the mockup has it folded); the names Alpha, Offset X, Offset Y, Colour on the node
    and Shadow alpha, Shadow X, Shadow Y, Shadow colour on a Synapse; how dark is the colour's alpha times Alpha; a driven Alpha
    kept between 0 and 1, driven offsets not limited by the boxes; in a chain the shadow of the Glia nearest the Engram counts,
    and a later one gives one only where there is none.
  - "Done when", by tests: the shadow shows with no Signal once Alpha's switch is on, and its values come from the Glia
    (`a_glias_shadow_switched_on_shows_with_no_signal_and_its_values_from_the_glia`); two Engrams alike
    (`one_glia_gives_every_engram_on_its_synapse_the_same_shadow`). Also: the offsets and their switches grey until Alpha is on,
    Alpha's row, and a number typed on Shadow X's row changing the Glia
    (`the_shadows_offsets_wait_for_alpha_whose_switch_gives_the_synapse_its_row`); Alpha off taking every shadow row and its
    formula (`switching_alpha_off_takes_every_row_of_the_shadow_and_their_formulas_off_the_synapse`); Signals driving Alpha, an
    offset and the colour; the nearest Glia in a chain; the colour row's formulas and picked colour; `glia.ShadowColour` read as a
    colour; Undo and Redo; the Glia's shadow read back from the database; a database of layout 16 upgrading.
  - "Must keep working", how it was checked: how a shadow looks, by `every_preset_is_drawn_as_before_kinesis`, which draws every
    preset with the default shadow (now given through the drawing, not the Engram) and compares it with `drawn_presets.txt`,
    unchanged, and by `a_new_glias_shadow_is_the_one_an_engram_had`; the render crate's three shadow tests are untouched, and a
    shadow still fades with the drawing's opacity. Fill alpha and Outline alpha are not touched. **Not checked yet, in any of the
    ways to play** (Windows VR, borderless, windowed, exclusive fullscreen with the Vizlet on a second monitor, OBS, and Linux):
    a drop shadow and a half see-through drawing look right, with no box or edge around them, and a Vizlet with a see-through
    background stays see-through. 15a's check of the opacity is still open too, so both can be looked at together.
  - **Changed tests:** `every_preset_is_drawn_as_before_kinesis` and `a_texts_font_bold_italic_and_shadow_reach_its_layer` give
    the shadow to the drawing in place of `look.shadow`; `a_shadow_is_saved_only_when_there_is_one_and_old_files_load_without` in
    `engram.rs` was **removed**, as the Engram's shadow went; the database test's Engrams have no shadow and its Glia has one, and
    `BEFORE_GLIA` and `BEFORE_PLUGINS` also take back 0017; six Kinesis and Glia node tests read a row's value as
    `NodeValue::Number`, as `OnNode::value` became a number or a colour.
  - **Known limit:** each Engram has its own shadow, so where two Engrams of one Synapse overlap, the top one's shadow falls on the
    one below. One shadow behind a whole picture needs it drawn apart first (slices 16 and 18).
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): DROP SHADOW on the Glia's node and in Selected Node, in each
    theme, grey and then not; "Switch Alpha on first" on a grey switch; the Colour box on the node, in Selected Node and on the
    Synapse's Shadow colour row, all opening the colour picker without an A field; a button on Shadow colour with its picked
    colour; a shadow on a Text and on a shape; Undo of each. Then the ways to play above.
  - **For slice 23 (Engram editor):** an Engram has no shadow or opacity any more, so its editor's look shows neither.
  - **For slice 17 and 18:** a colour of the Glia is `Glia::colour` and `colour_mut` (only `ShadowColour` so far), and an effect's
    second values are `glia_effect_of_second`; Shadow blur goes in DROP SHADOW and `glia_shadow` in `synapse_step.rs`.

- 2026-12-26, slice 15a built. Krondor split 15 into 15a (Glia with opacity) and 15b (its drop shadow) and approved the
  picks written under slice 15. All tests pass; fmt and clippy are clean. Nobody has looked at the Glia's node, its diamond
  or a see-through drawing on a screen: the node was tried only by tests that click it, and the opacity by tests of what each
  frame draws.
  - **Tell Alan before he starts this build:** the database is upgraded (`0016__glia.sql`), after a copy of it is made, and an
    older build does not open it any more. **An Engram's opacity is not carried over:** every drawing is solid again. To make
    one see-through, plug a Glia into its Synapse and switch Opacity on. A Synapse that had an Opacity formula keeps it, and it
    counts again once a Glia with Opacity on is plugged in. **No wipe is needed.**
  - Decided while building: "How opacity is built" in [D70](../DECISIONS.md#d70-glia-effects), and D66's note; also
    `ui-layout.md` (A Glia's Node, a Synapse's sockets, Selected Node), `vizlet-and-node-system.md`, `signals-and-synapses.md`
    and `starcalc-expression-engine.md` (`glia.Opacity`). **(ours), so Alan can change it:** the mockup's teal, diamond, wire
    dashes and "+ Glia" between "+ Synapse" and "+ Kinesis", as `ui-layout.md` lists them; Opacity typed as a percentage; a
    driven opacity kept between 0 and 1; the card's line "Gives a drawing its effects".
  - "Done when", by tests: Opacity grey until its switch is on, which gives the Synapse its row
    (`opacity_is_grey_until_its_switch_turns_it_on_which_gives_the_synapse_its_row`); see-through with no Signal
    (`a_glias_opacity_switched_on_makes_the_drawing_see_through_with_no_signal`); a number typed on the row changes on the
    Glia and the other way (`a_number_typed_on_the_synapses_row_changes_on_the_glia_and_the_other_way`); the second-Glia
    question (`yes_resets_the_first_glia_and_the_second_one_goes`,
    `no_and_escape_leave_the_first_glia_as_it_is_and_the_second_one_goes`); two Engrams alike
    (`one_glia_makes_every_engram_on_its_synapse_see_through_alike`); a Signal drives it
    (`a_signal_drives_the_opacity_never_past_solid_or_nothing`). Also: opacities multiply in a chain, the socket and notch, a
    Glia refused anywhere but its socket, its row and formula going when its switch goes off, `glia.Opacity` and its errors,
    Undo and Redo, Save to Library across a restart, and the Glia read back from the database.
  - "Must keep working", how it was checked: opacity is drawn as before (the layer's opacity, which the render tests and
    `slots_change_the_look_and_the_shapes_settings` check, now through `glia.Opacity / 2`). Fill alpha and Outline alpha are
    not touched. **Not checked yet, in any of the ways to play** (Windows VR, borderless, windowed, exclusive fullscreen with
    the Vizlet on a second monitor, OBS, and Linux): a half see-through drawing looks right, with no box or edge around it,
    and a Vizlet with a see-through background stays see-through. 15b asks for the same check with the shadow, so both can be
    looked at then.
  - **Changed tests:** every test that set `slots.opacity` or `look.opacity` now uses the Glia, a `glia.Opacity` formula or
    another property: in `runtime.rs` the chat line's test and `slots_change_the_look_and_the_shapes_settings` read the Glia,
    and `an_edit_elsewhere_keeps_what_smooth_remembers` and
    `a_number_follows_a_driven_one_it_is_a_formula_on_until_it_is_driven_itself` edit Glow; in `synapse_check.rs`
    `each_error_shows_under_its_own_field` and `slots_are_checked_against_the_engrams_that_reach_the_synapse` use Text;
    `synapse_rows.rs`, `node_panel.rs` and `graph_editor.rs` (`filled_only_shows_just_the_rows_in_use_and_again_every_row`)
    no longer list an Opacity row; `graph_view.rs` lists "drop a Glia here"; the Kinesis node's tests ask `SecondOne` and read
    `on_node`; `pieces.rs` and `wires.rs` count the Glia's nib and wire. In the model, the database tests set the Opacity
    formula by name and save a Glia, `BEFORE_GLIA` takes the upgrade back for the layout-14 test, and the Engram test of a
    preset switch checks the fill alpha in place of the opacity. The graph editor's bench puts its Engram 30 lower, as the
    first Synapse is one socket taller and covered its title. No test was removed.
  - **Next, 15b:** the shadow fields are still on `Look` (`shadow`) and on Selected Node's Engram (`shadow_rows`). The Glia's
    `GLIA_PROPERTIES` and `Section` take the new group; `glia_rows.rs` gets DROP SHADOW; `vizlet_picture.rs` takes the shadow
    from the nearest Glia (`DrawnEngram` needs a field for it, as for the opacity); a colour row a Signal drives works as the
    Engram's colour rows do (`FieldKind`, `Picked`).

- 2026-12-26, slice 11 built. Krondor approved the sources and four picks: Wave speed with a switch of its own that waits for
  Wave, as in the mockup; every effect off on a new Kinesis; in a chain the nearest Kinesis wins and a later one adds what it
  has off; no conversion of the old typewriter. All tests pass. Nobody has looked at the new lines or the effects on a screen:
  the node was tried only by tests that click it, and the effects by tests of what each frame draws.
  - **Tell Alan before he starts this build:** the database is upgraded (`0015__kinesis_effects.sql`), after a copy of it is
    made, and an older build does not open it any more. A Text that had the typewriter on loses it: it is not moved to a
    Kinesis. Plug the Text into a Synapse with a Kinesis and switch Typewriter on there. **No wipe is needed**: the upgrade
    takes the two old settings off, so those Texts still load. A Synapse row left on `TypeWriter` or `TypeWriterSpeed`
    stays as a row for a property nothing has, as any row whose property went.
  - Decided while building: "How the effects are built" in [D69](../DECISIONS.md#d69-kinesis-placing-and-moving); also
    `vizlet-and-node-system.md` (Nodes, Text Properties), `ui-layout.md` (A Kinesis's Node), `signals-and-synapses.md` and
    D55's and D66's notes. **(ours), so Alan can change it:** the mockup's names, units and starting values; how each effect
    looks (the mockup's preview: a Fade in alone staggers the letters over 70% of its time, the wave lags 0.55 a letter); on a
    shape the Typewriter does nothing, Fade in and Wave act on the whole drawing; they play again when the words change, the
    drawing appears or Typewriter or Fade in is switched, but not when another part of the graph is edited (before, any edit
    typed the text again); the Typewriter's name says "Works on text only" when hovered.
  - "Must keep working", how each was checked: the Typewriter's rules (D55, D56), by the seven tests of `typewriter.rs`, moved
    to `effects.rs` with the same cases (added words carry on, other words start again, a scrolling history types only the
    new line, letters not bytes, a speed of 0 shows all), and by
    `a_typewriter_hides_the_letters_it_has_not_reached_and_they_keep_their_place` in `render`, which checks that no letter
    moves; typing draws every frame until done, by `a_typewriter_on_a_kinesis_types_a_text_drawing_every_frame_until_done`
    (the old runtime test, through a Kinesis). The Library's pictures show a drawing whole, also mid-wave
    (`words_are_drawn_whole_also_while_they_are_arriving_or_waving`).
  - "Done when", by tests: the node is the same length and a value grey until its switch is on
    (`an_effects_switch_turns_it_on_its_value_is_grey_until_then_and_the_node_keeps_its_length`); a Wave of 0 does not move or
    redraw, and a button starts and stops it through `Fire ? 4 : 0`
    (`a_button_starts_and_stops_a_wave_through_a_formula_and_at_0_nothing_redraws`); all three on one text, and only the wave
    goes on (`all_three_run_together_and_only_the_wave_goes_on`); they replay when the words change
    (`they_replay_when_the_words_change_or_an_effect_is_switched`); nothing redraws once they finish, by those and
    `a_later_synapses_fade_in_reaches_a_drawing_whose_own_has_none`. Also: Wave speed's switch, Undo and Redo of a switch and a
    value, the four numbers and switches read back from the database, and a Text of layout 14 with the old settings loading.
  - The ways to play, **not checked yet** in any: on Windows VR, borderless, windowed, exclusive fullscreen with the Vizlet on a
    second monitor, and OBS, and Linux. The Vizlet windows were not changed, but what they draw is, and a Wave draws every frame.
    **To check:** a Wave and a Fade in run smoothly while the game has focus, and a faded or waving drawing stays see-through.
  - **Changed tests:** the two Kinesis tests of `kinesis.rs` count eleven properties and reset Fade in too; the database tests'
    `BEFORE_PLUGINS` also takes the four new columns back, and `with_a_kinesis` switches three effects on; the render test of
    the typewriter looks at the glyphs, not the sections; the Vizlet picture's test of a Text's font no longer looks for the
    typewriter, which the slice takes off the Text; the still's test of half-typed words also waves them; the Kinesis node's
    bench puts its second Kinesis at y 650, not 50, as the first one's new sections reached over it and which was on top
    changed from run to run. No test was removed.
  - **Found, not from this slice:** `cargo test` now and then fails `a_colour_saved_to_the_palette_is_there_after_a_restart`
    (about 1 run in 6, also on commit d17df67, before this slice) and once
    `a_deleted_vizlet_that_was_not_loaded_comes_back_with_everything_in_it`. Both restart the app straight after a save, which is
    written off the render thread, so the restart can read the database before the save lands. Left for a slice that touches
    saving; run again if one fails.
  - **Known limits:** a letter half faded in when the words change shows whole; the wave counts from when the drawing appeared.
    A text's wave turns and scales with it; a shape's goes straight down the window.
  - **For slice 12:** an effect is a property of `Kinesis` and a line in `kinesis_rows.rs` (`TRANSITIONS`, `ANIMATIONS`,
    `EFFECT_LINES`); what it does each frame is `effects.rs` (`Effects`, `Arrival::letters`, `motion`). A shape's whole movement
    is `render::Motion`, a letter's `render::Letters`. Slide from is a list of four, so it needs what 7b built for lists.
  - **For slice 15:** a drop shadow already moves and fades with `Motion`.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): TRANSITIONS and ANIMATIONS on the Kinesis's node and in
    Selected Node, in each theme, grey and then not; Wave speed's switch before and after Wave; a chat Text with Typewriter, then
    with Fade in too, then with Wave, with Try chat line; a dot with Fade in and Wave; `Wave = Fire ? 4 : 0` on a button; Undo
    of each; the bottom bar's counters at 0 once everything has arrived.

- 2026-12-26, slice 13b built. Krondor approved the sources and four choices: Save to Library for a Plugin node, no upgrade
  script, the top line of YouTube's panel as the icon's hint, and what is typed in a form lost at a restart. All tests pass.
  Nobody has looked at the panel, the Library card or Selected Node on a screen: they were only tried by tests that click them.
  - **The database is not converted.** A saved Plugin node is a Library item with one plugin node, in the tables of 0014. Krondor,
    2026-12-26: Vizlets and databases so far are test data, which he and Alan wipe, so an older build is not looked after. (An
    older build cannot read the Library's list once a Plugin node is saved there.)
  - Decided while building: "How the connection is built" under [D83](../DECISIONS.md#d83-the-plugins-description-and-its-names-in-formulas),
    and the Library's lines in [D60](../DECISIONS.md#d60-the-start-screen); `ui-layout.md` (The YouTube Plugin in Input Sources,
    Library, Selected Node) and `plugin-development.md` (Connection) say the same. **All of it is (ours), so Alan can change it:**
    the panel's heading is the plugin's name ("YouTube", was "YouTube live chat"); a membership's kind is three buttons, not a
    drop-down; the Plugin card says "Data from a program, read by name in formulas", the same for every plugin, as a user's card
    does not know its plugin's groups without reading it (the plan said a line from the description); a template plugin node is
    not numbered when a second one goes on the graph, as its name is its plugin's; Selected Node no longer has the line "n items
    in Synapse" nor the note under it, as its rows show the switches.
  - "Must keep working", how each was checked: the connection, its messages and reconnecting, by `YouTubeChat`'s code, moved and
    not changed (Connect, Disconnect, `drain`); the Try buttons and typing your own, by
    `youtube_is_tried_from_its_icon_and_its_key_is_never_shown`, written on the code as it was and passing on both, and by
    `every_try_button_and_form_of_its_description_does_something`; the key, by the same first test (dots, never its text) and
    because nothing new logs (Connect logs the stream only); Connect only with a key and a video address, by
    `connect_waits_for_a_key_and_a_video_address`; the seconds of a Showing and the lines of a history on the node, by the
    13a tests, unchanged. The public plugin interface is only added to: `Description` gains `connection`, and each new type is
    `#[non_exhaustive]`.
  - "Done when", by tests: YouTube is tried from its icon with no graph at all (the first test above); the test plugin's
    station box, its Try a gust, its Wind form with a number and a choice, its Connect, which waits for a good station code,
    and Disconnect all come from its description (`a_made_up_plugins_connection_is_built_from_its_description`). Also: YouTube
    from its Library card, switched in Selected Node, undone and redone, saved to the Library and used again after a restart
    with its switches (`youtube_from_its_library_card_is_switched_in_selected_node_and_saved_with_its_switches`); a saved Plugin
    node reads back from the database.
  - The ways to play: the Vizlet windows and what a Synapse reads were not changed. Nothing to check there beyond what is drawn.
  - **Changed tests:** the two database tests that count the Library's kinds count six, not five, and the one that deletes
    everything also looks in the plugin tables. No test was removed; the tests of the old `TestEvent` now send a form's answers.
  - **Found:** with a form or a connection box of a kind this StarVizion does not know, the panel leaves it out. The description
    refuses a connection box that is a number or a choice, as the plugin keeps those boxes as text.
  - **Known limits:** a form's Tier is egui's drag box, not `number_box`, as on the node. The panel clones the plugin's
    connection description each frame it is open.
  - **For slice 14:** a Synapse's plugin items are still `plugins::inputs_of`; the switches it reads are on the node and in
    Selected Node, through `plugin_node::groups`.
  - **For slice 32 (Twitch):** a second streaming plugin needs a `Control` for it, its description with a connection, and its place
    in the lists in `app.rs` (Input sources, the Library panel, the graph editor and the runtime).
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): click the YouTube icon and see the panel as before, with the
    hint over the icon; each Try button; Type your own with each form, a membership's three buttons, and Send; Go live, the key as
    dots and the eye, a wrong address in red, Connect greyed until both are in, then a real stream connecting, reconnecting and
    Disconnect; the Library's YouTube card under Nodes, Template, used by +, a double-click and a drag; a Plugin node in Selected
    Node, a switch, a number and a fold there, Undo of each, and Save to Library; each in every theme.

- 2026-12-26, slice 13a built. Krondor approved the sources, with what the description says about a connection moved to 13b. All
  tests pass. Nobody has looked at the Plugin node on a screen: what it shows was only tried by tests that click it.
  - **Tell Alan before he starts this build:** the database is converted (`0014__plugin_nodes.sql`), after a copy of it is made,
    and an older build does not open it any more. The YouTube field nodes go with their wires, as decided. A Synapse can keep
    the inputs they fed, now with nothing plugged in, and its formulas still read them under the old names, so they quietly read
    their defaults: take them off and use the YouTube node's names, such as `YouTubeChatAuthor`. The upgrade was tested on
    databases made by tests, not on a copy of a real one.
  - Decided: Alan's answers and Krondor's are [D83](../DECISIONS.md#d83-the-plugins-description-and-its-names-in-formulas), with
    [Plugin-Answers-2026-12-26.md](../decisions/Plugin-Answers-2026-12-26.md), which also has the check of what Elite Intel and
    Frameshift Command send and the points for Alan and Krondor's talk. **(ours), so Alan can change it:** the socket "drop a Plugin
    here" under the Kinesis's, there only while no plugin is plugged in, and a notch with × for each one; the piece's two prongs
    and the mockup's orange in each theme; YouTube's CONNECTION group, folded, with `connected` and `status`; a plugin let go on a
    row, an Engram's socket or a NeuroNode refused, saying where it goes; what Selected Node shows for now (name, version, how many
    items are on); a missing plugin's node saying it is not installed.
  - "Must keep working", how each was checked: the connection, its messages, the Try buttons, Type your own and the key are not
    touched (`youtube_tab.rs` keeps them, without its field rows); the seconds of a Showing and the lines of a history, on the node,
    by the runtime tests, which now go through the Plugin node; that a quiet stream costs nothing and an age keeps redrawing, by
    `a_super_chats_age_moves_a_dot_until_it_stops_counting`. The public plugin interface had nothing in it before, so nothing broke;
    every new type is `#[non_exhaustive]`.
  - "Done when", by tests: the made-up `Weather` plugin gets its node, its names and its numbers from its description
    (`plugins.rs`), and moves a dot (`a_made_up_plugin_moves_a_dot_and_an_item_switched_off_is_no_name_any_more`); two YouTube
    nodes keep their own seconds in one graph (`two_youtube_nodes_in_one_graph_each_keep_their_own_seconds`). Also: a second
    YouTube on one Synapse is refused, and on another works; the icon dragged onto the graph, a switch and a fold, each undone and
    redone in one step (`youtube_dragged_onto_the_graph_and_switched_on_its_node_goes_back_in_one_step_each`); an item named like
    one of the Synapse's own inputs is listed in Problems; the plugin nodes read back from the database.
  - The ways to play, **not checked yet** in any: on Windows VR, borderless, windowed, exclusive fullscreen with the Vizlet on a second
    monitor, and OBS, and Linux. The Vizlet windows were not changed, but what a Synapse reads is.
  - **Changed tests:** the runtime's YouTube tests plug a YouTube node in and use the new names; the graph view's expect the
    plugin socket; the graph editor's bench puts its nodes 220 points apart, not 200, as the Synapse is a row taller, and one
    NeuroNode test moves its second NeuroNode clear of the first. **Removed,** because no node gives out text onto a row any more:
    `a_chat_line_and_its_author_on_the_text_row_make_one_text`, both `a_canvas_switched_off_…` tests, the text pieces in three other
    row tests, and the drag of a field row (`a_field_row_is_dragged_away_offline_carrying_its_field`) and its name
    (`a_youtube_field_names_its_input_after_the_field`). The tests of `source.rs` and `sources.rs` went with them, and are now in
    `plugins.rs`, `plugin_node.rs` and `description.rs`.
  - **Found:** a text now reaches a Synapse only by name in a formula. The code that plugs a text Signal onto the Text or Canvas
    row is still there, by type, but nothing gives one, so it cannot be tried. Slice 14 should say whether it goes. The graph
    refuses two nodes of one plugin on a Synapse whatever the plugin says (`Uses` has only `Once`); a plugin that may be used more
    than once needs `Graph::plugin_fits` to know it. `cargo clippy` warns that `starvizion-plugin-elite-intel` and the Elite Intel
    plugin's `starvizion-provider-api` are unused dependencies; both were so before this slice.
  - **Known limits:** the seconds and lines are egui's drag boxes, not `number_box`, whose numbers are not whole. A colour item
    shows as a small swatch; YouTube has none.
  - **For slice 13b:** the connection is still in `youtube_tab.rs`, opened from `input_sources::plugin_tile`; the description has no
    part for it yet. Selected Node is `node_panel::plugin`. The rows on the node are `Viewer::group_rows` in `plugin_node.rs`, which
    Selected Node can share as the Engram's rows are (`Place`). `Plugins` is made in `app.rs` from `YouTubeChat::plugin`.
  - **For slice 14:** a Synapse's plugin items are `plugins::inputs_of`; their names are `plugins::formula_name`.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): drag the YouTube icon onto the graph, and onto a Synapse's "drop a
    Plugin here"; fold and open each group, and see "(n in Synapse)"; switch items, and set a Showing's seconds and the history's
    lines; with Try chat line and Try Super Chat, the values change on the node and in a Text box whose Text row reads
    `YouTubeChatAuthor + ": " + YouTubeChatMessage`; × on the notch; Undo of each; the node in each theme.

- 2026-12-26, slice 7c built. Krondor approved the sources and the five choices below. All tests pass. The dialog was used only by
  tests that click it; nobody has looked at it on a screen.
  - **Nothing is converted.** The palette is a new field in `settings.json`, read as empty from an older file; an older build reads
    the file and ignores it.
  - Decided while building: "How it is built" under [UI Layout — Colour Picker](../ui-layout.md#colour-picker), and a line in
    [D29](../DECISIONS.md#d29-model-slice-1-plan-wires-in-the-vizlet-engram-size-script--locals-and-four-ui-asks). **All of it is
    (ours), so Alan can change it:** nothing changes until OK; a click on a saved colour dials it and a double-click picks it;
    Add to palette becomes Remove from palette for a saved colour; where a colour has its own alpha box the picker leaves the
    alpha alone, and a saved colour picked there keeps the target's; the glow, edge and shadow colours in Selected Node get the
    picker too. Found while building: the line of saved colours is there while empty too, or the dialog jumps when the first is
    added.
  - "Must keep working", how each was checked: a colour row's picked colour, by `a_signal_on_a_colour_row_goes_to_a_colour_picked_beside_it`
    and the runtime tests, unchanged, through the same `set_picked`; fill and outline alpha, by a test that the picker leaves an
    alpha with its own box alone; the capture background, only by the database round trip, as no test clicks its button (to check by hand); Undo, because the model changes only in the frame OK is
    clicked. Thickness and the outline's look are not touched.
  - "Done when", by tests: `a_colour_saved_to_the_palette_is_there_after_a_restart` (the whole app, restarted) and
    `a_theme_the_switch_and_the_palette_are_there_after_a_restart` (the file). Also: OK applies and Cancel does not; Add to palette
    and a double-click on the saved colour; RGB through HSV and HSL and back; the hex with and without alpha; a picker whose button
    stopped being drawn (its row went with an Undo while it was open) does not open again by itself.
  - The ways to play: the Vizlet windows were not changed, and the picker only changes a colour as the button did. Nothing to check
    there beyond what is drawn.
  - **Changed tests:** `a_theme_and_the_switch_are_there_after_a_restart` is now `a_theme_the_switch_and_the_palette_are_there_after_a_restart`,
    with a colour in the palette. No test was removed.
  - **Known limits:** the dialog is 380 points wide, set by its number boxes. It finds its size in its first frame, so it may move
    once as it opens. The palette has no limit and wraps onto more lines.
  - **For slice 17:** a gradient's stops use `colour_picker::see_through_button`, with alpha in the picker; when the stops get
    their own alpha it becomes `button` with `Alpha::OwnBox`.
  - **Slice 13a is still blocked** on [Questions-for-Alan-13.md](../decisions/Questions-for-Alan-13.md), so slice 11, the next in
    the round, is marked next.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): the picker from each colour box (fill and outline on the node and
    in Selected Node, a gradient's stop, a Synapse's colour row, the capture background, glow, edge and shadow), in each theme;
    dragging on the wheel and the bar; typing in each field; Add and Remove from palette, and the palette after a restart; OK,
    Cancel, Escape and a click beside the dialog; Undo after OK.

- 2026-12-26, slice 7b built. Krondor approved the sources, with option names as text in StarCalc (no fifth type) and the pickers on
  the row. All tests pass. The pickers were tried only by a test that clicks them on the node; nobody has looked at the rows on a screen.
  - **The database is not converted.** The switches and formulas are text in the tables there are, so an older build still opens it,
    without the new rows.
  - Decided while building: "How settings picked from a list are built" in
    [D66](../DECISIONS.md#d66-the-in-synapse-switch-and-the-synapse-properties-box). **All of it is (ours), so Alan can change it.**
    Our picks beyond the plan: Lines align's option is `Centre` (the code says `Center`); the pickers are on a line under the row, as
    in the mockup; a text that is no option fails when it runs and the Engram keeps its last good one; the Vizlet's width or height
    dropped on a list row is refused.
  - "Must keep working", how each was checked: thickness, and how an outline looks with nothing changed, by
    `every_preset_is_drawn_as_before_kinesis` and the 7a tests, unchanged; a Line's and a Path's own Dashed setting, by the 7a test that
    no outline style changes a Line; a colour row's picked colour, by its old test, now through the same `remake`.
  - "Done when", by tests: a button turns a solid outline dashed, with the formula the pickers make and with a typed one
    (`runtime`, `a_button_turns_a_solid_outline_dashed_and_a_mistyped_option_is_listed`); a mistyped option gives a message that lists
    the real ones, in StarCalc, in the Synapse's check and in Problems. Also: an axis and a text are refused; Off starts on the Engram's
    option; × moves the pickers to the next button; the pickers on the node change the formula; Undo and Redo of a switch and a picker;
    a Line's end caps and a Text's alignment driven and let go; the switches and a list formula read back from the database.
  - The ways to play, **not checked yet** in any: on Windows VR, borderless, windowed, exclusive fullscreen with the Vizlet on a second
    monitor, and OBS, and Linux. The Vizlet windows were not changed, but what a Synapse draws is.
  - **Changed tests:** `every_property_has_an_in_synapse_switch_that_fits_on_the_node` also looks for the five new switches;
    `every_part_of_a_vizlet_reads_back_exactly_as_it_was_saved` switches them on, picks the last option of each and has a list formula.
    No test was removed.
  - **Found:** the comment on `Line::end_caps` said no Synapse drives it (D33); the 0.5 plan replaced that (1.9), and the comment
    and `vizlet-and-node-system.md` now say so. A refused slot keeps its place in StarCalc, so tests that count slots count it too.
  - **Known limits:** with several Engrams on a list row whose options differ, Off starts on the first one's. The pickers are drop-downs
    of three; rule 1 of 1.7 asks for visible buttons, but the plan and the mockup call them pickers.
  - **For slice 7c:** a colour row's picked colour is still `colour_button` (now `colour_picker::button`) in `synapse_node.rs` (`first_line`); it goes through
    `synapse_rows::set_picked`.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): the five switches on the node and in Selected Node, in each theme and at
    the Engram node's smallest width; a button on Outline style, then both pickers, with the Vizlet window open; a typed
    `Fire ? Dotted : Solid`, and a mistyped one in Problems; End caps on a Line, Lines align and Lines grow on a Text; Undo of each.

- 2026-12-26, slice 7a built. Krondor split slice 7 into 7a (the outline), 7b (settings picked from a list) and 7c (the colour
  picker), above. All tests pass. The outlines were looked at as pictures drawn by a test: a circle, a star, a rounded rectangle and a
  line, in each alignment and style. The node's new rows were not looked at on a screen.
  - **Tell Alan before he starts this build:** the database is converted (`0013__outline.sql`), after a copy of it is made, and an
    older build does not open it any more. The upgrade was tested on databases made by tests, not on a copy of a real one.
  - **Found, and decided by Krondor:** egui draws an ellipse's outline wholly outside its edge, and every other shape's on it, so a
    circle's outline was really Outside. Centre now lies on the edge for every shape, and the upgrade sets the ellipses saved before to
    Outside, so they look as they did. A new circle's outline is half its thickness further in than before. Recorded in
    [D67](../DECISIONS.md#d67-an-engram-is-only-a-shape-and-its-look), "How the outline is built", with the rest of what was decided.
  - **Decided by Krondor, approving the plan:** on a line nothing changes (D67), which is how "looks right on a line" was checked.
  - "Must keep working", how each was checked: how an outline looks with nothing changed, by `every_preset_is_drawn_as_before_kinesis`,
    which compares every preset, outline on, with numbers recorded before; thickness, by the same test and the new ones; a Line's and
    a Path's own dashes, by a test that no outline style changes a Line and its own dashes stay.
  - The ways to play, **not checked yet** in any: on Windows VR, borderless, windowed, exclusive fullscreen with the Vizlet on a second
    monitor, and OBS, and Linux. The Vizlet windows were not changed, but what an outline draws is. Look for dashes and dots that are
    blurred or not see-through.
  - **Changed tests:** `every_preset_is_drawn_as_before_kinesis` sets an Ellipse's outline to Outside, which is how it was drawn then;
    the tests that rebuild an older database also take out the three new columns; the app's test window is 100 points higher, as the
    Engram's node has three more rows; the Engram node's test that every box is there also looks for Dash spacing. No test was removed.
  - **Known limits:** an Inside outline thicker than its shape is not mended; on a very sharp point (more than four times half the
    thickness) the line's middle is cut off.
  - **For slice 7b:** the alignment and style rows end without a switch (`ui.end_row()` in `outline_align_row` and
    `outline_style_row`); a switch goes there with `switches.end_row`. They need a `FieldKind` each, with what `synapse_step.rs` reads and
    writes, and their names, `OutlineAlign` and `OutlineStyle`, in `LOOK_PROPERTIES`. End caps, Lines align and Lines grow are in
    `EngramRows::what_it_draws` and `text_rows`. `auto_formula` in `synapse_rows.rs` is where a button's formula is made.
  - **For slice 13a:** its script is now `0014__plugin_nodes.sql`.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): the dots and the three buttons on the node and in Selected Node, in
    each theme and at the Engram node's smallest width; Dash spacing with a Signal on it; a circle and a star in each alignment and
    style, with Fill off and on; Undo of each; an Ellipse saved before, which should look as it did and say Outside.

- 2026-12-26, slice 13 planned, not built. Krondor approved the sources and split it into 13a and 13b. 13a is **blocked** until Alan
  answers [Questions-for-Alan-13.md](../decisions/Questions-for-Alan-13.md) (also in Krondor's Downloads, to paste into Matrix): the
  plan asks for the description to be shown to him before it is built. Slice 7, the next in the same round, is marked next.
  - **Decided by Krondor:** the split; Vizlets made before lose their YouTube field nodes and wires, and nothing is converted (above,
    under slice 13).
  - **The plan that was approved,** to build once Alan has answered: the description is plain data in `crates/provider-api`, each type
    `#[non_exhaustive]`, so it can only be added to. What runs a plugin stays inside StarVizion (`crates/starvizion/src/plugins.rs`)
    until the D8 spike settles how a plugin is called. YouTube's description goes in `crates/youtube`, which then depends on
    `starvizion-provider-api`; no outside crate is added. The model gets `NodeKind::Plugin`, `Port::Plugin` (like `Port::Kinesis`) and
    `PinType::Plugin`; the database gets `plugin_nodes` and `plugin_node_items` in `0014__plugin_nodes.sql` (0013 went to slice 7a), which drops `source_fields`.
    Formula names come from the item's id by today's rule (`chat.author` is `ChatAuthor`).
  - **Found, comparing the slice with the code:** the YouTube icon and its connection under it are there since slice 3a, so "the YouTube
    tab" is the panel in `youtube_tab.rs`. Today a field dropped on a row gets its formula from `auto_formula`; with no piece per item,
    an item is typed into a formula until slice 14 (question 5). Showing's seconds and the history's lines are set in Selected Node
    today (`node_panel::source_signal`). The mockup lets several plugins plug into one Synapse (question 4).
  - **When Alan has answered:** record the description as D83 with his answers, update `plugin-development.md` (Fields),
    `signals-and-synapses.md` (Data Source Signals, YouTube Chat Signals) and `ui-layout.md` (Input Sources, the YouTube plugin), mark
    13a next, and move slice 14 if he picks 5B.

- 2026-12-26, slice 28 built. All tests pass. Nobody has used it in the running app yet; both places of the Library were only looked at as
  pictures drawn by a test, which leaves out the pictures on the cards.
  - **The database is not converted:** the tables of slice 3 already had the Library's section, so an older build still opens it. An older
    build does not show what is in the Library, and forgets the window layout if the Library tab was the one left open.
  - Decided while building: "How the Library is built" in [D60](../DECISIONS.md#d60-the-start-screen). **All of it is (ours), so Alan can
    change it.**
  - "Must keep working", how each was checked: that + Engram, + Synapse and the others add an empty new node, by their old tests (they and
    a template now go through the same `add_part`, with a new part each time); that deleting in the Library never touches a Vizlet, and the
    other way round, by new tests on the database and in the app.
  - "Done when", by tests of the whole app: a Vizlet card dropped on Vizlets makes one that a double-click opens; an Engram card there is
    refused with a message; a changed copy leaves the Library's as it was; a template has no menu, and there is no code that changes one.
  - The ways to play, **not checked yet** in any: on Windows VR, borderless, windowed, exclusive fullscreen with the Vizlet on a second monitor,
    and OBS, and Linux. The Vizlet windows were not changed.
  - **Changed tests:** the app's test that opens the right pane finds its strip by the new title; the Variables' width test draws the pane
    with a Vizlet open, as with none it is the Library; the test that only cards in view are read skips the empty search field, and the
    Library view's tests give it a Library to show.
  - **Found:** egui's `take_payload` clears what is dragged also when it is of another type. The graph asked for a device first and threw a
    dragged card away; it now looks at the type first. A new thing that can be dropped on the graph has to do the same.
  - **Known limits:** plugging an Engram whose In Synapse switch for a property is off into a saved Synapse clears the formula typed on
    that property, as it does for any Synapse. A saved Vizlet keeps the picture it had when it was saved.
  - **For slice 13:** a Plugin card is a template in `library_panel::templates`; a `Part` is only a Synapse, Engram, Kinesis or NeuroNode, so a
    Plugin node needs its own kind there, and a word in `database/words.rs`.
  - **For slice 29:** the Template filter has no Vizlets yet and says "No templates yet." They go in the `template` section of `items`, which
    nothing reads; `LibraryPanel::template` is where a card is looked up. The panel opens on Vizlets and Template, as in the mockup.
  - **For slice 35:** the filter Cortexes, and a Synapse saved with its Engram.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): save a Vizlet from its "···" and an Engram and a Synapse from Selected Node; see
    their pictures; use each with +, with a double-click and by dragging, in LIBRARY and in the EDITOR, also with two graphs side by
    side; search; rename and delete, then Undo; close StarVizion and start it again; each theme.

- 2026-12-26, slice 22b built, right after 9a. All tests pass. Nobody has used it in the running app yet; the node and Selected Node were only
  looked at as pictures drawn by a test.
  - **Tell Alan before he starts this build:** the database is converted (`0012__custom_shape.sql`), after a copy of it is made, and an older
    build does not open it any more. The upgrade was tested on databases made by tests, not on a copy of a real one.
  - Decided while building: "How the Custom formula shape is built" in [D76](../DECISIONS.md#d76-starcalc-in-both-editors). **All of it is
    (ours), so Alan can change it.**
  - "Must keep working", how each was checked: every preset, by the test from slice 9 that compares what is painted with recorded numbers;
    formulas on Synapses and on an Engram's own numbers, by their old tests; that nothing runs while a stick is still, by a test.
  - The ways to play, **not checked yet** in any: on Windows VR, borderless, windowed, exclusive fullscreen with the Vizlet on a second monitor,
    and OBS, and Linux. The Vizlet windows were not changed.
  - **Changed tests:** `every_preset_is_drawn_as_before_kinesis` skips the Custom formula, which did not exist then; the tests that rebuild an
    older database also take out the new columns; the app's test window is 100 points higher, as the Engram's node has one more row; the
    test that counts the picker's presets has one more. In StarCalc, the tests of the NeuroNode context, which nothing used any more,
    are now about a Synapse, an Engram or a shape: `t_smooth_and_rising_follow_the_parametric_rules` became
    `t_is_only_for_the_lines_of_a_shape_and_nothing_there_remembers`, and `t_comes_from_the_frame_in_a_sweep` became
    `walking_goes_round_the_points_and_starts_again`.
  - **Known limits:** an outline that crosses itself is filled only in part, as a closed Path is. A corner is sharp only when a step falls on
    it, so with `walkx()` around 7 points, `Steps` should be a multiple of 7. There are no `//` comments and no `asin`, `acos` or `atan`.
  - **For slice 23:** `custom_shape::formula` has the text of each preset; editing one has to make a custom shape with the preset's settings as
    values, the on/off ones too, which a user's value cannot be yet. The mockup's formulas for the Heart and the Arrow did not match the
    built-in drawings and were corrected. Slice 23 still waits for 7.
  - **For slice 28:** nothing. A custom shape is saved and copied with its Engram.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): pick Custom formula, type in Selected Node, add `Spike`, put a stick on it,
    switch Closed off, set `Steps` to 1000 with a stick on a value, and Undo each. Open STARCALC on a few presets, in each theme.

- 2026-12-26, slice 9a built. All tests pass. Nobody has used it in the running app yet; the six kinds of node were only looked at as
  pictures drawn by a test, at their usual, their smallest and a wider size.
  - **Tell Alan before he starts this build:** the database is converted (`0011__vizlet_node_size.sql`), after a copy of it is made, and
    an older build does not open it any more.
  - **Chosen while building, all (ours):** an Engram's node starts at 288, exactly as wide as the Kinesis's. The smallest widths are
    180 Synapse, 278 Engram and 250 Kinesis (both 180 with every section folded), 240 Device, 160 NeuroNode and 170 Vizlet, and never
    less than the title needs. The Engram's is close to its usual width because of the longest setting names, such as `TypeWriterSpeed`.
  - **Width and height are kept apart** (`GraphSize`). A node only made wider still grows and shrinks with its rows, so folding a
    section leaves no hole. Pushed up against its last row, it goes on fitting its rows.
  - **Found and mended:** a node pushed past its smallest size took two steps of Undo, on the Synapse since slice 33.
  - **To fit the narrower Engram node:** "same as fill" is "as fill" there; the two boxes of a point get narrower; "left centre right"
    becomes L C R, with the word on hover, where the words do not fit. A box being typed a formula in takes the room its row has
    left, and more on a wide node. The Selected Node panel is as it was.
  - **For a new kind of node (13, 15, 34):** say its widths in `usual_width` and `smallest_width` (`node_resize.rs`; the compiler asks for
    them) and draw its rows `inner_width` wide. The edges, the cursor, saving and Undo then work.
  - **Must keep working:** resizing a Synapse, moving by the title, dragging lines, folding, the number boxes and W and H are each
    covered by tests, which pass; a Synapse's saved size by `the_nodes_of_layout_10_keep_their_sizes...`. Wires and pieces at the edge were
    looked at in the pictures. Grabbing a nib on a resized node is not checked by hand yet.
  - **Tests:** `only_synapses_have_resize_grips` went, replaced by
    `every_kind_of_node_is_resized_by_its_edges_and_is_the_same_when_opened_again`.
  - **To check by hand,** on Linux (Krondor) and Windows (Alan): drag the edges and corners of each kind of node, fold a section on a
    widened Engram, restart, and Undo a resize.

- 2026-12-25, slice 9a added and marked next, before 22b (no code yet). Alan asked for every node to be resizable, after trying the
  latest build: [D82](../DECISIONS.md#d82-every-node-on-the-graph-can-be-resized). It has its own slice because the nodes it changes are
  built already. It comes first **(ours)** because 22b adds a section to the Engram's node, and 13 and 15 add new nodes.

- 2026-12-25, slice 22a built. Slice 22 was too big for one session, so Krondor approved splitting it. All tests pass. Not started on a
  screen yet. **To be checked by hand** on Linux (Krondor) and on Windows (Alan): the X and Y boxes of a Path and a Line, on the node and in
  Selected Node, in each theme; typing `Height * 2` on a Rectangle's Width and then dragging Height; a stick on one point; a wrong formula,
  red and in Problems.
  - Decided (Krondor, approving the plan): "How maths on an Engram's own settings is built" in
    [D67](../DECISIONS.md#d67-an-engram-is-only-a-shape-and-its-look). **All of it is (ours), so Alan can change it.**
  - **Tell Alan before he starts this build:** the database is converted, and copied first; an older build does not open it. The upgrade was
    tested on a database made by a test, not on a copy of a real one.
  - "Must keep working", how each was checked: every preset, by the test from slice 9 that compares what is painted with recorded numbers;
    formulas on Synapses, by their old tests; that nothing runs while a stick is still, by a test.
  - The ways to play, **not checked yet** in any: on Windows VR, borderless, windowed, exclusive fullscreen with the Vizlet on a second
    monitor, and OBS, and Linux. The Vizlet windows and how they are drawn were not changed.
  - Changed tests: those that rebuild an older database also take out the two new columns; the Engram node's tests place the node higher, so
    its lower rows are on the screen. No test was removed.
  - Known limit: while a formula is typed in X, that box is wider, so Y moves to the right until Enter.
  - **For slice 22b:** `EngramSettings` is where the names a user adds are read from. They must not be the same as a property's name, or
    `engram_fields` in `synapse_check.rs` lists only one. They need a stored order. The sweep has `Expect::SweepPoint` and `t` in StarCalc
    already, but no loop. Check the formulas shown for presets against `crates/render/src/form.rs`. Measure filling a shape of many points
    before choosing the most `Steps`. `Section` needs a new entry for STARCALC. `Context::neuronode()` is only used by tests now.
  - **For slice 23:** a point added or removed in the middle renumbers those after it, so their switches, Synapse rows and formulas
    (`P5X`) have to move along. `Engram` has no way to add or remove a point yet.

- 2026-12-25, slice 9 built. All tests pass. Not started on a screen yet: Claude had no way to look at it. **To be checked by hand** on
  Linux (Krondor) and on Windows (Alan): the Kinesis node and its cross in each theme; the nine dots; Fit / Pixels on the node and on the
  row, with the Vizlet's window open; the question about a second Kinesis; an Engram dropped on a Kinesis and a Kinesis dropped on a
  NeuroNode; a stick on Position X; and the typewriter's two rows on a Text box's and a Text canvas's node.
  - Decided (Krondor, approving the plan): "How TRANSFORM and PIVOT are built" in [D69](../DECISIONS.md#d69-kinesis-placing-and-moving).
    **All of it is (ours), so Alan can change it.**
  - **Still open in "Done when":** Alan has to try turning two Engrams as one picture through a second Synapse, and say whether that is too
    clumsy. That and what a picture does at the edge are in
    [Questions-for-Alan-9.md](../decisions/Questions-for-Alan-9.md).
  - **Tell Alan before he starts this build:** the database is converted, and copied first; an older build does not open it. The upgrade was
    tested on a copy of Krondor's database.
  - **What can look different in a Vizlet made before:** two Synapses in a chain that both set X or Y (they now add up) or both turn; a Bar that
    shares a Synapse with another shape; a Bar straight into a NeuroNode, which is now centred. An anchor for turning that
    was not the one for size is dropped; no build could set one. A new Bar grows from its centre until a Kinesis sets its pivot.
  - "Must keep working", how each was checked: every preset, straight and turned, by a test that compares what is painted with numbers recorded
    before the change; Fit, Pixels, the edge and Invert, by their old tests on the new rows; a Text's box, by its old tests and a new
    one that scales it; an Engram without a Kinesis in the centre, by a test.
  - The ways to play, **not checked yet** in any: on Windows VR, borderless, windowed, exclusive fullscreen with the Vizlet on a second monitor,
    and OBS, and Linux. The Vizlet windows were not changed, but what is drawn in them now goes through a transform. Look for
    turned and scaled shapes and texts that are blurred, cut off or not see-through.
  - Changed tests: `X`, `Y` and `Rotation` are rows of a Kinesis, so the graphs in many tests have one plugged in, and one wire more. The
    tests of `engram.X` and of the two anchors went with what they tested.
  - The typewriter's rows are on the text nodes now, as Krondor asked while this was built. See the note under slice 33.
  - **For slice 11:** `Section` gets the two new sections, `Kinesis` its effects, and `KinesisRows` their lines. An effect may go past the
    edge, so it has to come after the stop in `vizlet_picture.rs`.
  - **For slice 15:** the socket, the question and the refusals in `kinesis_node.rs` are what Glia needs too. `FieldOwner` in StarCalc gets
    `glia`.
  - **For slice 20:** `Placement` and `Moved` in `placement.rs` say where a drawing is; a copy's offset is added after the stop at the edge.
  - **For slice 28:** a Kinesis has no Library card yet.

- 2026-12-25, slice 33 built. All tests pass. Not started on a screen yet. **To be checked by hand** on Linux (Krondor) and on Windows
  (Alan): Undo and Redo, with the arrows and the keys, after dragging a node, a number and a line of a NeuroNode; after typing a
  formula on a node and in Selected Node; after renaming a Signal; after deleting a Vizlet that is on, and one that is off; and
  that the arrow is still lit a minute after the last save.
  - Decided (Krondor, approving the plan): "How Undo is built" in
    [D24](../DECISIONS.md#d24-the-editor-library-and-graph-editor-autosave-no-menus), and what the user sees in `ui-layout.md`, "Undo and Redo". **All of it
    is (ours), so Alan can change it.**
  - The database is not converted, so an older build still opens it.
  - Changed for the user: the question before a delete says that Undo brings the Vizlet back until StarVizion closes. A Vizlet that is
    not loaded is read first, so its card goes a moment later.
  - **Mended on the way:** a Vizlet handed to `Autosave` after its delete cancels that delete. A delete that had failed was tried again
    and would have taken the Vizlet that came back.
  - "Must keep working", how each was checked: a change saves itself, by the tests that were there; the older state is saved, by a
    test that starts StarVizion again; Ctrl+Z in a text field, by a test in the field of Ctrl+F.
  - Vizlet windows and how they are drawn are not touched, so the ways to play were not looked at again.
  - Changed tests: the picture of a deleted Vizlet, in `card_pictures.rs`, uses `deleted` in place of `forget`. No test was removed.
  - **For every later slice:** a change made through `GraphEditor` or `library_changed(.., By::User)` can be undone without more work.
    One that StarVizion makes by itself has to say `By::Itself`, or it clears Redo. A new thing that only folds goes in
    `Graph::keep_folds_of`. The tests in `app.rs` have a `Bench` that runs the whole app with clicks and keys; use it to check.
  - **For slices 23 and 25:** Undo brings the Vizlet's own tab forward, also when the change was made in an Engram's or a Synapse's
    tab. It should then stay on that tab.
  - **For slice 28:** what is saved to the Library is not in the history yet.
  - **Found by Krondor, for slice 11:** the typewriter effect cannot be found. It is still there: `TypeWriter` and `TypeWriterSpeed`
    are under WHAT IT DRAWS in the Selected Node pane, for a Text box and a Text canvas, but not on the node, and that pane starts folded.
    *Since 2026-12-25 (while building slice 9)* both are on the node too, under WHAT IT DRAWS.
    Slice 11 moves it to the Kinesis node, with its own switch.

- 2026-12-25, slice 27 built. All tests pass. It was started on Linux with a copy of Krondor's database: the upgrade ran, the card showed
  its Vizlet's picture on and off, the picture was saved as StarVizion closed, and a window layout with the old Library drawer loaded.
  The mouse was not used. **To be checked by hand** on Linux (Krondor) and on Windows (Alan): everything on a card (play, select,
  double-click, Rename, Duplicate, Delete); + New Vizlet; LIBRARY and EDITOR back and forth; and the look of the cards in each theme.
  - Decided (Krondor, approving the plan): "How it is built" in [D60](../DECISIONS.md#d60-the-start-screen). **All of it is (ours), so
    Alan can change it.**
  - **Tell Alan before he starts this build:** the database is converted, and copied first; an older build does not open it.
  - `png` is now a dependency of our own. eframe already built it, so no crate was added.
  - The STARVIZION name in the top bar went, as in the plan and the mockup.
  - "Must keep working", how each was checked: the delete question, on and off, the double-click and renaming, by tests written on the old
    list first and then moved to the cards; the names of new Vizlets, by the tests they had, on the same code; which windows come back,
    by the test of the database, whose code is the same; the Vizlet node and the Vizlet Window tab were not touched.
  - The ways to play, **not checked yet** in any: on Windows VR, borderless, windowed, a second monitor and OBS, and Linux. The Vizlet
    windows and what draws them were not changed. Look for a stutter when a Vizlet is switched off or LIBRARY is opened during a game.
  - Changed tests: the older layouts in `tests/database.rs` lose the `pictures` table; two tests that used the Library drawer use the
    others. No test was removed.
  - Known limits: a node that could not be read (it is in Problems) is not in a duplicate; and what was typed as "Throttle 2"
    duplicates to "Throttle 2 2", by the name rule of slice 2.
  - **For slice 28:** the Library column is empty in `LibraryView::show`. `WholeVizlet::copy` gives a copy its own ids, and `still.rs` can
    draw previews.
  - **For slice 31:** so is the HoloFrames column.
  - **For slice 33:** Duplicate, Delete and Rename are in `app.rs` (`duplicate_vizlet`, `delete_vizlet`, `rename_vizlet`). Deleting a Vizlet
    deletes its picture too, so bringing it back needs a new one.

- 2026-12-25, slice 10 built. All tests pass. Not started on a screen yet. **To be checked by hand** on Linux (Krondor) and on Windows
  (Alan): picking Text box and Text canvas on a node and in Selected Node; a chat line on the Canvas row; the Canvas switch off and
  on again; and how both look. On Windows also the ways to play, listed below.
  - Decided (Krondor, approving the plan): "How it is built" in [D68](../DECISIONS.md#d68-text-box-and-text-canvas), and the exception for a
    canvas in [D66](../DECISIONS.md#d66-the-in-synapse-switch-and-the-synapse-properties-box). **All of it is (ours), so Alan can change it.**
  - **Tell Alan before he starts this build:** the database is converted, and copied first; an older build does not open it. Every
    Text is a Text box afterwards and keeps its words, its Text row and its wires.
  - The upgrade was tested on a made-up Vizlet only: Krondor's own database has no Text in it.
  - Setting names stay `FontSize` and `WrapWidth`, as in the plan. The graph mockup says Size and Width.
  - "Must keep working", how each was checked: fonts, bold, italic, Font Size, Wrap Width and alignment, by the tests of `vizlet_picture.rs`,
    now for both shapes; Lines grow, by the test that switching shape keeps it, and its drawing code is the same; several lines, by the
    chat history test, on both shapes; `format()`, by the Super Chat test.
  - The ways to play, **not checked yet** in any: on Windows VR, borderless, windowed, a second monitor and OBS, and Linux. Look for a
    Text box and a Text canvas drawing as Text did, see-through, and new chat lines showing while the game has focus. What is drawn for
    a text is the same code.
  - Changed tests: "Text" is "Text box" in those that pick the shape; 17 shapes instead of 16 (`preset.rs`); the older layouts in
    `tests/database.rs` have the old word for the shape. No test was removed.
  - Clearing the formula when the shape is picked in Selected Node is the same function as on the node, but only the node's way has a
    test through the screen.
  - Known limit: with the Canvas switch off, the kept formula is still in Selected Node of the Synapse, with its error under it if its
    Signal is gone.
  - **For slice 11:** the typewriter is on both shapes; `Shape::text` says whether an Engram is one of them.
  - **For slice 14:** the Canvas row is `FIELD_CANVAS`. For now a second Signal on it is listed and changes nothing, as on any row.
  - **For slice 23:** both shapes are in `PRESETS`, so each gets a tile.
  - **For slice 33:** picking the other text shape changes the Engram and the Synapses whose Canvas formula goes; one Undo should take
    both back.

- 2026-12-25, slice 6 built. All tests pass. The upgrade ran on a copy of Krondor's database, and that Vizlet was seen on a screen on
  Linux, without using the mouse. **To be checked by hand** on Linux (Krondor) and on Windows (Alan): dragging a number onto an empty
  row and onto one in use; a formula typed in an Engram's box, on the node and in Selected Node; W and H changed with the window open; ×
  on a Signal that another row reads; and how it looks.
  - Decided (Krondor, approving the plan): "How Vizlet Width and Vizlet Height are built" in
    [D66](../DECISIONS.md#d66-the-in-synapse-switch-and-the-synapse-properties-box) and "How reading the size is built" in
    [D67](../DECISIONS.md#d67-an-engram-is-only-a-shape-and-its-look). **All of it is (ours), so Alan can change it.**
  - **Tell Alan before he starts this build:** an older build will not open the converted database, which is copied first. A Signal that
    was under "Other inputs" and that no row's formula uses loses its wire.
  - Vizlet windows have no handles to resize them yet, so "resized" means W and H changed in StarVizion.
  - A wrong formula, or one with no number at this size, draws the number the box had when the formula was typed, not the one from just
    before the resize.
  - Picking another shape gives the Engram that shape's own numbers, as before, so its formulas go.
  - "Must keep working", how each was checked: the boxes and switches of the Vizlet node, by the tests they had; the resize, by tests with
    and without a Synapse; STATIC, because no wire is needed any more, and a test that nothing ticks; a chat line and its author
    in one formula, by a test written first and passed on the old code too. The ways to play were **not checked yet**.
  - Changed tests: × on a Signal another formula reads, and a property switched off, now move the Signal to that row
    (`synapse_rows.rs`); the Rectangle that follows the window has no wires (`runtime.rs`); renaming on a piece without the unwired input, and
    points on the Synapse node that moved down by two rows (`graph_editor.rs`); Signals wired to a loose input are on rows now (the benches of
    `device_match.rs` and `device_node.rs`); the pins of a Synapse without the socket (`graph_view.rs`). **Removed,** for things that are gone:
    the wires from the Vizlet node (4 in `graph_rules.rs`); its two pieces (1), and three on the value socket (`graph_editor.rs`); an input
    on no row (`graph_view.rs`), and renaming one (`node_panel.rs`). Dragging the width onto a row is a new test in place of the old one.
  - **For slice 7:** list settings have no box, so they take no formula.
  - **For slice 22:** `EngramFormula` reads only the size; a shape's own settings and names have to be added to its context.
  - **For slice 23:** a formula on an Engram is a plain `Setting::formula`, compiled by the app and not by the model.
  - **For slice 25:** the Synapse panel has VIZLET SIZE, which only shows.
  - **For slice 33:** a number typed over a formula takes the formula away; Undo should bring it back.

- 2026-12-25, slice 26b built. All tests pass. Not started on a screen yet. **To be checked by hand** on Linux (Krondor) and on Windows
  (Alan): "Show in graph" on a formula error with the Vizlet's tab closed, open and behind another, from the LIBRARY too; on an unplugged
  stick that two Vizlets use; Ctrl+F with Enter, Shift+Enter and Escape; and how the field and the buttons look.
  - Decided (Krondor, approving the plan): "Going to a node" in
    [D61](../DECISIONS.md#d61-the-graph-editor-input-sources-one-toolbar-row-a-folded-right-pane); the details are in `ui-layout.md`, "Finding a node" and Problems.
  - **(ours), so Alan can change them:** the zoom stays and the graph moves only if the node is not wholly in view; the field in the
    toolbar's row, "2 of 5", and its keys; one button for each Vizlet that uses an unplugged device; no button where there is
    nothing to open.
  - As before, Problems lists the formula errors of the Vizlets that are **on**. One that is off has none there, also while its tab is open.
  - **Found and mended:** a Vizlet opened while no pane had the focus, as after the last tab was closed, did not get it. With two
    tabs, the toolbar and Selected Node could then work on the other graph.
  - "Must keep working", how each was checked: what is listed and the count are the same code, and the tests of both lists pass; another
    graph's zoom and place, by a new test; nothing else moving the graph, by the test that was there.
  - Vizlet windows and how they are drawn are not touched, so the ways to play were not looked at again.
  - Changed tests: the expected lines in `runtime.rs` and `unplugged.rs` have the place to go to, and the one on the drawers' height in
    `app.rs` takes the height from a pair. No test was removed.
  - **Left out** (Krondor): a device's icon in Selected Node, for the small slice on what that pane still lacks; and tags to search
    by, until Alan says what is searched.
  - **For slices 23 and 25:** Ctrl+F does nothing on a tab that is no graph. A problem in a Synapse goes to its node, not to its editor.
  - **For slice 34:** a node inside a closed Cortex has to be shown when "Show in graph" or Ctrl+F goes to it.

- 2026-12-25, slice 26a built. All tests pass. The Editor was seen on a screen on Linux in all four themes, and the dialog in light and
  high contrast, without using the mouse. **To be checked by hand** on Linux (Krondor) and on Windows (Alan): the gear, each theme and the
  switch, and both again after a restart; the Library view, Selected Node, Vizlet Window, YouTube, Problems and MATCH SIGNALS in each
  theme; the dashes standing still when another window has the focus; a Vizlet looking the same in each theme.
  - Decided: "How it is built" in [D62](../DECISIONS.md#d62-settings-and-themes).
  - **For Alan to know, and to change if he wants:** the dashes stop whenever the main window loses the focus (Krondor), not only when
    it is hidden. Windows does not tell StarVizion that a borderless game covers it.
  - **What the dashes cost:** on Krondor's computer, a release build with a graph of four dashed wires in a 1700 × 950 window used 10% to
    20% of one processor core with the dashes moving, in two runs of 10 seconds each, and 1% to 1.5% with them switched off. It is the
    whole main window drawn 30 times a second. Without the focus no redraw is asked for (by a test). The graphics card was not measured,
    nor was Windows.
  - **(ours), so Alan can change them:** the dot and the bar in the round nibs of on/off and text, the ring for "not connected", and ⚠ on a
    formula with an error, all only in the last two themes; the dashes of a device that is not there stand still; a new colour for the
    selected node in light and high contrast; title bars of nodes keep their colours in every theme.
  - "Must keep working": dark is egui's own, by a test, and the other dark colours were moved as they were. The counters stood at 0 with
    the dashes moving. Vizlet windows have a context of their own that gets no theme, by a test. The ways to play were **not checked yet**.
  - One change in dark: StarVizion no longer follows a light system theme.
  - Changed tests: the two in `pieces.rs` on colours go through all four themes. White names have a contrast of 7 as before, and 4.5 in
    light, where the pieces keep more of their colour. No test was removed.
  - The dashes replace the lines egui-snarl drew, found by their place among the shapes. A test fails if a new egui-snarl draws them elsewhere.
  - **For later slices:** a colour StarVizion paints goes in `Palette`, once for each theme; a new kind of wire also needs a pattern in
    `wires.rs` (the mockup has them for Kinesis, Glia and Plugin).
- 2026-12-25, slice 3b built. All tests pass. Seen on a screen on Linux with a made-up Vizlet, without using the mouse; the
  upgrade ran on a copy of Krondor's database. **To be checked by hand** on Linux (Krondor) and on Windows (Alan): pulling a stick with
  its Vizlet on and plugging it back in; the picker and a device dropped on a node; Move it and Press it; a Signal dropped on a line;
  two alike sticks, on their own ports, one alone, and one on a third port or a hub.
  - Decided (Alan, and Krondor for Linux): "How it is built" in
    [D65](../DECISIONS.md#d65-another-device-a-missing-device-an-unplugged-device). Two lines of "Done when" are changed by it.
  - **A reading for Alan to confirm:** "always 0 or off" is taken for a Signal still to match and for a device not there since the
    start. A device pulled out while its Vizlet is on keeps its last values, as the plan says.
  - **(ours), so Alan can change them:** "No" is remembered until StarVizion closes; other Vizlets ask for themselves; "Yes" moves the
    names and the icon along; a missing device's node that gets the user's device shows In use only; a missing device's
    node goes when its last line is taken over; a node that was the user's own stays.
  - **Tell Alan before he starts this build:** the database gets two tables, and is copied first. An older build does not open it.
    On Linux a Vizlet made with two alike sticks asks once for each, and their names come back with "Yes".
  - "Must keep working", how each was checked: last values stay and go on, by a test; alike sticks and serials, by tests; reading for a match only
    looks at the values StarVizion has already, and opens or sends nothing; no code closes a Vizlet's window for a device.
  - Vizlet windows and how they are drawn are not touched, so the ways to play were **not checked yet**.
  - Changed tests: in `runtime.rs` an input whose device was never seen reads 0 and not its default (1); the bench of
    `graph_editor.rs` and one test there have the stick as one the user knows, since a missing one is not theirs to name;
    `tests/database.rs` has a replaced device in its round trips. No test was removed.
  - Known limits: somebody else's stick of a model the user has, without a serial, cannot be told from the user's own. One Yes or
    No is for one stick; with two on new ports the node asks about the next after No.
  - **Found, not part of this slice:** the orange "Unaligned" warning still shows on the left side of a Synapse node. Alan sends
    Krondor a video.
  - **Alan's ideas for Selected Node:** a device's icon there fits 26b, a small addition; tags to search by fit 26b too, with Ctrl+F, and need
    a decision on what is searched. Everything on a node also in the pane is the rule since slice 4 for each slice that changes a
    node; what is missing today for the kinds already built is best its own small slice after 26b.
  - **For slice 26a:** the orange of the question mark is now `Palette::mark` in `theme.rs`; the mark has a word
    beside it, so it does not depend on the colour.
  - **For slice 26b:** Problems has two lists now, errors and unplugged devices; "Show in graph" on the second goes to the device's node.
  - **For slice 33:** a change of device or match is one edit of the graph; "Yes" changes the device names as well.
  - **For slice 36:** serial numbers are also in `replaced_devices`.

- 2026-12-25, slice 8 built. All tests pass. **To be checked by hand** on Linux (Krondor) and on Windows (Alan): dragging lines up and
  down on a NeuroNode and on the Vizlet node with the window open, dragging one off onto another NeuroNode, ×, a restart,
  and how it looks. Not started on a screen yet.
  - Decided (Krondor, approving the plan): "How it is built" in
    [D74](../DECISIONS.md#d74-a-neuronode-takes-any-number-of-drawings).
  - **(ours), so Alan can change them:** a drag on the node orders and a drag off it pulls the piece off (the mockup only orders); a
    line stays on the list up to 12 points off its node; a new Synapse lands above the topmost Engram; a drawing dropped on a
    filled line joins the list; a NeuroNode already on the Vizlet, dropped on the socket, moves to the front; "DRAWN BY (TOP TO
    BOTTOM)" in Selected Node.
  - **Changed for the user:** a NeuroNode dropped on the Vizlet's socket now lands in front, and landed at the back before.
  - No upgrade of the database: wires were saved in order already. An older build opens such a Vizlet, but draws only the top
    drawing of each NeuroNode.
  - "Must keep working", how each was checked: one drawing, by the tests that were there; the same Engram through two Synapses, by a
    test written first and passed on the old code; the order of the NeuroNodes, by the tests that were there and the one of
    the restart; the name and Visible are the same code. LIVE and STATIC were in the title already; a test has several drawings now.
  - Vizlet windows and how they are drawn are not touched, so the ways to play were not looked at again.
  - Changed tests, all in `graph_view.rs`: a filled NeuroNode now has its socket too (2), and the Vizlet's socket means the front (1).
    In `node_panel.rs` a line for the removed `feeding` went. No test was removed.
  - Known limits: a Synapse that loses its last Engram drops off the NeuroNode, as before, and comes back as a new one, not in its
    old place. A drawing whose node cannot be read from the database goes to the bottom of its list at the next save.
  - **For slice 33:** a drag changes the graph at each line it passes; one Undo should take the whole drag back.
  - **For slice 34:** a Cortex's drawings are lines of the same list, `Graph::drawings`.

- 2026-12-25, slice 5 built. All tests pass, and the upgrade ran on a copy of Krondor's database. **To be checked by hand** on
  Linux (Krondor, with a stick) and on Windows (Alan): the switches on an Engram's node, one and two Signals on a row, the
  picked colour, Filled only, resizing, and how it looks. On Windows also the ways to play; none was tried yet.
  - Decided (Krondor, approving the plan): "How it is built" in
    [D66](../DECISIONS.md#d66-the-in-synapse-switch-and-the-synapse-properties-box) and
    [D72](../DECISIONS.md#d72-one-kind-of-synapse-and-only-its-drawing-comes-out).
  - **Tell Alan before he starts this build:** a Synapse's value outputs are gone, with their wires, and what only they drove
    goes back to the Engram's own value. The database is copied first, as before each upgrade.
  - **(ours), so Alan can change them:** red as the first picked colour; the small switch and its column heading; what is
    switched on in a new Engram; further Signals on lines of their own; different values of several Engrams with commas;
    the same Signal twice on a row is refused; × keeps an input wired under "Other inputs" while another formula reads it;
    the red ƒ; the three messages for text on the socket (the third is for a Text Engram whose Text is switched off).
  - "Must keep working", how each was checked: Variables, by the panel's test and the old formulas in the upgrade test. Invert
    and Fit / Pixels, chains and resizing, by the tests they had. A later Synapse turning the dot red, by a test that was
    written first and passed on the old code too. The switches of saved Vizlets, by an upgrade test from layout 3. LIVE, by
    the graph's rules, whose code is the same.
  - A Synapse resized before keeps its width, which had the Outputs side in it, so its rows are wider now.
  - Bold and Italic have a switch each, on one row. The typewriter's two switches are in the panel only.
  - The default of an unwired input can no longer be changed: the panel's list of inputs is gone. Slice 6 takes those inputs away.
  - StarCalc can still work out an output (`SynapseBuilder::add_output`). The app uses it for the default of an input only.
  - Changed tests: those that drove Width, Height or Fill switch it on first; those that read an output now read a drawing;
    rows are X, Y, Glow, Opacity, Rotation and what is switched on. **Removed,** for things that are gone: Sensory, Motor and
    plain (4 in `graph_rules.rs`); a setting reaching only the shapes that have it, and Fill reaching all (2 in the model, now
    the switches' tests); outputs numbered, typed, switched and deleted (in `synapse_rows.rs`); the Outputs side, its column
    and its buttons, and a value going into another Synapse (5 in `graph_editor.rs`); an output's name on the input it feeds
    (`pin_names.rs`); "+ More" (`graph_editor.rs`); the Text field that showed only with a Text Engram (`node_panel.rs`).
    Replaced: a Signal on a filled row took its place, and is now added.
  - **For slice 6:** the socket is `Socket::Value` in `graph_view.rs`; `add_pin` in `graph_editor.rs` has the messages for text.
    `property_rows` in `synapse_rows.rs` is where the two rows go first.
  - **For slice 7:** a list setting needs its type in `engram_fields`, a switch in `engram_rows.rs`, and a formula in
    `auto_formula`. The picked colour uses the colour button of today.
  - **For slices 9, 15 and 18:** the Synapse's own five are named in `engram_takes`.
  - **For slice 8:** nothing here changes what a NeuroNode takes.

- 2026-12-25, slice 3a built. Started once on Linux with three real sticks on an empty data folder: icons, counts and live
  axes were right. **To be checked by hand** on Linux (Krondor) and on Windows (Alan): dragging an icon onto the graph, bars
  and lamps, a name for a device and a Signal, another icon, unplugging and plugging in, a restart, and no redraws while
  the sticks are still. On Windows also the ways to play.
  - Decided (Krondor, approving the plan): [D64](../DECISIONS.md#d64-a-device-is-one-node), "How it is built".
  - **Tell Alan before he starts this build: the device Signals on Vizlets he has are gone, with their wires.** The rest of
    each Vizlet stays. Drag the device in again and wire it. The database is copied first, as before each upgrade.
  - **(ours), so Alan can change them:** the first group of buttons open on a new node; small bars on a folded AXES line; In use
    only shows no group lines; an unnamed device shows its model, no longer "Device 1"; the Signals found by the search are a
    list and cannot be dragged; which words give which icon; × only on a device's title so far; a device let go on a
    Synapse is refused.
  - The slice said "a name with a device's id in front". D64 is newer and wins: the name, and the id only without one.
  - The YouTube tab is now the YouTube icon under PLUGINS. Its content and its nodes are the same.
  - Changed tests: those that dropped a device's Signal from the panel now drag it from its node, or drop a YouTube field; a
    device without a name now reads back from the database; the upgrade test of slice 4 also expects the Signal's node to
    go. **Removed:** two of `signals_panel.rs` (renaming a row, dragging a row) and the one for a Signal's title in
    `device_names.rs`, all three for things that are gone. Tests on the node, the pane and the names take their place.
  - **For slice 3b:** `devices` has every device seen. A node knows its device's model, counts and names without it, and
    `Devices` already shows those when StarVizion does not know the device. Letting a device go on another device's node makes a
    second node for now.
  - **For slice 5:** a device's Signal is `Port::Signal(kind, number)`, and `node_panel::fed_by_signals` names the rows.
  - **For slice 5, found by Krondor (2026-12-25), who made the same mistake twice:** a YouTube text dropped on "drop a Signal or
    value here" is accepted and nothing shows. It has to go on the Text row, which was hard to find among the other rows, and
    a Synapse without a Text Engram has no Text row at all. The socket stays until slice 6, so slice 5 also adds a message
    (Krondor, 2026-12-25): when text is dropped on the socket and no formula uses it, "Drop it on the Text row to show it", or
    "Add a Text Engram first" when none is plugged in. The text is still accepted, because a formula may read it later. The
    wording is **(ours)**, so Alan can change it.
  - **For slice 13:** `DraggedInput::Source` and `NodeKind::Source` are what is left of single Signals on the graph.

- 2026-12-25, slice 26 built. Checked by hand on Linux (Krondor): folding the panes, the zoom and Fit all, dropping a Signal and
  resizing a Synapse at a small and a large zoom, each Vizlet's zoom after a restart, floating and renaming a tab, and the
  Vizlet Window tab with Capture window. **To be checked** on Windows (Alan): the same.
  - Decided (Alan): [D81](../DECISIONS.md#d81-alans-answers-on-the-05-plan), the answers to all seven open questions. For this slice: no
    Overlay switch, and the wheel stays as it was, with a tooltip on the zoom controls.
  - **(ours), so Alan can change them:** the zoom row and the scroll bars are beside the graph and not over it, so they never cover a
    node; − and + go in steps of 10%; the pane is titled Input sources already, over today's Signals; "Open when StarVizion
    starts" is on the Vizlet Window tab too; the test tab is in the tests only, so nobody sees one in the app.
  - "Must keep working", how each was checked. By tests: tabs side by side, the layout coming back, a layout file from before
    this slice with its tabs, the main window moving to a screen that is there, renaming, closing a tab and not the
    Vizlet, and selecting and dragging a node at 20% and at 150%. By running it on a copy of Krondor's data: the old layout
    opened with its tab, and the bottom bar was as before. Always on top, click-through and locked
    are the same code as before, and work on Linux (checked by hand, Krondor, 2026-12-25).
  - Found by Krondor: the only tab, once floating, could not be docked again. One tab now always stays docked. Found with it:
    egui_dock's `retain_tabs` and `filter_tabs` leave an empty window when a floating tab goes, and drawing that panics. It
    would have hit a saved layout with a floating tab of a Vizlet that is gone and, in this slice's code before it was
    committed, deleting a Vizlet with a floating tab. Tabs are now
    closed one by one (`keep_tabs`); do not use `retain_tabs` or `filter_tabs` on the dock.
    Checked by hand on Linux (Krondor, 2026-12-25): the only tab docks again, a floating tab docks when the last docked one is
    closed, and deleting a Vizlet with a floating tab closes its window.
  - The code of the Vizlets' windows is not changed. **Capture window can be switched on for the first time,** so the ways to play
    need a look with it on. Not checked yet, on Windows: VR, borderless, windowed, a second monitor, and OBS with a colour as
    background. On Linux, switching it closes and opens an always-on-top window again, and it is then no longer over a
    fullscreen game (D52).
  - Fit all stops at 20%, the smallest zoom. A graph wider than about five windows does not fit, and the scroll bars then show.
  - Above 100% the words on the nodes are a little soft, because egui enlarges them.
  - With no tab open the right pane stays as the user left it. It gets its Library tab in slice 28.
  - Changed test: the one that the Selected Node panel keeps its width now opens the pane first. The test bench sets its graph to 100%,
    as egui-snarl did before. None was removed.
  - **For slice 3a:** the left pane's content is drawn in `app.rs` under `LeftPane::InputSources`; the pane has its title and fold arrow
    already, so the "Signals" heading in `signals_panel.rs` can go.
  - **For slices 23 and 25:** an editor's tab is a new kind of `EditorTab`, with its own `LeftPane`. Closing the Vizlet's tab closes it.
    The compiler points at each place that needs it, except `Tabs` in `graph_editor.rs`, which draws only graphs so far. Edit is
    also a double-click on an empty part of the Synapse node (D81).
  - **For slice 26b:** showing a node that is out of view needs a way to move `GraphView` to it. There is none yet.

- 2026-12-24, slice 4 built. Checked on Linux (Krondor): numbers dragged, stepped and typed on a node, the shape, font and
  colour lists, and a restart with a section folded. **To be checked** on Windows (Alan): the same, and the ways to play, since
  every shape now goes through changed drawing code.
  - Decided (Krondor, approving our picks): [D67](../DECISIONS.md#d67-an-engram-is-only-a-shape-and-its-look), "How the look is
    built". **(ours), so Alan can change them:** the Outline switch now and not in slice 7, both sections open at first, the
    shape's name left when WHAT IT DRAWS is folded, and "same as fill".
  - **The database is converted at the first start, and a copy is made first** (D77). An older build then refuses the database;
    to go back, put the copy in its place as `starvizion.db`.
  - "Must keep working", how each was checked: every preset, filled and not, with and without a gradient, plain and turned
    with a shadow, was drawn by the old and the new code and compared: all 288 the same. The ranges are the old ones, and
    a test checks every preset against them. The Text rows and the panel are the same code as the node's rows.
  - Two differences to know: Fill switched off by a Synapse no longer brings the outline; and on a shape that was partly
    see-through, a colour set by a Synapse is now see-through as well, because the alpha is apart from the colour.
  - Changed test: the database's own upgrade test no longer assumes there is one script. None was removed.
  - The node is 360 points wide and tall while open, so it covers its neighbours in graphs laid out before. Fold it or
    move them.
  - Not done, on purpose: the Vizlet node's W, H, X and Y boxes are still typed in only. "For every node from here on" was
    read as new boxes. `number_box.rs` is ready for them. The effects, gradient stops, typewriter and overall opacity are only
    in the panel.
  - On some Linux desktops Alt and a drag moves the window, so there the finer steps work only with the arrows (Krondor's
    side, D79).
  - **For slice 5:** a property's switch goes at the end of its row in `engram_rows.rs`. The new properties (Fill alpha, Outline and
    its colour, thickness and alpha) cannot be driven yet.
  - **For slice 7:** Outline alignment, style and dash spacing go into `Outline` in `render/src/layer.rs`.
  - **For 26:** nothing.

- 2026-12-24, slice 3 built. Checked on Linux (Krondor): a restart with Vizlets on, renaming a device, a Signal and a
  Vizlet that is off, and a second start. **To be checked** on Windows (Alan): the ways to play, and that a Vizlet placed with Desktop+ is in the same place after a restart.
  - Decided (Krondor): D77, "How it is built". The tables are described under [The database](#the-database).
  - **Vizlets, device names and Signal names from before are gone from StarVizion.** The old files stay on the disk. The
    database is `StarVizion/starvizion.db` in `~/.local/share` or `%APPDATA%`.
  - Measured (Linux, release build, 40 nodes in each Vizlet, two Vizlets on): with 500 saved it starts as fast as with 2, about
    1 second to the open database, most of it the window and graphics; memory was 261 MB against 256 to 285 MB. The
    file is 18 MB. While Vizlets were only shown, the files did not change and the database thread never woke.
  - Only the Vizlets that are on or open in the Editor are in memory in full (`app.rs`, `keep_loaded`). Anything that needs
    another Vizlet's graph has to ask for it: `Library::vizlet` returns only loaded ones, `Library::vizlet_names` all.
  - **For slice 4:** a new Engram property is a column in `engrams` or a row in `engram_settings`, by a second script. Before
    the first release, starting the database over is allowed too; tell Alan first.
  - **For slice 3a:** `devices` holds only devices with a name so far; the slice adds every device seen, its model and icon.
  - **For the first slice that changes the layout with a script:** build the copy made before it, the last three kept (D77).

- 2026-12-24, slice 16 built, to be checked in every way to play. The report, with the table to fill in, is
  [glow-blur-trial.md](../glow-blur-trial.md); the program is `trials/effects`, with a README on how to run it.
  - Decided (Krondor, approving the plan): the trial is on this branch as a Cargo project of its own, which the app's build
    and CI leave out, and it is deleted once slices 18 and 19 are built (*since slice 19:* once Alan has measured the cost too). The report stays.
  - Found on Linux (RTX 3090): every effect and blend mode can be drawn see-through, and all pixel checks pass. On
    Windows it works over Elite Dangerous in borderless, click-through included, in VR and in OBS (Alan, 2026-12-24). The costs on Alan's computer, and Linux over a game are still open.
  - For slice 18: the mockup's edge fade makes thin lines and text disappear, so the trial does it another way; a glow is
    cut off at the window's border; the mockup's sizes are twice the trial's. The report has the details.
  - **For slice 3:** two devices can each have a Signal with the same name (Alan, 2026-12-24), so `signal_names.name` is not
    `UNIQUE`. Krondor's answers about the database are needed first; nothing from Alan is.
  - **For slice 3a:** when two such Signals are in one Synapse, the device's name goes in front, `LeftStick_Trigger`, and the
    device's id only when it has no name (Alan, 2026-12-24, D64). Today `pin_names.rs` always uses the id.
  - Ways to play on Windows (Alan, 2026-12-24): over Elite Dangerous in a window, Vizlets stay visible. Exclusive fullscreen
    covers them, as expected, so those users need a second monitor, where they keep moving. That is what section 2.1
    asks for before slice 3.

- 2026-12-24, slice 2 built, to be checked on screen: renaming a Vizlet in all four places, to a free and to a taken name.
  - Decided (Krondor, approving the plan; recorded in `docs/ui-layout.md`): new nodes are numbered within their own Vizlet,
    renaming a node to a name another node has stays allowed, and capitals count. What is saved on Alan's and Krondor's
    computers today is throw-away test data, so no slice has to keep it.
  - **Only Vizlets are refused so far.** `Library` holds the nodes of every Vizlet, and nothing can be saved to the user's
    Library before slice 28. Slice 28 calls `checked_name` with the Library's names of one kind.
  - Changed on purpose: the name in Selected Node is kept on Enter or a click elsewhere, not on every key.
  - "Must keep working", each by a test: two Vizlets can have nodes of the same name; the window's title is the Vizlet's
    name. Signal names were not touched. New Vizlets are still "New Vizlet 1" (`new_vizlet_name` in the app).
  - Tests changed: `a_new_nodes_title_opens_with_its_name_selected_and_enter_keeps_what_was_typed` now expects a number. The
    two tests of `renamed_to` in `library_view.rs` went with it; a test in `library.rs` covers the same.
  - For slice 3: `UNIQUE (section, kind, name)` compares capitals, as the rule does. Items of the section "mine" other than
    Vizlets are nodes and must not fall under it.

- 2026-12-24, slice 1 done (documents only, no code).
  - Recorded: Part 1 as D58 to D80, each with what Alan decided apart from what was chosen for the plan. Every row of
    section 1.9 is marked in the decision or design doc it names. Beyond that list, with Krondor's OK: D9 is amended for the
    database, and D22, D23 and D26 point to what replaces the same rules there.
  - Not marked, because section 1.9 does not name them: D34 and D11 (asked above), and **D40**, whose rule on what a failed
    Synapse output falls back to has no use once slice 5 removes outputs.
  - For slice 2: `crates/model` has no name check per kind yet (Model 6 was never started), and the Vizlet name rule is
    checked in more than one place in the app ([model.md](model.md), note of 2026-12-12).
  - For slice 3: windowed play, and exclusive fullscreen with a second monitor, are to be checked on Windows **before** it
    changes anything (section 2.1).
  - Slice 16, the glow and blur trial, depends on nothing and can run beside 2.

### Stage A. Foundation

#### 1. Put the design in the docs: **done** 2026-12-24

**Today:** the docs describe the old design in several places, and D57 is the last decision.
**Produces:** Part 1 recorded as new decisions from D58 on, with the replaced ones in 1.9 marked as replaced; `ui-layout.md`, `signals-and-synapses.md`, `vizlet-and-node-system.md` and `holoframes-and-persistence.md` brought into line; who decides about Windows and Linux (1.7a) in `docs/build-plan/README.md` and `vr-overlay.md` as well; this plan as a brief in `docs/build-plan`; the older briefs' slices moved or closed as in 2.5. No code.
**Removes or replaces:** Nothing in the app. Old decisions are marked as replaced and not deleted.
**Must keep working:** Every decision that 1.9 does not name stays in force. If Part 1 seems to contradict one that is not in 1.9, ask and do not mark it as replaced.
**Done when:** no doc still tells a reader to build something in 1.9's left column, and each new decision says who made it.
**Depends on:** nothing. Alan agreed to Part 1 on 2026-12-24.

#### 2. Names and ids: **built** 2026-12-24, to be checked on screen

**Today:** planned as Model 6, for separate files.
**Produces:** the parts of Model 6 that do not depend on files: names unique per kind in the Library, with new items numbered ("New Synapse 2"), checked wherever something is named, renamed or saved. The version stamps go to slice 3, and a fresh id for a clash goes to import, slice 36.
**Removes or replaces:** Nothing.
**Must keep working:** A copy inside a Vizlet keeps its name, so two Vizlets can each have an "XY Position" (D45). Vizlets that exist keep their names. Names of Signals follow their own rules (1.4, Device) and are not part of this. The title of a Vizlet's window, which is how a capture program such as Desktop+ or OBS can list it.
**Done when:** a name that is taken is refused within its kind and allowed across kinds, and new items are numbered.
**Depends on:** nothing. It can run beside slice 1.

#### 3. The database: **done** 2026-12-24, to be checked on Windows

**Today:** Synapses, Engrams, NeuroNodes and Vizlets are separate files in one folder, and each device has a file for its names.
**Produces:** what section 1.6a says, up to "After 0.5": the database with its tables (section 1.6b), the version and layout number in it, the three sections (mine, library, template), saving as changes are made, and loading only what is in use. The template section stays empty until slice 29. The code that reads and writes the separate files goes, and so do the `.svdevice` files. What was made before is not carried over. This replaces Model 7. No export, import or backups.
**Before anything is built, question Krondor about the database** (Alan, 2026-12-23), with the list at the end of section 1.6b and anything else that comes up. Write the answers in `docs/DECISIONS.md`, bring section 1.6b in the brief into line with them, and build from that. What Alan decided in 1.6a is not up for change here. If one of those rules gets in the way, write it up for Alan (section 2.2) and wait.
**Removes or replaces:** The separate files for Vizlets, Synapses, Engrams and NeuroNodes, the `.svdevice` files, `shown-vizlets.json` and `pending-deletes.json`. StarVizion stops reading and writing them. **It does not delete them:** the old folder stays on the disk as it is **(ours)**.
**Must keep working:** Everything a user can build and see today, saved in the new way: each window's place, size and switches, the windows that were on coming back, and "Open when StarVizion starts"; the names of devices and Signals; a stick found again when its serial number was not known at first. `ui-layout.json` and `youtube.json` stay as they are, apart from what Krondor decides about the YouTube key. The drawing and the graph editor do not change in this slice. The titles of the windows. The ways to play (2.1).
**Done when:** a Vizlet survives a restart; two Vizlets can each have their own "XY Position", and changing one leaves the other; a deleted Vizlet stays deleted, and none of its parts are left in the database; closing StarVizion by force in the middle of a change leaves a whole Vizlet; a damaged database is reported and not replaced without asking; nothing is read from or written to the database while Vizlets are only being shown; and with 500 Vizlets saved and two of them on, starting up and memory use are measured and written in the hand-off note. **To check on screen:** all the ways to play, before the slice and after it. In VR, a Vizlet placed with Desktop+ is in the same place after a restart.
**Depends on:** 2. It comes early so that the new kinds of node are only ever saved in one way.

A later slice that has to change the layout of the tables also converts the database, after making a copy of it, so that the Vizlets Alan tests with survive. If that is not worth the work, the hand-off note says so before Alan starts the new build **(ours)**.

#### 3a. Device nodes: **built** 2026-12-25, to be checked by hand

**Today:** each Signal is a node of its own, and the left panel has a tab for each device with its Signals.
**Produces:** the Device node in 1.4: its Signals as pull-offs, the axes, the folding groups of eight buttons, live bars and lights, In use only, Device Info at the bottom, names, and the way it is saved. The left pane becomes Input sources with the devices as icons with their names underneath, temporary ones, guessed and changeable, and dropping one on the graph makes its node. The node for a single Signal goes. Plugins stay as they are in the pane until slice 13.
**Removes or replaces:** The node for a single device Signal, and the device tabs in the left panel. **The YouTube tab and the nodes for single YouTube fields stay** until slice 13.
**Must keep working:** Live values, search, renaming a device or a Signal, hats as four buttons, a name with a device's id in front when two clash, formulas following a new name, and a device found again after a replug. Signals still go onto a Synapse's property rows as they do today.
**Done when:** a stick dragged from its icon gives a node with the right number of axes and buttons; moving the stick moves the bars, and pressing a button in a folded group lights that group; one axis drives property rows on three Synapses at once, and ten Signals of one device are in use together; In use only and folding never hide a wire's Signal; a name given to a Signal shows in the formulas that use it and after a restart; an icon changed in Device Info shows in the pane and after a restart; the same device works from two nodes, and taking one off removes its wires and leaves the other's alone; and with the stick still, the app does not redraw.
**Depends on:** 3.

#### 3b. Choosing another device, missing and unplugged devices: **built** 2026-12-25, to be checked by hand

**Today:** not planned before. Start by checking what the app does now with a device it has never seen.
**Produces:** the marked node of a missing device; the device picker and the matching list on every device node, with setting a match by moving an axis or pressing a button, and what is saved for them; and dropping a single Signal on one line of a marked node. All of it as in 1.4. Also what 1.4 says about a device that is unplugged, which takes the place of Render 5b.
**Removes or replaces:** Render 5b's plan to close the windows, which was never built.
**Must keep working:** Today a device that is unplugged leaves its last values in place (Render 5a). That is what Alan wants, so check it and keep it. One alike stick must never quietly take the place of another. Reading the devices for a match changes nothing for the Vizlets that are on, and nothing is sent to a game. The window of a Vizlet stays open when a stick is unplugged, so Desktop+ and OBS do not lose it.
**Done when:** a Vizlet made with another device opens with that node marked and still draws; picking a device on it, and dropping one on it, both open the list with the same numbers filled in, and what that device lacks says "to match"; changing a line moves all wires of that Signal and the names in the formulas, and nothing else; picking a Signal that another line has makes the two trade places; moving an axis or pressing a button sets a line, an axis is refused for a button's line, and a stick that only trembles sets nothing; the list opens again after a restart with the old names in it; after two changes, picking the first device puts every wire back; ~~another node of the old device stays as it was~~ (Alan, 2026-12-25: it changes too); it works in the same way for a device the user owns; a single axis dropped on one line takes over that one, and a button is refused there with a short message; ~~a known device that is only unplugged is not marked~~ (Alan, 2026-12-25: it says "? unplugged"); and pulling a stick's cable while its Vizlet is on freezes the drawing, leaves the window open and puts one line in Problems, and plugging it back in makes the drawing carry on by itself.
**Depends on:** 3a, 5.

#### 4. Properties on the Engram node: **done** 2026-12-24

**Today:** the node shows a title and a piece. Everything is edited in the Selected Node panel.
**Produces:** the folding sections WHAT IT DRAWS and LOOK on the node, and Visible under the title. Number boxes that can be typed in, dragged and stepped, for every node from here on. Fill alpha, Outline alpha and Outline colour are new. The two anchors, overall opacity, shadow, gradient and typewriter stay where they are until slices 9, 11, 15 and 17.
The Selected Node panel shows the same values, here and in every later slice that changes a node.
**Removes or replaces:** Nothing on the Engram is removed. The one Colour of today becomes the Fill colour, and is also the Outline colour until the user picks another **(ours)**.
**Must keep working:** Every shape looks the same as before the slice. All settings keep their ranges. The font list, bold, italic, Wrap Width, alignment and Lines grow on a Text. The Selected Node panel can still change everything it can now.
**Done when:** every shape can be set up on its node without the panel, a change in one shows in the other, and sections fold and remember it.
**Depends on:** 3.

#### 5. In Synapse switches and Synapse properties: **built** 2026-12-25, to be checked by hand

**Today:** the "Engram properties" box has fixed property rows and "+ More".
**Produces:** a switch per Engram property; the renamed box, whose property rows are what is switched on; an unwired property row showing the value from its node; "Filled only", a button on the box that shows only the property rows with a Signal or a formula. What each kind of Signal does on each kind of property row, and which Engrams a property row changes, is in 1.4. The Synapse's own X, Y and Rotation property rows stay until slice 9, Opacity until slice 15 and Glow until slice 18. Property rows for settings picked from a list come in slice 7. The Outputs side goes, and the title says SYNAPSE for every Synapse. The panel's lists of input pins and Object pins go. Locals are called Variables everywhere the user sees the word. A property row can take several Signals, each with its own ×.
**Removes or replaces:** The fixed property rows and "+ More"; the Synapse's own Colour and Text property rows, which now come from the Engram's switches; the Outputs side with every value output (number, text, colour, on/off and any other the code has), their pull-off pieces and the wires from them, and with it Synapses that only hold constants. The drawing's own pull-off piece stays. Also removed: the words MOTOR and SENSORY in the title; the lists of input pins and Object pins in the panel; the word Locals on screen. The Synapse's own X, Y, Rotation, Glow and Opacity property rows **stay** for now, as does "drop a Signal or value here" (until slice 6).
**Must keep working:** The Variables (Locals in the app today), in the panel: only their name on screen changes. Invert and Fit / Pixels on X and Y. A drawing going from one Synapse into another, and the next one still changing the Engrams in it. Resizing the node. On a Vizlet made after slice 3, a property whose property row was in use gets its switch turned on by itself, so the drawing does not change **(ours)**. What makes a NeuroNode LIVE is still worked out the same way.
**Done when:** switching a property on adds its property row at once, switching it off removes the property row and the Engram's own value applies, a Signal on a number property row drives the drawing, a needle follows a stick from two Signals on its Rotation property row, a property row with one Signal looks as it does today, a dot moved by one Synapse is turned red by a button on the Fill colour property row of a second one, and with that property row empty it keeps the colour it came with; and a Signal on a colour property row goes between the Engram's colour and one picked beside it (the mockup refuses this, and the plan wins); a Synapse has one pull-off piece, its drawing, and no way to send a value to another Synapse; the word Locals is nowhere on screen, and Variables made before the change still work; with two Engrams and a property switched on in one of them, the other does not change.
**Depends on:** 4.

#### 6. Vizlet Width and Height in every Synapse: **built** 2026-12-25, to be checked by hand

**Today:** the Vizlet node has two pull-off pieces for them, and Synapses have a socket for loose Signals and values.
**Produces:** the two property rows first in every Synapse; the names `VizletWidth` and `VizletHeight` readable in an Engram's number boxes and in a Synapse's formulas (a shape's own formula follows in slice 22); the Vizlet node's two pieces and the D54 socket removed.
**Removes or replaces:** The two pull-off pieces on the Vizlet node, and the socket "drop a Signal or value here" with its list of other inputs.
**Must keep working:** The boxes for X, Y, width and height and the switches on the Vizlet node. A drawing still follows a resize while the window is being resized. Reading the size does not make a NeuroNode LIVE. What went through the socket before, such as a chat line and its author in one formula, now works by dropping both on the Text property row.
**Done when:** an Engram set to the Vizlet's width follows the window as it is resized, with and without a Synapse, and a property row that compares the two switches as the window goes from tall to wide.
**Depends on:** 5. Its property rows take several Signals, which is the way in once the socket is gone.

#### 7. The new outline, and settings picked from a list: split into 7a, 7b and 7c

*Split by Krondor, 2026-12-26, as too big for one session. Its "Removes or replaces" and "Must keep working" hold for all three
parts. "Depends on 7" elsewhere in this brief means all three.*

**Today:** an outline with a thickness only. StarCalc cannot name the options of a list.
**Produces:** outline alignment, style and spacing. Takes over the outline part of Render 13f. An In Synapse switch on every setting picked from a list, except Shape, and option names in StarCalc. The colour picker Alan decided on earlier (D29, D48): saved swatches first, then any colour, with Add to palette. It is used wherever a colour is picked. That it comes in this slice is **(ours)**. Until then the colour button of today stays.
**Removes or replaces:** Nothing. The outline of today becomes Centre, Solid.
**Must keep working:** Thickness, and how an outline looks now with nothing changed. The Line's and the Path's own Dashed settings stay as they are, since merging the line shapes is for after 0.5. When a Line or a Path has both, its own Dashed setting is used **(ours)**.
**Depends on:** 5.

#### 7a. The new outline: **built** 2026-12-26, to be checked by hand

**Today:** the outline has a switch, a thickness, a colour and an alpha (slice 4), and is a whole line on the edge. An ellipse's is
drawn wholly outside its edge, as egui strokes one.
**Produces:** Outline alignment (Inside, Centre, Outside), style (Solid, Dashed, Dotted) and Dash spacing, saved, drawn, and on the
Engram's node and in Selected Node. Dash spacing has its In Synapse switch.
**Done when:** each alignment and style looks right on a circle and a star; on a line nothing changes (D67); an outline with nothing
changed looks as before.

#### 7b. Settings picked from a list, in a Synapse: **built** 2026-12-26, to be checked by hand

**Produces:** an In Synapse switch on Outline alignment, Outline style, End caps, Lines align and Lines grow; option names in StarCalc,
written without quotation marks; on a list row, a button gets the two pickers Off = and On =, and an axis is refused; what a Synapse
sets is drawn.
**Done when:** a button turns a solid outline dashed, with the two pickers and with a formula; and a mistyped option name gives a
message that lists the real ones.
**Approved with the plan of 7** (Krondor, 2026-12-26; all **(ours)**, Alan can change them): the Font gets no switch, as font names
have spaces and depend on the computer; `LinesGrow` (Up, Both, Down) is our name, the mockup has none; a Signal or a Variable called
`Solid` comes before the option of that name; an option name is known only in a list row's formula, not in a Variable; the two pickers
are kept in the row's formula, as the picked colour is.

#### 7c. The colour picker: **built** 2026-12-26, to be checked by hand

**Produces:** the dialog of D29: the saved colours first, then a wheel with a brightness bar and RGB, HSL and hex fields, Add to
palette, OK and Cancel, in place of every colour button: fill, outline, a gradient's stops, the colour picked on a Synapse's colour
row, and a capture window's background.
**Done when:** a colour saved to the palette is there after a restart.
**Approved with the plan of 7** (Krondor, 2026-12-26; all **(ours)**): the palette is kept in `settings.json`, beside the theme, not in
the database; a gradient's stops keep their alpha in the picker until slice 17; egui has no colour wheel, so it is drawn by our own
code.

#### 8. A NeuroNode's list of drawings: **built** 2026-12-25, to be checked by hand

**Today:** exactly one drawing.
**Produces:** any number of Synapses and Engrams in one NeuroNode, in one list with a socket for the next one; dragging a connection up or down to change what is in front; new ones landing as in 1.4; the same dragging for the NeuroNodes on the Vizlet node; LIVE or STATIC shown.
**Removes or replaces:** The rule that a NeuroNode takes one drawing, and that a new one takes the place of the old.
**Must keep working:** A NeuroNode with one drawing looks as before. Its name and its Visible switch. The order of the NeuroNodes on the Vizlet. The same Engram can be drawn twice, through two Synapses.
**Done when:** three Engrams and two Synapses draw in one layer in the order of the list, dragging any of them changes the picture at once, an Engram can be put above a Synapse, the order survives a restart, and unplugging one leaves the rest.
**Depends on:** 4.

### Stage B. New nodes

#### 9. Kinesis with Transform: **built** 2026-12-25, to be checked by hand

**Today:** Position and Rotation are the Synapse's own property rows. There is no scale. The Engram has two anchors.
**Produces:** the Kinesis node with its piece, plugging into a Synapse only, one per Synapse, with no socket for an Engram; Position, Rotation, Scale and one Pivot (9 dots and typed numbers, may lie outside the box) with switches; the Engram's two anchors gone; the Synapse's own X, Y and Rotation property rows gone. The Fit / Pixels button on the Kinesis and on the Synapse's property rows, always in step, with a percentage in the number box while in Fit. The names `kinesis.PositionX` and so on in formulas. Invert stays on the position property rows. The stop at the Vizlet's edge now applies to the new pivot.
**Removes or replaces:** The Synapse's own X, Y and Rotation property rows, the Engram's size anchor and rotation pivot, and the names `engram.X`, `engram.Y` and `engram.Rotation`. The Bar grows from its centre unless a Kinesis sets the pivot (1.9).
**Must keep working:** How Fit and Pixels work out a place, the stop at the edge, and Invert. A Text keeps its box (D57): its words wrap at Wrap Width or at the window and never run off it. An Engram with no Kinesis sits in the centre. The ways to play (2.1).
**Done when:** dropping a second Kinesis asks whether to reset the first, and No changes nothing, and the second one is gone from the graph; pressing Fit / Pixels on the Kinesis changes it on the Synapse, and the other way round, and the drawing does not move; 100% in Fit is the edge in a window of any size; a stick alone on Position X goes edge to edge in Fit, half as far with `/ 2`, and 1 pixel each way in Pixels; a dot follows a stick, and is half visible when the stick pushes it to the edge; an Engram sits off-centre through a Synapse with a Kinesis and no Signal; two Engrams on one Synapse each turn around their own pivot; the same two turn as one picture through a second Synapse, and **Alan has tried that and said whether it is too clumsy**; a bar fills from its left end; a needle turns around a point outside itself; Scale grows a drawing around its pivot; and dropping an Engram on a Kinesis, or a Kinesis on a NeuroNode, is refused with a message.
**Depends on:** 5.

#### 9a. Resizing every node: **built** 2026-12-26, to be checked by hand

*Alan, 2026-12-25 ([D82](../DECISIONS.md#d82-every-node-on-the-graph-can-be-resized)).*

**Today:** only a Synapse can be resized (`graph_editor/node_resize.rs`). The Engram, Device and Kinesis nodes have a fixed width of 360, 290 and 280 points. The `nodes` table has a width and height for every node in it, but the Vizlet node is not in that table: its place is `node_x` and `node_y` in `vizlets`, and it has no size.
**Produces:** edges and corners that drag, with the resize cursor, on the Engram, NeuroNode, Vizlet, Device and Kinesis nodes, and on the plugin field nodes until slice 13 removes them; rows that follow the node's width; a narrower Engram node to start with, about 280 points **(ours)**; each size saved with the Vizlet, for which the Vizlet node needs two new columns and so an upgrade script. Built so that a new kind of node gets it without code of its own, as far as that goes.
**Removes or replaces:** The fixed widths, and the test `only_synapses_have_resize_grips`.
**Must keep working:** Resizing a Synapse, and the sizes already saved. Moving a node by its title. Wires, pieces and sockets stay at the node's edge and can still be grabbed. Dragging the lines of a NeuroNode and of the Vizlet node. Folding a section. The number boxes on every node. The W and H boxes on the Vizlet node still set the window's size.
**Done when:** each kind of node is made wider, narrower and taller by its edges and has the same size after a restart; one drag is one step of Undo; no node gets so small that something on it is cut off or out of reach; a new Engram's node is narrower than before with every shape's rows readable, a formula in a number box included; and resizing a node, the Vizlet node included, changes neither the drawing nor the Vizlet's window.
**Depends on:** 9, 33.

#### 10. Text box and Text canvas: **built** 2026-12-25, to be checked by hand

**Today:** one Text shape.
**Produces:** the two shapes as in 1.4, with the same setting names on screen and in formulas.
**Removes or replaces:** The one Text shape. A Text that exists becomes a Text box **(ours)**.
**Must keep working:** Both shapes keep all of today's Text: installed fonts with the bundled one when a font is missing, bold, italic, Font Size, Wrap Width, alignment, Lines grow, and several lines (D55 to D57). Numbers in text through `format()`. The ways to play (2.1).
**Done when:** a Text box shows its words straight into a NeuroNode, a new canvas is blank with an empty formula, and typed words never reach a canvas.
**Depends on:** 5.

#### 11. Kinesis effects, first set: **built** 2026-12-26, to be checked by hand

**Today:** Typewriter is a setting on the Text Engram.
**Produces:** the way effects run and combine; the effects' lines on the node as in 1.4, with the value always showing and the In Synapse switch turning the effect on; Typewriter moved to Kinesis; Fade in; Wave.
**Removes or replaces:** Typewriter and its speed on the Text Engram.
**Must keep working:** The Typewriter's rules (D55, D56): letters that are not there yet keep their place, so the words never jump, and with a chat history only the new line is typed. The ways to play (2.1).
**Done when:** the node is the same length with effects on and off, a value is grey until its switch is on, a Wave whose height is 0 does not move or redraw, a button starts and stops it through a formula, all three run together on one text, they replay when the words change, and nothing keeps redrawing once they finish, apart from Wave. **To check on screen, in all the ways to play:** a Wave and a Fade in run smoothly while the game has focus.
**Depends on:** 9, 10.

#### 12. Kinesis effects, second set: **built** 2026-12-27, to be checked by hand

**Produces:** Slide in, Leave the same way, Shake, Scroll long lines.
**Removes or replaces:** Nothing.
**Must keep working:** The effects from slice 11, alone and combined. Text does not wrap again while it slides past the edge **(ours)**. A Vizlet's window still closes at once when it is switched off. The ways to play (2.1).
**Done when:** each works alone and with the others, on a shape and on text; a drawing leaves when Visible goes off or its plugin item ends, and stays up until it has finished leaving; and Slide in starts outside the window.
**Depends on:** 11, 13. The list of effects is as in 1.4.

#### 13. Plugin node, with YouTube describing itself: split into 13a and 13b

*Split by Krondor, 2026-12-26, as too big for one session. Its "Must keep working" holds for both halves. "Depends on 13"
elsewhere in this brief means both.* **Removes or replaces** and **Must keep working** are as planned:

**Removes or replaces:** The nodes for single YouTube fields, the YouTube tab in the left pane, and the list of fields inside StarVizion.
**Must keep working:** The connection, its messages and reconnecting; all of today's fields under the same names in formulas; the seconds of a Showing and the lines of a history, set on the node; the Try buttons and typing your own; the key, which is never logged. The public plugin interface is only added to, never changed in a way that breaks a plugin (`CLAUDE.md`).

*Alan, 2026-12-26 (D83):* the names in formulas get YouTube's name in front, `YouTubeChatAuthor`, in place of "under the same
names".

**Vizlets made before are not converted** (Krondor, 2026-12-26): the upgrade drops the YouTube field nodes and their wires,
because every Vizlet so far is test data, which Alan knows. The hand-off note says so, for Alan to know before he starts the build.

#### 13a. Plugin node: the description, the node and the socket: **built** 2026-12-26, to be checked by hand

*Alan answered [Questions-for-Alan-13.md](../decisions/Questions-for-Alan-13.md) on 2026-12-26 (D83). Krondor moved what the
description says about a connection to 13b.*

**Today:** each YouTube field is its own node (`NodeKind::Source`), from a list inside StarVizion (`crates/model/src/source.rs`). It feeds a Synapse input on a property row, whose formula StarVizion makes. *Both went in 13a.*
**Produces:** the description a plugin fills in, in `starvizion-provider-api` (items, groups, types, how to use them, how each behaves over time, the number set on the node, and whether it can be used more than once); YouTube filling it in; the Plugin node built from it, resizable like every node (D82); the Synapse's socket for plugins, with a notch and × for each; the switched-on items readable in that Synapse's formulas; the icon under Plugins in Input sources dragged onto the graph to make the node; the database's tables for it.
**Removes or replaces:** `NodeKind::Source`, `SourceSignal` and `DATA_SOURCES`, the `source_fields` table, and the field rows under the YouTube icon that are dragged one by one.
**Done when:** a made-up test plugin with different items gets a correct node with no change to StarVizion's own code, and two YouTube nodes work in one graph.
**Depends on:** 3a, 5, and Alan's answers.

#### 13b. Plugin node: the connection, the Library and Selected Node: **built** 2026-12-26, to be checked by hand

**Produces:** what the description says about a streaming plugin's connection (moved here from 13a by Krondor, 2026-12-26), and the connection under its icon built from it (its boxes, Connect, the status, the Try buttons and Type your own) in place of the YouTube code of today; a Library card for each plugin, whose use adds its node (a `Part` of its own, and its word in `database/words.rs`); the Plugin node's rows in Selected Node.
**Done when:** YouTube can be connected and tried from its icon with no node on the graph, and the test plugin's connection is built from its description.
**Depends on:** 13a.

#### 14. Plugin items in the Synapse: **built** 2026-12-26, to be checked by hand

**Produces:** the switched-on items as buttons at the Canvas property row, dragged or double-clicked into the formula, with the live result under it.
**Removes or replaces:** Nothing.
**Must keep working:** Typing a formula by hand on the Canvas property row, `format()`, and joining texts with `+`.
**Done when:** "author: message" can be built without typing a name, and shows a live chat line in the Vizlet.
**Depends on:** 10, 13.

#### 15. Glia with opacity and drop shadow: split into 15a and 15b

*Split by Krondor, 2026-12-26, as too big for one session: Glia is a new kind of node, and the drop shadow brings the first
colour of a node that a Synapse drives. "Depends on 15" elsewhere in this brief means both. Krondor approved these picks
(ours, for Alan to change): a new Glia has nothing switched on until Glow is built (slice 18); Shadow blur, Blend mode and Edge
fade wait for slices 18 and 19; a shadow starts at 2, 2, black, alpha 0.6, as today (D55); the Glia socket is always there, as
the Kinesis's; in a chain of Synapses opacity multiplies and the nearest Glia's shadow wins; nothing is converted.*

**Today:** opacity and shadow are on the Engram, and the Synapse has its own Opacity property row.
**Produces:** the Glia node with its piece, plugging into a Synapse only, and folding groups; resizing it like every node (D82); overall opacity; drop shadow. Both leave the Engram and the Synapse.
**Removes or replaces:** Opacity and drop shadow on the Engram, and the Synapse's own Opacity property row with the name `engram.Opacity`. Glow, edge fade and gradient on the Engram stay until slices 17 and 18.
**Must keep working:** How a shadow and opacity look now. Fill alpha and Outline alpha stay on the Engram. A Vizlet with a see-through background stays see-through. The ways to play (2.1).
**Done when:** turning on the shadow's main switch shows it with no Signal on the property row; its other values come from the Glia; a number typed on the property row also changes on the Glia; dropping a second Glia asks whether to reset the first, and the second one is gone from the graph; one Glia gives two Engrams on a Synapse the same shadow, and a Signal can drive the opacity. **To check on screen, in all the ways to play:** a drop shadow and a half see-through drawing look right, without a box or an edge around them.
**Depends on:** 5, 9, whose question about a second one it uses too.

#### 15a. Glia with opacity: **built** 2026-12-26, to be checked by hand

**Produces:** the Glia node with its piece (a diamond), "+ Glia", the socket "drop a Glia here" with a notch and ×, its
group OPACITY AND BLENDING with Opacity only, resizing (D82), the question about a second one, Selected Node, a Library card
and Save to Library, Undo, its tables in the database, and `glia.Opacity` in formulas.
**Removes or replaces:** Opacity on the Engram, and the Synapse's own Opacity property row with the name `engram.Opacity`.
**Done when:** switching Opacity on makes a drawing see-through with no Signal on the property row; a number typed on the
property row also changes on the Glia; dropping a second Glia asks whether to reset the first, and the second one is gone from
the graph; one Glia makes two Engrams on a Synapse see-through alike; a Signal can drive the opacity.

#### 15b. Glia's drop shadow: **built** 2026-12-26, to be checked by hand

**Produces:** the DROP SHADOW group: Alpha, its main value, and Offset X, Offset Y and Colour, grey until Alpha is on;
Shadow colour as a colour property row a Signal drives, as the Engram's colours are; `glia.ShadowAlpha` and the others.
**Removes or replaces:** The drop shadow on the Engram.
**Done when:** turning on the shadow's main switch shows it with no Signal on the property row; its other values come from the
Glia; one Glia gives two Engrams on a Synapse the same shadow. **To check on screen, in all the ways to play:** a drop shadow and
a half see-through drawing look right, without a box or an edge around them.
**Depends on:** 15a.

#### 16. Trial: can we draw glow, blur and blending: **built** 2026-12-24, to be checked by Alan and Krondor

**Today:** none of these has ever been drawn.
**Produces:** a throwaway trial and a short report: glow, blur and the blend modes in a see-through Vizlet window on Windows and Linux, and in every way to play from section 2.1, with what each costs. What cannot be done well on Windows is brought to Alan, and on Linux to Krondor.
**Removes or replaces:** Nothing. No part of the trial goes into the app.
**Must keep working:** The app is not touched.
**Done when:** Alan has seen the trial on the desktop **and in the headset**, with Elite Dangerous running, and has seen the report. The effects have to be see-through in every way to play, OBS included, with no box around them, and must not make the game stutter. Slices 18 and 19 use only what passed in all of them. If something works in one and not in another, that goes to Alan. What works on Linux, and what to do there if it does not, Krondor decides.
**Depends on:** nothing. It is thrown away afterwards, so it can start early.

#### 17. Gradient on Glia: split into 17a, 17b and 17c

*Split 2026-12-27, after Alan's answers ([D88](../DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse),
[Gradient-Answers-2026-12-27.md](../decisions/Gradient-Answers-2026-12-27.md)): a rule for every node, which changes what slices 11, 12,
15a and 15b built, and a gradient that goes into the Synapse whole. "Depends on 17" elsewhere means all three.*

#### 17a. A node's settings always apply: **built** 2026-12-27, to be checked by hand

**Before:** an effect of a Glia or a Kinesis works only with its In Synapse switch on. A number changed on a Synapse's row changes the node. In a chain the shadow nearest the Engram counts.
**Produces:** the rule of D88 for what is built: Opacity, Drop shadow, Typewriter, Fade in, Slide in, Wave, Shake and Scroll long work by their value; a new Glia and a new Kinesis start with no effect; Leave same way as a plain on/off setting; a number, colour or side changed on a row kept in that Synapse; in a chain, the shadow of the Glia and the effects of the Kinesis nearest the NeuroNode, where a setting that is In Synapse counts also at 0; second values never grey, their switches free; every group of a new Glia folded.
**Removes or replaces:** The switch that turns an effect on, second values that wait for it, and one value in two places.
**Must keep working:** How each effect looks and plays. Engrams, and a Kinesis's position, rotation, scale and pivot, which follow the rule already and add up along a chain as today. Fit / Pixels, one setting for the Kinesis and its rows, which also converts a plain number on a row. Signals and formulas on rows. Nothing redraws while nothing moves. The ways to play (2.1).
**Done when:** a shadow or a Wave set on its node shows as soon as the node is plugged in, with no switch on; a new Glia and a new Kinesis change nothing; a number changed on a row leaves the node's own and another Synapse's alone; in a chain the later Synapse's shadow shows, and the earlier one's if the later has none, but not when the later's is In Synapse and driven to 0; the same for a Wave.
**Depends on:** 11, 12, 15.

#### 17b. Gradient on the Glia: **built** 2026-12-27, to be checked by hand

**Today:** on the Engram, five stops at most, and no screen can make one.
**Produces:** the GRADIENT group with its bar as in 1.4, linear and radial, any number of stops, angle and amount, drawn on shapes, lines and words; the Engram's gradient removed.
**Removes or replaces:** The gradient on the Engram, and the rule about reading `engram.Colour` from an Engram with a gradient (D41), which has no use after this.
**Must keep working:** A gradient from left to right looks as it does today. An Engram's one colour. The ways to play (2.1).
**Done when:** stops can be added, moved, removed and coloured on the bar, and the gradient shows on a shape, a line, an outline that is "same as fill" and words, with nothing switched on.
**Depends on:** 17a.

#### 17c. The gradient in the Synapse: **built** 2026-12-27, to be checked by hand

**Produces:** one In Synapse switch for the whole gradient; on, its bar on the Synapse, folded into one group, starting as the Glia's; each stop's colour and place, the type, the angle and the amount changed there by hand, with a Signal or with a formula; a name for each stop in formulas that stays when another is added or removed.
**Must keep working:** The gradient of 17b with the switch off. What is not changed in the Synapse follows the Glia. The Multiplier box and the other rows.
**Done when:** an axis moves one stop back and forth while the rest stays put, also past another stop, and an axis can drive the amount.
**Depends on:** 17b.

#### 17d. A gradient over the whole Vizlet: **built** 2026-12-29, to be checked by hand

*Asked for by Alan, 2026-12-29 ([D103](../DECISIONS.md#d103-a-gradient-can-lie-over-the-whole-vizlet)). Its place, in round 13a after 41, is **(ours)**: it needs nothing that is not built.*

**Today:** the gradient is stretched over the shape, so its colours move when the shape grows. Formulas can work them out again ([Questions-for-Alan-42.md](../decisions/Questions-for-Alan-42.md)), which nobody would find.
**Produces:** "Stretch over" in the Glia's GRADIENT, on the node and in Selected Node, with the buttons Shape and Vizlet; its row `GradientOver` in the Synapse when the gradient is In Synapse, and its name in the Multiplier box; a column in the database, Shape on every Glia there is.
**Removes or replaces:** Nothing.
**Must keep working:** A gradient over the shape, as in 17b and 17c: it turns with its shape, and a letter keeps its colour as it moves. The effects of 18. A gradient that follows nothing costs an idle Vizlet nothing.
**Done when:** Alan's bar, a Rectangle whose Height and Position Y follow a stick, uncovers a red, yellow, green, yellow, red gradient that stays where it is, with the In Synapse switch on and off; the same for a shape that moves, turns and scales, for copies, for words, and for an outline that is "same as fill"; it follows the window's size; the preview in the Synapse's editor and the cards show it as the Vizlet does.
**For the plan of this slice:** `Laid::over` in `crates/render/src/gradient.rs` takes the box the gradient lies over. `layer.rs` colours the mesh before it applies the `Transform`, which is why the gradient turns with the shape; here the colour has to come from where each corner ends up. A driven Type is in `glia_gradient` in `synapse_step.rs`.
**Depends on:** 17c. After 19 if both are open, as both change the Glia.

#### 18a. Glow: **built** 2026-12-27, to be checked by hand

*Built to the rule of [D88](../DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse): it works by its value, 0 is off.
Slice 18 was split in three with Krondor, 2026-12-27.*

**Produces:** the drawing step in the Vizlet windows, built the way slice 16 found best, and Glow on the Glia: Amount, Colour and Size. Colour is
"as Engram", as drawn, until one is picked, with a button to go back.
**Removes or replaces:** The Synapse's own Glow property row and the name `engram.Glow`. Glow, edge fade, edge line and edge colour on the Engram, which could be set but were never drawn. Edge line and edge colour do not come back.
**Must keep working:** Shapes without a Glia look the same and cost the same to draw as before. The ways to play (2.1).
**Done when:** a glow looks right on a shape, a line and text, one with no colour of its own takes the Engram's colour, and a Signal can drive it. **To check on screen, in all the ways to play:** a glow without a box or an edge around it.
**Depends on:** 15, 16.

#### 18b. Inner glow, blur, edge fade and shadow blur: **built** 2026-12-27, to be checked by hand

*To the same rule: each works by its value, 0 is off.*

**Produces:** those four on Glia, drawn by `gpu_effects.rs`, with a database script of their own. Edge fade as the trial does it, not as the mockup: there thin lines and text disappear.
**Removes or replaces:** Nothing.
**Must keep working:** Glow, alone and with each of these. Drawings without effects look and cost the same. The ways to play (2.1).
**Done when:** each looks right on a shape, a line and text, and a Signal can drive it. **To check on screen, in all the ways to play:** a blur and a faded edge look right, without a box or an edge around them.
**Depends on:** 18a.

#### 18c. The effects in the preview and on Library cards: **built** 2026-12-28, to be checked by hand

**Produces:** what 18a, 18b and 18e draw, also in the Synapse editor's preview and on Library cards. The main window is wgpu on Linux and OpenGL on Windows ([D32](../DECISIONS.md#d32-opengl-on-windows-one-window-per-vizlet)), so `gpu_effects.rs` cannot simply be used there.
**Removes or replaces:** The preview's note that the glow shows in the Vizlet's window.
**Must keep working:** The main window's speed. The Vizlet windows.
**Done when:** a glow in the preview and on a card looks as it does in the window.
**Depends on:** 18a, 18b, 18d, 18e.

#### 18d. The glows as a percentage, their names and the order on the Glia: **built** 2026-12-27, to be checked by hand

*Alan, 2026-12-27 ([D89](../DECISIONS.md#d89-outer-glow-and-inner-glow-one-side-each-0-to-100-and-the-order-of-the-glia)). Alan's points 2 and 4; point 3 is slice 18e, a session of its own **(ours)**.*

**Today:** Glow and Inner glow go to 400%. The groups are GLOW, OPACITY AND BLENDING with Edge fade, INNER GLOW, DROP SHADOW, BLUR, GRADIENT.
**Produces:** both Amounts from 0 to 100%, 100% as strong as 400% is now; Glow called Outer glow on the Glia, on a Synapse's rows and in formulas (`glia.OuterGlow`, `glia.OuterGlowColour`, `glia.OuterGlowSize`); Size 8 for the inner glow of a new Glia; the groups in Alan's order: Opacity (with Blend mode from slice 19), Outer glow, Inner glow, Drop shadow, Blur, Gradient, then Edge fade. The rows on a Synapse, Selected Node, the Synapse editor and the StarCalc pieces have the same order, from one list, so a new effect is added in one place.
**Removes or replaces:** Amounts above 100%, the names `glia.Glow…`, and Edge fade beside Opacity.
**Must keep working:** The other effects look the same. The chain, "as Engram", the In Synapse switches, Signals on the rows, copies with a glow of their own, Undo. Older Vizlets open: their glows are not converted, but a value above 1 stays at 100%, and a formula with an old name is an error in Problems.
**Done when:** a glow at 62.5% looks as 250% did; 1 from a Signal is 100% and 2 is too; the rows and the formulas have the new names; the order is the same everywhere.
**For the plan of this slice:** the two glows are not equally strong at the same Amount today: at a shape's edge the inner one is twice the outer one. Alan wants both "as strong as 400% is now" and "the two to act the same". Keep the first here, and settle the second in 18e, where the inner glow is drawn anew.
**Depends on:** 18a, 18b.

#### 18e. Outer glow outside, inner glow inside: **built** 2026-12-28, to be checked by hand

*Alan, 2026-12-27 ([D89](../DECISIONS.md#d89-outer-glow-and-inner-glow-one-side-each-0-to-100-and-the-order-of-the-glia)), point 3, and 2026-12-28 ([D92](../DECISIONS.md#d92-every-engram-has-its-own-glows-and-words-have-both)).*

**Today:** both are worked out from the pixels drawn. So with only an outline, Glow lights both sides of it, and Inner glow only colours it. Engrams of one Synapse that lie on each other share one glow.
**Produces:** the outer glow only outside the shape and the inner glow only inside it, with a fill or with only an outline, as D89 says for the outline, a see-through fill, a Line and an open Path. Words have both, each letter as a filled shape, and the hole in an "O" is outside. Every Engram has its own two glows, also when Engrams of one Synapse overlap, each drawn with its glows before the next one in front (D92).
**Removes or replaces:** Glow on the inside of an outline. The outline taking the inner glow's colour. An inner glow on Lines and open Paths. One glow shared by the Engrams of a Synapse (D70).
**Must keep working:** A filled shape with only the outer glow looks as it does now. Edge fade, Blur, the shadow and the gradient with each glow. Fade in and Opacity. The order of the layers. Copies. What it costs, or say what it costs now. The ways to play (2.1).
**Done when:** with only an outline, each glow by itself lights its own side, both together light both, and the outline keeps its colour; a fill at 35% shows no outer glow inside, and its inner glow is as strong as on a solid one; with fill and outline off there is no glow; each letter of a word has light inwards from its edge, and the hole in an "O" has the outer glow; of two overlapping Engrams in one Synapse each has both glows, and the one in front covers the glow of the one behind. **To check on screen, in all the ways to play:** against Alan's screenshots, on a shape, a line and words.
**Alan's screenshots** are in `docs/decisions/glow-screenshots-2026-12-27/`: an orange rounded rectangle of 200 × 200 with an outline of 5 on its edge. Glow is yellow, Size 10; Inner glow is blue, Size 25; each at 400% by itself, so 100% on the new scale.

| Screenshot | Today | After this slice |
|---|---|---|
| 1. Fill and outline, Glow | Light outside only | The same |
| 2. Fill, Glow | Light outside only | The same |
| 3. Fill, Inner glow | A solid blue band inwards from the edge, then a soft end | Inside only, as now |
| 4. Outline, Inner glow | The outline is blue, nothing inside | An orange outline with blue light inwards from its inside edge |
| 5. Fill and outline, Inner glow | The outline is blue too, as part of the band | An orange outline, the band starting at its inside edge. Alan did not list this one; it follows from the outline keeping its colour, a suggestion of Alan's Claude |
| 6. Outline, Glow | Yellow on both sides | Yellow outside only. With Inner glow on as well, light on both sides again |

**Answered by Alan** (2026-12-28, [D92](../DECISIONS.md#d92-every-engram-has-its-own-glows-and-words-have-both)): words have the inner glow too, and every Engram has its own inside and its own glows. The answers and two pictures of buttons are in [Glow-Answers-2026-12-28.md](../decisions/Glow-Answers-2026-12-28.md).
**For the plan of this slice:** the pixels of an outline do not say where its inside is. The shape's own area has to be drawn as well, into a picture of its own, for closed shapes without a fill too, also dashed and dotted ones. `Part` in `crates/render/src/layer.rs` already draws parts of a layer apart; `GpuEffects::draw` puts the pictures together.
**Settled with the plan:** Alan said yes to nine picks on 2026-12-28, among them the four below ([D92](../DECISIONS.md#d92-every-engram-has-its-own-glows-and-words-have-both)): each copy has its own glows, the shadows stay under everything, Edge fade and Blur stay on the whole picture, and a Glia on a later Synapse gives each Engram in the drawing its own glows.
**What the plan had to settle,** as it was written before:

- **Cost.** One glow for each Engram costs more than one shared: slice 18a measured 0.26 ms for 100 dots with one glow, 1.2 with 20 different ones and 4.2 with 100. Whether each copy (slice 20) also has its own is to be settled with that in mind.
- **The shadow.** Today every shadow lies under the glow, and the glow under every drawing. With each Engram drawn with its glows, the place of the shadows has to be said.
- **Edge fade and Blur** are not in Alan's answer, so they stay on the whole picture (D70), after the glows.
- **A chain.** A Glia on Synapse 2 works on the drawing of Synapse 1 as one picture (plan 1.4, **(ours)**). Whether its glows go to each Engram in that drawing is not said.
**Depends on:** 18d.

#### 19. Blend modes, tint, pulse and flicker: **built** 2026-12-29, to be checked by hand

*Built to the rule of [D88](../DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse): each works by its value; Blend mode starts at Normal.*

**Produces:** the rest of Glia. Blend mode is just under Opacity; tint, pulse and flicker come after Gradient and Edge fade ([D89](../DECISIONS.md#d89-outer-glow-and-inner-glow-one-side-each-0-to-100-and-the-order-of-the-glia)).
**Removes or replaces:** Nothing.
**Must keep working:** The effects of slices 15, 17 and 18, alone and combined. Opacity. The ways to play (2.1).
**Done when:** each works alone and with a glow, and an idle Vizlet with no pulse does not redraw. **To check on screen, in all the ways to play:** a blend mode, a tint and a pulse look right. A blend mode blends only with what is in the same Vizlet, and never with the game behind it **(ours)**.
**Depends on:** 16, 18b.

#### 20. Copies and the Multiplier: **built** 2026-12-27, to be checked by hand

**Before:** not built. `Plan-Synapse-Copies.md` describes an older design and must not be built.
**Produces:** the Copies switch and the Multiplier box on the Synapse, as in 1.4; the count lines, the six words and `spread()` in StarCalc; `OffsetX` and `OffsetY`; an Engram's new name following in the box; a clear message with its line number for a mistake, more than 100 copies included. It copies Engrams only.
**Removes or replaces:** Nothing in the app.
**Must keep working:** A Synapse with Copies off draws exactly as before. Several Engrams on one Synapse keep their order. The ways to play (2.1).
**Done when:** four circles make range rings that follow the window; `Dot * (5, 3)` makes an even grid; a Kinesis moves all the copies together; when the Kinesis position reaches the Vizlet's edge it stops, while copies spaced further out go over it; one property that Glia adds, such as opacity, differs per copy; switching Copies off draws each Engram once and keeps the text.
**Depends on:** 9, 15.

#### 21. Chat history and the Super Chat queue: **built** 2026-12-28, to be checked by hand

**Today:** chat history exists as a field. Super Chats replace each other.
**Produces:** history as an item in the Chat group with its number of lines; each item's Showing deciding how long it stays; and what Krondor decides for how history looks, for Super Chats that arrive together, and for any special look of Super Chats and memberships. Start by asking Krondor those three.
**Removes or replaces:** How Super Chats replace each other today, if Krondor decides on a queue. In the mockup, Super Chats are in the chat history too. In the app they are not (D56). Krondor decides that as well.
**Must keep working:** Every field from slice 13. The time a Showing lasts. A quiet stream costs nothing.
**Done when:** several past chat lines show at once, an item leaves when its Showing time is up, and three Super Chats sent together behave as Krondor decided.
**Depends on:** 13, and Krondor's answers. It does not wait for a mockup.

### Stage C. Editors

#### 22a. Formulas on an Engram's own values: **done** 2026-12-25, to be checked by hand

*Slice 22 was split in two (Krondor, 2026-12-25).*

**Today:** an Engram's number takes a formula on the Vizlet's size only, and a point cannot be seen or changed.
**Produces:** maths on the Engram's other settings such as `Width = Radius * 2`, with the choice sign `? :`; the points of a Line and a Path on the node and in Selected Node, each X and Y a number or a formula; an In Synapse switch for each point. Time, Signals, `smooth()` and `rising()` are refused in an Engram, with a message that says to use a Synapse.
**Removes or replaces:** Nothing.
**Must keep working:** All presets look the same before and after. Formulas on Synapses, with time, `smooth()` and `rising()`, work as before.
**Done when:** a setting follows another one, also while a Signal drives that one; settings that use each other in a circle are an error; a stick moves one point of a Path and leaves the others; a Path's points can switch from an upright to a lying layout.
**Depends on:** 5, 6.

#### 22b. Custom formula shape: **built** 2026-12-26, to be checked by hand

**Today:** planned as StarCalc 6.
**Produces:** the read-only STARCALC section on the Engram's node (1.4). What StarCalc 6 describes: the **Custom formula** shape, its `x` and `y` over `t`, with `VizletWidth` and `VizletHeight` readable. Lines such as `BendAmount = 20` that set an Engram's own properties. Names the user adds to a custom shape's formula, each with a box and an In Synapse switch. `walkx()` and `walky()`. Untouched presets keep their built-in drawing.
**Approved with the plan of 22** (Krondor, 2026-12-25; all **(ours)**, Alan can change them): the text is typed in a plain field in Selected Node, and a preset's formula is read only until slice 23; `t` always goes from 0 to 1, with a `Steps` setting; the section says that rounded corners are not in the formula of a Rectangle or Polygon; an open custom shape has a `Thickness`; a wrong custom formula draws nothing and is listed in Problems.
**Removes or replaces:** Nothing. An untouched preset keeps its built-in drawing.
**Must keep working:** All presets look the same before and after. Formulas on Synapses and on an Engram's own numbers work as before.
**Done when:** StarCalc 6's tests pass, the node of every shape that has a formula shows it, a name such as `Spike` in a custom shape changes the drawing from its box and from a Signal, a shape can follow the Vizlet's size, and a property set in the text is the same value as on the node.
**Depends on:** 22a.

#### 22c. `spin()`: **built** 2026-12-29, to be checked by hand

*Asked for by Alan, 2026-12-28 ([D93](../DECISIONS.md#d93-spin-adds-up-over-time)). Its place, in round 13 before 26c, is **(ours)**: it needs nothing that is not built, and Alan can have it earlier.*

**Today:** Rotation can only follow a stick's position. `time * Roll` jumps whenever the stick moves.
**Produces:** `spin(value, speed)` in StarCalc, as D93 says, with its argument names, its place among the functions beside the Synapse's StarCalc text, and its help. Also `deadzone(value, size)`, for a stick that does not rest at exactly 0.
**Removes or replaces:** Nothing.
**Must keep working:** `smooth()` and `rising()`, for each Engram and each copy. A formula without `spin()` costs what it did.
**Done when:** with `Rotation = spin(Roll, 180)` full stick turns 180 degrees a second at 60 and at 144 frames a second, half stick 90, a negative value turns the other way, and at 0 the angle stays; each Engram and each copy turns by itself; `spin(smooth(Roll, Lag), 180)` and `spin(deadzone(Roll, 0.05), 180)` work, also in the Multiplier box; the number goes on past 360 and below 0; `deadzone` gives 0 within its size and has no step at its edge; a changed Synapse starts again at 0; after hours of turning nothing jumps; in an Engram it is refused with a message. **To check on screen:** Alan's tunnel of squares.
**Answered by Alan** (2026-12-29): 1A 2A 3A, in [Questions-for-Alan-22c.md](../decisions/Questions-for-Alan-22c.md).
**Depends on:** 20, 25b.

#### 23. Engram editor: split into 23a, 23b, 23c, 23d and 23e

*Slice 23 was too big for one session, so Krondor split it in five (2026-12-26). The text below is the whole slice; each part
says which of it is its own.*

**Produces:** the shared StarCalc area in 1.5, offering an Engram's pieces, and the editor in 1.5a around it, in a tab opened by Edit on the node, without the grid tiles.
**Removes or replaces:** Nothing. The Engram can still be changed on its node and in the panel.
**Must keep working:** The Vizlet's tab, its graph and its zoom. The Vizlet's window shows every change at once. An Engram that feeds two Synapses changes in both.
**Done when:** Edit opens it in a tab beside the Vizlet's, with the shapes in the left pane and Input sources folded above them; the Vizlet's tab still shows the same spot on the graph; pressing Edit again goes to the open tab; every tile gives a correct preview; an I-bar can be drawn as one Path by placing points, then made exact by typing them in the StarCalc area, with a clear message for a mistyped point; Ctrl+click on an edge inserts a point between its two ends, and a plain click adds one at the end; a flower can be made both as a custom formula and as a filled Closed outline; ~~the preview's window can be made tall or wide to test formulas~~ (dropped by 23e); every property of every shape is in the list beside StarCalc, and dragging it in gives its name and value, which then changes the same way from its box and from the text; one stretch of a Path can be bent without the others; one Path with breaks holds an I-bar and its tick marks; editing a preset's formula makes a custom shape.
**Depends on:** 4, 7, 10, 22b, 26.

#### 23a. Engram editor: the tab, the shapes and the preview: **built** 2026-12-26, to be checked by hand

**Produces:** Edit on the Engram's node, on the line under its title. It opens the Engram in a tab beside its Vizlet's, or goes to that tab if it is open. The left pane holds the shape tiles (the 15 shapes, the 20 familiar names, Text box, Text canvas, Custom formula, and Bitmap greyed), with Input sources folded to one line above them. In the middle is the Engram's node, with the rows Selected Node has. On the right is the preview: Engram alone, or Straight into a NeuroNode in a window whose W and H can be typed.
**Approved with the plan** (Krondor, 2026-12-26; all **(ours)**, Alan can change them): the tab is called by the Engram's name; every tile is drawn in one look, light grey at 85%, and hovering one names it with its values; the mockup's group subtitles and the note under the tiles are left out (D80, rule 2); W and H start at the Vizlet's window size, go from 40 to 4000 and are not saved, and the boxes in the editor work out their formulas for them; the node in the middle is not dragged, and its sections fold apart from the graph node's, without being saved.
**Removes or replaces:** the test tab, which stood in for the editors in the tests.
**Must keep working:** The Vizlet's tab, its graph and its zoom. The Vizlet's window shows every change at once. An Engram that feeds two Synapses changes in both. A window layout saved before still opens.
**Done when:** Edit opens it in a tab beside the Vizlet's, with the shapes in the left pane and Input sources folded above them; the Vizlet's tab still shows the same spot on the graph; pressing Edit again goes to the open tab; every tile gives a correct preview; the preview's window can be made tall or wide; closing the Vizlet's tab closes it, and so does taking the Engram off the graph; Undo of a change made in it stays on it.
**Depends on:** 4, 7, 10, 22b, 26.

#### 23b. Engram editor: the StarCalc area: **built** 2026-12-26, to be checked by hand

**Produces:** the shared StarCalc area in 1.5, with an Engram's pieces, as the StarCalc tab under the preview: the text and its live result, and the pane of pieces beside it (every property of the shape, `VizletWidth` and `VizletHeight`, functions and signs), dragged in or double-clicked. A piece on an empty line writes `Name = value`, inside a formula only its name. A setting line is the same value as its box both ways, and `Width = Radius * 2` works there. A custom formula is typed here. Editing a preset's formula makes a custom shape, with "Back to" the preset. A Line's two points and its bend are typed here too.
**Done when:** every property of every shape is in the list beside StarCalc, and dragging it in gives its name and value, which then changes the same way from its box and from the text; a flower can be made as a custom formula; editing a preset's formula makes a custom shape.
**Depends on:** 23a.

#### 23c. Engram editor: placing a Path's points: **built** 2026-12-26, to be checked by hand

**Produces:** a Path's and a Line's points dragged in the preview (a coordinate that is a formula stays); a plain click adds a point at the end, Ctrl+click on an edge inserts one between its two ends, right-click takes one away. The points after one added or taken away are renumbered, with their In Synapse switches, Synapse rows and formulas (`P5X`). A Path's points are typed in the StarCalc area, `P5 = (0, VizletHeight / 2)`, with a clear message for a mistyped point.
**Done when:** an I-bar can be drawn as one Path by placing points, then made exact by typing them in the StarCalc area, with a clear message for a mistyped point; Ctrl+click on an edge inserts a point between its two ends, and a plain click adds one at the end; a flower can be made as a filled Closed outline.
**Depends on:** 23b.

#### 23d. Engram editor: bends and breaks in a Path: **built** 2026-12-26, to be checked by hand

**Produces:** a bend for each stretch of a Path, dragged at its middle or typed as `Bend3 = 10`, and breaks, a line of their own between two points in the text; both saved (a database upgrade) and drawn.
**Done when:** one stretch of a Path can be bent without the others; one Path with breaks holds an I-bar and its tick marks.
**Depends on:** 23c.

#### 23e. Engram editor: one preview: **built** 2026-12-27, to be checked by hand

*Alan simplified this slice on 2026-12-27 ([D86](../DECISIONS.md#d86-the-engram-editor-previews-the-engram-alone-and-an-engram-does-not-read-the-vizlets-size)). It was to add "Through a Synapse" and the small tabs Into a Synapse and Into a NeuroNode.*

**Produces:** one preview, the Engram alone, with how large it is shown under it; sample words in a Text canvas; only StarCalc under the preview.
**Removes or replaces:** "Straight into a NeuroNode", the preview buttons, and the W and H boxes. `VizletWidth` and `VizletHeight` in an Engram's settings, points and formulas, and their pieces beside its StarCalc text.
**Must keep working:** `VizletWidth` and `VizletHeight` in a Synapse. An Engram's formulas on its own settings. Placing and bending points in the preview. The Vizlet's window shows every change at once.
**Done when:** the preview shows what is set on the node and typed in StarCalc as soon as it changes; a Text canvas is not blank there; an Engram's formula on the Vizlet's size is refused with a message that says to use a Synapse, and the same formula in a Synapse follows the window.
**Depends on:** 23b.

#### 23f. A lock between Width and Height: **built** 2026-12-27, to be checked by hand

*Added by Alan, 2026-12-27 ([D87](../DECISIONS.md#d87-a-lock-between-width-and-height-on-an-engram)).*

**Today:** Width and Height are two separate boxes. A formula on one can read the other, such as `Width` in Height.
**Produces:** the chain between the Width and Height boxes, as in the plan's section 1.4, Engram, on the Engram's node in the graph editor and the Engram editor, and in Selected Node **(ours)**; the lock and its proportion saved with the Engram.
**Removes or replaces:** Nothing.
**Must keep working:** Unlocked, the two boxes are separate, as now. Formulas on an Engram's own settings, and an error for a circle. A box and its line in the StarCalc text are one value. What a Synapse does to Width and Height. All presets look the same.
**Done when:** a locked 20 x 20 Circle becomes 50 x 50 by typing 50 in Width, and a locked 40 x 20 shape 80 x 40 by typing 80; with a formula in either box, the other gives the same result in proportion; with a formula of its own in each, the chain is grey and does nothing; the same works from the StarCalc text; one Undo takes back both sizes; the lock is still on when the Vizlet is reopened; a locked size taken to 0 and back brings the other back with it; a Synapse that drives only Width leaves Height alone; with `Height * 2` in Width the chain is grey and the formula still works; unlocking leaves the box that followed a plain number at its size; a Trapezoid and a Heart have no chain.
**Answered by Alan** (2026-12-27): `docs/decisions/Questions-for-Alan-23f.md`.
**Mockups:** the chain is in `Engram-Mockup.html` and `StarVizion_Graph_Editor.html` in `docs/mockups`, not in the older copies in `device-nodes`. Take its look and its tooltips from there. The answers win where the mockups differ:
- A mockup writes `Width * 0.5` into the box that follows. In the app that would make Height follow a Synapse that drives Width, which answer 1 rules out. The box that follows takes the result of the other's formula in proportion, without reading the other box.
- With `Height * 2` typed in Width, a locked mockup makes a loop. In the app the chain goes grey (answer 3).
- A mockup loses the proportion when a size goes to 0. The app remembers it (answer 2).

**Depends on:** 22a, 23b.

#### 24. Grids: **built** 2026-12-28, to be checked by hand

**Produces:** the Grid shape in Lines, Dots and Polar, with the choice Fill or Pixels ([D86](../DECISIONS.md#d86-the-engram-editor-previews-the-engram-alone-and-an-engram-does-not-read-the-vizlets-size)), and the four grid tiles.
**Removes or replaces:** Nothing.
**Must keep working:** The other shapes and their tiles.
**Done when:** a Grid set to Fill covers the Vizlet with no Synapse and follows a resize, 5 by 5 giving cells of 20% of the window's width and height; one set to Pixels keeps the size the user sets, with the columns and rows the user sets; a polar Fill grid in a window that is not square has oval rings, the outer one touching all four edges, and full stick straight up, down, left or right in Fit lands on it; in the preview a Fill grid is drawn in a square, whatever the Vizlet's size. It is for plain backgrounds; repeating a drawing is the Multiplier's job.
**Answered by Alan** (2026-12-28, [D91](../DECISIONS.md#d91-a-grids-cells-and-a-polar-grid-that-fills-the-window)): a Pixels grid has columns and rows, not a cell size; a polar Fill grid stretches into ovals. So the mockups' choice of cells by Count or Size is not built.
**Depends on:** 6, 23a, 23b.

#### 25. Synapse editor

*Split in three (Krondor, 2026-12-27).* The editor in 1.6, for all three:

**Removes or replaces:** Nothing. Formulas can still be typed on the node's property rows and in the panel.
**Must keep working:** Variables keep their order, and each can use the ones above it. Errors show where they are typed. A formula with an error keeps the last good value in the Vizlet.
**Depends on:** 3a, 7, 9, 13, 15, 20, 23, 26.

#### 25a. The tab, live values and the preview: **built** 2026-12-27, to be checked by hand

**Produces:** the editor's tab, opened by Edit in the title bar or by a double-click on an empty part of the node (Alan, 2026-12-24); the left pane with what is attached; the node with a live value on every row; the preview with its own W and H.
**Done when:** the left pane lists what is attached and nothing else, the preview's window can be made tall or wide, and an open preview changes nothing in the Vizlet's window.

#### 25b. The Synapse's StarCalc text: **built** 2026-12-27, to be checked by hand

**Produces:** the StarCalc tab, using slice 23's StarCalc area with a Synapse's pieces: one text for the whole Synapse, a `Name = formula` line for each property, Variables and copies in the same text, the result of each line.
**Done when:** a formula can be built by dragging and by double-clicking, copies can be written in the same text and match the box on the node, an error says what is wrong, and the StarCalc area and its pieces are there on a Synapse with nothing plugged in.
**Depends on:** 25a.

#### 25c. All formulas, Try it, and Signals from Input sources: **built** 2026-12-27, to be checked by hand

**Produces:** the All formulas tab, Try it, and dragging a Signal from the folded Input sources onto a row.
**Done when:** Try it never changes the real Signals, and a Signal dragged from the folded Input sources onto a property row is attached here, and its device is on the graph.
**Depends on:** 25b.

#### 26. Editor layout: **done** 2026-12-25, to be checked on Windows

**Today:** close to this already, without folding panes, the Library tab, the one-row toolbar, or tabs for anything but Vizlets.
**Produces:** the layout in 1.3, with a row of tabs that can hold other things than a Vizlet, each with its own left pane, ready for the Engram and Synapse editors (slices 23 and 25); the zoom controls and the rules for zooming in 1.3. The Library tab and "+ New Vizlet from template" are added by slices 28 and 30.
**Removes or replaces:** The older arrangement of buttons and panels, but nothing that can be done with them. Double-clicking empty graph space no longer fits the graph, because Fit all does. Opening a graph no longer fits it each time, only the first time.
**Must keep working:** Tabs side by side and floating, and the whole layout coming back at the next start (D46), the main window moving to a screen that is there included. Renaming a tab with a double-click. × on a tab closes the tab and not the Vizlet. Output Log, Problems and the two counters. Always on top, click-through and locked. This slice does not touch the windows of the Vizlets.
**Done when:** the right pane starts folded, both panes fold and remember it, no open Vizlet gives a blank graph, and a test tab with its own left pane can be opened beside a Vizlet's, closed, and closes with it; the right pane is hidden on that tab and comes back as it was on the Vizlet's; clicking, dragging nodes and folding a tall node leave the zoom and the place as they were, also with a node far outside the view; Fit all brings every node into view; scroll bars show when something is outside it; two Vizlets each keep their own zoom, also after a restart. Vizlet Window has what Render 11 lists, with two exceptions: the list of HoloFrames waits for slice 31, and "When to show" waits until a plugin reports game modes **(ours)**.
**Depends on:** 3. Later node slices add their own toolbar buttons.

#### 26a. Settings dialog and themes: **done** 2026-12-25, to be checked by hand on Linux and Windows

**Today:** the gear does nothing, and the app has one dark theme.
**Produces:** the Settings dialog in 1.2a, with the four themes: dark, light, colour-blind friendly and high contrast. The other items that `ui-layout.md` lists under Global Settings are not part of this slice. The moving dashes on Signal wires, with their switch. Report what the dashes cost.
**Removes or replaces:** The gear that does nothing.
**Must keep working:** The dark theme looks as the app does now. The bottom bar's counters still go to 0 when nothing changes: the dashes redraw only the main window, never a Vizlet, and are not counted **(ours)**.
**Done when:** a theme applies at once and is remembered; every screen, node and puzzle piece is readable in all four; in the colour-blind friendly one, nothing depends on telling two colours apart; Vizlets look the same in each; and the dashes run from the Signal to the property row, can be switched off, and stop while the main window is hidden. *Krondor, 2026-12-25: they stop whenever the main window does not have the focus.*
**Depends on:** 26. It comes before the start screen, so the new screens are built with themes in mind.

#### 26b. Problems with "Show in graph", and Ctrl+F: **built** 2026-12-25, to be checked by hand

*Alan, 2026-12-24: in 0.5, as its own small slice ([D81](../DECISIONS.md#d81-alans-answers-on-the-05-plan)).*

**Today:** Problems is a plain list, and a node is found by looking for it.
**Produces:** "Show in graph" on a problem, which opens the Vizlet's tab and selects the node; Ctrl+F, which jumps to a node by its name. This is the one time the graph moves without the user moving it.
**Removes or replaces:** Nothing.
**Must keep working:** The list of problems and the count on its button. The zoom and place of every other graph.
**Done when:** a formula error appears in Problems and "Show in graph" selects its node, also in a Vizlet that is not open and for a node far outside the view; Ctrl+F finds a node by a part of its name.
**Depends on:** 26, 26a.

#### 26c. New Vizlets easy to find: **built** 2026-12-28, to be checked by hand

*Added by Alan, 2026-12-27 ([D90](../DECISIONS.md#d90-a-new-vizlet-opens-at-the-top-right-with-an-outline)).*

**Before:** a new Vizlet opened at 200, 200, over the graph, always on top. It was empty, so nothing showed that it was there.
**Produces:**
- **The place:** a new Vizlet opens at the top right of the main monitor, 10 pixels down and its right edge 10 pixels in, wherever StarVizion's own window is. While a new one is still there, the next opens a little further down and to the left (Alan's Claude's suggestion). It is clear of a taskbar or panel there (the same).
- **The outline:** a thin line just inside the window's edge, on top of everything in it (the same), on for a new Vizlet and saved with it. It changes neither the Vizlet's size nor its drawing. The still picture on a card does not have it **(ours)**.
- **Its switch:** a fifth round button on the Vizlet node, right after "Open when StarVizion starts", its icon a circle with a square on it, its tooltip "Show outline". Also a checkbox in the Vizlet Window tab, as for the other switches **(ours)**.

**Removes or replaces:** The place 200, 200 for a new Vizlet (Krondor, 2026-12-05, `ui-layout.md`).
**Must keep working:** A Vizlet that was moved comes back where it was left. Vizlets that already exist look the same: their outline is off. A duplicate has the original's setting. Dragging, click-through, Locked and Always on top. An idle Vizlet does not redraw. The ways to play (2.1).
**Done when:** a new Vizlet opens in the corner with its outline showing; two made one after the other do not hide each other; the button turns the outline off and on at once, and the choice is still there after a restart; a moved Vizlet comes back where it was left. **To check on screen:** the outline can be seen over a light and a dark game, also with a filled drawing up to the edge.
**Answered by Alan** (2026-12-27): `docs/decisions/Questions-for-Alan-26c.md`.
**For the plan of this slice:**
- The settings are `WindowSettings` in `crates/model/src/vizlet.rs`, with a new column in `windows` by the next numbered script, off for the Vizlets there are. A new Vizlet's values are in `new_vizlet` in `graph_editor.rs`, the buttons in `graph_editor/window_controls.rs`, and the window's drawing in `vizlet_windows.rs`.
- `MonitorsLink` in `own_window.rs` has the monitors' areas from the start of StarVizion, in physical pixels, with the taskbar's part included. A Vizlet's position is in egui points, and the main monitor need not start at 0, 0 on Linux.
- **The area without a taskbar** is not in winit. Windows needs a call of its own, so a new dependency or `unsafe` code, to be approved in the sources table. On Linux the X server may say it (`x11rb` is there already); what Linux does is Krondor's to decide (D79).
- Whether a Vizlet made from a template starts with the outline: it does (slice 29, Krondor, 2026-12-29).

**Depends on:** 26.

#### 38. Duplicate a node: **built** 2026-12-28, to be checked by hand

*Asked for by Krondor, 2026-12-28. How it works is **(ours)**.*

**Today:** only a whole Vizlet can be duplicated. A node has to be saved to the Library and taken out again. `GraphError::AlreadyInGraph` says "duplicate it to use it twice", which nobody can do. A Signal dropped on a row that has one is only listed under it, so giving a row another button means × first, and the colour or amount picked there is lost with it.
**Produces:**
- **Duplicate,** for an Engram, a Synapse, a Kinesis, a Glia and a Plugin node: Ctrl+D, a right-click on the node, and a button in Selected Node next to Save to Library. With several nodes selected, all of them at once, and the wires between them run between the copies.
- **The copy** has every setting, formula, In Synapse switch, fold and node size, is numbered ("Capsule 2"), lies just beside the original on the graph and is selected. It has no link to the original (D44).
- **A copied Synapse is wired as the original:** the same Signals, Engrams, Kinesis, Glia and Plugin go in, and its drawing goes where the original's goes, just in front of it. A copied Engram, Kinesis, Glia or Plugin node by itself is plugged in nowhere.
- **Swapping a Signal:** a Signal dropped on the name of one already on a row takes its place, and the formula, the picked colour, the amounts and the options stay. Dropped elsewhere on the row, it is added, as today.

**Not for** a Device (a second node of it comes from Input sources), a NeuroNode (it has only a name, and a copy would draw everything twice) and the Vizlet node.
**Removes or replaces:** Nothing.
**Must keep working:** Save to Library. Delete. Ctrl+D while typing in a field does nothing to the graph. A row still takes several Signals. The order in a NeuroNode. Vizlets share nothing.
**Done when:** a set-up Engram is duplicated with one key and looks the same; changing one does not change the other; a duplicated Synapse draws at once; another button dropped on its button's name lights it instead, with the same colours; one Undo takes back all of a duplicate, and Redo brings it back; it is there after a restart.
**Depends on:** 28, 33.

**The plan** (2026-12-28)

| What | Where from |
|---|---|
| A copy with an id of its own | `Library::part`, `Part::copy` (`user_library.rs`), as Save to Library uses them |
| Putting it on the graph, with a free name | `add_part`, `free_node_name` (`graph_editor.rs`) |
| Its size, folds and "Filled only" | `Graph::resize_node`, `set_rows_view`; to build: taking over the folds of another node (`graph.rs`) |
| Its wires | `Graph::connect`; pins keep their ids in a copied Synapse, so each wire is made again with the new node. `Graph::move_drawing` for its place in a NeuroNode's list |
| An Engram's new name in the Multiplier box, when it is copied with its Synapse | `rename_copied`, through `multiplier.rs` |
| Which nodes | `delete_selected`'s way of finding them: the one clicked and those selected with Shift |
| Ctrl+D | beside the Delete key in `Document::show`, with the same guards |
| Right-click | egui-snarl's `has_node_menu` and `show_node_menu`, not used until now |
| Swapping a Signal | `plug_row` and `unplug_signal` (`synapse_rows.rs`); the new name in the formulas comes from `pin_names::sync`. The drop on the name is in `synapse_node.rs` |
| Undo, saving | one `Edits`, so one step; nothing new |
| To build | `crates/starvizion/src/graph_editor/duplicate.rs` |

No new dependency, no change to the database or to `starvizion-provider-api`.

**Answered by Krondor** (2026-12-28), as picked: a copied Synapse draws 20 pixels to the right and down, and a swap goes for every row of the Synapse the old Signal is on. How both are built is under [D97](../DECISIONS.md#d97-a-node-can-be-duplicated-and-a-signal-dropped-on-another-takes-its-place).

#### 39. Released and Pressed: **39a and 39b built** 2026-12-28, to be checked by hand

*Asked for by Krondor, 2026-12-28: that an outline fills when a button is pressed works, but nobody finds it without a manual. How it is solved is **(ours)**.*

**Today:** the user has to know to switch on In Synapse for Fill on the Engram, then to drop the button on the Fill row that appears on the Synapse. A button on a percentage (glow, opacity, an alpha) goes from 0 to 100%, whatever the node says, so "dim at rest, bright when pressed" takes a typed formula.
**Produces:**
- **WHEN PRESSED on the Synapse,** as soon as an Engram and a button are plugged in, with two small pictures: Released and Pressed. Under them are buttons for what can happen: **Fill in**, **Change colour**, **Light up**, **Brighten**, **Grow**, **Appear**. Each one switches on the In Synapse switches it needs and fills the rows; a click again takes it off. Light up needs a Glia, and adds one if there is none.
- **A button dropped on the Synapse itself,** not only on a row, plugs in and opens WHEN PRESSED.
- **A Released and a Pressed value on every number, colour and list row a button drives.** Released starts at the node's value, as D88 says, and Pressed at something that shows. They are written into the row's formula, as the amount is (D95).

**Removes or replaces:** 0 and 1 as what a button gives a percentage row (D48, D95).
**Must keep working:** Formulas typed by hand. Axes. The amount boxes of D95. Rows a user has set up already.
**Done when:** starting from a new Engram, "an outline that fills and glows when pressed" is made without a formula and without opening the Engram's In Synapse switches; an outline is at 35% released and 100% pressed without a formula. **To check with a person** who has not read the docs.
**Depends on:** 18e, 25a.

**The plan** (2026-12-28). Too much for one session, so in two: **39a**, the values on the rows, then **39b**, WHEN PRESSED, which writes them.

**39a. A Released and a Pressed value on a row a button drives: built** 2026-12-28, to be checked by hand ([D98](../DECISIONS.md#d98-a-button-switches-a-row-between-a-released-and-a-pressed-value))

- **Two boxes on a line of their own under the row,** where a list row has Off = and On = now: "Released" and "Pressed". A number has number boxes, with the
  unit and the limits of its node's box, a colour has two colour buttons, a list its two pickers, now with these words.
- **The formula:** `Fire ? 1 : glia.OuterGlow`, or `Fire ? 1 : 0.35` once Released is set by hand. Until then Released follows the node, and shows its value in
  grey. A × on it goes back to that. A button dropped on a row with an "only here" value starts Released at that value.
- **Pressed starts at something that shows:** 100% on a percentage, 1.3 on a scale, half-way to the edge on a position, and for the rest twice the node's value, or 10 if that
  is 0 (1 for seconds), kept to what the box takes.
- **Sizes** have this formula already (`Fire ? 200 : engram.Width`, D95), and get the Released box. **Rotation, angles, bends and offsets of D95 stay as they are:** their
  box says how far it turns from the node's value.
- **The round button of Position X and Y** swaps the two values while a button drives the row.
- **A formula made before,** `(Fire ? 1 : 0)`, is read as Pressed 1 and Released 0, and written anew only when a box is changed.
- **Not changed:** axes, on/off rows (on while pressed), words, and formulas typed by hand.

| What | Where from |
|---|---|
| The formula of a row and what is picked in it | `auto_formula`, `made_from`, `Picked` (`synapse_rows.rs`); built: `ButtonValues` (`button_values.rs`), one pair of values for a number, a colour and an option, in place of `Picks` |
| Sizes, and how far the rows of D95 go | `Reach::Grow`, `Reach::amount_in` (`signal_reach.rs`) |
| Where Released starts | `PropertyRow::now`, `on_node`, `only_here` |
| Limits, steps and units of the boxes | `numbers` in `glia_rows.rs` and `kinesis_rows.rs`, `setting_numbers` in `engram_rows.rs`; `number_box::show` |
| The line under the row | `values_lines` (`graph_editor/synapse_node.rs`), which replaces the line of the two pickers; `colour_picker::button` |
| Swapping a Signal, Undo, saving | nothing new: it is all in the formula (D97) |

**Done when:** an Opacity row with a button is at 35% released and 100% pressed without a formula; every kind of row keeps both values through a rename and a swap of the button, ×
and a second Signal, Undo and a restart; a formula made before draws as it did.

**39b. WHEN PRESSED: built** 2026-12-28, to be checked by hand ([D99](../DECISIONS.md#d99-when-pressed-one-button-and-what-the-drawing-does))

- **A group at the top of Synapse properties,** there as soon as an Engram is plugged in, with one row: "drop a button here". A button dropped there, or anywhere on the
  Synapse but on a row or a socket, goes onto it. An axis dropped there is refused, saying which rows take one.
- **One wire for the button,** however many effects it has: the rows the effects fill read it by name and say "when pressed" in place of a Signal. So a swap (38) is one
  drop, and 40a can put many buttons in this one place.
- **Two small pictures,** Released and Pressed, in the same scale, so growing shows. They are drawn when something changes, not every frame, and not while the group
  is folded, or the node is collapsed or out of view.
- **Six buttons, lit while on,** each of which fills rows as 39a does and switches on what it needs:

| Button | Fills | Released, then Pressed |
|---|---|---|
| Fill in | Fill | an outline, then filled |
| Change colour | Colour | the Engram's, then a picked one |
| Light up | Outer glow | the Glia's (0% on a new one), then 100% |
| Brighten | Opacity | 35%, then 100% |
| Grow | Scale X and Y | the Kinesis's, then 1.3 times that |
| Appear | Visible | hidden, then shown |

- **A click again takes it off:** the rows are as before it. The In Synapse switches stay on, and so does a Glia or a Kinesis it added. × on the button takes it and its
  effects off.
- **A Glia for Light up and Brighten, a Kinesis for Grow,** is added and plugged in if there is none. All of it is one Undo.
- **A row the user filled is never written over:** its button is grey and says why. So is Fill in on a shape with no inside, such as a Line.

| What | Where from |
|---|---|
| Where the button is kept | `Slots::rows` with a name of its own, `WhenPressed`, in the table `synapse_rows`, which takes any name: **no change to the database** |
| Its row, chip, × and swap | `row_line`, `signal_chip`, `swap_at` (`synapse_node.rs`), `plug_row`, `unplug_signal`, `swap_signal` (`synapse_rows.rs`) |
| Keeping it while no Engram takes such a row | `drop_rows_without_engram`, to change |
| A drop on the Synapse itself | `drop_off_row` (`graph_editor.rs`), which refused it before |
| The switches | `set_in_synapse` on an Engram, a Kinesis and a Glia |
| Adding a Glia or a Kinesis | `add_part`, `new_part` (`graph_editor.rs`), `plug_one` (`second_one.rs`) |
| What each picture shows | `Runtime::preview` with the button held by `TriedSignals`, as Try it does |
| Drawing them, with their glow | `Preview` and `Softened` (`synapse_preview.rs`), `off_screen.rs`; to build: two in one scale |
| Folding | a new `Section`, stored by name |
| Which shapes have no inside | the list in D92; to build: a question the model answers |
| To build | `crates/starvizion/src/when_pressed.rs` (the effects), `graph_editor/when_pressed_box.rs` (the group) |

**Done when:** as above, and: a button let go on a Synapse opens the group and draws at once; each effect on, off and on again; a button with five effects has one wire; an idle graph
draws no picture. **The pictures' cost is measured** with 24 Synapses on a graph.

No new dependency, no change to `starvizion-provider-api`.

**What the docs disagree about**

- D88 lets a row start from the node's value. For a percentage that is at 100% already, nothing would show: answer 2.
- `signals-and-synapses.md` says a Synapse has no row of its own any more. WHEN PRESSED is one.
- Off = and On = are from Alan's mockup (D66). Released and Pressed replace the words, for Alan to change.

**Answered by Krondor, 2026-12-28: 1A 2A 3A 4A**

1. **Two sessions:** 39a, then 39b.
2. **A button dropped on a percentage that is at 100% on its node,** as Opacity and the alphas are: Released starts at 35% and Pressed at 100%.
3. **Fill in on an Engram without an outline,** as every new one is: the outline is switched on in this Synapse only, so other Synapses with this Engram
   stay as they are (D88).
4. **A button dropped on the Synapse with no effect on yet:** Fill in goes on at once, or Light up for a shape with no inside, so the user sees that it works.

#### 40a. One look for many buttons: **built** 2026-12-28, both parts, to be checked by hand ([D100](../DECISIONS.md#d100-one-look-for-many-buttons))

*Asked for by Krondor, 2026-12-28: a stick has two dozen buttons that look and behave the same, and the user has to repeat all of it for each. How it is solved is **(ours)**. Split in two when Krondor added that buttons go anywhere on the Vizlet and can have different shapes (40b).*

**Today:** one Synapse can do it with Copies, but each button is dropped by itself, and the Multiplier box needs a line such as `copy == 1 ? Button1 : copy == 2 ? Button2 : ...` for all of them. Tried in StarCalc with 24 buttons, 2026-12-28: it works, and nobody would find it.
**Produces:**
- **Pull-offs on BUTTONS and on each group of eight** on a device node. Dropped on a Synapse, all the buttons in it plug in at once, and Copies draws one copy for each. More can be dropped later, one or a group, and each adds a copy.
- **The look is set once.** WHEN PRESSED (39b) is for all the copies, and each follows its own button.
- **Arrange:** Ring, Row, Column or Grid, with boxes for the size and the spacing, and a switch that turns the copies with the ring. It is where the buttons start; 40b moves them.
- **`pick(which, first, second, ...)` in StarCalc:** the value at that place, from 1. The box has `Pressed = pick(copy, Button1, Button2, ...)`, written by StarVizion, and stays open to typing.

**Removes or replaces:** Nothing.
**Must keep working:** Copies and the Multiplier box as typed by hand. The limit of 100 copies. A missing device: its buttons count as off, and matching another device's (3b) follows in the box.
**Done when:** a new Engram, a new Synapse and one drag give a ring of 24 capsules, each lighting with its own button, without a formula; changing the Engram changes all 24; a button taken off takes its copy along.
**Depends on:** 20, 39b.

**The plan** (2026-12-28). Too much for one session, so in two.

**Part 1. Many buttons work: built** 2026-12-28, to be checked by hand ([D100](../DECISIONS.md#d100-one-look-for-many-buttons))

- **Pull-offs** on BUTTONS and on each group of eight, to let go anywhere on a Synapse.
- **`pick()`** in StarCalc, and the lines of the Multiplier box, written by StarVizion.
- **The effects read `Pressed`** where they read the button's name for one button.
- **WHEN PRESSED shows "24 buttons",** which unfolds to a list with a × each. The two pictures show one copy.
- **The first ring** fits the window, and turns the copies with it.

**Part 2. Arrange, and tidy wires: built** 2026-12-28, to be checked by hand ([D100](../DECISIONS.md#d100-one-look-for-many-buttons))

- **Arrange:** Ring, Row, Column and Grid, with boxes for the size and the spacing, and the switch that turns the copies with the ring. The values are read back from the formulas. With
  lines typed by hand Arrange is grey and says so. The count stays plain (`* 23`), and a grid is worked out from `copy`.
- **One wire for a folded group** on the device node, single wires when it is open. D64 says that a folded section still shows every Signal with a wire: to change there.
- **Measure** 24 lit copies with glows: 0.1 ms to work out, under 2 ms to draw.

| What | Where from |
|---|---|
| Copies, their words and `OffsetX` | the Multiplier box (D73): `multiplier.rs`, `crates/starcalc/src/synapse.rs` |
| Where the buttons are kept | rows called `WhenPressed` (39b), now several: no change to the database |
| The effects | `Effect` (`when_pressed.rs`), whose formulas read `Pressed` |
| What turns the copies | `kinesis.Rotation`, with a Kinesis added as Grow does (39b) |
| The size of an Engram, for the ring | `size_of` (`vizlet_picture.rs`) |
| Built in part 1 | `many_buttons.rs`, `pick`, the pull-offs, the list |
| Built in part 2 | `arrangement.rs` and `graph_editor/arrange_box.rs`, on top of `many_buttons.rs`; one wire for a folded group, in `device_node.rs`, `wires.rs` and `graph_editor.rs` |

**What the docs disagreed about**

- D99 refused a second button. D100 replaces that.
- D73 kept the lines of the box inside it. A property row can now read `Pressed`, and only that.
- D64 has a folded section show every Signal with a wire: part 2.

**Answered by Krondor, 2026-12-28: 1A 2A 3A 4A 5A**

1. **Two sessions:** part 1, then part 2.
2. **Several Engrams on the Synapse:** only the top one plugged straight in is copied, the others are drawn once.
3. **A second single button dropped beside the first** makes a second copy.
4. **Wires:** one while the group is folded, single ones when it is open.
5. **Turning with the ring** is on at the start, unless the Engram is as wide as it is tall. A Kinesis is added if there is none.

#### 40b. Each button its own place and shape: **built** 2026-12-28, both parts, to be checked by hand ([D101](../DECISIONS.md#d101-each-button-its-own-place-and-engram))

*Krondor, 2026-12-28: users want to put each button wherever they want on the Vizlet, and may show some as a capsule, some as a triangle or anything else. How it is solved is **(ours)**.*

**Today:** copies are placed by a formula only, and nothing is placed by dragging it in a picture of the Vizlet. A Synapse takes several Engrams, and the Multiplier box has a block for each.
**Produces:**
- **Placing by hand:** in the Synapse's editor, a picture of the whole Vizlet in which each button is dragged to its place. What else the Vizlet draws shows behind them, such as the stick's axes. The button being pressed on the device is marked, so the user sees which one to drag.
- **A list of the buttons on the Synapse:** each with its lamp, its name, its Engram and its place. **The Engram is picked from those plugged into the Synapse,** so plugging in a Triangle beside the Capsule makes it a choice. Several lines can be changed at once.
- Arrange (40a) can be used again on the selected ones, and does not touch the others.

**Removes or replaces:** Nothing.
**Must keep working:** Everything of 40a. A box typed by hand is never written over.
**Done when:** of 24 buttons, 20 are capsules and 4 triangles, on one Synapse, each dragged to where it is on the real stick, without a formula; changing the Triangle changes those 4 only; a place stays when another button is added or taken off.
**Depends on:** 40a.

**The plan** (2026-12-28). Too much for one session, so in two.

**Part 1. Shapes and places: built** 2026-12-28, to be checked by hand

- **BUTTONS,** a tab beside STARCALC and ALL FORMULAS: a line for each button with its lamp, its name, its Engram, X, Y and its angle. Several lines are changed at once.
- **Arrange** for the picked ones, and the Fit or Pixels switch for all.
- **A block for each Engram** in the Multiplier box, with a list of places and angles.

**Part 2. The picture: built** 2026-12-28, to be checked by hand

- **"Place buttons",** a third view of PREVIEW: the whole Vizlet, with everything but this Synapse's drawing dimmed behind it.
- **Dragging** one button, or all the picked ones together, to their place.
- **The button pressed on the device is marked,** so the user sees which one to drag.
- **A handle** that turns the picked one.

| What | Where from |
|---|---|
| The blocks of the box, `pick` and `Pressed` | D73 and D100: `many_buttons.rs`, `multiplier.rs`, `crates/starcalc` |
| Fit and Pixels | `Units` in `crates/model/src/kinesis.rs`; `VizletWidth` and `VizletHeight` |
| The lamp | TRY IT's value, or else the device's: `try_it.rs`, `signal_table.rs` |
| Built in part 1 | `button_blocks.rs`, `each_button.rs`, `graph_editor/buttons_tab.rs` |
| Built in part 2 | `graph_editor/place_buttons.rs`; the Vizlet behind the buttons is a second `Run` in `graph_editor/synapse_preview.rs`, without the wires out of this Synapse |

**Answered by Krondor, 2026-12-28: 1A 2A 3A 4A**

1. **Two sessions:** part 1, then part 2.
2. **Fit or Pixels** is one switch for all the buttons, and starts in Pixels.
3. **One button is turned, not sized:** a size for each would override Grow, and a duplicated Engram gives another size.
4. **WHEN PRESSED is the same for every Engram.** In Synapse switches, or a line typed in a block, can make one differ.

**Answered by Krondor for part 2, 2026-12-28: 1A 2A 3A**

1. **A later Synapse that moves the drawing:** the buttons show where this Synapse puts them, and a line says so.
2. **W and H** are grey in this view, which has the Vizlet's own size.
3. **The middle of a dragged button stops at the window's edge.** The boxes in BUTTONS go further.

#### 41. One drop zone on the Synapse, and Copies that fold: **done** (2026-12-29)

*Asked for by Alan, 2026-12-29 ([D102](../DECISIONS.md#d102-the-synapse-node-one-drop-zone-and-copies-that-fold)), and Krondor agrees. Its place is **(ours)**. Both are small and on the same node, so they are one slice.*

**Today:** a Synapse has an empty row for each kind it still takes, between the rows that are attached. With Copies on, its buttons and the Multiplier box always show.
**Produces:**
- **The drop zone,** "drop here to attach", at the end of the list, for an Engram, a drawing, a Kinesis, a Glia and a plugin, let go by its name, as a wire, as a plugin's icon or as a card from the Library, as far as the sockets take those today.
- **Copies as a section** with the fold arrow and its switch on the header; folded, what the box gives or a mark for a mistake.

**Removes or replaces:** The sockets "drop an Engram here", "drop a Kinesis here", "drop a Glia here" and "drop a Plugin here". The words of the messages that send the user to them.
**Must keep working:** The question about a second Kinesis or Glia, from the drop zone and from a notch. A plugin dropped on a plugin's notch joins it, and a second node of one plugin is refused. The order of the Engrams. × and pulling a piece off. Buttons let go on the Synapse go on WHEN PRESSED, and other Signals on rows. A collapsed node, a narrow one, and the node in the Synapse's own editor. Copies in Selected Node.
**Done when:** each of the five kinds lands in its place in the list from the one drop zone, which is still there after it; a Signal on it is refused, saying where it goes; Copies folds, keeps drawing and keeps its text; a mistake can be seen while it is folded; switching it on opens it; buttons dropped on a Synapse leave it folded; and the fold is there after a restart and in a duplicate.
**For the plan of this slice:** the sockets are made in `synapse_pins`, `kinesis_slot`, `glia_slot` and `plugin_slots` in `graph_view.rs`, and what a drop does is picked there by the pin's role, not by what is dropped, so the one role `Socket` has to look at the piece. The question is `second_one.rs`. Folds are `Section` in `crates/model/src/graph.rs`, saved by name in `folded_sections`, so the database needs no upgrade. The result line is `Status` in `multiplier.rs`, shown by `copies_box.rs`.
**Depends on:** 20, 40b.

#### 42a. Save to Library in the node's menu: **done** (2026-12-29)

*Asked for by Alan, 2026-12-29: Duplicate and Add to Library on a right-click, and "maybe even copy", to take something to another Vizlet. Split in two on 2026-12-29 (Krondor), as only Copy waits for Alan.*

**Produces:** Save to Library in the menu of a right-click on a node, under Duplicate. It keeps the name it has everywhere else. How it works is in "How the Library is built" under [D60](../DECISIONS.md#d60-the-start-screen).
**Not for** a Device, a NeuroNode and the Vizlet node, as for Duplicate **(ours)**.
**Removes or replaces:** Nothing.
**Must keep working:** Duplicate. The menu on a node's name. Save to Library in Selected Node.
**Done when:** a node saved from its menu is in the Library, and there after a restart; Undo takes it back; and the user can tell that it is saved while the right pane is folded.
**Depends on:** 38.

#### 42b. Copying a node to another Vizlet: **built** 2026-12-30, to be checked by hand

*Asked for by Alan, 2026-12-29, with 42a.*

**Before:** something went to another Vizlet by way of the Library, one item at a time and without its wires.
**Produces:** Copy in the node's menu and Ctrl+C, and Paste by a right-click on empty graph and Ctrl+V, in the same Vizlet or another. What is pasted has the settings, formulas, switches and folds of what was copied, a free name, the wires between the nodes copied together, and no link to the original (D44).
**What comes along that was not selected** (Alan, 2026-12-30, [D97](../DECISIONS.md#d97-a-node-can-be-duplicated-and-a-signal-dropped-on-another-takes-its-place)): the device Signals wired into what was copied, with the device's node if the other Vizlet does not have it. An Engram, a Kinesis, a Glia or a plugin stays behind.
**Not for** a Device, a NeuroNode and the Vizlet node, as for Duplicate **(ours)**.
**Removes or replaces:** Nothing.
**Must keep working:** Ctrl+C and Ctrl+V in a text field, a formula or the Multiplier box. Duplicate. The menu on a node's name. A right-click on a pin or a wire.
**Done when:** a Synapse with its Engram, Kinesis and Glia is copied in one Vizlet and pasted into another, looks the same there, and changing one does not change the other; it follows the stick at once, in a Vizlet that had no node for that device and in one that had; one Undo takes the paste back; and it is there after a restart.
How it works is under "How copying nodes is built" in [D97](../DECISIONS.md#d97-a-node-can-be-duplicated-and-a-signal-dropped-on-another-takes-its-place).
**Depends on:** 42a.

#### 43a. Triggers: stream events that start something: **built** 2026-12-29, to be checked by hand

*Asked for by Krondor, 2026-12-29: follows, subscriptions, raids, Super Chats and the like should work as a button does and start an animation, such as a dancing hamster. Their example: a Twitch raid happens, and something the user made shows on the screen. D83 left this for later. Split in two on 2026-12-29 (Krondor): 43b picks by how much was given.*

**Before:** a Super Chat, a membership and a chat line each had a Showing, "like a held button" (D53), but it was only read by name in formulas (D83).
**Produces,** the first as Krondor answered, the rest **(ours)**:
- **A trigger is a Showing,** not a new kind of value. The Plugin node has a piece for each, which goes wherever a button goes: on a row with its Released and Pressed values, and on WHEN PRESSED.
- **The Try buttons** of the plugin's connection start it, so it can be built without a stream.
- Events that arrive together take turns, as Super Chats do (D94).

How it works is under "How a trigger is built" in [D104](../DECISIONS.md#d104-triggers-sound-and-a-plugin-that-reacts-to-an-event).
**Removes or replaces:** "A plugin's items are not wired onto a Synapse's rows" (D83, chosen for the plan), for the triggers only.
**Must keep working:** The items read by name. The plugin's one piece into the Synapse. WHEN PRESSED with buttons. An idle stream costs nothing. `starvizion-provider-api` changes only compatibly.
**Done when:** Super Chat dropped on WHEN PRESSED makes a drawing appear, light up and grow for its seconds from "Try Super Chat", with no formula typed, and it goes back by itself.
**What each platform has:** YouTube's live chat, which StarVizion reads, has Super Chats and memberships, and no follows or subscriptions. Follows, subs, raids and bits come with Twitch (32), which gets the same pieces.

**Answered by Krondor, 2026-12-29** ([D104](../DECISIONS.md#d104-triggers-sound-and-a-plugin-that-reacts-to-an-event))

1. **Triggers come first, without moving pictures.** The dancing hamster stands for any animation the user makes; nothing in StarVizion has to be one. Pictures stay out of 0.5.
2. **A trigger is on for the seconds set on the Plugin node,** probably. Krondor wants to use it before that is final.
3. **Before the templates** (29), probably.

**Depends on:** 14, 39b, 41.

#### 43b. A trigger only for some Super Chats: **built** 2026-12-29, to be checked by hand

**Before:** `superchat.tier` is a number and can be compared in a formula: `YouTubeSuperchatShowing && YouTubeSuperchatTier >= 4`. Nothing did it without typing.
**Produces:** picking on the Plugin node which tiers start the Super Chat's trigger, without a formula. One Plugin node for each pick gives a big one another drawing than a small one. And `chat.history` holds chat lines only.
**Removes or replaces:** The Super Chats in `chat.history` (D94), with the tests that expect them there.
**Must keep working:** 43a. The items read by name. Super Chats that take turns (D94). `starvizion-provider-api` changes only compatibly.
**Done when:** with only the high tiers picked, a small Super Chat starts nothing and a large one does, with no formula typed; and a Super Chat is not in the chat history, while its own items, its turn and its trigger work as before.

**Answered by Krondor, 2026-12-29** ([D104](../DECISIONS.md#d104-triggers-sound-and-a-plugin-that-reacts-to-an-event))

1. **The tiers are picked with seven small squares** in their colours under the Super Chat's Showing, all on at first, each clicked on or off.
2. **A Super Chat of a tier that is off still takes its turn,** so the author, the message and the count go on as today, and only the trigger stays off.
3. **Super Chats leave the chat history,** for everyone and without a switch ([D94](../DECISIONS.md#d94-super-chats-and-memberships-take-turns-and-super-chats-are-in-the-chat-history)). Chat can fly by fast while Super Chats queue, and the two are usually shown apart, perhaps as two Vizlets.

**Chosen while building** (*approved by Krondor, 2026-12-29*): a tier that is off turns the Super Chat's Showing off everywhere, also where a formula reads it by name.

**Found for its plan:** `amount_micros` in `stream_list.proto` is the amount as a number, but the tier compares across currencies and that does not, so it is left out. What can be picked belongs in the description, as an optional addition to
`Item` in `starvizion-provider-api`, so that Twitch can use it for bits; the pick itself goes on `PluginNode`, with one more upgrade of the database. The tiers' colours are `TIER_COLOURS` in `crates/youtube/src/feed.rs`. A Super Chat goes into the history in `ChatFeed::receive` there; the hint of `chat.history` in `description.rs` and the table in `signals-and-synapses.md` may say so too.
**Depends on:** 43a.

#### 44. Sound: split into 44a and 44b (Krondor, 2026-12-29)

*Asked for by Krondor, 2026-12-29 ([D104](../DECISIONS.md#d104-triggers-sound-and-a-plugin-that-reacts-to-an-event)): "we also do not have audio playback. We should." Its place, after 43b and before the templates, is **(ours)**, so that an alert in a template can have a sound. Krondor decided how it looks on the graph, and approved the sources ([D105](../DECISIONS.md#d105-a-sound-is-an-engram-and-its-file-is-starvizions-own-copy)).*

#### 44a. The Audio Engram: **built** 2026-12-29, to be checked by hand

**Before:** StarVizion played nothing.
**Produces:** Audio as a shape of an Engram, with a tile beside Bitmap: a file, a Volume and Listen. The file is checked and copied into the `sounds` folder. A missing or damaged one stays linked, and is said on the node and in Problems.
**Removes or replaces:** Nothing.
**Must keep working:** The Vizlet windows run as smoothly while a sound loads and plays. An idle StarVizion costs nothing. Linux and Windows.
**Done when:** a file chosen plays with Listen, also after a restart; one that is no sound is refused with the reason; and a file taken out of the folder is a Problem and not a crash, until it is put back and the Vizlet is switched on again.
**Depends on:** 4, 23a.

#### 44b. An event plays it: **built** 2026-12-29, to be checked by hand

**Before:** only Listen played an Audio. On a Synapse it did nothing.
**Produces:** a trigger on WHEN PRESSED plays the Audios on that Synapse once, together with the drawing it starts. Mute in the top bar, and an overall volume in Settings.
**Removes or replaces:** Nothing. 44a had already taken "sound" out of "Out of scope".
**Must keep working:** 43a and 43b. The Vizlet windows run as smoothly while a sound plays. An idle StarVizion costs nothing. Previews and Try it stay silent. `starvizion-provider-api` and StarCalc do not change.
**Done when:** "Try Super Chat" plays a sound together with the drawing it starts; the next one in the queue plays it again; a Vizlet that is switched off stops its sound; mute silences all of it; and it can be heard in a stream made with OBS on both systems.

How it works is under "How an event plays it" in [D105](../DECISIONS.md#d105-a-sound-is-an-engram-and-its-file-is-starvizions-own-copy).
**Depends on:** 43a, 44a.

#### 45. Turned text: **built** 2026-12-30, to be checked by hand

*Reported by Alan, 2026-12-29, with [two screenshots](../decisions/Requests-2026-12-29.md#turned-text). Its place, in round 15 after 30, is **(ours)**: it is a fault in what is built, and nothing waits for it.*

**Today:** a Text's box is worked out along the window's width, as if the Text were not turned (D57), and turned with it afterwards. At Rotation -90 in a 200 x 200 Vizlet, Position X at -80 % puts the pivot 80 pixels to the left, the box is held inside the window, so its middle is 80 pixels right of the pivot, and the turn makes that 80 pixels up. In a 30 x 200 Vizlet the words wrap at 30. With Wrap Width 0, Pivot X at 1 gives the same box as 0; only towards -1 does it change anything.
**Produces** ([D106](../DECISIONS.md#d106-turned-text-has-its-room-along-its-own-direction)): a Text turned by its own Kinesis has its box along its own direction. At -90 and 90 that is the window's height, and the pivot's place up and down is what places the box along it.
- It stops at the window's edge, as text that is not turned does (Alan, 1A).
- Its box changes only as it passes 45 degrees (Alan, 2A).
- A later Synapse turns it as one piece, without new lines (Alan, 3A).
- **The right end works as a pivot too** (Alan), also with Wrap Width 0: a needle held by its other end, whose room is on the other side of the pivot. The centre is a windmill and the left end a needle. Alan wants to try it and see.

**Removes or replaces:** "A turned Text still wraps as if it were not turned" in D57. For a Text that is not turned **(ours)**: with Wrap Width 0 and the pivot at the right end, its box is no longer the whole window but ends at its position, so that nothing jumps when it starts to turn.
**Must keep working:** Any other Text that is not turned, to the pixel. Scale, also mirrored: its words stay in the window. Alignment, Lines grow and Wrap Width. Copies wrap alike, and `OffsetX` and `OffsetY` take them past the edge. Scroll long lines, which goes along the turned Text from edge to edge **(ours)**. The templates.
**Done when:** at Rotation -90 "Pitch: 0%" reads upwards on one line in a 30 x 200 Vizlet; changing Position X moves it only sideways, in that one and in a 200 x 200 one; the same at 90; with the position in the middle, a Text turns like a windmill, and like a needle from either end, through a whole turn and with Wrap Width 0; its lines stay the same while it rocks between -45 and 45; and a later Synapse that turns it changes no line.
**For the plan of this slice:** it is all in `place_text` and `text_box` in `crates/starvizion/src/vizlet_picture.rs`, which get only the pivot's X and the window's width. `LineScroll` is in the Text's own directions already, before the turn, so it needs only other edges. No setting is added, so the database needs no upgrade.
- **The right end:** `text_box` pushes a box that starts left of the window back in, and cuts off one that ends right of it. That is why the right end gives the whole window. Cutting at both edges while Wrap Width is 0 gives the needle, but also moves a Text whose pivot is in the middle and whose position is left of it. To settle with Krondor.
- **Upside down counts too:** between 135 and 225 degrees the room in front of the pivot is on the other side, so the box needs the direction and not only which side is longer.
- Lines align starts on Centre, which leaves a gap between a needle's pivot and its words. That is as it should be: Left or Right closes it.

**Built:** as "How it is built" in D106 says. The two points above that were to settle are settled there. Scroll long goes along the Text inside its own box, not from edge to edge.

**Depends on:** 12, 20.

#### 46. Text direction: **built** 2026-12-31, to be checked by hand

*Asked for by Alan, 2026-12-29 ([the request](../decisions/Requests-2026-12-29.md#text-direction)). Its place, after 45, is **(ours)**: both need a Text's box along a direction other than the window's width.*

**Today:** a Text is horizontal. Only a Kinesis can turn it.
**Produces** ([D107](../DECISIONS.md#d107-text-has-a-direction-of-its-own)): a row **Direction** on a Text box and a Text canvas, with their other text settings: five picture buttons, and an In Synapse switch.
- **Horizontal,** the default. **Upside down** (Alan, 2026-12-30), horizontal text turned half round. **Vertical reading up,** letters turned left. **Vertical reading down,** letters turned right. **Vertical upright,** letters not turned, stacked from top to bottom.
- The room for a line of vertical text is the window's height. Wrap Width and Lines align follow the Text's own direction: reading up, Left is the bottom; reading down and upright, the top.
- Several lines are side by side: reading up, the next is to the right; reading down and upright, to the left.
- Position X moves it only sideways, and Position Y only up and down.
- It is turned in its own place: the Kinesis's pivot does not matter for that (Alan, 2026-12-30). It stops at the window's edge (Alan, 1A of 45).

**Filled in (ours). Alan is fine with it, but for the pivot, which is decided once it can be tried, and what is said of upside down, which is new:**
- Lines grow says which line stays put, as now; its options keep their names, and the arrows on its buttons turn with the direction.
- Pivot Y places the box of a vertical Text along its length and Pivot X does nothing; for a horizontal one it stays the other way round (D69). *Built so, and still open, see below.*
- Upside down: the line runs to the left and the next one is above. Left is the right side, and a line that goes by comes in at the left.
- Upright: each letter centred in its column, a space is a gap, words are kept whole where they fit.
- Scroll long lines goes along the Text: reading up a line comes in at the top, reading down and upright at the bottom. Wave moves letters across the line, so from side to side.
- A Kinesis's Rotation goes on top of the direction.
- In formulas `Direction`, with `Horizontal`, `UpsideDown`, `Up`, `Down`, `Upright`: one more setting picked from a list on an Engram (D66).

**Removes or replaces:** Nothing. "Pivot Y does nothing" for a Text (D69) holds only for a horizontal one.
**Must keep working:** Every Text there is, to the pixel. Typewriter, Fade in, Slide in, gradients, glows, faked bold and italic, on all five. Copies, each with its own direction in the Multiplier box. The Engram editor's preview and the Library's cards. Changing between Text box and Text canvas keeps the direction.
**Done when:** in a 30 x 200 Vizlet "Pitch: 0%" is on one line in each of the three vertical directions, with no Kinesis; upside down it is the horizontal text turned half round, in the same place; a long text wraps at 200 and its next line is on the right side; Left, Centre and Right are at the right end; `Direction = VizletHeight > VizletWidth ? Up : Horizontal` turns it when the window is resized; and it is there after a restart and in a duplicate.
**To decide after it is built:** what the pivot does for a vertical Text, question 1 in [Questions-for-Alan-2026-12-30.md](../decisions/Questions-for-Alan-2026-12-30.md). Krondor and Alan want to see it with both Direction and Pivot there (Krondor, 2026-12-31). It is built as A *(our pick)*: Pivot Y picks which part of a vertical Text sits at its Position. The other answer, B, is that the pivot does nothing there, so keep it easy to change to that.
**Leave room for** two settings later, an idea of Alan's: which way the line runs, and how each letter is turned. The buttons are then mixes of the two. So the drawing code takes those two and not the name of a button; the table is in D107.
**For the plan of this slice:** up and down can be laid out as now and turned by a quarter, and upside down by a half. Upright cannot: egui lays out rows only, so the letters of a laid-out line have to be put under each other, about where `lettered` in `crates/render/src/layer.rs` moves them. `scroll_lines` and `Letters::drop` move along X and Y of the row. `reach` in `vizlet_picture.rs` has to know the direction, or previews and cards cut a vertical Text off. The database needs a column, Horizontal on every Text there is.
**Depends on:** 7b, 10, 12, 45.

#### 48. No NeuroNodes: **built** 2026-12-30, to be checked by hand

*Decided by Krondor and Alan, 2026-12-30 ([D109](../DECISIONS.md#d109-no-neuronodes-drawings-go-straight-into-the-vizlet), [their chat](../decisions/NeuroNodes-2026-12-30.md)). It comes before 47, as stacking goes by the list this slice moves.*

**Before:** a drawing went into a NeuroNode, and the NeuroNode into the Vizlet node. Both had a list that is dragged into order. A NeuroNode also had a name, a Shown switch, the mark LIVE or STATIC and a card in the Library.
**Produces:** Synapses and Engrams plug straight into the Vizlet node, in one list, the top one in front.
**Removes or replaces:** the NeuroNode, with its node, "+ NeuroNode", its panel, Shown, LIVE and STATIC, and its Library card. `Graph::layers` then holds Synapses and Engrams instead of NeuroNodes. In the database, `nodes.layer` stays as it is and the table `neuronodes` goes.

**Filled in (ours), for Krondor and Alan to change:**
- **The rule for new lines stays** (D74): a new Synapse lands above the Engrams and under the other Synapses, a new Engram at the bottom. A line is dragged, pulled off and refused twice, as on a NeuroNode today.
- **Shown gets no successor:** pull the piece off, or use Visible on the Engram.
- **LIVE and STATIC go,** as they were only information.
- **Vizlets made before this are not carried over** (no conversions before the release). The database is wiped by hand, and the templates are made anew.
- **Paste** (slice 42b) puts the drawings in front in the Vizlet's list, in the order they had, and makes no node for them.

**Must keep working:** the picture of every template, to the pixel. Dragging lines, with the picture following. A sound without a drawing still plays. Duplicate, Copy and Paste, and "drawn just in front of the original". A chain of Synapses, and one Engram in several. Making, closing and copying a Cortex. Undo. An idle Vizlet still redraws nothing.
**Done when:** a Synapse and an Engram dropped on the Vizlet node are drawn at once; dragging one above the other puts it in front; both are there in that order after a restart and in a copied Vizlet; a closed Cortex whose Synapse is on the Vizlet's list still draws and shows its piece; each template opens without a NeuroNode; and nothing in the program or its texts says NeuroNode.
**For the plan of this slice:**
- **A Cortex's box finds what goes out by the wires** (`Graph::ways_out`), and a place in the Vizlet's list is not a wire. Without a change, a drawing on the list would count as plugged in nowhere. Selecting, deleting and pulling off by the box have to be looked at for the same reason.
- `is_hidden` in `runtime.rs` keeps a Synapse that only switched-off NeuroNodes show from playing sounds. Without Shown, look at what is left of it.
- The help on Glias says "nearest the NeuroNode" throughout (`glia_rows.rs`).
- Many tests build a NeuroNode only to have something drawn. Those change, and the hand-off lists them by file.
- The design docs, `README.md` and `CLAUDE.md` name NeuroNodes and are changed in this slice.

**Depends on:** 8, 42b.

#### 47. A Synapse with a size and place of its own: **built** 2026-12-30, to be checked by hand

*Asked for by Krondor, 2026-12-29 ([the request](../decisions/Requests-2026-12-29.md#a-synapse-smaller-than-the-vizlet)): "this will allow making a frame with round borders, and keep the chat text, including scrolling text within that border". Its place, right after 48 and before 30, follows Krondor and Alan's "sooner than later" of 2026-12-30. It does not wait for 45 and 46. Slice 48 took the NeuroNodes out first.*

**Before:** what a Synapse draws had the whole window. Words wrap at its edges, long lines scroll across all of it, and Position in Fit goes to them. A Wrap Width makes a chat narrower, but turns scrolling off (D69), and nothing cuts off lines above or below a frame. [Krondor's screenshot](../decisions/chat-past-its-frame-2026-12-30.png) shows a long line that runs over both sides of its frame.
**Produces** ([D108](../DECISIONS.md#d108-a-synapse-has-a-drawing-size-of-its-own)): a width, a height, an X and a Y on the Synapse, in a section of their own that folds (Alan, 2026-12-30). It is as large as the Vizlet until that is changed, never larger, and never less than 1 pixel each way (Krondor, 2026-12-29). X and Y are from the middle of the Vizlet, and it stops when its edge reaches the Vizlet's. It is always wholly inside the Vizlet (Krondor, 2026-12-30). **An anchor** says which point of the Synapse they place (Krondor, 2026-12-30): its middle, a corner or the middle of a side. That point stays where it is when the size changes, so a chat anchored at its bottom left grows up and to the right. So several Synapses can be arranged in one Vizlet, side by side or on top of each other (Krondor). Which one is in front is the order of the Vizlet's list, as now (D74, D109). Inside that area everything works as in a window of that size:
- Words wrap at its edges, and Scroll long lines goes from its one side to its other.
- Nothing it draws goes past its edges (Alan, 2026-12-30). What does is cut off: shapes, older chat lines, a line going by, a drawing that slides in, Wave, Shake and Typewriter, copies, a glow and a shadow.
- Fit goes to its edges, positions stop there, and a Grid on Fill fills it.

**No margin instead of it** (Krondor, 2026-12-30): a margin implies that everything is centred in the window, and does not let the user place things freely.

**Filled in (ours), for Krondor and Alan to change:**
- The section is "Drawing size and place", after Alan's word for it. It started folded; since slice 49 it always shows.
- Synapse Width, Synapse Height, Synapse X and Synapse Y are in it, under Vizlet Width and Vizlet Height, which stay the first two (D66). They have Fit / Pixels as a position has, start at 100 % and 0, and take Signals and formulas.
- The anchor is nine dots, as the Pivot on a Kinesis has, and starts in the middle. It is called Anchor and not Pivot, as nothing turns around it. It is a plain choice: no numbers, no In Synapse switch and no name in formulas.
- Another anchor moves the Synapse so that the new point is at X and Y, as another Pivot moves a drawing (D69). In Fit, -100 % for X and Y with the anchor at the top left is the Vizlet's top left corner.
- A formula that gives less than the smallest size gives 1 pixel.
- The size goes before the place: a Synapse that grows past the Vizlet's edge moves inwards, whatever its anchor.
- In pixels, a Vizlet made smaller than that shrinks the area with it; made larger again, the number set counts again.
- `VizletWidth` and `VizletHeight` still read the window. `SynapseWidth`, `SynapseHeight`, `SynapseX` and `SynapseY` are new.
- The Synapse's own Kinesis moves the drawings inside the area, not the area. A later Synapse moves, turns and scales it with the picture, and cuts the result at its own.
- The border is not the Synapse's: it is a Rectangle with rounded corners and an outline, in a Synapse of its own or straight into the Vizlet. The area has square corners, so it is made a little smaller than the frame.
- A gradient over the Vizlet (D103) stays over the Vizlet.

**Added by Krondor, 2026-12-30** ([with two screenshots](../decisions/Requests-2026-12-29.md#a-synapse-smaller-than-the-vizlet)):
- **The Synapse is the container of the Engrams in it.** Wrap Width at 0 says "window edge" on the Engram today (`engram_rows.rs`), and has to say whose edge it is.
- **What looks like a size of the Synapse must be one.** Vizlet Width and Vizlet Height are on it as rows with a number in a box, but are only read. W and H in its editor's PREVIEW can be changed, but are only a size to try, and nothing is saved.

**Approved by Krondor for these two, 2026-12-30:**
- Wrap Width at 0 says "Synapse edge" on an Engram that goes into a Synapse, and "Vizlet edge" on one that does not.
- The Synapse's own size and place are the first rows. The Vizlet's size becomes one plain line under them, "Vizlet 600 x 300", whose two numbers can still be dragged into a formula. This changes "always the first two property rows" in D66, which is Alan's.
- W and H in PREVIEW say that they try another size of the Vizlet. *Replaced by slice 49: they are the Synapse's own.*

**Removes or replaces:** Nothing, unless the proposal on Vizlet Width and Vizlet Height is taken. "The position stops at the Vizlet's edge" (D42, D69), and that copies, transitions and animations go past it, hold for the Synapse's edge once it is smaller, with the cut there.
**Must keep working:** Every Synapse there is, to the pixel. Two Synapses that share one Engram, each with its own size. The live preview in the Synapse editor. The arrangements for many buttons (D101), which are written with `VizletWidth`. An idle Vizlet still redraws nothing.
**Done when:** a chat history and a long scrolling line both stay inside a rounded frame, with older lines cut off at its top; a Vizlet resized smaller than the Synapse never has the Synapse go over its edge; with each of the nine anchors, that point stays in place while the size changes, until an edge is reached; a chat and a Super Chat each have a frame of their own in one Vizlet, and two that overlap follow the order of the Vizlet's list; the size and place are there after a restart, in a duplicate and from the Library; and Undo takes a change back.
**For the plan of this slice:** `drawn_layer`, `pivot_at`, `place_text`, `form` and `Slide` all take the window's size, and `Placement::of` does for Fit, so most of it is giving them the area and adding its corner. Cutting is new: a `Layer` has no edge to be cut at. egui cuts only upright boxes, so an area that a later Synapse turns needs another way, and `gpu_effects.rs` has to cut the light of a glow too. The database needs the new columns: 100 %, 0 and the anchor in the middle on every Synapse there is.
**Depends on:** 6, 9, 12, 18e, 20, 48.

#### 49. What looks like a size is the size: **built** 2026-12-30, to be checked by hand

*Asked for by Krondor, 2026-12-30, after trying slice 47 ([D110](../DECISIONS.md#d110-what-a-first-time-user-sees-has-to-work-as-it-looks)). Its place, right after 47, follows from that.*

**Before:** the Synapse's size and place were in a folded section on its node. W and H in its editor looked like them, but only tried another size of the Vizlet.
**Produces:** W, H, X and Y at PREVIEW that are the Synapse's own and take effect at once; the Synapse dragged to its place in the preview, and by its corners to its size; the four rows and the anchor always on the node; the Vizlet's size as plain words.
**Removes or replaces:** trying another size of the Vizlet in PREVIEW, and the fold of DRAWING SIZE AND PLACE.
**Must keep working:** Fit and Pixels, Signals and formulas on the four rows; the Vizlet's size in formulas; Place buttons; Close up.
**Done when:** a size typed or dragged in the editor shows at once in the Vizlet's window, stops at the Vizlet's edge, and is taken back by one Undo.
**Depends on:** 47.

#### 50a. A chat that shows at once: **built** 2026-12-30, to be checked by hand

*Asked for by Krondor, 2026-12-30 ([D110](../DECISIONS.md#d110-what-a-first-time-user-sees-has-to-work-as-it-looks)), and split from 50b the same day.*

**Today:** a Text canvas, YouTube and a Synapse wired together show nothing until something is put into the Canvas formula. The items for it are added by a drag or a double-click, which nothing says. With anything that changes before the history in the formula, such as `YouTubeChatAuthor + YouTubeChatHistory`, every message types and fades the whole text in again.
**Produces:**
- When a Text canvas and YouTube meet on a Synapse, in either order, an empty Canvas formula becomes `YouTubeChatHistory`, and History is switched on on the YouTube node.
- The Typewriter and Fade in play only for what is new in a text, also when something before it changes.
- One click puts an item into the Canvas, under the line "Click to add to the text". A drag still works. An item says what it holds.
- A new Engram has the name of its shape, and follows it until the user names it.

**Removes or replaces:** the Canvas that starts empty (D68), the double-click on an item, and "New Circle" on whatever the shape is.
**Must keep working:** a formula that is there is never changed. The templates. A history that loses its first line types only the new one (D56).
**Done when:** in a new Vizlet, a Text canvas and YouTube wired to a Synapse show the chat with nothing typed or clicked; a new message types in by itself with the author or a title before the history; and one Undo takes the formula and the switch back.
**Depends on:** 47, 49.

#### 50b. The rows of a Synapse by the node they come from: **built** 2026-12-30, to be checked by hand

*Asked for by Krondor, 2026-12-30 ([D110](../DECISIONS.md#d110-what-a-first-time-user-sees-has-to-work-as-it-looks)).*

**Today:** the rows of the Engram, the Kinesis and the Glia are one list, each in the colour of its type. Position X and Position Y are drawn as arrows, which look like width and height, and stand there also where nothing is moved.
**Produces:**
- The rows of a Synapse in groups by the node they come from, each with that node's name and the colour of its header.
- Position X and Position Y named in words, and folded at the start on a Synapse with a plugin and no device.

**Removes or replaces:** the one list of rows (D66).
**Must keep working:** "Filled only", the gradient's own group, the four rows of the size and place first, a Signal let go on any row, and what 50a does.
**Done when:** a first-time user sees on the Synapse which rows are the Engram's, and a chat Synapse has no position rows open.
**For the plan of this slice:** `synapse_rows.rs` has the rows and their order (`property_rows`), `synapse_node.rs` draws them, `graph_view.rs` makes the pins. A row can belong to several Engrams (`PropertyRow::only`).
**Depends on:** 50a.

### Stage D. Library and start screen

#### 27. Start screen: **built** 2026-12-25, to be checked by hand

**Today:** three panes with a plain list of Vizlets.
**Produces:** the layout in 1.2 with poster cards. The HoloFrames and Library columns are empty until slices 28 and 31.
**Removes or replaces:** The plain list, the Properties column, and the Library button in the bottom bar.
**Must keep working:** StarVizion asks before it deletes a Vizlet, as Render 6 planned. Turning a Vizlet on and off, opening it with a double-click, the names of new Vizlets, and which windows come back at the next start. What the Properties column was for stays reachable on the Vizlet node and the Vizlet Window tab. The ways to play (2.1).
**Done when:** a Vizlet can be made, turned on, renamed, duplicated, deleted and opened from its card, and LIBRARY and EDITOR swap in place and keep their state.
**Depends on:** 3, 26a.

#### 28. The Library: **built** 2026-12-26, to be checked by hand

**Today:** built, see "How the Library is built" in [D60](../DECISIONS.md#d60-the-start-screen).
**Produces:** saving Vizlets and nodes to the User Library, read-only templates, previews as in 1.4, filters and search, in both the start screen's column and the editor's tab. Using an item makes a copy, with the + or by dragging the card. The Cortexes filter waits for slice 35.
**Removes or replaces:** Nothing.
**Must keep working:** + Engram, + Synapse and the other buttons still make an empty new node, not a copy from the Library. Deleting something in the Library never touches a Vizlet, and the other way round.
**Done when:** a Vizlet card dragged from the Library onto the Vizlets column makes a Vizlet there, which a double-click opens in the EDITOR; an Engram card dropped there is refused with a message; changing a copy never changes the Library's item, and templates cannot be changed or deleted.
**Depends on:** 2, 3, 26, 27. One Synapse card. Cards for Kinesis, Glia and Plugin are added by slices 9, 15 and 13, whichever come after this one.

#### 29. Vizlet templates, including YouTube chat: **built** 2026-12-29, to be checked by hand

**Today:** built, see "How the template Vizlets are built" in [D60](../DECISIONS.md#d60-the-start-screen).

**Produces:** the templates that ship, in the template section of the database. YouTube chat and the throttle gauge are required. The others come from the mockup's list, plus the simpler throttle gauge, range rings and a dot grid **(ours)**. Each is built with as few nodes and wires as it can be, since people will copy how it is made.
**Removes or replaces:** Nothing.
**Must keep working:** Vizlets of the user are never changed when the templates are added or replaced.
**Done when:** the throttle gauge's I-bar is one Path and its marker goes through a Synapse; it lies down when its window is made wider than it is tall, with the triangle pointing the right way; each template works on a clean install, one that needs a device shows it as a missing device, and one that needs a plugin says so.
**Depends on:** 3b, 14, 20, 22b, 23, 24, 28, 40b (for a stick with buttons).

#### 30. New Vizlet from template: **built** 2026-12-30, to be checked by hand

**Produces:** the toolbar button and its list.
**Removes or replaces:** Nothing.
**Must keep working:** + New Vizlet still makes an empty one, whose window opens at once.
**Done when:** picking a template opens the user's own copy in the editor.
**Depends on:** 29.

#### 31. HoloFrames: split into 31a to 31e (in 0.5 since 2026-12-26, D84; talked through 2026-12-31, D113)

*Krondor and Alan had the talk this slice waited for ([D113](../DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them), [its main points](../decisions/HoloFrames-2026-12-31.md)). OFF means there is no window. Shown and hidden are about a Vizlet that is ON.*

*Split by Krondor, 2026-12-31, as too big for one session. "Must keep working" holds for all parts. 31d was split again the same day, into 31d and 31e.*

**Before 31a:** not built (Model 3). The HoloFrames column was there and empty. A Vizlet is ON or OFF only; "When to show" is saved with a Vizlet, but nothing reads it.
**Produces:**
- **HoloFrames:** making one, also by dragging its card from the Library onto the HoloFrames column; dragging Vizlets into it; turning it on and off, which turns its Vizlets on and off; its card in the Library, as Vizlets have; one or two HoloFrame templates; its export and import.
- **The HoloFrame Editor** (Krondor, 2026-12-31): similar to the Vizlet Editor, with only the Vizlets and the plugins that have show/hide triggers in it. The trigger is set there.
- **A Vizlet that can be hidden while it runs:** completely transparent and click-through, its window open with the same size and place; with a fade or motion, set on the Vizlet.
- **What a state does:** each HoloFrame passes "show" or "hide" on to its Vizlets, and one in several stays shown until all of them hide it. If it has a trigger of its own, that has to say "show" too.
- **The warning** when a Vizlet that is in a HoloFrame is deleted, which then deletes it from there too.

**Not in it:** the plugins that send the state. They come soon after the refactoring: Elite Intel, FrameShift Command, and a small one for Elite Dangerous.
**Removes or replaces:** the window kind override and the switching from one HoloFrame to another, which were only in the docs.
**Must keep working:** A Vizlet that is in no HoloFrame works as before. The user's own click-through setting. An idle Vizlet still redraws nothing, also a hidden one. Backups, and putting a Vizlet back.
**Done when:** starting a HoloFrame turns on its Vizlets, where each was last, and turning it off closes their windows, but not that of one that was on before or is in another HoloFrame that is on; two are on at once; a Vizlet in both is hidden only when both say so, proved by a test that sends the state; OBS keeps a hidden Vizlet as a source and has its picture again when it is shown; deleting a Vizlet in a HoloFrame warns and takes it out of there, and Undo brings back both; and a template makes the HoloFrame and its Vizlets.
**Depends on:** 27, 29. No other slice waits for it. In round 16 **(ours)**.

**For the plan of this slice:**
- **Settle first** the open points in D113 that belong to the part, each with our pick.
- **No plugin sends a state yet,** so 31e needs a way to try it: YouTube's and Twitch's Connected is such a state **(ours)**. `starvizion-provider-api` is public and is changed only by adding to it.
- **Window titles:** names that differ only in capitals count as different (`checked_name` in `crates/model/src/name.rs`), and a Vizlet can be called "StarVizion" as the main window is. *Done in 31d.*
- **Export** needed a file with several Vizlets. *Done in 31c.*
- **To check by hand:** a hidden Vizlet in OBS and Desktop+ on Windows (Alan), and in OBS on Linux (Krondor).

##### 31a. HoloFrames made, filled, turned on and off: **built** 2026-12-31, to be checked by hand

**Produces:** the HoloFrames column: + New HoloFrame, a card for each with its Vizlets as chips, dragging Vizlets in, renaming and deleting, on and off; the names of its HoloFrames in the question before a Vizlet is deleted; Undo; and what was on is on again after a restart.
**Done when:** as in 31, for what is in this part.
**Depends on:** 27.

##### 31b. The HoloFrame Editor: **built** 2026-12-31, to be checked by hand

**Produces:** an editor for a HoloFrame, with its Vizlets in it, and "Member of" with the list of HoloFrames in the Vizlet Window tab. No plugin has a game state yet, so there is no trigger to set until 31e.
**Done when:** a double-click on a HoloFrame's card opens its editor, a Vizlet put in or taken out there is so on the card too, and the same in the Vizlet Window tab; each is one Undo.
**Depends on:** 31a.

##### 31c. HoloFrames in the Library: **built** 2026-12-31, to be checked by hand

**Produces:** a HoloFrame saved to the Library and used from there, one or two templates, export and import, and one put back by itself from a backup.
**Done when:** a template makes the HoloFrame and its Vizlets, and an exported one is the same on another computer.
**Depends on:** 31a, 29, 36.

##### 31d. Hidden while it runs: **built** 2026-12-31, to be checked by hand

**Produces:** a HoloFrame that is ON can be hidden and shown by hand; a Vizlet that is hidden keeps its window, which is completely transparent and lets the mouse through; its fade or slide, with Try; its sounds fade with it; and window titles that cannot be the same.
**Done when:** as in 31, for hiding by hand.
**Depends on:** 31b.

##### 31e. Show/hide triggers: **built** 2026-12-31, to be checked by hand

**Produces:** a lasting state from a plugin that shows and hides: a Vizlet, set under "When to show" in the Vizlet Window tab, or a HoloFrame, set in the HoloFrame Editor, where the plugin's node goes left of the HoloFrame's. It is saved with them, also in the Library, in files and in backups.
**Settled** (Krondor, 2026-12-31): the user's Hide always wins, and a state counts once it has lasted a quarter of a second.
**Done when:** as in 31, for a state that shows and hides.
**Depends on:** 31d.

#### 32. Twitch, and combined streaming chat: split in three (in 0.5 since 2026-12-26, D84; round 15)

**Today:** there is no Twitch code in the app.
**Produces:** Twitch as a plugin that describes itself, then the Twitch chat and streaming chat templates.
**Removes or replaces:** Nothing.
**Must keep working:** YouTube, alone and beside Twitch.
**Done when:** a live Twitch line shows in the template, and the combined one shows both.
**Depends on:** 13, 29, and a decision on whether Twitch is built in. It is Krondor's to build (Alan). It starts by checking what Twitch offers now, and Alan agrees the list. No other slice waits for it.

*Krondor, 2026-12-26 (D83):* Twitch gets a plugin with its data like YouTube's, and Frameshift Command is left alone for now.
Triggers for Twitch's events, such as raids, subs, follows and bits, are talked about later (*2026-12-29: slice 43a, whose pieces they get by being a Showing*). The plugin says it can be used once,
and its names in formulas start with `Twitch`. *Krondor, 2026-12-26 (D84):* it is in 0.5, built in as YouTube is, which settles
"whether Twitch is built in" above. It goes in round 15 **(ours)**, after slice 29 that it needs.

*Split on 2026-12-30, Krondor approving it with six picks ([D111](../DECISIONS.md#d111-twitch-signed-in-with-five-kinds-of-event)).*

#### 32a. The Twitch plugin: **built** 2026-12-30, to be checked by hand

**Produces:** the Twitch icon under Input sources, its node with Chat, Cheer, Subscription, Follow, Raid and Connection, a trigger for each of the
five kinds, and Try buttons and forms for them. It works without Twitch.
**Must keep working:** YouTube, alone and beside Twitch on one Synapse.
**Done when:** a tried Twitch line shows in a Vizlet, and a Text canvas beside a Twitch node fills itself with `TwitchChatHistory`.

#### 32b. Twitch live: **built** 2026-12-30, to be checked by hand

**Produces:** signing in to Twitch from Input sources, and the channel's real events in the items of 32a.
**Must keep working:** everything of 32a without signing in. YouTube live. No secret is logged, or kept where a support bundle takes it along.
**Done when:** a live chat line, a cheer, a subscription, a follow and a raid each arrive, as far as they can be made to happen on Krondor's own channel.
**Needs first:** the Client ID of StarVizion's registration at Twitch, which Krondor has since 2026-12-30 (no Client Secret); Krondor's approval of a
WebSocket library and of a way to open the browser, both new dependencies; and where the sign-in is kept.

**What Twitch's documentation says** (read 2026-12-30; check it again when building):

- Signing in: `https://id.twitch.tv/oauth2/device` gives a code and an address with the code in it; then `https://id.twitch.tv/oauth2/token` is asked
  until the user has agreed. A Public client needs no secret. An access token lasts 4 hours; a refresh token can be used once and lasts 30 days. An
  app that stays signed in has to ask `/validate` as well.
- Events: `wss://eventsub.wss.twitch.tv/ws` with the user's token. Subscribe within 10 seconds of the Welcome; after `session_reconnect` there are 30
  seconds to move over; `max_total_cost` is 10.
- `channel.chat.message` v1 has the chat lines and, in `cheer.bits`, the cheers. `channel.chat.notification` v1 has new, renewed and gifted
  subscriptions (gifts with `total`) and raids (`viewer_count`). Both need `user:read:chat`. `channel.follow` v2 needs `moderator:read:followers`.
- A gift to many comes as one event for all and one for each viewer. Only the first is to be taken, as fifty gifts are one event (D111).

#### 32c. Twitch Chat and Streaming Chat: **built** 2026-12-30, to be checked by hand

**Produces:** the two templates, and the Streaming plugin, which has the lines of both chats in the order they came (Krondor's choice, D111).
**Done when:** a live Twitch line shows in the first, and the second shows both.
**Depends on:** 32b.

#### 33. Undo and Redo: **built** 2026-12-25, to be checked by hand

**Before:** not built (Render 7). The two arrows in the top bar were always off and did nothing. Alan expected them to work.
**Produces:** what Render 7 describes, covering everything built so far. The arrows stay lit for as long as there is something to undo or redo, also after the change has been saved.
**Removes or replaces:** Nothing.
**Must keep working:** A change is still saved by itself. Undo saves the older state again like any other change. Keys such as Ctrl+Z in a text field undo the typing there.
**Done when:** Render 7's tests pass; a deleted Vizlet comes back; and after a change has been saved and the app left alone for a minute, Undo is still lit and still undoes it.
**Depends on:** 3, 5, 8. It comes early, right after the new Engram, Synapse and NeuroNode boxes, so that Alan can test with it. The exact place is **(ours)**.

#### 36. Export and import: **built** 2026-12-30

**Before:** not built (Model 4).
**Produces:** saving a Vizlet, a Cortex, an Engram or a Synapse to a file without serial numbers, and bringing such a file in, by a button or by dropping it on the window. What comes in is always a new, separate copy, with fresh ids, and a name that is taken gets a number. A device arrives as a marked node (section 1.4).
**Removes or replaces:** Nothing.
**Must keep working:** Vizlets that are there already never change when a file is brought in.
**Done when:** a Vizlet exported on one computer opens on another with everything in it, and its marked device shows its name, model, numbers and Signal names; the file has no serial number in it; importing the same file twice gives two separate Vizlets; and a damaged file, or one from a newer version, is refused with a clear message and changes nothing.
**Since 44a:** the file has to hold the sounds of its Audio Engrams too. One coming in that is there already is not copied again, and another of the same name gets a number, as `add_sound` in `sound_folder.rs` does ([D105](../DECISIONS.md#d105-a-sound-is-an-engram-and-its-file-is-starvizions-own-copy)).
**Depends on:** 3, 3b, 28, 35.

#### 37. Backups, and putting things back: split into 37a and 37b (Krondor, 2026-12-29)

What holds for both (in 0.5 since 2026-12-26, D84; round 14 **(ours)**, as it needs only 3):

**Removes or replaces:** Nothing.
**Must keep working:** Saving goes on while a backup is made, and a flight is not disturbed.
**Depends on:** 3.

#### 37a. Making backups: built 2026-12-29

**Produces:** one a day by itself, a limit the user sets, and a button for the user's own. Each is one `.svb` file with the database and its sounds ([D78](../DECISIONS.md#d78-after-05-export-import-and-backups)). Sound files nothing uses any more are cleared up at the start.
**Done when:** a second start on the same day makes no second backup; and at the limit only the oldest automatic one goes, and the user's own ones stay.

#### 37b. Putting back: built 2026-12-29, to be checked by hand

**Before:** backups were made and listed in Settings, and nothing could be put back in the app.
**Produces:** what is in a backup, putting back one thing of it, and putting back everything.
**Done when:** one deleted Vizlet can be put back without changing the others; everything can be put back; and a damaged backup, or one from a newer version, is refused with a clear message and changes nothing.
**Depends on:** 37a.
**Approved with the plan of 37** (Krondor, 2026-12-29; the picks are ours, for Alan and Krondor to change):

- **One thing put back never changes what is there.** A deleted Vizlet comes back as itself, with its own id, switched off, and with a number if its name is taken. One that still exists comes back as a copy with a number. The same for what is in the User Library. Undo works.
- **The names of devices** are one line in the list. They replace today's names of the devices in that backup, and leave the others. Undo works.
- **Everything** asks first, and makes a backup of now, which is kept like the user's own. Undo does not cover it.
- **An older backup** is upgraded as a temporary copy, by `Database::open`. The backup itself is never changed. `Database::open` puts its copy from before the upgrade in the same folder, so give it a folder of its own.
- **A sound** put back whose name another file has gets a number (`add_sound`), and its Engram the new name.

**What 37a found for it:**

- D80 allows four things to open over the window, so this has to fit in Settings, or Krondor and Alan have to allow a fifth.
- `Database::set_aside` and `open_database` in `app.rs` do most of putting back everything. The rest of the app, such as open tabs, the pictures on cards and what waits to be read, has to be reset too.
- An entry in the zip is input from outside: take a sound's name only through `SoundFile::try_from`, and stop reading at `Sound::LARGEST`.
- An automatic backup copied into the folder from another computer counts as one of this one's, so it can be removed at the limit, and on its own day no other is made. If 37b lets the user pick a file elsewhere, that does not come up.
- The question about a damaged database could offer the newest backup. Today the user starts a new one first.

**Idea of Krondor's, 2026-12-29, not planned yet:** a check of a whole Vizlet, for anything it links to that is gone. Problems says it only for Vizlets that are on or open. Such a check would look at all of them and at the User Library, where putting back or bringing in is most likely to leave a gap.

#### 51. Packages, and a release from a tag: **built** 2026-12-31, to be checked with the first tag

*Krondor, 2026-12-31 ([D114](../DECISIONS.md#d114-packages-releases-and-updates)).*

**Before:** there are no packages. CI checks, builds and tests, and makes no files.
**Produces:** a setup `.exe` for one user on Windows and an AppImage on Linux, with StarVizion's icon and name; and a workflow that builds both from a tag `v-X.Y.Z`, signs them with our own key, and publishes them as a pre-release with their SHA-256 checksums.
**Removes or replaces:** Nothing.
**Must keep working:** CI as it is for every other push and pull request, without files. The user's data stays where it is, and is left alone by the setup and by uninstalling.
**Done when:** a tag makes a pre-release with both packages; a tag that is not the version in `Cargo.toml` stops the build; the setup installs, starts and uninstalls on Windows without an administrator (Alan); the AppImage starts on Krondor's computer and on an older and an Arch-based distribution, with a controller and sound; and both have the licence notices of third-party components.
**Depends on:** no other slice. It needs from Krondor: the signing key as a GitHub secret, with a copy in a safe place, and the tag, as Claude does not push tags.

**Settled** (Krondor, 2026-12-31): how it is built, in [D114](../DECISIONS.md#d114-packages-releases-and-updates) under "How the packages are made". A controller StarVizion may not read on Linux is slice 53.

#### 52. Updates: **built** 2026-12-31, to be checked with 0.5.1 and 0.5.2

*Krondor, 2026-12-31 ([D114](../DECISIONS.md#d114-packages-releases-and-updates)).*

**Before:** nothing looks for a new version.
**Produces:** a look for a new version at start, with a switch in Settings; a notice in the top bar with what is new and an **Update** button, which downloads, checks, replaces and starts again; and the switch "Also offer beta versions".
**Removes or replaces:** Nothing.
**Must keep working:** StarVizion without internet, which starts as fast as now and shows no error. Vizlets that are on: nothing closes them before the user clicks Update, and they are on again after it.
**Done when:** an installed version updates itself to a pre-release on both systems; with the beta switch off, it offers only what is marked as the latest; a file with a wrong signature is refused and the old version stays; a download that stops halfway changes nothing; and an older version is never offered.
**Depends on:** 51.

**For its plan:**
- What is saved has to be saved before the restart, and a file in place of the running one works differently on Windows and Linux.
- An AppImage in a folder the user may not write to: say so, with a link to the download.
- Where the notice goes and what it says, by D80 and D110.
- After it, the testers can have 0.5.

**Settled** (Krondor, 2026-12-31): how it is built, in [D114](../DECISIONS.md#d114-packages-releases-and-updates) under "How updates are built".

#### 53. A controller StarVizion may not read, on Linux: **done** 2026-12-31

*Krondor, 2026-12-31: split off 51 ([D114](../DECISIONS.md#d114-packages-releases-and-updates)).*

**Before:** a controller that systemd does not take for a joystick has no mark as one, and the user may not read it. SDL leaves it out without a word, so StarVizion shows nothing.
**Produces:** StarVizion says that it found a controller it may not read, which one, and shows the command that adds a udev rule for it.
**Removes or replaces:** Nothing.
**Must keep working:** every controller that is read now; Windows, which has no such thing.
**Done when:** a device that may not be read is named, with a command that works when it is copied; a mouse or a keyboard that may not be read, which is usual, is not.
**Depends on:** 51.

**Settled** (Krondor, 2026-12-31): how it is built, in [D114](../DECISIONS.md#d114-packages-releases-and-updates) under "How a controller that Linux does not show is named".

#### 54. Text that can be read: **done** 2026-12-31

*Krondor, 2026-12-31, after trying slice 53: the command there was in a "microscopic font", and "so is the rest of the application to be honest".*

**Before:** normal text is 13 points and small text 9, as egui has them. Small text is in about a hundred places, such as headings and the names under icons. There is no setting for it. egui's own Ctrl and + enlarges what is in the window, which nothing says, and it is forgotten at a restart.
**Produces:** small text that can be read, and a text size in Settings that is remembered.
**Removes or replaces:** Nothing.
**Must keep working:** the nodes, rows and panes at every size, with nothing cut off or on top of something else; the graph's own zoom; and what is drawn in a Vizlet's window, which is the user's own and does not follow this setting.
**Done when:** Krondor reads every pane, node and dialog on their screen without effort; a changed size is there again after a restart; and at the largest size every button can still be reached in a window of a usual size.
**Depends on:** no other slice. Best before the testers get 0.5.

**For its plan:**
- Two parts that can be told apart: how large small text is, and a size for everything. egui can enlarge the whole window (`zoom_factor`), which keeps the proportions. Larger text alone moves every row that counts on today's height.
- What Ctrl and +, - and 0 do then: change the same setting, or nothing.
- The left pane does not scroll, so larger text leaves less room for PLUGINS.
- It changes what Alan sees too, on Windows, so they are told.

**Settled** (Krondor, 2026-12-31): [D115](../DECISIONS.md#d115-small-text-is-larger-and-the-whole-application-has-a-text-size).

### Stage E. Cortexes

#### 34. Cortexes in the graph: split into 34a, 34b and 34c (Krondor, 2026-12-29)

What holds for all three:

**Removes or replaces:** The word group, in the program and in what is saved.
**Must keep working:** The drawing does not change when a Cortex is made, opened, closed or ungrouped, and neither does the order in a NeuroNode. Nodes keep their names, settings and wires.
**Depends on:** 3a, 8, 9, 13, 15. It does not need the Library, so it can move earlier.

#### 34a. Making a Cortex: built 2026-12-29

**Produces:** the rename from group to Cortex in the program; selecting nodes and making a named Cortex; its open frame, with the wires inside it shown, its name and Ungroup. Trying to include a NeuroNode or the Vizlet node is refused with a clear message.

#### 34b. The closed box: built 2026-12-29

**Produces:** opening and closing a Cortex; the closed box with its name, preview and sign of its parts; resizing it like every node (D82); a piece for every wire that crosses its edge, in on the left and out on the right, as in 1.4. Ctrl+F and "Show in graph" reach a node inside a closed one.
**Done when:** a Device, a Synapse and an Engram fold into one box and still draw through a NeuroNode; two Signals from a Device left outside get a named piece each, and two drawings going out get one each; opening it gives back the same layout; and the Synapse inside the closed Cortex plugs into another Synapse from its piece on the box, and a Kinesis there turns its drawing.
**Found in 34a:** `Cortex` has `open` and `closed_position` already, and both are saved. The box's width and height need the next numbered script. `Source::Cortex` is there, but no node is shown for it yet. Opening and closing should be no step for Undo, as folding is not (`Graph::keep_folds_of`). The preview can use `Preview` in `synapse_preview.rs`.

#### 34c. Copying a Cortex: built 2026-12-29

**Produces:** copying a Cortex within a Vizlet and to another.
**Done when:** editing a copy in another Vizlet leaves the first unchanged; and that copy does not bring the two outside Signals along, but keeps an empty place for each that takes a new one.
**Found in 34a:** the plan stores an empty place as a wire from nowhere, which `database/read.rs` cannot read. A Synapse's input that keeps its row and has no wire already is such a place for a Signal: its name and formula stay and it reads 0. Dropping a Signal on one is refused by `swap_signal` in `synapse_rows.rs`, and skipped in `synapse_node.rs`; both need a small change.
**Found in 34b:** the box's pieces at the left came from the wires alone (`Graph::ways_in` since 34c), so an empty place had none yet. It needs its own piece there, drawn dashed, with the name it had (`closed_cortex.rs`), and to take a Signal. Ctrl+D on a Cortex is refused in `duplicate.rs`, and a box has no right-click menu.
To settle: an Engram, a Kinesis or a Glia left outside, as `drop_rows_without_engram` then takes the Signals' rows off. It need not wait for Alan's answer on 42b, as D75 says what a copied Cortex takes along.
**Depends on:** 34b.

#### 35. Cortexes in the Library: **built** 2026-12-29, to be checked by hand

**Today:** built, see "How Cortexes are in the Library" in [D60](../DECISIONS.md#d60-the-start-screen).
**Found in 34c:** `WholeCortex` is a Cortex by itself with its parts, to be saved as one item with several nodes. `Document::add_whole` in `copy_paste.rs` puts one on a graph. `Copied` also has the names of what stayed behind.
**Produces:** saving a Cortex to the User Library, the Cortexes filter, its card as in 1.4, and dragging it onto a graph as a separate copy.
**Removes or replaces:** Nothing.
**Must keep working:** The Library from slice 28, with its Vizlets and nodes.
**Done when:** a throttle Cortex saved from one Vizlet works in another once a Signal is dropped on its empty place; one that has an unknown device inside it shows that device as missing, and works once another device is picked and its Signals are matched; and changing either never changes the other or the saved one.
**Depends on:** 3b, 28, 34.

## The database

*Built in slice 3 (2026-12-24) as Krondor answered the questions of section 1.6b of the plan; the answers are in
[D77](../DECISIONS.md#d77-everything-the-user-makes-is-in-one-database). The rules it keeps are in section 1.6a of the plan.*

The tables, with every column, are in `crates/model/src/database/upgrades/`: `0001__first_tables.sql`, and what later scripts
add. The database is copied before a script changes it, and the last three copies are kept. **To change them, add the
next numbered script** to `crates/model/src/database/upgrades.rs`; a script that has been released is never changed. Until
the first release the database may also be thrown away, and the hand-off note then says so before Alan starts the build.

| Table | One row is |
|---|---|
| `about`, `upgrades` | The StarVizion that wrote it and its layout number; one script that has run |
| `items` | One Vizlet, one HoloFrame, or one thing in the Library: a Vizlet, a Cortex with its nodes, or a node by itself, which is an item with one node; or one template, with its description. `about` has the number of the set of templates |
| `vizlets`, `vizlet_tags`, `windows` | What a Vizlet has besides its graph |
| `show_states` | One ticked state in the show/hide trigger of a Vizlet or a HoloFrame |
| `shown_vizlets` | One Vizlet that is on, and whether the user turned it on |
| `holoframes`, `holoframe_vizlets`, `holoframe_plugins` | One HoloFrame, whether it is on and where its node is; one Vizlet or plugin in it and where that node is |
| `pictures` | The still picture on the card of one Vizlet, or of one thing in the Library, a PNG |
| `nodes` | One node: its kind, name and place, its place among the layers, its Cortex |
| `folded_sections` | One folded section of a node |
| `wires` | One wire, with its place in the list |
| `cortexes` | One Cortex: its name, open or closed, and the place and size of its closed box. Its `number` is its id in the Vizlet |
| `device_nodes`, `device_node_signals`, `open_button_groups` | A device's node: which device, its counts and In use only; the name of one Signal in use; one open group of eight buttons |
| `replaced_devices`, `replaced_signals` | A device that was on a node before; one Signal of it with a wire, its old name, and which Signal does its job now |
| `source_fields` | What a node of that kind has |
| `synapses`, `synapse_inputs`, `synapse_objects`, `synapse_locals`, `synapse_formulas`, `synapse_rows` | A Synapse, and its lists. `synapse_rows` has the Signals on its property rows |
| `engrams`, `engram_settings`, `engram_points`, `engram_gradient_stops` | An Engram, and its lists. A shape's own setting, such as Width, is a row, because every shape has others. It has its formula, if it has one, and so has each point's X and Y. A Path's point has its bend and whether it follows a break |
| `engram_in_synapse` | One property of an Engram whose In Synapse switch is on |
| `devices`, `signal_names` | A device the user has had, with its model, name and icon; one Signal's name |

- **Deleting an item or a node deletes everything that hangs on it,** by foreign keys.
- **A Vizlet is saved whole,** in one transaction: its old rows go and its new ones come. Only a node that could not be read
  keeps its rows and wires.
- **A new kind of node** gets its own table, a word in `nodes.kind`, and a branch in `database/read.rs` and
  `database/write.rs`. A new setting is a new column. A new section that folds is a word. The compiler points out an enum value without a word
  (`database/words.rs`).

#### How export uses this later (slice 36)

*Replaced (Krondor, 2026-12-30, [D78](../DECISIONS.md#d78-after-05-export-import-and-backups)): the file is not JSON but a zip with a small database, so that a file from 1.0 can be imported in every later version, with the scripts that upgrade the user's own database. What is said below about ids, names and what is left out still holds.*

The settings are in columns now (D77), so the JSON is made from the rows. An exported file is one JSON text:

```json
{
  "starvizion": "0.6.0",
  "layout": 1,
  "item": { "kind": "vizlet", "name": "Roll Gauge", "description": "" },
  "window": { "width": 250, "height": 250, "on_top": 1 },
  "cortexes": [],
  "nodes": [
    { "id": "n1", "kind": "device", "name": "Right stick", "x": 20, "y": 20,
      "settings": { "vid": 4617, "pid": 2, "model": "Right flight stick", "signals": { "axis 1": "Roll" } } }
  ],
  "wires": [
    { "from_node": "n1", "from_port": "axis 1", "to_node": "n4", "to_port": "row PositionX", "position": 0 }
  ]
}
```

(Only the first node and wire are shown.)

- **Export** takes the item's rows from each table, except that serial numbers are left out, also the ones of old devices. Whether the Vizlet is on is left out too.
- **Import** gives everything a new id, changes the wires to match, and adds a number to a name that is taken.
- Saving to the Library, using a template and duplicating a Vizlet do the same steps without the file. They are built in slices 3 and 28, so most of export is done by then.
- The layout number tells an importing StarVizion whether to convert the file first, with the same steps that convert the database.

## What happened to the slices already planned

| Planned slice | What happens |
|---|---|
| Render 13e, waiting for Alan's check | No separate check of the box. Slice 5 replaces it |
| Render 13f | The outline and the colour picker go to slice 7, and colour property rows to slice 5. Output flyouts are dropped, since a Synapse has no outputs. The moving dashes on wires (marching ants) go to slice 26a |
| Render 5b, unplugged devices | Replaced by slice 3b. The windows no longer close |
| Render 6, Library view | Replaced by slices 27 and 28 |
| Render 7, Undo | Slice 33 |
| Render 8, Signal Simulator | After this plan. It becomes an icon under Input sources |
| Render 11, Vizlet Window and Problems | Vizlet Window goes to slice 26. Problems with "Show in graph" and Ctrl+F are slice 26b, after 26a (Alan, 2026-12-24) |
| Model 3, HoloFrames | Slice 31, saved in the database |
| Model 4, export and import | Slice 36, on top of the database. A device stays as a marked node with its information, not as an empty placeholder (slice 3b) |
| Model 6 | Names go to slice 2, version stamps to slice 3, fresh ids for a clash to slice 36 |
| Model 7 | Replaced by slice 3, the database |
| StarCalc 6 | Slice 22b |
| Synapse Copies plan | Dropped. Slice 20 has the new design |

## Out of scope

Changes to the line shapes (section 2.8), bitmap Engrams, tooltips and user documentation, the Excel-style formula helper, 3D, any action but sound (sound is slices 44a and 44b since 2026-12-29), chat read aloud (it gets a spec of its own, D105), Elite Intel and Frameshift Command plugins (slice 13 prepares for them), and pulling editors off onto another monitor (Alan wants it after 0.5).
