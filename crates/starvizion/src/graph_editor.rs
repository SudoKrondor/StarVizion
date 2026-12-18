//! The Editor's centre: one document tab per open Vizlet, the toolbar that adds nodes, and the
//! Vizlet's graph drawn with egui-snarl (`docs/ui-layout.md`, Document Tabs and the Graph; D21,
//! D24, D26). The tabs are an egui_dock area: dragged to an edge they split the area, dragged
//! out they float, so two Vizlets can be seen at once (D46). The one last clicked is in focus:
//! the toolbar and the right panel work on it.
//!
//! Every connection is a jigsaw piece (D43, `pieces.rs`). A piece is plugged in by dragging a wire
//! from its nib, by dragging its name, or by dragging a Signal from the Signals panel: onto a
//! slot, where it replaces what is there, or onto a socket, which adds a pin for it. Dragging a
//! plugged piece's name pulls it off and leaves the slot empty; × removes the slot.
//!
//! Every edit goes to the model first. A wire the model refuses is never drawn: its reason shows
//! above the graph and in the Output Log. Every changed item is handed back to be saved.

use std::collections::HashSet;

use eframe::egui::{
    self, Color32, Id, Key, Pos2, Rect, Response, RichText, Stroke, StrokeKind, Ui,
    emath::TSTransform,
    text::{CCursor, CCursorRange, LayoutJob, TextFormat},
    text_edit::TextEditOutput,
};
use egui_dock::tab_viewer::OnCloseResponse;
use egui_dock::{DockArea, DockState, TabViewer};
use egui_snarl::ui::{PinPlacement, SnarlPin, SnarlStyle, SnarlViewer, SnarlWidget};
use egui_snarl::{InPin, InPinId, OutPin, OutPinId, Snarl};
use starvizion_model::{
    CaptureBackground, Endpoint, Engram, Graph, GraphError, GraphPosition, Item, Library, Look,
    NeuroNode, NodeId, NodeKind, PinId, PinType, Port, Preset, Rgba, Signal, Synapse, SynapseId,
    Vizlet, VizletId, WindowPosition, WindowSettings, WindowSize,
};

use crate::device_names::DeviceNames;
use crate::graph_view::{
    self, Badge, DropEdit, GraphNode, Kind, NameOf, Nib, Piece, PinRole, SignalLabels, Socket,
    Source, Tint, Unwire,
};
use crate::pieces::{self, NIB_SIZE, PinState};
use crate::pin_names;
use crate::signal_table::SignalTable;
use crate::signals_panel::DraggedSignal;
use crate::synapse_check::{CheckCache, formula_name, suggest_name};
use crate::vizlet_windows::Readout;
use crate::{node_panel, window_panel};

/// The open documents and what the graph area shows above them.
pub struct GraphEditor {
    documents: Vec<Document>,
    /// Where each open Vizlet's tab sits: in which pane, split or floating. Saved with the layout.
    dock: DockState<VizletId>,
    /// The dock was changed by code (a tab opened or brought forward) since the app last asked.
    dock_touched: bool,
    /// A Vizlet "+ New Vizlet" made, until the app takes it to show its window.
    created: Option<VizletId>,
    /// Why the last edit was refused, until the next edit or until dismissed.
    refused: Option<String>,
    /// The StarCalc errors of the Synapse the right panel shows.
    synapse_check: CheckCache,
    /// The tab whose name is being typed, after a double-click on it.
    renaming: Option<Renaming>,
}

/// A tab being renamed: the Vizlet and the name typed so far.
struct Renaming {
    id: VizletId,
    name: String,
    /// The text field has been given the keyboard focus.
    focused: bool,
}

/// What the right panel's Selected Node tab did this frame.
#[derive(Default)]
pub struct PanelEdits {
    /// Every item that changed, already in the library, to be saved.
    pub items: Vec<Item>,
    /// The user asked for the Vizlet Window tab.
    pub open_window_tab: bool,
}

/// One open Vizlet. Its graph is edited here and copied into the library whenever it changes.
struct Document {
    vizlet: Vizlet,
    snarl: Snarl<GraphNode>,
    /// Graph space to screen, as egui-snarl last drew it.
    to_screen: TSTransform,
    /// The node a plain click selected. egui-snarl itself selects only with Shift held.
    selected: Option<Source>,
    /// Where the graph was last drawn, on screen: the toolbar adds nodes in its middle.
    area: Rect,
    /// A name being typed in place on this graph.
    naming: Option<Naming>,
}

/// A name being typed in place: a new node's title, or a piece's name after a click on it (D43).
struct Naming {
    field: NameField,
    /// What the name is the name of.
    of: NameOf,
    text: String,
    /// The name before typing: Escape keeps it, and typing it again renames nothing.
    before: String,
    /// The field has been given the keyboard focus, with its text selected.
    focused: bool,
}

/// Where a name is being typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum NameField {
    /// A new node's title.
    Title(Source),
    /// An output's piece.
    Piece(OutPinId),
    /// A slot: the piece plugged in, or an unwired input's own name.
    Slot(InPinId),
}

impl Default for GraphEditor {
    fn default() -> GraphEditor {
        GraphEditor {
            documents: Vec::new(),
            dock: DockState::new(Vec::new()),
            dock_touched: false,
            created: None,
            refused: None,
            synapse_check: CheckCache::default(),
            renaming: None,
        }
    }
}

/// What the toolbar adds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NewNode {
    Synapse,
    Engram,
    NeuroNode,
}

/// A piece being dragged by its name: pulled off a slot, or taken from an output.
#[derive(Debug, Clone)]
struct DraggedPiece {
    piece: Piece,
    label: String,
    nib: Nib,
}

impl GraphEditor {
    /// The editor as it was left: `layout` is the saved tab layout, its Vizlets opened again.
    /// Tabs of Vizlets no longer in the library are dropped.
    pub fn restore(layout: Option<DockState<VizletId>>, library: &Library) -> GraphEditor {
        let mut editor = GraphEditor::default();
        let Some(layout) = layout else {
            return editor;
        };
        editor.dock = layout.filter_tabs(|id| library.vizlet(*id).is_some());
        // WHY: tabs of Vizlets that are gone were just dropped; the layout saved says so.
        editor.dock_touched = true;
        let tabs: Vec<VizletId> = editor.dock.iter_all_tabs().map(|(_, id)| *id).collect();
        for id in tabs {
            editor.add_document(id, library);
        }
        editor
    }

    /// The tab layout, to save.
    pub fn layout(&self) -> &DockState<VizletId> {
        &self.dock
    }

    /// Whether code changed the tab layout since the last call. The pilot changes it only with
    /// the pointer, so the app checks it after a click or a drag, and after this says so.
    pub fn take_dock_touched(&mut self) -> bool {
        std::mem::take(&mut self.dock_touched)
    }

    /// Opens a Vizlet from the library as a document tab in the pane in focus, or brings its tab
    /// forward and into focus if it is open.
    pub fn open(&mut self, id: VizletId, library: &Library) {
        self.dock_touched = true;
        if let Some(path) = self.dock.find_tab(&id) {
            // WHY: a path just found is valid, so neither call can fail.
            let _ = self.dock.set_active_tab(path);
            self.dock.set_focused_node_and_surface(path.node_path());
            return;
        }
        if self.add_document(id, library) {
            self.dock.push_to_focused_leaf(id);
        }
    }

    /// Adds the document of a Vizlet in the library. Returns whether it is there.
    fn add_document(&mut self, id: VizletId, library: &Library) -> bool {
        if self.document_index(id).is_some() {
            return true;
        }
        let Some(vizlet) = library.vizlet(id) else {
            return false;
        };
        self.documents.push(Document {
            vizlet: vizlet.clone(),
            snarl: Snarl::new(),
            to_screen: TSTransform::IDENTITY,
            selected: None,
            area: Rect::NOTHING,
            naming: None,
        });
        true
    }

    /// The open Vizlet in focus: the tab shown in the pane last clicked, else the first tab.
    fn focused(&mut self) -> Option<VizletId> {
        if let Some((_, id)) = self.dock.find_active_focused() {
            return Some(*id);
        }
        self.dock.iter_all_tabs().map(|(_, id)| *id).next()
    }

