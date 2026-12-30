//! A closed Cortex as the graph shows it (D75, Refactor 34b): one box, with a piece for each wire that passes its
//! edge, in on the left and out on the right, one for each drawing in it that is plugged in nowhere, and an empty
//! one for each place in it that nothing is wired into (34c).

use std::collections::{HashMap, HashSet};

use starvizion_model::{
    Cortex, Endpoint, Graph, Library, NodeId, NodeKind, Port, ValueType, WayIn, WayOut, Wire,
};

use super::{
    GraphNode, GraphPin, Kind, Nib, PinRole, Source, Tint, input_at, input_of, name_of_output,
    nib_of,
};
use crate::devices::{Devices, Presence};

/// What the box shows beside its pins.
#[derive(Debug, Clone, PartialEq)]
pub struct CortexView {
    /// The nodes in it, with their titles.
    pub inside: Vec<(NodeId, String)>,
    /// What each input says when it is pointed at: "Roll goes to Position X on Move Marker".
    pub into: Vec<String>,
    /// The same for each output.
    pub out: Vec<String>,
}

/// The whole graph, with every node described as if it showed.
pub(super) struct Described<'a> {
    pub graph: &'a Graph,
    pub library: &'a Library,
    pub devices: Devices<'a>,
    pub nodes: HashMap<NodeId, &'a GraphNode>,
}

/// The box of `cortex`.
pub(super) fn describe(cortex: &Cortex, all: &Described) -> GraphNode {
    let mut into = all.graph.ways_in(cortex, all.library);
    // WHY: stable, so those of the node listed first stay first. In a node they go as its rows do.
    into.sort_by_key(|&way| (all.place(cortex, way.to().node), all.input(way)));
    let out = all.graph.ways_out(cortex, all.library);
    let title = |&node: &NodeId| (node, all.title(node));
    GraphNode {
        source: Source::Cortex(cortex.id()),
        title: cortex.name.clone(),
        tint: Tint::Cortex,
        kind: Kind::Cortex,
        summary: None,
        inputs: into.iter().map(|&way| all.pin_in(way, &into)).collect(),
        outputs: out.iter().map(|&way| all.pin_out(way)).collect(),
        mark: mark(cortex, all),
        synapse: None,
        cortex: Some(CortexView {
            inside: cortex.members().iter().map(title).collect(),
            into: into.iter().map(|&way| all.where_in(way)).collect(),
            out: out.iter().map(|&way| all.where_out(way)).collect(),
        }),
        size: cortex.size,
    }
}

