//! A Synapse's editor (Refactor 25a; plan 1.6, D59): a tab beside its Vizlet's. The Synapse's node is
//! in the middle, drawn by the graph's own code with what each row gives now beside it, its preview is
//! on the right (`synapse_preview.rs`) over Try it (`try_it.rs`) and its StarCalc text
//! (`synapse_text.rs`), and what is attached to it is in the left pane. What is done here is done on the graph, so Undo, saving and the Vizlet's
//! window follow as they do there.

use std::collections::HashMap;

use eframe::egui::{
    self, Align, Color32, Id, Layout, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui,
    emath::TSTransform, pos2, vec2,
};
use egui_snarl::{InPinId, NodeId as SnarlId, Snarl};
use starvizion_model::{
    Endpoint, EngramId, FIELD_CANVAS, Graph, Library, NodeId, NodeKind, PinId, Port, SynapseId,
};
use starvizion_starcalc::{Color, Value};

use super::buttons_tab;
use super::cortex_box::CortexPictures;
use super::device_match::DeviceUi;
use super::engram_editor::{self, Fitted, MOST_ENLARGED};
use super::graph_place::GraphView;
use super::room;
use super::stack::{Front, Stack};
use super::synapse_at;
use super::synapse_node::{SMALLEST_PIECE, SynapseUi, button_width, remove_width};
use super::synapse_preview::Preview;
use super::synapse_text::SynapseText;
use super::try_it::TryIt;
use super::{Document, DrawnIn, Edits, Naming, Viewer};
use crate::devices::Devices;
use crate::fonts::SystemFonts;
use crate::graph_view::{self, GraphNode, Kind, Nib, PinRole, Source};
use crate::off_screen::OffScreen;
use crate::pieces;
use crate::plugins::Plugins;
use crate::runtime::Runtime;
use crate::synapse_rows::{NodeOf, PropertyRow};
use crate::{glia_rows, kinesis_rows, theme, vizlet_picture};

/// What the editor needs besides the graph and the library. The `Runtime` is that of the shown
/// Vizlets.
type Parts<'a> = (Devices<'a>, &'a SystemFonts, Plugins<'a>, &'a Runtime);

/// What one Synapse's tab keeps between frames. Nothing of it is saved (ours).
#[derive(Default)]
pub struct SynapseEditor {
    /// The Vizlet's graph as the nodes show it, of which only the Synapse is drawn here.
    snarl: Snarl<GraphNode>,
    /// A name being typed in place on the node here.
    naming: Option<Naming>,
    /// The ƒ lines open on the node here, apart from those of its node on the graph.
    synapse_ui: SynapseUi,
    preview: Preview,
    starcalc: SynapseText,
    try_it: TryIt,
    /// The attached node whose settings show under the tiles.
    picked: Option<NodeId>,
}

/// How wide the node starts: its rows have what they give now too.
const NODE_WIDTH: f32 = 400.0;
/// How wide what a row gives now is.
const LIVE_WIDTH: f32 = 60.0;
/// What Edit says on hover, on the node's title bar and under the tiles.
const EDIT_HINT: &str = "Open this Synapse in a tab of its own, beside the Vizlet's";
const EDIT_ENGRAM_HINT: &str = "Open this Engram in a tab of its own, beside the Vizlet's";

impl SynapseEditor {
    /// One whose preview has its soft effects drawn by `off_screen`.
    pub(super) fn new(off_screen: Option<OffScreen>) -> SynapseEditor {
        SynapseEditor {
            synapse_ui: SynapseUi::new(off_screen.clone()),
            preview: Preview::new(off_screen),
            ..SynapseEditor::default()
        }
    }

