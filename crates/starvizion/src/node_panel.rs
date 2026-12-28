//! The right panel's Selected Node tab for a Vizlet's graph: what the selected node is, and its
//! fields to edit (`docs/ui-layout.md`, Right Panel: Selected Node). Each function edits the
//! item it is given in place; the graph editor compares it with the library's copy, keeps the
//! change and hands it to autosave.
//!
//! What the graph knows about a node (what feeds it, what it feeds, Live or Static) is worked out
//! here from the model as plain data, so it is tested without a window.

use std::collections::HashSet;
use std::num::NonZeroU16;

use eframe::egui::{self, Id, Key, Response, RichText, TextEdit, Ui, WidgetText};
use starvizion_model::{
    Copies, DeviceIdentity, DeviceNode, Endpoint, Engram, FIELD_GLOW, Glia, Graph,
    KINESIS_PROPERTIES, Kinesis, Library, Local, NeuroNode, NeuroNodeMode, NodeId, NodeKind,
    PluginNode, Port, Rgba, SignalKind, Slots, Synapse, Vizlet, is_glia_property,
};
use starvizion_starcalc::VizletSize;

use crate::colour_picker;
use crate::device_names::DeviceNames;
use crate::devices::{self, Devices};
use crate::engram_rows::{EngramRows, Place};
use crate::fonts::SystemFonts;
use crate::glia_rows::GliaRows;
use crate::graph_editor::{copies_box, plugin_node, units_button};
use crate::kinesis_rows::KinesisRows;
use crate::multiplier::Status;
use crate::plugins::Plugin;
use crate::signal_table::SignalTable;
use crate::synapse_check::{
    EngramField, PluggedNodes, SynapseCheck, engram_fields, filled_slots, suggest_name,
};
use crate::synapse_rows;

