//! The points of a Line and a Path. Each coordinate is a number or a formula, like a shape's number
//! settings, and formulas and Synapse rows read it by name: `StartX`, `P5Y` (D76).

use serde::{Deserialize, Serialize};

/// A point of a Line or Path, in logical pixels from the shape's own origin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: Coordinate,
    pub y: Coordinate,
}

/// One coordinate of a [`Point`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Coordinate {
    /// With a formula, what that gave when it was typed: what is drawn if it gives nothing.
    pub(crate) value: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) formula: Option<String>,
}

/// How a point of a Path is joined to the one before it (Refactor 23d).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Join {
    /// How far the middle of the stretch that comes into the point is moved to the left of its
    /// direction, as a Line's `BendAmount`; 0 is straight. The first point of a part has that of the
    /// stretch that closes the part.
    pub bend: f64,
    /// Whether the point starts a part of its own: no stretch comes from the point before it.
    pub after_break: bool,
}

/// What renumbering a Path's points did to their names (Refactor 23c), for the Synapses that
/// name them: `P5` and `P6`, not their coordinates.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Renumbered {
    /// Each point that moved: its name before, then its name now. They change all at once.
    pub renamed: Vec<(String, String)>,
    /// The names of the points that went, as they were called before.
    pub gone: Vec<String>,
}

impl Renumbered {
    /// Whether no point moved or went.
    pub fn is_empty(&self) -> bool {
        self.renamed.is_empty() && self.gone.is_empty()
    }
}

/// The names of a Line's two points.
const LINE_POINTS: [&str; 2] = ["Start", "End"];

impl Point {
    /// A point of two plain numbers.
    pub fn new(x: f64, y: f64) -> Point {
        Point {
            x: Coordinate::new(x),
            y: Coordinate::new(y),
        }
    }
}

impl Coordinate {
    fn new(value: f64) -> Coordinate {
        Coordinate {
            value,
            formula: None,
        }
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    /// The formula its number comes from, if it is not a plain number.
    pub fn formula(&self) -> Option<&str> {
        self.formula.as_deref()
    }
}

/// The name of a Line's point: `Start` or `End`.
pub(crate) fn line_point_name(index: usize) -> String {
    LINE_POINTS[index].to_owned()
}

/// The name of a Path's point, counted from 1: `P1`.
pub(crate) fn path_point_name(index: usize) -> String {
    format!("P{}", index + 1)
}

/// Which of a Line's points is called `name`.
pub(crate) fn line_point(name: &str) -> Option<usize> {
    LINE_POINTS.iter().position(|point| *point == name)
}

/// Which of a Path's points is called `name`, counted from 0: `P1` is the first. Whether the Path
/// has that many is not looked at.
pub fn path_point(name: &str) -> Option<usize> {
    let digits = name.strip_prefix('P')?;
    // WHY: `P05` and `P+5` would otherwise be more names for the point `P5`.
    if digits.starts_with('0') || !digits.bytes().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    digits.parse::<usize>().ok()?.checked_sub(1)
}

/// The point whose coordinate is called `name`: `P5` for `P5X`. `None` for any other name.
pub fn point_of_coordinate(name: &str) -> Option<&str> {
    let point = name.strip_suffix(['X', 'Y'])?;
    (line_point(point).is_some() || path_point(point).is_some()).then_some(point)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_coordinate_is_named_after_its_point() {
        for (name, point) in [
            ("StartX", Some("Start")),
            ("EndY", Some("End")),
            ("P1X", Some("P1")),
            ("P12Y", Some("P12")),
            ("P0X", None),
            ("P05X", None),
            ("P+5X", None),
            ("PX", None),
            ("P5", None),
            ("PositionX", None),
            ("PivotY", None),
        ] {
            assert_eq!(point_of_coordinate(name), point, "{name}");
        }
    }
}
