//! The shape picker's library of presets: the 15 shapes, Text box, Text canvas, the grids, the custom formula, Audio, and the familiar names that set a
//! shape's values, such as Circle (an Ellipse with equal sides) and Hexagon (a Polygon with 6
//! sides) (`docs/vizlet-and-node-system.md`, Shape Presets; D33).
//!
//! The starting values are Krondor's (2026-12-11), so a user starts from something visible and
//! adjusts it. Lengths are logical pixels, angles degrees (0 right, 90 down).

use crate::engram::{
    Audio, Custom, EndCaps, Grid, GridSize, GridStyle, Line, Path, Setting, SettingValue, Shape,
    Text, TextAlignment, TextDirection, TextGrowth,
};
use crate::point::{Join, Point};

use SettingValue::{Number, OnOff};

/// One entry of the shape picker.
#[derive(Debug)]
pub struct Preset {
    name: &'static str,
    shape: fn() -> Shape,
    /// Starting values that differ from the shape's own.
    changes: &'static [(&'static str, SettingValue)],
}

/// The name of the preset a custom shape is picked as.
pub const CUSTOM_PRESET: &str = "Custom formula";

/// The shapes first, in the order of the design doc's table, then the familiar names. The grids are
/// together, as their tiles are.
pub const PRESETS: &[Preset] = &[
    shape("Ellipse", || Shape::Ellipse),
    shape("Rectangle", || Shape::Rectangle),
    shape("Triangle", || Shape::Triangle),
    shape("Polygon", || Shape::Polygon),
    shape("Trapezoid", || Shape::Trapezoid),
    shape("Star", || Shape::Star),
    shape("Line", line),
    shape("Path", path),
    shape("Arc", || Shape::Arc),
    shape("Cross", || Shape::Cross),
    shape("Arrow", || Shape::Arrow),
    shape("Crosshair", || Shape::Crosshair),
    shape("Tick marks", || Shape::TickMarks),
    shape("Bracket corners", || Shape::BracketCorners),
    shape("Heart", || Shape::Heart),
    shape("Text box", || Shape::TextBox(text("Text"))),
    shape("Text canvas", || Shape::TextCanvas(text(""))),
    shape("Grid", || grid(GridStyle::Lines, GridSize::Fill)),
    familiar(
        "Dot grid",
        || grid(GridStyle::Dots, GridSize::Fill),
        &[("Columns", Number(8.0)), ("Rows", Number(8.0))],
    ),
    familiar("Polar grid", || grid(GridStyle::Polar, GridSize::Fill), &[]),
    familiar(
        "Radar",
        || grid(GridStyle::Polar, GridSize::Pixels),
        &[
            ("Width", Number(160.0)),
            ("Height", Number(100.0)),
            ("Rings", Number(3.0)),
            ("Spokes", Number(12.0)),
            ("CentreLines", OnOff(true)),
        ],
    ),
    shape(CUSTOM_PRESET, custom),
    shape("Audio", || Shape::Audio(Audio::default())),
    familiar("Circle", || Shape::Ellipse, &[]),
    familiar("Square", || Shape::Rectangle, &[]),
    familiar(
        "Rounded rectangle",
        || Shape::Rectangle,
        &[
            ("Width", Number(60.0)),
            ("Height", Number(30.0)),
            ("RoundedCorners", OnOff(true)),
            ("CornerRadius", Number(8.0)),
        ],
    ),
    familiar(
        "Capsule",
        || Shape::Rectangle,
        &[
            ("Width", Number(60.0)),
            ("Height", Number(20.0)),
            ("RoundedCorners", OnOff(true)),
            ("CornerRadius", Number(10.0)),
        ],
    ),
    familiar(
        "Bar",
        || Shape::Rectangle,
        &[("Width", Number(100.0)), ("Height", Number(10.0))],
    ),
    familiar(
        "Equal-sided triangle",
        || Shape::Triangle,
        &[("Height", Number(35.0))],
    ),
    familiar(
        "Right triangle",
        || Shape::Triangle,
        &[("TopPointPosition", Number(-1.0))],
    ),
    familiar(
        "Diamond",
        || Shape::Polygon,
        &[("Sides", Number(4.0)), ("Width", Number(30.0))],
    ),
    familiar("Hexagon", || Shape::Polygon, &[]),
    familiar(
        "Parallelogram",
        || Shape::Trapezoid,
        &[
            ("BottomWidth", Number(50.0)),
            ("TopWidth", Number(50.0)),
            ("TopOffset", Number(15.0)),
        ],
    ),
    familiar("Curve", line, &[("BendAmount", Number(20.0))]),
    familiar("Dashed line", line, &[("Dashed", OnOff(true))]),
    familiar("Polyline", path, &[]),
    familiar("Closed outline", path, &[("Closed", OnOff(true))]),
    familiar(
        "Half circle",
        || Shape::Arc,
        &[("StartAngle", Number(180.0)), ("Sweep", Number(180.0))],
    ),
    familiar("Ring", || Shape::Arc, &[("Sweep", Number(360.0))]),
    familiar(
        "Pie wedge",
        || Shape::Arc,
        &[
            ("StartAngle", Number(270.0)),
            ("Sweep", Number(90.0)),
            ("Thickness", Number(20.0)),
        ],
    ),
    familiar(
        "Arc band",
        || Shape::Arc,
        &[("Sweep", Number(120.0)), ("Thickness", Number(10.0))],
    ),
    familiar("X", || Shape::Cross, &[("Angle", Number(45.0))]),
    familiar("Chevron", || Shape::Arrow, &[("Shaft", OnOff(false))]),
];

