//! The Vizlet node's window controls. On the second row of its title bar (D123): the On/Off button,
//! which opens and closes the window (D116), and a row of switches
//! (Always on top, Click-through, Locked, Open when StarVizion starts,
//! Show outline), one round button each. Above the lines of what it shows: number boxes for the window's place on
//! screen. Below the slots:
//! a box each for its width and height. All but On/Off change
//! the same `WindowSettings` as the Vizlet Window tab, so a change in either shows in the other,
//! and a moved window shows its new place in the boxes. On/Off is no setting: the app keeps what is on.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use eframe::egui::{
    Color32, Id, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, vec2,
};
use starvizion_model::WindowSettings;

use starvizion_model::{WindowPosition, WindowSize};

pub use super::synapse_node::ROUND;
use super::synapse_node::{committed_text, paint_round_switch};
use super::title_bar;
use crate::{card, own_window, window_panel};

/// Space between two switches, and between a number box and the next label.
const GAP: f32 = 6.0;
/// A number box's width.
const NUMBER_WIDTH: f32 = 56.0;

/// One of the window's switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    OnTop,
    ClickThrough,
    Locked,
    OpenAtStart,
    Outline,
}

impl Switch {
    /// The switches, left to right.
    pub const ALL: [Switch; 5] = [
        Switch::OnTop,
        Switch::ClickThrough,
        Switch::Locked,
        Switch::OpenAtStart,
        Switch::Outline,
    ];

    fn name(self) -> &'static str {
        match self {
            Switch::OnTop => "Always on top",
            Switch::ClickThrough => "Click-through",
            Switch::Locked => "Locked",
            Switch::OpenAtStart => "Open when StarVizion starts",
            Switch::Outline => "Show outline",
        }
    }

    /// What it does for `window`, as the Vizlet Window tab says it.
    fn meaning(self, window: &WindowSettings) -> &'static str {
        match self {
            Switch::OnTop if own_window::game_covers(window) => {
                "The window stays above other windows, but a game that fills the screen, \
                 borderless too, covers it while Capture window is on (Vizlet Window tab)."
            }
            Switch::OnTop => "The window stays above the game.",
            Switch::ClickThrough => {
                "The mouse passes through the window to the game. Turn it off to drag or \
                 right-click the window."
            }
            Switch::Locked => "The window cannot be dragged.",
            Switch::OpenAtStart => {
                "The window opens by itself whenever StarVizion starts. Saved in the Vizlet's \
                 file, so it opens for anyone you share it with too."
            }
            Switch::Outline => window_panel::OUTLINE_HELP,
        }
    }

    fn setting(self, window: &mut WindowSettings) -> &mut bool {
        match self {
            Switch::OnTop => &mut window.always_on_top,
            Switch::ClickThrough => &mut window.click_through,
            Switch::Locked => &mut window.locked,
            Switch::OpenAtStart => &mut window.open_at_start,
            Switch::Outline => &mut window.outline,
        }
    }

    /// The id of its button on the Vizlet node whose switches are under `row`.
    pub fn id(self, row: Id) -> Id {
        row.with(self.name())
    }

    fn paint(self, painter: &Painter, rect: Rect, ink: Color32, on: bool) {
        match self {
            Switch::OnTop => paint_on_top(painter, rect, ink),
            Switch::ClickThrough => paint_pointer(painter, rect, ink),
            Switch::Locked => paint_padlock(painter, rect, ink, on),
            Switch::OpenAtStart => paint_play(painter, rect, ink),
            Switch::Outline => paint_square(painter, rect, ink),
        }
    }
}

/// One of the window's number boxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Number {
    Width,
    Height,
    X,
    Y,
}

impl Number {
    /// The size boxes, at the bottom of the node.
    pub const SIZE: [Number; 2] = [Number::Width, Number::Height];
    /// The place boxes, at the top.
    const PLACE: [Number; 2] = [Number::X, Number::Y];

