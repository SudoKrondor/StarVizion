//! What a Vizlet's window shows: the Engrams that reach each of its NeuroNodes, bottom layer first,
//! as `render` draws them (`docs/vizlet-and-node-system.md`, Engrams; D26).
//!
//! Until Synapse evaluation (Render slice 5), every Engram is drawn as stored, centred in the
//! window, also when it reaches its NeuroNode through a Synapse: the Synapse's slots are not
//! applied yet. An Engram's size is in egui points (a Circle of size 10 has a 10-point radius).

use eframe::egui::{Align2, Color32, Pos2};
use starvizion_model::{
    CaptureBackground, Endpoint, Engram, FillOrigin, Graph, Library, NodeId, NodeKind, Port, Rgba,
    Shape, TextAlignment, Vizlet,
};
use starvizion_render::{BarOrigin, Layer, Primitive};

/// One Vizlet window's contents.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    /// Back to front.
    pub layers: Vec<Layer>,
    /// Filled before the layers: transparent, or a capture window's solid colour.
    pub background: Color32,
}

pub fn picture(vizlet: &Vizlet, library: &Library) -> Picture {
    let size = vizlet.window.size;
    let center = Pos2::new(size.width() / 2.0, size.height() / 2.0);
    let graph = &vizlet.graph;
    let mut layers = Vec::new();
    // WHY: the layer order is stored top first; drawing goes bottom first.
    for &node in graph.layers().iter().rev() {
        if !is_shown_neuronode(graph, node, library) {
            continue;
        }
        let mut engrams = Vec::new();
        let draw_pin = Endpoint {
            node,
            port: Port::Fixed,
        };
        collect_engrams(graph, draw_pin, library, &mut Vec::new(), &mut engrams);
        layers.extend(
            engrams
                .iter()
                .rev()
                .filter_map(|engram| layer(engram, center)),
        );
    }
    Picture {
        layers,
        background: background(vizlet),
    }
}

fn is_shown_neuronode(graph: &Graph, node: NodeId, library: &Library) -> bool {
    let Some(NodeKind::NeuroNode(id)) = graph.node(node).map(|node| &node.kind) else {
        return false;
    };
    library
        .neuronode(*id)
        .is_some_and(|neuronode| neuronode.shown)
}

/// The Engrams wired into `input`, directly or through Synapses' Object pins, top first: with
/// two Object pins, the first is drawn on top. `path` holds the Synapse nodes being followed.
fn collect_engrams<'a>(
    graph: &Graph,
    input: Endpoint,
    library: &'a Library,
    path: &mut Vec<NodeId>,
    engrams: &mut Vec<&'a Engram>,
) {
    let Some(wire) = graph.wires().iter().find(|wire| wire.to == input) else {
        return;
    };
    let from = wire.from.node;
    match graph.node(from).map(|node| &node.kind) {
        Some(NodeKind::Engram(id)) => engrams.extend(library.engram(*id)),
        Some(NodeKind::Synapse(id)) => {
            // WHY: the graph refuses a wire that closes a loop, but a hand-edited file could
            // hold one; following it would never end.
            if path.contains(&from) {
                return;
            }
            let Some(synapse) = library.synapse(*id) else {
                return;
            };
            path.push(from);
            for &pin in synapse.objects() {
                let object = Endpoint {
                    node: from,
                    port: Port::Pin(pin),
                };
                collect_engrams(graph, object, library, path, engrams);
            }
            path.pop();
        }
        Some(NodeKind::Signal(_) | NodeKind::NeuroNode(_)) | None => {}
    }
}

/// How `engram` is drawn at `center`; `None` if it is not shown.
#[expect(
    clippy::cast_possible_truncation,
    reason = "Engram values are f64 as StarCalc's numbers are; egui draws in f32"
)]
fn layer(engram: &Engram, center: Pos2) -> Option<Layer> {
    let look = &engram.look;
    if !look.shown {
        return None;
    }
    let size = look.size as f32;
    let color = color32(look.color);
    let primitive = match &engram.shape {
        Shape::Circle => Primitive::Circle {
            center,
            radius: size,
            color,
        },
        Shape::Bar(bar) => Primitive::Bar {
            center,
            length: size,
            thickness: bar.thickness as f32,
            rotation_degrees: 0.0,
            fill: bar.fill as f32,
            origin: bar_origin(bar.fill_origin),
            color,
        },
        Shape::Text(text) => Primitive::Text {
            anchor: center,
            alignment: text_alignment(text.alignment),
            content: text.content.clone(),
            size,
            color,
        },
    };
    Some(Layer {
        primitive,
        opacity: look.opacity as f32,
    })
}