/// Each shape's own settings with their starting values, in the design doc's order. Names are the
/// labels in one word with capitals (D33).
fn own_settings(shape: &Shape) -> &'static [(&'static str, SettingValue)] {
    match shape {
        Shape::Ellipse => &[("Width", Number(20.0)), ("Height", Number(20.0))],
        Shape::Rectangle => &[
            ("Width", Number(40.0)),
            ("Height", Number(40.0)),
            ("RoundedCorners", OnOff(false)),
            ("CornerRadius", Number(6.0)),
        ],
        // WHY: −1 puts the top point over the left edge, 0 over the centre, 1 over the right
        // edge, like an anchor's X (Krondor, 2026-12-11).
        Shape::Triangle => &[
            ("Width", Number(40.0)),
            ("Height", Number(40.0)),
            ("TopPointPosition", Number(0.0)),
        ],
        Shape::Polygon => &[
            ("Sides", Number(6.0)),
            ("Width", Number(40.0)),
            ("Height", Number(40.0)),
            ("StartAngle", Number(270.0)),
            ("CornerRadius", Number(0.0)),
        ],
        Shape::Trapezoid => &[
            ("BottomWidth", Number(60.0)),
            ("TopWidth", Number(30.0)),
            ("Height", Number(30.0)),
            ("TopOffset", Number(0.0)),
        ],
        Shape::Star => &[
            ("PointCount", Number(5.0)),
            ("OuterRadius", Number(20.0)),
            ("InnerRadius", Number(8.0)),
            ("StartAngle", Number(270.0)),
        ],
        Shape::Line(_) => &[
            ("Thickness", Number(2.0)),
            ("BendAmount", Number(0.0)),
            ("Dashed", OnOff(false)),
            ("DashLength", Number(6.0)),
            ("GapLength", Number(4.0)),
        ],
        Shape::Path(_) => &[
            ("Thickness", Number(2.0)),
            ("Closed", OnOff(false)),
            ("Dashed", OnOff(false)),
            ("DashLength", Number(6.0)),
            ("GapLength", Number(4.0)),
        ],
        Shape::Arc => &[
            ("Radius", Number(20.0)),
            ("StartAngle", Number(0.0)),
            ("Sweep", Number(270.0)),
            ("Thickness", Number(4.0)),
        ],
        Shape::Cross => &[
            ("ArmLength", Number(20.0)),
            ("ArmThickness", Number(4.0)),
            ("Angle", Number(0.0)),
        ],
        Shape::Arrow => &[
            ("Length", Number(40.0)),
            ("HeadWidth", Number(16.0)),
            ("HeadLength", Number(12.0)),
            ("Shaft", OnOff(true)),
            ("ShaftThickness", Number(4.0)),
            ("Angle", Number(270.0)),
        ],
        Shape::Crosshair => &[
            ("ArmLength", Number(12.0)),
            ("Thickness", Number(2.0)),
            ("CentreGap", Number(4.0)),
            ("CentreDot", OnOff(false)),
        ],
        Shape::TickMarks => &[
            ("Count", Number(9.0)),
            ("Radius", Number(40.0)),
            ("TickLength", Number(6.0)),
            ("Thickness", Number(2.0)),
            ("StartAngle", Number(135.0)),
            ("Sweep", Number(270.0)),
        ],
        Shape::BracketCorners => &[
            ("Width", Number(60.0)),
            ("Height", Number(40.0)),
            ("CornerArmLength", Number(10.0)),
            ("Thickness", Number(2.0)),
        ],
        Shape::Heart => &[("Size", Number(30.0)), ("WidthToHeightRatio", Number(1.0))],
        // WHY: a WrapWidth of 0 wraps at the window's edge (D57). The typewriter is on Kinesis
        // (D69).
        Shape::TextBox(_) | Shape::TextCanvas(_) => &[
            ("FontSize", Number(16.0)),
            ("Bold", OnOff(false)),
            ("Italic", OnOff(false)),
            ("WrapWidth", Number(0.0)),
        ],
        // WHY: those of all three styles, so changing the style and back keeps them.
        Shape::Grid(_) => &[
            ("Width", Number(120.0)),
            ("Height", Number(120.0)),
            ("Columns", Number(6.0)),
            ("Rows", Number(6.0)),
            ("Subdivisions", Number(0.0)),
            ("Rings", Number(4.0)),
            ("Spokes", Number(8.0)),
            ("StartAngle", Number(270.0)),
            ("Thickness", Number(1.0)),
            ("DotSize", Number(2.0)),
            ("Border", OnOff(true)),
            ("CentreLines", OnOff(false)),
        ],
        // WHY: `Thickness` is only drawn while it is not closed.
        Shape::Custom(_) => &[
            ("Steps", Number(240.0)),
            ("Closed", OnOff(true)),
            ("Thickness", Number(2.0)),
        ],
        Shape::Audio(_) => &[("Volume", Number(1.0))],
    }
}

