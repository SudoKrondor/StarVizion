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

use std::collections::HashMap;

use eframe::egui::pos2;
use egui_snarl::{InPinId, NodeId as SnarlId, OutPinId, Snarl};
use starvizion_model::{
    Analysis, Endpoint, Engram, Graph, GraphError, GraphPosition, Library, NeuroNodeMode, Node,
    NodeId, NodeKind, PinId, PinType, Port, Shape, Signal, SignalKind, Slots, SynapseKind,
    ValueType, Vizlet,
};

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
    /// A Signal: the name goes to its device's `.svdevice` file (D45).
    Signal(Signal),
    /// The Synapse, Engram or NeuroNode of this node, in this Vizlet only (D44).
    Item(NodeId),
    /// An input of the Synapse at this node with nothing wired in.
    Input(NodeId, PinId),
    /// A value output of the Synapse at this node.
    Output(NodeId, PinId),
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

/// A Synapse's drop sockets: each adds a pin for the piece dropped on it (D43).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Socket {
    /// Adds a named input: a Signal or another Synapse's value.
    Value,
    /// Adds an Object pin: an Engram or another Synapse's drawing.
    Object,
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
    /// Take the layer at this place off the Vizlet.
    Layer(usize),
}

/// How a Signal is shown, with the user's names.
pub struct SignalLabels {
    /// The node's title: "Roll (Left Stick)".
    pub title: String,
    /// Its piece's name, as formulas read it: `Roll`.
    pub piece: String,
    /// The user's own name for it, which renaming its piece starts from: "Roll (L)", or the
    /// piece's name when it has none.
    pub name: String,
}

/// Brings `snarl` in line with the Vizlet's graph: removes nodes the graph no longer has, updates
/// the rest and their positions, adds new ones, and lays every wire again.
pub fn sync(
    snarl: &mut Snarl<GraphNode>,
    vizlet: &Vizlet,
    library: &Library,
    signal_labels: &dyn Fn(&Signal) -> SignalLabels,
) {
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
        let described = describe(node, graph, library, analysis.as_ref(), signal_labels);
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
        _ => None,
    }
}

/// What dropping `piece` on the input `to` means in the model: a slot takes it in place of what
/// it holds, a Synapse's socket adds a pin for it, the Vizlet node takes only layers.
pub fn drop_edit(snarl: &Snarl<GraphNode>, piece: Piece, to: InPinId) -> DropEdit {
    let in_node = &snarl[to.node];
    let in_role = in_node.inputs[to.input].role;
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
        _ => DropEdit::Refuse("only a NeuroNode's layer goes into the Vizlet node"),
    }
}

/// What taking the wire off `to` means in the model; `None` for a pin that is not the model's,
/// such as a socket.
pub fn unwire(snarl: &Snarl<GraphNode>, to: InPinId) -> Option<Unwire> {
    let node = &snarl[to.node];
    match (node.source, node.inputs[to.input].role) {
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
    let &id = shown.get(&Source::Node(node))?;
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
    }
}

fn describe(
    node: &Node,
    graph: &Graph,
    library: &Library,
    analysis: Option<&Analysis>,
    signal_labels: &dyn Fn(&Signal) -> SignalLabels,
) -> GraphNode {
    let title = graph.label(node.id, library);
    let source = Source::Node(node.id);
    let fixed = |label: &str, nib: Nib, name_of: NameOf| GraphPin {
        label: label.to_owned(),
        nib,
        role: PinRole::Port(Port::Fixed),
        socket: false,
        name_of: Some(name_of),
    };
    match &node.kind {
        NodeKind::Signal(signal) => {
            let value_type = match signal.kind {
                SignalKind::Axis => ValueType::Number,
                SignalKind::Button => ValueType::Boolean,
            };
            let labels = signal_labels(signal);
            GraphNode {
                source,
                title: labels.title,
                tint: Tint::Signal,
                kind: Kind::Signal,
                badge: None,
                summary: None,
                inputs: Vec::new(),
                outputs: vec![fixed(
                    &labels.piece,
                    Nib::Value(value_type),
                    NameOf::Signal(signal.clone()),
                )],
            }
        }
        NodeKind::Synapse(item) => {
            let (kind, tint) = match analysis.and_then(|analysis| analysis.synapse_kind(node.id)) {
                Some(SynapseKind::Sensory) => (Kind::SensorySynapse, Tint::SensorySynapse),
                Some(SynapseKind::Motor) => (Kind::MotorSynapse, Tint::MotorSynapse),
                Some(SynapseKind::Plain) | None => (Kind::Synapse, Tint::PlainSynapse),
            };
            let (inputs, outputs, summary) = match library.synapse(*item) {
                Some(synapse) => synapse_pins(synapse, node.id, graph, library),
                None => (Vec::new(), Vec::new(), None),
            };
            GraphNode {
                source,
                title,
                tint,
                kind,
                badge: None,
                summary,
                inputs,
                outputs,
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
            }],
            title,
        },
    }
}

