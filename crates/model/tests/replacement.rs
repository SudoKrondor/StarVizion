//! Another device in the place of the one a Vizlet was made with (D65): which wires follow which
//! Signal, and what comes back with the first device.

use std::num::NonZeroU16;

use starvizion_model::{
    DeviceIdentity, DeviceNode, Endpoint, Graph, GraphPosition, Library, NodeId, NodeKind,
    OldSignalId, PinId, Port, SignalKind, SignalNaming, Synapse, ValueType,
};

const AXIS: SignalKind = SignalKind::Axis;
const BUTTON: SignalKind = SignalKind::Button;

fn number(number: u16) -> NonZeroU16 {
    NonZeroU16::new(number).unwrap()
}

/// Their throttle: 4 axes and 30 buttons, axis 3 named.
fn theirs() -> DeviceNode {
    let device = DeviceIdentity::new(0x044f, 0x0404, Some("T1"), "their port");
    let mut node = DeviceNode::new(device, "Warthog", 4, 30);
    node.name = "Throttle".to_owned();
    node.signals.push(SignalNaming {
        kind: AXIS,
        number: number(3),
        name: "ForwardThrust".to_owned(),
    });
    node
}

/// The user's own: 6 axes and 20 buttons.
fn mine() -> DeviceNode {
    let device = DeviceIdentity::new(0x3344, 0x0194, Some("M1"), "my port");
    DeviceNode::new(device, "STECS", 6, 20)
}

fn third() -> DeviceNode {
    let device = DeviceIdentity::new(0x06a3, 0x0c2d, None, "a third port");
    DeviceNode::new(device, "Quadrant", 3, 6)
}

struct Bench {
    graph: Graph,
    library: Library,
}

impl Bench {
    fn new() -> Bench {
        Bench {
            graph: Graph::default(),
            library: Library::default(),
        }
    }

    fn device(&mut self, node: DeviceNode) -> NodeId {
        let at = GraphPosition::default();
        let kind = NodeKind::Device(node);
        self.graph.add_node(kind, at, &self.library).unwrap()
    }

    /// Wires a Signal into a Synapse of its own, and returns the input.
    fn wire(&mut self, node: NodeId, kind: SignalKind, signal: u16) -> Endpoint {
        let mut synapse = Synapse::new("Reader");
        let input: PinId = synapse.add_input(
            "In",
            match kind {
                SignalKind::Axis => ValueType::Number,
                SignalKind::Button => ValueType::Boolean,
            },
        );
        let id = synapse.id();
        self.library.insert_synapse(synapse);
        let at = GraphPosition::default();
        let kind_of = NodeKind::Synapse(id);
        let to = Endpoint {
            node: self.graph.add_node(kind_of, at, &self.library).unwrap(),
            port: Port::Pin(input),
        };
        let from = Endpoint {
            node,
            port: Port::Signal(kind, number(signal)),
        };
        self.graph.connect(from, to, &self.library).unwrap();
        to
    }

    /// The Signal an input reads: its device's model, and the kind and number.
    fn reads(&self, to: Endpoint) -> Option<(String, SignalKind, u16)> {
        let wire = self.graph.wires().iter().find(|wire| wire.to == to);
        let from = wire.expect("the wire stays").from;
        let signal = self.graph.signal_at(from)?;
        let model = self.graph.device(from.node).unwrap().model.clone();
        assert_eq!(signal.device, self.graph.device(from.node).unwrap().device);
        Some((model, signal.kind, signal.number.get()))
    }

    /// The Match Signals list: each old Signal's kind and number, and the one doing its job.
    fn lines(&self, node: NodeId) -> Vec<(SignalKind, u16, Option<u16>)> {
        let lines = self.graph.lines_to_match(node).into_iter();
        lines
            .map(|(_, line)| (line.kind, line.number.get(), line.now.map(NonZeroU16::get)))
            .collect()
    }

    fn line(&self, node: NodeId, kind: SignalKind, signal: u16) -> OldSignalId {
        let lines = self.graph.lines_to_match(node);
        let mut lines = lines.iter().map(|(_, line)| line);
        let found = lines.find(|line| (line.kind, line.number.get()) == (kind, signal));
        found.expect("it has a line").id
    }
}

fn stecs(kind: SignalKind, number: u16) -> Option<(String, SignalKind, u16)> {
    Some(("STECS".to_owned(), kind, number))
}

