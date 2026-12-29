//! A Cortex closed to one box (D75, Refactor 34b): opening and closing it, where the box is and how
//! large, and what passes its edge. Its nodes and their wires stay as they are, open or closed.

use crate::{
    Cortex, CortexId, Endpoint, Graph, GraphPosition, GraphSize, Library, NodeId, NodeKind, Port,
    Wire,
};

/// What goes out of a closed Cortex, on the right of its box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WayOut {
    /// To a node outside.
    Wire(Wire),
    /// A drawing that is plugged in nowhere yet.
    Drawing(Endpoint),
}

impl WayOut {
    /// The output inside that it comes from.
    pub fn from(self) -> Endpoint {
        match self {
            WayOut::Wire(wire) => wire.from,
            WayOut::Drawing(from) => from,
        }
    }
}

impl Graph {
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

    /// The wires from a node outside a Cortex to one in it: those of its first node first.
    pub fn wires_into(&self, cortex: &Cortex) -> Vec<Wire> {
        let is_in = |node| cortex.members.contains(&node);
        let from_outside = |wire: &&Wire| !is_in(wire.from.node) && is_in(wire.to.node);
        let mut wires: Vec<Wire> = self.wires.iter().filter(from_outside).copied().collect();
        wires.sort_by_key(|wire| cortex.place_of(wire.to.node));
        wires
    }

    /// What goes out of a Cortex: each wire to a node outside, and each drawing in it that is
    /// plugged in nowhere. The drawings come first, those of its first node before the others.
    pub fn ways_out(&self, cortex: &Cortex, library: &Library) -> Vec<WayOut> {
        let is_in = |node| cortex.members.contains(&node);
        let to_outside = |wire: &&Wire| is_in(wire.from.node) && !is_in(wire.to.node);
        let wires = self.wires.iter().filter(to_outside).copied();
        let mut out: Vec<WayOut> = wires.map(WayOut::Wire).collect();
        let drawings = cortex.members.iter().map(|&node| Endpoint {
            node,
            port: Port::Fixed,
        });
        let unplugged = drawings.filter(|&from| {
            self.is_drawing(from, library) && !self.wires.iter().any(|wire| wire.from == from)
        });
        out.extend(unplugged.map(WayOut::Drawing));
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
