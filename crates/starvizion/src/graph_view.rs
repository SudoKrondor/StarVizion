//! A Vizlet's graph as egui-snarl shows it, and edits made there turned back into the model's
//! terms (`docs/ui-layout.md`, Document Tabs and the Graph). The model never sees egui-snarl.
//!
//! The model's [`Graph`] is the one source of truth. [`sync`] brings the shown graph in line with
//! it before every frame: it keeps each node's snarl id for as long as the node exists, so
//! egui-snarl's selection never jumps to another node, and it redraws every wire from the model.
//! The Vizlet node is implied in the model; here it is a node whose input pins are the layers, top
//! first, plus a socket to add a layer.
//!
//! Every pin is a jigsaw piece (D43): an output is a piece named as formulas read it, an input a
//! slot, and a receiver ends in a drop socket. [`drop_edit`] says what dropping a piece on a slot
//! or a socket asks the model to do.
//!
//! A Synapse is its Synapse properties box (D48, D66), a row per property it may change, each row a
//! slot for its Signals, with the Engram notches under it. [`SynapseView`] holds what the box
//! shows; its pins are the Signals on the rows, the empty rows and the notches, and one hidden pin
//! draws them all. A device's node (D64) is drawn by one hidden pin too, and its other pins are the
//! Signals it shows.
//!
//! A closed Cortex is one node, in the place of those in it ([`closed_cortex`]).

mod closed_cortex;

use std::collections::HashMap;
use std::num::NonZeroU16;

use eframe::egui::pos2;
use egui_snarl::{InPinId, NodeId as SnarlId, OutPinId, Snarl};
use starvizion_model::{
    Analysis, Cortex, CortexId, DeviceNode, Endpoint, Engram, Graph, GraphError, GraphPosition,
    GraphSize, Library, NeuroNodeMode, Node, NodeId, NodeKind, PinId, PinType, PluginNode, Port,
    RowsView, Shape, SignalKind, ValueType, Vizlet, WayIn, WayOut, Wire,
};
use starvizion_starcalc::VizletSize;

use crate::devices::{self, Devices, Presence};
use crate::engram_formulas;
use crate::many_buttons::{self, Arranged};
use crate::plugins;
use crate::synapse_rows::{self, PropertyRow, SizeRow};
use crate::when_pressed::{self, Effect};

pub use closed_cortex::CortexView;

/// One node as the graph shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct GraphNode {
    pub source: Source,
    pub title: String,
    pub tint: Tint,
    /// The kind tag after the title (Mockup E).
    pub kind: Kind,
    /// Live or Static on a NeuroNode: derived, never set.
    pub badge: Option<Badge>,
    /// The one line under the node, such as an Engram's shape and size.
    pub summary: Option<String>,
    pub inputs: Vec<GraphPin>,
    pub outputs: Vec<GraphPin>,
    /// On a device's node, and on a closed Cortex with devices, what the question mark on its title is about
    /// (D65).
    pub mark: Option<String>,
    /// What a Synapse's box shows.
    pub synapse: Option<SynapseView>,
    /// What the box of a closed Cortex shows.
    pub cortex: Option<CortexView>,
    /// The size the node was dragged to, inside its frame (D82).
    pub size: GraphSize,
}

/// A Synapse node's box (D48).
#[derive(Debug, Clone, PartialEq)]
pub struct SynapseView {
    /// Vizlet Width and Vizlet Height, which every Synapse starts with (D66).
    pub sizes: [SizeRow; 2],
    /// The rows under them; none without an Engram.
    pub rows: Vec<RowView>,
    /// An Engram or a drawing is plugged in: there is something to draw.
    pub has_engram: bool,
    /// Which rows show: all, or those in use ("Filled only").
    pub rows_view: RowsView,
    /// The group over the rows; `None` without an Engram.
    pub when_pressed: Option<WhenPressedView>,
}

/// WHEN PRESSED on a Synapse (D99).
#[derive(Debug, Clone, PartialEq)]
pub struct WhenPressedView {
    /// Its buttons, one for each copy where there are several (D100).
    pub plugged: Vec<Plugged>,
    /// How things are with each of [`Effect::ALL`].
    pub effects: Vec<(Effect, when_pressed::State)>,
    /// How the copies for its buttons are arranged, if it draws one for each.
    pub arranged: Option<Arranged>,
    /// The Audios on the Synapse, if nothing here plays them.
    pub silent: Option<String>,
}

/// One row of the Synapse properties box.
#[derive(Debug, Clone, PartialEq)]
pub struct RowView {
    pub row: PropertyRow,
    /// The row's Signals, as [`PropertyRow::signals`] lists them.
    pub plugged: Vec<Plugged>,
}

/// A Signal or a value on a row.
#[derive(Debug, Clone, PartialEq)]
pub struct Plugged {
    pub input: PinId,
    /// Where its wire comes from; `None` once its source's node has gone.
    pub from: Option<Endpoint>,
    /// The piece's name, as formulas read it.
    pub label: String,
    pub nib: Nib,
    pub name_of: Option<NameOf>,
}

/// Which model node a shown node stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    /// The Vizlet node, implied by the model's layer list.
    Vizlet,
    Node(NodeId),
    /// A Cortex. Closed it is a node; the frame of an open one is none.
    Cortex(CortexId),
}

/// The header colour: what kind of node it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    Signal,
    Plugin,
    Synapse,
    Engram,
    Kinesis,
    Glia,
    NeuroNode,
    Vizlet,
    Cortex,
}

/// What kind of node it is, as the tag after its title says (D43, Mockup E).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Device,
    /// A plugin, such as YouTube (D71).
    Plugin,
    Engram,
    Kinesis,
    Glia,
    Synapse,
    NeuroNode,
    Vizlet,
    /// A closed Cortex (D75).
    Cortex,
}

impl Kind {
    /// The tag's text.
    pub fn tag(self) -> &'static str {
        match self {
            Kind::Device => "DEVICE",
            Kind::Plugin => "PLUGIN",
            Kind::Engram => "ENGRAM",
            Kind::Kinesis => "KINESIS",
            Kind::Glia => "GLIA",
            Kind::Synapse => "SYNAPSE",
            Kind::NeuroNode => "NEURONODE",
            Kind::Vizlet => "VIZLET",
            Kind::Cortex => "CORTEX",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Badge {
    Live,
    Static,
}

/// What a piece's name is the name of, so that renaming the piece renames it (D43): on an output,
/// the piece itself; on a filled slot, the piece plugged in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameOf {
    /// A Signal of the device at this node: the name belongs to the device (D43).
    Signal(NodeId, SignalKind, NonZeroU16),
    /// The Synapse, Engram or NeuroNode of this node, in this Vizlet only (D44), or its device,
    /// everywhere (D64).
    Item(NodeId),
    /// The Vizlet itself, from the Vizlet node's title: the same as renaming its tab.
    Vizlet,
    Cortex(CortexId),
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraphPin {
    /// The piece's name, the one formulas read (D43), or what a socket takes.
    pub label: String,
    /// The nib of what it carries; on a slot, of what is plugged in or what it takes.
    pub nib: Nib,
    pub role: PinRole,
    /// Drawn as a dashed drop socket: a Synapse's sockets, and the end of a NeuroNode's and of
    /// the Vizlet's list.
    pub socket: bool,
    /// What clicking the name renames; nothing on a socket or an empty Engram slot.
    pub name_of: Option<NameOf>,
    /// On a Synapse, the row of the Synapse properties box this pin is on, by its place in
    /// [`SynapseView::rows`]. A row has a pin for each of its Signals.
    pub row: Option<usize>,
}

/// What a connection carries, which sets its nib and colour (D43).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nib {
    /// A Signal's value: round, or a teardrop for a colour.
    Value(ValueType),
    /// An Engram as stored: a rounded square head.
    Engram,
    /// A Kinesis: a cross (ours, D69).
    Kinesis,
    /// A Glia: a diamond (ours, D70).
    Glia,
    /// A plugin: a plug's two prongs (ours, D83).
    Plugin,
    /// A Synapse's drawing, the Engrams it changed: a rounded arrow head.
    Drawing,
    /// A NeuroNode as one of the Vizlet's layers: a double bump.
    Layer,
}

/// A piece that can be dropped on a slot or a socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece {
    Output(Endpoint),
    /// A NeuroNode's way into the Vizlet node.
    Layer(NodeId),
    /// The number on a Synapse's Vizlet Width or Vizlet Height row, by the name formulas read
    /// (D66). It has no wire.
    Size(&'static str),
    /// Every button of the device at `device`, or those of one group of eight on its node (D100).
    Buttons {
        device: NodeId,
        group: Option<u16>,
    },
}

/// What a pin is in the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinRole {
    Port(Port),
    /// The drawing from this output, on a NeuroNode's list. The socket under the list is the
    /// NeuroNode's [`Port::Fixed`].
    Drawing(Endpoint),
    /// The plugin from this output, plugged into a Synapse.
    Plugin(Endpoint),
    /// A NeuroNode's way into the Vizlet node.
    LayerOutput,
    /// The Vizlet node's layer pin at this place, top first; one past the last layer is the
    /// socket, which puts a NeuroNode in front.
    Layer(usize),
    /// A Synapse's [`ATTACH`], which takes whatever a Synapse can have attached (D102).
    Socket,
    /// A row of the Synapse properties box with nothing plugged on, by its place in
    /// [`SynapseView::rows`]. A Signal on a row is its input's [`PinRole::Port`].
    Row(usize),
    /// The row of a Synapse's WHEN PRESSED, with the input of its button if it has one. A pin of no row. With
    /// several buttons each has its own, after one without a button for the line over them.
    WhenPressed(Option<PinId>),
    /// On a closed Cortex, where this wire goes in, or a place in it that nothing is wired into.
    Into(WayIn),
    /// On a closed Cortex, what goes out of it, and the output it comes from: another than its wire's where a
    /// device took the place of the one the wire was made with (D65).
    Out {
        way: WayOut,
        from: Endpoint,
    },
    /// What draws a whole node: a Synapse's first input, or a device's first output. No place of
    /// its own and no wire.
    Body,
}

