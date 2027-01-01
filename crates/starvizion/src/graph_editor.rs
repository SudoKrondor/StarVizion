//! The Editor's centre: one document tab per open Vizlet, the toolbar that adds nodes, and the
//! Vizlet's graph drawn with egui-snarl (`docs/ui-layout.md`, Document Tabs and the Graph; D21,
//! D24, D26). The tabs are an egui_dock area: dragged to an edge they split the area, dragged
//! out they float, so two Vizlets can be seen at once (D46). The one last clicked is in focus:
//! the toolbar and the right panel work on it.
//!
//! Every connection is a jigsaw piece (D43, `pieces.rs`). A piece is plugged in by dragging a wire
//! from its nib, by dragging its name, or by dragging a plugin's icon from Input sources onto a
//! Synapse's plugin socket: onto a slot, where it replaces what is there, or onto a socket, which
//! adds a pin for it. Dragging a
//! plugged piece's name pulls it off and leaves the slot empty; × removes the slot. The drawings plugged into the
//! Vizlet node are a list, whose lines are dragged into order (`list_drag.rs`, D74, D109).
//!
//! Every edit goes to the model first. A wire the model refuses is never drawn: its reason shows
//! above the graph and in the Output Log. Every changed item is handed back to be saved.

pub mod all_formulas;
mod arrange_box;
mod axis_box;
pub mod buttons_tab;
mod canvas_row;
mod collapse;
pub mod copies_box;
mod copy_paste;
mod cortex;
mod cortex_box;
mod device_match;
mod device_node;
mod duplicate;
pub mod engram_editor;
mod engram_node;
mod find;
mod glia_node;
pub mod graph_place;
mod holoframe_editor;
mod holoframe_pane;
mod kinesis_node;
mod list_drag;
mod loose_nodes;
mod node_resize;
pub mod place_buttons;
pub mod place_synapse;
pub mod plugin_node;
pub mod point_handles;
#[cfg(test)]
mod readable;
pub mod remove;
mod room;
mod row_groups;
mod second_one;
mod selection;
mod stack;
pub mod synapse_editor;
mod synapse_node;
pub mod synapse_preview;
pub mod synapse_text;
mod template_list;
mod try_it;
mod when_pressed_box;
pub mod window_controls;
mod wires;

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use eframe::egui::{
    self, Color32, Id, Key, Painter, Pos2, Rect, Response, RichText, Ui,
    emath::TSTransform,
    text::{CCursor, CCursorRange, LayoutJob, TextFormat},
    text_edit::TextEditOutput,
};
use egui_dock::tab_viewer::OnCloseResponse;
use egui_dock::{DockArea, DockState, TabViewer};
use egui_snarl::ui::{
    BackgroundPattern, PinPlacement, SnarlPin, SnarlStyle, SnarlViewer, SnarlWidget,
};
use egui_snarl::{InPin, InPinId, OutPin, OutPinId, Snarl};
use starvizion_model::{
    CaptureBackground, Cortex, CortexId, DeviceIcon, DeviceIdentity, Endpoint, Engram, EngramId,
    Glia, Graph, GraphError, GraphPosition, HoloFrameId, Item, ItemId, Kinesis, Library, Look,
    NodeId, NodeKind, Part, PinId, PinType, Port, Preset, Rgba, RowsView, SavedSummary, Synapse,
    SynapseId, Transition, Vizlet, VizletId, WholeCortex, WindowPosition, WindowSettings,
    WindowSize, free_name,
};
use starvizion_starcalc::VizletSize;

use crate::card_pictures::PictureOf;
use crate::device_names::DeviceNames;
use crate::devices::Devices;
use crate::editor_tab::EditorTab;
use crate::engram_rows::Edge;
use crate::fonts::SystemFonts;
use crate::graph_view::{
    self, DropEdit, GraphNode, Kind, NameOf, Nib, Piece, PinRole, Source, Tint, Unwire,
};
use crate::holoframe_cards::HoloFrameAction;
use crate::input_sources::DraggedInput;
use crate::new_vizlet_place::NEW_SIZE;
use crate::off_screen::OffScreen;
use crate::pieces::{self, NIB_SIZE, PieceLook, PinState};
use crate::plugins::{self, Plugins};
use crate::runtime::Runtime;
use crate::signal_table::SignalTable;
use crate::starcalc_area;
use crate::synapse_area::Sizes;
use crate::synapse_check::CheckCache;
use crate::synapse_rows;
use crate::vizlet_windows::{Readout, VizletWindows};
use crate::when_met::Apart;
use crate::{devices, node_panel, theme, window_panel};
use canvas_row::{DraggedItem, ITEM_GOES};
use copies_box::DraggedCopy;
use copy_paste::Copied;
pub use copy_paste::left_behind;
pub use cortex::counted as parts_counted;
use cortex_box::CortexPictures;
use device_match::DeviceUi;
use duplicate::SAVE_TO_LIBRARY;
use engram_editor::{EngramEditor, Group, Tile};
pub use engram_node::title;
use find::Finding;
use graph_place::{GraphView, Place};
use holoframe_editor::HoloFrameEditor;
use list_drag::ListDrag;
use node_resize::Resizing;
#[cfg(test)]
pub use node_resize::grip_id;
use second_one::SecondOne;
use selection::{Click, Selection};
use stack::{Front, Stack};
use synapse_editor::SynapseEditor;
use synapse_node::{Side, SynapseUi};
pub use synapse_node::{committed_text, units_button};
pub use template_list::Templates;
use wires::{Canvas, Flow, OverFrame, Signal, WireStart};

/// The open documents and what the graph area shows above them.
pub struct GraphEditor {
    documents: Vec<Document>,
    /// Where each open tab sits: in which pane, split or floating. Saved with the layout.
    dock: DockState<EditorTab>,
    /// Where the view of each graph, a Vizlet's or a HoloFrame's, was left, those not open included. Saved with
    /// the layout too.
    places: HashMap<ItemId, Place>,
    /// The dock was changed by code (a tab opened or brought forward) since the app last asked.
    dock_touched: bool,
    /// "+ New Vizlet" was clicked, until the app takes it: only the app knows where on the screen
    /// a new one goes.
    new_vizlet_asked: bool,
    /// The template picked under "+ New Vizlet from template", until the app takes it, which has it read.
    template_picked: Option<ItemId>,
    /// A card from the Library dropped on a graph, or where one would be, until the app takes it.
    dropped_card: Option<DroppedCard>,
    /// Save to Library was picked in the menu of this node or Cortex, until the app takes it.
    save_asked: Option<ToSave>,
    /// The Vizlet whose transition is to be tried.
    try_asked: Option<VizletId>,
    /// The Vizlet whose On/Off button was clicked, and whether it is to be on, until the app takes it.
    turn_asked: Option<(VizletId, bool)>,
    /// Why the last edit was refused, or what to do after it, until the next edit or until dismissed.
    refused: Option<String>,
    /// What was just done where the user cannot see it, until the next edit or until dismissed.
    done: Option<String>,
    /// The StarCalc errors of the Synapse the right panel shows.
    synapse_check: CheckCache,
    /// The tab whose name is being typed, after a double-click on it.
    renaming: Option<Renaming>,
    /// The node looked for with Ctrl+F.
    finding: Option<Finding>,
    /// The Vizlet whose name is being typed in the Selected Node tab, and the text so far.
    panel_name: Option<(VizletId, String)>,
    /// The dashes on Signal wires run, as set in Settings.
    pub moving_dashes: bool,
    /// What draws the previews with soft effects; without it they have none.
    pub off_screen: Option<OffScreen>,
    /// What the tab of each Engram open in its editor keeps between frames.
    engram_editors: HashMap<EngramId, EngramEditor>,
    /// What the tab of each Synapse open in its editor keeps between frames.
    synapse_editors: HashMap<EditorTab, SynapseEditor>,
    /// What the tab of each HoloFrame open in its editor keeps between frames.
    holoframe_editors: HashMap<HoloFrameId, HoloFrameEditor>,
    /// What the user asked for about HoloFrames, until the app takes it.
    holoframe_actions: Vec<HoloFrameAction>,
    /// How many Synapses the previews evaluated since the app last asked.
    evaluated: u32,
    /// The tiles of the shapes pane, drawn the first time they are shown.
    shape_tiles: Option<Vec<(Group, Tile)>>,
    /// What was last taken with Copy, for any Vizlet.
    copied: Option<Copied>,
}

/// A card from the Library, dropped in the middle of the Editor.
#[derive(Debug, Clone)]
pub struct DroppedCard {
    pub card: SavedSummary,
    /// The Vizlet whose graph it was dropped on, and where; `None` with no Vizlet open.
    pub at: Option<(VizletId, GraphPosition)>,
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
    /// The node or the Cortex to save to the Library.
    pub save: Option<ToSave>,
}

/// What Save to Library was asked for.
#[derive(Debug, Clone)]
pub enum ToSave {
    Part(Box<Part>),
    /// A Cortex of this Vizlet, with what is in it.
    Cortex(VizletId, CortexId),
}

/// One open Vizlet. Its graph is edited here and copied into the library whenever it changes.
struct Document {
    vizlet: Vizlet,
    snarl: Snarl<GraphNode>,
    selected: Selection,
    /// Ctrl or Shift was held as the primary button last went down.
    press_adds: bool,
    /// The box being dragged to select nodes, on screen.
    box_dragged: Option<Rect>,
    /// The part of the graph in view.
    view: GraphView,
    /// A node to be brought into view once its size is known.
    going_to: Option<GoingTo>,
    /// A name being typed in place on this graph.
    naming: Option<Naming>,
    /// What its Synapse nodes keep between frames.
    synapse_ui: SynapseUi,
    /// A node being resized by an edge or a corner.
    resizing: Option<Resizing>,
    /// How wide each node's title bar needs to be, as last drawn. The rows are drawn before the
    /// title, so they go by the frame before.
    titles: HashMap<Source, f32>,
    /// A line of a list being dragged into its place.
    list_drag: Option<ListDrag>,
    /// What its devices' nodes keep between frames.
    device_ui: DeviceUi,
    /// The pictures on its closed Cortexes.
    pictures: CortexPictures,
    /// A Cortex was opened to go to a node in it, which is still to be saved.
    opened: bool,
    /// A Kinesis or a Glia dropped on a Synapse that has one, while the user is asked what to do.
    second_one: Option<SecondOne>,
    /// The dashes on the wires.
    flow: Flow,
    /// The nodes as last drawn, back to front.
    stack: Stack,
    /// Each node's frame as last drawn, from the node's corner.
    frames: HashMap<Source, Rect>,
    /// Where the nibs that start a wire were last drawn, in graph space.
    nibs: Vec<Rect>,
    /// A wire is being dragged from a nib.
    wiring: bool,
    /// The open Cortex being dragged by its title bar.
    cortex_held: Option<CortexId>,
}

/// The node "Show in graph" or Ctrl+F went to, and where it was last drawn, in graph space.
struct GoingTo {
    source: Source,
    drawn: Option<Rect>,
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
            places: HashMap::new(),
            dock_touched: false,
            new_vizlet_asked: false,
            template_picked: None,
            dropped_card: None,
            save_asked: None,
            try_asked: None,
            turn_asked: None,
            refused: None,
            done: None,
            synapse_check: CheckCache::default(),
            renaming: None,
            finding: None,
            panel_name: None,
            moving_dashes: true,
            off_screen: None,
            engram_editors: HashMap::new(),
            synapse_editors: HashMap::new(),
            holoframe_editors: HashMap::new(),
            holoframe_actions: Vec::new(),
            evaluated: 0,
            shape_tiles: None,
            copied: None,
        }
    }
}

/// What was clicked in the toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToMake {
    Node(NewNode),
    /// A Cortex, of the selected nodes.
    Cortex,
}

/// What the toolbar adds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewNode {
    Synapse,
    Engram,
    Kinesis,
    Glia,
}

/// A piece being dragged by its name: pulled off a slot, or taken from an output.
#[derive(Debug, Clone)]
struct DraggedPiece {
    piece: Piece,
    label: String,
    nib: Nib,
}

impl GraphEditor {
    /// The editor as it was left: `layout` is the saved tab layout, its Vizlets and HoloFrames opened again, and
    /// `places` where each graph's view was. What is of those no longer there is dropped.
    pub fn restore(
        layout: Option<DockState<EditorTab>>,
        mut places: HashMap<ItemId, Place>,
        library: &Library,
    ) -> GraphEditor {
        let vizlets = library.vizlet_names().map(|(id, _)| ItemId::from(id));
        let holoframes = library.holoframes().map(|it| ItemId::from(it.id()));
        let there: HashSet<ItemId> = vizlets.chain(holoframes).collect();
        places.retain(|id, _| there.contains(id));
        let mut editor = GraphEditor {
            places,
            ..GraphEditor::default()
        };
        let Some(layout) = layout else {
            return editor;
        };
        editor.dock = layout;
        editor.keep_tabs(|tab| match tab.vizlet() {
            Some(id) => {
                let vizlet = library.vizlet(id);
                vizlet.is_some_and(|vizlet| tab.is_on(&vizlet.graph))
            }
            None => {
                let holoframe = tab.holoframe().and_then(|id| library.holoframe(id));
                holoframe.is_some()
            }
        });
        editor.keep_one_docked();
        // WHY: tabs of what is gone were just dropped; the layout saved says so.
        editor.dock_touched = true;
        for id in editor.graphs_in_tabs() {
            editor.add_document(id, library);
        }
        for id in editor.holoframes_in_tabs() {
            editor.add_holoframe_editor(id);
        }
        editor
    }

    /// The HoloFrames that have a tab.
    fn holoframes_in_tabs(&self) -> HashSet<HoloFrameId> {
        let tabs = self.dock.iter_all_tabs();
        tabs.filter_map(|(_, tab)| tab.holoframe()).collect()
    }

    /// The Vizlets whose graph has a tab.
    fn graphs_in_tabs(&self) -> HashSet<VizletId> {
        let tabs = self.dock.iter_all_tabs();
        tabs.filter_map(|(_, tab)| tab.graph()).collect()
    }

    /// Where each graph's view was left, to save.
    pub fn places(&self) -> &HashMap<ItemId, Place> {
        &self.places
    }

    /// The tab layout, to save.
    pub fn layout(&self) -> &DockState<EditorTab> {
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
        let tab = EditorTab::Vizlet(id);
        if self.focus(tab) {
            return;
        }
        if self.add_document(id, library) {
            self.dock.push_to_focused_leaf(tab);
            // WHY: with no pane in focus, as after the last tab was closed, egui_dock adds the tab
            // without focusing it, and another graph would take the toolbar and Ctrl+F.
            self.focus(tab);
        }
    }

    /// Opens a HoloFrame from the library in its editor, in the pane in focus, or brings its tab forward and into
    /// focus if it is open.
    pub fn open_holoframe(&mut self, id: HoloFrameId, library: &Library) {
        self.dock_touched = true;
        let tab = EditorTab::HoloFrame { holoframe: id };
        if self.focus(tab) || library.holoframe(id).is_none() {
            return;
        }
        self.add_holoframe_editor(id);
        self.dock.push_to_focused_leaf(tab);
        // WHY: as in `open`.
        self.focus(tab);
    }

    fn add_holoframe_editor(&mut self, id: HoloFrameId) {
        let place = self.places.get(&id.into()).copied();
        self.holoframe_editors
            .insert(id, HoloFrameEditor::new(place));
    }

    /// Closes the tab of a deleted HoloFrame and forgets where its view was.
    pub fn close_holoframe(&mut self, id: HoloFrameId) {
        self.keep_tabs(|tab| tab.holoframe() != Some(id));
        self.places.remove(&id.into());
        self.holoframe_editors.remove(&id);
    }

    /// How wide the own node of an open HoloFrame was last drawn.
    #[cfg(test)]
    pub fn holoframe_node_width(&self, id: HoloFrameId) -> f32 {
        self.holoframe_editors[&id].own_width()
    }

    /// What the user asked for about HoloFrames since the last call.
    pub fn take_holoframe_actions(&mut self) -> Vec<HoloFrameAction> {
        std::mem::take(&mut self.holoframe_actions)
    }

