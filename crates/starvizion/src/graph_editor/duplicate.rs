//! Duplicate (Refactor 38): copies of nodes and of Cortexes (34c), beside them on the same graph and wired as they are.
//! A copy has an id of its own, so changing one never changes the other (D44). Pasting (`copy_paste.rs`,
//! `loose_nodes.rs`) copies nodes in the same way.
//!
//! Asked for with Ctrl+D, with a right-click on a node or a Cortex, or in Selected Node. The menu of that right-click
//! is here too, with Copy and Save to Library under Duplicate.

use eframe::egui::{self, Key, Modifiers, Ui};
use starvizion_model::{
    Cortex, CortexId, Endpoint, Graph, GraphPosition, Item, Library, Node, NodeId, NodeKind, Part,
    Port, Synapse, Wire,
};
use starvizion_starcalc::{VizletSize, rename_copied};

use super::{Document, DrawnIn, Edits, ToSave, Viewer, add_part, cortex, synapse_at};
use crate::graph_view::{Kind, Source};
use crate::{multiplier, synapse_rows};

/// How far a copy lies from its original on the graph, right and down: the original's title still shows.
const BESIDE: f32 = 40.0;
/// How far what a copied Synapse draws is moved in the Vizlet, in logical pixels, right and down.
const SHIFT: f64 = 20.0;
const KEYS: &str = "Ctrl+D";
const HELP: &str = "A copy with the same settings, wired in the same way (Ctrl+D)";
/// What saving a node is called, in its menu and in Selected Node.
pub(super) const SAVE_TO_LIBRARY: &str = "Save to Library";
const NOT_THESE: &str = "a device, a NeuroNode and the Vizlet cannot be duplicated";

/// Whether a node can be duplicated: an Engram, a Synapse, a Kinesis, a Glia or a plugin's node.
///
/// WHY: a NeuroNode is only a name, and a copy of it would draw everything twice. A second node of a device
/// comes from Input sources.
pub(super) fn can_duplicate(node: &NodeKind) -> bool {
    !matches!(node, NodeKind::Device(_) | NodeKind::NeuroNode(_))
}

/// The Duplicate button of Selected Node. Returns whether it was clicked.
pub(super) fn button(ui: &mut Ui) -> bool {
    ui.button("Duplicate").on_hover_text(HELP).clicked()
}

/// Nodes to be copied, as they are on their graph and with what they refer to.
pub(super) struct Originals {
    graph: Graph,
    nodes: Vec<Original>,
}

struct Original {
    node: Node,
    /// `None` for a device, whose node holds all of it.
    part: Option<Part>,
    /// What the Multiplier box of a Synapse calls its Engrams.
    box_names: Vec<String>,
}

/// What came of copying them.
pub(super) struct Copies {
    pub(super) edits: Edits,
    /// Each original with its copy.
    pub(super) of: Vec<(NodeId, NodeId)>,
    /// The copied Synapses whose drawing now goes where the original's goes, and not only into another copy.
    drawn: Vec<NodeId>,
}

impl Originals {
    pub(super) fn of(graph: &Graph, nodes: &[NodeId], library: &Library) -> Originals {
        let nodes = nodes.iter().filter_map(|&id| graph.node(id));
        let original = |node: &Node| Original {
            node: node.clone(),
            part: library.part(&node.kind),
            box_names: box_names(graph, node.id, library),
        };
        Originals {
            nodes: nodes.map(original).collect(),
            graph: graph.clone(),
        }
    }

    /// Puts a copy of each on `graph`, its own or another, at what `place` gives for the place of the original.
    ///
    /// What goes into an original goes into its copy, from the other copy where that was copied too. The drawing
    /// of a copied Synapse goes where the original's goes, just in front of it.
    pub(super) fn copy_to(
        &self,
        graph: &mut Graph,
        place: impl Fn(GraphPosition) -> GraphPosition,
        library: &mut Library,
    ) -> Copies {
        let mut copies = Copies {
            edits: Edits::default(),
            of: Vec::new(),
            drawn: Vec::new(),
        };
        for original in &self.nodes {
            let at = place(original.node.position);
            let (added, copy) = self.add_copy(graph, original, at, library);
            copies.edits.merge(added);
            if let Some(copy) = copy {
                (graph.show_like(copy, &original.node)).expect("it was just added");
                copies.of.push((original.node.id, copy));
            }
        }
        copies.wire(graph, self.graph.wires(), library);
        for original in &self.nodes {
            let Some(copy) = copies.copy_of(original.node.id) else {
                continue;
            };
            if let Some(synapse) = follow_names(graph, (&original.box_names, copy), library) {
                copies.edits.items.push(Item::Synapse(synapse));
            }
        }
        copies
    }

