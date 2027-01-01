//! The number box on the nodes and in the Selected Node panel (Refactor 4): drag it left or right,
//! click or hold its arrows, or click it and type. Shift makes the steps bigger, Alt finer. How
//! far each goes is as in the mockups (`docs/mockups/device-nodes/StarVizion_Common.js`).
//!
//! An Engram's own numbers also take a formula, typed in the same box (D67).

use std::ops::RangeInclusive;

use eframe::egui::{
    self, Color32, CursorIcon, Event, Id, Key, Modifiers, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, Ui, WidgetInfo, pos2,
    text::{CCursor, CCursorRange},
    vec2,
};

use crate::theme;

/// How wide a number box is.
pub const WIDTH: f32 = 72.0;
/// How wide it is while a formula is typed in it, where it has all the room it wants.
pub const FORMULA_WIDTH: f32 = 160.0;
/// How solid the box of a number that follows another is, as in the mockup.
const FOLLOWING: f32 = 0.75;
/// How wide its arrows are, at its right end.
const ARROWS: f32 = 14.0;
/// The space before what it says.
const BEFORE_WORDS: f32 = 4.0;
/// How far the pointer moves, in points on screen, before a press is a drag and not a click.
const DRAG_STARTS: f32 = 4.0;
/// How far the pointer moves for one step.
const POINTS_A_STEP: f64 = 2.0;
/// How long an arrow is held before it repeats, and how often it then does, in seconds.
const REPEAT_AFTER: f64 = 0.4;
const REPEAT_EVERY: f64 = 0.07;

/// The numbers a box takes.
#[derive(Debug, Clone, PartialEq)]
pub struct Numbers {
    pub range: RangeInclusive<f64>,
    /// How far one step goes.
    pub step: f64,
    /// Only whole numbers.
    pub whole: bool,
    /// Shown and typed as a percentage: 0.5 is 50.
    pub percent: bool,
}

impl Numbers {
    /// Any number in `range`, in steps of 1.
    pub fn within(range: RangeInclusive<f64>) -> Numbers {
        Numbers {
            range,
            step: 1.0,
            whole: false,
            percent: false,
        }
    }

    /// From 0 to 1, in steps of 0.05.
    pub fn fraction() -> Numbers {
        Numbers {
            step: 0.05,
            ..Numbers::within(0.0..=1.0)
        }
    }

    /// Any number in `range`, shown as a percentage, in steps of 1%.
    pub fn percent(range: RangeInclusive<f64>) -> Numbers {
        Numbers {
            step: 0.01,
            percent: true,
            ..Numbers::within(range)
        }
    }

    /// `value` as the box shows it.
    fn shown(&self, value: f64) -> String {
        if self.percent {
            // WHY: hundredths of a percent are finer than a pixel.
            text_of((value * 10_000.0).round() / 100.0)
        } else {
            text_of(value)
        }
    }

    /// The number typed, if it is one.
    fn typed(&self, text: &str) -> Option<f64> {
        if !self.percent {
            return number_in(text);
        }
        let text = text.trim();
        Some(number_in(text.strip_suffix('%').unwrap_or(text))? / 100.0)
    }

    /// `value` as the box can hold it: in the range, and with four decimals at most.
    pub(crate) fn fitted(&self, value: f64) -> f64 {
        let value = if self.whole {
            value.round()
        } else {
            (value * 10_000.0).round() / 10_000.0
        };
        value.clamp(*self.range.start(), *self.range.end())
    }

    /// How far a step goes with `modifiers` held.
    fn step_with(&self, modifiers: Modifiers) -> f64 {
        if modifiers.shift {
            self.step * 10.0
        } else if modifiers.alt && !self.whole {
            self.step * 0.1
        } else {
            self.step
        }
    }
}

/// What a box is in the middle of, kept between frames under its id.
#[derive(Debug, Clone)]
enum Doing {
    /// Pressed beside the arrows: `moved` so far, a drag once that is far enough. `value` is
    /// where the drag is, before it is rounded to a step.
    Pressed {
        value: f64,
        moved: f32,
        dragging: bool,
    },
    /// An arrow is held, up or down, and steps again at `next`.
    Holding { up: bool, next: f64 },
    /// A number is being typed. `focused` once the field has the keyboard.
    Typing { text: String, focused: bool },
}

