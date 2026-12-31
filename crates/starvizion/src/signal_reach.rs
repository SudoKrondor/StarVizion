//! How far a Signal goes on a row whose property is in degrees or pixels (D95). There a Signal by itself, −1 to 1 or
//! on and off, would change nothing anyone can see, so the formula made for it has an amount in it, which
//! the row has a box for.
//!
//! Plain data, tested without a window.

use starvizion_model::{
    FIELD_BLUR, FIELD_DASH_SPACING, FIELD_EDGE_FADE, FIELD_FILL_ALPHA, FIELD_GRADIENT_ANGLE,
    FIELD_INNER_GLOW_SIZE, FIELD_OUTER_GLOW_SIZE, FIELD_OUTLINE, FIELD_OUTLINE_ALPHA,
    FIELD_ROTATION, FIELD_SHADOW_BLUR, FIELD_SYNAPSE_HEIGHT, FIELD_SYNAPSE_WIDTH,
    KINESIS_PROPERTIES, is_glia_property,
};

use crate::number_box::Numbers;
use crate::synapse_rows::NodeValue;
use crate::{area_rows, engram_rows, glia_rows, kinesis_rows};

/// How many degrees a Signal turns something until another amount is set.
const FIRST_TURN: f64 = 90.0;
/// How many pixels a Signal moves a bend or an offset until another amount is set.
const FIRST_SHIFT: f64 = 20.0;
/// The least a size grows to until another amount is set, so a thin line is seen to change too.
const LEAST_GROWTH: f64 = 10.0;

/// What a Signal does to a property in degrees or pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Rotation: turns either way from the value on the Kinesis, and can be inverted.
    Turn,
    /// An angle, a bend or an offset: goes either way from the value on the node.
    Swing,
    /// A size, or how far an arc runs: an axis takes it from nothing to the amount. A button switches it
    /// between two values instead ([`crate::button_values`]).
    Grow,
}

/// How far the formula made for a Signal goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Amount {
    /// The value as it is, for one that is in degrees or pixels already.
    Plain,
    /// What a Signal starts with, the property being `own` on the node.
    First {
        own: f64,
    },
    Set(f64),
}

impl Reach {
    /// What a Signal does to the property `field`; `None` for one that is in no unit, which takes
    /// the Signal's own value.
    pub fn of(field: &str) -> Option<Reach> {
        Some(match field {
            FIELD_ROTATION => Reach::Turn,
            "StartAngle" | "Angle" | "TopOffset" | "BendAmount" | FIELD_GRADIENT_ANGLE => {
                Reach::Swing
            }
            "Width"
            | "Height"
            | "BottomWidth"
            | "TopWidth"
            | "Size"
            | "FontSize"
            | "WrapWidth"
            | "DotSize"
            | "Radius"
            | "OuterRadius"
            | "InnerRadius"
            | "CornerRadius"
            | "Sweep"
            | "Length"
            | "ArmLength"
            | "CornerArmLength"
            | "HeadLength"
            | "TickLength"
            | "DashLength"
            | "GapLength"
            | "HeadWidth"
            | "CentreGap"
            | "Thickness"
            | "ArmThickness"
            | "ShaftThickness"
            | FIELD_OUTLINE
            | FIELD_DASH_SPACING
            | FIELD_OUTER_GLOW_SIZE
            | FIELD_INNER_GLOW_SIZE
            | FIELD_SHADOW_BLUR
            | FIELD_EDGE_FADE
            | FIELD_BLUR
            | FIELD_SYNAPSE_WIDTH
            | FIELD_SYNAPSE_HEIGHT => Reach::Grow,
            _ => return None,
        })
    }

    /// The formula of the Signal called `name`, a button if `is_button`, for `field`, going as far as
    /// `amount` says, the other way if `inverted`. `None` for a value taken as it is, and for a button on a
    /// size.
    pub fn formula(
        self,
        field: &str,
        (name, is_button): (&str, bool),
        (amount, inverted): (Amount, bool),
    ) -> Option<String> {
        let amount = match amount {
            Amount::Plain => return None,
            Amount::First { own } => self.first(field, own),
            Amount::Set(amount) => amount,
        };
        let amount = NodeValue::Number(amount).formula();
        let moved = if is_button {
            format!("({name} ? {amount} : 0)")
        } else {
            format!("{name} * {amount}")
        };
        let way = if inverted { '-' } else { '+' };
        Some(match self {
            Reach::Turn | Reach::Swing => format!("{} {way} {moved}", on_node(field)),
            Reach::Grow if is_button => return None,
            Reach::Grow => format!("({name} + 1) / 2 * {amount}"),
        })
    }

    /// The amount written in `formula`, as [`Reach::formula`] writes one for `field`, if its box can
    /// hold it.
    pub fn amount_in(field: &str, formula: &str) -> Option<f64> {
        let of_axis = formula.rsplit_once(" * ").map(|(_, amount)| amount);
        let of_button = || Some(formula.split_once(" ? ")?.1.split_once(" : ")?.0);
        let amount = of_axis.or_else(of_button)?.parse::<f64>().ok()?;
        numbers(field).range.contains(&amount).then_some(amount)
    }

