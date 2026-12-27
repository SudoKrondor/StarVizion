//! The points of a Line or a Path in the preview of its Engram's tab (Refactor 23c; plan 1.5a, D76):
//! a handle on each, dragged to move it. On a Path a plain click adds a point at the end, Ctrl+click
//! on a stretch puts one between its two ends, and a right-click takes one away. A diamond in the
//! middle of each stretch is dragged to bend it, and a right-click makes it straight (Refactor 23d).
//! A coordinate or a bend that is a formula stays as it is.

use eframe::egui::{
    self, Align2, Id, PointerButton, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
    vec2,
};
use starvizion_model::{Engram, Join, Point, Renumbered, SettingValue, Shape};
use starvizion_render::curve;

use crate::theme;

/// How far from a point, on screen, a press still takes it.
const HANDLE_REACH: f32 = 7.0;
/// How far from a stretch, on screen, a Ctrl+click still puts a point on it, as in the mockup.
const EDGE_REACH: f32 = 10.0;
const HANDLE_RADIUS: f32 = 5.0;
/// From the middle of a stretch's diamond to its corners.
const DIAMOND_RADIUS: f32 = 5.0;
/// A bend dragged to less than this is straight, as in the mockup.
const LEAST_BEND: f32 = 2.0;
/// The fewest points a right-click leaves on a Path, as in the mockup.
const FEWEST: usize = 2;
/// The setting that bends a Line.
const LINE_BEND: &str = "BendAmount";

/// The handles of an Engram's points where the preview draws them.
pub struct Handles {
    /// Where the Engram's own 0, 0 is on screen.
    centre: Pos2,
    /// How many points on screen one of its pixels is.
    scale: f32,
    points: Vec<Handle>,
    /// A Path, whose points are added and taken away; a Line has its two.
    path: bool,
    stretches: Vec<Stretch>,
}

/// What is dragged in the preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dragged {
    /// The point at this place.
    Point(usize),
    /// The bend of the stretch into the point at this place.
    Bend(usize),
}

/// One point's handle.
struct Handle {
    at: Pos2,
    /// `1`, `2` on a Path, `S` and `E` on a Line, as in the mockup.
    label: String,
    /// Which of X and Y are numbers, which a drag moves.
    moves: [bool; 2],
}

/// One stretch between two points, with a diamond at its middle.
struct Stretch {
    /// The point it comes into, whose bend it has: the first of the part for one that closes it.
    into: usize,
    /// Where a point put on it goes in the Path's list: before the one it comes into, or last in
    /// the part it closes.
    place: usize,
    /// On screen.
    ends: [Pos2; 2],
    /// In the Engram's own pixels.
    bend: f32,
    /// Whether the bend is a number, which a drag changes; a Line's can be a formula.
    moves: bool,
}

impl Stretch {
    fn middle(&self, scale: f32) -> Pos2 {
        self.ends[0].lerp(self.ends[1], 0.5) + left_of(self.ends) * self.bend * scale
    }
}

impl Handles {
    /// The handles of `engram`'s points where `worked_out`, the same Engram with its formulas worked
    /// out, has them, around `centre` at `scale`.
    pub fn new(engram: &Engram, worked_out: &Engram, (centre, scale): (Pos2, f32)) -> Handles {
        let is_line = matches!(engram.shape(), Shape::Line(_));
        let points = worked_out.points().iter().enumerate().map(|(index, at)| {
            let name = engram.point_name(index);
            let moves = ["X", "Y"].map(|axis| {
                let number = engram.number(&format!("{name}{axis}"));
                number.is_some_and(|number| number.formula.is_none())
            });
            let label = match is_line {
                true => name[..1].to_owned(),
                false => (index + 1).to_string(),
            };
            let at = centre + scale * vec2(at.x.value() as f32, at.y.value() as f32);
            Handle { at, label, moves }
        });
        let points: Vec<Handle> = points.collect();
        let stretches = match is_line {
            true => line_stretch(engram, worked_out, &points),
            false => path_stretches(worked_out, &points),
        };
        Handles {
            centre,
            scale,
            points,
            path: matches!(engram.shape(), Shape::Path(_)),
            stretches,
        }
    }