    fn add_copy(
        &self,
        graph: &mut Graph,
        original: &Original,
        at: GraphPosition,
        library: &mut Library,
    ) -> (Edits, Option<NodeId>) {
        if let NodeKind::Device(device) = &original.node.kind {
            let device = graph.with_former_of(&self.graph, device);
            let added = graph.add_node(NodeKind::Device(device), at, library);
            let node = added.as_ref().ok().copied();
            return (Edits::from_result(added.map(|_| ())), node);
        }
        match &original.part {
            Some(part) => add_part(graph, part, at, library),
            None => (Edits::default(), None),
        }
    }
}

impl Copies {
    pub(super) fn copy_of(&self, node: NodeId) -> Option<NodeId> {
        let mut copies = self.of.iter();
        copies
            .find(|(original, _)| *original == node)
            .map(|(_, copy)| *copy)
    }

    /// Wires each copy as its original is by `wires`.
    fn wire(&mut self, graph: &mut Graph, wires: &[Wire], library: &mut Library) {
        for wire in wires {
            let from_copy = self.copy_of(wire.from.node);
            let from = Endpoint {
                node: from_copy.unwrap_or(wire.from.node),
                ..wire.from
            };
            let is_synapse = |node| {
                let node = graph.node(node).map(|node| &node.kind);
                matches!(node, Some(NodeKind::Synapse(_)))
            };
            let result = if let Some(node) = self.copy_of(wire.to.node) {
                graph.connect(from, Endpoint { node, ..wire.to }, library)
            } else {
                if let Some(copy) = from_copy.filter(|&copy| is_synapse(copy)) {
                    self.draw_like(graph, (copy, *wire), library);
                }
                continue;
            };
            self.edits.merge(Edits::from_result(result));
        }
    }

    /// Lets the drawing of `copy` go where that of its original goes by `wire`, just in front of it.
    pub(super) fn draw_like(
        &mut self,
        graph: &mut Graph,
        (copy, wire): (NodeId, Wire),
        library: &mut Library,
    ) {
        self.drawn.push(copy);
        let from = Endpoint {
            node: copy,
            ..wire.from
        };
        let result = match wire.to.port {
            Port::Pin(_) => draw_into_synapse(graph, (from, wire.to), library, &mut self.edits),
            _ => draw_into_neuronode(graph, (from, wire.from), wire.to, library),
        };
        self.edits.merge(Edits::from_result(result));
    }

    /// Moves what each copy draws a little in a Vizlet of `size`, so that it and the original's can both be seen.
    pub(super) fn draw_beside(&mut self, graph: &Graph, library: &mut Library, size: VizletSize) {
        for &(original, copy) in &self.of {
            if !self.drawn.contains(&copy) {
                continue;
            }
            match synapse_rows::shift(graph, library, copy, SHIFT, size) {
                Some(synapse) => self.edits.items.push(Item::Synapse(synapse)),
                // WHY: pasted without its Kinesis, it is not where the original is.
                None if graph.kinesis_on(original).is_some()
                    != graph.kinesis_on(copy).is_some() => {}
                None => {
                    self.edits.hint = Some(format!(
                        "{} lies exactly on {} in the Vizlet: change where it is to see both",
                        graph.label(copy, library),
                        graph.label(original, library)
                    ));
                }
            }
        }
    }

    /// Puts the copies of what is in `cortex` in a new Cortex like it, closed, with its box at `at`.
    pub(super) fn put_in_cortex(
        &mut self,
        graph: &mut Graph,
        (cortex, at): (&Cortex, GraphPosition),
        library: &Library,
    ) -> Option<CortexId> {
        let members: Vec<NodeId> = (cortex.members().iter())
            .filter_map(|&node| self.copy_of(node))
            .collect();
        if members.is_empty() {
            return None;
        }
        let name = cortex::free_cortex_name(&cortex.name, graph);
        match graph.add_cortex(&name, members, at, library) {
            Ok(id) => {
                graph.close_cortex(id, at);
                graph.resize_cortex(id, cortex.size);
                self.edits.graph_changed = true;
                Some(id)
            }
            Err(error) => {
                self.edits.refused = Some(error.to_string());
                None
            }
        }
    }
}

