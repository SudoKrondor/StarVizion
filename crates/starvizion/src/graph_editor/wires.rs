//! The dashes on a graph's wires (D61, D62). A Signal's wire is dashed, and the dashes run the way
//! the data flows. In the themes that tell nothing apart by colour alone, every kind of wire has a
//! line pattern of its own.
//!
//! egui-snarl draws every wire as one solid line, all of them in one shape behind the nodes. That
//! shape is changed after the graph is drawn, so where a wire runs, and clicking and hovering it,
//! stay egui-snarl's. Wires that lie on each other, as those of a folded group of buttons do (D100), are
//! drawn once.

use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{Painter, Pos2, Rect, Shape, Style, Ui, epaint::PathStroke, layers::ShapeIdx};
use starvizion_model::ValueType;

use crate::graph_view::Nib;
use crate::theme;

/// How fast the dashes run, in graph points a second (the mockup: 13 in 0.9 s).
const SPEED: f32 = 13.0 / 0.9;
/// The time between two redraws for the dashes: smooth enough at their speed.
const REDRAW: Duration = Duration::from_millis(33);
/// The most the dashes move on in one frame, so they do not jump after a pause.
const LONGEST_STEP: f32 = 0.1;
/// How far a wire may start from the piece it belongs to, in graph points.
const NEAR: f32 = 0.5;

/// The dashes of one graph.
#[derive(Debug)]
pub struct Flow {
    /// Whether they move, as set in Settings.
    pub moving: bool,
    /// How far they have run, in graph points.
    run: f32,
}

impl Default for Flow {
    fn default() -> Flow {
        Flow {
            moving: true,
            run: 0.0,
        }
    }
}

/// Where the wires of an output start, and how they look.
#[derive(Debug, Clone, Copy)]
pub struct WireStart {
    pub at: Pos2,
    pub nib: Nib,
    pub signal: Signal,
}

/// Whether an output is a Signal, and if so whether data comes from it now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    No,
    /// Its device is not there: dashed, but nothing flows.
    Quiet,
    Live,
}

/// What a graph is painted with.
#[derive(Clone)]
pub struct Canvas {
    pub painter: Painter,
    pub style: Arc<Style>,
    /// The shape its wires are in, behind every node.
    pub wires: ShapeIdx,
}

/// A place on the frame of an open Cortex where the wires show again, as the frame hides them (D75).
pub struct OverFrame {
    shape: ShapeIdx,
    /// Where wires end on nodes the frame lies over: those wires stay hidden.
    hidden: Vec<Pos2>,
}

impl OverFrame {
    /// Keeps the place over `frame`, which `painter` just drew.
    pub fn new(painter: &Painter, frame: Rect, hidden: Vec<Pos2>) -> OverFrame {
        let on_frame = painter.with_clip_rect(painter.clip_rect().intersect(frame));
        OverFrame {
            shape: on_frame.add(Shape::Noop),
            hidden,
        }
    }

    fn shows(&self, wire: &Shape) -> bool {
        let Shape::Path(path) = wire else {
            return true;
        };
        let ends = [path.points.first(), path.points.last()];
        let is_hidden = |end: &Pos2| self.hidden.iter().any(|at| at.distance(*end) < NEAR);
        !ends.into_iter().flatten().any(is_hidden)
    }
}

/// Keeps the place of the shape egui-snarl draws its wires in. Called when the graph's
/// background was just drawn.
pub fn mark(painter: &Painter) -> ShapeIdx {
    // WHY: egui-snarl reserves the shape for its wires right after the background, so it is the
    // one after this empty one.
    let ShapeIdx(here) = painter.add(Shape::Noop);
    ShapeIdx(here + 1)
}

