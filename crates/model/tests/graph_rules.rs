//! The rules a Vizlet's graph follows: which wires it refuses, the order it evaluates in, and
//! what it derives (Live or Static), shown on the mockup's Stick Dot chain.

use std::num::NonZeroU16;

use starvizion_model::{
    DeviceIdentity, DeviceNode, Endpoint, Engram, Glia, Graph, GraphError, GraphPosition,
    GraphSize, Kinesis, Library, Look, NeuroNode, NeuroNodeMode, NodeId, NodeKind, PinId, PinType,
    PluginNode, Port, Preset, Rgba, Section, SignalKind, Synapse, ValueType, WayIn, WayOut, Wire,
    button_group,
};

/// A library and an empty graph to build in.
struct Bench {
    library: Library,
    graph: Graph,
}

impl Bench {
    fn new() -> Bench {
        Bench {
            library: Library::default(),
            graph: Graph::default(),
        }
    }

    fn add(&mut self, kind: NodeKind) -> NodeId {
        self.graph
            .add_node(kind, GraphPosition::default(), &self.library)
            .unwrap()
    }

    /// A stick on a node of its own, and the output of one of its Signals.
    fn signal(&mut self, kind: SignalKind, number: u16) -> Endpoint {
        let node = self.add(NodeKind::Device(stick()));
        signal_of(node, kind, number)
    }

    fn synapse(&mut self, synapse: Synapse) -> NodeId {
        let id = synapse.id();
        self.library.insert_synapse(synapse);
        self.add(NodeKind::Synapse(id))
    }

