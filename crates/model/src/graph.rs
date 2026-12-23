//! A Vizlet's graph: its nodes and their positions, every wire (the Draw wires included), the
//! layer order and the groups (`docs/ui-layout.md`, Document Tabs and the Graph, Graph Groups;
//! D26, D27, D29).
//!
//! Wires are checked as they are added: an output into an input of the same type, one wire per
//! input, no loops. A Synapse, Engram or NeuroNode is in a graph at most once; to use one twice,
//! duplicate it.
//!
//! The Vizlet node is implied, never stored as a node: its layer pins are [`Graph::layers`], and
//! its two outputs, the window's width and height, are wire ends at [`NodeId::VIZLET`] (D50). No
//! wire goes into it, so reading its size never closes a loop.

use std::collections::HashSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{
    DeviceIdentity, EngramId, Library, NeuroNodeId, PinId, Signal, SignalKind, SourceSignal,
    SynapseId, SynapsePin, ValueType,
};

/// The graph of one Vizlet. The Vizlet node itself is implied: its layer pins are [`Graph::layers`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Graph {
    nodes: Vec<Node>,
    wires: Vec<Wire>,
    /// NeuroNode nodes, first = top (frontmost) layer.
    layers: Vec<NodeId>,
    groups: Vec<Group>,
    pub vizlet_node_position: GraphPosition,
    next_node: u32,
}

/// A node's id within its graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeId(u32);

impl NodeId {
    /// The Vizlet node itself, which is not stored as a node: a wire from it starts at its
    /// [`Port::VizletWidth`] or [`Port::VizletHeight`], and no wire goes into it (D50).
    pub const VIZLET: NodeId = NodeId(u32::MAX);
}

/// Where a node sits on the graph, so it reopens as it was left.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct GraphPosition {
    pub x: f32,
    pub y: f32,
}

/// The size a Synapse node was dragged to by its edges, inside its frame. It is never shown
/// smaller than its title and row icons need.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct GraphSize {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub kind: NodeKind,
    pub position: GraphPosition,
    /// `None` until the node is resized, and always for a node other than a Synapse: it fits what
    /// it shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<GraphSize>,
    /// Which of a Synapse's Engram property rows show; the usual view, and left out of the file,
    /// for every other node.
    #[serde(default, skip_serializing_if = "RowsView::is_usual")]
    pub rows_view: RowsView,
}

/// Which Engram property rows a Synapse node shows (Alan, 2026-12-18).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RowsView {
    /// The main rows (Position X and Y, Fill colour) and every row in use.
    #[default]
    Usual,
    /// Every row: "More".
    All,
    /// Only the rows in use, with a Signal, a value or a typed formula on them: "Filled only".
    Filled,
}

impl RowsView {
    pub fn is_usual(&self) -> bool {
        *self == RowsView::Usual
    }
}

/// What a node is. Synapses, Engrams and NeuroNodes are referred to by id; a Signal, from a
/// device or a data source, is stored in the graph itself.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    Signal(Signal),
    /// A field of a built-in data source, such as YouTube chat (D53).
    Source(SourceSignal),
    Synapse(SynapseId),
    Engram(EngramId),
    NeuroNode(NeuroNodeId),
}

/// A pin on a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Port {
    /// The node's one fixed pin: a Signal's value, an Engram's visual object, a Synapse's Draw
    /// output or a NeuroNode's Draw input.
    Fixed,
    /// One of a Synapse's own pins.
    Pin(PinId),
    /// The Vizlet's window width in pixels, an output of the Vizlet node ([`NodeId::VIZLET`]).
    VizletWidth,
    /// The Vizlet's window height in pixels, an output of the Vizlet node.
    VizletHeight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Endpoint {
    pub node: NodeId,
    pub port: Port,
}

/// A wire from an output pin to an input pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wire {
    pub from: Endpoint,
    pub to: Endpoint,
}

/// A named box around nodes (D27). A node is in at most one group, and groups do not nest (D29).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub name: String,
    pub members: Vec<NodeId>,
    pub collapsed: bool,
    /// Where the group's single node sits while it is collapsed.
    pub collapsed_position: GraphPosition,
}

/// A reference a stored graph held to a node it does not have, dropped when the graph was loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DanglingReference {
    Wire(Wire),
    Layer(NodeId),
    GroupMember { group: String, node: NodeId },
}

