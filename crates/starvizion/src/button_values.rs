//! The two values a button switches a row between, Released and Pressed (D98). They are in the row's
//! formula, `Fire ? 1 : glia.OuterGlow`, and nowhere else.
//!
//! Plain data, tested without a window.

use starvizion_model::{
    FIELD_CANVAS, FIELD_FADE_IN, FIELD_PIVOT_X, FIELD_PIVOT_Y, FIELD_SCALE_X, FIELD_SCALE_Y,
    FIELD_SLIDE_IN, FIELD_TEXT, Rgba, Units, ValueType, list_options,
};

use crate::number_box::Numbers;
use crate::signal_reach::{self, Reach};
use crate::synapse_rows::{NodeValue, literal_colour};

/// What a percentage that is full on its node goes down to while the button is up, as Pressed could not
/// be seen otherwise (Krondor, 2026-12-28).
const DIM: f64 = 0.35;
/// Where a button moves a position: half-way to the edge, or as many pixels.
const HALF_WAY: f64 = 0.5;
const FIRST_PIXELS: f64 = 50.0;
/// What a button makes of a scale and of a pivot, which goes to the edge of the drawing.
const FIRST_SCALE: f64 = 1.3;
const FIRST_PIVOT: f64 = 1.0;
/// What a button makes of a time in seconds, and of any other number, that is 0 on its node.
const FIRST_SECONDS: f64 = 1.0;
const FIRST_NUMBER: f64 = 10.0;

/// When one of the two values counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    Released,
    Pressed,
}

/// What a row is while its button is up and while it is pressed. `None` follows the value on the node.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonValues {
    pub released: Option<NodeValue>,
    pub pressed: Option<NodeValue>,
}

impl ButtonValues {
    /// Whether a button on the row driving `field`, of type `row`, switches it between two values. On/off rows and
    /// words take it another way, and what turns or shifts goes by an amount ([`Reach`]).
    pub fn on_row(field: &str, row: ValueType) -> bool {
        match row {
            ValueType::Number => !matches!(Reach::of(field), Some(Reach::Turn | Reach::Swing)),
            ValueType::Color => true,
            ValueType::Text => list_options(field).is_some(),
            ValueType::Boolean => false,
        }
    }

    /// What a button dropped on the row driving `field` starts with, so that pressing it shows: the row is
    /// `on_node` on its node, or `only_here` in this Synapse, and its box takes `numbers`.
    pub fn starting(
        field: &str,
        (on_node, only_here): (NodeValue, Option<NodeValue>),
        (numbers, units): (&Numbers, Option<Units>),
        colour: Rgba,
    ) -> ButtonValues {
        let (released, pressed) = match only_here.unwrap_or(on_node) {
            NodeValue::Number(now) if is_share(numbers) && now >= 1.0 => {
                (Some(NodeValue::Number(DIM)), NodeValue::Number(now))
            }
            NodeValue::Number(now) => {
                let pressed = first_number(field, now, numbers, units);
                (only_here, NodeValue::Number(pressed))
            }
            NodeValue::Colour(_) => (only_here, NodeValue::Colour(colour)),
            NodeValue::Option(now) => {
                let mut options = list_options(field).unwrap_or_default().iter().copied();
                let other = options.find(|&option| option != now).unwrap_or(now);
                (Some(NodeValue::Option(now)), NodeValue::Option(other))
            }
        };
        ButtonValues {
            released,
            pressed: Some(pressed),
        }
    }

    pub fn at(self, when: When) -> Option<NodeValue> {
        match when {
            When::Released => self.released,
            When::Pressed => self.pressed,
        }
    }

    pub fn set(&mut self, when: When, value: Option<NodeValue>) {
        match when {
            When::Released => self.released = value,
            When::Pressed => self.pressed = value,
        }
    }

    /// Pressed and Released the other way round.
    pub fn swapped(self) -> ButtonValues {
        ButtonValues {
            released: self.pressed,
            pressed: self.released,
        }
    }

    /// With `change` made to its numbers; what follows the node still does.
    pub fn map_numbers(self, change: impl Fn(f64) -> f64) -> ButtonValues {
        let changed = |value: NodeValue| match value {
            NodeValue::Number(number) => NodeValue::Number(change(number)),
            other => other,
        };
        ButtonValues {
            released: self.released.map(changed),
            pressed: self.pressed.map(changed),
        }
    }

    /// The colour while pressed, on a colour row.
    pub fn pressed_colour(self) -> Option<Rgba> {
        match self.pressed {
            Some(NodeValue::Colour(colour)) => Some(colour),
            _ => None,
        }
    }

    /// The type of the row they are for.
    pub fn row(self) -> ValueType {
        match self.pressed.or(self.released) {
            Some(NodeValue::Colour(_)) => ValueType::Color,
            Some(NodeValue::Option(_)) => ValueType::Text,
            Some(NodeValue::Number(_)) | None => ValueType::Number,
        }
    }