    fn engram(&mut self, name: &str) -> NodeId {
        let engram = Engram::new(
            name,
            Preset::named("Circle").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        let id = engram.id();
        self.library.insert_engram(engram);
        self.add(NodeKind::Engram(id))
    }

    fn neuronode(&mut self, name: &str) -> NodeId {
        let neuronode = NeuroNode::new(name);
        let id = neuronode.id();
        self.library.insert_neuronode(neuronode);
        self.add(NodeKind::NeuroNode(id))
    }

    fn connect(&mut self, from: Endpoint, to: Endpoint) -> Result<(), GraphError> {
        self.graph.connect(from, to, &self.library)
    }

    fn neuronode_mode(&self, node: NodeId) -> NeuroNodeMode {
        let analysis = self.graph.analyse(&self.library).unwrap();
        analysis.neuronode_mode(node).unwrap()
    }
}

fn stick() -> DeviceNode {
    let device = DeviceIdentity::new(0x231d, 0x0200, None, "/dev/input/event5");
    DeviceNode::new(device, "Gladiator", 6, 33)
}

fn signal_of(node: NodeId, kind: SignalKind, number: u16) -> Endpoint {
    Endpoint {
        node,
        port: Port::Signal(kind, NonZeroU16::new(number).unwrap()),
    }
}

/// A node's one fixed pin.
fn fixed(node: NodeId) -> Endpoint {
    Endpoint {
        node,
        port: Port::Fixed,
    }
}

fn pin(node: NodeId, pin: PinId) -> Endpoint {
    Endpoint {
        node,
        port: Port::Pin(pin),
    }
}

/// XY Position: two numbers and an Engram in, the moved Engram out.
struct XyPosition {
    node: NodeId,
    x: PinId,
    y: PinId,
    object: PinId,
}

fn xy_position(bench: &mut Bench) -> XyPosition {
    let mut synapse = Synapse::new("XY Position");
    let x = synapse.add_input("X", ValueType::Number);
    let y = synapse.add_input("Y", ValueType::Number);
    let object = synapse.add_object();
    synapse.slots.set_formula("PositionX", Some("X"));
    synapse.slots.set_formula("PositionY", Some("Y"));
    XyPosition {
        node: bench.synapse(synapse),
        x,
        y,
        object,
    }
}

/// A Synapse that only changes an Engram: one Object pin, the Draw output.
fn engram_changer(bench: &mut Bench, name: &str) -> (NodeId, PinId) {
    let mut synapse = Synapse::new(name);
    let object = synapse.add_object();
    synapse.slots.color = Some("#FF0000FF".to_owned());
    (bench.synapse(synapse), object)
}

#[test]
fn a_signal_makes_the_neuronode_its_synapse_draws_on_live() {
    let mut bench = Bench::new();
    let axis = bench.signal(SignalKind::Axis, 1);
    let xy = xy_position(&mut bench);
    let circle = bench.engram("Orange Circle");
    let stick_dot = bench.neuronode("Stick Dot");
    bench.connect(axis, pin(xy.node, xy.x)).unwrap();
    bench
        .connect(fixed(circle), pin(xy.node, xy.object))
        .unwrap();
    bench.connect(fixed(xy.node), fixed(stick_dot)).unwrap();

    assert_eq!(bench.neuronode_mode(stick_dot), NeuroNodeMode::Live);
}

#[test]
fn a_neuronode_no_signal_reaches_stays_static() {
    let mut bench = Bench::new();
    let xy = xy_position(&mut bench);
    let halo = bench.engram("Blue Halo");
    let layer = bench.neuronode("Halo");
    bench.connect(fixed(halo), pin(xy.node, xy.object)).unwrap();
    bench.connect(fixed(xy.node), fixed(layer)).unwrap();

    assert_eq!(bench.neuronode_mode(layer), NeuroNodeMode::Static);
}

#[test]
fn a_synapse_without_a_signal_before_one_with_a_signal_leaves_the_neuronode_live() {
    let mut bench = Bench::new();
    let axis = bench.signal(SignalKind::Axis, 2);
    let (tint, object) = engram_changer(&mut bench, "Tint");
    let xy = xy_position(&mut bench);
    let circle = bench.engram("Orange Circle");
    let stick_dot = bench.neuronode("Stick Dot");
    bench.connect(axis, pin(xy.node, xy.y)).unwrap();
    bench.connect(fixed(circle), pin(tint, object)).unwrap();
    bench.connect(fixed(tint), pin(xy.node, xy.object)).unwrap();
    bench.connect(fixed(xy.node), fixed(stick_dot)).unwrap();

    assert_eq!(bench.neuronode_mode(stick_dot), NeuroNodeMode::Live);
}

#[test]
fn an_engram_never_makes_a_neuronode_live() {
    let mut bench = Bench::new();
    let (tint, object) = engram_changer(&mut bench, "Tint");
    let circle = bench.engram("Orange Circle");
    let grid = bench.engram("Radial Grid");
    let tinted = bench.neuronode("Tinted");
    let grid_layer = bench.neuronode("Grid Layer");
    bench.connect(fixed(circle), pin(tint, object)).unwrap();
    bench.connect(fixed(tint), fixed(tinted)).unwrap();
    bench.connect(fixed(grid), fixed(grid_layer)).unwrap();

    assert_eq!(bench.neuronode_mode(tinted), NeuroNodeMode::Static);
    assert_eq!(bench.neuronode_mode(grid_layer), NeuroNodeMode::Static);
}

#[test]
fn plugging_into_a_filled_slot_replaces_what_was_there() {
    let mut bench = Bench::new();
    let first = bench.signal(SignalKind::Axis, 1);
    let second = bench.signal(SignalKind::Axis, 2);
    let xy = xy_position(&mut bench);
    bench.connect(first, pin(xy.node, xy.x)).unwrap();

    let replaced = bench
        .graph
        .plug(second, pin(xy.node, xy.x), &bench.library)
        .unwrap();

    assert_eq!(replaced.map(|wire| wire.from), Some(first));
    assert_eq!(bench.graph.wires().len(), 1);
    assert_eq!(bench.graph.wires()[0].from, second);
}

#[test]
fn a_refused_plug_leaves_the_old_piece_in_place() {
    let mut bench = Bench::new();
    let axis = bench.signal(SignalKind::Axis, 1);
    let button = bench.signal(SignalKind::Button, 1);
    let xy = xy_position(&mut bench);
    bench.connect(axis, pin(xy.node, xy.x)).unwrap();

    let refused = bench.graph.plug(button, pin(xy.node, xy.x), &bench.library);

    assert!(
        matches!(refused, Err(GraphError::TypeMismatch { .. })),
        "{refused:?}"
    );
    assert_eq!(bench.graph.wires().len(), 1);
    assert_eq!(bench.graph.wires()[0].from, axis);
}

/// A NeuroNode with the Engrams E1 and E2 and then the Synapses S1 and S2 plugged in: the list is
/// S1, S2, E1, E2.
fn list_of_four(bench: &mut Bench) -> (NodeId, [NodeId; 4]) {
    let layer = bench.neuronode("Layer");
    let engrams = ["E1", "E2"].map(|name| bench.engram(name));
    let synapses = ["S1", "S2"].map(|name| engram_changer(bench, name).0);
    for drawing in engrams.into_iter().chain(synapses) {
        bench.connect(fixed(drawing), fixed(layer)).unwrap();
    }
    (layer, [synapses[0], synapses[1], engrams[0], engrams[1]])
}

fn drawings(bench: &Bench, layer: NodeId) -> Vec<NodeId> {
    bench.graph.drawings(layer).map(|from| from.node).collect()
}

#[test]
fn a_new_synapse_lands_above_the_engrams_and_under_the_synapses_and_an_engram_at_the_bottom() {
    let mut bench = Bench::new();
    let (layer, [s1, s2, e1, e2]) = list_of_four(&mut bench);
    assert_eq!(drawings(&bench, layer), [s1, s2, e1, e2]);

    // With an Engram moved to the top, a new Synapse still lands above every Engram.
    assert!(bench.graph.move_drawing(layer, fixed(e2), 0));
    let (s3, _) = engram_changer(&mut bench, "S3");
    bench
        .graph
        .plug(fixed(s3), fixed(layer), &bench.library)
        .unwrap();
    assert_eq!(drawings(&bench, layer), [s3, e2, s1, s2, e1]);
}

#[test]
fn a_neuronode_takes_the_same_drawing_once() {
    let mut bench = Bench::new();
    let (layer, [s1, _, e1, _]) = list_of_four(&mut bench);
    let before = bench.graph.clone();
    for drawing in [s1, e1] {
        let refused = bench
            .graph
            .plug(fixed(drawing), fixed(layer), &bench.library);
        assert!(
            matches!(&refused, Err(GraphError::AlreadyDrawn { node, .. }) if node == "Layer"),
            "{refused:?}"
        );
    }
    assert_eq!(bench.graph, before);
}

#[test]
fn a_drawing_moves_in_its_own_list_only_and_unplugging_one_leaves_the_rest() {
    let mut bench = Bench::new();
    let (layer, [s1, s2, e1, e2]) = list_of_four(&mut bench);
    let other = bench.neuronode("Other");
    for drawing in [e2, e1] {
        bench.connect(fixed(drawing), fixed(other)).unwrap();
    }

    assert!(bench.graph.move_drawing(layer, fixed(s1), 2));
    assert_eq!(drawings(&bench, layer), [s2, e1, s1, e2]);
    assert!(bench.graph.move_drawing(layer, fixed(s2), 99));
    assert_eq!(drawings(&bench, layer), [e1, s1, e2, s2]);
    assert!(!bench.graph.move_drawing(layer, fixed(e1), 0));
    assert!(!bench.graph.move_drawing(other, fixed(s1), 0));

    let wire = Wire {
        from: fixed(e1),
        to: fixed(layer),
    };
    assert!(bench.graph.unplug(wire));
    assert!(!bench.graph.unplug(wire));
    assert_eq!(drawings(&bench, layer), [s1, e2, s2]);
    assert_eq!(drawings(&bench, other), [e2, e1]);
}

#[test]
fn one_driven_drawing_among_several_makes_the_neuronode_live() {
    let mut bench = Bench::new();
    let (layer, _) = list_of_four(&mut bench);
    assert_eq!(bench.neuronode_mode(layer), NeuroNodeMode::Static);
    let axis = bench.signal(SignalKind::Axis, 1);
    let xy = xy_position(&mut bench);
    bench.connect(axis, pin(xy.node, xy.x)).unwrap();
    bench.connect(fixed(xy.node), fixed(layer)).unwrap();
    assert_eq!(bench.neuronode_mode(layer), NeuroNodeMode::Live);
}

#[test]
fn a_chain_of_synapses_carries_data_through_to_the_neuronode() {
    let mut bench = Bench::new();
    let axis = bench.signal(SignalKind::Axis, 1);
    let xy = xy_position(&mut bench);
    let (edge_warning, object) = engram_changer(&mut bench, "Edge Warning");
    let circle = bench.engram("Orange Circle");
    let stick_dot = bench.neuronode("Stick Dot");
    bench.connect(axis, pin(xy.node, xy.x)).unwrap();
    bench
        .connect(fixed(circle), pin(xy.node, xy.object))
        .unwrap();
    bench
        .connect(fixed(xy.node), pin(edge_warning, object))
        .unwrap();
    bench
        .connect(fixed(edge_warning), fixed(stick_dot))
        .unwrap();

    assert_eq!(bench.neuronode_mode(stick_dot), NeuroNodeMode::Live);
}

#[test]
fn the_evaluation_order_puts_every_node_after_what_feeds_it() {
    let mut bench = Bench::new();
    let stick_dot = bench.neuronode("Stick Dot");
    let (edge_warning, object) = engram_changer(&mut bench, "Edge Warning");
    let xy = xy_position(&mut bench);
    let axis = bench.signal(SignalKind::Axis, 1);
    let circle = bench.engram("Orange Circle");
    bench
        .connect(fixed(edge_warning), fixed(stick_dot))
        .unwrap();
    bench
        .connect(fixed(xy.node), pin(edge_warning, object))
        .unwrap();
    bench.connect(axis, pin(xy.node, xy.x)).unwrap();
    bench
        .connect(fixed(circle), pin(xy.node, xy.object))
        .unwrap();

    let analysis = bench.graph.analyse(&bench.library).unwrap();
    assert_eq!(
        analysis.evaluation_order(),
        [axis.node, circle, xy.node, edge_warning, stick_dot]
    );
}

#[test]
fn a_wire_that_would_close_a_loop_is_refused_naming_the_nodes() {
    let mut bench = Bench::new();
    let (first, first_in) = engram_changer(&mut bench, "First");
    let (second, second_in) = engram_changer(&mut bench, "Second");
    bench.connect(fixed(first), pin(second, second_in)).unwrap();

    let closing = bench.connect(fixed(second), pin(first, first_in));
    assert_eq!(
        closing,
        Err(GraphError::Loop {
            nodes: vec!["First".to_owned(), "Second".to_owned()]
        })
    );
    let into_itself = bench.connect(fixed(first), pin(first, first_in));
    assert!(matches!(into_itself, Err(GraphError::Loop { .. })));
}

#[test]
fn a_wire_between_different_types_is_refused() {
    let mut bench = Bench::new();
    let button = bench.signal(SignalKind::Button, 3);
    let circle = bench.engram("Orange Circle");
    let xy = xy_position(&mut bench);

    let refused = bench.connect(button, pin(xy.node, xy.x)).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "Button 3 of Gladiator gives on/off, but XY Position takes a number"
    );
    let engram_as_number = bench.connect(fixed(circle), pin(xy.node, xy.x));
    assert!(matches!(
        engram_as_number,
        Err(GraphError::TypeMismatch { .. })
    ));
}