/// A device (D64): its name, which is the user's to give, which device it is, and what its Signals
/// feed. `waiting` of its old Signals are still to match, which is done on its node (D65).
pub fn device(
    ui: &mut Ui,
    node: &DeviceNode,
    feeds: &[(SignalKind, NonZeroU16, String)],
    waiting: usize,
    (signals, names, on_graph): (&SignalTable, &mut DeviceNames, &[DeviceIdentity]),
) {
    let devices = Devices {
        names,
        table: signals,
        on_graph,
    };
    let title = devices.title(node);
    let mut name = devices.name(node).unwrap_or_default().to_owned();
    let known_as = devices.known_as(node).cloned();
    let status = devices.presence(node).word().unwrap_or("connected");
    let fed: Vec<(String, String)> = feeds
        .iter()
        .map(|(kind, number, to)| (devices.piece_name(node, *kind, *number), to.clone()))
        .collect();
    kind_card(ui, "DEVICE", |ui| {
        let Some(device) = known_as else {
            ui.label(RichText::new(title).strong());
            return;
        };
        let field = TextEdit::singleline(&mut name)
            .hint_text(&node.model)
            .desired_width(f32::INFINITY);
        if ui.add(field).changed() {
            names.set_device_name(&device, signals, name);
        }
    });
    section(ui, "SOURCE", |ui| {
        let mut rows = devices::info(node).to_vec();
        rows.push(("Status", status.to_owned()));
        if waiting > 0 {
            rows.push(("Signals", format!("{waiting} to match")));
        }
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
        let wires = graph.wires().iter();
        for wire in wires.filter(|wire| graph.current(wire.from) == from) {
            feeds.push((kind, number, row_fed(graph, library, wire.to)));
        }
    }
    feeds
}

/// The input `to` by what it is for: the row it is on and the Synapse.
pub fn row_fed(graph: &Graph, library: &Library, to: Endpoint) -> String {
    let synapse = graph.label(to.node, library);
    let row = match (graph.node(to.node).map(|node| &node.kind), to.port) {
        (Some(NodeKind::Synapse(id)), Port::Pin(pin)) => library
            .synapse(*id)
            .and_then(|synapse| synapse_rows::input_label(synapse, pin)),
        _ => None,
    };
    match row {
        Some(row) => format!("{row} on {synapse}"),
        None => synapse,
    }
}

/// A Plugin node (D83): which plugin and version, then the same groups and rows as on the node,
/// where `node`'s switches, numbers and folds are changed. `plugin` is `None` while StarVizion
/// does not have the plugin; `place` is what the ids of the rows are under.
pub fn plugin(ui: &mut Ui, node: &mut PluginNode, plugin: Option<&dyn Plugin>, place: Id) {
    kind_card(ui, "PLUGIN", |ui| {
        ui.label(RichText::new(&node.name).strong());
    });
    let Some(plugin) = plugin else {
        plugin_node::not_installed(ui, node);
        return;
    };
    let description = plugin.description();
    let rows = [
        ("Plugin", description.name.clone()),
        ("Version", description.version.clone()),
    ];
    section(ui, "PLUGIN", |ui| read_only_rows(ui, "plugin_node", &rows));
    plugin_node::groups(ui, place, plugin, node);
}

/// A Synapse: its name, its Variables and, when it takes an Engram, what it changes.
/// `check` holds the errors of the Synapse as it was before this frame's edit, `copies` what its
/// Multiplier box gives, and `taken` the
/// properties its Kinesis and its Engrams let it change ([`properties_taken`]). `kinesis`
/// is the one plugged in, whose Fit or Pixels is changed here too, and `glia` the Glia plugged in.
/// `size` is the Vizlet's.
pub fn synapse(
    ui: &mut Ui,
    synapse: &mut Synapse,
    (kinesis, glia): (Option<&mut Kinesis>, Option<&Glia>),
    (check, copies): (&SynapseCheck, &Status),
    taken: &[String],
    size: VizletSize,
) {
    kind_card(ui, "SYNAPSE", |ui| {
        name_field(ui, &mut synapse.name);
    });
    section(ui, "VIZLET SIZE", |ui| {
        let rows = synapse_rows::size_rows(synapse, size).map(|row| {
            let used = match row.used_by.as_slice() {
                [] => "not used".to_owned(),
                readers => format!("used by {}", readers.join(", ")),
            };
            (
                RichText::new(row.name).monospace(),
                format!("{} px, {used}", row.value),
            )
        });
        read_only_rows(ui, "synapse_vizlet_size", &rows);
        ui.weak("Formulas read these by name, without a wire.");
    });
    section(ui, "VARIABLES", |ui| variables(ui, synapse, check));
    if synapse.draws() {
        section(ui, "WHAT IT CHANGES", |ui| {
            kinesis_slots(ui, &mut synapse.slots, kinesis, check, size);
            glia_slots(ui, &mut synapse.slots, glia, check);
            slots(ui, &mut synapse.slots, taken, check)
        });
        section(ui, "COPIES", |ui| {
            copies_section(ui, &mut synapse.copies, copies)
        });
    }
}

/// An Engram: what it draws, what it feeds, its look and its effects. A Text's font is
/// one of `fonts`.
pub fn engram(ui: &mut Ui, engram: &mut Engram, used_by: &[String], fonts: &SystemFonts) {
    kind_card(ui, "ENGRAM", |ui| {
        name_field(ui, &mut engram.name);
    });
    let rows = EngramRows::new(engram, Place::Panel, fonts);
    section(ui, "WHAT IT DRAWS", |ui| rows.what_it_draws(ui, engram));
    section(ui, "STARCALC", |ui| rows.starcalc(ui, engram));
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
        rows.look(ui, engram);
        rows.visible(ui, engram);
    });
    let look = &mut engram.look;
    section(ui, "EFFECTS", |ui| {
        fraction_row(ui, "Glow", &mut look.glow);
        colour_row(ui, "Glow colour", &mut look.glow_color);
        fraction_row(ui, "Edge fade", &mut look.edge_fade);
        fraction_row(ui, "Edge line", &mut look.edge_line);
        colour_row(ui, "Edge colour", &mut look.edge_color);
        ui.weak("These are base values. A Synapse's slots can change them.");
        ui.weak(
            "A drop shadow and a gradient are on the Glia of a Synapse the Engram is plugged into.",
        );
    });
}