/// A Synapse's pins: value inputs, Object pins, then its two sockets; value outputs, then its
/// drawing if it takes an Engram. And its summary, the slots it fills.
fn synapse_pins(
    synapse: &starvizion_model::Synapse,
    node: NodeId,
    graph: &Graph,
    library: &Library,
) -> (Vec<GraphPin>, Vec<GraphPin>, Option<String>) {
    let value_inputs = synapse.inputs().iter().map(|input| {
        let to = Endpoint {
            node,
            port: Port::Pin(input.id()),
        };
        let plugged = graph.wires().iter().find(|wire| wire.to == to);
        GraphPin {
            label: input.name.clone(),
            nib: Nib::Value(input.value_type),
            role: PinRole::Port(to.port),
            socket: false,
            name_of: match plugged {
                Some(wire) => name_of_output(graph, wire.from),
                None => Some(NameOf::Input(node, input.id())),
            },
        }
    });
    let objects = synapse.objects().iter().map(|&id| {
        let to = Endpoint {
            node,
            port: Port::Pin(id),
        };
        GraphPin {
            socket: false,
            ..drawing_slot(graph, library, to, "Engram or Synapse")
        }
    });
    let sockets = [
        (
            Socket::Value,
            "drop a Signal or value here",
            Nib::Value(ValueType::Number),
        ),
        (
            Socket::Object,
            "drop an Engram or Synapse here",
            Nib::Engram,
        ),
    ]
    .map(|(socket, label, nib)| GraphPin {
        label: label.to_owned(),
        nib,
        role: PinRole::Socket(socket),
        socket: true,
        name_of: None,
    });
    let inputs = value_inputs.chain(objects).chain(sockets).collect();
    let mut outputs: Vec<GraphPin> = synapse
        .outputs()
        .iter()
        .map(|output| GraphPin {
            label: output.name.clone(),
            nib: Nib::Value(output.value_type),
            role: PinRole::Port(Port::Pin(output.id())),
            socket: false,
            name_of: Some(NameOf::Output(node, output.id())),
        })
        .collect();
    if synapse.draws() {
        outputs.push(GraphPin {
            label: synapse.name.clone(),
            nib: Nib::Drawing,
            role: PinRole::Port(Port::Fixed),
            socket: false,
            name_of: Some(NameOf::Item(node)),
        });
    }
    (inputs, outputs, slots_summary(&synapse.slots))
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
        };
    };
    GraphPin {
        label: graph.label(wire.from.node, library),
        nib: nib_of(graph, wire.from, library),
        role,
        socket: false,
        name_of: name_of_output(graph, wire.from),
    }
}