#[test]
fn an_input_takes_one_wire_only() {
    let mut bench = Bench::new();
    let first = bench.signal(SignalKind::Axis, 1);
    let second = bench.signal(SignalKind::Axis, 2);
    let xy = xy_position(&mut bench);
    bench.connect(first, pin(xy.node, xy.x)).unwrap();

    let second_wire = bench.connect(second, pin(xy.node, xy.x));
    assert!(matches!(second_wire, Err(GraphError::InputTaken { .. })));
}

#[test]
fn a_synapse_without_an_object_pin_has_no_draw_output() {
    let mut bench = Bench::new();
    let breathe = bench.synapse(Synapse::new("Breathe"));
    let layer = bench.neuronode("Glow Layer");

    let draw = bench.connect(fixed(breathe), fixed(layer));
    assert!(matches!(draw, Err(GraphError::NoSuchOutput { .. })));
}

#[test]
fn a_synapse_is_in_a_vizlet_at_most_once() {
    let mut bench = Bench::new();
    let synapse = Synapse::new("XY Position");
    let id = synapse.id();
    bench.synapse(synapse);

    let again = bench.graph.add_node(
        NodeKind::Synapse(id),
        GraphPosition::default(),
        &bench.library,
    );
    assert!(matches!(again, Err(GraphError::AlreadyInGraph { .. })));
}

