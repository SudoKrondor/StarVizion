//! The Editor's centre: one document tab per open Vizlet, the toolbar that adds nodes, and the
//! Vizlet's graph drawn with egui-snarl (`docs/ui-layout.md`, Document Tabs and the Graph; D21,
//! D24, D26). Until Vizlet windows are built, the proof-of-concept Vizlet keeps a tab of its own.
//!
//! Every edit goes to the model first. A wire the model refuses is never drawn: its reason shows
//! above the graph and in the Output Log. Every changed item is handed back to be saved.

use eframe::egui::{
    self, Color32, Id, Key, Painter, Pos2, Rect, RichText, Stroke, StrokeKind, Style, Ui,
    emath::TSTransform, epaint::PathShape, vec2,
};
use egui_snarl::ui::{
    PinInfo, PinShape, PinWireInfo, SnarlPin, SnarlStyle, SnarlViewer, SnarlWidget, WireStyle,
};
use egui_snarl::{InPin, InPinId, OutPin, Snarl};
use starvizion_model::{
    CaptureBackground, Engram, Graph, GraphError, GraphPosition, Item, Library, Look, NeuroNode,
    NodeKind, Rgba, Shape, Signal, Synapse, ValueType, Vizlet, VizletId, WindowPosition,
    WindowSettings, WindowSize,
};

use crate::graph_view::{self, Badge, GraphNode, PinKind, Source, Tint, Unwire, WireEdit};
use crate::signals_panel::DraggedSignal;

/// Which tab the centre shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    ProofOfConcept,
    Vizlet(VizletId),
}

/// The open documents and what the graph area shows above them.
#[derive(Default)]
pub struct GraphEditor {
    documents: Vec<Document>,
    pub active: Tab,
    /// Why the last edit was refused, until the next edit or until dismissed.
    refused: Option<String>,
}

/// One open Vizlet. Its graph is edited here and copied into the library whenever it changes.
struct Document {
    vizlet: Vizlet,
    snarl: Snarl<GraphNode>,
    /// Graph space to screen, as egui-snarl last drew it.
    to_screen: TSTransform,
    /// The node a plain click selected. egui-snarl itself selects only with Shift held.
    selected: Option<Source>,
}

/// What the toolbar adds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NewNode {
    SensorySynapse,
    MotorSynapse,
    Engram,
    NeuroNode,
}

impl GraphEditor {
    /// Opens a Vizlet from the library as a document tab, or switches to it if it is open.
    pub fn open(&mut self, id: VizletId, library: &Library) {
        self.active = Tab::Vizlet(id);
        if self.document_index(id).is_some() {
            return;
        }
        let Some(vizlet) = library.vizlet(id) else {
            return;
        };
        self.documents.push(Document {
            vizlet: vizlet.clone(),
            snarl: Snarl::new(),
            to_screen: TSTransform::IDENTITY,
            selected: None,
        });
    }

    /// The centre of the Editor: the tabs, then the active tab. Returns every item that changed,
    /// to be saved; the library already holds the changes.
    pub fn show(&mut self, ui: &mut Ui, library: &mut Library) -> Vec<Item> {
        let mut changed = Vec::new();
        if let Some(created) = self.tabs(ui, library) {
            changed.push(created);
        }
        ui.separator();
        let Tab::Vizlet(id) = self.active else {
            ui.centered_and_justified(|ui| {
                ui.weak("The proof-of-concept Vizlet: its one layer is edited in the right panel.")
            });
            return changed;
        };
        let Some(index) = self.document_index(id) else {
            self.active = Tab::ProofOfConcept;
            return changed;
        };
        let add = toolbar(ui, &mut self.refused);
        let document = &mut self.documents[index];
        let mut edits = Edits::default();
        if let Some(new) = add {
            let at = document.middle(ui);
            edits.merge(add_node(&mut document.vizlet.graph, new, at, library));
        }
        edits.merge(document.show(ui, library));
        if let Some(message) = edits.refused {
            tracing::warn!("{message}");
            self.refused = Some(message);
        } else if edits.graph_changed {
            self.refused = None;
        }
        changed.extend(edits.items);
        if edits.graph_changed {
            library.insert_vizlet(document.vizlet.clone());
            changed.push(Item::Vizlet(document.vizlet.clone()));
        }
        changed
    }

