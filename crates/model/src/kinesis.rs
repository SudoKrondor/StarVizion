//! A Kinesis: where the drawings of a Synapse are, how they are turned and how big they are, the
//! point they turn and resize around, and the effects that bring them in and keep them moving
//! (D69). It plugs into Synapses only, one into each, and may be in several.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{KinesisId, engram::options};

/// The names formulas give a Kinesis's properties, as `kinesis.PositionX`.
pub const FIELD_POSITION_X: &str = "PositionX";
pub const FIELD_POSITION_Y: &str = "PositionY";
pub const FIELD_ROTATION: &str = "Rotation";
pub const FIELD_SCALE_X: &str = "ScaleX";
pub const FIELD_SCALE_Y: &str = "ScaleY";
pub const FIELD_PIVOT_X: &str = "PivotX";
pub const FIELD_PIVOT_Y: &str = "PivotY";
pub const FIELD_TYPEWRITER: &str = "Typewriter";
pub const FIELD_FADE_IN: &str = "FadeIn";
pub const FIELD_SLIDE_IN: &str = "SlideIn";
pub const FIELD_SLIDE_FROM: &str = "SlideFrom";
pub const FIELD_WAVE: &str = "Wave";
pub const FIELD_WAVE_SPEED: &str = "WaveSpeed";
pub const FIELD_SHAKE: &str = "Shake";
pub const FIELD_SCROLL_LONG: &str = "ScrollLong";

/// Every property of a Kinesis that a Synapse can change, in the order its node shows them. Leave
/// the same way is not one: it is only on or off, on the Kinesis (D88).
pub const KINESIS_PROPERTIES: [&str; 15] = [
    FIELD_POSITION_X,
    FIELD_POSITION_Y,
    FIELD_ROTATION,
    FIELD_SCALE_X,
    FIELD_SCALE_Y,
    FIELD_PIVOT_X,
    FIELD_PIVOT_Y,
    FIELD_TYPEWRITER,
    FIELD_FADE_IN,
    FIELD_SLIDE_IN,
    FIELD_SLIDE_FROM,
    FIELD_WAVE,
    FIELD_WAVE_SPEED,
    FIELD_SHAKE,
    FIELD_SCROLL_LONG,
];

/// One Kinesis. It belongs to one Vizlet (D77).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Kinesis {
    pub(crate) id: KinesisId,
    pub name: String,
    /// What 1 means in Position X, here and on every Synapse it is plugged into.
    pub x_units: Units,
    pub y_units: Units,
    /// Where the pivot is, right of the window's centre and below it.
    pub position_x: f64,
    pub position_y: f64,
    /// Degrees, clockwise, around the pivot.
    pub rotation: f64,
    /// How many times as big the drawing is, away from the pivot. Below 0 it is mirrored.
    pub scale_x: f64,
    pub scale_y: f64,
    /// The point the drawing is placed by, and turns and resizes around: −1 to 1 is the drawing's
    /// own box, 0 its centre. It may lie outside the box, as a needle's does.
    pub pivot_x: f64,
    pub pivot_y: f64,
    /// Letters a second a Text is typed at; 0 shows it at once. This and each effect below is off at
    /// 0, and works without its In Synapse switch (D88).
    pub typewriter: f64,
    /// Seconds a drawing takes to fade in.
    pub fade_in: f64,
    /// Seconds a drawing takes to slide in from outside the window.
    pub slide_in: f64,
    pub slide_from: SlideFrom,
    /// Whether a drawing leaves as it arrived.
    pub leave_same_way: bool,
    /// How far, in logical pixels, a drawing or each letter of a text goes up and down; 0 holds it
    /// still.
    pub wave: f64,
    /// Waves a second.
    pub wave_speed: f64,
    /// How far, in logical pixels, a drawing jumps about; 0 holds it still.
    pub shake: f64,
    /// Logical pixels a second a line of text too long for its window goes by at; 0 or less wraps
    /// it instead.
    pub scroll_long: f64,
    /// The properties whose In Synapse switch is on.
    pub(crate) in_synapse: BTreeSet<String>,
}

/// What 1 means in Position X or Y (D33; "Fit", D48).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Units {
    /// 1 is the window's edge, −1 the opposite edge, 0 the centre, each axis to its own edge.
    #[default]
    Fit,
    /// 1 is one logical pixel from the centre.
    Pixels,
}

/// The side of the window a drawing slides in from, and out to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlideFrom {
    #[default]
    Left,
    Right,
    Top,
    Bottom,
}

options!(SlideFrom {
    Left = "Left",
    Right = "Right",
    Top = "Top",
    Bottom = "Bottom",
});

impl Units {
    /// The other one.
    pub fn switched(self) -> Units {
        match self {
            Units::Fit => Units::Pixels,
            Units::Pixels => Units::Fit,
        }
    }