impl Flow {
    /// Turns the solid wires in the shape at `wires` on `painter`'s layer into dashed ones, shows them
    /// over `frames` too, and asks for the next frame if any moves.
    pub fn draw(
        &mut self,
        ui: &Ui,
        painter: &Painter,
        (wires, frames): (ShapeIdx, &[OverFrame]),
        starts: &[WireStart],
    ) {
        let runs = self.moving && is_watched(ui);
        if runs {
            let step = ui.input(|input| input.unstable_dt).min(LONGEST_STEP);
            // WHY: it starts over after two hours, before an f32 loses the fractions.
            self.run = (self.run + step * SPEED) % 100_000.0;
        }
        let patterns = theme::palette(ui.ctx()).patterns;
        let mut any_moves = false;
        ui.ctx().graphics_mut(|graphics| {
            let layer = graphics.entry(painter.layer_id());
            let mut solid = Vec::new();
            layer.mutate_shape(wires, |drawn| {
                if let Shape::Vec(lines) = &mut drawn.shape {
                    solid = std::mem::take(lines);
                }
            });
            drop_repeated(&mut solid);
            let mut shown = Vec::new();
            let mut on_frames = vec![Vec::new(); frames.len()];
            for line in solid {
                let (drawn, moves) = self.drawn(&line, starts, patterns);
                any_moves |= moves;
                for (frame, on_frame) in frames.iter().zip(&mut on_frames) {
                    if frame.shows(&line) {
                        on_frame.extend_from_slice(&drawn);
                    }
                }
                shown.extend(drawn);
            }
            layer.mutate_shape(wires, |drawn| drawn.shape = Shape::Vec(shown));
            for (frame, on_frame) in frames.iter().zip(on_frames) {
                layer.mutate_shape(frame.shape, |drawn| drawn.shape = Shape::Vec(on_frame));
            }
        });
        if runs && any_moves {
            ui.ctx().request_repaint_after(REDRAW);
        }
    }

    /// The solid wire `line` as it is drawn, in dashes if it has them, and whether they move.
    fn drawn(&self, line: &Shape, starts: &[WireStart], patterns: bool) -> (Vec<Shape>, bool) {
        let dashed = wire(line, starts).and_then(|(points, stroke, start)| {
            let pattern = pattern(start, patterns, self.moving)?;
            Some((points, stroke, start, pattern))
        });
        let Some((points, stroke, start, pattern)) = dashed else {
            return (vec![line.clone()], false);
        };
        let live = start.signal == Signal::Live;
        let run = if live { self.run } else { 0.0 };
        let dashes = dashes(points, pattern, run).into_iter();
        let lines = dashes.map(|dash| Shape::line(dash, stroke.clone()));
        (lines.collect(), live)
    }
}

/// Whether the user is at the main window: it has the focus and can be seen.
///
/// WHY: Windows does not say that a window is covered, so without the focus the dashes would keep
/// redrawing the main window behind a borderless game (Krondor, 2026-12-25).
pub fn is_watched(ui: &Ui) -> bool {
    ui.input(|input| input.focused && input.viewport().visible() != Some(false))
}

/// Leaves one of the wires of one colour that run the same way: the first, which is the one egui-snarl marks when it
/// is pointed at.
fn drop_repeated(wires: &mut Vec<Shape>) {
    let mut kept: Vec<Shape> = Vec::with_capacity(wires.len());
    for wire in wires.drain(..) {
        if !kept.iter().any(|other| is_same_way(other, &wire)) {
            kept.push(wire);
        }
    }
    *wires = kept;
}

fn is_same_way(one: &Shape, other: &Shape) -> bool {
    let (Shape::Path(one), Shape::Path(other)) = (one, other) else {
        return false;
    };
    one.points == other.points && one.stroke.color == other.stroke.color
}

/// The points and the stroke of `shape` if it is a wire of one of `starts`, and which.
fn wire<'a>(
    shape: &'a Shape,
    starts: &'a [WireStart],
) -> Option<(&'a [Pos2], &'a PathStroke, &'a WireStart)> {
    let Shape::Path(path) = shape else {
        return None;
    };
    let first = path.points.first()?;
    let start = starts
        .iter()
        .find(|start| start.at.distance(*first) < NEAR)?;
    Some((&path.points, &path.stroke, start))
}