    /// The tab: the node of the Synapse at `node`, then the preview, with Try it and the StarCalc area under it.
    /// Returns what was done, and how many Synapses the preview evaluated.
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        (document, node): (&mut Document, NodeId),
        library: &mut Library,
        parts: Parts,
    ) -> (Edits, u32) {
        let (devices, fonts, plugins, runtime) = parts;
        let vizlet = &document.vizlet;
        let of = (vizlet, node);
        let evaluated = (self.try_it).read(devices.table, plugins, |readings| {
            (self.preview).update(ui.ctx(), of, library, (runtime, readings))
        });
        let id = editor_id(vizlet.id(), node);
        ui.style_mut().interaction.selectable_labels = false;
        let mut edits = egui::Panel::left(id.with("node"))
            .resizable(true)
            .default_size(NODE_WIDTH)
            .max_size(room::for_node(ui))
            .show(ui, |ui| {
                let node = |ui: &mut Ui| self.node(ui, (&mut *document, node), library, parts);
                // WHY: the node is a little narrower than the pane, which would shrink to it
                // every frame.
                let scrolled = egui::ScrollArea::vertical().auto_shrink([false, true]);
                scrolled.show(ui, node).inner
            });
        let typed = egui::CentralPanel::default().show(ui, |ui| {
            let run = (plugins, self.preview.runtime(), runtime.revision());
            let is_pressed = |graph: &Graph, from: Endpoint| {
                (self.try_it).is_pressed((graph, from), (devices.table, plugins))
            };
            let on = (&mut *document, node);
            let (typed, asked) = (self.starcalc).show(ui, id, on, library, run, &is_pressed);
            let drawn = self.preview.runtime().area(document.vizlet.id(), node);
            let on = (&*document, node);
            let buttons = buttons_tab::View::of(on, library, drawn, &is_pressed);
            egui::Panel::bottom(id.with("try_it")).show(ui, |ui| {
                let on = (document.vizlet.id(), &document.vizlet.graph, node);
                let real = (devices.table, plugins);
                (self.try_it).show(ui, on, library, real, &mut self.preview);
            });
            let buttons = buttons.as_ref();
            let buttons = buttons.map(|view| (self.starcalc.buttons(), view));
            let synapse = synapse_at(&document.vizlet.graph, library, node);
            let changed = synapse
                .map(|synapse| (self.preview).show(ui, id, synapse, fonts, buttons))
                .unwrap_or_default();
            (typed, changed.area, changed.buttons.or(asked))
        });
        let (typed, area, asked) = typed.inner;
        edits.inner.merge(typed);
        if let Some(area) = area {
            let context = ui.ctx().clone();
            let on = (&mut *document, node);
            let changed = self.with_viewer(&context, on, library, parts, |viewer, _, _| {
                viewer.edit_synapse(node, |synapse| synapse.area = area);
            });
            edits.inner.merge(changed);
        }
        if let Some(asked) = asked {
            let context = ui.ctx().clone();
            let on = (document, node);
            let changed = self.with_viewer(&context, on, library, parts, |viewer, _, _| {
                viewer.change_buttons(node, asked);
            });
            edits.inner.merge(changed);
        }
        super::paint_dragged(ui.ctx());
        (edits.inner, evaluated)
    }

    /// The Synapse's name and kind, then all its node has under its title on the graph.
    fn node(
        &mut self,
        ui: &mut Ui,
        on: (&mut Document, NodeId),
        library: &mut Library,
        parts: Parts,
    ) -> Edits {
        let context = ui.ctx().clone();
        let width = ui.available_width();
        self.with_viewer(&context, on, library, parts, |viewer, snarl, shown| {
            // WHY: as wide as the pane, however wide it is on the graph.
            snarl[shown].size.width = Some(width);
            let title = ui.horizontal(|ui| {
                ui.strong(&snarl[shown].title);
                let kind = RichText::new("SYNAPSE").small();
                ui.label(kind.color(pieces::colour(ui.ctx(), Nib::Drawing)));
            });
            let top = title.response.rect.left_bottom();
            viewer.synapse_body(ui, snarl, shown);
            let bottom = pos2(top.x + width, ui.min_rect().bottom());
            viewer.drop_off_row(ui, snarl, shown, Rect::from_min_max(top, bottom));
        })
    }

    /// The left pane: a tile for each thing attached to the Synapse, in groups, which × unplugs. The
    /// settings of the one picked ([`SynapseEditor::picked_on`]) go under it.
    pub(super) fn attached(
        &mut self,
        ui: &mut Ui,
        on: (&mut Document, NodeId),
        library: &mut Library,
        parts: Parts,
    ) -> Edits {
        let context = ui.ctx().clone();
        let mut picked = self.picked;
        let (tab, fonts) = (editor_id(on.0.vizlet.id(), on.1), parts.1);
        let edits = self.with_viewer(&context, on, library, parts, |viewer, snarl, shown| {
            let tiles = tiles(viewer.graph, snarl, shown);
            if !tiles.iter().any(|tile| tile.node == picked) {
                picked = tiles.iter().find_map(|tile| tile.node);
            }
            for group in Group::ALL {
                let in_group: Vec<&Tile> =
                    (tiles.iter()).filter(|tile| tile.group == group).collect();
                if in_group.is_empty() && !group.is_always_shown() {
                    continue;
                }
                ui.add_space(4.0);
                ui.label(RichText::new(group.title()).small().strong());
                if in_group.is_empty() {
                    ui.weak("None yet");
                }
                for row in in_group.chunks(PER_ROW) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = TILE_GAP;
                        for tile in row {
                            let library = &*viewer.library;
                            match tile_button(ui, tab, tile, picked, (library, fonts)) {
                                Some(Clicked::Tile) => picked = tile.node.or(picked),
                                Some(Clicked::Close) => viewer.take_off(snarl, shown, &tile.off),
                                None => {}
                            }
                        }
                    });
                }
            }
            if let Some(picked) = picked {
                ui.separator();
                viewer.edit_picked(ui, picked);
            }
        });
        self.picked = picked;
        edits
    }

    /// The attached node of `graph` whose settings are to show; none while a Synapse is picked, which
    /// has an editor of its own.
    pub(super) fn picked_on(&self, graph: &Graph) -> Option<NodeId> {
        let picked = graph.node(self.picked?)?;
        (!matches!(picked.kind, NodeKind::Synapse(_))).then_some(picked.id)
    }

    /// Runs `act` with a viewer of the Synapse at `node`, as it is on the graph now, and which of the
    /// nodes it is. Returns what that did, the rows left without an Engram gone.
    fn with_viewer(
        &mut self,
        context: &egui::Context,
        (document, node): (&mut Document, NodeId),
        library: &mut Library,
        (devices, fonts, plugins, _): Parts,
        act: impl FnOnce(&mut Viewer, &mut Snarl<GraphNode>, SnarlId),
    ) -> Edits {
        let on_graph = document.vizlet.graph.device_identities();
        let devices = Devices {
            on_graph: &on_graph,
            ..devices
        };
        graph_view::sync_all_open(&mut self.snarl, &document.vizlet, library, devices);
        let mut nodes = self.snarl.node_ids();
        let shown = nodes.find(|(_, shown)| shown.source == Source::Node(node));
        let Some(shown) = shown.map(|(id, _)| id) else {
            return Edits::default();
        };
        let vizlet = document.vizlet.id();
        let mut viewer = Viewer {
            graph: &mut document.vizlet.graph,
            library,
            devices,
            fonts,
            plugins,
            runtime: self.preview.runtime(),
            to_screen: TSTransform::IDENTITY,
            view: &mut GraphView::new(None),
            area: Rect::NOTHING,
            nodes: Rect::NOTHING,
            going_to: None,
            gone_to: None,
            can_paste: false,
            edits: Edits::default(),
            click: None,
            clicked: None,
            selected: Vec::new(),
            hidden_modifiers: None,
            holds_view: false,
            cortex_dragged: None,
            naming: &mut self.naming,
            vizlet,
            drawn_in: DrawnIn::SynapseEditor(vizlet),
            anchors: HashMap::new(),
            zones: HashMap::new(),
            folded_wires: HashMap::new(),
            wire_ends: HashMap::new(),
            synapse_ui: &mut self.synapse_ui,
            resizing: &mut None,
            titles: &mut HashMap::new(),
            list_drag: &mut None,
            device_ui: &mut DeviceUi::default(),
            pictures: &mut CortexPictures::default(),
            over_piece: false,
            lines: Vec::new(),
            body_width: 0.0,
            rows_height: None,
            window: &mut document.vizlet.window,
            // WHY: only the Vizlet node reads it, which is not drawn here.
            is_on: false,
            canvas: None,
            wire_starts: Vec::new(),
            over_frames: Vec::new(),
            stack: Stack::default(),
            on_frames: HashMap::new(),
            front: Front::Nothing,
            drawing: None,
            bar: Rect::NOTHING,
            frames: &mut HashMap::new(),
            nibs: Vec::new(),
            wiring: false,
            graph_id: Id::NULL,
        };
        act(&mut viewer, &mut self.snarl, shown);
        let mut edits = viewer.edits;
        if let Some(second) = edits.second_one.take() {
            // WHY: it was dragged here from the graph, which is on screen and asks about it.
            document.second_one = Some(second);
        }
        if edits.graph_changed || !edits.items.is_empty() {
            document.drop_rows_without_engram(library, &mut edits);
            // WHY: this frame still shows it as it was.
            context.request_repaint();
        }
        edits
    }
}