const fn shape(name: &'static str, shape: fn() -> Shape) -> Preset {
    familiar(name, shape, &[])
}

const fn familiar(
    name: &'static str,
    shape: fn() -> Shape,
    changes: &'static [(&'static str, SettingValue)],
) -> Preset {
    Preset {
        name,
        shape,
        changes,
    }
}

fn line() -> Shape {
    Shape::Line(Line {
        points: [Point::new(-30.0, 0.0), Point::new(30.0, 0.0)],
        end_caps: EndCaps::Round,
    })
}

fn path() -> Shape {
    let points = [(-30.0, 10.0), (0.0, -10.0), (30.0, 10.0)];
    let straight = points.map(|(x, y)| (Point::new(x, y), Join::default()));
    Shape::Path(Path::new(straight.into()))
}

/// The formula a custom shape starts with: a flower, which reads [`CUSTOM_VALUES`].
const CUSTOM_FORMULA: &str = "\
r = Size * (1 + Wobble * sin(t * Petals * 2 * pi))
x = cos(t * 2 * pi) * r
y = sin(t * 2 * pi) * r";

/// The values a custom shape starts with. They can be taken away, like any the user adds.
const CUSTOM_VALUES: [(&str, f64); 3] = [("Size", 40.0), ("Wobble", 0.25), ("Petals", 6.0)];