/// The lengths of a wire's dashes and gaps, by turns; `None` for a solid wire. `patterns` is
/// whether the theme gives each kind of wire its own; without them, a wire is
/// dashed only for the dashes to move on it.
fn pattern(start: &WireStart, patterns: bool, moving: bool) -> Option<&'static [f32]> {
    const SIGNAL: &[f32] = &[7.0, 6.0];
    if !patterns {
        return (moving && start.signal != Signal::No).then_some(SIGNAL);
    }
    match start.nib {
        Nib::Value(ValueType::Number) => Some(SIGNAL),
        Nib::Value(ValueType::Boolean) => Some(&[2.0, 4.5]),
        Nib::Value(ValueType::Text) => Some(&[8.0, 2.0, 1.0, 2.0]),
        Nib::Value(ValueType::Color) => Some(&[10.0, 3.0]),
        Nib::Engram => None,
        Nib::Kinesis => Some(&[14.0, 6.0]),
        Nib::Glia => Some(&[3.0, 5.0]),
        Nib::Plugin => Some(&[3.0, 3.0, 9.0, 3.0]),
        Nib::Drawing => Some(&[13.0, 3.0, 2.0, 3.0]),
    }
}

/// The dashes of `pattern` along the line through `points`, moved on by `run`.
fn dashes(points: &[Pos2], pattern: &[f32], run: f32) -> Vec<Vec<Pos2>> {
    let whole: f32 = pattern.iter().sum();
    // Where in the pattern the line starts: moving on means it starts further back.
    let mut at = (-run).rem_euclid(whole);
    let mut part = 0;
    while at >= pattern[part] {
        at -= pattern[part];
        part = (part + 1) % pattern.len();
    }
    let mut left = pattern[part] - at;
    let is_dash = |part: usize| part.is_multiple_of(2);
    let mut dashes = Vec::new();
    let mut dash = Vec::new();
    if let (true, Some(&first)) = (is_dash(part), points.first()) {
        dash.push(first);
    }
    for pair in points.windows(2) {
        let (mut from, to) = (pair[0], pair[1]);
        while from.distance(to) > left {
            from += (to - from).normalized() * left;
            if is_dash(part) {
                dash.push(from);
                dashes.push(std::mem::take(&mut dash));
            } else {
                dash.push(from);
            }
            part = (part + 1) % pattern.len();
            left = pattern[part];
        }
        left -= from.distance(to);
        if is_dash(part) {
            dash.push(to);
        }
    }
    if dash.len() > 1 {
        dashes.push(dash);
    }
    dashes
}

#[cfg(test)]
mod tests {
    use eframe::egui::{
        Color32, Event, Modifiers, PointerButton, RawInput, ViewportId, epaint, pos2, vec2,
    };
    use starvizion_model::{GraphPosition, Item, NodeId, Section};

    use super::super::Edits;
    use super::super::device_match::tests::{bench_with, plug_in, theirs};
    use super::super::tests::{Bench, bench_nodes};
    use super::super::when_pressed_box::tests::Pressing;
    use super::*;
    use crate::graph_view::Source;

    /// The dashed wires of the two Signals wired in [`bench_with`], as drawn in the next frame,
    /// and when egui wants the frame after it.
    fn next_frame(bench: &mut Bench, window: fn(&mut RawInput)) -> (Vec<Vec<Pos2>>, Duration) {
        let (_, output) = bench.frame_as(Vec::new(), window);
        let wires = output.shapes.iter().find_map(|drawn| match &drawn.shape {
            Shape::Vec(lines) if matches!(lines.first(), Some(Shape::Path(_))) => Some(lines),
            _ => None,
        });
        let dashes = wires.into_iter().flatten().map(|line| match line {
            Shape::Path(path) => path.points.clone(),
            other => panic!("not a line: {other:?}"),
        });
        let after = output.viewport_output[&ViewportId::ROOT].repaint_delay;
        (dashes.collect(), after)
    }