/// The id what is in the editor of the Synapse at `node` of `vizlet` is kept under.
pub fn editor_id(vizlet: starvizion_model::VizletId, node: NodeId) -> Id {
    Id::unique(("synapse_editor", vizlet, node))
}

/// On the graph: the ways into the editor.
impl Viewer<'_> {
    /// Edit on the title bar of a Synapse's node `shown`, before its piece (plan 1.4). The bar starts at
    /// `left`. Returns how much of it Edit takes: nothing on a node too narrow for it, where a
    /// double-click still opens the editor (ours).
    pub(super) fn edit_synapse_button(&mut self, ui: &mut Ui, shown: &GraphNode, left: f32) -> f32 {
        let Some(synapse) = self.synapse_id(shown.source) else {
            return 0.0;
        };
        let start = ui.cursor().min.x;
        let width = self.node_width(shown).unwrap_or(f32::INFINITY);
        let cross = if self.has_remove(shown) {
            remove_width(ui)
        } else {
            0.0
        };
        if start - left + button_width(ui, "Edit") + cross + SMALLEST_PIECE > width {
            return 0.0;
        }
        if ui.small_button("Edit").on_hover_text(EDIT_HINT).clicked() {
            self.edits.open_synapse = Some(synapse);
        }
        ui.cursor().min.x - start
    }

    /// A double-click on an empty part of a Synapse's node, drawn at `rect` in graph space, under its
    /// title bar, which collapses the node instead (D85).
    pub(super) fn double_click_on_body(
        &mut self,
        ui: &Ui,
        (node, source): (SnarlId, Source),
        rect: Rect,
    ) {
        let Some(synapse) = self.synapse_id(source) else {
            return;
        };
        // WHY: the bar has the same margin under what is on it as over it.
        let margin = self.bar.top() - rect.top();
        let body = rect.with_min_y(self.bar.bottom() + margin);
        if (self.double_clicked(ui, node)).is_some_and(|at| body.contains(at)) {
            self.edits.open_synapse = Some(synapse);
        }
    }

    /// The Synapse of `source`, if it is one and is in the library.
    fn synapse_id(&self, source: Source) -> Option<SynapseId> {
        let Source::Node(node) = source else {
            return None;
        };
        super::synapse_at(self.graph, self.library, node).map(starvizion_model::Synapse::id)
    }
}

