//! A Synapse's size and place in its preview (Refactor slice 49, D110): the four boxes over the picture, and the
//! outline in it, which is dragged to its place and by its corners to its size. What a drag makes of the numbers is
//! in `synapse_area.rs`.

use eframe::egui::{
    CursorIcon, Id, Painter, PointerButton, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind,
    Ui, Vec2, vec2,
};
use starvizion_model::{
    AREA_PROPERTIES, Area, FIELD_SYNAPSE_HEIGHT, FIELD_SYNAPSE_WIDTH, FIELD_SYNAPSE_X, Synapse,
    Units,
};

use super::engram_editor::Fitted;
use crate::synapse_area::{Held, PlacedArea};
use crate::{area_rows, kinesis_rows, number_box, theme};

/// How large the square on a corner is.
const CORNER: f32 = 8.0;
/// How far from a corner the pointer still takes it.
const REACH: f32 = 9.0;

/// What stands before the four boxes.
pub(crate) const WHOSE: &str = "This Synapse";
/// What the preview says of the mouse while the Synapse is as large as the Vizlet.
pub(crate) const FILLS: &str =
    "It fills the Vizlet: drag a corner to make it smaller, then drag it where you want it";
/// What it says of it otherwise.
const DRAG: &str = "Drag it where you want it, or a corner to change its size";
/// What it says while a formula has a say.
const HAS_FORMULA: &str =
    "A Signal or a formula on its node sets some of its size or place: that part does not drag";

/// The drag going on.
#[derive(Default)]
pub(super) struct Dragging(Option<Drag>);

struct Drag {
    held: Held,
    from: Pos2,
    /// The Synapse and where it was drawn as the drag started.
    synapse: Synapse,
    placed: PlacedArea,
    /// How much the preview was enlarged then.
    scale: f32,
}

/// The four boxes: `synapse`'s own width, height, X and Y, in the units they have on its node. One that a formula
/// sets shows what is `placed` now. Returns the size and place they were changed to.
pub(super) fn boxes(ui: &mut Ui, id: Id, synapse: &Synapse, placed: PlacedArea) -> Option<Area> {
    let mut area = synapse.area;
    ui.weak(WHOSE);
    for (field, name) in AREA_PROPERTIES.into_iter().zip(["W", "H", "X", "Y"]) {
        let Some(length) = area.length_mut(field) else {
            continue;
        };
        ui.label(name);
        let id = box_id(id, field);
        if synapse.slots.formula(field).is_some() {
            let now = shown_now(field, length.units, placed, synapse);
            let tip = "A Signal or a formula on its node sets this";
            number_box::show_following(ui, id, now, number_box::WIDTH, tip);
        } else {
            let numbers = area_rows::numbers(field, length.units);
            let (response, _) = number_box::show(ui, id, &mut length.value, &numbers, None);
            response.on_hover_text(help(field));
        }
        kinesis_rows::unit_sign(ui, length.units);
    }
    (area != synapse.area).then_some(area)
}

fn help(field: &str) -> &'static str {
    match field {
        FIELD_SYNAPSE_WIDTH => "How wide the Synapse is. 100 % is all of the Vizlet",
        FIELD_SYNAPSE_HEIGHT => "How high the Synapse is. 100 % is all of the Vizlet",
        FIELD_SYNAPSE_X => "Where the Synapse is, from the middle of the Vizlet to the right",
        _ => "Where the Synapse is, from the middle of the Vizlet down",
    }
}

/// What `field` is as the Synapse is drawn, as a box in `units` shows it.
fn shown_now(field: &str, units: Units, placed: PlacedArea, synapse: &Synapse) -> f64 {
    let read = placed.read(synapse.area.anchor);
    let pixels = match field {
        FIELD_SYNAPSE_WIDTH => read.width,
        FIELD_SYNAPSE_HEIGHT => read.height,
        FIELD_SYNAPSE_X => read.x,
        _ => read.y,
    };
    let shown = match units {
        Units::Fit => pixels / area_rows::fit_pixels(field, placed.vizlet) * 100.0,
        Units::Pixels => pixels,
    };
    (shown * 10.0).round() / 10.0
}

