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
//! A Synapse is shown as two halves (D48, Mockup E): its Engram properties box, a row per property
//! of the Engrams plugged in, each row a slot for one Signal, with the Engram notches under it; and
//! its Outputs box. [`SynapseView`] holds what both show; its pins are the rows, the notches and
//! the outputs, and two hidden pins draw the halves. A device's node (D64) is drawn by one hidden
//! pin too, and its other pins are the Signals it shows.

use std::collections::HashMap;
use std::num::NonZeroU16;

use eframe::egui::pos2;
use egui_snarl::{InPinId, NodeId as SnarlId, OutPinId, Snarl};
use starvizion_model::{
    Analysis, DeviceNode, Endpoint, Engram, Graph, GraphError, GraphPosition, GraphSize, Library,
    NeuroNodeMode, Node, NodeId, NodeKind, PinId, PinType, Port, RowsView, Shape, SignalKind,
    SourceSignal, SynapseKind, ValueType, Vizlet,
};

use crate::devices::{self, Devices};
use crate::pin_names;
use crate::synapse_rows::{self, PropertyRow};

/// One node as the graph shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct GraphNode {
    pub source: Source,
    pub title: String,
    pub tint: Tint,
    /// The kind tag after the title (Mockup E): a Synapse's is derived from what is plugged in.
    pub kind: Kind,
    /// Live or Static on a NeuroNode: derived, never set.
    pub badge: Option<Badge>,
    /// The one line under the node, such as an Engram's shape and size.
    pub summary: Option<String>,
    pub inputs: Vec<GraphPin>,
    pub outputs: Vec<GraphPin>,
    /// What a Synapse's two halves show.
    pub synapse: Option<SynapseView>,
    /// The size a Synapse was dragged to, inside its frame; `None` for its usual size, and for
    /// every other node, which fits what it shows.
    pub size: Option<GraphSize>,
}

/// A Synapse node's two halves (D48).
#[derive(Debug, Clone, PartialEq)]
pub struct SynapseView {
    /// The Engram properties box; empty without an Engram, when there is no box.
    pub rows: Vec<RowView>,
    /// An Engram or a drawing is plugged in: there is something to draw.
    pub has_engram: bool,
    pub outputs: Vec<OutputView>,
    /// Which rows show: the usual ones, all ("More") or those in use ("Filled only").
    pub rows_view: RowsView,
}

/// One row of the Engram properties box.
#[derive(Debug, Clone, PartialEq)]
pub struct RowView {
    pub row: PropertyRow,
    /// What is plugged on, if a wire comes into the row's input.
    pub plugged: Option<Plugged>,
}

/// A piece plugged onto a row.
#[derive(Debug, Clone, PartialEq)]
pub struct Plugged {
    pub from: Endpoint,
    /// The piece's name, as formulas read it.
    pub label: String,
    pub nib: Nib,
    pub name_of: Option<NameOf>,
}

/// One row of the Outputs box.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputView {
    pub pin: PinId,
    pub name: String,
    pub value_type: ValueType,
    pub expression: String,
}

/// Which model node a shown node stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    /// The Vizlet node, implied by the model's layer list.
    Vizlet,
    Node(NodeId),
}

/// The header colour: what kind of node it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    Signal,
    PlainSynapse,
    SensorySynapse,
    MotorSynapse,
    Engram,
    NeuroNode,
    Vizlet,
}

/// What kind of node it is, as the tag after its title says (D43, Mockup E).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Device,
    /// A data source's field (D53).
    Signal,
    Engram,
    /// No Engram plugged in: a plain Synapse, or one with only outputs (a constants Synapse).
    Synapse,
    /// An Engram and no Signal.
    MotorSynapse,
    /// A Signal, with or without Engrams.
    SensorySynapse,
    NeuroNode,
    Vizlet,
}

