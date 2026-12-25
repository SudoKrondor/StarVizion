//! The right panel's Selected Node tab for a Vizlet's graph: what the selected node is, and its
//! fields to edit (`docs/ui-layout.md`, Right Panel: Selected Node). Each function edits the
//! item it is given in place; the graph editor compares it with the library's copy, keeps the
//! change and hands it to autosave.
//!
//! What the graph knows about a node (what feeds it, what it feeds, Live or Static) is worked out
//! here from the model as plain data, so it is tested without a window.

use std::collections::HashSet;
use std::num::NonZeroU16;

use eframe::egui::{self, Key, Response, RichText, TextEdit, Ui, WidgetText};
use starvizion_model::{
    DeviceNode, Endpoint, Engram, FIELD_TEXT, Graph, Library, Local, MOST_HISTORY_LINES,
    MOST_SHOWING_SECONDS, NeuroNode, NeuroNodeMode, NodeId, NodeKind, Paint, PinId, Port, Rgba,
    Shadow, SignalKind, Slots, SourceSignal, Synapse, Units, ValueType, Vizlet,
};

use crate::device_names::DeviceNames;
use crate::devices::{self, Devices};
use crate::engram_rows::{EngramRows, Place, see_through_colour_button};
use crate::fonts::SystemFonts;
use crate::pin_names;
use crate::signal_table::SignalTable;
use crate::synapse_check::{
    EngramField, FieldKind, SynapseCheck, engram_fields, engram_has, filled_slots, formula_name,
    suggest_name,
};
use crate::synapse_rows;

/// A device (D64): its name, which is the user's to give, which device it is, and what its Signals
/// feed.
pub fn device(
    ui: &mut Ui,
    node: &DeviceNode,
    feeds: &[(SignalKind, NonZeroU16, String)],
    signals: &SignalTable,
    names: &mut DeviceNames,
) {
    let devices = Devices {
        names,
        table: signals,
    };
    let mut name = devices.name(node).unwrap_or_default().to_owned();
    let status = if devices.is_connected(node) {
        "connected"
    } else {
        "not connected"
    };
    let fed: Vec<(String, String)> = feeds
        .iter()
        .map(|(kind, number, to)| (devices.piece_name(node, *kind, *number), to.clone()))
        .collect();
    kind_card(ui, "DEVICE", |ui| {
        let field = TextEdit::singleline(&mut name)
            .hint_text(&node.model)
            .desired_width(f32::INFINITY);
        if ui.add(field).changed() {
            names.adopt(node, signals);
            names.set_device_name(&node.device, signals, name);
        }
    });
    section(ui, "SOURCE", |ui| {
        let mut rows = devices::info(node).to_vec();
        rows.push(("Status", status.to_owned()));
        read_only_rows(ui, "device_source", &rows);
    });
    if !fed.is_empty() {
        section(ui, "WHAT THIS NODE FEEDS", |ui| {
            read_only_rows(ui, "device_feeds", &fed);
        });
    }
}

/// What the Signals of a device's node feed: each with the row it is on and the Synapse, in the
/// order of the Signals.
pub fn fed_by_signals(
    graph: &Graph,
    node: NodeId,
    library: &Library,
) -> Vec<(SignalKind, NonZeroU16, String)> {
    let mut feeds = Vec::new();
    for (kind, number) in graph.signals_in_use(node) {
        let from = Endpoint {
            node,
            port: Port::Signal(kind, number),
        };
        for wire in graph.wires().iter().filter(|wire| wire.from == from) {
            let synapse = graph.label(wire.to.node, library);
            let row = match (
                graph.node(wire.to.node).map(|node| &node.kind),
                wire.to.port,
            ) {
                (Some(NodeKind::Synapse(id)), Port::Pin(pin)) => library
                    .synapse(*id)
                    .and_then(|synapse| synapse_rows::input_label(synapse, pin)),
                _ => None,
            };
            let to = row.map_or(synapse.clone(), |row| format!("{row} on {synapse}"));
            feeds.push((kind, number, to));
        }
    }
    feeds
}

/// What was changed on a data source field's node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceEdit {
    /// How long a `showing` field stays true after each event.
    ShowingSeconds(std::num::NonZeroU16),
    /// How many chat lines a `history` field holds (D56).
    HistoryLines(std::num::NonZeroU8),
}

