//! The five picture buttons of a Text's Direction (D107), and what its other rows say of the way its lines run.

use std::f32::consts::{FRAC_PI_2, PI};

use eframe::egui::{
    Align2, Color32, FontId, Id, Rect, Sense, StrokeKind, Ui, Vec2, epaint::TextShape, vec2,
};
use starvizion_model::TextDirection;

/// The directions in the order of their buttons, with what each says on hover.
const DIRECTIONS: [(TextDirection, &str); 5] = [
    (TextDirection::Horizontal, "Horizontal"),
    (TextDirection::UpsideDown, "Upside down"),
    (TextDirection::Up, "Vertical, reading up"),
    (TextDirection::Down, "Vertical, reading down"),
    (TextDirection::Upright, "Vertical, with upright letters"),
];
/// A button, and the space between two.
const BUTTON: Vec2 = vec2(22.0, 20.0);
const GAP: f32 = 2.0;
/// How large the letters on a button are, and those that stand under each other.
const LETTERS: f32 = 11.0;
const STACKED: f32 = 8.5;

/// The id of the button of `direction` in the row `id`.
pub fn button_id(id: Id, direction: TextDirection) -> Id {
    id.with(("direction", direction.option_name()))
}

/// The buttons, side by side within `room`; a click picks the direction.
pub fn show(ui: &mut Ui, id: Id, room: f32, direction: &mut TextDirection) {
    let count = DIRECTIONS.len() as f32;
    let width = ((room - GAP * (count - 1.0)) / count).min(BUTTON.x);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for (choice, help) in DIRECTIONS {
            let (rect, _) = ui.allocate_exact_size(vec2(width, BUTTON.y), Sense::hover());
            let response = ui.interact(rect, button_id(id, choice), Sense::click());
            let is_picked = *direction == choice;
            let visuals = ui.style().interact_selectable(&response, is_picked);
            if is_picked || response.hovered() {
                let corners = visuals.corner_radius;
                let painter = ui.painter();
                painter.rect_filled(rect, corners, visuals.weak_bg_fill);
                painter.rect_stroke(rect, corners, visuals.bg_stroke, StrokeKind::Inside);
            }
            paint(ui, rect, choice, visuals.text_color());
            if response.on_hover_text(help).clicked() {
                *direction = choice;
            }
        }
    });
}

/// Two letters written in `direction`, in the middle of `rect`.
fn paint(ui: &Ui, rect: Rect, direction: TextDirection, color: Color32) {
    let painter = ui.painter();
    let angle = match direction {
        TextDirection::Horizontal => 0.0,
        TextDirection::UpsideDown => PI,
        TextDirection::Up => -FRAC_PI_2,
        TextDirection::Down => FRAC_PI_2,
        TextDirection::Upright => {
            for (letter, down) in [("A", -0.45), ("b", 0.45)] {
                let at = rect.center() + vec2(0.0, down * STACKED);
                let font = FontId::proportional(STACKED);
                painter.text(at, Align2::CENTER_CENTER, letter, font, color);
            }
            return;
        }
    };
    let words = painter.layout_no_wrap("Ab".to_owned(), FontId::proportional(LETTERS), color);
    let words = TextShape::new(rect.center() - words.size() / 2.0, words, color);
    painter.add(words.with_angle_and_anchor(angle, Align2::CENTER_CENTER));
}

/// The way older lines go in a Text of `direction` that grows Up, as an arrow and in words.
pub fn older_lines(direction: TextDirection) -> (&'static str, &'static str) {
    match direction {
        TextDirection::Horizontal => ("⬆", "above"),
        TextDirection::UpsideDown => ("⬇", "below"),
        TextDirection::Up => ("⬅", "to the left of"),
        TextDirection::Down | TextDirection::Upright => ("➡", "to the right of"),
    }
}

/// The arrows of a Text of `direction` that grows both ways, and Down.
pub fn other_arrows(direction: TextDirection) -> [&'static str; 2] {
    match direction {
        TextDirection::Horizontal => ["↕", "⬇"],
        TextDirection::UpsideDown => ["↕", "⬆"],
        TextDirection::Up => ["↔", "➡"],
        TextDirection::Down | TextDirection::Upright => ["↔", "⬅"],
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Context, FontId, RawInput};

    use super::*;

    #[test]
    fn every_arrow_is_in_the_bundled_font() {
        let context = Context::default();
        let mut output = context.run_ui(RawInput::default(), |_| {});
        output.textures_delta.clear();
        for (direction, _) in DIRECTIONS {
            let [both, down] = other_arrows(direction);
            for arrow in [older_lines(direction).0, both, down] {
                let font = FontId::proportional(14.0);
                let has = context.fonts_mut(|fonts| fonts.has_glyphs(&font, arrow));
                assert!(has, "{arrow}");
            }
        }
    }
}
