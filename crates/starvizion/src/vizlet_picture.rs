//! What a Vizlet's window shows: the Engrams that reach each of its NeuroNodes, bottom layer first,
//! as `render` draws them (`docs/vizlet-and-node-system.md`, Engrams; D26).
//!
//! Until Synapse evaluation (Render slice 5), every Engram is drawn as stored, its size anchor at
//! the window's centre (where X = 0, Y = 0 puts it), also when it reaches its NeuroNode through a
//! Synapse: the Synapse's slots are not applied yet. Settings are in egui points, which are
//! logical pixels (D33).
//!
//! Every shape and a gradient are drawn natively (Render slice 12); the effects are not yet.

use eframe::egui::{Align2, Color32, Pos2, Rect, Vec2, pos2};
use starvizion_model::{
    CaptureBackground, EndCaps, Endpoint, Engram, Graph, Library, NodeId, NodeKind, Paint, Point,
    Port, Rgba, SettingValue, Shape, TextAlignment, Vizlet,
};
use starvizion_render::{Caps, Dashes, Form, GradientStop, Layer, Primitive, Style};

/// The most sides, points or ticks a shape is drawn with.
// WHY: a count driven by a Synapse could run away to millions and stall the window's drawing;
// a thousand is past what can be told apart at any size (Krondor, 2026-12-12).
const MAX_COUNT: f32 = 1000.0;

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

/// How `engram` is drawn with its size anchor at `center`; `None` if it is not shown.
fn layer(engram: &Engram, center: Pos2) -> Option<Layer> {
    let look = &engram.look;
    if !look.shown {
        return None;
    }
    let style = if look.fill {
        Style::Filled
    } else {
        Style::Outlined {
            thickness: to_f32(look.outline_thickness),
        }
    };
    let primitive = match engram.shape() {
        Shape::Ellipse => {
            let size = box_size(engram);
            Primitive::Ellipse {
                center: box_around(engram, center, size).center(),
                radius: size / 2.0,
                style,
            }
        }
        Shape::Rectangle => {
            let size = box_size(engram);
            let corner_radius = if on_off(engram, "RoundedCorners") {
                number(engram, "CornerRadius")
            } else {
                0.0
            };
            Primitive::Rectangle {
                rect: box_around(engram, center, size),
                corner_radius,
                style,
            }
        }
        // WHY: a text's box is known only once egui lays it out, so its alignment places it at
        // the centre instead of its anchor (Krondor, 2026-12-11).
        Shape::Text(text) => Primitive::Text {
            anchor: center,
            alignment: text_alignment(text.alignment),
            content: text.content.clone(),
            size: number(engram, "FontSize"),
        },
        shape => {
            let form = form(engram, shape);
            Primitive::Figure {
                figure: form.figure(origin_for(engram, center, form.bounds())),
                style,
            }
        }
    };
    Some(Layer {
        primitive,
        paint: paint(&look.color),
        opacity: to_f32(look.opacity),
    })
}