    fn document_index(&self, id: VizletId) -> Option<usize> {
        self.documents
            .iter()
            .position(|document| document.vizlet.id() == id)
    }

    /// The tab row: the proof of concept, each open Vizlet (× closes it), and "+ New Vizlet",
    /// which returns the Vizlet it made.
    fn tabs(&mut self, ui: &mut Ui, library: &mut Library) -> Option<Item> {
        let mut closed = None;
        let mut created = None;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.active, Tab::ProofOfConcept, "Proof of concept");
            for document in &self.documents {
                let id = document.vizlet.id();
                ui.selectable_value(&mut self.active, Tab::Vizlet(id), &document.vizlet.name);
                if ui
                    .small_button("×")
                    .on_hover_text("Close the tab")
                    .clicked()
                {
                    closed = Some(id);
                }
            }
            if ui.button("+ New Vizlet").clicked() {
                let vizlet = new_vizlet();
                library.insert_vizlet(vizlet.clone());
                created = Some(vizlet);
            }
        });
        if let Some(id) = closed {
            self.documents.retain(|document| document.vizlet.id() != id);
            if self.active == Tab::Vizlet(id) {
                self.active = Tab::ProofOfConcept;
            }
        }
        let vizlet = created?;
        tracing::info!(name = %vizlet.name, "Vizlet created");
        self.open(vizlet.id(), library);
        Some(Item::Vizlet(vizlet))
    }
}

impl Document {
    /// The graph, a Signal dropped on it, selecting by a click, and the Delete key.
    fn show(&mut self, ui: &mut Ui, library: &mut Library) -> Edits {
        graph_view::sync(&mut self.snarl, &self.vizlet, library);
        // WHY: a selectable label takes the drag, so a node could not be moved by its header.
        ui.style_mut().interaction.selectable_labels = false;
        let id = ui.make_persistent_id(("vizlet_graph", self.vizlet.id()));
        let widget = SnarlWidget::new().id(id).style(graph_style());
        let mut viewer = Viewer {
            graph: &mut self.vizlet.graph,
            library: &*library,
            to_screen: self.to_screen,
            edits: Edits::default(),
            click: plain_click(ui),
            clicked: None,
            selected: self.selected,
        };
        // WHY: egui-snarl's own response does not tell whether the pointer is on the graph: it
        // does not count as under the pointer while a node is, and its rectangle is not always in
        // screen space. The area the graph is given is.
        let graph_area = ui.available_rect_before_wrap();
        widget.show(&mut self.snarl, &mut viewer, ui);
        self.to_screen = viewer.to_screen;
        let pointer = ui.input(|input| input.pointer.interact_pos());
        let on_graph = pointer.is_some_and(|pos| graph_area.contains(pos));
        if viewer.click.is_some() && on_graph && self.selected != viewer.clicked {
            // WHY: a click on empty graph space clears the selection. The outline is drawn with
            // the nodes, before this, so the graph is drawn once more to show it.
            self.selected = viewer.clicked;
            ui.ctx().request_repaint();
        }
        let mut edits = viewer.edits;
        edits.graph_changed |= graph_view::read_positions(&self.snarl, &mut self.vizlet.graph);
        let released = ui.input(|input| input.pointer.any_released());
        let dropped = (on_graph && released)
            .then(|| egui::DragAndDrop::take_payload::<DraggedSignal>(ui.ctx()))
            .flatten();
        if let (Some(signal), Some(pos)) = (dropped, pointer) {
            let at = self.to_graph(pos);
            edits.merge(add_signal(&mut self.vizlet.graph, &signal, at, library));
        }
        let delete = ui
            .input(|input| input.key_pressed(Key::Delete) || input.key_pressed(Key::Backspace))
            && ui.memory(|memory| memory.focused().is_none());
        if delete {
            edits.merge(self.delete_selected(id, ui));
        }
        edits
    }

