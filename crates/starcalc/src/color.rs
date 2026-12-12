//! The color value type, written `#RRGGBB` or `#RRGGBBAA` in an expression.

/// An RGBA color. Every combination of channels is a valid color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    /// Reads the digits after a color's `#`: exactly 6 hex digits (opaque) or 8 (with alpha), in either case.
    pub(crate) fn from_hex(digits: &str) -> Option<Color> {
        if !matches!(digits.len(), 6 | 8) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let channel = |index: usize| u8::from_str_radix(&digits[index..index + 2], 16).ok();
        let alpha = if digits.len() == 8 {
            channel(6)?
        } else {
            u8::MAX
        };
        Some(Color {
            r: channel(0)?,
            g: channel(2)?,
            b: channel(4)?,
            a: alpha,
        })
    }

    /// `rgba(r, g, b, a)`: four channels from 0.0 to 1.0, each clamped to that range and rounded
    /// to the nearest step.
    pub(crate) fn from_unit_channels(r: f64, g: f64, b: f64, a: f64) -> Color {
        let byte = |channel: f64| to_byte(channel.clamp(0.0, 1.0) * 255.0);
        Color {
            r: byte(r),
            g: byte(g),
            b: byte(b),
            a: byte(a),
        }
    }

    /// Color `lerp`: blends towards `other` channel by channel, alpha included, with `factor`
    /// clamped to 0.0 to 1.0.
    pub(crate) fn lerp(self, other: Color, factor: f64) -> Color {
        let factor = factor.clamp(0.0, 1.0);
        let blend = |from: u8, to: u8| {
            let from = f64::from(from);
            to_byte(from + (f64::from(to) - from) * factor)
        };
        Color {
            r: blend(self.r, other.r),
            g: blend(self.g, other.g),
            b: blend(self.b, other.b),
            a: blend(self.a, other.a),
        }
    }

    /// `dark(colour, amount)`: red, green and blue multiplied by `1 - amount`, alpha kept, with
    /// `amount` clamped to 0.0 to 1.0 (D39).
    pub(crate) fn darken(self, amount: f64) -> Color {
        let kept = 1.0 - amount.clamp(0.0, 1.0);
        let scale = |channel: u8| to_byte(f64::from(channel) * kept);
        Color {
            r: scale(self.r),
            g: scale(self.g),
            b: scale(self.b),
            a: self.a,
        }
    }
}

/// Rounds a channel already within 0.0 to 255.0 to the nearest byte.
fn to_byte(channel: f64) -> u8 {
    // WHY: the callers keep `channel` within 0.0 to 255.0, so the cast neither truncates nor saturates.
    channel.round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_digits_are_opaque() {
        let expected = Color {
            r: 0xFF,
            g: 0x88,
            b: 0x00,
            a: 0xFF,
        };
        assert_eq!(Color::from_hex("FF8800"), Some(expected));
    }

    #[test]
    fn eight_digits_carry_alpha_in_either_case() {
        let expected = Color {
            r: 0xFF,
            g: 0x88,
            b: 0x00,
            a: 0x80,
        };
        assert_eq!(Color::from_hex("ff880080"), Some(expected));
        assert_eq!(Color::from_hex("Ff880080"), Some(expected));
    }

    #[test]
    fn other_lengths_and_non_hex_digits_are_rejected() {
        for digits in ["", "FFF", "FF88000", "FF8800FF00", "12345G", "FF88+0"] {
            assert_eq!(Color::from_hex(digits), None, "{digits:?}");
        }
    }
}