/// A native shape other than Ellipse, Rectangle and Text, from its settings.
// WHY: one arm per shape, each reading that shape's settings by name; split up it would only
// scatter the list of shapes.
fn form(engram: &Engram, shape: &Shape) -> Form {
    let n = |name| number(engram, name);
    match shape {
        Shape::Triangle => Form::Triangle {
            width: n("Width"),
            height: n("Height"),
            top_point: n("TopPointPosition"),
        },
        Shape::Polygon => Form::Polygon {
            sides: count(engram, "Sides"),
            width: n("Width"),
            height: n("Height"),
            start_angle: n("StartAngle"),
            corner_radius: n("CornerRadius"),
        },
        Shape::Trapezoid => Form::Trapezoid {
            bottom_width: n("BottomWidth"),
            top_width: n("TopWidth"),
            height: n("Height"),
            top_offset: n("TopOffset"),
        },
        Shape::Star => Form::Star {
            points: count(engram, "PointCount"),
            outer_radius: n("OuterRadius"),
            inner_radius: n("InnerRadius"),
            start_angle: n("StartAngle"),
        },
        Shape::Line(line) => Form::Line {
            start: pos(line.start),
            end: pos(line.end),
            thickness: n("Thickness"),
            bend: n("BendAmount"),
            caps: caps(line.end_caps),
            dashes: dashes(engram),
        },
        Shape::Path(path) => Form::Path {
            points: path.points.iter().copied().map(pos).collect(),
            thickness: n("Thickness"),
            closed: on_off(engram, "Closed"),
            dashes: dashes(engram),
        },
        Shape::Arc => Form::Arc {
            radius: n("Radius"),
            start_angle: n("StartAngle"),
            sweep: n("Sweep"),
            thickness: n("Thickness"),
        },
        Shape::Cross => Form::Cross {
            arm_length: n("ArmLength"),
            arm_thickness: n("ArmThickness"),
            angle: n("Angle"),
        },
        Shape::Arrow => Form::Arrow {
            length: n("Length"),
            head_width: n("HeadWidth"),
            head_length: n("HeadLength"),
            shaft_thickness: on_off(engram, "Shaft").then(|| n("ShaftThickness")),
        },
        Shape::Crosshair => Form::Crosshair {
            arm_length: n("ArmLength"),
            thickness: n("Thickness"),
            centre_gap: n("CentreGap"),
            centre_dot: on_off(engram, "CentreDot"),
        },
        Shape::TickMarks => Form::TickMarks {
            count: count(engram, "Count"),
            radius: n("Radius"),
            tick_length: n("TickLength"),
            thickness: n("Thickness"),
            start_angle: n("StartAngle"),
            sweep: n("Sweep"),
        },
        Shape::BracketCorners => Form::BracketCorners {
            width: n("Width"),
            height: n("Height"),
            arm_length: n("CornerArmLength"),
            thickness: n("Thickness"),
        },
        Shape::Heart => Form::Heart {
            size: n("Size"),
            width_to_height: n("WidthToHeightRatio"),
        },
        Shape::Ellipse | Shape::Rectangle | Shape::Text(_) => {
            unreachable!("Ellipse, Rectangle and Text are drawn as egui's own shapes")
        }
    }
}

fn dashes(engram: &Engram) -> Option<Dashes> {
    on_off(engram, "Dashed").then(|| Dashes {
        dash: number(engram, "DashLength"),
        gap: number(engram, "GapLength"),
    })
}

fn caps(caps: EndCaps) -> Caps {
    match caps {
        EndCaps::Flat => Caps::Flat,
        EndCaps::Round => Caps::Round,
        EndCaps::Square => Caps::Square,
    }
}

fn pos(point: Point) -> Pos2 {
    pos2(to_f32(point.x), to_f32(point.y))
}

/// The shape's box, from its Width and Height.
fn box_size(engram: &Engram) -> Vec2 {
    Vec2::new(number(engram, "Width"), number(engram, "Height"))
}

/// The box of `size` whose size anchor is at `anchor_at`: an anchor of −1, 0 (the left edge's
/// middle) puts the box to the right of it.
fn box_around(engram: &Engram, anchor_at: Pos2, size: Vec2) -> Rect {
    let centred = Rect::from_center_size(Pos2::ZERO, size);
    Rect::from_center_size(origin_for(engram, anchor_at, centred), size)
}

/// Where a shape's own origin goes so that its size anchor, on `bounds` (its box around that
/// origin), lands at `anchor_at`.
fn origin_for(engram: &Engram, anchor_at: Pos2, bounds: Rect) -> Pos2 {
    let anchor = engram.anchors.size;
    let on_box =
        bounds.center() + Vec2::new(to_f32(anchor.x()), to_f32(anchor.y())) * bounds.size() / 2.0;
    anchor_at - on_box.to_vec2()
}