/// In the editor.
impl Viewer<'_> {
    /// At the right of a row: what it gives the first Engram it changes, in the preview now. Nothing on
    /// the graph, nor on the Canvas row, which says it under its formula.
    pub(super) fn live_value(&self, ui: &mut Ui, model: NodeId, row: &PropertyRow) {
        let in_editor = matches!(self.drawn_in, DrawnIn::SynapseEditor(_));
        if !in_editor || row.field == FIELD_CANVAS {
            return;
        }
        let Some(now) = self.runtime.row(self.vizlet, model, &row.field) else {
            return;
        };
        let height = ui.spacing().interact_size.y;
        let (rect, response) = ui.allocate_exact_size(vec2(LIVE_WIDTH, height), Sense::hover());
        // WHY: where it is, for a test to read; nothing else reads it.
        #[cfg(test)]
        ui.data_mut(|data| {
            let id = self.row_id("row_now", model, &row.field);
            data.insert_temp(id, words(now.value, row));
        });
        if let Value::Color(Color { r, g, b, a }) = now.value {
            let swatch = Rect::from_center_size(
                pos2(rect.right() - height / 2.0, rect.center().y),
                vec2(height, height) * 0.7,
            );
            let colour = Color32::from_rgba_unmultiplied(r, g, b, a);
            let edge = ui.visuals().widgets.noninteractive.bg_stroke;
            (ui.painter()).rect(swatch, 3.0, colour, edge, StrokeKind::Outside);
        }
        let words = words(now.value, row);
        let colour = match now.failure {
            Some(_) => ui.visuals().error_fg_color,
            None => theme::palette(ui.ctx()).on,
        };
        if !matches!(now.value, Value::Color(_)) {
            let galley = pieces::elided(ui, &words, LIVE_WIDTH);
            let at = rect.right_center() - vec2(galley.size().x, galley.size().y / 2.0);
            (ui.painter()).galley_with_override_text_color(at, galley, colour);
        }
        response.on_hover_text(match now.failure {
            Some(error) => format!("{words}\n{error}"),
            None => words,
        });
    }

    /// The name of the attached node at `picked`, with Edit if it has an editor.
    fn edit_picked(&mut self, ui: &mut Ui, picked: NodeId) {
        let Some(kind) = self.graph.node(picked).map(|node| node.kind.clone()) else {
            return;
        };
        let hint = match kind {
            NodeKind::Engram(_) => EDIT_ENGRAM_HINT,
            NodeKind::Synapse(_) => EDIT_HINT,
            _ => return,
        };
        ui.horizontal(|ui| {
            ui.strong(self.graph.label(picked, self.library));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !ui.small_button("Edit").on_hover_text(hint).clicked() {
                    return;
                }
                match kind {
                    NodeKind::Engram(engram) => self.edits.open_engram = Some(engram),
                    NodeKind::Synapse(synapse) => self.edits.open_synapse = Some(synapse),
                    _ => {}
                }
            });
        });
    }

    /// Unplugs what a tile stands for from the Synapse `shown`, as × on its node does.
    fn take_off(&mut self, snarl: &Snarl<GraphNode>, shown: SnarlId, off: &TakeOff) {
        let Source::Node(model) = snarl[shown].source else {
            return;
        };
        match off {
            TakeOff::Signal(inputs) => {
                for &input in inputs {
                    self.unplug_signal(model, input);
                }
            }
            TakeOff::Slot(pin) => self.remove_slot(model, *pin),
            TakeOff::Wire(pin) => self.unwire(snarl, *pin),
        }
    }
}