#[test]
fn layers_are_neuronodes_listed_once_top_first() {
    let mut bench = Bench::new();
    let stick_dot = bench.neuronode("Stick Dot");
    let grid_layer = bench.neuronode("Grid Layer");
    let circle = bench.engram("Orange Circle");

    bench
        .graph
        .set_layers(vec![stick_dot, grid_layer], &bench.library)
        .unwrap();
    assert_eq!(bench.graph.layers(), [stick_dot, grid_layer]);
    let engram = bench.graph.set_layers(vec![circle], &bench.library);
    assert!(matches!(engram, Err(GraphError::NotANeuroNode { .. })));
    let twice = bench
        .graph
        .set_layers(vec![stick_dot, stick_dot], &bench.library);
    assert!(matches!(twice, Err(GraphError::RepeatedLayer { .. })));
}

#[test]
fn a_node_is_in_one_cortex_at_most_and_a_neuronode_in_none() {
    let mut bench = Bench::new();
    let circle = bench.engram("Orange Circle");
    let halo = bench.engram("Halo");
    let stick_dot = bench.neuronode("Stick Dot");
    let at = GraphPosition::default();
    let (graph, library) = (&mut bench.graph, &bench.library);
    let id = graph
        .add_cortex("Dot with Halo", vec![circle], at, library)
        .unwrap();
    assert!(graph.cortex(id).unwrap().open);
    assert_eq!(graph.cortex_of(circle).map(|cortex| cortex.id()), Some(id));

    assert_eq!(
        graph.add_cortex("Another", vec![halo, circle], at, library),
        Err(GraphError::AlreadyInACortex {
            node: "Orange Circle".to_owned(),
            cortex: "Dot with Halo".to_owned()
        })
    );
    assert_eq!(
        graph.add_cortex("Another", vec![halo, stick_dot], at, library),
        Err(GraphError::NotInACortex {
            node: "Stick Dot".to_owned()
        })
    );
    assert_eq!(graph.cortexes().len(), 1, "a refused one leaves nothing");
}

#[test]
fn a_cortex_is_renamed_and_ungrouped_and_goes_with_its_last_node() {
    let mut bench = Bench::new();
    let [circle, halo, bar] = ["Orange Circle", "Halo", "Bar"].map(|name| bench.engram(name));
    let at = GraphPosition::default();
    let (graph, library) = (&mut bench.graph, &bench.library);
    let dot = graph.add_cortex("Dot", vec![circle, halo], at, library);
    let other = graph.add_cortex("Other", vec![bar], at, library);
    let (dot, other) = (dot.unwrap(), other.unwrap());
    assert!(graph.rename_cortex(dot, "Stick Dot"));
    assert!(!graph.rename_cortex(dot, "Stick Dot"), "it has that name");
    assert_eq!(graph.cortex(dot).unwrap().name, "Stick Dot");

    graph.remove_node(circle).unwrap();
    assert_eq!(graph.cortex(dot).unwrap().members(), [halo]);
    graph.remove_node(halo).unwrap();
    assert!(graph.cortex(dot).is_none());

    assert!(graph.ungroup(other) && !graph.ungroup(other));
    assert!(graph.node(bar).is_some(), "only the Cortex goes");
}

#[test]
fn a_closed_cortex_moves_its_nodes_along_and_opens_with_the_same_layout() {
    let mut bench = Bench::new();
    let [circle, halo, bar] = ["Orange Circle", "Halo", "Bar"].map(|name| bench.engram(name));
    let at = |x, y| GraphPosition { x, y };
    let (graph, library) = (&mut bench.graph, &bench.library);
    for (node, to) in [(circle, at(10.0, 20.0)), (halo, at(300.0, -5.0))] {
        graph.move_node(node, to).unwrap();
    }
    let id = graph
        .add_cortex("Dot", vec![circle, halo], at(0.0, 0.0), library)
        .unwrap();
    let before = graph.nodes().to_vec();
    assert!(!graph.open_cortex(id), "a new one is open");
    assert!(graph.closed_cortex_of(circle).is_none());

    assert!(graph.close_cortex(id, at(-4.0, -40.0)) && !graph.close_cortex(id, at(9.0, 9.0)));
    assert_eq!(graph.cortex(id).unwrap().closed_position, at(-4.0, -40.0));
    assert_eq!(graph.closed_cortex_of(halo).map(|c| c.id()), Some(id));
    assert!(graph.closed_cortex_of(bar).is_none());
    assert_eq!(graph.nodes(), before);

    graph.move_cortex(id, at(96.0, -30.0));
    assert!(graph.open_cortex(id));
    let positions = [circle, halo, bar].map(|node| graph.node(node).unwrap().position);
    assert_eq!(positions, [at(110.0, 30.0), at(400.0, 5.0), at(0.0, 0.0)]);
}