/// A data source's field (D53): where it comes from, its type, for a `showing` field how many
/// seconds it stays true after each event and for a `history` field how many lines it holds.
/// Returns what was changed.
pub fn source_signal(ui: &mut Ui, signal: &SourceSignal) -> Option<SourceEdit> {
    let source = signal
        .data_source()
        .map_or_else(|| signal.source.clone(), |source| source.name.to_owned());
    let type_text = match signal.value_type() {
        Some(ValueType::Number) => "number",
        Some(ValueType::Boolean) => "on/off",
        Some(ValueType::Color) => "colour",
        Some(ValueType::Text) => "text",
        None => "not a field StarVizion has",
    };
    kind_card(ui, "SIGNAL", |ui| {
        ui.label(RichText::new(&signal.field).monospace());
    });
    section(ui, "SOURCE", |ui| {
        read_only_rows(
            ui,
            "source_signal",
            &[
                ("From", source),
                ("Field", signal.field.clone()),
                ("Type", type_text.to_owned()),
            ],
        );
    });
    let mut changed = None;
    if signal.is_showing() {
        section(ui, "SHOWING", |ui| {
            ui.horizontal(|ui| {
                ui.label("True for");
                let mut seconds = signal.showing_seconds();
                let range = 1..=MOST_SHOWING_SECONDS;
                let edit = egui::DragValue::new(&mut seconds).range(range).suffix(" s");
                if ui.add(edit).changed() {
                    changed = std::num::NonZeroU16::new(seconds).map(SourceEdit::ShowingSeconds);
                }
                ui.label("after each event");
            });
            let seconds = signal.showing_seconds();
            if seconds >= 60 {
                ui.weak(format!("{}:{:02} minutes", seconds / 60, seconds % 60));
            }
        });
        ui.weak(
            "Like a button held down for that long, so a Synapse can show the event, then let it \
             go. Up to 10 minutes, for a Super Chat that stays on screen.",
        );
    } else if signal.is_history() {
        section(ui, "HISTORY", |ui| {
            ui.horizontal(|ui| {
                ui.label("The latest");
                let mut lines = signal.history_lines();
                let edit = egui::DragValue::new(&mut lines).range(1..=MOST_HISTORY_LINES);
                if ui.add(edit).changed() {
                    changed = std::num::NonZeroU8::new(lines).map(SourceEdit::HistoryLines);
                }
                ui.label("chat lines");
            });
        });
        ui.weak(
            "\"Author: message\", oldest first, one to a line. Wire it to a Synapse's Text with a \
             Text Engram, and set the Engram's lines to grow up, for a chat box.",
        );
    } else if signal.is_age() {
        ui.weak(
            "Seconds since the latest event, counting up to 10 minutes (600), which it also reads \
             before the first one. Good for fading or moving something after an event.",
        );
    } else {
        ui.weak("Its live value is under YouTube in Input sources.");
    }
    changed
}

/// A Synapse: its name, pins, locals, outputs and, when it takes an Engram, what it changes.
/// `check` holds the errors of the Synapse as it was before this frame's edit. `settings` names
/// the shape settings its slots can drive ([`settings_of`]), and `takes_text` whether a Text Engram
/// reaches it ([`takes_text`]).
///
/// `wired` holds the inputs something is wired into: those are named by their source
/// (`pin_names.rs`), so their name cannot be typed here.
pub fn synapse(
    ui: &mut Ui,
    synapse: &mut Synapse,
    check: &SynapseCheck,
    settings: &[String],
    takes_text: bool,
    wired: &HashSet<PinId>,
) {
    kind_card(ui, "SYNAPSE", |ui| {
        name_field(ui, &mut synapse.name);
    });
    section(ui, "INPUT PINS", |ui| input_pins(ui, synapse, check, wired));
    section(ui, "OBJECT PINS", |ui| object_pins(ui, synapse));
    section(ui, "LOCALS (SCRIPT)", |ui| locals(ui, synapse, check));
    section(ui, "OUTPUT PINS", |ui| output_pins(ui, synapse, check));
    if synapse.draws() {
        section(ui, "WHAT IT CHANGES", |ui| {
            slots(ui, &mut synapse.slots, settings, takes_text, check)
        });
    }
}

/// An Engram: what it draws, what it feeds, its look and its effects. Plain values, no StarCalc.
/// A Text's font is one of `fonts`.
pub fn engram(ui: &mut Ui, engram: &mut Engram, used_by: &[String], fonts: &SystemFonts) {
    kind_card(ui, "ENGRAM", |ui| {
        name_field(ui, &mut engram.name);
    });
    let rows = EngramRows::new(engram, Place::Panel, fonts);
    section(ui, "WHAT IT DRAWS", |ui| rows.what_it_draws(ui, engram));
    section(ui, "USED BY", |ui| {
        let feeds = if used_by.is_empty() {
            "(nothing wired)".to_owned()
        } else {
            used_by.join(", ")
        };
        read_only_rows(ui, "engram_used_by", &[("Feeds", feeds)]);
        ui.weak("One Engram can feed several Synapses. Each changes its own copy.");
    });
    section(ui, "LOOK", |ui| {
        rows.look(ui, &mut engram.look);
        if matches!(engram.look.color, Paint::Gradient(_)) {
            ui.weak("A gradient's stops are moved in the Engram editor, which comes later.");
        }
        fraction_row(ui, "Opacity", &mut engram.look.opacity);
        ui.checkbox(&mut engram.look.shown, "Visible");
    });
    section(ui, "ANCHORS", |ui| anchors(ui, engram));
    let look = &mut engram.look;
    section(ui, "EFFECTS", |ui| {
        fraction_row(ui, "Glow", &mut look.glow);
        colour_row(ui, "Glow colour", &mut look.glow_color);
        fraction_row(ui, "Edge fade", &mut look.edge_fade);
        fraction_row(ui, "Edge line", &mut look.edge_line);
        colour_row(ui, "Edge colour", &mut look.edge_color);
        ui.weak("These are base values. A Synapse's slots can change them.");
        shadow_rows(ui, &mut look.shadow);
    });
}

