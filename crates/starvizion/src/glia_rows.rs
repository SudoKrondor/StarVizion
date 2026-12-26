//! The rows a Glia's own numbers are edited in (D70): for now its group OPACITY AND BLENDING, with
//! Opacity only (slice 15a). Its node on the graph and the Selected Node panel both draw these. Each
//! edits the Glia it is given in place.
//!
//! An effect's line always shows its value, grey until its In Synapse switch is on, which is what
//! turns it on, so the node never changes length. A Synapse's rows show the same numbers, in the
//! same boxes ([`numbers`]).

use eframe::egui::{self, Id, RichText, Ui};
use starvizion_model::{FIELD_OPACITY, GLIA_PROPERTIES, Glia, Section};

use crate::engram_rows::{Place, Switches};
use crate::number_box::{self, Numbers};

const BLENDING: [&str; 1] = [FIELD_OPACITY];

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
        let mut switches = Switches::new(
            self.id.with("in_synapse"),
            glia.properties_in_synapse().map(str::to_owned),
        );
        egui::Grid::new(self.id.with(Section::Blending))
            .num_columns(3)
            .show(ui, |ui| {
                ui.label("");
                ui.label("");
                ui.weak(RichText::new("In Synapse").small());
                ui.end_row();
                for field in BLENDING {
                    self.line(ui, &mut switches, glia, field);
                }
            });
        if let Some(name) = switches.flipped() {
            glia.set_in_synapse(name, !glia.in_synapse(name));
        }
        let note = "In Synapse turns it on. A drawing on another Synapse with a Glia gets both.";
        ui.add(egui::Label::new(RichText::new(note).small().weak()).wrap());
    }

    /// The line of the effect `field`: its name, its box, grey while it is off, and its switch.
    fn line(&self, ui: &mut Ui, switches: &mut Switches, glia: &mut Glia, field: &str) {
        let on = glia.in_synapse(field);
        ui.add_enabled(on, egui::Label::new(label(field)));
        ui.horizontal(|ui| {
            ui.add_enabled_ui(on, |ui| {
                if let Some(value) = glia.value_mut(field) {
                    number_box::show(ui, self.id.with(field), value, &numbers(field), None);
                }
            });
        });
        let tip = if on {
            "On: it works, and it is a row in the Synapse (click to switch)"
        } else {
            "Off (click to switch)"
        };
        switches.end_row_saying(ui, field, tip);
    }
}

/// Whether a switch of `section` is on, which its title says while it is folded.
pub fn has_rows(glia: &Glia, section: Section) -> bool {
    match section {
        Section::Blending => BLENDING.iter().any(|field| glia.in_synapse(field)),
        _ => false,
    }
}

/// The numbers the box of the Glia property `field` takes.
pub fn numbers(field: &str) -> Numbers {
    debug_assert!(GLIA_PROPERTIES.contains(&field), "{field}");
    Numbers::percent(0.0..=1.0)
}

/// What the line of the Glia property `field` is called.
pub fn label(field: &str) -> String {
    field.to_owned()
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
