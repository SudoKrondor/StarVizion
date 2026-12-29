//! A Plugin node (D83), built from the plugin's description and nothing else: its piece at the top
//! right, then the plugin's groups, which fold. Each item has a row: its label, its value live, a
//! box for a Showing's seconds or a history's lines, and its In Synapse switch. A Synapse the node
//! is plugged into reads the items switched on, by their names in formulas.
//!
//! At the right end of a Showing's row is the piece of that trigger, which goes wherever a button goes and needs no
//! plugin on the Synapse (D104). While its group is folded its wires start at the group's line. Under a Showing with
//! picks, such as a Super Chat's tiers, is a small square for each, clicked on or off.
//!
//! egui-snarl draws the node's first output; that draws all of this, and says where the others are. What is changed
//! is the node's, in the graph, like a device's: it goes into the Vizlet, and undo takes it back.

use eframe::egui::{
    self, Align, Color32, Layout, Pos2, Rect, RichText, Role, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, WidgetInfo, pos2, vec2,
};
use egui_snarl::{OutPinId, Snarl};
use starvizion_model::{NodeId, NodeKind, PluginNode, Port, VizletId};
use starvizion_provider_api::{Behaviour, Description, Group, Item, Unit};
use starvizion_starcalc::Value;

use super::engram_node::fold_line;
use super::synapse_node::Side;
use super::{NameField, Viewer, take_piece};
use crate::engram_rows::Switches;
use crate::graph_view::{GraphNode, PinRole, Source};
use crate::pieces::{self, NIB_SIZE, PieceLook, PinState};
use crate::plugins::{self, Plugin};
use crate::theme;

/// How wide the piece of a trigger is: a box without a name, as its row names it, and the nib.
const TRIGGER_PIECE: f32 = NIB_SIZE + 14.0;

const TRIGGER_HINT: &str = "Drag onto WHEN PRESSED or a row of a Synapse, as a button of a stick: it is pressed \
                            for as long as this shows";

/// Where a trigger is on the node.
pub struct TriggerPlace {
    item: String,
    /// Its row, or while that is not shown the line that stands for it.
    line: Rect,
    has_row: bool,
}