/// The drop shadow: on or off, how far it falls and its colour (D55).
fn shadow_rows(ui: &mut Ui, shadow: &mut Option<Shadow>) {
    let mut on = shadow.is_some();
    if ui.checkbox(&mut on, "Drop shadow").changed() {
        *shadow = on.then_some(Shadow::DEFAULT);
    }
    let Some(shadow) = shadow else {
        return;
    };
    ui.horizontal(|ui| {
        ui.label("Shadow X");
        ui.add(
            egui::DragValue::new(&mut shadow.x)
                .speed(0.25)
                .range(-100.0..=100.0),
        );
        ui.label("Y");
        ui.add(
            egui::DragValue::new(&mut shadow.y)
                .speed(0.25)
                .range(-100.0..=100.0),
        );
    });
    colour_row(ui, "Shadow colour", &mut shadow.color);
    ui.weak("Logical pixels right and down. The colour's alpha sets how dark it is.");
}

/// A NeuroNode: its name, whether it is shown, its mode and what draws on it. `mode` is `None`
/// when the graph cannot be analysed (a loop in a hand-edited file).
pub fn neuronode(
    ui: &mut Ui,
    neuronode: &mut NeuroNode,
    mode: Option<NeuroNodeMode>,
    drawn_by: Option<String>,
) {
    kind_card(ui, "NEURONODE", |ui| {
        name_field(ui, &mut neuronode.name);
    });
    section(ui, "LAYER", |ui| {
        let mode = match mode {
            Some(NeuroNodeMode::Live) => "LIVE (data reaches it)",
            Some(NeuroNodeMode::Static) => "STATIC (no data)",
            None => "unknown: the graph has a loop",
        };
        let drawn_by = drawn_by.unwrap_or_else(|| "(nothing wired)".to_owned());
        read_only_rows(
            ui,
            "neuronode_layer",
            &[("Mode", mode.to_owned()), ("Drawn by", drawn_by)],
        );
        ui.checkbox(&mut neuronode.shown, "Shown");
    });
    ui.weak(
        "A NeuroNode is a blank pane the size of the Vizlet window: whatever is wired into Draw \
         is drawn on it.",
    );
}

/// The Vizlet node's name, `name` until something is typed. `typing` keeps the text while the
/// field has the focus. Returns the text once Enter or a click elsewhere keeps it; Escape drops it.
///
/// WHY: the name is not changed on every key, because "Throttle 2" would be refused at
/// "Throttle" if another Vizlet has that name.
pub fn vizlet_name(ui: &mut Ui, name: &str, typing: &mut Option<String>) -> Option<String> {
    let mut text = typing.clone().unwrap_or_else(|| name.to_owned());
    let mut has_focus = false;
    kind_card(ui, "VIZLET", |ui| {
        has_focus = name_field(ui, &mut text).has_focus();
    });
    if has_focus {
        *typing = Some(text);
        return None;
    }
    typing.take()?;
    let dropped = ui.input(|input| input.key_pressed(Key::Escape));
    (!dropped).then_some(text)
}

/// The Vizlet node below its name: its layers, top first. Returns whether the user asked for the
/// Vizlet Window tab.
pub fn vizlet_node(ui: &mut Ui, vizlet: &Vizlet, library: &Library) -> bool {
    let graph = &vizlet.graph;
    section(ui, "LAYERS (TOP TO BOTTOM)", |ui| {
        if graph.layers().is_empty() {
            ui.weak("No layers yet: wire a NeuroNode's Layer into the Vizlet node.");
            return;
        }
        let rows: Vec<(String, String)> = graph
            .layers()
            .iter()
            .enumerate()
            .map(|(at, &node)| (format!("Layer {}", at + 1), graph.label(node, library)))
            .collect();
        read_only_rows(ui, "vizlet_layers", &rows);
    });
    ui.button("Edit the Vizlet window ➡").clicked()
}

/// The ports a Synapse edit took away from the graph: each pin it no longer has or whose type
/// changed, and its Draw output if it no longer takes an Engram. Their wires must go.
pub fn removed_ports(before: &Synapse, after: &Synapse) -> Vec<Port> {
    let pins = before
        .inputs()
        .iter()
        .map(|input| input.id())
        .chain(before.objects().iter().copied())
        .chain(before.outputs().iter().map(|output| output.id()));
    let mut ports: Vec<Port> = pins
        .filter(|&pin| before.pin(pin) != after.pin(pin))
        .map(Port::Pin)
        .collect();
    if before.draws() && !after.draws() {
        ports.push(Port::Fixed);
    }
    ports
}

/// What a Synapse's slots can read and drive on the Engrams reaching its Object pins, straight
/// or through other Synapses' Draw outputs.
pub fn fields_reaching(graph: &Graph, synapse: NodeId, library: &Library) -> Vec<EngramField> {
    engram_fields(engrams_reaching(graph, synapse, library))
}

/// Whether a Text Engram reaches the Synapse, so that its Text slot has words to drive.
pub fn takes_text(graph: &Graph, synapse: NodeId, library: &Library) -> bool {
    engrams_reaching(graph, synapse, library)
        .iter()
        .any(|engram| engram_has(FIELD_TEXT, engram))
}

/// Whether the Text slot is a formula field, or a line saying it needs a Text Engram.
fn text_slot_shown(takes_text: bool, formula: Option<&String>) -> bool {
    // WHY: a stored formula never disappears, even while no Text Engram is plugged in.
    takes_text || formula.is_some()
}