/// What the name of the piece at `from` is the name of.
fn name_of_output(graph: &Graph, from: Endpoint) -> Option<NameOf> {
    match (&graph.node(from.node)?.kind, from.port) {
        (NodeKind::Signal(signal), _) => Some(NameOf::Signal(signal.clone())),
        (_, Port::Fixed) => Some(NameOf::Item(from.node)),
        (_, Port::Pin(pin)) => Some(NameOf::Output(from.node, pin)),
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

/// The filled slots, as `colour = …`, the shape settings by name after the rest.
fn slots_summary(slots: &Slots) -> Option<String> {
    let common = [
        ("x", &slots.x),
        ("y", &slots.y),
        ("rotation", &slots.rotation),
        ("colour", &slots.color),
        ("glow", &slots.glow),
        ("opacity", &slots.opacity),
        ("text", &slots.text),
    ]
    .into_iter()
    .filter_map(|(name, formula)| Some(format!("{name} = {}", formula.as_deref()?)));
    let settings = slots
        .settings
        .iter()
        .map(|slot| format!("{} = {}", slot.name, slot.formula));
    let filled: Vec<String> = common.chain(settings).collect();
    (!filled.is_empty()).then(|| filled.join("; "))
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
    use std::num::NonZeroU16;

    use starvizion_model::{
        CaptureBackground, DeviceIdentity, Look, NeuroNode, PinId, Preset, Rgba, Synapse,
        WindowPosition, WindowSettings, WindowSize,
    };

    use super::*;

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
        synapse.slots.set_setting("Width", "X * 20");
        let engram = Engram::new(
            "Orange Circle",
            Preset::named("Circle").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        let neuronode = NeuroNode::new("Stick Dot");
        let kinds = [
            NodeKind::Signal(Signal {
                device: DeviceIdentity::new(0x231d, 0x0200, None, "/dev/input/event5"),
                kind: SignalKind::Axis,
                number: NonZeroU16::new(1).unwrap(),
            }),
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
        graph.connect(fixed(axis), pin(xy, x), &library).unwrap();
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
        }
    }

    fn labels(_: &Signal) -> SignalLabels {
        SignalLabels {
            title: "Roll (Left)".to_owned(),
            piece: "Roll".to_owned(),
            name: "Roll".to_owned(),
        }
    }

    fn shown(chain: &Chain) -> Snarl<GraphNode> {
        let mut snarl = Snarl::new();
        sync(&mut snarl, &chain.vizlet, &chain.library, &labels);
        snarl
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
        assert_eq!(xy.summary.as_deref(), Some("x = X; Width = X * 20"));
        let labels =
            |pins: &[GraphPin]| pins.iter().map(|pin| pin.label.clone()).collect::<Vec<_>>();
        assert_eq!(
            labels(&xy.inputs),
            [
                "X",
                "Orange Circle",
                "drop a Signal or value here",
                "drop an Engram or Synapse here"
            ]
        );
        assert_eq!(labels(&xy.outputs), ["XY Position"]);
        let axis = &snarl[snarl_id(&snarl, Source::Node(chain.axis))];
        assert_eq!(
            (axis.title.as_str(), labels(&axis.outputs)),
            ("Roll (Left)", vec!["Roll".to_owned()])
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

        assert_eq!(kind(&snarl, Source::Node(chain.axis)), Kind::Signal);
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
        let signal = match &chain.vizlet.graph.node(chain.axis).unwrap().kind {
            NodeKind::Signal(signal) => signal.clone(),
            _ => panic!("the first node is the Signal"),
        };
        let item = |node| Some(NameOf::Item(node));

        assert_eq!(
            names(&node(Source::Node(chain.axis)).outputs),
            vec![Some(NameOf::Signal(signal.clone()))]
        );
        assert_eq!(
            names(&node(Source::Node(chain.xy)).inputs),
            vec![Some(NameOf::Signal(signal)), item(chain.circle), None, None],
            "X is named after its Signal; sockets rename nothing"
        );
        assert_eq!(
            names(&node(Source::Node(chain.xy)).outputs),
            vec![item(chain.xy)]
        );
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
        chain.library.insert_synapse(synapse);
        chain.vizlet.graph.remove_node(chain.axis).unwrap();
        let snarl = shown(&chain);
        let xy = &snarl[snarl_id(&snarl, Source::Node(chain.xy))];

        assert_eq!(xy.inputs[0].name_of, Some(NameOf::Input(chain.xy, chain.x)));
        assert_eq!(xy.outputs[0].name_of, Some(NameOf::Output(chain.xy, speed)));
    }

    #[test]
    fn a_shown_wire_turns_back_into_the_models_endpoints() {
        let chain = chain();
        let snarl = shown(&chain);
        let from = OutPinId {
            node: snarl_id(&snarl, Source::Node(chain.axis)),
            output: 0,
        };
        let to = InPinId {
            node: snarl_id(&snarl, Source::Node(chain.xy)),
            input: 0,
        };
        let axis = piece(&snarl, from).unwrap();

        assert_eq!(
            drop_edit(&snarl, axis, to),
            DropEdit::Plug {
                from: Endpoint {
                    node: chain.axis,
                    port: Port::Fixed
                },
                to: Endpoint {
                    node: chain.xy,
                    port: Port::Pin(chain.x)
                },
            }
        );
        assert_eq!(
            unwire(&snarl, to),
            Some(Unwire::Input(Endpoint {
                node: chain.xy,
                port: Port::Pin(chain.x)
            }))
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
        let xy_object = InPinId {
            node: snarl_id(&snarl, Source::Node(chain.xy)),
            input: 1,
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
    fn a_piece_dropped_on_a_synapses_socket_asks_for_a_new_pin() {
        let chain = chain();
        let snarl = shown(&chain);
        let xy = snarl_id(&snarl, Source::Node(chain.xy));
        let socket = |input| InPinId { node: xy, input };
        let axis = Piece::Output(Endpoint {
            node: chain.axis,
            port: Port::Fixed,
        });
        let circle = Piece::Output(Endpoint {
            node: chain.circle,
            port: Port::Fixed,
        });

        for (piece, input, socket_kind) in [(axis, 2, Socket::Value), (circle, 3, Socket::Object)] {
            let Piece::Output(from) = piece else {
                unreachable!()
            };
            assert_eq!(
                drop_edit(&snarl, piece, socket(input)),
                DropEdit::AddPin {
                    from,
                    node: chain.xy,
                    socket: socket_kind
                }
            );
            assert_eq!(unwire(&snarl, socket(input)), None);
        }
    }

    #[test]
    fn slots_take_the_nib_of_what_is_plugged_in_and_empty_receivers_are_sockets() {
        let mut chain = chain();
        let snarl = shown(&chain);
        let node = |snarl: &Snarl<GraphNode>, id| snarl[snarl_id(snarl, Source::Node(id))].clone();
        let xy = node(&snarl, chain.xy);
        assert_eq!(xy.inputs[0].nib, Nib::Value(ValueType::Number));
        assert_eq!(xy.inputs[1].nib, Nib::Engram);
        assert_eq!(xy.outputs[0].nib, Nib::Drawing);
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
        sync(&mut snarl, &chain.vizlet, &chain.library, &labels);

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
        sync(&mut snarl, &chain.vizlet, &chain.library, &labels);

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
