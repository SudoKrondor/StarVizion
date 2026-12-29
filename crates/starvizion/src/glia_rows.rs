//! The rows a Glia's own values are edited in (D70), group by group as [`GLIA_GROUPS`] orders them (D89).
//! Its node on the graph and the Selected Node panel both draw these. Each edits the Glia it is given in
//! place.
//!
//! An effect works by its value, 0 being off (100% for Opacity), and is never grey (D88). An In
//! Synapse switch only makes a value a row in the Synapse, which shows it in the same box
//! ([`numbers`]).

use std::ops::RangeInclusive;

use eframe::egui::{self, Id, RichText, Sense, Ui};
use starvizion_model::{
    BlendMode, FIELD_BLEND_MODE, FIELD_BLUR, FIELD_EDGE_FADE, FIELD_GRADIENT,
    FIELD_GRADIENT_AMOUNT, FIELD_GRADIENT_ANGLE, FIELD_INNER_GLOW, FIELD_INNER_GLOW_COLOUR,
    FIELD_INNER_GLOW_SIZE, FIELD_OUTER_GLOW, FIELD_OUTER_GLOW_COLOUR, FIELD_OUTER_GLOW_SIZE,
    FIELD_PULSE_AMOUNT, FIELD_PULSE_SPEED, FIELD_SHADOW_ALPHA, FIELD_SHADOW_BLUR,
    FIELD_SHADOW_COLOUR, FIELD_SHADOW_X, FIELD_SHADOW_Y, FIELD_TINT_AMOUNT, FIELD_TINT_COLOUR,
    GLIA_GROUPS, Glia, GradientKind, GradientOver, GradientProperty, Rgba, Section, StopAt,
    is_glia_property,
};

use crate::colour_picker::{self, Alpha};
use crate::engram_rows::{Place, Switches};
use crate::gradient_bar::{self, Editing};
use crate::number_box::{self, Numbers};

/// The lines of an effect's second values, set in under it.
const SECOND_VALUES: [&str; 10] = [
    FIELD_OUTER_GLOW_COLOUR,
    FIELD_OUTER_GLOW_SIZE,
    FIELD_INNER_GLOW_COLOUR,
    FIELD_INNER_GLOW_SIZE,
    FIELD_SHADOW_X,
    FIELD_SHADOW_Y,
    FIELD_SHADOW_BLUR,
    FIELD_SHADOW_COLOUR,
    FIELD_TINT_COLOUR,
    FIELD_PULSE_SPEED,
];

/// The values in logical pixels, which say so after their box.
const IN_PIXELS: [&str; 7] = [
    FIELD_OUTER_GLOW_SIZE,
    FIELD_EDGE_FADE,
    FIELD_INNER_GLOW_SIZE,
    FIELD_SHADOW_X,
    FIELD_SHADOW_Y,
    FIELD_SHADOW_BLUR,
    FIELD_BLUR,
];

/// How strong a glow may be, also the inner one: a true percentage (Alan, D89).
pub const GLOW_AMOUNTS: RangeInclusive<f64> = 0.0..=1.0;
/// How far a glow, a fade or a blur may reach, in logical pixels.
pub const SOFT_SIZES: RangeInclusive<f64> = 0.0..=100.0;