/// The formula a box's number comes from.
#[derive(Debug, Clone, Copy)]
pub struct Formula<'a> {
    pub text: &'a str,
    /// What is wrong with it, if it gives no number.
    pub error: Option<&'a str>,
}

/// What was entered in a box that takes formulas.
#[derive(Debug, Clone, PartialEq)]
pub enum Entered {
    /// A plain number, in place of any formula.
    Number(f64),
    Formula(String),
}

/// What a box shows and takes.
struct Holds<'a> {
    value: f64,
    numbers: &'a Numbers,
    words: Option<&'a str>,
    formula: Option<Formula<'a>>,
    takes_formulas: bool,
    width: f32,
    /// How wide it is while a formula is typed in it.
    typed_width: f32,
}

/// A number box holding `value`, its state kept under `id`. Shows `words` instead of the number,
/// if given, until it is typed in. Returns whether `value` changed.
pub fn show(
    ui: &mut Ui,
    id: Id,
    value: &mut f64,
    numbers: &Numbers,
    words: Option<&str>,
) -> (Response, bool) {
    let holds = Holds {
        value: *value,
        numbers,
        words,
        formula: None,
        takes_formulas: false,
        width: WIDTH,
        typed_width: WIDTH,
    };
    let (response, entered) = run(ui, id, &holds);
    let new = match entered {
        Some(Entered::Number(new)) if new != *value => Some(new),
        _ => None,
    };
    if let Some(new) = new {
        *value = new;
    }
    (response, new.is_some())
}

/// A box like [`show`] that also takes a formula. With one it shows ƒ and `value`, the number it
/// gives; a click edits the formula, and it does not drag or step. It is `width` wide, and
/// `typed_width` while a formula is typed in it. Returns what was entered.
pub fn show_with_formula(
    ui: &mut Ui,
    id: Id,
    value: f64,
    numbers: &Numbers,
    words: Option<&str>,
    (formula, (width, typed_width)): (Option<Formula>, (f32, f32)),
) -> (Response, Option<Entered>) {
    let holds = Holds {
        value,
        numbers,
        words,
        formula,
        takes_formulas: true,
        width,
        typed_width: typed_width.max(width),
    };
    let (response, entered) = run(ui, id, &holds);
    let changed = |entered: &Entered| match entered {
        Entered::Number(new) => formula.is_some() || *new != value,
        Entered::Formula(text) => formula.is_none_or(|formula| formula.text != text),
    };
    (response, entered.filter(changed))
}

/// The box of a number that is only shown: what follows another number's formula gives, `width` wide,
/// saying `tip` when hovered.
pub fn show_following(ui: &mut Ui, id: Id, value: f64, width: f32, tip: &str) {
    // WHY: what was being typed or dragged here when it began to follow would be entered later.
    ui.data_mut(|data| data.remove::<Doing>(id));
    let size = vec2(width, ui.spacing().interact_size.y);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let response = ui.interact(rect, id, Sense::hover());
    ui.scope(|ui| {
        ui.multiply_opacity(FOLLOWING);
        paint_formula(ui, rect, &response, value, false);
    });
    response.on_hover_text(tip);
}

/// One frame of the box, keeping what it is in the middle of.
fn run(ui: &mut Ui, id: Id, holds: &Holds) -> (Response, Option<Entered>) {
    let doing = ui.data_mut(|data| data.get_temp::<Doing>(id));
    let (response, doing, entered) = match doing {
        Some(Doing::Typing { text, focused }) => typing(ui, id, holds, text, focused),
        doing => match holds.formula {
            Some(formula) => with_formula(ui, id, holds, formula),
            None => {
                let (response, doing, new) = handled(ui, id, holds, doing);
                (response, doing, new.map(Entered::Number))
            }
        },
    };
    ui.data_mut(|data| match doing {
        Some(doing) => {
            data.insert_temp(id, doing);
        }
        None => data.remove::<Doing>(id),
    });
    (response, entered)
}

impl Holds<'_> {
    /// What the box is opened with for typing.
    fn text(&self) -> String {
        match self.formula {
            Some(formula) => formula.text.to_owned(),
            None => self.numbers.shown(self.value),
        }
    }

    /// What `typed` enters; nothing if the box cannot take it.
    fn entered(&self, typed: &str) -> Option<Entered> {
        if let Some(number) = self.numbers.typed(typed) {
            return Some(Entered::Number(self.numbers.fitted(number)));
        }
        let typed = typed.trim();
        (self.takes_formulas && !typed.is_empty()).then(|| Entered::Formula(typed.to_owned()))
    }
}