    /// The left pane of a HoloFrame's tab: the plugins and the Vizlets that can be put into it.
    pub fn holoframe_pane(
        &mut self,
        ui: &mut Ui,
        with: (&Library, Plugins<'_>),
        picture_of: &mut PictureOf<'_>,
    ) {
        let tab = self.focused_tab();
        let id = tab.and_then(EditorTab::holoframe);
        if let Some(holoframe) = id.and_then(|id| with.0.holoframe(id)) {
            let put_in = holoframe_pane::show(ui, holoframe, with, picture_of);
            self.holoframe_actions.extend(put_in);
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
        let place = self.places.get(&id.into()).copied();
        self.documents.push(Document::new(
            vizlet.clone(),
            place,
            self.off_screen.clone(),
        ));
        true
    }

    /// The tab in focus: the one shown in the pane last clicked, else the first.
    pub fn focused_tab(&mut self) -> Option<EditorTab> {
        if let Some((_, tab)) = self.dock.find_active_focused() {
            return Some(*tab);
        }
        self.dock.iter_all_tabs().map(|(_, tab)| *tab).next()
    }

    /// The Vizlet whose graph is in focus. `None` also while a tab that is no graph is.
    fn focused(&mut self) -> Option<VizletId> {
        self.focused_tab()?.graph()
    }

    /// The centre of the Editor: the tabs, then the active tab. `windows` has what is on. Returns every item that
    /// changed, to be saved; the library already holds the changes.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        library: &mut Library,
        signals: &SignalTable,
        names: &mut DeviceNames,
        (fonts, plugins, runtime): (&SystemFonts, Plugins, &Runtime),
        (templates, windows): (Templates<'_>, &VizletWindows),
    ) -> Vec<Item> {
        self.find_key(ui);
        let picture_of = templates.picture_of;
        let templates = Templates {
            vizlets: templates.vizlets,
            picture_of: &mut *picture_of,
        };
        let (renamed_tab, make) = self.toolbar(ui, library, templates);
        let mut changed = Vec::from_iter(renamed_tab);
        ui.separator();
        if self.dock.iter_all_tabs().next().is_none() {
            let area = ui.available_rect_before_wrap();
            graph_place::blank(ui);
            let card = card_dropped(ui, area);
            self.dropped_card = card.map(|(card, _)| DroppedCard { card, at: None });
            return changed;
        }
        let focused = self.focused();
        let mut edits = Vec::new();
        if let (Some(make), Some(focused)) = (make, focused)
            && let Some(index) = self.document_index(focused)
        {
            let made = self.documents[index].make(make, library);
            edits.push((focused, made));
        }
        let devices = Devices {
            names,
            table: signals,
            on_graph: &[],
        };
        let parts = (devices, fonts, plugins, runtime);
        edits.extend(self.dock_area(ui, library, parts, (picture_of, windows)));
        let open = self.close_with_their_graph();
        self.close_what_left_the_graph();
        self.keep_one_docked();
        for document in &self.documents {
            if let Some(place) = document.view.place() {
                self.places.insert(document.vizlet.id().into(), place);
            }
        }
        for (&id, editor) in &self.holoframe_editors {
            if let Some(place) = editor.place() {
                self.places.insert(id.into(), place);
            }
        }
        let with_tab = self.holoframes_in_tabs();
        self.holoframe_editors.retain(|id, _| with_tab.contains(id));
        self.documents
            .retain(|document| open.contains(&document.vizlet.id()));
        self.renaming
            .take_if(|renaming| !open.contains(&renaming.id));
        for (id, mut edits) in edits {
            let renamed = std::mem::take(&mut edits.renamed);
            let icons = std::mem::take(&mut edits.icons);
            if let Some((card, at)) = edits.card.take() {
                let at = Some((id, at));
                self.dropped_card = Some(DroppedCard { card, at });
            }
            if let Some(save) = edits.save.take() {
                self.save_asked = Some(save);
            }
            if let Some(on) = edits.turn.take() {
                self.turn_asked = Some((id, on));
            }
            for (from, to) in std::mem::take(&mut edits.moved) {
                names.moved(&from, &to);
            }
            self.open_editors(id, &mut edits);
            changed.extend(self.take_edits(id, edits, library));
            let Some(index) = self.document_index(id) else {
                continue;
            };
            for (node, icon) in icons {
                let graph = &self.documents[index].vizlet.graph;
                if let Some(device) = named_device(graph, node, signals, names) {
                    names.set_icon(&device, signals, icon);
                }
            }
            for (of, typed) in renamed {
                if of == NameOf::Vizlet {
                    changed.extend(self.rename(id, &typed, library));
                    continue;
                }
                if let NameOf::Cortex(cortex) = of {
                    let edits = self.documents[index].rename_cortex(cortex, &typed);
                    changed.extend(self.take_edits(id, edits, library));
                    continue;
                }
                let graph = &self.documents[index].vizlet.graph;
                changed.extend(rename(&of, &typed, graph, library, (signals, names)));
            }
        }
        changed
    }

    /// Closes the tabs of what belongs to a Vizlet whose own tab was closed with its × (D59).
    /// Returns the Vizlets whose graph is still open.
    fn close_with_their_graph(&mut self) -> HashSet<VizletId> {
        let open = self.graphs_in_tabs();
        self.keep_tabs(|tab| tab.vizlet().is_none_or(|vizlet| open.contains(&vizlet)));
        open
    }

    /// Closes the tabs of what was taken off its Vizlet's graph, or undone away, and forgets what
    /// their editors kept.
    fn close_what_left_the_graph(&mut self) {
        let documents = &self.documents;
        let is_gone = |tab: &EditorTab| {
            documents
                .iter()
                .find(|document| Some(document.vizlet.id()) == tab.vizlet())
                .is_some_and(|document| !tab.is_on(&document.vizlet.graph))
        };
        let gone: Vec<EditorTab> = self
            .dock
            .iter_all_tabs()
            .map(|(_, tab)| *tab)
            .filter(is_gone)
            .collect();
        self.keep_tabs(|tab| !gone.contains(tab));
        let open: HashSet<EngramId> = self
            .dock
            .iter_all_tabs()
            .filter_map(|(_, tab)| tab.engram())
            .collect();
        self.engram_editors
            .retain(|engram, _| open.contains(engram));
        let open: HashSet<EditorTab> = self.dock.iter_all_tabs().map(|(_, tab)| *tab).collect();
        self.synapse_editors.retain(|tab, _| open.contains(tab));
    }

    /// Opens the editors that `edits`, done to a Vizlet's graph, ask for.
    fn open_editors(&mut self, vizlet: VizletId, edits: &mut Edits) {
        if let Some(engram) = edits.open_engram.take() {
            self.open_engram(vizlet, engram);
        }
        if let Some(synapse) = edits.open_synapse.take() {
            self.open_beside(EditorTab::Synapse { vizlet, synapse });
        }
    }

    fn open_engram(&mut self, vizlet: VizletId, engram: EngramId) {
        self.open_beside(EditorTab::Engram { vizlet, engram });
    }

    /// Opens an editor's tab just after that of its Vizlet, or brings it forward if it is open (D59).
    fn open_beside(&mut self, tab: EditorTab) {
        self.dock_touched = true;
        if self.focus(tab) {
            return;
        }
        let vizlet = tab.vizlet().map(EditorTab::Vizlet);
        let Some(beside) = vizlet.and_then(|vizlet| self.dock.find_tab(&vizlet)) else {
            return;
        };
        let leaf = self.dock.leaf_mut(beside.node_path());
        let leaf = leaf.expect("a tab just found is in a leaf");
        leaf.insert_tab(beside.tab.0 + 1, tab);
        self.focus(tab);
    }

    /// The shapes pane of the Engram whose tab is in focus. A tile clicked gives the Engram its
    /// preset, and its name follows until the user gives it one. Returns what changed, to be saved.
    pub fn shapes(
        &mut self,
        ui: &mut Ui,
        library: &mut Library,
        (fonts, plugins): (&SystemFonts, Plugins),
    ) -> Vec<Item> {
        let Some(EditorTab::Engram { vizlet, engram }) = self.focused_tab() else {
            return Vec::new();
        };
        let (Some(before), Some(index)) = (library.engram(engram), self.document_index(vizlet))
        else {
            return Vec::new();
        };
        let tiles = self.shape_tiles.get_or_insert_with(engram_editor::tiles);
        let Some(preset) = engram_editor::shape_tiles(ui, tiles, before.preset(), fonts) else {
            return Vec::new();
        };
        let before = before.clone();
        let mut engram = before.clone();
        engram.apply_preset(preset);
        let document = &mut self.documents[index];
        let graph = &document.vizlet.graph;
        if let Some(name) = name_of_new_shape(&before, preset, graph, library) {
            engram.name = name;
        }
        let apart = Apart::on(graph, library, plugins);
        let mut edits = Edits {
            items: engram_node::engram_changed(graph, library, &before, engram),
            ..Edits::default()
        };
        document.settle_where_met(&apart, library, plugins, &mut edits);
        self.take_edits(vizlet, edits, library)
    }

    /// What is attached to the Synapse whose tab is in focus: a tile for each, and the settings of the
    /// one picked. Returns what changed, to be saved.
    pub fn attached(
        &mut self,
        ui: &mut Ui,
        library: &mut Library,
        (signals, names): (&SignalTable, &mut DeviceNames),
        (fonts, plugins, runtime): (&SystemFonts, Plugins, &Runtime),
    ) -> Vec<Item> {
        let Some(tab @ EditorTab::Synapse { vizlet, .. }) = self.focused_tab() else {
            return Vec::new();
        };
        let Some(index) = self.document_index(vizlet) else {
            return Vec::new();
        };
        let document = &mut self.documents[index];
        let Some(node) = tab.node_on(&document.vizlet.graph) else {
            return Vec::new();
        };
        let editor = (self.synapse_editors.entry(tab))
            .or_insert_with(|| SynapseEditor::new(self.off_screen.clone()));
        let mut edits = Edits::default();
        let mut settings = Vec::new();
        egui::ScrollArea::vertical().show(ui, |ui| {
            let devices = Devices {
                names: &*names,
                table: signals,
                on_graph: &[],
            };
            let parts = (devices, fonts, plugins, runtime);
            edits = editor.attached(ui, (document, node), library, parts);
            let Some(picked) = editor.picked_on(&document.vizlet.graph) else {
                return;
            };
            let check = (&mut self.synapse_check, &mut document.synapse_ui);
            let panel = (signals, &mut *names, fonts);
            let on = (&document.vizlet, picked);
            let changed = ui.push_id(picked, |ui| {
                edit_node(ui, on, library, panel, (check, plugins))
            });
            if let Some(item) = changed.inner {
                settings = document.keep_settings(item, library);
                ui.ctx().request_repaint();
            }
        });
        self.open_editors(vizlet, &mut edits);
        let mut changed = self.take_edits(vizlet, edits, library);
        changed.extend(settings);
        changed
    }

    /// How many Synapses the editors' previews evaluated since the last call.
    pub fn take_evaluated(&mut self) -> u32 {
        std::mem::take(&mut self.evaluated)
    }

    /// Closes the tabs `keep` says no to.
    ///
    /// WHY: one by one, and not with egui_dock's `retain_tabs` or `filter_tabs`. They leave an
    /// empty window behind when its last tab goes, and egui_dock panics when it draws that.
    fn keep_tabs(&mut self, keep: impl Fn(&EditorTab) -> bool) {
        while let Some(path) = self.dock.find_tab_from(|tab| !keep(tab)) {
            self.dock.remove_tab(path);
            self.dock_touched = true;
        }
    }

    /// Docks a floating tab when no tab is docked any more.
    ///
    /// WHY: egui_dock takes a tab back into an empty area only on a small target in its middle,
    /// and not where a floating window covers it. The only tab could not be docked again
    /// (Krondor, 2026-12-25).
    fn keep_one_docked(&mut self) {
        let first = self.dock.iter_all_tabs().next().map(|(path, _)| path);
        let Some(floating) = first.filter(|path| !path.surface.is_main()) else {
            return;
        };
        if let Some(tab) = self.dock.remove_tab(floating) {
            self.dock.main_surface_mut().push_to_first_leaf(tab);
            self.focus(tab);
            self.dock_touched = true;
        }
    }

    /// Brings an open tab forward and into focus. Returns whether it is open.
    fn focus(&mut self, tab: EditorTab) -> bool {
        let Some(path) = self.dock.find_tab(&tab) else {
            return false;
        };
        // WHY: a path just found is valid, so neither call can fail.
        let _ = self.dock.set_active_tab(path);
        self.dock.set_focused_node_and_surface(path.node_path());
        true
    }

    /// The tabs and the graphs in them. Returns what each graph did, and starts renaming a tab
    /// that was double-clicked.
    fn dock_area(
        &mut self,
        ui: &mut Ui,
        library: &mut Library,
        (devices, fonts, plugins, runtime): (Devices, &SystemFonts, Plugins, &Runtime),
        (picture_of, windows): (&mut PictureOf<'_>, &VizletWindows),
    ) -> Vec<(VizletId, Edits)> {
        let focused = self.focused_tab();
        for document in &mut self.documents {
            document.flow.moving = self.moving_dashes;
        }
        let mut viewer = Tabs {
            documents: &mut self.documents,
            library,
            devices,
            fonts,
            plugins,
            runtime,
            focused,
            edits: Vec::new(),
            rename: None,
            engram_editors: &mut self.engram_editors,
            synapse_editors: &mut self.synapse_editors,
            holoframe_editors: &mut self.holoframe_editors,
            holoframe_actions: &mut self.holoframe_actions,
            refused: &mut self.refused,
            said: &mut self.done,
            picture_of,
            windows,
            off_screen: self.off_screen.as_ref(),
            evaluated: &mut self.evaluated,
            copied: &mut self.copied,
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
    /// the Vizlet if its graph or its window settings changed.
    fn take_edits(&mut self, id: VizletId, edits: Edits, library: &mut Library) -> Vec<Item> {
        if edits.refused.is_some() || edits.hint.is_some() || edits.graph_changed {
            self.done = edits.removed;
        }
        if let Some(message) = edits.refused {
            tracing::warn!("{message}");
            self.refused = Some(message);
        } else if edits.hint.is_some() {
            self.refused = edits.hint;
        } else if edits.graph_changed {
            self.refused = None;
        }
        let mut changed = edits.items;
        if (edits.graph_changed || edits.window_changed)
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
    /// Synapse, Engram, Kinesis or Glia goes into the library at once, so the graph shows it this
    /// frame; a pin taken away takes its wires with it. A Signal's name goes into `names`.
    pub fn selected_node(
        &mut self,
        ui: &mut Ui,
        library: &mut Library,
        signals: &SignalTable,
        names: &mut DeviceNames,
        (fonts, plugins): (&SystemFonts, Plugins),
    ) -> PanelEdits {
        let mut edits = PanelEdits::default();
        let Some(id) = self.focused() else {
            return edits;
        };
        let Some(index) = self.document_index(id) else {
            return edits;
        };
        // WHY: a click on another node or tab takes the name field away before it can report what
        // was typed in it.
        let field_shown = self.documents[index].selected.last() == Some(Source::Vizlet);
        if let Some((typed_for, typed)) = self
            .panel_name
            .take_if(|(typed_for, _)| *typed_for != id || !field_shown)
        {
            edits.items.extend(self.rename(typed_for, &typed, library));
        }
        let document = &mut self.documents[index];
        let Some(source) = document.selected.last() else {
            ui.weak("Select something on the graph.");
            return edits;
        };
        let vizlet = &document.vizlet;
        let part = match source {
            Source::Node(node) => vizlet.graph.node(node),
            Source::Vizlet | Source::Cortex(_) => None,
        };
        let part = part.and_then(|node| library.part(&node.kind));
        let mut duplicated = None;
        if let Some(part) = part {
            ui.horizontal(|ui| {
                if duplicate::can_duplicate(&part.node_kind()) && duplicate::button(ui) {
                    duplicated = Some(source);
                }
                if ui.button(SAVE_TO_LIBRARY).clicked() {
                    edits.save = Some(ToSave::Part(Box::new(part)));
                }
            });
        }
        if let Source::Cortex(cortex) = source
            && ui.button(SAVE_TO_LIBRARY).clicked()
        {
            edits.save = Some(ToSave::Cortex(id, cortex));
        }
        if let Some(Source::Node(node)) = duplicated {
            let (made, copies) = document.duplicate(&[node], library);
            if let Some((_, copy)) = copies.last() {
                document.selected.pick(Some(Source::Node(*copy)));
            }
            edits.items.extend(self.take_edits(id, made, library));
            ui.ctx().request_repaint();
            return edits;
        }
        let mut typing = self.panel_name.take().map(|(_, text)| text);
        let mut typed_name = None;
        let changed = ui
            .push_id(source, |ui| {
                egui::ScrollArea::vertical()
                    .show(ui, |ui| match source {
                        Source::Vizlet => {
                            typed_name = node_panel::vizlet_name(ui, &vizlet.name, &mut typing);
                            edits.open_window_tab = node_panel::vizlet_node(ui, vizlet, library);
                            None
                        }
                        Source::Node(node) => {
                            let check = (&mut self.synapse_check, &mut document.synapse_ui);
                            let panel = (signals, names, fonts);
                            edit_node(ui, (vizlet, node), library, panel, (check, plugins))
                        }
                        Source::Cortex(id) => {
                            if let Some(cortex) = vizlet.graph.cortex(id) {
                                let parts = cortex::parts(&vizlet.graph, cortex, library);
                                let parts = parts.into_iter();
                                let parts: Vec<(&str, String)> = parts
                                    .map(|part| (part.several, part.names.join(", ")))
                                    .collect();
                                node_panel::cortex(ui, &cortex.name, &parts);
                            }
                            None
                        }
                    })
                    .inner
            })
            .inner;
        self.panel_name = typing.map(|text| (id, text));
        if let Some(typed) = typed_name {
            edits.items.extend(self.rename(id, &typed, library));
            return edits;
        }
        let Some(item) = changed else {
            return edits;
        };
        edits.items.extend(document.keep_settings(item, library));
        // WHY: the panel showed the errors of the Synapse before this edit; it shows the new ones
        // on the next pass.
        ui.ctx().request_repaint();
        edits
    }

    /// The right panel's Vizlet Window tab for the open Vizlet. Returns the Vizlet if something of
    /// it changed, already in the library, to be saved.
    pub fn vizlet_window(
        &mut self,
        ui: &mut Ui,
        library: &mut Library,
        plugins: Plugins<'_>,
        readout: &dyn Fn(VizletId) -> Option<Readout>,
    ) -> Vec<Item> {
        let Some(index) = self.focused().and_then(|id| self.document_index(id)) else {
            return Vec::new();
        };
        let vizlet = &mut self.documents[index].vizlet;
        let id = vizlet.id();
        let edits = window_panel::show(ui, vizlet, library, plugins, readout(id));
        self.holoframe_actions.extend(edits.holoframe);
        if edits.try_transition {
            self.try_asked = Some(id);
        }
        let mut changed = Vec::new();
        if edits.window.is_some() || edits.tags.is_some() || edits.show_when.is_some() {
            if let Some(window) = edits.window {
                vizlet.window = window;
            }
            if let Some(show_when) = edits.show_when {
                vizlet.show_when = show_when;
            }
            if let Some(tags) = edits.tags {
                vizlet.tags = tags;
            }
            library.insert_vizlet(vizlet.clone());
            changed.push(Item::Vizlet(vizlet.clone()));
        }
        if let Some(name) = edits.name {
            changed.extend(self.rename(id, &name, library));
        }
        changed
    }

    /// Keeps a name still being typed in the Selected Node tab, which is not shown any more: the
    /// pane was folded, or another tab took its place.
    pub fn keep_typed_name(&mut self, library: &mut Library) -> Option<Item> {
        let (id, typed) = self.panel_name.take()?;
        self.rename(id, &typed, library)
    }

    /// The card from the Library dropped here since the last call.
    pub fn take_dropped_card(&mut self) -> Option<DroppedCard> {
        self.dropped_card.take()
    }

    /// The Vizlet whose transition the user wants to see since the last call.
    pub fn take_try_asked(&mut self) -> Option<VizletId> {
        self.try_asked.take()
    }

    /// The Vizlet to turn on or off since the last call: its On/Off button was clicked.
    pub fn take_turn_asked(&mut self) -> Option<(VizletId, bool)> {
        self.turn_asked.take()
    }

    /// The node or the Cortex whose menu was asked to save it to the Library since the last call.
    pub fn take_save_asked(&mut self) -> Option<ToSave> {
        self.save_asked.take()
    }

    /// Says above the graph that something was done, in place of what was said there.
    pub fn say_done(&mut self, message: String) {
        self.refused = None;
        self.done = Some(message);
    }

    /// Takes that away: it was undone.
    pub fn forget_done(&mut self) {
        self.done = None;
    }

    /// Says above the graph why something could not be done.
    pub fn refuse(&mut self, message: String) {
        self.done = None;
        self.refused = Some(message);
    }

    /// Where a node added without saying where goes: the middle of the graph in focus.
    pub fn place_for_new(&mut self) -> Option<(VizletId, GraphPosition)> {
        let id = self.focused()?;
        let index = self.document_index(id)?;
        Some((id, self.documents[index].middle()))
    }

    /// Puts a copy of `part` on the graph of an open Vizlet and selects it, its name numbered if a
    /// node of its kind there has it. Returns what changed, already in the library, to be saved.
    pub fn add_part(
        &mut self,
        (id, at): (VizletId, GraphPosition),
        part: &Part,
        library: &mut Library,
    ) -> Vec<Item> {
        let Some(index) = self.document_index(id) else {
            return Vec::new();
        };
        let document = &mut self.documents[index];
        let (edits, node) = add_part(&mut document.vizlet.graph, part, at, library);
        if let Some(node) = node {
            document.selected.pick(Some(Source::Node(node)));
        }
        self.take_edits(id, edits, library)
    }

    /// Puts a copy of the Cortex `whole` on the graph of an open Vizlet, closed, and selects it. Returns what
    /// changed, already in the library, to be saved.
    pub fn add_cortex(
        &mut self,
        (id, at): (VizletId, GraphPosition),
        whole: &WholeCortex,
        library: &mut Library,
    ) -> Vec<Item> {
        let Some(index) = self.document_index(id) else {
            return Vec::new();
        };
        let document = &mut self.documents[index];
        let mut edits = document.add_whole(whole, at, library);
        // WHY: the rows of a Kinesis or a Glia that stayed behind when it was saved.
        document.drop_rows_without_engram(library, &mut edits);
        self.take_edits(id, edits, library)
    }

    /// Whether "+ New Vizlet" was clicked since the last call.
    pub fn take_new_vizlet_asked(&mut self) -> bool {
        std::mem::take(&mut self.new_vizlet_asked)
    }

    /// The template picked to make a Vizlet from since the last call.
    pub fn take_template_picked(&mut self) -> Option<ItemId> {
        self.template_picked.take()
    }

    /// A Vizlet was changed outside the editor, such as by dragging its window: the open
    /// document takes the change, or the next graph edit would save the old state back.
    pub fn vizlet_changed(&mut self, vizlet: &Vizlet) {
        if let Some(index) = self.document_index(vizlet.id()) {
            self.documents[index].vizlet = vizlet.clone();
        }
    }

    /// Closes the tabs of a deleted Vizlet and forgets its document and where its view was.
    pub fn close(&mut self, id: VizletId) {
        self.keep_tabs(|tab| tab.vizlet() != Some(id));
        self.places.remove(&id.into());
        if let Some(index) = self.document_index(id) {
            self.documents.remove(index);
        }
    }

    /// Brings a Vizlet's tab forward and into focus, if it is open. A tab of something of that
    /// Vizlet, such as an Engram's, stays in front if it is.
    pub fn bring_forward(&mut self, id: VizletId) {
        // WHY: a change undone in an Engram's tab is to be seen there (Refactor 33's note).
        if self
            .focused_tab()
            .is_some_and(|tab| tab.vizlet() == Some(id))
        {
            return;
        }
        self.dock_touched |= self.focus(EditorTab::Vizlet(id));
    }

    /// Selects a device's node on the graph in focus, if it has one.
    pub fn select_device(&mut self, device: &DeviceIdentity, table: &SignalTable) {
        let Some(index) = self.focused().and_then(|id| self.document_index(id)) else {
            return;
        };
        let document = &mut self.documents[index];
        if let Some(node) = devices::node_of(&document.vizlet.graph, device, table) {
            document.selected.pick(Some(Source::Node(node)));
            document.drop_gone_from_selection();
        }
    }

    /// Selects a node of an open Vizlet and brings it into view.
    pub fn show_node(&mut self, id: VizletId, node: NodeId) {
        if let Some(index) = self.document_index(id) {
            self.documents[index].go_to(Source::Node(node));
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

    /// The one row above the tabs: "+ New Vizlet", the same from a template, what can be added to the graph in focus, the
    /// name field while a tab is renamed (after a double-click on it), the field of Ctrl+F, and the
    /// last refusal.
    /// Returns the Vizlet it renamed, and what to make.
    fn toolbar(
        &mut self,
        ui: &mut Ui,
        library: &mut Library,
        templates: Templates<'_>,
    ) -> (Option<Item>, Option<ToMake>) {
        let focused = self.focused().and_then(|id| self.document_index(id));
        let picked = focused.map(|index| self.documents[index].picked_for_cortex());
        let mut renamed = Renamed::Typing;
        let mut make = None;
        ui.horizontal_wrapped(|ui| {
            self.new_vizlet_asked |= ui.button("+ New Vizlet").clicked();
            if let Some(picked) = template_list::button(ui, templates) {
                self.template_picked = Some(picked);
            }
            ui.separator();
            make = make_buttons(ui, picked);
            if let Some(renaming) = self.renaming.as_mut() {
                ui.separator();
                ui.label("Rename:");
                renamed = rename_field(ui, renaming);
            }
            self.find_field(ui);
            show_refusal(ui, &mut self.refused);
            show_done(ui, &mut self.done);
        });
        let changed = match renamed {
            Renamed::Typing => None,
            Renamed::Dropped => {
                self.renaming = None;
                None
            }
            Renamed::Kept(name) => {
                let renaming = self.renaming.take().expect("a tab was being renamed");
                self.rename(renaming.id, &name, library)
            }
        };
        (changed, make)
    }

    /// Makes a new, empty Vizlet with its window at `at`, opens it in a tab and returns it to be
    /// saved.
    pub fn create_vizlet(&mut self, library: &mut Library, at: WindowPosition) -> Vizlet {
        let vizlet = new_vizlet(library, at);
        tracing::info!(name = %vizlet.name, "Vizlet created");
        library.insert_vizlet(vizlet.clone());
        self.open(vizlet.id(), library);
        vizlet
    }

    /// Renames an open Vizlet and puts it in the library. Returns it to be saved, or nothing if
    /// the name is unchanged or refused; the reason then shows above the graph.
    fn rename(&mut self, id: VizletId, typed: &str, library: &mut Library) -> Option<Item> {
        let index = self.document_index(id)?;
        let name = match library.new_name_of_vizlet(id, typed) {
            Ok(name) => name?,
            Err(error) => {
                tracing::warn!("{error}");
                self.refused = Some(error.to_string());
                return None;
            }
        };
        self.refused = None;
        let document = &mut self.documents[index];
        tracing::info!(from = %document.vizlet.name, to = %name, "Vizlet renamed");
        document.vizlet.name = name;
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

/// Draws each tab of the dock area: for a Vizlet, its graph.
struct Tabs<'a, 'p> {
    documents: &'a mut Vec<Document>,
    library: &'a mut Library,
    devices: Devices<'a>,
    fonts: &'a SystemFonts,
    plugins: Plugins<'a>,
    runtime: &'a Runtime,
    /// The tab in focus, which alone takes the Delete key.
    focused: Option<EditorTab>,
    /// What each graph did this frame.
    edits: Vec<(VizletId, Edits)>,
    /// A tab double-clicked, to rename.
    rename: Option<VizletId>,
    /// What each Engram's editor keeps.
    engram_editors: &'a mut HashMap<EngramId, EngramEditor>,
    /// What each Synapse's editor keeps.
    synapse_editors: &'a mut HashMap<EditorTab, SynapseEditor>,
    /// What each HoloFrame's editor keeps, and what was asked for in them.
    holoframe_editors: &'a mut HashMap<HoloFrameId, HoloFrameEditor>,
    holoframe_actions: &'a mut Vec<HoloFrameAction>,
    refused: &'a mut Option<String>,
    /// What is said above the graph of something that was done.
    said: &'a mut Option<String>,
    picture_of: &'a mut PictureOf<'p>,
    windows: &'a VizletWindows,
    off_screen: Option<&'a OffScreen>,
    /// Goes up by how many Synapses the previews evaluate.
    evaluated: &'a mut u32,
    copied: &'a mut Option<Copied>,
}

impl TabViewer for Tabs<'_, '_> {
    type Tab = EditorTab;

    fn id(&mut self, tab: &mut EditorTab) -> Id {
        Id::unique(("editor_tab", *tab))
    }

    fn title(&mut self, tab: &mut EditorTab) -> egui::WidgetText {
        let id = match *tab {
            EditorTab::Vizlet(id) => id,
            EditorTab::Engram { engram, .. } => {
                let engram = self.library.engram(engram);
                let name = engram.map_or("Unnamed", |engram| tab_label(&engram.name));
                return name.to_owned().into();
            }
            EditorTab::Synapse { synapse, .. } => {
                let synapse = self.library.synapse(synapse);
                let name = synapse.map_or("Unnamed", |synapse| tab_label(&synapse.name));
                return name.to_owned().into();
            }
            EditorTab::HoloFrame { holoframe } => {
                let holoframe = self.library.holoframe(holoframe);
                let name = holoframe.map_or("Unnamed", |holoframe| tab_label(&holoframe.name));
                return name.to_owned().into();
            }
        };
        let name = self
            .documents
            .iter()
            .find(|document| document.vizlet.id() == id)
            .map_or("Unnamed", |document| tab_label(&document.vizlet.name));
        name.to_owned().into()
    }

    fn ui(&mut self, ui: &mut Ui, tab: &mut EditorTab) {
        let id = match *tab {
            EditorTab::Vizlet(id) => id,
            EditorTab::Engram { vizlet, engram } => return self.engram(ui, vizlet, engram),
            EditorTab::Synapse { vizlet, .. } => return self.synapse(ui, *tab, vizlet),
            EditorTab::HoloFrame { holoframe } => return self.holoframe(ui, holoframe),
        };
        let Some(document) = self
            .documents
            .iter_mut()
            .find(|document| document.vizlet.id() == id)
        else {
            return;
        };
        let focused = self.focused == Some(EditorTab::Vizlet(id));
        let edits = document.show(
            ui,
            self.library,
            (self.devices, self.fonts, self.plugins, self.runtime),
            (focused, self.windows.is_on(id), self.copied),
        );
        *self.evaluated += document.pictures.take_evaluated();
        self.edits.push((id, edits));
    }

    fn on_tab_button(&mut self, tab: &mut EditorTab, response: &egui::Response) {
        match *tab {
            EditorTab::Engram { .. } | EditorTab::Synapse { .. } => return,
            EditorTab::Vizlet(id) => {
                if response.double_clicked() {
                    self.rename = Some(id);
                }
            }
            EditorTab::HoloFrame { holoframe } => {
                let editor = self.holoframe_editors.get_mut(&holoframe);
                if response.double_clicked()
                    && let (Some(editor), Some(holoframe)) =
                        (editor, self.library.holoframe(holoframe))
                {
                    editor.start_renaming(holoframe);
                }
            }
        }
        response.clone().on_hover_text(
            "Double-click to rename. Drag to an edge of the graph area to see two side by side, or \
             out of the tab bar to float it. Drag it back onto the tab bar to dock it again.",
        );
    }

    fn on_close(&mut self, _tab: &mut EditorTab) -> OnCloseResponse {
        OnCloseResponse::Close
    }

    fn scroll_bars(&self, _tab: &EditorTab) -> [bool; 2] {
        // WHY: the graph pans and zooms itself.
        [false, false]
    }
}

impl Tabs<'_, '_> {
    /// A HoloFrame's editor. What was asked for there is the app's to do.
    fn holoframe(&mut self, ui: &mut Ui, id: HoloFrameId) {
        let holoframe = self.library.holoframe(id);
        let (Some(holoframe), Some(editor)) = (holoframe, self.holoframe_editors.get_mut(&id))
        else {
            return;
        };
        let focus = self.focused == Some(EditorTab::HoloFrame { holoframe: id });
        let with = (&*self.library, self.plugins, self.windows);
        let done = editor.show(ui, holoframe, with, self.picture_of, focus);
        if !done.actions.is_empty() {
            *self.said = done.actions.iter().find_map(|action| match action {
                HoloFrameAction::TakePluginOut(_, plugin) => {
                    remove::ticked_plugin(holoframe, self.plugins, plugin)
                }
                _ => None,
            });
        }
        self.holoframe_actions.extend(done.actions);
        if done.refused.is_some() {
            *self.refused = done.refused;
        }
    }

    /// An Engram's editor. A change goes into the library at once. The Synapses follow a Path's
    /// points renumbered there (Refactor 23c), and, as on the graph, a row that nothing takes any
    /// more goes, with what was plugged onto it.
    fn engram(&mut self, ui: &mut Ui, vizlet: VizletId, id: EngramId) {
        let Some(document) = self.documents.iter_mut().find(|d| d.vizlet.id() == vizlet) else {
            return;
        };
        let Some(before) = self.library.engram(id).cloned() else {
            return;
        };
        let editor = self.engram_editors.entry(id).or_default();
        let mut engram = before.clone();
        let edge = Edge::of(id, &document.vizlet.graph);
        let renumbered = editor.show(ui, (&mut engram, edge), self.fonts);
        if engram == before {
            return;
        }
        let graph = &document.vizlet.graph;
        let mut edits = Edits {
            items: engram_node::engram_changed(graph, self.library, &before, engram),
            ..Edits::default()
        };
        for done in &renumbered {
            let graph = &mut document.vizlet.graph;
            let changed = synapse_rows::renumber_points(graph, self.library, id, done);
            for synapse in changed {
                edits
                    .items
                    .retain(|item| !matches!(item, Item::Synapse(old) if old.id() == synapse.id()));
                edits.items.push(Item::Synapse(synapse));
            }
            edits.graph_changed = true;
        }
        document.drop_rows_without_engram(self.library, &mut edits);
        self.edits.push((vizlet, edits));
    }

    /// A Synapse's editor (Refactor 25a). What is done to the node there is done on the graph.
    fn synapse(&mut self, ui: &mut Ui, tab: EditorTab, vizlet: VizletId) {
        let Some(document) = self.documents.iter_mut().find(|d| d.vizlet.id() == vizlet) else {
            return;
        };
        let Some(node) = tab.node_on(&document.vizlet.graph) else {
            return;
        };
        let editor = (self.synapse_editors.entry(tab))
            .or_insert_with(|| SynapseEditor::new(self.off_screen.cloned()));
        let parts = (self.devices, self.fonts, self.plugins, self.runtime);
        let (edits, evaluated) = editor.show(ui, (document, node), self.library, parts);
        *self.evaluated += evaluated;
        self.edits.push((vizlet, edits));
    }
}

impl Document {
    /// `vizlet`, just opened, its view where it was left.
    fn new(vizlet: Vizlet, left_at: Option<Place>, off_screen: Option<OffScreen>) -> Document {
        Document {
            vizlet,
            snarl: Snarl::new(),
            selected: Selection::default(),
            press_adds: false,
            box_dragged: None,
            view: GraphView::new(left_at),
            going_to: None,
            naming: None,
            pictures: CortexPictures::new(off_screen.clone()),
            opened: false,
            synapse_ui: SynapseUi::new(off_screen),
            resizing: None,
            titles: HashMap::new(),
            list_drag: None,
            device_ui: DeviceUi::default(),
            second_one: None,
            flow: Flow::default(),
            stack: Stack::default(),
            frames: HashMap::new(),
            nibs: Vec::new(),
            wiring: false,
            cortex_held: None,
        }
    }

    /// Selects a node and brings it into view, at once or when its size is known. The closed Cortex it is in opens,
    /// and stays open.
    fn go_to(&mut self, source: Source) {
        let graph = &mut self.vizlet.graph;
        if let Source::Node(node) = source
            && let Some(id) = graph.closed_cortex_of(node).map(Cortex::id)
        {
            self.opened |= graph.open_cortex(id);
        }
        self.selected.pick(Some(source));
        self.going_to = Some(GoingTo {
            source,
            drawn: None,
        });
    }

    /// Brings the node being gone to into view. `drawn` is where it was drawn just now, and
    /// `fitting` says that the graph is still being fitted. Returns whether the graph must be
    /// drawn again.
    fn bring_into_view(&mut self, drawn: Option<Rect>, fitting: bool) -> bool {
        let Some(going_to) = &mut self.going_to else {
            return false;
        };
        let Some(rect) = drawn else {
            // WHY: every node is drawn on every pass, so this one is no longer on the graph.
            self.going_to = None;
            return false;
        };
        // WHY: egui-snarl learns how big a node is by drawing it, so the first size is wrong.
        let settled = going_to.drawn == Some(rect);
        going_to.drawn = Some(rect);
        if settled && !fitting {
            self.going_to = None;
            self.view.bring_into_view(rect);
        }
        true
    }

    /// Makes what the toolbar was asked for, its name open for typing.
    fn make(&mut self, make: ToMake, library: &mut Library) -> Edits {
        let new = match make {
            ToMake::Node(new) => new,
            ToMake::Cortex => return self.make_cortex(library),
        };
        let at = self.middle();
        let (added, node) = add_node(&mut self.vizlet.graph, new, at, library);
        if let Some(node) = node {
            self.name_new_node(node, library);
        }
        added
    }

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

    /// Takes the wires off pins a Synapse of this Vizlet no longer has, and the Synapse off the Vizlet's list if it
    /// draws nothing now. Returns whether any went.
    fn remove_pin_wires(&mut self, synapse: SynapseId, ports: &[Port]) -> bool {
        let graph = &mut self.vizlet.graph;
        let mut any_went = false;
        for &port in ports {
            any_went |= graph.remove_pin_wires(synapse, port);
        }
        any_went
    }

    /// The graph, a device or a field dropped on it, selecting by a click, and the Delete key, Ctrl+D, Ctrl+C
    /// and Ctrl+V. `copied` is what Copy took, and Paste puts on this graph.
    /// `is_on` is whether the Vizlet is on.
    ///
    /// Only the document in `focused` takes the keys: with two graphs shown, a key press
    /// belongs to the one last clicked.
    fn show(
        &mut self,
        ui: &mut Ui,
        library: &mut Library,
        (devices, fonts, plugins, runtime): (Devices, &SystemFonts, Plugins, &Runtime),
        (focused, is_on, copied): (bool, bool, &mut Option<Copied>),
    ) -> Edits {
        let on_graph = self.vizlet.graph.device_identities();
        let devices = Devices {
            on_graph: &on_graph,
            ..devices
        };
        graph_view::sync(&mut self.snarl, &self.vizlet, library, devices);
        let of = (&self.vizlet, &*library);
        (self.pictures).update(ui, of, (devices, plugins, runtime));
        let apart = Apart::on(&self.vizlet.graph, library, plugins);
        // WHY: a selectable label takes the drag, so a node could not be moved by its header.
        ui.style_mut().interaction.selectable_labels = false;
        let id = ui.make_persistent_id(("vizlet_graph", self.vizlet.id()));
        let widget = SnarlWidget::new().id(id).style(graph_style(ui));
        let vizlet_id = self.vizlet.id();
        // WHY: egui-snarl's own response does not tell whether the pointer is on the graph: it
        // does not count as under the pointer while a node is, and its rectangle is not always in
        // screen space. The area the graph is given is.
        let frame = graph_place::Frame::of(ui);
        let graph_area = frame.graph;
        let pointer = ui.input(|input| input.pointer.interact_pos());
        let to_graph = self.view.to_screen().inverse();
        let front = pointer.map_or(Front::Nothing, |at| self.stack.front_at(to_graph * at));
        let (pressed, origin, modifiers) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.press_origin(),
                input.modifiers,
            )
        });
        let on_nib = |at: Pos2| self.nibs.iter().any(|nib| nib.contains(to_graph * at));
        if pressed {
            self.wiring = origin.is_some_and(on_nib);
            self.press_adds = selection::adds(modifiers);
        }
        let click = Click::of(ui);
        let for_wires = self.wiring || pointer.is_some_and(on_nib);
        // WHY: egui-snarl would select with them, and keep that to itself. It reads them once, before the graph
        // is drawn. On a nib they are for its wires.
        let hidden_modifiers =
            (!for_wires).then(|| ui.input_mut(|input| std::mem::take(&mut input.modifiers)));
        let (down, released) = ui.input(|input| {
            let pointer = &input.pointer;
            (pointer.primary_down(), pointer.primary_released())
        });
        let was_resizing = self.resizing.is_some();
        let pile = self.pile();
        let raised = self.raise_covered(ui, id, &pile);
        let mut viewer = Viewer {
            graph: &mut self.vizlet.graph,
            library,
            devices,
            fonts,
            plugins,
            runtime,
            to_screen: self.view.to_screen(),
            view: &mut self.view,
            area: graph_area,
            nodes: Rect::NOTHING,
            going_to: self.going_to.as_ref().map(|going_to| going_to.source),
            gone_to: None,
            can_paste: copied.is_some(),
            edits: Edits::default(),
            click,
            clicked: None,
            selected: self.selected.all(),
            hidden_modifiers,
            holds_view: self.press_adds && (down || released),
            cortex_dragged: None,
            naming: &mut self.naming,
            vizlet: vizlet_id,
            drawn_in: DrawnIn::Graph(vizlet_id),
            anchors: HashMap::new(),
            zones: HashMap::new(),
            folded_wires: HashMap::new(),
            wire_ends: HashMap::new(),
            synapse_ui: &mut self.synapse_ui,
            resizing: &mut self.resizing,
            titles: &mut self.titles,
            list_drag: &mut self.list_drag,
            device_ui: &mut self.device_ui,
            pictures: &mut self.pictures,
            over_piece: false,
            lines: Vec::new(),
            body_width: 0.0,
            rows_height: None,
            window: &mut self.vizlet.window,
            is_on,
            canvas: None,
            wire_starts: Vec::new(),
            over_frames: Vec::new(),
            stack: Stack::default(),
            on_frames: pile.on_frames(),
            front,
            drawing: None,
            bar: Rect::NOTHING,
            frames: &mut self.frames,
            nibs: Vec::new(),
            wiring: self.wiring,
            graph_id: id,
        };
        let mut graph_ui = ui.new_child(egui::UiBuilder::new().max_rect(graph_area));
        graph_ui.set_clip_rect(graph_area.intersect(ui.clip_rect()));
        let response = widget.show(&mut self.snarl, &mut viewer, &mut graph_ui);
        if let Some(frame) = raised {
            stack::end_raise(ui, frame);
        }
        if let Some(canvas) = &viewer.canvas {
            let wires = (canvas.wires, viewer.over_frames.as_slice());
            (self.flow).draw(ui, &canvas.painter, wires, &viewer.wire_starts);
        }
        let pointer = ui.input(|input| input.pointer.interact_pos());
        let on_graph = pointer.is_some_and(|pos| graph_area.contains(pos));
        let clicked = viewer.clicked;
        let cortex_dragged = viewer.cortex_dragged;
        let nodes = viewer.nodes;
        let gone_to = viewer.gone_to;
        self.stack = viewer.stack;
        self.nibs = viewer.nibs;
        if let Some((Source::Cortex(cortex), _)) = cortex_dragged {
            self.cortex_held = Some(cortex);
        }
        if ui.input(|input| !input.pointer.primary_down()) {
            self.wiring = false;
            self.cortex_held = None;
        }
        let mut edits = viewer.edits;
        edits.graph_changed |= std::mem::take(&mut self.opened);
        if let Some(click) = click
            && on_graph
            && self.select_by(click, clicked)
        {
            // WHY: the outline is drawn with the nodes, before this, so the graph is drawn once more to show it.
            ui.ctx().request_repaint();
        }
        self.drag_box(ui, &response, graph_area);
        let fitting = self.view.nodes_drawn(nodes);
        if self.bring_into_view(gone_to, fitting) || fitting {
            ui.ctx().request_repaint();
        }
        self.view.controls(ui, id, &frame);
        let resized = was_resizing || self.resizing.is_some();
        if self.take_moves(cortex_dragged, resized) {
            edits.graph_changed = true;
            ui.ctx().request_repaint();
        }
        paint_dragged(ui.ctx());
        let released = ui.input(|input| input.pointer.any_released());
        // WHY: asked first, as `take_payload` clears what is dragged also when it is a card.
        let is_input = egui::DragAndDrop::has_payload_of_type::<DraggedInput>(ui.ctx());
        let dropped = (on_graph && released && is_input)
            .then(|| egui::DragAndDrop::take_payload::<DraggedInput>(ui.ctx()))
            .flatten();
        if let Some(DraggedInput::Signal { .. }) = dropped.as_deref() {
            edits.merge(Edits::refused(SIGNAL_GOES_ON_A_ROW.to_owned()));
        } else if let (Some(input), Some(pos)) = (dropped, pointer) {
            let at = self.to_graph(pos);
            let added = self.vizlet.graph.add_node(input.node_kind(), at, library);
            edits.merge(Edits::from_result(added.map(|_| ())));
        }
        if let Some((card, pos)) = card_dropped(ui, graph_area) {
            edits.card = Some((card, self.to_graph(pos)));
        }
        let takes_keys =
            focused && self.second_one.is_none() && ui.memory(|memory| memory.focused().is_none());
        let delete = takes_keys
            && ui
                .input(|input| input.key_pressed(Key::Delete) || input.key_pressed(Key::Backspace));
        if delete {
            edits.merge(self.delete_selected(library));
        }
        if let Some(source) = edits.remove.take() {
            edits.merge(remove::from_graph(
                &mut self.vizlet.graph,
                library,
                &[source],
            ));
        }
        let asked = (edits.duplicate.take(), takes_keys);
        edits.merge(self.duplicate_asked(ui, library, asked));
        let asked = (edits.copy.take(), takes_keys);
        edits.merge(self.copy_asked(ui, library, asked, copied));
        let asked = (edits.paste.take(), takes_keys);
        edits.merge(self.paste_asked(ui, (library, devices.table), asked, copied.as_ref()));
        // WHY: the × takes a node off, and the click on it selects the node.
        self.drop_gone_from_selection();
        self.ask_about_second_one(ui, library, &mut edits);
        if edits.graph_changed || !edits.items.is_empty() {
            self.drop_rows_without_engram(library, &mut edits);
            self.settle_where_met(&apart, library, plugins, &mut edits);
        }
        edits
    }

    /// Does what follows where two nodes have met on a Synapse since `apart`, and adds what changed to
    /// `edits` (D110).
    fn settle_where_met(
        &mut self,
        apart: &Apart,
        library: &mut Library,
        plugins: Plugins,
        edits: &mut Edits,
    ) {
        let graph = &mut self.vizlet.graph;
        edits.graph_changed |= apart.fold_where_met(graph, library);
        let changed = apart.fill_where_met(graph, library, plugins);
        // WHY: the history's switch is on the graph.
        edits.graph_changed |= !changed.is_empty();
        edits.keep_newest(changed.into_iter().map(Item::Synapse).collect());
    }

    /// Asks what to do with a Kinesis or a Glia dropped on a Synapse that has one, and does it
    /// once answered.
    fn ask_about_second_one(&mut self, ui: &Ui, library: &mut Library, edits: &mut Edits) {
        if let Some(second) = edits.second_one.take() {
            self.second_one = Some(second);
        }
        let Some(second) = self.second_one else {
            return;
        };
        let Some(yes) = second.ask(ui, &self.vizlet.graph, library) else {
            return;
        };
        self.second_one = None;
        let size = synapse_rows::vizlet_size(self.vizlet.window.size);
        edits.merge(second.answered(yes, &mut self.vizlet.graph, library, size));
        // WHY: the graph was drawn before the answer.
        ui.ctx().request_repaint();
    }

    /// Puts `item`, edited in its settings, into the library, with what follows from that on the graph.
    /// Returns everything changed, to be saved.
    fn keep_settings(&mut self, item: Item, library: &mut Library) -> Vec<Item> {
        if let Item::Vizlet(after) = &item {
            self.vizlet = after.clone();
            library.insert_vizlet(after.clone());
            return vec![item];
        }
        let mut items = Vec::new();
        if let Item::Synapse(after) = &item {
            let before = library
                .synapse(after.id())
                .expect("an edited Synapse came from the library");
            if self.remove_pin_wires(after.id(), &node_panel::removed_ports(before, after)) {
                library.insert_vizlet(self.vizlet.clone());
                items.push(Item::Vizlet(self.vizlet.clone()));
            }
        }
        let engram_before = match &item {
            Item::Engram(after) => library.engram(after.id()).cloned(),
            _ => None,
        };
        let kinesis_before = match &item {
            Item::Kinesis(after) => library.kinesis(after.id()).cloned(),
            _ => None,
        };
        if let (Some(before), Item::Kinesis(after)) = (kinesis_before, &item) {
            let size = synapse_rows::vizlet_size(self.vizlet.window.size);
            let graph = &self.vizlet.graph;
            let changed = kinesis_node::save_kinesis(graph, library, &before, after.clone(), size);
            items.extend(changed);
        } else {
            insert_item(library, item.clone());
            items.push(item);
        }
        if let Some(before) = engram_before {
            let graph = &self.vizlet.graph;
            let cleared = synapse_rows::clear_canvas_on_shape_change(graph, library, &before);
            items.extend(cleared.into_iter().map(Item::Synapse));
        }
        // WHY: an Engram input removed here takes its rows with it, as × on its notch does.
        let mut rows = Edits::default();
        self.drop_rows_without_engram(library, &mut rows);
        if rows.graph_changed {
            library.insert_vizlet(self.vizlet.clone());
            items.retain(|item| {
                let replaced = |id| {
                    rows.items
                        .iter()
                        .any(|new| matches!(new, Item::Synapse(new) if new.id() == id))
                };
                match item {
                    Item::Synapse(old) => !replaced(old.id()),
                    Item::Vizlet(_) => false,
                    _ => true,
                }
            });
            items.extend(rows.items);
            items.push(Item::Vizlet(self.vizlet.clone()));
        }
        items
    }

    /// Takes off every Synapse row whose Engram has left it, with what was plugged onto it, and
    /// adds the Synapses changed to `edits`: nothing stays wired to a row that is not shown.
    fn drop_rows_without_engram(&mut self, library: &mut Library, edits: &mut Edits) {
        let changed = synapse_rows::drop_rows_without_engram(&mut self.vizlet.graph, library);
        if changed.is_empty() {
            return;
        }
        // WHY: an earlier copy of a Synapse in the same edits would be saved over the new one.
        edits.items.retain(|item| {
            !matches!(item, Item::Synapse(old) if changed.iter().any(|new| new.id() == old.id()))
        });
        edits.items.extend(changed.into_iter().map(Item::Synapse));
        edits.graph_changed = true;
    }

    /// Removes the selected nodes from this Vizlet, and those of a selected Cortex, as their × does.
    fn delete_selected(&mut self, library: &Library) -> Edits {
        let selected = self.selected.all();
        self.selected.pick(None);
        remove::from_graph(&mut self.vizlet.graph, library, &selected)
    }

    /// The middle of what the graph area last showed, in graph space.
    fn middle(&self) -> GraphPosition {
        let area = self.view.area();
        let center = if area.is_positive() {
            area.center()
        } else {
            Pos2::ZERO
        };
        self.to_graph(center)
    }

    fn to_graph(&self, screen: egui::Pos2) -> GraphPosition {
        let pos = self.view.to_screen().inverse() * screen;
        GraphPosition { x: pos.x, y: pos.y }
    }
}

/// Paints the piece or the button being dragged at the pointer.
fn paint_dragged(context: &egui::Context) {
    let Some(at) = context.input(|input| input.pointer.hover_pos()) else {
        return;
    };
    if let Some(dragged) = egui::DragAndDrop::payload::<DraggedPiece>(context) {
        pieces::paint_dragged(context, at, &dragged.label, dragged.nib);
    } else if let Some(dragged) = egui::DragAndDrop::payload::<DraggedItem>(context) {
        pieces::paint_dragged(context, at, &dragged.label, dragged.nib);
    } else if let Some(dragged) = egui::DragAndDrop::payload::<DraggedCopy>(context) {
        pieces::paint_dragged(context, at, &dragged.label, dragged.nib);
    } else if let Some(dragged) = egui::DragAndDrop::payload::<DraggedInput>(context)
        && let DraggedInput::Signal { kind, label, .. } = &*dragged
    {
        pieces::paint_dragged(context, at, label, graph_view::signal_nib(*kind));
    }
}

/// Hands the piece `pin` to the pointer, which drags it.
fn take_piece(context: &egui::Context, snarl: &Snarl<GraphNode>, pin: OutPinId) {
    let Some(piece) = graph_view::piece(snarl, pin) else {
        return;
    };
    let shown = &snarl[pin.node].outputs[pin.output];
    let dragged = DraggedPiece {
        piece,
        label: shown.label.clone(),
        nib: shown.nib,
    };
    egui::DragAndDrop::set_payload(context, dragged);
}

/// Said when a Signal is let go on the graph beside its editor.
const SIGNAL_GOES_ON_A_ROW: &str = "a Signal goes onto a row of a Synapse";

/// Whether a Signal or a value is being dragged.
fn carries_value(context: &egui::Context) -> bool {
    let input = egui::DragAndDrop::payload::<DraggedInput>(context);
    let is_signal = input.is_some_and(|input| matches!(*input, DraggedInput::Signal { .. }));
    is_signal
        || egui::DragAndDrop::payload::<DraggedPiece>(context)
            .is_some_and(|piece| matches!(piece.nib, Nib::Value(_)))
}

/// Whether a button is being dragged.
fn carries_button(context: &egui::Context) -> bool {
    carries(context, starvizion_model::ValueType::Boolean)
}

/// Whether an axis, or another number, is being dragged.
fn carries_axis(context: &egui::Context) -> bool {
    carries(context, starvizion_model::ValueType::Number)
}

/// Whether a Signal or a value of type `value` is being dragged.
fn carries(context: &egui::Context, value: starvizion_model::ValueType) -> bool {
    let nib = Nib::Value(value);
    let input = egui::DragAndDrop::payload::<DraggedInput>(context);
    let is_signal = input.is_some_and(|input| {
        matches!(*input, DraggedInput::Signal { kind, .. } if graph_view::signal_nib(kind) == nib)
    });
    is_signal
        || egui::DragAndDrop::payload::<DraggedPiece>(context).is_some_and(|piece| piece.nib == nib)
}

/// The Selected Node panel for one node of `vizlet`'s graph. Returns the node's Synapse, Engram,
/// Kinesis or Glia if it was edited, not yet in the library; for a plugin's node, the Vizlet
/// with its graph changed.
fn edit_node(
    ui: &mut Ui,
    (vizlet, node): (&Vizlet, NodeId),
    library: &Library,
    (signals, names, fonts): (&SignalTable, &mut DeviceNames, &SystemFonts),
    ((synapse_check, synapse_ui), plugins): ((&mut CheckCache, &mut SynapseUi), Plugins),
) -> Option<Item> {
    let graph = &vizlet.graph;
    let kind = &graph.node(node)?.kind;
    let size = synapse_rows::vizlet_size(vizlet.window.size);
    match kind {
        NodeKind::Device(device) => {
            let feeds = node_panel::fed_by_signals(graph, node, library);
            let lines = graph.lines_to_match(node);
            let waiting = lines.iter().filter(|(_, line)| line.now.is_none());
            let on_graph = graph.device_identities();
            let known = (signals, names, on_graph.as_slice());
            node_panel::device(ui, device, &feeds, waiting.count(), known);
            None
        }
        NodeKind::Plugin(before) => {
            let mut after = before.clone();
            let place = plugin_node::rows_place(vizlet.id(), node).with("panel");
            node_panel::plugin(ui, &mut after, plugins.get(&before.plugin), place);
            if after == *before {
                return None;
            }
            // WHY: a plugin's node is all in the graph, so the Vizlet is what changed.
            let mut changed = vizlet.clone();
            *changed.graph.plugin_mut(node)? = after;
            Some(Item::Vizlet(changed))
        }
        NodeKind::Synapse(item) => {
            let Some(before) = library.synapse(*item) else {
                return missing_item(ui, graph, node, library);
            };
            let mut synapse = before.clone();
            let kinesis_before = synapse_rows::kinesis_on(graph, node, library);
            let mut kinesis = kinesis_before.cloned();
            let glia = synapse_rows::glia_on(graph, node, library);
            let fields = node_panel::fields_reaching(graph, node, library);
            let taken = node_panel::properties_taken(graph, node, library);
            let read = plugins::inputs_of(graph, node, plugins);
            let check = synapse_check.check(before, fields, read);
            let plugged = (kinesis.as_mut(), glia);
            let copies = synapse_ui.errors_of((graph, library, plugins), node).copies;
            node_panel::synapse(ui, &mut synapse, plugged, (check, &copies), &taken, size);
            // WHY: only a click on Fit / Pixels changes the Kinesis, and one click changes one
            // thing.
            if kinesis.as_ref() != kinesis_before {
                return kinesis.map(Item::Kinesis);
            }
            (synapse != *before).then_some(Item::Synapse(synapse))
        }
        NodeKind::Engram(item) => {
            let Some(before) = library.engram(*item) else {
                return missing_item(ui, graph, node, library);
            };
            let mut engram = before.clone();
            let used_by = node_panel::fed_by(graph, node, library);
            let edge = Edge::of(*item, graph);
            node_panel::engram(ui, &mut engram, (&used_by, edge), fonts);
            (engram != *before).then_some(Item::Engram(engram))
        }
        NodeKind::Kinesis(item) => {
            let Some(before) = library.kinesis(*item) else {
                return missing_item(ui, graph, node, library);
            };
            let mut kinesis = before.clone();
            let used_by: Vec<String> = graph
                .synapses_of_kinesis(node)
                .map(|synapse| graph.label(synapse, library))
                .collect();
            node_panel::kinesis(ui, &mut kinesis, &used_by, size);
            (kinesis != *before).then_some(Item::Kinesis(kinesis))
        }
        NodeKind::Glia(item) => {
            let Some(before) = library.glia(*item) else {
                return missing_item(ui, graph, node, library);
            };
            let mut glia = before.clone();
            let used_by: Vec<String> = graph
                .synapses_of_glia(node)
                .map(|synapse| graph.label(synapse, library))
                .collect();
            node_panel::glia(ui, &mut glia, &used_by);
            (glia != *before).then_some(Item::Glia(glia))
        }
    }
}

/// A node whose Synapse, Engram, Kinesis or Glia was not loaded: there is nothing to edit.
fn missing_item(ui: &mut Ui, graph: &Graph, node: NodeId, library: &Library) -> Option<Item> {
    ui.weak(format!(
        "{} is not in the User Library.",
        graph.label(node, library)
    ));
    None
}

/// Puts an edited Synapse, Engram, Kinesis or Glia into the library in place of its old copy.
fn insert_item(library: &mut Library, item: Item) {
    match item {
        Item::Synapse(synapse) => library.insert_synapse(synapse),
        Item::Engram(engram) => library.insert_engram(engram),
        Item::Kinesis(kinesis) => library.insert_kinesis(kinesis),
        Item::Glia(glia) => library.insert_glia(glia),
        Item::Vizlet(vizlet) => library.insert_vizlet(vizlet),
    }
}

/// Whether the two are the same item, perhaps with other settings.
fn is_same(one: &Item, other: &Item) -> bool {
    match (one, other) {
        (Item::Synapse(one), Item::Synapse(other)) => one.id() == other.id(),
        (Item::Engram(one), Item::Engram(other)) => one.id() == other.id(),
        (Item::Kinesis(one), Item::Kinesis(other)) => one.id() == other.id(),
        (Item::Glia(one), Item::Glia(other)) => one.id() == other.id(),
        (Item::Vizlet(one), Item::Vizlet(other)) => one.id() == other.id(),
        _ => false,
    }
}

/// What one frame's edits did.
#[derive(Default)]
struct Edits {
    graph_changed: bool,
    /// A control on the Vizlet node changed its window settings.
    window_changed: bool,
    /// The On/Off button on the Vizlet node was clicked: the Vizlet is to be on, or off.
    turn: Option<bool>,
    /// New Synapses, Engrams, Kineses and Glias, already in the library, to be saved.
    items: Vec<Item>,
    refused: Option<String>,
    /// A Kinesis or a Glia was dropped on a Synapse that has one.
    second_one: Option<SecondOne>,
    /// A card from the Library was dropped here.
    card: Option<(SavedSummary, GraphPosition)>,
    /// What to do next, about an edit that was not refused.
    hint: Option<String>,
    /// What the × or Delete took off the graph, to be said.
    removed: Option<String>,
    /// The × of this node or closed Cortex was clicked.
    remove: Option<Source>,
    /// Names typed in place, to be given to what they name.
    renamed: Vec<(NameOf, String)>,
    /// Icons picked on the nodes of devices.
    icons: Vec<(NodeId, DeviceIcon)>,
    /// Devices the user said are the same one on another port, as they were and as they are.
    moved: Vec<(DeviceIdentity, DeviceIdentity)>,
    /// Edit was clicked on this Engram's node: its tab is to open.
    open_engram: Option<EngramId>,
    /// The editor of this Synapse was asked for: its tab is to open.
    open_synapse: Option<SynapseId>,
    /// Duplicate was picked in the menu of this node or Cortex.
    duplicate: Option<Source>,
    /// Copy was picked in the menu of this node or Cortex.
    copy: Option<Source>,
    /// Paste was picked in the graph's menu, opened here.
    paste: Option<GraphPosition>,
    /// Save to Library was picked in the menu of this node or Cortex.
    save: Option<ToSave>,
}

impl Edits {
    fn merge(&mut self, other: Edits) {
        self.graph_changed |= other.graph_changed;
        self.window_changed |= other.window_changed;
        self.items.extend(other.items);
        self.renamed.extend(other.renamed);
        self.icons.extend(other.icons);
        self.moved.extend(other.moved);
        if other.turn.is_some() {
            self.turn = other.turn;
        }
        if other.second_one.is_some() {
            self.second_one = other.second_one;
        }
        if other.card.is_some() {
            self.card = other.card;
        }
        if other.refused.is_some() {
            self.refused = other.refused;
        }
        if other.hint.is_some() {
            self.hint = other.hint;
        }
        if other.removed.is_some() {
            self.removed = other.removed;
        }
        if other.remove.is_some() {
            self.remove = other.remove;
        }
        if other.open_engram.is_some() {
            self.open_engram = other.open_engram;
        }
        if other.open_synapse.is_some() {
            self.open_synapse = other.open_synapse;
        }
        if other.duplicate.is_some() {
            self.duplicate = other.duplicate;
        }
        if other.copy.is_some() {
            self.copy = other.copy;
        }
        if other.paste.is_some() {
            self.paste = other.paste;
        }
        if other.save.is_some() {
            self.save = other.save;
        }
    }

    /// Adds `items`, each in the place of an earlier copy of the same one, which would be saved over it.
    fn keep_newest(&mut self, items: Vec<Item>) {
        for item in items {
            self.items.retain(|old| !is_same(old, &item));
            self.items.push(item);
        }
    }

    /// Adds `other`, with its items as [`Edits::keep_newest`] does.
    fn merge_newest(&mut self, mut other: Edits) {
        let items = std::mem::take(&mut other.items);
        self.merge(other);
        self.keep_newest(items);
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

/// The toolbar's buttons that add a node, greyed while no graph is in focus. Returns what to add.
fn make_buttons(ui: &mut Ui, picked: Option<usize>) -> Option<ToMake> {
    let on_graph = picked.is_some();
    let mut make = None;
    let words = egui::Label::new(RichText::new("Add to the graph:").weak());
    // WHY: with little room it goes on the next line whole. It would be cut up into letters otherwise.
    ui.add_enabled(on_graph, words.extend());
    for (new, label) in [
        (NewNode::Engram, "+ Engram"),
        (NewNode::Synapse, "+ Synapse"),
        (NewNode::Glia, "+ Glia"),
        (NewNode::Kinesis, "+ Kinesis"),
    ] {
        if ui.add_enabled(on_graph, egui::Button::new(label)).clicked() {
            make = Some(ToMake::Node(new));
        }
    }
    let label = match picked {
        Some(picked) if picked > 1 => format!("Make Cortex ({picked})"),
        _ => "Make Cortex".to_owned(),
    };
    let button = ui.add_enabled(on_graph, egui::Button::new(label));
    if button.on_hover_text(cortex::MAKE_HINT).clicked() {
        make = Some(ToMake::Cortex);
    }
    make
}

/// Why the last edit was refused, until it is dismissed.
fn show_refusal(ui: &mut Ui, refused: &mut Option<String>) {
    let Some(message) = refused.as_ref() else {
        return;
    };
    ui.separator();
    ui.colored_label(ui.visuals().warn_fg_color, format!("⚠ {message}"));
    dismiss(ui, refused);
}

/// As [`show_refusal`], for what went well: nothing about it is a warning.
fn show_done(ui: &mut Ui, done: &mut Option<String>) {
    let Some(message) = done.as_ref() else {
        return;
    };
    ui.separator();
    ui.label(message);
    dismiss(ui, done);
}

/// The × that takes a message above the graph away.
fn dismiss(ui: &mut Ui, message: &mut Option<String>) {
    if ui.small_button("×").on_hover_text("Dismiss").clicked() {
        *message = None;
    }
}

/// The window of a new Vizlet, of this size and at `position`.
pub fn new_window(size: WindowSize, position: WindowPosition) -> WindowSettings {
    WindowSettings {
        size,
        position,
        always_on_top: true,
        click_through: false,
        locked: false,
        overlay: true,
        capture_window: false,
        capture_background: CaptureBackground::Transparent,
        open_at_start: false,
        outline: true,
        transition: Transition::default(),
    }
}

/// A new Vizlet with an empty graph and the default window at `at`, named "New Vizlet 1", or the
/// lowest number no Vizlet in the library has (`docs/ui-layout.md`, Document Tabs and the Graph).
fn new_vizlet(library: &Library, at: WindowPosition) -> Vizlet {
    let size = WindowSize::new(NEW_SIZE.x, NEW_SIZE.y).expect("a new window's size is valid");
    // WHY: the author comes from Global Settings, which do not exist yet.
    Vizlet::new(&new_vizlet_name(library), "", new_window(size, at))
}

fn new_vizlet_name(library: &Library) -> String {
    (1..)
        .map(|n| format!("New Vizlet {n}"))
        .find(|name| library.is_free_for_a_vizlet(name))
        .expect("an unbounded range always yields an unused name")
}

/// Adds a new, empty node as the mockup's toolbar does.
fn add_node(
    graph: &mut Graph,
    new: NewNode,
    at: GraphPosition,
    library: &mut Library,
) -> (Edits, Option<NodeId>) {
    add_part(graph, &new_part(new), at, library)
}

/// An empty Synapse, Kinesis or Glia, or an orange circle.
pub fn new_part(new: NewNode) -> Part {
    match new {
        NewNode::Synapse => Part::Synapse(Synapse::new("New Synapse")),
        NewNode::Engram => {
            let circle = Preset::named("Circle").expect("the shape picker has a Circle");
            Part::Engram(new_engram(&name_from_shape(circle.name()), circle))
        }
        NewNode::Kinesis => Part::Kinesis(Kinesis::new("New Kinesis")),
        NewNode::Glia => Part::Glia(Glia::new("New Glia")),
    }
}

/// What a new Engram of the shape `preset` is called.
fn name_from_shape(preset: &str) -> String {
    format!("New {preset}")
}

/// The name `before`, an Engram, gets with the shape `preset`, while it still has the name of its shape, numbered
/// or not: "New Circle 2" becomes "New Text canvas" (D110). `None` for one the user named.
fn name_of_new_shape(
    before: &Engram,
    preset: &Preset,
    graph: &Graph,
    library: &Library,
) -> Option<String> {
    let number = before
        .name
        .strip_prefix(&name_from_shape(before.preset()))?;
    let is_number = |text: &str| text.parse::<u32>().is_ok();
    let from_shape = number.is_empty() || number.strip_prefix(' ').is_some_and(is_number);
    if !from_shape || before.preset() == preset.name() {
        return None;
    }
    let base = name_from_shape(preset.name());
    let is_engram = |kind: &NodeKind| matches!(kind, NodeKind::Engram(_));
    Some(free_node_name(&base, graph, library, is_engram))
}

/// Puts a copy of `part` in the library and on the graph at `at`, numbered if a node of its kind
/// in this graph has its name; a plugin's node goes on the graph only. Returns the edits and the
/// node, if it was added.
fn add_part(
    graph: &mut Graph,
    part: &Part,
    at: GraphPosition,
    library: &mut Library,
) -> (Edits, Option<NodeId>) {
    let kind = std::mem::discriminant(&part.node_kind());
    let same_kind = |other: &NodeKind| std::mem::discriminant(other) == kind;
    let part = part.copy(&free_node_name(part.name(), graph, library, same_kind));
    let kind = part.node_kind();
    // WHY: a plugin's node holds all of it, and keeps its plugin's name, so it has no item and
    // is not numbered.
    let item = part.into_item();
    if let Some(item) = &item {
        insert_item(library, item.clone());
    }
    let added = graph.add_node(kind, at, library);
    let node = added.as_ref().ok().copied();
    let mut edits = Edits::from_result(added.map(|_| ()));
    edits.items.extend(item);
    (edits, node)
}

/// The card from the Library let go over `area`, and where on the screen.
fn card_dropped(ui: &Ui, area: Rect) -> Option<(SavedSummary, Pos2)> {
    let (pointer, released) =
        ui.input(|input| (input.pointer.interact_pos(), input.pointer.any_released()));
    let pos = pointer.filter(|&pos| released && area.contains(pos))?;
    // WHY: looked at first, as `take_payload` clears what is dragged also when it is no card.
    let card = egui::DragAndDrop::payload::<SavedSummary>(ui.ctx())?;
    egui::DragAndDrop::clear_payload(ui.ctx());
    Some(((*card).clone(), pos))
}

/// `base`, numbered if a node of the same kind in `graph` has that name.
fn free_node_name(
    base: &str,
    graph: &Graph,
    library: &Library,
    same_kind: impl Fn(&NodeKind) -> bool,
) -> String {
    let taken: Vec<String> = graph
        .nodes()
        .iter()
        .filter(|node| same_kind(&node.kind))
        .map(|node| graph.label(node.id, library))
        .collect();
    free_name(base, &taken)
}

/// Gives what a piece's name is the name of (D43) the name `typed`. Returns the item changed, to
/// be saved, already in the library; a device's or a Signal's name goes into
/// `names`. A blank name takes theirs away, so a Signal is called `Axis1` again and a device by
/// its model, and renames nothing else.
fn rename(
    of: &NameOf,
    typed: &str,
    graph: &Graph,
    library: &mut Library,
    (signals, names): (&SignalTable, &mut DeviceNames),
) -> Option<Item> {
    let name = typed.trim();
    let item = match of {
        NameOf::Signal(node, kind, number) => {
            let device = named_device(graph, *node, signals, names)?;
            tracing::info!(to = %name, "Signal renamed on its piece");
            names.set_signal_name(&device, *kind, *number, signals, name.to_owned());
            return None;
        }
        NameOf::Item(node) => {
            if graph.device(*node).is_some() {
                let device = named_device(graph, *node, signals, names)?;
                tracing::info!(to = %name, "device renamed on its node");
                names.set_device_name(&device, signals, name.to_owned());
                return None;
            }
            if name.is_empty() {
                return None;
            }
            let renamed = |old: &mut String| (old != name).then(|| name.clone_into(old));
            match &graph.node(*node)?.kind {
                NodeKind::Device(_) | NodeKind::Plugin(_) => return None,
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
                NodeKind::Kinesis(id) => {
                    let mut kinesis = library.kinesis(*id)?.clone();
                    renamed(&mut kinesis.name)?;
                    Item::Kinesis(kinesis)
                }
                NodeKind::Glia(id) => {
                    let mut glia = library.glia(*id)?.clone();
                    renamed(&mut glia.name)?;
                    Item::Glia(glia)
                }
            }
        }
        // WHY: the editor renames the Vizlet, as from its tab, and a Cortex before this is reached.
        NameOf::Vizlet | NameOf::Cortex(_) => return None,
    };
    tracing::info!(to = %name, "renamed on its piece");
    insert_item(library, item.clone());
    Some(item)
}

/// The device at `node` as the user's names have it; `None` for one that is not theirs to name.
fn named_device(
    graph: &Graph,
    node: NodeId,
    signals: &SignalTable,
    names: &DeviceNames,
) -> Option<DeviceIdentity> {
    let on_graph = graph.device_identities();
    let devices = Devices {
        names,
        table: signals,
        on_graph: &on_graph,
    };
    devices.known_as(graph.device(node)?).cloned()
}

/// The Synapse of the node `node`.
fn synapse_at<'a>(graph: &Graph, library: &'a Library, node: NodeId) -> Option<&'a Synapse> {
    match graph.node(node)?.kind {
        NodeKind::Synapse(id) => library.synapse(id),
        _ => None,
    }
}

/// An orange Engram of a shape in the shape picker.
pub fn new_engram(name: &str, preset: &Preset) -> Engram {
    let orange = Rgba::opaque(0xFF, 0x71, 0x00);
    Engram::new(name, preset, Look::solid(orange))
}

/// What can be dropped on a slot, a socket or a row.
enum Dropped {
    Piece(Arc<DraggedPiece>),
    Input(Arc<DraggedInput>),
    /// A button of a plugin's item, which goes into the Canvas formula (D72).
    Item(Arc<DraggedItem>),
    /// A piece of the StarCalc area, which goes into a row's formula.
    Formula(starcalc_area::Piece),
}

/// Takes what is being dragged, if it is a piece, a Signal or a plugin's item; anything else is
/// left being dragged.
///
/// WHY: egui's `take_payload` clears the payload even when it is of another type, so asking for
/// a piece first threw away a dragged Signal, and no Signal plugged in by drag and drop.
fn take_dropped(context: &egui::Context) -> Option<Dropped> {
    if egui::DragAndDrop::has_payload_of_type::<DraggedPiece>(context) {
        egui::DragAndDrop::take_payload::<DraggedPiece>(context).map(Dropped::Piece)
    } else if egui::DragAndDrop::has_payload_of_type::<DraggedInput>(context) {
        egui::DragAndDrop::take_payload::<DraggedInput>(context).map(Dropped::Input)
    } else if egui::DragAndDrop::has_payload_of_type::<DraggedItem>(context) {
        egui::DragAndDrop::take_payload::<DraggedItem>(context).map(Dropped::Item)
    } else {
        starcalc_area::take_dragged(context).map(Dropped::Formula)
    }
}

/// What renaming the title of `shown` renames: its device, its own item, or the Vizlet.
fn title_name_of(shown: &GraphNode) -> NameOf {
    match shown.source {
        Source::Vizlet => NameOf::Vizlet,
        Source::Node(node) => NameOf::Item(node),
        Source::Cortex(cortex) => NameOf::Cortex(cortex),
    }
}

/// The field the row at place `row` of the shown Synapse node `node` drives.
fn row_field(snarl: &Snarl<GraphNode>, node: egui_snarl::NodeId, row: usize) -> Option<String> {
    let view = snarl.get_node(node)?.synapse.as_ref()?;
    Some(view.rows.get(row)?.row.field.clone())
}

/// Gives the Synapse at `node` a new Object pin for the Engram or drawing from `from`, and plugs
/// it in (D43). A refused piece leaves the Synapse as it was.
fn add_pin(graph: &mut Graph, library: &mut Library, from: Endpoint, node: NodeId) -> Edits {
    let Some(NodeKind::Synapse(item)) = graph.node(node).map(|node| node.kind.clone()) else {
        return Edits::refused("only a Synapse has sockets".to_owned());
    };
    let Some(before) = library.synapse(item).cloned() else {
        return Edits::refused(GraphError::MissingItem(graph.label(node, library)).to_string());
    };
    match graph.output_type(from, library) {
        Ok(PinType::Object) => {}
        Ok(other) => return Edits::refused(synapse_rows::where_it_goes(other).to_owned()),
        Err(error) => return Edits::refused(error.to_string()),
    }
    let mut synapse = before.clone();
    let to = Endpoint {
        node,
        port: Port::Pin(synapse.add_object()),
    };
    library.insert_synapse(synapse.clone());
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

/// Where the nodes of a Vizlet are drawn. A Synapse can be on its graph and in its own editor at
/// once, so the ids of what is on it go by this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DrawnIn {
    Graph(VizletId),
    SynapseEditor(VizletId),
}

impl Hash for DrawnIn {
    /// On the graph as the Vizlet's id alone.
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            DrawnIn::Graph(vizlet) => vizlet.hash(state),
            DrawnIn::SynapseEditor(vizlet) => ("synapse_editor", vizlet).hash(state),
        }
    }
}

/// The id of the On/Off button on the Vizlet node of `vizlet`.
#[cfg(test)]
pub fn on_off_id(vizlet: VizletId) -> Id {
    window_controls::on_off_id(Id::unique(("window_controls", vizlet)))
}

/// Draws the nodes and turns wiring gestures into model edits.
struct Viewer<'a> {
    graph: &'a mut Graph,
    library: &'a mut Library,
    devices: Devices<'a>,
    /// The fonts a Text can be drawn in.
    fonts: &'a SystemFonts,
    /// The plugins, whose nodes show their items live.
    plugins: Plugins<'a>,
    /// The Vizlets that are on as they last ran, for what a Canvas row gives now.
    runtime: &'a Runtime,
    to_screen: TSTransform,
    /// The view the graph is drawn in, and the area on screen it is drawn on.
    view: &'a mut GraphView,
    area: Rect,
    /// Around every node drawn so far this frame, in graph space.
    nodes: Rect,
    /// The node to bring into view, and where it was drawn this frame, in graph space.
    going_to: Option<Source>,
    gone_to: Option<Rect>,
    /// Something was copied.
    can_paste: bool,
    edits: Edits,
    /// The click there was this frame.
    click: Option<Click>,
    /// The topmost node or Cortex it was on.
    clicked: Option<Source>,
    /// What to outline as selected.
    selected: Vec<Source>,
    /// The keys held, kept from egui-snarl until it draws the graph.
    hidden_modifiers: Option<egui::Modifiers>,
    /// What the mouse does now is not for the view.
    holds_view: bool,
    /// The Cortex dragged by its title bar this frame, and how far, in graph space.
    cortex_dragged: Option<(Source, egui::Vec2)>,
    /// The name being typed in place, if any.
    naming: &'a mut Option<Naming>,
    /// The Vizlet shown.
    vizlet: VizletId,
    /// Where, which keeps the ids of its pieces apart from those in another place.
    drawn_in: DrawnIn,
    /// Where each pin of a Synapse or a device was drawn this frame by the half it is in.
    anchors: HashMap<(egui_snarl::NodeId, Side, usize), Pos2>,
    /// Where the drop zones of Synapses were drawn this frame.
    zones: HashMap<InPinId, Rect>,
    /// Where the wires of the buttons start whose rows are folded away on a device's node, by their
    /// outputs drawn so far this frame.
    folded_wires: HashMap<OutPinId, Pos2>,
    /// Where the wires to each input drawn so far this frame end.
    wire_ends: HashMap<InPinId, Pos2>,
    /// What the Synapse nodes keep between frames.
    synapse_ui: &'a mut SynapseUi,
    /// A node being resized by an edge or a corner.
    resizing: &'a mut Option<Resizing>,
    /// How wide each node's title bar needs to be, as last drawn.
    titles: &'a mut HashMap<Source, f32>,
    /// A line of a list being dragged into its place.
    list_drag: &'a mut Option<ListDrag>,
    /// What the devices' nodes keep between frames.
    device_ui: &'a mut DeviceUi,
    /// The pictures on the closed Cortexes.
    pictures: &'a mut CortexPictures,
    /// The pointer is on a piece or a slot of the node being drawn.
    over_piece: bool,
    /// The lines of that list drawn this frame, top first, in graph space.
    lines: Vec<(Piece, Rect)>,
    /// How wide what the Synapse node being drawn holds is.
    body_width: f32,
    /// How tall the resized node being drawn has to be for its title and rows.
    rows_height: Option<f32>,
    /// The Vizlet's window settings, which the controls on its node change.
    window: &'a mut WindowSettings,
    /// The Vizlet is on: its window is open.
    is_on: bool,
    /// What the graph is painted with, once its background is drawn.
    canvas: Option<Canvas>,
    /// Where the wires start, of the outputs drawn so far this frame.
    wire_starts: Vec<WireStart>,
    /// The places the wires show again, over the frames of the open Cortexes drawn so far this frame.
    over_frames: Vec<OverFrame>,
    /// The nodes and the frames of open Cortexes drawn so far this frame, back to front.
    stack: Stack,
    /// The nodes that lay on the frame of an open Cortex as last drawn, those in it among them, and which.
    on_frames: HashMap<egui_snarl::NodeId, CortexId>,
    /// What is in front under the pointer, as last drawn, which says what takes what is let go.
    front: Front,
    /// The node being drawn.
    drawing: Option<egui_snarl::NodeId>,
    /// The title bar of the node drawn last, in graph space.
    bar: Rect,
    /// Each node's frame as last drawn, from the node's corner.
    frames: &'a mut HashMap<Source, Rect>,
    /// Where the nibs that start a wire were drawn this frame, in graph space.
    nibs: Vec<Rect>,
    /// A wire is being dragged from a nib.
    wiring: bool,
    /// The id the graph is drawn with.
    graph_id: Id,
}

impl Viewer<'_> {
    /// The Vizlet's size, as formulas read it.
    fn size(&self) -> VizletSize {
        synapse_rows::vizlet_size(self.window.size)
    }

    /// How large the Synapse at `model` is, as it is drawn now, and the Vizlet.
    fn sizes_of(&self, model: NodeId) -> Sizes {
        let vizlet = self.window.size;
        match synapse_at(self.graph, self.library, model) {
            Some(synapse) => Sizes::of(synapse, vizlet, self.runtime.area(self.vizlet, model)),
            None => vizlet.into(),
        }
    }

    /// The id of the piece or name field at `field`: the same every frame, and apart from
    /// another graph's.
    fn id(&self, what: &str, field: NameField) -> Id {
        Id::unique((what, self.drawn_in, field))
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
        if let NameOf::Item(node) | NameOf::Signal(node, ..) = of
            && self.is_missing(node)
        {
            self.edits.hint = Some(device_match::NOT_YOURS_TO_NAME.to_owned());
            return;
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
            NameOf::Signal(node, kind, number) => match self.graph.node(*node).map(|n| &n.kind) {
                Some(NodeKind::Device(device)) => self
                    .devices
                    .signal_name(device, *kind, *number)
                    .map_or_else(
                        || self.devices.piece_name(device, *kind, *number),
                        str::to_owned,
                    ),
                _ => String::new(),
            },
            NameOf::Item(node) => match self.graph.node(*node).map(|node| &node.kind) {
                Some(NodeKind::Device(device)) => self.devices.title(device),
                _ => self.graph.label(*node, self.library),
            },
            NameOf::Cortex(id) => (self.graph.cortex(*id))
                .map(|cortex| cortex.name.clone())
                .unwrap_or_default(),
            NameOf::Vizlet => self
                .library
                .vizlet(self.vizlet)
                .map(|vizlet| vizlet.name.clone())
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

    /// The field for the name being typed on a title bar.
    fn type_title(&mut self, ui: &mut Ui, field: NameField) {
        let id = self.id("name_field", field);
        let naming = self.naming.as_mut().expect("a name is being typed here");
        let output = egui::TextEdit::singleline(&mut naming.text)
            .id(id)
            .desired_width(TITLE_FIELD_WIDTH)
            .show(ui);
        self.typed(ui, field, output);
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
            Some(Unwire::Wire(wire)) => {
                self.graph.unplug(wire);
                Ok(())
            }
            Some(Unwire::Layer(node)) => {
                self.graph.remove_layer(node);
                Ok(())
            }
            Some(Unwire::Signal { node, input }) => {
                self.unplug_signal(node, input);
                return;
            }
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
        let edit = graph_view::drop_edit(snarl, piece, to);
        let node = graph_view::node_fed(snarl, to);
        if let Piece::Output(from) = piece
            && !matches!(
                edit,
                DropEdit::Attach { .. } | DropEdit::Kinesis { .. } | DropEdit::Glia { .. }
            )
            && let Some(reason) = kinesis_node::refusal(self.graph, from, node)
                .or_else(|| glia_node::refusal(self.graph, from, node))
        {
            return Edits::refused(reason.to_owned());
        }
        if let Piece::Output(from) = piece
            && self.graph.output_type(from, self.library) == Ok(PinType::Plugin)
            && !matches!(
                edit,
                DropEdit::Attach { .. }
                    | DropEdit::Plug {
                        to: Endpoint {
                            port: Port::Plugin,
                            ..
                        },
                        ..
                    }
            )
        {
            return Edits::refused(synapse_rows::where_it_goes(PinType::Plugin).to_owned());
        }
        match edit {
            DropEdit::Kinesis { from, node } => {
                kinesis_node::plug(self.graph, self.library, from, node)
            }
            DropEdit::Glia { from, node } => glia_node::plug(self.graph, self.library, from, node),
            DropEdit::Plug { from, to } => {
                Edits::from_result(self.graph.plug(from, to, self.library).map(|_| ()))
            }
            DropEdit::Attach { from, node } => self.attach((from, label), node),
            DropEdit::Swap { from, node, input } => self.swap_signal((node, input), from, label),
            DropEdit::Size { name, node, row } => self.drop_size(snarl, name, (to.node, node), row),
            DropEdit::Row { from, node, row } => {
                let Some(field) = row_field(snarl, to.node, row) else {
                    return Edits::refused("that row is gone".to_owned());
                };
                match synapse_rows::plug_row(self.graph, self.library, (node, &field), from, label)
                {
                    Ok(synapse) => Edits {
                        graph_changed: true,
                        items: vec![Item::Synapse(synapse)],
                        ..Edits::default()
                    },
                    Err(reason) => Edits::refused(reason),
                }
            }
            DropEdit::WhenPressed { from, node } => {
                self.plug_when_pressed(node, &[(from, label.to_owned())])
            }
            DropEdit::Buttons {
                device,
                group,
                node,
            } => {
                let buttons = self.buttons_of(device, group);
                self.plug_when_pressed(node, &buttons)
            }
            DropEdit::Layer(node) => Edits::from_result(self.graph.add_layer(node, self.library)),
            DropEdit::Refuse(reason) => Edits::refused(reason.to_owned()),
        }
    }

    /// Attaches the piece at `from`, called `label`, let go on the drop zone of the Synapse at `node`, in the
    /// place its kind has there (D102). A button goes onto WHEN PRESSED, as anywhere beside the rows, and an axis
    /// gets a receptor (D112).
    fn attach(&mut self, (from, label): (Endpoint, &str), node: NodeId) -> Edits {
        match self.graph.output_type(from, self.library) {
            Ok(PinType::Object) => add_pin(self.graph, self.library, from, node),
            Ok(PinType::Kinesis) => kinesis_node::plug(self.graph, self.library, from, node),
            Ok(PinType::Glia) => glia_node::plug(self.graph, self.library, from, node),
            Ok(PinType::Plugin) => {
                let to = Endpoint {
                    node,
                    port: Port::Plugin,
                };
                Edits::from_result(self.graph.plug(from, to, self.library).map(|_| ()))
            }
            Ok(PinType::Value(starvizion_model::ValueType::Boolean)) => {
                self.plug_when_pressed(node, &[(from, label.to_owned())])
            }
            Ok(PinType::Value(starvizion_model::ValueType::Number)) => {
                self.attach_axis(node, from, label)
            }
            Ok(value @ PinType::Value(_)) => {
                Edits::refused(synapse_rows::where_it_goes(value).to_owned())
            }
            Err(error) => Edits::refused(error.to_string()),
        }
    }

    /// Writes the Vizlet size `name`, its number let go on the row at place `row` of the Synapse
    /// shown as `shown`, into that row's formula.
    fn drop_size(
        &mut self,
        snarl: &Snarl<GraphNode>,
        name: &str,
        (shown, node): (egui_snarl::NodeId, NodeId),
        row: usize,
    ) -> Edits {
        let view = snarl[shown].synapse.as_ref();
        let row = view.and_then(|view| view.rows.get(row));
        let (Some(row), Some(synapse)) = (row, synapse_at(self.graph, self.library, node)) else {
            return Edits::refused("that row is gone".to_owned());
        };
        let mut synapse = synapse.clone();
        if let Err(reason) = synapse_rows::drop_size(&mut synapse, &row.row, name) {
            return Edits::refused(reason);
        }
        self.library.insert_synapse(synapse.clone());
        Edits {
            items: vec![Item::Synapse(synapse)],
            ..Edits::default()
        }
    }

    /// Plugs a plugin or a device's Signal dragged from Input sources into `to`. The plugin's node, or
    /// the device's if it is not on the graph yet, goes left of the node it feeds, and goes again if the
    /// drop is refused. A device is refused: it has many Signals, and nothing says which one is meant.
    fn drop_input(&mut self, snarl: &Snarl<GraphNode>, input: &DraggedInput, to: InPinId) -> Edits {
        self.plug_input(snarl, (input, to), |viewer, from, label| {
            viewer.drop_piece(snarl, Piece::Output(from), label, to)
        })
    }

    /// Gives `plug` the output of what was dragged from Input sources onto `to`, its node put on the graph if it
    /// is not there and taken off again if `plug` refuses.
    fn plug_input(
        &mut self,
        snarl: &Snarl<GraphNode>,
        (input, to): (&DraggedInput, InPinId),
        plug: impl FnOnce(&mut Self, Endpoint, &str) -> Edits,
    ) -> Edits {
        let (known, port, label) = match input {
            DraggedInput::Device(_) => {
                return Edits::refused(device_node::DEVICE_GOES_ON_THE_GRAPH.to_owned());
            }
            DraggedInput::Plugin(plugin) => (None, Port::Fixed, &plugin.name),
            DraggedInput::Signal {
                device,
                kind,
                number,
                label,
            } => {
                let known = devices::node_of(self.graph, &device.device, self.devices.table);
                (known, Port::Signal(*kind, *number), label)
            }
        };
        let added = match known {
            Some(_) => None,
            None => match self.add_left_of(snarl, to.node, input.node_kind()) {
                Ok(node) => Some(node),
                Err(error) => return Edits::refused(error.to_string()),
            },
        };
        let node = known.or(added).expect("it is there or was just added");
        let edits = plug(self, Endpoint { node, port }, label);
        if edits.refused.is_some()
            && let Some(node) = added
        {
            self.graph
                .remove_node(node)
                .expect("the node was just added");
        }
        edits
    }

    /// Puts `piece` of the StarCalc area into the formula of the row `to`, and opens that to show it. Only
    /// in a Synapse's editor: the pieces of an Engram's are not a Synapse's.
    fn drop_formula(
        &mut self,
        snarl: &Snarl<GraphNode>,
        piece: &starcalc_area::Piece,
        to: InPinId,
    ) -> Edits {
        let shown = &snarl[to.node];
        let row = shown.inputs[to.input].row.and_then(|at| {
            let view = shown.synapse.as_ref()?;
            Some(&view.rows.get(at)?.row)
        });
        let in_editor = matches!(self.drawn_in, DrawnIn::SynapseEditor(_));
        let (Some(row), Source::Node(model), true) = (row, shown.source, in_editor) else {
            return Edits::refused("this goes into a formula, on a row or in the text".to_owned());
        };
        let mut put = Ok(());
        self.edit_synapse(model, |synapse| {
            put = synapse_rows::put_piece(synapse, row, piece);
        });
        match put {
            Ok(()) => {
                self.synapse_ui.open(model, &row.field);
                Edits::default()
            }
            Err(reason) => Edits::refused(reason),
        }
    }

    /// Adds a node of `kind` left of the one shown as `fed`, lower than any it would cover exactly.
    fn add_left_of(
        &mut self,
        snarl: &Snarl<GraphNode>,
        fed: egui_snarl::NodeId,
        kind: NodeKind,
    ) -> Result<NodeId, GraphError> {
        let target = snarl
            .get_node_info(fed)
            .expect("the pin dropped on is on a shown node")
            .pos;
        // WHY: a device's node is the wider one.
        let left = match kind {
            NodeKind::Device(_) => 340.0,
            _ => 220.0,
        };
        let mut at = GraphPosition {
            x: target.x - left,
            y: target.y,
        };
        while (self.graph.nodes().iter()).any(|node| node.position == at) {
            at.y += 40.0;
        }
        self.graph.add_node(kind, at, self.library)
    }

    /// Plugs in whatever was dragged and let go over `body`, the slot or socket of `to`.
    fn take_drop(&mut self, body: &Response, snarl: &Snarl<GraphNode>, to: InPinId) {
        let released = body.ctx.input(|input| input.pointer.any_released());
        if self.pointer_on(body)
            && released
            && let Some(dropped) = take_dropped(&body.ctx)
        {
            self.drop(snarl, dropped, to);
        }
    }

    /// A Signal or a value let go on a Synapse but not on one of its rows. A button goes onto WHEN PRESSED
    /// (D99). Anything else is refused, saying where
    /// it goes, rather than left as a loose Signal node on top of the Synapse. Its rows, slots and
    /// sockets were drawn before this and took what was let go over them. A Synapse showing only
    /// its rows in use shows every row again, so there is somewhere to drop it.
    fn drop_off_row(
        &mut self,
        ui: &Ui,
        snarl: &Snarl<GraphNode>,
        node: egui_snarl::NodeId,
        rect: Rect,
    ) {
        let shown = &snarl[node];
        let Some(view) = &shown.synapse else {
            return;
        };
        let released = ui.input(|input| input.pointer.any_released());
        let pointer = ui.input(|input| input.pointer.interact_pos());
        // WHY: `rect` is in graph space, the pointer in screen space.
        let over = self.drawing_in_front()
            && pointer.is_some_and(|pos| rect.contains(self.to_screen.inverse() * pos));
        if released && over && egui::DragAndDrop::has_payload_of_type::<DraggedItem>(ui.ctx()) {
            egui::DragAndDrop::clear_payload(ui.ctx());
            self.edits.merge(Edits::refused(ITEM_GOES.to_owned()));
            return;
        }
        let value = egui::DragAndDrop::has_payload_of_type::<DraggedInput>(ui.ctx())
            || carries_value(ui.ctx());
        if !(released && over && value) {
            return;
        }
        if carries_button(ui.ctx())
            && let Some(button) = when_pressed_box::pin(shown, node)
        {
            if let Some(dropped) = take_dropped(ui.ctx()) {
                self.drop(snarl, dropped, button);
            }
            return;
        }
        let dropped = egui::DragAndDrop::take_payload::<DraggedInput>(ui.ctx());
        egui::DragAndDrop::clear_payload(ui.ctx());
        if let Some(DraggedInput::Device(_)) = dropped.as_deref() {
            let reason = device_node::DEVICE_GOES_ON_THE_GRAPH.to_owned();
            self.edits.merge(Edits::refused(reason));
            return;
        }
        if let Some(DraggedInput::Plugin(_)) = dropped.as_deref() {
            let reason = synapse_rows::where_it_goes(PinType::Plugin).to_owned();
            self.edits.merge(Edits::refused(reason));
            return;
        }
        if view.has_engram
            && view.rows_view == RowsView::Filled
            && let Source::Node(node) = shown.source
        {
            self.set_rows_view(node, RowsView::All);
            self.edits.merge(Edits::refused(format!(
                "every row of {} shows again: drop it on the row it should drive",
                shown.title
            )));
            return;
        }
        let message = if view.has_engram {
            let rows: Vec<&str> = view
                .rows
                .iter()
                // WHY: what it draws is the likelier wish than its own size and place.
                .filter(|row| row.row.list.is_none() && !row.row.is_area())
                .take(3)
                .map(|row| row.row.label.as_str())
                .collect();
            format!(
                "a Signal or a value goes onto one of {}'s rows, such as {}",
                shown.title,
                rows.join(", ")
            )
        } else {
            format!(
                "{} has nothing to change yet: drop an Engram on it first, then the Signal or \
                 value on one of its rows",
                shown.title
            )
        };
        self.edits.merge(Edits::refused(message));
    }

    /// Plugs what was dropped into `to`.
    fn drop(&mut self, snarl: &Snarl<GraphNode>, dropped: Dropped, to: InPinId) {
        let edits = match dropped {
            Dropped::Piece(dragged) => self.drop_piece(snarl, dragged.piece, &dragged.label, to),
            Dropped::Input(input) => self.drop_input(snarl, &input, to),
            Dropped::Item(item) => {
                self.drop_item(snarl, &item, to);
                return;
            }
            Dropped::Formula(piece) => self.drop_formula(snarl, &piece, to),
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

impl Viewer<'_> {
    /// The Vizlet node's window controls: On/Off, which is the app's to do, the switches (Always on top,
    /// Click-through, Locked, Open when StarVizion starts, Show outline) and the size and position boxes.
    /// A change goes into the Vizlet's window settings at once, to be saved, shown in the Vizlet Window tab
    /// and given to its window.
    fn window_controls(&mut self, ui: &mut Ui) {
        let row = Id::unique(("window_controls", self.vizlet));
        let done = window_controls::show(ui, row, self.window, self.is_on);
        self.edits.window_changed |= done.changed;
        if done.turn.is_some() {
            self.edits.turn = done.turn;
        }
    }

    /// The Vizlet node's width and height boxes, under its last slot.
    fn size_boxes(&mut self, ui: &mut Ui) {
        let row = Id::unique(("window_controls", self.vizlet));
        ui.horizontal(|ui| {
            for number in window_controls::Number::SIZE {
                if window_controls::number_box(ui, row, number, self.window) {
                    self.edits.window_changed = true;
                }
            }
        });
    }

    /// A slot or socket: its name box, with the hole cut in, takes drops and, when a piece is
    /// plugged in, pulls it off when dragged; × on a Synapse's slot removes it. A line of a list
    /// is dragged into order instead, and × unplugs it.
    /// `width` is the slot's width across, × left out; infinite to fit its name.
    fn slot(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        pin_id: InPinId,
        width: f32,
    ) -> PieceLook {
        let pin = &snarl.in_pin(pin_id);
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
        let (body, look) =
            pieces::show_within(ui, id, &graph_pin.label, graph_pin.nib, state, width);
        let body = with_hint(body, cortex_box::hint(node, Ok(pin.id)));
        self.over_piece |= self.pointer_on(&body);
        self.take_drop(&body, snarl, pin.id);
        let is_line = state == PinState::Plugged && matches!(graph_pin.role, PinRole::Layer(_));
        if is_line {
            self.list_line(ui, snarl, pin, &body);
        } else if state == PinState::Plugged && body.drag_started() {
            self.pull_off(ui.ctx(), snarl, pin);
        }
        if body.clicked()
            && let Some(of) = graph_pin.name_of.clone()
        {
            self.start_naming(field, of);
        }
        if let (Source::Node(node), PinRole::Port(Port::Pin(id))) = (source, graph_pin.role)
            && ui.small_button("×").on_hover_text("Remove").clicked()
        {
            self.remove_slot(node, id);
        }
        let unplug = match graph_pin.role {
            PinRole::Port(Port::Kinesis) => Some("Unplug this Kinesis"),
            PinRole::Port(Port::Glia) => Some("Unplug this Glia"),
            _ => None,
        };
        if let Some(tip) = unplug
            && state == PinState::Plugged
            && ui.small_button("×").on_hover_text(tip).clicked()
        {
            self.unwire(snarl, pin.id);
        }
        if is_line && ui.small_button("×").on_hover_text("Unplug").clicked() {
            self.unwire(snarl, pin.id);
        }
        if matches!(graph_pin.role, PinRole::Plugin(_))
            && state == PinState::Plugged
            && ui
                .small_button("×")
                .on_hover_text("Unplug this plugin")
                .clicked()
        {
            self.unwire(snarl, pin.id);
        }
        look
    }
}

impl Viewer<'_> {
    /// What [`SnarlViewer::show_input`] draws: the slot or socket, or for a collapsed node
    /// nothing, and where its pin is.
    fn input_look(&mut self, pin: &InPin, ui: &mut Ui, snarl: &Snarl<GraphNode>) -> PieceLook {
        if self.is_collapsed(&snarl[pin.id.node]) {
            return self.collapsed_pin(snarl, pin.id.node, Side::In, pin.id.input);
        }
        let node = &snarl[pin.id.node];
        if node.synapse.is_some() {
            if node.inputs[pin.id.input].role == PinRole::Body {
                self.synapse_body(ui, snarl, pin.id.node);
            }
            return self.placed_pin(snarl, pin.id.node, Side::In, pin.id.input);
        }
        if node.kind == Kind::Cortex {
            return self.box_input(ui, snarl, pin.id);
        }
        let is_line = matches!(node.inputs[pin.id.input].role, PinRole::Layer(_));
        let mut width = self.inner_width(ui, node);
        if is_line && !pin.remotes.is_empty() {
            width -= synapse_node::remove_width(ui);
        }
        if node.source == Source::Vizlet && pin.id.input == 0 {
            // WHY: the first slot is always there (the socket, when there are no layers), so the
            // controls drawn with it stay just under the title however many layers there are.
            return ui
                .vertical(|ui| {
                    self.window_controls(ui);
                    let look = ui
                        .horizontal(|ui| self.slot(ui, snarl, pin.id, width))
                        .inner;
                    if pin.id.input + 1 == snarl[pin.id.node].inputs.len() {
                        self.size_boxes(ui);
                    }
                    look
                })
                .inner;
        }
        if node.source == Source::Vizlet && pin.id.input + 1 == node.inputs.len() {
            // WHY: the last slot is always there (the socket), so the size boxes drawn with it
            // stay at the bottom, below every layer.
            return ui
                .vertical(|ui| {
                    let look = ui
                        .horizontal(|ui| self.slot(ui, snarl, pin.id, width))
                        .inner;
                    self.size_boxes(ui);
                    look
                })
                .inner;
        }
        ui.horizontal(|ui| self.slot(ui, snarl, pin.id, width))
            .inner
    }

    /// A piece: its name box with the nib sticking out, which, dragged by the name, takes the
    /// piece to drop on a slot or socket; clicked, its name is typed in place.
    ///
    /// A name that would make the piece wider than `most` is cut short.
    fn output_piece(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        pin: OutPinId,
        most: f32,
    ) -> PieceLook {
        let graph_pin = &snarl[pin.node].outputs[pin.output];
        let field = NameField::Piece(pin);
        if self.naming_at(field) {
            let id = self.id("name_field", field);
            let naming = self.naming.as_mut().expect("a name is being typed here");
            let (output, look) =
                pieces::show_field(ui, &mut naming.text, id, graph_pin.nib, PinState::Piece);
            self.typed(ui, field, output);
            return look;
        }
        let id = self.id("piece", field);
        let (body, look) = {
            let (label, nib) = (&graph_pin.label, graph_pin.nib);
            let width = if most.is_finite() {
                pieces::natural_width(ui, label).min(most)
            } else {
                most
            };
            pieces::show_within(ui, id, label, nib, PinState::Piece, width)
        };
        let body = with_hint(body, cortex_box::hint(&snarl[pin.node], Err(pin)));
        self.over_piece |= self.pointer_on(&body);
        if body.clicked()
            && let Some(of) = graph_pin.name_of.clone()
        {
            self.start_naming(field, of);
            return look;
        }
        if body.drag_started() {
            take_piece(ui.ctx(), snarl, pin);
        }
        look
    }
}

impl Viewer<'_> {
    /// Draws the output `pin`, or says where its node drew it.
    fn output_look(&mut self, pin: &OutPin, ui: &mut Ui, snarl: &Snarl<GraphNode>) -> PieceLook {
        let node = &snarl[pin.id.node];
        if self.is_collapsed(node) {
            return self.collapsed_pin(snarl, pin.id.node, Side::Out, pin.id.output);
        }
        if node.synapse.is_some() {
            return self.placed_pin(snarl, pin.id.node, Side::Out, pin.id.output);
        }
        if node.kind == Kind::Device {
            if node.outputs[pin.id.output].role == PinRole::Body {
                self.device_body(ui, snarl, pin.id.node);
            }
            if let Some(&start) = self.folded_wires.get(&pin.id) {
                let nib = node.outputs[pin.id.output].nib;
                // WHY: hidden, so that a drag there takes the piece that stands for them all.
                return PieceLook::hidden(nib, start);
            }
            return self.placed_pin(snarl, pin.id.node, Side::Out, pin.id.output);
        }
        if node.source == Source::Vizlet {
            // WHY: the size rows, drawn with the last slot, put the Vizlet's outputs there.
            let nib = node.outputs[pin.id.output].nib;
            return match self.anchors.get(&(pin.id.node, Side::Out, pin.id.output)) {
                Some(&anchor) => PieceLook::at(nib, anchor),
                None => PieceLook::hidden(nib, ui.min_rect().center()),
            };
        }
        if node.kind == Kind::Engram {
            return self.engram_body(ui, snarl, pin.id);
        }
        if node.kind == Kind::Kinesis {
            return self.kinesis_body(ui, snarl, pin.id);
        }
        if node.kind == Kind::Glia {
            return self.glia_body(ui, snarl, pin.id);
        }
        if node.kind == Kind::Plugin {
            return self.plugin_piece(ui, snarl, pin.id);
        }
        if node.kind == Kind::Cortex {
            return self.box_output(ui, snarl, pin.id);
        }
        let most = self.inner_width(ui, node);
        self.output_piece(ui, snarl, pin.id, most)
    }

    /// The inputs whose wires lie on the one from `from` to `to`, that one's included: those of the buttons folded
    /// away in the same place that end in the same place.
    fn drawn_as_one(
        &self,
        snarl: &Snarl<GraphNode>,
        (from, to): (OutPinId, InPinId),
    ) -> Vec<InPinId> {
        let Some(start) = self.folded_wires.get(&from) else {
            return vec![to];
        };
        let end = self.wire_ends.get(&to);
        let same = snarl.wires().filter(|(other, into)| {
            let is_from_there =
                other.node == from.node && self.folded_wires.get(other) == Some(start);
            is_from_there && into.node == to.node && self.wire_ends.get(into) == end
        });
        same.map(|(_, into)| into).collect()
    }

    /// Whether what comes out of `node` at `output` is a Signal, and one that is there now.
    fn signal_of(&self, node: &GraphNode, output: usize) -> Signal {
        let Some(id) = cortex_box::node_behind(node, output) else {
            return Signal::No;
        };
        match self.graph.node(id).map(|node| &node.kind) {
            Some(NodeKind::Device(device)) if self.devices.is_connected(device) => Signal::Live,
            Some(NodeKind::Device(_)) => Signal::Quiet,
            Some(NodeKind::Plugin(_)) => Signal::Live,
            _ => Signal::No,
        }
    }
}

impl SnarlViewer<GraphNode> for Viewer<'_> {
    fn title(&mut self, node: &GraphNode) -> String {
        node.title.clone()
    }

    /// Asked first for each node, so it says which node is being drawn.
    fn node_frame(
        &mut self,
        default: egui::Frame,
        node: egui_snarl::NodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        snarl: &Snarl<GraphNode>,
    ) -> egui::Frame {
        self.frame_under(node, snarl);
        self.drawing = Some(node);
        self.over_piece = false;
        default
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
        let (source, kind) = (shown.source, shown.kind);
        // WHY: the title bar's left, before the collapse arrow at its start.
        let left = ui.min_rect().left();
        self.widen_title(ui, shown, left);
        self.collapse_arrow(ui, snarl, node);
        let shown = &snarl[node];
        let width = self.node_width(shown).unwrap_or(0.0);
        let field = NameField::Title(source);
        if self.naming_at(field) {
            self.type_title(ui, field);
        } else {
            let of = title_name_of(shown);
            let text = RichText::new(&shown.title).strong().color(Color32::WHITE);
            let label = egui::Label::new(text).sense(egui::Sense::click());
            let mark_width = shown
                .mark
                .as_deref()
                .map(|mark| device_match::mark_width(ui, mark));
            let title = if kind == Kind::Device {
                // WHY: what a device calls itself can be long, and must not widen its node.
                ui.scope(|ui| {
                    ui.set_max_width(width - device_node::BESIDE_TITLE - mark_width.unwrap_or(0.0));
                    ui.add(label.truncate())
                })
                .inner
            } else {
                ui.add(label)
            };
            let title = title.on_hover_text("Double-click to rename");
            if self.has_menu(kind) {
                // WHY: the name takes the clicks on it, so the node's own menu does not open there.
                title.context_menu(|ui| self.menu(ui, source));
            }
            if title.clicked() && self.click.is_some_and(|click| click.adds) {
                self.clicked = Some(source);
            }
            if title.double_clicked() {
                self.start_naming(field, of);
            }
        }
        ui.add_space(KIND_GAP);
        ui.label(kind_tag(kind, ui));
        if kind == Kind::Device
            && let Some(mark) = &shown.mark
        {
            device_match::mark(ui, kind, mark);
        }
        if let Source::Cortex(id) = source {
            if let Some(mark) = &shown.mark {
                device_match::mark(ui, kind, mark);
            }
            self.expand_button(ui, id);
        }
        let button = self.edit_synapse_button(ui, &snarl[node], left);
        self.edit_engram_button(ui, &snarl[node]);
        self.remove_button(ui, &snarl[node]);
        let collapsed = self.is_collapsed(&snarl[node]);
        if collapse::header_piece(&snarl[node], collapsed).is_some() {
            self.draw_piece(ui, snarl, node, (left, button));
        } else if kind != Kind::Device {
            // WHY: a device's name is cut to fit its node, so it never holds the node wide.
            let needed = ui.min_rect().right().min(ui.cursor().min.x) - left - button;
            self.title_needs(ui, source, needed);
        }
        let bar = ui.min_rect().with_min_x(left);
        self.bar = bar;
        self.double_click_on_bar(ui, (node, &snarl[node]), bar);
    }

    fn has_node_menu(&mut self, node: &GraphNode) -> bool {
        self.has_menu(node.kind)
    }

    fn show_node_menu(
        &mut self,
        node: egui_snarl::NodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        ui: &mut Ui,
        snarl: &mut Snarl<GraphNode>,
    ) {
        self.menu(ui, snarl[node].source);
    }

    fn has_graph_menu(&mut self, _pos: Pos2, _snarl: &mut Snarl<GraphNode>) -> bool {
        self.has_paste_menu()
    }

    fn show_graph_menu(&mut self, pos: Pos2, ui: &mut Ui, _snarl: &mut Snarl<GraphNode>) {
        self.paste_menu(ui, GraphPosition { x: pos.x, y: pos.y });
    }

    fn has_node_style(
        &mut self,
        node: egui_snarl::NodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        snarl: &Snarl<GraphNode>,
    ) -> bool {
        // WHY: a collapsed node draws none of its pins, which would each add the space too.
        snarl[node].synapse.is_some()
            || matches!(snarl[node].kind, Kind::Device | Kind::Plugin)
            || self.is_collapsed(&snarl[node])
    }

    /// A Synapse's node, a device's and a plugin's are drawn by one pin each, and their other pins take no
    /// room: no space between pins, or each would add some under them.
    fn apply_node_style(
        &mut self,
        style: &mut egui::Style,
        _node: egui_snarl::NodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        _snarl: &Snarl<GraphNode>,
    ) {
        style.spacing.item_spacing.y = 0.0;
    }

    fn inputs(&mut self, node: &GraphNode) -> usize {
        node.inputs.len()
    }

    /// A slot or socket; on a Synapse, its first input draws the node and the rest are where that
    /// put them. On the Vizlet node, the first draws the window controls above
    /// itself.
    fn show_input(
        &mut self,
        pin: &InPin,
        ui: &mut Ui,
        snarl: &mut Snarl<GraphNode>,
    ) -> impl SnarlPin + 'static {
        let look = self.input_look(pin, ui, snarl);
        self.wire_ends.insert(pin.id, look.anchor);
        if !look.hidden {
            self.nibs.push(look.nib_rect());
        }
        look
    }

    fn outputs(&mut self, node: &GraphNode) -> usize {
        node.outputs.len()
    }

    /// A piece: its name box with the nib sticking out, which, dragged by the name, takes the piece
    /// to drop on a slot or socket. On a Synapse, it is where the title bar put it.
    fn show_output(
        &mut self,
        pin: &OutPin,
        ui: &mut Ui,
        snarl: &mut Snarl<GraphNode>,
    ) -> impl SnarlPin + 'static {
        let look = self.output_look(pin, ui, snarl);
        if !look.hidden {
            self.nibs.push(look.nib_rect());
        }
        // WHY: a collapsed node's wires start at its edge, those of a folded group at its line, and the
        // dashes run from there.
        let is_folded = self.folded_wires.contains_key(&pin.id);
        if !look.hidden || is_folded || self.is_collapsed(&snarl[pin.id.node]) {
            self.wire_starts.push(WireStart {
                at: look.anchor,
                nib: look.nib,
                signal: self.signal_of(&snarl[pin.id.node], pin.id.output),
            });
        }
        look
    }

    /// The summary line, and the room that makes a resized node as tall as it was made.
    fn has_footer(&mut self, node: &GraphNode) -> bool {
        let has_lines = has_summary(node) || node.kind == Kind::Cortex;
        (has_lines || node.size.height.is_some()) && !self.is_collapsed(node)
    }

    fn show_footer(
        &mut self,
        node: egui_snarl::NodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        ui: &mut Ui,
        snarl: &mut Snarl<GraphNode>,
    ) {
        if let Some(summary) = &snarl[node].summary
            && has_summary(&snarl[node])
        {
            ui.weak(RichText::new(summary).small());
        }
        if let Source::Cortex(id) = snarl[node].source {
            self.box_footer(ui, &snarl[node], id);
        }
        if let Some(info) = snarl.get_node_info(node) {
            let rows = ui.max_rect().top() + ui.min_rect().height() - info.pos.y;
            self.rows_height = Some(rows);
            node_resize::heighten(ui, info.pos, info.value.size.height);
        }
    }

    /// A wire dragged from a nib and let go on a slot or socket plugs that piece in.
    fn connect(&mut self, from: &OutPin, to: &InPin, snarl: &mut Snarl<GraphNode>) {
        // WHY: egui-snarl takes the last pin under the pointer, also one a node in front covers.
        if !self.in_front(to.id.node) {
            return;
        }
        let Some(piece) = graph_view::piece(snarl, from.id) else {
            return;
        };
        let label = snarl[from.id.node].outputs[from.id.output].label.clone();
        let edits = self.drop_piece(snarl, piece, &label, to.id);
        self.edits.merge(edits);
    }

    /// Takes a wire off, or, where one is drawn for a folded group of buttons, all that it stands for.
    fn disconnect(&mut self, from: &OutPin, to: &InPin, snarl: &mut Snarl<GraphNode>) {
        let before = std::mem::take(&mut self.edits);
        for to in self.drawn_as_one(snarl, (from.id, to.id)) {
            self.unwire(snarl, to);
        }
        // WHY: a Synapse that lost many buttons is saved once.
        let edits = std::mem::replace(&mut self.edits, before);
        self.edits.merge_newest(edits);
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

    fn draw_background(
        &mut self,
        background: Option<&BackgroundPattern>,
        viewport: &Rect,
        snarl_style: &SnarlStyle,
        style: &egui::Style,
        painter: &Painter,
        _snarl: &Snarl<GraphNode>,
    ) {
        if let Some(modifiers) = self.hidden_modifiers.take() {
            painter.ctx().input_mut(|input| input.modifiers = modifiers);
        }
        if let Some(background) = background {
            background.draw(viewport, snarl_style, style, painter);
        }
        self.canvas = Some(Canvas {
            painter: painter.clone(),
            style: Arc::new(style.clone()),
            wires: wires::mark(painter),
        });
    }

    fn current_transform(&mut self, to_global: &mut TSTransform, _snarl: &mut Snarl<GraphNode>) {
        let at = if self.holds_view {
            self.view.to_screen()
        } else {
            *to_global
        };
        *to_global = self.view.draw_at(at, self.area);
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
        self.nodes = self.nodes.union(rect);
        self.stack.push(node, rect);
        if self.going_to == Some(snarl[node].source) {
            self.gone_to = Some(rect);
        }
        #[cfg(test)]
        ui.data_mut(|data| {
            let id = Id::unique(("node_frame", self.vizlet, snarl[node].source));
            data.insert_temp(id, rect);
        });
        let source = snarl[node].source;
        let collapsed = self.is_collapsed(&snarl[node]);
        self.keep_frame(ui, snarl, node, rect);
        if !collapsed {
            self.resize_grips(ui, node, rect, snarl);
        }
        self.drag_line(ui, source, rect);
        self.double_click_on_body(ui, (node, source), rect);
        let opened = if collapsed {
            self.open_on_drop(ui, &snarl[node], rect)
        } else {
            self.open_box_on_drop(ui, &snarl[node], rect)
        };
        if !opened {
            self.drop_off_row(ui, snarl, node, rect);
            self.refuse_on_kinesis(ui, &snarl[node], rect);
            self.refuse_on_glia(ui, &snarl[node], rect);
            self.take_device(ui, &snarl[node], rect);
        }
        self.note_click(ui, node, source, rect);
        self.outline_selected(ui.painter(), source, rect);
    }
}

/// `body`, which says `hint` when it is pointed at, if there is one.
fn with_hint(body: Response, hint: Option<&str>) -> Response {
    match hint {
        Some(hint) => body.on_hover_text(hint),
        None => body,
    }
}

/// Whether the summary of `node` is a line under it.
fn has_summary(node: &GraphNode) -> bool {
    // WHY: an Engram's own body says it, where the section it sums up is folded.
    node.summary.is_some() && node.kind != Kind::Engram
}

fn graph_style(ui: &Ui) -> SnarlStyle {
    let canvas = theme::palette(ui.ctx()).canvas;
    SnarlStyle {
        collapsible: Some(false),
        // WHY: a pin's name box is the piece, nib and hole included (D43), so nothing is set
        // aside beside it for a pin shape.
        pin_placement: Some(PinPlacement::Outside { margin: 0.0 }),
        pin_size: Some(NIB_SIZE),
        // WHY: the collapse arrow takes the place egui-snarl keeps empty at the start of a title
        // bar (D85).
        header_drag_space: Some(egui::Vec2::ZERO),
        min_scale: Some(graph_place::MIN_ZOOM),
        max_scale: Some(graph_place::MAX_ZOOM),
        // WHY: a double-click on empty space fitted the graph, too easily by accident. Fit all
        // does that now (D61).
        centering: Some(false),
        bg_frame: canvas.map(|canvas| egui::Frame::canvas(ui.style()).fill(canvas)),
        ..SnarlStyle::new()
    }
}

/// The mockup's node colours (`docs/mockups/StarVizion_Mockup_v2_Graph.html`). A title bar is
/// dark with light words in every theme, so these and the words on it do not change.
fn tint_colour(tint: Tint) -> Color32 {
    match tint {
        // WHY: the mockup gives a plugin the colours of a Signal's source.
        Tint::Signal | Tint::Plugin => Color32::from_rgb(0x6B, 0x3A, 0x12),
        Tint::Synapse => Color32::from_rgb(0x1C, 0x5E, 0x6B),
        Tint::Engram => Color32::from_rgb(0x6B, 0x5A, 0x12),
        Tint::Kinesis => Color32::from_rgb(0x4A, 0x2F, 0x6B),
        Tint::Glia => Color32::from_rgb(0x14, 0x51, 0x4A),
        Tint::Vizlet => Color32::from_rgb(0x7A, 0x2E, 0x1A),
        Tint::Cortex => cortex::BAR,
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
        Kind::Device | Kind::Plugin => Color32::from_rgb(0xFF, 0xD9, 0xB0),
        Kind::Engram => Color32::from_rgb(0xF3, 0xE6, 0xA3),
        Kind::Kinesis => Color32::from_rgb(0xE2, 0xCC, 0xFF),
        Kind::Glia => Color32::from_rgb(0xB8, 0xF2, 0xEA),
        Kind::Synapse => Color32::from_rgb(0x8F, 0xE3, 0xEF),
        Kind::Vizlet => Color32::from_rgb(0xD6, 0xDC, 0xE4),
        Kind::Cortex => cortex::TAG,
    };
    tag_text(kind.tag(), colour, ui)
}

/// `text` as the tag after a title, in `colour`.
fn tag_text(text: &str, colour: Color32, ui: &Ui) -> LayoutJob {
    let size = egui::TextStyle::Small.resolve(ui.style()).size;
    let format = TextFormat {
        font_id: egui::FontId::proportional(size),
        color: colour,
        extra_letter_spacing: size * 0.14,
        valign: egui::Align::Center,
        ..TextFormat::default()
    };
    LayoutJob::single_section(text.to_owned(), format)
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU16;

    use eframe::egui::{Event, Modifiers, PointerButton, RawInput, pos2, vec2};

    use starvizion_model::{DeviceNode, GraphSize, Section, SignalKind};

    use super::*;
    use crate::engram_rows::{self, switch_id};
    use crate::own_window::OwnWindowsLink;
    use crate::synapse_step::Readings;

    /// With nothing on.
    fn no_windows() -> VizletWindows {
        VizletWindows::new(OwnWindowsLink::default(), SystemFonts::none())
    }

    /// A document with a Synapse, an Engram, a folded Glia and a second Synapse, drawn a few times
    /// in a 1200 × 800 window so egui-snarl has laid them out.
    pub(super) struct Bench {
        pub(super) context: egui::Context,
        pub(super) document: Document,
        pub(super) library: Library,
        pub(super) names: DeviceNames,
        pub(super) table: SignalTable,
        /// YouTube's chat, the plugin the graph has.
        pub(super) feed: starvizion_youtube::ChatFeed,
        /// What the Canvas rows read; a test runs it for the Vizlet when it needs to.
        pub(super) runtime: Runtime,
        /// What was taken with Copy.
        pub(super) copied: Option<Copied>,
        /// The Vizlet is on.
        is_on: bool,
        time: f64,
    }

    impl Bench {
        pub(super) fn new() -> Bench {
            let mut library = Library::default();
            let mut vizlet = new_vizlet(&library, WindowPosition::default());
            let kinds = [
                NewNode::Synapse,
                NewNode::Engram,
                NewNode::Glia,
                NewNode::Synapse,
            ];
            for (index, new) in kinds.into_iter().enumerate() {
                let step = index as f32;
                // WHY: a Synapse is wide and tall; one under another, they do not overlap. The
                // Engram goes a little lower, under the first Synapse's sockets.
                let lower = if new == NewNode::Engram { 30.0 } else { 0.0 };
                // WHY: the first Synapse is taller than the step down, so it stands beside the rest.
                let beside = if index == 0 { -200.0 } else { 0.0 };
                let at = GraphPosition {
                    x: -300.0 + 200.0 * step + beside,
                    y: -350.0 + 220.0 * step + lower,
                };
                let (_, node) = add_node(&mut vizlet.graph, new, at, &mut library);
                // WHY: open, their sections reach over the node below them.
                let folded = match new {
                    NewNode::Engram => vec![Section::Draws, Section::Look],
                    NewNode::Glia => vec![Section::Node],
                    _ => Vec::new(),
                };
                for section in folded {
                    let node = node.expect("the node was added");
                    vizlet.graph.toggle_section(node, section).unwrap();
                }
            }
            vizlet.graph.vizlet_node_position = GraphPosition {
                x: 450.0,
                y: -350.0,
            };
            library.insert_vizlet(vizlet.clone());
            let mut bench = Bench {
                context: crate::theme::main_window_context(),
                document: Document::new(vizlet, Some(Place::full_size(vec2(525.0, 440.0))), None),
                library,
                names: names_with_stick(),
                table: SignalTable::default(),
                feed: starvizion_youtube::ChatFeed::default(),
                runtime: Runtime::default(),
                copied: None,
                is_on: false,
                time: 0.0,
            };
            for _ in 0..3 {
                bench.frame(Vec::new());
            }
            bench
        }

        /// The bench as if its graph had never been opened: fitted into view.
        fn fitted() -> Bench {
            let mut bench = Bench::new();
            bench.document.view = GraphView::new(None);
            for _ in 0..3 {
                bench.frame(Vec::new());
            }
            bench
        }

        pub(super) fn frame(&mut self, events: Vec<Event>) -> Edits {
            self.frame_as(events, |_| {}).0
        }

        /// A frame with the window as `window` makes it, and what egui is to do after it.
        pub(super) fn frame_as(
            &mut self,
            events: Vec<Event>,
            window: impl FnOnce(&mut RawInput),
        ) -> (Edits, egui::FullOutput) {
            self.time += 0.05;
            let mut input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
                time: Some(self.time),
                events,
                ..RawInput::default()
            };
            window(&mut input);
            let mut edits = Edits::default();
            let devices = Devices {
                names: &self.names,
                table: &self.table,
                on_graph: &[],
            };
            let youtube = crate::plugins::YouTube {
                feed: &self.feed,
                now: self.time,
            };
            let twitch = crate::plugins::Twitch {
                feed: &starvizion_twitch::ChatFeed::default(),
                now: self.time,
            };
            let list: [&dyn crate::plugins::Plugin; 2] = [&youtube, &twitch];
            let plugins = Plugins::new(&list);
            let mut output = self.context.run_ui(input, |ui| {
                edits = self.document.show(
                    ui,
                    &mut self.library,
                    (devices, &SystemFonts::none(), plugins, &self.runtime),
                    (true, self.is_on, &mut self.copied),
                );
            });
            output.textures_delta.clear();
            (edits, output)
        }

        /// A left click at `at`, in graph space.
        fn click(&mut self, at: GraphPosition) {
            let pos = self.document.view.to_screen() * pos2(at.x, at.y);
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

        pub(super) fn press(&mut self, key: Key) -> Edits {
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
        pub(super) fn piece_rect(&self, field: NameField) -> Rect {
            let id = Id::unique(("piece", self.document.vizlet.id(), field));
            let rect = self
                .context
                .read_response(id)
                .expect("the piece was drawn")
                .rect;
            // WHY: egui-snarl draws its nodes on a layer moved and zoomed to the graph's view.
            self.document.view.to_screen() * rect
        }

        pub(super) fn click_screen(&mut self, pos: Pos2) {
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

        pub(super) fn type_text(&mut self, text: &str) -> Edits {
            self.frame(vec![Event::Text(text.to_owned())])
        }

        /// Adds a node as the toolbar does, its title open for typing, and draws it.
        pub(super) fn add(&mut self, new: NewNode) -> NodeId {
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

    impl Bench {
        /// Gives `node` the width `width` and draws it.
        pub(super) fn set_width(&mut self, node: NodeId, width: Option<f32>) {
            let size = GraphSize {
                width,
                height: None,
            };
            self.document.vizlet.graph.resize_node(node, size).unwrap();
            for _ in 0..6 {
                self.frame(Vec::new());
            }
        }

        /// How wide `node` is inside its frame.
        pub(super) fn inside(&self, node: NodeId) -> f32 {
            let id = Id::unique(("node_frame", self.document.vizlet.id(), Source::Node(node)));
            let frame: Rect = self.context.data(|data| data.get_temp(id)).unwrap();
            let at = self.document.vizlet.graph.node(node).unwrap().position;
            frame.width() - 2.0 * (at.x - frame.left())
        }
    }

    impl Bench {
        /// Where the frame of `source`'s node was last drawn, on screen, from its grips.
        fn frame_rect(&self, source: Source) -> Rect {
            let vizlet = self.document.vizlet.id();
            let grip = |edges| {
                let id = node_resize::grip_id(vizlet, source, edges);
                self.context
                    .read_response(id)
                    .expect("the grip was drawn")
                    .rect
            };
            let left = grip([true, false, false, false]);
            let right = grip([false, true, false, false]);
            self.document.view.to_screen() * Rect::from_min_max(left.min, right.max)
        }

        /// The primary button pressed at `from`, moved to `to` in steps and let go there.
        pub(super) fn drag(&mut self, from: Pos2, to: Pos2) {
            self.frame(vec![Event::PointerMoved(from)]);
            self.frame(vec![Event::PointerButton {
                pos: from,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            }]);
            for step in 1..=6 {
                self.frame(vec![Event::PointerMoved(
                    from + (to - from) * step as f32 / 6.0,
                )]);
            }
            self.frame(vec![Event::PointerButton {
                pos: to,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }]);
            for _ in 0..3 {
                self.frame(Vec::new());
            }
        }
    }

    /// A point on a node's header.
    pub(super) fn on_header(position: GraphPosition) -> GraphPosition {
        GraphPosition {
            x: position.x + 30.0,
            y: position.y + 12.0,
        }
    }

    #[test]
    fn no_two_nodes_of_a_template_overlap() {
        // WHY: the user picks a device of their own, whose node is taller than the template's.
        let mine = DeviceNode::new(stick().device, "Large Stick", 8, 100);
        let templates = || crate::templates::vizlets().into_iter();
        let as_they_come = templates().map(|template| (template, false));
        let mut overlapping = Vec::new();
        for (template, with_mine) in as_they_come.chain(templates().map(|it| (it, true))) {
            let mut bench = Bench::new();
            let name = template.whole.vizlet.name.clone();
            let mut vizlet = template.whole.vizlet.clone();
            if with_mine {
                device_match::tests::plug_in(&mut bench, 1, &mine);
                let nodes = vizlet.graph.nodes().iter();
                let device = nodes.filter(|node| matches!(node.kind, NodeKind::Device(_)));
                for id in device.map(|node| node.id).collect::<Vec<_>>() {
                    vizlet.graph.change_device(id, &mine);
                }
            }
            bench.library.load(template.whole);
            // WHY: at its own size, as the frames are measured on screen.
            let place = Place::full_size(vec2(525.0, 440.0));
            bench.document = Document::new(vizlet, Some(place), None);
            for _ in 0..4 {
                bench.frame(Vec::new());
            }
            let frames = &bench.document.frames;
            let nodes = bench.document.vizlet.graph.nodes().iter();
            let frames: Vec<(String, Rect)> = nodes
                .map(|node| {
                    let frame = frames[&Source::Node(node.id)];
                    let at = vec2(node.position.x, node.position.y);
                    let label = bench.document.vizlet.graph.label(node.id, &bench.library);
                    (label, frame.translate(at))
                })
                .collect();
            for (index, (one, frame)) in frames.iter().enumerate() {
                for (other, over) in &frames[index + 1..] {
                    if frame.intersects(*over) {
                        overlapping.push(format!("{name}: {one} {frame:?}, {other} {over:?}"));
                    }
                }
            }
        }
        assert!(overlapping.is_empty(), "{overlapping:#?}");
    }

    #[test]
    fn a_click_selects_the_node_under_it_and_one_on_empty_space_clears_it() {
        let mut bench = Bench::new();
        let nodes = bench.document.vizlet.graph.nodes().to_vec();

        for node in &nodes {
            bench.click(on_header(node.position));
            assert_eq!(bench.document.selected.last(), Some(Source::Node(node.id)));
        }
        bench.click(GraphPosition { x: 0.0, y: 300.0 });
        assert_eq!(bench.document.selected.last(), None);
    }

    /// Every node in view, on screen, and the graph area.
    fn nodes_on_screen(bench: &Bench) -> Vec<Rect> {
        let graph = &bench.document.vizlet.graph;
        let nodes = graph.nodes().iter().map(|node| Source::Node(node.id));
        nodes
            .chain([Source::Vizlet])
            .map(|source| node_frame(bench, source))
            .collect()
    }

    /// Where a node's frame was last drawn, on screen.
    fn node_frame(bench: &Bench, source: Source) -> Rect {
        node_rect(&bench.context, &bench.document, source)
    }

    pub(super) fn node_rect(context: &egui::Context, document: &Document, source: Source) -> Rect {
        let id = Id::unique(("node_frame", document.vizlet.id(), source));
        let rect = context.data(|data| data.get_temp::<Rect>(id));
        document.view.to_screen() * rect.expect("the node was drawn")
    }

    #[test]
    fn a_graph_opens_with_every_node_in_view() {
        let bench = Bench::fitted();
        let area = bench.document.view.area();
        for node in nodes_on_screen(&bench) {
            assert!(area.contains_rect(node), "{node:?} in {area:?}");
        }
    }

    #[test]
    fn nothing_but_the_user_moves_the_view_also_with_a_node_far_away() {
        let mut bench = Bench::fitted();
        let engram = bench.document.vizlet.graph.nodes()[1].id;
        let far = GraphPosition {
            x: 4000.0,
            y: 2500.0,
        };
        let synapse = bench.document.vizlet.graph.nodes()[0].id;
        let graph = &mut bench.document.vizlet.graph;
        graph.move_node(synapse, far).unwrap();
        for _ in 0..3 {
            bench.frame(Vec::new());
        }
        let before = bench.document.view.to_screen();

        let at = bench.document.vizlet.graph.node(engram).unwrap().position;
        bench.click(on_header(at));
        assert_eq!(bench.document.view.to_screen(), before, "a click");

        let from = before * pos2(at.x + 30.0, at.y + 12.0);
        bench.drag(from, from + vec2(-60.0, 40.0));
        assert_ne!(
            bench.document.vizlet.graph.node(engram).unwrap().position,
            at
        );
        assert_eq!(bench.document.view.to_screen(), before, "a node dragged");

        for section in [Section::Draws, Section::Look] {
            let graph = &mut bench.document.vizlet.graph;
            graph.toggle_section(engram, section).unwrap();
            for _ in 0..3 {
                bench.frame(Vec::new());
            }
            assert_eq!(bench.document.view.to_screen(), before, "a node unfolded");
        }

        let empty = pos2(20.0, 760.0);
        bench.click_screen(empty);
        bench.click_screen(empty);
        assert_eq!(bench.document.view.to_screen(), before, "a double-click");
    }

    #[test]
    fn fit_all_brings_back_a_node_that_is_far_away() {
        let mut bench = Bench::fitted();
        let node = bench.document.vizlet.graph.nodes()[0].id;
        let far = GraphPosition {
            x: 2500.0,
            y: 1500.0,
        };
        let graph = &mut bench.document.vizlet.graph;
        graph.move_node(node, far).unwrap();
        for _ in 0..3 {
            bench.frame(Vec::new());
        }
        let area = bench.document.view.area();
        assert!(!area.contains_rect(node_frame(&bench, Source::Node(node))));

        bench.document.view.fit_all();
        for _ in 0..3 {
            bench.frame(Vec::new());
        }

        for node in nodes_on_screen(&bench) {
            assert!(area.contains_rect(node), "{node:?} in {area:?}");
        }
    }

    #[test]
    fn the_wheel_moves_the_graph_and_with_ctrl_it_zooms_from_20_to_150_percent() {
        let mut bench = Bench::new();
        let before = bench.document.view.to_screen();
        bench.frame(vec![Event::PointerMoved(pos2(20.0, 700.0))]);
        bench.frame(vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -50.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        }]);
        for _ in 0..20 {
            bench.frame(Vec::new());
        }
        let moved = bench.document.view.to_screen();
        assert_eq!(moved.scaling, before.scaling);
        assert!(moved.translation.y < before.translation.y);

        for (factor, zoom) in [(20.0, 1.5), (0.001, 0.2)] {
            bench.frame(vec![Event::Zoom(factor)]);
            bench.frame(Vec::new());
            let now = bench.document.view.to_screen().scaling;
            assert!((now - zoom).abs() < 0.001, "{now}");
        }
    }

    #[test]
    fn a_node_is_selected_and_dragged_at_the_smallest_and_the_largest_zoom() {
        for factor in [0.001, 20.0] {
            let mut bench = Bench::new();
            let node = bench.document.vizlet.graph.nodes()[1].id;
            let at = bench.document.vizlet.graph.node(node).unwrap().position;
            // WHY: a zoom keeps what is under the pointer there, so the title stays in view.
            let title = bench.document.view.to_screen() * pos2(at.x + 30.0, at.y + 12.0);
            bench.frame(vec![Event::PointerMoved(title), Event::Zoom(factor)]);
            bench.frame(Vec::new());

            bench.click_screen(title);
            assert_eq!(bench.document.selected.last(), Some(Source::Node(node)));

            let zoom = bench.document.view.to_screen().scaling;
            bench.drag(title, title + vec2(60.0, 0.0));
            let moved = bench.document.vizlet.graph.node(node).unwrap().position;
            let expected = 60.0 / zoom;
            assert!(
                (moved.x - at.x - expected).abs() < 7.0 / zoom,
                "{moved:?} from {at:?} at {zoom}"
            );
        }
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

    /// A stick with six axes and twelve buttons.
    /// [`stick`] as one the user had before, with no names given.
    pub(super) fn names_with_stick() -> DeviceNames {
        let mut names = DeviceNames::default();
        let table = SignalTable::default();
        names.set_device_name(&stick().device, &table, String::new());
        names
    }

    pub(super) fn stick() -> DeviceNode {
        let device = DeviceIdentity::new(0x231d, 0x0200, None, "/dev/input/a");
        DeviceNode::new(device, "Gladiator", 6, 12)
    }

    pub(super) fn axis_of(node: NodeId, number: u16) -> Endpoint {
        let number = NonZeroU16::new(number).unwrap();
        Endpoint {
            node,
            port: Port::Signal(SignalKind::Axis, number),
        }
    }

    impl Bench {
        /// The stick's node, put on the graph out of the way the first time.
        pub(super) fn stick_node(&mut self) -> NodeId {
            let graph = &mut self.document.vizlet.graph;
            let mut nodes = graph.nodes().iter();
            if let Some(node) = nodes.find(|node| matches!(node.kind, NodeKind::Device(_))) {
                return node.id;
            }
            let at = GraphPosition { x: -3000.0, y: 0.0 };
            let node = graph
                .add_node(NodeKind::Device(stick()), at, &self.library)
                .unwrap();
            self.frame(Vec::new());
            node
        }

        /// The piece of one of the stick's axes, as dragged by its name.
        pub(super) fn axis(&mut self, number: u16) -> DraggedPiece {
            DraggedPiece {
                piece: Piece::Output(axis_of(self.stick_node(), number)),
                label: "Axis1".to_owned(),
                nib: Nib::Value(starvizion_model::ValueType::Number),
            }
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
        let kind = NodeKind::Device(stick());
        let from = graph
            .add_node(kind, GraphPosition::default(), &bench.library)
            .unwrap();
        let pin = |node, port| starvizion_model::Endpoint { node, port };
        graph
            .connect(axis_of(from, 1), pin(synapse.id, input), &bench.library)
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
    fn a_synapse_with_nothing_left_to_draw_goes_off_the_vizlets_list_and_that_is_saved() {
        let mut bench = Bench::new();
        let [synapse, engram, ..] = bench_nodes(&bench);
        plug_engram(&mut bench, synapse);
        let graph = &mut bench.document.vizlet.graph;
        graph
            .set_layers(vec![synapse, engram], &bench.library)
            .unwrap();
        let used_by = node_panel::fed_by(graph, engram, &bench.library);
        assert_eq!(used_by, ["New Synapse", "the Vizlet"]);

        let NodeKind::Synapse(item) = graph.node(synapse).unwrap().kind else {
            panic!("not a Synapse");
        };
        assert!(bench.document.remove_pin_wires(item, &[Port::Fixed]));
        assert_eq!(bench.layers(), [engram]);
    }

    #[test]
    fn showing_the_panel_for_each_node_changes_nothing() {
        let mut bench = Bench::new();
        let (mut editor, _, _) = editor_with_a_signal(&mut bench);
        let mut names = DeviceNames::default();
        let signals = SignalTable::default();
        let sources: Vec<Source> = editor.documents[0]
            .vizlet
            .graph
            .nodes()
            .iter()
            .map(|node| Source::Node(node.id))
            .chain([Source::Vizlet])
            .collect();
        let context = crate::theme::main_window_context();
        let fonts = crate::fonts::SystemFonts::none();
        for source in sources {
            editor.documents[0].selected.pick(Some(source));
            let mut edits = PanelEdits::default();
            let mut output = context.run_ui(RawInput::default(), |ui| {
                edits = editor.selected_node(
                    ui,
                    &mut bench.library,
                    &signals,
                    &mut names,
                    (&fonts, Plugins::none()),
                );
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
            let vizlet = new_vizlet(&library, WindowPosition::default());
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
            let vizlet = new_vizlet(&library, WindowPosition::default());
            library.insert_vizlet(vizlet.clone());
            editor.open(vizlet.id(), &library);
        }
        let first = editor.documents[0].vizlet.id();
        editor.rename(first, "Left Stick", &mut library);

        assert_eq!(
            new_vizlet(&library, WindowPosition::default()).name,
            "New Vizlet 1"
        );
    }

    #[test]
    fn renaming_a_tab_renames_the_vizlet_in_the_library_and_hands_it_to_be_saved() {
        let mut library = Library::default();
        let vizlet = new_vizlet(&library, WindowPosition::default());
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
        let mut vizlet = new_vizlet(&library, WindowPosition::default());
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
            let vizlet = new_vizlet(&library, WindowPosition::default());
            ids.push(vizlet.id());
            library.insert_vizlet(vizlet);
        }
        let mut editor = GraphEditor::default();
        editor.open(ids[0], &library);
        editor.open(ids[1], &library);
        let path = editor
            .dock
            .find_tab(&EditorTab::Vizlet(ids[1]))
            .expect("the second tab is open");
        editor.dock.remove_tab(path);
        editor.dock.main_surface_mut().split_right(
            egui_dock::NodeIndex::root(),
            0.5,
            vec![EditorTab::Vizlet(ids[1])],
        );
        (editor, library, [ids[0], ids[1]])
    }

    /// Draws the editor on a 1200 × 800 screen with `events`.
    pub(super) fn draw(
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
        let mut names = DeviceNames::default();
        let signals = SignalTable::default();
        let mut output = context.run_ui(input, |ui| {
            editor.show(
                ui,
                library,
                &signals,
                &mut names,
                (&SystemFonts::none(), Plugins::none(), &Runtime::default()),
                (
                    Templates {
                        vizlets: &[],
                        picture_of: &mut |_| None,
                    },
                    &no_windows(),
                ),
            );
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
        editor.documents[editor.document_index(id).expect("the Vizlet is open")]
            .view
            .area()
    }

    #[test]
    fn two_vizlets_side_by_side_both_draw_their_graphs() {
        let (mut editor, mut library, [left, right]) = side_by_side();
        let context = crate::theme::main_window_context();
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
        let context = crate::theme::main_window_context();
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
        let context = crate::theme::main_window_context();
        draw(&mut editor, &mut library, &context, Vec::new());

        let path = editor
            .dock
            .find_tab(&EditorTab::Vizlet(right))
            .expect("the tab is open");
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
            &crate::theme::main_window_context(),
            Vec::new(),
        );
        let saved = serde_json::to_string(editor.layout()).expect("the layout saves");
        let layout = serde_json::from_str(&saved).expect("and loads");
        let mut without_right = Library::default();
        without_right.insert_vizlet(library.vizlet(left).expect("in the library").clone());

        let editor = GraphEditor::restore(Some(layout), HashMap::new(), &without_right);

        assert_eq!(editor.open_vizlets().collect::<Vec<_>>(), [left]);
        let tabs: Vec<EditorTab> = editor.dock.iter_all_tabs().map(|(_, tab)| *tab).collect();
        assert_eq!(tabs, [EditorTab::Vizlet(left)]);
    }

    #[test]
    fn closing_a_deleted_vizlet_takes_its_tab_and_document() {
        let (mut editor, _, [left, right]) = side_by_side();

        editor.close(right);

        assert_eq!(editor.open_vizlets().collect::<Vec<_>>(), [left]);
        let tabs: Vec<EditorTab> = editor.dock.iter_all_tabs().map(|(_, tab)| *tab).collect();
        assert_eq!(tabs, [EditorTab::Vizlet(left)]);
    }

    /// An Engram on the graph of the open Vizlet `vizlet`.
    fn engram_on(editor: &mut GraphEditor, library: &mut Library, vizlet: VizletId) -> EngramId {
        shape_on(editor, library, vizlet, "Circle")
    }

    fn shape_on(
        editor: &mut GraphEditor,
        library: &mut Library,
        vizlet: VizletId,
        shape: &str,
    ) -> EngramId {
        let preset = Preset::named(shape).unwrap();
        let engram = Engram::new("Dot", preset, Look::solid(Rgba::WHITE));
        let id = engram.id();
        library.insert_engram(engram);
        let index = editor.document_index(vizlet).unwrap();
        let graph = &mut editor.documents[index].vizlet.graph;
        let at = GraphPosition { x: 0.0, y: 0.0 };
        graph.add_node(NodeKind::Engram(id), at, library).unwrap();
        id
    }

    fn tabs(editor: &GraphEditor) -> Vec<EditorTab> {
        editor.dock.iter_all_tabs().map(|(_, tab)| *tab).collect()
    }

    #[test]
    fn an_engrams_tab_opens_beside_its_vizlets_once_and_closes_with_it() {
        let (mut editor, mut library, [left, right]) = side_by_side();
        let context = crate::theme::main_window_context();
        let engram = engram_on(&mut editor, &mut library, right);
        let tab = EditorTab::Engram {
            vizlet: right,
            engram,
        };
        draw(&mut editor, &mut library, &context, Vec::new());

        editor.open_engram(right, engram);
        draw(&mut editor, &mut library, &context, Vec::new());
        assert_eq!(editor.focused_tab(), Some(tab));
        assert_eq!(editor.focused(), None, "nothing can be added to it");
        let beside = editor.dock.find_tab(&EditorTab::Vizlet(right)).unwrap();
        let path = editor.dock.find_tab(&tab).unwrap();
        assert_eq!(path.node_path(), beside.node_path(), "in the Vizlet's pane");
        assert_eq!(path.tab.0, beside.tab.0 + 1, "just after its tab");

        editor.bring_forward(right);
        assert_eq!(editor.focused_tab(), Some(tab), "Undo stays on it");
        editor.open(right, &library);
        editor.open_engram(right, engram);
        assert_eq!(editor.focused_tab(), Some(tab));
        assert_eq!(tabs(&editor).len(), 3, "Edit again goes to the open tab");

        editor.dock.remove_tab(path);
        draw(&mut editor, &mut library, &context, Vec::new());
        assert_eq!(editor.open_vizlets().count(), 2, "closed on its own");
        assert!(editor.engram_editors.is_empty(), "and forgotten");

        editor.open_engram(right, engram);
        let path = editor.dock.find_tab(&EditorTab::Vizlet(right));
        editor.dock.remove_tab(path.expect("the tab is open"));
        draw(&mut editor, &mut library, &context, Vec::new());
        assert_eq!(editor.dock.find_tab(&tab), None, "closed with its Vizlet");
        assert_eq!(editor.focused_tab(), Some(EditorTab::Vizlet(left)));
    }

    /// As with large text in a window of a usual size (D115).
    #[test]
    fn in_a_narrow_engram_editor_the_switch_after_a_points_numbers_can_be_scrolled_to() {
        let (mut editor, mut library, [_, right]) = side_by_side();
        let context = crate::theme::main_window_context();
        let id = shape_on(&mut editor, &mut library, right, "Path");
        editor.open_engram(right, id);
        for _ in 0..3 {
            draw(&mut editor, &mut library, &context, Vec::new());
        }
        let engram = library.engram(id).unwrap().clone();
        let switch = engram_rows::switch_id(&engram, engram_rows::Place::Editor, "P1");
        // WHY: what of it takes a click is what is in view.
        let in_view = || {
            let shown = context.read_response(switch).expect("it was drawn");
            shown.interact_rect.width() >= shown.rect.width() - 0.5
        };
        assert!(!in_view(), "the pane is narrow");

        let row = context.read_response(switch).unwrap().rect.left_center();
        let over = Event::PointerMoved(row - vec2(150.0, 0.0));
        let wheel = Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(-500.0, 0.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        };
        draw(&mut editor, &mut library, &context, vec![over, wheel]);
        for _ in 0..20 {
            draw(&mut editor, &mut library, &context, Vec::new());
        }
        assert!(in_view());
    }

    #[test]
    fn an_engram_taken_off_the_graph_takes_its_tab() {
        let (mut editor, mut library, [_, right]) = side_by_side();
        let context = crate::theme::main_window_context();
        let engram = engram_on(&mut editor, &mut library, right);
        editor.open_engram(right, engram);
        draw(&mut editor, &mut library, &context, Vec::new());
        assert_eq!(tabs(&editor).len(), 3);

        let index = editor.document_index(right).unwrap();
        let graph = &mut editor.documents[index].vizlet.graph;
        let node = graph.nodes()[graph.nodes().len() - 1].id;
        graph.remove_node(node).unwrap();
        draw(&mut editor, &mut library, &context, Vec::new());

        assert_eq!(tabs(&editor).len(), 2);
    }

    #[test]
    fn an_engrams_tab_opens_again_only_while_its_engram_is_on_the_graph() {
        let (mut editor, mut library, [left, right]) = side_by_side();
        let context = crate::theme::main_window_context();
        let engram = engram_on(&mut editor, &mut library, right);
        let index = editor.document_index(right).unwrap();
        library.insert_vizlet(editor.documents[index].vizlet.clone());
        editor.open_engram(right, engram);
        draw(&mut editor, &mut library, &context, Vec::new());
        let saved = serde_json::to_string(editor.layout()).expect("the layout saves");
        let load = || serde_json::from_str(&saved).expect("and loads");

        let editor = GraphEditor::restore(Some(load()), HashMap::new(), &library);
        let tab = EditorTab::Engram {
            vizlet: right,
            engram,
        };
        assert!(tabs(&editor).contains(&tab));

        let mut without = library.vizlet(right).unwrap().clone();
        let node = without.graph.nodes()[without.graph.nodes().len() - 1].id;
        without.graph.remove_node(node).unwrap();
        library.insert_vizlet(without);
        let editor = GraphEditor::restore(Some(load()), HashMap::new(), &library);
        let mut expected = tabs(&editor);
        expected.sort_by_key(|tab| tab.vizlet() == Some(right));
        assert_eq!(
            expected,
            [EditorTab::Vizlet(left), EditorTab::Vizlet(right)]
        );
    }

    #[test]
    fn the_vizlets_graph_is_where_it_was_after_its_engrams_tab() {
        let (mut editor, mut library, [_, right]) = side_by_side();
        let context = crate::theme::main_window_context();
        let engram = engram_on(&mut editor, &mut library, right);
        for _ in 0..3 {
            draw(&mut editor, &mut library, &context, Vec::new());
        }
        let before = editor.places().get(&right.into()).copied();
        assert!(before.is_some(), "fitted, so it has a place");

        editor.open_engram(right, engram);
        for _ in 0..3 {
            draw(&mut editor, &mut library, &context, Vec::new());
        }
        editor.open(right, &library);
        for _ in 0..3 {
            draw(&mut editor, &mut library, &context, Vec::new());
        }

        assert_eq!(editor.places().get(&right.into()).copied(), before);
    }

    /// One Vizlet open, its tab floating, as after dragging it out of the tab bar.
    fn floating() -> (GraphEditor, Library, EditorTab) {
        let mut library = Library::default();
        let vizlet = new_vizlet(&library, WindowPosition::default());
        let id = vizlet.id();
        library.insert_vizlet(vizlet);
        let mut editor = GraphEditor::default();
        editor.open(id, &library);
        let tab = EditorTab::Vizlet(id);
        let path = editor.dock.find_tab(&tab).expect("the tab is open");
        let window = Rect::from_min_size(pos2(100.0, 150.0), vec2(500.0, 400.0));
        editor.dock.detach_tab(path, window);
        (editor, library, tab)
    }

    fn is_docked(editor: &GraphEditor, tab: EditorTab) -> bool {
        let path = editor.dock.find_tab(&tab).expect("the tab is open");
        path.surface.is_main()
    }

    #[test]
    fn the_only_tab_does_not_stay_floating() {
        let (mut editor, mut library, tab) = floating();
        assert!(!is_docked(&editor, tab));
        let context = crate::theme::main_window_context();
        for _ in 0..2 {
            draw(&mut editor, &mut library, &context, Vec::new());
        }
        assert!(is_docked(&editor, tab));
        assert_eq!(editor.focused_tab(), Some(tab));
    }

    #[test]
    fn a_layout_saved_with_only_a_floating_tab_opens_with_it_docked() {
        let (editor, library, tab) = floating();
        let layout = Some(editor.layout().clone());
        let editor = GraphEditor::restore(layout, HashMap::new(), &library);
        assert!(is_docked(&editor, tab));
    }

    #[test]
    fn a_floating_tab_of_a_vizlet_that_is_gone_is_closed_with_its_window() {
        let (editor, _, _) = floating();
        let layout = Some(editor.layout().clone());
        let mut library = Library::default();
        let mut editor = GraphEditor::restore(layout, HashMap::new(), &library);
        assert_eq!(editor.dock.iter_all_tabs().count(), 0);
        let context = crate::theme::main_window_context();
        draw(&mut editor, &mut library, &context, Vec::new());
    }

    #[test]
    fn deleting_a_vizlet_closes_its_floating_tab_and_the_window() {
        let (mut editor, mut library, [_, right]) = side_by_side();
        let context = crate::theme::main_window_context();
        let path = editor.dock.find_tab(&EditorTab::Vizlet(right));
        let window = Rect::from_min_size(pos2(100.0, 150.0), vec2(500.0, 400.0));
        editor
            .dock
            .detach_tab(path.expect("the tab is open"), window);
        draw(&mut editor, &mut library, &context, Vec::new());

        editor.close(right);
        draw(&mut editor, &mut library, &context, Vec::new());
        assert_eq!(editor.dock.iter_all_tabs().count(), 1);
    }

    #[test]
    fn with_another_tab_docked_a_floating_one_floats_until_that_is_closed() {
        let (mut editor, mut library, [left, right]) = side_by_side();
        let (left, right) = (EditorTab::Vizlet(left), EditorTab::Vizlet(right));
        let context = crate::theme::main_window_context();
        let path = editor.dock.find_tab(&right).expect("the tab is open");
        let window = Rect::from_min_size(pos2(100.0, 150.0), vec2(500.0, 400.0));
        editor.dock.detach_tab(path, window);
        draw(&mut editor, &mut library, &context, Vec::new());
        assert!(!is_docked(&editor, right));

        let path = editor.dock.find_tab(&left).expect("the tab is open");
        editor.dock.remove_tab(path);
        draw(&mut editor, &mut library, &context, Vec::new());
        assert!(is_docked(&editor, right));
    }

    #[test]
    fn a_vizlet_opens_after_a_restart_with_no_tab_open() {
        let (_, mut library, tab) = floating();
        let empty = GraphEditor::default().layout().clone();
        let mut editor = GraphEditor::restore(Some(empty), HashMap::new(), &library);
        editor.open(tab.vizlet().unwrap(), &library);
        draw(
            &mut editor,
            &mut library,
            &crate::theme::main_window_context(),
            Vec::new(),
        );
        assert!(is_docked(&editor, tab));
    }

    #[test]
    fn without_a_tab_the_editor_draws_a_blank_graph() {
        let mut editor = GraphEditor::default();
        let context = crate::theme::main_window_context();
        for _ in 0..2 {
            draw(&mut editor, &mut Library::default(), &context, Vec::new());
        }
        assert_eq!(editor.focused_tab(), None);
        assert!(editor.places().is_empty());
    }

    /// Zooms the graph under `at` with Ctrl and the wheel.
    fn zoom_at(
        editor: &mut GraphEditor,
        library: &mut Library,
        context: &egui::Context,
        (at, factor): (Pos2, f32),
    ) {
        let events = vec![Event::PointerMoved(at), Event::Zoom(factor)];
        draw(editor, library, context, events);
        for _ in 0..3 {
            draw(editor, library, context, Vec::new());
        }
    }

    #[test]
    fn two_vizlets_keep_their_own_zoom_and_place_when_closed_and_after_a_restart() {
        let (mut editor, mut library, [left, right]) = side_by_side();
        let context = crate::theme::main_window_context();
        for _ in 0..4 {
            draw(&mut editor, &mut library, &context, Vec::new());
        }
        for (id, factor) in [(left, 0.5), (right, 1.3)] {
            let at = area(&editor, id).center();
            zoom_at(&mut editor, &mut library, &context, (at, factor));
        }
        let places = editor.places().clone();
        assert_ne!(places[&left.into()], places[&right.into()]);

        let path = editor.dock.find_tab(&EditorTab::Vizlet(right));
        editor.dock.remove_tab(path.expect("the tab is open"));
        draw(&mut editor, &mut library, &context, Vec::new());
        editor.open(right, &library);
        for _ in 0..4 {
            draw(&mut editor, &mut library, &context, Vec::new());
        }
        assert_eq!(editor.places(), &places, "closed and opened again");

        let saved = serde_json::to_string(&(editor.layout(), &places)).expect("it saves");
        let (layout, loaded) = serde_json::from_str(&saved).expect("and loads");
        let mut editor = GraphEditor::restore(Some(layout), loaded, &library);
        let context = crate::theme::main_window_context();
        for _ in 0..4 {
            draw(&mut editor, &mut library, &context, Vec::new());
        }
        assert_eq!(editor.places(), &places, "after a restart");

        editor.close(right);
        assert!(!editor.places().contains_key(&right.into()), "deleted");
    }

    #[test]
    fn a_blank_or_unchanged_name_renames_nothing() {
        let mut library = Library::default();
        let vizlet = new_vizlet(&library, WindowPosition::default());
        let id = vizlet.id();
        library.insert_vizlet(vizlet);
        let mut editor = GraphEditor::default();
        editor.open(id, &library);

        assert!(editor.rename(id, "   ", &mut library).is_none());
        assert!(editor.rename(id, "New Vizlet 1", &mut library).is_none());
        assert_eq!(library.vizlet(id).unwrap().name, "New Vizlet 1");
    }

    #[test]
    fn a_name_another_vizlet_has_is_refused_with_the_reason_above_the_graph() {
        let (mut editor, mut library, [left, right]) = side_by_side();
        let taken = library.vizlet(right).unwrap().name.clone();
        let before = library.vizlet(left).unwrap().name.clone();

        assert!(editor.rename(left, &taken, &mut library).is_none());

        assert_eq!(library.vizlet(left).unwrap().name, before);
        let refused = editor.refused.as_deref().expect("the reason is shown");
        assert!(refused.contains(&taken), "{refused}");
        assert!(editor.rename(left, "Free", &mut library).is_some());
        assert!(editor.refused.is_none(), "a name that is free clears it");
    }

    /// The Selected Node tab of a Vizlet, with its name field focused, one event per pass.
    struct NamePanel {
        editor: GraphEditor,
        library: Library,
        context: egui::Context,
        id: VizletId,
    }

    impl NamePanel {
        fn new() -> NamePanel {
            let mut library = Library::default();
            let vizlet = new_vizlet(&library, WindowPosition::default());
            let id = vizlet.id();
            library.insert_vizlet(vizlet);
            let mut editor = GraphEditor::default();
            editor.open(id, &library);
            editor.documents[0].selected.pick(Some(Source::Vizlet));
            let mut panel = NamePanel {
                editor,
                library,
                context: crate::theme::main_window_context(),
                id,
            };
            panel.pass(Vec::new());
            for pressed in [true, false] {
                let pos = pos2(200.0, 12.0);
                panel.pass(vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ]);
            }
            assert!(panel.editor.panel_name.is_some(), "the field has the focus");
            panel
        }

        fn pass(&mut self, events: Vec<Event>) -> Vec<Item> {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 600.0))),
                events,
                ..RawInput::default()
            };
            let (signals, fonts) = (SignalTable::default(), SystemFonts::none());
            let mut names = DeviceNames::default();
            let mut edits = PanelEdits::default();
            let mut output = self.context.run_ui(input, |ui| {
                let pass = self.editor.selected_node(
                    ui,
                    &mut self.library,
                    &signals,
                    &mut names,
                    (&fonts, Plugins::none()),
                );
                edits.items.extend(pass.items);
            });
            output.textures_delta.clear();
            edits.items
        }

        fn press(&mut self, key: Key) -> Vec<Item> {
            self.pass(vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }])
        }

        fn name(&self) -> &str {
            &self.library.vizlet(self.id).unwrap().name
        }
    }

    #[test]
    fn the_name_typed_in_selected_node_is_kept_on_enter_and_not_before() {
        let mut panel = NamePanel::new();
        let before = panel.name().to_owned();
        panel.press(Key::End);

        let while_typing = panel.pass(vec![Event::Text(" Left".to_owned())]);

        assert!(while_typing.is_empty());
        assert_eq!(panel.name(), before);
        assert_eq!(panel.press(Key::Enter).len(), 1, "handed back to be saved");
        assert_eq!(panel.name(), format!("{before} Left"));
        assert!(panel.pass(Vec::new()).is_empty(), "renamed once");
    }

    #[test]
    fn escape_in_selected_node_keeps_the_old_name_and_selecting_a_node_keeps_the_new_one() {
        let mut panel = NamePanel::new();
        let before = panel.name().to_owned();
        panel.press(Key::End);
        panel.pass(vec![Event::Text(" X".to_owned())]);
        assert!(panel.press(Key::Escape).is_empty());
        assert_eq!(panel.name(), before);

        let mut panel = NamePanel::new();
        panel.press(Key::End);
        panel.pass(vec![Event::Text(" Y".to_owned())]);
        panel.editor.documents[0].selected.pick(None);
        assert_eq!(panel.pass(Vec::new()).len(), 1);
        assert_eq!(panel.name(), format!("{before} Y"));
    }

    #[test]
    fn a_name_half_typed_when_the_right_pane_folds_is_kept() {
        let mut panel = NamePanel::new();
        let before = panel.name().to_owned();
        panel.press(Key::End);
        panel.pass(vec![Event::Text(" Z".to_owned())]);

        let kept = panel.editor.keep_typed_name(&mut panel.library);

        assert!(kept.is_some(), "handed back to be saved");
        assert_eq!(panel.name(), format!("{before} Z"));
        assert!(panel.editor.keep_typed_name(&mut panel.library).is_none());
    }

    #[test]
    fn new_nodes_are_numbered_per_kind_and_per_vizlet() {
        let mut library = Library::default();
        let mut graphs = [Graph::default(), Graph::default()];
        let kinds = [NewNode::Synapse, NewNode::Engram, NewNode::Glia];
        for new in kinds.into_iter().chain(kinds) {
            add_node(&mut graphs[0], new, GraphPosition::default(), &mut library);
        }
        add_node(
            &mut graphs[1],
            NewNode::Synapse,
            GraphPosition::default(),
            &mut library,
        );

        let names = graphs.each_ref().map(|graph| {
            let nodes = graph.nodes().iter();
            nodes
                .map(|node| graph.label(node.id, &library))
                .collect::<Vec<_>>()
        });

        assert_eq!(
            names[0],
            [
                "New Synapse",
                "New Circle",
                "New Glia",
                "New Synapse 2",
                "New Circle 2",
                "New Glia 2"
            ]
        );
        assert_eq!(names[1], ["New Synapse"], "another Vizlet starts again");
    }

    #[test]
    fn a_node_may_take_the_name_of_another_node() {
        let mut bench = Bench::new();
        let [xy, _, _, _] = bench_nodes(&bench);
        let [_, _, _, second] = bench_nodes(&bench);
        let mut names = DeviceNames::default();

        for node in [xy, second] {
            let saved = rename_in(&mut bench, &NameOf::Item(node), "XY Position", &mut names);
            assert!(saved.is_some());
        }
    }

    #[test]
    fn plus_synapse_adds_an_empty_synapse() {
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
        assert_eq!(synapse.slots, Default::default());
    }

    /// The bench's nodes: the first Synapse, the Engram, the Glia, the second Synapse.
    pub(super) fn bench_nodes(bench: &Bench) -> [NodeId; 4] {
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

    pub(super) fn out_pin(bench: &Bench, source: Source, output: usize) -> egui_snarl::OutPinId {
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
    pub(super) fn with_viewer(
        bench: &mut Bench,
        act: impl FnOnce(&mut Viewer, &Snarl<GraphNode>),
    ) -> Edits {
        let snarl = bench.document.snarl.clone();
        let vizlet_id = bench.document.vizlet.id();
        let mut viewer = Viewer {
            graph: &mut bench.document.vizlet.graph,
            library: &mut bench.library,
            devices: Devices {
                names: &bench.names,
                table: &bench.table,
                on_graph: &[],
            },
            fonts: &SystemFonts::none(),
            plugins: Plugins::none(),
            runtime: &bench.runtime,
            to_screen: TSTransform::IDENTITY,
            view: &mut bench.document.view,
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
            naming: &mut bench.document.naming,
            vizlet: vizlet_id,
            drawn_in: DrawnIn::Graph(vizlet_id),
            anchors: HashMap::new(),
            zones: HashMap::new(),
            folded_wires: HashMap::new(),
            wire_ends: HashMap::new(),
            synapse_ui: &mut bench.document.synapse_ui,
            resizing: &mut bench.document.resizing,
            titles: &mut bench.document.titles,
            list_drag: &mut bench.document.list_drag,
            device_ui: &mut bench.document.device_ui,
            pictures: &mut bench.document.pictures,
            over_piece: false,
            lines: Vec::new(),
            body_width: 0.0,
            rows_height: None,
            window: &mut bench.document.vizlet.window,
            is_on: bench.is_on,
            canvas: None,
            wire_starts: Vec::new(),
            over_frames: Vec::new(),
            stack: Stack::default(),
            on_frames: HashMap::new(),
            front: Front::Nothing,
            drawing: None,
            bar: Rect::NOTHING,
            frames: &mut bench.document.frames,
            nibs: Vec::new(),
            wiring: false,
            graph_id: Id::NULL,
        };
        act(&mut viewer, &snarl);
        let edits = viewer.edits;
        bench.frame(Vec::new());
        edits
    }

    pub(super) fn synapse(bench: &Bench, node: NodeId) -> &Synapse {
        let NodeKind::Synapse(item) = bench.document.vizlet.graph.node(node).unwrap().kind else {
            panic!("not a Synapse");
        };
        bench.library.synapse(item).unwrap()
    }

    /// The pin of the shown node for `source` that `is` picks.
    fn pin_where(
        bench: &Bench,
        source: Source,
        is: impl Fn(&graph_view::GraphPin) -> bool,
    ) -> InPinId {
        let (node, shown) = bench
            .document
            .snarl
            .node_ids()
            .find(|(_, node)| node.source == source)
            .expect("the node is shown");
        let input = shown.inputs.iter().position(is).expect("the pin is shown");
        InPinId { node, input }
    }

    /// A Synapse's drop zone.
    pub(super) fn drop_zone(bench: &Bench, node: NodeId) -> InPinId {
        pin_where(bench, Source::Node(node), |pin| pin.role == PinRole::Socket)
    }

    /// The row of a Synapse's Synapse properties box that drives `field`.
    pub(super) fn row(bench: &Bench, node: NodeId, field: &str) -> InPinId {
        let (_, shown) = bench
            .document
            .snarl
            .node_ids()
            .find(|(_, shown)| shown.source == Source::Node(node))
            .expect("the node is shown");
        let view = shown.synapse.as_ref().expect("a Synapse");
        let at = view
            .rows
            .iter()
            .position(|row| row.row.field == field)
            .expect("the row is shown");
        pin_where(bench, Source::Node(node), |pin| pin.row == Some(at))
    }

    /// A Synapse's draw piece, the last of its outputs.
    fn drawing(bench: &Bench, node: NodeId) -> egui_snarl::OutPinId {
        let mut pin = out_pin(bench, Source::Node(node), 0);
        pin.output = bench.document.snarl[pin.node].outputs.len() - 1;
        pin
    }

    /// Drops the bench's Engram on the Synapse at `node`.
    pub(super) fn plug_engram(bench: &mut Bench, node: NodeId) {
        let [_, engram, _, _] = bench_nodes(bench);
        let socket = drop_zone(bench, node);
        let circle = out_pin(bench, Source::Node(engram), 0);
        let edits = with_viewer(bench, |viewer, snarl| {
            let piece = graph_view::piece(snarl, circle).unwrap();
            viewer.edits = viewer.drop_piece(snarl, piece, "New Circle", socket);
        });
        assert!(edits.refused.is_none(), "{:?}", edits.refused);
        plug_kinesis(bench, node);
        // WHY: egui-snarl lays a node out at the row heights of the frame before, so the first
        // frame after the Engram's rows appear has them out of place; the next has them right.
        bench.frame(Vec::new());
        bench.frame(Vec::new());
    }

    /// Adds a new Kinesis, well away from the other nodes, and plugs it into the Synapse at `node`.
    pub(super) fn plug_kinesis(bench: &mut Bench, node: NodeId) -> NodeId {
        let away = GraphPosition {
            x: -3000.0,
            y: -3000.0,
        };
        let graph = &mut bench.document.vizlet.graph;
        add_node(graph, NewNode::Kinesis, away, &mut bench.library);
        let kinesis = graph.nodes().last().unwrap().id;
        let from = Endpoint {
            node: kinesis,
            port: Port::Fixed,
        };
        let edits = kinesis_node::plug(graph, &bench.library, from, node);
        assert_eq!(edits.refused, None);
        kinesis
    }

    fn drop_axis(bench: &mut Bench, number: u16, on: InPinId) -> Edits {
        let dragged = bench.axis(number);
        with_viewer(bench, |viewer, snarl| {
            viewer.edits = viewer.drop_piece(snarl, dragged.piece, &dragged.label, on);
        })
    }

    /// The notch of the Engram `engram` plugged into the Synapse `node`.
    fn notch(bench: &Bench, node: NodeId, engram: NodeId) -> InPinId {
        let wired: HashSet<Port> = bench
            .document
            .vizlet
            .graph
            .wires()
            .iter()
            .filter(|wire| wire.from.node == engram && wire.to.node == node)
            .map(|wire| wire.to.port)
            .collect();
        pin_where(
            bench,
            Source::Node(node),
            |pin| matches!(pin.role, PinRole::Port(port) if wired.contains(&port)),
        )
    }

    /// Moves every node but the Synapse `keep` well away from it, so none covers its notches.
    fn clear_around(bench: &mut Bench, keep: NodeId) {
        let others: Vec<NodeId> = bench
            .document
            .vizlet
            .graph
            .nodes()
            .iter()
            .map(|node| node.id)
            .filter(|&node| node != keep)
            .collect();
        for (index, node) in others.into_iter().enumerate() {
            let away = GraphPosition {
                x: -3000.0,
                y: 2000.0 + 300.0 * index as f32,
            };
            bench.document.vizlet.graph.move_node(node, away).unwrap();
        }
        bench.frame(Vec::new());
    }

    impl Bench {
        /// Plugs the piece at `from`, called `name`, onto the row driving `field` of the first
        /// Synapse, which gets the Engram if it has none.
        pub(super) fn plug_on_row(&mut self, field: &str, from: Endpoint, name: &str) {
            let [node, engram, _, _] = bench_nodes(self);
            let graph = &mut self.document.vizlet.graph;
            if synapse_rows::engrams_reaching(graph, node, &self.library).is_empty() {
                let circle = Endpoint {
                    node: engram,
                    port: Port::Fixed,
                };
                let edits = add_pin(graph, &mut self.library, circle, node);
                assert_eq!(edits.refused, None);
                plug_kinesis(self, node);
            }
            let graph = &mut self.document.vizlet.graph;
            synapse_rows::plug_row(graph, &mut self.library, (node, field), from, name).unwrap();
        }
    }

    /// Clicks × beside the notch `pin`, as the user does.
    fn click_notch_close(bench: &mut Bench, pin: InPinId) {
        let notch = bench.piece_rect(NameField::Slot(pin));
        bench.click_screen(pos2(notch.right() + 14.0, notch.center().y));
        bench.frame(Vec::new());
    }

    /// The wires into the Synapse `node` from devices.
    pub(super) fn signal_wires_into(bench: &Bench, node: NodeId) -> usize {
        let graph = &bench.document.vizlet.graph;
        graph
            .wires()
            .iter()
            .filter(|wire| wire.to.node == node)
            .filter(|wire| {
                matches!(
                    graph.node(wire.from.node).map(|from| &from.kind),
                    Some(NodeKind::Device(_))
                )
            })
            .count()
    }

    /// The YouTube icon dragged from Input sources and let go on `on`.
    fn drop_youtube(bench: &mut Bench, on: InPinId) -> Edits {
        let node = plugins::new_node(starvizion_youtube::description());
        let dragged = DraggedInput::Plugin(node);
        with_viewer(bench, |viewer, snarl| {
            viewer.edits = viewer.drop_input(snarl, &dragged, on);
        })
    }

    /// The notch of the plugin plugged into a Synapse first.
    fn plugin_notch(bench: &Bench, node: NodeId) -> InPinId {
        pin_where(bench, Source::Node(node), |pin| {
            matches!(pin.role, PinRole::Plugin(_))
        })
    }

    #[test]
    fn youtube_goes_on_a_synapses_drop_zone_once_and_is_refused_on_a_row() {
        let mut bench = Bench::new();
        let [xy, _, _, second] = bench_nodes(&bench);
        plug_engram(&mut bench, xy);
        let nodes = bench.document.vizlet.graph.nodes().len();

        let on = row(&bench, xy, "PositionX");
        let refused = drop_youtube(&mut bench, on).refused.expect("refused");
        assert!(refused.contains(graph_view::ATTACH), "{refused}");
        assert_eq!(
            bench.document.vizlet.graph.nodes().len(),
            nodes,
            "no loose node"
        );

        let zone = drop_zone(&bench, xy);
        assert_eq!(drop_youtube(&mut bench, zone).refused, None);
        bench.frame(Vec::new());
        let graph = &bench.document.vizlet.graph;
        assert_eq!(graph.plugins_on(xy).count(), 1);
        for on in [plugin_notch(&bench, xy), drop_zone(&bench, xy)] {
            let refused = drop_youtube(&mut bench, on).refused.expect("refused");
            assert!(refused.contains("already has YouTube"), "{refused}");
        }

        let zone = drop_zone(&bench, second);
        assert_eq!(drop_youtube(&mut bench, zone).refused, None);
        let graph = &bench.document.vizlet.graph;
        assert_eq!(
            graph.nodes().len(),
            nodes + 2,
            "one YouTube node for each Synapse"
        );
        let youtube = graph.plugins_on(second).next().unwrap();
        let Some(NodeKind::Plugin(plugin)) = graph.node(youtube).map(|node| &node.kind) else {
            panic!("a Plugin node");
        };
        assert!(plugin.is_on("chat.author") && plugin.is_folded("membership"));
    }

    /// Where the drop zone of the Synapse at `node` is on screen, the node moved so that it is in the
    /// middle.
    pub(super) fn zone_in_view(bench: &mut Bench, node: NodeId) -> Rect {
        for _ in 0..3 {
            bench.frame(Vec::new());
        }
        let zone = |bench: &Bench| bench.piece_rect(NameField::Slot(drop_zone(bench, node)));
        let off =
            (pos2(600.0, 400.0) - zone(bench).center()) / bench.document.view.to_screen().scaling;
        let at = bench.document.vizlet.graph.node(node).unwrap().position;
        let at = GraphPosition {
            x: at.x + off.x,
            y: at.y + off.y,
        };
        bench.move_node(node, at);
        zone(bench)
    }

    /// The one piece of the node at `node`, as dragged by its name.
    pub(super) fn piece_of(bench: &Bench, node: NodeId) -> DraggedPiece {
        let out = out_pin(bench, Source::Node(node), 0);
        let pin = &bench.document.snarl[out.node].outputs[out.output];
        DraggedPiece {
            piece: graph_view::piece(&bench.document.snarl, out).unwrap(),
            label: pin.label.clone(),
            nib: pin.nib,
        }
    }

    /// A Synapse alone on the graph's middle, and a new node far from it for each of `kinds`.
    pub(super) fn a_synapse_and(kinds: &[NewNode]) -> (Bench, NodeId, Vec<NodeId>) {
        let mut bench = Bench::new();
        let [_, _, _, synapse] = bench_nodes(&bench);
        clear_around(&mut bench, synapse);
        let mut added = Vec::new();
        for (index, &new) in kinds.iter().enumerate() {
            let at = GraphPosition {
                x: 4000.0,
                y: 2000.0 * index as f32,
            };
            let graph = &mut bench.document.vizlet.graph;
            added.push(add_node(graph, new, at, &mut bench.library).1.unwrap());
        }
        bench.frame(Vec::new());
        (bench, synapse, added)
    }

    /// The names under the box of the Synapse at `node`, top to bottom.
    fn attached(bench: &Bench, node: NodeId) -> Vec<String> {
        let shown = &bench.document.snarl[drop_zone(bench, node).node];
        let under = shown.inputs.iter().filter(|pin| {
            let in_the_box = pin.row.is_some() || matches!(pin.role, PinRole::WhenPressed(_));
            !in_the_box && pin.role != PinRole::Body
        });
        under.map(|pin| pin.label.clone()).collect()
    }

    #[test]
    fn whatever_is_let_go_on_the_drop_zone_joins_the_list_above_it_in_its_place() {
        let kinds = [NewNode::Glia, NewNode::Kinesis, NewNode::Engram];
        let (mut bench, synapse, added) = a_synapse_and(&kinds);
        assert_eq!(attached(&bench, synapse), [graph_view::ATTACH]);

        let youtube = plugins::new_node(starvizion_youtube::description());
        let zone = zone_in_view(&mut bench, synapse);
        let edits = bench.drop_at(DraggedInput::Plugin(youtube), zone.center());
        assert_eq!(edits.refused, None);
        // WHY: a Synapse has a drawing to drag once it has an Engram.
        let [first, circle, ..] = bench_nodes(&bench);
        let from = Endpoint {
            node: circle,
            port: Port::Fixed,
        };
        let graph = &mut bench.document.vizlet.graph;
        assert_eq!(
            add_pin(graph, &mut bench.library, from, first).refused,
            None
        );
        bench.frame(Vec::new());
        for node in added.into_iter().chain([first]) {
            let piece = piece_of(&bench, node);
            // WHY: near a corner: all of the zone takes it.
            let zone = zone_in_view(&mut bench, synapse);
            let edits = bench.drop_at(piece, zone.right_bottom() - vec2(6.0, 6.0));
            assert_eq!(edits.refused, None);
        }

        let label = |node| (bench.document.vizlet.graph).label(node, &bench.library);
        let expected = [
            "New Circle 2".to_owned(),
            label(first),
            "New Kinesis".to_owned(),
            "New Glia 2".to_owned(),
            "YouTube".to_owned(),
            graph_view::ATTACH.to_owned(),
        ];
        assert_eq!(attached(&bench, synapse), expected);
    }

    /// The Canvas formula of the Synapse at `node`, and whether the plugin on it has its history on.
    fn first_text(bench: &Bench, node: NodeId) -> (Option<&str>, bool) {
        let graph = &bench.document.vizlet.graph;
        let is_on = graph.plugins_on(node).any(|plugin| {
            matches!(&graph.node(plugin).unwrap().kind,
                NodeKind::Plugin(plugin) if plugin.is_on("chat.history"))
        });
        let slots = &synapse(bench, node).slots;
        (slots.formula(starvizion_model::FIELD_CANVAS), is_on)
    }

    /// A Synapse alone, and a Text canvas and YouTube to let go on it.
    fn a_synapse_a_canvas_and_youtube() -> (Bench, NodeId, NodeId, DraggedInput) {
        let (mut bench, synapse, added) = a_synapse_and(&[NewNode::Engram]);
        let NodeKind::Engram(id) = (bench.document.vizlet.graph.node(added[0]).unwrap()).kind
        else {
            panic!("not an Engram");
        };
        let mut canvas = bench.library.engram(id).unwrap().clone();
        canvas.apply_preset(Preset::named("Text canvas").unwrap());
        bench.library.insert_engram(canvas);
        bench.frame(Vec::new());
        let youtube = plugins::new_node(starvizion_youtube::description());
        (bench, synapse, added[0], DraggedInput::Plugin(youtube))
    }

    #[test]
    fn a_text_canvas_and_youtube_on_one_synapse_show_the_chat_whichever_comes_first() {
        const HISTORY: (Option<&str>, bool) = (Some("YouTubeChatHistory"), true);
        for canvas_first in [true, false] {
            let (mut bench, synapse, canvas, youtube) = a_synapse_a_canvas_and_youtube();
            let mut youtube = Some(youtube);
            for is_canvas in [canvas_first, !canvas_first] {
                assert_eq!(first_text(&bench, synapse), (None, false));
                let zone = zone_in_view(&mut bench, synapse).center();
                let edits = if is_canvas {
                    let piece = piece_of(&bench, canvas);
                    bench.drop_at(piece, zone)
                } else {
                    bench.drop_at(youtube.take().unwrap(), zone)
                };
                assert_eq!(edits.refused, None);
            }
            assert_eq!(first_text(&bench, synapse), HISTORY, "{canvas_first}");
        }
    }

    #[test]
    fn twitch_goes_beside_youtube_on_one_synapse_and_a_text_canvas_shows_its_chat_too() {
        let twitch = || plugins::new_node(starvizion_twitch::description());
        let (mut bench, synapse, canvas, _) = a_synapse_a_canvas_and_youtube();
        for other in [None, Some("already has Twitch")] {
            let zone = zone_in_view(&mut bench, synapse).center();
            let refused = bench.drop_at(DraggedInput::Plugin(twitch()), zone).refused;
            assert_eq!(refused.is_some(), other.is_some(), "{refused:?}");
            assert!(
                refused
                    .unwrap_or_default()
                    .contains(other.unwrap_or_default())
            );
        }
        let piece = piece_of(&bench, canvas);
        let zone = zone_in_view(&mut bench, synapse).center();
        assert_eq!(bench.drop_at(piece, zone).refused, None);
        let shown = (Some("TwitchChatHistory"), true);
        assert_eq!(first_text(&bench, synapse), shown);

        let youtube = plugins::new_node(starvizion_youtube::description());
        let zone = zone_in_view(&mut bench, synapse).center();
        let edits = bench.drop_at(DraggedInput::Plugin(youtube), zone);
        assert_eq!(edits.refused, None);
        let graph = &bench.document.vizlet.graph;
        assert_eq!(graph.plugins_on(synapse).count(), 2);
        let formula = first_text(&bench, synapse).0;
        assert_eq!(formula, Some("TwitchChatHistory"), "it is left alone");
    }

    #[test]
    fn a_text_that_is_there_or_was_emptied_since_they_met_is_left_alone() {
        use starvizion_model::FIELD_CANVAS;
        let (mut bench, node, canvas, youtube) = a_synapse_a_canvas_and_youtube();
        let write = |bench: &mut Bench, formula| {
            let mut changed = synapse(bench, node).clone();
            changed.slots.set_formula(FIELD_CANVAS, formula);
            bench.library.insert_synapse(changed);
            bench.frame(Vec::new());
        };
        write(&mut bench, Some("\"o7\""));
        let zone = zone_in_view(&mut bench, node).center();
        assert_eq!(bench.drop_at(youtube, zone).refused, None);
        let piece = piece_of(&bench, canvas);
        let zone = zone_in_view(&mut bench, node).center();
        assert_eq!(bench.drop_at(piece, zone).refused, None);
        assert_eq!(first_text(&bench, node), (Some("\"o7\""), false));

        write(&mut bench, None);
        let circle = add_node(
            &mut bench.document.vizlet.graph,
            NewNode::Engram,
            GraphPosition { x: 4000.0, y: 0.0 },
            &mut bench.library,
        );
        bench.frame(Vec::new());
        let piece = piece_of(&bench, circle.1.unwrap());
        let zone = zone_in_view(&mut bench, node).center();
        assert_eq!(bench.drop_at(piece, zone).refused, None);
        assert_eq!(first_text(&bench, node), (None, false), "it stays empty");
    }

    #[test]
    fn an_engram_is_named_after_its_shape_until_the_user_names_it() {
        let mut graph = Graph::default();
        let mut library = Library::default();
        let at = GraphPosition { x: 0.0, y: 0.0 };
        for _ in 0..2 {
            add_node(&mut graph, NewNode::Engram, at, &mut library);
        }
        let star = Preset::named("Star").unwrap();
        let called = |name: &str| {
            let engram = new_engram(name, Preset::named("Circle").unwrap());
            name_of_new_shape(&engram, star, &graph, &library)
        };
        assert_eq!(called("New Circle").as_deref(), Some("New Star"));
        assert_eq!(called("New Circle 2").as_deref(), Some("New Star"));
        for own in ["Horn", "New Circle left", "New Circles", "New Star"] {
            assert_eq!(called(own), None, "{own}");
        }
        let engram = new_engram("New Star", star);
        let circle = Preset::named("Circle").unwrap();
        let name = name_of_new_shape(&engram, circle, &graph, &library);
        assert_eq!(name.as_deref(), Some("New Circle 3"), "the two are taken");
        assert_eq!(name_of_new_shape(&engram, star, &graph, &library), None);
    }

    /// Whether the rows of the Kinesis on the Synapse at `node` are folded.
    fn is_kinesis_folded(bench: &Bench, node: NodeId) -> bool {
        let node = bench.document.vizlet.graph.node(node).unwrap();
        node.folded
            .contains(&starvizion_model::Section::KinesisRows)
    }

    #[test]
    fn a_kinesis_and_a_plugin_on_one_synapse_fold_the_kinesiss_rows_whichever_comes_first() {
        for kinesis_first in [true, false] {
            let (mut bench, node, added) = a_synapse_and(&[NewNode::Kinesis]);
            for is_kinesis in [kinesis_first, !kinesis_first] {
                assert!(!is_kinesis_folded(&bench, node));
                let zone = zone_in_view(&mut bench, node).center();
                let edits = if is_kinesis {
                    let piece = piece_of(&bench, added[0]);
                    bench.drop_at(piece, zone)
                } else {
                    let youtube = plugins::new_node(starvizion_youtube::description());
                    bench.drop_at(DraggedInput::Plugin(youtube), zone)
                };
                assert_eq!(edits.refused, None);
            }
            assert!(is_kinesis_folded(&bench, node), "{kinesis_first}");

            let graph = &mut bench.document.vizlet.graph;
            let rows = starvizion_model::Section::KinesisRows;
            graph.toggle_section(node, rows).unwrap();
            bench.frame(Vec::new());
            add_node(
                &mut bench.document.vizlet.graph,
                NewNode::Glia,
                GraphPosition { x: 4000.0, y: 0.0 },
                &mut bench.library,
            );
            bench.frame(Vec::new());
            assert!(!is_kinesis_folded(&bench, node), "opened, it stays open");
        }
    }

    #[test]
    fn a_kinesis_whose_rows_are_in_use_or_with_a_signal_wired_in_stays_open() {
        let youtube = || {
            let node = plugins::new_node(starvizion_youtube::description());
            DraggedInput::Plugin(node)
        };
        // A Signal on another row, and a formula typed on the Kinesis's own.
        for is_signal in [true, false] {
            let (mut bench, node, added) = a_synapse_and(&[NewNode::Kinesis, NewNode::Engram]);
            for &part in &added {
                let piece = piece_of(&bench, part);
                let zone = zone_in_view(&mut bench, node).center();
                assert_eq!(bench.drop_at(piece, zone).refused, None);
            }
            if is_signal {
                let on = row(&bench, node, "Colour");
                let axis = bench.axis(1);
                let at = bench.row_rect(on).center();
                assert_eq!(bench.drop_at(axis, at).refused, None);
            } else {
                let mut changed = synapse(&bench, node).clone();
                changed.slots.set_formula("PositionY", Some("time"));
                bench.library.insert_synapse(changed);
            }
            let zone = zone_in_view(&mut bench, node).center();
            assert_eq!(bench.drop_at(youtube(), zone).refused, None);
            assert!(!is_kinesis_folded(&bench, node), "{is_signal}");
        }
    }

    #[test]
    fn a_wire_is_let_go_anywhere_on_the_drop_zone() {
        let (mut bench, synapse, added) = a_synapse_and(&[NewNode::Engram]);
        let zone = zone_in_view(&mut bench, synapse);
        let to_graph = bench.document.view.to_screen().inverse();
        let left = to_graph * pos2(40.0, 300.0);
        let at = GraphPosition {
            x: left.x,
            y: left.y,
        };
        bench.move_node(added[0], at);
        let out = out_pin(&bench, Source::Node(added[0]), 0);
        let nib = bench
            .document
            .nibs
            .iter()
            .map(|nib| bench.document.view.to_screen() * *nib);
        let piece = bench.piece_rect(NameField::Piece(out));
        let near = |nib: &Rect| (nib.center() - piece.right_center()).length();
        let nib = nib.min_by(|a, b| near(a).total_cmp(&near(b))).unwrap();

        bench.drag(nib.center(), zone.right_bottom() - vec2(6.0, 6.0));

        assert_eq!(
            attached(&bench, synapse),
            ["New Circle 2", graph_view::ATTACH]
        );
    }

    #[test]
    fn a_second_kinesis_or_glia_on_the_drop_zone_asks_and_attaches_nothing() {
        let kinds = [
            NewNode::Kinesis,
            NewNode::Kinesis,
            NewNode::Glia,
            NewNode::Glia,
        ];
        let (mut bench, synapse, added) = a_synapse_and(&kinds);
        for pair in added.chunks(2) {
            let piece = piece_of(&bench, pair[0]);
            let zone = zone_in_view(&mut bench, synapse);
            bench.drop_at(piece, zone.center());
            assert_eq!(bench.document.second_one, None);
            let before = attached(&bench, synapse);

            let piece = piece_of(&bench, pair[1]);
            let zone = zone_in_view(&mut bench, synapse);
            bench.drop_at(piece, zone.center());
            let asked = bench.document.second_one.take().expect("asked");
            assert_eq!((asked.synapse, asked.dropped), (synapse, pair[1]));
            assert_eq!(attached(&bench, synapse), before);
        }
    }

    #[test]
    fn on_the_drop_zone_a_button_goes_onto_when_pressed() {
        let (mut bench, synapse, added) = a_synapse_and(&[NewNode::Engram]);
        let piece = piece_of(&bench, added[0]);
        let zone = zone_in_view(&mut bench, synapse);
        bench.drop_at(piece, zone.center());
        let before = attached(&bench, synapse);

        let button = DraggedPiece {
            piece: Piece::Output(Endpoint {
                node: bench.stick_node(),
                port: Port::Signal(SignalKind::Button, std::num::NonZeroU16::MIN),
            }),
            label: "Button1".to_owned(),
            nib: Nib::Value(starvizion_model::ValueType::Boolean),
        };
        let zone = zone_in_view(&mut bench, synapse);
        assert_eq!(bench.drop_at(button, zone.center()).refused, None);
        assert_eq!(signal_wires_into(&bench, synapse), 1);
        assert_eq!(attached(&bench, synapse), before);
    }

    #[test]
    fn removing_an_engram_unplugs_the_signals_on_its_rows() {
        let mut bench = Bench::new();
        let [xy, engram, _, _] = bench_nodes(&bench);
        plug_engram(&mut bench, xy);
        let on = row(&bench, xy, "PositionX");
        drop_axis(&mut bench, 1, on);
        let on = row(&bench, xy, "PositionY");
        drop_axis(&mut bench, 2, on);
        assert_eq!(signal_wires_into(&bench, xy), 2);
        let signals = bench.document.vizlet.graph.nodes().len();

        clear_around(&mut bench, xy);
        let pin = notch(&bench, xy, engram);
        click_notch_close(&mut bench, pin);

        assert!(
            synapse_rows::engrams_reaching(&bench.document.vizlet.graph, xy, &bench.library)
                .is_empty()
        );
        assert_eq!(signal_wires_into(&bench, xy), 0);
        let left = synapse(&bench, xy);
        assert!(left.slots.rows.is_empty(), "{:?}", left.slots.rows);
        let number = starvizion_model::ValueType::Number;
        assert!(left.inputs().iter().all(|input| input.value_type != number));
        // WHY: the Signals are unplugged, not deleted.
        assert_eq!(bench.document.vizlet.graph.nodes().len(), signals);
        let wires = bench.document.vizlet.graph.wires();
        assert_eq!(wires.len(), 1, "the Kinesis stays");
        assert_eq!(wires[0].to.port, Port::Kinesis);
    }

    #[test]
    fn removing_one_of_two_engrams_keeps_the_signals_on_rows_the_other_has() {
        let mut bench = Bench::new();
        let [xy, engram, _, _] = bench_nodes(&bench);
        plug_engram(&mut bench, xy);
        let at = GraphPosition {
            x: -700.0,
            y: 650.0,
        };
        let (_, second) = add_node(
            &mut bench.document.vizlet.graph,
            NewNode::Engram,
            at,
            &mut bench.library,
        );
        let second = second.unwrap();
        bench.frame(Vec::new());
        let socket = drop_zone(&bench, xy);
        let piece = out_pin(&bench, Source::Node(second), 0);
        let edits = with_viewer(&mut bench, |viewer, snarl| {
            let piece = graph_view::piece(snarl, piece).unwrap();
            viewer.edits = viewer.drop_piece(snarl, piece, "Second", socket);
        });
        assert!(edits.refused.is_none(), "{:?}", edits.refused);
        let on = row(&bench, xy, "PositionX");
        drop_axis(&mut bench, 1, on);
        let on = row(&bench, xy, "PositionY");
        drop_axis(&mut bench, 2, on);

        clear_around(&mut bench, xy);
        let pin = notch(&bench, xy, engram);
        click_notch_close(&mut bench, pin);

        let reaching =
            synapse_rows::engrams_reaching(&bench.document.vizlet.graph, xy, &bench.library);
        assert_eq!(reaching.len(), 1, "Engrams reaching");
        assert_eq!(signal_wires_into(&bench, xy), 2, "Signal wires");
        assert_eq!(
            synapse(&bench, xy).slots.formula("PositionX"),
            Some("Axis1")
        );
    }

    #[test]
    fn the_two_axis_dot_is_built_by_dropping_pieces_only() {
        let mut bench = Bench::new();
        let [xy, ..] = bench_nodes(&bench);
        assert!(
            bench.document.snarl[drop_zone(&bench, xy).node]
                .synapse
                .as_ref()
                .unwrap()
                .rows
                .iter()
                .all(|row| row.row.is_area()),
            "no Engram, so only its own size and place"
        );

        plug_engram(&mut bench, xy);
        assert_eq!(synapse(&bench, xy).objects().len(), 1);

        for (number, field) in [(1, "PositionX"), (2, "PositionY")] {
            let on = row(&bench, xy, field);
            let edits = drop_axis(&mut bench, number, on);
            assert!(edits.refused.is_none(), "{:?}", edits.refused);
        }
        let synapse_now = synapse(&bench, xy);
        let names: Vec<&str> = synapse_now
            .inputs()
            .iter()
            .map(|input| input.name.as_str())
            .collect();
        assert_eq!(names, ["Axis1", "Axis1_2"], "a name already taken gets _2");
        assert_eq!(synapse_now.slots.formula("PositionX"), Some("Axis1"));
        assert_eq!(synapse_now.slots.formula("PositionY"), Some("Axis1_2"));

        let drawing = drawing(&bench, xy);
        let socket = in_pin(&bench, Source::Vizlet, 0);
        with_viewer(&mut bench, |viewer, snarl| {
            let piece = graph_view::piece(snarl, drawing).unwrap();
            viewer.edits = viewer.drop_piece(snarl, piece, "New Synapse", socket);
        });

        let graph = &bench.document.vizlet.graph;
        assert_eq!(graph.layers(), [xy]);
        assert_eq!(
            graph.wires().len(),
            4,
            "the Engram, the Kinesis and two axes"
        );
    }

    impl Bench {
        /// Lets what the node `from` draws go on line `at` of the Vizlet's list, its socket under the last.
        fn plug_drawing(&mut self, from: NodeId, at: usize) -> Edits {
            let on = in_pin(self, Source::Vizlet, at);
            let piece = Piece::Output(Endpoint {
                node: from,
                port: Port::Fixed,
            });
            with_viewer(self, |viewer, snarl| {
                viewer.edits = viewer.drop_piece(snarl, piece, "", on);
            })
        }

        /// The bench's Engram and two more on the Vizlet's list, top first as returned, and every node away from
        /// the Vizlet's.
        fn with_three_drawings(&mut self) -> [NodeId; 3] {
            let [_, first, ..] = bench_nodes(self);
            let engrams = [first, self.add(NewNode::Engram), self.add(NewNode::Engram)];
            self.press(Key::Escape);
            for (at, engram) in engrams.into_iter().enumerate() {
                let edits = self.plug_drawing(engram, at);
                assert!(edits.refused.is_none(), "{:?}", edits.refused);
            }
            let nodes = self.document.vizlet.graph.nodes().to_vec();
            for (index, node) in nodes.into_iter().enumerate() {
                let y = 2000.0 + 300.0 * index as f32;
                self.move_node(node.id, GraphPosition { x: -3000.0, y });
            }
            for _ in 0..2 {
                self.frame(Vec::new());
            }
            engrams
        }

        pub(super) fn layers(&self) -> Vec<NodeId> {
            self.document.vizlet.graph.layers().to_vec()
        }

        /// Where line `at` of the list on `source` is, on screen.
        pub(super) fn line(&self, source: Source, at: usize) -> Rect {
            self.piece_rect(NameField::Slot(in_pin(self, source, at)))
        }
    }

    #[test]
    fn a_line_dragged_up_or_down_the_vizlets_list_changes_the_order_while_it_is_held() {
        let mut bench = Bench::new();
        let [a, b, c] = bench.with_three_drawings();
        assert_eq!(bench.layers(), [a, b, c]);
        let list = Source::Vizlet;

        let top = bench.line(list, 0).center() - vec2(0.0, 3.0);
        bench.drag(bench.line(list, 2).center(), top);
        assert_eq!(bench.layers(), [c, a, b]);

        // Past the top and the bottom of the list, but on the node or close to it.
        let above = bench.line(list, 0).center() - vec2(0.0, 15.0);
        bench.drag(bench.line(list, 1).center(), above);
        assert_eq!(bench.layers(), [a, c, b]);

        // WHY: two lines swap once the pointer is past the middle of the other one.
        let past = vec2(0.0, 3.0);
        let (from, to) = (
            bench.line(list, 0).center(),
            bench.line(list, 1).center() + past,
        );
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        bench.frame(vec![Event::PointerMoved(from)]);
        bench.frame(vec![button(from, true)]);
        let mut saved = false;
        for step in 1..=6 {
            let at = from + (to - from) * step as f32 / 6.0;
            saved |= bench.frame(vec![Event::PointerMoved(at)]).graph_changed;
        }
        assert_eq!(bench.layers(), [c, a, b], "still held");
        assert!(saved, "the picture and the database follow");
        bench.frame(vec![button(to, false)]);
        assert_eq!(bench.layers(), [c, a, b]);
        assert!(bench.document.list_drag.is_none());
    }

    #[test]
    fn a_line_dragged_off_the_vizlet_is_pulled_off_and_plugs_in_where_it_is_let_go() {
        let mut bench = Bench::new();
        let [a, b, c] = bench.with_three_drawings();
        let [_, _, _, second] = bench_nodes(&bench);
        let at = bench.document.view.to_screen().inverse() * pos2(300.0, 300.0);
        bench.move_node(second, GraphPosition { x: at.x, y: at.y });
        bench.frame(Vec::new());
        let zone = drop_zone(&bench, second);
        let socket = bench.piece_rect(NameField::Slot(zone)).center();

        bench.drag(bench.line(Source::Vizlet, 1).center(), socket);
        assert_eq!(bench.layers(), [a, c]);
        let wires = bench.document.vizlet.graph.wires();
        let goes_on = |wire: &starvizion_model::Wire| wire.from.node == b && wire.to.node == second;
        assert!(wires.iter().any(goes_on));

        let from = bench.line(Source::Vizlet, 0).center();
        bench.drag(from, pos2(600.0, 780.0));
        assert_eq!(bench.layers(), [c], "let go on empty graph");
        assert!(bench.document.vizlet.graph.node(a).is_some());
    }

    #[test]
    fn x_on_a_line_takes_that_drawing_off_only() {
        let mut bench = Bench::new();
        let [a, _, c] = bench.with_three_drawings();
        let line = in_pin(&bench, Source::Vizlet, 1);
        click_notch_close(&mut bench, line);
        assert_eq!(bench.layers(), [a, c]);
    }

    #[test]
    fn a_new_synapse_lands_under_the_others_and_above_the_engrams_whichever_line_it_is_let_go_on() {
        let mut bench = Bench::new();
        let [a, b, c] = bench.with_three_drawings();
        let [first, _, _, second] = bench_nodes(&bench);
        plug_engram(&mut bench, first);
        let (graph, library) = (&mut bench.document.vizlet.graph, &mut bench.library);
        assert_eq!(add_pin(graph, library, fixed_of(a), second).refused, None);
        bench.frame(Vec::new());
        for (node, at) in [(first, 3), (second, 0)] {
            let edits = bench.plug_drawing(node, at);
            assert!(edits.graph_changed && edits.refused.is_none());
        }
        assert_eq!(bench.layers(), [first, second, a, b, c]);
        let new = bench.add(NewNode::Engram);
        assert!(bench.plug_drawing(new, 0).refused.is_none());
        assert_eq!(bench.layers(), [first, second, a, b, c, new]);
        let refused = bench.plug_drawing(b, 0).refused.unwrap();
        assert!(refused.contains("already plugged into"), "{refused}");
        assert_eq!(bench.layers(), [first, second, a, b, c, new]);
    }

    #[test]
    fn what_is_dropped_on_the_vizlet_is_drawn_at_once_and_dragged_above_it_is_in_front() {
        let mut bench = Bench::new();
        let [synapse, engram, ..] = bench_nodes(&bench);
        plug_engram(&mut bench, synapse);
        for (at, node) in [synapse, engram].into_iter().enumerate() {
            bench.plug_drawing(node, at);
        }
        let plugged_through = |bench: &Bench| -> Vec<bool> {
            let readings = Readings {
                signals: &bench.table,
                plugins: Plugins::none(),
                tried: None,
            };
            let mut runtime = Runtime::default();
            let of = (&bench.document.vizlet, crate::runtime::Draws::Layers);
            runtime.preview_of(of, &bench.library, readings, 0.0, true);
            let picture = runtime.picture(bench.document.vizlet.id()).unwrap();
            let layers = picture.layers.iter();
            layers.map(|layer| layer.opacity < 1.0).collect()
        };
        let mut half = self::synapse(&bench, synapse).clone();
        half.slots.set_formula("Opacity", Some("0.5"));
        bench.library.insert_synapse(half);
        let graph = &mut bench.document.vizlet.graph;
        let (_, glia) = add_node(
            graph,
            NewNode::Glia,
            GraphPosition::default(),
            &mut bench.library,
        );
        let NodeKind::Glia(id) = graph.node(glia.unwrap()).unwrap().kind else {
            panic!("not a Glia");
        };
        let mut shows = bench.library.glia(id).unwrap().clone();
        shows.set_in_synapse("Opacity", true);
        bench.library.insert_glia(shows);
        let to = Endpoint {
            node: synapse,
            port: Port::Glia,
        };
        graph
            .connect(fixed_of(glia.unwrap()), to, &bench.library)
            .unwrap();
        clear_around(&mut bench, engram);
        bench.move_node(
            engram,
            GraphPosition {
                x: -3000.0,
                y: 5000.0,
            },
        );
        for _ in 0..2 {
            bench.frame(Vec::new());
        }
        // Back to front: the Engram by itself, then the Synapse's.
        assert_eq!(plugged_through(&bench), [false, true]);

        let above = bench.line(Source::Vizlet, 0).center() - vec2(0.0, 3.0);
        bench.drag(bench.line(Source::Vizlet, 1).center(), above);
        assert_eq!(bench.layers(), [engram, synapse]);
        assert_eq!(plugged_through(&bench), [true, false]);
    }

    fn fixed_of(node: NodeId) -> Endpoint {
        Endpoint {
            node,
            port: Port::Fixed,
        }
    }

    #[test]
    fn a_piece_on_the_wrong_row_or_socket_or_what_draws_nothing_on_the_vizlet_is_refused() {
        let mut bench = Bench::new();
        let [xy, engram, glia, second] = bench_nodes(&bench);
        plug_engram(&mut bench, xy);
        let x_row = row(&bench, xy, "PositionX");
        let circle = out_pin(&bench, Source::Node(engram), 0);
        let on_vizlet = in_pin(&bench, Source::Vizlet, 0);
        bench.stick_node();
        let nodes_before = bench.document.vizlet.graph.nodes().len();

        let refusals = [
            with_viewer(&mut bench, |viewer, snarl| {
                let piece = graph_view::piece(snarl, circle).unwrap();
                viewer.edits = viewer.drop_piece(snarl, piece, "New Circle", x_row);
            }),
            drop_axis(&mut bench, 1, on_vizlet),
            drop_youtube(&mut bench, on_vizlet),
            bench.plug_drawing(glia, 0),
            // It has no Engram.
            bench.plug_drawing(second, 0),
        ];

        for edits in refusals {
            assert!(edits.refused.is_some() && edits.items.is_empty());
        }
        assert!(bench.layers().is_empty());
        let synapse = synapse(&bench, xy);
        assert!(synapse.inputs().is_empty() && synapse.objects().len() == 1);
        assert_eq!(
            bench.document.vizlet.graph.wires().len(),
            2,
            "the Engram and the Kinesis only"
        );
        assert_eq!(
            bench.document.vizlet.graph.nodes().len(),
            nodes_before,
            "a refused field's node goes again"
        );
    }

    #[test]
    fn signals_dropped_on_one_row_are_each_drawn_there_and_come_off_one_at_a_time() {
        let mut bench = Bench::new();
        let [xy, _, _, _] = bench_nodes(&bench);
        plug_engram(&mut bench, xy);
        clear_around(&mut bench, xy);
        for number in [1, 3] {
            let on = row(&bench, xy, "PositionX");
            let edits = drop_axis(&mut bench, number, on);
            assert!(edits.refused.is_none(), "{:?}", edits.refused);
        }
        bench.frame(Vec::new());
        assert_eq!(synapse(&bench, xy).inputs().len(), 2);
        assert_eq!(
            synapse(&bench, xy).slots.formula("PositionX"),
            Some("Axis1")
        );
        assert_eq!(bench.document.vizlet.graph.wires().len(), 4);
        let first = row(&bench, xy, "PositionX");
        let second = InPinId {
            input: first.input + 1,
            ..first
        };
        let (above, below) = (bench.row_rect(first), bench.row_rect(second));
        assert!(below.top() >= above.bottom(), "{above:?} {below:?}");
        let next_row = bench.row_rect(row(&bench, xy, "PositionY"));
        assert!(next_row.top() >= below.bottom(), "{below:?} {next_row:?}");

        for left in [1, 0] {
            let chip = bench.piece_rect(NameField::Slot(first));
            bench.click_screen(pos2(chip.right() - 10.0, chip.center().y));
            for _ in 0..3 {
                bench.frame(Vec::new());
            }
            assert_eq!(synapse(&bench, xy).inputs().len(), left);
            assert_eq!(bench.document.vizlet.graph.wires().len(), left + 2);
        }
        assert_eq!(synapse(&bench, xy).slots.formula("PositionX"), None);
        assert_eq!(row(&bench, xy, "PositionX"), first, "the row stays");
    }

    #[test]
    fn a_property_switched_on_adds_its_row_at_once_and_off_takes_it_and_its_signal() {
        let mut bench = Bench::new();
        let [xy, engram, _, _] = bench_nodes(&bench);
        plug_engram(&mut bench, xy);
        clear_around(&mut bench, xy);
        let fields = |bench: &Bench| {
            let node = in_pin(bench, Source::Node(xy), 0).node;
            let view = bench.document.snarl[node].synapse.as_ref().unwrap();
            let rows = view.rows.iter();
            rows.map(|row| row.row.field.clone()).collect::<Vec<_>>()
        };
        assert!(!fields(&bench).contains(&"Width".to_owned()));

        bench.click_property_switch(engram, "Width");
        assert!(fields(&bench).contains(&"Width".to_owned()));
        let on = row(&bench, xy, "Width");
        drop_axis(&mut bench, 1, on);
        assert_eq!(signal_wires_into(&bench, xy), 1);

        bench.click_property_switch(engram, "Width");
        assert!(!fields(&bench).contains(&"Width".to_owned()));
        assert_eq!(signal_wires_into(&bench, xy), 0);
        assert_eq!(synapse(&bench, xy).slots, Default::default());
    }

    impl Bench {
        /// Clicks the In Synapse switch of `property` on the node of the Engram at `node`, moved
        /// into view and opened for it.
        fn click_property_switch(&mut self, node: NodeId, property: &str) {
            let NodeKind::Engram(id) = self.document.vizlet.graph.node(node).unwrap().kind else {
                panic!("not an Engram");
            };
            let before = self.document.vizlet.graph.node(node).unwrap().position;
            // WHY: between the Synapse and the Vizlet's node, which would lie over its switches.
            let at = self.document.view.to_screen().inverse() * pos2(560.0, 60.0);
            self.toggle_draws(node);
            self.move_node(node, GraphPosition { x: at.x, y: at.y });
            let engram = self.library.engram(id).unwrap();
            let id = switch_id(engram, engram_rows::Place::Node, property);
            let switch = self.context.read_response(id).expect("the switch is drawn");
            let at = self.document.view.to_screen() * switch.rect.center();
            self.click_screen(at);
            self.toggle_draws(node);
            self.move_node(node, before);
        }

        fn toggle_draws(&mut self, node: NodeId) {
            let graph = &mut self.document.vizlet.graph;
            graph.toggle_section(node, Section::Draws).unwrap();
        }

        pub(super) fn move_node(&mut self, node: NodeId, to: GraphPosition) {
            self.document.vizlet.graph.move_node(node, to).unwrap();
            for _ in 0..3 {
                self.frame(Vec::new());
            }
        }

        /// Where the row `pin` was last drawn, on screen.
        pub(super) fn row_rect(&self, pin: InPinId) -> Rect {
            let id = Id::unique(("row", self.document.vizlet.id(), NameField::Slot(pin)));
            let rect = self
                .context
                .read_response(id)
                .expect("the row was drawn")
                .rect;
            self.document.view.to_screen() * rect
        }

        /// Drags `payload` in from outside the graph, as from Input sources, and lets go at
        /// `at`, on screen.
        pub(super) fn drop_at<T: std::any::Any + Send + Sync>(
            &mut self,
            payload: T,
            at: Pos2,
        ) -> Edits {
            egui::DragAndDrop::set_payload(&self.context, payload);
            self.frame(vec![Event::PointerMoved(at)]);
            self.frame(vec![Event::PointerMoved(at)]);
            let edits = self.frame(vec![Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }]);
            self.frame(Vec::new());
            edits
        }
    }

    #[test]
    fn a_signal_let_go_over_a_row_plugs_onto_it() {
        let mut bench = Bench::new();
        let [xy, _, _, _] = bench_nodes(&bench);
        plug_engram(&mut bench, xy);
        bench.frame(Vec::new());
        let at = bench.row_rect(row(&bench, xy, "PositionY")).center();

        let axis = bench.axis(1);
        let edits = bench.drop_at(axis, at);

        assert!(edits.refused.is_none(), "{:?}", edits.refused);
        assert_eq!(
            synapse(&bench, xy).slots.formula("PositionY"),
            Some("Axis1")
        );
    }

    #[test]
    fn after_a_signal_is_unplugged_another_still_plugs_in() {
        let mut bench = Bench::new();
        let [xy, _, _, _] = bench_nodes(&bench);
        plug_engram(&mut bench, xy);
        bench.frame(Vec::new());
        let at = bench.row_rect(row(&bench, xy, "PositionX")).center();
        let axis = bench.axis(1);
        bench.drop_at(axis, at);
        assert_eq!(
            synapse(&bench, xy).slots.formula("PositionX"),
            Some("Axis1")
        );
        let chip = bench.piece_rect(NameField::Slot(row(&bench, xy, "PositionX")));
        // × sits at the chip's right end.
        bench.click_screen(pos2(chip.right() - 10.0, chip.center().y));
        assert_eq!(
            synapse(&bench, xy).slots.formula("PositionX"),
            None,
            "× unplugged it"
        );

        for (number, field) in [(2, "PositionY"), (3, "PositionX")] {
            let at = bench.row_rect(row(&bench, xy, field)).center();
            let axis = bench.axis(number);
            let edits = bench.drop_at(axis, at);
            assert!(edits.refused.is_none(), "{field}: {:?}", edits.refused);
        }
        let synapse = synapse(&bench, xy);
        // WHY: the bench names every axis Axis1.
        assert_eq!(synapse.slots.formula("PositionY"), Some("Axis1"));
        assert_eq!(synapse.slots.formula("PositionX"), Some("Axis1_2"));
    }

    #[test]
    fn a_chip_dragged_off_one_row_and_let_go_on_another_moves_there_and_signals_still_plug_in() {
        let mut bench = Bench::new();
        let [xy, _, _, _] = bench_nodes(&bench);
        plug_engram(&mut bench, xy);
        bench.frame(Vec::new());
        let at = bench.row_rect(row(&bench, xy, "PositionX")).center();
        let axis = bench.axis(1);
        bench.drop_at(axis, at);
        let chip = bench
            .piece_rect(NameField::Slot(row(&bench, xy, "PositionX")))
            .center();
        let y_row = bench.row_rect(row(&bench, xy, "PositionY")).center();

        bench.frame(vec![Event::PointerMoved(chip)]);
        bench.frame(vec![Event::PointerButton {
            pos: chip,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }]);
        for step in 1..=6 {
            let to = chip + (y_row - chip) * (step as f32 / 6.0);
            bench.frame(vec![Event::PointerMoved(to)]);
        }
        bench.frame(vec![Event::PointerButton {
            pos: y_row,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }]);
        bench.frame(Vec::new());

        let moved = synapse(&bench, xy);
        assert_eq!(moved.slots.formula("PositionX"), None);
        assert_eq!(moved.slots.formula("PositionY"), Some("Axis1"));
        let at = bench.row_rect(row(&bench, xy, "PositionX")).center();
        let axis = bench.axis(2);
        let edits = bench.drop_at(axis, at);
        assert!(edits.refused.is_none(), "{:?}", edits.refused);
        assert!(
            synapse(&bench, xy).slots.formula("PositionX").is_some(),
            "a Signal still plugs in"
        );
    }

    #[test]
    fn a_signal_let_go_where_two_synapses_overlap_goes_to_the_top_one_only() {
        let mut bench = Bench::new();
        let [xy, _, _, second] = bench_nodes(&bench);
        plug_engram(&mut bench, xy);
        bench.frame(Vec::new());
        let at = bench.row_rect(row(&bench, xy, "PositionY")).center();
        let header = |bench: &Bench, node| {
            let position = bench.document.vizlet.graph.node(node).unwrap().position;
            let on = on_header(position);
            bench.document.view.to_screen() * pos2(on.x, on.y)
        };
        // The second Synapse, with no Engram, dragged by its header over that row: it is on top.
        let from = header(&bench, second);
        bench.drag(from, at);
        let axis = bench.axis(1);

        let refused = bench.drop_at(axis.clone(), at).refused;

        let refused = refused.expect("the top Synapse has no rows to take it");
        assert!(refused.contains("drop an Engram on it first"), "{refused}");
        let under = synapse(&bench, xy).slots.formula("PositionY");
        assert_eq!(under, None, "the Synapse underneath took it too");

        // Dragged a little by its header, the first Synapse comes on top, and its row takes it.
        let from = header(&bench, xy);
        bench.drag(from, from + vec2(20.0, 0.0));
        let at = bench.row_rect(row(&bench, xy, "PositionY")).center();

        let edits = bench.drop_at(axis, at);

        assert!(edits.refused.is_none(), "{:?}", edits.refused);
        assert_eq!(
            synapse(&bench, xy).slots.formula("PositionY"),
            Some("Axis1")
        );
    }

    #[test]
    fn a_signal_let_go_on_a_synapse_off_its_rows_is_refused_and_adds_no_node() {
        let mut bench = Bench::new();
        let [xy, _, _, second] = bench_nodes(&bench);
        plug_engram(&mut bench, xy);
        bench.frame(Vec::new());
        let axis = bench.axis(1);
        let nodes = bench.document.vizlet.graph.nodes().len();
        let x_row = bench.row_rect(row(&bench, xy, "PositionX"));
        let heading = heading_of(&bench, xy);
        // On a Synapse with no Engram, just above its drop zone.
        let socket = bench.piece_rect(NameField::Slot(drop_zone(&bench, second)));
        let empty = pos2(socket.center().x, socket.top() - 8.0);

        for (at, says) in [
            (heading, "rows, such as Fill colour, Position X"),
            (empty, "drop an Engram on it first"),
        ] {
            let refused = bench.drop_at(axis.clone(), at).refused.expect("refused");
            assert!(refused.contains(says), "{refused}");
        }
        for at in [heading, empty, x_row.center()] {
            let edits = bench.drop_at(DraggedInput::Device(stick()), at);
            let refused = edits
                .refused
                .expect("a whole device is refused on a Synapse");
            assert!(refused.contains("drag one of its Signals"), "{refused}");
        }

        assert_eq!(
            bench.document.vizlet.graph.nodes().len(),
            nodes,
            "no loose node"
        );
        assert!(synapse(&bench, xy).inputs().is_empty());
        assert!(synapse(&bench, second).inputs().is_empty());
    }

    #[test]
    fn x_removes_a_notch_with_what_is_plugged_in() {
        let mut bench = Bench::new();
        let [xy, ..] = bench_nodes(&bench);
        plug_engram(&mut bench, xy);
        bench.plug_drawing(xy, 0);
        assert_eq!(bench.layers(), [xy]);
        let object = synapse(&bench, xy).objects()[0];

        let edits = with_viewer(&mut bench, |viewer, _| viewer.remove_slot(xy, object));

        assert!(matches!(edits.items[..], [Item::Synapse(_)]));
        assert!(synapse(&bench, xy).objects().is_empty());
        let wires = bench.document.vizlet.graph.wires();
        assert!(
            wires.iter().all(|wire| wire.to.port == Port::Kinesis),
            "the Engram's wire goes"
        );
        assert!(bench.layers().is_empty(), "it draws nothing now");
    }

    #[test]
    fn a_new_nodes_title_opens_with_its_name_selected_and_enter_keeps_what_was_typed() {
        let mut bench = Bench::new();
        let node = bench.add(NewNode::Synapse);
        let naming = bench.document.naming.as_ref().expect("the title is open");
        assert_eq!(naming.field, NameField::Title(Source::Node(node)));
        assert_eq!(naming.text, "New Synapse 3", "the graph has two already");

        bench.type_text("Pitch Gauge");
        let edits = bench.press(Key::Enter);

        assert_eq!(
            edits.renamed,
            [(NameOf::Item(node), "Pitch Gauge".to_owned())],
            "the typed text replaced the selected name"
        );
        assert!(bench.document.naming.is_none());
    }

    impl Bench {
        pub(super) fn double_click(&mut self, at: GraphPosition) {
            let pos = self.document.view.to_screen() * pos2(at.x, at.y);
            self.frame(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false, true, false] {
                self.frame(vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }]);
            }
        }
    }

    #[test]
    fn a_double_click_on_any_title_opens_it_for_renaming() {
        let mut bench = Bench::new();
        bench
            .document
            .vizlet
            .graph
            .add_node(
                NodeKind::Device(stick()),
                GraphPosition {
                    x: -300.0,
                    y: 300.0,
                },
                &bench.library,
            )
            .unwrap();
        for _ in 0..2 {
            bench.frame(Vec::new());
        }
        let mut titles: Vec<(GraphPosition, Source, NameOf)> = bench
            .document
            .vizlet
            .graph
            .nodes()
            .iter()
            .map(|node| (node.position, Source::Node(node.id), NameOf::Item(node.id)))
            .collect();
        let vizlet_at = bench.document.vizlet.graph.vizlet_node_position;
        titles.push((vizlet_at, Source::Vizlet, NameOf::Vizlet));

        // WHY: a node clicked comes to the front; from the lowest up, none then covers the next
        // title on the bench's tight layout.
        titles.sort_by(|a, b| b.0.y.total_cmp(&a.0.y));
        for (position, source, of) in titles {
            bench.double_click(on_header(position));
            let naming = bench.document.naming.take();
            let naming = naming.unwrap_or_else(|| panic!("{source:?}'s title is open"));
            assert_eq!(naming.field, NameField::Title(source));
            assert_eq!(naming.of, of);
            // WHY: egui counts clicks by time; the next title's two clicks must not make this
            // one a triple click.
            for _ in 0..10 {
                bench.frame(Vec::new());
            }
        }
    }

    /// The point on the right edge of `frame`, half way down, where its grip is.
    fn right_edge(frame: Rect) -> Pos2 {
        pos2(frame.right() - 2.0, frame.center().y)
    }

    #[test]
    fn a_synapse_dragged_by_its_bottom_right_corner_grows_and_keeps_its_size_in_the_graph() {
        let mut bench = Bench::new();
        let [synapse, _, _, _] = bench_nodes(&bench);
        let source = Source::Node(synapse);
        let before = bench.frame_rect(source);
        let corner = before.max - vec2(2.0, 2.0);

        bench.drag(corner, corner + vec2(120.0, 60.0));

        let after = bench.frame_rect(source);
        assert!(
            (after.width() - before.width() - 120.0).abs() < 2.0,
            "{before:?} to {after:?}"
        );
        assert!(
            (after.height() - before.height() - 60.0).abs() < 2.0,
            "{before:?} to {after:?}"
        );
        assert!(
            (after.min - before.min).length() < 1.0,
            "{before:?} to {after:?}"
        );
        assert!(
            bench
                .document
                .vizlet
                .graph
                .node(synapse)
                .unwrap()
                .size
                .width
                .is_some()
        );
        // WHY: drawn again from the graph alone, as when the Vizlet is opened again.
        bench.document.snarl = Snarl::new();
        for _ in 0..3 {
            bench.frame(Vec::new());
        }
        let reopened = bench.frame_rect(source);
        assert!(
            (reopened.size() - after.size()).length() < 1.0,
            "{after:?} to {reopened:?}"
        );
    }

    #[test]
    fn a_synapse_narrows_below_its_usual_width_when_an_edge_is_dragged_in() {
        let mut bench = Bench::new();
        let [synapse, _, _, _] = bench_nodes(&bench);
        let source = Source::Node(synapse);
        let before = bench.frame_rect(source);

        bench.drag(right_edge(before), right_edge(before) - vec2(110.0, 0.0));

        let after = bench.frame_rect(source);
        assert!(
            (before.width() - after.width() - 110.0).abs() < 2.0,
            "{before:?} to {after:?}"
        );
    }

    #[test]
    fn dragging_an_edge_out_and_back_in_leaves_a_synapse_as_it_was() {
        let mut bench = Bench::new();
        let [synapse, _, _, _] = bench_nodes(&bench);
        let source = Source::Node(synapse);
        let before = bench.frame_rect(source);

        for _ in 0..3 {
            let frame = bench.frame_rect(source);
            bench.drag(right_edge(frame), right_edge(frame) + vec2(60.0, 0.0));
            let frame = bench.frame_rect(source);
            bench.drag(right_edge(frame), right_edge(frame) - vec2(60.0, 0.0));
        }

        let after = bench.frame_rect(source);
        assert!(
            (after.width() - before.width()).abs() < 2.0,
            "{before:?} to {after:?}"
        );
    }

    #[test]
    fn a_synapse_stops_at_its_smallest_width_and_grows_again_at_once() {
        let mut bench = Bench::new();
        let [synapse, _, _, _] = bench_nodes(&bench);
        let source = Source::Node(synapse);
        plug_engram(&mut bench, synapse);
        clear_around(&mut bench, synapse);
        let x = row(&bench, synapse, "PositionX");
        let before = bench.frame_rect(source);

        bench.drag(right_edge(before), right_edge(before) - vec2(600.0, 0.0));

        let smallest = bench.frame_rect(source);
        let row = bench.row_rect(x);
        assert!(row.width() < 285.0, "{row:?}");
        let margin = row.left() - smallest.left();
        assert!(
            (smallest.right() - row.right() - margin).abs() < 12.0,
            "the row fills the node: {smallest:?} {row:?}"
        );
        assert!((smallest.min - before.min).length() < 1.0);
        // WHY: a size kept below the smallest would leave the edge behind the pointer.
        bench.drag(right_edge(smallest), right_edge(smallest) + vec2(30.0, 0.0));
        let grown = bench.frame_rect(source);
        assert!(
            (grown.width() - smallest.width() - 30.0).abs() < 2.0,
            "{smallest:?} {grown:?}"
        );
    }

    #[test]
    fn a_synapse_left_edge_dragged_out_moves_it_and_keeps_its_right_edge() {
        let mut bench = Bench::new();
        let [synapse, _, _, _] = bench_nodes(&bench);
        let source = Source::Node(synapse);
        let before = bench.frame_rect(source);
        let edge = pos2(before.left() + 2.0, before.center().y);

        bench.drag(edge, edge - vec2(80.0, 0.0));

        let after = bench.frame_rect(source);
        assert!(
            (after.left() - (before.left() - 80.0)).abs() < 2.0,
            "{before:?} to {after:?}"
        );
        assert!(
            (after.right() - before.right()).abs() < 2.0,
            "{before:?} to {after:?}"
        );
    }

    #[test]
    fn a_resized_synapses_rows_take_the_change() {
        let mut bench = Bench::new();
        let [synapse, _, _, _] = bench_nodes(&bench);
        let source = Source::Node(synapse);
        plug_engram(&mut bench, synapse);
        clear_around(&mut bench, synapse);
        let x = row(&bench, synapse, "PositionX");
        for moved in [140.0, -100.0] {
            let frame = bench.frame_rect(source);
            let before = bench.row_rect(x).width();
            bench.drag(right_edge(frame), right_edge(frame) + vec2(moved, 0.0));
            let after = bench.row_rect(x).width();
            assert!((after - before - moved).abs() < 2.0, "{before} to {after}");
        }
    }

    #[test]
    fn a_synapse_bottom_edge_still_makes_it_taller() {
        let mut bench = Bench::new();
        let [synapse, _, _, _] = bench_nodes(&bench);
        let source = Source::Node(synapse);
        let before = bench.frame_rect(source);
        let edge = pos2(before.center().x, before.bottom() - 2.0);

        bench.drag(edge, edge + vec2(0.0, 40.0));

        let after = bench.frame_rect(source);
        assert!(
            (after.height() - before.height() - 40.0).abs() < 2.0,
            "{before:?} to {after:?}"
        );
        assert!(
            (after.width() - before.width()).abs() < 2.0,
            "{before:?} to {after:?}"
        );
    }

    /// The bench with one node of each kind, far apart, a Synapse on the Vizlet's list, and those
    /// nodes.
    fn one_of_each_kind() -> (Bench, Vec<Source>) {
        let mut bench = Bench::new();
        let [synapse, engram, glia, spare] = bench_nodes(&bench);
        plug_engram(&mut bench, synapse);
        let graph = &mut bench.document.vizlet.graph;
        // WHY: out of the way, or it is under the corner of the Synapse looked at.
        let away = GraphPosition { x: -4000.0, y: 0.0 };
        graph.move_node(spare, away).unwrap();
        let device = graph
            .add_node(
                NodeKind::Device(stick()),
                GraphPosition::default(),
                &bench.library,
            )
            .unwrap();
        let (_, kinesis) = add_node(
            graph,
            NewNode::Kinesis,
            GraphPosition::default(),
            &mut bench.library,
        );
        let kinesis = kinesis.unwrap();
        graph.toggle_section(glia, Section::Node).unwrap();
        // WHY: with every row they are taller than the screen, and their bottom edges out of reach.
        for section in starvizion_model::GLIA_GROUPS.map(|(group, _)| group) {
            let is_open = !graph.node(glia).unwrap().folded.contains(&section);
            if is_open {
                graph.toggle_section(glia, section).unwrap();
            }
        }
        graph.set_rows_view(synapse, RowsView::Filled).unwrap();
        graph.toggle_section(kinesis, Section::Transform).unwrap();
        graph.add_layer(synapse, &bench.library).unwrap();
        let nodes = [synapse, engram, glia, device, kinesis];
        for (index, node) in nodes.into_iter().enumerate() {
            let x = 2000.0 * index as f32;
            graph.move_node(node, GraphPosition { x, y: 0.0 }).unwrap();
        }
        graph.vizlet_node_position = GraphPosition { x: -2000.0, y: 0.0 };
        let at = GraphPosition { x: -6000.0, y: 0.0 };
        let cortex = graph.add_cortex("Spare", vec![spare], at, &bench.library);
        let cortex = cortex.unwrap();
        graph.close_cortex(cortex, at);
        let mut sources: Vec<Source> = nodes.into_iter().map(Source::Node).collect();
        sources.extend([Source::Vizlet, Source::Cortex(cortex)]);
        (bench, sources)
    }

    /// Moves the graph so that `source`'s node is at the top left of the screen, and draws it.
    fn look_at(bench: &mut Bench, source: Source) {
        let graph = &bench.document.vizlet.graph;
        let at = match source {
            Source::Node(node) => graph.node(node).unwrap().position,
            Source::Vizlet => graph.vizlet_node_position,
            Source::Cortex(id) => graph.cortex(id).unwrap().closed_position,
        };
        bench.document.view =
            GraphView::new(Some(Place::full_size(vec2(60.0 - at.x, 60.0 - at.y))));
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
    }

    fn node_size(bench: &Bench, source: Source) -> GraphSize {
        let graph = &bench.document.vizlet.graph;
        match source {
            Source::Node(node) => graph.node(node).unwrap().size,
            Source::Vizlet => graph.vizlet_node_size,
            Source::Cortex(id) => graph.cortex(id).unwrap().size,
        }
    }

    #[test]
    fn every_kind_of_node_is_resized_by_its_edges_and_is_the_same_when_opened_again() {
        let (mut bench, sources) = one_of_each_kind();
        let window = bench.document.vizlet.window.clone();
        let vizlet = bench.document.vizlet.id();
        let drawn = bench.library.whole_vizlet(vizlet).unwrap();
        for source in sources {
            look_at(&mut bench, source);
            let usual = bench.frame_rect(source);
            assert_eq!(node_size(&bench, source), GraphSize::default());

            bench.drag(right_edge(usual), right_edge(usual) + vec2(90.0, 0.0));
            let wider = bench.frame_rect(source);
            // WHY: only across: a note that wraps takes fewer lines on a wider node.
            let by = wider.width() - usual.width();
            assert!((by - 90.0).abs() < 2.0, "{source:?} {by}");
            assert_eq!(node_size(&bench, source).height, None, "{source:?}");

            bench.drag(right_edge(wider), right_edge(wider) - vec2(70.0, 0.0));
            let narrower = bench.frame_rect(source);
            let by = narrower.width() - wider.width();
            assert!((by + 70.0).abs() < 2.0, "{source:?} {by}");

            let corner = narrower.max - vec2(2.0, 2.0);
            bench.drag(corner, corner + vec2(30.0, 40.0));
            let taller = bench.frame_rect(source);
            let by = taller.size() - narrower.size();
            assert!((by - vec2(30.0, 40.0)).length() < 2.0, "{source:?} {by:?}");
            assert!((taller.min - usual.min).length() < 1.0, "{source:?}");

            // WHY: drawn again from the graph alone, as when the Vizlet is opened again.
            bench.document.snarl = Snarl::new();
            for _ in 0..4 {
                bench.frame(Vec::new());
            }
            let reopened = bench.frame_rect(source);
            assert!(
                (reopened.size() - taller.size()).length() < 1.0,
                "{source:?}: {taller:?} to {reopened:?}"
            );
        }
        assert_eq!(bench.document.vizlet.window, window);
        let after = bench.library.whole_vizlet(vizlet).unwrap();
        assert_eq!(after.engrams, drawn.engrams, "no drawing changed");
        assert_eq!(after.synapses, drawn.synapses);
    }

    /// How often egui says in `shape` that something ends between two pixels.
    fn warnings(shape: &egui::Shape) -> usize {
        match shape {
            egui::Shape::Text(text) => usize::from(text.galley.text() == "Unaligned"),
            egui::Shape::Vec(shapes) => shapes.iter().map(warnings).sum(),
            _ => 0,
        }
    }

    #[test]
    fn a_node_dragged_to_a_part_of_a_point_ends_on_a_whole_one() {
        let (mut bench, sources) = one_of_each_kind();
        let sizes = [(331.37, 400.613), (250.9, 120.77)];
        let text_sizes = [0.9, 1.0, 1.2, 1.5];
        let cases = (sources.into_iter())
            .flat_map(|source| text_sizes.map(|text_size| (source, text_size)));
        for (source, text_size) in cases {
            bench.context.set_zoom_factor(text_size);
            look_at(&mut bench, source);
            for (width, height) in sizes {
                let size = GraphSize {
                    width: Some(width),
                    height: Some(height),
                };
                let graph = &mut bench.document.vizlet.graph;
                match source {
                    Source::Vizlet => graph.vizlet_node_size = size,
                    Source::Node(node) => graph.resize_node(node, size).unwrap(),
                    Source::Cortex(cortex) => graph.resize_cortex(cortex, size),
                }
                for _ in 0..6 {
                    bench.frame(Vec::new());
                }
                let (_, output) = bench.frame_as(Vec::new(), |_| {});
                let shapes = output.shapes.iter();
                let found: usize = shapes.map(|shape| warnings(&shape.shape)).sum();
                assert_eq!(found, 0, "{source:?} at {width} x {height}, {text_size}");
                assert_eq!(node_size(&bench, source), size, "what is saved stays");
            }
        }
    }

    #[test]
    fn every_kind_of_node_stops_at_its_smallest_and_shows_the_resize_cursor() {
        let (mut bench, sources) = one_of_each_kind();
        for source in sources {
            look_at(&mut bench, source);
            let usual = bench.frame_rect(source);
            let at = right_edge(usual);
            bench.frame(vec![Event::PointerMoved(at)]);
            let (_, output) = bench.frame_as(Vec::new(), |_| {});
            let cursor = output.platform_output.cursor_icon;
            assert_eq!(cursor, egui::CursorIcon::ResizeHorizontal, "{source:?}");

            bench.drag(at, at - vec2(700.0, 0.0));
            let smallest = bench.frame_rect(source);
            let (_, shown) = (bench.document.snarl.node_ids())
                .find(|(_, node)| node.source == source)
                .unwrap();
            let title = bench.document.titles.get(&source).copied().unwrap_or(0.0);
            // WHY: a new Engram's sections are folded, and so are the Glia's here.
            let folded = matches!(shown.kind, Kind::Engram | Kind::Glia);
            let least = node_resize::smallest_width(shown.kind, folded).max(title.ceil());
            let kept = node_size(&bench, source).width.unwrap();
            assert!(
                (kept - least).abs() < 0.6,
                "{source:?}: {kept}, not {least}"
            );
            assert!(smallest.width() <= usual.width() + 1.0, "{source:?}");
            assert!((smallest.min - usual.min).length() < 1.0, "{source:?}");

            let edge = right_edge(smallest);
            bench.drag(edge, edge + vec2(30.0, 0.0));
            let grown = bench.frame_rect(source).width() - smallest.width();
            assert!((grown - 30.0).abs() < 2.0, "{source:?}: {grown}");
        }
    }

    #[test]
    fn a_node_pushed_up_against_its_rows_goes_on_fitting_them() {
        let (mut bench, sources) = one_of_each_kind();
        for source in sources {
            look_at(&mut bench, source);
            let usual = bench.frame_rect(source);
            let bottom = |frame: Rect| pos2(frame.center().x, frame.bottom() - 2.0);
            bench.drag(bottom(usual), bottom(usual) + vec2(0.0, 50.0));
            let taller = bench.frame_rect(source);
            assert!(taller.height() > usual.height() + 40.0, "{source:?}");
            bench.drag(bottom(taller), bottom(taller) - vec2(0.0, 200.0));
            assert_eq!(node_size(&bench, source).height, None, "{source:?}");
            let fitting = bench.frame_rect(source);
            assert!(
                (fitting.height() - usual.height()).abs() < 2.0,
                "{source:?}"
            );
        }
    }

    #[test]
    fn a_line_of_a_resized_list_fills_the_node_and_keeps_its_cross_inside() {
        let (mut bench, _) = one_of_each_kind();
        let source = Source::Vizlet;
        look_at(&mut bench, source);
        let field = NameField::Slot(in_pin(&bench, source, 0));
        let line = bench.piece_rect(field).width();
        for by in [150.0, -100.0] {
            let edge = right_edge(bench.frame_rect(source));
            bench.drag(edge, edge + vec2(by, 0.0));
            let (frame, now) = (bench.frame_rect(source), bench.piece_rect(field));
            assert!(now.right() < frame.right() - 20.0, "{now:?} in {frame:?}");
        }
        assert!(bench.piece_rect(field).width() > line);
    }

    #[test]
    fn a_node_still_moves_when_dragged_by_its_title() {
        let mut bench = Bench::new();
        let [_, engram, _, _] = bench_nodes(&bench);
        let before = bench.document.vizlet.graph.node(engram).unwrap().position;
        let from = bench.document.view.to_screen() * {
            let at = on_header(before);
            pos2(at.x, at.y)
        };

        bench.frame(vec![Event::PointerMoved(from)]);
        bench.frame(vec![Event::PointerButton {
            pos: from,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }]);
        for step in 1..=5 {
            bench.frame(vec![Event::PointerMoved(
                from + vec2(10.0 * step as f32, 0.0),
            )]);
        }
        bench.frame(vec![Event::PointerButton {
            pos: from + vec2(50.0, 0.0),
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }]);

        let after = bench.document.vizlet.graph.node(engram).unwrap().position;
        assert!(after.x > before.x + 20.0, "{before:?} to {after:?}");
        assert!(bench.document.naming.is_none());
    }

    #[test]
    fn a_title_renamed_after_a_double_click_renames_the_node() {
        let mut bench = Bench::new();
        let [xy, _, _, _] = bench_nodes(&bench);
        let at = bench.document.vizlet.graph.node(xy).unwrap().position;

        bench.double_click(on_header(at));
        bench.frame(Vec::new());
        bench.type_text("Pitch Gauge");
        let edits = bench.press(Key::Enter);

        assert_eq!(
            edits.renamed,
            [(NameOf::Item(xy), "Pitch Gauge".to_owned())]
        );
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
    fn a_click_on_a_rows_chip_names_the_piece_plugged_in_and_a_drag_pulls_it_off() {
        let mut bench = Bench::new();
        let [xy, _, _, _] = bench_nodes(&bench);
        plug_engram(&mut bench, xy);
        let on = row(&bench, xy, "PositionX");
        drop_axis(&mut bench, 1, on);
        bench.frame(Vec::new());
        let field = NameField::Slot(row(&bench, xy, "PositionX"));
        let at = bench.piece_rect(field).center();

        bench.click_screen(at);
        let naming = bench.document.naming.take().expect("the slot is open");
        assert!(matches!(naming.of, NameOf::Signal(..)), "{:?}", naming.of);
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
        assert_eq!(
            bench.document.vizlet.graph.wires().len(),
            2,
            "the Signal was pulled off; the Engram and the Kinesis stay"
        );
        assert!(synapse(&bench, xy).slots.formula("PositionX").is_none());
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
    fn renaming_on_the_piece_renames_the_item_it_names() {
        let mut bench = Bench::new();
        let [xy, engram, glia, _] = bench_nodes(&bench);
        let mut names = DeviceNames::default();

        for (node, name) in [(xy, "Pitch Gauge"), (engram, "Dot"), (glia, "Soft")] {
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
    }

    #[test]
    fn a_blank_or_unchanged_name_on_a_piece_renames_nothing() {
        let mut bench = Bench::new();
        let [xy, _, _, _] = bench_nodes(&bench);
        let mut names = DeviceNames::default();

        for (of, typed) in [(NameOf::Item(xy), "   "), (NameOf::Item(xy), "New Synapse")] {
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
        let mut names = names_with_stick();
        let signals = SignalTable::default();
        let (device, node) = (stick().device, bench.stick_node());
        let (kind, number) = (SignalKind::Axis, NonZeroU16::MIN);
        let of = NameOf::Signal(node, kind, number);

        let saved = rename_in(&mut bench, &of, "Roll (L)", &mut names);

        assert!(
            saved.is_none(),
            "no Vizlet file changes for a Signal's name"
        );
        let name = names.signal_name(&device, kind, number, &signals);
        assert_eq!(name, Some("Roll (L)"));
        rename_in(&mut bench, &of, " ", &mut names);
        let name = names.signal_name(&device, kind, number, &signals);
        assert_eq!(
            name, None,
            "a blank name gives the Signal its own name back"
        );
        rename_in(&mut bench, &NameOf::Item(node), "Left stick", &mut names);
        assert_eq!(names.device_name(&device, &signals), Some("Left stick"));
    }

    impl Bench {
        /// Where the Vizlet node's button for `switch` was last drawn, on screen.
        fn switch_rect(&self, switch: window_controls::Switch) -> Rect {
            let row = Id::unique(("window_controls", self.document.vizlet.id()));
            let rect = self
                .context
                .read_response(switch.id(row))
                .expect("the switch was drawn")
                .rect;
            self.document.view.to_screen() * rect
        }

        /// Clicks the Vizlet node's button for `switch`. Returns what the graph did on the
        /// frame the button was let go.
        fn click_switch(&mut self, switch: window_controls::Switch) -> Edits {
            let pos = self.switch_rect(switch).center();
            self.frame(vec![Event::PointerMoved(pos)]);
            self.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            }]);
            self.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }])
        }
    }

