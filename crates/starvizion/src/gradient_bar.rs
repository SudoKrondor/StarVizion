//! The bar a gradient's stops are set on (plan 1.4, Glia; `docs/ui-layout.md`, A Glia's Node), as in
//! the mockup: a click on it adds a stop, a stop is dragged to move it and dragged down off the bar
//! to take it away, and clicked to pick its colour. The start and the end stay where they are. On a
//! Synapse (D88) stops are only moved and coloured, and those a formula drives not even that.

use eframe::egui::{
    self, Color32, CursorIcon, Id, Mesh, Painter, Rect, Response, Sense, Stroke, StrokeKind, Ui,
    pos2, vec2,
};
use starvizion_model::{Gradient, GradientProperty, GradientStop, Rgba, StopAt};

use crate::colour_picker::{self, Alpha};

/// How high the bar is, and how wide at most.
const BAR: f32 = 12.0;
const WIDEST: f32 = 280.0;
/// A stop under it: a little arrow and its colour.
const ARROW: f32 = 6.0;
const SWATCH: egui::Vec2 = vec2(11.0, 9.0);
/// How far under the bar a stop is let go to take it away.
const OFF_THE_BAR: f32 = 40.0;
/// How solid it is while it would go.
const GOING: f32 = 0.3;

/// What can be done to the stops on a bar.
#[derive(Clone, Copy)]
pub enum Editing<'a> {
    /// All of it, on the Glia.
    Glia,
    /// On a Synapse: no stop is added or removed, and only the parts this says yes to are changed.
    Synapse(&'a dyn Fn(GradientProperty) -> bool),
}

impl Editing<'_> {
    fn is_on_glia(self) -> bool {
        matches!(self, Editing::Glia)
    }

    fn changes(self, part: GradientProperty) -> bool {
        match self {
            Editing::Glia => true,
            Editing::Synapse(changes) => changes(part),
        }
    }

    fn moves(self, at: StopAt) -> bool {
        match at {
            StopAt::Middle(number) => self.changes(GradientProperty::Place(number)),
            StopAt::Start | StopAt::End => false,
        }
    }

    fn colours(self, at: StopAt) -> bool {
        self.changes(GradientProperty::Colour(at))
    }
}

/// The bar of `gradient`, its parts under `id`, changed as far as `editing` lets it.
pub fn show(ui: &mut Ui, id: Id, gradient: &mut Gradient, editing: Editing) {
    let width = ui.available_width().min(WIDEST);
    let size = vec2(width, BAR + ARROW + SWATCH.y + 2.0);
    let (_, all) = ui.allocate_space(size);
    let bar = Rect::from_min_size(all.min, vec2(width, BAR)).shrink2(vec2(SWATCH.x / 2.0, 0.0));
    if editing.is_on_glia() {
        let on_bar = ui
            .interact(bar, id, Sense::click())
            .on_hover_cursor(CursorIcon::Copy)
            .on_hover_text("Click to add a stop");
        if on_bar.clicked()
            && let Some(pointer) = on_bar.interact_pointer_pos()
        {
            gradient.add_stop(place_of(bar, pointer.x));
        }
    } else {
        ui.interact(bar, id, Sense::hover())
            .on_hover_text("Stops are added and removed on the Glia");
    }
    let mut removed = None;
    let stops: Vec<(StopAt, GradientStop)> = gradient.stops().collect();
    let mut handles = Vec::with_capacity(stops.len());
    for (at, stop) in stops {
        let handle = Rect::from_center_size(
            pos2(
                x_of(bar, stop.position),
                bar.bottom() + (ARROW + SWATCH.y) / 2.0 + 1.0,
            ),
            vec2(SWATCH.x, ARROW + SWATCH.y),
        );
        let (response, is_off) =
            stop_handle(ui, stop_id(id, at), (bar, handle), (at, stop), editing);
        if response.dragged()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            gradient.move_stop(at, place_of(bar, pointer.x));
        }
        if is_off && response.drag_stopped() {
            removed = Some(at);
        }
        if editing.colours(at)
            && let Some(colour) = gradient.colour_mut(at)
        {
            colour_picker::pick(ui, &response, colour, Alpha::Picked);
        }
        handles.push((at, is_off));
    }
    paint_bar(ui, bar, &gradient.in_order());
    for ((_, stop), (_, is_off)) in gradient.stops().zip(&handles) {
        paint_stop(ui, bar, stop, *is_off);
    }
    if let Some(at) = removed {
        gradient.remove_stop(at);
    }
}