    /// Removes the selected nodes from this Vizlet: the one clicked, and any selected with Shift.
    /// The Vizlet node stays: it is the window.
    fn delete_selected(&mut self, id: Id, ui: &Ui) -> Edits {
        let mut selected: Vec<Source> = egui_snarl::ui::get_selected_nodes(id, ui.ctx())
            .into_iter()
            .map(|node| self.snarl[node].source)
            .collect();
        selected.extend(self.selected.take());
        let mut edits = Edits::default();
        for source in selected {
            let Source::Node(node) = source else {
                continue;
            };
            // WHY: a node selected both ways is in the list twice; the second time it is gone.
            if self.vizlet.graph.remove_node(node).is_ok() {
                edits.graph_changed = true;
            }
        }
        edits
    }

    /// The middle of what the graph area shows, in graph space.
    fn middle(&self, ui: &Ui) -> GraphPosition {
        self.to_graph(ui.available_rect_before_wrap().center())
    }

    fn to_graph(&self, screen: egui::Pos2) -> GraphPosition {
        let pos = self.to_screen.inverse() * screen;
        GraphPosition { x: pos.x, y: pos.y }
    }
}

/// What one frame's edits did.
#[derive(Default)]
struct Edits {
    graph_changed: bool,
    /// New Synapses, Engrams and NeuroNodes, already in the library, to be saved.
    items: Vec<Item>,
    refused: Option<String>,
}

impl Edits {
    fn merge(&mut self, other: Edits) {
        self.graph_changed |= other.graph_changed;
        self.items.extend(other.items);
        if other.refused.is_some() {
            self.refused = other.refused;
        }
    }

    fn from_result(result: Result<(), GraphError>) -> Edits {
        match result {
            Ok(()) => Edits {
                graph_changed: true,
                ..Edits::default()
            },
            Err(error) => Edits::refused(error.to_string()),
        }
    }

    fn refused(message: String) -> Edits {
        Edits {
            refused: Some(message),
            ..Edits::default()
        }
    }
}

/// The toolbar above the graph, with the last refusal beside it. Returns what to add.
fn toolbar(ui: &mut Ui, refused: &mut Option<String>) -> Option<NewNode> {
    let mut add = None;
    ui.horizontal(|ui| {
        for (new, label) in [
            (NewNode::SensorySynapse, "+ Sensory Synapse"),
            (NewNode::MotorSynapse, "+ Motor Synapse"),
            (NewNode::Engram, "+ Engram"),
            (NewNode::NeuroNode, "+ NeuroNode"),
        ] {
            if ui.button(label).clicked() {
                add = Some(new);
            }
        }
        let Some(message) = refused.as_ref() else {
            return;
        };
        ui.separator();
        ui.colored_label(ui.visuals().warn_fg_color, format!("⚠ {message}"));
        if ui.small_button("×").on_hover_text("Dismiss").clicked() {
            *refused = None;
        }
    });
    add
}

/// A new Vizlet with an empty graph and the default window (`docs/ui-layout.md`, Document Tabs
/// and the Graph).
fn new_vizlet() -> Vizlet {
    let window = WindowSettings {
        size: WindowSize::new(300.0, 300.0).expect("300 × 300 is a valid window size"),
        position: WindowPosition { x: 200.0, y: 200.0 },
        always_on_top: true,
        click_through: false,
        locked: false,
        overlay: true,
        capture_window: false,
        capture_background: CaptureBackground::Transparent,
    };
    // WHY: the author comes from Global Settings, which do not exist yet.
    Vizlet::new("New Vizlet", "", window)
}