/// Copies those of `nodes` that can be, and the Cortexes `cortexes` with all that is in them, beside them and wired
/// as they are. Returns what changed, already in the library, each loose original with its copy, and the new Cortexes.
fn duplicate(
    graph: &mut Graph,
    (nodes, cortexes): (&[NodeId], &[CortexId]),
    library: &mut Library,
    size: VizletSize,
) -> (Edits, Vec<(NodeId, NodeId)>, Vec<CortexId>) {
    let cortexes: Vec<Cortex> = (cortexes.iter())
        .filter_map(|&id| graph.cortex(id).cloned())
        .collect();
    let in_one = |node: &NodeId| cortexes.iter().any(|c| c.members().contains(node));
    let loose: Vec<NodeId> = (nodes.iter().copied())
        .filter(|node| !in_one(node))
        .collect();
    let copied: Vec<NodeId> = (loose.iter().copied())
        .filter(|&id| graph.node(id).is_some_and(|node| can_duplicate(&node.kind)))
        .collect();
    let left_out = copied.len() < loose.len();
    let corners: Vec<GraphPosition> = (cortexes.iter())
        .map(|cortex| cortex::corner(graph, cortex))
        .collect();
    let mut places = corners.clone();
    let nodes = copied.iter().filter_map(|&id| graph.node(id));
    places.extend(nodes.map(|node| node.position));
    let by = free_step(graph, &places, BESIDE);
    let place = |at| moved(at, by);

    let mut all = copied.clone();
    all.extend(cortexes.iter().flat_map(Cortex::members));
    let originals = Originals::of(graph, &all, library);
    let mut copies = originals.copy_to(graph, place, library);
    copies.draw_beside(graph, library, size);
    let made = cortexes.iter().zip(corners).filter_map(|(cortex, corner)| {
        copies.put_in_cortex(graph, (cortex, place(corner)), library)
    });
    let made = made.collect();
    if left_out && copies.edits.hint.is_none() {
        copies.edits.hint = Some(NOT_THESE.to_owned());
    }
    keep_the_last(&mut copies.edits.items);
    copies.of.retain(|(original, _)| copied.contains(original));
    (copies.edits, copies.of, made)
}

fn moved(at: GraphPosition, by: f32) -> GraphPosition {
    GraphPosition {
        x: at.x + by,
        y: at.y + by,
    }
}

/// How far right and down of `places` copies go, all as far: `first`, or as much further as it takes for none to lie
/// exactly on a node or on the box of a Cortex.
pub(super) fn free_step(graph: &Graph, places: &[GraphPosition], first: f32) -> f32 {
    let boxes = graph.cortexes().iter().filter(|cortex| !cortex.open);
    let taken: Vec<GraphPosition> = (graph.nodes().iter().map(|node| node.position))
        .chain(boxes.map(|cortex| cortex.closed_position))
        .collect();
    let is_free = |by: f32| {
        let mut places = places.iter().map(|&at| moved(at, by));
        !places.any(|at| taken.iter().any(|&other| is_near(other, at)))
    };
    let mut by = first;
    // WHY: with no more steps than this, some step is free: each thing can be in the way of each original once.
    for _ in 0..taken.len() * places.len() {
        if is_free(by) {
            break;
        }
        by += BESIDE;
    }
    by
}

/// Whether two places are so near that one node would hide the other's title.
fn is_near(a: GraphPosition, b: GraphPosition) -> bool {
    (a.x - b.x).abs() < BESIDE / 2.0 && (a.y - b.y).abs() < BESIDE / 2.0
}

/// Puts the drawing `copy` on the list of the NeuroNode at `list`, just in front of `original`.
fn draw_into_neuronode(
    graph: &mut Graph,
    (copy, original): (Endpoint, Endpoint),
    list: Endpoint,
    library: &Library,
) -> Result<(), starvizion_model::GraphError> {
    graph.connect(copy, list, library)?;
    let place = |of| graph.drawings(list.node).position(|drawing| drawing == of);
    let (now, original) = (place(copy), place(original));
    if let (Some(now), Some(original)) = (now, original) {
        // WHY: taken from above the original, the copy leaves the original one place higher.
        let to = if now < original {
            original - 1
        } else {
            original
        };
        graph.move_drawing(list.node, copy, to);
    }
    Ok(())
}

/// Plugs the drawing `copy` into the Synapse the original's goes into at `original`, just in front of it.
fn draw_into_synapse(
    graph: &mut Graph,
    (copy, original): (Endpoint, Endpoint),
    library: &mut Library,
    edits: &mut Edits,
) -> Result<(), starvizion_model::GraphError> {
    let Port::Pin(below) = original.port else {
        return Ok(());
    };
    let Some(before) = synapse_at(graph, library, original.node).cloned() else {
        return Ok(());
    };
    let mut synapse = before.clone();
    let port = Port::Pin(synapse.add_object_above(below));
    library.insert_synapse(synapse.clone());
    let to = Endpoint { port, ..original };
    if let Err(error) = graph.connect(copy, to, library) {
        library.insert_synapse(before);
        return Err(error);
    }
    edits.items.push(Item::Synapse(synapse));
    Ok(())
}