/// How many times a second a drawing may pulse.
pub const PULSE_SPEEDS: RangeInclusive<f64> = 0.0..=10.0;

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

    /// Everything in `group`, one of [`GLIA_GROUPS`], under its title.
    pub fn group(&self, ui: &mut Ui, glia: &mut Glia, group: Section) {
        if group == Section::Gradient {
            self.gradient(ui, glia);
        } else {
            self.lines(ui, glia, group);
        }
    }

    /// The gradient over the drawing: how much of it, its stops, its type and its angle.
    /// One In Synapse switch hands all of it to the Synapse (D88).
    fn gradient(&self, ui: &mut Ui, glia: &mut Glia) {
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
            let picked =
                option_buttons(ui, id, &GradientKind::OPTIONS, gradient.kind.option_name());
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
        ui.horizontal(|ui| {
            ui.label("Stretch over");
            let id = self.id.with("gradient_over");
            let picked =
                option_buttons(ui, id, &GradientOver::OPTIONS, gradient.over.option_name());
            if let Some(over) = picked.and_then(GradientOver::from_option) {
                gradient.over = over;
            }
        });
        let note = "Laid over each Engram, words too, and over an outline that is \"same as fill\". \
                    Stretched over the Shape it moves, turns and grows with each; over the Vizlet it stays \
                    where it is, and each shows the part it is on top of. \
                    Click the bar to add a stop, drag a stop to move it, drag it down to remove it, \
                    click it to pick its colour. Angle in degrees (0 right, 90 down); Radial has no \
                    use for it. Amount 0 is off, 100% the full gradient. In a chain of Synapses the \
                    Glia nearest the NeuroNode counts.";
        ui.add(egui::Label::new(RichText::new(note).small().weak()).wrap());
    }

    /// A line for each property of `group`, with the In Synapse column and what the group does under it.
    fn lines(&self, ui: &mut Ui, glia: &mut Glia, group: Section) {
        let mut switches = self.switches(glia);
        egui::Grid::new(self.id.with(group))
            .num_columns(3)
            .show(ui, |ui| {
                ui.label("");
                ui.label("");
                ui.weak(RichText::new("In Synapse").small());
                ui.end_row();
                for field in properties_of(group) {
                    self.line(ui, &mut switches, glia, field);
                }
            });
        flip(glia, &switches);
        ui.add(egui::Label::new(RichText::new(explained(group)).small().weak()).wrap());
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
            if field == FIELD_OUTER_GLOW_COLOUR {
                outer_glow_colour(
                    ui,
                    self.id.with("glow_as_drawn"),
                    &mut glia.outer_glow_colour,
                );
            } else if field == FIELD_BLEND_MODE {
                blend_modes(ui, self.id.with(field), &mut glia.blend_mode);
            } else if let Some(value) = glia.value_mut(field) {
                number_box::show(ui, self.id.with(field), value, &numbers(field), None);
            } else if let Some(colour) = glia.colour_mut(field) {
                colour_picker::button(ui, colour, alpha(field));
            }
            if IN_PIXELS.contains(&field) {
                ui.weak(RichText::new("px").small());
            }
            if field == FIELD_PULSE_SPEED {
                ui.weak(RichText::new("per s").small());
            }
        });
        switches.end_row(ui, field);
    }
}

/// The properties of `group` with a switch of their own.
fn properties_of(group: Section) -> &'static [&'static str] {
    let mut groups = GLIA_GROUPS.into_iter();
    groups
        .find(|(own, _)| *own == group)
        .map_or(&[], |(_, properties)| properties)
}

/// What `group` does, said under its lines.
fn explained(group: Section) -> &'static str {
    match group {
        Section::Blending => {
            "100% is solid. In a chain of Synapses the opacities of their Glias multiply. The blend mode \
             mixes each Engram with what is behind it in this Vizlet, never with the game; in a chain \
             the Glia nearest the NeuroNode counts."
        }
        Section::OuterGlow => {
            "A soft light around the outside of each Engram and each letter; size in pixels. Amount 0 is \
             off, 100% the strongest. It is cut off at the window's edge. In a chain of Synapses the \
             Glia nearest the NeuroNode counts."
        }
        Section::InnerGlow => {
            "Light inside each Engram and each letter, from its edge or its outline inwards; size in \
             pixels. Amount 0 is off, 100% the strongest. A Line has no inside. In a chain of Synapses \
             the Glia nearest the NeuroNode counts."
        }
        Section::Shadow => {
            "A copy behind the drawing, offset in pixels (Y down). Alpha 0 is off. In a chain of \
             Synapses the Glia nearest the NeuroNode counts."
        }
        Section::Blur => {
            "Blurs the whole drawing, in pixels, but not its outer glow and its shadow. 0 is off. In a \
             chain of Synapses the Glia nearest the NeuroNode counts."
        }
        Section::EdgeFade => {
            "Softens the edges inwards, in pixels. 0 is off. In a chain of Synapses the Glia nearest \
             the NeuroNode counts."
        }
        Section::Tint => {
            "Moves every colour towards the tint's. Amount 0 is off, 100% all tint. In a chain of \
             Synapses the Glia nearest the NeuroNode counts."
        }
        Section::Pulse => {
            "Pulse fades the drawing out and back, Flicker at random. 0 is off, 100% goes all the way. \
             Take care: strong flicker and fast pulses can trigger seizures in people with \
             photosensitive epilepsy, viewers of a stream too. In a chain of Synapses the Glia nearest \
             the NeuroNode counts."
        }
        _ => "",
    }
}