    /// A graph with two wired Signals, whose device is there, once nothing else moves in it.
    fn live() -> Bench {
        let (mut bench, _) = bench_with(&theirs());
        plug_in(&mut bench, 1, &theirs());
        settle(&mut bench);
        bench
    }

    fn settle(bench: &mut Bench) {
        for _ in 0..40 {
            bench.frame(Vec::new());
        }
    }

    fn still(bench: &mut Bench, window: fn(&mut RawInput), why: &str) -> Vec<Vec<Pos2>> {
        for _ in 0..3 {
            next_frame(bench, window);
        }
        let (before, _) = next_frame(bench, window);
        let (now, after) = next_frame(bench, window);
        assert_eq!(before, now, "{why}: the dashes stand still");
        assert_eq!(after, Duration::MAX, "{why}: no redraw is asked for");
        now
    }

    /// Also fails if egui-snarl draws its wires somewhere else than [`mark`] says.
    #[test]
    fn a_signals_wire_is_dashed_and_the_dashes_ask_for_a_redraw() {
        let mut bench = live();
        let (before, _) = next_frame(&mut bench, |_| {});
        let (now, after) = next_frame(&mut bench, |_| {});
        assert!(now.len() > 4, "two wires in dashes: {}", now.len());
        assert_ne!(before, now, "the dashes run");
        assert!(after <= REDRAW, "{after:?}");
        assert!(after > Duration::ZERO, "not at every frame");
    }

    #[test]
    fn the_wires_show_over_the_frame_of_a_cortex_but_for_those_to_a_node_it_hides() {
        let (mut bench, device) = bench_with(&theirs());
        let synapse = bench_nodes(&bench)[0];
        let beside = GraphPosition { x: 0.0, y: -400.0 };
        let graph = &mut bench.document.vizlet.graph;
        graph.move_node(synapse, beside).unwrap();
        for node in [device, synapse] {
            bench.document.selected.add(Source::Node(node));
        }
        assert!(bench.document.make_cortex(&bench.library).graph_changed);
        bench.document.naming = None;
        settle(&mut bench);
        let (_, output) = bench.frame_as(Vec::new(), |_| {});
        let drawn = output.shapes.iter().filter_map(|drawn| match &drawn.shape {
            Shape::Vec(lines) if matches!(lines.first(), Some(Shape::Path(_))) => Some(lines),
            _ => None,
        });
        let drawn: Vec<_> = drawn.collect();
        assert_eq!(drawn.len(), 2, "behind the nodes, and over the frame");
        assert_eq!(drawn[0], drawn[1]);

        let (from, to) = (pos2(0.0, 0.0), pos2(90.0, 40.0));
        let wire = Shape::line(vec![from, pos2(50.0, 0.0), to], (2.0, Color32::WHITE));
        let shows = |hidden: &[Pos2]| {
            let hidden = hidden.to_vec();
            let shape = ShapeIdx(0);
            OverFrame { shape, hidden }.shows(&wire)
        };
        assert!(shows(&[]) && shows(&[pos2(50.0, 0.0)]));
        assert!(!shows(&[from]) && !shows(&[to]));
    }

    #[test]
    fn nothing_is_redrawn_for_the_dashes_when_nobody_is_watching() {
        let mut bench = live();
        let dashes = still(&mut bench, |input| input.focused = false, "no focus");
        assert!(dashes.len() > 4, "still dashed");
        let minimized = |input: &mut RawInput| {
            let window = input.viewports.entry(ViewportId::ROOT).or_default();
            window.minimized = Some(true);
        };
        still(&mut bench, minimized, "minimized");
        let covered = |input: &mut RawInput| {
            let window = input.viewports.entry(ViewportId::ROOT).or_default();
            window.occluded = Some(true);
        };
        still(&mut bench, covered, "covered");
    }

