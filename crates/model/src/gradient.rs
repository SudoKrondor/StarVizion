//! The gradient a [`Glia`](crate::Glia) lays over its drawings (D70, D88): a start, an end and any
//! number of stops between, in a line at an angle or from the middle out.

use serde::{Deserialize, Serialize};

use crate::Rgba;
use crate::engram::options;

/// The name of the In Synapse switch of a whole gradient (D88): it is no property itself.
pub const FIELD_GRADIENT: &str = "Gradient";
/// The names formulas give the parts of a gradient that every one has, as `glia.GradientAmount`.
pub const FIELD_GRADIENT_AMOUNT: &str = "GradientAmount";
pub const FIELD_GRADIENT_TYPE: &str = "GradientType";
pub const FIELD_GRADIENT_ANGLE: &str = "GradientAngle";
pub const FIELD_GRADIENT_OVER: &str = "GradientOver";
pub const FIELD_GRADIENT_START: &str = "GradientStartColour";
pub const FIELD_GRADIENT_END: &str = "GradientEndColour";
/// What the names of a stop between the ends start with, before its number: `GradientStop2Place`.
const STOP: &str = "GradientStop";
const STOP_COLOUR: &str = "Colour";
const STOP_PLACE: &str = "Place";

/// A gradient over each drawing, or over the whole Vizlet. At an amount of 0 there is none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gradient {
    /// From the drawing's own colour (0) to the whole gradient (1).
    pub amount: f64,
    pub kind: GradientKind,
    /// Which way a linear one goes, in degrees: 0 is right, 90 down. A radial one has no use for it.
    pub angle: f64,
    pub over: GradientOver,
    /// The colour at 0.
    pub start: Rgba,
    /// The colour at 1.
    pub end: Rgba,
    /// In the order they were added, each with its number, which stays when another is added, moved or
    /// removed, so a name in a formula keeps meaning the same stop.
    pub(crate) middle: Vec<(u32, GradientStop)>,
}

/// One colour of a gradient and where it is.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GradientStop {
    /// 0.0 (the start) to 1.0 (the end).
    pub position: f64,
    pub color: Rgba,
}

/// The way a gradient goes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GradientKind {
    /// Across what it lies over, at an angle.
    #[default]
    Linear,
    /// From the centre of what it lies over to its farther side.
    Radial,
}

options!(GradientKind {
    Linear = "Linear",
    Radial = "Radial",
});

/// What a gradient is stretched over (D103).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GradientOver {
    /// Each drawing by itself, which it turns, grows and moves with.
    #[default]
    Shape,
    /// The whole Vizlet, where it stays: a drawing shows the part it is on top of.
    Vizlet,
}

options!(GradientOver {
    Shape = "Shape",
    Vizlet = "Vizlet",
});

/// Which stop of a gradient is meant. A middle one by its number, from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StopAt {
    Start,
    Middle(u32),
    End,
}

/// A part of a gradient that a Synapse can change (D88).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GradientProperty {
    Amount,
    Kind,
    Angle,
    Over,
    Colour(StopAt),
    /// Where the middle stop with this number is. The start and the end stay where they are.
    Place(u32),
}

impl GradientProperty {
    /// The part formulas call `name`, whether or not a gradient has a stop with that number.
    pub fn named(name: &str) -> Option<GradientProperty> {
        Some(match name {
            FIELD_GRADIENT_AMOUNT => GradientProperty::Amount,
            FIELD_GRADIENT_TYPE => GradientProperty::Kind,
            FIELD_GRADIENT_ANGLE => GradientProperty::Angle,
            FIELD_GRADIENT_OVER => GradientProperty::Over,
            FIELD_GRADIENT_START => GradientProperty::Colour(StopAt::Start),
            FIELD_GRADIENT_END => GradientProperty::Colour(StopAt::End),
            _ => {
                let stop = name.strip_prefix(STOP)?;
                if let Some(number) = stop.strip_suffix(STOP_COLOUR) {
                    GradientProperty::Colour(StopAt::Middle(stop_number(number)?))
                } else {
                    GradientProperty::Place(stop_number(stop.strip_suffix(STOP_PLACE)?)?)
                }
            }
        })
    }

