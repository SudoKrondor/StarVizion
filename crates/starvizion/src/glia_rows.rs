//! The rows a Glia's own values are edited in (D70): its groups GLOW (slice 18a), OPACITY AND BLENDING
//! (slice 15a, its Edge fade 18b), INNER GLOW (slice 18b), DROP SHADOW (slice 15b, its Blur 18b), BLUR
//! (slice 18b) and GRADIENT (slices 17b and 17c). Its node on the graph and the Selected Node panel both
//! draw these. Each edits the Glia it is given in place.
//!
//! An effect works by its value, 0 being off (100% for Opacity), and is never grey (D88). An In
//! Synapse switch only makes a value a row in the Synapse, which shows it in the same box
//! ([`numbers`]).

use std::ops::RangeInclusive;

use eframe::egui::{self, Id, RichText, Sense, Ui};
use starvizion_model::{
    FIELD_BLUR, FIELD_EDGE_FADE, FIELD_GLOW, FIELD_GLOW_COLOUR, FIELD_GLOW_SIZE, FIELD_GRADIENT,
    FIELD_GRADIENT_AMOUNT, FIELD_GRADIENT_ANGLE, FIELD_INNER_GLOW, FIELD_INNER_GLOW_COLOUR,
    FIELD_INNER_GLOW_SIZE, FIELD_OPACITY, FIELD_SHADOW_ALPHA, FIELD_SHADOW_BLUR,
    FIELD_SHADOW_COLOUR, FIELD_SHADOW_X, FIELD_SHADOW_Y, Glia, GradientKind, GradientProperty,
    Rgba, Section, StopAt, is_glia_property,
};

use crate::colour_picker::{self, Alpha};
use crate::engram_rows::{Place, Switches};
use crate::gradient_bar::{self, Editing};
use crate::number_box::{self, Numbers};

const GLOW: [&str; 3] = [FIELD_GLOW, FIELD_GLOW_COLOUR, FIELD_GLOW_SIZE];
const BLENDING: [&str; 2] = [FIELD_OPACITY, FIELD_EDGE_FADE];
const INNER_GLOW: [&str; 3] = [
    FIELD_INNER_GLOW,
    FIELD_INNER_GLOW_COLOUR,
    FIELD_INNER_GLOW_SIZE,
];
const SHADOW: [&str; 5] = [
    FIELD_SHADOW_ALPHA,
    FIELD_SHADOW_X,
    FIELD_SHADOW_Y,
    FIELD_SHADOW_BLUR,
    FIELD_SHADOW_COLOUR,
];

const BLUR: [&str; 1] = [FIELD_BLUR];

/// The lines of an effect's second values, set in under it.
const SECOND_VALUES: [&str; 8] = [
    FIELD_GLOW_COLOUR,
    FIELD_GLOW_SIZE,
    FIELD_INNER_GLOW_COLOUR,
    FIELD_INNER_GLOW_SIZE,
    FIELD_SHADOW_X,
    FIELD_SHADOW_Y,
    FIELD_SHADOW_BLUR,
    FIELD_SHADOW_COLOUR,
];

/// The values in logical pixels, which say so after their box.
const IN_PIXELS: [&str; 7] = [
    FIELD_GLOW_SIZE,
    FIELD_EDGE_FADE,
    FIELD_INNER_GLOW_SIZE,
    FIELD_SHADOW_X,
    FIELD_SHADOW_Y,
    FIELD_SHADOW_BLUR,
    FIELD_BLUR,
];

/// How strong a glow may be, also the inner one.
pub const GLOW_AMOUNTS: RangeInclusive<f64> = 0.0..=4.0;
/// How far a glow, a fade or a blur may reach, in logical pixels.
pub const SOFT_SIZES: RangeInclusive<f64> = 0.0..=100.0;

/// How far a shadow's box lets it fall, either way, in logical pixels: as far as an Engram's did.
const FURTHEST: f64 = 100.0;

/// How much an effect's second values are set in under it.
const SECOND_INDENT: f32 = 12.0;

/// The rows of one Glia in one place.
pub struct GliaRows {
    /// What the ids of its boxes and switches are under: the same every frame.
    id: Id,
}

impl GliaRows {
    pub fn new(glia: &Glia, place: Place) -> GliaRows {
        GliaRows {
            id: Id::unique(("glia_rows", glia.id(), place)),
        }
    }