/// What a piece dropped on a slot or a socket asks the model to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropEdit {
    /// Plug into the slot, replacing what is plugged in there, or add to a NeuroNode's list.
    Plug {
        from: Endpoint,
        to: Endpoint,
    },
    /// Attach the piece to the Synapse at `node`, in the place that what it is has there (D102).
    Attach {
        from: Endpoint,
        node: NodeId,
    },
    /// Plug onto the row at this place of the Synapse at `node`, beside what is there.
    Row {
        from: Endpoint,
        node: NodeId,
        row: usize,
    },
    /// Plug the button onto WHEN PRESSED of the Synapse at `node` (D99).
    WhenPressed {
        from: Endpoint,
        node: NodeId,
    },
    /// Plug these buttons of the device at `device` onto WHEN PRESSED of the Synapse at `node` (D100).
    Buttons {
        device: NodeId,
        group: Option<u16>,
        node: NodeId,
    },
    /// Plug the Kinesis into the Synapse at `node`, or ask what to do if it has one (D69).
    Kinesis {
        from: Endpoint,
        node: NodeId,
    },
    /// Plug the Glia into the Synapse at `node`, or ask what to do if it has one (D70).
    Glia {
        from: Endpoint,
        node: NodeId,
    },
    /// Put the Signal in the place of the one on `input` of the Synapse at `node`, on every row that one is on (D97).
    Swap {
        from: Endpoint,
        node: NodeId,
        input: PinId,
    },
    /// Write the Vizlet size called `name` into the formula of this row of the Synapse at `node`.
    Size {
        name: &'static str,
        node: NodeId,
        row: usize,
    },
    /// Put the NeuroNode at this place in the layer list, moving it if it is already a layer.
    PlaceLayer {
        node: NodeId,
        at: usize,
    },
    Refuse(&'static str),
}

/// What taking the wire off an input asks the model to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unwire {
    Input(Endpoint),
    /// Take one wire off a list: a drawing off a NeuroNode's, or a plugin off a Synapse.
    Wire(Wire),
    /// Take the Signal on `input` off its row of the Synapse at `node`; the row stays.
    Signal {
        node: NodeId,
        input: PinId,
    },
    /// Take the layer at this place off the Vizlet.
    Layer(usize),
}

/// Brings `snarl` in line with the Vizlet's graph: removes nodes the graph no longer has, updates
/// the rest and their positions, adds new ones, and lays every wire again. A closed Cortex shows in the place of its
/// nodes.
pub fn sync(snarl: &mut Snarl<GraphNode>, vizlet: &Vizlet, library: &Library, devices: Devices) {
    let cortexes = vizlet.graph.cortexes().iter();
    let closed: Vec<&Cortex> = cortexes.filter(|cortex| !cortex.open).collect();
    sync_with(snarl, vizlet, (library, devices), &closed);
}

/// As [`sync`], with every Cortex open: for the editor of a Synapse, which may be in a closed one.
pub fn sync_all_open(
    snarl: &mut Snarl<GraphNode>,
    vizlet: &Vizlet,
    library: &Library,
    devices: Devices,
) {
    sync_with(snarl, vizlet, (library, devices), &[]);
}

fn sync_with(
    snarl: &mut Snarl<GraphNode>,
    vizlet: &Vizlet,
    (library, devices): (&Library, Devices),
    closed: &[&Cortex],
) {
    let graph = &vizlet.graph;
    // WHY: a hand-edited graph with a loop cannot be analysed; it is still shown, without badges.
    let analysis = graph.analyse(library).ok();
    let boxes = boxes(closed);
    remove_gone(snarl, graph, (closed, &boxes));
    let mut shown: HashMap<Source, SnarlId> = snarl
        .node_ids()
        .map(|(id, node)| (node.source, id))
        .collect();
    let size = synapse_rows::vizlet_size(vizlet.window.size);
    let vizlet_node = describe_vizlet(vizlet, library);
    put(snarl, &mut shown, graph.vizlet_node_position, vizlet_node);
    let nodes = graph.nodes();
    let described: Vec<GraphNode> = (nodes.iter())
        .map(|node| describe(node, graph, library, analysis.as_ref(), devices, size))
        .collect();
    let all = closed_cortex::Described {
        graph,
        library,
        devices,
        nodes: (nodes.iter().map(|node| node.id)).zip(&described).collect(),
    };
    for cortex in closed {
        let described = closed_cortex::describe(cortex, &all);
        put(snarl, &mut shown, cortex.closed_position, described);
    }
    for (node, described) in nodes.iter().zip(described) {
        if !boxes.contains_key(&node.id) {
            put(snarl, &mut shown, node.position, described);
        }
    }
    lay_wires(snarl, graph, &shown, &boxes);
}

/// Takes away the nodes that no longer show: those the graph no longer has, those in one of the Cortexes `closed`,
/// as `boxes` has them, and the box of one that is open.
fn remove_gone(
    snarl: &mut Snarl<GraphNode>,
    graph: &Graph,
    (closed, boxes): (&[&Cortex], &HashMap<NodeId, CortexId>),
) {
    let is_shown = |source| match source {
        Source::Vizlet => true,
        Source::Node(id) => graph.node(id).is_some() && !boxes.contains_key(&id),
        Source::Cortex(id) => closed.iter().any(|cortex| cortex.id() == id),
    };
    let gone: Vec<SnarlId> = snarl
        .node_ids()
        .filter(|(_, node)| !is_shown(node.source))
        .map(|(id, _)| id)
        .collect();
    for id in gone {
        snarl.remove_node(id);
    }
}

/// The Cortex of each node in one of `closed`.
fn boxes(closed: &[&Cortex]) -> HashMap<NodeId, CortexId> {
    let members = |cortex: &&Cortex| {
        let id = cortex.id();
        let members = cortex.members().iter();
        members.map(move |&node| (node, id)).collect::<Vec<_>>()
    };
    closed.iter().flat_map(members).collect()
}

/// Copies where the user dragged nodes back into the graph. Returns whether any node moved.
pub fn read_positions(snarl: &Snarl<GraphNode>, graph: &mut Graph) -> bool {
    let mut moved = false;
    for (_, pos, node) in snarl.nodes_pos_ids() {
        let position = GraphPosition { x: pos.x, y: pos.y };
        match node.source {
            Source::Vizlet => {
                if graph.vizlet_node_position != position {
                    graph.vizlet_node_position = position;
                    moved = true;
                }
            }
            Source::Node(id) => {
                let Some(stored) = graph.node(id) else {
                    continue;
                };
                if stored.position != position {
                    graph
                        .move_node(id, position)
                        .expect("the node was just found in the graph");
                    moved = true;
                }
            }
            Source::Cortex(id) => {
                let stored = graph.cortex(id).map(|cortex| cortex.closed_position);
                if stored.is_some_and(|stored| stored != position) {
                    graph.move_cortex(id, position);
                    moved = true;
                }
            }
        }
    }
    moved
}

/// The piece an output pin is.
pub fn piece(snarl: &Snarl<GraphNode>, from: OutPinId) -> Option<Piece> {
    let node = &snarl[from.node];
    match (node.source, node.outputs.get(from.output)?.role) {
        (Source::Node(node), PinRole::Port(port)) => Some(Piece::Output(Endpoint { node, port })),
        (Source::Node(node), PinRole::LayerOutput) => Some(Piece::Layer(node)),
        (Source::Cortex(_), PinRole::Out { from, .. }) => Some(Piece::Output(from)),
        _ => None,
    }
}