/// What a wire carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinType {
    Value(ValueType),
    /// An Engram, changed or not.
    Object,
}

impl Graph {
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    pub fn wires(&self) -> &[Wire] {
        &self.wires
    }

    pub fn layers(&self) -> &[NodeId] {
        &self.layers
    }

    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    /// Adds a node at `position`.
    ///
    /// # Errors
    ///
    /// [`GraphError::AlreadyInGraph`] if the Synapse, Engram or NeuroNode is already in this graph.
    pub fn add_node(
        &mut self,
        kind: NodeKind,
        position: GraphPosition,
        library: &Library,
    ) -> Result<NodeId, GraphError> {
        let is_item = !matches!(kind, NodeKind::Signal(_) | NodeKind::Source(_));
        if let Some(existing) = self.nodes.iter().find(|node| is_item && node.kind == kind) {
            return Err(GraphError::AlreadyInGraph {
                node: self.label(existing.id, library),
            });
        }
        let id = NodeId(self.next_node);
        self.next_node += 1;
        self.nodes.push(Node {
            id,
            kind,
            position,
            size: None,
            rows_view: RowsView::Usual,
        });
        Ok(id)
    }

    /// Wires an output into an input.
    ///
    /// # Errors
    ///
    /// Refused, with the nodes named, if either end is not a pin of that kind, the types differ,
    /// the input already has a wire, or the wire would close a loop.
    pub fn connect(
        &mut self,
        from: Endpoint,
        to: Endpoint,
        library: &Library,
    ) -> Result<(), GraphError> {
        let output = self.output_type(from, library)?;
        let input = self.input_type(to, library)?;
        if output != input {
            return Err(GraphError::TypeMismatch {
                from: self.label(from.node, library),
                to: self.label(to.node, library),
                output,
                input,
            });
        }
        if self.wires.iter().any(|wire| wire.to == to) {
            return Err(GraphError::InputTaken {
                node: self.label(to.node, library),
            });
        }
        if let Some(path) = self.path(to.node, from.node) {
            return Err(GraphError::Loop {
                nodes: path.into_iter().map(|id| self.label(id, library)).collect(),
            });
        }
        self.wires.push(Wire { from, to });
        Ok(())
    }

    /// Plugs an output into an input, replacing whatever was plugged in there (D43). Returns the
    /// wire it replaced.
    ///
    /// # Errors
    ///
    /// As [`Graph::connect`], but never because the input is taken. A refused plug leaves the old
    /// wire where it was.
    pub fn plug(
        &mut self,
        from: Endpoint,
        to: Endpoint,
        library: &Library,
    ) -> Result<Option<Wire>, GraphError> {
        let Some(index) = self.wires.iter().position(|wire| wire.to == to) else {
            return self.connect(from, to, library).map(|()| None);
        };
        let old = self.wires.remove(index);
        if let Err(error) = self.connect(from, to, library) {
            self.wires.insert(index, old);
            return Err(error);
        }
        Ok(Some(old))
    }

    /// Takes the wire off an input, returning it; `None` if the input had none.
    pub fn disconnect(&mut self, to: Endpoint) -> Option<Wire> {
        let index = self.wires.iter().position(|wire| wire.to == to)?;
        Some(self.wires.remove(index))
    }

    /// Takes off every wire into or out of one pin of a Synapse: one it no longer has, or whose
    /// type changed. Returns whether any wire went. A graph without that Synapse is left as it is.
    pub fn remove_pin_wires(&mut self, synapse: SynapseId, port: Port) -> bool {
        let Some(node) = self
            .nodes
            .iter()
            .find(|node| node.kind == NodeKind::Synapse(synapse))
            .map(|node| node.id)
        else {
            return false;
        };
        let pin = Endpoint { node, port };
        let before = self.wires.len();
        self.wires.retain(|wire| wire.from != pin && wire.to != pin);
        before != self.wires.len()
    }