    #[test]
    fn switched_off_the_wires_are_solid_and_nothing_is_redrawn() {
        let mut bench = live();
        bench.document.flow.moving = false;
        assert_eq!(still(&mut bench, |_| {}, "off").len(), 2);

        theme::Theme::ColourBlind.apply(&bench.context);
        settle(&mut bench);
        let patterned = still(&mut bench, |_| {}, "off, with patterns").len();
        assert!(patterned > 4, "each kind keeps its pattern: {patterned}");
    }

    #[test]
    fn the_wires_of_a_device_not_there_stand_still() {
        let (mut bench, _) = bench_with(&theirs());
        settle(&mut bench);
        assert!(still(&mut bench, |_| {}, "missing").len() > 4);
    }

    #[test]
    fn signal_wires_out_of_view_ask_for_no_redraw() {
        let mut bench = live();
        let place = super::super::Place::full_size(vec2(90_000.0, 0.0));
        bench.document.view = super::super::GraphView::new(Some(place));
        settle(&mut bench);
        assert!(still(&mut bench, |_| {}, "out of view").is_empty());
    }

    /// Where each dash on a line from 0 to 30 along X starts and ends.
    fn on_a_line(run: f32) -> Vec<(f32, f32)> {
        let line = [pos2(0.0, 0.0), pos2(12.0, 0.0), pos2(30.0, 0.0)];
        dashes(&line, &[7.0, 6.0], run)
            .iter()
            .map(|dash| (dash[0].x, dash[dash.len() - 1].x))
            .collect()
    }

    #[test]
    fn dashes_run_from_the_signal_to_the_row() {
        assert_eq!(on_a_line(0.0), [(0.0, 7.0), (13.0, 20.0), (26.0, 30.0)]);
        assert_eq!(on_a_line(2.0), [(2.0, 9.0), (15.0, 22.0), (28.0, 30.0)]);
        assert_eq!(on_a_line(8.0), [(0.0, 2.0), (8.0, 15.0), (21.0, 28.0)]);
        assert_eq!(on_a_line(13.0), on_a_line(0.0));
    }

    #[test]
    fn a_dash_follows_a_bend() {
        let bent = [pos2(0.0, 0.0), pos2(4.0, 0.0), pos2(4.0, 10.0)];
        let dashes = dashes(&bent, &[7.0, 6.0], 0.0);
        assert_eq!(dashes[0], [pos2(0.0, 0.0), pos2(4.0, 0.0), pos2(4.0, 3.0)]);
    }

    #[test]
    fn every_kind_of_wire_has_its_own_pattern_where_colour_is_not_enough() {
        let kinds = [
            Nib::Value(ValueType::Number),
            Nib::Value(ValueType::Boolean),
            Nib::Value(ValueType::Text),
            Nib::Value(ValueType::Color),
            Nib::Engram,
            Nib::Kinesis,
            Nib::Glia,
            Nib::Drawing,
        ];
        let patterns = kinds.map(|nib| {
            let start = WireStart {
                at: Pos2::ZERO,
                nib,
                signal: Signal::No,
            };
            assert_eq!(
                pattern(&start, false, true),
                None,
                "solid in the other themes"
            );
            pattern(&start, true, true)
        });
        for (index, one) in patterns.iter().enumerate() {
            assert!(!patterns[..index].contains(one), "{index} repeats one");
        }
    }

    /// A Synapse with the stick's twelve buttons on it, both in view, the wires solid.
    fn twelve_buttons() -> (Pressing, NodeId) {
        let mut pressing = Pressing::with_a_capsule();
        let stick = pressing.bench.stick_node();
        let graph = &mut pressing.bench.document.vizlet.graph;
        graph
            .move_node(
                stick,
                GraphPosition {
                    x: -500.0,
                    y: -400.0,
                },
            )
            .unwrap();
        pressing.bench.document.flow.moving = false;
        let title = pressing.title();
        assert_eq!(pressing.drop_buttons(None, title).refused, None);
        settle(&mut pressing.bench);
        (pressing, stick)
    }