    /// The window setting `switch` changes.
    fn switch_setting(window: &WindowSettings, switch: window_controls::Switch) -> bool {
        match switch {
            window_controls::Switch::OnTop => window.always_on_top,
            window_controls::Switch::ClickThrough => window.click_through,
            window_controls::Switch::Locked => window.locked,
            window_controls::Switch::OpenAtStart => window.open_at_start,
            window_controls::Switch::Outline => window.outline,
        }
    }

    #[test]
    fn each_switch_on_the_vizlet_node_flips_its_window_setting_and_back() {
        let mut bench = Bench::new();

        for switch in window_controls::Switch::ALL {
            let before = switch_setting(&bench.document.vizlet.window, switch);

            let edits = bench.click_switch(switch);

            let window = &bench.document.vizlet.window;
            assert_eq!(
                switch_setting(window, switch),
                !before,
                "{switch:?} flipped"
            );
            assert!(edits.window_changed, "{switch:?} reported to be saved");
            assert!(!edits.graph_changed, "{switch:?} left the graph alone");
            bench.click_switch(switch);
            let window = &bench.document.vizlet.window;
            assert_eq!(switch_setting(window, switch), before, "{switch:?} back");
        }
    }

    impl Bench {
        /// Where the Vizlet node's On/Off button was last drawn, on screen.
        fn on_off_rect(&self) -> Rect {
            let button = self
                .context
                .read_response(on_off_id(self.document.vizlet.id()));
            self.document.view.to_screen() * button.expect("the button was drawn").rect
        }
    }