/// `value` as the row `row` shows it: as its box does where that shows a percentage.
fn words(value: Value, row: &PropertyRow) -> String {
    let of = row.on_node.as_ref().map(|on_node| on_node.of);
    let percent = match of {
        Some(NodeOf::Kinesis) => kinesis_rows::numbers(&row.field, row.units).percent,
        Some(NodeOf::Glia) => glia_rows::numbers(&row.field).percent,
        Some(NodeOf::Synapse) => row.numbers.as_ref().is_some_and(|numbers| numbers.percent),
        None => false,
    };
    let rounded = |number: f64| (number * 100.0).round() / 100.0;
    match value {
        Value::Number(number) if percent => format!("{}%", rounded(number * 100.0)),
        Value::Number(number) => rounded(number).to_string(),
        Value::Boolean(on) => if on { "on" } else { "off" }.to_owned(),
        Value::Text(text) => text.to_owned(),
        Value::Color(Color { r, g, b, a }) => starvizion_model::Rgba { r, g, b, a }.to_string(),
    }
}

/// The groups of the left pane, as in the mockup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    Signals,
    Engrams,
    Synapses,
    Others,
}

impl Group {
    const ALL: [Group; 4] = [
        Group::Signals,
        Group::Engrams,
        Group::Synapses,
        Group::Others,
    ];

    fn title(self) -> &'static str {
        match self {
            Group::Signals => "SIGNALS",
            Group::Engrams => "ENGRAMS",
            Group::Synapses => "SYNAPSES",
            Group::Others => "KINESIS, GLIA, PLUGINS",
        }
    }

    /// Whether it shows with nothing in it.
    fn is_always_shown(self) -> bool {
        matches!(self, Group::Signals | Group::Engrams)
    }
}