#[test]
fn every_wire_across_the_edge_of_a_cortex_is_a_way_in_or_out_and_so_is_a_drawing_left_over() {
    let mut bench = Bench::new();
    let stick = bench.add(NodeKind::Device(stick()));
    let axis = |number| signal_of(stick, SignalKind::Axis, number);
    let xy = xy_position(&mut bench);
    let [circle, halo] = ["Orange Circle", "Halo"].map(|name| bench.engram(name));
    let inside = bench.signal(SignalKind::Axis, 3);
    let other = xy_position(&mut bench);
    let [front, back] = ["Front", "Back"].map(|name| bench.neuronode(name));
    for (from, to) in [
        (axis(1), pin(xy.node, xy.x)),
        (axis(2), pin(xy.node, xy.y)),
        (fixed(circle), pin(xy.node, xy.object)),
        (inside, pin(other.node, other.x)),
        (fixed(xy.node), fixed(front)),
        (fixed(xy.node), fixed(back)),
    ] {
        bench.connect(from, to).unwrap();
    }
    let members = vec![inside.node, xy.node, circle, halo];
    let at = GraphPosition::default();
    let id = (bench.graph)
        .add_cortex("Dot", members, at, &bench.library)
        .unwrap();
    let cortex = bench.graph.cortex(id).unwrap();

    let into = bench.graph.ways_in(cortex, &bench.library);
    let [x, y] = [xy.x, xy.y].map(|input| pin(xy.node, input));
    let wired = |from, to| WayIn::Wire(Wire { from, to });
    assert_eq!(into, [wired(axis(1), x), wired(axis(2), y)]);

    let wire = |from, to| WayOut::Wire(Wire { from, to });
    assert_eq!(
        bench.graph.ways_out(cortex, &bench.library),
        [
            wire(fixed(xy.node), fixed(front)),
            wire(fixed(xy.node), fixed(back)),
            WayOut::Drawing(fixed(halo)),
            wire(inside, pin(other.node, other.x)),
        ],
        "drawings first; the Circle's wire stays inside"
    );
}

#[test]
fn a_cortex_by_itself_has_its_nodes_the_wires_between_them_and_what_they_refer_to() {
    let mut bench = Bench::new();
    let stick = bench.add(NodeKind::Device(stick()));
    let mut synapse = Synapse::new("Move");
    let object = synapse.add_object();
    let id = synapse.id();
    let node = bench.synapse(synapse);
    let [circle, other] = ["Circle", "Other"].map(|name| bench.engram(name));
    let front = bench.neuronode("Front");
    bench.connect(fixed(circle), pin(node, object)).unwrap();
    bench.connect(fixed(node), fixed(front)).unwrap();
    let members = vec![node, circle, stick];
    let at = GraphPosition { x: 5.0, y: 6.0 };
    let cortex = (bench.graph)
        .add_cortex("Dot", members.clone(), at, &bench.library)
        .unwrap();
    let before = bench.graph.clone();

    let whole = bench.graph.whole_cortex(cortex, &bench.library).unwrap();
    assert_eq!(bench.graph, before);
    assert_eq!(whole.cortex(), bench.graph.cortex(cortex).unwrap());
    let nodes: Vec<NodeId> = whole.graph().nodes().iter().map(|node| node.id).collect();
    assert_eq!(nodes, [stick, node, circle]);
    let inside = Wire {
        from: fixed(circle),
        to: pin(node, object),
    };
    assert_eq!(whole.graph().wires(), [inside]);
    assert_eq!(whole.parts().synapse(id), bench.library.synapse(id));
    let kind = |node| &before.node(node).unwrap().kind;
    assert!(whole.parts().part(kind(circle)).is_some());
    assert!(whole.parts().part(kind(other)).is_none());

    bench.graph.remove_node(circle).unwrap();
    let cortex = whole.cortex();
    let empty = whole.graph().ways_in(cortex, whole.parts());
    assert_eq!(empty, [], "as it was when it was taken");
    let ways = bench
        .graph
        .ways_in(bench.graph.cortex(cortex.id()).unwrap(), &bench.library);
    assert_eq!(ways, [WayIn::Empty(pin(node, object))]);
}

#[test]
fn a_graph_takes_over_which_cortexes_are_closed_but_not_where_a_closed_box_was_moved_to() {
    let mut bench = Bench::new();
    let circle = bench.engram("Orange Circle");
    let at = |x| GraphPosition { x, y: 0.0 };
    let id = (bench.graph)
        .add_cortex("Dot", vec![circle], at(0.0), &bench.library)
        .unwrap();
    let open = bench.graph.clone();
    let mut closed = open.clone();
    closed.close_cortex(id, at(-14.0));

    let mut folded = open.clone();
    folded.keep_folds_of(&closed);
    assert_eq!(folded, closed);
    folded.keep_folds_of(&open);
    assert_eq!(folded, open);

    let mut moved = closed.clone();
    moved.move_cortex(id, at(50.0));
    let mut before = closed.clone();
    before.keep_folds_of(&moved);
    assert_eq!(before, closed);
}