#[test]
fn the_same_numbers_are_matched_and_what_the_new_device_lacks_waits() {
    let mut bench = Bench::new();
    let node = bench.device(theirs());
    let thrust = bench.wire(node, AXIS, 3);
    let gear = bench.wire(node, BUTTON, 24);

    assert_eq!(bench.graph.change_device(node, &mine()), [node]);

    assert_eq!(bench.reads(thrust), stecs(AXIS, 3));
    assert_eq!(bench.reads(gear), None, "button 24 is not there");
    let expected = [(AXIS, 3, Some(3)), (BUTTON, 24, None)];
    assert_eq!(bench.lines(node), expected);
    let lines = bench.graph.lines_to_match(node);
    let names = (lines[0].0.name.as_str(), lines[0].1.name.as_str());
    assert_eq!(names, ("Throttle", "ForwardThrust"));
    assert_eq!(bench.graph.signals_in_use(node), [(AXIS, number(3))]);
}

#[test]
fn a_changed_line_moves_every_wire_of_its_signal_and_no_other() {
    let mut bench = Bench::new();
    let node = bench.device(theirs());
    let thrust = [bench.wire(node, AXIS, 3), bench.wire(node, AXIS, 3)];
    let other = bench.wire(node, AXIS, 2);
    bench.graph.change_device(node, &mine());

    let line = bench.line(node, AXIS, 3);
    assert!(bench.graph.set_match(node, line, Some(number(1))));

    assert_eq!(
        thrust.map(|to| bench.reads(to)),
        [stecs(AXIS, 1), stecs(AXIS, 1)]
    );
    assert_eq!(bench.reads(other), stecs(AXIS, 2));
    assert!(
        !bench.graph.set_match(node, line, Some(number(1))),
        "as it is"
    );
}

#[test]
fn two_lines_never_share_a_signal_they_trade() {
    let mut bench = Bench::new();
    let node = bench.device(theirs());
    bench.wire(node, AXIS, 1);
    bench.wire(node, AXIS, 3);
    bench.wire(node, BUTTON, 5);
    bench.wire(node, BUTTON, 24);
    bench.graph.change_device(node, &mine());

    let three = bench.line(node, AXIS, 3);
    bench.graph.set_match(node, three, Some(number(1)));
    let waiting = bench.line(node, BUTTON, 24);
    bench.graph.set_match(node, waiting, Some(number(5)));

    let expected = [
        (AXIS, 1, Some(3)),
        (AXIS, 3, Some(1)),
        (BUTTON, 5, None),
        (BUTTON, 24, Some(5)),
    ];
    assert_eq!(bench.lines(node), expected);
}

#[test]
fn the_first_device_back_puts_every_wire_back_after_two_changes() {
    let mut bench = Bench::new();
    let node = bench.device(theirs());
    for (kind, number) in [(AXIS, 1), (AXIS, 3), (BUTTON, 24)] {
        bench.wire(node, kind, number);
    }
    let before = bench.graph.clone();
    bench.graph.change_device(node, &mine());
    let line = bench.line(node, AXIS, 3);
    bench.graph.set_match(node, line, Some(number(1)));
    bench.graph.change_device(node, &third());
    let expected = [(AXIS, 1, Some(1)), (AXIS, 3, Some(3)), (BUTTON, 24, None)];
    assert_eq!(bench.lines(node), expected, "matched again");

    bench.graph.change_device(node, &theirs());

    assert_eq!(bench.graph, before, "names, wires and all");
}

#[test]
fn a_wire_made_after_the_change_gets_a_line_only_with_the_next_change() {
    let mut bench = Bench::new();
    let node = bench.device(theirs());
    let old = bench.wire(node, AXIS, 3);
    bench.graph.change_device(node, &mine());
    let new = bench.wire(node, AXIS, 6);
    assert_eq!(bench.lines(node).len(), 1);

    bench.graph.change_device(node, &third());
    assert_eq!(bench.lines(node), [(AXIS, 3, Some(3)), (AXIS, 6, None)]);

    bench.graph.change_device(node, &mine());
    assert_eq!(bench.reads(new), stecs(AXIS, 6), "its own device is back");
    assert_eq!(bench.reads(old), stecs(AXIS, 3));
    assert_eq!(bench.lines(node).len(), 1);
}

#[test]
fn a_match_counts_for_both_copies_of_the_device_and_for_no_other_node() {
    let mut bench = Bench::new();
    let copies = [bench.device(theirs()), bench.device(theirs())];
    let own = bench.device(mine());
    let wires = copies.map(|node| bench.wire(node, AXIS, 3));
    let untouched = bench.wire(own, AXIS, 3);

    assert_eq!(bench.graph.change_device(copies[1], &mine()), copies);
    let line = bench.line(copies[0], AXIS, 3);
    bench.graph.set_match(copies[0], line, Some(number(5)));

    assert_eq!(
        wires.map(|to| bench.reads(to)),
        [stecs(AXIS, 5), stecs(AXIS, 5)]
    );
    assert_eq!(bench.reads(untouched), stecs(AXIS, 3));

    bench.graph.change_device(own, &third());
    assert_eq!(bench.reads(wires[0]), stecs(AXIS, 5), "the copies stay");
}