/// A Glia: the effects it gives a drawing, and what it feeds (D70).
pub fn glia(ui: &mut Ui, glia: &mut Glia, used_by: &[String]) {
    kind_card(ui, "GLIA", |ui| {
        name_field(ui, &mut glia.name);
    });
    let rows = GliaRows::new(glia, Place::Panel);
    section(ui, "OPACITY AND BLENDING", |ui| rows.blending(ui, glia));
    section(ui, "DROP SHADOW", |ui| rows.shadow(ui, glia));
    section(ui, "GRADIENT", |ui| rows.gradient(ui, glia));
    section(ui, "USED BY", |ui| {
        let feeds = if used_by.is_empty() {
            "(nothing wired)".to_owned()
        } else {
            used_by.join(", ")
        };
        read_only_rows(ui, "glia_used_by", &[("Feeds", feeds)]);
        ui.weak("One Glia can feed several Synapses, one into each.");
    });
}

/// A Kinesis: where the drawing is, how it is turned and how big it is, and what it feeds. Fit goes
/// by `size`, the Vizlet's.
pub fn kinesis(ui: &mut Ui, kinesis: &mut Kinesis, used_by: &[String], size: VizletSize) {
    kind_card(ui, "KINESIS", |ui| {
        name_field(ui, &mut kinesis.name);
    });
    let rows = KinesisRows::new(kinesis, Place::Panel, size);
    section(ui, "TRANSFORM", |ui| rows.transform(ui, kinesis));
    section(ui, "PIVOT", |ui| rows.pivot(ui, kinesis));
    section(ui, "TRANSITIONS", |ui| rows.transitions(ui, kinesis));
    section(ui, "ANIMATIONS", |ui| rows.animations(ui, kinesis));
    section(ui, "USED BY", |ui| {
        let feeds = if used_by.is_empty() {
            "(nothing wired)".to_owned()
        } else {
            used_by.join(", ")
        };
        read_only_rows(ui, "kinesis_used_by", &[("Feeds", feeds)]);
        ui.weak("One Kinesis can feed several Synapses, one into each.");
    });
}

/// A NeuroNode: its name, whether it is shown, its mode and its drawings, top first. `mode` is `None`
/// when the graph cannot be analysed (a loop in a hand-edited file).
pub fn neuronode(
    ui: &mut Ui,
    neuronode: &mut NeuroNode,
    mode: Option<NeuroNodeMode>,
    drawings: &[String],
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
        read_only_rows(ui, "neuronode_layer", &[("Mode", mode.to_owned())]);
        ui.checkbox(&mut neuronode.shown, "Shown");
    });
    section(ui, "DRAWN BY (TOP TO BOTTOM)", |ui| {
        if drawings.is_empty() {
            ui.weak("Nothing yet: drop an Engram or a Synapse on the NeuroNode.");
            return;
        }
        let rows: Vec<(String, String)> = drawings
            .iter()
            .enumerate()
            .map(|(at, name)| (format!("Drawing {}", at + 1), name.clone()))
            .collect();
        read_only_rows(ui, "neuronode_drawings", &rows);
    });
    ui.weak(
        "A NeuroNode is a blank pane the size of the Vizlet window: whatever is plugged in is \
         drawn on it, the top of the list in front.",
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
        .chain(before.objects().iter().copied());
    let mut ports: Vec<Port> = pins
        .filter(|&pin| before.pin(pin) != after.pin(pin))
        .map(Port::Pin)
        .collect();
    if before.draws() && !after.draws() {
        ports.push(Port::Fixed);
    }
    ports
}

/// What a Synapse's slots can read and drive on its Kinesis, its Glia and the Engrams reaching its
/// Object pins, straight or through other Synapses' Draw outputs.
pub fn fields_reaching(graph: &Graph, synapse: NodeId, library: &Library) -> Vec<EngramField> {
    let plugged = synapse_rows::plugged_on(graph, synapse, library);
    engram_fields(engrams_reaching(graph, synapse, library), plugged)
}

