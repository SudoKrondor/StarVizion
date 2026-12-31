//! The rows a Kinesis's own numbers are edited in: TRANSFORM, PIVOT, TRANSITIONS and ANIMATIONS
//! (D69). Its node on the graph and the Selected Node panel both draw these. Each edits the Kinesis
//! it is given in place.
//!
//! An effect works by its value, 0 being off, and is never grey (D88). An In Synapse switch only makes
//! a value a row in the Synapse. Leave the same way has none: it is a plain on/off setting.
//!
//! A Synapse's rows show their numbers in the same boxes ([`numbers`]).

use eframe::egui::{self, Color32, Id, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use starvizion_model::{
    FIELD_FADE_IN, FIELD_PIVOT_X, FIELD_PIVOT_Y, FIELD_POSITION_X, FIELD_POSITION_Y,
    FIELD_ROTATION, FIELD_SCALE_X, FIELD_SCALE_Y, FIELD_SCROLL_LONG, FIELD_SHAKE, FIELD_SLIDE_FROM,
    FIELD_SLIDE_IN, FIELD_TYPEWRITER, FIELD_WAVE, FIELD_WAVE_SPEED, KINESIS_PROPERTIES, Kinesis,
    Section, SlideFrom, Units,
};
use starvizion_starcalc::VizletSize;

use crate::engram_rows::{Place, Switches};
use crate::graph_editor::units_button;
use crate::number_box::{self, Numbers};
use crate::synapse_rows::{axis_label, half_window};
use crate::theme;

const TRANSFORM: [&str; 5] = [
    FIELD_POSITION_X,
    FIELD_POSITION_Y,
    FIELD_ROTATION,
    FIELD_SCALE_X,
    FIELD_SCALE_Y,
];
const PIVOT: [&str; 2] = [FIELD_PIVOT_X, FIELD_PIVOT_Y];
const TRANSITIONS: [&str; 4] = [
    FIELD_TYPEWRITER,
    FIELD_FADE_IN,
    FIELD_SLIDE_IN,
    FIELD_SLIDE_FROM,
];
/// The lines of an effect's second value, set in under it.
const SECOND_VALUES: [&str; 2] = [FIELD_SLIDE_FROM, FIELD_WAVE_SPEED];
const ANIMATIONS: [&str; 4] = [FIELD_WAVE, FIELD_WAVE_SPEED, FIELD_SHAKE, FIELD_SCROLL_LONG];

/// What an effect's lines are called, and the unit after its value, as in the mockup.
const EFFECT_LINES: [(&str, &str, &str); 8] = [
    (FIELD_TYPEWRITER, "Typewriter", "letters/s"),
    (FIELD_FADE_IN, "Fade in", "s"),
    (FIELD_SLIDE_IN, "Slide in", "s"),
    (FIELD_SLIDE_FROM, "Slide from", ""),
    (FIELD_WAVE, "Wave", "px"),
    (FIELD_WAVE_SPEED, "Wave speed", "per s"),
    (FIELD_SHAKE, "Shake", "px"),
    (FIELD_SCROLL_LONG, "Scroll long", "px/s"),
];

/// How far in an effect's second value's line is, under its effect.
const SECOND_INDENT: f32 = 12.0;

/// The furthest a position in pixels and an angle go, and the furthest the rest do: past what a
/// window can show, either way.
const FURTHEST: f64 = 10_000.0;
const MOST: f64 = 100.0;
/// The fastest a Typewriter types, in letters a second, and the longest a Fade in or a Slide in
/// takes: ten minutes, as long as a plugin's Showing.
const LETTERS: f64 = 1_000.0;
const SECONDS: f64 = 600.0;

/// How wide the "%" or "px" after a position's box is, so the buttons after it line up.
const UNIT_WIDTH: f32 = 16.0;
/// The size of the dot grid across and down, and of a dot.
const GRID: f32 = 48.0;
const DOT: f32 = 6.0;

const PIVOT_HELP: &str = "The point the drawing moves, turns and resizes around. −1..1 is its own \
                          box, 0, 0 its centre, Y down. Typed values can be outside the box, for a \
                          needle; then no dot is lit.";

/// The rows of one Kinesis in one place.
pub struct KinesisRows {
    /// What the ids of its boxes, switches and dots are under: the same every frame.
    id: Id,
    /// The Vizlet's size, which Fit goes by.
    size: VizletSize,
}

impl KinesisRows {
    pub fn new(kinesis: &Kinesis, place: Place, size: VizletSize) -> KinesisRows {
        KinesisRows {
            id: Id::unique(("kinesis_rows", kinesis.id(), place)),
            size,
        }
    }

    /// Where the drawing is, how it is turned and how big it is.
    pub fn transform(&self, ui: &mut Ui, kinesis: &mut Kinesis) {
        self.grid(ui, Section::Transform, kinesis, &TRANSFORM);
    }

    /// The point it does that around: the nine dots beside the two numbers.
    pub fn pivot(&self, ui: &mut Ui, kinesis: &mut Kinesis) {
        ui.horizontal(|ui| {
            self.dots(ui, kinesis);
            ui.vertical(|ui| self.grid(ui, Section::Pivot, kinesis, &PIVOT));
        });
        ui.weak(RichText::new("What it turns and resizes around. 0, 0 = centre.").small());
    }

    /// How the drawing arrives, and how it leaves.
    pub fn transitions(&self, ui: &mut Ui, kinesis: &mut Kinesis) {
        self.grid(ui, Section::Transitions, kinesis, &TRANSITIONS);
        let note = "How it arrives, and how it leaves. 0 is off. They combine. Typewriter is for \
                    text.";
        ui.add(egui::Label::new(RichText::new(note).small().weak()).wrap());
    }

    /// What it keeps doing while it is on screen.
    pub fn animations(&self, ui: &mut Ui, kinesis: &mut Kinesis) {
        self.grid(ui, Section::Animations, kinesis, &ANIMATIONS);
        let note = "What it keeps doing while it is on screen. 0 is off. Scroll long is for text.";
        ui.add(egui::Label::new(RichText::new(note).small().weak()).wrap());
    }

    fn grid(&self, ui: &mut Ui, section: Section, kinesis: &mut Kinesis, fields: &[&str]) {
        let mut switches = Switches::new(
            self.id.with("in_synapse"),
            kinesis.properties_in_synapse().map(str::to_owned),
        );
        egui::Grid::new(self.id.with(section))
            .num_columns(3)
            .show(ui, |ui| {
                ui.label("");
                ui.label("");
                ui.weak(RichText::new("In Synapse").small());
                ui.end_row();
                for field in fields {
                    self.line(ui, &mut switches, section, kinesis, field);
                }
                if section == Section::Transitions {
                    self.leave_same_way(ui, kinesis);
                }
            });
        if let Some(name) = switches.flipped() {
            kinesis.set_in_synapse(name, !kinesis.in_synapse(name));
        }
    }

    /// The line of the property `field`: its name, its box and its switch.
    fn line(
        &self,
        ui: &mut Ui,
        switches: &mut Switches,
        section: Section,
        kinesis: &mut Kinesis,
        field: &str,
    ) {
        let Some((_, name, unit)) = EFFECT_LINES.iter().find(|line| line.0 == field) else {
            ui.label(if section == Section::Pivot {
                field.trim_start_matches("Pivot").to_owned()
            } else {
                axis_label(field)
            });
            ui.horizontal(|ui| self.number(ui, kinesis, field));
            switches.end_row(ui, field);
            return;
        };
        let name = ui.horizontal(|ui| {
            if SECOND_VALUES.contains(&field) {
                ui.add_space(SECOND_INDENT);
            }
            ui.label(*name)
        });
        match field {
            FIELD_TYPEWRITER => {
                name.inner.on_hover_text("Works on text only");
            }
            FIELD_SCROLL_LONG => {
                name.inner.on_hover_text(
                    "Works on text only: a line too long for its Synapse goes by. With a Wrap Width \
                     the text wraps instead",
                );
            }
            _ => {}
        }
        ui.horizontal(|ui| {
            self.value(ui, kinesis, field);
            ui.weak(RichText::new(*unit).small());
        });
        switches.end_row(ui, field);
    }

    /// The line of Leave same way: its name and its tick box. It has no value a Synapse could change.
    fn leave_same_way(&self, ui: &mut Ui, kinesis: &mut Kinesis) {
        let tip = "It leaves as it arrived, played backwards";
        ui.label("Leave same way").on_hover_text(tip);
        let tick = ui.checkbox(&mut kinesis.leave_same_way, "");
        // WHY: where the tick box is, for a test to click it; nothing else reads it.
        ui.data_mut(|data| data.insert_temp(self.leave_id(), tick.rect));
        tick.on_hover_text(tip);
        ui.end_row();
    }

    fn leave_id(&self) -> Id {
        self.id.with("leave_same_way")
    }

    /// The value of the property `field` to be changed: the four sides of Slide from, or a number.
    fn value(&self, ui: &mut Ui, kinesis: &mut Kinesis, field: &str) {
        let Some(now) = kinesis.option(field) else {
            self.number(ui, kinesis, field);
            return;
        };
        if let Some(picked) = side_buttons(ui, self.id.with(field), now) {
            kinesis.set_option(field, picked);
        }
    }

    /// The box of the property `field`, and on a position the button of its units.
    fn number(&self, ui: &mut Ui, kinesis: &mut Kinesis, field: &str) {
        let units = kinesis.units(field);
        let Some(value) = kinesis.value_mut(field) else {
            return;
        };
        number_box::show(ui, self.id.with(field), value, &numbers(field, units), None);
        let Some(units) = units else {
            return;
        };
        unit_sign(ui, units);
        if units_button(ui, self.id.with(("units", field)), units).clicked() {
            kinesis.switch_units(field, half_window(field, self.size));
        }
    }

    /// The nine points of the drawing's box, the pivot's lit; a click puts the pivot there.
    fn dots(&self, ui: &mut Ui, kinesis: &mut Kinesis) {
        let lit = (kinesis.pivot_x, kinesis.pivot_y);
        if let Some(picked) = nine_dots(ui, self.id, lit, PIVOT_HELP) {
            (kinesis.pivot_x, kinesis.pivot_y) = picked;
        }
    }
}

/// The nine points of a box, the one at `lit` lit, −1 to 1 each way; `help` says what they are for. Returns the one
/// clicked.
pub fn nine_dots(ui: &mut Ui, id: Id, lit: (f64, f64), help: &str) -> Option<(f64, f64)> {
    let mut picked = None;
    let size = vec2(GRID, GRID) + vec2(DOT, DOT) * 2.5;
    let (area, whole) = ui.allocate_exact_size(size, Sense::hover());
    whole.on_hover_text(help);
    let frame = egui::Rect::from_center_size(area.center(), vec2(GRID, GRID));
    let palette = theme::palette(ui.ctx());
    let edge = ui.visuals().widgets.noninteractive.fg_stroke.color;
    let line = Stroke::new(1.0, edge.gamma_multiply(0.5));
    ui.painter()
        .rect_stroke(frame, 0.0, line, StrokeKind::Middle);
    for (x, y) in dot_places() {
        let at = frame.center() + vec2(x as f32, y as f32) * GRID / 2.0;
        let touch = egui::Rect::from_center_size(at, vec2(DOT, DOT) * 2.5);
        let response = ui
            .interact(touch, dot_id(id, x, y), Sense::click())
            .on_hover_text(format!("{x}, {y}\n\n{help}"));
        let lit = lit == (x, y);
        let fill = match lit {
            true => palette.switch_on,
            false if response.hovered() => palette.hot,
            false => ui.visuals().extreme_bg_color,
        };
        // WHY: the lit dot is also bigger and has a light edge, so it shows without colour.
        let (radius, rim) = if lit {
            (DOT * 1.1, Stroke::new(1.5, Color32::WHITE))
        } else {
            (DOT * 0.8, Stroke::new(1.0, edge))
        };
        ui.painter().circle(at, radius, fill, rim);
        if response.clicked() {
            picked = Some((x, y));
        }
    }
    picked
}

/// The id of the dot at `x` and `y` of the nine under `id`.
pub fn dot_id(id: Id, x: f64, y: f64) -> Id {
    id.with(("dot", x as i8, y as i8))
}

/// The four sides a drawing can slide in from, a button with a letter for each and the one it is
/// `now` lit. Returns the one clicked.
pub fn side_buttons(ui: &mut Ui, id: Id, now: &str) -> Option<&'static str> {
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.spacing_mut().button_padding.x = 4.0;
        for side in SlideFrom::OPTIONS {
            let button = ui.selectable_label(side == now, &side[..1]);
            // WHY: an id of its own, so it stays the same whatever is drawn before it.
            let clicked = ui
                .interact(button.rect, id.with(side), Sense::click())
                .on_hover_text(format!("From the {}", side.to_lowercase()));
            if clicked.clicked() {
                picked = Some(side);
            }
        }
    });
    picked
}