/// The node of the model that takes what is dropped on the input `to`: on a closed Cortex, the one in it that the
/// piece there feeds. `None` for the Vizlet node.
pub fn node_fed(snarl: &Snarl<GraphNode>, to: InPinId) -> Option<NodeId> {
    let shown = &snarl[to.node];
    match shown.source {
        Source::Node(node) => Some(node),
        Source::Cortex(_) => {
            closed_cortex::end_inside(shown.inputs.get(to.input)?.role).map(|end| end.node)
        }
        Source::Vizlet => None,
    }
}

/// What a Synapse's drop zone says, under the list of what is attached (D102).
pub const ATTACH: &str = "drop here to attach";

/// Said when the buttons of a device are let go anywhere but on a Synapse.
pub const BUTTONS_GO_ON_A_SYNAPSE: &str =
    "the buttons go onto a Synapse, which draws its Engram once for each of them";

/// What dropping `piece` on the input `to` means in the model: a slot takes it in place of what
/// it holds, a Synapse's drop zone attaches it, the Vizlet node takes only layers.
pub fn drop_edit(snarl: &Snarl<GraphNode>, piece: Piece, to: InPinId) -> DropEdit {
    let in_node = &snarl[to.node];
    let in_pin = &in_node.inputs[to.input];
    let in_role = in_pin.role;
    if let Piece::Buttons { device, group } = piece {
        return match in_node.source {
            // WHY: they go to WHEN PRESSED wherever on the Synapse they are let go.
            Source::Node(node) if in_node.kind == Kind::Synapse => DropEdit::Buttons {
                device,
                group,
                node,
            },
            _ => DropEdit::Refuse(BUTTONS_GO_ON_A_SYNAPSE),
        };
    }
    if let (Piece::Output(from), PinRole::Into(way)) = (piece, in_role) {
        return drop_into_cortex(from, way.to(), in_pin.nib);
    }
    match (piece, in_node.source, in_pin.row) {
        (Piece::Output(from), Source::Node(node), Some(row)) => {
            return DropEdit::Row { from, node, row };
        }
        (Piece::Size(name), Source::Node(node), Some(row)) => {
            return DropEdit::Size { name, node, row };
        }
        (Piece::Size(_), _, _) => {
            return DropEdit::Refuse("the Vizlet's size goes onto a property row of a Synapse");
        }
        _ => {}
    }
    match (piece, in_node.source, in_role) {
        (Piece::Layer(node), Source::Vizlet, PinRole::Layer(at)) => {
            // WHY: a new NeuroNode lands in front (D74), though the socket is under the list.
            let at = if in_pin.socket { 0 } else { at };
            DropEdit::PlaceLayer { node, at }
        }
        (Piece::Layer(_), _, _) => {
            DropEdit::Refuse("a NeuroNode's layer goes only into the Vizlet node")
        }
        (Piece::Output(from), Source::Node(node), PinRole::WhenPressed(_)) => {
            DropEdit::WhenPressed { from, node }
        }
        (Piece::Output(from), Source::Node(node), PinRole::Port(Port::Kinesis)) => {
            DropEdit::Kinesis { from, node }
        }
        (Piece::Output(from), Source::Node(node), PinRole::Port(Port::Glia)) => {
            DropEdit::Glia { from, node }
        }
        (Piece::Output(from), Source::Node(node), PinRole::Port(port)) => DropEdit::Plug {
            from,
            to: Endpoint { node, port },
        },
        (Piece::Output(from), Source::Node(node), PinRole::Drawing(_)) => DropEdit::Plug {
            from,
            to: Endpoint {
                node,
                port: Port::Fixed,
            },
        },
        (Piece::Output(from), Source::Node(node), PinRole::Plugin(_)) => DropEdit::Plug {
            from,
            to: Endpoint {
                node,
                port: Port::Plugin,
            },
        },
        (Piece::Output(from), Source::Node(node), PinRole::Socket) => {
            DropEdit::Attach { from, node }
        }
        (_, Source::Node(_), PinRole::Body) => DropEdit::Refuse("drop it on a row or a notch"),
        _ => DropEdit::Refuse("only a NeuroNode's layer goes into the Vizlet node"),
    }
}

/// What dropping the piece at `from` on the left of a closed Cortex means, on a piece of `nib` that stands for the
/// input `to` in it: the same as on the node in it, but a Signal takes the place of the one there (D97), or fills
/// an empty place.
fn drop_into_cortex(from: Endpoint, to: Endpoint, nib: Nib) -> DropEdit {
    let node = to.node;
    match to.port {
        Port::Pin(input) if closed_cortex::is_signal(to, nib) => {
            DropEdit::Swap { from, node, input }
        }
        Port::Kinesis => DropEdit::Kinesis { from, node },
        Port::Glia => DropEdit::Glia { from, node },
        _ => DropEdit::Plug { from, to },
    }
}

/// What taking the wire off `to` means in the model; `None` for a pin that is not the model's,
/// such as a socket.
pub fn unwire(snarl: &Snarl<GraphNode>, to: InPinId) -> Option<Unwire> {
    let node = &snarl[to.node];
    let pin = &node.inputs[to.input];
    match (node.source, pin.role) {
        (Source::Node(node), PinRole::Port(Port::Pin(input))) if pin.row.is_some() => {
            Some(Unwire::Signal { node, input })
        }
        (Source::Node(node), PinRole::WhenPressed(Some(input))) => {
            Some(Unwire::Signal { node, input })
        }
        (Source::Node(node), PinRole::Port(port)) => Some(Unwire::Input(Endpoint { node, port })),
        (Source::Node(node), PinRole::Drawing(from)) => Some(Unwire::Wire(Wire {
            from,
            to: Endpoint {
                node,
                port: Port::Fixed,
            },
        })),
        (Source::Node(node), PinRole::Plugin(from)) => Some(Unwire::Wire(Wire {
            from,
            to: Endpoint {
                node,
                port: Port::Plugin,
            },
        })),
        (Source::Vizlet, PinRole::Layer(at)) => Some(Unwire::Layer(at)),
        (Source::Cortex(_), PinRole::Into(WayIn::Wire(wire))) => Some(match wire.to.port {
            Port::Pin(input) if closed_cortex::is_signal(wire.to, pin.nib) => Unwire::Signal {
                node: wire.to.node,
                input,
            },
            _ => Unwire::Wire(wire),
        }),
        _ => None,
    }
}

/// Puts `node` at place `at` of the layer list (first = top), moving it if it is a layer already.
///
/// # Errors
///
/// If `node` is not a NeuroNode of this graph.
pub fn place_layer(
    graph: &mut Graph,
    node: NodeId,
    at: usize,
    library: &Library,
) -> Result<(), GraphError> {
    let mut layers = graph.layers().to_vec();
    let at = match layers.iter().position(|&layer| layer == node) {
        Some(old) => {
            layers.remove(old);
            if old < at { at - 1 } else { at }
        }
        None => at,
    };
    layers.insert(at.min(layers.len()), node);
    graph.set_layers(layers, library)
}

/// Takes the layer at place `at` off the Vizlet; the NeuroNode stays in the graph.
pub fn remove_layer(graph: &mut Graph, at: usize, library: &Library) -> Result<(), GraphError> {
    let mut layers = graph.layers().to_vec();
    if at < layers.len() {
        layers.remove(at);
    }
    graph.set_layers(layers, library)
}

/// Updates the shown node for `node.source`, or adds it.
fn put(
    snarl: &mut Snarl<GraphNode>,
    shown: &mut HashMap<Source, SnarlId>,
    position: GraphPosition,
    node: GraphNode,
) {
    let pos = pos2(position.x, position.y);
    let Some(&id) = shown.get(&node.source) else {
        let source = node.source;
        let id = snarl.insert_node(pos, node);
        shown.insert(source, id);
        return;
    };
    let info = snarl
        .get_node_info_mut(id)
        .expect("ids in `shown` are nodes of this snarl");
    info.pos = pos;
    if info.value != node {
        info.value = node;
    }
}

/// Lays every wire of the graph, and one from each layer's NeuroNode into the Vizlet node. One to or from a node in
/// a closed Cortex, as `boxes` has them, goes to its box, and one between two nodes in it does not show.
fn lay_wires(
    snarl: &mut Snarl<GraphNode>,
    graph: &Graph,
    shown: &HashMap<Source, SnarlId>,
    boxes: &HashMap<NodeId, CortexId>,
) {
    let laid: Vec<(OutPinId, InPinId)> = snarl.wires().collect();
    for (from, to) in laid {
        snarl.disconnect(from, to);
    }
    for wire in graph.wires() {
        let [from_box, to_box] = [wire.from, wire.to].map(|end| boxes.get(&end.node));
        if from_box.is_some() && from_box == to_box {
            continue;
        }
        let shown_as = |end: Endpoint, in_box: Option<&CortexId>| {
            in_box.map_or(Source::Node(end.node), |&cortex| Source::Cortex(cortex))
        };
        let from = find_pin(snarl, shown, shown_as(wire.from, from_box), |node| {
            output_of(node, graph, wire)
        });
        let to = find_pin(snarl, shown, shown_as(wire.to, to_box), |node| {
            input_of(node, wire)
        });
        // WHY: a wire to a pin the Synapse no longer has (its file was edited by hand, or is
        // missing and was reported at load) stays in the model but cannot be drawn.
        if let (Some((from_node, output)), Some((to_node, input))) = (from, to) {
            snarl.connect(
                OutPinId {
                    node: from_node,
                    output,
                },
                InPinId {
                    node: to_node,
                    input,
                },
            );
        }
    }
    let vizlet = shown[&Source::Vizlet];
    for (at, &layer) in graph.layers().iter().enumerate() {
        let Some(&node) = shown.get(&Source::Node(layer)) else {
            continue;
        };
        snarl.connect(
            OutPinId { node, output: 0 },
            InPinId {
                node: vizlet,
                input: at,
            },
        );
    }
}