/// Makes a new Synapse, Engram or NeuroNode as the mockup's toolbar does, puts it in the library
/// and adds it to the graph at `at`.
fn add_node(graph: &mut Graph, new: NewNode, at: GraphPosition, library: &mut Library) -> Edits {
    let (kind, item) = match new {
        NewNode::SensorySynapse | NewNode::MotorSynapse => {
            let synapse = new_synapse(new == NewNode::SensorySynapse);
            library.insert_synapse(synapse.clone());
            (NodeKind::Synapse(synapse.id()), Item::Synapse(synapse))
        }
        NewNode::Engram => {
            let engram = new_engram();
            library.insert_engram(engram.clone());
            (NodeKind::Engram(engram.id()), Item::Engram(engram))
        }
        NewNode::NeuroNode => {
            let neuronode = NeuroNode::new("New NeuroNode");
            library.insert_neuronode(neuronode.clone());
            (
                NodeKind::NeuroNode(neuronode.id()),
                Item::NeuroNode(neuronode),
            )
        }
    };
    let mut edits = Edits::from_result(graph.add_node(kind, at, library).map(|_| ()));
    edits.items.push(item);
    edits
}

/// A Sensory starting point reads a number and changes an Engram; a Motor one makes a number
/// from time. Which it is stays worked out from the wiring (D22).
fn new_synapse(sensory: bool) -> Synapse {
    if !sensory {
        let mut synapse = Synapse::new("New Motor Synapse");
        synapse.add_output("Out 1", ValueType::Number, "sin(time)");
        return synapse;
    }
    let mut synapse = Synapse::new("New Sensory Synapse");
    synapse.add_input("In 1", ValueType::Number);
    synapse.add_object();
    synapse.add_output("Out 1", ValueType::Number, "In1");
    synapse
}

fn new_engram() -> Engram {
    let orange = Rgba::opaque(0xFF, 0x71, 0x00);
    let look = Look {
        size: 10.0,
        color: orange,
        opacity: 1.0,
        shown: true,
        glow: 0.5,
        glow_color: orange,
        edge_fade: 0.0,
        edge_line: 0.0,
        edge_color: Rgba::BLACK,
    };
    Engram::new("New Circle", Shape::Circle, look)
}

fn add_signal(
    graph: &mut Graph,
    signal: &DraggedSignal,
    at: GraphPosition,
    library: &Library,
) -> Edits {
    let kind = NodeKind::Signal(Signal {
        device: signal.device.clone(),
        kind: signal.kind,
        number: signal.number,
    });
    Edits::from_result(graph.add_node(kind, at, library).map(|_| ()))
}

/// Draws the nodes and turns wiring gestures into model edits.
struct Viewer<'a> {
    graph: &'a mut Graph,
    library: &'a Library,
    to_screen: TSTransform,
    edits: Edits,
    /// Where a plain click landed this frame, if there was one.
    click: Option<Pos2>,
    /// The topmost node under that click.
    clicked: Option<Source>,
    /// The node to outline as selected.
    selected: Option<Source>,
}

impl Viewer<'_> {
    fn unwire(&mut self, snarl: &Snarl<GraphNode>, to: InPinId) {
        let result = match graph_view::unwire(snarl, to) {
            None => return,
            Some(Unwire::Input(end)) => {
                self.graph.disconnect(end);
                Ok(())
            }
            Some(Unwire::Layer(at)) => graph_view::remove_layer(self.graph, at, self.library),
        };
        self.edits.merge(Edits::from_result(result));
    }
}