/// The Engram properties the Synapse at `synapse` may change: those switched on in an Engram
/// reaching it, in the order formulas list them.
pub fn properties_taken(graph: &Graph, synapse: NodeId, library: &Library) -> Vec<String> {
    let engrams = engrams_reaching(graph, synapse, library);
    engram_fields(engrams.iter().copied(), PluggedNodes::default())
        .iter()
        .map(|field| field.kind.name())
        .filter(|name| engrams.iter().any(|engram| engram.in_synapse(name)))
        .map(str::to_owned)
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

/// The drawings on a NeuroNode by name, the one in front first.
pub fn drawing_names(graph: &Graph, node: NodeId, library: &Library) -> Vec<String> {
    graph
        .drawings(node)
        .map(|from| graph.label(from.node, library))
        .collect()
}

/// The switch of Copies and, while it is on, the Multiplier box, as on the node (D73).
fn copies_section(ui: &mut Ui, copies: &mut Copies, status: &Status) {
    ui.horizontal(|ui| {
        if copies_box::switch(ui, Id::unique("panel_copies"), copies.on) {
            copies.on = !copies.on;
        }
        ui.label("Draw an Engram several times");
    });
    if copies.on {
        copies_box::text_box(ui, Id::unique("panel_multiplier_box"), &mut copies.text);
    }
    copies_box::status_line(ui, status);
}

fn variables(ui: &mut Ui, synapse: &mut Synapse, check: &SynapseCheck) {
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
    if ui.button("+ add Variable").clicked() {
        let name = suggest_name("Variable", synapse);
        synapse.locals.push(Local {
            name,
            expression: "0".to_owned(),
        });
    }
}

/// A formula field for each property of the Kinesis whose In Synapse switch is on, or that holds a
/// formula, blank keeping the Kinesis's number. The positions have their Fit / Pixels button.
fn kinesis_slots(
    ui: &mut Ui,
    slots: &mut Slots,
    mut kinesis: Option<&mut Kinesis>,
    check: &SynapseCheck,
    size: VizletSize,
) {
    let errors = slot_errors(slots, check);
    let is_shown = |name: &&str| {
        let switched_on = |kinesis: &&mut Kinesis| kinesis.in_synapse(name);
        kinesis.as_ref().is_some_and(switched_on) || slots.formula(name).is_some()
    };
    let names: Vec<&str> = (KINESIS_PROPERTIES.into_iter()).filter(is_shown).collect();
    if names.is_empty() {
        return;
    }
    ui.weak("KINESIS PROPERTIES");
    let spacing = ui.spacing().item_spacing.x;
    let labels = widest(ui, names.iter().copied(), egui::TextStyle::Monospace);
    let width = (ui.available_width() - labels - UNITS_WIDTH - 2.0 * spacing).max(MIN_FIELD_WIDTH);
    egui::Grid::new("kinesis_slots")
        .num_columns(3)
        .min_col_width(NO_MIN_COLUMN)
        .show(ui, |ui| {
            for name in names {
                ui.monospace(name);
                let mut formula = slots.formula(name).map(str::to_owned);
                if formula_field(ui, &mut formula, width, "keeps Kinesis value") {
                    slots.set_formula(name, formula.as_deref());
                }
                if let Some(kinesis) = &mut kinesis
                    && let Some(units) = kinesis.units(name)
                {
                    let id = Id::unique(("panel_units", kinesis.id(), name));
                    if units_button(ui, id, units).clicked() {
                        kinesis.switch_units(name, synapse_rows::half_window(name, size));
                    }
                }
                ui.end_row();
                error_row(ui, &errors, name);
            }
        });
}

/// A formula field for each property of the Glia whose In Synapse switch is on, or that holds a
/// formula, blank keeping the Glia's number.
fn glia_slots(ui: &mut Ui, slots: &mut Slots, glia: Option<&Glia>, check: &SynapseCheck) {
    let errors = slot_errors(slots, check);
    let mut names: Vec<String> = Vec::new();
    if let Some(glia) = glia {
        names.extend(glia.properties().filter(|name| glia.in_synapse(name)));
    }
    let stored = filled_slots(slots).into_iter().map(|(name, _)| name);
    let stored: Vec<&str> = stored
        .filter(|name| is_glia_property(name) && names.iter().all(|shown| shown != name))
        .collect();
    names.extend(stored.into_iter().map(str::to_owned));
    if names.is_empty() {
        return;
    }
    ui.weak("GLIA PROPERTIES");
    let spacing = ui.spacing().item_spacing.x;
    let labels = widest(
        ui,
        names.iter().map(String::as_str),
        egui::TextStyle::Monospace,
    );
    let width = (ui.available_width() - labels - spacing).max(MIN_FIELD_WIDTH);
    let grid = egui::Grid::new("glia_slots").num_columns(2);
    grid.min_col_width(NO_MIN_COLUMN).show(ui, |ui| {
        for name in names {
            ui.monospace(&name);
            let mut formula = slots.formula(&name).map(str::to_owned);
            if formula_field(ui, &mut formula, width, "keeps Glia value") {
                slots.set_formula(&name, formula.as_deref());
            }
            ui.end_row();
            error_row(ui, &errors, &name);
        }
    });
}

/// What is wrong with each filled slot that has an error, by the name of what it drives.
fn slot_errors(slots: &Slots, check: &SynapseCheck) -> Vec<(String, String)> {
    filled_slots(slots)
        .into_iter()
        .zip(&check.slots)
        .filter_map(|((name, _), error)| Some((name.to_owned(), error.as_ref()?.to_string())))
        .collect()
}

/// The error of the slot called `slot`, if it has one, on a grid row of its own.
fn error_row(ui: &mut Ui, errors: &[(String, String)], slot: &str) {
    for (_, error) in errors.iter().filter(|(name, _)| name == slot) {
        ui.label("");
        error_line(ui, Some(error));
        ui.end_row();
    }
}

/// One formula field per slot, blank keeping the Engram's value: the Synapse's own Glow, then a field
/// per Engram property in `taken`, and for any other that holds a
/// formula, so a stored formula never disappears. A slot's error shows on the row below it.
fn slots(ui: &mut Ui, slots: &mut Slots, taken: &[String], check: &SynapseCheck) {
    let errors = slot_errors(slots, check);
    // WHY: a grid gives a field only last frame's column width, so a field asking for all the
    // room stays as narrow as it first was; each is given the room left after the labels.
    let spacing = ui.spacing().item_spacing.x;
    // WHY: a grid's column is never narrower than `interact_size`, wider than "Glow".
    let labels = widest(ui, ["Glow"], egui::TextStyle::Body).max(ui.spacing().interact_size.x);
    let width = (ui.available_width() - labels - spacing).max(MIN_FIELD_WIDTH);
    egui::Grid::new("slots").num_columns(2).show(ui, |ui| {
        ui.label("Glow");
        formula_field(ui, &mut slots.glow, width, KEEPS_ENGRAM);
        ui.end_row();
        error_row(ui, &errors, "Glow");
    });
    let own = |name: &str| {
        name == FIELD_GLOW || KINESIS_PROPERTIES.contains(&name) || is_glia_property(name)
    };
    let stored = filled_slots(slots)
        .into_iter()
        .map(|(name, _)| name.to_owned())
        .filter(|name| !own(name) && !taken.contains(name));
    let names: Vec<String> = taken.iter().cloned().chain(stored).collect();
    if names.is_empty() {
        return;
    }
    ui.weak("ENGRAM PROPERTIES");
    let labels = widest(
        ui,
        names.iter().map(String::as_str),
        egui::TextStyle::Monospace,
    );
    let width = (ui.available_width() - labels - spacing).max(MIN_FIELD_WIDTH);
    egui::Grid::new("setting_slots")
        .num_columns(2)
        .min_col_width(NO_MIN_COLUMN)
        .show(ui, |ui| {
            for name in names {
                ui.monospace(&name);
                let mut formula = slots.formula(&name).map(str::to_owned);
                if formula_field(ui, &mut formula, width, KEEPS_ENGRAM) {
                    slots.set_formula(&name, formula.as_deref());
                }
                ui.end_row();
                error_row(ui, &errors, &name);
            }
        });
}

/// How wide the Fit / Pixels button after a position is.
const UNITS_WIDTH: f32 = 20.0;

/// For a grid whose formula fields are given the width its other columns leave.
// WHY: a column is otherwise never narrower than `interact_size`, so one with a short label or the
// units button made the grid wider than the panel, and a resizable panel widens to fit what it
// holds: it grew every frame until it filled the window.
const NO_MIN_COLUMN: f32 = 0.0;

/// What an empty formula field says.
const KEEPS_ENGRAM: &str = "keeps Engram value";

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

/// A slot's formula field, `width` wide, which says `hint` while it is blank; blank stores `None`.
/// Returns whether it changed.
fn formula_field(ui: &mut Ui, slot: &mut Option<String>, width: f32, hint: &str) -> bool {
    let mut text = slot.clone().unwrap_or_default();
    let field = TextEdit::singleline(&mut text)
        .code_editor()
        .hint_text(hint)
        // WHY: a grid cell caps the desired width at last frame's column; a minimum is kept.
        .min_size(egui::vec2(width, 0.0))
        .desired_width(width);
    let changed = ui.add(field).changed();
    if changed {
        *slot = (!text.trim().is_empty()).then_some(text);
    }
    changed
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
        colour_picker::see_through_button(ui, color);
    });
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Pos2, RawInput, Rect, Vec2};
    use starvizion_model::FIELD_OPACITY;
    use starvizion_model::{Endpoint, GraphPosition, Look, PinId, Preset, ValueType, VizletId};

    use super::*;
    use crate::editor_tab::EditorTab;
    use crate::editor_view::{self, EditorPart, PanelWidths};
    use crate::shell::Shell;

    #[test]
    fn the_formula_fields_take_the_width_of_the_panel() {
        let context = egui::Context::default();
        let mut filled = Slots::default();
        let check = SynapseCheck::default();
        let taken = ["Colour", "Text"].map(str::to_owned);
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 900.0));
        // WHY: a grid settles its columns over passes; a field must be wide from the second on.
        for _ in 0..3 {
            let input = RawInput {
                screen_rect: Some(screen),
                ..RawInput::default()
            };
            let mut output = context.run_ui(input, |ui| {
                slots(ui, &mut filled, &taken, &check);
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
        assert_eq!(fields.len(), 3, "Glow, and the two taken");
        for field in &fields {
            assert!(field.width() > 200.0, "too narrow: {field:?}");
            assert!(field.right() <= 400.0, "wider than the panel: {field:?}");
        }
    }

    #[test]
    fn a_variable_fits_the_panel_and_never_widens_it() {
        let mut synapse = Synapse::new("Sensory");
        synapse.add_input("Axis1", ValueType::Number);
        synapse.locals.push(Local {
            name: "local".to_owned(),
            expression: "Axis1 * 2".to_owned(),
        });
        let (_, check) = crate::synapse_check::build(&synapse, &[], &[]);
        let context = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0));
        let tab = Some(EditorTab::Vizlet(VizletId::generate()));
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
                editor_view::show(ui, tab, &mut shell, &mut panes, |ui, part| {
                    if part == EditorPart::SelectedNode {
                        widths.push(ui.max_rect().width());
                        variables(ui, &mut synapse, &check);
                    }
                });
            });
            output.textures_delta.clear();
        }
        let first = widths[0];
        assert!(widths.iter().all(|&width| width == first), "{widths:?}");
        assert!(first < 400.0, "{widths:?}");
    }

    /// How wide the right pane is on each of 20 frames, with the whole panel of `synapse` in it.
    fn widths_with(
        synapse: &mut Synapse,
        mut kinesis: Option<Kinesis>,
        taken: &[String],
    ) -> Vec<f32> {
        let (_, check) = crate::synapse_check::build(synapse, &[], &[]);
        let context = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1600.0, 900.0));
        let tab = Some(EditorTab::Vizlet(VizletId::generate()));
        let size = VizletSize {
            width: 400.0,
            height: 300.0,
        };
        let glia = Glia::new("Glia");
        let mut shell = Shell::default();
        shell.right_folded = false;
        let mut panes = PanelWidths::default();
        let mut widths = Vec::new();
        for _ in 0..20 {
            let input = RawInput {
                screen_rect: Some(screen),
                ..RawInput::default()
            };
            let mut output = context.run_ui(input, |ui| {
                editor_view::show(ui, tab, &mut shell, &mut panes, |ui, part| {
                    if part == EditorPart::SelectedNode {
                        widths.push(ui.max_rect().width());
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            let plugged = (kinesis.as_mut(), Some(&glia));
                            let status = Status::default();
                            super::synapse(ui, synapse, plugged, (&check, &status), taken, size);
                        });
                    }
                });
            });
            output.textures_delta.clear();
        }
        widths
    }

    #[test]
    fn a_synapse_never_keeps_widening_the_panel() {
        let mut moved = Kinesis::new("Kinesis");
        for name in KINESIS_PROPERTIES {
            moved.set_in_synapse(name, true);
        }
        let taken =
            |names: &[&str]| -> Vec<String> { names.iter().map(|&name| name.to_owned()).collect() };
        let cases = [
            ("nothing plugged in", None, taken(&[]), None),
            ("a Kinesis", Some(moved), taken(&[]), None),
            ("a short property", None, taken(&["Text"]), None),
            ("a Glia formula", None, taken(&[]), Some(FIELD_OPACITY)),
            ("a wrong formula", None, taken(&["Text"]), Some("Text")),
        ];
        for (case, kinesis, taken, formula) in cases {
            let mut synapse = Synapse::new("Sensory");
            synapse.add_object();
            synapse.copies.on = true;
            if let Some(name) = formula {
                synapse
                    .slots
                    .set_formula(name, Some("no_such_name * vizlet_width + 1"));
            }
            let widths = widths_with(&mut synapse, kinesis, &taken);
            // WHY: a long text may widen it once, as the grids settle; it must then stay.
            let settled = widths[4];
            assert!(
                widths[4..].iter().all(|&width| width == settled),
                "{case}: {widths:?}"
            );
            assert!(settled < 400.0, "{case}: {widths:?}");
        }
    }

    #[test]
    fn removed_and_retyped_pins_lose_their_wires_and_renamed_ones_keep_them() {
        let mut before = Synapse::new("Edited");
        let x = before.add_input("x", ValueType::Number);
        let y = before.add_input("y", ValueType::Number);
        let object = before.add_object();
        let mut after = before.clone();
        after.input_mut(x).unwrap().name = "Stick X".to_owned();
        after.input_mut(y).unwrap().value_type = ValueType::Boolean;
        assert_eq!(removed_ports(&before, &after), [Port::Pin(y)]);

        after.remove_pin(object);
        assert_eq!(
            removed_ports(&before, &after),
            [Port::Pin(y), Port::Pin(object), Port::Fixed]
        );
    }

    /// A Bar into one Synapse whose Draw goes into a second; a Circle into a third.
    #[test]
    fn the_properties_switched_on_reach_a_synapse_straight_or_through_a_draw_chain() {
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
        let (mut bar, circle) = (engram("Bar"), engram("Star"));
        bar.set_in_synapse("Width", true);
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

        let taken = |node| properties_taken(&graph, node, &library);
        assert_eq!(taken(nodes[0]), ["Colour", "Width"]);
        assert_eq!(taken(nodes[1]), ["Colour", "Width"]);
        assert_eq!(taken(nodes[2]), ["Colour"]);
        assert_eq!(fed_by(&graph, bar_node, &library), ["S0"]);
    }
}