fn background(vizlet: &Vizlet) -> Color32 {
    let window = &vizlet.window;
    match window.capture_background {
        CaptureBackground::Solid(color) if window.capture_window => color32(color),
        CaptureBackground::Solid(_) | CaptureBackground::Transparent => Color32::TRANSPARENT,
    }
}

fn color32(color: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r, color.g, color.b, color.a)
}

fn bar_origin(origin: FillOrigin) -> BarOrigin {
    match origin {
        FillOrigin::Low => BarOrigin::Low,
        FillOrigin::Midpoint => BarOrigin::Midpoint,
        FillOrigin::High => BarOrigin::High,
    }
}

/// Where the anchor sits on the text: its left end, its middle or its right end.
fn text_alignment(alignment: TextAlignment) -> Align2 {
    match alignment {
        TextAlignment::Left => Align2::LEFT_CENTER,
        TextAlignment::Center => Align2::CENTER_CENTER,
        TextAlignment::Right => Align2::RIGHT_CENTER,
    }
}

#[cfg(test)]
mod tests {
    use starvizion_model::{
        Bar, GraphPosition, Look, NeuroNode, Synapse, WindowPosition, WindowSettings, WindowSize,
    };

    use super::*;

    const CENTER: Pos2 = Pos2::new(150.0, 100.0);

    fn look(size: f64, color: Rgba) -> Look {
        Look {
            size,
            color,
            opacity: 1.0,
            shown: true,
            glow: 0.0,
            glow_color: Rgba::WHITE,
            edge_fade: 0.0,
            edge_line: 0.0,
            edge_color: Rgba::WHITE,
        }
    }

    fn circle(size: f64) -> Engram {
        Engram::new("Circle", Shape::Circle, look(size, Rgba::WHITE))
    }

    fn window() -> WindowSettings {
        WindowSettings {
            size: WindowSize::new(300.0, 200.0).unwrap(),
            position: WindowPosition::default(),
            always_on_top: true,
            click_through: false,
            locked: false,
            overlay: true,
            capture_window: false,
            capture_background: CaptureBackground::Transparent,
        }
    }

    /// A Vizlet being built, and the library holding what its graph refers to.
    struct Build {
        vizlet: Vizlet,
        library: Library,
    }

    impl Build {
        fn new() -> Build {
            Build {
                vizlet: Vizlet::new("Test", "", window()),
                library: Library::default(),
            }
        }

        fn add(&mut self, kind: NodeKind) -> NodeId {
            self.vizlet
                .graph
                .add_node(kind, GraphPosition::default(), &self.library)
                .unwrap()
        }

        fn engram(&mut self, engram: Engram) -> NodeId {
            let id = engram.id();
            self.library.insert_engram(engram);
            self.add(NodeKind::Engram(id))
        }

        fn neuronode(&mut self, shown: bool) -> NodeId {
            let mut neuronode = NeuroNode::new("Layer");
            neuronode.shown = shown;
            let id = neuronode.id();
            self.library.insert_neuronode(neuronode);
            self.add(NodeKind::NeuroNode(id))
        }

        /// A Synapse with `objects` Object pins; returns its node and those pins' endpoints.
        fn synapse(&mut self, objects: usize) -> (NodeId, Vec<Endpoint>) {
            let mut synapse = Synapse::new("Synapse");
            let pins: Vec<_> = (0..objects).map(|_| synapse.add_object()).collect();
            let id = synapse.id();
            self.library.insert_synapse(synapse);
            let node = self.add(NodeKind::Synapse(id));
            let endpoints = pins
                .into_iter()
                .map(|pin| Endpoint {
                    node,
                    port: Port::Pin(pin),
                })
                .collect();
            (node, endpoints)
        }

        fn wire(&mut self, from: NodeId, to: Endpoint) {
            let from = Endpoint {
                node: from,
                port: Port::Fixed,
            };
            self.vizlet.graph.connect(from, to, &self.library).unwrap();
        }

        fn layers(&mut self, top_first: Vec<NodeId>) {
            self.vizlet
                .graph
                .set_layers(top_first, &self.library)
                .unwrap();
        }