    /// Takes a node out of this graph with its wires, its layer and its group membership. A
    /// Synapse, Engram or NeuroNode stays in the library, to be used again.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownNode`] if the graph has no such node.
    pub fn remove_node(&mut self, id: NodeId) -> Result<(), GraphError> {
        let index = self
            .nodes
            .iter()
            .position(|node| node.id == id)
            .ok_or(GraphError::UnknownNode(id))?;
        self.nodes.remove(index);
        self.wires
            .retain(|wire| wire.from.node != id && wire.to.node != id);
        self.layers.retain(|&layer| layer != id);
        for group in &mut self.groups {
            group.members.retain(|&member| member != id);
        }
        Ok(())
    }

    /// Moves a node on the graph.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownNode`] if the graph has no such node.
    pub fn move_node(&mut self, id: NodeId, position: GraphPosition) -> Result<(), GraphError> {
        let node = self
            .nodes
            .iter_mut()
            .find(|node| node.id == id)
            .ok_or(GraphError::UnknownNode(id))?;
        node.position = position;
        Ok(())
    }

    /// Sets the size a Synapse node was dragged to, or `None` for its usual size.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownNode`] if the graph has no such node.
    pub fn resize_node(&mut self, id: NodeId, size: Option<GraphSize>) -> Result<(), GraphError> {
        let node = self
            .nodes
            .iter_mut()
            .find(|node| node.id == id)
            .ok_or(GraphError::UnknownNode(id))?;
        node.size = size;
        Ok(())
    }

    /// Sets which Engram property rows a Synapse node shows.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownNode`] if the graph has no such node.
    pub fn set_rows_view(&mut self, id: NodeId, view: RowsView) -> Result<(), GraphError> {
        let node = self
            .nodes
            .iter_mut()
            .find(|node| node.id == id)
            .ok_or(GraphError::UnknownNode(id))?;
        node.rows_view = view;
        Ok(())
    }

    /// Sets the layer order, first = top.
    ///
    /// # Errors
    ///
    /// If a node is not a NeuroNode in this graph, or appears twice.
    pub fn set_layers(&mut self, layers: Vec<NodeId>, library: &Library) -> Result<(), GraphError> {
        for (index, &id) in layers.iter().enumerate() {
            let node = self.node(id).ok_or(GraphError::UnknownNode(id))?;
            if !matches!(node.kind, NodeKind::NeuroNode(_)) {
                return Err(GraphError::NotANeuroNode {
                    node: self.label(id, library),
                });
            }
            if layers[..index].contains(&id) {
                return Err(GraphError::RepeatedLayer {
                    node: self.label(id, library),
                });
            }
        }
        self.layers = layers;
        Ok(())
    }

    /// Boxes `members` into a new, expanded group.
    ///
    /// # Errors
    ///
    /// If a member is not in this graph or is already in a group.
    pub fn add_group(
        &mut self,
        name: &str,
        members: Vec<NodeId>,
        collapsed_position: GraphPosition,
        library: &Library,
    ) -> Result<(), GraphError> {
        for &id in &members {
            if self.node(id).is_none() {
                return Err(GraphError::UnknownNode(id));
            }
            if let Some(group) = self.groups.iter().find(|g| g.members.contains(&id)) {
                return Err(GraphError::AlreadyGrouped {
                    node: self.label(id, library),
                    group: group.name.clone(),
                });
            }
        }
        self.groups.push(Group {
            name: name.to_owned(),
            members,
            collapsed: false,
            collapsed_position,
        });
        Ok(())
    }

    /// Sets how long the `showing` data source field at `node` stays true after its event.
    /// Returns whether anything changed: `false` for another kind of node, or the same seconds.
    pub fn set_showing_seconds(&mut self, node: NodeId, seconds: std::num::NonZeroU16) -> bool {
        let Some(signal) = self.source_mut(node) else {
            return false;
        };
        if !signal.is_showing() || signal.showing_seconds == Some(seconds) {
            return false;
        }
        signal.showing_seconds = Some(seconds);
        true
    }

    /// Sets how many chat lines the `history` data source field at `node` holds (D56). Returns
    /// whether anything changed: `false` for another kind of node, or the same count.
    pub fn set_history_lines(&mut self, node: NodeId, lines: std::num::NonZeroU8) -> bool {
        let Some(signal) = self.source_mut(node) else {
            return false;
        };
        if !signal.is_history() || signal.history_lines == Some(lines) {
            return false;
        }
        signal.history_lines = Some(lines);
        true
    }