    /// What formulas call it.
    pub fn name(self) -> String {
        match self {
            GradientProperty::Amount => FIELD_GRADIENT_AMOUNT.to_owned(),
            GradientProperty::Kind => FIELD_GRADIENT_TYPE.to_owned(),
            GradientProperty::Angle => FIELD_GRADIENT_ANGLE.to_owned(),
            GradientProperty::Over => FIELD_GRADIENT_OVER.to_owned(),
            GradientProperty::Colour(StopAt::Start) => FIELD_GRADIENT_START.to_owned(),
            GradientProperty::Colour(StopAt::End) => FIELD_GRADIENT_END.to_owned(),
            GradientProperty::Colour(StopAt::Middle(number)) => {
                format!("{STOP}{number}{STOP_COLOUR}")
            }
            GradientProperty::Place(number) => format!("{STOP}{number}{STOP_PLACE}"),
        }
    }
}

/// The number of a stop as a name has it: from 1, with no 0 in front.
fn stop_number(digits: &str) -> Option<u32> {
    let is_plain = digits.bytes().all(|digit| digit.is_ascii_digit()) && !digits.starts_with('0');
    digits.parse().ok().filter(|_| is_plain)
}

/// How near the start and the end a middle stop may be, as in the mockup.
const NEAREST: f64 = 0.01;

impl Gradient {
    /// The mockup's red, amber, green and blue, left to right, at no amount (D88).
    pub fn new() -> Gradient {
        let stop = |position, color| GradientStop { position, color };
        Gradient {
            amount: 0.0,
            kind: GradientKind::Linear,
            angle: 0.0,
            over: GradientOver::Shape,
            start: Rgba::opaque(0xFF, 0x3B, 0x3B),
            end: Rgba::opaque(0x3D, 0x9B, 0xFF),
            middle: vec![
                (1, stop(0.3, Rgba::opaque(0xFF, 0xB3, 0x1A))),
                (2, stop(0.65, Rgba::opaque(0x3D, 0xD6, 0x8C))),
            ],
        }
    }

    /// Every stop: the start, the end, then the middle ones in the order they were added.
    pub fn stops(&self) -> impl Iterator<Item = (StopAt, GradientStop)> {
        let stop = |position, color| GradientStop { position, color };
        let ends = [
            (StopAt::Start, stop(0.0, self.start)),
            (StopAt::End, stop(1.0, self.end)),
        ];
        let middle = self.middle.iter();
        let middle = middle.map(|(number, stop)| (StopAt::Middle(*number), *stop));
        ends.into_iter().chain(middle)
    }

    /// Every stop from the start to the end, as it is drawn.
    pub fn in_order(&self) -> Vec<GradientStop> {
        let mut stops: Vec<GradientStop> = self.stops().map(|(_, stop)| stop).collect();
        stops.sort_by(|a, b| a.position.total_cmp(&b.position));
        stops
    }

    /// Every part a Synapse can change, in the order it shows them.
    pub fn properties(&self) -> Vec<GradientProperty> {
        use GradientProperty::{Amount, Angle, Colour, Kind, Over, Place};
        let middle = self.middle.iter();
        let middle =
            middle.flat_map(|&(number, _)| [Colour(StopAt::Middle(number)), Place(number)]);
        [Amount, Kind, Angle, Over, Colour(StopAt::Start)]
            .into_iter()
            .chain(middle)
            .chain([Colour(StopAt::End)])
            .collect()
    }

    /// Whether it has `property`: every one does, but for those of a stop it does not have.
    pub fn has(&self, property: GradientProperty) -> bool {
        match property {
            GradientProperty::Colour(StopAt::Middle(number)) | GradientProperty::Place(number) => {
                self.middle.iter().any(|(own, _)| *own == number)
            }
            _ => true,
        }
    }

    /// The number of `property`, if it is one.
    pub fn number(&self, property: GradientProperty) -> Option<f64> {
        match property {
            GradientProperty::Amount => Some(self.amount),
            GradientProperty::Angle => Some(self.angle),
            GradientProperty::Place(number) => {
                let mut middle = self.middle.iter();
                let stop = middle.find(|(own, _)| *own == number);
                stop.map(|(_, stop)| stop.position)
            }
            GradientProperty::Kind | GradientProperty::Over | GradientProperty::Colour(_) => None,
        }
    }