    /// The light around the drawing: how strong, its colour and how far it reaches.
    pub fn glow(&self, ui: &mut Ui, glia: &mut Glia) {
        let note = "A soft light around the outside; size in pixels. Amount 0 is off. It is cut off at \
                    the window's edge. In a chain of Synapses the Glia nearest the NeuroNode counts.";
        self.group(ui, glia, Section::Glow, &GLOW, note);
    }

    /// How see-through the drawing is, and how soft its edges are.
    pub fn blending(&self, ui: &mut Ui, glia: &mut Glia) {
        let note = "100% is solid. In a chain of Synapses the opacities of their Glias multiply. Edge \
                    fade softens the edges inwards, in pixels, 0 is off; the one of the Glia nearest \
                    the NeuroNode counts.";
        self.group(ui, glia, Section::Blending, &BLENDING, note);
    }

    /// The light along the inside of the edges: how strong, its colour and how far it reaches in.
    pub fn inner_glow(&self, ui: &mut Ui, glia: &mut Glia) {
        let note = "Light along the inside of the edge; size in pixels. Amount 0 is off. In a chain \
                    of Synapses the Glia nearest the NeuroNode counts.";
        self.group(ui, glia, Section::InnerGlow, &INNER_GLOW, note);
    }

    /// How blurred the whole drawing is.
    pub fn blur(&self, ui: &mut Ui, glia: &mut Glia) {
        let note = "Blurs the whole drawing, in pixels, but not its glow and its shadow. 0 is off. In \
                    a chain of Synapses the Glia nearest the NeuroNode counts.";
        self.group(ui, glia, Section::Blur, &BLUR, note);
    }

    /// The drop shadow: how dark, how far it falls, how blurred it is and its colour.
    pub fn shadow(&self, ui: &mut Ui, glia: &mut Glia) {
        let note = "A copy behind the drawing, offset in pixels (Y down). Alpha 0 is off. In a \
                    chain of Synapses the Glia nearest the NeuroNode counts.";
        self.group(ui, glia, Section::Shadow, &SHADOW, note);
    }

    /// The gradient over the drawing: how much of it, its stops, its type and its angle.
    /// One In Synapse switch hands all of it to the Synapse (D88).
    pub fn gradient(&self, ui: &mut Ui, glia: &mut Glia) {
        let mut switches = self.switches(glia);
        ui.horizontal(|ui| {
            ui.weak(RichText::new("The whole gradient In Synapse").small());
            let state = if glia.in_synapse(FIELD_GRADIENT) {
                "has rows"
            } else {
                "has no rows"
            };
            let tip = format!("The whole gradient: {state} in the Synapse (click to switch)");
            switches.show_saying(ui, FIELD_GRADIENT, &tip);
        });
        flip(glia, &switches);
        let gradient = &mut glia.gradient;
        let line = |ui: &mut Ui, name: &str, value: &mut f64, numbers: Numbers| {
            ui.horizontal(|ui| {
                ui.label(name);
                number_box::show(ui, self.id.with(("gradient", name)), value, &numbers, None);
            });
        };
        line(
            ui,
            "Amount",
            &mut gradient.amount,
            numbers(FIELD_GRADIENT_AMOUNT),
        );
        gradient_bar::show(ui, self.id.with("gradient_bar"), gradient, Editing::Glia);
        ui.horizontal(|ui| {
            ui.label("Type");
            let id = self.id.with("gradient_type");
            let picked = type_buttons(ui, id, gradient.kind.option_name());
            if let Some(kind) = picked.and_then(GradientKind::from_option) {
                gradient.kind = kind;
            }
        });
        line(
            ui,
            "Angle",
            &mut gradient.angle,
            numbers(FIELD_GRADIENT_ANGLE),
        );
        let note = "Laid over each Engram, words too, and over an outline that is \"same as fill\". \
                    Click the bar to add a stop, drag a stop to move it, drag it down to remove it, \
                    click it to pick its colour. Angle in degrees (0 right, 90 down); Radial has no \
                    use for it. Amount 0 is off, 100% the full gradient. In a chain of Synapses the \
                    Glia nearest the NeuroNode counts.";
        ui.add(egui::Label::new(RichText::new(note).small().weak()).wrap());
    }

