//! A Cortex closed to one box (D75, Refactor 34b): opening and closing it, where the box is and how
//! large, and what passes its edge. Its nodes and their wires stay as they are, open or closed.
//! And a Cortex by itself, as it is copied (34c).

use crate::{
    Cortex, CortexId, Endpoint, Engram, Graph, GraphPosition, GraphSize, Library, NodeId, NodeKind,
    Port, Synapse, Wire,
};

/// What goes into a closed Cortex, on the left of its box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WayIn {
    /// From a node outside.
    Wire(Wire),
    /// A place on a Synapse in it that nothing is wired into: a Signal's on a row, which counts as
    /// 0 or off, or an Engram's.
    Empty(Endpoint),
}

impl WayIn {
    /// The input inside that it goes to.
    pub fn to(self) -> Endpoint {
        match self {
            WayIn::Wire(wire) => wire.to,
            WayIn::Empty(to) => to,
        }
    }
}

/// What goes out of a closed Cortex, on the right of its box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WayOut {
    /// To a node outside.
    Wire(Wire),
    /// A drawing on the Vizlet's list, straight into the Vizlet node.
    Vizlet(Endpoint),
    /// A drawing that is plugged in nowhere yet.
    Drawing(Endpoint),
}

impl WayOut {
    /// The output inside that it comes from.
    pub fn from(self) -> Endpoint {
        match self {
            WayOut::Wire(wire) => wire.from,
            WayOut::Vizlet(from) | WayOut::Drawing(from) => from,
        }
    }
}

/// A Cortex by itself (D75): what is in it, and nothing from outside. Changing what it was taken
/// from does not change it.
#[derive(Debug, Clone, PartialEq)]
pub struct WholeCortex {
    id: CortexId,
    graph: Graph,
    parts: Library,
}

impl WholeCortex {
    /// The one Cortex of `graph`, which has only its nodes; `None` if it has none. `parts` is what they refer to.
    pub(crate) fn of(mut graph: Graph, parts: Library) -> Option<WholeCortex> {
        let id = graph.cortexes.first()?.id;
        // WHY: these are the Vizlet's. No node is ever added here.
        graph.vizlet_node_position = GraphPosition::default();
        graph.vizlet_node_size = GraphSize::default();
        graph.next_node = 0;
        // WHY: so is its list. A pasted one is plugged in nowhere (D75).
        graph.layers.clear();
        Some(WholeCortex { id, graph, parts })
    }

    /// A separate one called `name` that is otherwise the same: each part has an id of its own.
    pub fn copy(&self, name: &str) -> WholeCortex {
        let mut copy = WholeCortex {
            id: self.id,
            graph: self.graph.clone(),
            parts: Library::default(),
        };
        for node in &mut copy.graph.nodes {
            // WHY: a device's node has no part, and holds all of it.
            if let Some(part) = self.parts.part(&node.kind) {
                let part = part.copy(part.name());
                node.kind = part.node_kind();
                copy.parts.insert_part(part);
            }
        }
        copy.set_name(name);
        copy
    }

    pub(crate) fn set_name(&mut self, name: &str) {
        self.graph.rename_cortex(self.id, name);
    }

    pub(crate) fn forget_which_devices(&mut self) {
        self.graph.forget_which_devices();
    }

    pub(crate) fn engrams_mut(&mut self) -> impl Iterator<Item = &mut Engram> {
        self.parts.engrams_mut()
    }

    pub fn cortex(&self) -> &Cortex {
        let cortex = self.graph.cortex(self.id);
        cortex.expect("it was made with its Cortex")
    }

    /// Only its nodes, and the wires between them.
    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    /// What those nodes refer to.
    pub fn parts(&self) -> &Library {
        &self.parts
    }
}

impl Graph {
    /// The Cortex `id` by itself, with what its nodes refer to in `library`.
    pub fn whole_cortex(&self, id: CortexId, library: &Library) -> Option<WholeCortex> {
        let members = self.cortex(id)?.members();
        let mut graph = self.only(|node| members.contains(&node));
        // WHY: one whose nodes could not be read has none, and stays when they go.
        graph.cortexes.retain(|cortex| cortex.id == id);
        let parts = library.only(graph.nodes());
        WholeCortex::of(graph, parts)
    }

    /// Closes an open Cortex to a box at `at`. Returns whether it was open.
    pub fn close_cortex(&mut self, id: CortexId, at: GraphPosition) -> bool {
        let Some(cortex) = self.cortex_mut(id).filter(|cortex| cortex.open) else {
            return false;
        };
        cortex.open = false;
        cortex.closed_position = at;
        true
    }

    /// Opens a closed Cortex: its nodes show again, where they are. Returns whether it was closed.
    pub fn open_cortex(&mut self, id: CortexId) -> bool {
        let Some(cortex) = self.cortex_mut(id).filter(|cortex| !cortex.open) else {
            return false;
        };
        cortex.open = true;
        true
    }