    /// The centre of the Editor: the tabs, then the active tab. Returns every item that changed,
    /// to be saved; the library already holds the changes.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        library: &mut Library,
        signals: &SignalTable,
        names: &mut DeviceNames,
    ) -> Vec<Item> {
        let mut changed = self.top_row(ui, library);
        let focused = self.focused();
        let add = toolbar(ui, &mut self.refused, focused.is_some());
        ui.separator();
        let Some(focused) = focused else {
            ui.centered_and_justified(|ui| {
                ui.weak("Open a Vizlet from the Library, or make one with + New Vizlet.")
            });
            return changed;
        };
        let mut edits = Vec::new();
        if let (Some(new), Some(index)) = (add, self.document_index(focused)) {
            let document = &mut self.documents[index];
            let at = document.middle();
            let (added, node) = add_node(&mut document.vizlet.graph, new, at, library);
            if let Some(node) = node {
                document.name_new_node(node, library);
            }
            edits.push((focused, added));
        }
        let labels = |signal: &Signal| {
            let piece = pin_names::piece_name(signal, names, signals);
            SignalLabels {
                title: names.signal_title(signal, signals),
                name: names
                    .signal_name(&signal.device, signal.kind, signal.number, signals)
                    .map_or_else(|| piece.clone(), str::to_owned),
                piece,
            }
        };
        edits.extend(self.dock_area(ui, library, &labels, focused));
        // WHY: a tab closed with its × is gone from the dock; its document goes with it.
        let open: HashSet<VizletId> = self.dock.iter_all_tabs().map(|(_, id)| *id).collect();
        self.documents
            .retain(|document| open.contains(&document.vizlet.id()));
        self.renaming
            .take_if(|renaming| !open.contains(&renaming.id));
        for (id, mut edits) in edits {
            let renamed = std::mem::take(&mut edits.renamed);
            changed.extend(self.take_edits(id, edits, library));
            let Some(index) = self.document_index(id) else {
                continue;
            };
            let graph = &self.documents[index].vizlet.graph;
            for (of, typed) in renamed {
                changed.extend(rename(&of, &typed, graph, library, (signals, names)));
            }
        }
        changed
    }

    /// The tabs and the graphs in them. Returns what each graph did, and starts renaming a tab
    /// that was double-clicked.
    fn dock_area(
        &mut self,
        ui: &mut Ui,
        library: &mut Library,
        signal_labels: &dyn Fn(&Signal) -> SignalLabels,
        focused: VizletId,
    ) -> Vec<(VizletId, Edits)> {
        let mut viewer = Tabs {
            documents: &mut self.documents,
            library,
            signal_labels,
            focused,
            edits: Vec::new(),
            rename: None,
        };
        DockArea::new(&mut self.dock)
            .id(Id::unique("vizlet_tabs"))
            .style(egui_dock::Style::from_egui(ui.style()))
            .show_add_buttons(false)
            .show_leaf_close_all_buttons(false)
            .show_leaf_collapse_buttons(false)
            .show_inside(ui, &mut viewer);
        let (edits, rename) = (viewer.edits, viewer.rename);
        if let Some(id) = rename {
            self.start_renaming(id);
        }
        edits
    }

    /// Keeps what one document's graph did: a refused edit's reason, the items it changed, and
    /// the Vizlet if its graph changed.
    fn take_edits(&mut self, id: VizletId, edits: Edits, library: &mut Library) -> Vec<Item> {
        if let Some(message) = edits.refused {
            tracing::warn!("{message}");
            self.refused = Some(message);
        } else if edits.graph_changed {
            self.refused = None;
        }
        let mut changed = edits.items;
        if edits.graph_changed
            && let Some(index) = self.document_index(id)
        {
            let vizlet = &self.documents[index].vizlet;
            library.insert_vizlet(vizlet.clone());
            changed.push(Item::Vizlet(vizlet.clone()));
        }
        changed
    }

    fn start_renaming(&mut self, id: VizletId) {
        if let Some(index) = self.document_index(id) {
            self.renaming = Some(Renaming {
                id,
                name: self.documents[index].vizlet.name.clone(),
                focused: false,
            });
        }
    }

    /// The right panel's Selected Node tab for the node selected in the open Vizlet. An edited
    /// Synapse, Engram or NeuroNode goes into the library at once, so the graph shows it this
    /// frame; a pin taken away takes its wires with it. A Signal's name goes into `names`.
    pub fn selected_node(
        &mut self,
        ui: &mut Ui,
        library: &mut Library,
        signals: &SignalTable,
        names: &mut DeviceNames,
    ) -> PanelEdits {
        let mut edits = PanelEdits::default();
        let Some(id) = self.focused() else {
            return edits;
        };
        let Some(index) = self.document_index(id) else {
            return edits;
        };
        let document = &mut self.documents[index];
        let Some(source) = document.selected else {
            ui.weak("Select something on the graph.");
            return edits;
        };
        let vizlet = &document.vizlet;
        let changed = ui
            .push_id(source, |ui| {
                egui::ScrollArea::vertical()
                    .show(ui, |ui| match source {
                        Source::Vizlet => {
                            let mut after = vizlet.clone();
                            edits.open_window_tab =
                                node_panel::vizlet_node(ui, &mut after, library);
                            (after != *vizlet).then_some(Item::Vizlet(after))
                        }
                        Source::Node(node) => {
                            let check = &mut self.synapse_check;
                            edit_node(ui, vizlet, node, library, (signals, names), check)
                        }
                    })
                    .inner
            })
            .inner;
        let Some(item) = changed else {
            return edits;
        };
        if let Item::Synapse(after) = &item {
            let before = library
                .synapse(after.id())
                .expect("an edited Synapse came from the library");
            if document.remove_pin_wires(after.id(), &node_panel::removed_ports(before, after)) {
                library.insert_vizlet(document.vizlet.clone());
                edits.items.push(Item::Vizlet(document.vizlet.clone()));
            }
        }
        if let Item::Vizlet(after) = &item {
            document.vizlet = after.clone();
        }
        insert_item(library, item.clone());
        edits.items.push(item);
        // WHY: the panel showed the errors of the Synapse before this edit; it shows the new ones
        // on the next pass.
        ui.ctx().request_repaint();
        edits
    }

    /// The right panel's Vizlet Window tab for the open Vizlet. Returns the Vizlet if its window
    /// settings changed, already in the library, to be saved.
    pub fn vizlet_window(
        &mut self,
        ui: &mut Ui,
        library: &mut Library,
        readout: &dyn Fn(VizletId) -> Option<Readout>,
    ) -> Option<Item> {
        let Some(index) = self.focused().and_then(|id| self.document_index(id)) else {
            ui.weak("Open a Vizlet to edit its window.");
            return None;
        };
        let vizlet = &mut self.documents[index].vizlet;
        vizlet.window = window_panel::show(ui, vizlet, readout(vizlet.id()))?;
        library.insert_vizlet(vizlet.clone());
        Some(Item::Vizlet(vizlet.clone()))
    }

    /// The Vizlet "+ New Vizlet" made since the last call, whose window should appear at once.
    pub fn take_created(&mut self) -> Option<VizletId> {
        self.created.take()
    }

    /// A Vizlet was changed outside the editor, such as by dragging its window: the open
    /// document takes the change, or the next graph edit would save the old state back.
    pub fn vizlet_changed(&mut self, vizlet: &Vizlet) {
        if let Some(index) = self.document_index(vizlet.id()) {
            self.documents[index].vizlet = vizlet.clone();
        }
    }

    /// The Vizlets open as tabs.
    pub fn open_vizlets(&self) -> impl Iterator<Item = VizletId> {
        self.documents.iter().map(|document| document.vizlet.id())
    }

    fn document_index(&self, id: VizletId) -> Option<usize> {
        self.documents
            .iter()
            .position(|document| document.vizlet.id() == id)
    }

    /// The row above the tabs: "+ New Vizlet", and the name field while a tab is renamed (after a
    /// double-click on it). Returns the Vizlet it made or renamed.
    fn top_row(&mut self, ui: &mut Ui, library: &mut Library) -> Vec<Item> {
        let mut created = None;
        let mut renamed = Renamed::Typing;
        ui.horizontal(|ui| {
            if ui.button("+ New Vizlet").clicked() {
                let vizlet = new_vizlet(library);
                library.insert_vizlet(vizlet.clone());
                created = Some(vizlet);
            }
            if let Some(renaming) = self.renaming.as_mut() {
                ui.separator();
                ui.label("Rename:");
                renamed = rename_field(ui, renaming);
            }
        });
        let mut changed = Vec::new();
        match renamed {
            Renamed::Typing => {}
            Renamed::Dropped => self.renaming = None,
            Renamed::Kept(name) => {
                let renaming = self.renaming.take().expect("a tab was being renamed");
                changed.extend(self.rename(renaming.id, &name, library));
            }
        }
        if let Some(vizlet) = created {
            tracing::info!(name = %vizlet.name, "Vizlet created");
            self.open(vizlet.id(), library);
            self.created = Some(vizlet.id());
            changed.push(Item::Vizlet(vizlet));
        }
        changed
    }

    /// Renames an open Vizlet and puts it in the library. Returns it to be saved, or nothing if
    /// the name is blank or unchanged.
    fn rename(&mut self, id: VizletId, name: &str, library: &mut Library) -> Option<Item> {
        let name = name.trim();
        let index = self.document_index(id)?;
        let document = &mut self.documents[index];
        if name.is_empty() || name == document.vizlet.name {
            return None;
        }
        tracing::info!(from = %document.vizlet.name, to = %name, "Vizlet renamed");
        document.vizlet.name = name.to_owned();
        library.insert_vizlet(document.vizlet.clone());
        Some(Item::Vizlet(document.vizlet.clone()))
    }
}

/// Where renaming a tab has got to.
enum Renamed {
    /// The user is still typing.
    Typing,
    /// Enter or a click elsewhere kept this name.
    Kept(String),
    /// Escape dropped the new name.
    Dropped,
}

/// The text field in place of a tab being renamed.
fn rename_field(ui: &mut Ui, renaming: &mut Renaming) -> Renamed {
    let field = ui.add(
        egui::TextEdit::singleline(&mut renaming.name)
            .desired_width(140.0)
            .hint_text("Vizlet name"),
    );
    if !renaming.focused {
        field.request_focus();
        renaming.focused = true;
        return Renamed::Typing;
    }
    if !field.lost_focus() {
        return Renamed::Typing;
    }
    if ui.input(|input| input.key_pressed(Key::Escape)) {
        return Renamed::Dropped;
    }
    Renamed::Kept(renaming.name.clone())
}

/// A tab's text: the Vizlet's name, or "Unnamed" while the name is blank.
fn tab_label(name: &str) -> &str {
    if name.trim().is_empty() {
        "Unnamed"
    } else {
        name
    }
}

/// Draws each tab of the dock area: the graph of its Vizlet.
struct Tabs<'a> {
    documents: &'a mut Vec<Document>,
    library: &'a mut Library,
    signal_labels: &'a dyn Fn(&Signal) -> SignalLabels,
    /// The Vizlet in focus, which alone takes the Delete key.
    focused: VizletId,
    /// What each graph did this frame.
    edits: Vec<(VizletId, Edits)>,
    /// A tab double-clicked, to rename.
    rename: Option<VizletId>,
}