/// The fields driven by a setting slot: Fill, then each shape setting, by name.
pub fn settings_of(fields: &[EngramField]) -> Vec<String> {
    fields
        .iter()
        .filter(|field| matches!(field.kind, FieldKind::Fill | FieldKind::Setting(_)))
        .map(|field| field.kind.name().to_owned())
        .collect()
}

pub(crate) fn engrams_reaching<'a>(
    graph: &Graph,
    synapse: NodeId,
    library: &'a Library,
) -> Vec<&'a Engram> {
    let mut engrams = Vec::new();
    let mut seen = HashSet::new();
    let mut waiting = vec![synapse];
    while let Some(id) = waiting.pop() {
        // WHY: wires are checked for loops as they are added, but a hand-edited file may hold one.
        if !seen.insert(id) {
            continue;
        }
        for wire in graph.wires().iter().filter(|wire| wire.to.node == id) {
            let Some(from) = graph.node(wire.from.node) else {
                continue;
            };
            match from.kind {
                NodeKind::Engram(item) => engrams.extend(library.engram(item)),
                NodeKind::Synapse(_) if wire.from.port == Port::Fixed => waiting.push(from.id),
                _ => {}
            }
        }
    }
    engrams
}

/// What a node's fixed output feeds in this graph, by name: the Synapses an Engram feeds.
pub fn fed_by(graph: &Graph, node: NodeId, library: &Library) -> Vec<String> {
    graph
        .wires()
        .iter()
        .filter(|wire| wire.from.node == node && wire.from.port == Port::Fixed)
        .map(|wire| graph.label(wire.to.node, library))
        .collect()
}

/// What is wired into a node's fixed input, by name: what draws on a NeuroNode.
pub fn feeding(graph: &Graph, node: NodeId, library: &Library) -> Option<String> {
    graph
        .wires()
        .iter()
        .find(|wire| wire.to.node == node && wire.to.port == Port::Fixed)
        .map(|wire| graph.label(wire.from.node, library))
}

fn input_pins(ui: &mut Ui, synapse: &mut Synapse, check: &SynapseCheck, wired: &HashSet<PinId>) {
    let ids: Vec<PinId> = synapse.inputs().iter().map(|input| input.id()).collect();
    let mut removed = None;
    let mut rename = None;
    for (index, id) in ids.into_iter().enumerate() {
        let errors = check.inputs.get(index);
        let input = synapse.input_mut(id).expect("listed from this Synapse");
        ui.push_id(("input", id), |ui| {
            ui.horizontal(|ui| {
                if wired.contains(&id) {
                    ui.add_sized(
                        [110.0, 18.0],
                        egui::Label::new(RichText::new(&input.name).monospace()),
                    )
                    .on_hover_text(
                        "Named by what is wired in. Rename that (a Signal on its \
                             device's node, or the other Synapse's output) and this name follows.",
                    );
                } else if let Some(typed) = committed_name(ui, &input.name, 110.0) {
                    rename = Some((id, typed));
                }
                let before = input.value_type;
                type_choice(ui, &mut input.value_type);
                if input.value_type != before {
                    input.default = input.value_type.default_literal().to_owned();
                }
                if remove_button(ui) {
                    removed = Some(id);
                }
            });
            ui.horizontal(|ui| {
                ui.weak("default");
                code_field(ui, &mut input.default, f32::INFINITY);
            });
            if let Some(errors) = errors {
                error_line(ui, errors.name.as_ref());
                error_line(ui, errors.default.as_ref());
            }
        });
    }
    if let Some((id, typed)) = rename {
        rename_input(synapse, id, &typed);
    }
    if let Some(id) = removed {
        synapse.remove_pin(id);
    }
    if ui.button("+ add input").clicked() {
        let label = format!("In {}", synapse.inputs().len() + 1);
        let name = suggest_name(&label, synapse);
        synapse.add_input(&name, ValueType::Number);
    }
}

/// Renames an unwired input to `typed`, as a StarCalc name, and every formula that reads it. A
/// name in use gets a number (`suggest_name`); one with nothing usable in it is ignored.
pub(crate) fn rename_input(synapse: &mut Synapse, id: PinId, typed: &str) {
    let Some(old) = synapse.inputs().iter().find(|input| input.id() == id) else {
        return;
    };
    let old = old.name.clone();
    if formula_name(typed).is_empty() || formula_name(typed) == old {
        return;
    }
    let new = suggest_name(typed, synapse);
    if let Some(input) = synapse.input_mut(id) {
        input.name.clone_from(&new);
    }
    pin_names::rename_in_formulas(synapse, &[(old.as_str(), new.as_str())]);
}

/// A name field that hands back what was typed only when the user is done: Enter or a click
/// elsewhere. Escape puts the name back. Renaming on every keystroke would rename formulas
/// through every half-typed name on the way.
fn committed_name(ui: &mut Ui, current: &str, width: f32) -> Option<String> {
    let id = ui.make_persistent_id("name_being_typed");
    let mut text = ui
        .data_mut(|data| data.get_temp::<String>(id))
        .unwrap_or_else(|| current.to_owned());
    let response = ui.add(
        TextEdit::singleline(&mut text)
            .code_editor()
            .desired_width(width),
    );
    if response.has_focus() {
        ui.data_mut(|data| data.insert_temp(id, text));
        return None;
    }
    ui.data_mut(|data| data.remove::<String>(id));
    let escaped = ui.input(|input| input.key_pressed(egui::Key::Escape));
    (response.lost_focus() && !escaped && text != current).then_some(text)
}