    /// Moves the box of a closed Cortex, and its nodes as far, so that it opens where the box is.
    pub fn move_cortex(&mut self, id: CortexId, to: GraphPosition) {
        let Some(cortex) = self.cortexes.iter_mut().find(|cortex| cortex.id == id) else {
            return;
        };
        let from = std::mem::replace(&mut cortex.closed_position, to);
        for node in &mut self.nodes {
            if cortex.members.contains(&node.id) {
                node.position.x += to.x - from.x;
                node.position.y += to.y - from.y;
            }
        }
    }

    /// Sets the size the box of a Cortex was dragged to (D82).
    pub fn resize_cortex(&mut self, id: CortexId, size: GraphSize) {
        if let Some(cortex) = self.cortex_mut(id) {
            cortex.size = size;
        }
    }

    /// The closed Cortex the node `node` is in, whose box shows in its place.
    pub fn closed_cortex_of(&self, node: NodeId) -> Option<&Cortex> {
        self.cortex_of(node).filter(|cortex| !cortex.open)
    }

    /// What goes into a Cortex, for its first node first: each wire from a node outside, and each
    /// place on a Synapse in it that nothing is wired into.
    pub fn ways_in(&self, cortex: &Cortex, library: &Library) -> Vec<WayIn> {
        let is_in = |node| cortex.members.contains(&node);
        let from_outside = |wire: &&Wire| !is_in(wire.from.node) && is_in(wire.to.node);
        let wires = self.wires.iter().filter(from_outside).copied();
        let mut into: Vec<WayIn> = wires.map(WayIn::Wire).collect();
        for &node in &cortex.members {
            if let Some(NodeKind::Synapse(id)) = self.node(node).map(|node| &node.kind)
                && let Some(synapse) = library.synapse(*id)
            {
                into.extend(self.empty_places(node, synapse).map(WayIn::Empty));
            }
        }
        into.sort_by_key(|way| cortex.place_of(way.to().node));
        into
    }

    /// The places of the Signals on the rows of `synapse`, at `node`, and of its Engrams, that
    /// nothing is wired into.
    fn empty_places(&self, node: NodeId, synapse: &Synapse) -> impl Iterator<Item = Endpoint> {
        let on_rows = synapse.slots.rows.iter().map(|row| row.input);
        let pins = on_rows.chain(synapse.objects().iter().copied());
        let ends = pins.map(move |pin| Endpoint {
            node,
            port: Port::Pin(pin),
        });
        ends.filter(|end| !self.wires.iter().any(|wire| wire.to == *end))
    }

    /// What goes out of a Cortex: each wire to a node outside, each drawing in it that goes straight into
    /// the Vizlet, and each that is plugged in nowhere. The drawings come first, those of its first node before the others.
    pub fn ways_out(&self, cortex: &Cortex, library: &Library) -> Vec<WayOut> {
        let is_in = |node| cortex.members.contains(&node);
        let to_outside = |wire: &&Wire| is_in(wire.from.node) && !is_in(wire.to.node);
        let wires = self.wires.iter().filter(to_outside).copied();
        let mut out: Vec<WayOut> = wires.map(WayOut::Wire).collect();
        let drawings = cortex.members.iter().map(|&node| Endpoint {
            node,
            port: Port::Fixed,
        });
        for from in drawings {
            if self.layers.contains(&from.node) {
                out.push(WayOut::Vizlet(from));
            } else if self.is_drawing(from, library)
                && !self.wires.iter().any(|wire| wire.from == from)
            {
                out.push(WayOut::Drawing(from));
            }
        }
        out.sort_by_key(|way| {
            let from = way.from();
            (!self.is_drawing(from, library), cortex.place_of(from.node))
        });
        out
    }

    /// Whether the output `from` gives a drawing: an Engram's, unless it is a sound, or the one of a
    /// Synapse that takes an Engram.
    fn is_drawing(&self, from: Endpoint, library: &Library) -> bool {
        if from.port != Port::Fixed {
            return false;
        }
        match self.node(from.node).map(|node| &node.kind) {
            Some(NodeKind::Engram(id)) => library.engram(*id).is_some_and(|e| e.is_drawn()),
            Some(NodeKind::Synapse(id)) => library.synapse(*id).is_some_and(|s| s.draws()),
            _ => false,
        }
    }

    fn cortex_mut(&mut self, id: CortexId) -> Option<&mut Cortex> {
        self.cortexes.iter_mut().find(|cortex| cortex.id == id)
    }
}

impl Cortex {
    fn place_of(&self, node: NodeId) -> Option<usize> {
        self.members.iter().position(|&member| member == node)
    }
}
