//! Nodes taken with Copy, to be pasted in any Vizlet (D97, Refactor 42b).
//!
//! The device Signals wired into them come along: a device's node is added where there is none yet. An Engram, a
//! Kinesis, a Glia or a plugin that was not copied stays behind. What the Vizlet showed of them it shows of the copies too.

use starvizion_model::{
    DeviceIdentity, Endpoint, FormerDevice, Graph, GraphPosition, Library, NeuroNode, Node, NodeId,
    NodeKind, Part, Port, Replacement, Vizlet, VizletId, Wire,
};

use super::duplicate::{Copies, Originals, free_step, keep_the_last};
use super::{Edits, add_part, synapse_at};
use crate::devices;
use crate::graph_view::place_layer;
use crate::signal_table::SignalTable;
use crate::synapse_rows;

/// How far left of the copies the node of a device goes that is not as wide as it was made.
const DEVICE_WIDTH: f32 = 300.0;
/// How far right of their corner a copy reaches that is not as wide as it was made: a Synapse, the widest.
const NODE_WIDTH: f32 = 330.0;
/// The room between nodes, their frames included.
const GAP: f32 = 40.0;

/// Nodes as they were when they were copied.
pub(super) struct LooseNodes {
    /// The Vizlet they are of.
    vizlet: VizletId,
    /// They and the devices wired into them.
    graph: Graph,
    nodes: Vec<NodeId>,
    originals: Originals,
    /// The devices that Vizlet had, which tell whether one is known by its port only.
    on_graph: Vec<DeviceIdentity>,
    shown: Shown,
}

/// What the Vizlet showed of the nodes.
#[derive(Default)]
struct Shown {
    /// Those whose drawings it showed, the one in front first.
    drawings: Vec<NodeId>,
    /// The name of the NeuroNode the first of them went into.
    neuronode: String,
}

impl LooseNodes {
    /// `nodes` of `vizlet`, which [`super::duplicate::can_duplicate`] allows.
    pub(super) fn of(vizlet: &Vizlet, nodes: &[NodeId], library: &Library) -> LooseNodes {
        let whole = &vizlet.graph;
        let feeds = |node| {
            let mut wires = whole.wires().iter();
            whole.device(node).is_some()
                && wires.any(|wire| wire.from.node == node && nodes.contains(&wire.to.node))
        };
        let without_devices = whole.only(|node| nodes.contains(&node));
        LooseNodes {
            vizlet: vizlet.id(),
            graph: whole.only(|node| nodes.contains(&node) || feeds(node)),
            nodes: nodes.to_vec(),
            originals: Originals::of(&without_devices, nodes, library),
            on_graph: whole.device_identities(),
            shown: Shown::of(whole, nodes, library),
        }
    }

    /// The names of the nodes of `graph`, where they were copied, that go into them and are not copied.
    pub(super) fn left_behind(&self, graph: &Graph, library: &Library) -> Vec<String> {
        let mut left = Vec::new();
        for wire in graph.wires() {
            let from = wire.from.node;
            let stays = !self.nodes.contains(&from) && graph.device(from).is_none();
            let name = graph.label(from, library);
            if stays && self.nodes.contains(&wire.to.node) && !left.contains(&name) {
                left.push(name);
            }
        }
        left
    }

    /// Puts copies on the graph of `vizlet`, laid out as they were with the top left corner at `at` or just beside
    /// it. Returns what changed, already in the library, and the copies without what was added for them.
    pub(super) fn put(
        &self,
        vizlet: &mut Vizlet,
        at: GraphPosition,
        (library, table): (&mut Library, &SignalTable),
    ) -> (Edits, Vec<NodeId>) {
        let is_same_vizlet = vizlet.id() == self.vizlet;
        let size = synapse_rows::vizlet_size(vizlet.window.size);
        let graph = &mut vizlet.graph;
        let corner = self.corner();
        let to = |at: GraphPosition, node: GraphPosition| GraphPosition {
            x: node.x + at.x - corner.x,
            y: node.y + at.y - corner.y,
        };
        let places: Vec<GraphPosition> =
            (self.copied()).map(|node| to(at, node.position)).collect();
        let at = beside(at, free_step(graph, &places, 0.0));

        let mut copies = (self.originals).copy_to(graph, |node| to(at, node), library);
        self.wire_devices(graph, (&mut copies, at), (library, table));
        let mut waiting = self.shown.drawings.clone();
        if is_same_vizlet {
            for &node in &self.nodes {
                if self.draw_like_original(graph, node, &mut copies, library) {
                    waiting.retain(|&other| other != node);
                }
            }
            copies.draw_beside(graph, library, size);
        }
        self.draw_in_front(graph, (&waiting, at), &mut copies, library);
        keep_the_last(&mut copies.edits.items);
        let nodes = copies.of.iter().map(|&(_, copy)| copy).collect();
        (copies.edits, nodes)
    }