impl Viewer<'_> {
    /// The output `pin` of a Plugin node: its own piece, drawn with all of the node, or a trigger's, where that put
    /// it.
    pub(super) fn plugin_piece(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        pin: OutPinId,
    ) -> PieceLook {
        let shown = &snarl[pin.node].outputs[pin.output];
        if shown.role == PinRole::Port(Port::Fixed) {
            return self.plugin_body(ui, snarl, pin);
        }
        match self.folded_wires.get(&pin) {
            Some(&start) => PieceLook::hidden(shown.nib, start),
            None => self.placed_pin(snarl, pin.node, Side::Out, pin.output),
        }
    }

    /// All of a Plugin node under its title. Returns its piece.
    fn plugin_body(&mut self, ui: &mut Ui, snarl: &Snarl<GraphNode>, pin: OutPinId) -> PieceLook {
        let width = self.inner_width(ui, &snarl[pin.node]);
        let Some((node, before)) = self.plugin_at(snarl[pin.node].source) else {
            return self.output_piece(ui, snarl, pin, width);
        };
        let mut after = before.clone();
        let layout = Layout::top_down(Align::Min);
        let (look, places) = ui
            .allocate_ui_with_layout(vec2(width, 0.0), layout, |ui| {
                ui.set_width(width);
                // WHY: the node's own pins are drawn without space between them.
                ui.spacing_mut().item_spacing = ui.ctx().global_style().spacing.item_spacing;
                let piece = Layout::right_to_left(Align::Center);
                let size = vec2(width, ui.spacing().interact_size.y);
                let look = ui
                    .allocate_ui_with_layout(size, piece, |ui| {
                        self.output_piece(ui, snarl, pin, width)
                    })
                    .inner;
                let places = match self.plugins.get(&before.plugin) {
                    Some(plugin) => {
                        let place = rows_place(self.vizlet, node);
                        groups(ui, place, plugin, &mut after, TRIGGER_PIECE)
                    }
                    None => not_installed(ui, &before),
                };
                self.trigger_pieces(ui, snarl, (pin, &before), &places);
                (look, places)
            })
            .inner;
        self.start_the_rest(snarl, (pin, &before), &places, look.anchor);
        if after != before
            && let Some(plugin) = self.graph.plugin_mut(node)
        {
            *plugin = after;
            self.edits.graph_changed = true;
            // WHY: this frame still shows it as it was.
            ui.ctx().request_repaint();
        }
        look
    }

    /// Draws the piece of each trigger with a row, at the right end of that row.
    fn trigger_pieces(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        (body, node): (OutPinId, &PluginNode),
        places: &[TriggerPlace],
    ) {
        for (pin, item) in triggers(snarl, body, node) {
            let mut rows = places.iter().filter(|place| place.has_row);
            let Some(place) = rows.find(|place| place.item == item) else {
                continue;
            };
            let rect = (place.line).with_min_x(place.line.right() - TRIGGER_PIECE);
            let layout = Layout::right_to_left(Align::Center);
            let mut at_the_end = ui.new_child(UiBuilder::new().max_rect(rect).layout(layout));
            let id = self.id("piece", NameField::Piece(pin));
            let nib = snarl[pin.node].outputs[pin.output].nib;
            let (piece, look) =
                pieces::show_within(&mut at_the_end, id, "", nib, PinState::Piece, TRIGGER_PIECE);
            if piece.drag_started() {
                take_piece(ui.ctx(), snarl, pin);
            }
            piece.on_hover_text(TRIGGER_HINT);
            self.anchors
                .insert((pin.node, Side::Out, pin.output), look.anchor);
        }
    }

    /// Starts the wires of the triggers without a row at the line that stands for them, or at `otherwise`.
    fn start_the_rest(
        &mut self,
        snarl: &Snarl<GraphNode>,
        (body, node): (OutPinId, &PluginNode),
        places: &[TriggerPlace],
        otherwise: Pos2,
    ) {
        for (pin, item) in triggers(snarl, body, node) {
            let place = places.iter().find(|place| place.item == item);
            if place.is_some_and(|place| place.has_row) {
                continue;
            }
            let start = place.map(|place| pos2(place.line.right(), place.line.center().y));
            self.folded_wires.insert(pin, start.unwrap_or(otherwise));
        }
    }

    fn plugin_at(&self, source: Source) -> Option<(NodeId, PluginNode)> {
        let Source::Node(node) = source else {
            return None;
        };
        match &self.graph.node(node)?.kind {
            NodeKind::Plugin(plugin) => Some((node, plugin.clone())),
            _ => None,
        }
    }
}

/// The outputs that are triggers on the shown node of `body`, which is `node`, each with its item.
fn triggers<'a>(
    snarl: &Snarl<GraphNode>,
    body: OutPinId,
    node: &'a PluginNode,
) -> Vec<(OutPinId, &'a str)> {
    let outputs = snarl[body.node].outputs.iter().enumerate();
    outputs
        .filter_map(|(output, pin)| match pin.role {
            PinRole::Port(Port::Trigger(id)) => {
                Some((OutPinId { output, ..body }, node.trigger_item(id)?))
            }
            _ => None,
        })
        .collect()
}

/// Where the rows of a Plugin node are drawn, for the ids of what is on them: the node at `node`
/// of the Vizlet `vizlet`, on the graph or in Selected Node.
pub fn rows_place(vizlet: VizletId, node: NodeId) -> egui::Id {
    egui::Id::unique(("plugin_rows", vizlet, node))
}

/// The plugin's groups, which fold, each with its items' rows: what `at` has switched on, its
/// numbers and its folds are changed there. The same on the node and in Selected Node, where
/// `place` differs. `beside` is the room the rows leave at their right end. Returns where its triggers are.
pub fn groups(
    ui: &mut Ui,
    place: egui::Id,
    plugin: &dyn Plugin,
    at: &mut PluginNode,
    beside: f32,
) -> Vec<TriggerPlace> {
    let description = plugin.description();
    let mut triggers = Vec::new();
    let value_width = ui.max_rect().width() - beside - BESIDE_VALUE;
    let value_width = value_width.clamp(LEAST_VALUE_WIDTH, VALUE_WIDTH);
    for group in &description.groups {
        ui.separator();
        let open = !at.is_folded(&group.id);
        let on = group.items.iter().filter(|item| at.is_on(&item.id)).count();
        let note = if !open && on > 0 {
            format!(" ({on} in Synapse)")
        } else {
            String::new()
        };
        let title = RichText::new(format!("{}{note}", group.title))
            .small()
            .strong();
        let line = fold_line(ui, place.with(("group", &group.id)), open, title);
        if line.clicked() {
            at.toggle_group(&group.id);
        }
        if open {
            let id = place.with(&group.id);
            triggers.extend(group_rows(
                ui,
                id,
                (description, group),
                (plugin, at),
                value_width,
            ));
        } else {
            let folded = group.items.iter().map(|item| TriggerPlace {
                item: item.id.clone(),
                line: line.rect,
                has_row: false,
            });
            triggers.extend(folded);
        }
    }
    triggers
}