    /// The amount a Signal starts with: a quarter turn, a small shift, or for a size what it has on the
    /// node, `own`.
    fn first(self, field: &str, own: f64) -> f64 {
        let amount = match self {
            Reach::Turn => FIRST_TURN,
            Reach::Swing if is_angle(field) => FIRST_TURN,
            Reach::Swing => FIRST_SHIFT,
            // WHY: in Fit 1 is all of the Vizlet, so the least that is seen is no number of pixels.
            Reach::Grow if area_rows::is_area(field) => {
                if own > 0.0 {
                    own
                } else {
                    1.0
                }
            }
            Reach::Grow => grown(own),
        };
        let range = numbers(field).range;
        amount.clamp(*range.start(), *range.end())
    }

    /// What the box of the amount says when hovered.
    pub fn help(self) -> &'static str {
        match self {
            Reach::Turn => {
                "How far it turns from the Rotation on the Kinesis, in degrees: with an axis all the way over, or while a button is \
                 pressed. A steering wheel that turns 900 degrees in all is 450."
            }
            Reach::Swing => {
                "How far it goes from the value on the node: with an axis all the way over, or while \
                 a button is pressed. Below 0 it goes the other way."
            }
            Reach::Grow => {
                "What it grows to: an axis takes it from nothing at one end to this at the other."
            }
        }
    }
}

/// What a size that is to be `size` grows to, so that it shows.
pub fn grown(size: f64) -> f64 {
    if size.abs() < LEAST_GROWTH {
        LEAST_GROWTH
    } else {
        size
    }
}

/// The numbers the box of the amount for `field` takes.
pub fn numbers(field: &str) -> Numbers {
    match field {
        FIELD_ROTATION => kinesis_rows::turns(),
        FIELD_OUTLINE | FIELD_DASH_SPACING => Numbers::within(0.0..=engram_rows::LONGEST),
        FIELD_FILL_ALPHA | FIELD_OUTLINE_ALPHA => Numbers::fraction(),
        _ if is_glia_property(field) => glia_rows::numbers(field),
        _ if area_rows::is_area(field) => area_rows::amounts(),
        _ => engram_rows::setting_numbers(field),
    }
}

/// The unit of the amount for `field`: "°" or "px".
pub fn unit(field: &str) -> &'static str {
    if is_angle(field) { "°" } else { "px" }
}

fn is_angle(field: &str) -> bool {
    matches!(
        field,
        FIELD_ROTATION | FIELD_GRADIENT_ANGLE | "StartAngle" | "Angle" | "Sweep"
    )
}

/// The value of `field` on its node, as a formula reads it.
pub fn on_node(field: &str) -> String {
    let owner = if KINESIS_PROPERTIES.contains(&field) {
        "kinesis"
    } else if is_glia_property(field) {
        "glia"
    } else {
        "engram"
    };
    format!("{owner}.{field}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signal_starts_with_an_amount_that_shows() {
        let axis = ("Yaw", false);
        let button = ("Fire", true);
        for (field, own, of_axis, of_button) in [
            (
                "Rotation",
                -90.0,
                "kinesis.Rotation + Yaw * 90",
                "kinesis.Rotation + (Fire ? 90 : 0)",
            ),
            (
                "StartAngle",
                270.0,
                "engram.StartAngle + Yaw * 90",
                "engram.StartAngle + (Fire ? 90 : 0)",
            ),
            (
                "BendAmount",
                0.0,
                "engram.BendAmount + Yaw * 20",
                "engram.BendAmount + (Fire ? 20 : 0)",
            ),
            ("Width", 100.0, "(Yaw + 1) / 2 * 100", ""),
            ("Thickness", 2.0, "(Yaw + 1) / 2 * 10", ""),
            ("Sweep", 270.0, "(Yaw + 1) / 2 * 270", ""),
            ("Sweep", -90.0, "(Yaw + 1) / 2 * -90", ""),
            ("Blur", 0.0, "(Yaw + 1) / 2 * 10", ""),
        ] {
            let reach = Reach::of(field).unwrap();
            for (signal, expected) in [(axis, of_axis), (button, of_button)] {
                if expected.is_empty() {
                    let first = Amount::First { own };
                    assert_eq!(reach.formula(field, signal, (first, false)), None);
                    continue;
                }
                let formula = |amount| reach.formula(field, signal, (amount, false)).unwrap();
                let first = formula(Amount::First { own });
                assert_eq!(first, expected);
                let amount = Reach::amount_in(field, &first).expect(expected);
                assert_eq!(formula(Amount::Set(amount)), expected, "read back");
            }
        }
        assert_eq!(Reach::of("Sides"), None);
        assert_eq!(Reach::of("Opacity"), None);
    }

    #[test]
    fn an_amount_its_box_cannot_hold_is_not_read() {
        for (field, formula) in [
            ("Rotation", "Yaw * -90"),
            ("Width", "(Yaw + 1) / 2 * -5"),
            ("Sweep", "(Yaw + 1) / 2 * 400"),
            ("Rotation", "Yaw * inf"),
            ("Rotation", "Yaw * NaN"),
            ("Rotation", "Yaw"),
        ] {
            assert_eq!(Reach::amount_in(field, formula), None, "{formula}");
        }
    }
}