    fn label(self) -> &'static str {
        match self {
            Number::Width => "W",
            Number::Height => "H",
            Number::X => "X",
            Number::Y => "Y",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Number::Width => "Width: the window's width in pixels",
            Number::Height => "Height: the window's height in pixels",
            Number::X => "X: the window's left edge, in pixels from the left of the main screen",
            Number::Y => "Y: the window's top edge, in pixels from the top of the main screen",
        }
    }

    /// The id of its box on the Vizlet node whose controls are under `row`.
    pub fn id(self, row: Id) -> Id {
        row.with(self.label())
    }

    fn get(self, window: &WindowSettings) -> f32 {
        match self {
            Number::Width => window.size.width(),
            Number::Height => window.size.height(),
            Number::X => window.position.x,
            Number::Y => window.position.y,
        }
    }

    /// Sets it to `value` in `window`. Returns whether it changed: a size must be greater than
    /// zero, and a number finite.
    fn set(self, window: &mut WindowSettings, value: f32) -> bool {
        if !value.is_finite() || value == self.get(window) {
            return false;
        }
        let size = window.size;
        match self {
            Number::Width | Number::Height => {
                let (width, height) = match self {
                    Number::Width => (value, size.height()),
                    _ => (size.width(), value),
                };
                let Ok(size) = WindowSize::new(width, height) else {
                    return false;
                };
                window.size = size;
            }
            Number::X => {
                window.position = WindowPosition {
                    x: value,
                    ..window.position
                }
            }
            Number::Y => {
                window.position = WindowPosition {
                    y: value,
                    ..window.position
                }
            }
        }
        true
    }
}

/// What was done with the buttons on the title bar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Done {
    /// A setting changed, already in the window settings given.
    pub changed: bool,
    /// The Vizlet is to be turned on or off.
    pub turn: Option<bool>,
}

/// The round buttons on the title bar for `window`, of a Vizlet that is on or not: On/Off and the switches. Their ids
/// are under `row`. Sets the gap between them on `ui`, so also for what is drawn after them on that row.
pub fn buttons(ui: &mut Ui, row: Id, window: &mut WindowSettings, is_on: bool) -> Done {
    let mut done = Done::default();
    ui.spacing_mut().item_spacing.x = GAP;
    let (rect, _) = ui.allocate_exact_size(vec2(ROUND, ROUND), Sense::hover());
    let on_off = power_button(ui, rect, on_off_id(row), is_on, on_off_hint(is_on));
    if title_bar::held(&on_off).clicked() {
        done.turn = Some(!is_on);
    }
    done.changed = switches(ui, row, window);
    done
}

/// The boxes for X and Y. Returns whether one changed `window`.
pub fn place_boxes(ui: &mut Ui, row: Id, window: &mut WindowSettings) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for number in Number::PLACE {
            changed |= number_box(ui, row, number, window);
        }
    });
    changed
}

/// The id of the On/Off button on the Vizlet node whose controls are under `row`.
pub fn on_off_id(row: Id) -> Id {
    row.with("On/Off")
}

/// The round button at `rect` that turns a Vizlet or a HoloFrame on or off: here, and on the cards in LIBRARY (D120).
pub fn power_button(ui: &Ui, rect: Rect, id: Id, is_on: bool, hint: &str) -> Response {
    round_switch(ui, rect, id, (is_on, hint), paint_power)
}

/// The round button at `rect` with the sign of "Open when StarVizion starts", for a HoloFrame.
pub fn start_button(ui: &Ui, rect: Rect, id: Id, is_on: bool, hint: &str) -> Response {
    round_switch(ui, rect, id, (is_on, hint), paint_play)
}

fn round_switch(
    ui: &Ui,
    rect: Rect,
    id: Id,
    (is_on, hint): (bool, &str),
    paint: impl FnOnce(&Painter, Rect, Color32),
) -> Response {
    let response = card::button_over(ui, rect, id, hint);
    paint_round_switch(ui, rect, &response, is_on, paint);
    response
}

/// What a click on a Vizlet's On/Off button will do.
pub fn on_off_hint(is_on: bool) -> &'static str {
    if is_on {
        "Turn off (closes the Vizlet's window)"
    } else {
        "Turn on (opens the Vizlet's window)"
    }
}