    /// The position that is `value` in these units, in the other ones; `half` is how many pixels
    /// it is from the window's centre to its edge. Rounded to what nobody can see, so the number
    /// stays short.
    pub fn converted(self, value: f64, half: f64) -> f64 {
        let (value, places) = match self {
            Units::Fit => (value * half, 100.0),
            Units::Pixels => (value / half, 1_000_000.0),
        };
        (value * places).round() / places
    }
}

impl Kinesis {
    /// A new Kinesis, which leaves a drawing as it is: every effect is at 0. A Synapse can change its Position X and Y.
    pub fn new(name: &str) -> Kinesis {
        Kinesis {
            id: KinesisId::generate(),
            name: name.to_owned(),
            x_units: Units::Fit,
            y_units: Units::Fit,
            position_x: 0.0,
            position_y: 0.0,
            rotation: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            pivot_x: 0.0,
            pivot_y: 0.0,
            typewriter: 0.0,
            fade_in: 0.0,
            slide_in: 0.0,
            slide_from: SlideFrom::Left,
            leave_same_way: false,
            wave: 0.0,
            wave_speed: 1.0,
            shake: 0.0,
            scroll_long: 0.0,
            in_synapse: [FIELD_POSITION_X, FIELD_POSITION_Y]
                .map(str::to_owned)
                .into(),
        }
    }

    pub fn id(&self) -> KinesisId {
        self.id
    }

    /// Puts its numbers and units back to how a new one starts. Its name, its switches and so
    /// what is wired onto its rows stay.
    pub fn reset(&mut self) {
        *self = Kinesis {
            id: self.id,
            in_synapse: std::mem::take(&mut self.in_synapse),
            ..Kinesis::new(&self.name)
        };
    }

    /// Whether it has a property called `name`: a number or an option.
    pub fn has(&self, name: &str) -> bool {
        KINESIS_PROPERTIES.contains(&name)
    }