    #[test]
    fn on_off_asks_for_the_other_state_and_changes_nothing_of_the_vizlet() {
        let mut bench = Bench::new();
        let before = bench.document.vizlet.clone();
        for is_on in [false, true] {
            bench.is_on = is_on;
            let pos = bench.on_off_rect().center();
            let press = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            bench.frame(vec![Event::PointerMoved(pos)]);
            bench.frame(vec![press(true)]);

            let edits = bench.frame(vec![press(false)]);

            assert_eq!(edits.turn, Some(!is_on));
            assert!(!edits.window_changed && !edits.graph_changed);
            assert_eq!(bench.document.vizlet, before);
            assert_eq!(bench.frame(Vec::new()).turn, None, "asked for once");
        }
    }

    #[test]
    fn on_off_is_first_in_the_row_and_all_six_fit_the_narrowest_vizlet_node() {
        let (mut bench, _) = one_of_each_kind();
        look_at(&mut bench, Source::Vizlet);
        let at = right_edge(bench.frame_rect(Source::Vizlet));
        bench.drag(at, at - vec2(700.0, 0.0));
        for _ in 0..3 {
            bench.frame(Vec::new());
        }
        let node = bench.frame_rect(Source::Vizlet);
        let mut before = bench.on_off_rect();
        let margin = before.left() - node.left();
        for switch in window_controls::Switch::ALL {
            let rect = bench.switch_rect(switch);
            assert!(rect.left() > before.right(), "{switch:?}");
            assert!((rect.center().y - before.center().y).abs() < 0.1);
            assert!((rect.size() - before.size()).length() < 0.1);
            before = rect;
        }
        let right = node.right() - before.right();
        assert!(right >= 6.0, "{right} right of the last, {margin} left");
    }

