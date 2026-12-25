//! The rules a Vizlet's graph follows: which wires it refuses, the order it evaluates in, and
//! what it derives (Live or Static), shown on the mockup's Stick Dot chain.

use std::num::NonZeroU16;

use starvizion_model::{
    DeviceIdentity, DeviceNode, Endpoint, Engram, Graph, GraphError, GraphPosition, Library, Look,
    NeuroNode, NeuroNodeMode, NodeId, NodeKind, PinId, Port, Preset, Rgba, Section, SignalKind,
    SourceSignal, Synapse, ValueType, Wire, button_group,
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
    synapse.slots.x = Some("X".to_owned());
    synapse.slots.y = Some("Y".to_owned());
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
fn a_node_is_in_one_group_at_most() {
    let mut bench = Bench::new();
    let circle = bench.engram("Orange Circle");
    let stick_dot = bench.neuronode("Stick Dot");
    let at = GraphPosition::default();
    bench
        .graph
        .add_group(
            "Stick Dot with Halo",
            vec![circle, stick_dot],
            at,
            &bench.library,
        )
        .unwrap();

    let again = bench
        .graph
        .add_group("Another", vec![circle], at, &bench.library);
    assert_eq!(
        again,
        Err(GraphError::AlreadyGrouped {
            node: "Orange Circle".to_owned(),
            group: "Stick Dot with Halo".to_owned()
        })
    );
}

#[test]
fn removing_a_node_takes_its_wires_layer_and_group_membership_with_it() {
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
    let at = GraphPosition::default();
    bench
        .graph
        .add_group("Dot", vec![stick_dot, circle], at, &bench.library)
        .unwrap();

    bench.graph.remove_node(stick_dot).unwrap();

    assert!(bench.graph.node(stick_dot).is_none());
    assert_eq!(bench.graph.wires().len(), 2);
    assert!(bench.graph.layers().is_empty());
    assert_eq!(bench.graph.groups()[0].members, [circle]);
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

/// One of the Vizlet node's outputs.
fn vizlet(port: Port) -> Endpoint {
    Endpoint {
        node: NodeId::VIZLET,
        port,
    }
}

#[test]
fn the_vizlet_size_wires_into_a_synapse_that_draws_on_the_same_vizlet() {
    let mut bench = Bench::new();
    let xy = xy_position(&mut bench);
    let dot = bench.engram("Dot");
    let layer = bench.neuronode("Stick Dot");
    bench.connect(fixed(dot), pin(xy.node, xy.object)).unwrap();
    bench.connect(fixed(xy.node), fixed(layer)).unwrap();
    bench.graph.set_layers(vec![layer], &bench.library).unwrap();

    bench
        .connect(vizlet(Port::VizletWidth), pin(xy.node, xy.x))
        .unwrap();
    bench
        .connect(vizlet(Port::VizletHeight), pin(xy.node, xy.y))
        .unwrap();

    let analysis = bench.graph.analyse(&bench.library).unwrap();
    let order = analysis.evaluation_order();
    assert_eq!(
        order.len(),
        bench.graph.nodes().len(),
        "every node, no Vizlet node"
    );
    assert!(!order.contains(&NodeId::VIZLET));
    let place = |node| order.iter().position(|&id| id == node).unwrap();
    assert!(place(xy.node) < place(layer));
}

#[test]
fn the_vizlet_size_is_a_number_read_only() {
    let mut bench = Bench::new();
    let axis = bench.signal(SignalKind::Axis, 1);
    let library = &bench.library;
    for port in [Port::VizletWidth, Port::VizletHeight] {
        assert_eq!(
            bench.graph.output_type(vizlet(port), library),
            Ok(starvizion_model::PinType::Value(ValueType::Number))
        );
    }
    for port in [Port::Fixed, axis.port] {
        assert!(
            matches!(
                bench.graph.output_type(vizlet(port), library),
                Err(GraphError::NoSuchOutput { .. })
            ),
            "{port:?} is not an output of the Vizlet node"
        );
    }

    let into_vizlet = bench.connect(axis, vizlet(Port::VizletWidth));

    assert!(
        matches!(&into_vizlet, Err(GraphError::NoSuchInput { node }) if node == "the Vizlet"),
        "{into_vizlet:?}"
    );
    assert!(bench.graph.wires().is_empty());
}

#[test]
fn the_vizlet_size_does_not_make_a_neuronode_live() {
    let mut bench = Bench::new();
    let xy = xy_position(&mut bench);
    let dot = bench.engram("Dot");
    let layer = bench.neuronode("Frame");
    bench.connect(fixed(dot), pin(xy.node, xy.object)).unwrap();
    bench.connect(fixed(xy.node), fixed(layer)).unwrap();

    bench
        .connect(vizlet(Port::VizletWidth), pin(xy.node, xy.x))
        .unwrap();

    assert_eq!(bench.neuronode_mode(layer), NeuroNodeMode::Static);
}

#[test]
fn a_vizlet_size_wire_is_one_wire_per_input_like_any_other() {
    let mut bench = Bench::new();
    let xy = xy_position(&mut bench);
    bench
        .connect(vizlet(Port::VizletWidth), pin(xy.node, xy.x))
        .unwrap();

    let again = bench.connect(vizlet(Port::VizletHeight), pin(xy.node, xy.x));

    assert!(
        matches!(again, Err(GraphError::InputTaken { .. })),
        "{again:?}"
    );
}

#[test]
fn a_youtube_field_wires_into_an_input_of_its_type_only() {
    let mut bench = Bench::new();
    let author = bench.add(NodeKind::Source(SourceSignal::new(
        "youtube",
        "superchat.author",
    )));
    let mut banner = Synapse::new("Banner");
    let text = banner.add_input("Author", ValueType::Text);
    let number = banner.add_input("Amount", ValueType::Number);
    let node = bench.synapse(banner);

    bench.connect(fixed(author), pin(node, text)).unwrap();
    let refused = bench.connect(fixed(author), pin(node, number)).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "YouTube superchat.author gives text, but Banner takes a number"
    );
}

#[test]
fn a_field_can_be_in_a_graph_twice_and_one_it_does_not_have_has_no_output() {
    let mut bench = Bench::new();
    let field = || NodeKind::Source(SourceSignal::new("youtube", "chat.message"));
    bench.add(field());
    bench.add(field());
    let unknown = bench.add(NodeKind::Source(SourceSignal::new(
        "twitch",
        "raid.viewers",
    )));
    let mut synapse = Synapse::new("Raid");
    let input = synapse.add_input("Viewers", ValueType::Number);
    let node = bench.synapse(synapse);

    let refused = bench.connect(fixed(unknown), pin(node, input));
    assert!(
        matches!(refused, Err(GraphError::NoSuchOutput { .. })),
        "{refused:?}"
    );
}

#[test]
fn only_a_showing_field_takes_seconds() {
    let mut bench = Bench::new();
    let showing = bench.add(NodeKind::Source(SourceSignal::new(
        "youtube",
        "chat.showing",
    )));
    let age = bench.add(NodeKind::Source(SourceSignal::new("youtube", "chat.age")));
    let seconds = std::num::NonZeroU16::new(8).unwrap();

    assert!(bench.graph.set_showing_seconds(showing, seconds));
    assert!(
        !bench.graph.set_showing_seconds(showing, seconds),
        "the same again"
    );
    assert!(!bench.graph.set_showing_seconds(age, seconds));
    let NodeKind::Source(signal) = &bench.graph.node(showing).unwrap().kind else {
        panic!("a source field");
    };
    assert_eq!(signal.showing_seconds(), 8);
}

#[test]
fn only_a_history_field_takes_a_line_count() {
    let mut bench = Bench::new();
    let history = bench.add(NodeKind::Source(SourceSignal::new(
        "youtube",
        "chat.history",
    )));
    let message = bench.add(NodeKind::Source(SourceSignal::new(
        "youtube",
        "chat.message",
    )));
    let lines = std::num::NonZeroU8::new(12).unwrap();

    assert!(bench.graph.set_history_lines(history, lines));
    assert!(
        !bench.graph.set_history_lines(history, lines),
        "the same again"
    );
    assert!(!bench.graph.set_history_lines(message, lines));
    let NodeKind::Source(signal) = &bench.graph.node(history).unwrap().kind else {
        panic!("a source field");
    };
    assert_eq!(signal.history_lines(), 12);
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