    /// The formula of the row driving `field` for the button called `name`.
    pub fn formula(self, name: &str, field: &str) -> String {
        let written = |value: Option<NodeValue>| {
            value.map_or_else(|| signal_reach::on_node(field), NodeValue::formula)
        };
        format!(
            "{name} ? {} : {}",
            written(self.pressed),
            written(self.released)
        )
    }

    /// The two values in `formula`, if it is [`ButtonValues::formula`] for `name`, or what a button got
    /// before it had two values: `(Fire ? 1 : 0)`.
    pub fn in_formula(name: &str, field: &str, formula: &str) -> Option<ButtonValues> {
        let is_words = matches!(field, FIELD_TEXT | FIELD_CANVAS);
        if is_words || !ButtonValues::on_row(field, ValueType::Number) {
            return None;
        }
        let first = format!("({name} ? 1 : 0)");
        if list_options(field).is_none() && formula.strip_prefix('-').unwrap_or(formula) == first {
            let pressed = if formula == first { 1.0 } else { -1.0 };
            return Some(ButtonValues {
                released: Some(NodeValue::Number(0.0)),
                pressed: Some(NodeValue::Number(pressed)),
            });
        }
        let rest = formula.strip_prefix(name)?.strip_prefix(" ? ")?;
        let (pressed, released) = rest.split_once(" : ")?;
        let values = ButtonValues {
            released: written_in(field, released)?,
            pressed: written_in(field, pressed)?,
        };
        (values.are_of_one_kind() && values.formula(name, field) == formula).then_some(values)
    }

    /// Whether at least one is set, and both are of one kind if both are.
    fn are_of_one_kind(self) -> bool {
        match (self.released, self.pressed) {
            (None, None) => false,
            (Some(released), Some(pressed)) => {
                std::mem::discriminant(&released) == std::mem::discriminant(&pressed)
            }
            _ => true,
        }
    }
}

/// What `text`, one side of a formula, gives the row driving `field`: `Some(None)` for the value on the
/// node, and `None` if it is no value a box can hold.
fn written_in(field: &str, text: &str) -> Option<Option<NodeValue>> {
    if let Some(options) = list_options(field) {
        let option = options.iter().copied().find(|&option| option == text)?;
        return Some(Some(NodeValue::Option(option)));
    }
    if text == signal_reach::on_node(field) {
        return Some(None);
    }
    if let Some(colour) = literal_colour(text) {
        return Some(Some(NodeValue::Colour(colour)));
    }
    let number = text.parse::<f64>().ok()?;
    number
        .is_finite()
        .then_some(Some(NodeValue::Number(number)))
}

/// Whether `numbers` go from nothing to full: a percentage, or an alpha.
fn is_share(numbers: &Numbers) -> bool {
    numbers.range == (0.0..=1.0)
}