impl SnarlViewer<GraphNode> for Viewer<'_> {
    fn title(&mut self, node: &GraphNode) -> String {
        node.title.clone()
    }

    fn header_frame(
        &mut self,
        default: egui::Frame,
        node: egui_snarl::NodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        snarl: &Snarl<GraphNode>,
    ) -> egui::Frame {
        default.fill(tint_colour(snarl[node].tint))
    }

    fn show_header(
        &mut self,
        node: egui_snarl::NodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        ui: &mut Ui,
        snarl: &mut Snarl<GraphNode>,
    ) {
        let node = &snarl[node];
        ui.label(RichText::new(&node.title).strong().color(Color32::WHITE));
        if let Some(badge) = node.badge {
            let (text, colour) = badge_look(badge);
            ui.label(RichText::new(text).small().strong().color(colour));
        }
    }

    fn inputs(&mut self, node: &GraphNode) -> usize {
        node.inputs.len()
    }

    fn show_input(
        &mut self,
        pin: &InPin,
        ui: &mut Ui,
        snarl: &mut Snarl<GraphNode>,
    ) -> impl SnarlPin + 'static {
        let graph_pin = &snarl[pin.id.node].inputs[pin.id.input];
        ui.label(&graph_pin.label);
        GraphPinLook::of(graph_pin.kind)
    }

    fn outputs(&mut self, node: &GraphNode) -> usize {
        node.outputs.len()
    }

    fn show_output(
        &mut self,
        pin: &OutPin,
        ui: &mut Ui,
        snarl: &mut Snarl<GraphNode>,
    ) -> impl SnarlPin + 'static {
        let graph_pin = &snarl[pin.id.node].outputs[pin.id.output];
        ui.label(&graph_pin.label);
        GraphPinLook::of(graph_pin.kind)
    }

    fn has_footer(&mut self, node: &GraphNode) -> bool {
        node.summary.is_some()
    }

    fn show_footer(
        &mut self,
        node: egui_snarl::NodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        ui: &mut Ui,
        snarl: &mut Snarl<GraphNode>,
    ) {
        if let Some(summary) = &snarl[node].summary {
            ui.weak(RichText::new(summary).small());
        }
    }

    fn connect(&mut self, from: &OutPin, to: &InPin, snarl: &mut Snarl<GraphNode>) {
        let result = match graph_view::wire_edit(snarl, from.id, to.id) {
            WireEdit::Connect { from, to } => self.graph.connect(from, to, self.library),
            WireEdit::PlaceLayer { node, at } => {
                graph_view::place_layer(self.graph, node, at, self.library)
            }
            WireEdit::Refuse(reason) => {
                self.edits.merge(Edits::refused(reason.to_owned()));
                return;
            }
        };
        self.edits.merge(Edits::from_result(result));
    }

    fn disconnect(&mut self, _from: &OutPin, to: &InPin, snarl: &mut Snarl<GraphNode>) {
        self.unwire(snarl, to.id);
    }

    fn drop_inputs(&mut self, pin: &InPin, snarl: &mut Snarl<GraphNode>) {
        self.unwire(snarl, pin.id);
    }

    fn drop_outputs(&mut self, pin: &OutPin, snarl: &mut Snarl<GraphNode>) {
        // WHY: from the bottom layer up, so taking one layer off does not move the next one's
        // place.
        let mut remotes = pin.remotes.clone();
        remotes.sort_by_key(|remote| std::cmp::Reverse(remote.input));
        for remote in remotes {
            self.unwire(snarl, remote);
        }
    }

    fn current_transform(&mut self, to_global: &mut TSTransform, _snarl: &mut Snarl<GraphNode>) {
        self.to_screen = *to_global;
    }

    /// Called for each node in drawing order, so the last node under the click is the top one.
    fn final_node_rect(
        &mut self,
        node: egui_snarl::NodeId,
        rect: Rect,
        ui: &mut Ui,
        snarl: &mut Snarl<GraphNode>,
    ) {
        let source = snarl[node].source;
        // WHY: `rect` is in graph space, the click in screen space.
        let click = self.click.map(|click| self.to_screen.inverse() * click);
        if click.is_some_and(|click| rect.contains(click)) {
            self.clicked = Some(source);
        }
        if self.selected == Some(source) {
            ui.painter().rect_stroke(
                rect.expand(2.0),
                6.0,
                Stroke::new(2.0, SELECTED_OUTLINE),
                StrokeKind::Outside,
            );
        }
    }
}

/// The outline of the selected node: the mockup's accent orange.
const SELECTED_OUTLINE: Color32 = Color32::from_rgb(0xFF, 0x71, 0x00);