impl TabViewer for Tabs<'_> {
    type Tab = VizletId;

    fn id(&mut self, tab: &mut VizletId) -> Id {
        Id::unique(("vizlet_tab", *tab))
    }

    fn title(&mut self, tab: &mut VizletId) -> egui::WidgetText {
        let name = self
            .documents
            .iter()
            .find(|document| document.vizlet.id() == *tab)
            .map_or("Unnamed", |document| tab_label(&document.vizlet.name));
        name.to_owned().into()
    }

    fn ui(&mut self, ui: &mut Ui, tab: &mut VizletId) {
        let Some(document) = self
            .documents
            .iter_mut()
            .find(|document| document.vizlet.id() == *tab)
        else {
            return;
        };
        let focused = *tab == self.focused;
        let edits = document.show(ui, self.library, self.signal_labels, focused);
        self.edits.push((*tab, edits));
    }

    fn on_tab_button(&mut self, tab: &mut VizletId, response: &egui::Response) {
        if response.double_clicked() {
            self.rename = Some(*tab);
        }
        response.clone().on_hover_text(
            "Double-click to rename. Drag to an edge of the graph area to see two side by side, or \
             out of the tab bar to float it.",
        );
    }

    fn on_close(&mut self, _tab: &mut VizletId) -> OnCloseResponse {
        OnCloseResponse::Close
    }

    fn scroll_bars(&self, _tab: &VizletId) -> [bool; 2] {
        // WHY: the graph pans and zooms itself.
        [false, false]
    }
}

impl Document {
    /// Opens a node just added for its name to be typed, its default name selected (Escape keeps
    /// it).
    fn name_new_node(&mut self, node: NodeId, library: &Library) {
        let name = self.vizlet.graph.label(node, library);
        self.naming = Some(Naming {
            field: NameField::Title(Source::Node(node)),
            of: NameOf::Item(node),
            text: name.clone(),
            before: name,
            focused: false,
        });
    }

    /// Takes the wires off pins a Synapse of this Vizlet no longer has. Returns whether any went.
    fn remove_pin_wires(&mut self, synapse: SynapseId, ports: &[Port]) -> bool {
        let before = self.vizlet.graph.wires().len();
        for &port in ports {
            self.vizlet.graph.remove_pin_wires(synapse, port);
        }
        self.vizlet.graph.wires().len() < before
    }