/// One thing attached to the Synapse.
#[derive(Debug, Clone, PartialEq)]
struct Tile {
    group: Group,
    label: String,
    nib: Nib,
    hint: String,
    /// Its node, which can be picked; `None` for a Signal, which has no settings of its own.
    node: Option<NodeId>,
    /// The Engram it is, whose picture it shows.
    engram: Option<EngramId>,
    off: TakeOff,
}

/// What × on a tile unplugs.
#[derive(Debug, Clone, PartialEq)]
enum TakeOff {
    /// A Signal, from every row it is on.
    Signal(Vec<PinId>),
    /// The notch of an Engram or a drawing.
    Slot(PinId),
    /// The wire into this pin.
    Wire(InPinId),
}

/// What is attached to the Synapse `shown`, in the order its node has it.
fn tiles(graph: &Graph, snarl: &Snarl<GraphNode>, shown: SnarlId) -> Vec<Tile> {
    let mut tiles = signal_tiles(snarl, shown);
    for (input, pin) in snarl[shown].inputs.iter().enumerate() {
        let is_signal = pin.row.is_some() || matches!(pin.role, PinRole::WhenPressed(_));
        if is_signal || pin.socket {
            continue;
        }
        let id = InPinId { node: shown, input };
        let Some(from) = snarl.in_pin(id).remotes.first().map(|from| from.node) else {
            continue;
        };
        let Source::Node(node) = snarl[from].source else {
            continue;
        };
        let group = match snarl[from].kind {
            Kind::Engram => Group::Engrams,
            Kind::Synapse => Group::Synapses,
            _ => Group::Others,
        };
        let off = match pin.role {
            PinRole::Port(Port::Pin(pin)) => TakeOff::Slot(pin),
            _ => TakeOff::Wire(id),
        };
        let engram = match graph.node(node).map(|node| &node.kind) {
            Some(NodeKind::Engram(engram)) => Some(*engram),
            _ => None,
        };
        let label = snarl[from].title.clone();
        tiles.push(Tile {
            group,
            hint: label.clone(),
            label,
            nib: pin.nib,
            node: Some(node),
            engram,
            off,
        });
    }
    tiles
}

/// A tile for each Signal on the rows of `shown`, one also for a Signal on several rows.
fn signal_tiles(snarl: &Snarl<GraphNode>, shown: SnarlId) -> Vec<Tile> {
    let mut tiles: Vec<(Option<Endpoint>, Tile)> = Vec::new();
    let Some(view) = &snarl[shown].synapse else {
        return Vec::new();
    };
    let button = (view.when_pressed.iter())
        .flat_map(|group| &group.plugged)
        .map(|plugged| ("WHEN PRESSED", plugged));
    let on_rows = (view.rows.iter())
        .flat_map(|row| (row.plugged.iter()).map(|plugged| (row.row.label.as_str(), plugged)));
    for (row, plugged) in button.chain(on_rows) {
        let known = tiles
            .iter_mut()
            .find(|(from, _)| from.is_some() && *from == plugged.from);
        if let Some((_, tile)) = known {
            tile.hint = format!("{}, {row}", tile.hint);
            if let TakeOff::Signal(inputs) = &mut tile.off {
                inputs.push(plugged.input);
            }
            continue;
        }
        let source = plugged.from.map(|from| Source::Node(from.node));
        let mut nodes = snarl.node_ids();
        let source = nodes.find(|(_, node)| Some(node.source) == source);
        let of = source.map_or(String::new(), |(_, node)| format!(" of {}", node.title));
        let tile = Tile {
            group: Group::Signals,
            label: plugged.label.clone(),
            nib: plugged.nib,
            hint: format!("{}{of}, on {row}", plugged.label),
            node: None,
            engram: None,
            off: TakeOff::Signal(vec![plugged.input]),
        };
        tiles.push((plugged.from, tile));
    }
    tiles.into_iter().map(|(_, tile)| tile).collect()
}

