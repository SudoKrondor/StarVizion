//! The points of a Line or a Path in the preview of its Engram's tab (Refactor 23c; plan 1.5a, D76):
//! a handle on each, dragged to move it. On a Path a plain click adds a point at the end, Ctrl+click
//! on a stretch puts one between its two ends, and a right-click takes one away. A coordinate that is
//! a formula stays where it is.

use eframe::egui::{
    self, Align2, Id, PointerButton, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
    vec2,
};
use starvizion_model::{Engram, Point, Renumbered, SettingValue, Shape};

use crate::theme;

/// How far from a point, on screen, a press still takes it.
const HANDLE_REACH: f32 = 7.0;
/// How far from a stretch, on screen, a Ctrl+click still puts a point on it, as in the mockup.
const EDGE_REACH: f32 = 10.0;
const HANDLE_RADIUS: f32 = 5.0;
/// The fewest points a right-click leaves on a Path, as in the mockup.
const FEWEST: usize = 2;

/// The handles of an Engram's points where the preview draws them.
pub struct Handles {
    /// Where the Engram's own 0, 0 is on screen.
    centre: Pos2,
    /// How many points on screen one of its pixels is.
    scale: f32,
    points: Vec<Handle>,
    /// A Path, whose points are added and taken away; a Line has its two.
    path: bool,
    /// A closed Path, whose last point joins its first.
    closed: bool,
}

/// One point's handle.
struct Handle {
    at: Pos2,
    /// `1`, `2` on a Path, `S` and `E` on a Line, as in the mockup.
    label: String,
    /// Which of X and Y are numbers, which a drag moves.
    moves: [bool; 2],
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
        Handles {
            centre,
            scale,
            points: points.collect(),
            path: matches!(engram.shape(), Shape::Path(_)),
            closed: engram.setting("Closed") == Some(SettingValue::OnOff(true)),
        }
    }

    /// A circle on each point whose X and Y are numbers, a square on one with a formula, with its
    /// label and ƒ (ours, as in the mockup). Each is known by [`handle_id`] of `preview`.
    pub fn paint(&self, ui: &Ui, preview: Id) {
        let palette = theme::palette(ui.ctx());
        let painter = ui.painter();
        let back = ui.visuals().extreme_bg_color;
        let font = egui::TextStyle::Small.resolve(ui.style());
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

    /// Where a point put on the stretch at `at` goes in the Path's list: between the two ends of the
    /// nearest stretch, or last on the one that closes it.
    fn edge_at(&self, at: Pos2) -> Option<usize> {
        let ends: Vec<Pos2> = self.points.iter().map(|handle| handle.at).collect();
        let mut stretches: Vec<(usize, [Pos2; 2])> = (1..ends.len())
            .map(|end| (end, [ends[end - 1], ends[end]]))
            .collect();
        if self.closed && ends.len() > FEWEST {
            stretches.push((ends.len(), [ends[ends.len() - 1], ends[0]]));
        }
        let near = stretches
            .into_iter()
            .map(|(place, [a, b])| (place, distance_to(at, a, b)));
        let near = near.filter(|(_, distance)| *distance <= EDGE_REACH);
        near.min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(place, _)| place)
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

/// What the pointer does to `engram`'s points this frame, in `response`, the preview's: the point in
/// `dragging` follows it, a drag on a point that can move starts one, and on a Path a click adds or
/// puts in a point and a right-click takes one away. Returns what that did to a Path's points' names.
pub fn place(
    ui: &Ui,
    response: &Response,
    handles: &Handles,
    dragging: &mut Option<usize>,
    engram: &mut Engram,
) -> Renumbered {
    if response.drag_started_by(PointerButton::Primary) {
        let origin = ui.input(|input| input.pointer.press_origin());
        let point = origin.and_then(|at| handles.handle_at(at));
        *dragging = point.filter(|&point| handles.points[point].moves.contains(&true));
    }
    if let Some(point) = *dragging {
        if let Some(at) = response.interact_pointer_pos() {
            move_point(
                engram,
                point,
                handles.on_engram(at),
                handles.points[point].moves,
            );
        }
        if response.drag_stopped() || !ui.input(|input| input.pointer.primary_down()) {
            *dragging = None;
        }
        return Renumbered::default();
    }
    let Some(at) = response.interact_pointer_pos().filter(|_| handles.path) else {
        return Renumbered::default();
    };
    if response.secondary_clicked()
        && let Some(point) = handles.handle_at(at)
        && engram.points().len() > FEWEST
    {
        return remove_point(engram, point);
    }
    if !response.clicked() || handles.handle_at(at).is_some() {
        return Renumbered::default();
    }
    let (x, y) = handles.on_engram(at);
    let place = match ui.input(|input| input.modifiers.ctrl) {
        true => handles.edge_at(at),
        false => Some(engram.points().len()),
    };
    match place {
        Some(place) => insert_point(engram, place, Point::new(x, y)),
        None => Renumbered::default(),
    }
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

/// How far `at` is from the stretch from `a` to `b`.
fn distance_to(at: Pos2, a: Pos2, b: Pos2) -> f32 {
    let along = b - a;
    let length = along.length_sq();
    if length == 0.0 {
        return at.distance(a);
    }
    let part = ((at - a).dot(along) / length).clamp(0.0, 1.0);
    at.distance(a + along * part)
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

    #[test]
    fn a_stretch_is_found_near_it_and_the_closing_one_only_when_closed() {
        let mut path = path();
        let open = handles(&path);
        assert_eq!(open.points[0].at, Pos2::new(40.0, 120.0), "P1 is (-30, 10)");
        assert_eq!(
            open.edge_at(Pos2::new(70.0, 105.0)),
            Some(1),
            "between P1 and P2"
        );
        assert_eq!(
            open.edge_at(Pos2::new(130.0, 105.0)),
            Some(2),
            "between P2 and P3"
        );
        assert_eq!(open.edge_at(Pos2::new(100.0, 120.0)), None, "open");
        assert_eq!(open.handle_at(Pos2::new(104.0, 82.0)), Some(1));
        assert_eq!(open.handle_at(Pos2::new(110.0, 82.0)), None);

        let closed = path
            .settings_mut()
            .iter_mut()
            .find(|s| s.name() == "Closed")
            .unwrap();
        closed.set(SettingValue::OnOff(true)).unwrap();
        assert_eq!(
            handles(&path).edge_at(Pos2::new(100.0, 121.0)),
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