    /// The graph, a Signal dropped on it, selecting by a click, and the Delete key.
    ///
    /// Only the document in `focused` takes the Delete key: with two graphs shown, a key press
    /// belongs to the one last clicked.
    fn show(
        &mut self,
        ui: &mut Ui,
        library: &mut Library,
        signal_labels: &dyn Fn(&Signal) -> SignalLabels,
        focused: bool,
    ) -> Edits {
        graph_view::sync(&mut self.snarl, &self.vizlet, library, signal_labels);
        // WHY: a selectable label takes the drag, so a node could not be moved by its header.
        ui.style_mut().interaction.selectable_labels = false;
        let id = ui.make_persistent_id(("vizlet_graph", self.vizlet.id()));
        let widget = SnarlWidget::new().id(id).style(graph_style());
        let vizlet_id = self.vizlet.id();
        let mut viewer = Viewer {
            graph: &mut self.vizlet.graph,
            library,
            signal_labels,
            to_screen: self.to_screen,
            edits: Edits::default(),
            click: plain_click(ui),
            clicked: None,
            selected: self.selected,
            naming: &mut self.naming,
            vizlet: vizlet_id,
        };
        // WHY: egui-snarl's own response does not tell whether the pointer is on the graph: it
        // does not count as under the pointer while a node is, and its rectangle is not always in
        // screen space. The area the graph is given is.
        let graph_area = ui.available_rect_before_wrap();
        self.area = graph_area;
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
        let hover = ui.input(|input| input.pointer.hover_pos());
        if let (Some(dragged), Some(at)) =
            (egui::DragAndDrop::payload::<DraggedPiece>(ui.ctx()), hover)
        {
            pieces::paint_dragged(ui.ctx(), at, &dragged.label, dragged.nib);
        }
        let released = ui.input(|input| input.pointer.any_released());
        let dropped = (on_graph && released)
            .then(|| egui::DragAndDrop::take_payload::<DraggedSignal>(ui.ctx()))
            .flatten();
        if let (Some(signal), Some(pos)) = (dropped, pointer) {
            let at = self.to_graph(pos);
            let kind = NodeKind::Signal(signal.signal());
            let added = self.vizlet.graph.add_node(kind, at, library);
            edits.merge(Edits::from_result(added.map(|_| ())));
        }
        let delete = focused
            && ui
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

    /// The middle of what the graph area last showed, in graph space.
    fn middle(&self) -> GraphPosition {
        let center = if self.area.is_positive() {
            self.area.center()
        } else {
            Pos2::ZERO
        };
        self.to_graph(center)
    }

    fn to_graph(&self, screen: egui::Pos2) -> GraphPosition {
        let pos = self.to_screen.inverse() * screen;
        GraphPosition { x: pos.x, y: pos.y }
    }
}

/// The Selected Node panel for one node of `vizlet`'s graph. Returns the node's Synapse, Engram
/// or NeuroNode if it was edited, not yet in the library.
fn edit_node(
    ui: &mut Ui,
    vizlet: &Vizlet,
    node: NodeId,
    library: &Library,
    (signals, names): (&SignalTable, &mut DeviceNames),
    synapse_check: &mut CheckCache,
) -> Option<Item> {
    let graph = &vizlet.graph;
    let kind = &graph.node(node)?.kind;
    match kind {
        NodeKind::Signal(signal) => {
            node_panel::signal(ui, signal, signals, names);
            None
        }
        NodeKind::Synapse(item) => {
            let Some(before) = library.synapse(*item) else {
                return missing_item(ui, graph, node, library);
            };
            let mut synapse = before.clone();
            let fields = node_panel::fields_reaching(graph, node, library);
            let settings = node_panel::settings_of(&fields);
            let check = synapse_check.check(before, fields);
            let wired: HashSet<PinId> = graph
                .wires()
                .iter()
                .filter(|wire| wire.to.node == node)
                .filter_map(|wire| match wire.to.port {
                    Port::Pin(pin) => Some(pin),
                    Port::Fixed => None,
                })
                .collect();
            node_panel::synapse(ui, &mut synapse, check, &settings, &wired);
            (synapse != *before).then_some(Item::Synapse(synapse))
        }
        NodeKind::Engram(item) => {
            let Some(before) = library.engram(*item) else {
                return missing_item(ui, graph, node, library);
            };
            let mut engram = before.clone();
            let used_by = node_panel::fed_by(graph, node, library);
            node_panel::engram(ui, &mut engram, &used_by);
            (engram != *before).then_some(Item::Engram(engram))
        }
        NodeKind::NeuroNode(item) => {
            let Some(before) = library.neuronode(*item) else {
                return missing_item(ui, graph, node, library);
            };
            let mut neuronode = before.clone();
            // WHY: a hand-edited graph with a loop cannot be analysed; its mode shows as unknown.
            let mode = graph
                .analyse(library)
                .ok()
                .and_then(|analysis| analysis.neuronode_mode(node));
            let drawn_by = node_panel::feeding(graph, node, library);
            node_panel::neuronode(ui, &mut neuronode, mode, drawn_by);
            (neuronode != *before).then_some(Item::NeuroNode(neuronode))
        }
    }
}

/// A node whose Synapse, Engram or NeuroNode was not loaded: there is nothing to edit.
fn missing_item(ui: &mut Ui, graph: &Graph, node: NodeId, library: &Library) -> Option<Item> {
    ui.weak(format!(
        "{} is not in the User Library.",
        graph.label(node, library)
    ));
    None
}

/// Puts an edited Synapse, Engram or NeuroNode into the library in place of its old copy.
fn insert_item(library: &mut Library, item: Item) {
    match item {
        Item::Synapse(synapse) => library.insert_synapse(synapse),
        Item::Engram(engram) => library.insert_engram(engram),
        Item::NeuroNode(neuronode) => library.insert_neuronode(neuronode),
        Item::Vizlet(vizlet) => library.insert_vizlet(vizlet),
    }
}

/// What one frame's edits did.
#[derive(Default)]
struct Edits {
    graph_changed: bool,
    /// New Synapses, Engrams and NeuroNodes, already in the library, to be saved.
    items: Vec<Item>,
    refused: Option<String>,
    /// Names typed in place, to be given to what they name.
    renamed: Vec<(NameOf, String)>,
}

impl Edits {
    fn merge(&mut self, other: Edits) {
        self.graph_changed |= other.graph_changed;
        self.items.extend(other.items);
        self.renamed.extend(other.renamed);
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
fn toolbar(ui: &mut Ui, refused: &mut Option<String>, enabled: bool) -> Option<NewNode> {
    let mut add = None;
    ui.horizontal(|ui| {
        ui.add_enabled_ui(enabled, |ui| {
            ui.weak("Add to the graph in focus:");
        });
        for (new, label) in [
            (NewNode::Synapse, "+ Synapse"),
            (NewNode::Engram, "+ Engram"),
            (NewNode::NeuroNode, "+ NeuroNode"),
        ] {
            if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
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

/// A new Vizlet with an empty graph and the default window, named "New Vizlet 1", or the lowest
/// number no Vizlet in the library has (`docs/ui-layout.md`, Document Tabs and the Graph).
fn new_vizlet(library: &Library) -> Vizlet {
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
    Vizlet::new(&new_vizlet_name(library), "", window)
}

fn new_vizlet_name(library: &Library) -> String {
    (1..)
        .map(|n| format!("New Vizlet {n}"))
        .find(|name| library.vizlets().all(|vizlet| vizlet.name != *name))
        .expect("an unbounded range always yields an unused name")
}

/// Makes a new Synapse, Engram or NeuroNode as the mockup's toolbar does, puts it in the library
/// and adds it to the graph at `at`. Returns the edits and the node, if it was added.
fn add_node(
    graph: &mut Graph,
    new: NewNode,
    at: GraphPosition,
    library: &mut Library,
) -> (Edits, Option<NodeId>) {
    let (kind, item) = match new {
        NewNode::Synapse => {
            let synapse = Synapse::new("New Synapse");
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
    let added = graph.add_node(kind, at, library);
    let node = added.as_ref().ok().copied();
    let mut edits = Edits::from_result(added.map(|_| ()));
    edits.items.push(item);
    (edits, node)
}

/// Gives what a piece's name is the name of (D43) the name `typed`. Returns the item changed, to
/// be saved, already in the library; a Signal's name goes into `names`, which saves it in its
/// device's `.svdevice` file (D45). A blank name takes a Signal's name away, so it is called
/// `Axis1` again, and renames nothing else.
fn rename(
    of: &NameOf,
    typed: &str,
    graph: &Graph,
    library: &mut Library,
    (signals, names): (&SignalTable, &mut DeviceNames),
) -> Option<Item> {
    let name = typed.trim();
    let item = match of {
        NameOf::Signal(signal) => {
            tracing::info!(to = %name, "Signal renamed on its piece");
            let (device, kind, number) = (&signal.device, signal.kind, signal.number);
            names.set_signal_name(device, kind, number, signals, name.to_owned());
            return None;
        }
        NameOf::Item(node) => {
            if name.is_empty() {
                return None;
            }
            let renamed = |old: &mut String| (old != name).then(|| name.clone_into(old));
            match &graph.node(*node)?.kind {
                NodeKind::Signal(_) => return None,
                NodeKind::Synapse(id) => {
                    let mut synapse = library.synapse(*id)?.clone();
                    renamed(&mut synapse.name)?;
                    Item::Synapse(synapse)
                }
                NodeKind::Engram(id) => {
                    let mut engram = library.engram(*id)?.clone();
                    renamed(&mut engram.name)?;
                    Item::Engram(engram)
                }
                NodeKind::NeuroNode(id) => {
                    let mut neuronode = library.neuronode(*id)?.clone();
                    renamed(&mut neuronode.name)?;
                    Item::NeuroNode(neuronode)
                }
            }
        }
        NameOf::Input(node, pin) => {
            let before = synapse_at(graph, library, *node)?;
            let mut synapse = before.clone();
            node_panel::rename_input(&mut synapse, *pin, typed);
            if synapse == *before {
                return None;
            }
            Item::Synapse(synapse)
        }
        NameOf::Output(node, pin) => {
            // WHY: an output's name is the name the next Synapse's input reads, so it is a
            // StarCalc name, as in the Selected Node panel (Alan's 13b answer 3A).
            let name = formula_name(typed);
            let mut synapse = synapse_at(graph, library, *node)?.clone();
            let output = synapse.output_mut(*pin)?;
            if name.is_empty() || output.name == name {
                return None;
            }
            output.name = name;
            Item::Synapse(synapse)
        }
    };
    tracing::info!(to = %name, "renamed on its piece");
    insert_item(library, item.clone());
    Some(item)
}

/// The Synapse of the node `node`.
fn synapse_at<'a>(graph: &Graph, library: &'a Library, node: NodeId) -> Option<&'a Synapse> {
    match graph.node(node)?.kind {
        NodeKind::Synapse(id) => library.synapse(id),
        _ => None,
    }
}

fn new_engram() -> Engram {
    let orange = Rgba::opaque(0xFF, 0x71, 0x00);
    let mut look = Look::solid(orange);
    look.glow = 0.5;
    let circle = Preset::named("Circle").expect("the shape picker has a Circle");
    Engram::new("New Circle", circle, look)
}

/// Gives the Synapse at `node` a new pin for the piece from `from`, named `name` if it is a value
/// input, and plugs the piece in (D43). A refused piece leaves the Synapse as it was.
fn add_pin(
    graph: &mut Graph,
    library: &mut Library,
    from: Endpoint,
    (node, socket): (NodeId, Socket),
    name: &str,
) -> Edits {
    let Some(NodeKind::Synapse(item)) = graph.node(node).map(|node| node.kind.clone()) else {
        return Edits::refused("only a Synapse has sockets".to_owned());
    };
    let Some(before) = library.synapse(item).cloned() else {
        return Edits::refused(GraphError::MissingItem(graph.label(node, library)).to_string());
    };
    let carries = match graph.output_type(from, library) {
        Ok(carries) => carries,
        Err(error) => return Edits::refused(error.to_string()),
    };
    let mut synapse = before.clone();
    let pin = match (socket, carries) {
        (Socket::Value, PinType::Value(value_type)) => {
            synapse.add_input(&suggest_name(name, &before), value_type)
        }
        (Socket::Object, PinType::Object) => synapse.add_object(),
        (Socket::Value, PinType::Object) => {
            return Edits::refused(
                "this socket takes a Signal or a value; an Engram or a drawing goes below it"
                    .to_owned(),
            );
        }
        (Socket::Object, PinType::Value(_)) => {
            return Edits::refused(
                "this socket takes an Engram or a Synapse; a Signal or a value goes above it"
                    .to_owned(),
            );
        }
    };
    library.insert_synapse(synapse.clone());
    let to = Endpoint {
        node,
        port: Port::Pin(pin),
    };
    if let Err(error) = graph.connect(from, to, library) {
        library.insert_synapse(before);
        return Edits::refused(error.to_string());
    }
    Edits {
        graph_changed: true,
        items: vec![Item::Synapse(synapse)],
        ..Edits::default()
    }
}

/// Draws the nodes and turns wiring gestures into model edits.
struct Viewer<'a> {
    graph: &'a mut Graph,
    library: &'a mut Library,
    signal_labels: &'a dyn Fn(&Signal) -> SignalLabels,
    to_screen: TSTransform,
    edits: Edits,
    /// Where a plain click landed this frame, if there was one.
    click: Option<Pos2>,
    /// The topmost node under that click.
    clicked: Option<Source>,
    /// The node to outline as selected.
    selected: Option<Source>,
    /// The name being typed in place, if any.
    naming: &'a mut Option<Naming>,
    /// The Vizlet shown, which keeps the ids of its pieces apart from another graph's.
    vizlet: VizletId,
}

impl Viewer<'_> {
    /// The id of the piece or name field at `field`: the same every frame, and apart from
    /// another graph's.
    fn id(&self, what: &str, field: NameField) -> Id {
        Id::unique((what, self.vizlet, field))
    }

    /// Whether a name is being typed at `field`.
    fn naming_at(&self, field: NameField) -> bool {
        self.naming
            .as_ref()
            .is_some_and(|naming| naming.field == field)
    }

    /// Opens `field` for typing the name of `of`, starting from its name now. A name still being
    /// typed elsewhere is kept first.
    fn start_naming(&mut self, field: NameField, of: NameOf) {
        if let Some(naming) = self.naming.take() {
            self.keep(naming);
        }
        let name = self.current_name(&of);
        *self.naming = Some(Naming {
            field,
            of,
            text: name.clone(),
            before: name,
            focused: false,
        });
    }

    /// The name `of` has now, which typing starts from.
    fn current_name(&self, of: &NameOf) -> String {
        match of {
            NameOf::Signal(signal) => (self.signal_labels)(signal).name,
            NameOf::Item(node) => self.graph.label(*node, self.library),
            NameOf::Input(node, pin) => synapse_at(self.graph, self.library, *node)
                .and_then(|synapse| synapse.inputs().iter().find(|input| input.id() == *pin))
                .map(|input| input.name.clone())
                .unwrap_or_default(),
            NameOf::Output(node, pin) => synapse_at(self.graph, self.library, *node)
                .and_then(|synapse| synapse.outputs().iter().find(|output| output.id() == *pin))
                .map(|output| output.name.clone())
                .unwrap_or_default(),
        }
    }

    /// Follows the name field at `field`, drawn as `output`: the first time it takes the focus
    /// with its text selected; Enter or a click elsewhere keeps the name, Escape drops it.
    fn typed(&mut self, ui: &Ui, field: NameField, output: TextEditOutput) {
        let Some(naming) = self.naming.as_mut().filter(|naming| naming.field == field) else {
            return;
        };
        if !naming.focused {
            output.response.request_focus();
            let mut state = output.state;
            let end = CCursor::new(naming.text.chars().count());
            state
                .cursor
                .set_char_range(Some(CCursorRange::two(CCursor::new(0), end)));
            state.store(ui.ctx(), output.response.id);
            naming.focused = true;
            return;
        }
        if !output.response.lost_focus() {
            return;
        }
        let escaped = ui.input(|input| input.key_pressed(Key::Escape));
        if let Some(naming) = self.naming.take()
            && !escaped
        {
            self.keep(naming);
        }
    }

    /// Hands a typed name on to be given to what it names, unless it is unchanged.
    fn keep(&mut self, naming: Naming) {
        if naming.focused && naming.text != naming.before {
            self.edits.renamed.push((naming.of, naming.text));
        }
    }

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

    /// Plugs `piece`, called `label`, into the slot or socket `to`.
    fn drop_piece(
        &mut self,
        snarl: &Snarl<GraphNode>,
        piece: Piece,
        label: &str,
        to: InPinId,
    ) -> Edits {
        match graph_view::drop_edit(snarl, piece, to) {
            DropEdit::Plug { from, to } => {
                Edits::from_result(self.graph.plug(from, to, self.library).map(|_| ()))
            }
            DropEdit::AddPin { from, node, socket } => {
                add_pin(self.graph, self.library, from, (node, socket), label)
            }
            DropEdit::PlaceLayer { node, at } => {
                Edits::from_result(graph_view::place_layer(self.graph, node, at, self.library))
            }
            DropEdit::Refuse(reason) => Edits::refused(reason.to_owned()),
        }
    }

    /// Plugs a Signal dragged from the Signals panel into `to`: its node goes left of the node it
    /// feeds, and goes again if the drop is refused.
    fn drop_signal(
        &mut self,
        snarl: &Snarl<GraphNode>,
        signal: &DraggedSignal,
        to: InPinId,
    ) -> Edits {
        let signal = signal.signal();
        let label = (self.signal_labels)(&signal).piece;
        let target = snarl
            .get_node_info(to.node)
            .expect("the pin dropped on is on a shown node")
            .pos;
        let at = GraphPosition {
            x: target.x - 220.0,
            y: target.y,
        };
        let node = match self
            .graph
            .add_node(NodeKind::Signal(signal), at, self.library)
        {
            Ok(node) => node,
            Err(error) => return Edits::refused(error.to_string()),
        };
        let from = Endpoint {
            node,
            port: Port::Fixed,
        };
        let edits = self.drop_piece(snarl, Piece::Output(from), &label, to);
        if edits.refused.is_some() {
            self.graph
                .remove_node(node)
                .expect("the Signal node was just added");
        }
        edits
    }

    /// Plugs in whatever was dragged and let go over `body`, the slot or socket of `to`.
    fn take_drop(&mut self, body: &Response, snarl: &Snarl<GraphNode>, to: InPinId) {
        let edits = if let Some(dragged) = body.dnd_release_payload::<DraggedPiece>() {
            self.drop_piece(snarl, dragged.piece, &dragged.label, to)
        } else if let Some(signal) = body.dnd_release_payload::<DraggedSignal>() {
            self.drop_signal(snarl, &signal, to)
        } else {
            return;
        };
        self.edits.merge(edits);
    }

    /// Pulls the piece plugged into `pin` off and hands it to the pointer: the slot stays, empty.
    fn pull_off(&mut self, context: &egui::Context, snarl: &Snarl<GraphNode>, pin: &InPin) {
        let Some(&from) = pin.remotes.first() else {
            return;
        };
        let Some(piece) = graph_view::piece(snarl, from) else {
            return;
        };
        let output = &snarl[from.node].outputs[from.output];
        egui::DragAndDrop::set_payload(
            context,
            DraggedPiece {
                piece,
                label: output.label.clone(),
                nib: output.nib,
            },
        );
        self.unwire(snarl, pin.id);
    }

    /// Removes a Synapse's slot, with whatever is plugged into it.
    fn remove_slot(&mut self, node: NodeId, pin: PinId) {
        let Some(NodeKind::Synapse(item)) = self.graph.node(node).map(|node| node.kind.clone())
        else {
            return;
        };
        let Some(before) = self.library.synapse(item).cloned() else {
            return;
        };
        let mut after = before.clone();
        after.remove_pin(pin);
        for port in node_panel::removed_ports(&before, &after) {
            self.graph.remove_pin_wires(item, port);
        }
        self.library.insert_synapse(after.clone());
        self.edits.merge(Edits {
            graph_changed: true,
            items: vec![Item::Synapse(after)],
            ..Edits::default()
        });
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
        let shown = &snarl[node];
        let (source, kind, badge) = (shown.source, shown.kind, shown.badge);
        let field = NameField::Title(source);
        if self.naming_at(field) {
            let id = self.id("name_field", field);
            let naming = self.naming.as_mut().expect("a name is being typed here");
            let output = egui::TextEdit::singleline(&mut naming.text)
                .id(id)
                .desired_width(TITLE_FIELD_WIDTH)
                .show(ui);
            self.typed(ui, field, output);
        } else {
            ui.label(RichText::new(&shown.title).strong().color(Color32::WHITE));
        }
        ui.add_space(KIND_GAP);
        ui.label(kind_tag(kind, ui));
        if let Some(badge) = badge {
            let (text, colour) = badge_look(badge);
            ui.label(RichText::new(text).small().strong().color(colour));
        }
    }

    fn inputs(&mut self, node: &GraphNode) -> usize {
        node.inputs.len()
    }

    /// A slot or socket: its name box, with the hole cut in, takes drops and, when a piece is
    /// plugged in, pulls it off when dragged; × on a Synapse's slot removes it.
    fn show_input(
        &mut self,
        pin: &InPin,
        ui: &mut Ui,
        snarl: &mut Snarl<GraphNode>,
    ) -> impl SnarlPin + 'static {
        let node = &snarl[pin.id.node];
        let graph_pin = node.inputs[pin.id.input].clone();
        let source = node.source;
        let state = if graph_pin.socket {
            PinState::Socket
        } else if pin.remotes.is_empty() {
            PinState::Empty
        } else {
            PinState::Plugged
        };
        let field = NameField::Slot(pin.id);
        if self.naming_at(field) {
            let id = self.id("name_field", field);
            let naming = self.naming.as_mut().expect("a name is being typed here");
            let (output, look) = pieces::show_field(ui, &mut naming.text, id, graph_pin.nib, state);
            self.typed(ui, field, output);
            return look;
        }
        let id = self.id("piece", field);
        let (body, look) = pieces::show(ui, id, &graph_pin.label, graph_pin.nib, state);
        self.take_drop(&body, snarl, pin.id);
        if state == PinState::Plugged && body.drag_started() {
            self.pull_off(ui.ctx(), snarl, pin);
        }
        if body.clicked()
            && let Some(of) = graph_pin.name_of.clone()
        {
            self.start_naming(field, of);
        }
        if let (Source::Node(node), PinRole::Port(Port::Pin(id))) = (source, graph_pin.role)
            && ui
                .small_button("×")
                .on_hover_text("Remove this slot")
                .clicked()
        {
            self.remove_slot(node, id);
        }
        look
    }

    fn outputs(&mut self, node: &GraphNode) -> usize {
        node.outputs.len()
    }

    /// A piece: its name box with the nib sticking out, which, dragged by the name, takes the piece
    /// to drop on a slot or socket.
    fn show_output(
        &mut self,
        pin: &OutPin,
        ui: &mut Ui,
        snarl: &mut Snarl<GraphNode>,
    ) -> impl SnarlPin + 'static {
        let graph_pin = &snarl[pin.id.node].outputs[pin.id.output];
        let field = NameField::Piece(pin.id);
        if self.naming_at(field) {
            let id = self.id("name_field", field);
            let naming = self.naming.as_mut().expect("a name is being typed here");
            let (output, look) =
                pieces::show_field(ui, &mut naming.text, id, graph_pin.nib, PinState::Piece);
            self.typed(ui, field, output);
            return look;
        }
        let id = self.id("piece", field);
        let (body, look) = pieces::show(ui, id, &graph_pin.label, graph_pin.nib, PinState::Piece);
        if body.clicked()
            && let Some(of) = graph_pin.name_of.clone()
        {
            self.start_naming(field, of);
            return look;
        }
        if body.drag_started()
            && let Some(piece) = graph_view::piece(snarl, pin.id)
        {
            egui::DragAndDrop::set_payload(
                ui.ctx(),
                DraggedPiece {
                    piece,
                    label: graph_pin.label.clone(),
                    nib: graph_pin.nib,
                },
            );
        }
        look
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

    /// A wire dragged from a nib and let go on a slot or socket plugs that piece in.
    fn connect(&mut self, from: &OutPin, to: &InPin, snarl: &mut Snarl<GraphNode>) {
        let Some(piece) = graph_view::piece(snarl, from.id) else {
            return;
        };
        let label = snarl[from.id.node].outputs[from.id.output].label.clone();
        let edits = self.drop_piece(snarl, piece, &label, to.id);
        self.edits.merge(edits);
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
        // WHY: a pin's name box is the piece, nib and hole included (D43), so nothing is set
        // aside beside it for a pin shape.
        pin_placement: Some(PinPlacement::Outside { margin: 0.0 }),
        pin_size: Some(NIB_SIZE),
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
        Tint::PlainSynapse => Color32::from_rgb(0x3A, 0x45, 0x52),
        Tint::SensorySynapse => Color32::from_rgb(0x1C, 0x5E, 0x6B),
        Tint::MotorSynapse => Color32::from_rgb(0x5A, 0x3F, 0x7A),
        Tint::Engram => Color32::from_rgb(0x6B, 0x5A, 0x12),
        Tint::NeuroNode => Color32::from_rgb(0x1F, 0x5A, 0x33),
        Tint::Vizlet => Color32::from_rgb(0x7A, 0x2E, 0x1A),
    }
}

/// How wide a new node's title field is while its name is typed.
const TITLE_FIELD_WIDTH: f32 = 160.0;
/// The space between a title and its kind tag, beyond the usual space between items (Mockup E:
/// 8 points in all).
const KIND_GAP: f32 = 2.0;

/// The kind tag after a node's title: small capitals, spaced out, in a light shade of the kind's
/// colour (Mockup E).
fn kind_tag(kind: Kind, ui: &Ui) -> LayoutJob {
    let colour = match kind {
        Kind::Signal => Color32::from_rgb(0xFF, 0xD9, 0xB0),
        Kind::Engram => Color32::from_rgb(0xF3, 0xE6, 0xA3),
        Kind::Synapse | Kind::MotorSynapse | Kind::SensorySynapse => {
            Color32::from_rgb(0x8F, 0xE3, 0xEF)
        }
        Kind::NeuroNode | Kind::Vizlet => Color32::from_rgb(0xD6, 0xDC, 0xE4),
    };
    let size = egui::TextStyle::Small.resolve(ui.style()).size;
    let format = TextFormat {
        font_id: egui::FontId::proportional(size),
        color: colour.gamma_multiply(0.85),
        extra_letter_spacing: size * 0.14,
        valign: egui::Align::Center,
        ..TextFormat::default()
    };
    LayoutJob::single_section(kind.tag().to_owned(), format)
}

fn badge_look(badge: Badge) -> (&'static str, Color32) {
    match badge {
        Badge::Live => ("LIVE", Color32::from_rgb(0x4F, 0xC5, 0x6B)),
        Badge::Static => ("STATIC", Color32::from_rgb(0x8F, 0xA0, 0xAD)),
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Modifiers, PointerButton, RawInput, pos2, vec2};

    use super::*;

    /// A document with a Synapse, an Engram, a NeuroNode and a second Synapse, drawn a few times
    /// in a 1200 × 800 window so egui-snarl has laid them out.
    struct Bench {
        context: egui::Context,
        document: Document,
        library: Library,
        time: f64,
    }

    impl Bench {
        fn new() -> Bench {
            let mut library = Library::default();
            let mut vizlet = new_vizlet(&library);
            let kinds = [
                NewNode::Synapse,
                NewNode::Engram,
                NewNode::NeuroNode,
                NewNode::Synapse,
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
                    area: Rect::NOTHING,
                    naming: None,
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
                edits = self
                    .document
                    .show(ui, &mut self.library, &axis_labels, true);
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

    impl Bench {
        /// Where the piece or slot at `field` was last drawn, on screen.
        fn piece_rect(&self, field: NameField) -> Rect {
            let id = Id::unique(("piece", self.document.vizlet.id(), field));
            let rect = self
                .context
                .read_response(id)
                .expect("the piece was drawn")
                .rect;
            // WHY: egui-snarl draws its nodes on a layer moved and zoomed to the graph's view.
            self.document.to_screen * rect
        }

        fn click_screen(&mut self, pos: Pos2) {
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

        fn type_text(&mut self, text: &str) -> Edits {
            self.frame(vec![Event::Text(text.to_owned())])
        }

        /// Adds a node as the toolbar does, its title open for typing, and draws it.
        fn add(&mut self, new: NewNode) -> NodeId {
            let at = GraphPosition { x: 0.0, y: 200.0 };
            let (_, node) = add_node(&mut self.document.vizlet.graph, new, at, &mut self.library);
            let node = node.expect("the node was added");
            self.document.name_new_node(node, &self.library);
            for _ in 0..2 {
                self.frame(Vec::new());
            }
            node
        }
    }

    fn axis_labels(_: &Signal) -> SignalLabels {
        SignalLabels {
            title: "Axis 1".to_owned(),
            piece: "Axis1".to_owned(),
            name: "Axis1".to_owned(),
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

    fn axis(number: u16) -> DraggedSignal {
        DraggedSignal {
            device: starvizion_model::DeviceIdentity::new(0x231d, 0x0200, None, "/dev/input/a"),
            kind: starvizion_model::SignalKind::Axis,
            number: std::num::NonZeroU16::new(number).unwrap(),
        }
    }

    /// A graph editor with the bench's Vizlet open and a Signal wired into an input given to its
    /// second Synapse, whose id and input come with it.
    fn editor_with_a_signal(bench: &mut Bench) -> (GraphEditor, SynapseId, Port) {
        let synapse = bench.document.vizlet.graph.nodes()[3].clone();
        let NodeKind::Synapse(item) = synapse.kind else {
            panic!("the fourth node is a Synapse");
        };
        let mut with_input = bench.library.synapse(item).unwrap().clone();
        let input = Port::Pin(with_input.add_input("Axis1", starvizion_model::ValueType::Number));
        bench.library.insert_synapse(with_input);
        let graph = &mut bench.document.vizlet.graph;
        let kind = NodeKind::Signal(axis(1).signal());
        let from = graph
            .add_node(kind, GraphPosition::default(), &bench.library)
            .unwrap();
        let pin = |node, port| starvizion_model::Endpoint { node, port };
        graph
            .connect(
                pin(from, Port::Fixed),
                pin(synapse.id, input),
                &bench.library,
            )
            .unwrap();
        let id = bench.document.vizlet.id();
        bench.library.insert_vizlet(bench.document.vizlet.clone());
        let mut editor = GraphEditor::default();
        editor.open(id, &bench.library);
        (editor, item, input)
    }

    #[test]
    fn a_removed_pin_takes_its_wires_with_it() {
        let mut bench = Bench::new();
        let (mut editor, synapse, input) = editor_with_a_signal(&mut bench);
        let document = &mut editor.documents[0];

        assert!(!document.remove_pin_wires(synapse, &[Port::Fixed]));
        assert!(document.remove_pin_wires(synapse, &[input]));

        assert!(document.vizlet.graph.wires().is_empty());
    }

    #[test]
    fn showing_the_panel_for_each_node_changes_nothing() {
        let mut bench = Bench::new();
        let (mut editor, _, _) = editor_with_a_signal(&mut bench);
        let mut names = DeviceNames::unsaved();
        let signals = SignalTable::default();
        let sources: Vec<Source> = editor.documents[0]
            .vizlet
            .graph
            .nodes()
            .iter()
            .map(|node| Source::Node(node.id))
            .chain([Source::Vizlet])
            .collect();
        let context = egui::Context::default();
        for source in sources {
            editor.documents[0].selected = Some(source);
            let mut edits = PanelEdits::default();
            let mut output = context.run_ui(RawInput::default(), |ui| {
                edits = editor.selected_node(ui, &mut bench.library, &signals, &mut names);
            });
            output.textures_delta.clear();
            assert!(edits.items.is_empty(), "{source:?}: {:?}", edits.items);
        }
    }

    #[test]
    fn new_vizlets_made_back_to_back_are_numbered_from_one() {
        let mut library = Library::default();
        let mut names = Vec::new();
        for _ in 0..3 {
            let vizlet = new_vizlet(&library);
            names.push(vizlet.name.clone());
            library.insert_vizlet(vizlet);
        }
        assert_eq!(names, ["New Vizlet 1", "New Vizlet 2", "New Vizlet 3"]);
    }

    #[test]
    fn a_new_vizlet_takes_the_lowest_number_a_rename_freed() {
        let mut library = Library::default();
        let mut editor = GraphEditor::default();
        for _ in 0..3 {
            let vizlet = new_vizlet(&library);
            library.insert_vizlet(vizlet.clone());
            editor.open(vizlet.id(), &library);
        }
        let first = editor.documents[0].vizlet.id();
        editor.rename(first, "Left Stick", &mut library);

        assert_eq!(new_vizlet(&library).name, "New Vizlet 1");
    }

    #[test]
    fn renaming_a_tab_renames_the_vizlet_in_the_library_and_hands_it_to_be_saved() {
        let mut library = Library::default();
        let vizlet = new_vizlet(&library);
        let id = vizlet.id();
        library.insert_vizlet(vizlet);
        let mut editor = GraphEditor::default();
        editor.open(id, &library);

        let saved = editor.rename(id, "  Left Stick ", &mut library);

        let Some(Item::Vizlet(saved)) = saved else {
            panic!("the renamed Vizlet is handed back to be saved");
        };
        assert_eq!(saved.name, "Left Stick");
        assert_eq!(library.vizlet(id).unwrap().name, "Left Stick");
        assert_eq!(editor.documents[0].vizlet.name, "Left Stick");
    }

    #[test]
    fn a_window_dragged_or_locked_reaches_the_open_documents_copy() {
        let mut library = Library::default();
        let mut vizlet = new_vizlet(&library);
        let id = vizlet.id();
        library.insert_vizlet(vizlet.clone());
        let mut editor = GraphEditor::default();
        editor.open(id, &library);

        vizlet.window.position = WindowPosition { x: 640.0, y: 80.0 };
        vizlet.window.locked = true;
        editor.vizlet_changed(&vizlet);

        assert_eq!(editor.documents[0].vizlet.window, vizlet.window);
    }

    /// Two Vizlets open, the second split off to the right of the first.
    fn side_by_side() -> (GraphEditor, Library, [VizletId; 2]) {
        let mut library = Library::default();
        let mut ids = Vec::new();
        for _ in 0..2 {
            let vizlet = new_vizlet(&library);
            ids.push(vizlet.id());
            library.insert_vizlet(vizlet);
        }
        let mut editor = GraphEditor::default();
        editor.open(ids[0], &library);
        editor.open(ids[1], &library);
        let path = editor
            .dock
            .find_tab(&ids[1])
            .expect("the second tab is open");
        editor.dock.remove_tab(path);
        editor
            .dock
            .main_surface_mut()
            .split_right(egui_dock::NodeIndex::root(), 0.5, vec![ids[1]]);
        (editor, library, [ids[0], ids[1]])
    }

    /// Draws the editor on a 1200 × 800 screen with `events`.
    fn draw(
        editor: &mut GraphEditor,
        library: &mut Library,
        context: &egui::Context,
        events: Vec<Event>,
    ) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
            events,
            ..RawInput::default()
        };
        let mut names = DeviceNames::unsaved();
        let signals = SignalTable::default();
        let mut output = context.run_ui(input, |ui| {
            editor.show(ui, library, &signals, &mut names);
        });
        output.textures_delta.clear();
    }

    fn click_at(
        editor: &mut GraphEditor,
        library: &mut Library,
        context: &egui::Context,
        pos: Pos2,
    ) {
        draw(editor, library, context, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            let event = Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            draw(editor, library, context, vec![event]);
        }
    }

    fn area(editor: &GraphEditor, id: VizletId) -> Rect {
        editor.documents[editor.document_index(id).expect("the Vizlet is open")].area
    }

    #[test]
    fn two_vizlets_side_by_side_both_draw_their_graphs() {
        let (mut editor, mut library, [left, right]) = side_by_side();
        let context = egui::Context::default();
        for _ in 0..3 {
            draw(&mut editor, &mut library, &context, Vec::new());
        }

        let (left, right) = (area(&editor, left), area(&editor, right));
        assert!(
            left.width() > 300.0 && right.width() > 300.0,
            "{left:?} {right:?}"
        );
        assert!(
            left.max.x <= right.min.x,
            "the graphs sit side by side: {left:?} {right:?}"
        );
    }

    #[test]
    fn a_click_on_a_graph_puts_it_in_focus() {
        let (mut editor, mut library, [left, right]) = side_by_side();
        let context = egui::Context::default();
        for _ in 0..3 {
            draw(&mut editor, &mut library, &context, Vec::new());
        }

        let at = area(&editor, right).center();
        click_at(&mut editor, &mut library, &context, at);
        assert_eq!(editor.focused(), Some(right));

        let at = area(&editor, left).center();
        click_at(&mut editor, &mut library, &context, at);
        assert_eq!(editor.focused(), Some(left));
    }

    #[test]
    fn a_closed_tab_takes_its_document_and_leaves_the_other() {
        let (mut editor, mut library, [left, right]) = side_by_side();
        let context = egui::Context::default();
        draw(&mut editor, &mut library, &context, Vec::new());

        let path = editor.dock.find_tab(&right).expect("the tab is open");
        editor.dock.remove_tab(path);
        draw(&mut editor, &mut library, &context, Vec::new());

        assert_eq!(editor.open_vizlets().collect::<Vec<_>>(), [left]);
        assert_eq!(editor.focused(), Some(left));
    }

    #[test]
    fn the_saved_layout_opens_again_without_the_vizlets_that_are_gone() {
        let (mut editor, mut library, [left, _]) = side_by_side();
        draw(
            &mut editor,
            &mut library,
            &egui::Context::default(),
            Vec::new(),
        );
        let saved = serde_json::to_string(editor.layout()).expect("the layout saves");
        let layout = serde_json::from_str(&saved).expect("and loads");
        let mut without_right = Library::default();
        without_right.insert_vizlet(library.vizlet(left).expect("in the library").clone());

        let editor = GraphEditor::restore(Some(layout), &without_right);

        assert_eq!(editor.open_vizlets().collect::<Vec<_>>(), [left]);
        let tabs: Vec<VizletId> = editor.dock.iter_all_tabs().map(|(_, id)| *id).collect();
        assert_eq!(tabs, [left]);
    }

    #[test]
    fn a_blank_or_unchanged_name_renames_nothing() {
        let mut library = Library::default();
        let vizlet = new_vizlet(&library);
        let id = vizlet.id();
        library.insert_vizlet(vizlet);
        let mut editor = GraphEditor::default();
        editor.open(id, &library);

        assert!(editor.rename(id, "   ", &mut library).is_none());
        assert!(editor.rename(id, "New Vizlet 1", &mut library).is_none());
        assert_eq!(library.vizlet(id).unwrap().name, "New Vizlet 1");
    }

    #[test]
    fn plus_synapse_adds_an_empty_plain_synapse() {
        let mut library = Library::default();
        let mut graph = Graph::default();
        add_node(
            &mut graph,
            NewNode::Synapse,
            GraphPosition::default(),
            &mut library,
        );
        let NodeKind::Synapse(item) = graph.nodes()[0].kind else {
            panic!("+ Synapse adds a Synapse");
        };
        let synapse = library.synapse(item).unwrap();
        assert!(synapse.inputs().is_empty() && synapse.objects().is_empty());
        assert!(synapse.outputs().is_empty() && synapse.slots == Default::default());
        let analysis = graph.analyse(&library).unwrap();
        assert_eq!(
            analysis.synapse_kind(graph.nodes()[0].id),
            Some(starvizion_model::SynapseKind::Plain)
        );
    }

    /// The bench's nodes: the first Synapse, the Engram, the NeuroNode, the second Synapse.
    fn bench_nodes(bench: &Bench) -> [NodeId; 4] {
        let nodes = bench.document.vizlet.graph.nodes();
        [0, 1, 2, 3].map(|index| nodes[index].id)
    }

    /// The pin `input` of the shown node for `source`.
    fn in_pin(bench: &Bench, source: Source, input: usize) -> InPinId {
        let (node, _) = bench
            .document
            .snarl
            .node_ids()
            .find(|(_, node)| node.source == source)
            .expect("the node is shown");
        InPinId { node, input }
    }

    fn out_pin(bench: &Bench, source: Source, output: usize) -> egui_snarl::OutPinId {
        let (node, _) = bench
            .document
            .snarl
            .node_ids()
            .find(|(_, node)| node.source == source)
            .expect("the node is shown");
        egui_snarl::OutPinId { node, output }
    }

    /// Runs `act` on a viewer of the bench's graph as the last frame drew it, then draws a frame
    /// so the graph shows the result.
    fn with_viewer(bench: &mut Bench, act: impl FnOnce(&mut Viewer, &Snarl<GraphNode>)) -> Edits {
        let snarl = bench.document.snarl.clone();
        let vizlet_id = bench.document.vizlet.id();
        let mut viewer = Viewer {
            graph: &mut bench.document.vizlet.graph,
            library: &mut bench.library,
            signal_labels: &axis_labels,
            to_screen: TSTransform::IDENTITY,
            edits: Edits::default(),
            click: None,
            clicked: None,
            selected: None,
            naming: &mut bench.document.naming,
            vizlet: vizlet_id,
        };
        act(&mut viewer, &snarl);
        let edits = viewer.edits;
        bench.frame(Vec::new());
        edits
    }

    fn synapse(bench: &Bench, node: NodeId) -> &Synapse {
        let NodeKind::Synapse(item) = bench.document.vizlet.graph.node(node).unwrap().kind else {
            panic!("not a Synapse");
        };
        bench.library.synapse(item).unwrap()
    }

    fn kind(bench: &Bench, node: NodeId) -> starvizion_model::SynapseKind {
        let analysis = bench.document.vizlet.graph.analyse(&bench.library).unwrap();
        analysis.synapse_kind(node).unwrap()
    }

    /// A Synapse's sockets come after its pins: the value socket, then the Engram one.
    fn sockets(bench: &Bench, node: NodeId) -> (InPinId, InPinId) {
        let synapse = synapse(bench, node);
        let pins = synapse.inputs().len() + synapse.objects().len();
        let source = Source::Node(node);
        (in_pin(bench, source, pins), in_pin(bench, source, pins + 1))
    }

    #[test]
    fn the_two_axis_dot_is_built_by_dropping_pieces_only() {
        use starvizion_model::SynapseKind;
        let mut bench = Bench::new();
        let [xy, engram, neuronode, _] = bench_nodes(&bench);
        assert_eq!(kind(&bench, xy), SynapseKind::Plain);

        let (_, object_socket) = sockets(&bench, xy);
        let circle = out_pin(&bench, Source::Node(engram), 0);
        let edits = with_viewer(&mut bench, |viewer, snarl| {
            let piece = graph_view::piece(snarl, circle).unwrap();
            viewer.edits = viewer.drop_piece(snarl, piece, "New Circle", object_socket);
        });
        assert_eq!(
            edits.items.len(),
            1,
            "the Synapse is handed back to be saved"
        );
        assert_eq!(synapse(&bench, xy).objects().len(), 1);
        assert_eq!(kind(&bench, xy), SynapseKind::Motor);

        for number in [1, 2] {
            let (value_socket, _) = sockets(&bench, xy);
            let edits = with_viewer(&mut bench, |viewer, snarl| {
                viewer.edits = viewer.drop_signal(snarl, &axis(number), value_socket);
            });
            assert!(edits.refused.is_none(), "{:?}", edits.refused);
        }
        let names: Vec<&str> = synapse(&bench, xy)
            .inputs()
            .iter()
            .map(|input| input.name.as_str())
            .collect();
        assert_eq!(names, ["Axis1", "Axis1_2"], "a name already taken gets _2");
        assert_eq!(kind(&bench, xy), SynapseKind::Sensory);

        let drawing = out_pin(&bench, Source::Node(xy), 0);
        let draw_slot = in_pin(&bench, Source::Node(neuronode), 0);
        let layer = out_pin(&bench, Source::Node(neuronode), 0);
        let layer_socket = in_pin(&bench, Source::Vizlet, 0);
        with_viewer(&mut bench, |viewer, snarl| {
            let piece = graph_view::piece(snarl, drawing).unwrap();
            viewer.edits = viewer.drop_piece(snarl, piece, "New Synapse", draw_slot);
        });
        with_viewer(&mut bench, |viewer, snarl| {
            let piece = graph_view::piece(snarl, layer).unwrap();
            viewer.edits = viewer.drop_piece(snarl, piece, "New NeuroNode", layer_socket);
        });

        let graph = &bench.document.vizlet.graph;
        assert_eq!(graph.layers(), [neuronode]);
        assert_eq!(
            graph.wires().len(),
            4,
            "the Engram, two axes and the drawing"
        );
        let analysis = graph.analyse(&bench.library).unwrap();
        assert_eq!(
            analysis.neuronode_mode(neuronode),
            Some(starvizion_model::NeuroNodeMode::Live)
        );
    }

    #[test]
    fn a_synapses_value_dropped_on_another_makes_a_named_input() {
        let mut bench = Bench::new();
        let [first, _, _, second] = bench_nodes(&bench);
        let mut source = synapse(&bench, first).clone();
        source.add_output("Throttle", starvizion_model::ValueType::Number, "0.5");
        bench.library.insert_synapse(source);
        bench.frame(Vec::new());
        let (value_socket, _) = sockets(&bench, second);
        let throttle = out_pin(&bench, Source::Node(first), 0);

        with_viewer(&mut bench, |viewer, snarl| {
            let piece = graph_view::piece(snarl, throttle).unwrap();
            viewer.edits = viewer.drop_piece(snarl, piece, "Throttle", value_socket);
        });

        assert_eq!(synapse(&bench, second).inputs()[0].name, "Throttle");
        assert_eq!(bench.document.vizlet.graph.wires().len(), 1);
    }

    #[test]
    fn a_piece_on_the_wrong_socket_or_a_signal_on_a_neuronode_is_refused() {
        let mut bench = Bench::new();
        let [xy, engram, neuronode, _] = bench_nodes(&bench);
        let (value_socket, object_socket) = sockets(&bench, xy);
        let circle = out_pin(&bench, Source::Node(engram), 0);
        let draw_slot = in_pin(&bench, Source::Node(neuronode), 0);
        let layer = out_pin(&bench, Source::Node(neuronode), 0);
        let nodes_before = bench.document.vizlet.graph.nodes().len();

        let refusals = [
            with_viewer(&mut bench, |viewer, snarl| {
                let piece = graph_view::piece(snarl, circle).unwrap();
                viewer.edits = viewer.drop_piece(snarl, piece, "New Circle", value_socket);
            }),
            with_viewer(&mut bench, |viewer, snarl| {
                viewer.edits = viewer.drop_signal(snarl, &axis(1), object_socket);
            }),
            with_viewer(&mut bench, |viewer, snarl| {
                viewer.edits = viewer.drop_signal(snarl, &axis(1), draw_slot);
            }),
            with_viewer(&mut bench, |viewer, snarl| {
                let piece = graph_view::piece(snarl, layer).unwrap();
                viewer.edits = viewer.drop_piece(snarl, piece, "New NeuroNode", value_socket);
            }),
        ];

        for edits in refusals {
            assert!(edits.refused.is_some() && edits.items.is_empty());
        }
        let synapse = synapse(&bench, xy);
        assert!(synapse.inputs().is_empty() && synapse.objects().is_empty());
        assert!(bench.document.vizlet.graph.wires().is_empty());
        assert_eq!(
            bench.document.vizlet.graph.nodes().len(),
            nodes_before,
            "a refused Signal's node goes again"
        );
    }

    #[test]
    fn a_piece_dropped_on_a_filled_slot_replaces_it_and_pulled_off_leaves_it_empty() {
        let mut bench = Bench::new();
        let [xy, _, _, _] = bench_nodes(&bench);
        for number in [1, 2] {
            let (value_socket, _) = sockets(&bench, xy);
            with_viewer(&mut bench, |viewer, snarl| {
                viewer.edits = viewer.drop_signal(snarl, &axis(number), value_socket);
            });
        }
        let first_slot = in_pin(&bench, Source::Node(xy), 0);
        with_viewer(&mut bench, |viewer, snarl| {
            viewer.edits = viewer.drop_signal(snarl, &axis(3), first_slot);
        });
        assert_eq!(synapse(&bench, xy).inputs().len(), 2, "no pin added");
        assert_eq!(bench.document.vizlet.graph.wires().len(), 2);

        let context = bench.context.clone();
        with_viewer(&mut bench, |viewer, snarl| {
            viewer.pull_off(&context, snarl, &snarl.in_pin(first_slot));
        });
        let dragged = egui::DragAndDrop::payload::<DraggedPiece>(&context).unwrap();
        assert_eq!(dragged.label, "Axis1");
        assert_eq!(synapse(&bench, xy).inputs().len(), 2, "the slot stays");
        assert_eq!(bench.document.vizlet.graph.wires().len(), 1);
    }

    #[test]
    fn x_removes_a_slot_with_what_is_plugged_in() {
        let mut bench = Bench::new();
        let [xy, engram, neuronode, _] = bench_nodes(&bench);
        let (_, object_socket) = sockets(&bench, xy);
        let circle = out_pin(&bench, Source::Node(engram), 0);
        with_viewer(&mut bench, |viewer, snarl| {
            let piece = graph_view::piece(snarl, circle).unwrap();
            viewer.edits = viewer.drop_piece(snarl, piece, "New Circle", object_socket);
        });
        let drawing = out_pin(&bench, Source::Node(xy), 0);
        let draw_slot = in_pin(&bench, Source::Node(neuronode), 0);
        with_viewer(&mut bench, |viewer, snarl| {
            let piece = graph_view::piece(snarl, drawing).unwrap();
            viewer.edits = viewer.drop_piece(snarl, piece, "New Synapse", draw_slot);
        });
        let object = synapse(&bench, xy).objects()[0];

        let edits = with_viewer(&mut bench, |viewer, _| viewer.remove_slot(xy, object));

        assert!(matches!(edits.items[..], [Item::Synapse(_)]));
        assert!(synapse(&bench, xy).objects().is_empty());
        assert!(
            bench.document.vizlet.graph.wires().is_empty(),
            "the Engram's wire and the drawing's both go"
        );
    }

    #[test]
    fn a_new_nodes_title_opens_with_its_name_selected_and_enter_keeps_what_was_typed() {
        let mut bench = Bench::new();
        let node = bench.add(NewNode::Synapse);
        let naming = bench.document.naming.as_ref().expect("the title is open");
        assert_eq!(naming.field, NameField::Title(Source::Node(node)));
        assert_eq!(naming.text, "New Synapse");

        bench.type_text("Pitch Gauge");
        let edits = bench.press(Key::Enter);

        assert_eq!(
            edits.renamed,
            [(NameOf::Item(node), "Pitch Gauge".to_owned())],
            "the typed text replaced the selected name"
        );
        assert!(bench.document.naming.is_none());
    }

    #[test]
    fn escape_keeps_a_new_nodes_default_name() {
        let mut bench = Bench::new();
        bench.add(NewNode::Engram);

        bench.type_text("Throttle Bar");
        let edits = bench.press(Key::Escape);

        assert!(edits.renamed.is_empty());
        assert!(bench.document.naming.is_none());
    }

    #[test]
    fn a_click_on_a_pieces_name_opens_it_for_typing() {
        let mut bench = Bench::new();
        let [_, engram, _, _] = bench_nodes(&bench);
        let field = NameField::Piece(out_pin(&bench, Source::Node(engram), 0));
        let at = bench.piece_rect(field).center();

        bench.click_screen(at);

        let naming = bench.document.naming.as_ref().expect("the piece is open");
        assert_eq!(
            (naming.field, &naming.of, naming.text.as_str()),
            (field, &NameOf::Item(engram), "New Circle")
        );
        bench.frame(Vec::new());
        bench.type_text("Dot");
        let edits = bench.press(Key::Enter);
        assert_eq!(edits.renamed, [(NameOf::Item(engram), "Dot".to_owned())]);
    }

    #[test]
    fn a_click_on_a_filled_slot_names_the_piece_plugged_in_and_a_drag_pulls_it_off() {
        let mut bench = Bench::new();
        let [xy, _, _, _] = bench_nodes(&bench);
        let (value_socket, _) = sockets(&bench, xy);
        with_viewer(&mut bench, |viewer, snarl| {
            viewer.edits = viewer.drop_signal(snarl, &axis(1), value_socket);
        });
        bench.frame(Vec::new());
        let field = NameField::Slot(in_pin(&bench, Source::Node(xy), 0));
        let at = bench.piece_rect(field).center();

        bench.click_screen(at);
        let naming = bench.document.naming.take().expect("the slot is open");
        assert!(matches!(naming.of, NameOf::Signal(_)), "{:?}", naming.of);
        assert_eq!(naming.text, "Axis1");
        for _ in 0..2 {
            bench.frame(Vec::new());
        }

        bench.frame(vec![Event::PointerMoved(at)]);
        bench.frame(vec![Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }]);
        for step in 1..=4 {
            let to = at + vec2(0.0, 15.0 * step as f32);
            bench.frame(vec![Event::PointerMoved(to)]);
        }

        assert!(egui::DragAndDrop::has_payload_of_type::<DraggedPiece>(
            &bench.context
        ));
        assert!(bench.document.naming.is_none(), "a drag renames nothing");
        assert!(
            bench.document.vizlet.graph.wires().is_empty(),
            "the Signal was pulled off"
        );
    }

    /// The bench's graph with an axis wired into the first Synapse's `Axis1`, and an output
    /// `Speed` on it.
    fn renaming_bench() -> (Bench, NodeId, PinId, PinId) {
        let mut bench = Bench::new();
        let [xy, _, _, _] = bench_nodes(&bench);
        let mut synapse = synapse(&bench, xy).clone();
        let input = synapse.add_input("Trim", starvizion_model::ValueType::Number);
        synapse.slots.x = Some("Trim * 2".to_owned());
        let output = synapse.add_output("Speed", starvizion_model::ValueType::Number, "1");
        bench.library.insert_synapse(synapse);
        (bench, xy, input, output)
    }

    fn rename_in(
        bench: &mut Bench,
        of: &NameOf,
        typed: &str,
        names: &mut DeviceNames,
    ) -> Option<Item> {
        let signals = SignalTable::default();
        let graph = &bench.document.vizlet.graph;
        rename(of, typed, graph, &mut bench.library, (&signals, names))
    }

    #[test]
    fn renaming_on_the_piece_renames_the_item_output_or_input_it_names() {
        let (mut bench, xy, input, output) = renaming_bench();
        let [_, engram, neuronode, _] = bench_nodes(&bench);
        let mut names = DeviceNames::unsaved();

        for (node, name) in [(xy, "Pitch Gauge"), (engram, "Dot"), (neuronode, "Stick")] {
            let saved = rename_in(
                &mut bench,
                &NameOf::Item(node),
                &format!(" {name} "),
                &mut names,
            );
            assert!(saved.is_some(), "{name} is handed back to be saved");
            assert_eq!(
                bench.document.vizlet.graph.label(node, &bench.library),
                name
            );
        }
        rename_in(
            &mut bench,
            &NameOf::Output(xy, output),
            "top speed",
            &mut names,
        );
        rename_in(
            &mut bench,
            &NameOf::Input(xy, input),
            "Fine Trim",
            &mut names,
        );

        let synapse = synapse(&bench, xy);
        assert_eq!(synapse.outputs()[0].name, "TopSpeed", "a StarCalc name");
        assert_eq!(synapse.inputs()[0].name, "FineTrim");
        assert_eq!(
            synapse.slots.x.as_deref(),
            Some("FineTrim * 2"),
            "formulas follow"
        );
    }

    #[test]
    fn a_blank_or_unchanged_name_on_a_piece_renames_nothing() {
        let (mut bench, xy, _, output) = renaming_bench();
        let mut names = DeviceNames::unsaved();

        for (of, typed) in [
            (NameOf::Item(xy), "   "),
            (NameOf::Item(xy), "New Synapse"),
            (NameOf::Output(xy, output), "Speed"),
            (NameOf::Output(xy, output), "!!"),
        ] {
            assert!(
                rename_in(&mut bench, &of, typed, &mut names).is_none(),
                "{typed:?}"
            );
        }
        assert_eq!(synapse(&bench, xy).name, "New Synapse");
    }

    #[test]
    fn renaming_a_signals_piece_names_the_signal_on_its_device() {
        let mut bench = Bench::new();
        let mut names = DeviceNames::unsaved();
        let signals = SignalTable::default();
        let signal = axis(1).signal();

        let saved = rename_in(
            &mut bench,
            &NameOf::Signal(signal.clone()),
            "Roll (L)",
            &mut names,
        );

        assert!(
            saved.is_none(),
            "no Vizlet file changes for a Signal's name"
        );
        let name = names.signal_name(&signal.device, signal.kind, signal.number, &signals);
        assert_eq!(name, Some("Roll (L)"));
        rename_in(&mut bench, &NameOf::Signal(signal.clone()), " ", &mut names);
        let name = names.signal_name(&signal.device, signal.kind, signal.number, &signals);
        assert_eq!(
            name, None,
            "a blank name gives the Signal its own name back"
        );
    }
}