impl Kind {
    /// The tag's text.
    pub fn tag(self) -> &'static str {
        match self {
            Kind::Device => "DEVICE",
            Kind::Signal => "SIGNAL",
            Kind::Engram => "ENGRAM",
            Kind::Synapse => "SYNAPSE",
            Kind::MotorSynapse => "MOTOR SYNAPSE",
            Kind::SensorySynapse => "SENSORY SYNAPSE",
            Kind::NeuroNode => "NEURONODE",
            Kind::Vizlet => "VIZLET",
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
    /// An input of the Synapse at this node with nothing wired in.
    Input(NodeId, PinId),
    /// A value output of the Synapse at this node.
    Output(NodeId, PinId),
    /// The Vizlet itself, from the Vizlet node's title: the same as renaming its tab.
    Vizlet,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraphPin {
    /// The piece's name, the one formulas read (D43), or what a socket takes.
    pub label: String,
    /// The nib of what it carries; on a slot, of what is plugged in or what it takes.
    pub nib: Nib,
    pub role: PinRole,
    /// Drawn as a dashed drop socket: a Synapse's sockets, an empty NeuroNode, the Vizlet's free
    /// layer.
    pub socket: bool,
    /// What clicking the name renames; nothing on a socket or an empty Engram slot.
    pub name_of: Option<NameOf>,
    /// On a Synapse, the row of the Engram properties box this pin is, by its place in
    /// [`SynapseView::rows`].
    pub row: Option<usize>,
}

/// What a connection carries, which sets its nib and colour (D43).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nib {
    /// A Signal's value or a Synapse's: round, or a teardrop for a colour.
    Value(ValueType),
    /// An Engram as stored: a rounded square head.
    Engram,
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
}

/// A Synapse's drop socket: it adds a pin for the piece dropped on it (D43). Its Signals go onto
/// rows (D48), so the one socket left is "drop an Engram here".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Socket {
    /// Adds an Object pin: an Engram or another Synapse's drawing.
    Object,
    /// Adds an input of any value type, text included, named after what is dropped, for the
    /// Synapse's formulas to read: a data source's field such as a chat message (D54).
    Value,
}

/// What a pin is in the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinRole {
    Port(Port),
    /// A NeuroNode's way into the Vizlet node.
    LayerOutput,
    /// The Vizlet node's layer pin at this place, top first; one past the last layer is the
    /// socket.
    Layer(usize),
    /// One of a Synapse's drop sockets.
    Socket(Socket),
    /// A row of the Engram properties box with nothing plugged on, by its place in
    /// [`SynapseView::rows`]. A row with a piece on it is its input's [`PinRole::Port`].
    Row(usize),
    /// A Synapse's half, drawn by its first input (the Engram properties) or first output (the
    /// Outputs), or a device's whole node, drawn by its first output: no place of its own and no
    /// wire.
    Half,
}

/// What a piece dropped on a slot or a socket asks the model to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropEdit {
    /// Plug into the slot, replacing what is plugged in there.
    Plug {
        from: Endpoint,
        to: Endpoint,
    },
    /// Give the Synapse at `node` a new pin for the piece, and plug it in.
    AddPin {
        from: Endpoint,
        node: NodeId,
        socket: Socket,
    },
    /// Plug onto the row at this place of the Synapse at `node`, in place of what is there.
    Row {
        from: Endpoint,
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
    /// Take the piece off the row at this place of the Synapse at `node`; the row stays.
    Row {
        node: NodeId,
        row: usize,
    },
    /// Take the layer at this place off the Vizlet.
    Layer(usize),
}

/// The line under a data source field's title: how long a `showing` field stays true, how many
/// lines a `history` holds, or that StarVizion has no such field.
fn source_summary(signal: &SourceSignal) -> Option<String> {
    if signal.value_type().is_none() {
        Some("not a field StarVizion has".to_owned())
    } else if signal.is_showing() {
        Some(format!(
            "true for {} s after each",
            signal.showing_seconds()
        ))
    } else if signal.is_history() {
        Some(format!("the latest {} lines", signal.history_lines()))
    } else {
        None
    }
}