/// The output of `shown` that `wire` starts at.
fn output_of(shown: &GraphNode, graph: &Graph, wire: &Wire) -> Option<usize> {
    let port = PinRole::Port(graph.current(wire.from).port);
    shown.outputs.iter().position(|pin| match pin.role {
        PinRole::Out { way, .. } => way == WayOut::Wire(*wire),
        role => role == port,
    })
}

/// The input of `shown` that `wire` goes into.
fn input_of(shown: &GraphNode, wire: &Wire) -> Option<usize> {
    let role = match wire.to.port {
        // WHY: a NeuroNode's list is the only fixed input.
        Port::Fixed => PinRole::Drawing(wire.from),
        Port::Plugin => PinRole::Plugin(wire.from),
        port => PinRole::Port(port),
    };
    let into = PinRole::Into(WayIn::Wire(*wire));
    let is_its = |pin: &GraphPin| pin.role == role || pin.role == into;
    let place = shown.inputs.iter().position(is_its);
    place.or_else(|| input_at(shown, wire.to))
}

/// The input of `shown` that is the pin `to`, on a row or on When pressed too.
fn input_at(shown: &GraphNode, to: Endpoint) -> Option<usize> {
    let when_pressed = match to.port {
        Port::Pin(input) => Some(PinRole::WhenPressed(Some(input))),
        _ => None,
    };
    let is_it =
        |pin: &GraphPin| pin.role == PinRole::Port(to.port) || Some(pin.role) == when_pressed;
    shown.inputs.iter().position(is_it)
}

/// The shown node for `node` and the index `index` picks from its outputs or inputs.
fn find_pin(
    snarl: &Snarl<GraphNode>,
    shown: &HashMap<Source, SnarlId>,
    node: Source,
    index: impl Fn(&GraphNode) -> Option<usize>,
) -> Option<(SnarlId, usize)> {
    let &id = shown.get(&node)?;
    Some((id, index(&snarl[id])?))
}

fn describe_vizlet(vizlet: &Vizlet, library: &Library) -> GraphNode {
    let graph = &vizlet.graph;
    let layers = graph.layers();
    let socket = GraphPin {
        label: "drop a NeuroNode here".to_owned(),
        nib: Nib::Layer,
        role: PinRole::Layer(layers.len()),
        socket: true,
        name_of: None,
        row: None,
    };
    let inputs = layers
        .iter()
        .enumerate()
        .map(|(at, &layer)| GraphPin {
            label: graph.label(layer, library),
            nib: Nib::Layer,
            role: PinRole::Layer(at),
            socket: false,
            name_of: Some(NameOf::Item(layer)),
            row: None,
        })
        .chain([socket])
        .collect();
    GraphNode {
        source: Source::Vizlet,
        title: vizlet.name.clone(),
        tint: Tint::Vizlet,
        kind: Kind::Vizlet,
        badge: None,
        summary: Some("Vizlet window, top layer first".to_owned()),
        inputs,
        outputs: Vec::new(),
        mark: None,
        synapse: None,
        cortex: None,
        size: vizlet.graph.vizlet_node_size,
    }
}

fn describe(
    node: &Node,
    graph: &Graph,
    library: &Library,
    analysis: Option<&Analysis>,
    devices: Devices,
    size: VizletSize,
) -> GraphNode {
    let title = graph.label(node.id, library);
    let source = Source::Node(node.id);
    let fixed = |label: &str, nib: Nib, name_of: NameOf| GraphPin {
        label: label.to_owned(),
        nib,
        role: PinRole::Port(Port::Fixed),
        socket: false,
        name_of: Some(name_of),
        row: None,
    };
    match &node.kind {
        NodeKind::Device(device) => GraphNode {
            source,
            title: devices.title(device),
            tint: Tint::Signal,
            kind: Kind::Device,
            badge: None,
            summary: None,
            inputs: Vec::new(),
            outputs: device_pins(node, device, graph, devices),
            mark: device_mark(node.id, device, graph, devices),
            synapse: None,
            cortex: None,
            size: node.size,
        },
        NodeKind::Plugin(plugin) => GraphNode {
            source,
            title: plugin.name.clone(),
            tint: Tint::Plugin,
            kind: Kind::Plugin,
            badge: None,
            summary: None,
            inputs: Vec::new(),
            outputs: plugin_pins(plugin),
            mark: None,
            synapse: None,
            cortex: None,
            size: node.size,
        },
        NodeKind::Synapse(item) => {
            let Some(synapse) = library.synapse(*item) else {
                return GraphNode {
                    source,
                    title,
                    tint: Tint::Synapse,
                    kind: Kind::Synapse,
                    badge: None,
                    summary: Some("not in the User Library".to_owned()),
                    inputs: Vec::new(),
                    outputs: Vec::new(),
                    mark: None,
                    synapse: None,
                    cortex: None,
                    size: node.size,
                };
            };
            let (inputs, outputs, view) = synapse_pins(synapse, node.id, graph, library, size);
            GraphNode {
                source,
                title,
                tint: Tint::Synapse,
                kind: Kind::Synapse,
                badge: None,
                summary: None,
                inputs,
                outputs,
                mark: None,
                synapse: Some(view),
                cortex: None,
                size: node.size,
            }
        }
        NodeKind::Engram(item) => GraphNode {
            source,
            tint: Tint::Engram,
            kind: Kind::Engram,
            badge: None,
            summary: library.engram(*item).map(engram_summary),
            inputs: Vec::new(),
            outputs: vec![fixed(&title, Nib::Engram, NameOf::Item(node.id))],
            title,
            mark: None,
            synapse: None,
            cortex: None,
            size: node.size,
        },
        NodeKind::Kinesis(item) => GraphNode {
            source,
            tint: Tint::Kinesis,
            kind: Kind::Kinesis,
            badge: None,
            summary: match library.kinesis(*item) {
                Some(_) => None,
                None => Some("not in the User Library".to_owned()),
            },
            inputs: Vec::new(),
            outputs: vec![fixed(&title, Nib::Kinesis, NameOf::Item(node.id))],
            title,
            mark: None,
            synapse: None,
            cortex: None,
            size: node.size,
        },
        NodeKind::Glia(item) => GraphNode {
            source,
            tint: Tint::Glia,
            kind: Kind::Glia,
            badge: None,
            summary: match library.glia(*item) {
                Some(_) => None,
                None => Some("not in the User Library".to_owned()),
            },
            inputs: Vec::new(),
            outputs: vec![fixed(&title, Nib::Glia, NameOf::Item(node.id))],
            title,
            mark: None,
            synapse: None,
            cortex: None,
            size: node.size,
        },
        NodeKind::NeuroNode(item) => GraphNode {
            source,
            tint: Tint::NeuroNode,
            kind: Kind::NeuroNode,
            badge: analysis
                .and_then(|analysis| analysis.neuronode_mode(node.id))
                .map(|mode| match mode {
                    NeuroNodeMode::Live => Badge::Live,
                    NeuroNodeMode::Static => Badge::Static,
                }),
            summary: library
                .neuronode(*item)
                .filter(|neuronode| !neuronode.shown)
                .map(|_| "hidden".to_owned()),
            inputs: drawing_list(graph, library, node.id),
            outputs: vec![GraphPin {
                label: title.clone(),
                nib: Nib::Layer,
                role: PinRole::LayerOutput,
                socket: false,
                name_of: Some(NameOf::Item(node.id)),
                row: None,
            }],
            title,
            mark: None,
            synapse: None,
            cortex: None,
            size: node.size,
        },
    }
}