    /// A circle on each point whose X and Y are numbers, a square on one with a formula, with its
    /// label and ƒ, and a diamond in the middle of each stretch, filled on a bent one (ours, as in the
    /// mockup). Each is known by [`handle_id`] or [`bend_id`] of `preview`.
    pub fn paint(&self, ui: &Ui, preview: Id) {
        let palette = theme::palette(ui.ctx());
        let painter = ui.painter();
        let back = ui.visuals().extreme_bg_color;
        let font = egui::TextStyle::Small.resolve(ui.style());
        for stretch in &self.stretches {
            let middle = stretch.middle(self.scale);
            let reach = Rect::from_center_size(middle, Vec2::splat(2.0 * HANDLE_REACH));
            ui.interact(reach, bend_id(preview, stretch.into), Sense::hover());
            let colour = if stretch.moves {
                palette.number
            } else {
                palette.note
            };
            let fill = if stretch.bend == 0.0 { back } else { colour };
            let corners = [Vec2::UP, Vec2::RIGHT, Vec2::DOWN, Vec2::LEFT];
            let corners = corners.map(|to| middle + to * DIAMOND_RADIUS).to_vec();
            painter.add(egui::Shape::convex_polygon(
                corners,
                fill,
                Stroke::new(1.2, colour),
            ));
        }
        for (index, handle) in self.points.iter().enumerate() {
            let reach = Rect::from_center_size(handle.at, Vec2::splat(2.0 * HANDLE_REACH));
            ui.interact(reach, handle_id(preview, index), Sense::hover());
            let plain = handle.moves == [true, true];
            let colour = if plain { palette.number } else { palette.note };
            let stroke = Stroke::new(1.5, colour);
            if plain {
                painter.circle(handle.at, HANDLE_RADIUS, back, stroke);
            } else {
                let square = Rect::from_center_size(handle.at, Vec2::splat(2.0 * HANDLE_RADIUS));
                painter.rect(square, 0.0, back, stroke, StrokeKind::Middle);
            }
            let label = match plain {
                true => handle.label.clone(),
                false => format!("{} ƒ", handle.label),
            };
            let beside = handle.at + vec2(HANDLE_RADIUS + 2.0, -HANDLE_RADIUS - 2.0);
            painter.text(beside, Align2::LEFT_BOTTOM, label, font.clone(), colour);
        }
    }

    /// The point whose handle is at `at`, the nearest if several are.
    fn handle_at(&self, at: Pos2) -> Option<usize> {
        let near = self
            .points
            .iter()
            .enumerate()
            .map(|(index, handle)| (index, handle.at.distance(at)));
        let near = near.filter(|(_, distance)| *distance <= HANDLE_REACH);
        near.min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(index, _)| index)
    }

    /// The stretch at `at` that a point can be put on, following its bend, and how far along it `at`
    /// is, from 0 to 1.
    fn edge_at(&self, at: Pos2) -> Option<(&Stretch, f32)> {
        let on_path = self.stretches.iter().filter(|_| self.path);
        let near = on_path.map(|stretch| {
            let (distance, along) = distance_along(at, &curve_on_screen(stretch, self.scale));
            (stretch, distance, along)
        });
        let near = near.filter(|(_, distance, _)| *distance <= EDGE_REACH);
        near.min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(stretch, _, along)| (stretch, along))
    }

    /// The stretch whose diamond is at `at`, the nearest if several are.
    fn bend_at(&self, at: Pos2) -> Option<&Stretch> {
        let near = (self.stretches.iter())
            .map(|stretch| (stretch, stretch.middle(self.scale).distance(at)));
        let near = near.filter(|(_, distance)| *distance <= HANDLE_REACH);
        near.min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(stretch, _)| stretch)
    }

    /// What a drag from `at` moves: a point before the diamond of a stretch, and neither where a
    /// formula sets it.
    fn grabbed(&self, at: Pos2) -> Option<Dragged> {
        if let Some(point) = self.handle_at(at) {
            let moves = self.points[point].moves.contains(&true);
            return moves.then_some(Dragged::Point(point));
        }
        let stretch = self.bend_at(at).filter(|stretch| stretch.moves)?;
        Some(Dragged::Bend(stretch.into))
    }

    /// The bend that puts the middle of the stretch into the point at `into` beside `at`: whole
    /// pixels, and straight when nearly so, as in the mockup.
    fn bend_to(&self, into: usize, at: Pos2) -> Option<f64> {
        let stretch = self.stretches.iter().find(|stretch| stretch.into == into)?;
        let [start, end] = stretch.ends;
        let bend = ((at - start.lerp(end, 0.5)).dot(left_of(stretch.ends)) / self.scale).round();
        Some(if bend.abs() < LEAST_BEND {
            0.0
        } else {
            f64::from(bend)
        })
    }

    /// The Engram's own pixel at `at` on screen, to whole pixels, as in the mockup.
    fn on_engram(&self, at: Pos2) -> (f64, f64) {
        let own = (at - self.centre) / self.scale;
        (f64::from(own.x.round()), f64::from(own.y.round()))
    }
}