/// Where the nine dots are, −1 to 1 each way, row by row.
fn dot_places() -> impl Iterator<Item = (f64, f64)> {
    let steps = [-1.0, 0.0, 1.0];
    steps
        .into_iter()
        .flat_map(move |y| steps.into_iter().map(move |x| (x, y)))
}

/// Whether a switch of `section` is on, which its title says while it is folded.
pub fn has_rows(kinesis: &Kinesis, section: Section) -> bool {
    let fields: &[&str] = match section {
        Section::Transform => &TRANSFORM,
        Section::Pivot => &PIVOT,
        Section::Transitions => &TRANSITIONS,
        Section::Animations => &ANIMATIONS,
        _ => return false,
    };
    fields.iter().any(|field| kinesis.in_synapse(field))
}

/// The degrees the box of a Signal on the Rotation row takes: inverting it turns the other way.
pub fn turns() -> Numbers {
    Numbers {
        step: 5.0,
        ..Numbers::within(0.0..=FURTHEST)
    }
}

/// The numbers the box of the Kinesis property `field` takes, in `units` if it is a position.
pub fn numbers(field: &str, units: Option<Units>) -> Numbers {
    debug_assert!(KINESIS_PROPERTIES.contains(&field), "{field}");
    match units {
        Some(Units::Fit) => Numbers::percent(-MOST..=MOST),
        Some(Units::Pixels) => Numbers::within(-FURTHEST..=FURTHEST),
        None if field == FIELD_ROTATION => Numbers::within(-FURTHEST..=FURTHEST),
        None if field == FIELD_TYPEWRITER => Numbers::within(0.0..=LETTERS),
        None if field == FIELD_FADE_IN || field == FIELD_SLIDE_IN => Numbers {
            step: 0.05,
            ..Numbers::within(0.0..=SECONDS)
        },
        None if field == FIELD_SHAKE => Numbers {
            step: 0.5,
            ..Numbers::within(0.0..=FURTHEST)
        },
        None if field == FIELD_SCROLL_LONG => Numbers::within(0.0..=FURTHEST),
        None if field == FIELD_WAVE => Numbers {
            step: 0.5,
            ..Numbers::within(-FURTHEST..=FURTHEST)
        },
        None => Numbers {
            step: 0.05,
            ..Numbers::within(-MOST..=MOST)
        },
    }
}