/// A device's pins: the hidden one drawing its node, then a piece for each Signal it shows.
fn device_pins(node: &Node, device: &DeviceNode, graph: &Graph, devices: Devices) -> Vec<GraphPin> {
    let in_use = graph.signals_in_use(node.id);
    let is_missing = devices.presence(device) == Presence::Missing;
    let in_use_only = device.in_use_only || is_missing;
    let pieces = devices::shown_signals(node, device, &in_use, in_use_only)
        .into_iter()
        .map(|(kind, number)| GraphPin {
            label: devices.piece_name(device, kind, number),
            nib: signal_nib(kind),
            role: PinRole::Port(Port::Signal(kind, number)),
            socket: false,
            name_of: Some(NameOf::Signal(node.id, kind, number)),
            row: None,
        });
    let is_wired = |port| {
        let mut wires = graph.wires().iter();
        wires.any(|wire| wire.from.node == node.id && wire.from.port == port)
    };
    let waiting = (graph.lines_to_match(node.id).into_iter())
        .filter(|(_, line)| line.now.is_none() && is_wired(Port::Old(line.id)))
        .map(|(_, line)| GraphPin {
            label: devices::piece_name(Some(&line.name), line.kind, line.number),
            nib: signal_nib(line.kind),
            role: PinRole::Port(Port::Old(line.id)),
            socket: false,
            name_of: None,
            row: None,
        });
    [body(Nib::Value(ValueType::Number))]
        .into_iter()
        .chain(pieces)
        .chain(waiting)
        .collect()
}

/// A plugin's pins: its own, which draws its node, then one for each of its triggers (D104).
fn plugin_pins(plugin: &PluginNode) -> Vec<GraphPin> {
    // WHY: a plugin is named by its description; there is nothing to rename.
    let pin = |label: String, nib, port| GraphPin {
        label,
        nib,
        role: PinRole::Port(port),
        socket: false,
        name_of: None,
        row: None,
    };
    let own = pin(plugin.name.clone(), Nib::Plugin, Port::Fixed);
    let triggers = plugin.triggers().map(|(id, item)| {
        let name = plugins::item_name(&plugin.name, item);
        pin(name, signal_nib(SignalKind::Button), Port::Trigger(id))
    });
    [own].into_iter().chain(triggers).collect()
}

/// The piece of a device's Signal.
pub fn signal_nib(kind: SignalKind) -> Nib {
    Nib::Value(match kind {
        SignalKind::Axis => ValueType::Number,
        SignalKind::Button => ValueType::Boolean,
    })
}

/// "unplugged", "missing", "2 to match": what a device's node needs, or that it is not there.
fn device_mark(
    node: NodeId,
    device: &DeviceNode,
    graph: &Graph,
    devices: Devices,
) -> Option<String> {
    let lines = graph.lines_to_match(node);
    let waiting = lines.iter().filter(|(_, line)| line.now.is_none()).count();
    let words = [
        devices.presence(device).word().map(str::to_owned),
        (waiting > 0).then(|| format!("{waiting} to match")),
    ];
    let words: Vec<String> = words.into_iter().flatten().collect();
    (!words.is_empty()).then(|| words.join(" · "))
}

/// The hidden pin that draws a Synapse's or a device's node.
fn body(nib: Nib) -> GraphPin {
    GraphPin {
        label: String::new(),
        nib,
        role: PinRole::Body,
        socket: false,
        name_of: None,
        row: None,
    }
}

/// A Synapse's pins and its box (D48). Inputs: the hidden pin drawing it all, one per empty row
/// and per Signal on a row, the notches of its Engrams, its Kinesis, its Glia and its plugins, the
/// drop zone, and the button of WHEN PRESSED. Its one output is the drawing, if it takes an Engram, shown in
/// the title bar.
fn synapse_pins(
    synapse: &starvizion_model::Synapse,
    node: NodeId,
    graph: &Graph,
    library: &Library,
    size: VizletSize,
) -> (Vec<GraphPin>, Vec<GraphPin>, SynapseView) {
    let engrams: Vec<Engram> = synapse_rows::engrams_reaching(graph, node, library)
        .into_iter()
        .map(engram_formulas::resolved)
        .collect();
    let engrams: Vec<&Engram> = engrams.iter().collect();
    let has_engram = !engrams.is_empty();
    let wire_into = |pin: PinId| {
        graph.wires().iter().find(|wire| {
            wire.to
                == Endpoint {
                    node,
                    port: Port::Pin(pin),
                }
        })
    };
    let plugged = |input: PinId| {
        let from = wire_into(input).map(|wire| wire.from);
        let mut inputs = synapse.inputs().iter();
        let input = inputs.find(|found| found.id() == input)?;
        Some(Plugged {
            input: input.id(),
            from,
            label: input.name.clone(),
            nib: Nib::Value(input.value_type),
            name_of: from.and_then(|from| name_of_output(graph, from)),
        })
    };
    let on_it = synapse_rows::plugged_on(graph, node, library);
    let when_pressed = has_engram.then(|| WhenPressedView {
        plugged: when_pressed::buttons_on(synapse)
            .filter_map(|button| plugged(button.id()))
            .collect(),
        effects: Effect::ALL
            .map(|effect| {
                let state = when_pressed::state(synapse, &engrams, on_it, effect);
                (effect, state)
            })
            .into(),
        arranged: many_buttons::arranged(synapse),
        silent: when_pressed::silent_sounds(graph, (node, synapse), &engrams),
    });
    let rows: Vec<RowView> = synapse_rows::property_rows(synapse, &engrams, on_it)
        .into_iter()
        .map(|row| {
            let signals = row.signals.iter();
            let plugged = signals.filter_map(|signal| plugged(signal.input)).collect();
            RowView { row, plugged }
        })
        .collect();
    let mut inputs = vec![body(Nib::Engram)];
    for (at, view) in rows.iter().enumerate() {
        let pin = |nib, role, name_of| GraphPin {
            label: view.row.label.clone(),
            nib,
            role,
            socket: false,
            name_of,
            row: Some(at),
        };
        if view.plugged.is_empty() {
            let nib = Nib::Value(view.row.value_type);
            inputs.push(pin(nib, PinRole::Row(at), None));
        }
        for plugged in &view.plugged {
            let role = PinRole::Port(Port::Pin(plugged.input));
            inputs.push(pin(plugged.nib, role, plugged.name_of.clone()));
        }
    }
    inputs.extend(synapse.objects().iter().map(|&id| {
        let to = Endpoint {
            node,
            port: Port::Pin(id),
        };
        GraphPin {
            socket: false,
            ..drawing_slot(graph, library, to, "Engram or Synapse")
        }
    }));
    let notch = |attached: NodeId, nib, role| GraphPin {
        label: graph.label(attached, library),
        nib,
        role,
        socket: false,
        name_of: Some(NameOf::Item(attached)),
        row: None,
    };
    let kinesis = graph.kinesis_on(node);
    inputs
        .extend(kinesis.map(|kinesis| notch(kinesis, Nib::Kinesis, PinRole::Port(Port::Kinesis))));
    let glia = graph.glia_on(node);
    inputs.extend(glia.map(|glia| notch(glia, Nib::Glia, PinRole::Port(Port::Glia))));
    inputs.extend(graph.plugins_on(node).map(|plugin| {
        let from = Endpoint {
            node: plugin,
            port: Port::Fixed,
        };
        GraphPin {
            // WHY: a plugin is named by its description; there is nothing to rename.
            name_of: None,
            ..notch(plugin, Nib::Plugin, PinRole::Plugin(from))
        }
    }));
    inputs.push(GraphPin {
        label: ATTACH.to_owned(),
        // WHY: it takes five kinds and shows none of their holes; this only colours a wire dragged
        // out of it.
        nib: Nib::Engram,
        role: PinRole::Socket,
        socket: true,
        name_of: None,
        row: None,
    });
    inputs.extend(when_pressed.iter().flat_map(when_pressed_slots));
    let mut outputs = Vec::new();
    if synapse.draws() {
        outputs.push(GraphPin {
            label: synapse.name.clone(),
            nib: Nib::Drawing,
            role: PinRole::Port(Port::Fixed),
            socket: false,
            name_of: Some(NameOf::Item(node)),
            row: None,
        });
    }
    let view = SynapseView {
        sizes: synapse_rows::size_rows(synapse, size),
        rows,
        has_engram,
        rows_view: graph
            .node(node)
            .map_or(RowsView::All, |shown| shown.rows_view),
        when_pressed,
    };
    (inputs, outputs, view)
}

/// Where a Synapse takes the buttons of its WHEN PRESSED, the line that takes another one first.
fn when_pressed_slots(view: &WhenPressedView) -> Vec<GraphPin> {
    let slot = |plugged: Option<&Plugged>| GraphPin {
        label: "When pressed".to_owned(),
        nib: Nib::Value(ValueType::Boolean),
        role: PinRole::WhenPressed(plugged.map(|plugged| plugged.input)),
        socket: false,
        name_of: plugged.and_then(|plugged| plugged.name_of.clone()),
        row: None,
    };
    let buttons = view.plugged.iter().map(|plugged| slot(Some(plugged)));
    match view.plugged.len() {
        1 => buttons.collect(),
        _ => [slot(None)].into_iter().chain(buttons).collect(),
    }
}