/// The id of the handle of the point at `index` in the preview `preview`.
pub fn handle_id(preview: Id, index: usize) -> Id {
    preview.with(("point", index))
}

/// The id of the diamond of the stretch into the point at `into` in the preview `preview`.
pub fn bend_id(preview: Id, into: usize) -> Id {
    preview.with(("bend", into))
}

/// What the pointer does to `engram`'s points and bends this frame, in `response`, the preview's:
/// what is in `dragging` follows it, a drag on a point or a diamond that can move starts one, and a
/// click is [`click`]'s. Returns what that did to a Path's points' names.
pub fn place(
    ui: &Ui,
    response: &Response,
    handles: &Handles,
    dragging: &mut Option<Dragged>,
    engram: &mut Engram,
) -> Renumbered {
    if response.drag_started_by(PointerButton::Primary) {
        let origin = ui.input(|input| input.pointer.press_origin());
        *dragging = origin.and_then(|at| handles.grabbed(at));
    }
    let Some(dragged) = *dragging else {
        return click(ui, response, handles, engram);
    };
    if let Some(at) = response.interact_pointer_pos() {
        match dragged {
            Dragged::Point(point) => {
                let moves = handles.points[point].moves;
                move_point(engram, point, handles.on_engram(at), moves);
            }
            Dragged::Bend(into) => {
                if let Some(bend) = handles.bend_to(into, at) {
                    set_bend(engram, into, bend);
                }
            }
        }
    }
    if response.drag_stopped() || !ui.input(|input| input.pointer.primary_down()) {
        *dragging = None;
    }
    Renumbered::default()
}

/// A click in the preview: on a Path a plain one adds a point at the end, a Ctrl+click puts one on
/// a stretch and a right-click takes one away; a right-click on a diamond makes its stretch straight.
fn click(ui: &Ui, response: &Response, handles: &Handles, engram: &mut Engram) -> Renumbered {
    let Some(at) = response.interact_pointer_pos() else {
        return Renumbered::default();
    };
    let (point, stretch) = (handles.handle_at(at), handles.bend_at(at));
    if response.secondary_clicked() {
        match (point, stretch) {
            (Some(point), _) if handles.path && engram.points().len() > FEWEST => {
                return remove_point(engram, point);
            }
            (None, Some(stretch)) if stretch.moves => set_bend(engram, stretch.into, 0.0),
            _ => {}
        }
        return Renumbered::default();
    }
    if !response.clicked() || !handles.path || point.is_some() {
        return Renumbered::default();
    }
    let (x, y) = handles.on_engram(at);
    let new = Point::new(x, y);
    if ui.input(|input| input.modifiers.ctrl) {
        return match handles.edge_at(at) {
            Some((stretch, along)) => split(engram, stretch, along, (at, new)),
            None => Renumbered::default(),
        };
    }
    if stretch.is_some() {
        return Renumbered::default();
    }
    insert_point(engram, engram.points().len(), new)
}

/// The one stretch of a Line, bent by its `BendAmount`.
fn line_stretch(engram: &Engram, worked_out: &Engram, points: &[Handle]) -> Vec<Stretch> {
    let bend = worked_out.number(LINE_BEND);
    let stored = engram.number(LINE_BEND);
    vec![Stretch {
        into: 1,
        place: 1,
        ends: [points[0].at, points[1].at],
        bend: bend.map_or(0.0, |bend| bend.value as f32),
        moves: stored.is_some_and(|bend| bend.formula.is_none()),
    }]
}