#[test]
fn removing_a_node_takes_its_wires_and_layer_with_it() {
    let mut bench = Bench::new();
    let axis = bench.signal(SignalKind::Axis, 1);
    let xy = xy_position(&mut bench);
    let circle = bench.engram("Orange Circle");
    let stick_dot = bench.neuronode("Stick Dot");
    bench.connect(axis, pin(xy.node, xy.x)).unwrap();
    bench
        .connect(fixed(circle), pin(xy.node, xy.object))
        .unwrap();
    bench.connect(fixed(xy.node), fixed(stick_dot)).unwrap();
    bench
        .graph
        .set_layers(vec![stick_dot], &bench.library)
        .unwrap();

    bench.graph.remove_node(stick_dot).unwrap();

    assert!(bench.graph.node(stick_dot).is_none());
    assert_eq!(bench.graph.wires().len(), 2);
    assert!(bench.graph.layers().is_empty());
    assert_eq!(
        bench.graph.remove_node(stick_dot),
        Err(GraphError::UnknownNode(stick_dot))
    );
}

#[test]
fn disconnecting_an_input_frees_it_for_another_wire() {
    let mut bench = Bench::new();
    let first = bench.signal(SignalKind::Axis, 1);
    let second = bench.signal(SignalKind::Axis, 2);
    let xy = xy_position(&mut bench);
    bench.connect(first, pin(xy.node, xy.x)).unwrap();

    let removed = bench.graph.disconnect(pin(xy.node, xy.x)).unwrap();
    assert_eq!(removed.from, first);
    assert_eq!(bench.graph.disconnect(pin(xy.node, xy.x)), None);
    bench.connect(second, pin(xy.node, xy.x)).unwrap();
}

#[test]
fn a_moved_node_keeps_its_new_position() {
    let mut bench = Bench::new();
    let circle = bench.engram("Orange Circle");
    let to = GraphPosition { x: 120.0, y: -40.0 };

    bench.graph.move_node(circle, to).unwrap();

    assert_eq!(bench.graph.node(circle).unwrap().position, to);
}

#[test]
fn removing_a_pins_wires_takes_every_wire_at_that_pin_and_no_other() {
    let mut bench = Bench::new();
    let circle = bench.engram("Orange Circle");
    let mut tint = Synapse::new("Tint");
    let input = tint.add_object();
    let tint_id = tint.id();
    let tint = bench.synapse(tint);
    let layers = [bench.neuronode("Left"), bench.neuronode("Right")];
    bench.connect(fixed(circle), pin(tint, input)).unwrap();
    for layer in layers {
        bench.connect(fixed(tint), fixed(layer)).unwrap();
    }

    assert!(bench.graph.remove_pin_wires(tint_id, Port::Fixed));

    assert_eq!(bench.graph.wires().len(), 1);
    assert_eq!(bench.graph.wires()[0].to, pin(tint, input));
    assert!(!bench.graph.remove_pin_wires(tint_id, Port::Fixed));
}

#[test]
fn a_node_takes_over_the_size_and_folds_of_another() {
    let mut bench = Bench::new();
    let (one, other) = (bench.engram("One"), bench.engram("Other"));
    let size = GraphSize {
        width: Some(420.0),
        ..GraphSize::default()
    };
    bench.graph.resize_node(one, size).unwrap();
    bench.graph.toggle_section(one, Section::Look).unwrap();
    let folds = |graph: &Graph, id| graph.node(id).unwrap().folded.clone();
    assert_ne!(folds(&bench.graph, one), folds(&bench.graph, other));

    let like = bench.graph.node(one).unwrap().clone();
    bench.graph.show_like(other, &like).unwrap();
    assert_eq!(folds(&bench.graph, one), folds(&bench.graph, other));
    assert_eq!(bench.graph.node(other).unwrap().size, size);
    let gone = bench.engram("Gone");
    bench.graph.remove_node(gone).unwrap();
    assert!(bench.graph.show_like(gone, &like).is_err());
}

fn plugin_socket(node: NodeId) -> Endpoint {
    Endpoint {
        node,
        port: Port::Plugin,
    }
}

#[test]
fn a_plugin_goes_only_into_a_synapses_socket_for_plugins() {
    let mut bench = Bench::new();
    let youtube = bench.add(NodeKind::Plugin(PluginNode::new("youtube", "YouTube")));
    let mut banner = Synapse::new("Banner");
    let text = banner.add_input("Author", ValueType::Text);
    let node = bench.synapse(banner);

    let refused = bench.connect(fixed(youtube), pin(node, text)).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "YouTube gives a plugin, but Banner takes text"
    );
    bench.connect(fixed(youtube), plugin_socket(node)).unwrap();
    assert_eq!(bench.graph.plugins_on(node).collect::<Vec<_>>(), [youtube]);
    let circle = bench.engram("Circle");
    let refused = bench.connect(fixed(circle), plugin_socket(node));
    assert!(
        matches!(refused, Err(GraphError::TypeMismatch { .. })),
        "{refused:?}"
    );
}