/// A NeuroNode's list: a line for each drawing on it, the one in front first, and the socket for
/// the next one.
fn drawing_list(graph: &Graph, library: &Library, node: NodeId) -> Vec<GraphPin> {
    let socket = GraphPin {
        label: "drop an Engram or Synapse here".to_owned(),
        nib: Nib::Engram,
        role: PinRole::Port(Port::Fixed),
        socket: true,
        name_of: None,
        row: None,
    };
    graph
        .drawings(node)
        .map(|from| plugged_drawing(graph, library, from, PinRole::Drawing(from)))
        .chain([socket])
        .collect()
}

/// A Synapse's slot that takes an Engram or a Synapse's drawing: named after what is plugged in, else
/// `empty`, which also makes it a socket.
fn drawing_slot(graph: &Graph, library: &Library, to: Endpoint, empty: &str) -> GraphPin {
    let plugged = graph.wires().iter().find(|wire| wire.to == to);
    let role = PinRole::Port(to.port);
    let Some(wire) = plugged else {
        return GraphPin {
            label: empty.to_owned(),
            nib: Nib::Engram,
            role,
            socket: true,
            name_of: None,
            row: None,
        };
    };
    plugged_drawing(graph, library, wire.from, role)
}

/// A slot with the drawing from `from` plugged in.
fn plugged_drawing(graph: &Graph, library: &Library, from: Endpoint, role: PinRole) -> GraphPin {
    GraphPin {
        label: graph.label(from.node, library),
        nib: nib_of(graph, from, library),
        role,
        socket: false,
        name_of: name_of_output(graph, from),
        row: None,
    }
}

/// What the name of the piece at `from` is the name of.
fn name_of_output(graph: &Graph, from: Endpoint) -> Option<NameOf> {
    match (&graph.node(from.node)?.kind, graph.current(from).port) {
        (NodeKind::Device(_), Port::Signal(kind, number)) => {
            Some(NameOf::Signal(from.node, kind, number))
        }
        // WHY: a plugin is named by its description; there is nothing to rename.
        (NodeKind::Plugin(_), _) => None,
        (_, Port::Fixed) => Some(NameOf::Item(from.node)),
        (
            _,
            Port::Kinesis
            | Port::Glia
            | Port::Plugin
            | Port::Pin(_)
            | Port::Signal(..)
            | Port::Old(_)
            | Port::Trigger(_),
        ) => None,
    }
}

/// The nib of what an output carries.
fn nib_of(graph: &Graph, from: Endpoint, library: &Library) -> Nib {
    let is_engram = graph
        .node(from.node)
        .is_some_and(|node| matches!(node.kind, NodeKind::Engram(_)));
    match graph.output_type(from, library) {
        Ok(PinType::Value(value_type)) => Nib::Value(value_type),
        Ok(PinType::Kinesis) => Nib::Kinesis,
        Ok(PinType::Glia) => Nib::Glia,
        Ok(PinType::Plugin) => Nib::Plugin,
        Ok(PinType::Object) if is_engram => Nib::Engram,
        // WHY: a wire from an output the source no longer has is drawn as a drawing; it cannot
        // be laid anyway (`lay_wires`).
        Ok(PinType::Object) | Err(_) => Nib::Drawing,
    }
}