fn object_pins(ui: &mut Ui, synapse: &mut Synapse) {
    let mut removed = None;
    for (index, &id) in synapse.objects().iter().enumerate() {
        ui.push_id(("object", id), |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("Object {}", index + 1));
                if index == 0 && synapse.objects().len() > 1 {
                    ui.weak("(drawn on top)");
                }
                if remove_button(ui) {
                    removed = Some(id);
                }
            });
        });
    }
    if let Some(id) = removed {
        synapse.remove_pin(id);
    }
    if synapse.objects().is_empty() {
        ui.weak("No Object pins: this Synapse changes no Engram and has no Draw output.");
    }
    if ui.button("+ add Object").clicked() {
        synapse.add_object();
    }
}

fn locals(ui: &mut Ui, synapse: &mut Synapse, check: &SynapseCheck) {
    let mut removed = None;
    for (index, local) in synapse.locals.iter_mut().enumerate() {
        let error = check.locals.get(index).and_then(Option::as_ref);
        ui.push_id(("local", index), |ui| {
            ui.horizontal(|ui| {
                code_field(ui, &mut local.name, 70.0);
                ui.label("=");
                // WHY: the × first, from the right, so the formula takes exactly the width left.
                // Guessing the ×'s width made the row a little wider than the panel, and a
                // resizable panel widens to fit what it holds, so it grew every frame.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if remove_button(ui) {
                        removed = Some(index);
                    }
                    code_field(ui, &mut local.expression, ui.available_width());
                });
            });
            error_line(ui, error);
        });
    }
    if let Some(index) = removed {
        synapse.locals.remove(index);
    }
    if ui.button("+ add local").clicked() {
        let name = suggest_name("local", synapse);
        synapse.locals.push(Local {
            name,
            expression: "0".to_owned(),
        });
    }
    ui.weak("Each local can use the inputs and the locals above it.");
}

fn output_pins(ui: &mut Ui, synapse: &mut Synapse, check: &SynapseCheck) {
    let ids: Vec<PinId> = synapse.outputs().iter().map(|output| output.id()).collect();
    let mut removed = None;
    for (index, id) in ids.into_iter().enumerate() {
        let error = check.outputs.get(index).and_then(Option::as_ref);
        let output = synapse.output_mut(id).expect("listed from this Synapse");
        ui.push_id(("output", id), |ui| {
            ui.horizontal(|ui| {
                // WHY: an output's name is the name the next Synapse's input reads, so it is a
                // StarCalc name too (Alan's 13b answer 3A).
                if let Some(typed) = committed_name(ui, &output.name, 110.0) {
                    let name = formula_name(&typed);
                    if !name.is_empty() {
                        output.name = name;
                    }
                }
                type_choice(ui, &mut output.value_type);
                if remove_button(ui) {
                    removed = Some(id);
                }
            });
            ui.horizontal(|ui| {
                ui.label("=");
                code_field(ui, &mut output.expression, f32::INFINITY);
            });
            error_line(ui, error);
        });
    }
    if let Some(id) = removed {
        synapse.remove_pin(id);
    }
    if ui.button("+ add output").clicked() {
        let label = format!("Out{}", synapse.outputs().len() + 1);
        synapse.add_output(&label, ValueType::Number, "0");
    }
}