    /// Sets the number of `property`, the amount kept between 0 and 1 and a place next to the ends.
    pub fn set_number(&mut self, property: GradientProperty, number: f64) {
        match property {
            GradientProperty::Amount => self.amount = number.clamp(0.0, 1.0),
            GradientProperty::Angle => self.angle = number,
            GradientProperty::Place(stop) => self.move_stop(StopAt::Middle(stop), number),
            GradientProperty::Kind | GradientProperty::Over | GradientProperty::Colour(_) => {}
        }
    }

    /// The option of `property`, as formulas name it, if it is picked from a list.
    pub fn option(&self, property: GradientProperty) -> Option<&'static str> {
        match property {
            GradientProperty::Kind => Some(self.kind.option_name()),
            GradientProperty::Over => Some(self.over.option_name()),
            _ => None,
        }
    }

    /// Picks the option formulas call `option` for `property`. Nothing happens for one it does not have.
    pub fn set_option(&mut self, property: GradientProperty, option: &str) {
        match property {
            GradientProperty::Kind => {
                self.kind = GradientKind::from_option(option).unwrap_or(self.kind);
            }
            GradientProperty::Over => {
                self.over = GradientOver::from_option(option).unwrap_or(self.over);
            }
            _ => {}
        }
    }

    /// The colour of `property`, if it is one.
    pub fn colour(&self, property: GradientProperty) -> Option<Rgba> {
        let GradientProperty::Colour(at) = property else {
            return None;
        };
        let mut stops = self.stops();
        stops
            .find(|(stop, _)| *stop == at)
            .map(|(_, stop)| stop.color)
    }

    /// Adds a stop at `position` in the colour of the stop nearest to it, numbered after the others.
    pub fn add_stop(&mut self, position: f64) {
        let position = between_the_ends(position);
        let away = |stop: &GradientStop| (stop.position - position).abs();
        let stops = self.stops().map(|(_, stop)| stop);
        let nearest = stops.min_by(|a, b| away(a).total_cmp(&away(b)));
        let color = nearest.map_or(self.start, |stop| stop.color);
        let highest = self.middle.iter().map(|(number, _)| *number).max();
        let number = highest.unwrap_or(0) + 1;
        self.middle.push((number, GradientStop { position, color }));
    }

    /// Moves a middle stop to `position`, no further than next to the ends. The start and the end stay.
    pub fn move_stop(&mut self, stop: StopAt, position: f64) {
        if let Some(stop) = self.middle_mut(stop) {
            stop.position = between_the_ends(position);
        }
    }

    /// Takes a middle stop away. The start and the end stay.
    pub fn remove_stop(&mut self, stop: StopAt) {
        if let StopAt::Middle(number) = stop {
            self.middle.retain(|(own, _)| *own != number);
        }
    }

    /// The colour of `stop`, to be changed; `None` for a middle one that is not there.
    pub fn colour_mut(&mut self, stop: StopAt) -> Option<&mut Rgba> {
        match stop {
            StopAt::Start => Some(&mut self.start),
            StopAt::End => Some(&mut self.end),
            middle => self.middle_mut(middle).map(|stop| &mut stop.color),
        }
    }

    fn middle_mut(&mut self, stop: StopAt) -> Option<&mut GradientStop> {
        match stop {
            StopAt::Middle(number) => {
                let mut middle = self.middle.iter_mut();
                let stop = middle.find(|(own, _)| *own == number);
                stop.map(|(_, stop)| stop)
            }
            StopAt::Start | StopAt::End => None,
        }
    }
}

impl Default for Gradient {
    fn default() -> Gradient {
        Gradient::new()
    }
}