/// Where the primary button was clicked this frame without Shift or Ctrl, which egui-snarl keeps
/// for its own selection gestures.
fn plain_click(ui: &Ui) -> Option<Pos2> {
    ui.input(|input| {
        let plain = !input.modifiers.shift && !input.modifiers.command;
        (plain && input.pointer.primary_clicked())
            .then(|| input.pointer.interact_pos())
            .flatten()
    })
}

fn graph_style() -> SnarlStyle {
    SnarlStyle {
        collapsible: Some(false),
        // WHY: egui-snarl fits the nodes into view on first show and on a double-click, zooming in
        // up to 200%, so a graph with one or two nodes opened oversized. It stops at 100% instead.
        max_scale: Some(1.0),
        ..SnarlStyle::new()
    }
}

/// The mockup's node colours (`docs/mockups/StarVizion_Mockup_v2_Graph.html`).
fn tint_colour(tint: Tint) -> Color32 {
    match tint {
        Tint::Signal => Color32::from_rgb(0x6B, 0x3A, 0x12),
        Tint::SensorySynapse => Color32::from_rgb(0x1C, 0x5E, 0x6B),
        Tint::MotorSynapse => Color32::from_rgb(0x5A, 0x3F, 0x7A),
        Tint::Engram => Color32::from_rgb(0x6B, 0x5A, 0x12),
        Tint::NeuroNode => Color32::from_rgb(0x1F, 0x5A, 0x33),
        Tint::Vizlet => Color32::from_rgb(0x7A, 0x2E, 0x1A),
    }
}

fn badge_look(badge: Badge) -> (&'static str, Color32) {
    match badge {
        Badge::Sensory => ("SENSORY", Color32::from_rgb(0x33, 0xD7, 0xE8)),
        Badge::Motor => ("MOTOR", Color32::from_rgb(0xB7, 0x8C, 0xD9)),
        Badge::Live => ("LIVE", Color32::from_rgb(0x4F, 0xC5, 0x6B)),
        Badge::Static => ("STATIC", Color32::from_rgb(0x8F, 0xA0, 0xAD)),
    }
}

/// A pin's shape and colour by what it carries: the mockup's colours, a gold diamond for a
/// visual object and a square for a layer (`docs/ui-layout.md`, Document Tabs and the Graph).
struct GraphPinLook {
    colour: Color32,
    shape: PinLookShape,
}

enum PinLookShape {
    Circle,
    Diamond,
    Square,
}

impl GraphPinLook {
    fn of(kind: PinKind) -> GraphPinLook {
        let (colour, shape) = match kind {
            PinKind::Value(ValueType::Number) => {
                (Color32::from_rgb(0x33, 0xD7, 0xE8), PinLookShape::Circle)
            }
            PinKind::Value(ValueType::Boolean) => {
                (Color32::from_rgb(0xB7, 0x8C, 0xD9), PinLookShape::Circle)
            }
            PinKind::Value(ValueType::Color) => {
                (Color32::from_rgb(0xFF, 0x71, 0x00), PinLookShape::Circle)
            }
            PinKind::Value(ValueType::Text) => {
                (Color32::from_rgb(0xC2, 0xC2, 0xC2), PinLookShape::Circle)
            }
            PinKind::Object => (Color32::from_rgb(0xF2, 0xC1, 0x4E), PinLookShape::Diamond),
            PinKind::Layer => (Color32::from_rgb(0x4F, 0xC5, 0x6B), PinLookShape::Square),
        };
        GraphPinLook { colour, shape }
    }
}