    /// The lines of `fields` in the group `section`, with its In Synapse column and `note` under it.
    fn group(&self, ui: &mut Ui, glia: &mut Glia, section: Section, fields: &[&str], note: &str) {
        let mut switches = self.switches(glia);
        egui::Grid::new(self.id.with(section))
            .num_columns(3)
            .show(ui, |ui| {
                ui.label("");
                ui.label("");
                ui.weak(RichText::new("In Synapse").small());
                ui.end_row();
                for field in fields {
                    self.line(ui, &mut switches, glia, field);
                }
            });
        flip(glia, &switches);
        ui.add(egui::Label::new(RichText::new(note).small().weak()).wrap());
    }

    fn switches(&self, glia: &Glia) -> Switches {
        Switches::new(
            self.id.with("in_synapse"),
            glia.properties_in_synapse().map(str::to_owned),
        )
    }

    /// The line of the property `field`: its name, its box and its switch.
    fn line(&self, ui: &mut Ui, switches: &mut Switches, glia: &mut Glia, field: &str) {
        ui.horizontal(|ui| {
            if SECOND_VALUES.contains(&field) {
                ui.add_space(SECOND_INDENT);
            }
            ui.label(label(field));
        });
        ui.horizontal(|ui| {
            if field == FIELD_GLOW_COLOUR {
                glow_colour(ui, self.id.with("glow_as_drawn"), &mut glia.glow_colour);
            } else if let Some(value) = glia.value_mut(field) {
                number_box::show(ui, self.id.with(field), value, &numbers(field), None);
            } else if let Some(colour) = glia.colour_mut(field) {
                colour_picker::button(ui, colour, alpha(field));
            }
            if IN_PIXELS.contains(&field) {
                ui.weak(RichText::new("px").small());
            }
        });
        switches.end_row(ui, field);
    }
}

/// The glow's colour: that of what is drawn until one is picked, and again with "as Engram" (D88).
fn glow_colour(ui: &mut Ui, back: Id, colour: &mut Option<Rgba>) {
    let Some(own) = colour else {
        let mut picked = Rgba::WHITE;
        if colour_picker::button(ui, &mut picked, Alpha::Picked) {
            *colour = Some(picked);
        }
        ui.weak(RichText::new("as Engram").small())
            .on_hover_text("The glow has the colour of what is drawn. Pick one to change that.");
        return;
    };
    colour_picker::button(ui, own, Alpha::Picked);
    let button = ui.small_button("as Engram");
    // WHY: an id of its own, so it stays the same whatever is drawn before it.
    let clicked = ui.interact(button.rect, back, Sense::click());
    if clicked
        .on_hover_text("Give the glow the colour of what is drawn")
        .clicked()
    {
        *colour = None;
    }
}

/// Where the alpha of the colour `field` of a Synapse's row is set: a glow's has no box of its own, nor
/// has the inner one's.
pub fn alpha(field: &str) -> Alpha {
    if matches!(field, FIELD_GLOW_COLOUR | FIELD_INNER_GLOW_COLOUR) {
        Alpha::Picked
    } else {
        Alpha::OwnBox
    }
}

/// Turns the switch that was clicked, if one was.
fn flip(glia: &mut Glia, switches: &Switches) {
    if let Some(name) = switches.flipped() {
        glia.set_in_synapse(name, !glia.in_synapse(name));
    }
}

/// The two types of a gradient, a button each and the one it is `now` lit. Returns the one clicked.
pub fn type_buttons(ui: &mut Ui, id: Id, now: &str) -> Option<&'static str> {
    let mut picked = None;
    for option in GradientKind::OPTIONS {
        let button = ui.selectable_label(option == now, option);
        // WHY: an id of its own, so it stays the same whatever is drawn before it.
        let clicked = ui.interact(button.rect, id.with(option), Sense::click());
        if clicked.clicked() {
            picked = Some(option);
        }
    }
    picked
}

/// Whether a switch of `section` is on, which its title says while it is folded.
pub fn has_rows(glia: &Glia, section: Section) -> bool {
    match section {
        Section::Glow => GLOW.iter().any(|field| glia.in_synapse(field)),
        Section::Blending => BLENDING.iter().any(|field| glia.in_synapse(field)),
        Section::InnerGlow => INNER_GLOW.iter().any(|field| glia.in_synapse(field)),
        Section::Shadow => SHADOW.iter().any(|field| glia.in_synapse(field)),
        Section::Blur => BLUR.iter().any(|field| glia.in_synapse(field)),
        Section::Gradient => glia.in_synapse(FIELD_GRADIENT),
        _ => false,
    }
}