    fn source_mut(&mut self, node: NodeId) -> Option<&mut SourceSignal> {
        let found = self.nodes.iter_mut().find(|found| found.id == node)?;
        match &mut found.kind {
            NodeKind::Source(signal) => Some(signal),
            _ => None,
        }
    }

    /// This graph with the serials of `devices` saved in the Signals stored without one
    /// ([`DeviceIdentity::lacks_serial_of`]); `None` if there is nothing to save.
    pub fn with_serials<'a>(
        &self,
        devices: impl Iterator<Item = &'a DeviceIdentity> + Clone,
    ) -> Option<Graph> {
        let found = |kind: &NodeKind| match kind {
            NodeKind::Signal(signal) => devices
                .clone()
                .find(|device| signal.device.lacks_serial_of(device)),
            _ => None,
        };
        // WHY: asked every frame, so the graph is copied only when something changes.
        if !self.nodes.iter().any(|node| found(&node.kind).is_some()) {
            return None;
        }
        let mut graph = self.clone();
        for node in &mut graph.nodes {
            let device = found(&node.kind);
            if let (NodeKind::Signal(signal), Some(device)) = (&mut node.kind, device) {
                signal.device = device.clone();
            }
        }
        Some(graph)
    }

    /// What each node is, for the library to point it at a copy.
    pub(crate) fn kinds_mut(&mut self) -> impl Iterator<Item = &mut NodeKind> {
        self.nodes.iter_mut().map(|node| &mut node.kind)
    }

    /// How a node is named in a message: a Synapse, Engram or NeuroNode by its name, a Signal as
    /// "Axis 3 (231d:0200)".
    pub fn label(&self, id: NodeId, library: &Library) -> String {
        if id == NodeId::VIZLET {
            return "the Vizlet".to_owned();
        }
        let Some(node) = self.node(id) else {
            return format!("unknown node {}", id.0);
        };
        match &node.kind {
            NodeKind::Signal(signal) => {
                let kind = match signal.kind {
                    SignalKind::Axis => "Axis",
                    SignalKind::Button => "Button",
                };
                let device = &signal.device;
                format!(
                    "{kind} {} ({:04x}:{:04x})",
                    signal.number,
                    device.vendor_id(),
                    device.product_id()
                )
            }
            NodeKind::Source(signal) => signal.label(),
            NodeKind::Synapse(item) => library
                .synapse(*item)
                .map_or_else(|| format!("missing Synapse {item}"), |s| s.name.clone()),
            NodeKind::Engram(item) => library
                .engram(*item)
                .map_or_else(|| format!("missing Engram {item}"), |e| e.name.clone()),
            NodeKind::NeuroNode(item) => library
                .neuronode(*item)
                .map_or_else(|| format!("missing NeuroNode {item}"), |n| n.name.clone()),
        }
    }

    /// Makes a graph read from a file safe to use: drops every wire, layer and group member that
    /// names a node the graph does not have (one skipped as malformed, or edited out by hand), and
    /// moves the next node id past every stored one so a new node never takes an id in use.
    pub(crate) fn repair(&mut self) -> Vec<DanglingReference> {
        let known: HashSet<NodeId> = self.nodes.iter().map(|node| node.id).collect();
        let mut dropped = Vec::new();
        self.wires.retain(|wire| {
            let from_vizlet = wire.from.node == NodeId::VIZLET;
            let keep =
                (known.contains(&wire.from.node) || from_vizlet) && known.contains(&wire.to.node);
            if !keep {
                dropped.push(DanglingReference::Wire(*wire));
            }
            keep
        });
        self.layers.retain(|id| {
            let keep = known.contains(id);
            if !keep {
                dropped.push(DanglingReference::Layer(*id));
            }
            keep
        });
        for group in &mut self.groups {
            let name = &group.name;
            group.members.retain(|id| {
                let keep = known.contains(id);
                if !keep {
                    dropped.push(DanglingReference::GroupMember {
                        group: name.clone(),
                        node: *id,
                    });
                }
                keep
            });
        }
        if let Some(highest) = known.iter().map(|id| id.0).max() {
            self.next_node = self.next_node.max(highest.saturating_add(1));
        }
        dropped
    }

    /// The type an output pin sends.
    ///
    /// # Errors
    ///
    /// If `end` is not an output of a node of this graph.
    pub fn output_type(&self, end: Endpoint, library: &Library) -> Result<PinType, GraphError> {
        if end.node == NodeId::VIZLET {
            return match end.port {
                Port::VizletWidth | Port::VizletHeight => Ok(PinType::Value(ValueType::Number)),
                Port::Fixed | Port::Pin(_) => Err(GraphError::NoSuchOutput {
                    node: self.label(end.node, library),
                }),
            };
        }
        let node = self
            .node(end.node)
            .ok_or(GraphError::UnknownNode(end.node))?;
        let found = match (&node.kind, end.port) {
            (NodeKind::Signal(signal), Port::Fixed) => Some(PinType::Value(match signal.kind {
                SignalKind::Axis => ValueType::Number,
                SignalKind::Button => ValueType::Boolean,
            })),
            (NodeKind::Source(signal), Port::Fixed) => signal.value_type().map(PinType::Value),
            (NodeKind::Engram(_), Port::Fixed) => Some(PinType::Object),
            (NodeKind::Synapse(item), port) => {
                let synapse = library
                    .synapse(*item)
                    .ok_or(GraphError::MissingItem(self.label(end.node, library)))?;
                match port {
                    Port::Fixed => synapse.draws().then_some(PinType::Object),
                    Port::Pin(pin) => match synapse.pin(pin) {
                        Some(SynapsePin::Output(value_type)) => Some(PinType::Value(value_type)),
                        _ => None,
                    },
                    Port::VizletWidth | Port::VizletHeight => None,
                }
            }
            _ => None,
        };
        found.ok_or_else(|| GraphError::NoSuchOutput {
            node: self.label(end.node, library),
        })
    }

    /// The type an input pin takes. The Vizlet node has none: its size is only read.
    fn input_type(&self, end: Endpoint, library: &Library) -> Result<PinType, GraphError> {
        if end.node == NodeId::VIZLET {
            return Err(GraphError::NoSuchInput {
                node: self.label(end.node, library),
            });
        }
        let node = self
            .node(end.node)
            .ok_or(GraphError::UnknownNode(end.node))?;
        let found = match (&node.kind, end.port) {
            (NodeKind::NeuroNode(_), Port::Fixed) => Some(PinType::Object),
            (NodeKind::Synapse(item), Port::Pin(pin)) => {
                let synapse = library
                    .synapse(*item)
                    .ok_or(GraphError::MissingItem(self.label(end.node, library)))?;
                match synapse.pin(pin) {
                    Some(SynapsePin::Input(value_type)) => Some(PinType::Value(value_type)),
                    Some(SynapsePin::Object) => Some(PinType::Object),
                    _ => None,
                }
            }
            _ => None,
        };
        found.ok_or_else(|| GraphError::NoSuchInput {
            node: self.label(end.node, library),
        })
    }

    /// The nodes along the wires from `start` to `goal`, both included, if there is a way.
    fn path(&self, start: NodeId, goal: NodeId) -> Option<Vec<NodeId>> {
        let mut stack = vec![vec![start]];
        let mut seen = vec![start];
        while let Some(path) = stack.pop() {
            let last = *path.last().expect("a path holds at least its start");
            if last == goal {
                return Some(path);
            }
            for wire in self.wires.iter().filter(|wire| wire.from.node == last) {
                if seen.contains(&wire.to.node) {
                    continue;
                }
                seen.push(wire.to.node);
                let mut longer = path.clone();
                longer.push(wire.to.node);
                stack.push(longer);
            }
        }
        None
    }
}

