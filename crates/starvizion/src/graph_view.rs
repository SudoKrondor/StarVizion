//! A Vizlet's graph as egui-snarl shows it, and edits made there turned back into the model's
//! terms (`docs/ui-layout.md`, Document Tabs and the Graph). The model never sees egui-snarl.
//!
//! The model's [`Graph`] is the one source of truth. [`sync`] brings the shown graph in line with
//! it before every frame: it keeps each node's snarl id for as long as the node exists, so
//! egui-snarl's selection never jumps to another node, and it redraws every wire from the model.
//! The Vizlet node is implied in the model; here it is a node whose input pins are the layers, top
//! first, plus one free pin to add a layer.

use std::collections::HashMap;

use eframe::egui::pos2;
use egui_snarl::{InPinId, NodeId as SnarlId, OutPinId, Snarl};
use starvizion_model::{
    Analysis, Endpoint, Engram, Graph, GraphError, GraphPosition, Library, NeuroNodeMode, Node,
    NodeId, NodeKind, Port, Shape, Signal, SignalKind, Slots, SynapseKind, ValueType, Vizlet,
};

/// One node as the graph shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct GraphNode {
    pub source: Source,
    pub title: String,
    pub tint: Tint,
    /// Sensory or Motor on a Synapse, Live or Static on a NeuroNode: derived, never set.
    pub badge: Option<Badge>,
    /// The one line under the node, such as an Engram's shape and size.
    pub summary: Option<String>,
    pub inputs: Vec<GraphPin>,
    pub outputs: Vec<GraphPin>,
}

/// Which model node a shown node stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    /// The Vizlet node, implied by the model's layer list.
    Vizlet,
    Node(NodeId),
}

/// The header colour: what kind of node it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    Signal,
    SensorySynapse,
    MotorSynapse,
    Engram,
    NeuroNode,
    Vizlet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Badge {
    Sensory,
    Motor,
    Live,
    Static,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraphPin {
    pub label: String,
    pub kind: PinKind,
    pub role: PinRole,
}

/// What a pin carries, which sets its shape and colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinKind {
    Value(ValueType),
    /// An Engram, changed or not.
    Object,
    /// A NeuroNode as one of the Vizlet's layers.
    Layer,
}

/// What a pin is in the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinRole {
    Port(Port),
    /// A NeuroNode's way into the Vizlet node.
    LayerOutput,
    /// The Vizlet node's layer pin at this place, top first; one past the last layer is the free
    /// pin.
    Layer(usize),
}

/// What a wire dropped onto an input asks the model to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireEdit {
    Connect {
        from: Endpoint,
        to: Endpoint,
    },
    /// Put the NeuroNode at this place in the layer list, moving it if it is already a layer.
    PlaceLayer {
        node: NodeId,
        at: usize,
    },
    Refuse(&'static str),
}

/// What taking the wire off an input asks the model to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unwire {
    Input(Endpoint),
    /// Take the layer at this place off the Vizlet.
    Layer(usize),
}

/// Brings `snarl` in line with the Vizlet's graph: removes nodes the graph no longer has, updates
/// the rest and their positions, adds new ones, and lays every wire again. `signal_title` is
/// how a Signal is shown, with the user's names.
pub fn sync(
    snarl: &mut Snarl<GraphNode>,
    vizlet: &Vizlet,
    library: &Library,
    signal_title: &dyn Fn(&Signal) -> String,
) {
    let graph = &vizlet.graph;
    // WHY: a hand-edited graph with a loop cannot be analysed; it is still shown, without badges.
    let analysis = graph.analyse(library).ok();
    let stale: Vec<SnarlId> = snarl
        .node_ids()
        .filter(|(_, node)| match node.source {
            Source::Vizlet => false,
            Source::Node(id) => graph.node(id).is_none(),
        })
        .map(|(id, _)| id)
        .collect();
    for id in stale {
        snarl.remove_node(id);
    }
    let mut shown: HashMap<Source, SnarlId> = snarl
        .node_ids()
        .map(|(id, node)| (node.source, id))
        .collect();
    let vizlet_node = describe_vizlet(vizlet);
    put(snarl, &mut shown, graph.vizlet_node_position, vizlet_node);
    for node in graph.nodes() {
        let described = describe(node, graph, library, analysis.as_ref(), signal_title);
        put(snarl, &mut shown, node.position, described);
    }
    lay_wires(snarl, graph, &shown);
}