/// The numbers the box of the Glia property `field` takes: an offset or a size in pixels, an angle in degrees, or
/// else a percentage.
pub fn numbers(field: &str) -> Numbers {
    debug_assert!(is_glia_property(field), "{field}");
    if let Some(GradientProperty::Place(_)) = GradientProperty::named(field) {
        return Numbers::percent(0.01..=0.99);
    }
    match field {
        FIELD_GLOW | FIELD_INNER_GLOW => Numbers::percent(GLOW_AMOUNTS),
        FIELD_GRADIENT_ANGLE => Numbers::within(-360.0..=360.0),
        FIELD_SHADOW_X | FIELD_SHADOW_Y => Numbers::within(-FURTHEST..=FURTHEST),
        _ if IN_PIXELS.contains(&field) => Numbers::within(SOFT_SIZES),
        _ => Numbers::percent(0.0..=1.0),
    }
}

/// What the line of the Glia property `field` is called on its node, in its group: "Offset X".
pub fn label(field: &str) -> String {
    if let Some(part) = GradientProperty::named(field) {
        return gradient_label(part);
    }
    match field {
        FIELD_GLOW | FIELD_INNER_GLOW | FIELD_BLUR => "Amount",
        FIELD_GLOW_SIZE | FIELD_INNER_GLOW_SIZE => "Size",
        FIELD_EDGE_FADE => "Edge fade",
        FIELD_SHADOW_BLUR => "Blur",
        FIELD_SHADOW_ALPHA => "Alpha",
        FIELD_SHADOW_X => "Offset X",
        FIELD_SHADOW_Y => "Offset Y",
        FIELD_GLOW_COLOUR | FIELD_INNER_GLOW_COLOUR | FIELD_SHADOW_COLOUR => "Colour",
        _ => field,
    }
    .to_owned()
}

fn gradient_label(part: GradientProperty) -> String {
    match part {
        GradientProperty::Amount => "Amount".to_owned(),
        GradientProperty::Kind => "Type".to_owned(),
        GradientProperty::Angle => "Angle".to_owned(),
        GradientProperty::Colour(StopAt::Start) => "Start colour".to_owned(),
        GradientProperty::Colour(StopAt::End) => "End colour".to_owned(),
        GradientProperty::Colour(StopAt::Middle(number)) => format!("Stop {number} colour"),
        GradientProperty::Place(number) => format!("Stop {number} place"),
    }
}

/// What the row of the Glia property `field` is called on a Synapse, where no group says what it is
/// for: "Shadow X".
pub fn row_label(field: &str) -> String {
    if let Some(part) = GradientProperty::named(field) {
        return format!("Gradient {}", gradient_label(part).to_lowercase());
    }
    match field {
        FIELD_GLOW_COLOUR => "Glow colour",
        FIELD_GLOW_SIZE => "Glow size",
        FIELD_EDGE_FADE => "Edge fade",
        FIELD_INNER_GLOW => "Inner glow",
        FIELD_INNER_GLOW_COLOUR => "Inner glow colour",
        FIELD_INNER_GLOW_SIZE => "Inner glow size",
        FIELD_SHADOW_BLUR => "Shadow blur",
        FIELD_SHADOW_ALPHA => "Shadow alpha",
        FIELD_SHADOW_X => "Shadow X",
        FIELD_SHADOW_Y => "Shadow Y",
        FIELD_SHADOW_COLOUR => "Shadow colour",
        _ => field,
    }
    .to_owned()
}

/// The ids of the parts of `glia`'s rows in `place`: the box of `field` and its In Synapse switch.
#[cfg(test)]
pub mod ids {
    use super::*;

    pub fn number(glia: &Glia, place: Place, field: &str) -> Id {
        GliaRows::new(glia, place).id.with(field)
    }

    pub fn switch(glia: &Glia, place: Place, field: &str) -> Id {
        GliaRows::new(glia, place).id.with("in_synapse").with(field)
    }

    pub fn glow_as_drawn(glia: &Glia, place: Place) -> Id {
        GliaRows::new(glia, place).id.with("glow_as_drawn")
    }

    /// The gradient's box called `name`: Amount or Angle.
    pub fn gradient_number(glia: &Glia, place: Place, name: &str) -> Id {
        GliaRows::new(glia, place).id.with(("gradient", name))
    }

    pub fn gradient_bar(glia: &Glia, place: Place) -> Id {
        GliaRows::new(glia, place).id.with("gradient_bar")
    }
}