/// Why a change to a graph was refused, or why a stored graph cannot be used. Nodes are named as
/// [`Graph::label`] names them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphError {
    /// A Synapse, Engram or NeuroNode used twice in one graph.
    AlreadyInGraph {
        node: String,
    },
    /// A node id this graph does not have.
    UnknownNode(NodeId),
    /// A node whose Synapse is not in the library.
    MissingItem(String),
    NoSuchOutput {
        node: String,
    },
    NoSuchInput {
        node: String,
    },
    TypeMismatch {
        from: String,
        to: String,
        output: PinType,
        input: PinType,
    },
    /// The input already has a wire.
    InputTaken {
        node: String,
    },
    /// A loop: for a refused wire, the nodes it would close the loop through; for a stored graph,
    /// the nodes that cannot be ordered (the loop and whatever it feeds).
    Loop {
        nodes: Vec<String>,
    },
    NotANeuroNode {
        node: String,
    },
    RepeatedLayer {
        node: String,
    },
    AlreadyGrouped {
        node: String,
        group: String,
    },
}

impl fmt::Display for GraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyInGraph { node } => {
                write!(
                    f,
                    "{node} is already in this Vizlet; duplicate it to use it twice"
                )
            }
            Self::UnknownNode(id) => write!(f, "this Vizlet has no node {}", id.0),
            Self::MissingItem(node) => write!(f, "{node} is not in the library"),
            Self::NoSuchOutput { node } => write!(f, "{node} has no such output"),
            Self::NoSuchInput { node } => write!(f, "{node} has no such input"),
            Self::TypeMismatch {
                from,
                to,
                output,
                input,
            } => write!(f, "{from} gives {output}, but {to} takes {input}"),
            Self::InputTaken { node } => write!(f, "this input of {node} already has a wire"),
            Self::Loop { nodes } => write!(f, "a loop through {}", nodes.join(" → ")),
            Self::NotANeuroNode { node } => write!(f, "{node} is not a NeuroNode, so not a layer"),
            Self::RepeatedLayer { node } => write!(f, "{node} is listed as a layer twice"),
            Self::AlreadyGrouped { node, group } => {
                write!(f, "{node} is already in the group \"{group}\"")
            }
        }
    }
}