/// The preset the Engram's shape was picked as, with a Text box's words or the file of an Audio.
fn engram_summary(engram: &Engram) -> String {
    match engram.shape() {
        Shape::TextBox(text) => format!("{} \"{}\"", engram.preset(), text.content),
        Shape::Audio(_) => match engram.sound_file() {
            Some(file) => format!("{} {file}", engram.preset()),
            None => engram.preset().to_owned(),
        },
        _ => engram.preset().to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use starvizion_model::{
        CaptureBackground, DeviceIdentity, Glia, Kinesis, Look, NeuroNode, PinId, Preset, Rgba,
        RowInput, Synapse, WindowPosition, WindowSettings, WindowSize,
    };

    use super::*;
    use crate::device_names::DeviceNames;
    use crate::signal_table::SignalTable;

    /// The Stick Dot chain: Axis 1 → XY Position (with an Orange Circle) → Stick Dot → the Vizlet.
    struct Chain {
        library: Library,
        vizlet: Vizlet,
        axis: NodeId,
        xy: NodeId,
        x: PinId,
        circle: NodeId,
        stick_dot: NodeId,
        kinesis: NodeId,
    }

    fn chain() -> Chain {
        let mut library = Library::default();
        let mut vizlet = Vizlet::new("Right Stick", "", window());
        let mut synapse = Synapse::new("XY Position");
        let x = synapse.add_input("X", ValueType::Number);
        let object = synapse.add_object();
        synapse.slots.set_formula("PositionX", Some("X"));
        synapse.slots.rows.push(RowInput {
            field: "PositionX".to_owned(),
            input: x,
            inverted: false,
        });
        synapse.slots.set_setting("Width", "X * 20");
        let mut engram = Engram::new(
            "Orange Circle",
            Preset::named("Circle").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        engram.set_in_synapse("Width", true);
        let neuronode = NeuroNode::new("Stick Dot");
        let kinesis = Kinesis::new("Move");
        let kinds = [
            NodeKind::Device(DeviceNode::new(
                DeviceIdentity::new(0x231d, 0x0200, None, "/dev/input/event5"),
                "Stick",
                2,
                0,
            )),
            NodeKind::Synapse(synapse.id()),
            NodeKind::Engram(engram.id()),
            NodeKind::NeuroNode(neuronode.id()),
            NodeKind::Kinesis(kinesis.id()),
        ];
        library.insert_kinesis(kinesis);
        library.insert_synapse(synapse);
        library.insert_engram(engram);
        library.insert_neuronode(neuronode);
        let graph = &mut vizlet.graph;
        let [axis, xy, circle, stick_dot, kinesis] = kinds.map(|kind| {
            graph
                .add_node(kind, GraphPosition { x: 10.0, y: 20.0 }, &library)
                .unwrap()
        });
        let fixed = |node| Endpoint {
            node,
            port: Port::Fixed,
        };
        let pin = |node, pin| Endpoint {
            node,
            port: Port::Pin(pin),
        };
        graph.connect(roll(axis), pin(xy, x), &library).unwrap();
        graph
            .connect(fixed(circle), pin(xy, object), &library)
            .unwrap();
        graph
            .connect(fixed(xy), fixed(stick_dot), &library)
            .unwrap();
        let socket = Endpoint {
            node: xy,
            port: Port::Kinesis,
        };
        graph.connect(fixed(kinesis), socket, &library).unwrap();
        graph.set_layers(vec![stick_dot], &library).unwrap();
        Chain {
            library,
            vizlet,
            axis,
            xy,
            x,
            circle,
            stick_dot,
            kinesis,
        }
    }

    fn window() -> WindowSettings {
        WindowSettings {
            size: WindowSize::new(300.0, 300.0).unwrap(),
            position: WindowPosition::default(),
            always_on_top: true,
            click_through: false,
            locked: false,
            overlay: true,
            capture_window: false,
            capture_background: CaptureBackground::Transparent,
            open_at_start: false,
            outline: false,
        }
    }

    /// The Signal the chain starts with: axis 1 of the stick at `node`.
    fn roll(node: NodeId) -> Endpoint {
        Endpoint {
            node,
            port: Port::Signal(SignalKind::Axis, NonZeroU16::MIN),
        }
    }

    /// [`sync`] with the stick called "Left" and its axis 1 "Roll".
    fn sync_named(snarl: &mut Snarl<GraphNode>, vizlet: &Vizlet, library: &Library) {
        let table = SignalTable::default();
        let mut names = DeviceNames::default();
        let stick = DeviceIdentity::new(0x231d, 0x0200, None, "/dev/input/event5");
        names.set_device_name(&stick, &table, "Left".to_owned());
        let (kind, name) = (SignalKind::Axis, "Roll".to_owned());
        names.set_signal_name(&stick, kind, NonZeroU16::MIN, &table, name);
        let devices = Devices {
            names: &names,
            table: &table,
            on_graph: &[],
        };
        sync(snarl, vizlet, library, devices);
    }

    fn shown(chain: &Chain) -> Snarl<GraphNode> {
        let mut snarl = Snarl::new();
        sync_named(&mut snarl, &chain.vizlet, &chain.library);
        snarl
    }

    /// The place of the first pin `pins` has that `is` picks.
    fn at(pins: &[GraphPin], is: impl Fn(&GraphPin) -> bool) -> usize {
        pins.iter().position(is).unwrap()
    }

    fn snarl_id(snarl: &Snarl<GraphNode>, source: Source) -> SnarlId {
        snarl
            .node_ids()
            .find(|(_, node)| node.source == source)
            .map(|(id, _)| id)
            .unwrap()
    }

    #[test]
    fn every_node_wire_and_layer_of_the_model_is_shown() {
        let chain = chain();
        let snarl = shown(&chain);

        assert_eq!(snarl.nodes().count(), 6);
        let xy = &snarl[snarl_id(&snarl, Source::Node(chain.xy))];
        assert_eq!(xy.title, "XY Position");
        assert_eq!(xy.kind, Kind::Synapse);
        assert_eq!(xy.summary, None, "a Synapse shows its rows, not a summary");
        let labels =
            |pins: &[GraphPin]| pins.iter().map(|pin| pin.label.clone()).collect::<Vec<_>>();
        let view = xy.synapse.as_ref().unwrap();
        let rows: Vec<&str> = view.rows.iter().map(|row| row.row.label.as_str()).collect();
        assert_eq!(&rows[..3], ["Position X", "Position Y", "Fill colour"]);
        assert!(rows.contains(&"Width"));
        assert_eq!(
            xy.inputs[0].role,
            PinRole::Body,
            "the first input draws the node"
        );
        assert_eq!(xy.inputs[1].row, Some(0));
        let after_rows = &labels(&xy.inputs)[1 + rows.len()..];
        assert_eq!(
            after_rows,
            ["Orange Circle", "Move", ATTACH, "When pressed"]
        );
        assert_eq!(labels(&xy.outputs), ["XY Position"]);
        let axis = &snarl[snarl_id(&snarl, Source::Node(chain.axis))];
        assert_eq!(
            (axis.title.as_str(), labels(&axis.outputs)),
            (
                "Left",
                vec![String::new(), "Roll".to_owned(), "Axis2".to_owned()]
            )
        );
        let stick_dot = &snarl[snarl_id(&snarl, Source::Node(chain.stick_dot))];
        assert_eq!(stick_dot.badge, Some(Badge::Live));
        assert_eq!(
            labels(&stick_dot.inputs),
            ["XY Position", "drop an Engram or Synapse here"]
        );
        assert_eq!(labels(&stick_dot.outputs), ["Stick Dot"]);
        let vizlet = &snarl[snarl_id(&snarl, Source::Vizlet)];
        assert_eq!(
            labels(&vizlet.inputs),
            ["Stick Dot", "drop a NeuroNode here"]
        );
        // Four model wires and one layer wire.
        assert_eq!(snarl.wires().count(), 5);
        let layer_wire = (
            OutPinId {
                node: snarl_id(&snarl, Source::Node(chain.stick_dot)),
                output: 0,
            },
            InPinId {
                node: snarl_id(&snarl, Source::Vizlet),
                input: 0,
            },
        );
        assert!(snarl.wires().any(|wire| wire == layer_wire));
    }

    #[test]
    fn every_node_has_its_kind_tag() {
        let chain = chain();
        let snarl = shown(&chain);
        let kind = |snarl: &Snarl<GraphNode>, source| snarl[snarl_id(snarl, source)].kind;

        assert_eq!(kind(&snarl, Source::Node(chain.axis)), Kind::Device);
        assert_eq!(kind(&snarl, Source::Node(chain.xy)), Kind::Synapse);
        assert_eq!(Kind::Synapse.tag(), "SYNAPSE");
        assert_eq!(kind(&snarl, Source::Node(chain.circle)), Kind::Engram);
        assert_eq!(kind(&snarl, Source::Node(chain.stick_dot)), Kind::NeuroNode);
        assert_eq!(kind(&snarl, Source::Node(chain.kinesis)), Kind::Kinesis);
        assert_eq!(kind(&snarl, Source::Vizlet), Kind::Vizlet);
    }

    #[test]
    fn a_pieces_name_and_a_filled_slots_name_are_the_name_of_what_is_plugged_in() {
        let chain = chain();
        let snarl = shown(&chain);
        let node = |source| &snarl[snarl_id(&snarl, source)];
        let names = |pins: &[GraphPin]| -> Vec<Option<NameOf>> {
            pins.iter().map(|pin| pin.name_of.clone()).collect()
        };
        let signal = |number| {
            let number = NonZeroU16::new(number).unwrap();
            Some(NameOf::Signal(chain.axis, SignalKind::Axis, number))
        };
        let item = |node| Some(NameOf::Item(node));

        assert_eq!(
            names(&node(Source::Node(chain.axis)).outputs),
            vec![None, signal(1), signal(2)]
        );
        let xy = node(Source::Node(chain.xy));
        let circle = at(&xy.inputs, |pin| pin.label == "Orange Circle");
        let xy_names = names(&xy.inputs);
        assert_eq!(
            (&xy_names[..3], &xy_names[circle..]),
            (
                &[None, signal(1), None][..],
                &[item(chain.circle), item(chain.kinesis), None, None][..]
            ),
            "the X row is named after its Signal; empty rows and sockets rename nothing"
        );
        assert_eq!(names(&xy.outputs), vec![item(chain.xy)]);
        assert_eq!(
            names(&node(Source::Node(chain.stick_dot)).inputs),
            vec![item(chain.xy), None]
        );
        assert_eq!(
            names(&node(Source::Vizlet).inputs),
            vec![item(chain.stick_dot), None]
        );
    }

    #[test]
    fn a_shown_wire_turns_back_into_the_models_endpoints() {
        let chain = chain();
        let snarl = shown(&chain);
        let from = OutPinId {
            node: snarl_id(&snarl, Source::Node(chain.axis)),
            output: 1,
        };
        let xy = snarl_id(&snarl, Source::Node(chain.xy));
        let to = InPinId {
            node: xy,
            input: at(&snarl[xy].inputs, |pin| {
                pin.role == PinRole::Port(Port::Pin(chain.x))
            }),
        };
        assert_eq!(
            snarl[xy].inputs[to.input].row,
            Some(0),
            "X is on the first row"
        );
        assert!(snarl.wires().any(|wire| wire == (from, to)));
        let axis = piece(&snarl, from).unwrap();

        assert_eq!(
            drop_edit(&snarl, axis, to),
            DropEdit::Row {
                from: roll(chain.axis),
                node: chain.xy,
                row: 0,
            }
        );
        assert_eq!(
            unwire(&snarl, to),
            Some(Unwire::Signal {
                node: chain.xy,
                input: chain.x
            })
        );
    }

    #[test]
    fn a_closed_cortex_stands_for_its_nodes_and_an_editor_shows_them_all_the_same() {
        let mut chain = chain();
        let at = GraphPosition { x: -40.0, y: 5.0 };
        let members = vec![chain.xy, chain.circle];
        let graph = &mut chain.vizlet.graph;
        let id = graph
            .add_cortex("Dot", members, at, &chain.library)
            .unwrap();
        let open = shown(&chain);
        chain.vizlet.graph.close_cortex(id, at);
        let mut snarl = open;
        sync_named(&mut snarl, &chain.vizlet, &chain.library);

        let sources: Vec<Source> = snarl.node_ids().map(|(_, node)| node.source).collect();
        assert!(sources.contains(&Source::Cortex(id)));
        assert!(!sources.contains(&Source::Node(chain.xy)));
        assert!(!sources.contains(&Source::Node(chain.circle)));
        let node = snarl_id(&snarl, Source::Cortex(id));
        let labels: Vec<&str> = (snarl[node].inputs.iter())
            .map(|pin| pin.label.as_str())
            .collect();
        assert_eq!(labels, ["XY Position: Position X", "XY Position: Kinesis"]);
        assert_eq!(
            snarl.wires().count(),
            4,
            "all but the Engram's, and the layer's"
        );

        let left = |input| InPinId { node, input };
        let (from, x) = (roll(chain.axis), chain.x);
        let swap = DropEdit::Swap {
            from,
            node: chain.xy,
            input: x,
        };
        assert_eq!(drop_edit(&snarl, Piece::Output(from), left(0)), swap);
        let kinesis = drop_edit(&snarl, Piece::Output(from), left(1));
        assert!(matches!(kinesis, DropEdit::Kinesis { node, .. } if node == chain.xy));
        let layer = drop_edit(&snarl, Piece::Layer(chain.stick_dot), left(0));
        assert!(matches!(layer, DropEdit::Refuse(_)));
        let signal = Unwire::Signal {
            node: chain.xy,
            input: x,
        };
        assert_eq!(unwire(&snarl, left(0)), Some(signal));
        assert_eq!(node_fed(&snarl, left(1)), Some(chain.xy));
        let right = OutPinId { node, output: 0 };
        let drawing = Endpoint {
            node: chain.xy,
            port: Port::Fixed,
        };
        assert_eq!(piece(&snarl, right), Some(Piece::Output(drawing)));

        let (names, table) = (DeviceNames::default(), SignalTable::default());
        let devices = Devices {
            names: &names,
            table: &table,
            on_graph: &[],
        };
        let mut all = Snarl::new();
        sync_all_open(&mut all, &chain.vizlet, &chain.library, devices);
        let shows = |source| all.node_ids().any(|(_, node)| node.source == source);
        assert!(shows(Source::Node(chain.xy)) && !shows(Source::Cortex(id)));
    }

    #[test]
    fn a_layer_wire_goes_only_from_a_neuronode_into_the_vizlet_node() {
        let chain = chain();
        let snarl = shown(&chain);
        let vizlet = snarl_id(&snarl, Source::Vizlet);
        let layer_out = OutPinId {
            node: snarl_id(&snarl, Source::Node(chain.stick_dot)),
            output: 0,
        };
        let free_layer = InPinId {
            node: vizlet,
            input: 1,
        };
        let engram_out = OutPinId {
            node: snarl_id(&snarl, Source::Node(chain.circle)),
            output: 0,
        };
        let xy = snarl_id(&snarl, Source::Node(chain.xy));
        let xy_object = InPinId {
            node: xy,
            input: at(&snarl[xy].inputs, |pin| pin.label == "Orange Circle"),
        };

        let (layer, engram) = (
            piece(&snarl, layer_out).unwrap(),
            piece(&snarl, engram_out).unwrap(),
        );

        assert_eq!(
            drop_edit(&snarl, layer, free_layer),
            DropEdit::PlaceLayer {
                node: chain.stick_dot,
                at: 0
            },
            "the socket puts it in front"
        );
        assert!(matches!(
            drop_edit(&snarl, engram, free_layer),
            DropEdit::Refuse(_)
        ));
        assert!(matches!(
            drop_edit(&snarl, layer, xy_object),
            DropEdit::Refuse(_)
        ));
        assert_eq!(
            unwire(
                &snarl,
                InPinId {
                    node: vizlet,
                    input: 0
                }
            ),
            Some(Unwire::Layer(0))
        );
    }

    #[test]
    fn an_engram_on_the_drop_zone_is_attached_and_a_signal_on_a_row_plugs_it() {
        let chain = chain();
        let snarl = shown(&chain);
        let xy = snarl_id(&snarl, Source::Node(chain.xy));
        let pin = |input| InPinId { node: xy, input };
        let inputs = &snarl[xy].inputs;
        let socket = at(inputs, |pin| pin.role == PinRole::Socket);
        let y_row = at(inputs, |pin| pin.row == Some(1));
        let axis = roll(chain.axis);
        let circle = Endpoint {
            node: chain.circle,
            port: Port::Fixed,
        };

        assert_eq!(
            drop_edit(&snarl, Piece::Output(circle), pin(socket)),
            DropEdit::Attach {
                from: circle,
                node: chain.xy
            }
        );
        assert_eq!(unwire(&snarl, pin(socket)), None);
        assert_eq!(inputs[y_row].role, PinRole::Row(1), "Y has nothing on it");
        assert_eq!(
            drop_edit(&snarl, Piece::Output(axis), pin(y_row)),
            DropEdit::Row {
                from: axis,
                node: chain.xy,
                row: 1
            }
        );
        let width = Piece::Size("VizletWidth");
        assert_eq!(
            drop_edit(&snarl, width, pin(y_row)),
            DropEdit::Size {
                name: "VizletWidth",
                node: chain.xy,
                row: 1
            }
        );
        assert!(matches!(
            drop_edit(&snarl, width, pin(socket)),
            DropEdit::Refuse(_)
        ));
        assert!(matches!(
            drop_edit(&snarl, Piece::Output(axis), pin(0)),
            DropEdit::Refuse(_)
        ));
    }

    #[test]
    fn a_glia_on_the_drop_zone_is_attached_and_shows_as_a_notch_above_it() {
        let mut chain = chain();
        let glia = Glia::new("Faint");
        let kind = NodeKind::Glia(glia.id());
        chain.library.insert_glia(glia);
        let at_place = GraphPosition { x: 10.0, y: 20.0 };
        let node = chain.vizlet.graph.add_node(kind, at_place, &chain.library);
        let from = Endpoint {
            node: node.unwrap(),
            port: Port::Fixed,
        };
        let snarl = shown(&chain);
        let shown_glia = &snarl[snarl_id(&snarl, Source::Node(from.node))];
        assert_eq!((shown_glia.kind, shown_glia.tint), (Kind::Glia, Tint::Glia));
        assert_eq!(shown_glia.outputs[0].nib, Nib::Glia);
        let xy = snarl_id(&snarl, Source::Node(chain.xy));
        let socket = at(&snarl[xy].inputs, |pin| pin.role == PinRole::Socket);
        assert!(snarl[xy].inputs[socket].socket);
        let to = InPinId {
            node: xy,
            input: socket,
        };
        let edit = drop_edit(&snarl, Piece::Output(from), to);
        assert_eq!(
            edit,
            DropEdit::Attach {
                from,
                node: chain.xy
            }
        );

        let socket_end = Endpoint {
            node: chain.xy,
            port: Port::Glia,
        };
        chain
            .vizlet
            .graph
            .connect(from, socket_end, &chain.library)
            .unwrap();
        let snarl = shown(&chain);
        let xy = &snarl[snarl_id(&snarl, Source::Node(chain.xy))];
        let notch = at(&xy.inputs, |pin| pin.label == "Faint");
        assert_eq!(
            (xy.inputs[notch].nib, xy.inputs[notch].socket),
            (Nib::Glia, false)
        );
        assert_eq!(xy.inputs[notch].role, PinRole::Port(Port::Glia));
        assert_eq!(xy.inputs[notch + 1].label, ATTACH);
    }

    #[test]
    fn slots_take_the_nib_of_what_is_plugged_in_and_empty_receivers_are_sockets() {
        let mut chain = chain();
        let snarl = shown(&chain);
        let node = |snarl: &Snarl<GraphNode>, id| snarl[snarl_id(snarl, Source::Node(id))].clone();
        let xy = node(&snarl, chain.xy);
        assert_eq!(xy.inputs[1].nib, Nib::Value(ValueType::Number));
        let circle = at(&xy.inputs, |pin| pin.label == "Orange Circle");
        assert_eq!(xy.inputs[circle].nib, Nib::Engram);
        assert_eq!(xy.outputs.last().unwrap().nib, Nib::Drawing);
        let kinesis = at(&xy.inputs, |pin| pin.label == "Move");
        let slot = &xy.inputs[kinesis];
        assert_eq!((slot.nib, slot.socket), (Nib::Kinesis, false));
        let stick_dot = node(&snarl, chain.stick_dot);
        assert_eq!(
            (stick_dot.inputs[0].nib, stick_dot.inputs[0].socket),
            (Nib::Drawing, false)
        );

        chain.vizlet.graph.disconnect(Endpoint {
            node: chain.stick_dot,
            port: Port::Fixed,
        });
        let mut snarl = snarl;
        sync_named(&mut snarl, &chain.vizlet, &chain.library);

        let stick_dot = node(&snarl, chain.stick_dot);
        assert!(stick_dot.inputs[0].socket);
        assert_eq!(stick_dot.inputs[0].label, "drop an Engram or Synapse here");
    }

    #[test]
    fn a_removed_node_goes_and_the_others_keep_their_snarl_ids() {
        let mut chain = chain();
        let mut snarl = shown(&chain);
        let circle_before = snarl_id(&snarl, Source::Node(chain.circle));
        let vizlet_before = snarl_id(&snarl, Source::Vizlet);

        chain.vizlet.graph.remove_node(chain.xy).unwrap();
        sync_named(&mut snarl, &chain.vizlet, &chain.library);

        assert_eq!(snarl.nodes().count(), 5);
        assert_eq!(snarl_id(&snarl, Source::Node(chain.circle)), circle_before);
        assert_eq!(snarl_id(&snarl, Source::Vizlet), vizlet_before);
        // Only the layer wire is left.
        assert_eq!(snarl.wires().count(), 1);
    }

    #[test]
    fn a_dragged_node_moves_in_the_model() {
        let mut chain = chain();
        let mut snarl = shown(&chain);
        let id = snarl_id(&snarl, Source::Node(chain.circle));
        snarl.get_node_info_mut(id).unwrap().pos = pos2(300.0, -50.0);

        assert!(read_positions(&snarl, &mut chain.vizlet.graph));
        assert_eq!(
            chain.vizlet.graph.node(chain.circle).unwrap().position,
            GraphPosition { x: 300.0, y: -50.0 }
        );
        assert!(!read_positions(&snarl, &mut chain.vizlet.graph));
    }

    #[test]
    fn placing_a_layer_moves_it_and_removing_one_keeps_the_neuronode() {
        let mut chain = chain();
        let second = NeuroNode::new("Halo");
        let second_kind = NodeKind::NeuroNode(second.id());
        chain.library.insert_neuronode(second);
        let graph = &mut chain.vizlet.graph;
        let halo = graph
            .add_node(second_kind, GraphPosition::default(), &chain.library)
            .unwrap();

        place_layer(graph, halo, 0, &chain.library).unwrap();
        assert_eq!(graph.layers(), [halo, chain.stick_dot]);
        place_layer(graph, halo, 2, &chain.library).unwrap();
        assert_eq!(graph.layers(), [chain.stick_dot, halo]);
        remove_layer(graph, 0, &chain.library).unwrap();
        assert_eq!(graph.layers(), [halo]);
        assert!(graph.node(chain.stick_dot).is_some());
    }
}