/// Brings `snarl` in line with the Vizlet's graph: removes nodes the graph no longer has, updates
/// the rest and their positions, adds new ones, and lays every wire again.
pub fn sync(snarl: &mut Snarl<GraphNode>, vizlet: &Vizlet, library: &Library, devices: Devices) {
    let graph = &vizlet.graph;
    // WHY: a hand-edited graph with a loop cannot be analysed; it is still shown, without badges.
    let analysis = graph.analyse(library).ok();
    let stale: Vec<SnarlId> = snarl
        .node_ids()
        .filter(|(_, node)| match node.source {
            Source::Vizlet => false,
            Source::Node(id) => graph.node(id).is_none(),
        })
        .map(|(id, _)| id)
        .collect();
    for id in stale {
        snarl.remove_node(id);
    }
    let mut shown: HashMap<Source, SnarlId> = snarl
        .node_ids()
        .map(|(id, node)| (node.source, id))
        .collect();
    let vizlet_node = describe_vizlet(vizlet, library);
    put(snarl, &mut shown, graph.vizlet_node_position, vizlet_node);
    for node in graph.nodes() {
        let mut described = describe(node, graph, library, analysis.as_ref(), devices);
        // WHY: only a Synapse is resized (Alan, 2026-12-18); the rest fit what they show.
        if described.synapse.is_some() {
            described.size = node.size;
        }
        put(snarl, &mut shown, node.position, described);
    }
    lay_wires(snarl, graph, &shown);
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
        (Source::Vizlet, PinRole::Port(port)) => Some(Piece::Output(Endpoint {
            node: NodeId::VIZLET,
            port,
        })),
        _ => None,
    }
}

/// What dropping `piece` on the input `to` means in the model: a slot takes it in place of what
/// it holds, a Synapse's socket adds a pin for it, the Vizlet node takes only layers.
pub fn drop_edit(snarl: &Snarl<GraphNode>, piece: Piece, to: InPinId) -> DropEdit {
    let in_node = &snarl[to.node];
    let in_pin = &in_node.inputs[to.input];
    let in_role = in_pin.role;
    if let (Piece::Output(from), Source::Node(node), Some(row)) =
        (piece, in_node.source, in_pin.row)
    {
        return DropEdit::Row { from, node, row };
    }
    match (piece, in_node.source, in_role) {
        (Piece::Layer(node), Source::Vizlet, PinRole::Layer(at)) => {
            DropEdit::PlaceLayer { node, at }
        }
        (Piece::Layer(_), _, _) => {
            DropEdit::Refuse("a NeuroNode's layer goes only into the Vizlet node")
        }
        (Piece::Output(from), Source::Node(node), PinRole::Port(port)) => DropEdit::Plug {
            from,
            to: Endpoint { node, port },
        },
        (Piece::Output(from), Source::Node(node), PinRole::Socket(socket)) => {
            DropEdit::AddPin { from, node, socket }
        }
        (_, Source::Node(_), PinRole::Half) => DropEdit::Refuse("drop it on a row or a notch"),
        _ => DropEdit::Refuse("only a NeuroNode's layer goes into the Vizlet node"),
    }
}