/// One formula field per slot, blank keeping the Engram's value; X and Y with their Units; Text
/// only with a Text Engram, else a line saying so. Then a field per shape setting in `settings`,
/// and for any other setting slot that holds a formula, so a stored formula never disappears. A
/// slot's error shows on the row below it.
fn slots(
    ui: &mut Ui,
    slots: &mut Slots,
    settings: &[String],
    takes_text: bool,
    check: &SynapseCheck,
) {
    let errors: Vec<(String, String)> = filled_slots(slots)
        .into_iter()
        .zip(&check.slots)
        .filter_map(|((name, _), error)| Some((name.to_owned(), error.as_ref()?.to_string())))
        .collect();
    let error_row = |ui: &mut Ui, slot: &str| {
        for (_, error) in errors.iter().filter(|(name, _)| name == slot) {
            ui.label("");
            error_line(ui, Some(error));
            ui.end_row();
        }
    };
    // WHY: a grid gives a field only last frame's column width, so a field asking for all the
    // room stays as narrow as it first was; each is given the room left after the labels.
    let spacing = ui.spacing().item_spacing.x;
    let labels = widest(ui, ["Rotation", "Opacity", "Colour"], egui::TextStyle::Body);
    let width = (ui.available_width() - labels - UNITS_WIDTH - 2.0 * spacing).max(MIN_FIELD_WIDTH);
    egui::Grid::new("slots").num_columns(3).show(ui, |ui| {
        position_row(ui, "X", &mut slots.x, &mut slots.x_units, width);
        error_row(ui, "X");
        position_row(ui, "Y", &mut slots.y, &mut slots.y_units, width);
        error_row(ui, "Y");
        for (label, slot) in [
            ("Rotation", &mut slots.rotation),
            ("Colour", &mut slots.color),
            ("Glow", &mut slots.glow),
            ("Opacity", &mut slots.opacity),
        ] {
            ui.label(label);
            formula_field(ui, slot, width);
            ui.end_row();
            error_row(ui, label);
        }
        ui.label("Text");
        if text_slot_shown(takes_text, slots.text.as_ref()) {
            formula_field(ui, &mut slots.text, width);
        } else {
            ui.weak("only a Text Engram draws words: drop one on \"drop an Engram here\"");
        }
        ui.end_row();
        error_row(ui, "Text");
    });
    ui.weak("SHAPE SETTINGS");
    let stored = slots
        .settings
        .iter()
        .map(|slot| slot.name.clone())
        .filter(|name| !settings.contains(name));
    let names: Vec<String> = settings.iter().cloned().chain(stored).collect();
    let labels = widest(
        ui,
        names.iter().map(String::as_str),
        egui::TextStyle::Monospace,
    );
    let width = (ui.available_width() - labels - spacing).max(MIN_FIELD_WIDTH);
    egui::Grid::new("setting_slots")
        .num_columns(2)
        .show(ui, |ui| {
            for name in names {
                ui.monospace(&name);
                let mut formula = slots.setting(&name).map(str::to_owned);
                if formula_field(ui, &mut formula, width) {
                    slots.set_setting(&name, formula.as_deref().unwrap_or_default());
                }
                ui.end_row();
                error_row(ui, &name);
            }
        });
    ui.weak(
        "Each slot is a StarCalc formula. Blank keeps the Engram's own value. X goes right and Y \
         goes down from the centre, and both stop at the window's edge. A setting reaches only the Engrams whose shape has it.",
    );
}

/// How wide the Fit / Pixels choice beside X and Y is.
const UNITS_WIDTH: f32 = 90.0;

/// The narrowest a formula field gets in a narrow panel, which then scrolls.
const MIN_FIELD_WIDTH: f32 = 120.0;

/// How wide the widest of `labels` is in `style`.
fn widest<'a>(ui: &Ui, labels: impl IntoIterator<Item = &'a str>, style: egui::TextStyle) -> f32 {
    let font = style.resolve(ui.style());
    let color = ui.visuals().text_color();
    labels
        .into_iter()
        .map(|label| {
            let galley = ui
                .painter()
                .layout_no_wrap(label.to_owned(), font.clone(), color);
            galley.size().x
        })
        .fold(0.0, f32::max)
}

fn position_row(
    ui: &mut Ui,
    label: &str,
    slot: &mut Option<String>,
    units: &mut Units,
    width: f32,
) {
    ui.label(label);
    formula_field(ui, slot, width);
    egui::ComboBox::from_id_salt(label)
        .width(UNITS_WIDTH)
        .selected_text(units_label(*units))
        .show_ui(ui, |ui| {
            for choice in [Units::Fit, Units::Pixels] {
                ui.selectable_value(units, choice, units_label(choice));
            }
        });
    ui.end_row();
}

fn units_label(units: Units) -> &'static str {
    match units {
        Units::Fit => "Fit",
        Units::Pixels => "Pixels",
    }
}

/// A slot's formula field, `width` wide; blank stores `None`. Returns whether it changed.
fn formula_field(ui: &mut Ui, slot: &mut Option<String>, width: f32) -> bool {
    let mut text = slot.clone().unwrap_or_default();
    let field = TextEdit::singleline(&mut text)
        .code_editor()
        .hint_text("keeps Engram value")
        // WHY: a grid cell caps the desired width at last frame's column; a minimum is kept.
        .min_size(egui::vec2(width, 0.0))
        .desired_width(width);
    let changed = ui.add(field).changed();
    if changed {
        *slot = (!text.trim().is_empty()).then_some(text);
    }
    changed
}

/// Where the shape grows from and turns around, as X and Y on its box (−1..1).
fn anchors(ui: &mut Ui, engram: &Engram) {
    let at = |anchor: starvizion_model::Anchor| format!("{}, {}", anchor.x(), anchor.y());
    let pivot = match engram.anchors.pivot {
        Some(pivot) => at(pivot),
        None => "follows the size anchor".to_owned(),
    };
    read_only_rows(
        ui,
        "engram_anchors",
        &[
            ("Size anchor", at(engram.anchors.size)),
            ("Rotation pivot", pivot),
        ],
    );
    ui.weak("Anchors are picked on a 9-dot grid in the Engram editor, which comes later.");
}

/// The header of the panel: what kind of node it is, then its name.
fn kind_card(ui: &mut Ui, kind: &str, name: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(kind).small().strong());
        name(ui);
    });
    ui.separator();
}

fn name_field(ui: &mut Ui, name: &mut String) -> Response {
    ui.add(TextEdit::singleline(name).desired_width(f32::INFINITY))
}

fn section(ui: &mut Ui, title: &str, contents: impl FnOnce(&mut Ui)) {
    egui::CollapsingHeader::new(title)
        .default_open(true)
        .show(ui, contents);
}