/// The glow's colour: that of what is drawn until one is picked, and again with "as Engram" (D88).
fn outer_glow_colour(ui: &mut Ui, back: Id, colour: &mut Option<Rgba>) {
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
    if matches!(field, FIELD_OUTER_GLOW_COLOUR | FIELD_INNER_GLOW_COLOUR) {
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

/// The blend modes, two by two.
// WHY: as in the mockup: side by side they would make the whole node wider.
fn blend_modes(ui: &mut Ui, id: Id, mode: &mut BlendMode) {
    let now = mode.option_name();
    ui.vertical(|ui| {
        for pair in BlendMode::OPTIONS.chunks(2) {
            let picked = ui.horizontal(|ui| option_buttons(ui, id, pair, now)).inner;
            if let Some(picked) = picked.and_then(BlendMode::from_option) {
                *mode = picked;
            }
        }
    });
}

/// A button for each of `options` and the one it is `now` lit. Returns the one clicked.
pub fn option_buttons(
    ui: &mut Ui,
    id: Id,
    options: &[&'static str],
    now: &str,
) -> Option<&'static str> {
    let mut picked = None;
    for &option in options {
        let button = ui.selectable_label(option == now, option);
        // WHY: an id of its own, so it stays the same whatever is drawn before it.
        let clicked = ui.interact(button.rect, id.with(option), Sense::click());
        if clicked.clicked() {
            picked = Some(option);
        }
    }
    picked
}

/// Whether a switch of `group` is on, which its title says while it is folded.
pub fn has_rows(glia: &Glia, group: Section) -> bool {
    if group == Section::Gradient {
        return glia.in_synapse(FIELD_GRADIENT);
    }
    (properties_of(group).iter()).any(|field| glia.in_synapse(field))
}

/// The numbers the box of the Glia property `field` takes: an offset or a size in pixels, an angle in degrees, or
/// else a percentage.
pub fn numbers(field: &str) -> Numbers {
    debug_assert!(is_glia_property(field), "{field}");
    if let Some(GradientProperty::Place(_)) = GradientProperty::named(field) {
        return Numbers::percent(0.01..=0.99);
    }
    match field {
        FIELD_GRADIENT_ANGLE => Numbers::within(-360.0..=360.0),
        FIELD_PULSE_SPEED => Numbers {
            step: 0.05,
            ..Numbers::within(PULSE_SPEEDS)
        },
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
        FIELD_BLEND_MODE => "Blend mode",
        FIELD_OUTER_GLOW | FIELD_INNER_GLOW | FIELD_BLUR | FIELD_EDGE_FADE | FIELD_TINT_AMOUNT => {
            "Amount"
        }
        FIELD_PULSE_AMOUNT => "Pulse amount",
        FIELD_PULSE_SPEED => "Pulse speed",
        FIELD_OUTER_GLOW_SIZE | FIELD_INNER_GLOW_SIZE => "Size",
        FIELD_SHADOW_BLUR => "Blur",
        FIELD_SHADOW_ALPHA => "Alpha",
        FIELD_SHADOW_X => "Offset X",
        FIELD_SHADOW_Y => "Offset Y",
        FIELD_OUTER_GLOW_COLOUR
        | FIELD_INNER_GLOW_COLOUR
        | FIELD_SHADOW_COLOUR
        | FIELD_TINT_COLOUR => "Colour",
        _ => field,
    }
    .to_owned()
}

fn gradient_label(part: GradientProperty) -> String {
    match part {
        GradientProperty::Amount => "Amount".to_owned(),
        GradientProperty::Kind => "Type".to_owned(),
        GradientProperty::Angle => "Angle".to_owned(),
        GradientProperty::Over => "Stretch over".to_owned(),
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
        FIELD_OUTER_GLOW => "Outer glow",
        FIELD_OUTER_GLOW_COLOUR => "Outer glow colour",
        FIELD_OUTER_GLOW_SIZE => "Outer glow size",
        FIELD_EDGE_FADE => "Edge fade",
        FIELD_INNER_GLOW => "Inner glow",
        FIELD_INNER_GLOW_COLOUR => "Inner glow colour",
        FIELD_INNER_GLOW_SIZE => "Inner glow size",
        FIELD_SHADOW_BLUR => "Shadow blur",
        FIELD_SHADOW_ALPHA => "Shadow alpha",
        FIELD_SHADOW_X => "Shadow X",
        FIELD_SHADOW_Y => "Shadow Y",
        FIELD_SHADOW_COLOUR => "Shadow colour",
        FIELD_BLEND_MODE => "Blend mode",
        FIELD_TINT_AMOUNT => "Tint amount",
        FIELD_TINT_COLOUR => "Tint colour",
        FIELD_PULSE_AMOUNT => "Pulse amount",
        FIELD_PULSE_SPEED => "Pulse speed",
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

    /// The button of what the gradient is stretched over called `option`.
    pub fn gradient_over(glia: &Glia, place: Place, option: &'static str) -> Id {
        GliaRows::new(glia, place)
            .id
            .with("gradient_over")
            .with(option)
    }
}
