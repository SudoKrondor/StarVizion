//! A Vizlet's graph: its nodes and their positions, every wire (the Draw wires included), the
//! layer order and the Cortexes (`docs/ui-layout.md`, Document Tabs and the Graph, Cortexes;
//! D26, D29, D75).
//!
//! Wires are checked as they are added: an output into an input of the same type, one wire per
//! input, no loops. Only a NeuroNode's Draw input takes any number of wires: they are its list of
//! drawings, in the order of [`Graph::wires`], the first in front (D74). A Synapse, Engram, Kinesis, Glia or NeuroNode is in a graph at most once; to use one twice,
//! duplicate it.
//!
//! The Vizlet node is implied, never stored as a node: its layer pins are [`Graph::layers`], and
//! formulas read its size by name, without a wire (D66).

use std::collections::BTreeSet;
use std::fmt;
use std::num::NonZeroU16;

use serde::{Deserialize, Serialize};

use crate::plugin_node::TriggerId;
use crate::{
    DeviceIdentity, DeviceNode, EngramId, GLIA_GROUPS, GliaId, KinesisId, Library, NeuroNodeId,
    OldSignalId, PinId, PluginNode, Replacement, Signal, SignalKind, SynapseId, SynapsePin,
    ValueType, replacement,
};

/// The graph of one Vizlet. The Vizlet node itself is implied: its layer pins are [`Graph::layers`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Graph {
    pub(crate) nodes: Vec<Node>,
    /// The order of those into one NeuroNode is the order of its drawings, first = in front.
    pub(crate) wires: Vec<Wire>,
    /// NeuroNode nodes, first = top (frontmost) layer.
    pub(crate) layers: Vec<NodeId>,
    pub(crate) cortexes: Vec<Cortex>,
    /// The devices others took the place of, once for all the nodes they were on (D65).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) replacements: Vec<Replacement>,
    pub vizlet_node_position: GraphPosition,
    #[serde(default, skip_serializing_if = "GraphSize::is_usual")]
    pub vizlet_node_size: GraphSize,
    pub(crate) next_node: u32,
}

/// A node's id within its graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeId(pub(crate) u32);

/// Where a node sits on the graph, so it reopens as it was left.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct GraphPosition {
    pub x: f32,
    pub y: f32,
}

/// The size a node was dragged to by its edges, inside its frame (D82). It is never shown smaller
/// than what it holds needs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct GraphSize {
    /// `None` until it is dragged wider or narrower: the usual width of its kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
    /// `None` while the node is as tall as what it shows, so it shrinks when a section folds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f32>,
}

impl GraphSize {
    fn is_usual(&self) -> bool {
        *self == GraphSize::default()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub kind: NodeKind,
    pub position: GraphPosition,
    #[serde(default, skip_serializing_if = "GraphSize::is_usual")]
    pub size: GraphSize,
    /// Which of the rows in a Synapse's Synapse properties box show; all, and left out of the
    /// file, for every other node.
    #[serde(default, skip_serializing_if = "RowsView::is_all")]
    pub rows_view: RowsView,
    /// Its folded sections. Left out of the file when all are open.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub folded: BTreeSet<Section>,
}

/// A section of a node that folds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Section {
    /// An Engram's WHAT IT DRAWS.
    Draws,
    /// An Engram's LOOK.
    Look,
    /// An Engram's STARCALC, folded at the start.
    StarCalc,
    /// A Kinesis's TRANSFORM.
    Transform,
    /// A Kinesis's PIVOT.
    Pivot,
    /// A Kinesis's TRANSITIONS: how a drawing arrives.
    Transitions,
    /// A Kinesis's ANIMATIONS: what it keeps doing.
    Animations,
    /// A Glia's OPACITY AND BLENDING.
    Blending,
    /// A Glia's OUTER GLOW.
    OuterGlow,
    /// A Glia's INNER GLOW.
    InnerGlow,
    /// A Glia's DROP SHADOW.
    Shadow,
    /// A Glia's BLUR.
    Blur,
    /// A Glia's GRADIENT, and a Synapse's group of its rows, both folded at the start.
    Gradient,
    /// A Glia's EDGE FADE.
    EdgeFade,
    /// A Glia's COLOUR TINT.
    Tint,
    /// A Glia's PULSE AND FLICKER.
    Pulse,
    /// A device's AXES.
    Axes,
    /// A device's BUTTONS.
    Buttons,
    /// A device's DEVICE INFO, folded at the start.
    DeviceInfo,
    /// The MATCH SIGNALS of a device that took another's place (D65).
    MatchSignals,
    /// A Synapse's WHEN PRESSED: its button, and what that does (D99).
    WhenPressed,
    /// A Synapse's COPIES: the Multiplier box and its buttons (D102).
    Copies,
    /// The whole node, down to its title bar (D85).
    Node,
}