/// The rows of one group. Returns those of its triggers, to the right end of the node.
fn group_rows(
    ui: &mut Ui,
    id: egui::Id,
    (description, group): (&Description, &Group),
    (plugin, at): (&dyn Plugin, &mut PluginNode),
    value_width: f32,
) -> Vec<TriggerPlace> {
    let right = ui.max_rect().right();
    let mut triggers = Vec::new();
    let on = group.items.iter().filter(|item| at.is_on(&item.id));
    let mut switches = Switches::new(id.with("in_synapse"), on.map(|item| item.id.clone()));
    egui::Grid::new(id).num_columns(4).show(ui, |ui| {
        for item in &group.items {
            let name = plugins::formula_name(description, item);
            let label = ui.label(&item.label);
            let hint = if item.hint.is_empty() {
                format!("In formulas: {name}")
            } else {
                format!("{}\n\nIn formulas: {name}", item.hint)
            };
            if matches!(item.behaviour, Behaviour::Showing(_)) {
                triggers.push(TriggerPlace {
                    item: item.id.clone(),
                    line: label.rect.with_max_x(right),
                    has_row: true,
                });
            }
            label.on_hover_text(hint);
            let number = plugins::number_of(at, item);
            value_cell(ui, item, plugin.value(item, at), value_width);
            number_cell(ui, id.with(&item.id), item, number, at);
            let state = if at.is_on(&item.id) {
                "read by the Synapse"
            } else {
                "not read"
            };
            let tip = format!("{name}: {state} (click to switch)");
            switches.end_row_saying(ui, &item.id, &tip);
            if !item.picks.is_empty() {
                pick_row(ui, id, item, at, right);
                ui.end_row();
            }
        }
    });
    if let Some(item) = switches.flipped() {
        let on = at.is_on(item);
        at.switch(item, !on);
    }
    triggers
}

/// The squares of the picks of `item`, up to `right`: filled while on, an outline while off. A click switches one.
/// `id` is that of the group's rows.
fn pick_row(ui: &mut Ui, id: egui::Id, item: &Item, at: &mut PluginNode, right: f32) {
    let step = PICK + PICK_GAP;
    let left = ui.cursor().left();
    let columns = (((right - left + PICK_GAP) / step) as usize).max(1);
    let lines = item.picks.len().div_ceil(columns);
    // WHY: only as wide as the first column is anyway, as the squares go on under the others.
    let height = lines as f32 * step - PICK_GAP;
    let (room, _) = ui.allocate_exact_size(vec2(1.0, height), Sense::hover());
    for (place, pick) in item.picks.iter().enumerate() {
        let from = vec2((place % columns) as f32, (place / columns) as f32) * step;
        let square = Rect::from_min_size(room.min + from, vec2(PICK, PICK));
        let response = ui.interact(square, pick_id(id, &item.id, &pick.id), Sense::click());
        let is_on = at.is_picked(&item.id, &pick.id);
        let [r, g, b] = pick.colour;
        let colour = Color32::from_rgb(r, g, b);
        let edge = if response.hovered() {
            ui.style().interact(&response).fg_stroke
        } else {
            Stroke::new(1.0, colour)
        };
        let fill = if is_on { colour } else { Color32::TRANSPARENT };
        ui.painter()
            .rect(square, 2.0, fill, edge, StrokeKind::Inside);
        response.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, is_on, &pick.label));
        if response.clicked() {
            at.set_picked(&item.id, &pick.id, !is_on);
        }
        let state = if is_on { "turns" } else { "does not turn" };
        let tip = format!(
            "{}: {state} {} on (click to switch)",
            pick.label, item.label
        );
        response.on_hover_text(tip);
    }
}

/// The square of the pick `pick` of `item`, among the rows `rows` of a group.
fn pick_id(rows: egui::Id, item: &str, pick: &str) -> egui::Id {
    rows.with(("pick", item, pick))
}