        fn radii(&self) -> Vec<f32> {
            picture(&self.vizlet, &self.library)
                .layers
                .iter()
                .map(|layer| match layer.primitive {
                    Primitive::Circle { radius, .. } => radius,
                    _ => panic!("not a circle"),
                })
                .collect()
        }
    }

    fn draw_pin(node: NodeId) -> Endpoint {
        Endpoint {
            node,
            port: Port::Fixed,
        }
    }

    #[test]
    fn an_engram_wired_straight_in_is_drawn_centred_as_stored() {
        let mut build = Build::new();
        let engram = build.engram(Engram::new("Dot", Shape::Circle, look(10.0, Rgba::WHITE)));
        let layer = build.neuronode(true);
        build.wire(engram, draw_pin(layer));
        build.layers(vec![layer]);
        let picture = picture(&build.vizlet, &build.library);
        assert_eq!(
            picture.layers,
            [Layer {
                primitive: Primitive::Circle {
                    center: CENTER,
                    radius: 10.0,
                    color: Color32::WHITE,
                },
                opacity: 1.0,
            }]
        );
        assert_eq!(picture.background, Color32::TRANSPARENT);
    }

    #[test]
    fn layers_are_drawn_bottom_first() {
        let mut build = Build::new();
        let (small, large) = (build.engram(circle(5.0)), build.engram(circle(50.0)));
        let (top, bottom) = (build.neuronode(true), build.neuronode(true));
        build.wire(small, draw_pin(top));
        build.wire(large, draw_pin(bottom));
        build.layers(vec![top, bottom]);
        assert_eq!(build.radii(), [50.0, 5.0]);
    }

    #[test]
    fn engrams_through_chained_synapses_are_found_first_object_on_top() {
        let mut build = Build::new();
        let (first, second) = (build.engram(circle(1.0)), build.engram(circle(2.0)));
        let (inner, inner_objects) = build.synapse(2);
        let (outer, outer_objects) = build.synapse(1);
        let layer = build.neuronode(true);
        build.wire(first, inner_objects[0]);
        build.wire(second, inner_objects[1]);
        build.wire(inner, outer_objects[0]);
        build.wire(outer, draw_pin(layer));
        build.layers(vec![layer]);
        assert_eq!(build.radii(), [2.0, 1.0]);
    }

    #[test]
    fn hidden_neuronodes_and_engrams_and_unlayered_neuronodes_draw_nothing() {
        let mut build = Build::new();
        let mut hidden = circle(3.0);
        hidden.look.shown = false;
        let (hidden, shown) = (build.engram(hidden), build.engram(circle(4.0)));
        let (hidden_layer, shown_layer) = (build.neuronode(false), build.neuronode(true));
        let unlayered = build.neuronode(true);
        let extra = build.engram(circle(9.0));
        build.wire(shown, draw_pin(hidden_layer));
        build.wire(hidden, draw_pin(shown_layer));
        build.wire(extra, draw_pin(unlayered));
        build.layers(vec![hidden_layer, shown_layer]);
        assert_eq!(build.radii(), Vec::<f32>::new());
    }

    #[test]
    fn a_bar_keeps_its_fill_and_origin() {
        let bar = Engram::new(
            "Throttle",
            Shape::Bar(Bar {
                thickness: 4.0,
                fill: 0.5,
                fill_origin: FillOrigin::Midpoint,
            }),
            look(80.0, Rgba::opaque(0, 255, 0)),
        );
        let layer = layer(&bar, CENTER).unwrap();
        assert_eq!(
            layer.primitive,
            Primitive::Bar {
                center: CENTER,
                length: 80.0,
                thickness: 4.0,
                rotation_degrees: 0.0,
                fill: 0.5,
                origin: BarOrigin::Midpoint,
                color: Color32::from_rgb(0, 255, 0),
            }
        );
    }

    #[test]
    fn a_solid_background_shows_only_on_a_capture_window() {
        let mut vizlet = Vizlet::new("Test", "", window());
        vizlet.window.capture_background = CaptureBackground::Solid(Rgba::opaque(0, 0, 0));
        assert_eq!(background(&vizlet), Color32::TRANSPARENT);
        vizlet.window.capture_window = true;
        assert_eq!(background(&vizlet), Color32::BLACK);
    }
}