/// Which Synapse property rows a Synapse node shows (Alan, 2026-12-18).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RowsView {
    /// Every row.
    #[default]
    All,
    /// Only the rows in use, with a Signal, a value or a formula on them: "Filled only".
    Filled,
}

impl RowsView {
    pub fn is_all(&self) -> bool {
        *self == RowsView::All
    }
}

/// What a node is. Synapses, Engrams, Kineses, Glias and NeuroNodes are referred to by id; a device and a
/// plugin are stored in the graph itself.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    /// A controller, its Signals the pull-offs on it (D64). It can be in a graph more than once.
    Device(DeviceNode),
    /// A plugin, such as YouTube, its items the rows on it (D71). It can be in a graph more than once.
    Plugin(PluginNode),
    Synapse(SynapseId),
    Engram(EngramId),
    Kinesis(KinesisId),
    Glia(GliaId),
    NeuroNode(NeuroNodeId),
}

/// A pin on a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Port {
    /// The node's one fixed pin: a plugin, an Engram's visual object, a Kinesis, a Glia, a
    /// Synapse's Draw output or a NeuroNode's Draw input.
    Fixed,
    /// Where a Synapse takes its one Kinesis, an input. It is no [`PinId`]: every Synapse has it.
    Kinesis,
    /// Where a Synapse takes its one Glia, an input, as [`Port::Kinesis`].
    Glia,
    /// Where a Synapse takes its plugins, an input. It takes several, but not two of one plugin
    /// (D83).
    Plugin,
    /// One of a Synapse's own pins.
    Pin(PinId),
    /// One Signal of a device, an output.
    Signal(SignalKind, NonZeroU16),
    /// A Signal of a device another one took the place of, an output (D65).
    Old(OldSignalId),
    /// A trigger of a plugin, an output that is on or off as a button's (D104).
    Trigger(TriggerId),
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

/// A Cortex's id within its graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CortexId(pub(crate) u32);

/// Nodes of a graph under one name, which draws nothing itself (D75). A node is in at most one Cortex, Cortexes
/// do not nest, and no NeuroNode is in one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cortex {
    pub(crate) id: CortexId,
    pub name: String,
    pub(crate) members: Vec<NodeId>,
    /// Its nodes show on the graph, in its frame.
    pub open: bool,
    /// Where its box sits while it is closed.
    pub closed_position: GraphPosition,
    /// The size of its box.
    #[serde(default, skip_serializing_if = "GraphSize::is_usual")]
    pub size: GraphSize,
}

impl Cortex {
    pub fn id(&self) -> CortexId {
        self.id
    }

    pub fn members(&self) -> &[NodeId] {
        &self.members
    }
}