#[test]
fn the_device_that_is_there_already_changes_nothing() {
    let mut bench = Bench::new();
    let node = bench.device(mine());
    bench.wire(node, AXIS, 1);
    let mut moved = mine();
    moved.device = DeviceIdentity::new(0x3344, 0x0194, Some("M1"), "another port");
    let before = bench.graph.clone();
    assert!(bench.graph.change_device(node, &moved).is_empty());
    assert_eq!(bench.graph, before);
}

#[test]
fn one_signal_takes_over_one_line_and_the_node_is_left_without_a_wire() {
    let mut bench = Bench::new();
    let node = bench.device(theirs());
    let own = bench.device(mine());
    let thrust = bench.wire(node, AXIS, 3);
    let gear = bench.wire(node, BUTTON, 24);
    let of_mine = |kind, signal| Endpoint {
        node: own,
        port: Port::Signal(kind, number(signal)),
    };
    let theirs = |kind, signal| Port::Signal(kind, number(signal));

    let left = bench
        .graph
        .take_over(node, theirs(AXIS, 3), of_mine(AXIS, 1));
    assert!(left.is_empty());
    assert_eq!(bench.reads(thrust), stecs(AXIS, 1));
    assert_eq!(bench.graph.signals_in_use(node), [(BUTTON, number(24))]);

    let left = bench
        .graph
        .take_over(node, theirs(BUTTON, 24), of_mine(BUTTON, 2));
    assert_eq!(left, [node]);
    assert_eq!(bench.reads(gear), stecs(BUTTON, 2));
}

#[test]
fn a_line_goes_with_its_last_wire_and_the_list_with_its_last_node() {
    let mut bench = Bench::new();
    let node = bench.device(theirs());
    let thrust = bench.wire(node, AXIS, 3);
    bench.wire(node, AXIS, 1);
    bench.graph.change_device(node, &mine());

    bench.graph.disconnect(thrust);
    assert_eq!(bench.lines(node), [(AXIS, 1, Some(1))]);
    let line = bench.line(node, AXIS, 1);
    bench.graph.set_match(node, line, Some(number(3)));
    assert_eq!(bench.lines(node), [(AXIS, 1, Some(3))]);

    bench.graph.remove_node(node).unwrap();
    let again = bench.device(theirs());
    assert!(bench.graph.replacement(again).is_none());
}

#[test]
fn only_a_stick_without_a_serial_needs_its_port() {
    let stick = |serial, path| DeviceIdentity::new(0x231d, 0x0200, serial, path);
    let (left, right) = (stick(None, "a"), stick(None, "b"));
    assert!(left.needs_its_port(&[left.clone(), right.clone()]));
    assert!(
        !left.needs_its_port(std::slice::from_ref(&left)),
        "the only one"
    );
    let serials = [stick(Some("A1"), "a"), stick(Some("B2"), "b")];
    assert!(serials.iter().all(|one| !one.needs_its_port(&serials)));
    assert!(right.needs_its_port(&serials[..1]));
}

#[test]
fn a_device_copied_to_another_graph_takes_the_devices_before_it_along_once() {
    let mut bench = Bench::new();
    let node = bench.device(theirs());
    bench.wire(node, AXIS, 3);
    bench.graph.change_device(node, &mine());
    let device = bench.graph.device(node).unwrap().clone();

    let mut other = Bench::new();
    // Another device there has something before it too, so the ids are not free.
    let there = other.device(theirs());
    other.wire(there, AXIS, 3);
    other.graph.change_device(there, &third());
    let copies = [0, 1].map(|_| {
        let copy = other.graph.with_former_of(&bench.graph, &device);
        other.device(copy)
    });
    let former = |graph: &Graph, node| graph.replacement(node).unwrap().devices().to_vec();
    for copy in copies {
        assert_eq!(former(&other.graph, copy), former(&bench.graph, node));
    }
    assert_eq!(other.graph.nodes_alike(copies[0]), copies);
    assert_eq!(other.graph.nodes_alike(there), [there]);

    let plain = other.graph.with_former_of(&bench.graph, &theirs());
    assert_eq!(plain.replacement, None);
}