fn paint(color: &Paint) -> starvizion_render::Paint {
    match color {
        Paint::Solid(color) => starvizion_render::Paint::Solid(color32(*color)),
        Paint::Gradient(gradient) => starvizion_render::Paint::Gradient(
            gradient
                .stops()
                .iter()
                .map(|stop| GradientStop {
                    position: to_f32(stop.position),
                    color: color32(stop.color),
                })
                .collect(),
        ),
    }
}

fn number(engram: &Engram, name: &str) -> f32 {
    match engram.setting(name) {
        Some(SettingValue::Number(value)) => to_f32(value),
        other => panic!("an Engram's settings always match its shape, but {name} is {other:?}"),
    }
}

/// A count setting, rounded, from 0 to [`MAX_COUNT`]. Shapes that need at least 3 raise it.
fn count(engram: &Engram, name: &str) -> u32 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=MAX_COUNT first"
    )]
    let count = number(engram, name).round().clamp(0.0, MAX_COUNT) as u32;
    count
}

fn on_off(engram: &Engram, name: &str) -> bool {
    match engram.setting(name) {
        Some(SettingValue::OnOff(on)) => on,
        other => panic!("an Engram's settings always match its shape, but {name} is {other:?}"),
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "Engram values are f64 as StarCalc's numbers are; egui draws in f32"
)]
fn to_f32(value: f64) -> f32 {
    value as f32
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
        Anchor, GraphPosition, Look, NeuroNode, PRESETS, Preset, SettingValueMut, Synapse,
        WindowPosition, WindowSettings, WindowSize,
    };

    use super::*;

    const CENTER: Pos2 = Pos2::new(150.0, 100.0);

    fn engram(preset: &str, color: Rgba) -> Engram {
        Engram::new(preset, Preset::named(preset).unwrap(), Look::solid(color))
    }

    /// Sets the number setting called `name`.
    fn set(engram: &mut Engram, name: &str, value: f64) {
        let setting = engram
            .settings_mut()
            .iter_mut()
            .find(|setting| setting.name() == name)
            .unwrap();
        let SettingValueMut::Number(number) = setting.value_mut() else {
            panic!("{name} is not a number");
        };
        *number = value;
    }

    fn circle(radius: f64) -> Engram {
        let mut circle = engram("Circle", Rgba::WHITE);
        set(&mut circle, "Width", radius * 2.0);
        set(&mut circle, "Height", radius * 2.0);
        circle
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
                    Primitive::Ellipse { radius, .. } => radius.x,
                    _ => panic!("not an ellipse"),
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
        let engram = build.engram(circle(10.0));
        let layer = build.neuronode(true);
        build.wire(engram, draw_pin(layer));
        build.layers(vec![layer]);
        let picture = picture(&build.vizlet, &build.library);
        assert_eq!(
            picture.layers,
            [Layer {
                primitive: Primitive::Ellipse {
                    center: CENTER,
                    radius: Vec2::splat(10.0),
                    style: Style::Filled,
                },
                paint: starvizion_render::Paint::Solid(Color32::WHITE),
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
    fn a_bar_grows_from_its_size_anchor_at_the_left_end() {
        let bar = engram("Bar", Rgba::opaque(0, 255, 0));
        let layer = layer(&bar, CENTER).unwrap();
        assert_eq!(
            layer.primitive,
            Primitive::Rectangle {
                rect: Rect::from_min_max(Pos2::new(150.0, 95.0), Pos2::new(250.0, 105.0)),
                corner_radius: 0.0,
                style: Style::Filled,
            }
        );
        assert_eq!(
            layer.paint,
            starvizion_render::Paint::Solid(Color32::from_rgb(0, 255, 0))
        );
    }

    #[test]
    fn an_unfilled_rounded_rectangle_is_its_outline_with_its_corners() {
        let mut capsule = engram("Capsule", Rgba::WHITE);
        capsule.look.fill = false;
        capsule.look.outline_thickness = 3.0;
        capsule.anchors.size = Anchor::new(1.0, 1.0).unwrap();
        let layer = layer(&capsule, CENTER).unwrap();
        assert_eq!(
            layer.primitive,
            Primitive::Rectangle {
                rect: Rect::from_min_max(Pos2::new(90.0, 80.0), CENTER),
                corner_radius: 10.0,
                style: Style::Outlined { thickness: 3.0 },
            }
        );
    }

    #[test]
    fn a_text_is_placed_at_the_centre_at_its_font_size() {
        let label = engram("Text", Rgba::WHITE);
        let layer = layer(&label, CENTER).unwrap();
        assert_eq!(
            layer.primitive,
            Primitive::Text {
                anchor: CENTER,
                alignment: Align2::CENTER_CENTER,
                content: "Text".to_owned(),
                size: 16.0,
            }
        );
    }

    #[test]
    fn every_preset_draws_something() {
        for preset in PRESETS {
            let engram = engram(preset.name(), Rgba::WHITE);
            let layer =
                layer(&engram, CENTER).unwrap_or_else(|| panic!("{} is not drawn", preset.name()));
            if let Primitive::Figure { figure, .. } = &layer.primitive {
                let drawn = figure.areas.len() + figure.strokes.len();
                assert!(drawn > 0, "{} draws nothing", preset.name());
            }
        }
    }

    #[test]
    fn a_shape_is_placed_by_its_size_anchor_on_its_box() {
        let mut triangle = engram("Triangle", Rgba::WHITE);
        triangle.anchors.size = Anchor::new(-1.0, -1.0).unwrap();
        let layer = layer(&triangle, CENTER).unwrap();
        let expected = Form::Triangle {
            width: 40.0,
            height: 40.0,
            top_point: 0.0,
        }
        .figure(CENTER + Vec2::splat(20.0));
        assert_eq!(
            layer.primitive,
            Primitive::Figure {
                figure: expected,
                style: Style::Filled,
            }
        );
    }

    #[test]
    fn a_star_is_centred_on_its_full_circle() {
        let star = engram("Star", Rgba::WHITE);
        let layer = layer(&star, CENTER).unwrap();
        let expected = Form::Star {
            points: 5,
            outer_radius: 20.0,
            inner_radius: 8.0,
            start_angle: 270.0,
        }
        .figure(CENTER);
        assert_eq!(
            layer.primitive,
            Primitive::Figure {
                figure: expected,
                style: Style::Filled,
            }
        );
    }

    #[test]
    fn counts_are_rounded_and_capped() {
        let mut polygon = engram("Polygon", Rgba::WHITE);
        set(&mut polygon, "Sides", 4.6);
        assert_eq!(count(&polygon, "Sides"), 5);
        set(&mut polygon, "Sides", -3.0);
        assert_eq!(count(&polygon, "Sides"), 0);
        set(&mut polygon, "Sides", 1e12);
        assert_eq!(count(&polygon, "Sides"), 1000);
    }

    #[test]
    fn a_gradient_keeps_its_stops() {
        let stops = vec![
            starvizion_model::GradientStop {
                position: 0.0,
                color: Rgba::opaque(255, 0, 0),
            },
            starvizion_model::GradientStop {
                position: 0.5,
                color: Rgba::WHITE,
            },
            starvizion_model::GradientStop {
                position: 1.0,
                color: Rgba::opaque(0, 0, 255),
            },
        ];
        let gradient = Paint::Gradient(starvizion_model::Gradient::new(stops).unwrap());
        assert_eq!(
            paint(&gradient),
            starvizion_render::Paint::Gradient(vec![
                GradientStop {
                    position: 0.0,
                    color: Color32::RED,
                },
                GradientStop {
                    position: 0.5,
                    color: Color32::WHITE,
                },
                GradientStop {
                    position: 1.0,
                    color: Color32::BLUE,
                },
            ])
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