/// What a wire carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinType {
    Value(ValueType),
    /// An Engram, changed or not.
    Object,
    /// What places, turns and resizes the drawings of a Synapse (D69).
    Kinesis,
    /// What gives the drawings of a Synapse their effects (D70).
    Glia,
    /// A plugin's items, for a Synapse's formulas (D83).
    Plugin,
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

    pub fn cortexes(&self) -> &[Cortex] {
        &self.cortexes
    }

    pub fn cortex(&self, id: CortexId) -> Option<&Cortex> {
        self.cortexes.iter().find(|cortex| cortex.id == id)
    }

    /// The Cortex the node `node` is in.
    pub fn cortex_of(&self, node: NodeId) -> Option<&Cortex> {
        let mut cortexes = self.cortexes.iter();
        cortexes.find(|cortex| cortex.members.contains(&node))
    }

    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    /// Adds a node at `position`.
    ///
    /// # Errors
    ///
    /// [`GraphError::AlreadyInGraph`] if the Synapse, Engram, Kinesis, Glia or NeuroNode is already in
    /// this graph.
    pub fn add_node(
        &mut self,
        kind: NodeKind,
        position: GraphPosition,
        library: &Library,
    ) -> Result<NodeId, GraphError> {
        let is_item = !matches!(kind, NodeKind::Device(_) | NodeKind::Plugin(_));
        if let Some(existing) = self.nodes.iter().find(|node| is_item && node.kind == kind) {
            return Err(GraphError::AlreadyInGraph {
                node: self.label(existing.id, library),
            });
        }
        let id = NodeId(self.next_node);
        self.next_node += 1;
        let folded = match kind {
            NodeKind::Device(_) => BTreeSet::from([Section::DeviceInfo]),
            NodeKind::Engram(_) => BTreeSet::from([Section::StarCalc]),
            NodeKind::Synapse(_) => BTreeSet::from([Section::Gradient]),
            NodeKind::Glia(_) => GLIA_GROUPS.into_iter().map(|(group, _)| group).collect(),
            _ => BTreeSet::new(),
        };
        self.nodes.push(Node {
            id,
            kind,
            position,
            size: GraphSize::default(),
            rows_view: RowsView::All,
            folded,
        });
        Ok(id)
    }

    /// The drawings on the NeuroNode at `node`, first = in front.
    pub fn drawings(&self, node: NodeId) -> impl Iterator<Item = Endpoint> {
        let list = Endpoint {
            node,
            port: Port::Fixed,
        };
        self.wires
            .iter()
            .filter(move |wire| wire.to == list)
            .map(|wire| wire.from)
    }

    /// The Kinesis plugged into the Synapse at `synapse`: its node.
    pub fn kinesis_on(&self, synapse: NodeId) -> Option<NodeId> {
        let socket = Endpoint {
            node: synapse,
            port: Port::Kinesis,
        };
        let wire = self.wires.iter().find(|wire| wire.to == socket)?;
        Some(wire.from.node)
    }

    /// The Synapses the Kinesis at `kinesis` is plugged into.
    pub fn synapses_of_kinesis(&self, kinesis: NodeId) -> impl Iterator<Item = NodeId> {
        self.synapses_through(kinesis, Port::Kinesis)
    }

    /// The Glia plugged into the Synapse at `synapse`: its node.
    pub fn glia_on(&self, synapse: NodeId) -> Option<NodeId> {
        let socket = Endpoint {
            node: synapse,
            port: Port::Glia,
        };
        let wire = self.wires.iter().find(|wire| wire.to == socket)?;
        Some(wire.from.node)
    }

    /// The Synapses the Glia at `glia` is plugged into.
    pub fn synapses_of_glia(&self, glia: NodeId) -> impl Iterator<Item = NodeId> {
        self.synapses_through(glia, Port::Glia)
    }

    /// The Synapses the node at `from` is plugged into, at their `port`.
    fn synapses_through(&self, from: NodeId, port: Port) -> impl Iterator<Item = NodeId> {
        self.wires
            .iter()
            .filter(move |wire| wire.from.node == from && wire.to.port == port)
            .map(|wire| wire.to.node)
    }

    /// Moves the drawing from `from` to place `to` in the list of the NeuroNode at `node`, the
    /// last place if there are fewer. Returns whether the order changed.
    pub fn move_drawing(&mut self, node: NodeId, from: Endpoint, to: usize) -> bool {
        let mut order: Vec<Endpoint> = self.drawings(node).collect();
        let Some(old) = order.iter().position(|&drawing| drawing == from) else {
            return false;
        };
        let to = to.min(order.len() - 1);
        if old == to {
            return false;
        }
        order.remove(old);
        order.insert(to, from);
        let list = Endpoint {
            node,
            port: Port::Fixed,
        };
        let places = self.wires.iter_mut().filter(|wire| wire.to == list);
        for (wire, from) in places.zip(order) {
            wire.from = from;
        }
        true
    }

    /// Wires an output into an input. In a NeuroNode's list, a Synapse's drawing lands just above
    /// the topmost Engram, so nothing plugged straight in hides it, and an Engram at the bottom
    /// (D74).
    ///
    /// # Errors
    ///
    /// Refused, with the nodes named, if either end is not a pin of that kind, the types differ,
    /// the input already has a wire, the NeuroNode already has that drawing, or the wire would
    /// close a loop.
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
                from: self.output_label(from, library),
                to: self.label(to.node, library),
                output,
                input,
            });
        }
        if to.port == Port::Plugin {
            self.plugin_fits(from, to.node, library)?;
        }
        let is_list = self.is_list(to);
        if is_list && self.drawings(to.node).any(|drawing| drawing == from) {
            return Err(GraphError::AlreadyDrawn {
                drawing: self.label(from.node, library),
                node: self.label(to.node, library),
            });
        }
        if !is_list && self.wires.iter().any(|wire| wire.to == to) {
            return Err(GraphError::InputTaken {
                node: self.label(to.node, library),
            });
        }
        if let Some(path) = self.path(to.node, from.node) {
            return Err(GraphError::Loop {
                nodes: path.into_iter().map(|id| self.label(id, library)).collect(),
            });
        }
        let at = if is_list && !self.is_engram(from.node) {
            self.wires
                .iter()
                .position(|wire| wire.to == to && self.is_engram(wire.from.node))
        } else {
            None
        };
        self.wires
            .insert(at.unwrap_or(self.wires.len()), Wire { from, to });
        Ok(())
    }

    /// Whether `to` takes a list: a NeuroNode's Draw input, or a Synapse's plugins.
    fn is_list(&self, to: Endpoint) -> bool {
        to.port == Port::Plugin
            || to.port == Port::Fixed
                && self
                    .node(to.node)
                    .is_some_and(|node| matches!(node.kind, NodeKind::NeuroNode(_)))
    }

    /// Refuses the plugin at `from` on the Synapse at `synapse` if one of the same plugin is
    /// plugged in there already: their items would have the same names (Alan, 2026-12-26).
    fn plugin_fits(
        &self,
        from: Endpoint,
        synapse: NodeId,
        library: &Library,
    ) -> Result<(), GraphError> {
        let plugin = |node| match self.node(node).map(|node| &node.kind) {
            Some(NodeKind::Plugin(plugin)) => Some(plugin.plugin.as_str()),
            _ => None,
        };
        let dropped = plugin(from.node);
        let mut on = self.plugins_on(synapse);
        if on.any(|node| plugin(node) == dropped) {
            return Err(GraphError::PluginTwice {
                plugin: self.label(from.node, library),
                node: self.label(synapse, library),
            });
        }
        Ok(())
    }

    /// The plugins plugged into the Synapse at `synapse`: their nodes, in the order they were
    /// plugged in.
    pub fn plugins_on(&self, synapse: NodeId) -> impl Iterator<Item = NodeId> {
        let socket = Endpoint {
            node: synapse,
            port: Port::Plugin,
        };
        self.wires
            .iter()
            .filter(move |wire| wire.to == socket)
            .map(|wire| wire.from.node)
    }

    fn is_engram(&self, node: NodeId) -> bool {
        self.node(node)
            .is_some_and(|node| matches!(node.kind, NodeKind::Engram(_)))
    }

    /// Plugs an output into an input, replacing whatever was plugged in there (D43), or adds it
    /// to a NeuroNode's list, which replaces nothing. Returns the wire it replaced.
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
        let taken = self.wires.iter().position(|wire| wire.to == to);
        let Some(index) = taken.filter(|_| !self.is_list(to)) else {
            return self.connect(from, to, library).map(|()| None);
        };
        let old = self.wires.remove(index);
        if let Err(error) = self.connect(from, to, library) {
            self.wires.insert(index, old);
            return Err(error);
        }
        Ok(Some(old))
    }

    /// Takes one wire off, such as one drawing out of a NeuroNode's list. Returns whether the
    /// graph had it.
    pub fn unplug(&mut self, wire: Wire) -> bool {
        let before = self.wires.len();
        self.wires.retain(|&other| other != wire);
        before != self.wires.len()
    }

    /// Takes the wire off an input that holds one, returning it; `None` if the input had none.
    /// For a NeuroNode's list, see [`Graph::unplug`].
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

    /// Takes a node out of this graph with its wires and its layer, and out of its Cortex, which goes with its
    /// last node. A Synapse, Engram, Kinesis, Glia or NeuroNode stays in the library, to be used again.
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
        let removed = self.nodes.remove(index);
        self.wires
            .retain(|wire| wire.from.node != id && wire.to.node != id);
        self.layers.retain(|&layer| layer != id);
        self.cortexes.retain_mut(|cortex| {
            let before = cortex.members.len();
            cortex.members.retain(|&member| member != id);
            // WHY: one that had none keeps nodes in the database that could not be read.
            before == 0 || !cortex.members.is_empty()
        });
        if let NodeKind::Device(device) = removed.kind
            && let Some(replacement) = device.replacement
        {
            self.drop_unused_replacement(replacement);
        }
        Ok(())
    }

    /// A copy of this graph with only the nodes `keep` picks, and the wires between them.
    pub fn only(&self, keep: impl Fn(NodeId) -> bool) -> Graph {
        let mut graph = self.clone();
        let nodes = self.nodes.iter().map(|node| node.id);
        for node in nodes.filter(|&node| !keep(node)) {
            graph.remove_node(node).expect("the copy has every node");
        }
        graph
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

    /// Sets the size a node was dragged to.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownNode`] if the graph has no such node.
    pub fn resize_node(&mut self, id: NodeId, size: GraphSize) -> Result<(), GraphError> {
        let node = self
            .nodes
            .iter_mut()
            .find(|node| node.id == id)
            .ok_or(GraphError::UnknownNode(id))?;
        node.size = size;
        Ok(())
    }

    /// Sets which Synapse property rows a Synapse node shows.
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

    /// Folds an open section of a node, or opens a folded one.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownNode`] if the graph has no such node.
    pub fn toggle_section(&mut self, id: NodeId, section: Section) -> Result<(), GraphError> {
        let node = self
            .nodes
            .iter_mut()
            .find(|node| node.id == id)
            .ok_or(GraphError::UnknownNode(id))?;
        if !node.folded.remove(&section) {
            node.folded.insert(section);
        }
        Ok(())
    }

    /// Gives the node `id` the size, the folds and the rows shown of `other`, a node of this graph or of
    /// another.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownNode`] if the graph does not have `id`.
    pub fn show_like(&mut self, id: NodeId, other: &Node) -> Result<(), GraphError> {
        let node = self
            .nodes
            .iter_mut()
            .find(|node| node.id == id)
            .ok_or(GraphError::UnknownNode(id))?;
        node.size = other.size;
        node.rows_view = other.rows_view;
        node.folded.clone_from(&other.folded);
        Ok(())
    }

    /// Folds and shows the parts of each node as `other` does, and opens and closes each Cortex, for
    /// those both have. Nothing that is drawn depends on it.
    pub fn keep_folds_of(&mut self, other: &Graph) {
        for node in &mut self.nodes {
            let Some(theirs) = other.node(node.id) else {
                continue;
            };
            node.folded.clone_from(&theirs.folded);
            node.rows_view = theirs.rows_view;
            if let (NodeKind::Device(device), NodeKind::Device(theirs)) =
                (&mut node.kind, &theirs.kind)
            {
                device.in_use_only = theirs.in_use_only;
                device.open_groups.clone_from(&theirs.open_groups);
            }
        }
        for cortex in &mut self.cortexes {
            let theirs = other.cortex(cortex.id);
            if let Some(theirs) = theirs.filter(|theirs| theirs.open != cortex.open) {
                cortex.open = theirs.open;
                // WHY: closing puts the box where the frame was. Moved while closed is no fold.
                cortex.closed_position = theirs.closed_position;
            }
        }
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

    /// Puts `members` under one name, in a new, open Cortex.
    ///
    /// # Errors
    ///
    /// If a member is not in this graph, is a NeuroNode or is in a Cortex already. Nothing is changed then.
    pub fn add_cortex(
        &mut self,
        name: &str,
        members: Vec<NodeId>,
        closed_position: GraphPosition,
        library: &Library,
    ) -> Result<CortexId, GraphError> {
        for &id in &members {
            let node = self.node(id).ok_or(GraphError::UnknownNode(id))?;
            if matches!(node.kind, NodeKind::NeuroNode(_)) {
                return Err(GraphError::NotInACortex {
                    node: self.label(id, library),
                });
            }
            if let Some(cortex) = self.cortex_of(id) {
                return Err(GraphError::AlreadyInACortex {
                    node: self.label(id, library),
                    cortex: cortex.name.clone(),
                });
            }
        }
        let last = self.cortexes.iter().map(|cortex| cortex.id.0).max();
        let id = CortexId(last.map_or(0, |last| last + 1));
        self.cortexes.push(Cortex {
            id,
            name: name.to_owned(),
            members,
            open: true,
            closed_position,
            size: GraphSize::default(),
        });
        Ok(id)
    }

    /// Takes a Cortex away; its nodes and their wires stay as they are. Returns whether the graph had it.
    pub fn ungroup(&mut self, id: CortexId) -> bool {
        let before = self.cortexes.len();
        self.cortexes.retain(|cortex| cortex.id != id);
        before != self.cortexes.len()
    }

    /// Gives a Cortex the name `name`. Returns whether that changed it.
    pub fn rename_cortex(&mut self, id: CortexId, name: &str) -> bool {
        let mut cortexes = self.cortexes.iter_mut();
        let Some(cortex) = cortexes.find(|cortex| cortex.id == id && cortex.name != name) else {
            return false;
        };
        name.clone_into(&mut cortex.name);
        true
    }

    /// The plugin at `node`, to be changed; `None` for another kind of node.
    pub fn plugin_mut(&mut self, node: NodeId) -> Option<&mut PluginNode> {
        let found = self.nodes.iter_mut().find(|found| found.id == node)?;
        match &mut found.kind {
            NodeKind::Plugin(plugin) => Some(plugin),
            _ => None,
        }
    }

    /// The device at `node`, to be changed; `None` for another kind of node.
    pub fn device_mut(&mut self, node: NodeId) -> Option<&mut DeviceNode> {
        let found = self.nodes.iter_mut().find(|found| found.id == node)?;
        match &mut found.kind {
            NodeKind::Device(device) => Some(device),
            _ => None,
        }
    }

    /// The device's Signal the output `end` sends; `None` for any other output, and for an old
    /// Signal still to match.
    pub fn signal_at(&self, end: Endpoint) -> Option<Signal> {
        let end = self.current(end);
        let (NodeKind::Device(node), Port::Signal(kind, number)) =
            (&self.node(end.node)?.kind, end.port)
        else {
            return None;
        };
        Some(Signal {
            device: node.device.clone(),
            kind,
            number,
        })
    }

    /// The trigger the output `end` is, as its plugin's node and the item there; `None` for any other output.
    pub fn trigger_at(&self, end: Endpoint) -> Option<(&PluginNode, &str)> {
        let (NodeKind::Plugin(plugin), Port::Trigger(id)) = (&self.node(end.node)?.kind, end.port)
        else {
            return None;
        };
        Some((plugin, plugin.trigger_item(id)?))
    }

    /// The Signals of the device at `node` that have a wire: the axes, then the buttons, by
    /// number.
    pub fn signals_in_use(&self, node: NodeId) -> Vec<(SignalKind, NonZeroU16)> {
        let signals = self
            .wires
            .iter()
            .filter(|wire| wire.from.node == node)
            .filter_map(|wire| match self.current(wire.from).port {
                Port::Signal(kind, number) => Some((kind, number)),
                _ => None,
            })
            .collect();
        replacement::in_order(signals)
    }

    /// This graph with the serials of `devices` saved in the device nodes stored without one
    /// ([`DeviceIdentity::lacks_serial_of`]); `None` if there is nothing to save.
    pub fn with_serials<'a>(
        &self,
        devices: impl Iterator<Item = &'a DeviceIdentity> + Clone,
    ) -> Option<Graph> {
        let found = |kind: &NodeKind| match kind {
            NodeKind::Device(node) => devices
                .clone()
                .find(|device| node.device.lacks_serial_of(device)),
            _ => None,
        };
        // WHY: asked every frame, so the graph is copied only when something changes.
        if !self.nodes.iter().any(|node| found(&node.kind).is_some()) {
            return None;
        }
        let mut graph = self.clone();
        for node in &mut graph.nodes {
            let device = found(&node.kind);
            if let (NodeKind::Device(node), Some(device)) = (&mut node.kind, device) {
                node.device = device.clone();
            }
        }
        Some(graph)
    }

    /// How a node is named in a message: a Synapse, Engram, Kinesis, Glia or NeuroNode by its name, a
    /// device by the user's name for it, else its model.
    pub fn label(&self, id: NodeId, library: &Library) -> String {
        let Some(node) = self.node(id) else {
            return format!("unknown node {}", id.0);
        };
        match &node.kind {
            NodeKind::Device(device) if device.name.trim().is_empty() => device.model.clone(),
            NodeKind::Device(device) => device.name.clone(),
            NodeKind::Plugin(plugin) => plugin.name.clone(),
            NodeKind::Synapse(item) => library
                .synapse(*item)
                .map_or_else(|| format!("missing Synapse {item}"), |s| s.name.clone()),
            NodeKind::Engram(item) => library
                .engram(*item)
                .map_or_else(|| format!("missing Engram {item}"), |e| e.name.clone()),
            NodeKind::Kinesis(item) => library
                .kinesis(*item)
                .map_or_else(|| format!("missing Kinesis {item}"), |k| k.name.clone()),
            NodeKind::Glia(item) => library
                .glia(*item)
                .map_or_else(|| format!("missing Glia {item}"), |g| g.name.clone()),
            NodeKind::NeuroNode(item) => library
                .neuronode(*item)
                .map_or_else(|| format!("missing NeuroNode {item}"), |n| n.name.clone()),
        }
    }

    /// How an output is named in a message: a device's Signal as "Axis 3 of Left stick", a trigger as
    /// "superchat.showing of YouTube", any other as its node.
    fn output_label(&self, end: Endpoint, library: &Library) -> String {
        let node = self.label(end.node, library);
        if let Some((_, item)) = self.trigger_at(end) {
            return format!("{item} of {node}");
        }
        match self.current(end).port {
            Port::Signal(SignalKind::Axis, number) => format!("Axis {number} of {node}"),
            Port::Signal(SignalKind::Button, number) => format!("Button {number} of {node}"),
            _ => node,
        }
    }

    /// The type an output pin sends.
    ///
    /// # Errors
    ///
    /// If `end` is not an output of a node of this graph.
    pub fn output_type(&self, end: Endpoint, library: &Library) -> Result<PinType, GraphError> {
        let node = self
            .node(end.node)
            .ok_or(GraphError::UnknownNode(end.node))?;
        let found = match (&node.kind, end.port) {
            // WHY: any number is taken. A wire stays when the device turns out to have fewer
            // Signals than it had, and reads nothing.
            (NodeKind::Device(_), Port::Signal(kind, _)) => Some(value_of(kind)),
            (NodeKind::Device(_), Port::Old(_)) => {
                (self.old_signal(end)).map(|(_, signal)| value_of(signal.kind))
            }
            (NodeKind::Plugin(_), Port::Fixed) => Some(PinType::Plugin),
            // WHY: also while the plugin is not installed, so its wires stay until it is.
            (NodeKind::Plugin(_), Port::Trigger(_)) => {
                (self.trigger_at(end)).map(|_| PinType::Value(ValueType::Boolean))
            }
            (NodeKind::Engram(_), Port::Fixed) => Some(PinType::Object),
            (NodeKind::Kinesis(_), Port::Fixed) => Some(PinType::Kinesis),
            (NodeKind::Glia(_), Port::Fixed) => Some(PinType::Glia),
            (NodeKind::Synapse(item), port) => {
                let synapse = library
                    .synapse(*item)
                    .ok_or(GraphError::MissingItem(self.label(end.node, library)))?;
                match port {
                    Port::Fixed => synapse.draws().then_some(PinType::Object),
                    Port::Kinesis
                    | Port::Glia
                    | Port::Plugin
                    | Port::Pin(_)
                    | Port::Signal(..)
                    | Port::Old(_)
                    | Port::Trigger(_) => None,
                }
            }
            _ => None,
        };
        found.ok_or_else(|| GraphError::NoSuchOutput {
            node: self.label(end.node, library),
        })
    }

    /// The type an input pin takes.
    fn input_type(&self, end: Endpoint, library: &Library) -> Result<PinType, GraphError> {
        let node = self
            .node(end.node)
            .ok_or(GraphError::UnknownNode(end.node))?;
        let found = match (&node.kind, end.port) {
            (NodeKind::NeuroNode(_), Port::Fixed) => Some(PinType::Object),
            (NodeKind::Synapse(_), Port::Kinesis) => Some(PinType::Kinesis),
            (NodeKind::Synapse(_), Port::Glia) => Some(PinType::Glia),
            (NodeKind::Synapse(_), Port::Plugin) => Some(PinType::Plugin),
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

/// What a Signal of this kind carries.
fn value_of(kind: SignalKind) -> PinType {
    PinType::Value(match kind {
        SignalKind::Axis => ValueType::Number,
        SignalKind::Button => ValueType::Boolean,
    })
}

/// Why a change to a graph was refused, or why a stored graph cannot be used. Nodes are named as
/// [`Graph::label`] names them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphError {
    /// A Synapse, Engram, Kinesis, Glia or NeuroNode used twice in one graph.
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
    /// The NeuroNode's list already has this drawing.
    AlreadyDrawn {
        drawing: String,
        node: String,
    },
    /// The Synapse already has a node of this plugin.
    PluginTwice {
        plugin: String,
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
    /// A node that cannot be in a Cortex: a NeuroNode.
    NotInACortex {
        node: String,
    },
    AlreadyInACortex {
        node: String,
        cortex: String,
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
            Self::AlreadyDrawn { drawing, node } => {
                write!(f, "{drawing} is already plugged into {node}")
            }
            Self::PluginTwice { plugin, node } => {
                write!(
                    f,
                    "{node} already has {plugin}. Use another Synapse for a second one"
                )
            }
            Self::Loop { nodes } => write!(f, "a loop through {}", nodes.join(" → ")),
            Self::NotANeuroNode { node } => write!(f, "{node} is not a NeuroNode, so not a layer"),
            Self::RepeatedLayer { node } => write!(f, "{node} is listed as a layer twice"),
            Self::NotInACortex { node } => {
                write!(f, "{node} is a NeuroNode, which stays outside a Cortex")
            }
            Self::AlreadyInACortex { node, cortex } => write!(
                f,
                "{node} is already in the Cortex \"{cortex}\", and a node can be in only one"
            ),
        }
    }
}

impl std::error::Error for GraphError {}

impl fmt::Display for PinType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            PinType::Value(ValueType::Number) => "a number",
            PinType::Value(ValueType::Boolean) => "on/off",
            PinType::Value(ValueType::Color) => "a colour",
            PinType::Value(ValueType::Text) => "text",
            PinType::Object => "an Engram",
            PinType::Kinesis => "a Kinesis",
            PinType::Glia => "a Glia",
            PinType::Plugin => "a plugin",
        })
    }
}