/// The box while its number comes from `formula` and nothing is typed in it: a click opens it.
fn with_formula(
    ui: &mut Ui,
    id: Id,
    holds: &Holds,
    formula: Formula,
) -> (Response, Option<Doing>, Option<Entered>) {
    let size = vec2(holds.width, ui.spacing().interact_size.y);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let response = ui.interact(rect, id, Sense::click());
    paint_formula(ui, rect, &response, holds.value, formula.error.is_some());
    let doing = (response.clicked() || response.gained_focus()).then(|| {
        ui.ctx().request_repaint();
        Doing::Typing {
            text: holds.text(),
            focused: false,
        }
    });
    let tip = match formula.error {
        Some(error) => format!("ƒ {}\n{error}", formula.text),
        None => format!(
            "ƒ {}\nClick to change it; type a number to replace it.",
            formula.text
        ),
    };
    let response = response
        .on_hover_cursor(CursorIcon::Text)
        .on_hover_text(tip);
    (response, doing, None)
}

/// The box while nothing is typed in it and it holds a plain number.
fn handled(
    ui: &mut Ui,
    id: Id,
    holds: &Holds,
    doing: Option<Doing>,
) -> (Response, Option<Doing>, Option<f64>) {
    let &Holds {
        value,
        numbers,
        words,
        ..
    } = holds;
    let size = vec2(holds.width, ui.spacing().interact_size.y);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let on_arrow = |at: egui::Pos2| (at.x > rect.right() - ARROWS).then(|| at.y < rect.center().y);
    paint(ui, rect, &response, &numbers.shown(value), words);

    let (now, modifiers, moved, down) = ui.input(|input| {
        let pointer = &input.pointer;
        (
            input.time,
            input.modifiers,
            pointer.delta().x,
            pointer.primary_down(),
        )
    });
    let step = |up: bool| {
        let by = numbers.step_with(modifiers);
        numbers.fitted(if up { value + by } else { value - by })
    };
    let start_typing = || Doing::Typing {
        text: numbers.shown(value),
        focused: false,
    };
    let held = down && response.is_pointer_button_down_on();
    let arrow = response.interact_pointer_pos().and_then(on_arrow);
    let (doing, new) = match doing {
        None if held => match arrow {
            Some(up) => {
                let next = now + REPEAT_AFTER;
                (Some(Doing::Holding { up, next }), Some(step(up)))
            }
            None => {
                let pressed = Doing::Pressed {
                    value,
                    moved: 0.0,
                    dragging: false,
                };
                (Some(pressed), None)
            }
        },
        // WHY: pressed and let go within one frame, as a tap on a touchpad can be.
        None if response.clicked() => match arrow {
            Some(up) => (None, Some(step(up))),
            None => (Some(start_typing()), None),
        },
        None if response.gained_focus() => (Some(start_typing()), None),
        Some(Doing::Holding { up, next }) if held => {
            if now >= next {
                let next = now + REPEAT_EVERY;
                (Some(Doing::Holding { up, next }), Some(step(up)))
            } else {
                (Some(Doing::Holding { up, next }), None)
            }
        }
        Some(Doing::Pressed {
            value: at,
            moved: before,
            dragging,
        }) if held => dragged(numbers, modifiers, (at, before, dragging), moved),
        Some(Doing::Pressed {
            dragging: false, ..
        }) => (Some(start_typing()), None),
        _ => (None, None),
    };
    if let Some(Doing::Holding { next, .. }) = doing {
        let wait = std::time::Duration::from_secs_f64((next - now).max(0.0));
        ui.ctx().request_repaint_after(wait);
    }
    if matches!(doing, Some(Doing::Typing { .. })) {
        ui.ctx().request_repaint();
    }
    let response = response
        .on_hover_cursor(CursorIcon::ResizeHorizontal)
        .on_hover_text(if holds.takes_formulas {
            "Drag left or right, use the arrows, or click and type a number or a formula, such as \
             Height * 2. Shift = bigger steps, Alt = finer."
        } else {
            "Drag left or right, use the arrows, or click and type. Shift = bigger steps, \
             Alt = finer."
        });
    (response, doing, new)
}

