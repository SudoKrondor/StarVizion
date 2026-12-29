//! Duplicate (Refactor 38): copies of nodes, beside them on the same graph and wired as they are. A copy has
//! an id of its own, so changing one never changes the other (D44).
//!
//! Asked for with Ctrl+D, with a right-click on a node or in Selected Node. The menu of that right-click is here
//! too, with Save to Library under Duplicate.

use eframe::egui::{self, Id, Key, Modifiers, Ui};
use starvizion_model::{
    Endpoint, Graph, GraphPosition, Item, Library, NodeId, NodeKind, Port, Synapse,
};
use starvizion_starcalc::{VizletSize, rename_copied};

use super::{Document, DrawnIn, Edits, Viewer, add_part, synapse_at};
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

/// Copies those of `originals` that can be. Returns what changed, already in the library, and each original
/// with its copy.
///
/// What goes into an original goes into its copy, from the other copy where that was copied too. The drawing of
/// a copied Synapse goes where the original's goes, just in front of it, and is moved a little in a Vizlet
/// of `size`, so both can be seen.
pub(super) fn duplicate(
    graph: &mut Graph,
    originals: &[NodeId],
    library: &mut Library,
    size: VizletSize,
) -> (Edits, Vec<(NodeId, NodeId)>) {
    let mut edits = Edits::default();
    let copied: Vec<NodeId> = (originals.iter().copied())
        .filter(|&id| graph.node(id).is_some_and(|node| can_duplicate(&node.kind)))
        .collect();
    if copied.len() < originals.len() {
        edits.hint = Some(NOT_THESE.to_owned());
    }
    let beside = place_beside(graph, &copied);
    let mut copies: Vec<(NodeId, NodeId)> = Vec::new();
    for original in copied {
        let node = graph.node(original).expect("just found");
        let at = beside(node.position);
        let Some(part) = library.part(&node.kind) else {
            continue;
        };
        let (added, copy) = add_part(graph, &part, at, library);
        edits.merge(added);
        if let Some(copy) = copy {
            graph
                .show_like(copy, original)
                .expect("both are on the graph");
            copies.push((original, copy));
        }
    }
    let drawn = wire(graph, &copies, library, &mut edits);
    for &(original, copy) in &copies {
        if let Some(synapse) = follow_names(graph, (original, copy), library) {
            edits.items.push(Item::Synapse(synapse));
        }
        if !drawn.contains(&copy) {
            continue;
        }
        match synapse_rows::shift(graph, library, copy, SHIFT, size) {
            Some(synapse) => edits.items.push(Item::Synapse(synapse)),
            None => {
                edits.hint = Some(format!(
                    "{} lies exactly on {} in the Vizlet: change where it is to see both",
                    graph.label(copy, library),
                    graph.label(original, library)
                ));
            }
        }
    }
    keep_the_last(&mut edits.items);
    (edits, copies)
}

/// Where a copy goes for each place of an original: all of them as far to the right and down, none exactly on
/// another node.
fn place_beside(
    graph: &Graph,
    originals: &[NodeId],
) -> impl Fn(GraphPosition) -> GraphPosition + use<> {
    let moved = |at: GraphPosition, by: f32| GraphPosition {
        x: at.x + by,
        y: at.y + by,
    };
    let taken = |by: f32| {
        let places = originals.iter().filter_map(|&id| graph.node(id));
        places
            .map(|node| moved(node.position, by))
            .any(|at| graph.nodes().iter().any(|node| is_near(node.position, at)))
    };
    let mut by = BESIDE;
    // WHY: with no more steps than nodes, some step is free: each node can be in the way of each original once.
    for _ in 0..graph.nodes().len() * originals.len() {
        if !taken(by) {
            break;
        }
        by += BESIDE;
    }
    move |at| moved(at, by)
}

/// Whether two places are so near that one node would hide the other's title.
fn is_near(a: GraphPosition, b: GraphPosition) -> bool {
    (a.x - b.x).abs() < BESIDE / 2.0 && (a.y - b.y).abs() < BESIDE / 2.0
}

