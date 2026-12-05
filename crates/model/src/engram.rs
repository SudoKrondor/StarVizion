//! An Engram: one stored drawing, a shape and its base look, with no pins. It reads nothing; a
//! Synapse moves and changes it (`docs/vizlet-and-node-system.md`, Engrams; D26, D29).

use serde::{Deserialize, Serialize};

use crate::{EngramId, Rgba};

/// One Engram, as stored in its own file. Its values are plain values set in the editor, not
/// StarCalc.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Engram {
    id: EngramId,
    pub name: String,
    pub shape: Shape,
    pub look: Look,
}

/// What an Engram draws, with the values only that shape has. Its size (in [`Look`]) is the
/// shape's main measure: a Circle's radius, a Bar's length, a Text's font size (D29).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Circle,
    Bar(Bar),
    Text(Text),
}

/// A Bar's own values (`docs/vizlet-and-node-system.md`, Bar and Bitmap Properties).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bar {
    pub thickness: f64,
    /// 0.0 (empty) to 1.0 (full) from the low or high end, −1.0 to 1.0 from the midpoint.
    pub fill: f64,
    pub fill_origin: FillOrigin,
}

/// Where a Bar's fill starts (`docs/vizlet-and-node-system.md`, Bar Fill Options).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FillOrigin {
    /// From the low end, for values from zero to full, such as a throttle.
    Low,
    /// From the middle outwards, for an axis that rests at its centre.
    Midpoint,
    /// From the high end, so a full value looks empty: for countdowns.
    High,
}

/// A Text's own values (`docs/vizlet-and-node-system.md`, Text Properties).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Text {
    pub content: String,
    /// `None` uses the bundled font.
    pub font_family: Option<String>,
    pub bold: bool,
    pub italic: bool,
    pub alignment: TextAlignment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlignment {
    Left,
    Center,
    Right,
}

/// The base look every shape has.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Look {
    /// The shape's main measure.
    pub size: f64,
    pub color: Rgba,
    /// 0.0 (invisible) to 1.0.
    pub opacity: f64,
    pub shown: bool,
    pub glow: f64,
    pub glow_color: Rgba,
    pub edge_fade: f64,
    pub edge_line: f64,
    pub edge_color: Rgba,
}

impl Engram {
    pub fn new(name: &str, shape: Shape, look: Look) -> Engram {
        Engram {
            id: EngramId::generate(),
            name: name.to_owned(),
            shape,
            look,
        }
    }

    pub fn id(&self) -> EngramId {
        self.id
    }
}