/// What the Multiplier box of the Synapse at `node` calls its Engrams; nothing for another node.
fn box_names(graph: &Graph, node: NodeId, library: &Library) -> Vec<String> {
    multiplier::box_names(&multiplier::straight_engrams(graph, node, library))
}

/// Calls the Engrams in the Multiplier box of a copied Synapse as they are called there now, in place of `names`: an
/// Engram copied along may have a new name. Returns the Synapse, already in the library, if that changed it.
fn follow_names(
    graph: &Graph,
    (names, copy): (&[String], NodeId),
    library: &mut Library,
) -> Option<Synapse> {
    let mut synapse = synapse_at(graph, library, copy)?.clone();
    let now = box_names(graph, copy, library);
    let renames: Vec<(String, String)> = names.iter().cloned().zip(now).collect();
    synapse.copies.text = rename_copied(&synapse.copies.text, &renames)?;
    library.insert_synapse(synapse.clone());
    Some(synapse)
}

/// Leaves only the last of each item: an earlier one would be saved over it.
pub(super) fn keep_the_last(items: &mut Vec<Item>) {
    let is_same = |a: &Item, b: &Item| match (a, b) {
        (Item::Synapse(a), Item::Synapse(b)) => a.id() == b.id(),
        _ => false,
    };
    let all = std::mem::take(items);
    for (at, item) in all.iter().enumerate() {
        if all[at + 1..].iter().all(|later| !is_same(item, later)) {
            items.push(item.clone());
        }
    }
}

impl Document {
    /// Duplicates what is selected if Ctrl+D was pressed, or what a menu asked for, and selects the copies.
    /// `takes_keys` says whether a key pressed is for this graph.
    pub(super) fn duplicate_asked(
        &mut self,
        ui: &Ui,
        library: &mut Library,
        (asked, takes_keys): (Option<Source>, bool),
    ) -> Edits {
        let pressed = takes_keys
            && !ui.input(|input| input.pointer.any_down())
            && ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::D));
        let selected = self.selected.all();
        let sources = match asked {
            Some(source) if !selected.contains(&source) => vec![source],
            None if !pressed => return Edits::default(),
            _ => selected,
        };
        let (mut nodes, mut cortexes) = (Vec::new(), Vec::new());
        for source in &sources {
            match source {
                Source::Node(node) => nodes.push(*node),
                Source::Cortex(cortex) => cortexes.push(*cortex),
                Source::Vizlet => {}
            }
        }
        if nodes.is_empty() && cortexes.is_empty() {
            return match sources[..] {
                [] => Edits::default(),
                _ => Edits::refused(NOT_THESE.to_owned()),
            };
        }
        ui.ctx().request_repaint();
        let (edits, copies, made) = self.duplicate_all((&nodes, &cortexes), library);
        let copies = copies.into_iter().map(|(_, copy)| Source::Node(copy));
        self.select_all(copies.chain(made.into_iter().map(Source::Cortex)));
        edits
    }

    /// Selects `sources` alone; with none, what is selected stays.
    pub(super) fn select_all(&mut self, sources: impl IntoIterator<Item = Source>) {
        let mut sources = sources.into_iter().peekable();
        if sources.peek().is_some() {
            self.selected.pick(None);
        }
        for source in sources {
            self.selected.add(source);
        }
    }

    /// As [`duplicate`], for nodes on this Vizlet's graph.
    pub(super) fn duplicate(
        &mut self,
        originals: &[NodeId],
        library: &mut Library,
    ) -> (Edits, Vec<(NodeId, NodeId)>) {
        let (edits, copies, _) = self.duplicate_all((originals, &[]), library);
        (edits, copies)
    }

    /// As [`duplicate`], on this Vizlet's graph.
    fn duplicate_all(
        &mut self,
        originals: (&[NodeId], &[CortexId]),
        library: &mut Library,
    ) -> (Edits, Vec<(NodeId, NodeId)>, Vec<CortexId>) {
        let size = synapse_rows::vizlet_size(self.vizlet.window.size);
        duplicate(&mut self.vizlet.graph, originals, library, size)
    }
}