    fn copied(&self) -> impl Iterator<Item = &Node> {
        self.nodes.iter().filter_map(|&node| self.graph.node(node))
    }

    /// The top left corner of them all.
    fn corner(&self) -> GraphPosition {
        let corner = GraphPosition {
            x: f32::INFINITY,
            y: f32::INFINITY,
        };
        self.copied().fold(corner, |corner, node| GraphPosition {
            x: corner.x.min(node.position.x),
            y: corner.y.min(node.position.y),
        })
    }

    /// Wires the Signals that went into the originals into the copies, whose corner is `at`.
    fn wire_devices(
        &self,
        graph: &mut Graph,
        (copies, mut at): (&mut Copies, GraphPosition),
        (library, table): (&mut Library, &SignalTable),
    ) {
        for original in self.graph.nodes() {
            let NodeKind::Device(device) = &original.kind else {
                continue;
            };
            let wires = self.graph.wires().iter();
            let wires: Vec<Wire> = (wires.filter(|wire| wire.from.node == original.id))
                .copied()
                .collect();
            let (node, as_now) = if let Some(found) = self.node_there(graph, original, table) {
                found
            } else {
                at.x -= original.size.width.unwrap_or(DEVICE_WIDTH) + GAP;
                let place = beside(at, free_step(graph, &[at], 0.0));
                let kind = NodeKind::Device(graph.with_former_of(&self.graph, device));
                let node = match graph.add_node(kind, place, library) {
                    Ok(node) => node,
                    Err(error) => {
                        copies.edits.refused = Some(error.to_string());
                        continue;
                    }
                };
                (graph.show_like(node, original)).expect("it was just added");
                (node, false)
            };
            if let Some(there) = graph.device_mut(node) {
                // WHY: a device StarVizion does not know has its names only on its nodes.
                for name in &device.signals {
                    if there.signal_name(name.kind, name.number).is_none() {
                        there.signals.push(name.clone());
                    }
                }
            }
            for wire in wires {
                // WHY: a node that could not be copied was refused already.
                let Some(copy) = copies.copy_of(wire.to.node) else {
                    continue;
                };
                let from = if as_now {
                    self.graph.current(wire.from)
                } else {
                    wire.from
                };
                let to = Endpoint {
                    node: copy,
                    ..wire.to
                };
                let result = graph.connect(Endpoint { node, ..from }, to, library);
                copies.edits.merge(Edits::from_result(result));
            }
        }
    }

    /// The node `graph` has already for the device at `original`, and whether its Signals are wired as they are
    /// matched now (D65). `None` if a node of its own is to be added, also where a Signal is still to match: only
    /// there can it be matched.
    fn node_there(
        &self,
        graph: &Graph,
        original: &Node,
        table: &SignalTable,
    ) -> Option<(NodeId, bool)> {
        let device = &self.graph.device(original.id)?.device;
        let former = former_devices(&self.graph, original.id);
        let ids = || graph.nodes().iter().map(|node| node.id);
        let has = |node, is_it: &dyn Fn(&DeviceIdentity) -> bool| {
            graph.device(node).is_some_and(|there| is_it(&there.device))
        };
        let is_alike = |&node: &NodeId| {
            has(node, &|there| there == device) && former_devices(graph, node) == former
        };
        // WHY: a device can have several nodes, and in its own Vizlet the copy goes on the one the original is on.
        if let Some(node) = [original.id].into_iter().chain(ids()).find(is_alike) {
            return Some((node, false));
        }
        let mut wires = self.graph.wires().iter();
        let is_matched = wires.all(|wire| {
            wire.from.node != original.id
                || matches!(self.graph.current(wire.from).port, Port::Signal(..))
        });
        if !is_matched {
            return None;
        }
        let same = ids().find(|&node| has(node, &|there| there.is_same_device(device)));
        let node = same.or_else(|| {
            // WHY: of two alike sticks that only their ports tell apart, the other one is not this one.
            let by_port = device.needs_its_port(&self.on_graph);
            (!by_port).then(|| devices::node_of(graph, device, table))?
        });
        Some((node?, true))
    }