fn read_only_rows(ui: &mut Ui, id: &str, rows: &[(impl Into<WidgetText> + Clone, String)]) {
    egui::Grid::new(id).num_columns(2).show(ui, |ui| {
        for (label, value) in rows {
            ui.label(label.clone());
            ui.weak(value);
            ui.end_row();
        }
    });
}

fn code_field(ui: &mut Ui, text: &mut String, width: f32) {
    ui.add(
        TextEdit::singleline(text)
            .code_editor()
            .desired_width(width),
    );
}

fn type_choice(ui: &mut Ui, value_type: &mut ValueType) {
    egui::ComboBox::from_id_salt("type")
        .width(80.0)
        .selected_text(type_label(*value_type))
        .show_ui(ui, |ui| {
            for choice in [
                ValueType::Number,
                ValueType::Boolean,
                ValueType::Color,
                ValueType::Text,
            ] {
                ui.selectable_value(value_type, choice, type_label(choice));
            }
        });
}

fn type_label(value_type: ValueType) -> &'static str {
    match value_type {
        ValueType::Number => "number",
        ValueType::Boolean => "on/off",
        ValueType::Color => "colour",
        ValueType::Text => "text",
    }
}

fn remove_button(ui: &mut Ui) -> bool {
    ui.small_button("×").on_hover_text("Remove").clicked()
}

fn error_line(ui: &mut Ui, error: Option<&impl ToString>) {
    if let Some(error) = error {
        ui.colored_label(
            ui.visuals().error_fg_color,
            format!("✖ {}", error.to_string()),
        );
    }
}

fn fraction_row(ui: &mut Ui, label: &str, value: &mut f64) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::Slider::new(value, 0.0..=1.0));
    });
}