/// The square of the pick `pick` of `item`, in the group `group` of the Plugin node whose rows are at `place`.
#[cfg(test)]
pub fn pick_square(place: egui::Id, group: &str, item: &str, pick: &str) -> egui::Id {
    pick_id(place.with(group), item, pick)
}

/// The In Synapse switch of `item`, in the group `group` of the Plugin node at `node`, on the
/// graph.
#[cfg(test)]
pub fn switch_id(vizlet: VizletId, node: NodeId, group: &str, item: &str) -> egui::Id {
    rows_place(vizlet, node)
        .with(group)
        .with("in_synapse")
        .with(item)
}

/// A node of a plugin StarVizion does not have: it keeps what was set on it, for when it has. Returns
/// where the wires of its triggers start.
pub fn not_installed(ui: &mut Ui, node: &PluginNode) -> Vec<TriggerPlace> {
    let words = format!(
        "The {} plugin is not installed. This node keeps its switches until it is.",
        node.name
    );
    let colour = ui.visuals().warn_fg_color;
    let words = egui::Label::new(RichText::new(words).small().color(colour)).wrap();
    let line = ui.add(words).rect.with_max_x(ui.max_rect().right());
    let places = node.triggers().map(|(_, item)| TriggerPlace {
        item: item.to_owned(),
        line,
        has_row: false,
    });
    places.collect()
}

/// How big the square of a pick is, and the room between two.
const PICK: f32 = 14.0;
const PICK_GAP: f32 = 4.0;

/// How wide an item's value is on its row, and on a narrow node.
const VALUE_WIDTH: f32 = 90.0;
const LEAST_VALUE_WIDTH: f32 = 40.0;
/// How wide the rest of the widest row is: its label, its number and its switch.
const BESIDE_VALUE: f32 = 182.0;

/// An item's value now, on one line.
fn value_cell(ui: &mut Ui, item: &Item, value: Option<Value<'_>>, width: f32) {
    let size = vec2(width, ui.spacing().interact_size.y);
    let layout = Layout::left_to_right(Align::Center);
    ui.allocate_ui_with_layout(size, layout, |ui| {
        ui.set_width(width);
        let palette = theme::palette(ui.ctx());
        match value {
            None => {
                ui.weak("—");
            }
            Some(Value::Number(seconds)) if item.behaviour == Behaviour::Age => {
                ui.monospace(format!("{seconds:.1} s"));
            }
            Some(Value::Number(number)) => {
                ui.monospace(format!("{number}"));
            }
            Some(Value::Boolean(true)) => {
                ui.colored_label(palette.on, RichText::new("on").strong());
            }
            Some(Value::Boolean(false)) => {
                ui.weak("off");
            }
            Some(Value::Color(colour)) => {
                let (rect, _) = ui.allocate_exact_size(vec2(18.0, 12.0), egui::Sense::hover());
                let fill = Color32::from_rgba_unmultiplied(colour.r, colour.g, colour.b, colour.a);
                ui.painter().rect_filled(rect, 2.0, fill);
            }
            Some(Value::Text("")) => {
                ui.weak("(empty)");
            }
            Some(Value::Text(text)) => {
                // WHY: a row has room for one line; for a history, the newest is the one to see.
                let shown = text.lines().last().unwrap_or_default();
                ui.add(egui::Label::new(shown).truncate())
                    .on_hover_text(text);
            }
        }
    });
}

/// A Showing's seconds or a history's lines, in a box; nothing for an item without a number.
fn number_cell(ui: &mut Ui, id: egui::Id, item: &Item, number: u16, at: &mut PluginNode) {
    let Some(range) = item.number() else {
        ui.label("");
        return;
    };
    let mut value = number;
    let suffix = match range.unit {
        Unit::Seconds => " s",
        Unit::Lines => " lines",
        _ => "",
    };
    let edit = egui::DragValue::new(&mut value)
        .range(range.least..=range.most)
        .suffix(suffix);
    let tip = match item.behaviour {
        Behaviour::Showing(_) => "How long each one shows.",
        Behaviour::History(_) => "How many of the latest lines it holds.",
        _ => "",
    };
    let changed = ui
        .push_id(id, |ui| ui.add(edit).on_hover_text(tip).changed())
        .inner;
    if changed && let Some(value) = std::num::NonZeroU16::new(value) {
        at.set_number(&item.id, value);
    }
}