    /// Lets the copy of `node`, in the Vizlet it was copied in, draw where the original's drawing goes, just in front
    /// of it. Returns whether that goes anywhere.
    fn draw_like_original(
        &self,
        graph: &mut Graph,
        node: NodeId,
        copies: &mut Copies,
        library: &mut Library,
    ) -> bool {
        let kind = |graph: &Graph| graph.node(node).map(|node| node.kind.clone());
        let Some(copy) = copies.copy_of(node) else {
            return false;
        };
        // WHY: the original may be gone, and after Undo another node can have its number.
        if kind(graph) != kind(&self.graph) {
            return false;
        }
        let is_synapse = matches!(kind(graph), Some(NodeKind::Synapse(_)));
        let goes = |wire: &&Wire| {
            let into = graph.node(wire.to.node).map(|node| &node.kind);
            let is_drawn = match into {
                Some(NodeKind::NeuroNode(_)) => true,
                // WHY: an Engram stays out of a Synapse that is not copied.
                Some(NodeKind::Synapse(_)) => is_synapse && !self.nodes.contains(&wire.to.node),
                _ => false,
            };
            wire.from.node == node && is_drawn
        };
        let wires: Vec<Wire> = graph.wires().iter().filter(goes).copied().collect();
        for &wire in &wires {
            copies.draw_like(graph, (copy, wire), library);
        }
        !wires.is_empty()
    }

    /// Puts the drawings of the copies of `originals`, the front one first, in front in the front NeuroNode the Vizlet
    /// shows, or in a new one right of the copies, whose corner is `at`.
    fn draw_in_front(
        &self,
        graph: &mut Graph,
        (originals, at): (&[NodeId], GraphPosition),
        copies: &mut Copies,
        library: &mut Library,
    ) {
        let drawings = originals.iter().filter_map(|&node| copies.copy_of(node));
        let drawings: Vec<NodeId> = drawings.collect();
        if drawings.is_empty() {
            return;
        }
        let mut layers = graph.layers().iter().copied();
        let front = layers.find(|&layer| is_shown(graph, layer, library));
        let Some(list) = front.or_else(|| self.add_neuronode(graph, at, copies, library)) else {
            return;
        };
        for node in drawings.into_iter().rev() {
            let port = Port::Fixed;
            let from = Endpoint { node, port };
            let result = graph.connect(from, Endpoint { node: list, port }, library);
            copies.edits.merge(Edits::from_result(result));
            graph.move_drawing(list, from, 0);
        }
    }

    /// Adds a NeuroNode called as the original's and plugs it into the Vizlet, in front.
    fn add_neuronode(
        &self,
        graph: &mut Graph,
        at: GraphPosition,
        copies: &mut Copies,
        library: &mut Library,
    ) -> Option<NodeId> {
        let corner = self.corner();
        let right =
            |node: &Node| node.position.x - corner.x + node.size.width.unwrap_or(NODE_WIDTH);
        let place = GraphPosition {
            x: at.x + self.copied().map(right).fold(0.0, f32::max) + GAP,
            y: at.y,
        };
        let place = beside(place, free_step(graph, &[place], 0.0));
        let part = Part::NeuroNode(NeuroNode::new(&self.shown.neuronode));
        let (edits, node) = add_part(graph, &part, place, library);
        copies.edits.merge(edits);
        let plugged = place_layer(graph, node?, 0, library);
        copies.edits.merge(Edits::from_result(plugged));
        node
    }
}

impl Shown {
    fn of(graph: &Graph, nodes: &[NodeId], library: &Library) -> Shown {
        let mut shown = Shown::default();
        let layers = graph.layers().iter().copied();
        for layer in layers.filter(|&layer| is_shown(graph, layer, library)) {
            shown.add_layer(graph, (layer, nodes), library);
            if shown.neuronode.is_empty() && !shown.drawings.is_empty() {
                shown.neuronode = graph.label(layer, library);
            }
        }
        shown
    }