/// What a button makes of a number that is `now` on its node: something else than that, which its box takes.
fn first_number(field: &str, now: f64, numbers: &Numbers, units: Option<Units>) -> f64 {
    let wanted = match (units, field) {
        (Some(Units::Fit), _) => HALF_WAY,
        (Some(Units::Pixels), _) => FIRST_PIXELS,
        (None, FIELD_SCALE_X | FIELD_SCALE_Y) => FIRST_SCALE,
        (None, FIELD_PIVOT_X | FIELD_PIVOT_Y) => FIRST_PIVOT,
        (None, FIELD_FADE_IN | FIELD_SLIDE_IN) if now == 0.0 => FIRST_SECONDS,
        _ if is_share(numbers) => 1.0,
        _ if Reach::of(field) == Some(Reach::Grow) => signal_reach::grown(now * 2.0),
        _ if now == 0.0 => FIRST_NUMBER,
        _ => now * 2.0,
    };
    let wanted = numbers.fitted(wanted);
    if wanted == now {
        numbers.fitted(now / 2.0)
    } else {
        wanted
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{glia_rows, kinesis_rows};

    fn first(field: &str, now: f64, only_here: Option<f64>, units: Option<Units>) -> String {
        let is_kinesis = starvizion_model::KINESIS_PROPERTIES.contains(&field);
        let numbers = if is_kinesis {
            kinesis_rows::numbers(field, units)
        } else {
            signal_reach::numbers(field)
        };
        let rests = (NodeValue::Number(now), only_here.map(NodeValue::Number));
        ButtonValues::starting(field, rests, (&numbers, units), Rgba::WHITE).formula("Fire", field)
    }

    #[test]
    fn a_button_starts_with_values_that_show() {
        for (field, now, expected) in [
            ("Opacity", 1.0, "Fire ? 1 : 0.35"),
            ("Opacity", 0.4, "Fire ? 1 : glia.Opacity"),
            ("OuterGlow", 0.0, "Fire ? 1 : glia.OuterGlow"),
            ("FillAlpha", 1.0, "Fire ? 1 : 0.35"),
            ("OutlineAlpha", 0.0, "Fire ? 1 : engram.OutlineAlpha"),
            ("ShadowX", 0.0, "Fire ? 10 : glia.ShadowX"),
            ("ShadowX", 4.0, "Fire ? 8 : glia.ShadowX"),
            ("Width", 100.0, "Fire ? 200 : engram.Width"),
            ("Thickness", 2.0, "Fire ? 10 : engram.Thickness"),
            ("Sweep", 270.0, "Fire ? 360 : engram.Sweep"),
            ("Sweep", 360.0, "Fire ? 180 : engram.Sweep"),
            ("Sweep", -90.0, "Fire ? -180 : engram.Sweep"),
            ("Sides", 6.0, "Fire ? 12 : engram.Sides"),
            ("Sides", 100.0, "Fire ? 50 : engram.Sides"),
            ("ScaleX", 1.0, "Fire ? 1.3 : kinesis.ScaleX"),
            ("PivotX", 0.0, "Fire ? 1 : kinesis.PivotX"),
            ("FadeIn", 0.0, "Fire ? 1 : kinesis.FadeIn"),
            ("Shake", 0.0, "Fire ? 10 : kinesis.Shake"),
        ] {
            assert_eq!(first(field, now, None, None), expected, "{field} at {now}");
        }
        for (units, now, expected) in [
            (Units::Fit, 0.0, "Fire ? 0.5 : kinesis.PositionX"),
            (Units::Fit, 0.5, "Fire ? 0.25 : kinesis.PositionX"),
            (Units::Pixels, 0.0, "Fire ? 50 : kinesis.PositionX"),
        ] {
            assert_eq!(first("PositionX", now, None, Some(units)), expected);
        }
    }

    #[test]
    fn released_starts_at_a_value_set_for_this_synapse_only() {
        assert_eq!(first("Opacity", 1.0, Some(0.2), None), "Fire ? 1 : 0.2");
        assert_eq!(first("Opacity", 0.4, Some(1.0), None), "Fire ? 1 : 0.35");
        assert_eq!(first("ShadowX", 0.0, Some(6.0), None), "Fire ? 12 : 6");
        let (own, here) = (Rgba::WHITE, Rgba::BLACK);
        let numbers = glia_rows::numbers("Opacity");
        let rests = (NodeValue::Colour(own), Some(NodeValue::Colour(here)));
        let red = Rgba::opaque(0xFF, 0, 0);
        let values = ButtonValues::starting("ShadowColour", rests, (&numbers, None), red);
        assert_eq!(values.released, Some(NodeValue::Colour(here)));
        assert_eq!(values.pressed_colour(), Some(red));
    }

    #[test]
    fn the_values_are_read_back_from_the_formula_and_nothing_typed_is() {
        for (field, formula) in [
            ("Opacity", "Fire ? 1 : 0.35"),
            ("Opacity", "Fire ? glia.Opacity : 0"),
            ("PositionX", "Fire ? -0.5 : kinesis.PositionX"),
            ("Width", "Fire ? 200 : engram.Width"),
            ("Colour", "Fire ? #FF0000FF : #00FF0080"),
            ("ShadowColour", "Fire ? #FF0000FF : glia.ShadowColour"),
            ("OutlineStyle", "Fire ? Dashed : Solid"),
        ] {
            let values = ButtonValues::in_formula("Fire", field, formula).expect(formula);
            assert_eq!(values.formula("Fire", field), formula);
            let swapped = values.swapped();
            assert_eq!(swapped.swapped(), values);
            let written = swapped.formula("Fire", field);
            assert_eq!(
                ButtonValues::in_formula("Fire", field, &written),
                Some(swapped)
            );
        }
        for (field, formula) in [
            ("Opacity", "Fire ? 1 : 0.35 + Axis1"),
            ("Opacity", "Fire ? 1.0 : 0.35"),
            ("Opacity", "Fire ? inf : 0"),
            ("Opacity", "Fire2 ? 1 : 0"),
            ("Opacity", "Fire ? glia.Opacity : glia.Opacity"),
            ("Opacity", "Fire ? 1 : engram.Opacity"),
            ("Colour", "Fire ? #FF0000FF : 1"),
            ("OutlineStyle", "Fire ? Dashed : Wavy"),
            ("OutlineStyle", "(Fire ? 1 : 0)"),
            ("Text", "Fire ? 1 : 2"),
            ("Rotation", "Fire ? 90 : 0"),
        ] {
            let read = ButtonValues::in_formula("Fire", field, formula);
            assert_eq!(read, None, "{field} = {formula}");
        }
    }

    #[test]
    fn what_a_button_got_before_is_read_as_one_and_zero() {
        for (formula, pressed) in [("(Fire ? 1 : 0)", 1.0), ("-(Fire ? 1 : 0)", -1.0)] {
            let values = ButtonValues::in_formula("Fire", "PositionX", formula).unwrap();
            assert_eq!(values.released, Some(NodeValue::Number(0.0)));
            assert_eq!(values.pressed, Some(NodeValue::Number(pressed)));
        }
    }
}