/// How many tiles a row has.
const PER_ROW: usize = 4;
const TILE_HEIGHT: f32 = 56.0;
const TILE_GAP: f32 = 4.0;
/// How much of a tile its name takes, at its bottom.
const NAME_HEIGHT: f32 = 18.0;

/// What of a tile was clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Clicked {
    Tile,
    Close,
}

/// The id of the tile called `label` in the editor `editor`; its × is under it, as "unplug".
pub fn tile_id(editor: Id, label: &str) -> Id {
    editor.with(("tile", label))
}

/// One tile: an Engram as it is drawn, or the nib of anything else, its name under it and × in its
/// corner.
fn tile_button(
    ui: &mut Ui,
    editor: Id,
    tile: &Tile,
    picked: Option<NodeId>,
    (library, fonts): (&Library, &SystemFonts),
) -> Option<Clicked> {
    let gaps = TILE_GAP * (PER_ROW - 1) as f32;
    let width = (ui.max_rect().width() - gaps) / PER_ROW as f32;
    let size = vec2(width.floor().max(40.0), TILE_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let id = tile_id(editor, &tile.label);
    let body = ui.interact(rect, id, Sense::click());
    let colour = pieces::colour(ui.ctx(), tile.nib);
    let edge = if tile.node.is_some() && tile.node == picked {
        Stroke::new(2.0, theme::palette(ui.ctx()).selected)
    } else {
        Stroke::new(1.0, colour)
    };
    ui.painter()
        .rect(rect, 4.0, theme::POSTER.back, edge, StrokeKind::Inside);
    let icon = rect.with_max_y(rect.bottom() - NAME_HEIGHT).shrink(5.0);
    tile_icon(ui, id, tile, icon, (library, fonts));
    let name = pieces::elided(ui, &tile.label, rect.width() - 8.0);
    let at = pos2(
        rect.center().x - name.size().x / 2.0,
        rect.bottom() - NAME_HEIGHT / 2.0 - name.size().y / 2.0 - 1.0,
    );
    ui.painter().galley(at, name, Color32::WHITE);
    let close = vec2(pieces::CLOSE_SIZE, pieces::CLOSE_SIZE);
    let close = Rect::from_min_size(pos2(rect.right() - close.x - 2.0, rect.top() + 2.0), close);
    let unplug = ui.interact(close, id.with("unplug"), Sense::click());
    pieces::paint_close(ui.painter(), close, unplug.hovered());
    body.clone().on_hover_text(&tile.hint);
    if unplug.on_hover_text("Unplug").clicked() {
        return Some(Clicked::Close);
    }
    body.clicked().then_some(Clicked::Tile)
}

fn tile_icon(ui: &Ui, id: Id, tile: &Tile, into: Rect, (library, fonts): (&Library, &SystemFonts)) {
    if let Some(engram) = tile.engram.and_then(|engram| library.engram(engram)) {
        let (picture, window) = vizlet_picture::of_engram(&engram_editor::previewed(engram));
        let shown = Rect::from_min_size(Pos2::ZERO, vec2(window.width(), window.height()));
        let fitted = Fitted::of(shown.size(), into, MOST_ENLARGED);
        engram_editor::paint_part(
            ui,
            (id.with("picture"), true),
            (&picture, shown),
            fitted,
            fonts,
        );
        return;
    }
    let colour = pieces::colour(ui.ctx(), tile.nib);
    let nib = Rect::from_center_size(into.center(), vec2(into.height(), into.height()) * 0.8);
    for part in pieces::nib_outline(tile.nib, nib).fills {
        ui.painter()
            .add(Shape::convex_polygon(part, colour, Stroke::NONE));
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Modifiers, PointerButton};
    use starvizion_model::Section;

    use super::super::tests::{Bench, bench_nodes, node_rect, plug_engram};
    use super::*;

    /// The Synapse whose editor the bench's graph was asked for in one of the frames of two clicks at
    /// `at`, on screen.
    fn asked_for(bench: &mut Bench, at: Pos2) -> Option<SynapseId> {
        bench.frame(vec![Event::PointerMoved(at)]);
        let clicks = [true, false, true, false].map(|pressed| {
            let click = Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            bench.frame(vec![click]).open_synapse
        });
        clicks.into_iter().flatten().next()
    }

    fn id_of(bench: &Bench, node: NodeId) -> SynapseId {
        super::super::tests::synapse(bench, node).id()
    }

    fn is_collapsed(bench: &Bench, node: NodeId) -> bool {
        let node = bench.document.vizlet.graph.node(node).unwrap();
        node.folded.contains(&Section::Node)
    }

    #[test]
    fn a_double_click_on_an_empty_part_of_a_synapse_asks_for_its_editor() {
        let mut bench = Bench::new();
        let [synapse, engram, _, _] = bench_nodes(&bench);
        let rect = node_rect(&bench.context, &bench.document, Source::Node(synapse));
        // WHY: right of the words "Synapse properties", just under the title bar.
        let empty = rect.center_top() + vec2(60.0, 44.0);
        let expected = id_of(&bench, synapse);
        assert_eq!(asked_for(&mut bench, empty), Some(expected));
        assert!(!is_collapsed(&bench, synapse));

        let rect = node_rect(&bench.context, &bench.document, Source::Node(engram));
        let on_engram = rect.center_top() + vec2(20.0, 44.0);
        assert_eq!(asked_for(&mut bench, on_engram), None);
    }

    #[test]
    fn a_double_click_on_the_title_bar_still_collapses_and_opens_no_editor() {
        let mut bench = Bench::new();
        let [_, _, _, second] = bench_nodes(&bench);
        let rect = node_rect(&bench.context, &bench.document, Source::Node(second));
        let bar = rect.right_top() + vec2(-14.0, 14.0);
        assert_eq!(asked_for(&mut bench, bar), None);
        assert!(is_collapsed(&bench, second));
    }

    #[test]
    fn a_synapse_too_narrow_for_edit_leaves_it_out() {
        let mut bench = Bench::new();
        let [first, _, _, _] = bench_nodes(&bench);
        plug_engram(&mut bench, first);
        let edits = |bench: &mut Bench| {
            let (_, output) = bench.frame_as(Vec::new(), |_| {});
            let is_edit = |shape: &egui::epaint::ClippedShape| match &shape.shape {
                Shape::Text(text) => text.galley.text() == "Edit",
                _ => false,
            };
            output.shapes.iter().filter(|shape| is_edit(shape)).count()
        };
        let wide = edits(&mut bench);
        bench.set_width(first, Some(180.0));
        assert_eq!(edits(&mut bench), wide - 1);
    }

    /// How wide the pane with the node is after `frames` of the editor of the Synapse at `node`.
    fn pane_width(bench: &mut Bench, editor: &mut SynapseEditor, node: NodeId, frames: u32) -> f32 {
        let of = bench.document.vizlet.id();
        let mut width = 0.0;
        for _ in 0..frames {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
                ..egui::RawInput::default()
            };
            let devices = Devices {
                names: &bench.names,
                table: &bench.table,
                on_graph: &[],
            };
            let fonts = SystemFonts::none();
            let mut output = bench.context.run_ui(input, |ui| {
                let on = (&mut bench.document, node);
                let parts = (devices, &*fonts, Plugins::new(&[]), &bench.runtime);
                editor.show(ui, on, &mut bench.library, parts);
                let pane = ui
                    .scope_id()
                    .with_salt(egui::IdSalt::new(editor_id(of, node).with("node")));
                let state = egui::PanelState::load(ui.ctx(), pane);
                width = state.expect("the pane was drawn").size().x;
            });
            output.textures_delta.clear();
        }
        width
    }

    #[test]
    fn the_node_keeps_its_width_while_the_editor_is_open() {
        let mut bench = Bench::new();
        let [synapse, _, _, _] = bench_nodes(&bench);
        plug_engram(&mut bench, synapse);
        let mut editor = SynapseEditor::default();
        let at_first = pane_width(&mut bench, &mut editor, synapse, 1);
        assert!(at_first >= NODE_WIDTH, "{at_first}");
        let later = pane_width(&mut bench, &mut editor, synapse, 40);
        assert!((later - at_first).abs() < 1.0, "{at_first}, then {later}");
    }
}