    /// Adds those of `nodes` whose drawing goes into the NeuroNode at `layer`, straight or, for a Synapse, through
    /// others that are not among them.
    fn add_layer(&mut self, graph: &Graph, (layer, nodes): (NodeId, &[NodeId]), library: &Library) {
        let feeds_one = |node| {
            let mut wires = graph.wires().iter();
            wires.any(|wire| wire.from.node == node && nodes.contains(&wire.to.node))
        };
        let straight = graph.drawings(layer).map(|drawing| (drawing.node, true));
        let mut waiting: Vec<(NodeId, bool)> = straight.collect();
        waiting.reverse();
        let mut seen = Vec::new();
        while let Some((node, is_straight)) = waiting.pop() {
            let is_out = is_straight || !feeds_one(node);
            if is_out && nodes.contains(&node) && !self.drawings.contains(&node) {
                self.drawings.push(node);
            }
            if seen.contains(&node) {
                continue;
            }
            seen.push(node);
            let into = synapses_into(graph, node, library).into_iter().rev();
            waiting.extend(into.map(|synapse| (synapse, false)));
        }
    }
}

/// The Synapses whose drawings go into the Synapse at `node`, the front one first; none into another node.
fn synapses_into(graph: &Graph, node: NodeId, library: &Library) -> Vec<NodeId> {
    let Some(synapse) = synapse_at(graph, library, node) else {
        return Vec::new();
    };
    let from = |&pin| {
        let port = Port::Pin(pin);
        let mut wires = graph.wires().iter();
        let wire = wires.find(|wire| wire.to == Endpoint { node, port })?;
        synapse_at(graph, library, wire.from.node).map(|_| wire.from.node)
    };
    synapse.objects().iter().filter_map(from).collect()
}

/// Whether the NeuroNode at `node` is switched on.
fn is_shown(graph: &Graph, node: NodeId, library: &Library) -> bool {
    match graph.node(node).map(|node| &node.kind) {
        Some(NodeKind::NeuroNode(id)) => library.neuronode(*id).is_some_and(|one| one.shown),
        _ => false,
    }
}

fn former_devices(graph: &Graph, node: NodeId) -> Option<&[FormerDevice]> {
    graph.replacement(node).map(Replacement::devices)
}