/// A number's label and box. A number typed in is kept on Enter or a click elsewhere; one that
/// is not a number, or a size not greater than zero, puts the box back. Returns whether it
/// changed `window`.
pub fn number_box(ui: &mut Ui, row: Id, number: Number, window: &mut WindowSettings) -> bool {
    ui.label(number.label()).on_hover_text(number.hint());
    let current = format!("{}", number.get(window));
    let typed = committed_text(ui, number.id(row), &current, NUMBER_WIDTH, false);
    let Some(value) = typed.and_then(|typed| typed.trim().parse::<f32>().ok()) else {
        return false;
    };
    number.set(window, value)
}

/// The switches, side by side. Returns whether one was flipped.
fn switches(ui: &mut Ui, row: Id, window: &mut WindowSettings) -> bool {
    let mut flipped = false;
    for switch in Switch::ALL {
        let on = *switch.setting(window);
        let meaning = switch.meaning(window);
        if button(ui, switch.id(row), switch, on, meaning).clicked() {
            let setting = switch.setting(window);
            *setting = !*setting;
            flipped = true;
        }
    }
    flipped
}

/// A switch's round button, green while it is on; its tooltip names it, says on or off, and
/// gives its `meaning`.
fn button(ui: &mut Ui, id: Id, switch: Switch, on: bool, meaning: &str) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(ROUND, ROUND), Sense::hover());
    // WHY: it takes drags too, or one that starts on it would move the node under it.
    let response = ui.interact(rect, id, Sense::click_and_drag());
    paint_round_switch(ui, rect, &response, on, |painter, icon, ink| {
        switch.paint(painter, icon, ink, on);
    });
    let state = if on { "on" } else { "off" };
    response.on_hover_text(format!("{}: {state}\n{}", switch.name(), meaning))
}

/// The power sign: a ring open at the top, with a line down into it.
fn paint_power(painter: &Painter, rect: Rect, ink: Color32) {
    let stroke = Stroke::new(1.8, ink);
    let radius = rect.height() * 0.42;
    let centre = rect.center() + vec2(0.0, rect.height() * 0.06);
    let gap = 0.7;
    let ring = (0..=24)
        .map(|step| {
            let angle = gap - FRAC_PI_2 + (TAU - 2.0 * gap) * step as f32 / 24.0;
            centre + vec2(angle.cos(), angle.sin()) * radius
        })
        .collect();
    painter.add(Shape::line(ring, stroke));
    painter.line_segment([Pos2::new(centre.x, rect.top()), centre], stroke);
}

/// A bar along the top with an arrow up to it: above everything else.
fn paint_on_top(painter: &Painter, rect: Rect, ink: Color32) {
    let stroke = Stroke::new(1.8, ink);
    let top = rect.top() + 1.0;
    painter.line_segment(
        [Pos2::new(rect.left(), top), Pos2::new(rect.right(), top)],
        stroke,
    );
    let x = rect.center().x;
    let head = top + 3.0;
    painter.line_segment(
        [Pos2::new(x, rect.bottom()), Pos2::new(x, head + 2.0)],
        stroke,
    );
    let wing = rect.width() * 0.3;
    painter.add(Shape::convex_polygon(
        vec![
            Pos2::new(x, head),
            Pos2::new(x + wing, head + wing),
            Pos2::new(x - wing, head + wing),
        ],
        ink,
        Stroke::NONE,
    ));
}

/// A mouse pointer: the mouse goes through the window.
fn paint_pointer(painter: &Painter, rect: Rect, ink: Color32) {
    // WHY: the classic arrow pointer, in a 12 × 12 box, tip at the top left.
    let outline = [
        (0.0, 0.0),
        (0.0, 10.0),
        (2.8, 7.6),
        (4.8, 12.0),
        (6.6, 11.2),
        (4.6, 6.9),
        (8.2, 6.9),
    ];
    let scale = rect.height() / 12.0;
    let left = rect.center().x - 4.1 * scale;
    let points = outline
        .iter()
        .map(|&(x, y)| Pos2::new(left + x * scale, rect.top() + y * scale))
        .collect();
    painter.add(Shape::closed_line(points, Stroke::new(1.5, ink)));
}