impl Dragging {
    /// Paints the corners of `synapse`, drawn at `placed`, with `painter` on a preview that is `fitted`, and does what
    /// the pointer does there, in `response`. Returns the size and place it was dragged to.
    pub(super) fn show(
        &mut self,
        ui: &Ui,
        (id, painter): (Id, &Painter),
        (response, fitted): (&Response, Fitted),
        (synapse, placed): (&Synapse, PlacedArea),
    ) -> Option<Area> {
        let on_screen = on_screen(placed, fitted);
        let colour = theme::palette(ui.ctx()).selected;
        for held in Held::CORNERS {
            let square = Rect::from_center_size(corner(on_screen, held), Vec2::splat(CORNER));
            let edge = Stroke::new(1.5, colour);
            painter.rect(square, 1.0, theme::POSTER.back, edge, StrokeKind::Middle);
            // WHY: where it is, for a test to drag it; nothing else reads it.
            ui.interact(square, corner_id(id, held), Sense::hover());
        }
        if response.drag_started_by(PointerButton::Primary) {
            let from = ui.input(|input| input.pointer.press_origin());
            self.0 = from.and_then(|from| {
                Some(Drag {
                    held: held_at(on_screen, from)?,
                    from,
                    synapse: synapse.clone(),
                    placed,
                    scale: fitted.scale,
                })
            });
        }
        let over = response.hover_pos().and_then(|at| held_at(on_screen, at));
        if let Some(held) = self.0.as_ref().map(|drag| drag.held).or(over) {
            let is_moving = self.0.is_some();
            ui.ctx().set_cursor_icon(cursor(held, is_moving, placed));
        }
        let drag = self.0.as_ref()?;
        let area = response.interact_pointer_pos().map(|at| {
            let by = ((at - drag.from) / drag.scale.max(f32::EPSILON)).round();
            (drag.placed).dragged(&drag.synapse, drag.held, [f64::from(by.x), f64::from(by.y)])
        });
        if response.drag_stopped() || !ui.input(|input| input.pointer.primary_down()) {
            self.0 = None;
        }
        // WHY: a pointer that stays where it is changes nothing.
        area.filter(|area| *area != synapse.area)
    }
}

/// What the preview says of the mouse.
pub(super) fn hint(synapse: &Synapse, placed: PlacedArea) -> &'static str {
    let is_driven = |field: &&str| synapse.slots.formula(field).is_some();
    if AREA_PROPERTIES.iter().any(is_driven) {
        HAS_FORMULA
    } else if placed.is_whole() {
        FILLS
    } else {
        DRAG
    }
}

/// A thin dashed line around `placed`, painted with `painter` on a preview whose whole Vizlet is `fitted`.
pub(super) fn outline(ui: &Ui, painter: &Painter, placed: PlacedArea, fitted: Fitted) {
    let area = on_screen(placed, fitted);
    let corners = [
        area.left_top(),
        area.right_top(),
        area.right_bottom(),
        area.left_bottom(),
        area.left_top(),
    ];
    let line = Stroke::new(1.0, theme::palette(ui.ctx()).note);
    painter.extend(Shape::dashed_line(&corners, line, 4.0, 3.0));
}

/// Where `placed` is on such a preview.
fn on_screen(placed: PlacedArea, fitted: Fitted) -> Rect {
    let at = |at: Pos2| fitted.on_screen.min + at.to_vec2() * fitted.scale;
    let area = placed.in_window();
    Rect::from_min_max(at(area.min), at(area.max))
}

/// Where the corner `held` of `area` is; its middle for all of it.
fn corner(area: Rect, held: Held) -> Pos2 {
    match held {
        Held::Whole => area.center(),
        Held::Corner { x, y } => {
            area.center() + area.size() / 2.0 * vec2(f32::from(x), f32::from(y))
        }
    }
}

/// What a pointer at `at` takes of the Synapse at `area`: the corner nearest to it, or all of it.
fn held_at(area: Rect, at: Pos2) -> Option<Held> {
    let far = |held: Held| corner(area, held).distance(at);
    let near = Held::CORNERS.into_iter().filter(|held| far(*held) <= REACH);
    let nearest = near.min_by(|a, b| far(*a).total_cmp(&far(*b)));
    nearest.or_else(|| area.contains(at).then_some(Held::Whole))
}

fn cursor(held: Held, is_moving: bool, placed: PlacedArea) -> CursorIcon {
    match held {
        Held::Corner { x, y } if x == y => CursorIcon::ResizeNwSe,
        Held::Corner { .. } => CursorIcon::ResizeNeSw,
        // WHY: one that fills the Vizlet has nowhere to go.
        Held::Whole if placed.is_whole() => CursorIcon::Default,
        Held::Whole if is_moving => CursorIcon::Grabbing,
        Held::Whole => CursorIcon::Grab,
    }
}

/// The id of the box of `field` in the editor `editor`.
pub fn box_id(editor: Id, field: &str) -> Id {
    editor.with(("area", field))
}

/// The id of the corner `held` in the editor `editor`.
pub fn corner_id(editor: Id, held: Held) -> Id {
    let place = match held {
        Held::Whole => (0, 0),
        Held::Corner { x, y } => (x, y),
    };
    editor.with(("corner", place))
}
