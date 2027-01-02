//! Checks of the words on the nodes, as they are drawn (D122): they read clearly in every theme, and none is cut off,
//! very small or over another one, at any text size and however narrow the node.

use std::num::NonZeroU16;

use eframe::egui::epaint::{ClippedShape, TextShape};
use eframe::egui::{Color32, Event, Key, Pos2, RawInput, Rect, Shape, vec2};
use starvizion_model::{
    Endpoint, GraphPosition, GraphSize, LOOK_PROPERTIES, NodeId, NodeKind, PRESETS, PluginNode,
    Port, Preset, RowsView, SignalKind, ValueType,
};

use super::graph_place::{GraphView, Place};
use super::tests::{Bench, bench_nodes, node_rect, plug_engram, row, stick};
use super::{DraggedPiece, NewNode, Nib, Piece};
use crate::graph_view::Source;
use crate::theme::Theme;
use crate::theme::tests::contrast;

/// Words as they are drawn on a node.
struct Words {
    text: String,
    at: Rect,
    /// What they are only drawn in.
    seen: Rect,
    size: f32,
    colour: Color32,
    ground: Color32,
}

#[test]
fn the_words_on_every_node_read_clearly_in_every_theme() {
    let (mut bench, sources) = every_kind();
    for theme in Theme::ALL {
        theme.apply(&bench.context);
        for &source in &sources {
            let (_, words) = drawn(&mut bench, source);
            assert!(!words.is_empty(), "{source:?}");
            for words in words {
                let contrast = contrast(words.colour, words.ground);
                let text = &words.text;
                assert!(contrast >= 4.5, "{theme:?} {source:?} {text:?}: {contrast}");
            }
        }
    }
}

#[test]
fn no_words_on_a_node_are_cut_off_or_over_others_at_any_text_size_and_width() {
    let (mut bench, sources) = every_kind();
    for theme in [Theme::Dark, Theme::HighContrast] {
        theme.apply(&bench.context);
        for text_size in [0.9, 1.2, 1.5] {
            bench.context.set_zoom_factor(text_size);
            for &source in &sources {
                for width in [None, Some(1.0)] {
                    set_width(&mut bench, source, width);
                    let wrong = wrong_on(&mut bench, source);
                    assert!(wrong.is_empty(), "{source:?} {text_size}: {wrong:#?}");
                }
            }
        }
    }
}

#[test]
fn no_words_of_any_shape_are_cut_off_or_over_others() {
    let (mut bench, sources) = every_kind();
    let Source::Node(node) = sources[1] else {
        panic!("not a node");
    };
    for preset in PRESETS {
        let mut engram = engram(&bench, node);
        engram.apply_preset(Preset::named(preset.name()).unwrap());
        bench.library.insert_engram(engram);
        for width in [None, Some(1.0)] {
            set_width(&mut bench, sources[1], width);
            let wrong = wrong_on(&mut bench, sources[1]);
            assert!(wrong.is_empty(), "{}: {wrong:#?}", preset.name());
        }
    }
}

#[test]
fn a_new_synapse_has_room_for_edit_and_for_the_names_of_its_rows() {
    let (mut bench, sources) = every_kind();
    let (_, words) = drawn(&mut bench, sources[0]);
    assert!(words.iter().any(|words| words.text == "Edit"));
    let (_, shapes) = shapes_of(&mut bench, sources[0]);
    let mut texts = Vec::new();
    shapes
        .iter()
        .for_each(|shape| texts_in(&shape.shape, &mut texts));
    let cut = texts.iter().filter(|text| text.galley.elided);
    let cut: Vec<&str> = cut.map(|text| text.galley.text()).collect();
    // WHY: its piece says again what its title does.
    assert!(cut.iter().all(|text| *text == "New Synapse"), "{cut:?}");
}

/// What is wrong with the words on the node of `source`.
pub(super) fn wrong_on(bench: &mut Bench, source: Source) -> Vec<String> {
    let (frame, words) = drawn(bench, source);
    let mut wrong = Vec::new();
    for (index, one) in words.iter().enumerate() {
        let room = one.seen.intersect(frame).x_range().expand(0.5);
        if !room.contains(one.at.left()) || !room.contains(one.at.right()) {
            wrong.push(format!(
                "{:?} is cut off: {:?} in {room:?}",
                one.text, one.at
            ));
        }
        if one.size < 12.9 {
            wrong.push(format!("{:?} is small: {}", one.text, one.size));
        }
        for other in &words[index + 1..] {
            // WHY: the lines of a text have some air above and below the letters.
            if one.at.shrink(1.5).intersects(other.at.shrink(1.5)) {
                wrong.push(format!("{:?} is over {:?}", one.text, other.text));
            }
        }
    }
    wrong
}