fn beside(at: GraphPosition, by: f32) -> GraphPosition {
    GraphPosition {
        x: at.x + by,
        y: at.y + by,
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU16;

    use eframe::egui::vec2;
    use starvizion_model::{DeviceNode, Glia, Item, Synapse};

    use super::super::copy_paste::tests::find;
    use super::super::cortex_box::tests::Closed;
    use super::super::tests::{Bench, axis_of, stick, synapse};
    use super::super::{NewNode, new_part};
    use super::*;
    use crate::graph_view::Source;

    const ELSEWHERE: GraphPosition = GraphPosition { x: 0.0, y: -900.0 };

    fn fixed(node: NodeId) -> Endpoint {
        let port = Port::Fixed;
        Endpoint { node, port }
    }

    /// The bench's Synapse with its Engram, a Kinesis, a Glia and two axes of the stick, drawn into the NeuroNode
    /// "Front", which the Vizlet shows.
    struct Loose {
        bench: Bench,
        synapse: NodeId,
        engram: NodeId,
        kinesis: NodeId,
        glia: NodeId,
        neuronode: NodeId,
        /// Another Synapse, plugged in nowhere.
        second: NodeId,
        stick: NodeId,
    }

    impl Loose {
        fn new() -> Loose {
            let Closed {
                mut bench,
                id,
                synapse,
                neuronode,
                second,
                stick,
                ..
            } = Closed::new();
            let (graph, library) = (&mut bench.document.vizlet.graph, &mut bench.library);
            graph.ungroup(id);
            let NodeKind::NeuroNode(item) = graph.node(neuronode).unwrap().kind else {
                panic!("not a NeuroNode");
            };
            let mut front = library.neuronode(item).unwrap().clone();
            front.name = "Front".to_owned();
            library.insert_neuronode(front);
            let glia = Part::Glia(Glia::new("Soft"));
            let (_, glia) = add_part(graph, &glia, ELSEWHERE, library);
            let glia = glia.unwrap();
            let port = Port::Glia;
            let to = Endpoint {
                node: synapse,
                port,
            };
            graph.connect(fixed(glia), to, library).unwrap();
            graph.set_layers(vec![neuronode], library).unwrap();
            let is_engram = |node: &&Node| matches!(node.kind, NodeKind::Engram(_));
            let engram = graph.nodes().iter().find(is_engram).unwrap().id;
            let kinesis = graph.kinesis_on(synapse).unwrap();
            for _ in 0..3 {
                bench.frame(Vec::new());
            }
            Loose {
                bench,
                synapse,
                engram,
                kinesis,
                glia,
                neuronode,
                second,
                stick,
            }
        }

        fn all(&self) -> [NodeId; 4] {
            [self.synapse, self.engram, self.kinesis, self.glia]
        }

        fn graph(&mut self) -> (&mut Graph, &mut Library) {
            let Bench {
                document, library, ..
            } = &mut self.bench;
            (&mut document.vizlet.graph, library)
        }

        /// Draws until nothing changes size: egui draws a frame twice where something does, and the bench keeps the
        /// edits of the last.
        fn settle(&mut self) {
            for _ in 0..3 {
                self.bench.frame(Vec::new());
            }
        }

        /// Copies `nodes`. Returns the text for the system's clipboard.
        fn copy(&mut self, nodes: &[NodeId]) -> String {
            let sources: Vec<Source> = nodes.iter().copied().map(Source::Node).collect();
            let (refused, text) = self.bench.ctrl_c(&sources);
            assert_eq!(refused, None);
            text.expect("it was copied")
        }

        /// Pastes `text`. Returns the copies, which are selected.
        fn paste(&mut self, text: &str) -> (Edits, Vec<NodeId>) {
            let edits = self.bench.ctrl_v(text);
            assert_eq!(edits.refused, None);
            let node = |source| match source {
                Source::Node(node) => node,
                _ => panic!("not a node"),
            };
            let picked = self.bench.document.selected.all().into_iter();
            (edits, picked.map(node).collect())
        }

        fn wires_into(&self, node: NodeId) -> Vec<(Endpoint, Port)> {
            let wires = self.bench.graph().wires().iter();
            let wires = wires.filter(|wire| wire.to.node == node);
            wires.map(|wire| (wire.from, wire.to.port)).collect()
        }

        /// Puts another stick in the place of the one there.
        fn change_stick(&mut self) {
            let mine = DeviceIdentity::new(0x3344, 0x0194, Some("M1"), "mine");
            let mine = DeviceNode::new(mine, "Mine", 6, 0);
            let node = self.stick;
            self.graph().0.change_device(node, &mine);
        }
    }

    fn devices(graph: &Graph) -> Vec<NodeId> {
        let nodes = graph.nodes().iter().map(|node| node.id);
        nodes.filter(|&id| graph.device(id).is_some()).collect()
    }

    fn drawings(graph: &Graph, list: NodeId) -> Vec<NodeId> {
        graph.drawings(list).map(|drawing| drawing.node).collect()
    }

    #[test]
    fn in_an_empty_vizlet_the_copies_have_all_they_had_with_the_stick_and_a_neuronode() {
        let mut loose = Loose::new();
        let nodes = loose.all();
        let axes = loose.wires_into(loose.synapse);
        let offset = |graph: &Graph, a: NodeId, b: NodeId| {
            let [a, b] = [a, b].map(|id| graph.node(id).unwrap().position);
            vec2(b.x - a.x, b.y - a.y)
        };
        let apart = offset(loose.bench.graph(), nodes[0], nodes[1]);
        let before: Vec<Part> = nodes
            .map(|id| {
                let kind = &loose.bench.graph().node(id).unwrap().kind;
                loose.bench.library.part(kind).unwrap()
            })
            .to_vec();
        let text = loose.copy(&nodes);
        assert!(text.starts_with("StarVizion nodes: "), "{text}");
        let first = loose.bench.other_vizlet();
        let (edits, copies) = loose.paste(&text);
        assert_eq!(edits.hint, None, "nothing stayed behind");

        let graph = loose.bench.graph();
        assert_eq!((graph.nodes().len(), copies.len()), (6, 4));
        let moved = offset(graph, copies[0], copies[1]) - apart;
        assert!(moved.length() < 0.1, "laid out as they were");
        for (part, &copy) in before.iter().zip(&copies) {
            let now = (loose.bench.library).part(&graph.node(copy).unwrap().kind);
            let now = now.unwrap();
            assert_eq!(now.name(), part.name());
            assert_ne!(now, *part, "an id of its own");
        }
        let [stick] = devices(graph)[..] else {
            panic!("one stick")
        };
        let wires = loose.wires_into(copies[0]);
        assert_eq!(wires.len(), axes.len());
        for number in [1, 2] {
            let from = axis_of(stick, number);
            let port = axes.iter().find(|(end, _)| end.port == from.port);
            assert!(wires.contains(&(from, port.unwrap().1)));
        }
        let [list] = graph.layers() else {
            panic!("one NeuroNode is plugged in")
        };
        assert_eq!(graph.label(*list, &loose.bench.library), "Front");
        assert_eq!(drawings(graph, *list), [copies[0]]);

        // Changing the copies changes nothing in the first Vizlet.
        let original = loose.bench.library.whole_vizlet(first).unwrap();
        let mut changed = synapse(&loose.bench, copies[0]).clone();
        let slots = changed.slots.clone();
        let had = synapse_of(&original.vizlet.graph, loose.synapse, &loose.bench.library);
        assert_eq!(slots, had.slots, "every row and formula");
        changed.slots.set_formula("PositionX", Some("1"));
        loose.bench.library.insert_synapse(changed);
        loose.graph().0.remove_node(copies[1]).unwrap();
        loose.bench.frame(Vec::new());
        let now = loose.bench.library.whole_vizlet(first).unwrap();
        assert_eq!(now, original);
    }

    fn synapse_of<'a>(graph: &Graph, node: NodeId, library: &'a Library) -> &'a Synapse {
        synapse_at(graph, library, node).unwrap()
    }

    #[test]
    fn a_vizlet_that_has_the_stick_gets_no_second_node_of_it() {
        let mut loose = Loose::new();
        let text = loose.copy(&loose.all());
        loose.bench.other_vizlet();
        let there = loose.bench.stick_node();
        let (_, first) = loose.paste(&text);
        let (_, second) = loose.paste(&text);
        assert_eq!(devices(loose.bench.graph()), [there]);
        for copy in [first[0], second[0]] {
            let from = loose.wires_into(copy);
            for number in [1, 2] {
                let axis = axis_of(there, number);
                assert!(from.iter().any(|(end, _)| *end == axis));
            }
        }
        let at = |node| loose.bench.graph().node(node).unwrap().position;
        assert_ne!(at(first[0]), at(second[0]));
    }

    #[test]
    fn of_two_alike_sticks_told_apart_by_their_ports_only_the_right_one_is_used() {
        let mut loose = Loose::new();
        let other = DeviceIdentity::new(0x231d, 0x0200, None, "/dev/input/b");
        let other = NodeKind::Device(DeviceNode::new(other, "Gladiator", 6, 12));
        let (graph, library) = loose.graph();
        graph.add_node(other.clone(), ELSEWHERE, library).unwrap();
        loose.bench.frame(Vec::new());
        let text = loose.copy(&loose.all());
        loose.bench.other_vizlet();
        let (graph, library) = loose.graph();
        let wrong = graph.add_node(other, ELSEWHERE, library).unwrap();
        let (_, copies) = loose.paste(&text);
        let graph = loose.bench.graph();
        let sticks = devices(graph);
        assert_eq!(sticks.len(), 2);
        let right = sticks.into_iter().find(|&node| node != wrong).unwrap();
        assert_eq!(graph.device(right).unwrap().device, stick().device);
        let from = loose.wires_into(copies[0]);
        assert!(from.iter().any(|(end, _)| end.node == right));
        assert!(from.iter().all(|(end, _)| end.node != wrong));
    }

    #[test]
    fn a_matched_signal_goes_on_the_new_stick_and_one_to_match_brings_its_own_node_once() {
        let mut loose = Loose::new();
        loose.change_stick();
        let stick = loose.stick;
        let mine = loose.bench.graph().device(stick).unwrap().clone();
        let lines = loose.bench.graph().lines_to_match(stick);
        let ids: Vec<_> = lines.iter().map(|(_, line)| line.id).collect();
        loose.graph().0.set_match(stick, ids[0], NonZeroU16::new(5));
        loose.bench.frame(Vec::new());
        let matched = loose.copy(&loose.all());

        loose.bench.other_vizlet();
        let plain = DeviceNode::new(mine.device.clone(), "Mine", 6, 0);
        let (graph, library) = loose.graph();
        let kind = NodeKind::Device(plain.clone());
        let there = graph.add_node(kind, ELSEWHERE, library).unwrap();
        let (_, copies) = loose.paste(&matched);
        assert_eq!(devices(loose.bench.graph()), [there], "all are matched");
        let from = loose.wires_into(copies[0]);
        for number in [2, 5] {
            let axis = axis_of(there, number);
            assert!(from.iter().any(|(end, _)| *end == axis), "{from:?}");
        }

        let mut loose = Loose::new();
        loose.change_stick();
        loose.graph().0.set_match(stick, ids[0], None);
        loose.bench.frame(Vec::new());
        let to_match = loose.copy(&loose.all());
        loose.bench.other_vizlet();
        let (graph, library) = loose.graph();
        let kind = NodeKind::Device(plain);
        let there = graph.add_node(kind, ELSEWHERE, library).unwrap();
        for _ in 0..2 {
            loose.paste(&to_match);
        }
        let graph = loose.bench.graph();
        let sticks = devices(graph);
        assert_eq!(sticks.len(), 2, "one more for both copies");
        let own = sticks.into_iter().find(|&node| node != there).unwrap();
        let lines = graph.lines_to_match(own);
        let waiting = lines.iter().filter(|(_, line)| line.now.is_none());
        assert_eq!((lines.len(), waiting.count()), (2, 1));
    }

    #[test]
    fn what_was_drawn_goes_in_front_in_the_front_neuronode_that_is_shown_in_the_same_order() {
        let mut loose = Loose::new();
        let (engram, first, list) = (loose.engram, loose.synapse, loose.neuronode);
        let second = loose.second;
        let (graph, library) = loose.graph();
        // The second Synapse changes the first one's drawing, and the Engram is behind it too, straight.
        let mut changes = synapse_at(graph, library, second).unwrap().clone();
        let port = Port::Pin(changes.add_object());
        library.insert_synapse(changes);
        for from in graph.drawings(list).collect::<Vec<_>>() {
            let to = fixed(list);
            graph.unplug(Wire { from, to });
        }
        let to = Endpoint { node: second, port };
        graph.connect(fixed(first), to, library).unwrap();
        for node in [second, engram] {
            graph.connect(fixed(node), fixed(list), library).unwrap();
        }
        loose.bench.frame(Vec::new());
        let text = loose.copy(&[engram, first]);

        loose.bench.other_vizlet();
        let (graph, library) = loose.graph();
        let mut add = |new| {
            add_part(graph, &new_part(new), ELSEWHERE, library)
                .1
                .unwrap()
        };
        let [hidden, shown, there] =
            [NewNode::NeuroNode, NewNode::NeuroNode, NewNode::Engram].map(&mut add);
        let NodeKind::NeuroNode(item) = graph.node(hidden).unwrap().kind else {
            panic!("not a NeuroNode");
        };
        let mut off = library.neuronode(item).unwrap().clone();
        off.shown = false;
        library.insert_neuronode(off);
        graph.connect(fixed(there), fixed(shown), library).unwrap();
        graph.set_layers(vec![hidden, shown], library).unwrap();
        loose.settle();
        let (edits, copies) = loose.paste(&text);
        let graph = loose.bench.graph();
        assert_eq!(graph.layers(), [hidden, shown]);
        assert_eq!(drawings(graph, hidden), []);
        assert_eq!(drawings(graph, shown), [copies[1], copies[0], there]);
        let hint = edits.hint.unwrap();
        assert!(
            hint.starts_with("pasted without what was plugged in"),
            "{hint}"
        );
    }

    #[test]
    fn what_was_not_drawn_is_plugged_in_nowhere_and_no_neuronode_is_made() {
        let mut loose = Loose::new();
        let nodes = [loose.second, loose.engram, loose.kinesis];
        let text = loose.copy(&nodes);
        loose.bench.other_vizlet();
        let (edits, copies) = loose.paste(&text);
        assert_eq!((edits.hint, copies.len()), (None, 3));
        let graph = loose.bench.graph();
        assert_eq!(graph.nodes().len(), 3);
        assert!(graph.wires().is_empty() && graph.layers().is_empty());
    }

    #[test]
    fn what_was_plugged_in_and_not_copied_stays_behind_and_is_named_with_its_rows() {
        let mut loose = Loose::new();
        let (engram, kinesis) = (loose.engram, loose.kinesis);
        let library = &loose.bench.library;
        let names = [kinesis, loose.glia].map(|node| loose.bench.graph().label(node, library));
        let text = loose.copy(&[loose.synapse, engram]);
        for other in [true, false] {
            if other {
                loose.bench.other_vizlet();
            }
            let (edits, copies) = loose.paste(&text);
            let hint = edits.hint.unwrap();
            assert!(
                hint.contains(&names[0]) && hint.ends_with(&names[1]),
                "{hint}"
            );
            let after = synapse(&loose.bench, copies[0]);
            assert!(after.slots.rows.is_empty(), "a Kinesis had both");
            let saved: Vec<&Synapse> = (edits.items.iter())
                .filter_map(|item| match item {
                    Item::Synapse(synapse) => Some(synapse),
                    _ => None,
                })
                .collect();
            assert_eq!(saved, [after], "as it is last");
        }
    }

    #[test]
    fn in_its_own_vizlet_a_copy_draws_just_in_front_of_the_original_and_beside_it() {
        let mut loose = Loose::new();
        let (first, list) = (loose.synapse, loose.neuronode);
        // WHY: a row that a Signal drives is not moved.
        for (from, port) in loose.wires_into(first) {
            if from.node == loose.stick {
                let to = Endpoint { node: first, port };
                loose.graph().0.unplug(Wire { from, to });
            }
        }
        let mut plain = synapse(&loose.bench, first).clone();
        for field in ["PositionX", "PositionY"] {
            plain.slots.set_formula(field, None);
        }
        plain.slots.rows.clear();
        loose.bench.library.insert_synapse(plain);
        loose.bench.frame(Vec::new());
        let nodes = loose.bench.graph().nodes().len();
        let text = loose.copy(&loose.all());
        let (edits, copies) = loose.paste(&text);
        assert_eq!(edits.hint, None);
        let graph = loose.bench.graph();
        assert_eq!(graph.nodes().len(), nodes + 4, "no stick and no NeuroNode");
        assert_eq!(drawings(graph, list), [copies[0], first]);
        let formula = |node| synapse(&loose.bench, node).slots.formula("PositionX");
        assert!(formula(copies[0]).is_some() && formula(first).is_none());

        // With the original gone, it goes in front.
        loose.graph().0.remove_node(first).unwrap();
        let (_, again) = loose.paste(&text);
        let graph = loose.bench.graph();
        assert_eq!(drawings(graph, list), [again[0], copies[0]]);
    }

    #[test]
    fn a_device_that_feeds_nothing_copied_is_said_to_stay() {
        let mut loose = Loose::new();
        for (node, said) in [(loose.second, true), (loose.synapse, false)] {
            loose.bench.document.selected.pick(None);
            let sources = [loose.stick, node, loose.neuronode].map(Source::Node);
            loose.bench.document.select_all(sources);
            let edits = loose.bench.frame(vec![eframe::egui::Event::Copy]);
            assert_eq!(edits.hint.is_some(), said, "{:?}", edits.hint);
        }
    }

    #[test]
    fn the_menu_of_a_selected_node_copies_all_that_are_and_of_another_that_one() {
        for (with_engram, count) in [(true, 2), (false, 1)] {
            // WHY: what the first round pastes would lie where the second one clicks.
            let mut loose = Loose::new();
            let engram = loose.engram;
            let selected = [Some(loose.second), with_engram.then_some(engram)];
            loose.bench.document.selected.pick(None);
            let sources = selected.into_iter().flatten().map(Source::Node);
            loose.bench.document.select_all(sources);
            loose.settle();
            let source = Source::Node(engram);
            let rect =
                super::super::tests::node_rect(&loose.bench.context, &loose.bench.document, source);
            let at = rect.right_top() + vec2(-60.0, 12.0);
            let texts = loose.bench.right_click(at);
            let copy = find(&texts, "Copy").expect("it is in the menu");
            loose.bench.click_screen(copy);
            loose.settle();
            let before = loose.bench.graph().nodes().len();
            let texts = loose.bench.right_click(eframe::egui::pos2(40.0, 740.0));
            loose.bench.click_screen(find(&texts, "Paste").unwrap());
            loose.bench.frame(Vec::new());
            assert_eq!(loose.bench.graph().nodes().len(), before + count);
        }
    }
}