    /// The wires of buttons, as they are drawn.
    fn button_wires(pressing: &mut Pressing) -> Vec<Vec<Pos2>> {
        let colour = theme::palette(&pressing.bench.context).boolean;
        let (_, output) = pressing.bench.frame_as(Vec::new(), |_| {});
        let drawn = output
            .shapes
            .into_iter()
            .filter_map(|drawn| match drawn.shape {
                Shape::Vec(lines) => Some(lines),
                _ => None,
            });
        let paths = drawn.flatten().filter_map(|line| match line {
            Shape::Path(path) => Some(path),
            _ => None,
        });
        let is_button = |path: &epaint::PathShape| {
            path.stroke.color == epaint::ColorMode::Solid(colour) && path.points.len() > 4
        };
        paths.filter(is_button).map(|path| path.points).collect()
    }

    fn fold_buttons(pressing: &mut Pressing, stick: NodeId) {
        let graph = &mut pressing.bench.document.vizlet.graph;
        graph.toggle_section(stick, Section::Buttons).unwrap();
        settle(&mut pressing.bench);
    }

    #[test]
    fn a_folded_group_of_buttons_has_one_wire_and_an_open_one_a_wire_each() {
        let (mut pressing, stick) = twelve_buttons();
        let open = button_wires(&mut pressing).len();
        assert_eq!(open, 8 + 1, "1 to 8 are open, 9 to 12 folded");

        fold_buttons(&mut pressing, stick);
        assert_eq!(button_wires(&mut pressing).len(), 1);
        let wires = pressing.bench.document.vizlet.graph.wires().iter();
        assert_eq!(wires.filter(|wire| wire.from.node == stick).count(), 12);

        let graph = &mut pressing.bench.document.vizlet.graph;
        graph.device_mut(stick).unwrap().in_use_only = true;
        settle(&mut pressing.bench);
        assert_eq!(button_wires(&mut pressing).len(), 12, "it lists them all");
    }

    #[test]
    fn a_right_click_takes_off_every_button_that_the_one_wire_stands_for() {
        let (mut pressing, stick) = twelve_buttons();
        // The one wire of 9 to 12 is the last down the node. What egui gives to be drawn is where it is on screen.
        let mut wires = button_wires(&mut pressing);
        wires.sort_by(|one, other| one[0].y.total_cmp(&other[0].y));
        let folded = wires.pop().unwrap();
        let to_others = |at: Pos2| {
            let others = wires.iter().flatten();
            let each = others.map(|other| other.distance(at));
            each.fold(f32::INFINITY, f32::min)
        };
        let clear = |one: &&Pos2, other: &&Pos2| to_others(**one).total_cmp(&to_others(**other));
        // WHY: at its ends a wire is over the nodes, which take the click.
        let between = folded[0].x + 20.0..folded[folded.len() - 1].x - 20.0;
        let free = folded.iter().filter(|at| between.contains(&at.x));
        let at = *free.max_by(clear).unwrap();
        assert!(to_others(at) > 5.0, "it is not on another wire");
        pressing.bench.frame(vec![Event::PointerMoved(at)]);
        let mut edits = Edits::default();
        for pressed in [true, false] {
            edits.merge(pressing.bench.frame(vec![Event::PointerButton {
                pos: at,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::NONE,
            }]));
        }
        let names: Vec<String> = (1..=8).map(|number| format!("Button{number}")).collect();
        assert_eq!(pressing.names(), names);
        let synapses = edits.items.iter();
        let synapses = synapses.filter(|item| matches!(item, Item::Synapse(_)));
        assert_eq!(synapses.count(), 1, "only the newest is saved");

        fold_buttons(&mut pressing, stick);
        assert_eq!(button_wires(&mut pressing).len(), 1);
    }
}