    #[test]
    fn a_switch_flips_only_its_own_setting() {
        let mut bench = Bench::new();
        let before = bench.document.vizlet.window.clone();

        bench.click_switch(window_controls::Switch::Locked);

        let after = &bench.document.vizlet.window;
        assert!(after.locked);
        assert_eq!(after.always_on_top, before.always_on_top);
        assert_eq!(after.click_through, before.click_through);
        assert_eq!(after.open_at_start, before.open_at_start);
        assert_eq!(after.outline, before.outline);
        assert_eq!(after.position, before.position);
    }

    #[test]
    fn a_switch_starts_from_the_setting_the_vizlet_window_tab_left() {
        let mut bench = Bench::new();
        // WHY: the Vizlet Window tab changes the open document's window settings in place.
        bench.document.vizlet.window.locked = true;
        bench.frame(Vec::new());

        bench.click_switch(window_controls::Switch::Locked);

        assert!(
            !bench.document.vizlet.window.locked,
            "unlocked, not locked again"
        );
    }

    #[test]
    fn a_switch_flipped_on_the_graph_goes_into_the_library_to_be_saved() {
        let mut library = Library::default();
        let vizlet = new_vizlet(&library, WindowPosition::default());
        let id = vizlet.id();
        library.insert_vizlet(vizlet);
        let mut editor = GraphEditor::default();
        editor.open(id, &library);
        let context = crate::theme::main_window_context();
        for _ in 0..3 {
            draw(&mut editor, &mut library, &context, Vec::new());
        }
        let row = Id::unique(("window_controls", id));
        let switch = window_controls::Switch::ClickThrough;
        let index = editor.document_index(id).expect("the Vizlet is open");
        let rect = context
            .read_response(switch.id(row))
            .expect("the switch was drawn")
            .rect;
        let pos = editor.documents[index].view.to_screen() * rect.center();

        let mut changed = Vec::new();
        let mut names = DeviceNames::default();
        let signals = SignalTable::default();
        let press = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        for event in [Event::PointerMoved(pos), press(true), press(false)] {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
                events: vec![event],
                ..RawInput::default()
            };
            let mut output = context.run_ui(input, |ui| {
                changed.extend(editor.show(
                    ui,
                    &mut library,
                    &signals,
                    &mut names,
                    (&SystemFonts::none(), Plugins::none(), &Runtime::default()),
                    (
                        Templates {
                            vizlets: &[],
                            picture_of: &mut |_| None,
                        },
                        &no_windows(),
                    ),
                ));
            });
            output.textures_delta.clear();
        }