fn custom() -> Shape {
    Shape::Custom(Custom {
        formula: CUSTOM_FORMULA.to_owned(),
        made_from: None,
    })
}

fn grid(style: GridStyle, size: GridSize) -> Shape {
    Shape::Grid(Grid { style, size })
}

fn text(words: &str) -> Text {
    Text {
        content: words.to_owned(),
        font_family: None,
        direction: TextDirection::Horizontal,
        alignment: TextAlignment::Center,
        grows: TextGrowth::Both,
    }
}

impl Preset {
    /// The preset with this name, as the picker lists it.
    pub fn named(name: &str) -> Option<&'static Preset> {
        PRESETS.iter().find(|preset| preset.name == name)
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Whether a new one has its Width and Height locked together (D87): one that is no longer what its
    /// name says once they differ.
    pub(crate) fn starts_locked(&self) -> bool {
        matches!(self.name, "Circle" | "Square")
    }

    pub(crate) fn shape(&self) -> Shape {
        (self.shape)()
    }

    /// The shape's settings with this preset's starting values.
    pub(crate) fn settings(&self) -> Vec<Setting> {
        let mut settings = Preset::shape_settings(&self.shape());
        for &(name, value) in self.changes {
            let setting = settings
                .iter_mut()
                .find(|setting| setting.name() == name)
                .expect("every preset changes only settings its shape has (tested)");
            *setting = Setting::new(name, value);
        }
        if matches!(self.shape(), Shape::Custom(_)) {
            let values = CUSTOM_VALUES.map(|(name, value)| Setting::new(name, Number(value)));
            settings.extend(values);
        }
        settings
    }

    /// The settings a shape has, with its own starting values.
    pub(crate) fn shape_settings(shape: &Shape) -> Vec<Setting> {
        own_settings(shape)
            .iter()
            .map(|&(name, value)| Setting::new(name, value))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn every_preset_has_its_own_name_and_changes_only_settings_its_shape_has() {
        let mut names = HashSet::new();
        for preset in PRESETS {
            assert!(names.insert(preset.name), "{} twice", preset.name);
            let own = Preset::shape_settings(&preset.shape());
            for (name, value) in preset.changes {
                let setting = own.iter().find(|setting| setting.name() == *name);
                let same_type = setting.is_some_and(|setting| {
                    std::mem::discriminant(&setting.value()) == std::mem::discriminant(value)
                });
                assert!(same_type, "{}: {name}", preset.name);
            }
        }
    }

    #[test]
    fn the_picker_has_the_15_shapes_the_two_for_text_the_grid_the_custom_one_and_audio() {
        let shapes: HashSet<_> = PRESETS
            .iter()
            .map(|preset| std::mem::discriminant(&preset.shape()))
            .collect();
        assert_eq!(shapes.len(), 20);
    }

    #[test]
    fn setting_names_are_one_word_with_capitals() {
        for preset in PRESETS {
            for setting in preset.settings() {
                let name = setting.name();
                assert!(
                    name.starts_with(|c: char| c.is_ascii_uppercase())
                        && name.chars().all(|c| c.is_ascii_alphanumeric()),
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn familiar_names_set_the_shapes_values() {
        let hexagon = Preset::named("Hexagon").unwrap();
        assert_eq!(hexagon.shape(), Shape::Polygon);
        let sides = hexagon
            .settings()
            .into_iter()
            .find(|setting| setting.name() == "Sides")
            .unwrap();
        assert_eq!(sides.value(), Number(6.0));
        let chevron = Preset::named("Chevron").unwrap().settings();
        assert!(chevron.contains(&Setting::new("Shaft", OnOff(false))));
    }
}