/// Wires each copy as its original. Returns the copied Synapses whose drawing now goes where the original's
/// goes, and not only into another copy.
fn wire(
    graph: &mut Graph,
    copies: &[(NodeId, NodeId)],
    library: &mut Library,
    edits: &mut Edits,
) -> Vec<NodeId> {
    let copy_of = |node: NodeId| {
        let mut copies = copies.iter();
        copies.find(|(original, _)| *original == node).map(|c| c.1)
    };
    let mut drawn = Vec::new();
    for wire in graph.wires().to_vec() {
        let from_copy = copy_of(wire.from.node);
        let from = Endpoint {
            node: from_copy.unwrap_or(wire.from.node),
            ..wire.from
        };
        let is_synapse = |node| {
            let node = graph.node(node).map(|node| &node.kind);
            matches!(node, Some(NodeKind::Synapse(_)))
        };
        let result = if let Some(node) = copy_of(wire.to.node) {
            graph.connect(from, Endpoint { node, ..wire.to }, library)
        } else if let Some(copy) = from_copy.filter(|_| is_synapse(wire.from.node)) {
            drawn.push(copy);
            match wire.to.port {
                Port::Pin(_) => draw_into_synapse(graph, (from, wire.to), library, edits),
                _ => draw_into_neuronode(graph, (from, wire.from), wire.to, library),
            }
        } else {
            continue;
        };
        edits.merge(Edits::from_result(result));
    }
    drawn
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

/// Calls the Engrams in the Multiplier box of a copied Synapse as they are called there now: an Engram copied
/// along has a new name. Returns the Synapse, already in the library, if that changed it.
fn follow_names(
    graph: &Graph,
    (original, copy): (NodeId, NodeId),
    library: &mut Library,
) -> Option<Synapse> {
    let names = |node| multiplier::box_names(&multiplier::straight_engrams(graph, node, library));
    let renames: Vec<(String, String)> = names(original).into_iter().zip(names(copy)).collect();
    let mut synapse = synapse_at(graph, library, copy)?.clone();
    synapse.copies.text = rename_copied(&synapse.copies.text, &renames)?;
    library.insert_synapse(synapse.clone());
    Some(synapse)
}

/// Leaves only the last of each item: an earlier one would be saved over it.
fn keep_the_last(items: &mut Vec<Item>) {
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
    /// Duplicates the selected nodes if Ctrl+D was pressed, or what a node's menu asked for. `id` is the
    /// graph's, and `takes_keys` says whether a key pressed is for it.
    pub(super) fn duplicate_asked(
        &mut self,
        ui: &Ui,
        id: Id,
        library: &mut Library,
        (asked, takes_keys): (Option<NodeId>, bool),
    ) -> Edits {
        let with_shift: Vec<NodeId> = egui_snarl::ui::get_selected_nodes(id, ui.ctx())
            .into_iter()
            .filter_map(|node| match self.snarl.get_node(node)?.source {
                Source::Node(node) => Some(node),
                Source::Vizlet => None,
            })
            .collect();
        let clicked = match self.selected {
            Some(Source::Node(node)) => Some(node),
            _ => None,
        };
        let mut selected = with_shift.clone();
        selected.extend(clicked.filter(|node| !with_shift.contains(node)));
        let pressed = takes_keys
            && !ui.input(|input| input.pointer.any_down())
            && ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::D));
        let originals = match asked {
            Some(node) if !selected.contains(&node) => vec![node],
            Some(_) => selected,
            None if pressed && selected.is_empty() => {
                return match self.selected {
                    Some(Source::Vizlet) => Edits::refused(NOT_THESE.to_owned()),
                    _ => Edits::default(),
                };
            }
            None if pressed => selected,
            None => return Edits::default(),
        };
        ui.ctx().request_repaint();
        let of_these = originals.iter().any(|node| with_shift.contains(node));
        let (edits, copies) = self.duplicate(&originals, library);
        // WHY: what is selected with Shift is egui-snarl's to keep, and it cannot be told to select the copies.
        // With one of them selected as well, the next Ctrl+D or Delete would take it with the originals.
        if !of_these && let Some((_, copy)) = copies.last() {
            self.selected = Some(Source::Node(*copy));
        }
        edits
    }

    /// As [`duplicate`], on this Vizlet's graph.
    pub(super) fn duplicate(
        &mut self,
        originals: &[NodeId],
        library: &mut Library,
    ) -> (Edits, Vec<(NodeId, NodeId)>) {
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

    /// The menu of the node shown for `source`.
    pub(super) fn menu(&mut self, ui: &mut Ui, source: Source) {
        let duplicate = egui::Button::new("Duplicate").shortcut_text(KEYS);
        if ui.add(duplicate).clicked()
            && let Source::Node(node) = source
        {
            self.edits.duplicate = Some(node);
            ui.close();
        }
        // WHY: only the node clicked, whatever is selected: what is saved is one card with one name.
        if ui.button(SAVE_TO_LIBRARY).clicked()
            && let Source::Node(node) = source
            && let Some(node) = self.graph.node(node)
        {
            self.edits.save = self.library.part(&node.kind);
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

        fn graph(&self) -> &Graph {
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
            assert_eq!(self.document.selected, Some(Source::Node(node)));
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
        assert_eq!(bench.document.selected, Some(Source::Node(copy)));

        bench.frame(Vec::new());
        bench.document.selected = Some(Source::Node(neuronode));
        let edits = bench.ctrl_d();
        assert_eq!(edits.hint.as_deref(), Some(NOT_THESE));
        assert_eq!(bench.graph().nodes().len(), count + 1);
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
