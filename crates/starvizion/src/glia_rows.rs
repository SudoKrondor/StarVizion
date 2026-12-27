//! The rows a Glia's own values are edited in (D70): its groups OPACITY AND BLENDING, with Opacity
//! only (slice 15a), and DROP SHADOW (slice 15b). Its node on the graph and the Selected Node panel
//! both draw these. Each edits the Glia it is given in place.
//!
//! An effect's line always shows its value, grey until its In Synapse switch is on, which is what
//! turns it on, so the node never changes length. An effect's other values are grey, and their
//! switches too, until it is on. A Synapse's rows show the same values, in the same boxes
//! ([`numbers`]).

use eframe::egui::{self, Id, RichText, Ui};
use starvizion_model::{
    FIELD_OPACITY, FIELD_SHADOW_ALPHA, FIELD_SHADOW_COLOUR, FIELD_SHADOW_X, FIELD_SHADOW_Y,
    GLIA_PROPERTIES, Glia, Section, glia_effect_of_second,
};

use crate::colour_picker::{self, Alpha};
use crate::engram_rows::{Place, Switches};
use crate::number_box::{self, Numbers};

const BLENDING: [&str; 1] = [FIELD_OPACITY];
const SHADOW: [&str; 4] = [
    FIELD_SHADOW_ALPHA,
    FIELD_SHADOW_X,
    FIELD_SHADOW_Y,
    FIELD_SHADOW_COLOUR,
];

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

    /// How see-through the drawing is.
    pub fn blending(&self, ui: &mut Ui, glia: &mut Glia) {
        let note = "In Synapse turns it on. A drawing on another Synapse with a Glia gets both.";
        self.group(ui, glia, Section::Blending, &BLENDING, note);
    }

    /// The drop shadow: how dark, how far it falls and its colour.
    pub fn shadow(&self, ui: &mut Ui, glia: &mut Glia) {
        let note = "A copy behind the drawing, offset in pixels (Y down). Alpha turns it on; the \
                    nearest Glia's shadow counts.";
        self.group(ui, glia, Section::Shadow, &SHADOW, note);
    }

    /// The lines of `fields` in the group `section`, with its In Synapse column and `note` under it.
    fn group(&self, ui: &mut Ui, glia: &mut Glia, section: Section, fields: &[&str], note: &str) {
        let mut switches = Switches::new(
            self.id.with("in_synapse"),
            glia.properties_in_synapse().map(str::to_owned),
        );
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
        if let Some(name) = switches.flipped() {
            glia.set_in_synapse(name, !glia.in_synapse(name));
        }
        ui.add(egui::Label::new(RichText::new(note).small().weak()).wrap());
    }

    /// The line of the property `field`: its name, its box, grey while its effect is off, and its
    /// switch, which an effect's second value has only while the effect is on.
    fn line(&self, ui: &mut Ui, switches: &mut Switches, glia: &mut Glia, field: &str) {
        let effect = glia_effect_of_second(field).unwrap_or(field);
        let on = glia.in_synapse(effect);
        let indent = if effect == field { 0.0 } else { SECOND_INDENT };
        ui.horizontal(|ui| {
            ui.add_space(indent);
            ui.add_enabled(on, egui::Label::new(label(field)));
        });
        ui.horizontal(|ui| {
            ui.add_enabled_ui(on, |ui| {
                if let Some(value) = glia.value_mut(field) {
                    number_box::show(ui, self.id.with(field), value, &numbers(field), None);
                } else if let Some(colour) = glia.colour_mut(field) {
                    colour_picker::button(ui, colour, Alpha::OwnBox);
                }
            });
            if matches!(field, FIELD_SHADOW_X | FIELD_SHADOW_Y) {
                ui.weak(RichText::new("px").small());
            }
        });
        let tip = match (glia.in_synapse(field), glia.can_switch(field)) {
            (_, false) => format!("Switch {} on first", label(effect)),
            (true, true) if effect == field => {
                "On: it works, and it is a row in the Synapse (click to switch)".to_owned()
            }
            (false, true) if effect == field => "Off (click to switch)".to_owned(),
            (true, true) => "A row in the Synapse (click to switch)".to_owned(),
            (false, true) => "Not a row in the Synapse (click to switch)".to_owned(),
        };
        switches.end_row_if(ui, field, glia.can_switch(field), &tip);
    }
}

/// Whether a switch of `section` is on, which its title says while it is folded.
pub fn has_rows(glia: &Glia, section: Section) -> bool {
    match section {
        Section::Blending => BLENDING.iter().any(|field| glia.in_synapse(field)),
        Section::Shadow => SHADOW.iter().any(|field| glia.in_synapse(field)),
        _ => false,
    }
}

/// The numbers the box of the Glia property `field` takes: an offset in pixels, or else a
/// percentage.
pub fn numbers(field: &str) -> Numbers {
    debug_assert!(GLIA_PROPERTIES.contains(&field), "{field}");
    match field {
        FIELD_SHADOW_X | FIELD_SHADOW_Y => Numbers::within(-FURTHEST..=FURTHEST),
        _ => Numbers::percent(0.0..=1.0),
    }
}

/// What the line of the Glia property `field` is called on its node, in its group: "Offset X".
pub fn label(field: &str) -> String {
    match field {
        FIELD_SHADOW_ALPHA => "Alpha",
        FIELD_SHADOW_X => "Offset X",
        FIELD_SHADOW_Y => "Offset Y",
        FIELD_SHADOW_COLOUR => "Colour",
        _ => field,
    }
    .to_owned()
}

/// What the row of the Glia property `field` is called on a Synapse, where no group says what it is
/// for: "Shadow X".
pub fn row_label(field: &str) -> String {
    match field {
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
}