/// What taking the wire off `to` means in the model; `None` for a pin that is not the model's,
/// such as a socket.
pub fn unwire(snarl: &Snarl<GraphNode>, to: InPinId) -> Option<Unwire> {
    let node = &snarl[to.node];
    let pin = &node.inputs[to.input];
    match (node.source, pin.role) {
        (Source::Node(node), PinRole::Port(_)) if let Some(row) = pin.row => {
            Some(Unwire::Row { node, row })
        }
        (Source::Node(node), PinRole::Port(port)) => Some(Unwire::Input(Endpoint { node, port })),
        (Source::Vizlet, PinRole::Layer(at)) => Some(Unwire::Layer(at)),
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

/// Lays every wire of the graph, and one from each layer's NeuroNode into the Vizlet node.
fn lay_wires(snarl: &mut Snarl<GraphNode>, graph: &Graph, shown: &HashMap<Source, SnarlId>) {
    let laid: Vec<(OutPinId, InPinId)> = snarl.wires().collect();
    for (from, to) in laid {
        snarl.disconnect(from, to);
    }
    for wire in graph.wires() {
        let from = find_pin(snarl, shown, wire.from.node, |pins| {
            pin_index(pins, PinRole::Port(wire.from.port))
        });
        let to = find_pin(snarl, shown, wire.to.node, |pins| {
            pin_index(pins, PinRole::Port(wire.to.port))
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

/// The shown node for `node` and the index `index` picks from its outputs or inputs.
fn find_pin(
    snarl: &Snarl<GraphNode>,
    shown: &HashMap<Source, SnarlId>,
    node: NodeId,
    index: impl Fn(&GraphNode) -> Option<usize>,
) -> Option<(SnarlId, usize)> {
    let source = if node == NodeId::VIZLET {
        Source::Vizlet
    } else {
        Source::Node(node)
    };
    let &id = shown.get(&source)?;
    Some((id, index(&snarl[id])?))
}

fn pin_index(node: &GraphNode, role: PinRole) -> Option<usize> {
    node.outputs
        .iter()
        .position(|pin| pin.role == role)
        .or_else(|| node.inputs.iter().position(|pin| pin.role == role))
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
        outputs: [Port::VizletWidth, Port::VizletHeight]
            .into_iter()
            .map(|port| {
                let from = Endpoint {
                    node: NodeId::VIZLET,
                    port,
                };
                GraphPin {
                    label: pin_names::vizlet_output_name(from)
                        .unwrap_or_default()
                        .to_owned(),
                    nib: Nib::Value(ValueType::Number),
                    role: PinRole::Port(port),
                    socket: false,
                    name_of: None,
                    row: None,
                }
            })
            .collect(),
        synapse: None,
        size: None,
    }
}

fn describe(
    node: &Node,
    graph: &Graph,
    library: &Library,
    analysis: Option<&Analysis>,
    devices: Devices,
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
            synapse: None,
            size: None,
        },
        NodeKind::Source(signal) => {
            let outputs = signal.value_type().map(|value_type| GraphPin {
                label: pin_names::source_piece_name(signal),
                nib: Nib::Value(value_type),
                role: PinRole::Port(Port::Fixed),
                socket: false,
                name_of: None,
                row: None,
            });
            GraphNode {
                source,
                title: signal.label(),
                tint: Tint::Signal,
                kind: Kind::Signal,
                badge: None,
                summary: source_summary(signal),
                inputs: Vec::new(),
                outputs: outputs.into_iter().collect(),
                synapse: None,
                size: None,
            }
        }
        NodeKind::Synapse(item) => {
            let Some(synapse) = library.synapse(*item) else {
                return GraphNode {
                    source,
                    title,
                    tint: Tint::PlainSynapse,
                    kind: Kind::Synapse,
                    badge: None,
                    summary: Some("not in the User Library".to_owned()),
                    inputs: Vec::new(),
                    outputs: Vec::new(),
                    synapse: None,
                    size: None,
                };
            };
            let (inputs, outputs, view) = synapse_pins(synapse, node.id, graph, library);
            // WHY: without an Engram a Synapse is plain, even with a Signal reaching it (D48,
            // answer 6b: no Engram is SYNAPSE).
            let kind = match analysis.and_then(|analysis| analysis.synapse_kind(node.id)) {
                Some(SynapseKind::Sensory) if view.has_engram => Kind::SensorySynapse,
                Some(SynapseKind::Motor) => Kind::MotorSynapse,
                _ => Kind::Synapse,
            };
            let tint = match kind {
                Kind::SensorySynapse => Tint::SensorySynapse,
                Kind::MotorSynapse => Tint::MotorSynapse,
                _ => Tint::PlainSynapse,
            };
            GraphNode {
                source,
                title,
                tint,
                kind,
                badge: None,
                summary: None,
                inputs,
                outputs,
                synapse: Some(view),
                size: None,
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
            synapse: None,
            size: None,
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
            inputs: vec![drawing_slot(
                graph,
                library,
                Endpoint {
                    node: node.id,
                    port: Port::Fixed,
                },
                "drop an Engram or Synapse here",
            )],
            outputs: vec![GraphPin {
                label: title.clone(),
                nib: Nib::Layer,
                role: PinRole::LayerOutput,
                socket: false,
                name_of: Some(NameOf::Item(node.id)),
                row: None,
            }],
            title,
            synapse: None,
            size: None,
        },
    }
}

/// A device's pins: the hidden one drawing its node, then a piece for each Signal it shows.
fn device_pins(node: &Node, device: &DeviceNode, graph: &Graph, devices: Devices) -> Vec<GraphPin> {
    let in_use = graph.signals_in_use(node.id);
    let pieces = devices::shown_signals(node, device, &in_use)
        .into_iter()
        .map(|(kind, number)| GraphPin {
            label: devices.piece_name(device, kind, number),
            nib: Nib::Value(match kind {
                SignalKind::Axis => ValueType::Number,
                SignalKind::Button => ValueType::Boolean,
            }),
            role: PinRole::Port(Port::Signal(kind, number)),
            socket: false,
            name_of: Some(NameOf::Signal(node.id, kind, number)),
            row: None,
        });
    [half(Nib::Value(ValueType::Number))]
        .into_iter()
        .chain(pieces)
        .collect()
}

/// The hidden pin that draws a Synapse's half or a device's node.
fn half(nib: Nib) -> GraphPin {
    GraphPin {
        label: String::new(),
        nib,
        role: PinRole::Half,
        socket: false,
        name_of: None,
        row: None,
    }
}

/// A Synapse's pins and its two halves (D48). Inputs: the hidden pin drawing the Engram
/// properties, one per row, the Engram notches, "drop an Engram here", then any value input on no
/// row (one added in the Selected Node panel), which formulas still read. Outputs: the hidden pin
/// drawing the Outputs box, the value outputs, then the drawing if it takes an Engram, shown in the
/// title bar.
fn synapse_pins(
    synapse: &starvizion_model::Synapse,
    node: NodeId,
    graph: &Graph,
    library: &Library,
) -> (Vec<GraphPin>, Vec<GraphPin>, SynapseView) {
    let engrams = synapse_rows::engrams_reaching(graph, node, library);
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
    let rows: Vec<RowView> = synapse_rows::property_rows(synapse, &engrams)
        .into_iter()
        .map(|row| {
            let plugged = match &row.drive {
                synapse_rows::Drive::Plugged { input, name } => {
                    wire_into(*input).map(|wire| Plugged {
                        from: wire.from,
                        label: name.clone(),
                        nib: nib_of(graph, wire.from, library),
                        name_of: name_of_output(graph, wire.from),
                    })
                }
                _ => None,
            };
            RowView { row, plugged }
        })
        .collect();
    let mut inputs = vec![half(Nib::Engram)];
    let mut on_rows = Vec::new();
    for (at, view) in rows.iter().enumerate() {
        let input = match view.row.drive {
            synapse_rows::Drive::Plugged { input, .. } => Some(input),
            _ => None,
        };
        on_rows.extend(input);
        inputs.push(GraphPin {
            label: view.row.label.clone(),
            nib: view
                .plugged
                .as_ref()
                .map_or(Nib::Value(view.row.value_type), |plugged| plugged.nib),
            role: input.map_or(PinRole::Row(at), |input| PinRole::Port(Port::Pin(input))),
            socket: false,
            name_of: view
                .plugged
                .as_ref()
                .and_then(|plugged| plugged.name_of.clone()),
            row: Some(at),
        });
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
    inputs.push(GraphPin {
        label: "drop an Engram here".to_owned(),
        nib: Nib::Engram,
        role: PinRole::Socket(Socket::Object),
        socket: true,
        name_of: None,
        row: None,
    });
    for input in synapse.inputs() {
        if on_rows.contains(&input.id()) {
            continue;
        }
        let plugged = wire_into(input.id());
        inputs.push(GraphPin {
            label: input.name.clone(),
            nib: Nib::Value(input.value_type),
            role: PinRole::Port(Port::Pin(input.id())),
            socket: false,
            name_of: match plugged {
                Some(wire) => name_of_output(graph, wire.from),
                None => Some(NameOf::Input(node, input.id())),
            },
            row: None,
        });
    }
    inputs.push(GraphPin {
        label: "drop a Signal or value here".to_owned(),
        nib: Nib::Value(ValueType::Text),
        role: PinRole::Socket(Socket::Value),
        socket: true,
        name_of: None,
        row: None,
    });
    let mut outputs = vec![half(Nib::Value(ValueType::Number))];
    outputs.extend(synapse.outputs().iter().map(|output| GraphPin {
        label: output.name.clone(),
        nib: Nib::Value(output.value_type),
        role: PinRole::Port(Port::Pin(output.id())),
        socket: false,
        name_of: Some(NameOf::Output(node, output.id())),
        row: None,
    }));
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
        rows,
        has_engram,
        rows_view: graph
            .node(node)
            .map_or(RowsView::Usual, |shown| shown.rows_view),
        outputs: synapse
            .outputs()
            .iter()
            .map(|output| OutputView {
                pin: output.id(),
                name: output.name.clone(),
                value_type: output.value_type,
                expression: output.expression.clone(),
            })
            .collect(),
    };
    (inputs, outputs, view)
}

/// A slot that takes an Engram or a Synapse's drawing: named after what is plugged in, else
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
    GraphPin {
        label: graph.label(wire.from.node, library),
        nib: nib_of(graph, wire.from, library),
        role,
        socket: false,
        name_of: name_of_output(graph, wire.from),
        row: None,
    }
}

/// What the name of the piece at `from` is the name of.
fn name_of_output(graph: &Graph, from: Endpoint) -> Option<NameOf> {
    match (&graph.node(from.node)?.kind, from.port) {
        (NodeKind::Device(_), Port::Signal(kind, number)) => {
            Some(NameOf::Signal(from.node, kind, number))
        }
        // WHY: a data source's field keeps the field's name (D53); there is nothing to rename.
        (NodeKind::Source(_), _) => None,
        (_, Port::Fixed) => Some(NameOf::Item(from.node)),
        (_, Port::Pin(pin)) => Some(NameOf::Output(from.node, pin)),
        (_, Port::Signal(..) | Port::VizletWidth | Port::VizletHeight) => None,
    }
}

/// The nib of what an output carries.
fn nib_of(graph: &Graph, from: Endpoint, library: &Library) -> Nib {
    let is_engram = graph
        .node(from.node)
        .is_some_and(|node| matches!(node.kind, NodeKind::Engram(_)));
    match graph.output_type(from, library) {
        Ok(PinType::Value(value_type)) => Nib::Value(value_type),
        Ok(PinType::Object) if is_engram => Nib::Engram,
        // WHY: a wire from an output the source no longer has is drawn as a drawing; it cannot
        // be laid anyway (`lay_wires`).
        Ok(PinType::Object) | Err(_) => Nib::Drawing,
    }
}

/// The preset the Engram's shape was picked as, and a Text's words.
fn engram_summary(engram: &Engram) -> String {
    match engram.shape() {
        Shape::Text(text) => format!("Text \"{}\"", text.content),
        _ => engram.preset().to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use starvizion_model::{
        CaptureBackground, DeviceIdentity, FIELD_X, Look, NeuroNode, PinId, Preset, Rgba, RowInput,
        Synapse, WindowPosition, WindowSettings, WindowSize,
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
    }

    fn chain() -> Chain {
        let mut library = Library::default();
        let mut vizlet = Vizlet::new("Right Stick", "", window());
        let mut synapse = Synapse::new("XY Position");
        let x = synapse.add_input("X", ValueType::Number);
        let object = synapse.add_object();
        synapse.slots.x = Some("X".to_owned());
        synapse.slots.rows.push(RowInput {
            field: FIELD_X.to_owned(),
            input: x,
            inverted: false,
        });
        synapse.slots.set_setting("Width", "X * 20");
        let engram = Engram::new(
            "Orange Circle",
            Preset::named("Circle").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        let neuronode = NeuroNode::new("Stick Dot");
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
        ];
        library.insert_synapse(synapse);
        library.insert_engram(engram);
        library.insert_neuronode(neuronode);
        let graph = &mut vizlet.graph;
        let [axis, xy, circle, stick_dot] = kinds.map(|kind| {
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
        graph.set_layers(vec![stick_dot], &library).unwrap();
        Chain {
            library,
            vizlet,
            axis,
            xy,
            x,
            circle,
            stick_dot,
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

        assert_eq!(snarl.nodes().count(), 5);
        let xy = &snarl[snarl_id(&snarl, Source::Node(chain.xy))];
        assert_eq!(xy.title, "XY Position");
        assert_eq!(xy.kind, Kind::SensorySynapse);
        assert_eq!(xy.summary, None, "a Synapse shows its rows, not a summary");
        let labels =
            |pins: &[GraphPin]| pins.iter().map(|pin| pin.label.clone()).collect::<Vec<_>>();
        let view = xy.synapse.as_ref().unwrap();
        let rows: Vec<&str> = view.rows.iter().map(|row| row.row.label.as_str()).collect();
        assert_eq!(&rows[..3], ["Position X", "Position Y", "Fill colour"]);
        assert!(rows.contains(&"Width"));
        assert_eq!(
            xy.inputs[0].role,
            PinRole::Half,
            "the first input draws the left half"
        );
        assert_eq!(xy.inputs[1].row, Some(0));
        let after_rows = &labels(&xy.inputs)[1 + rows.len()..];
        assert_eq!(
            after_rows,
            [
                "Orange Circle",
                "drop an Engram here",
                "drop a Signal or value here"
            ]
        );
        assert_eq!(labels(&xy.outputs), ["", "XY Position"]);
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
        assert_eq!(labels(&stick_dot.inputs), ["XY Position"]);
        assert_eq!(labels(&stick_dot.outputs), ["Stick Dot"]);
        let vizlet = &snarl[snarl_id(&snarl, Source::Vizlet)];
        assert_eq!(
            labels(&vizlet.inputs),
            ["Stick Dot", "drop a NeuroNode here"]
        );
        // Three model wires and one layer wire.
        assert_eq!(snarl.wires().count(), 4);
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
        let mut chain = chain();
        let snarl = shown(&chain);
        let kind = |snarl: &Snarl<GraphNode>, source| snarl[snarl_id(snarl, source)].kind;

        assert_eq!(kind(&snarl, Source::Node(chain.axis)), Kind::Device);
        assert_eq!(kind(&snarl, Source::Node(chain.xy)), Kind::SensorySynapse);
        assert_eq!(kind(&snarl, Source::Node(chain.circle)), Kind::Engram);
        assert_eq!(kind(&snarl, Source::Node(chain.stick_dot)), Kind::NeuroNode);
        assert_eq!(kind(&snarl, Source::Vizlet), Kind::Vizlet);

        chain.vizlet.graph.remove_node(chain.axis).unwrap();
        let snarl = shown(&chain);
        assert_eq!(kind(&snarl, Source::Node(chain.xy)), Kind::MotorSynapse);
        assert_eq!(Kind::MotorSynapse.tag(), "MOTOR SYNAPSE");

        chain.vizlet.graph.remove_node(chain.circle).unwrap();
        let snarl = shown(&chain);
        assert_eq!(kind(&snarl, Source::Node(chain.xy)), Kind::Synapse);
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
                &[item(chain.circle), None, None][..]
            ),
            "the X row is named after its Signal; empty rows and sockets rename nothing"
        );
        assert_eq!(names(&xy.outputs), vec![None, item(chain.xy)]);
        assert_eq!(
            names(&node(Source::Node(chain.stick_dot)).inputs),
            vec![item(chain.xy)]
        );
        assert_eq!(
            names(&node(Source::Vizlet).inputs),
            vec![item(chain.stick_dot), None]
        );
    }

    #[test]
    fn an_unwired_input_is_its_own_name_and_an_output_is_the_outputs() {
        let mut chain = chain();
        let NodeKind::Synapse(item) = chain.vizlet.graph.node(chain.xy).unwrap().kind else {
            panic!("the second node is the Synapse");
        };
        let mut synapse = chain.library.synapse(item).unwrap().clone();
        let speed = synapse.add_output("Speed", ValueType::Number, "1");
        let loose = synapse.add_input("Gain", ValueType::Number);
        chain.library.insert_synapse(synapse);
        chain.vizlet.graph.remove_node(chain.axis).unwrap();
        let snarl = shown(&chain);
        let xy = &snarl[snarl_id(&snarl, Source::Node(chain.xy))];

        let gain = at(&xy.inputs, |pin| pin.label == "Gain");
        assert_eq!(
            xy.inputs[gain].row, None,
            "an input on no row is shown on its own"
        );
        assert_eq!(
            xy.inputs[gain].name_of,
            Some(NameOf::Input(chain.xy, loose))
        );
        assert_eq!(xy.outputs[1].name_of, Some(NameOf::Output(chain.xy, speed)));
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
            Some(Unwire::Row {
                node: chain.xy,
                row: 0
            })
        );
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
                at: 1
            }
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
    fn an_engram_dropped_on_the_socket_asks_for_a_notch_and_a_signal_on_a_row_plugs_it() {
        let chain = chain();
        let snarl = shown(&chain);
        let xy = snarl_id(&snarl, Source::Node(chain.xy));
        let pin = |input| InPinId { node: xy, input };
        let inputs = &snarl[xy].inputs;
        let socket = at(inputs, |pin| pin.role == PinRole::Socket(Socket::Object));
        let y_row = at(inputs, |pin| pin.row == Some(1));
        let axis = roll(chain.axis);
        let circle = Endpoint {
            node: chain.circle,
            port: Port::Fixed,
        };

        assert_eq!(
            drop_edit(&snarl, Piece::Output(circle), pin(socket)),
            DropEdit::AddPin {
                from: circle,
                node: chain.xy,
                socket: Socket::Object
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
        assert!(matches!(
            drop_edit(&snarl, Piece::Output(axis), pin(0)),
            DropEdit::Refuse(_)
        ));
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

        assert_eq!(snarl.nodes().count(), 4);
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
