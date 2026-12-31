//! The rows of a Synapse's own size and place (D108): what their boxes take, what is done on them, and the nine dots
//! of the Anchor. The Synapse's node and the Selected Node panel both draw these.
//!
//! The number of a row is on the Synapse itself, so changing it there is no value "only here", as one of a Kinesis
//! or a Glia is.

use eframe::egui::{Id, RichText, Ui};
use starvizion_model::{
    AREA_PROPERTIES, Anchor, Area, FIELD_SYNAPSE_HEIGHT, FIELD_SYNAPSE_WIDTH, FIELD_SYNAPSE_Y,
    Synapse, Units,
};
use starvizion_starcalc::VizletSize;

use crate::kinesis_rows;
use crate::number_box::Numbers;
use crate::synapse_rows::{axis_label, with_numbers_changed};

/// The most pixels a size is set to, as a position in pixels (`kinesis_rows.rs`).
const LONGEST: f64 = 10_000.0;

const ANCHOR_HELP: &str = "Which point of the Synapse its X and Y place. That point stays where it is when the size \
                           changes, until the Synapse reaches the Vizlet's edge.";

/// Whether `field` is one of a Synapse's own size and place.
pub fn is_area(field: &str) -> bool {
    AREA_PROPERTIES.contains(&field)
}

fn is_size(field: &str) -> bool {
    matches!(field, FIELD_SYNAPSE_WIDTH | FIELD_SYNAPSE_HEIGHT)
}

/// The numbers the box of `field` takes in `units`.
pub fn numbers(field: &str, units: Units) -> Numbers {
    match units {
        Units::Fit if is_size(field) => Numbers::percent(0.0..=1.0),
        Units::Pixels if is_size(field) => Numbers::within(0.0..=LONGEST),
        _ => kinesis_rows::numbers(starvizion_model::FIELD_POSITION_X, Some(units)),
    }
}

/// How far a Signal may take a size, in either of its units.
pub fn amounts() -> Numbers {
    Numbers::within(0.0..=LONGEST)
}

/// How many pixels 1 is in Fit, in a Vizlet of `size`: all of its width or height for a size, and half for a place,
/// from the middle to the edge.
pub fn fit_pixels(field: &str, size: VizletSize) -> f64 {
    let whole = match field {
        FIELD_SYNAPSE_HEIGHT | FIELD_SYNAPSE_Y => size.height,
        _ => size.width,
    };
    if is_size(field) { whole } else { whole / 2.0 }
}

/// What the row of `field` is called: "Synapse Width", "Synapse X".
pub fn label(field: &str) -> String {
    match field {
        FIELD_SYNAPSE_WIDTH => "Synapse Width".to_owned(),
        FIELD_SYNAPSE_HEIGHT => "Synapse Height".to_owned(),
        _ => axis_label(field),
    }
}

/// Whether `synapse` still draws in all of its Vizlet: no number, unit, anchor or formula of its size and place was
/// changed.
pub fn is_whole_vizlet(synapse: &Synapse) -> bool {
    let is_driven = |field: &&str| synapse.slots.formula(field).is_some();
    synapse.area == Area::default() && !AREA_PROPERTIES.iter().any(is_driven)
}

/// Sets the number of `field` on the Synapse.
pub fn set_number(synapse: &mut Synapse, field: &str, value: f64) {
    if let Some(length) = synapse.area.length_mut(field) {
        length.value = value;
    }
}

/// Gives `field` its other units, so that the Synapse stays as it is in a Vizlet of `size`: its number, one typed as
/// its formula, and those StarVizion wrote for a Signal. Any other formula stays as it was typed.
pub fn switch_units(synapse: &mut Synapse, field: &str, size: VizletSize) {
    let Some(units) = synapse.area.length(field).map(|length| length.units) else {
        return;
    };
    let unit = fit_pixels(field, size);
    let change = |number| units.converted(number, unit);
    if let Some(formula) = with_numbers_changed(synapse, field, change) {
        synapse.slots.set_formula(field, Some(&formula));
    }
    synapse.area.switch_units(field, unit);
}

/// The nine dots of the Anchor, and what it is. Returns the one clicked.
pub fn anchor(ui: &mut Ui, id: Id, now: Anchor) -> Option<Anchor> {
    ui.horizontal(|ui| {
        let lit = (f64::from(now.x), f64::from(now.y));
        let picked = kinesis_rows::nine_dots(ui, id, lit, ANCHOR_HELP);
        ui.vertical(|ui| {
            ui.label(RichText::new("Anchor").small());
            ui.weak(RichText::new("The point that X and Y place.").small());
        });
        // WHY: the cast cannot lose anything, as a dot is at -1, 0 or 1.
        picked.map(|(x, y)| Anchor {
            x: x as i8,
            y: y as i8,
        })
    })
    .inner
}

#[cfg(test)]
mod tests {
    use starvizion_model::FIELD_SYNAPSE_X;

    use super::*;

    const VIZLET: VizletSize = VizletSize {
        width: 600.0,
        height: 300.0,
    };

    #[test]
    fn it_is_the_whole_vizlet_until_a_number_the_anchor_or_a_formula_says_otherwise() {
        let new = Synapse::new("Chat");
        assert!(is_whole_vizlet(&new));
        let mut narrow = new.clone();
        set_number(&mut narrow, FIELD_SYNAPSE_WIDTH, 0.5);
        let mut anchored = new.clone();
        anchored.area.anchor = Anchor { x: -1, y: 1 };
        let mut driven = new;
        driven.slots.set_formula(FIELD_SYNAPSE_WIDTH, Some("0"));
        for changed in [narrow, anchored, driven] {
            assert!(!is_whole_vizlet(&changed));
        }
    }

    #[test]
    fn other_units_change_the_number_and_one_typed_as_a_formula() {
        let mut synapse = Synapse::new("Chat");
        switch_units(&mut synapse, FIELD_SYNAPSE_HEIGHT, VIZLET);
        let height = synapse.area.height;
        assert_eq!((height.value, height.units), (300.0, Units::Pixels));

        synapse.slots.set_formula(FIELD_SYNAPSE_X, Some("0.5"));
        switch_units(&mut synapse, FIELD_SYNAPSE_X, VIZLET);
        assert_eq!(synapse.slots.formula(FIELD_SYNAPSE_X), Some("150"));
        (synapse.slots).set_formula(FIELD_SYNAPSE_X, Some("sin(time)"));
        switch_units(&mut synapse, FIELD_SYNAPSE_X, VIZLET);
        assert_eq!(synapse.slots.formula(FIELD_SYNAPSE_X), Some("sin(time)"));
        assert_eq!(synapse.area.x.units, Units::Fit);
    }
}