/// Copies where the user dragged nodes back into the graph. Returns whether any node moved.
pub fn read_positions(snarl: &Snarl<GraphNode>, graph: &mut Graph) -> bool {
    let mut moved = false;
    for (_, pos, node) in snarl.nodes_pos_ids() {
        let position = GraphPosition { x: pos.x, y: pos.y };
        match node.source {
            Source::Vizlet => {
                if graph.vizlet_node_position != position {
                    graph.vizlet_node_position = position;
                    moved = true;
                }
            }
            Source::Node(id) => {
                let Some(stored) = graph.node(id) else {
                    continue;
                };
                if stored.position != position {
                    graph
                        .move_node(id, position)
                        .expect("the node was just found in the graph");
                    moved = true;
                }
            }
        }
    }
    moved
}

/// What a wire from `from` into `to` means in the model.
pub fn wire_edit(snarl: &Snarl<GraphNode>, from: OutPinId, to: InPinId) -> WireEdit {
    let out_node = &snarl[from.node];
    let in_node = &snarl[to.node];
    let out_role = out_node.outputs[from.output].role;
    let in_role = in_node.inputs[to.input].role;
    match (out_node.source, out_role, in_node.source, in_role) {
        (
            Source::Node(from_node),
            PinRole::Port(from_port),
            Source::Node(to_node),
            PinRole::Port(to_port),
        ) => WireEdit::Connect {
            from: Endpoint {
                node: from_node,
                port: from_port,
            },
            to: Endpoint {
                node: to_node,
                port: to_port,
            },
        },
        (Source::Node(node), PinRole::LayerOutput, Source::Vizlet, PinRole::Layer(at)) => {
            WireEdit::PlaceLayer { node, at }
        }
        (_, PinRole::LayerOutput, _, _) => {
            WireEdit::Refuse("a NeuroNode's Layer goes only into the Vizlet node")
        }
        _ => WireEdit::Refuse("only a NeuroNode's Layer goes into the Vizlet node"),
    }
}

/// What taking the wire off `to` means in the model; `None` for a pin that is not the model's,
/// such as the Vizlet node's free layer pin.
pub fn unwire(snarl: &Snarl<GraphNode>, to: InPinId) -> Option<Unwire> {
    let node = &snarl[to.node];
    match (node.source, node.inputs[to.input].role) {
        (Source::Node(node), PinRole::Port(port)) => Some(Unwire::Input(Endpoint { node, port })),
        (Source::Vizlet, PinRole::Layer(at)) => Some(Unwire::Layer(at)),
        _ => None,
    }
}

/// Puts `node` at place `at` of the layer list (first = top), moving it if it is a layer already.
///
/// # Errors
///
/// If `node` is not a NeuroNode of this graph.
pub fn place_layer(
    graph: &mut Graph,
    node: NodeId,
    at: usize,
    library: &Library,
) -> Result<(), GraphError> {
    let mut layers = graph.layers().to_vec();
    let at = match layers.iter().position(|&layer| layer == node) {
        Some(old) => {
            layers.remove(old);
            if old < at { at - 1 } else { at }
        }
        None => at,
    };
    layers.insert(at.min(layers.len()), node);
    graph.set_layers(layers, library)
}

/// Takes the layer at place `at` off the Vizlet; the NeuroNode stays in the graph.
pub fn remove_layer(graph: &mut Graph, at: usize, library: &Library) -> Result<(), GraphError> {
    let mut layers = graph.layers().to_vec();
    if at < layers.len() {
        layers.remove(at);
    }
    graph.set_layers(layers, library)
}

/// Updates the shown node for `node.source`, or adds it.
fn put(
    snarl: &mut Snarl<GraphNode>,
    shown: &mut HashMap<Source, SnarlId>,
    position: GraphPosition,
    node: GraphNode,
) {
    let pos = pos2(position.x, position.y);
    let Some(&id) = shown.get(&node.source) else {
        let source = node.source;
        let id = snarl.insert_node(pos, node);
        shown.insert(source, id);
        return;
    };
    let info = snarl
        .get_node_info_mut(id)
        .expect("ids in `shown` are nodes of this snarl");
    info.pos = pos;
    if info.value != node {
        info.value = node;
    }
}

