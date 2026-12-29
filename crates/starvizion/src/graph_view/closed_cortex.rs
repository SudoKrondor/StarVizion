//! A closed Cortex as the graph shows it (D75, Refactor 34b): one box, with a piece for each wire that passes its
//! edge, in on the left and out on the right, and one for each drawing in it that is plugged in nowhere.

use std::collections::{HashMap, HashSet};

use starvizion_model::{Cortex, Endpoint, Graph, Library, NodeId, NodeKind, Port, WayOut, Wire};

use super::{
    GraphNode, GraphPin, Kind, Nib, PinRole, Source, Tint, input_of, name_of_output, nib_of,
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
    let mut into = all.graph.wires_into(cortex);
    // WHY: stable, so those of the node listed first stay first. In a node they go as its rows do.
    into.sort_by_key(|wire| (all.place(cortex, wire.to.node), all.input(wire)));
    let out = all.graph.ways_out(cortex, all.library);
    let title = |&node: &NodeId| (node, all.title(node));
    GraphNode {
        source: Source::Cortex(cortex.id()),
        title: cortex.name.clone(),
        tint: Tint::Cortex,
        kind: Kind::Cortex,
        badge: None,
        summary: None,
        inputs: into.iter().map(|wire| all.pin_in(wire, &into)).collect(),
        outputs: out.iter().map(|&way| all.pin_out(way)).collect(),
        mark: mark(cortex, all),
        synapse: None,
        cortex: Some(CortexView {
            inside: cortex.members().iter().map(title).collect(),
            into: into.iter().map(|wire| all.where_to(wire)).collect(),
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

    /// The place of the input that `wire` goes into, on its own node.
    fn input(&self, wire: &Wire) -> Option<usize> {
        input_of(self.nodes.get(&wire.to.node)?, wire)
    }

    /// The property row that `wire` goes to, or When pressed; `None` for what a node takes as a whole.
    fn row(&self, wire: &Wire) -> Option<&str> {
        let pin = &self.nodes.get(&wire.to.node)?.inputs[self.input(wire)?];
        let on_a_row = pin.row.is_some() || matches!(pin.role, PinRole::WhenPressed(_));
        on_a_row.then_some(pin.label.as_str())
    }

    /// The piece on the left for `wire`, one of `into`. It is named after the node it feeds, and after the row
    /// too if that node takes more than this.
    fn pin_in(&self, wire: &Wire, into: &[Wire]) -> GraphPin {
        let nib = nib_of(self.graph, wire.from, self.library);
        let node = self.title(wire.to.node);
        let takes = into.iter().filter(|other| other.to.node == wire.to.node);
        let label = if takes.count() > 1 {
            format!("{node}: {}", self.row(wire).unwrap_or(kind_of(nib)))
        } else {
            node
        };
        GraphPin {
            label,
            nib,
            role: PinRole::Into(*wire),
            socket: false,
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

    fn where_to(&self, wire: &Wire) -> String {
        let (piece, node) = (self.name(wire.from), self.title(wire.to.node));
        match self.row(wire) {
            Some(row) => format!("{piece} goes to {row} on {node}"),
            None => format!("{piece} goes into {node}"),
        }
    }

    fn where_out(&self, way: WayOut) -> String {
        match way {
            WayOut::Wire(wire) => self.where_to(&wire),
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
        Nib::Drawing | Nib::Layer => "Drawing",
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

/// The end in a closed Cortex of the wire that the input with `role` on its box stands for.
pub(super) fn end_inside(role: PinRole) -> Option<Endpoint> {
    match role {
        PinRole::Into(wire) => Some(wire.to),
        _ => None,
    }
}

/// Whether `wire` brings a Signal, which goes to a value input of a Synapse, by the `nib` of its piece.
pub(super) fn is_signal(wire: &Wire, nib: Nib) -> bool {
    matches!((wire.to.port, nib), (Port::Pin(_), Nib::Value(_)))
}
