//! A colour as plain data, for the values the user picks rather than writes as StarCalc: an
//! Engram's colours and a capture window's background (D29).

use std::fmt;

use serde::{Deserialize, Serialize};

/// A colour with 8 bits a channel. Stored as `"#RRGGBBAA"`, the way a colour is typed in StarCalc
/// (D28, D29).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const WHITE: Rgba = Rgba::opaque(0xFF, 0xFF, 0xFF);
    pub const BLACK: Rgba = Rgba::opaque(0, 0, 0);

    pub const fn opaque(r: u8, g: u8, b: u8) -> Rgba {
        Rgba { r, g, b, a: 0xFF }
    }
}

impl fmt::Display for Rgba {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Rgba { r, g, b, a } = self;
        write!(f, "#{r:02X}{g:02X}{b:02X}{a:02X}")
    }
}

impl From<Rgba> for String {
    fn from(color: Rgba) -> String {
        color.to_string()
    }
}

impl TryFrom<String> for Rgba {
    type Error = ColorParseError;

    /// Reads `"#RRGGBBAA"`, hex digits in either case.
    fn try_from(text: String) -> Result<Rgba, ColorParseError> {
        let digits = text
            .strip_prefix('#')
            .filter(|digits| digits.len() == 8 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(|| ColorParseError(text.clone()))?;
        let channel = |at: usize| {
            u8::from_str_radix(&digits[at..at + 2], 16)
                .expect("eight ASCII hex digits make four valid channels")
        };
        Ok(Rgba {
            r: channel(0),
            g: channel(2),
            b: channel(4),
            a: channel(6),
        })
    }
}

/// Text that is not a colour written `#RRGGBBAA`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorParseError(String);

impl fmt::Display for ColorParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "\"{}\" is not a colour: expected # and eight hex digits",
            self.0
        )
    }
}

impl std::error::Error for ColorParseError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_is_written_as_eight_upper_case_hex_digits() {
        let orange = Rgba {
            r: 0xFF,
            g: 0x88,
            b: 0x00,
            a: 0x80,
        };
        assert_eq!(String::from(orange), "#FF880080");
    }

    #[test]
    fn a_colour_reads_back_in_either_case() {
        let read = Rgba::try_from("#ff8800Aa".to_owned()).unwrap();
        assert_eq!(
            read,
            Rgba {
                r: 0xFF,
                g: 0x88,
                b: 0x00,
                a: 0xAA
            }
        );
    }

    #[test]
    fn anything_but_hash_and_eight_hex_digits_is_refused() {
        for text in ["FF880080", "#FF8800", "#FF88008", "#FF88008G", "#FF8800800"] {
            assert!(Rgba::try_from(text.to_owned()).is_err(), "{text}");
        }
    }
}