/// Lays every wire of the graph, and one from each layer's NeuroNode into the Vizlet node.
fn lay_wires(snarl: &mut Snarl<GraphNode>, graph: &Graph, shown: &HashMap<Source, SnarlId>) {
    let laid: Vec<(OutPinId, InPinId)> = snarl.wires().collect();
    for (from, to) in laid {
        snarl.disconnect(from, to);
    }
    for wire in graph.wires() {
        let from = find_pin(snarl, shown, wire.from.node, |pins| {
            pin_index(pins, PinRole::Port(wire.from.port))
        });
        let to = find_pin(snarl, shown, wire.to.node, |pins| {
            pin_index(pins, PinRole::Port(wire.to.port))
        });
        // WHY: a wire to a pin the Synapse no longer has (its file was edited by hand, or is
        // missing and was reported at load) stays in the model but cannot be drawn.
        if let (Some((from_node, output)), Some((to_node, input))) = (from, to) {
            snarl.connect(
                OutPinId {
                    node: from_node,
                    output,
                },
                InPinId {
                    node: to_node,
                    input,
                },
            );
        }
    }
    let vizlet = shown[&Source::Vizlet];
    for (at, &layer) in graph.layers().iter().enumerate() {
        let Some(&node) = shown.get(&Source::Node(layer)) else {
            continue;
        };
        snarl.connect(
            OutPinId { node, output: 0 },
            InPinId {
                node: vizlet,
                input: at,
            },
        );
    }
}

/// The shown node for `node` and the index `index` picks from its outputs or inputs.
fn find_pin(
    snarl: &Snarl<GraphNode>,
    shown: &HashMap<Source, SnarlId>,
    node: NodeId,
    index: impl Fn(&GraphNode) -> Option<usize>,
) -> Option<(SnarlId, usize)> {
    let &id = shown.get(&Source::Node(node))?;
    Some((id, index(&snarl[id])?))
}

fn pin_index(node: &GraphNode, role: PinRole) -> Option<usize> {
    node.outputs
        .iter()
        .position(|pin| pin.role == role)
        .or_else(|| node.inputs.iter().position(|pin| pin.role == role))
}

fn describe_vizlet(vizlet: &Vizlet) -> GraphNode {
    let layers = vizlet.graph.layers().len();
    let inputs = (0..=layers)
        .map(|at| GraphPin {
            label: match at {
                0 if layers > 0 => "Layer 1 (top)".to_owned(),
                at if at == layers => "+ layer".to_owned(),
                at => format!("Layer {}", at + 1),
            },
            kind: PinKind::Layer,
            role: PinRole::Layer(at),
        })
        .collect();
    GraphNode {
        source: Source::Vizlet,
        title: vizlet.name.clone(),
        tint: Tint::Vizlet,
        badge: None,
        summary: Some("Vizlet window".to_owned()),
        inputs,
        outputs: Vec::new(),
    }
}

fn describe(
    node: &Node,
    graph: &Graph,
    library: &Library,
    analysis: Option<&Analysis>,
    signal_title: &dyn Fn(&Signal) -> String,
) -> GraphNode {
    let title = graph.label(node.id, library);
    let source = Source::Node(node.id);
    let fixed = |label: &str, kind: PinKind| GraphPin {
        label: label.to_owned(),
        kind,
        role: PinRole::Port(Port::Fixed),
    };
    match &node.kind {
        NodeKind::Signal(signal) => {
            let value_type = match signal.kind {
                SignalKind::Axis => ValueType::Number,
                SignalKind::Button => ValueType::Boolean,
            };
            GraphNode {
                source,
                title: signal_title(signal),
                tint: Tint::Signal,
                badge: None,
                summary: None,
                inputs: Vec::new(),
                outputs: vec![fixed("value", PinKind::Value(value_type))],
            }
        }
        NodeKind::Synapse(item) => {
            let badge = analysis
                .and_then(|analysis| analysis.synapse_kind(node.id))
                .map(|kind| match kind {
                    SynapseKind::Sensory => Badge::Sensory,
                    SynapseKind::Motor => Badge::Motor,
                });
            let tint = if badge == Some(Badge::Sensory) {
                Tint::SensorySynapse
            } else {
                Tint::MotorSynapse
            };
            let (inputs, outputs, summary) = match library.synapse(*item) {
                Some(synapse) => synapse_pins(synapse),
                None => (Vec::new(), Vec::new(), None),
            };
            GraphNode {
                source,
                title,
                tint,
                badge,
                summary,
                inputs,
                outputs,
            }
        }
        NodeKind::Engram(item) => GraphNode {
            source,
            title,
            tint: Tint::Engram,
            badge: None,
            summary: library.engram(*item).map(engram_summary),
            inputs: Vec::new(),
            outputs: vec![fixed("Engram", PinKind::Object)],
        },
        NodeKind::NeuroNode(item) => GraphNode {
            source,
            title,
            tint: Tint::NeuroNode,
            badge: analysis
                .and_then(|analysis| analysis.neuronode_mode(node.id))
                .map(|mode| match mode {
                    NeuroNodeMode::Live => Badge::Live,
                    NeuroNodeMode::Static => Badge::Static,
                }),
            summary: library
                .neuronode(*item)
                .filter(|neuronode| !neuronode.shown)
                .map(|_| "hidden".to_owned()),
            inputs: vec![fixed("Draw", PinKind::Object)],
            outputs: vec![GraphPin {
                label: "Layer".to_owned(),
                kind: PinKind::Layer,
                role: PinRole::LayerOutput,
            }],
        },
    }
}