/// A padlock, its shackle closed while locked and lifted open while not.
fn paint_padlock(painter: &Painter, rect: Rect, ink: Color32, locked: bool) {
    let body = Rect::from_min_max(
        Pos2::new(rect.left() + 1.0, rect.center().y - 0.5),
        rect.right_bottom(),
    );
    painter.rect_filled(body, 1.5, ink);
    let radius = body.width() * 0.3;
    let lift = if locked { 0.0 } else { 3.0 };
    let centre = Pos2::new(body.center().x, body.top() - radius * 0.6 - lift);
    let arc: Vec<Pos2> = (0..=12)
        .map(|step| {
            let angle = PI + PI * step as f32 / 12.0;
            centre + vec2(angle.cos(), angle.sin()) * radius
        })
        .collect();
    let stroke = Stroke::new(1.8, ink);
    let (start, end) = (arc[0], arc[arc.len() - 1]);
    painter.add(Shape::line(arc, stroke));
    painter.line_segment([start, Pos2::new(start.x, body.top())], stroke);
    if locked {
        painter.line_segment([end, Pos2::new(end.x, body.top())], stroke);
    }
}

/// A play triangle: it opens by itself.
fn paint_play(painter: &Painter, rect: Rect, ink: Color32) {
    let half = rect.height() / 2.0;
    let left = rect.center().x - half * 0.7;
    painter.add(Shape::convex_polygon(
        vec![
            Pos2::new(left, rect.top()),
            Pos2::new(left + half * 1.6, rect.center().y),
            Pos2::new(left, rect.bottom()),
        ],
        ink,
        Stroke::NONE,
    ));
}

/// A square, on the round button: the line around the window's edge.
fn paint_square(painter: &Painter, rect: Rect, ink: Color32) {
    let square = Rect::from_center_size(rect.center(), rect.size() * 0.8);
    painter.rect_stroke(square, 0.0, Stroke::new(1.8, ink), StrokeKind::Middle);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_on_off_buttons_tooltip_says_what_a_click_will_do() {
        assert_eq!(on_off_hint(false), "Turn on (opens the Vizlet's window)");
        assert_eq!(on_off_hint(true), "Turn off (closes the Vizlet's window)");
    }

    /// The colours of the faces of the round buttons that `draw` draws.
    fn faces(mut draw: impl FnMut(&mut Ui)) -> Vec<Color32> {
        let context = crate::theme::main_window_context();
        let mut output = context.run_ui(eframe::egui::RawInput::default(), |ui| draw(ui));
        output.textures_delta.clear();
        let shapes = output.shapes.into_iter();
        let faces = shapes.filter_map(|clipped| match clipped.shape {
            Shape::Circle(circle) if circle.stroke != Stroke::NONE => Some(circle.fill),
            _ => None,
        });
        faces.collect()
    }

    #[test]
    fn every_round_button_has_the_green_of_the_on_label_while_it_is_on_and_is_white_while_off() {
        let green = card::state_words(true, false).1;
        for is_on in [false, true] {
            let mut window = WindowSettings {
                always_on_top: is_on,
                click_through: is_on,
                locked: is_on,
                open_at_start: is_on,
                outline: is_on,
                ..crate::graph_editor::new_vizlet(
                    &starvizion_model::Library::default(),
                    WindowPosition::default(),
                )
                .window
            };
            let on_the_node = faces(|ui| {
                buttons(ui, Id::unique("row"), &mut window, is_on);
            });
            let of_a_holoframe = faces(|ui| {
                let rect = Rect::from_min_size(Pos2::new(40.0, 40.0), vec2(ROUND, ROUND));
                power_button(ui, rect, Id::unique("power"), is_on, "");
                start_button(ui, rect, Id::unique("start"), is_on, "");
            });
            assert_eq!((on_the_node.len(), of_a_holoframe.len()), (6, 2));
            for face in on_the_node.into_iter().chain(of_a_holoframe) {
                assert_eq!(face == green, is_on, "{face:?}");
                let is_white = [face.r(), face.g(), face.b()].iter().all(|&c| c >= 0xF0);
                assert_eq!(is_white, !is_on, "{face:?}");
            }
        }
    }
}