#[test]
fn a_synapse_takes_several_plugins_but_not_two_of_one() {
    let mut bench = Bench::new();
    let youtube = || NodeKind::Plugin(PluginNode::new("youtube", "YouTube"));
    let (first, second) = (bench.add(youtube()), bench.add(youtube()));
    let twitch = bench.add(NodeKind::Plugin(PluginNode::new("twitch", "Twitch")));
    let chat = bench.synapse(Synapse::new("Chat"));
    let other = bench.synapse(Synapse::new("Super Chats"));

    bench.connect(fixed(first), plugin_socket(chat)).unwrap();
    bench.connect(fixed(twitch), plugin_socket(chat)).unwrap();
    let refused = bench
        .connect(fixed(second), plugin_socket(chat))
        .unwrap_err();
    assert_eq!(
        refused.to_string(),
        "Chat already has YouTube. Use another Synapse for a second one"
    );
    assert!(
        bench.connect(fixed(first), plugin_socket(chat)).is_err(),
        "the same node again"
    );
    let replaced = bench
        .graph
        .plug(fixed(second), plugin_socket(chat), &bench.library);
    assert!(
        replaced.is_err(),
        "plugging never takes another plugin's place"
    );
    assert_eq!(
        bench.graph.plugins_on(chat).collect::<Vec<_>>(),
        [first, twitch]
    );

    bench.connect(fixed(second), plugin_socket(other)).unwrap();
    bench
        .connect(fixed(first), plugin_socket(other))
        .unwrap_err();
    let one_node_two_synapses = bench.synapse(Synapse::new("History"));
    bench
        .connect(fixed(first), plugin_socket(one_node_two_synapses))
        .unwrap();
}

#[test]
fn a_trigger_goes_where_a_button_goes_and_needs_no_plugin_on_the_synapse() {
    let mut bench = Bench::new();
    let mut plugin = PluginNode::new("youtube", "YouTube");
    plugin.add_trigger("superchat.showing");
    let (id, _) = plugin.triggers().next().unwrap();
    let youtube = bench.add(NodeKind::Plugin(plugin));
    // WHY: the same trigger of a node that has none, such as one made before there were triggers.
    let without = bench.add(NodeKind::Plugin(PluginNode::new("youtube", "YouTube")));
    let mut alert = Synapse::new("Alert");
    let on = alert.add_input("On", ValueType::Boolean);
    let width = alert.add_input("Width", ValueType::Number);
    let node = bench.synapse(alert);
    let trigger = |node| Endpoint {
        node,
        port: Port::Trigger(id),
    };

    bench.connect(trigger(youtube), pin(node, on)).unwrap();
    assert_eq!(bench.graph.plugins_on(node).count(), 0);
    let (_, item) = bench.graph.trigger_at(trigger(youtube)).unwrap();
    assert_eq!(item, "superchat.showing");

    let refused = bench.connect(trigger(youtube), pin(node, width));
    assert!(
        matches!(refused, Err(GraphError::TypeMismatch { .. })),
        "{refused:?}"
    );
    let refused = bench.connect(trigger(youtube), plugin_socket(node));
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(bench.graph.trigger_at(trigger(without)), None);
    assert!(bench.connect(trigger(without), pin(node, on)).is_err());
}

#[test]
fn a_plugins_switches_are_changed_on_its_node_in_the_graph() {
    let mut bench = Bench::new();
    let youtube = bench.add(NodeKind::Plugin(PluginNode::new("youtube", "YouTube")));
    let circle = bench.engram("Circle");

    assert!(
        bench
            .graph
            .plugin_mut(youtube)
            .unwrap()
            .switch("chat.author", true)
    );
    assert!(bench.graph.plugin_mut(circle).is_none());
    let NodeKind::Plugin(plugin) = &bench.graph.node(youtube).unwrap().kind else {
        panic!("a plugin");
    };
    assert!(plugin.is_on("chat.author"));
    assert_eq!(bench.graph.label(youtube, &bench.library), "YouTube");
}

#[test]
fn one_axis_drives_three_synapses_and_ten_signals_of_one_device_are_in_use_together() {
    let mut bench = Bench::new();
    let node = bench.add(NodeKind::Device(stick()));
    let axis = signal_of(node, SignalKind::Axis, 1);
    for _ in 0..3 {
        let xy = xy_position(&mut bench);
        bench.connect(axis, pin(xy.node, xy.x)).unwrap();
    }
    let mut synapse = Synapse::new("Lights");
    let inputs: Vec<PinId> = (0..9)
        .map(|_| synapse.add_input("In", ValueType::Boolean))
        .collect();
    let lights = bench.synapse(synapse);
    for (number, input) in (12..).zip(inputs) {
        let button = signal_of(node, SignalKind::Button, number);
        bench.connect(button, pin(lights, input)).unwrap();
    }

    let in_use = bench.graph.signals_in_use(node);

    assert_eq!(in_use.len(), 10);
    assert_eq!(in_use[0], (SignalKind::Axis, NonZeroU16::MIN));
    assert!(in_use[1..].is_sorted_by_key(|(_, number)| *number));
}

#[test]
fn a_device_twice_in_a_graph_loses_only_the_wires_of_the_node_taken_off() {
    let mut bench = Bench::new();
    let first = bench.signal(SignalKind::Axis, 1);
    let second = bench.signal(SignalKind::Axis, 1);
    let xy = xy_position(&mut bench);
    bench.connect(first, pin(xy.node, xy.x)).unwrap();
    bench.connect(second, pin(xy.node, xy.y)).unwrap();

    bench.graph.remove_node(first.node).unwrap();

    let left: Vec<Endpoint> = bench.graph.wires().iter().map(|wire| wire.from).collect();
    assert_eq!(left, [second]);
    let device = bench.graph.signal_at(second).unwrap().device;
    assert_eq!(device, stick().device);
}