/// A Synapse's pins: value inputs, then Object pins; value outputs, then Draw if it takes an
/// Engram. And its summary, the slots it fills.
fn synapse_pins(
    synapse: &starvizion_model::Synapse,
) -> (Vec<GraphPin>, Vec<GraphPin>, Option<String>) {
    let value_inputs = synapse.inputs().iter().map(|input| GraphPin {
        label: input.name.clone(),
        kind: PinKind::Value(input.value_type),
        role: PinRole::Port(Port::Pin(input.id())),
    });
    let objects = synapse
        .objects()
        .iter()
        .enumerate()
        .map(|(index, &id)| GraphPin {
            label: format!("Object {}", index + 1),
            kind: PinKind::Object,
            role: PinRole::Port(Port::Pin(id)),
        });
    let inputs = value_inputs.chain(objects).collect();
    let mut outputs: Vec<GraphPin> = synapse
        .outputs()
        .iter()
        .map(|output| GraphPin {
            label: output.name.clone(),
            kind: PinKind::Value(output.value_type),
            role: PinRole::Port(Port::Pin(output.id())),
        })
        .collect();
    if synapse.draws() {
        outputs.push(GraphPin {
            label: "Draw".to_owned(),
            kind: PinKind::Object,
            role: PinRole::Port(Port::Fixed),
        });
    }
    (inputs, outputs, slots_summary(&synapse.slots))
}

/// The filled slots, as `colour = …`, the shape settings by name after the rest.
fn slots_summary(slots: &Slots) -> Option<String> {
    let common = [
        ("x", &slots.x),
        ("y", &slots.y),
        ("rotation", &slots.rotation),
        ("colour", &slots.color),
        ("glow", &slots.glow),
        ("opacity", &slots.opacity),
        ("text", &slots.text),
    ]
    .into_iter()
    .filter_map(|(name, formula)| Some(format!("{name} = {}", formula.as_deref()?)));
    let settings = slots
        .settings
        .iter()
        .map(|slot| format!("{} = {}", slot.name, slot.formula));
    let filled: Vec<String> = common.chain(settings).collect();
    (!filled.is_empty()).then(|| filled.join("; "))
}