    /// The option of the property called `name`, as formulas name it, if it is picked from a list.
    pub fn option(&self, name: &str) -> Option<&'static str> {
        (name == FIELD_SLIDE_FROM).then(|| self.slide_from.option_name())
    }

    /// Picks `option` for the property called `name`. Nothing happens for a property that is not
    /// picked from a list, or an option it does not have.
    pub fn set_option(&mut self, name: &str, option: &str) {
        if name == FIELD_SLIDE_FROM
            && let Some(from) = SlideFrom::from_option(option)
        {
            self.slide_from = from;
        }
    }

    /// The number of the property called `name`, as formulas read it, if it is a number.
    pub fn value(&self, name: &str) -> Option<f64> {
        Some(match name {
            FIELD_POSITION_X => self.position_x,
            FIELD_POSITION_Y => self.position_y,
            FIELD_ROTATION => self.rotation,
            FIELD_SCALE_X => self.scale_x,
            FIELD_SCALE_Y => self.scale_y,
            FIELD_PIVOT_X => self.pivot_x,
            FIELD_PIVOT_Y => self.pivot_y,
            FIELD_TYPEWRITER => self.typewriter,
            FIELD_FADE_IN => self.fade_in,
            FIELD_SLIDE_IN => self.slide_in,
            FIELD_WAVE => self.wave,
            FIELD_WAVE_SPEED => self.wave_speed,
            FIELD_SHAKE => self.shake,
            FIELD_SCROLL_LONG => self.scroll_long,
            _ => return None,
        })
    }

    /// The number of the property called `name`, to be changed.
    pub fn value_mut(&mut self, name: &str) -> Option<&mut f64> {
        Some(match name {
            FIELD_POSITION_X => &mut self.position_x,
            FIELD_POSITION_Y => &mut self.position_y,
            FIELD_ROTATION => &mut self.rotation,
            FIELD_SCALE_X => &mut self.scale_x,
            FIELD_SCALE_Y => &mut self.scale_y,
            FIELD_PIVOT_X => &mut self.pivot_x,
            FIELD_PIVOT_Y => &mut self.pivot_y,
            FIELD_TYPEWRITER => &mut self.typewriter,
            FIELD_FADE_IN => &mut self.fade_in,
            FIELD_SLIDE_IN => &mut self.slide_in,
            FIELD_WAVE => &mut self.wave,
            FIELD_WAVE_SPEED => &mut self.wave_speed,
            FIELD_SHAKE => &mut self.shake,
            FIELD_SCROLL_LONG => &mut self.scroll_long,
            _ => return None,
        })
    }

    /// The units of Position X or Y; `None` for any other property.
    pub fn units(&self, name: &str) -> Option<Units> {
        match name {
            FIELD_POSITION_X => Some(self.x_units),
            FIELD_POSITION_Y => Some(self.y_units),
            _ => None,
        }
    }

    /// Gives Position X or Y its other units, and the number that keeps the drawing where it is
    /// in a window with `half` pixels from its centre to its edge that way. Nothing happens for
    /// any other property.
    pub fn switch_units(&mut self, name: &str, half: f64) {
        let (units, value) = match name {
            FIELD_POSITION_X => (&mut self.x_units, &mut self.position_x),
            FIELD_POSITION_Y => (&mut self.y_units, &mut self.position_y),
            _ => return,
        };
        *value = units.converted(*value, half);
        *units = units.switched();
    }

    /// Whether the In Synapse switch of the property called `name` is on: the Synapses it is
    /// plugged into have a row for it, and may change it.
    pub fn in_synapse(&self, name: &str) -> bool {
        self.in_synapse.contains(name)
    }

    /// The properties whose In Synapse switch is on.
    pub fn properties_in_synapse(&self) -> impl Iterator<Item = &str> {
        self.in_synapse.iter().map(String::as_str)
    }

    /// Turns the In Synapse switch of the property called `name` on or off. Nothing happens for
    /// a property it does not have.
    pub fn set_in_synapse(&mut self, name: &str, on: bool) {
        if !on {
            self.in_synapse.remove(name);
        } else if self.has(name) {
            self.in_synapse.insert(name.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_kinesis_leaves_a_drawing_as_it_is_and_has_its_position_in_the_synapse() {
        let kinesis = Kinesis::new("Move");
        let values: Vec<f64> = (KINESIS_PROPERTIES.into_iter())
            .filter_map(|name| kinesis.value(name))
            .collect();
        let effects = [0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        assert_eq!(values[..7], [0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0]);
        assert_eq!(values[7..], effects, "none but Wave's speed");
        assert!(!kinesis.leave_same_way);
        assert_eq!(kinesis.option("SlideFrom"), Some("Left"));
        let on: Vec<&str> = kinesis.properties_in_synapse().collect();
        assert_eq!(on, ["PositionX", "PositionY"]);
        assert_eq!(kinesis.units("PositionX"), Some(Units::Fit));
        assert_eq!(kinesis.units("Rotation"), None);
    }

    #[test]
    fn every_property_is_read_and_changed_by_its_name() {
        let mut kinesis = Kinesis::new("Move");
        let numbers: Vec<&str> = (KINESIS_PROPERTIES.into_iter())
            .filter(|name| *name != "SlideFrom")
            .collect();
        for (name, number) in numbers.iter().zip(1_u8..) {
            *kinesis.value_mut(name).unwrap() = number.into();
        }
        for (name, number) in numbers.iter().zip(1_u8..) {
            assert_eq!(kinesis.value(name), Some(number.into()), "{name}");
        }
        assert!(kinesis.has("SlideFrom") && kinesis.value("SlideFrom").is_none());
        for option in SlideFrom::OPTIONS {
            kinesis.set_option("SlideFrom", option);
            assert_eq!(kinesis.option("SlideFrom"), Some(option));
        }
        kinesis.set_option("SlideFrom", "Middle");
        assert_eq!(kinesis.slide_from, SlideFrom::Bottom, "not one of them");
        assert_eq!(kinesis.value("X"), None);
        assert!(kinesis.value_mut("Width").is_none());
    }

    #[test]
    fn switching_the_units_keeps_the_place_and_switching_back_the_number() {
        let mut kinesis = Kinesis::new("Move");
        kinesis.position_x = 0.5;
        kinesis.switch_units("PositionX", 150.0);
        assert_eq!((kinesis.position_x, kinesis.x_units), (75.0, Units::Pixels));
        assert_eq!(kinesis.y_units, Units::Fit, "each its own");
        kinesis.switch_units("PositionX", 150.0);
        assert_eq!((kinesis.position_x, kinesis.x_units), (0.5, Units::Fit));
    }

    #[test]
    fn a_second_values_switch_does_not_wait_for_its_effects_nor_go_off_with_it() {
        let mut kinesis = Kinesis::new("Move");
        for (effect, second) in [("Wave", "WaveSpeed"), ("SlideIn", "SlideFrom")] {
            kinesis.set_in_synapse(second, true);
            assert!(kinesis.in_synapse(second), "{second} before {effect}");
            kinesis.set_in_synapse(effect, true);
            kinesis.set_in_synapse(effect, false);
            assert!(kinesis.in_synapse(second), "{second} after {effect}");
        }
        kinesis.set_in_synapse("LeaveSameWay", true);
        assert!(!kinesis.in_synapse("LeaveSameWay"), "it has no switch");
    }

    #[test]
    fn a_reset_keeps_the_name_and_the_switches() {
        let mut kinesis = Kinesis::new("Move");
        kinesis.rotation = 30.0;
        kinesis.fade_in = 3.0;
        kinesis.leave_same_way = true;
        kinesis.x_units = Units::Pixels;
        kinesis.set_in_synapse("Rotation", true);
        kinesis.set_in_synapse("PositionX", false);
        kinesis.set_in_synapse("Width", true);
        let id = kinesis.id();

        kinesis.reset();

        assert_eq!((kinesis.id(), kinesis.name.as_str()), (id, "Move"));
        assert_eq!((kinesis.rotation, kinesis.x_units), (0.0, Units::Fit));
        assert_eq!((kinesis.fade_in, kinesis.leave_same_way), (0.0, false));
        let on: Vec<&str> = kinesis.properties_in_synapse().collect();
        assert_eq!(on, ["PositionY", "Rotation"]);
    }
}
