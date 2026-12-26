//! A Plugin node (D83), built from the plugin's description and nothing else: its piece at the top
//! right, then the plugin's groups, which fold. Each item has a row: its label, its value live, a
//! box for a Showing's seconds or a history's lines, and its In Synapse switch. A Synapse the node
//! is plugged into reads the items switched on, by their names in formulas.
//!
//! egui-snarl draws the node's one output; that draws all of this. What is changed is the node's,
//! in the graph, like a device's: it goes into the Vizlet, and undo takes it back.

use eframe::egui::{self, Align, Color32, Layout, RichText, Ui, vec2};
use egui_snarl::{OutPinId, Snarl};
use starvizion_model::{NodeId, NodeKind, PluginNode, VizletId};
use starvizion_provider_api::{Behaviour, Description, Group, Item, Unit};
use starvizion_starcalc::Value;

use super::Viewer;
use super::engram_node::fold_line;
use crate::engram_rows::Switches;
use crate::graph_view::{GraphNode, Source};
use crate::pieces::PieceLook;
use crate::plugins::{self, Plugin};
use crate::theme;

impl Viewer<'_> {
    /// All of a Plugin node under its title. Returns its piece.
    pub(super) fn plugin_body(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        pin: OutPinId,
    ) -> PieceLook {
        let width = self.inner_width(ui, &snarl[pin.node]);
        let Some((node, before)) = self.plugin_at(snarl[pin.node].source) else {
            return self.output_piece(ui, snarl, pin, width);
        };
        let mut after = before.clone();
        let layout = Layout::top_down(Align::Min);
        let look = ui
            .allocate_ui_with_layout(vec2(width, 0.0), layout, |ui| {
                ui.set_width(width);
                let piece = Layout::right_to_left(Align::Center);
                let size = vec2(width, ui.spacing().interact_size.y);
                let look = ui
                    .allocate_ui_with_layout(size, piece, |ui| {
                        self.output_piece(ui, snarl, pin, width)
                    })
                    .inner;
                match self.plugins.get(&before.plugin) {
                    Some(plugin) => groups(ui, rows_place(self.vizlet, node), plugin, &mut after),
                    None => not_installed(ui, &before),
                }
                look
            })
            .inner;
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

/// Where the rows of a Plugin node are drawn, for the ids of what is on them: the node at `node`
/// of the Vizlet `vizlet`, on the graph or in Selected Node.
pub fn rows_place(vizlet: VizletId, node: NodeId) -> egui::Id {
    egui::Id::unique(("plugin_rows", vizlet, node))
}

/// The plugin's groups, which fold, each with its items' rows: what `at` has switched on, its
/// numbers and its folds are changed there. The same on the node and in Selected Node, where
/// `place` differs.
pub fn groups(ui: &mut Ui, place: egui::Id, plugin: &dyn Plugin, at: &mut PluginNode) {
    let description = plugin.description();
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
        if fold_line(ui, place.with(("group", &group.id)), open, title).clicked() {
            at.toggle_group(&group.id);
        }
        if open {
            group_rows(ui, place.with(&group.id), description, group, (plugin, at));
        }
    }
}

fn group_rows(
    ui: &mut Ui,
    id: egui::Id,
    description: &Description,
    group: &Group,
    (plugin, at): (&dyn Plugin, &mut PluginNode),
) {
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
            label.on_hover_text(hint);
            let number = plugins::number_of(at, item);
            value_cell(ui, item, plugin.value(item, number));
            number_cell(ui, id.with(&item.id), item, number, at);
            let state = if at.is_on(&item.id) {
                "read by the Synapse"
            } else {
                "not read"
            };
            let tip = format!("{name}: {state} (click to switch)");
            switches.end_row_saying(ui, &item.id, &tip);
        }
    });
    if let Some(item) = switches.flipped() {
        let on = at.is_on(item);
        at.switch(item, !on);
    }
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

/// A node of a plugin StarVizion does not have: it keeps what was set on it, for when it has.
pub fn not_installed(ui: &mut Ui, node: &PluginNode) {
    let words = format!(
        "The {} plugin is not installed. This node keeps its switches until it is.",
        node.name
    );
    let colour = ui.visuals().warn_fg_color;
    ui.add(egui::Label::new(RichText::new(words).small().color(colour)).wrap());
}

/// How wide an item's value is on its row.
const VALUE_WIDTH: f32 = 90.0;

/// An item's value now, on one line.
fn value_cell(ui: &mut Ui, item: &Item, value: Option<Value<'_>>) {
    let size = vec2(VALUE_WIDTH, ui.spacing().interact_size.y);
    let layout = Layout::left_to_right(Align::Center);
    ui.allocate_ui_with_layout(size, layout, |ui| {
        ui.set_width(VALUE_WIDTH);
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
        Behaviour::Showing(_) => "How long it stays on after each event.",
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