impl Viewer<'_> {
    /// Whether a right-click on a node of this kind opens its menu.
    pub(super) fn has_menu(&self, kind: Kind) -> bool {
        // WHY: a Synapse's own editor shows that Synapse alone.
        matches!(self.drawn_in, DrawnIn::Graph(_))
            && !matches!(kind, Kind::Device | Kind::NeuroNode | Kind::Vizlet)
    }

    /// The menu of the node or the Cortex `source`.
    pub(super) fn menu(&mut self, ui: &mut Ui, source: Source) {
        let duplicate = egui::Button::new("Duplicate").shortcut_text(KEYS);
        if ui.add(duplicate).clicked() {
            self.edits.duplicate = Some(source);
            ui.close();
        }
        let node = match source {
            Source::Node(node) => node,
            Source::Cortex(cortex) => {
                self.copy_in_menu(ui, source);
                if ui.button(SAVE_TO_LIBRARY).clicked()
                    && let DrawnIn::Graph(vizlet) = self.drawn_in
                {
                    self.edits.save = Some(ToSave::Cortex(vizlet, cortex));
                    ui.close();
                }
                return;
            }
            Source::Vizlet => return,
        };
        self.copy_in_menu(ui, source);
        // WHY: only the node clicked, whatever is selected: what is saved is one card with one name.
        if ui.button(SAVE_TO_LIBRARY).clicked()
            && let Some(node) = self.graph.node(node)
        {
            let part = self.library.part(&node.kind);
            self.edits.save = part.map(|part| ToSave::Part(Box::new(part)));
            ui.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Pos2, pos2};
    use starvizion_model::{GraphSize, Section};

    use super::super::tests::{Bench, node_rect, on_header, plug_engram, row, synapse};
    use super::super::{NameField, NewNode};
    use super::*;

    fn fixed(node: NodeId) -> Endpoint {
        Endpoint {
            node,
            port: Port::Fixed,
        }
    }

    /// The bench's first Synapse with its Engram and a Kinesis, drawn into the bench's NeuroNode behind and in
    /// front of the second Synapse's drawing: `[synapse, engram, neuronode, second]`.
    fn drawn() -> (Bench, [NodeId; 4]) {
        let mut bench = Bench::new();
        let nodes = super::super::tests::bench_nodes(&bench);
        let [first, engram, neuronode, second] = nodes;
        plug_engram(&mut bench, first);
        let (graph, library) = (&mut bench.document.vizlet.graph, &mut bench.library);
        let object = Endpoint {
            node: second,
            port: Port::Pin(object_of(graph, library, second)),
        };
        graph.connect(fixed(engram), object, library).unwrap();
        // WHY: clear of the first Synapse, which would take the clicks on it.
        let beside = GraphPosition { x: 60.0, y: -130.0 };
        graph.move_node(engram, beside).unwrap();
        for synapse in [first, second] {
            graph
                .connect(fixed(synapse), fixed(neuronode), library)
                .unwrap();
        }
        for _ in 0..3 {
            bench.frame(Vec::new());
        }
        (bench, nodes)
    }

    fn object_of(graph: &Graph, library: &mut Library, node: NodeId) -> starvizion_model::PinId {
        let mut synapse = synapse_at(graph, library, node).unwrap().clone();
        let object = synapse.add_object();
        library.insert_synapse(synapse);
        object
    }

    impl Bench {
        fn duplicate(&mut self, nodes: &[NodeId]) -> (Edits, Vec<NodeId>) {
            let (edits, copies) = self.document.duplicate(nodes, &mut self.library);
            for _ in 0..3 {
                self.frame(Vec::new());
            }
            (edits, copies.into_iter().map(|(_, copy)| copy).collect())
        }

        pub(in crate::graph_editor) fn graph(&self) -> &Graph {
            &self.document.vizlet.graph
        }

        fn ctrl_d(&mut self) -> Edits {
            self.frame(vec![Event::Key {
                key: Key::D,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::COMMAND,
            }])
        }

        fn select(&mut self, node: NodeId) {
            self.click_screen(self.title(node));
            assert_eq!(self.document.selected.last(), Some(Source::Node(node)));
        }

        /// A place on the title bar of `node`, on screen.
        fn title(&self, node: NodeId) -> Pos2 {
            let at = on_header(self.graph().node(node).unwrap().position);
            self.document.view.to_screen() * pos2(at.x, at.y)
        }
    }

    /// Where each wire into `node` comes from, and the pin it goes into.
    fn into(graph: &Graph, node: NodeId) -> Vec<(Endpoint, Port)> {
        let wires = graph.wires().iter().filter(|wire| wire.to.node == node);
        wires.map(|wire| (wire.from, wire.to.port)).collect()
    }

    #[test]
    fn a_copied_engram_is_its_own_looks_the_same_and_is_plugged_in_nowhere() {
        let (mut bench, [_, engram, ..]) = drawn();
        let size = GraphSize {
            width: Some(400.0),
            ..GraphSize::default()
        };
        let graph = &mut bench.document.vizlet.graph;
        graph.resize_node(engram, size).unwrap();
        graph.toggle_section(engram, Section::Look).unwrap();
        let wires = graph.wires().len();

        let (edits, copies) = bench.duplicate(&[engram]);
        assert!(edits.graph_changed && edits.refused.is_none());
        let [copy] = copies[..] else { panic!("one") };
        let node = |id| bench.graph().node(id).unwrap();
        assert_eq!(node(copy).size, size);
        assert_eq!(node(copy).folded, node(engram).folded);
        assert_ne!(node(copy).position, node(engram).position);
        assert_eq!(bench.graph().wires().len(), wires);
        let item = |id| match node(id).kind {
            NodeKind::Engram(id) => bench.library.engram(id).unwrap().clone(),
            _ => panic!("not an Engram"),
        };
        let (one, mut other) = (item(engram), item(copy));
        assert_ne!(one.id(), other.id());
        assert_eq!(one.look, other.look);
        assert_eq!(other.name, format!("{} 2", one.name));
        other.name = "Changed".to_owned();
        bench.library.insert_engram(other);
        let NodeKind::Engram(id) = bench.graph().node(engram).unwrap().kind else {
            panic!("not an Engram");
        };
        assert_eq!(*bench.library.engram(id).unwrap(), one);
    }

    #[test]
    fn a_copied_synapse_is_wired_as_its_original_and_draws_just_in_front_of_it() {
        for original in [0, 3] {
            let (mut bench, nodes) = drawn();
            let (original, neuronode) = (nodes[original], nodes[2]);
            let before: Vec<Endpoint> = bench.graph().drawings(neuronode).collect();
            let graph = &mut bench.document.vizlet.graph;
            graph.toggle_section(original, Section::Copies).unwrap();
            let (_, copies) = bench.duplicate(&[original]);
            let [copy] = copies[..] else { panic!("one") };
            let folded = |id| {
                bench
                    .graph()
                    .node(id)
                    .unwrap()
                    .folded
                    .contains(&Section::Copies)
            };
            assert!(folded(original) && folded(copy));
            assert_eq!(into(bench.graph(), copy), into(bench.graph(), original));
            let mut expected = before.clone();
            let at = before.iter().position(|end| end.node == original).unwrap();
            expected.insert(at, fixed(copy));
            let now: Vec<Endpoint> = bench.graph().drawings(neuronode).collect();
            assert_eq!(now, expected);
        }
    }

    #[test]
    fn a_copied_synapse_draws_beside_its_original_or_says_that_it_cannot() {
        let (mut bench, [first, _, _, second]) = drawn();
        let (edits, copies) = bench.duplicate(&[first]);
        assert!(edits.hint.is_none(), "{:?}", edits.hint);
        for field in ["PositionX", "PositionY"] {
            assert!(synapse(&bench, copies[0]).slots.formula(field).is_some());
            assert_eq!(synapse(&bench, first).slots.formula(field), None);
        }
        let saved = |item: &&Item| matches!(item, Item::Synapse(_));
        assert_eq!(edits.items.iter().filter(saved).count(), 1, "as it is last");

        // The second Synapse has no Kinesis.
        let (edits, _) = bench.duplicate(&[second]);
        assert!(edits.hint.unwrap().contains("exactly on"));
    }

    #[test]
    fn a_drawing_that_goes_into_another_synapse_is_copied_into_it_just_above() {
        let mut bench = Bench::new();
        let [first, _, _, second] = super::super::tests::bench_nodes(&bench);
        plug_engram(&mut bench, first);
        let (graph, library) = (&mut bench.document.vizlet.graph, &mut bench.library);
        let port = Port::Pin(object_of(graph, library, second));
        let to = Endpoint { node: second, port };
        graph.connect(fixed(first), to, library).unwrap();
        let (edits, copies) = bench.duplicate(&[first]);
        assert!(edits.refused.is_none(), "{:?}", edits.refused);
        let objects = synapse(&bench, second).objects().to_vec();
        assert_eq!(objects.len(), 2);
        let from = |pin| {
            let mut wires = into(bench.graph(), second).into_iter();
            wires.find(|(_, port)| *port == Port::Pin(pin)).unwrap().0
        };
        assert_eq!(
            [from(objects[0]), from(objects[1])],
            [fixed(copies[0]), fixed(first)]
        );
    }

    #[test]
    fn nodes_copied_together_are_wired_to_one_another_and_the_box_follows_the_new_name() {
        let (mut bench, [first, engram, neuronode, _]) = drawn();
        let mut changed = synapse(&bench, first).clone();
        let name = multiplier::box_names(&multiplier::straight_engrams(
            bench.graph(),
            first,
            &bench.library,
        ))
        .remove(0);
        changed.copies.text = format!("{name} * 3");
        bench.library.insert_synapse(changed);

        let (edits, copies) = bench.duplicate(&[neuronode, engram, first]);
        assert!(edits.hint.is_some(), "the NeuroNode is left out");
        let [engram_copy, copy] = copies[..] else {
            panic!("two: {copies:?}")
        };
        let from: Vec<NodeId> = into(bench.graph(), copy).iter().map(|w| w.0.node).collect();
        assert!(from.contains(&engram_copy) && !from.contains(&engram));
        assert_eq!(synapse(&bench, copy).copies.text, format!("{name} 2 * 3"));
        assert_eq!(synapse(&bench, first).copies.text, format!("{name} * 3"));
        let offset = |a: NodeId, b: NodeId| {
            let at = |id| bench.graph().node(id).unwrap().position;
            (at(b).x - at(a).x, at(b).y - at(a).y)
        };
        assert_eq!(offset(engram, engram_copy), offset(first, copy));
    }

    #[test]
    fn copies_of_one_node_do_not_lie_on_one_another() {
        let mut bench = Bench::new();
        let [_, engram, ..] = super::super::tests::bench_nodes(&bench);
        for _ in 0..3 {
            bench.duplicate(&[engram]);
        }
        let nodes = bench.graph().nodes();
        for (at, one) in nodes.iter().enumerate() {
            let mut later = nodes[at + 1..].iter();
            assert!(!later.any(|other| is_near(one.position, other.position)));
        }
    }

    #[test]
    fn ctrl_d_copies_the_selected_node_and_selects_the_copy() {
        let (mut bench, [_, engram, neuronode, _]) = drawn();
        let count = bench.graph().nodes().len();
        assert!(!bench.ctrl_d().graph_changed, "nothing is selected");
        bench.select(engram);
        assert!(bench.ctrl_d().graph_changed);
        assert_eq!(bench.graph().nodes().len(), count + 1);
        let copy = bench.graph().nodes().last().unwrap().id;
        assert_eq!(bench.document.selected.last(), Some(Source::Node(copy)));

        bench.frame(Vec::new());
        bench.document.selected.pick(Some(Source::Node(neuronode)));
        let edits = bench.ctrl_d();
        assert_eq!(edits.hint.as_deref(), Some(NOT_THESE));
        assert_eq!(bench.graph().nodes().len(), count + 1);
    }

    #[test]
    fn a_duplicated_cortex_is_wired_as_the_first_and_draws_just_in_front_of_it() {
        let mut closed = super::super::cortex_box::tests::Closed::new();
        let (id, first, neuronode) = (closed.id, closed.synapse, closed.neuronode);
        let bench = &mut closed.bench;
        for open in [false, true] {
            let graph = &mut bench.document.vizlet.graph;
            if open {
                graph.open_cortex(id);
                // WHY: egui draws a frame twice where sizes change, and the bench keeps the edits of the last.
                for _ in 0..3 {
                    bench.frame(Vec::new());
                }
            }
            let graph = &bench.document.vizlet.graph;
            let original = graph.cortex(id).unwrap().clone();
            let before: Vec<Endpoint> = graph.drawings(neuronode).collect();
            bench.document.selected.pick(Some(Source::Cortex(id)));
            let edits = bench.ctrl_d();
            assert_eq!(edits.refused, None);
            // Both its Positions are driven by the same Signals.
            assert!(edits.hint.unwrap().contains("exactly on"));
            let Some(Source::Cortex(copy)) = bench.document.selected.last() else {
                panic!("the copy is selected");
            };
            let copy = bench.graph().cortex(copy).unwrap();
            assert!(copy.name.starts_with("Dot ") && !copy.open);
            assert_eq!(copy.members().len(), original.members().len());
            let place = original.members().iter().position(|&node| node == first);
            let synapse_copy = copy.members()[place.unwrap()];
            let outside = |node, cortex: &Cortex| {
                let wires = into(bench.graph(), node).into_iter();
                let from_outside = wires.filter(|(from, _)| !cortex.members().contains(&from.node));
                from_outside.collect::<Vec<_>>()
            };
            assert_eq!(outside(synapse_copy, copy), outside(first, &original));
            assert_eq!(
                outside(first, &original).len(),
                3,
                "two Signals and the Kinesis"
            );
            let mut expected = before.clone();
            let at = before.iter().position(|end| end.node == first).unwrap();
            expected.insert(at, fixed(synapse_copy));
            let now: Vec<Endpoint> = bench.graph().drawings(neuronode).collect();
            assert_eq!(now, expected);
        }
    }

    #[test]
    fn a_cortex_and_a_loose_node_are_duplicated_together_with_the_devices_in_it() {
        let mut closed = super::super::cortex_box::tests::Closed::new();
        let (id, stick, second) = (closed.id, closed.stick, closed.second);
        let bench = &mut closed.bench;
        let graph = &mut bench.document.vizlet.graph;
        let mut members = graph.cortex(id).unwrap().members().to_vec();
        members.push(stick);
        let at = graph.cortex(id).unwrap().closed_position;
        graph.ungroup(id);
        let id = graph
            .add_cortex("Dot", members, at, &bench.library)
            .unwrap();
        graph.close_cortex(id, at);
        let nodes = graph.nodes().len();
        bench.document.selected.pick(Some(Source::Cortex(id)));
        bench.document.selected.add(Source::Node(second));
        let edits = bench.ctrl_d();
        assert_eq!(edits.refused, None);
        let picked = bench.document.selected.all();
        assert_eq!(picked.len(), 2, "both copies: {picked:?}");
        assert_eq!(bench.graph().nodes().len(), nodes + 4);
        let copy = &bench.graph().cortexes()[1];
        let devices: Vec<NodeId> = (copy.members().iter().copied())
            .filter(|&node| bench.graph().device(node).is_some())
            .collect();
        let [device] = devices[..] else {
            panic!("one device: {devices:?}");
        };
        let its = bench
            .graph()
            .wires()
            .iter()
            .filter(|w| w.from.node == device);
        assert_eq!(its.count(), 2, "it feeds the copy");
    }

    #[test]
    fn ctrl_d_while_a_name_is_typed_does_nothing_to_the_graph() {
        let mut bench = Bench::new();
        bench.add(NewNode::Kinesis);
        let count = bench.graph().nodes().len();
        assert!(bench.context.memory(|memory| memory.focused().is_some()));
        bench.ctrl_d();
        assert_eq!(bench.graph().nodes().len(), count);
    }

    #[test]
    fn a_right_click_on_a_node_offers_duplicate() {
        let (mut bench, [_, engram, ..]) = drawn();
        let count = bench.graph().nodes().len();
        let rect = node_rect(&bench.context, &bench.document, Source::Node(engram));
        // Right of the name, on the title bar.
        let at = pos2(rect.right() - 60.0, bench.title(engram).y);
        bench.frame(vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            bench.frame(vec![Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        bench.frame(Vec::new());
        let (_, output) = bench.frame_as(Vec::new(), |_| {});
        let item = output.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text().contains("Duplicate") => {
                Some(shape.shape.visual_bounding_rect().center())
            }
            _ => None,
        });
        bench.click_screen(item.expect("the menu is open"));
        assert_eq!(bench.graph().nodes().len(), count + 1);
    }

    #[test]
    fn a_signal_let_go_on_a_chip_takes_its_place_and_beside_it_is_added() {
        let (mut bench, [first, ..]) = drawn();
        let on = row(&bench, first, "PositionX");
        let axis = bench.axis(1);
        let at = bench.row_rect(on).center();
        bench.drop_at(axis, at);
        bench.frame(Vec::new());
        let formula = synapse(&bench, first)
            .slots
            .formula("PositionX")
            .map(str::to_owned);
        assert!(formula.is_some());

        let axis = bench.axis(2);
        let on = row(&bench, first, "PositionX");
        let chip = bench.piece_rect(NameField::Slot(on));
        let edits = bench.drop_at(axis, chip.center());
        assert!(
            edits.refused.is_none() && edits.graph_changed,
            "{:?}",
            edits.refused
        );
        assert_eq!(synapse(&bench, first).inputs().len(), 1);
        assert_eq!(
            synapse(&bench, first).slots.formula("PositionX"),
            formula.as_deref()
        );
        let second = super::super::tests::axis_of(bench.axis(2).node(), 2);
        assert!(
            into(bench.graph(), first)
                .iter()
                .any(|(from, _)| *from == second)
        );

        let axis = bench.axis(3);
        let row = bench.row_rect(on);
        let edits = bench.drop_at(axis, pos2(row.left() + 6.0, row.center().y));
        assert!(edits.refused.is_none(), "{:?}", edits.refused);
        assert_eq!(synapse(&bench, first).inputs().len(), 2);
    }

    impl super::super::DraggedPiece {
        fn node(&self) -> NodeId {
            match self.piece {
                crate::graph_view::Piece::Output(end) => end.node,
                _ => panic!("not a Signal"),
            }
        }
    }
}