impl SnarlPin for GraphPinLook {
    fn draw(
        self,
        snarl_style: &SnarlStyle,
        style: &Style,
        rect: Rect,
        painter: &Painter,
    ) -> PinWireInfo {
        let shape = match self.shape {
            PinLookShape::Circle => PinShape::Circle,
            PinLookShape::Square => PinShape::Square,
            PinLookShape::Diamond => {
                let centre = rect.center();
                let half = rect.width().min(rect.height()) * 0.6;
                painter.add(PathShape {
                    points: vec![
                        centre - vec2(0.0, half),
                        centre + vec2(half, 0.0),
                        centre + vec2(0.0, half),
                        centre - vec2(half, 0.0),
                    ],
                    closed: true,
                    fill: self.colour,
                    stroke: Stroke::NONE.into(),
                });
                return PinWireInfo {
                    color: self.colour,
                    style: snarl_style.wire_style.unwrap_or(WireStyle::Bezier5),
                };
            }
        };
        PinInfo::default()
            .with_shape(shape)
            .with_fill(self.colour)
            .with_stroke(Stroke::NONE)
            .draw(snarl_style, style, rect, painter)
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Modifiers, PointerButton, RawInput, pos2};

    use super::*;

    /// A document with a Motor Synapse, an Engram, a NeuroNode and a Sensory Synapse, drawn a few
    /// times in a 1200 × 800 window so egui-snarl has laid them out.
    struct Bench {
        context: egui::Context,
        document: Document,
        library: Library,
        time: f64,
    }

    impl Bench {
        fn new() -> Bench {
            let mut library = Library::default();
            let mut vizlet = new_vizlet();
            let kinds = [
                NewNode::MotorSynapse,
                NewNode::Engram,
                NewNode::NeuroNode,
                NewNode::SensorySynapse,
            ];
            for (index, new) in kinds.into_iter().enumerate() {
                let step = index as f32;
                let at = GraphPosition {
                    x: -300.0 + 200.0 * step,
                    y: -150.0 + 60.0 * step,
                };
                add_node(&mut vizlet.graph, new, at, &mut library);
            }
            library.insert_vizlet(vizlet.clone());
            let mut bench = Bench {
                context: egui::Context::default(),
                document: Document {
                    vizlet,
                    snarl: Snarl::new(),
                    to_screen: TSTransform::IDENTITY,
                    selected: None,
                },
                library,
                time: 0.0,
            };
            for _ in 0..3 {
                bench.frame(Vec::new());
            }
            bench
        }

        fn frame(&mut self, events: Vec<Event>) -> Edits {
            self.time += 0.05;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
                time: Some(self.time),
                events,
                ..RawInput::default()
            };
            let mut edits = Edits::default();
            let mut output = self.context.run_ui(input, |ui| {
                edits = self.document.show(ui, &mut self.library);
            });
            output.textures_delta.clear();
            edits
        }

        /// A left click at `at`, in graph space.
        fn click(&mut self, at: GraphPosition) {
            let pos = self.document.to_screen * pos2(at.x, at.y);
            self.frame(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                self.frame(vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }]);
            }
        }

        fn press(&mut self, key: Key) -> Edits {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }])
        }
    }

    /// A point on a node's header.
    fn on_header(position: GraphPosition) -> GraphPosition {
        GraphPosition {
            x: position.x + 30.0,
            y: position.y + 12.0,
        }
    }

    #[test]
    fn a_click_selects_the_node_under_it_and_one_on_empty_space_clears_it() {
        let mut bench = Bench::new();
        let nodes = bench.document.vizlet.graph.nodes().to_vec();

        for node in &nodes {
            bench.click(on_header(node.position));
            assert_eq!(bench.document.selected, Some(Source::Node(node.id)));
        }
        bench.click(GraphPosition { x: 0.0, y: 300.0 });
        assert_eq!(bench.document.selected, None);
    }

    #[test]
    fn delete_removes_the_selected_node_from_the_vizlet_only() {
        let mut bench = Bench::new();
        let engram = bench.document.vizlet.graph.nodes()[1].clone();
        bench.click(on_header(engram.position));

        let edits = bench.press(Key::Delete);

        assert!(edits.graph_changed);
        assert!(bench.document.vizlet.graph.node(engram.id).is_none());
        assert_eq!(bench.document.vizlet.graph.nodes().len(), 3);
        let NodeKind::Engram(item) = engram.kind else {
            panic!("the second node is the Engram");
        };
        assert!(bench.library.engram(item).is_some());
    }
}