/// The stretches of each part of a Path, with the one that closes it on a Closed Path.
fn path_stretches(path: &Engram, points: &[Handle]) -> Vec<Stretch> {
    let closed = path.setting("Closed") == Some(SettingValue::OnOff(true));
    let stretch = |from: usize, into: usize, place: usize| Stretch {
        into,
        place,
        ends: [points[from].at, points[into].at],
        bend: path.joins()[into].bend as f32,
        moves: true,
    };
    let mut stretches = Vec::new();
    for part in path.parts() {
        stretches.extend((part.start + 1..part.end).map(|into| stretch(into - 1, into, into)));
        if closed && part.len() > FEWEST {
            stretches.push(stretch(part.end - 1, part.start, part.end));
        }
    }
    stretches
}

/// Bends the stretch into the point at `into`.
fn set_bend(engram: &mut Engram, into: usize, bend: f64) {
    match engram.joins().get(into).copied() {
        Some(join) => engram.set_join(into, Join { bend, ..join }),
        None => {
            engram.set_number(LINE_BEND, bend);
        }
    }
}

/// Puts `point`, which is at `at` on screen, on `stretch` of a Path, `along` it from 0 to 1. The two
/// halves are bent so that the line stays about where it was (ours).
fn split(
    engram: &mut Engram,
    stretch: &Stretch,
    along: f32,
    (at, point): (Pos2, Point),
) -> Renumbered {
    // WHY: the part `t` of a quadratic curve has its middle `t²` as far out, in the same direction, of
    // which its bend is what lies across the half.
    let out = left_of(stretch.ends) * stretch.bend;
    let bend_of = |part: f32, ends| f64::from((part * part * out.dot(left_of(ends))).round());
    let [start, end] = stretch.ends;
    let renumbered = insert_point(engram, stretch.place, point);
    let closes = stretch.into != stretch.place;
    let into = if closes {
        stretch.into
    } else {
        stretch.into + 1
    };
    set_bend(engram, stretch.place, bend_of(along, [start, at]));
    set_bend(engram, into, bend_of(1.0 - along, [at, end]));
    renumbered
}

/// Moves the coordinates of the point at `index` that are numbers to `(x, y)`.
fn move_point(engram: &mut Engram, index: usize, (x, y): (f64, f64), moves: [bool; 2]) {
    let name = engram.point_name(index);
    for ((axis, value), moves) in [("X", x), ("Y", y)].into_iter().zip(moves) {
        if moves {
            engram.set_number(&format!("{name}{axis}"), value);
        }
    }
}

/// Puts `point` into a Path's list at `place`; those after it are renumbered.
fn insert_point(engram: &mut Engram, place: usize, point: Point) -> Renumbered {
    let points = engram.points().iter().cloned().enumerate();
    let mut points: Vec<(Option<usize>, Point)> =
        points.map(|(was, point)| (Some(was), point)).collect();
    points.insert(place.min(points.len()), (None, point));
    engram.set_path_points(points)
}

/// Takes a Path's point at `index` away; those after it are renumbered.
fn remove_point(engram: &mut Engram, index: usize) -> Renumbered {
    let points = engram.points().iter().cloned().enumerate();
    let kept = points
        .filter(|(was, _)| *was != index)
        .map(|(was, point)| (Some(was), point));
    engram.set_path_points(kept.collect())
}

/// To the left of the direction from the first of `ends` to the second, at a length of 1; nothing where
/// they are the same.
fn left_of([start, end]: [Pos2; 2]) -> Vec2 {
    let along = end - start;
    vec2(along.y, -along.x).normalized()
}

/// The points `stretch` runs through on screen.
fn curve_on_screen(stretch: &Stretch, scale: f32) -> Vec<Pos2> {
    let [start, end] = stretch.ends;
    curve(start, end, stretch.bend * scale)
}

/// How far `at` is from the line through `points`, which are evenly along it, and how far along it
/// that is, from 0 to 1.
fn distance_along(at: Pos2, points: &[Pos2]) -> (f32, f32) {
    let pieces = points.len() - 1;
    let near = points.windows(2).enumerate().map(|(index, ends)| {
        let (distance, part) = distance_to(at, ends[0], ends[1]);
        (distance, (index as f32 + part) / pieces as f32)
    });
    near.min_by(|a, b| a.0.total_cmp(&b.0))
        .expect("a stretch has two ends")
}