fn colour_row(ui: &mut Ui, label: &str, color: &mut Rgba) {
    ui.horizontal(|ui| {
        ui.label(label);
        see_through_colour_button(ui, color);
    });
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Pos2, RawInput, Rect, Vec2};
    use starvizion_model::{Endpoint, GraphPosition, Look, Preset};

    use super::*;
    use crate::editor_view::{self, EditorPart, PanelWidths};
    use crate::shell::Shell;

    #[test]
    fn the_formula_fields_take_the_width_of_the_panel() {
        let context = egui::Context::default();
        let mut filled = Slots::default();
        let check = SynapseCheck::default();
        let settings = vec!["TypeWriterSpeed".to_owned()];
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 900.0));
        // WHY: a grid settles its columns over passes; a field must be wide from the second on.
        for _ in 0..3 {
            let input = RawInput {
                screen_rect: Some(screen),
                ..RawInput::default()
            };
            let mut output = context.run_ui(input, |ui| {
                slots(ui, &mut filled, &settings, true, &check);
            });
            output.textures_delta.clear();
        }
        let fields: Vec<Rect> = context.viewport(|viewport| {
            let widgets = &viewport.prev_pass.widgets;
            let layers: Vec<_> = widgets.layer_ids().collect();
            layers
                .into_iter()
                .flat_map(|layer| widgets.get_layer(layer))
                .filter(|widget| widget.sense.senses_drag() && widget.sense.is_focusable())
                .map(|widget| widget.rect)
                .collect()
        });
        assert_eq!(
            fields.len(),
            8,
            "X, Y, Rotation, Colour, Glow, Opacity, Text, a setting"
        );
        for field in &fields {
            assert!(field.width() > 200.0, "too narrow: {field:?}");
            assert!(field.right() <= 400.0, "wider than the panel: {field:?}");
        }
    }

    #[test]
    fn the_text_slot_is_a_field_with_a_text_engram_or_a_formula_kept() {
        let mut graph = Graph::default();
        let mut library = Library::default();
        let mut synapse = Synapse::new("Chat");
        let objects = [synapse.add_object(), synapse.add_object()];
        let kind = NodeKind::Synapse(synapse.id());
        library.insert_synapse(synapse);
        let at = GraphPosition::default();
        let node = graph.add_node(kind, at, &library).unwrap();
        let mut plug = |preset: &str, object: PinId| {
            let look = Look::solid(Rgba::WHITE);
            let engram = Engram::new(preset, Preset::named(preset).unwrap(), look);
            let kind = NodeKind::Engram(engram.id());
            library.insert_engram(engram);
            let from = graph.add_node(kind, at, &library).unwrap();
            let fixed = Endpoint {
                node: from,
                port: Port::Fixed,
            };
            let to = Endpoint {
                node,
                port: Port::Pin(object),
            };
            graph.connect(fixed, to, &library).unwrap();
            takes_text(&graph, node, &library)
        };

        let with_rectangle = plug("Rectangle", objects[0]);
        assert!(!with_rectangle);
        assert!(!text_slot_shown(with_rectangle, None));
        let kept = "ChatMessage".to_owned();
        assert!(text_slot_shown(with_rectangle, Some(&kept)));
        assert!(
            plug("Text", objects[1]),
            "a Text Engram beside the Rectangle"
        );
    }

    #[test]
    fn renaming_an_unwired_input_renames_its_formulas() {
        let mut synapse = Synapse::new("Hand named");
        let x = synapse.add_input("In1", ValueType::Number);
        synapse.add_input("Taken", ValueType::Number);
        synapse.add_object();
        synapse.slots.x = Some("In1 * 2".to_owned());

        rename_input(&mut synapse, x, "stick x");
        assert_eq!(synapse.inputs()[0].name, "StickX");
        assert_eq!(synapse.slots.x.as_deref(), Some("StickX * 2"));

        rename_input(&mut synapse, x, "Taken");
        assert_eq!(synapse.inputs()[0].name, "Taken_2");
        assert_eq!(synapse.slots.x.as_deref(), Some("Taken_2 * 2"));

        rename_input(&mut synapse, x, "  ");
        assert_eq!(
            synapse.inputs()[0].name,
            "Taken_2",
            "nothing usable is ignored"
        );
    }

    /// Alan saw the Selected Node panel grow until it covered the graph once a Synapse had a
    /// local: the row was wider than the panel, and the panel widened to fit it every frame.
    #[test]
    fn a_local_fits_the_panel_and_never_widens_it() {
        let mut synapse = Synapse::new("Sensory");
        synapse.add_input("Axis1", ValueType::Number);
        synapse.locals.push(Local {
            name: "local".to_owned(),
            expression: "Axis1 * 2".to_owned(),
        });
        let (_, check) = crate::synapse_check::build(&synapse, &[]);
        let context = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0));
        let mut widths = Vec::new();
        for _ in 0..20 {
            let input = RawInput {
                screen_rect: Some(screen),
                ..RawInput::default()
            };
            let mut output = context.run_ui(input, |ui| {
                let mut shell = Shell::default();
                shell.right_folded = false;
                let mut panes = PanelWidths::default();
                editor_view::show(ui, None, &mut shell, &mut panes, |ui, part| {
                    if part == EditorPart::SelectedNode {
                        widths.push(ui.max_rect().width());
                        locals(ui, &mut synapse, &check);
                    }
                });
            });
            output.textures_delta.clear();
        }
        let first = widths[0];
        assert!(widths.iter().all(|&width| width == first), "{widths:?}");
        assert!(first < 400.0, "{widths:?}");
    }

    #[test]
    fn removed_and_retyped_pins_lose_their_wires_and_renamed_ones_keep_them() {
        let mut before = Synapse::new("Edited");
        let x = before.add_input("x", ValueType::Number);
        let y = before.add_input("y", ValueType::Number);
        let object = before.add_object();
        let out = before.add_output("Out", ValueType::Number, "x");
        let mut after = before.clone();
        after.input_mut(x).unwrap().name = "Stick X".to_owned();
        after.input_mut(y).unwrap().value_type = ValueType::Boolean;
        after.remove_pin(out);
        assert_eq!(
            removed_ports(&before, &after),
            [Port::Pin(y), Port::Pin(out)]
        );

        after.remove_pin(object);
        assert_eq!(
            removed_ports(&before, &after),
            [Port::Pin(y), Port::Pin(object), Port::Pin(out), Port::Fixed]
        );
    }

    /// A Bar into one Synapse whose Draw goes into a second; a Circle into a third.
    #[test]
    fn an_engrams_settings_reach_a_synapse_straight_or_through_a_draw_chain() {
        let mut library = Library::default();
        let mut graph = Graph::default();
        let mut add = |kind, library: &Library| {
            graph
                .add_node(kind, GraphPosition::default(), library)
                .unwrap()
        };
        let engram = |preset| {
            Engram::new(
                preset,
                Preset::named(preset).unwrap(),
                Look::solid(Rgba::WHITE),
            )
        };
        let (bar, circle) = (engram("Bar"), engram("Star"));
        let synapses: Vec<Synapse> = (0..3)
            .map(|n| {
                let mut synapse = Synapse::new(&format!("S{n}"));
                synapse.add_object();
                synapse
            })
            .collect();
        let objects: Vec<PinId> = synapses.iter().map(|s| s.objects()[0]).collect();
        let bar_node = add(NodeKind::Engram(bar.id()), &library);
        let circle_node = add(NodeKind::Engram(circle.id()), &library);
        let nodes: Vec<NodeId> = synapses
            .iter()
            .map(|synapse| add(NodeKind::Synapse(synapse.id()), &library))
            .collect();
        library.insert_engram(bar);
        library.insert_engram(circle);
        for synapse in synapses {
            library.insert_synapse(synapse);
        }
        let fixed = |node| Endpoint {
            node,
            port: Port::Fixed,
        };
        let object = |at: usize| Endpoint {
            node: nodes[at],
            port: Port::Pin(objects[at]),
        };
        for (from, to) in [
            (fixed(bar_node), object(0)),
            (fixed(nodes[0]), object(1)),
            (fixed(circle_node), object(2)),
        ] {
            graph.connect(from, to, &library).unwrap();
        }

        let rectangle = ["Fill", "Width", "Height", "RoundedCorners", "CornerRadius"];
        let settings = |node| settings_of(&fields_reaching(&graph, node, &library));
        assert_eq!(settings(nodes[0]), rectangle);
        assert_eq!(settings(nodes[1]), rectangle);
        assert_eq!(
            settings(nodes[2]),
            [
                "Fill",
                "PointCount",
                "OuterRadius",
                "InnerRadius",
                "StartAngle"
            ]
        );
        assert_eq!(fed_by(&graph, bar_node, &library), ["S0"]);
        assert_eq!(feeding(&graph, nodes[2], &library), None);
    }
}