/// One frame of a press that `moved` the pointer: nothing until it has gone far enough to be a
/// drag, then the number it is at, on a whole step.
fn dragged(
    numbers: &Numbers,
    modifiers: Modifiers,
    (at, before, dragging): (f64, f32, bool),
    moved: f32,
) -> (Option<Doing>, Option<f64>) {
    let total = before + moved;
    if !dragging {
        let pressed = Doing::Pressed {
            value: at,
            moved: total,
            dragging: total.abs() >= DRAG_STARTS,
        };
        return (Some(pressed), None);
    }
    let by = f64::from(moved) / POINTS_A_STEP * numbers.step_with(modifiers);
    let value = (at + by).clamp(*numbers.range.start(), *numbers.range.end());
    // WHY: Shift only makes the drag faster; what it lands on is still any whole step.
    let grid = numbers.step_with(modifiers).min(numbers.step);
    let new = (moved != 0.0).then(|| numbers.fitted((value / grid).round() * grid));
    let pressed = Doing::Pressed {
        value,
        moved: total,
        dragging: true,
    };
    (Some(pressed), new)
}

/// The box while something is typed in it: kept on Enter or a click elsewhere, put back on Escape
/// or if the box cannot take it. The up and down keys step a number.
fn typing(
    ui: &mut Ui,
    id: Id,
    holds: &Holds,
    mut text: String,
    focused: bool,
) -> (Response, Option<Doing>, Option<Entered>) {
    let numbers = holds.numbers;
    let field_id = id.with("typed");
    let mut new = None;
    for (up, modifiers) in arrow_keys(ui, field_id) {
        let from = match numbers.typed(&text) {
            Some(number) => number,
            None if holds.takes_formulas => continue,
            None => holds.value,
        };
        let by = numbers.step_with(modifiers);
        let stepped = numbers.fitted(if up { from + by } else { from - by });
        text = numbers.shown(stepped);
        new = Some(Entered::Number(stepped));
    }
    let is_formula = holds.takes_formulas && !text.is_empty() && number_in(&text).is_none();
    let width = if is_formula {
        holds.typed_width
    } else {
        holds.width
    };
    let field = egui::TextEdit::singleline(&mut text)
        .id(field_id)
        .desired_width(width)
        .min_size(vec2(width, ui.spacing().interact_size.y))
        .margin(vec2(4.0, 0.0))
        .align(egui::Align2::LEFT_CENTER);
    let size = vec2(width, ui.spacing().interact_size.y);
    let output = ui.allocate_ui(size, |ui| field.show(ui)).inner;
    let response = output.response.response;
    if !focused {
        response.request_focus();
        let mut state = output.state;
        let end = CCursor::new(text.chars().count());
        let all = CCursorRange::two(CCursor::new(0), end);
        state.cursor.set_char_range(Some(all));
        state.store(ui.ctx(), field_id);
        return (
            response,
            Some(Doing::Typing {
                text,
                focused: true,
            }),
            new,
        );
    }
    // WHY: egui takes the focus away a frame later, when the click may already have taken the box
    // away with what was typed in it: another node selected, or its section folded.
    let left = ui.input(|input| input.pointer.any_pressed()) && !response.contains_pointer();
    if left {
        response.surrender_focus();
    } else if response.has_focus() {
        return (response, Some(Doing::Typing { text, focused }), new);
    }
    let escaped = ui.input(|input| input.key_pressed(Key::Escape));
    // WHY: a number left as it was shown is no change, though it may be shown rounded.
    if (left || response.lost_focus()) && !escaped && text != holds.text() {
        new = holds.entered(&text).or(new);
    }
    (response, None, new)
}

/// Takes the up and down keys pressed while `field` has the keyboard, with what was held.
fn arrow_keys(ui: &Ui, field: Id) -> Vec<(bool, Modifiers)> {
    if !ui.memory(|memory| memory.has_focus(field)) {
        return Vec::new();
    }
    let mut pressed = Vec::new();
    ui.input_mut(|input| {
        input.events.retain(|event| match event {
            Event::Key {
                key: key @ (Key::ArrowUp | Key::ArrowDown),
                pressed: true,
                modifiers,
                ..
            } => {
                pressed.push((*key == Key::ArrowUp, *modifiers));
                false
            }
            _ => true,
        });
    });
    pressed
}