impl std::error::Error for GraphError {}

impl fmt::Display for DanglingReference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wire(wire) => write!(
                f,
                "a wire from node {} to node {}",
                wire.from.node.0, wire.to.node.0
            ),
            Self::Layer(node) => write!(f, "layer node {}", node.0),
            Self::GroupMember { group, node } => {
                write!(f, "node {} in the group \"{group}\"", node.0)
            }
        }
    }
}

impl fmt::Display for PinType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            PinType::Value(ValueType::Number) => "a number",
            PinType::Value(ValueType::Boolean) => "on/off",
            PinType::Value(ValueType::Color) => "a colour",
            PinType::Value(ValueType::Text) => "text",
            PinType::Object => "an Engram",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: u32) -> Node {
        Node {
            id: NodeId(id),
            kind: NodeKind::NeuroNode(NeuroNodeId::generate()),
            position: GraphPosition::default(),
            size: None,
            rows_view: RowsView::Usual,
        }
    }

    fn fixed(id: u32) -> Endpoint {
        Endpoint {
            node: NodeId(id),
            port: Port::Fixed,
        }
    }

    #[test]
    fn repair_drops_what_names_a_missing_node_and_keeps_the_rest() {
        let kept_wire = Wire {
            from: fixed(0),
            to: fixed(1),
        };
        let dangling_wire = Wire {
            from: fixed(0),
            to: fixed(7),
        };
        let mut graph = Graph {
            nodes: vec![node(0), node(1)],
            wires: vec![kept_wire, dangling_wire],
            layers: vec![NodeId(1), NodeId(7)],
            groups: vec![Group {
                name: "Halo".to_owned(),
                members: vec![NodeId(0), NodeId(7)],
                collapsed: false,
                collapsed_position: GraphPosition::default(),
            }],
            vizlet_node_position: GraphPosition::default(),
            next_node: 2,
        };

        let dropped = graph.repair();

        assert_eq!(
            dropped,
            [
                DanglingReference::Wire(dangling_wire),
                DanglingReference::Layer(NodeId(7)),
                DanglingReference::GroupMember {
                    group: "Halo".to_owned(),
                    node: NodeId(7)
                },
            ]
        );
        assert_eq!(graph.wires, [kept_wire]);
        assert_eq!(graph.layers, [NodeId(1)]);
        assert_eq!(graph.groups[0].members, [NodeId(0)]);
    }

    #[test]
    fn repair_moves_the_next_node_id_past_every_stored_one() {
        let mut graph = Graph {
            nodes: vec![node(0), node(5)],
            next_node: 1,
            ..Graph::default()
        };
        graph.repair();
        let library = Library::default();
        let new = graph
            .add_node(
                NodeKind::NeuroNode(NeuroNodeId::generate()),
                GraphPosition::default(),
                &library,
            )
            .unwrap();
        assert_eq!(new, NodeId(6));
    }
}