impl Described<'_> {
    fn place(&self, cortex: &Cortex, node: NodeId) -> Option<usize> {
        cortex.members().iter().position(|&member| member == node)
    }

    fn title(&self, node: NodeId) -> String {
        let shown = self.nodes.get(&node);
        shown.map_or_else(String::new, |shown| shown.title.clone())
    }

    /// The place of the input that `way` goes to, on its own node.
    fn input(&self, way: WayIn) -> Option<usize> {
        let shown = self.nodes.get(&way.to().node)?;
        match way {
            WayIn::Wire(wire) => input_of(shown, &wire),
            WayIn::Empty(to) => input_at(shown, to),
        }
    }

    /// The property row that `way` goes to, or When pressed; `None` for what a node takes as a whole.
    fn row(&self, way: WayIn) -> Option<&str> {
        let pin = &self.nodes.get(&way.to().node)?.inputs[self.input(way)?];
        let on_a_row = pin.row.is_some() || matches!(pin.role, PinRole::WhenPressed(_));
        on_a_row.then_some(pin.label.as_str())
    }

    /// What goes in by `way`, or may.
    fn nib(&self, way: WayIn) -> Nib {
        match way {
            WayIn::Wire(wire) => nib_of(self.graph, wire.from, self.library),
            WayIn::Empty(to) => self.taken_at(to).map_or(Nib::Engram, Nib::Value),
        }
    }

    /// The type of the Signal that the pin `to` of a Synapse takes; `None` for a pin of an Engram.
    fn taken_at(&self, to: Endpoint) -> Option<ValueType> {
        let (NodeKind::Synapse(id), Port::Pin(pin)) = (&self.graph.node(to.node)?.kind, to.port)
        else {
            return None;
        };
        let mut inputs = self.library.synapse(*id)?.inputs().iter();
        inputs
            .find(|input| input.id() == pin)
            .map(|input| input.value_type)
    }

    /// The piece on the left for `way`, one of `into`. It is named after the node it feeds, and after the row
    /// too if that node takes more than this. An empty one is dashed.
    fn pin_in(&self, way: WayIn, into: &[WayIn]) -> GraphPin {
        let nib = self.nib(way);
        let node = self.title(way.to().node);
        let takes = (into.iter()).filter(|other| other.to().node == way.to().node);
        let label = if takes.count() > 1 {
            format!("{node}: {}", self.row(way).unwrap_or(kind_of(nib)))
        } else {
            node
        };
        GraphPin {
            label,
            nib,
            role: PinRole::Into(way),
            socket: matches!(way, WayIn::Empty(_)),
            // WHY: the name says where it goes. What is plugged in is named on its own node.
            name_of: None,
            row: None,
        }
    }

    /// The piece on the right for `way`, named as on the node in the box that it comes from.
    fn pin_out(&self, way: WayOut) -> GraphPin {
        let from = self.graph.current(way.from());
        GraphPin {
            label: self.name(from),
            nib: nib_of(self.graph, from, self.library),
            role: PinRole::Out { way, from },
            socket: false,
            name_of: name_of_output(self.graph, from),
            row: None,
        }
    }

    /// The name of the piece at `from`, as its node has it.
    fn name(&self, from: Endpoint) -> String {
        let port = PinRole::Port(self.graph.current(from).port);
        let shown = self.nodes.get(&from.node);
        let pin = shown.and_then(|shown| shown.outputs.iter().find(|pin| pin.role == port));
        pin.map_or_else(|| self.title(from.node), |pin| pin.label.clone())
    }

    fn where_in(&self, way: WayIn) -> String {
        let to = match way {
            WayIn::Wire(wire) => return self.where_to(wire),
            WayIn::Empty(to) => self.title(to.node),
        };
        match self.row(way) {
            Some(row) => format!("Nothing feeds {row} on {to} here: drop a Signal on this"),
            None => {
                format!("Nothing is plugged into {to} here: drop an Engram or a Synapse on this")
            }
        }
    }

    fn where_to(&self, wire: Wire) -> String {
        let (piece, node) = (self.name(wire.from), self.title(wire.to.node));
        match self.row(WayIn::Wire(wire)) {
            Some(row) => format!("{piece} goes to {row} on {node}"),
            None => format!("{piece} goes into {node}"),
        }
    }

    fn where_out(&self, way: WayOut) -> String {
        match way {
            WayOut::Wire(wire) => self.where_to(wire),
            WayOut::Vizlet(from) => format!("{} goes into the Vizlet", self.name(from)),
            WayOut::Drawing(from) => format!("{} is plugged in nowhere yet", self.name(from)),
        }
    }
}

/// What a node takes as a whole, by the nib of it.
fn kind_of(nib: Nib) -> &'static str {
    match nib {
        Nib::Value(_) => "Signal",
        Nib::Engram => "Engram",
        Nib::Kinesis => "Kinesis",
        Nib::Glia => "Glia",
        Nib::Plugin => "Plugin",
        Nib::Drawing => "Drawing",
    }
}

/// "1 missing · 2 to match": what the devices in `cortex` need, as their own nodes say it (D65).
fn mark(cortex: &Cortex, all: &Described) -> Option<String> {
    let (mut missing, mut unplugged, mut to_match) = (0, 0, 0);
    let mut replaced = HashSet::new();
    for &member in cortex.members() {
        let Some(NodeKind::Device(device)) = all.graph.node(member).map(|node| &node.kind) else {
            continue;
        };
        match all.devices.presence(device) {
            Presence::Connected => {}
            Presence::Unplugged => unplugged += 1,
            Presence::Missing => missing += 1,
        }
        // WHY: two nodes of one device have the same lines in Match Signals.
        if device.replacement.is_none_or(|id| replaced.insert(id)) {
            let lines = all.graph.lines_to_match(member);
            to_match += lines.iter().filter(|(_, line)| line.now.is_none()).count();
        }
    }
    let counts = [
        (missing, "missing"),
        (unplugged, "unplugged"),
        (to_match, "to match"),
    ];
    let words: Vec<String> = (counts.into_iter())
        .filter(|(count, _)| *count > 0)
        .map(|(count, word)| format!("{count} {word}"))
        .collect();
    (!words.is_empty()).then(|| words.join(" · "))
}

/// The input in a closed Cortex that the one with `role` on its box stands for.
pub(super) fn end_inside(role: PinRole) -> Option<Endpoint> {
    match role {
        PinRole::Into(way) => Some(way.to()),
        _ => None,
    }
}

/// Whether what goes to `to` is a Signal, which goes to a value input of a Synapse, by the `nib` of its piece.
pub(super) fn is_signal(to: Endpoint, nib: Nib) -> bool {
    matches!((to.port, nib), (Port::Pin(_), Nib::Value(_)))
}