/// The number typed, if it is one: `inf` and `nan` are not.
fn number_in(text: &str) -> Option<f64> {
    let number: f64 = text.trim().parse().ok()?;
    number.is_finite().then_some(number)
}

/// `value` as a box shows it: four decimals at most, none that say nothing.
fn text_of(value: f64) -> String {
    // WHY: + 0.0 turns -0 into 0.
    format!("{}", (value * 10_000.0).round() / 10_000.0 + 0.0)
}

/// The box of a number that comes from a formula: ƒ and the number, red when the formula is wrong.
fn paint_formula(ui: &Ui, rect: Rect, response: &Response, value: f64, wrong: bool) {
    let painter = paint_frame(ui, rect, response);
    let number = text_of(value);
    let palette = theme::palette(ui.ctx());
    let (sign, color) = match wrong {
        true if palette.patterns => ("⚠ƒ", ui.visuals().error_fg_color),
        true => ("ƒ", ui.visuals().error_fg_color),
        false => ("ƒ", palette.note),
    };
    painter.text(
        pos2(rect.left() + 4.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        format!("{sign} {number}"),
        egui::TextStyle::Body.resolve(ui.style()),
        color,
    );
    response.widget_info(|| {
        WidgetInfo::drag_value(ui.is_enabled(), number.parse().unwrap_or_default())
    });
}

/// The empty box at `rect`. Returns what paints inside it.
fn paint_frame(ui: &Ui, rect: Rect, response: &Response) -> egui::Painter {
    let visuals = ui.visuals();
    let hovered = response.hovered() || response.is_pointer_button_down_on();
    let edge = if hovered {
        visuals.widgets.hovered.bg_stroke
    } else {
        visuals.widgets.noninteractive.bg_stroke
    };
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.rect(
        rect,
        visuals.widgets.inactive.corner_radius,
        visuals.text_edit_bg_color(),
        edge,
        StrokeKind::Inside,
    );
    painter
}

fn paint(ui: &Ui, rect: Rect, response: &Response, number: &str, words: Option<&str>) {
    let painter = paint_frame(ui, rect, response);
    let visuals = ui.visuals();
    let hovered = response.hovered() || response.is_pointer_button_down_on();
    let (text, color, font) = match words {
        Some(words) => (words, visuals.weak_text_color(), font_for(ui, words, rect)),
        None => (
            number,
            visuals.text_color(),
            egui::TextStyle::Body.resolve(ui.style()),
        ),
    };
    painter.text(
        pos2(rect.left() + BEFORE_WORDS, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        font,
        color,
    );
    let ink = if hovered {
        visuals.text_color()
    } else {
        visuals.weak_text_color()
    };
    for (up, y) in [(true, 0.3), (false, 0.7)] {
        let middle = pos2(rect.right() - ARROWS / 2.0, rect.top() + rect.height() * y);
        painter.add(arrow(middle, up, ink));
    }
    response.widget_info(|| {
        WidgetInfo::drag_value(ui.is_enabled(), number.parse().unwrap_or_default())
    });
}

/// The font of `words` in the box `rect`: small text, or smaller where the words would lie under the arrows.
fn font_for(ui: &Ui, words: &str, rect: Rect) -> egui::FontId {
    let mut font = egui::TextStyle::Small.resolve(ui.style());
    let galley = ui
        .painter()
        .layout_no_wrap(words.to_owned(), font.clone(), Color32::PLACEHOLDER);
    let room = rect.width() - ARROWS - BEFORE_WORDS;
    font.size *= (room / galley.size().x).min(1.0);
    font
}

/// A small triangle around `middle`, pointing up or down.
fn arrow(middle: egui::Pos2, up: bool, ink: Color32) -> Shape {
    let tip = if up { -2.0 } else { 2.0 };
    Shape::convex_polygon(
        vec![
            middle + vec2(0.0, tip),
            middle + vec2(3.0, -tip),
            middle + vec2(-3.0, -tip),
        ],
        ink,
        Stroke::NONE,
    )
}

#[cfg(test)]
mod tests {
    use eframe::egui::{PointerButton, Pos2, RawInput};

    use super::*;

    /// One number box at the top left of an empty screen.
    struct Bench {
        context: egui::Context,
        value: f64,
        numbers: Numbers,
        time: f64,
        modifiers: Modifiers,
        /// Whether the box takes formulas, and the one it has.
        formulas: bool,
        formula: Option<String>,
    }

    impl Bench {
        fn new(value: f64, numbers: Numbers) -> Bench {
            let mut bench = Bench {
                context: crate::theme::main_window_context(),
                value,
                numbers,
                time: 0.0,
                modifiers: Modifiers::NONE,
                formulas: false,
                formula: None,
            };
            bench.frame(Vec::new());
            bench
        }

        fn frame(&mut self, mut events: Vec<Event>) {
            self.time += 0.01;
            events.insert(0, Event::ModifiersChanged(self.modifiers));
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))),
                time: Some(self.time),
                events,
                ..RawInput::default()
            };
            let (value, numbers) = (&mut self.value, &self.numbers);
            let mut entered = None;
            let mut output = self.context.run_ui(input, |ui| {
                if !self.formulas {
                    show(ui, box_id(), value, numbers, None);
                    return;
                }
                let formula = self.formula.as_deref();
                let formula = formula.map(|text| Formula { text, error: None });
                entered = show_with_formula(
                    ui,
                    box_id(),
                    *value,
                    numbers,
                    None,
                    (formula, (WIDTH, FORMULA_WIDTH)),
                )
                .1;
            });
            output.textures_delta.clear();
            match entered {
                Some(Entered::Number(number)) => (self.value, self.formula) = (number, None),
                Some(Entered::Formula(text)) => self.formula = Some(text),
                None => {}
            }
        }

        fn rect(&self) -> Rect {
            self.context.read_response(box_id()).unwrap().rect
        }

        fn button(&mut self, pos: Pos2, pressed: bool) {
            self.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: self.modifiers,
            }]);
        }

        fn press(&mut self, at: Pos2) {
            self.frame(vec![Event::PointerMoved(at)]);
            self.button(at, true);
        }

        /// Pressed in the middle, moved right by `points` a point at a time, and let go.
        fn drag(&mut self, points: i32) {
            let mut at = self.rect().center();
            self.press(at);
            for _ in 0..points.abs() {
                at.x += points.signum() as f32;
                self.frame(vec![Event::PointerMoved(at)]);
            }
            self.button(at, false);
            self.frame(Vec::new());
        }

        /// Clicked in the middle, which opens it for typing.
        fn open(&mut self) {
            let at = self.rect().center();
            self.press(at);
            self.button(at, false);
            self.frame(Vec::new());
            self.frame(Vec::new());
        }

        fn key(&mut self, key: Key) {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: self.modifiers,
            }]);
            self.frame(Vec::new());
        }

        fn typed(&mut self, text: &str) {
            self.frame(vec![Event::Text(text.to_owned())]);
        }
    }

    fn box_id() -> Id {
        Id::unique("number_box_test")
    }

    #[test]
    fn dragging_steps_every_two_points_and_stays_in_the_range() {
        let mut bench = Bench::new(40.0, Numbers::within(0.0..=100.0));
        bench.drag(24);
        assert_eq!(bench.value, 50.0, "4 points to start, then 20 for 10 steps");
        bench.drag(-300);
        assert_eq!(bench.value, 0.0);

        let mut bench = Bench::new(0.5, Numbers::fraction());
        bench.drag(8);
        assert_eq!(bench.value, 0.6);
        bench.modifiers = Modifiers::ALT;
        bench.drag(6);
        assert_eq!(bench.value, 0.605);
        bench.modifiers = Modifiers::SHIFT;
        bench.drag(6);
        assert_eq!(bench.value, 1.0);
    }

    #[test]
    fn an_arrow_steps_once_and_repeats_while_it_is_held() {
        let mut bench = Bench::new(3.0, Numbers::within(0.0..=100.0));
        let rect = bench.rect();
        let up = pos2(rect.right() - 5.0, rect.top() + 3.0);
        let down = pos2(rect.right() - 5.0, rect.bottom() - 3.0);
        bench.press(up);
        assert_eq!(bench.value, 4.0);
        bench.time += 0.3;
        bench.frame(Vec::new());
        assert_eq!(bench.value, 4.0, "not held long enough to repeat");
        bench.time += 0.1;
        bench.frame(Vec::new());
        assert_eq!(bench.value, 5.0);
        bench.button(up, false);
        bench.time += 1.0;
        bench.frame(Vec::new());
        assert_eq!(bench.value, 5.0);

        bench.modifiers = Modifiers::SHIFT;
        bench.press(down);
        bench.button(down, false);
        assert_eq!(bench.value, 0.0, "10 down, but not below the range");
    }

    #[test]
    fn a_number_typed_replaces_the_old_one_on_enter_or_a_click_elsewhere() {
        let mut bench = Bench::new(40.0, Numbers::within(0.0..=100.0));
        bench.open();
        bench.typed("62.5");
        assert_eq!(bench.value, 40.0, "not before it is finished");
        bench.key(Key::Enter);
        assert_eq!(bench.value, 62.5);

        bench.open();
        bench.typed("400");
        bench.press(pos2(300.0, 200.0));
        bench.button(pos2(300.0, 200.0), false);
        assert_eq!(bench.value, 100.0, "no more than the range");
    }

    #[test]
    fn escape_and_what_is_no_number_keep_the_old_one() {
        let mut bench = Bench::new(40.0, Numbers::within(0.0..=100.0));
        bench.open();
        bench.typed("7");
        bench.key(Key::Escape);
        assert_eq!(bench.value, 40.0);
        for text in ["nan", "inf", "wide", ""] {
            bench.open();
            bench.key(Key::Delete);
            bench.typed(text);
            bench.key(Key::Enter);
            assert_eq!(bench.value, 40.0, "{text:?}");
        }
        let mut third = Bench::new(1.0 / 3.0, Numbers::fraction());
        third.open();
        third.key(Key::Enter);
        assert_eq!(third.value, 1.0 / 3.0, "shown rounded, but not changed");
    }

    #[test]
    fn a_formula_is_typed_edited_and_replaced_by_a_number_but_never_dragged() {
        let mut bench = Bench::new(40.0, Numbers::within(0.0..=100.0));
        bench.formulas = true;
        bench.open();
        bench.typed("Height");
        assert_eq!(bench.formula, None, "not before it is finished");
        bench.key(Key::Enter);
        assert_eq!(bench.formula.as_deref(), Some("Height"));

        bench.drag(40);
        bench.key(Key::Escape);
        let rect = bench.rect();
        bench.press(pos2(rect.right() - 5.0, rect.top() + 3.0));
        bench.button(pos2(rect.right() - 5.0, rect.top() + 3.0), false);
        bench.frame(Vec::new());
        bench.key(Key::ArrowUp);
        bench.key(Key::Escape);
        assert_eq!(bench.formula.as_deref(), Some("Height"));
        assert_eq!(bench.value, 40.0);

        bench.open();
        bench.key(Key::End);
        bench.typed(" / 2");
        bench.key(Key::Enter);
        assert_eq!(bench.formula.as_deref(), Some("Height / 2"));

        bench.open();
        bench.key(Key::Delete);
        bench.key(Key::Enter);
        assert!(bench.formula.is_some(), "nothing typed keeps it");

        bench.open();
        bench.typed("40");
        bench.key(Key::Enter);
        assert_eq!((bench.value, bench.formula), (40.0, None));
    }

    #[test]
    fn a_percentage_is_dragged_and_typed_as_one_and_kept_as_a_fraction() {
        let mut bench = Bench::new(0.5, Numbers::percent(-100.0..=100.0));
        bench.drag(8);
        assert_eq!(bench.value, 0.52, "4 points to start, then 4 for 2 steps");
        for (typed, value) in [("75", 0.75), ("-12.5 %", -0.125), ("150%", 1.5)] {
            bench.open();
            bench.typed(typed);
            bench.key(Key::Enter);
            assert_eq!(bench.value, value, "{typed}");
        }
        bench.open();
        bench.key(Key::ArrowUp);
        assert_eq!(bench.value, 1.51);
    }

    #[test]
    fn the_up_and_down_keys_step_what_is_typed() {
        let mut bench = Bench::new(
            4.0,
            Numbers {
                whole: true,
                ..Numbers::within(3.0..=100.0)
            },
        );
        bench.open();
        bench.typed("8");
        bench.key(Key::ArrowUp);
        assert_eq!(bench.value, 9.0);
        bench.modifiers = Modifiers::SHIFT;
        bench.key(Key::ArrowDown);
        assert_eq!(bench.value, 3.0);
        bench.modifiers = Modifiers::NONE;
        bench.key(Key::Enter);
        assert_eq!(bench.value, 3.0);
    }
}