/// A node of every kind, each open and far from the others, the Vizlet's and the box of a closed Cortex. The first is
/// a Synapse with axes and buttons on its rows, and the second the Engram on it.
pub(super) fn every_kind() -> (Bench, Vec<Source>) {
    let mut bench = Bench::new();
    let [synapse, engram, glia, spare] = bench_nodes(&bench);
    plug_engram(&mut bench, synapse);
    let kinesis = bench.add(NewNode::Kinesis);
    bench.press(Key::Enter);
    move_to(&mut bench, spare, -6000.0);
    wire(&mut bench, synapse, engram);
    let more = [
        NodeKind::Device(stick()),
        NodeKind::Plugin(PluginNode::new("youtube", "YouTube")),
    ];
    let more = more.map(|kind| {
        let graph = &mut bench.document.vizlet.graph;
        let at = GraphPosition::default();
        graph.add_node(kind, at, &bench.library).unwrap()
    });
    let mut nodes = vec![synapse, engram, glia, kinesis];
    nodes.extend(more);
    for (index, &node) in nodes.iter().enumerate() {
        move_to(&mut bench, node, 2000.0 * index as f32);
        let graph = &mut bench.document.vizlet.graph;
        for section in graph.node(node).unwrap().folded.clone() {
            graph.toggle_section(node, section).unwrap();
        }
    }
    let graph = &mut bench.document.vizlet.graph;
    graph.set_rows_view(synapse, RowsView::All).unwrap();
    graph.vizlet_node_position = GraphPosition { x: -2000.0, y: 0.0 };
    let mut sources: Vec<Source> = nodes.into_iter().map(Source::Node).collect();
    sources.push(Source::Vizlet);
    let at = GraphPosition { x: -4000.0, y: 0.0 };
    let graph = &mut bench.document.vizlet.graph;
    let cortex = graph.add_cortex("Spare", vec![spare], at, &bench.library);
    let cortex = cortex.unwrap();
    graph.close_cortex(cortex, at);
    sources.push(Source::Cortex(cortex));
    (bench, sources)
}

/// Switches every property of `engram` In Synapse, and puts axes and buttons on the rows of `synapse` it is on.
fn wire(bench: &mut Bench, synapse: NodeId, engram: NodeId) {
    let mut drawn = self::engram(bench, engram);
    for property in LOOK_PROPERTIES.into_iter().chain(["Width", "Height"]) {
        drawn.set_in_synapse(property, true);
    }
    bench.library.insert_engram(drawn);
    move_to(bench, synapse, 0.0);
    for (field, axis) in [
        ("PositionX", Some(1)),
        ("PositionX", Some(2)),
        ("PositionY", Some(1)),
        ("Width", None),
        ("Width", Some(1)),
        ("FillAlpha", Some(1)),
        ("Colour", None),
        ("Visible", None),
    ] {
        let piece = match axis {
            Some(number) => bench.axis(number),
            None => button(bench),
        };
        let at = row_in_view(bench, synapse, field);
        assert_eq!(bench.drop_at(piece, at).refused, None, "{field}");
    }
}

/// Moves the graph until the row of `field` on `synapse` is well inside the screen, and returns its middle there.
fn row_in_view(bench: &mut Bench, synapse: NodeId, field: &str) -> Pos2 {
    for up in [0.0, 500.0, 1000.0] {
        bench.document.view = GraphView::new(Some(Place::full_size(vec2(60.0, -up))));
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
        let at = bench.row_rect(row(bench, synapse, field)).center();
        if (150.0..700.0).contains(&at.y) {
            return at;
        }
    }
    panic!("{field} is not in view");
}

fn button(bench: &mut Bench) -> DraggedPiece {
    let port = Port::Signal(SignalKind::Button, NonZeroU16::MIN);
    let node = bench.stick_node();
    DraggedPiece {
        piece: Piece::Output(Endpoint { node, port }),
        label: "Button1".to_owned(),
        nib: Nib::Value(ValueType::Boolean),
    }
}

