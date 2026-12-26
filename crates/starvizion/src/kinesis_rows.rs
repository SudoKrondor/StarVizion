//! The rows a Kinesis's own numbers are edited in: TRANSFORM and PIVOT (D69). Its node on the graph
//! and the Selected Node panel both draw these. Each edits the Kinesis it is given in place.
//!
//! A Synapse's rows show the same numbers, in the same boxes ([`numbers`]).

use eframe::egui::{self, Color32, Id, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use starvizion_model::{
    FIELD_PIVOT_X, FIELD_PIVOT_Y, FIELD_POSITION_X, FIELD_POSITION_Y, FIELD_ROTATION,
    FIELD_SCALE_X, FIELD_SCALE_Y, KINESIS_PROPERTIES, Kinesis, Section, Units,
};
use starvizion_starcalc::VizletSize;

use crate::engram_rows::{Place, Switches};
use crate::graph_editor::units_button;
use crate::number_box::{self, Numbers};
use crate::synapse_rows::{half_window, kinesis_label};
use crate::theme;

const TRANSFORM: [&str; 5] = [
    FIELD_POSITION_X,
    FIELD_POSITION_Y,
    FIELD_ROTATION,
    FIELD_SCALE_X,
    FIELD_SCALE_Y,
];
const PIVOT: [&str; 2] = [FIELD_PIVOT_X, FIELD_PIVOT_Y];

/// The furthest a position in pixels and an angle go, and the furthest the rest do: past what a
/// window can show, either way.
const FURTHEST: f64 = 10_000.0;
const MOST: f64 = 100.0;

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
                    ui.label(if section == Section::Pivot {
                        field.trim_start_matches("Pivot").to_owned()
                    } else {
                        kinesis_label(field)
                    });
                    ui.horizontal(|ui| self.number(ui, kinesis, field));
                    switches.end_row(ui, field);
                }
            });
        if let Some(name) = switches.flipped() {
            kinesis.set_in_synapse(name, !kinesis.in_synapse(name));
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
        let size = vec2(GRID, GRID) + vec2(DOT, DOT) * 2.5;
        let (area, whole) = ui.allocate_exact_size(size, Sense::hover());
        whole.on_hover_text(PIVOT_HELP);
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
                .interact(touch, self.dot_id(x, y), Sense::click())
                .on_hover_text(format!("{x}, {y}\n\n{PIVOT_HELP}"));
            let lit = (kinesis.pivot_x, kinesis.pivot_y) == (x, y);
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
                (kinesis.pivot_x, kinesis.pivot_y) = (x, y);
            }
        }
    }

    fn dot_id(&self, x: f64, y: f64) -> Id {
        self.id.with(("dot", x as i8, y as i8))
    }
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
        _ => return false,
    };
    fields.iter().any(|field| kinesis.in_synapse(field))
}

/// The numbers the box of the Kinesis property `field` takes, in `units` if it is a position.
pub fn numbers(field: &str, units: Option<Units>) -> Numbers {
    debug_assert!(KINESIS_PROPERTIES.contains(&field), "{field}");
    match units {
        Some(Units::Fit) => Numbers::percent(-MOST..=MOST),
        Some(Units::Pixels) => Numbers::within(-FURTHEST..=FURTHEST),
        None if field == FIELD_ROTATION => Numbers::within(-FURTHEST..=FURTHEST),
        None => Numbers {
            step: 0.05,
            ..Numbers::within(-MOST..=MOST)
        },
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

    pub fn units(kinesis: &Kinesis, place: Place, field: &str) -> Id {
        rows(kinesis, place).id.with(("units", field))
    }

    pub fn dot(kinesis: &Kinesis, place: Place, x: f64, y: f64) -> Id {
        rows(kinesis, place).dot_id(x, y)
    }
}