#[test]
fn a_new_device_opens_with_its_first_buttons_and_without_its_details() {
    let mut bench = Bench::new();
    let id = bench.add(NodeKind::Device(stick()));
    let folded = &bench.graph.node(id).unwrap().folded;
    assert!(folded.iter().eq([&Section::DeviceInfo]));
    let node = bench.graph.device_mut(id).unwrap();
    assert!(node.open_groups.iter().eq([&0]));
    let group = |number| button_group(NonZeroU16::new(number).unwrap());
    assert_eq!([1, 8, 9, 33].map(group), [0, 0, 1, 4]);
}

#[test]
fn a_kinesis_plugs_into_synapses_only_one_into_each() {
    let mut bench = Bench::new();
    let engram = bench.engram("Dot");
    let neuronode = bench.neuronode("Layer");
    let mut takes = Synapse::new("Move");
    let object = takes.add_object();
    let takes = bench.synapse(takes);
    let bare = bench.synapse(Synapse::new("Bare"));
    let [first, second] = ["First", "Second"].map(|name| {
        let kinesis = Kinesis::new(name);
        let kind = NodeKind::Kinesis(kinesis.id());
        bench.library.insert_kinesis(kinesis);
        bench.add(kind)
    });
    let fixed = |node| Endpoint {
        node,
        port: Port::Fixed,
    };
    let socket = |node| Endpoint {
        node,
        port: Port::Kinesis,
    };

    bench.connect(fixed(first), socket(takes)).unwrap();
    bench.connect(fixed(first), socket(bare)).unwrap();
    assert_eq!(bench.graph.kinesis_on(takes), Some(first));
    let fed: Vec<NodeId> = bench.graph.synapses_of_kinesis(first).collect();
    assert_eq!(fed, [takes, bare]);
    assert_eq!(
        bench.connect(fixed(second), socket(takes)),
        Err(GraphError::InputTaken {
            node: "Move".to_owned()
        })
    );
    let on_a_drawing = Endpoint {
        node: takes,
        port: Port::Pin(object),
    };
    for to in [on_a_drawing, fixed(neuronode)] {
        let refused = bench.connect(fixed(second), to);
        assert!(
            matches!(
                refused,
                Err(GraphError::TypeMismatch {
                    output: PinType::Kinesis,
                    input: PinType::Object,
                    ..
                })
            ),
            "{refused:?}"
        );
    }
    let refused = bench.connect(fixed(engram), socket(bare));
    assert!(refused.is_err(), "an Engram is no Kinesis");

    bench.graph.remove_node(first).unwrap();
    assert_eq!(bench.graph.kinesis_on(takes), None);
}

#[test]
fn a_new_glia_opens_with_every_group_folded() {
    let mut bench = Bench::new();
    let glia = Glia::new("Look");
    let kind = NodeKind::Glia(glia.id());
    bench.library.insert_glia(glia);
    let id = bench.add(kind);
    let folded = &bench.graph.node(id).unwrap().folded;
    assert!(folded.iter().eq([
        &Section::Blending,
        &Section::OuterGlow,
        &Section::InnerGlow,
        &Section::Shadow,
        &Section::Blur,
        &Section::Gradient,
        &Section::EdgeFade,
        &Section::Tint,
        &Section::Pulse
    ]));
}

#[test]
fn a_glia_plugs_into_synapses_only_one_into_each_and_not_where_a_kinesis_goes() {
    let mut bench = Bench::new();
    let neuronode = bench.neuronode("Layer");
    let takes = bench.synapse(Synapse::new("Faint"));
    let bare = bench.synapse(Synapse::new("Bare"));
    let [first, second] = ["First", "Second"].map(|name| {
        let glia = Glia::new(name);
        let kind = NodeKind::Glia(glia.id());
        bench.library.insert_glia(glia);
        bench.add(kind)
    });
    let fixed = |node| Endpoint {
        node,
        port: Port::Fixed,
    };
    let socket = |node| Endpoint {
        node,
        port: Port::Glia,
    };

    bench.connect(fixed(first), socket(takes)).unwrap();
    bench.connect(fixed(first), socket(bare)).unwrap();
    assert_eq!(bench.graph.glia_on(takes), Some(first));
    assert_eq!(bench.graph.kinesis_on(takes), None);
    let fed: Vec<NodeId> = bench.graph.synapses_of_glia(first).collect();
    assert_eq!(fed, [takes, bare]);
    assert_eq!(
        bench.connect(fixed(second), socket(takes)),
        Err(GraphError::InputTaken {
            node: "Faint".to_owned()
        })
    );
    let kinesis_socket = Endpoint {
        node: takes,
        port: Port::Kinesis,
    };
    for (to, input) in [
        (kinesis_socket, PinType::Kinesis),
        (fixed(neuronode), PinType::Object),
    ] {
        let refused = bench.connect(fixed(second), to);
        assert_eq!(
            refused,
            Err(GraphError::TypeMismatch {
                from: "Second".to_owned(),
                to: bench.graph.label(to.node, &bench.library),
                output: PinType::Glia,
                input,
            })
        );
    }

    bench.graph.remove_node(first).unwrap();
    assert_eq!(bench.graph.glia_on(takes), None);
}