fn engram(bench: &Bench, node: NodeId) -> starvizion_model::Engram {
    let NodeKind::Engram(id) = bench.document.vizlet.graph.node(node).unwrap().kind else {
        panic!("not an Engram");
    };
    bench.library.engram(id).unwrap().clone()
}

fn move_to(bench: &mut Bench, node: NodeId, x: f32) {
    let graph = &mut bench.document.vizlet.graph;
    graph.move_node(node, GraphPosition { x, y: 0.0 }).unwrap();
}

pub(super) fn set_width(bench: &mut Bench, source: Source, width: Option<f32>) {
    let graph = &mut bench.document.vizlet.graph;
    let size = GraphSize {
        width,
        height: None,
    };
    match source {
        Source::Vizlet => graph.vizlet_node_size = size,
        Source::Node(node) => graph.resize_node(node, size).unwrap(),
        Source::Cortex(cortex) => graph.resize_cortex(cortex, size),
    }
}

/// The frame of `source`'s node on a screen tall enough for all of it, and the words in it.
fn drawn(bench: &mut Bench, source: Source) -> (Rect, Vec<Words>) {
    let (frame, shapes) = shapes_of(bench, source);
    let mut looking = Looking {
        frame,
        fills: Vec::new(),
        words: Vec::new(),
    };
    for shape in &shapes {
        looking.look_at(&shape.shape, shape.clip_rect);
    }
    (frame, looking.words)
}

pub(super) fn shapes_of(bench: &mut Bench, source: Source) -> (Rect, Vec<ClippedShape>) {
    let graph = &bench.document.vizlet.graph;
    let at = match source {
        Source::Node(node) => graph.node(node).unwrap().position,
        Source::Vizlet => graph.vizlet_node_position,
        Source::Cortex(id) => graph.cortex(id).unwrap().closed_position,
    };
    let place = Place::full_size(vec2(60.0 - at.x, 60.0 - at.y));
    bench.document.view = GraphView::new(Some(place));
    let tall = |input: &mut RawInput| {
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 3000.0)));
    };
    // WHY: a tooltip under the pointer would lie over the node.
    bench.frame_as(vec![Event::PointerGone], tall);
    for _ in 0..5 {
        bench.frame_as(Vec::new(), tall);
    }
    let (_, output) = bench.frame_as(Vec::new(), tall);
    let frame = node_rect(&bench.context, &bench.document, source);
    (frame, output.shapes)
}

/// Goes through what is drawn, from the back to the front.
struct Looking {
    frame: Rect,
    fills: Vec<(Rect, Color32)>,
    words: Vec<Words>,
}

impl Looking {
    fn look_at(&mut self, shape: &Shape, seen: Rect) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| self.look_at(shape, seen)),
            Shape::Rect(rect) => self.fills.push((rect.rect.intersect(seen), rect.fill)),
            Shape::Path(path) if path.closed => {
                let at = shape.visual_bounding_rect().intersect(seen);
                self.fills.push((at, path.fill));
            }
            // WHY: the turned letters on the buttons of a direction are pictures.
            Shape::Text(text) if text.angle == 0.0 => self.words(text, seen),
            _ => {}
        }
    }

    fn words(&mut self, text: &TextShape, seen: Rect) {
        let at = text.galley.rect.translate(text.pos.to_vec2());
        let words = text.galley.text();
        // WHY: "A" over "b", and "Ab", are pictures on those buttons too.
        let is_picture = ["A", "b", "Ab"].contains(&words);
        if !self.frame.contains(at.center()) || words.trim().is_empty() || is_picture {
            return;
        }
        let under = self
            .fills
            .iter()
            .filter(|(fill, _)| fill.contains(at.center()));
        let ground = under.fold(Color32::BLACK, |ground, (_, fill)| ground.blend(*fill));
        let format = &text.galley.job.sections[0].format;
        let own = Some(format.color).filter(|colour| *colour != Color32::PLACEHOLDER);
        let colour = (text.override_text_color.or(own)).unwrap_or(text.fallback_color);
        self.words.push(Words {
            text: words.to_owned(),
            at,
            seen,
            size: format.font_id.size,
            colour: ground.blend(colour.gamma_multiply(text.opacity_factor)),
            ground,
        });
    }
}

fn texts_in<'a>(shape: &'a Shape, texts: &mut Vec<&'a TextShape>) {
    match shape {
        Shape::Vec(shapes) => shapes.iter().for_each(|shape| texts_in(shape, texts)),
        Shape::Text(text) => texts.push(text),
        _ => {}
    }
}