/// The preset the Engram's shape was picked as, and a Text's words.
fn engram_summary(engram: &Engram) -> String {
    match engram.shape() {
        Shape::Text(text) => format!("Text \"{}\"", text.content),
        _ => engram.preset().to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU16;

    use starvizion_model::{
        CaptureBackground, DeviceIdentity, Look, NeuroNode, PinId, Preset, Rgba, Synapse,
        WindowPosition, WindowSettings, WindowSize,
    };

    use super::*;

    /// The Stick Dot chain: Axis 1 → XY Position (with an Orange Circle) → Stick Dot → the Vizlet.
    struct Chain {
        library: Library,
        vizlet: Vizlet,
        axis: NodeId,
        xy: NodeId,
        x: PinId,
        circle: NodeId,
        stick_dot: NodeId,
    }

    fn chain() -> Chain {
        let mut library = Library::default();
        let mut vizlet = Vizlet::new("Right Stick", "", window());
        let mut synapse = Synapse::new("XY Position");
        let x = synapse.add_input("X", "X", ValueType::Number);
        let object = synapse.add_object();
        synapse.slots.x = Some("X".to_owned());
        synapse.slots.set_setting("Width", "X * 20");
        let engram = Engram::new(
            "Orange Circle",
            Preset::named("Circle").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        let neuronode = NeuroNode::new("Stick Dot");
        let kinds = [
            NodeKind::Signal(Signal {
                device: DeviceIdentity::new(0x231d, 0x0200, None, "/dev/input/event5"),
                kind: SignalKind::Axis,
                number: NonZeroU16::new(1).unwrap(),
            }),
            NodeKind::Synapse(synapse.id()),
            NodeKind::Engram(engram.id()),
            NodeKind::NeuroNode(neuronode.id()),
        ];
        library.insert_synapse(synapse);
        library.insert_engram(engram);
        library.insert_neuronode(neuronode);
        let graph = &mut vizlet.graph;
        let [axis, xy, circle, stick_dot] = kinds.map(|kind| {
            graph
                .add_node(kind, GraphPosition { x: 10.0, y: 20.0 }, &library)
                .unwrap()
        });
        let fixed = |node| Endpoint {
            node,
            port: Port::Fixed,
        };
        let pin = |node, pin| Endpoint {
            node,
            port: Port::Pin(pin),
        };
        graph.connect(fixed(axis), pin(xy, x), &library).unwrap();
        graph
            .connect(fixed(circle), pin(xy, object), &library)
            .unwrap();
        graph
            .connect(fixed(xy), fixed(stick_dot), &library)
            .unwrap();
        graph.set_layers(vec![stick_dot], &library).unwrap();
        Chain {
            library,
            vizlet,
            axis,
            xy,
            x,
            circle,
            stick_dot,
        }
    }

    fn window() -> WindowSettings {
        WindowSettings {
            size: WindowSize::new(300.0, 300.0).unwrap(),
            position: WindowPosition::default(),
            always_on_top: true,
            click_through: false,
            locked: false,
            overlay: true,
            capture_window: false,
            capture_background: CaptureBackground::Transparent,
        }
    }

    fn shown(chain: &Chain) -> Snarl<GraphNode> {
        let mut snarl = Snarl::new();
        sync(&mut snarl, &chain.vizlet, &chain.library, &|_| {
            "Roll (Left)".to_owned()
        });
        snarl
    }

    fn snarl_id(snarl: &Snarl<GraphNode>, source: Source) -> SnarlId {
        snarl
            .node_ids()
            .find(|(_, node)| node.source == source)
            .map(|(id, _)| id)
            .unwrap()
    }

    #[test]
    fn every_node_wire_and_layer_of_the_model_is_shown() {
        let chain = chain();
        let snarl = shown(&chain);

        assert_eq!(snarl.nodes().count(), 5);
        let xy = &snarl[snarl_id(&snarl, Source::Node(chain.xy))];
        assert_eq!(xy.title, "XY Position");
        assert_eq!(xy.badge, Some(Badge::Sensory));
        assert_eq!(xy.summary.as_deref(), Some("x = X; Width = X * 20"));
        let labels =
            |pins: &[GraphPin]| pins.iter().map(|pin| pin.label.clone()).collect::<Vec<_>>();
        assert_eq!(labels(&xy.inputs), ["X", "Object 1"]);
        assert_eq!(labels(&xy.outputs), ["Draw"]);
        let stick_dot = &snarl[snarl_id(&snarl, Source::Node(chain.stick_dot))];
        assert_eq!(stick_dot.badge, Some(Badge::Live));
        let vizlet = &snarl[snarl_id(&snarl, Source::Vizlet)];
        assert_eq!(labels(&vizlet.inputs), ["Layer 1 (top)", "+ layer"]);
        // Three model wires and one layer wire.
        assert_eq!(snarl.wires().count(), 4);
        let layer_wire = (
            OutPinId {
                node: snarl_id(&snarl, Source::Node(chain.stick_dot)),
                output: 0,
            },
            InPinId {
                node: snarl_id(&snarl, Source::Vizlet),
                input: 0,
            },
        );
        assert!(snarl.wires().any(|wire| wire == layer_wire));
    }

    #[test]
    fn a_shown_wire_turns_back_into_the_models_endpoints() {
        let chain = chain();
        let snarl = shown(&chain);
        let from = OutPinId {
            node: snarl_id(&snarl, Source::Node(chain.axis)),
            output: 0,
        };
        let to = InPinId {
            node: snarl_id(&snarl, Source::Node(chain.xy)),
            input: 0,
        };

        assert_eq!(
            wire_edit(&snarl, from, to),
            WireEdit::Connect {
                from: Endpoint {
                    node: chain.axis,
                    port: Port::Fixed
                },
                to: Endpoint {
                    node: chain.xy,
                    port: Port::Pin(chain.x)
                },
            }
        );
        assert_eq!(
            unwire(&snarl, to),
            Some(Unwire::Input(Endpoint {
                node: chain.xy,
                port: Port::Pin(chain.x)
            }))
        );
    }

    #[test]
    fn a_layer_wire_goes_only_from_a_neuronode_into_the_vizlet_node() {
        let chain = chain();
        let snarl = shown(&chain);
        let vizlet = snarl_id(&snarl, Source::Vizlet);
        let layer_out = OutPinId {
            node: snarl_id(&snarl, Source::Node(chain.stick_dot)),
            output: 0,
        };
        let free_layer = InPinId {
            node: vizlet,
            input: 1,
        };
        let engram_out = OutPinId {
            node: snarl_id(&snarl, Source::Node(chain.circle)),
            output: 0,
        };
        let xy_object = InPinId {
            node: snarl_id(&snarl, Source::Node(chain.xy)),
            input: 1,
        };

        assert_eq!(
            wire_edit(&snarl, layer_out, free_layer),
            WireEdit::PlaceLayer {
                node: chain.stick_dot,
                at: 1
            }
        );
        assert!(matches!(
            wire_edit(&snarl, engram_out, free_layer),
            WireEdit::Refuse(_)
        ));
        assert!(matches!(
            wire_edit(&snarl, layer_out, xy_object),
            WireEdit::Refuse(_)
        ));
        assert_eq!(
            unwire(
                &snarl,
                InPinId {
                    node: vizlet,
                    input: 0
                }
            ),
            Some(Unwire::Layer(0))
        );
    }

    #[test]
    fn a_removed_node_goes_and_the_others_keep_their_snarl_ids() {
        let mut chain = chain();
        let mut snarl = shown(&chain);
        let circle_before = snarl_id(&snarl, Source::Node(chain.circle));
        let vizlet_before = snarl_id(&snarl, Source::Vizlet);

        chain.vizlet.graph.remove_node(chain.xy).unwrap();
        sync(&mut snarl, &chain.vizlet, &chain.library, &|_| {
            "Roll (Left)".to_owned()
        });

        assert_eq!(snarl.nodes().count(), 4);
        assert_eq!(snarl_id(&snarl, Source::Node(chain.circle)), circle_before);
        assert_eq!(snarl_id(&snarl, Source::Vizlet), vizlet_before);
        // Only the layer wire is left.
        assert_eq!(snarl.wires().count(), 1);
    }

    #[test]
    fn a_dragged_node_moves_in_the_model() {
        let mut chain = chain();
        let mut snarl = shown(&chain);
        let id = snarl_id(&snarl, Source::Node(chain.circle));
        snarl.get_node_info_mut(id).unwrap().pos = pos2(300.0, -50.0);

        assert!(read_positions(&snarl, &mut chain.vizlet.graph));
        assert_eq!(
            chain.vizlet.graph.node(chain.circle).unwrap().position,
            GraphPosition { x: 300.0, y: -50.0 }
        );
        assert!(!read_positions(&snarl, &mut chain.vizlet.graph));
    }

    #[test]
    fn placing_a_layer_moves_it_and_removing_one_keeps_the_neuronode() {
        let mut chain = chain();
        let second = NeuroNode::new("Halo");
        let second_kind = NodeKind::NeuroNode(second.id());
        chain.library.insert_neuronode(second);
        let graph = &mut chain.vizlet.graph;
        let halo = graph
            .add_node(second_kind, GraphPosition::default(), &chain.library)
            .unwrap();

        place_layer(graph, halo, 0, &chain.library).unwrap();
        assert_eq!(graph.layers(), [halo, chain.stick_dot]);
        place_layer(graph, halo, 2, &chain.library).unwrap();
        assert_eq!(graph.layers(), [chain.stick_dot, halo]);
        remove_layer(graph, 0, &chain.library).unwrap();
        assert_eq!(graph.layers(), [halo]);
        assert!(graph.node(chain.stick_dot).is_some());
    }
}