/// The unit after an effect's value, "s" or "px"; "" for what has none.
pub fn effect_unit(field: &str) -> &'static str {
    let line = EFFECT_LINES.iter().find(|line| line.0 == field);
    line.map_or("", |line| line.2)
}

/// What the line of the Kinesis property `field` is called: "Fade in", "Position X".
pub fn label(field: &str) -> String {
    match EFFECT_LINES.iter().find(|line| line.0 == field) {
        Some(line) => line.1.to_owned(),
        None => axis_label(field),
    }
}

/// "%" or "px" after the box of a position.
pub fn unit_sign(ui: &mut Ui, units: Units) {
    let sign = match units {
        Units::Fit => "%",
        Units::Pixels => "px",
    };
    let (rect, _) = ui.allocate_exact_size(
        vec2(UNIT_WIDTH, ui.spacing().interact_size.y),
        Sense::hover(),
    );
    ui.painter().text(
        pos2(rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        sign,
        egui::TextStyle::Small.resolve(ui.style()),
        ui.visuals().weak_text_color(),
    );
}

/// The ids of the parts of `kinesis`'s rows in `place`: the box of `field`, its In Synapse switch,
/// its Fit / Pixels button and a dot.
#[cfg(test)]
pub mod ids {
    use super::*;

    fn rows(kinesis: &Kinesis, place: Place) -> KinesisRows {
        let size = VizletSize {
            width: 0.0,
            height: 0.0,
        };
        KinesisRows::new(kinesis, place, size)
    }

    pub fn number(kinesis: &Kinesis, place: Place, field: &str) -> Id {
        rows(kinesis, place).id.with(field)
    }

    pub fn switch(kinesis: &Kinesis, place: Place, field: &str) -> Id {
        rows(kinesis, place).id.with("in_synapse").with(field)
    }

    pub fn side(kinesis: &Kinesis, place: Place, side: &str) -> Id {
        number(kinesis, place, FIELD_SLIDE_FROM).with(side)
    }

    pub fn units(kinesis: &Kinesis, place: Place, field: &str) -> Id {
        rows(kinesis, place).id.with(("units", field))
    }

    pub fn leave(kinesis: &Kinesis, place: Place) -> Id {
        rows(kinesis, place).leave_id()
    }

    pub fn dot(kinesis: &Kinesis, place: Place, x: f64, y: f64) -> Id {
        dot_id(rows(kinesis, place).id, x, y)
    }
}