fn between_the_ends(position: f64) -> f64 {
    position.clamp(NEAREST, 1.0 - NEAREST)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places(gradient: &Gradient) -> Vec<f64> {
        let stops = gradient.in_order().into_iter();
        stops.map(|stop| stop.position).collect()
    }

    #[test]
    fn a_new_stop_has_the_nearest_ones_colour_and_any_number_fit() {
        let mut gradient = Gradient::new();
        gradient.add_stop(0.35);
        gradient.add_stop(0.95);
        gradient.add_stop(-3.0);
        assert_eq!(places(&gradient), [0.0, 0.01, 0.3, 0.35, 0.65, 0.95, 1.0]);
        let colour =
            |gradient: &mut Gradient, number| *gradient.colour_mut(StopAt::Middle(number)).unwrap();
        assert_eq!(colour(&mut gradient, 3), Rgba::opaque(0xFF, 0xB3, 0x1A));
        assert_eq!(colour(&mut gradient, 4), gradient.end);
        assert_eq!(colour(&mut gradient, 5), gradient.start);
        assert_eq!(gradient.colour_mut(StopAt::Middle(6)), None);
    }

    #[test]
    fn a_stop_moved_past_another_is_still_the_same_one_and_drawn_in_its_new_place() {
        let mut gradient = Gradient::new();
        let amber = gradient.middle[0].1.color;
        gradient.move_stop(StopAt::Middle(1), 0.8);
        assert_eq!(places(&gradient), [0.0, 0.65, 0.8, 1.0]);
        assert_eq!(gradient.in_order()[2].color, amber);
        assert_eq!(gradient.colour_mut(StopAt::Middle(1)), Some(&mut { amber }));
        gradient.move_stop(StopAt::Middle(1), 7.0);
        assert_eq!(places(&gradient), [0.0, 0.65, 0.99, 1.0]);
    }

    #[test]
    fn the_start_and_the_end_are_neither_moved_nor_removed() {
        let mut gradient = Gradient::new();
        for end in [StopAt::Start, StopAt::End] {
            gradient.move_stop(end, 0.5);
            gradient.remove_stop(end);
        }
        assert_eq!(gradient, Gradient::new());
        for number in 1..4 {
            gradient.remove_stop(StopAt::Middle(number));
        }
        assert_eq!(places(&gradient), [0.0, 1.0]);
    }

    #[test]
    fn a_stop_keeps_its_name_when_others_are_added_and_removed() {
        let mut gradient = Gradient::new();
        let second = GradientProperty::named("GradientStop2Place").unwrap();
        gradient.add_stop(0.5);
        gradient.remove_stop(StopAt::Middle(1));
        assert_eq!(gradient.number(second), Some(0.65));
        let names: Vec<String> = (gradient.properties().into_iter())
            .map(GradientProperty::name)
            .collect();
        assert_eq!(
            names,
            [
                "GradientAmount",
                "GradientType",
                "GradientAngle",
                "GradientOver",
                "GradientStartColour",
                "GradientStop2Colour",
                "GradientStop2Place",
                "GradientStop3Colour",
                "GradientStop3Place",
                "GradientEndColour",
            ]
        );
        for (name, property) in names.iter().zip(gradient.properties()) {
            assert_eq!(GradientProperty::named(name), Some(property));
            assert!(gradient.has(property));
        }
        assert!(!gradient.has(GradientProperty::Place(1)));
        for wrong in [
            "GradientStopPlace",
            "GradientStop0Place",
            "GradientStop02Place",
            "Gradient",
        ] {
            assert_eq!(GradientProperty::named(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_number_set_from_outside_stays_within_what_the_boxes_take() {
        let mut gradient = Gradient::new();
        gradient.set_number(GradientProperty::Amount, -1.0);
        gradient.set_number(GradientProperty::Place(1), 1.0);
        assert_eq!(gradient.amount, 0.0);
        assert_eq!(gradient.number(GradientProperty::Place(1)), Some(0.99));
    }

    #[test]
    fn an_option_is_picked_by_its_name_and_any_other_changes_nothing() {
        let mut gradient = Gradient::new();
        gradient.set_option(GradientProperty::Over, "Vizlet");
        gradient.set_option(GradientProperty::Kind, "Vizlet");
        assert_eq!(gradient.over, GradientOver::Vizlet);
        assert_eq!(gradient.kind, GradientKind::Linear);
        assert_eq!(gradient.option(GradientProperty::Over), Some("Vizlet"));
        assert_eq!(gradient.option(GradientProperty::Amount), None);
    }
}