        assert!(library.vizlet(id).unwrap().window.click_through);
        assert!(
            changed
                .iter()
                .any(|item| matches!(item, Item::Vizlet(saved) if saved.window.click_through)),
            "the Vizlet is handed back to be saved"
        );
    }

    #[test]
    fn the_switches_stay_just_under_the_title_however_many_layers_there_are() {
        let mut bench = Bench::new();
        let above = |bench: &Bench| {
            window_controls::Switch::ALL
                .map(|switch| bench.switch_rect(switch))
                .into_iter()
                .reduce(|a, b| a.union(b))
                .expect("three switches")
        };
        let before = above(&bench);
        let [_, first, ..] = bench_nodes(&bench);
        let engrams = [
            first,
            bench.add(NewNode::Engram),
            bench.add(NewNode::Engram),
        ];
        let graph = &mut bench.document.vizlet.graph;
        graph.set_layers(engrams.to_vec(), &bench.library).unwrap();
        for _ in 0..3 {
            bench.frame(Vec::new());
        }

        let switches = above(&bench);
        assert_eq!(switches, before, "the switches did not move");
        let slots = bench.document.vizlet.graph.layers().len() + 1;
        assert_eq!(slots, 4, "three layers and the socket");
        let x_box = bench.number_rect(window_controls::Number::X);
        let size_boxes = window_controls::Number::SIZE.map(|number| bench.number_rect(number));
        for input in 0..slots {
            let slot = bench.piece_rect(NameField::Slot(in_pin(&bench, Source::Vizlet, input)));
            assert!(
                switches.bottom() <= slot.top() && x_box.bottom() <= slot.top(),
                "slot {input} is below the switches and X"
            );
            for size_box in size_boxes {
                assert!(
                    slot.bottom() <= size_box.top(),
                    "W and H are below slot {input}"
                );
            }
        }
    }

    impl Bench {
        /// Where the Vizlet node's box for `number` was last drawn, on screen.
        fn number_rect(&self, number: window_controls::Number) -> Rect {
            let row = Id::unique(("window_controls", self.document.vizlet.id()));
            let rect = self
                .context
                .read_response(number.id(row))
                .expect("the box was drawn")
                .rect;
            self.document.view.to_screen() * rect
        }

        /// Clicks into the box for `number`, selects what is in it and types `text` over it.
        /// Returns what the graph did on the last frame.
        fn type_number(&mut self, number: window_controls::Number, text: &str) -> Edits {
            self.click_screen(self.number_rect(number).center());
            self.frame(vec![Event::Key {
                key: Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::COMMAND,
            }]);
            self.type_text(text)
        }

        /// What the box for `number` starts from when clicked into: the number it shows.
        fn shown_number(&mut self, number: window_controls::Number) -> String {
            self.click_screen(self.number_rect(number).center());
            let row = Id::unique(("window_controls", self.document.vizlet.id()));
            let shown = self
                .context
                .data_mut(|data| data.get_temp::<String>(number.id(row)))
                .expect("the box has the focus");
            self.press(Key::Escape);
            shown
        }
    }

    #[test]
    fn a_size_or_position_typed_on_the_vizlet_node_is_kept_on_enter() {
        use window_controls::Number;
        let mut bench = Bench::new();

        for (number, text) in [
            (Number::Width, "640"),
            (Number::Height, "360.5"),
            (Number::X, "-1920"),
            (Number::Y, "80"),
        ] {
            bench.type_number(number, text);
            let edits = bench.press(Key::Enter);
            assert!(edits.window_changed, "{number:?} reported to be saved");
        }

        let window = &bench.document.vizlet.window;
        assert_eq!((window.size.width(), window.size.height()), (640.0, 360.5));
        assert_eq!(
            window.position,
            WindowPosition {
                x: -1920.0,
                y: 80.0
            }
        );
    }

    #[test]
    fn a_number_typed_on_the_vizlet_node_is_kept_on_a_click_away() {
        let mut bench = Bench::new();

        bench.type_number(window_controls::Number::X, "500");
        bench.click(GraphPosition { x: 0.0, y: 600.0 });

        assert_eq!(bench.document.vizlet.window.position.x, 500.0);
    }

    #[test]
    fn a_size_not_greater_than_zero_or_not_a_number_puts_the_box_back() {
        use window_controls::Number;
        let mut bench = Bench::new();
        let before = bench.document.vizlet.window.clone();

        for (number, text) in [
            (Number::Width, "0"),
            (Number::Height, "-5"),
            (Number::X, "left"),
        ] {
            bench.type_number(number, text);
            let edits = bench.press(Key::Enter);
            assert!(!edits.window_changed, "{number:?} {text:?} kept nothing");
        }

        assert_eq!(bench.document.vizlet.window, before);
        assert_eq!(
            bench.shown_number(Number::Width),
            format!("{}", before.size.width())
        );
    }

    #[test]
    fn escape_puts_a_number_box_back() {
        let mut bench = Bench::new();
        let before = bench.document.vizlet.window.position;

        bench.type_number(window_controls::Number::Y, "999");
        bench.press(Key::Escape);

        assert_eq!(bench.document.vizlet.window.position, before);
    }

    #[test]
    fn the_boxes_show_where_a_window_moved_to_by_dragging() {
        let mut bench = Bench::new();
        // WHY: a dragged window reaches the open document through `vizlet_changed`, which
        // replaces its window settings.
        bench.document.vizlet.window.position = WindowPosition { x: 1234.0, y: 56.0 };
        bench.frame(Vec::new());

        assert_eq!(bench.shown_number(window_controls::Number::X), "1234");
        assert_eq!(bench.shown_number(window_controls::Number::Y), "56");
    }

    /// The "Synapse properties" heading of the Synapse at `node`, above WHEN PRESSED if that is there.
    fn heading_of(bench: &Bench, node: NodeId) -> Pos2 {
        let scaling = bench.document.view.to_screen().scaling;
        let first = bench.row_rect(row(bench, node, "SynapseWidth"));
        let snarl = &bench.document.snarl;
        let mut nodes = snarl.node_ids();
        let shown = nodes.find(|(_, shown)| shown.source == Source::Node(node));
        let button = shown.and_then(|(id, shown)| when_pressed_box::pin(shown, id));
        let Some(button) = button else {
            // WHY: the title of the size and place is between the heading and its first row.
            return pos2(first.center().x, first.top() - 36.0 * scaling);
        };
        // WHY: the group's own title is between the heading and the button's row.
        let over = 42.0 * scaling;
        pos2(first.center().x, bench.row_rect(button).top() - over)
    }

    /// The number of the Vizlet size `name` on the Synapse at `node`, and the line both are on.
    fn size_rects(bench: &Bench, node: NodeId, name: &str) -> (Rect, Rect) {
        let id = |name| Id::unique(("vizlet_size", bench.document.vizlet.id(), node, name));
        let rect = |id| {
            let response = bench.context.read_response(id);
            bench.document.view.to_screen() * response.expect("the line was drawn").rect
        };
        (rect(id(name)), rect(id("row")))
    }

    /// Where `words` was last drawn on screen, on top of all else, if it was.
    pub(super) fn words_at(bench: &mut Bench, words: &str) -> Option<Pos2> {
        let (_, output) = bench.frame_as(Vec::new(), |_| {});
        let shapes = output.shapes.iter().rev();
        shapes
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == words => {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            })
            .next()
    }

    #[test]
    fn a_button_on_the_outline_style_row_gets_two_pickers_that_change_its_formula() {
        let mut bench = Bench::new();
        let [xy, engram, _, _] = bench_nodes(&bench);
        plug_engram(&mut bench, xy);
        clear_around(&mut bench, xy);
        let NodeKind::Engram(id) = bench.document.vizlet.graph.node(engram).unwrap().kind else {
            panic!("not an Engram");
        };
        let mut switched = bench.library.engram(id).unwrap().clone();
        switched.set_in_synapse("OutlineStyle", true);
        bench.library.insert_engram(switched);
        for _ in 0..3 {
            bench.frame(Vec::new());
        }
        assert_eq!(
            words_at(&mut bench, "Released"),
            None,
            "not before a button"
        );
        let button = DraggedPiece {
            piece: Piece::Output(Endpoint {
                node: bench.stick_node(),
                port: Port::Signal(SignalKind::Button, NonZeroU16::MIN),
            }),
            label: "Fire".to_owned(),
            nib: Nib::Value(starvizion_model::ValueType::Boolean),
        };
        let on = row(&bench, xy, "OutlineStyle");
        let edits = with_viewer(&mut bench, |viewer, snarl| {
            viewer.edits = viewer.drop_piece(snarl, button.piece, &button.label, on);
        });
        assert!(edits.refused.is_none(), "{:?}", edits.refused);
        for _ in 0..3 {
            bench.frame(Vec::new());
        }
        let formula = |bench: &Bench| {
            let synapse = synapse(bench, xy);
            synapse.slots.formula("OutlineStyle").map(str::to_owned)
        };
        assert_eq!(formula(&bench).as_deref(), Some("Fire ? Dashed : Solid"));
        for word in ["Released", "Pressed"] {
            assert!(words_at(&mut bench, word).is_some(), "{word}");
        }

        let picker = words_at(&mut bench, "Dashed").expect("Pressed shows Dashed");
        bench.click_screen(picker);
        let dotted = words_at(&mut bench, "Dotted").expect("the picker lists the options");
        bench.click_screen(dotted);
        for _ in 0..2 {
            bench.frame(Vec::new());
        }

        assert_eq!(formula(&bench).as_deref(), Some("Fire ? Dotted : Solid"));
    }

    #[test]
    fn the_vizlets_width_dragged_onto_an_empty_row_is_its_formula_without_a_wire() {
        let mut bench = Bench::new();
        let [xy, engram, _, _] = bench_nodes(&bench);
        plug_engram(&mut bench, xy);
        clear_around(&mut bench, xy);
        bench.click_property_switch(engram, "Width");
        for _ in 0..2 {
            bench.frame(Vec::new());
        }
        let wires = bench.document.vizlet.graph.wires().len();
        let to = bench.row_rect(row(&bench, xy, "Width")).center();
        let (number, _) = size_rects(&bench, xy, "VizletWidth");
        bench.drag(number.center(), to);

        let after = synapse(&bench, xy).clone();
        assert_eq!(after.slots.formula("Width"), Some("VizletWidth"));
        assert!(after.inputs().is_empty());
        assert_eq!(bench.document.vizlet.graph.wires().len(), wires);

        let (number, _) = size_rects(&bench, xy, "VizletHeight");
        bench.drag(number.center(), to);
        assert_eq!(
            synapse(&bench, xy),
            &after,
            "a row in use keeps its formula"
        );
    }

    #[test]
    fn a_number_dropped_on_a_row_in_use_says_which_name_to_type() {
        let mut bench = Bench::new();
        let [xy, _, _, _] = bench_nodes(&bench);
        plug_engram(&mut bench, xy);
        let on = row(&bench, xy, "PositionX");
        drop_axis(&mut bench, 1, on);
        bench.frame(Vec::new());
        let on = row(&bench, xy, "PositionX");
        let edits = with_viewer(&mut bench, |viewer, snarl| {
            viewer.edits = viewer.drop_piece(snarl, Piece::Size("VizletWidth"), "VizletWidth", on);
        });
        let reason = edits.refused.unwrap();
        assert!(reason.contains("type VizletWidth"), "{reason}");
        assert_eq!(
            synapse(&bench, xy).slots.formula("PositionX"),
            Some("Axis1")
        );
    }

    #[test]
    fn every_synapse_shows_the_vizlets_size_and_takes_no_signal_there() {
        let mut bench = Bench::new();
        let [xy, _, _, _] = bench_nodes(&bench);
        clear_around(&mut bench, xy);
        bench.frame(Vec::new());
        let node = in_pin(&bench, Source::Node(xy), 0).node;
        let view = bench.document.snarl[node].synapse.clone().unwrap();
        assert!(!view.has_engram);
        let shown = view.sizes.map(|size| (size.name, size.value));
        let size = bench.document.vizlet.window.size;
        let expected = [
            ("VizletWidth", f64::from(size.width())),
            ("VizletHeight", f64::from(size.height())),
        ];
        assert_eq!(shown, expected);

        let (_, on) = size_rects(&bench, xy, "VizletHeight");
        let signal = bench.axis(1);
        egui::DragAndDrop::set_payload(&bench.context, signal);
        let at = on.right_center() - vec2(4.0, 0.0);
        bench.frame(vec![Event::PointerMoved(at)]);
        let edits = bench.frame(vec![Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }]);
        let reason = edits.refused.expect("refused, with the reason");
        assert!(
            reason.starts_with("The Vizlet's size is only read"),
            "{reason}"
        );
        assert!(synapse(&bench, xy).inputs().is_empty());
    }

    impl Bench {
        /// Shows `view`'s rows on the Synapse at `node`, as its buttons do, and draws it.
        fn show_rows(&mut self, node: NodeId, view: RowsView) {
            let edits = with_viewer(self, |viewer, _| viewer.set_rows_view(node, view));
            assert!(
                edits.graph_changed,
                "the view is kept in the graph, to be saved"
            );
            self.frame(Vec::new());
        }

        /// Whether the row of the Synapse at `node` that drives `field` was drawn last frame.
        fn row_shown(&self, node: NodeId, field: &str) -> bool {
            let pin = row(self, node, field);
            let id = Id::unique(("row", self.document.vizlet.id(), NameField::Slot(pin)));
            self.context.read_response(id).is_some()
        }
    }

    #[test]
    fn filled_only_shows_just_the_rows_in_use_and_again_every_row() {
        let mut bench = Bench::new();
        let [xy, _, _, _] = bench_nodes(&bench);
        plug_engram(&mut bench, xy);
        clear_around(&mut bench, xy);
        let x_row = row(&bench, xy, "PositionX");
        drop_axis(&mut bench, 1, x_row);
        bench.frame(Vec::new());
        let shown = |bench: &Bench| {
            ["PositionX", "PositionY", "Colour"].map(|field| bench.row_shown(xy, field))
        };
        assert_eq!(shown(&bench), [true, true, true]);

        for (view, rows) in [
            (RowsView::Filled, [true, false, false]),
            (RowsView::All, [true, true, true]),
        ] {
            let id = Id::unique(("filled_only", bench.document.vizlet.id(), xy));
            let button = bench.context.data(|data| data.get_temp::<Rect>(id));
            let at = button.expect("the button was drawn").center();
            bench.click_screen(bench.document.view.to_screen() * at);
            for _ in 0..3 {
                bench.frame(Vec::new());
            }
            assert_eq!(shown(&bench), rows);
            let node = bench.document.vizlet.graph.node(xy).unwrap();
            assert_eq!(node.rows_view, view, "kept with the graph");
        }
    }

    #[test]
    fn a_signal_let_go_on_a_synapse_showing_only_filled_rows_shows_every_row() {
        let mut bench = Bench::new();
        let [xy, _, _, _] = bench_nodes(&bench);
        plug_engram(&mut bench, xy);
        clear_around(&mut bench, xy);
        // WHY: with every other row hidden, the Vizlet's size is where a Signal is likely let go.
        let size = size_rects(&bench, xy, "VizletWidth").1.right_center() - vec2(4.0, 0.0);
        for at in [heading_of(&bench, xy), size] {
            bench.show_rows(xy, RowsView::Filled);
            assert!(
                !bench.row_shown(xy, "PositionX"),
                "nothing is in use, so no row shows"
            );

            let axis = bench.axis(1);
            let edits = bench.drop_at(axis, at);

            let said = edits.refused.expect("it says where to drop it");
            assert!(said.contains("every row"), "{said}");
            let node = bench.document.vizlet.graph.node(xy).unwrap();
            assert_eq!(node.rows_view, RowsView::All);
            assert!(bench.row_shown(xy, "PositionX") && bench.row_shown(xy, "PositionY"));
        }
        assert!(
            synapse(&bench, xy).inputs().is_empty(),
            "nothing plugged in yet"
        );
    }
}