/// How far `at` is from the straight line from `a` to `b`, and which part of it is nearest.
fn distance_to(at: Pos2, a: Pos2, b: Pos2) -> (f32, f32) {
    let along = b - a;
    let length = along.length_sq();
    if length == 0.0 {
        return (at.distance(a), 0.0);
    }
    let part = ((at - a).dot(along) / length).clamp(0.0, 1.0);
    (at.distance(a + along * part), part)
}

#[cfg(test)]
mod tests {
    use starvizion_model::{Look, Preset, Rgba};

    use super::*;

    fn path() -> Engram {
        let preset = Preset::named("Path").unwrap();
        Engram::new("Zigzag", preset, Look::solid(Rgba::WHITE))
    }

    /// The handles of `engram` at twice its size around 100, 100.
    fn handles(engram: &Engram) -> Handles {
        Handles::new(engram, engram, (Pos2::new(100.0, 100.0), 2.0))
    }

    /// Where a point put on the stretch at `at` goes.
    fn place_at(handles: &Handles, at: Pos2) -> Option<usize> {
        handles.edge_at(at).map(|(stretch, _)| stretch.place)
    }

    fn set_closed(path: &mut Engram) {
        let mut settings = path.settings_mut().iter_mut();
        let closed = settings.find(|s| s.name() == "Closed").unwrap();
        closed.set(SettingValue::OnOff(true)).unwrap();
    }

    fn bends(path: &Engram) -> Vec<f64> {
        path.joins().iter().map(|join| join.bend).collect()
    }

    #[test]
    fn a_stretch_is_bent_at_its_diamond_and_found_along_its_curve() {
        let mut path = path();
        let flat = handles(&path);
        // P1 (-30, 10) and P3 (30, 10) are level once P2 is taken away.
        assert_eq!(flat.grabbed(Pos2::new(70.0, 100.0)), Some(Dragged::Bend(1)));
        remove_point(&mut path, 1);
        let flat = handles(&path);
        let above = Pos2::new(103.0, 80.0);
        assert_eq!(flat.bend_to(1, above), Some(20.0), "to the left is up");
        assert_eq!(flat.bend_to(1, Pos2::new(100.0, 122.0)), Some(0.0));
        set_bend(&mut path, 1, 20.0);
        let bent = handles(&path);
        assert_eq!(bent.grabbed(Pos2::new(100.0, 80.0)), Some(Dragged::Bend(1)));
        assert_eq!(place_at(&bent, Pos2::new(100.0, 81.0)), Some(1));
        assert_eq!(place_at(&bent, Pos2::new(100.0, 120.0)), None, "it left");
    }

    #[test]
    fn a_point_put_on_a_bent_stretch_leaves_the_line_about_where_it_was() {
        let mut path = path();
        remove_point(&mut path, 1);
        set_bend(&mut path, 1, 20.0);
        let before = curve(Pos2::new(-30.0, 10.0), Pos2::new(30.0, 10.0), 20.0);
        let bent = handles(&path);
        let (stretch, along) = bent.edge_at(Pos2::new(100.0, 80.0)).unwrap();
        let at = Pos2::new(100.0, 80.0);
        split(&mut path, stretch, along, (at, Point::new(0.0, -10.0)));
        assert_eq!(bends(&path), [0.0, 4.0, 4.0]);
        let first = curve(Pos2::new(-30.0, 10.0), Pos2::new(0.0, -10.0), 4.0);
        for at in first {
            assert!(distance_along(at, &before).0 < 1.0, "{at:?}");
        }
    }

