//! The size and place a Synapse draws in (D108): its area, which the Vizlet holds and nothing it draws goes past.

use serde::{Deserialize, Serialize};

use crate::Units;

/// The names formulas give a Synapse's size and place.
pub const FIELD_SYNAPSE_WIDTH: &str = "SynapseWidth";
pub const FIELD_SYNAPSE_HEIGHT: &str = "SynapseHeight";
pub const FIELD_SYNAPSE_X: &str = "SynapseX";
pub const FIELD_SYNAPSE_Y: &str = "SynapseY";

/// All of them, in the order they are shown.
pub const AREA_PROPERTIES: [&str; 4] = [
    FIELD_SYNAPSE_WIDTH,
    FIELD_SYNAPSE_HEIGHT,
    FIELD_SYNAPSE_X,
    FIELD_SYNAPSE_Y,
];

/// How large a Synapse is and where in its Vizlet. The numbers are kept as they were set: a Vizlet too small for
/// them only draws them smaller or moved in.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Area {
    /// With Fit, 1 is as wide as the Vizlet.
    pub width: Length,
    /// With Fit, 1 is as high as the Vizlet.
    pub height: Length,
    /// Where the anchor is, from the middle of the Vizlet to the right.
    pub x: Length,
    /// Where the anchor is, from the middle of the Vizlet down.
    pub y: Length,
    pub anchor: Anchor,
}

/// A number and what it is counted in.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Length {
    pub value: f64,
    pub units: Units,
}

/// The point of a Synapse that its X and Y place: −1 is its left or top edge, 0 its middle, 1 its right or bottom
/// edge.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anchor {
    pub x: i8,
    pub y: i8,
}

impl Default for Area {
    /// The whole Vizlet.
    fn default() -> Area {
        let fit = |value| Length {
            value,
            units: Units::Fit,
        };
        Area {
            width: fit(1.0),
            height: fit(1.0),
            x: fit(0.0),
            y: fit(0.0),
            anchor: Anchor::default(),
        }
    }
}

impl Area {
    /// The one of [`AREA_PROPERTIES`] called `name`.
    pub fn length(&self, name: &str) -> Option<Length> {
        Some(match name {
            FIELD_SYNAPSE_WIDTH => self.width,
            FIELD_SYNAPSE_HEIGHT => self.height,
            FIELD_SYNAPSE_X => self.x,
            FIELD_SYNAPSE_Y => self.y,
            _ => return None,
        })
    }

    pub fn length_mut(&mut self, name: &str) -> Option<&mut Length> {
        Some(match name {
            FIELD_SYNAPSE_WIDTH => &mut self.width,
            FIELD_SYNAPSE_HEIGHT => &mut self.height,
            FIELD_SYNAPSE_X => &mut self.x,
            FIELD_SYNAPSE_Y => &mut self.y,
            _ => return None,
        })
    }

    /// Gives the one called `name` its other units, and the number that is the same there; `unit` is how many pixels
    /// 1 is in Fit.
    pub fn switch_units(&mut self, name: &str, unit: f64) {
        if let Some(length) = self.length_mut(name) {
            length.value = length.units.converted(length.value, unit);
            length.units = length.units.switched();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_one_is_the_whole_vizlet_and_its_units_switch_without_changing_it() {
        let mut area = Area::default();
        area.switch_units(FIELD_SYNAPSE_WIDTH, 600.0);
        area.switch_units(FIELD_SYNAPSE_X, 300.0);
        let pixels = |value| Length {
            value,
            units: Units::Pixels,
        };
        assert_eq!((area.width, area.x), (pixels(600.0), pixels(0.0)));
        assert_eq!((area.height, area.y), {
            let whole = Area::default();
            (whole.height, whole.y)
        });
        area.width.value = 150.0;
        area.switch_units(FIELD_SYNAPSE_WIDTH, 600.0);
        assert_eq!(area.width.value, 0.25);
        area.switch_units("PositionX", 600.0);
        assert_eq!(area.length("PositionX"), None);
    }
}