/// The part of the stop `at` that is clicked and dragged, and whether it is so far off the bar that
/// letting go takes it away.
fn stop_handle(
    ui: &Ui,
    id: Id,
    (bar, handle): (Rect, Rect),
    (at, stop): (StopAt, GradientStop),
    editing: Editing,
) -> (Response, bool) {
    let (sense, cursor) = match (editing.moves(at), editing.colours(at)) {
        (true, _) => (Sense::click_and_drag(), CursorIcon::ResizeHorizontal),
        (false, true) => (Sense::click(), CursorIcon::PointingHand),
        (false, false) => (Sense::hover(), CursorIcon::Default),
    };
    let tip = tip(at, stop, editing);
    let response = ui.interact(handle, id, sense).on_hover_cursor(cursor);
    let is_dragged = response.dragged() || response.drag_stopped();
    let pointer = response.interact_pointer_pos();
    let is_off = editing.is_on_glia()
        && is_dragged
        && pointer.is_some_and(|pointer| pointer.y > bar.bottom() + OFF_THE_BAR);
    (response.on_hover_text(tip), is_off)
}

/// What a stop says on hover: which one it is, as formulas number it, and what can be done to it.
fn tip(at: StopAt, stop: GradientStop, editing: Editing) -> String {
    let name = match at {
        StopAt::Start => "Start".to_owned(),
        StopAt::End => "End".to_owned(),
        StopAt::Middle(number) => format!("Stop {number}, at {:.0}%", stop.position * 100.0),
    };
    let mut can = Vec::new();
    if editing.colours(at) {
        can.push("click to pick its colour");
    }
    if editing.moves(at) {
        can.push("drag to move it");
        if editing.is_on_glia() {
            can.push("drag it down to remove it");
        }
    }
    if can.is_empty() {
        return format!("{name}: set by its rows");
    }
    format!("{name}: {}", can.join(", "))
}

fn stop_id(id: Id, at: StopAt) -> Id {
    id.with(("stop", at))
}

fn x_of(bar: Rect, position: f64) -> f32 {
    // WHY: the cast cannot lose anything that shows: 0 to 1, on a bar of a few hundred points.
    egui::lerp(bar.x_range(), position as f32)
}

/// Where `x` is on `bar`, to the hundredth of a percent as a number box holds it.
fn place_of(bar: Rect, x: f32) -> f64 {
    let place = f64::from((x - bar.left()) / bar.width());
    (place * 10_000.0).round() / 10_000.0
}

fn paint_bar(ui: &Ui, bar: Rect, stops: &[GradientStop]) {
    let painter = ui.painter();
    if stops.iter().any(|stop| stop.color.a < u8::MAX) {
        // WHY: over nothing, it draws the checkered ground a see-through colour is shown on.
        egui::widgets::color_picker::show_color_at(painter, Color32::TRANSPARENT, bar);
    }
    let mut mesh = Mesh::default();
    for stop in stops {
        let x = x_of(bar, stop.position);
        mesh.colored_vertex(pos2(x, bar.top()), color32(stop.color));
        mesh.colored_vertex(pos2(x, bar.bottom()), color32(stop.color));
    }
    for left in (0..mesh.vertices.len() as u32 - 2).step_by(2) {
        mesh.add_triangle(left, left + 1, left + 3);
        mesh.add_triangle(left, left + 3, left + 2);
    }
    painter.add(mesh);
    let edge = ui.visuals().widgets.inactive.fg_stroke.color;
    painter.rect_stroke(bar, 2.0, Stroke::new(1.0, edge), StrokeKind::Outside);
}

fn paint_stop(ui: &Ui, bar: Rect, stop: GradientStop, is_off: bool) {
    let mut painter: Painter = ui.painter().clone();
    if is_off {
        painter.multiply_opacity(GOING);
    }
    let ink = ui.visuals().text_color();
    let top = pos2(x_of(bar, stop.position), bar.bottom() + 1.0);
    let half = ARROW - 1.0;
    let arrow = vec![top, top + vec2(half, ARROW), top + vec2(-half, ARROW)];
    painter.add(egui::Shape::convex_polygon(arrow, ink, Stroke::NONE));
    let swatch = Rect::from_center_size(top + vec2(0.0, ARROW + SWATCH.y / 2.0), SWATCH);
    egui::widgets::color_picker::show_color_at(&painter, color32(stop.color), swatch);
    painter.rect_stroke(swatch, 0.0, Stroke::new(1.0, ink), StrokeKind::Inside);
}

fn color32(color: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r, color.g, color.b, color.a)
}

/// The id of the stop `at` of the bar under `id`.
#[cfg(test)]
pub mod ids {
    use super::*;

    pub fn stop(id: Id, at: StopAt) -> Id {
        stop_id(id, at)
    }
}