    #[test]
    fn each_part_has_its_own_stretches_and_a_point_on_its_closing_one_is_its_last() {
        let mut path = path();
        let corners = [(0, 0), (20, 0), (20, 20), (40, 0), (60, 0), (60, 20)];
        let corners = corners.map(|(x, y)| (None, Point::new(f64::from(x), f64::from(y))));
        path.set_path_points(corners.to_vec());
        let second = Join {
            bend: 8.0,
            after_break: true,
        };
        path.set_join(3, second);
        let intos = |path: &Engram| -> Vec<usize> {
            let handles = handles(path);
            handles.stretches.iter().map(|s| s.into).collect()
        };
        assert_eq!(intos(&path), [1, 2, 4, 5], "none over the break");
        set_closed(&mut path);
        assert_eq!(intos(&path), [1, 2, 0, 4, 5, 3]);

        let now = handles(&path);
        let closing = &now.stretches[2];
        let middle = Pos2::new(120.0, 120.0);
        split(&mut path, closing, 0.5, (middle, Point::new(10.0, 10.0)));
        assert_eq!(path.parts(), [0..4, 4..7], "last of the first part");
        let now = handles(&path);
        let middle = Pos2::new(200.0, 120.0);
        let new = (middle, Point::new(50.0, 10.0));
        split(&mut path, &now.stretches[6], 0.5, new);
        assert_eq!(path.parts(), [0..4, 4..8]);
        assert_eq!(bends(&path), [0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 2.0]);
    }

    #[test]
    fn a_lines_bend_is_dragged_unless_it_is_a_formula() {
        let line = Preset::named("Line").unwrap();
        let mut line = Engram::new("Rule", line, Look::solid(Rgba::WHITE));
        let middle = Pos2::new(100.0, 100.0);
        assert_eq!(handles(&line).grabbed(middle), Some(Dragged::Bend(1)));
        assert_eq!(place_at(&handles(&line), middle), None, "two points only");
        set_bend(&mut line, 1, 12.0);
        assert_eq!(line.number(LINE_BEND).unwrap().value, 12.0);
        line.set_number(LINE_BEND, 0.0);
        line.set_formula(LINE_BEND, "Thickness * 0");
        assert_eq!(handles(&line).grabbed(middle), None);
    }

    #[test]
    fn a_stretch_is_found_near_it_and_the_closing_one_only_when_closed() {
        let mut path = path();
        let open = handles(&path);
        assert_eq!(open.points[0].at, Pos2::new(40.0, 120.0), "P1 is (-30, 10)");
        assert_eq!(
            place_at(&open, Pos2::new(70.0, 105.0)),
            Some(1),
            "between P1 and P2"
        );
        assert_eq!(
            place_at(&open, Pos2::new(130.0, 105.0)),
            Some(2),
            "between P2 and P3"
        );
        assert_eq!(place_at(&open, Pos2::new(100.0, 120.0)), None, "open");
        assert_eq!(open.handle_at(Pos2::new(104.0, 82.0)), Some(1));
        assert_eq!(open.handle_at(Pos2::new(110.0, 82.0)), None);

        set_closed(&mut path);
        assert_eq!(
            place_at(&handles(&path), Pos2::new(100.0, 121.0)),
            Some(3),
            "last"
        );
    }

    #[test]
    fn a_point_put_in_or_taken_away_renumbers_those_after_it() {
        let mut path = path();
        path.set_in_synapse("P3", true);
        let renumbered = insert_point(&mut path, 1, Point::new(1.0, 1.0));
        let renamed =
            [("P2", "P3"), ("P3", "P4")].map(|(old, new)| (old.to_owned(), new.to_owned()));
        assert_eq!(renumbered.renamed, renamed);
        assert!(path.in_synapse("P4") && !path.in_synapse("P3"));
        assert_eq!(path.points()[1], Point::new(1.0, 1.0));

        let renumbered = remove_point(&mut path, 0);
        assert_eq!(renumbered.gone, ["P1"]);
        assert_eq!(path.points().len(), 3);
        assert!(path.in_synapse("P3"));
    }

    #[test]
    fn a_coordinate_that_is_a_formula_stays_when_its_point_is_dragged() {
        let mut path = path();
        path.set_formula("P2Y", "VizletHeight / -4");
        let moves = handles(&path).points[1].moves;
        assert_eq!(moves, [true, false]);
        move_point(&mut path, 1, (12.0, 34.0), moves);
        assert_eq!(path.number("P2X").unwrap().value, 12.0);
        assert_eq!(
            path.number("P2Y").unwrap().formula,
            Some("VizletHeight / -4")
        );
    }
}
