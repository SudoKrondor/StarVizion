//! An Engram: one stored drawing, a shape with its named settings, and its base look,
//! with no pins. It reads nothing but its own settings; a Synapse moves and changes it (`docs/vizlet-and-node-system.md`,
//! Engrams and Shape Presets; D26, D33).
//!
//! An Engram has no size and no position of its own: its shape's settings say how big it is, and
//! the Kinesis of a Synapse places it ([`crate::Kinesis`]).

use std::collections::BTreeSet;
use std::fmt;
use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::point::{self, Coordinate, Join, Point, Renumbered};
use crate::size_lock::{Size, SizeLock};
use crate::{
    BlendMode, EngramId, FIELD_BLEND_MODE, FIELD_CANVAS, FIELD_COLOUR, FIELD_DASH_SPACING,
    FIELD_DIRECTION, FIELD_END_CAPS, FIELD_FILL, FIELD_FILL_ALPHA, FIELD_GRADIENT_OVER,
    FIELD_GRADIENT_TYPE, FIELD_GRID_SIZE, FIELD_GRID_STYLE, FIELD_LINES_ALIGN, FIELD_LINES_GROW,
    FIELD_OUTLINE, FIELD_OUTLINE_ALIGN, FIELD_OUTLINE_ALPHA, FIELD_OUTLINE_COLOUR,
    FIELD_OUTLINE_ON, FIELD_OUTLINE_STYLE, FIELD_SLIDE_FROM, FIELD_TEXT, FIELD_VISIBLE,
    GradientKind, GradientOver, KINESIS_PROPERTIES, PRESETS, Preset, Rgba, SlideFrom, SoundFile,
    is_glia_property, preset::CUSTOM_PRESET,
};

/// The properties of every Engram's look that have an In Synapse switch, by the name formulas
/// read them by, in the order its node shows them.
pub const LOOK_PROPERTIES: [&str; 11] = [
    FIELD_VISIBLE,
    FIELD_FILL,
    FIELD_COLOUR,
    FIELD_FILL_ALPHA,
    FIELD_OUTLINE_ON,
    FIELD_OUTLINE,
    FIELD_OUTLINE_ALIGN,
    FIELD_OUTLINE_STYLE,
    FIELD_DASH_SPACING,
    FIELD_OUTLINE_COLOUR,
    FIELD_OUTLINE_ALPHA,
];

/// The settings picked from a list that a Synapse can change (D66), by the name formulas read them
/// by: the outline's two, which every Engram has, a Line's ends, which way a Text runs and how its lines lie,
/// and a Grid's two. The shape itself is not one, nor a Text's font, whose names depend on the computer (Refactor 7b).
pub const LIST_PROPERTIES: [&str; 8] = [
    FIELD_OUTLINE_ALIGN,
    FIELD_OUTLINE_STYLE,
    FIELD_END_CAPS,
    FIELD_DIRECTION,
    FIELD_LINES_ALIGN,
    FIELD_LINES_GROW,
    FIELD_GRID_STYLE,
    FIELD_GRID_SIZE,
];

/// The options of the setting picked from a list called `name`, an Engram's, a Kinesis's or a Glia's, as a
/// formula names them, in the order its node shows them; `None` for any other name.
pub fn list_options(name: &str) -> Option<&'static [&'static str]> {
    Some(match name {
        FIELD_OUTLINE_ALIGN => &OutlineAlign::OPTIONS,
        FIELD_OUTLINE_STYLE => &OutlineStyle::OPTIONS,
        FIELD_END_CAPS => &EndCaps::OPTIONS,
        FIELD_DIRECTION => &TextDirection::OPTIONS,
        FIELD_LINES_ALIGN => &TextAlignment::OPTIONS,
        FIELD_LINES_GROW => &TextGrowth::OPTIONS,
        FIELD_GRID_STYLE => &GridStyle::OPTIONS,
        FIELD_GRID_SIZE => &GridSize::OPTIONS,
        FIELD_SLIDE_FROM => &SlideFrom::OPTIONS,
        FIELD_GRADIENT_TYPE => &GradientKind::OPTIONS,
        FIELD_GRADIENT_OVER => &GradientOver::OPTIONS,
        FIELD_BLEND_MODE => &BlendMode::OPTIONS,
        _ => return None,
    })
}

/// Gives a list's enum the names a formula picks its options by (Refactor 7b): `OPTIONS`, in the
/// order of the variants given, `option_name` and `from_option`.
macro_rules! options {
    ($list:ident { $($variant:ident = $name:literal),+ $(,)? }) => {
        impl $list {
            /// Its options, as a formula names them.
            pub const OPTIONS: [&'static str; [$($name),+].len()] = [$($name),+];

            /// What a formula calls this option.
            pub fn option_name(self) -> &'static str {
                match self {
                    $($list::$variant => $name,)+
                }
            }

            /// The option a formula calls `name`, written as it is: `Dashed`, not `dashed`.
            pub fn from_option(name: &str) -> Option<$list> {
                match name {
                    $($name => Some($list::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

pub(crate) use options;

options!(OutlineAlign {
    Inside = "Inside",
    Centre = "Centre",
    Outside = "Outside",
});
options!(OutlineStyle {
    Solid = "Solid",
    Dashed = "Dashed",
    Dotted = "Dotted",
});
options!(EndCaps {
    Flat = "Flat",
    Round = "Round",
    Square = "Square",
});
options!(TextDirection {
    Horizontal = "Horizontal",
    UpsideDown = "UpsideDown",
    Up = "Up",
    Down = "Down",
    Upright = "Upright",
});
// WHY: the node says "centre", and Outline alignment's option is `Centre` too.
options!(TextAlignment {
    Left = "Left",
    Center = "Centre",
    Right = "Right",
});
options!(TextGrowth {
    Up = "Up",
    Both = "Both",
    Down = "Down",
});
options!(GridStyle {
    Lines = "Lines",
    Dots = "Dots",
    Polar = "Polar",
});
options!(GridSize {
    Fill = "Fill",
    Pixels = "Pixels",
});

/// One Engram. It belongs to one Vizlet (D77). Its values are plain values set in the editor, not
/// StarCalc. Its settings always match its shape: they change only together, through a
/// [`Preset`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "StoredEngram")]
pub struct Engram {
    id: EngramId,
    pub name: String,
    shape: Shape,
    /// The preset the shape was picked as ("Hexagon"), shown in the picker. Editing a setting
    /// keeps it.
    preset: String,
    settings: Vec<Setting>,
    pub look: Look,
    /// The In Synapse switches that are on, each one the Engram has: a property's name, or a
    /// point's for both its coordinates (`P5`).
    in_synapse: BTreeSet<String>,
    /// While its Width and Height are locked together.
    size_lock: Option<SizeLock>,
}

/// What an Engram draws, with the values a shape has that are not settings: points and text.
/// The 15 shapes of D33, the two of the Text kind (D68), the Grid (D86) and the one typed as a formula
/// (D76), and Audio, which is heard and not seen (D105); Bitmap comes later.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Ellipse,
    Rectangle,
    Triangle,
    Polygon,
    Trapezoid,
    Star,
    Line(Line),
    Path(Path),
    Arc,
    Cross,
    Arrow,
    Crosshair,
    TickMarks,
    BracketCorners,
    Heart,
    /// A label: its words are typed on it, or driven.
    TextBox(Text),
    /// Text from a plugin: its words come only from a Synapse's Canvas formula, so its own are
    /// always empty.
    TextCanvas(Text),
    /// A plain background of evenly spaced lines or dots, or rings and spokes.
    Grid(Grid),
    /// Drawn by the formula typed on it.
    Custom(Custom),
    /// A sound: it draws nothing and has no look.
    Audio(Audio),
}

/// The kinds of shape: the three of D33, the Grid and the sound. Bitmap comes later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeKind {
    /// Line and Path: drawn through their points.
    Points,
    /// Drawn by a formula with settings; natively in Rust while the formula is a preset's (D36).
    Formula,
    Text,
    /// Drawn in the app's own way, with no formula to change.
    Grid,
    /// Heard, not drawn.
    Sound,
}

/// A Line: strictly two points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    /// Its start and its end.
    pub points: [Point; 2],
    /// A Synapse drives it once its In Synapse switch is on, by its option's name (Refactor 7b).
    pub end_caps: EndCaps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndCaps {
    Flat,
    Round,
    Square,
}

/// What a Grid has besides its settings. It has the settings of every style, and uses those of the one
/// it has ([`Engram::uses_setting`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grid {
    pub style: GridStyle,
    pub size: GridSize,
}

/// What a Grid is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridStyle {
    Lines,
    /// A dot where two lines would cross.
    Dots,
    /// Rings and spokes.
    Polar,
}

/// How big a Grid is (D86).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridSize {
    /// As big as the Vizlet's window, whatever its size; a polar one stretches into ovals (D91).
    Fill,
    /// Its Width and Height.
    Pixels,
}

impl Grid {
    /// Whether the setting called `name` changes what it draws.
    fn uses(self, name: &str) -> bool {
        match name {
            "Width" | "Height" => self.size == GridSize::Pixels,
            "Columns" | "Rows" => self.style != GridStyle::Polar,
            "Subdivisions" => self.style == GridStyle::Lines,
            "DotSize" => self.style == GridStyle::Dots,
            "Rings" | "Spokes" | "StartAngle" => self.style == GridStyle::Polar,
            "Thickness" | "CentreLines" => self.style != GridStyle::Dots,
            _ => true,
        }
    }
}

/// A Path: a line through any number of points, closed or not (its Closed setting), in one part or,
/// with breaks, in several.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Path {
    points: Vec<Point>,
    /// One for each point.
    joins: Vec<Join>,
}

impl Path {
    /// A Path through `points`, each with how it is joined to the one before it. The first starts the
    /// first part, so a break before it is left out.
    pub fn new(points: Vec<(Point, Join)>) -> Path {
        let (points, mut joins): (Vec<Point>, Vec<Join>) = points.into_iter().unzip();
        if let Some(first) = joins.first_mut() {
            first.after_break = false;
        }
        Path { points, joins }
    }

    /// The join of the point at `was` once only the points in `kept` are left: it starts its part if
    /// the points that did are gone.
    fn join_among(&self, was: usize, kept: &BTreeSet<usize>) -> Join {
        let join = self.joins[was];
        let mut gone_before = (0..was).rev().take_while(|before| !kept.contains(before));
        Join {
            after_break: join.after_break
                || gone_before.any(|before| self.joins[before].after_break),
            ..join
        }
    }
}

/// What a custom shape has besides its settings: three every one has, then the values the user
/// added, in the order added ([`Engram::add_value`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Custom {
    /// Lines of StarCalc as typed, `x = ...` and `y = ...` among them: compiled by the app, never here.
    pub formula: String,
    /// The preset it was made from by editing that preset's formula ("Star"), which "Back to" puts
    /// back (Refactor 23b); `None` for one picked as Custom formula.
    #[serde(default)]
    pub made_from: Option<String>,
}

/// What an Audio has besides its settings, which is its Volume.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Audio {
    /// The sound it plays; `None` until one is picked.
    pub file: Option<SoundFile>,
}

/// What a Text box and a Text canvas have besides their settings, which are the same: the font size,
/// bold, italic, the type-writer effect and the wrap width.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Text {
    /// The words of a Text box. On a Text canvas they are empty, but in the copy a Synapse changes.
    pub content: String,
    /// `None` uses the bundled font.
    pub font_family: Option<String>,
    /// Which way its lines run and its letters are turned (D107). Left out of the file when horizontal.
    #[serde(default, skip_serializing_if = "TextDirection::is_horizontal")]
    pub direction: TextDirection,
    /// Where each line sits: left, centre or right of the point its Kinesis places.
    pub alignment: TextAlignment,
    /// Which way more lines grow from that point (D56). Left out of the file when both ways.
    #[serde(default, skip_serializing_if = "TextGrowth::is_both")]
    pub grows: TextGrowth,
}

/// Which way a Text's lines run, how its letters are turned, and so where its next line goes (D107). Left,
/// right, up and down of its other settings go by it: reading up, the left end of a line is its bottom.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextDirection {
    /// To the right, the next line below.
    #[default]
    Horizontal,
    /// Horizontal turned half round: to the left, the next line above.
    UpsideDown,
    /// Up, the letters turned left, the next line to the right.
    Up,
    /// Down, the letters turned right, the next line to the left.
    Down,
    /// Down, the letters not turned but under each other, the next line to the left.
    Upright,
}

impl TextDirection {
    pub fn is_horizontal(&self) -> bool {
        *self == TextDirection::Horizontal
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlignment {
    Left,
    Center,
    Right,
}

/// Which way a Text of several lines grows from the point its Kinesis places (D56): up, so its last
/// line stays there and a chat rises as lines come in, down from its first line, or both ways
/// with the point in its middle.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextGrowth {
    Up,
    #[default]
    Both,
    Down,
}

impl TextGrowth {
    pub fn is_both(&self) -> bool {
        *self == TextGrowth::Both
    }
}

/// One named setting of a shape, such as a Rectangle's `Width`. Its name and type never change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Setting {
    name: String,
    /// With a formula, what that gave when it was typed: what is drawn if it gives nothing.
    value: SettingValue,
    /// StarCalc that gives the number from the Engram's other settings, such as `Radius * 2` (D67,
    /// D76).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    formula: Option<String>,
}

/// A setting's value: a number (logical pixels, degrees or a count) or on/off.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SettingValue {
    Number(f64),
    OnOff(bool),
}

/// A number of an Engram as it is now: a number setting, or a coordinate of a point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EngramNumber<'a> {
    pub value: f64,
    /// The formula the value comes from, if it is not a plain number.
    pub formula: Option<&'a str>,
}

/// Why a value cannot go into a setting.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingError {
    /// A number for an on/off setting, or on/off for a number.
    WrongType { name: String },
    /// Infinity or not a number, which no shape can draw and a file cannot hold.
    NotFinite { name: String },
}

/// Why a name cannot be given to a value of a custom shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueNameError {
    /// Not a letter or `_`, then letters, digits or `_`.
    NotAName(String),
    /// A property, a point or a setting has it, or the shape's formula means something else by it.
    Taken(String),
}

/// The base look every shape has.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Look {
    /// Whether areas are filled. Lines and words are drawn either way.
    pub fill: bool,
    /// The fill's, and that of lines and words.
    pub color: Rgba,
    /// 0.0 (invisible) to 1.0, on top of `color`'s own alpha.
    pub fill_alpha: f64,
    /// Whether the edge of areas is drawn, over the fill.
    pub outline: bool,
    /// In logical pixels.
    pub outline_thickness: f64,
    /// Where the outline lies on the edge: inside it, on it or outside it.
    #[serde(default)]
    pub outline_align: OutlineAlign,
    /// A whole line, dashes or dots.
    #[serde(default)]
    pub outline_style: OutlineStyle,
    /// The gap between two dashes or two dots of the outline, in logical pixels.
    #[serde(default = "Look::default_dash_spacing")]
    pub dash_spacing: f64,
    /// `None` while the outline has the fill's colour, whatever changes that.
    pub outline_color: Option<Rgba>,
    /// 0.0 (invisible) to 1.0.
    pub outline_alpha: f64,
    pub shown: bool,
}

/// Where an outline lies on the edge of a shape (plan 1.4, LOOK). The outline of every Engram made
/// before Refactor 7 lies on it, in the middle.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutlineAlign {
    /// Wholly inside the edge, so the shape is no bigger than without an outline.
    Inside,
    #[default]
    Centre,
    /// Wholly outside the edge, so the outline covers none of the fill.
    Outside,
}

/// How an outline is drawn: a whole line, dashes three times as long as it is thick, or round dots
/// as wide as it is thick, each [`Look::dash_spacing`] apart (the mockup's drawing).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutlineStyle {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

impl Engram {
    /// A new Engram drawing `preset`'s shape with its starting settings. A Synapse can
    /// change its Fill colour, and the words of a Text box or a Text canvas; every other In Synapse switch is off.
    pub fn new(name: &str, preset: &Preset, look: Look) -> Engram {
        let mut engram = Engram {
            id: EngramId::generate(),
            name: name.to_owned(),
            shape: Shape::Ellipse,
            preset: String::new(),
            settings: Vec::new(),
            look,
            in_synapse: BTreeSet::from([FIELD_COLOUR.to_owned()]),
            size_lock: None,
        };
        engram.apply_preset(preset);
        engram
    }

    /// Makes this another Engram that is the same in everything but its id.
    pub(crate) fn renew_id(&mut self) {
        self.id = EngramId::generate();
    }

    pub fn id(&self) -> EngramId {
        self.id
    }

    pub fn shape(&self) -> &Shape {
        &self.shape
    }

    pub fn preset(&self) -> &str {
        &self.preset
    }

    /// The shape's settings, in the order the preset table lists them.
    pub fn settings(&self) -> &[Setting] {
        &self.settings
    }

    /// Whether the setting called `name` does anything as the shape is now. Only a Grid has settings that
    /// do not: those of its other styles, and Width and Height while it fills the window. They keep their
    /// values, and are neither shown nor a property a Synapse can change.
    pub fn uses_setting(&self, name: &str) -> bool {
        match &self.shape {
            Shape::Grid(grid) => grid.uses(name),
            _ => true,
        }
    }

    /// Its settings that do something as the shape is now, in their order.
    pub fn used_settings(&self) -> impl Iterator<Item = &Setting> {
        let settings = self.settings.iter();
        settings.filter(|setting| self.uses_setting(&setting.name))
    }

    /// Whether it is as big as the window it is drawn in: a Grid set to Fill.
    pub fn fills_window(&self) -> bool {
        matches!(&self.shape, Shape::Grid(grid) if grid.size == GridSize::Fill)
    }

    pub fn settings_mut(&mut self) -> &mut [Setting] {
        &mut self.settings
    }

    /// The value of the setting with this name, if the shape has one.
    pub fn setting(&self, name: &str) -> Option<SettingValue> {
        self.settings
            .iter()
            .find(|setting| setting.name == name)
            .map(|setting| setting.value)
    }

    /// The points of a Line or a Path, in order; none for another shape.
    pub fn points(&self) -> &[Point] {
        match &self.shape {
            Shape::Line(line) => &line.points,
            Shape::Path(path) => &path.points,
            _ => &[],
        }
    }

    /// How each of a Path's points is joined to the one before it, in the order of
    /// [`Engram::points`]; none for another shape.
    pub fn joins(&self) -> &[Join] {
        match &self.shape {
            Shape::Path(path) => &path.joins,
            _ => &[],
        }
    }

    /// The parts a Path's breaks make of it, each as places in [`Engram::points`]; none for another
    /// shape.
    pub fn parts(&self) -> Vec<Range<usize>> {
        let mut parts: Vec<Range<usize>> = Vec::new();
        for (index, join) in self.joins().iter().enumerate() {
            match parts.last_mut() {
                Some(part) if !join.after_break => part.end = index + 1,
                _ => parts.push(index..index + 1),
            }
        }
        parts
    }

    /// Joins the Path's point at `index` to the one before it as `join` says. A break before the first
    /// point is left out. Nothing happens on another shape, without such a point, or for a bend that
    /// is not finite.
    pub fn set_join(&mut self, index: usize, join: Join) {
        let Shape::Path(path) = &mut self.shape else {
            return;
        };
        let Some(there) = path.joins.get_mut(index).filter(|_| join.bend.is_finite()) else {
            return;
        };
        *there = Join {
            // WHY: -0 becomes 0, which would otherwise be written as `-0`.
            bend: join.bend + 0.0,
            after_break: join.after_break && index > 0,
        };
    }

    /// The name of the point at `index` in [`Engram::points`], which its In Synapse switch has too:
    /// `Start` and `End` on a Line, `P1` and on on a Path. Its coordinates are `P1X` and `P1Y`.
    pub fn point_name(&self, index: usize) -> String {
        match self.shape {
            Shape::Line(_) => point::line_point_name(index),
            _ => point::path_point_name(index),
        }
    }

    /// Which point is called `name`.
    fn point_at(&self, name: &str) -> Option<usize> {
        let index = match self.shape {
            Shape::Line(_) => point::line_point(name),
            Shape::Path(_) => point::path_point(name),
            _ => None,
        };
        index.filter(|&index| index < self.points().len())
    }

    fn coordinate(&self, name: &str) -> Option<&Coordinate> {
        let index = self.point_at(point::point_of_coordinate(name)?)?;
        let point = &self.points()[index];
        Some(if name.ends_with('X') {
            &point.x
        } else {
            &point.y
        })
    }

    fn coordinate_mut(&mut self, name: &str) -> Option<&mut Coordinate> {
        let index = self.point_at(point::point_of_coordinate(name)?)?;
        let points: &mut [Point] = match &mut self.shape {
            Shape::Line(line) => &mut line.points,
            Shape::Path(path) => &mut path.points,
            _ => return None,
        };
        let point = &mut points[index];
        Some(if name.ends_with('X') {
            &mut point.x
        } else {
            &mut point.y
        })
    }

    /// The number called `name`: a number setting (`Width`) or a point's coordinate (`P5X`).
    pub fn number(&self, name: &str) -> Option<EngramNumber<'_>> {
        if let Some(coordinate) = self.coordinate(name) {
            return Some(EngramNumber {
                value: coordinate.value,
                formula: coordinate.formula(),
            });
        }
        let setting = self.settings.iter().find(|setting| setting.name == name)?;
        match setting.value {
            SettingValue::Number(value) => Some(EngramNumber {
                value,
                formula: setting.formula(),
            }),
            SettingValue::OnOff(_) => None,
        }
    }

    /// Where the number called `name` and its formula are kept.
    fn number_mut(&mut self, name: &str) -> Option<(&mut f64, &mut Option<String>)> {
        if self.coordinate(name).is_some() {
            let coordinate = self.coordinate_mut(name)?;
            return Some((&mut coordinate.value, &mut coordinate.formula));
        }
        let mut settings = self.settings.iter_mut();
        let setting = settings.find(|setting| setting.name == name)?;
        match &mut setting.value {
            SettingValue::Number(value) => Some((value, &mut setting.formula)),
            SettingValue::OnOff(_) => None,
        }
    }

    /// Makes the number called `name` a plain `value`; a formula it had goes. Returns whether
    /// anything changed: nothing does without such a number, or if `value` is not finite.
    pub fn set_number(&mut self, name: &str, value: f64) -> bool {
        let Some((number, formula)) = self.number_mut(name).filter(|_| value.is_finite()) else {
            return false;
        };
        let changed = *number != value || formula.is_some();
        *number = value;
        *formula = None;
        changed
    }

    /// Gives the number called `name` a formula, as typed: it is compiled by the app, never here.
    /// Its value stays what it was. Nothing happens without such a number.
    pub fn set_formula(&mut self, name: &str, formula: &str) {
        if let Some((_, stored)) = self.number_mut(name) {
            *stored = Some(formula.to_owned());
        }
    }

    /// Changes what the formula of the number called `name` gives, and keeps the formula. Returns
    /// whether it changed: nothing does without such a number, or if `value` is not finite.
    pub fn set_result(&mut self, name: &str, value: f64) -> bool {
        let Some((number, _)) = self.number_mut(name).filter(|_| value.is_finite()) else {
            return false;
        };
        let changed = *number != value;
        *number = value;
        changed
    }

    /// The names and formulas of the numbers that have one: the settings, then the coordinates.
    pub fn formulas(&self) -> Vec<(String, &str)> {
        let settings = self.settings.iter();
        let mut formulas: Vec<(String, &str)> = settings
            .filter_map(|setting| Some((setting.name.clone(), setting.formula()?)))
            .collect();
        for (index, point) in self.points().iter().enumerate() {
            for (axis, coordinate) in [("X", &point.x), ("Y", &point.y)] {
                if let Some(formula) = coordinate.formula() {
                    formulas.push((self.point_name(index) + axis, formula));
                }
            }
        }
        formulas
    }

    /// Whether it has a property called `name` that a Synapse can change: one of its look, a
    /// setting of its shape, a coordinate of one of its points (`P5X`), or the words of a Text box
    /// (`Text`) or a Text canvas (`Canvas`).
    pub fn has_property(&self, name: &str) -> bool {
        (LOOK_PROPERTIES.contains(&name) && self.is_drawn())
            || self.option(name).is_some()
            || (self.setting(name).is_some() && self.uses_setting(name))
            || self.coordinate(name).is_some()
            || self.words_property() == Some(name)
    }

    /// Whether it draws anything, and so has a look: everything but a sound.
    pub fn is_drawn(&self) -> bool {
        !matches!(self.shape, Shape::Audio(_))
    }

    /// Whether it has an inside, which its Fill fills. What is only a stroke has none (D92): a Line, a Path or a
    /// shape of the user's own that is not closed, and the shapes made of lines.
    pub fn has_inside(&self) -> bool {
        match &self.shape {
            Shape::Path(_) | Shape::Custom(_) => {
                self.setting("Closed") == Some(SettingValue::OnOff(true))
            }
            Shape::Line(_)
            | Shape::Crosshair
            | Shape::TickMarks
            | Shape::BracketCorners
            | Shape::Grid(_)
            | Shape::Audio(_) => false,
            Shape::Ellipse
            | Shape::Rectangle
            | Shape::Triangle
            | Shape::Polygon
            | Shape::Trapezoid
            | Shape::Star
            | Shape::Arc
            | Shape::Cross
            | Shape::Arrow
            | Shape::Heart
            | Shape::TextBox(_)
            | Shape::TextCanvas(_) => true,
        }
    }

    /// Whether it has an In Synapse switch called `name`: every property has one, but the two
    /// coordinates of a point share the point's (`P5`).
    fn has_switch(&self, name: &str) -> bool {
        self.point_at(name).is_some() || (self.has_property(name) && switch_of(name) == name)
    }

    /// Whether the In Synapse switch of the property or point called `name` is on: the Synapses
    /// this Engram reaches have a row for it, and may change it.
    pub fn in_synapse(&self, name: &str) -> bool {
        self.in_synapse.contains(switch_of(name))
    }

    /// The In Synapse switches that are on: properties, and points for both their coordinates.
    pub fn properties_in_synapse(&self) -> impl Iterator<Item = &str> {
        self.in_synapse.iter().map(String::as_str)
    }

    /// Turns the In Synapse switch of the property or point called `name` on or off; a coordinate
    /// has its point's. Nothing happens for one it does not have.
    pub fn set_in_synapse(&mut self, name: &str, on: bool) {
        let name = switch_of(name);
        if !on {
            self.in_synapse.remove(name);
        } else if self.has_switch(name) {
            self.in_synapse.insert(name.to_owned());
        }
    }

    /// The option the setting picked from a list called `name` has now, as a formula names it
    /// (`Dashed`); `None` for one this Engram does not have ([`LIST_PROPERTIES`]).
    pub fn option(&self, name: &str) -> Option<&'static str> {
        if !self.is_drawn() {
            return None;
        }
        let look = &self.look;
        Some(match (name, &self.shape) {
            (FIELD_OUTLINE_ALIGN, _) => look.outline_align.option_name(),
            (FIELD_OUTLINE_STYLE, _) => look.outline_style.option_name(),
            (FIELD_END_CAPS, Shape::Line(line)) => line.end_caps.option_name(),
            (FIELD_DIRECTION, Shape::TextBox(text) | Shape::TextCanvas(text)) => {
                text.direction.option_name()
            }
            (FIELD_LINES_ALIGN, Shape::TextBox(text) | Shape::TextCanvas(text)) => {
                text.alignment.option_name()
            }
            (FIELD_LINES_GROW, Shape::TextBox(text) | Shape::TextCanvas(text)) => {
                text.grows.option_name()
            }
            (FIELD_GRID_STYLE, Shape::Grid(grid)) => grid.style.option_name(),
            (FIELD_GRID_SIZE, Shape::Grid(grid)) => grid.size.option_name(),
            _ => return None,
        })
    }

    /// Picks the option called `option` for the setting picked from a list called `name`.
    /// Returns whether it changed: nothing does for a setting this Engram does not have, or a
    /// name that is not one of its options. The In Synapse switches of settings that do nothing any more
    /// go ([`Engram::uses_setting`]).
    pub fn set_option(&mut self, name: &str, option: &str) -> bool {
        let changed = self.drive_option(name, option);
        if changed {
            self.drop_switches_it_lacks();
        }
        changed
    }

    /// [`Engram::set_option`] by a Synapse, on the copy it draws: every In Synapse switch stays, as the
    /// option may be another one a moment later.
    pub fn drive_option(&mut self, name: &str, option: &str) -> bool {
        if !self.is_drawn() {
            return false;
        }
        fn pick<T: PartialEq>(place: &mut T, picked: Option<T>) -> bool {
            match picked {
                Some(picked) if *place != picked => {
                    *place = picked;
                    true
                }
                _ => false,
            }
        }
        let look = &mut self.look;
        match (name, &mut self.shape) {
            (FIELD_OUTLINE_ALIGN, _) => {
                pick(&mut look.outline_align, OutlineAlign::from_option(option))
            }
            (FIELD_OUTLINE_STYLE, _) => {
                pick(&mut look.outline_style, OutlineStyle::from_option(option))
            }
            (FIELD_END_CAPS, Shape::Line(line)) => {
                pick(&mut line.end_caps, EndCaps::from_option(option))
            }
            (FIELD_DIRECTION, Shape::TextBox(text) | Shape::TextCanvas(text)) => {
                pick(&mut text.direction, TextDirection::from_option(option))
            }
            (FIELD_LINES_ALIGN, Shape::TextBox(text) | Shape::TextCanvas(text)) => {
                pick(&mut text.alignment, TextAlignment::from_option(option))
            }
            (FIELD_LINES_GROW, Shape::TextBox(text) | Shape::TextCanvas(text)) => {
                pick(&mut text.grows, TextGrowth::from_option(option))
            }
            (FIELD_GRID_STYLE, Shape::Grid(grid)) => {
                pick(&mut grid.style, GridStyle::from_option(option))
            }
            (FIELD_GRID_SIZE, Shape::Grid(grid)) => {
                pick(&mut grid.size, GridSize::from_option(option))
            }
            _ => false,
        }
    }

    fn drop_switches_it_lacks(&mut self) {
        let mut kept = std::mem::take(&mut self.in_synapse);
        kept.retain(|name| self.has_switch(name));
        self.in_synapse = kept;
    }

    /// The property a Synapse changes its words by; `None` for a shape without words.
    fn words_property(&self) -> Option<&'static str> {
        match self.shape {
            Shape::TextBox(_) => Some(FIELD_TEXT),
            Shape::TextCanvas(_) => Some(FIELD_CANVAS),
            _ => None,
        }
    }

    /// Switches to `preset`'s shape and settings. The look stays (*Krondor,
    /// 2026-12-05*). The In Synapse switches of the
    /// properties the new shape has too stay as they are, and a shape turned into a Text box or a
    /// Text canvas has its words on. Between those two everything stays but the words (D68). A custom shape
    /// and an Audio stay as they are when picked again, so the formula or the file is not lost. Width and Height are locked
    /// together for a preset that starts so, and for no other (D87).
    pub fn apply_preset(&mut self, preset: &Preset) {
        if matches!(
            (&self.shape, preset.shape()),
            (Shape::Custom(_), Shape::Custom(_)) | (Shape::Audio(_), Shape::Audio(_))
        ) {
            return;
        }
        let words_before = self.words_property();
        let text_before = self.shape.text().cloned();
        self.shape = preset.shape();
        self.preset = preset.name().to_owned();
        match (text_before, self.text_mut()) {
            (Some(before), Some(text)) => {
                let content = std::mem::take(&mut text.content);
                *text = Text { content, ..before };
            }
            _ => self.settings = preset.settings(),
        }
        self.size_lock = None;
        if let Some(sizes) = self.sizes().filter(|_| preset.starts_locked()) {
            self.lock_sizes(sizes);
        }
        self.drop_switches_it_lacks();
        if let Some(words) = self.words_property()
            && words_before != Some(words)
        {
            self.set_in_synapse(words, true);
        }
    }

    /// Its Width and its Height, for a shape that has both.
    pub fn sizes(&self) -> Option<[f64; 2]> {
        let [width, height] = Size::BOTH.map(|size| self.number(size.name()));
        Some([width?.value, height?.value])
    }

    /// The lock on its Width and Height, while it is on.
    pub fn size_lock(&self) -> Option<&SizeLock> {
        self.size_lock.as_ref()
    }

    /// The size that follows the other's formula while the two are locked.
    pub fn follower(&self) -> Option<Size> {
        self.size_lock.as_ref()?.follower()
    }

    /// Locks its Width and Height in the proportion of `sizes`, what the two are now. Nothing happens on
    /// a shape that does not have both.
    pub fn lock_sizes(&mut self, sizes: [f64; 2]) {
        self.stop_following();
        self.size_lock = self.sizes().map(|_| SizeLock::new(sizes));
    }

    /// Takes the lock off. A size that followed the other's formula is a plain number again.
    pub fn unlock_sizes(&mut self) {
        self.stop_following();
        self.size_lock = None;
    }

    /// Makes `size` follow the other by `formula`, that one's formula in proportion. Nothing happens
    /// without a lock that has a proportion.
    pub fn follow(&mut self, size: Size, formula: &str) {
        self.stop_following();
        let Some(lock) = self.size_lock.as_mut().filter(|l| l.proportion.is_some()) else {
            return;
        };
        lock.follower = Some(size);
        self.set_formula(size.name(), formula);
    }

    /// Makes the size that follows the other's formula a plain number, the one it has.
    pub fn stop_following(&mut self) {
        let Some(size) = self
            .size_lock
            .as_mut()
            .and_then(|lock| lock.follower.take())
        else {
            return;
        };
        if let Some(EngramNumber { value, .. }) = self.number(size.name()) {
            self.set_number(size.name(), value);
        }
    }

    /// The words and formatting of a Text box or a Text canvas.
    pub fn text_mut(&mut self) -> Option<&mut Text> {
        match &mut self.shape {
            Shape::TextBox(text) | Shape::TextCanvas(text) => Some(text),
            _ => None,
        }
    }

    /// The file of an Audio; `None` for one without, and for any other shape.
    pub fn sound_file(&self) -> Option<&SoundFile> {
        match &self.shape {
            Shape::Audio(audio) => audio.file.as_ref(),
            _ => None,
        }
    }

    /// Gives an Audio the sound it plays; nothing happens on another shape.
    pub fn set_sound_file(&mut self, file: SoundFile) {
        if let Shape::Audio(audio) = &mut self.shape {
            audio.file = Some(file);
        }
    }

    /// The formula of a custom shape, as typed.
    pub fn custom_formula(&self) -> Option<&str> {
        match &self.shape {
            Shape::Custom(custom) => Some(&custom.formula),
            _ => None,
        }
    }

    /// Changes the formula of a custom shape; nothing happens on another one.
    pub fn set_custom_formula(&mut self, formula: &str) {
        if let Shape::Custom(custom) = &mut self.shape {
            formula.clone_into(&mut custom.formula);
        }
    }

    /// The preset a custom shape was made from by editing its formula ("Star"); `None` for one
    /// picked as Custom formula, and for any other shape.
    pub fn made_from(&self) -> Option<&str> {
        match &self.shape {
            Shape::Custom(custom) => custom.made_from.as_deref(),
            _ => None,
        }
    }

    /// Makes this a custom shape drawn by `formula`, made from the preset it has now (Refactor 23b,
    /// D76). Its settings become the custom shape's: one of the same name and type as a setting every
    /// custom shape has (an Arc's `Thickness`) is that setting, and the others are its values, the
    /// on/off ones too. Each keeps its formula and its In Synapse switch, and Width and Height their lock. Nothing happens on a Line, a
    /// Path, a Text, a Grid, an Audio or a custom shape.
    pub fn make_custom(&mut self, formula: &str) {
        if self.shape.kind() != ShapeKind::Formula || matches!(self.shape, Shape::Custom(_)) {
            return;
        }
        let before = std::mem::take(&mut self.settings);
        self.shape = Shape::Custom(Custom {
            formula: formula.to_owned(),
            made_from: Some(std::mem::take(&mut self.preset)),
        });
        CUSTOM_PRESET.clone_into(&mut self.preset);
        let own = Preset::shape_settings(&self.shape);
        let is_own = |setting: &Setting| own.iter().any(|wanted| wanted.name == setting.name);
        let values = before.iter().filter(|setting| !is_own(setting)).cloned();
        self.settings = carried(own.clone(), &before).chain(values).collect();
    }

    /// Puts back the preset a custom shape was made from, with the values its settings have now;
    /// the formula goes. Returns whether there was one.
    pub fn back_to_preset(&mut self) -> bool {
        let Some(preset) = self.made_from().and_then(Preset::named) else {
            return false;
        };
        let before = std::mem::take(&mut self.settings);
        self.shape = preset.shape();
        self.preset = preset.name().to_owned();
        self.settings = carried(preset.settings(), &before).collect();
        self.drop_switches_it_lacks();
        true
    }

    /// Whether the setting called `name` is a value the user added to a custom shape.
    pub fn is_added_value(&self, name: &str) -> bool {
        matches!(self.shape, Shape::Custom(_))
            && self.setting(name).is_some()
            && !is_own_setting(&self.shape, name)
    }

    /// Adds a value to a custom shape for its formula to read: a number, 0 to start with, after the
    /// ones there are. Nothing happens on another shape.
    ///
    /// # Errors
    ///
    /// If `name` is not a name or is taken. Names only StarCalc knows, such as its functions, are not
    /// looked at.
    pub fn add_value(&mut self, name: &str) -> Result<(), ValueNameError> {
        if !matches!(self.shape, Shape::Custom(_)) {
            return Ok(());
        }
        check_value_name(name)?;
        if self.setting(name).is_some() {
            return Err(ValueNameError::Taken(name.to_owned()));
        }
        self.settings
            .push(Setting::new(name, SettingValue::Number(0.0)));
        Ok(())
    }

    /// Takes away the value called `name` that was added to a custom shape, with its In Synapse switch, and
    /// the lock if it was Width or Height.
    /// Returns whether there was one.
    pub fn remove_value(&mut self, name: &str) -> bool {
        if !self.is_added_value(name) {
            return false;
        }
        if Size::named(name).is_some() {
            self.unlock_sizes();
        }
        self.settings.retain(|setting| setting.name != name);
        self.in_synapse.remove(name);
        true
    }

    /// Gives a Path the points `points`, each with the place in [`Engram::points`] of the point it
    /// was before, or `None` for a new one (Refactor 23c). A point that was one keeps its In Synapse
    /// switch under its new name, and how it is joined; the switches and bends of the points that went
    /// go with them, and a break before them stays. A new point is joined by a straight stretch.
    /// Returns what that did to their names. Nothing happens on another shape.
    pub fn set_path_points(&mut self, points: Vec<(Option<usize>, Point)>) -> Renumbered {
        let Shape::Path(path) = &mut self.shape else {
            return Renumbered::default();
        };
        let before = path.points.len();
        let mut renumbered = Renumbered::default();
        let mut switches: BTreeSet<String> = (self.in_synapse.iter())
            .filter(|name| point::path_point(name).is_none())
            .cloned()
            .collect();
        for (now, (was, _)) in points.iter().enumerate() {
            let Some(was) = was.filter(|was| *was < before) else {
                continue;
            };
            let (old, new) = (point::path_point_name(was), point::path_point_name(now));
            if self.in_synapse.contains(&old) {
                switches.insert(new.clone());
            }
            if old != new {
                renumbered.renamed.push((old, new));
            }
        }
        let kept: BTreeSet<usize> = points.iter().filter_map(|(was, _)| *was).collect();
        renumbered.gone = (0..before)
            .filter(|was| !kept.contains(was))
            .map(point::path_point_name)
            .collect();
        let joined = points.into_iter().map(|(was, point)| {
            let was = was.filter(|was| *was < before);
            let join = was.map(|was| path.join_among(was, &kept));
            (point, join.unwrap_or_default())
        });
        *path = Path::new(joined.collect());
        self.in_synapse = switches;
        renumbered
    }

    /// What a Line Engram has besides its settings.
    pub fn line_mut(&mut self) -> Option<&mut Line> {
        match &mut self.shape {
            Shape::Line(line) => Some(line),
            _ => None,
        }
    }
}

/// `wanted`, each with the value and formula of the setting of the same name and type in `before`,
/// where there is one.
fn carried<'a>(wanted: Vec<Setting>, before: &'a [Setting]) -> impl Iterator<Item = Setting> + 'a {
    wanted.into_iter().map(|wanted| {
        let same = |setting: &&Setting| {
            setting.name == wanted.name && setting.value.same_type(wanted.value)
        };
        before.iter().find(same).cloned().unwrap_or(wanted)
    })
}

/// Whether every shape like `shape` has a setting called `name`.
fn is_own_setting(shape: &Shape, name: &str) -> bool {
    let own = Preset::shape_settings(shape);
    own.iter().any(|setting| setting.name == name)
}

/// Whether a custom shape's value may be called `name`, whatever other values it has.
fn check_value_name(name: &str) -> Result<(), ValueNameError> {
    let mut letters = name.chars();
    let starts = letters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_');
    if !starts || !letters.all(|letter| letter.is_ascii_alphanumeric() || letter == '_') {
        return Err(ValueNameError::NotAName(name.to_owned()));
    }
    let common = [FIELD_TEXT, FIELD_CANVAS];
    let in_the_formula = ["x", "y", "t"];
    let is_point = point::line_point(name).is_some() || point::path_point(name).is_some();
    // WHY: a Synapse has one row for all its Engrams' properties of a name, and a number cannot share
    // it with an on/off setting such as `Dashed`.
    let is_switch = is_preset_switch(name);
    let taken = LOOK_PROPERTIES.contains(&name)
        || LIST_PROPERTIES.contains(&name)
        || KINESIS_PROPERTIES.contains(&name)
        || is_glia_property(name)
        || common.contains(&name)
        || in_the_formula.contains(&name)
        || is_point
        || switch_of(name) != name
        || is_switch;
    if taken {
        return Err(ValueNameError::Taken(name.to_owned()));
    }
    Ok(())
}

/// Whether a preset has an on/off setting called `name`, such as the Arrow's `Shaft`. A custom shape
/// made from that preset keeps it as an on/off value (Refactor 23b).
fn is_preset_switch(name: &str) -> bool {
    PRESETS.iter().any(|preset| {
        let mut own = Preset::shape_settings(&preset.shape()).into_iter();
        own.any(|setting| setting.name == name && matches!(setting.value, SettingValue::OnOff(_)))
    })
}

/// The In Synapse switch of the property called `name`: its point's for a coordinate.
fn switch_of(name: &str) -> &str {
    point::point_of_coordinate(name).unwrap_or(name)
}

impl Shape {
    pub fn kind(&self) -> ShapeKind {
        match self {
            Shape::Line(_) | Shape::Path(_) => ShapeKind::Points,
            Shape::TextBox(_) | Shape::TextCanvas(_) => ShapeKind::Text,
            Shape::Grid(_) => ShapeKind::Grid,
            Shape::Audio(_) => ShapeKind::Sound,
            Shape::Ellipse
            | Shape::Rectangle
            | Shape::Triangle
            | Shape::Polygon
            | Shape::Trapezoid
            | Shape::Star
            | Shape::Arc
            | Shape::Cross
            | Shape::Arrow
            | Shape::Crosshair
            | Shape::TickMarks
            | Shape::BracketCorners
            | Shape::Heart
            | Shape::Custom(_) => ShapeKind::Formula,
        }
    }

    /// The words and formatting of a Text box or a Text canvas.
    pub fn text(&self) -> Option<&Text> {
        match self {
            Shape::TextBox(text) | Shape::TextCanvas(text) => Some(text),
            _ => None,
        }
    }
}

impl Setting {
    pub(crate) fn new(name: &str, value: SettingValue) -> Setting {
        Setting {
            name: name.to_owned(),
            value,
            formula: None,
        }
    }

    /// As the database has it.
    pub(crate) fn read(name: String, value: SettingValue, formula: Option<String>) -> Setting {
        Setting {
            name,
            value,
            formula,
        }
    }

    /// The name a formula reads it by: one word with capitals, `OuterRadius` (D33).
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn value(&self) -> SettingValue {
        self.value
    }

    /// The formula its number comes from, if it is not a plain value.
    pub fn formula(&self) -> Option<&str> {
        self.formula.as_deref()
    }

    /// Gives a number a formula, as typed: it is compiled by the app, never here. The value stays
    /// what it was.
    ///
    /// # Errors
    ///
    /// If the setting is on/off.
    pub fn set_formula(&mut self, formula: &str) -> Result<(), SettingError> {
        if !matches!(self.value, SettingValue::Number(_)) {
            return Err(SettingError::WrongType {
                name: self.name.clone(),
            });
        }
        self.formula = Some(formula.to_owned());
        Ok(())
    }

    /// Changes the value, keeping its type. A formula it had goes.
    ///
    /// # Errors
    ///
    /// If `value` is not the setting's type, or is a number that is not finite. The setting keeps
    /// its value and its formula.
    pub fn set(&mut self, value: SettingValue) -> Result<(), SettingError> {
        if !value.same_type(self.value) {
            return Err(SettingError::WrongType {
                name: self.name.clone(),
            });
        }
        if !value.is_finite() {
            return Err(SettingError::NotFinite {
                name: self.name.clone(),
            });
        }
        self.value = value;
        self.formula = None;
        Ok(())
    }
}

impl SettingValue {
    /// On/off, or a number that is neither infinite nor not a number.
    fn is_finite(self) -> bool {
        match self {
            SettingValue::Number(number) => number.is_finite(),
            SettingValue::OnOff(_) => true,
        }
    }

    fn same_type(self, other: SettingValue) -> bool {
        matches!(
            (self, other),
            (SettingValue::Number(_), SettingValue::Number(_))
                | (SettingValue::OnOff(_), SettingValue::OnOff(_))
        )
    }
}

impl Look {
    /// The gap a new outline's dashes and dots start with, as in the mockup.
    pub const DASH_SPACING: f64 = 4.0;

    fn default_dash_spacing() -> f64 {
        Look::DASH_SPACING
    }

    /// A filled, fully opaque shape of one colour, shown, with no outline and no effects.
    pub fn solid(color: Rgba) -> Look {
        Look {
            fill: true,
            color,
            fill_alpha: 1.0,
            outline: false,
            outline_thickness: 2.0,
            outline_align: OutlineAlign::Centre,
            outline_style: OutlineStyle::Solid,
            dash_spacing: Look::DASH_SPACING,
            outline_color: None,
            outline_alpha: 1.0,
            shown: true,
        }
    }
}

/// An Engram as it is read back, checked before it becomes an [`Engram`].
#[derive(Deserialize)]
pub(crate) struct StoredEngram {
    pub id: EngramId,
    pub name: String,
    pub shape: Shape,
    pub preset: String,
    pub settings: Vec<Setting>,
    pub look: Look,
    #[serde(default)]
    pub in_synapse: BTreeSet<String>,
    #[serde(default)]
    pub size_lock: Option<SizeLock>,
}

impl TryFrom<StoredEngram> for Engram {
    type Error = String;

    /// Refuses settings that are not the shape's (an extra, repeated or retyped one) and numbers
    /// that are not finite. A setting the shape has gained since the file was saved is added
    /// with its default, so a new setting never stops an old file loading (D57). A custom shape has
    /// the values the user added too. An In Synapse
    /// switch of a property it does not have is left out.
    fn try_from(stored: StoredEngram) -> Result<Engram, String> {
        if let Some(setting) = stored
            .settings
            .iter()
            .find(|setting| !setting.value.is_finite())
        {
            return Err(SettingError::NotFinite {
                name: setting.name.clone(),
            }
            .to_string());
        }
        let points = match &stored.shape {
            Shape::Line(line) => line.points.as_slice(),
            Shape::Path(path) => &path.points,
            _ => &[],
        };
        if let Shape::Custom(Custom {
            made_from: Some(from),
            ..
        }) = &stored.shape
            && Preset::named(from).is_none_or(|preset| preset.shape().kind() != ShapeKind::Formula)
        {
            return Err(format!("a custom shape cannot be made from `{from}`"));
        }
        let finite = |point: &Point| point.x.value.is_finite() && point.y.value.is_finite();
        if !points.iter().all(finite) {
            return Err("a point's coordinates must be finite numbers".to_owned());
        }
        if let Shape::Path(path) = &stored.shape {
            if path.joins.len() != path.points.len() {
                return Err("each point of a Path says how it is joined".to_owned());
            }
            if !path.joins.iter().all(|join| join.bend.is_finite()) {
                return Err("a Path's bends must be finite numbers".to_owned());
            }
        }
        let expected = Preset::shape_settings(&stored.shape);
        let its_own = stored.settings.iter().enumerate().all(|(at, setting)| {
            let once = !stored.settings[..at]
                .iter()
                .any(|earlier| earlier.name == setting.name);
            let wanted = expected
                .iter()
                .any(|wanted| wanted.name == setting.name && wanted.value.same_type(setting.value));
            let added = matches!(stored.shape, Shape::Custom(_))
                && match setting.value {
                    SettingValue::Number(_) => check_value_name(&setting.name).is_ok(),
                    SettingValue::OnOff(_) => is_preset_switch(&setting.name),
                };
            once && (wanted || added)
        });
        if !its_own {
            let names: Vec<&str> = expected.iter().map(Setting::name).collect();
            return Err(format!(
                "the settings of a {:?} Engram must be {}",
                stored.shape.kind(),
                names.join(", ")
            ));
        }
        let added = (stored.settings.iter())
            .filter(|setting| !is_own_setting(&stored.shape, &setting.name))
            .cloned();
        let settings = expected
            .into_iter()
            .map(|wanted| {
                let found = stored
                    .settings
                    .iter()
                    .find(|setting| setting.name == wanted.name);
                found.cloned().unwrap_or(wanted)
            })
            .chain(added)
            .collect();
        let mut engram = Engram {
            id: stored.id,
            name: stored.name,
            shape: stored.shape,
            preset: stored.preset,
            settings,
            look: stored.look,
            in_synapse: BTreeSet::new(),
            size_lock: stored.size_lock,
        };
        if let Some(lock) = &engram.size_lock {
            let follows = |size: Size| {
                let number = engram.number(size.name());
                number.is_some_and(|number| number.formula.is_some())
            };
            let is_whole = lock.is_whole() && lock.follower().is_none_or(follows);
            if engram.sizes().is_none() || !is_whole {
                return Err("the lock on a Width and a Height does not fit them".to_owned());
            }
        }
        for name in &stored.in_synapse {
            engram.set_in_synapse(name, true);
        }
        Ok(engram)
    }
}

impl fmt::Display for SettingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SettingError::WrongType { name } => {
                write!(
                    f,
                    "the setting {name} cannot change between a number and on/off"
                )
            }
            SettingError::NotFinite { name } => {
                write!(f, "the setting {name} must be a finite number")
            }
        }
    }
}

impl std::error::Error for SettingError {}

impl fmt::Display for ValueNameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ValueNameError::NotAName(name) => write!(
                f,
                "`{name}` is not a name: start with a letter or `_`, then letters, digits or `_`"
            ),
            ValueNameError::Taken(name) => write!(f, "`{name}` is already used for something else"),
        }
    }
}

impl std::error::Error for ValueNameError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn custom() -> Engram {
        let preset = Preset::named("Custom formula").unwrap();
        Engram::new("Flower", preset, Look::solid(Rgba::WHITE))
    }

    fn names(engram: &Engram) -> Vec<&str> {
        engram.settings().iter().map(Setting::name).collect()
    }

    #[test]
    fn an_audio_has_a_volume_and_a_file_and_no_look() {
        let named = |name| Preset::named(name).unwrap();
        let mut engram = Engram::new("Horn", named("Audio"), Look::solid(Rgba::WHITE));
        assert_eq!(names(&engram), ["Volume"]);
        assert!(!engram.is_drawn());
        for name in LOOK_PROPERTIES.iter().chain(&LIST_PROPERTIES) {
            engram.set_in_synapse(name, true);
            assert!(!engram.has_property(name), "{name}");
            assert_eq!(engram.option(name), None, "{name}");
        }
        assert_eq!(engram.properties_in_synapse().count(), 0);

        let file = SoundFile::try_from("airhorn.mp3".to_owned()).unwrap();
        engram.set_sound_file(file.clone());
        engram.apply_preset(named("Audio"));
        assert_eq!(engram.sound_file(), Some(&file), "picked again, it stays");
        engram.apply_preset(named("Circle"));
        assert_eq!(engram.sound_file(), None);
        engram.set_sound_file(file);
        assert_eq!(engram.sound_file(), None, "a Circle plays nothing");
        assert!(engram.has_property(FIELD_COLOUR));
    }

    #[test]
    fn what_is_only_a_stroke_has_no_inside_until_it_is_closed() {
        let without: Vec<&str> = (PRESETS.iter())
            .filter(|preset| {
                let engram = Engram::new("Shape", preset, Look::solid(Rgba::WHITE));
                !engram.has_inside()
            })
            .map(|preset| preset.name())
            .collect();
        for name in [
            "Line",
            "Path",
            "Crosshair",
            "Tick marks",
            "Bracket corners",
            "Grid",
        ] {
            assert!(without.contains(&name), "{name}: {without:?}");
        }
        for name in ["Circle", "Capsule", "Closed outline", "Arc", "Text box"] {
            assert!(!without.contains(&name), "{name}: {without:?}");
        }
        let mut path = Engram::new(
            "Path",
            Preset::named("Path").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        let mut settings = path.settings_mut().iter_mut();
        let closed = settings.find(|setting| setting.name() == "Closed").unwrap();
        closed.set(SettingValue::OnOff(true)).unwrap();
        assert!(path.has_inside());
    }

    #[test]
    fn a_custom_shape_takes_values_of_its_own_after_its_settings() {
        let mut engram = custom();
        engram.add_value("Spike").unwrap();
        engram.set_in_synapse("Spike", true);
        let own = ["Steps", "Closed", "Thickness"];
        assert_eq!(names(&engram)[..3], own);
        assert_eq!(names(&engram)[3..], ["Size", "Wobble", "Petals", "Spike"]);
        assert!(engram.is_added_value("Spike") && !engram.is_added_value("Steps"));

        assert!(engram.remove_value("Spike") && engram.remove_value("Size"));
        assert!(!engram.remove_value("Steps") && !engram.remove_value("Spike"));
        assert_eq!(names(&engram)[3..], ["Wobble", "Petals"]);
        engram.add_value("Spike").unwrap();
        assert!(!engram.in_synapse("Spike"), "a new one starts off");
    }

    #[test]
    fn a_value_cannot_have_a_name_that_means_something_else() {
        let mut engram = custom();
        for name in ["", "my spike", "2x", "é"] {
            let expected = Err(ValueNameError::NotAName(name.to_owned()));
            assert_eq!(engram.add_value(name), expected);
        }
        for name in [
            "Border",
            "Size",
            "Steps",
            "Colour",
            "OuterGlow",
            "Canvas",
            "PositionX",
            "P5",
            "P5X",
            "Start",
            "EndY",
            "Dashed",
            "x",
            "t",
        ] {
            let expected = Err(ValueNameError::Taken(name.to_owned()));
            assert_eq!(engram.add_value(name), expected);
        }
        assert_eq!(engram.add_value("Width"), Ok(()), "another shape's number");
    }

    #[test]
    fn a_preset_made_custom_keeps_its_settings_as_values_and_goes_back_with_them() {
        let mut arc = Engram::new(
            "Gauge",
            Preset::named("Arc").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        arc.set_number("Radius", 33.0);
        arc.set_formula("Sweep", "Radius * 2");
        arc.set_number("Thickness", 7.0);
        arc.set_in_synapse("Sweep", true);
        arc.make_custom("x = t\ny = t");
        assert_eq!(arc.preset(), CUSTOM_PRESET);
        assert_eq!(arc.made_from(), Some("Arc"));
        assert_eq!(arc.custom_formula(), Some("x = t\ny = t"));
        assert_eq!(
            names(&arc),
            [
                "Steps",
                "Closed",
                "Thickness",
                "Radius",
                "StartAngle",
                "Sweep"
            ]
        );
        assert_eq!(
            arc.setting("Thickness"),
            Some(SettingValue::Number(7.0)),
            "its own"
        );
        assert_eq!(arc.number("Sweep").unwrap().formula, Some("Radius * 2"));
        assert!(arc.is_added_value("Radius") && arc.in_synapse("Sweep"));

        arc.set_number("Radius", 40.0);
        assert!(arc.back_to_preset());
        assert_eq!((arc.preset(), arc.made_from()), ("Arc", None));
        assert_eq!(arc.setting("Radius"), Some(SettingValue::Number(40.0)));
        assert_eq!(arc.number("Sweep").unwrap().formula, Some("Radius * 2"));
        assert_eq!(arc.setting("Thickness"), Some(SettingValue::Number(7.0)));
        assert!(arc.in_synapse("Sweep"));
        assert!(
            !arc.back_to_preset(),
            "only a custom shape made from a preset goes back"
        );
    }

    #[test]
    fn an_on_off_setting_of_a_preset_stays_on_off_on_its_custom_shape() {
        let chevron = Preset::named("Chevron").unwrap();
        let mut engram = Engram::new("Pointer", chevron, Look::solid(Rgba::WHITE));
        engram.make_custom("x = t\ny = t");
        assert_eq!(engram.setting("Shaft"), Some(SettingValue::OnOff(false)));
        let stored = StoredEngram {
            id: engram.id(),
            name: engram.name.clone(),
            shape: engram.shape().clone(),
            preset: engram.preset().to_owned(),
            settings: engram.settings().to_vec(),
            look: engram.look.clone(),
            in_synapse: engram.in_synapse.clone(),
            size_lock: engram.size_lock,
        };
        assert_eq!(Engram::try_from(stored), Ok(engram.clone()));
        assert!(engram.back_to_preset());
        assert_eq!(engram.preset(), "Chevron");
        assert_eq!(engram.setting("Shaft"), Some(SettingValue::OnOff(false)));
    }

    #[test]
    fn lines_paths_text_and_custom_shapes_are_not_made_custom() {
        for name in ["Line", "Path", "Text box", "Custom formula"] {
            let mut engram = Engram::new(
                "Any",
                Preset::named(name).unwrap(),
                Look::solid(Rgba::WHITE),
            );
            let before = engram.clone();
            engram.make_custom("x = t\ny = t");
            assert_eq!(engram, before, "{name}");
        }
    }

    #[test]
    fn picking_a_custom_shape_again_keeps_its_formula() {
        let mut engram = custom();
        engram.set_custom_formula("x = t\ny = t");
        engram.apply_preset(Preset::named("Custom formula").unwrap());
        assert_eq!(engram.custom_formula(), Some("x = t\ny = t"));
        engram.apply_preset(Preset::named("Star").unwrap());
        assert_eq!(engram.custom_formula(), None);
    }

    #[test]
    fn switching_preset_keeps_the_look_and_takes_the_new_settings() {
        let mut engram = Engram::new(
            "Dot",
            Preset::named("Circle").unwrap(),
            Look::solid(Rgba::BLACK),
        );
        engram.look.fill_alpha = 0.5;

        engram.apply_preset(Preset::named("Bar").unwrap());

        assert_eq!(engram.shape(), &Shape::Rectangle);
        assert_eq!(engram.preset(), "Bar");
        assert_eq!(engram.setting("Width"), Some(SettingValue::Number(100.0)));
        assert_eq!(engram.setting("Height"), Some(SettingValue::Number(10.0)));
        assert_eq!(engram.look.fill_alpha, 0.5);
    }

    #[test]
    fn a_new_engram_has_fill_colour_in_its_synapse_and_a_text_its_words_too() {
        let on = |preset: &str| -> Vec<String> {
            let look = Look::solid(Rgba::WHITE);
            let engram = Engram::new("New", Preset::named(preset).unwrap(), look);
            engram.properties_in_synapse().map(str::to_owned).collect()
        };
        assert_eq!(on("Star"), ["Colour"]);
        assert_eq!(on("Text box"), ["Colour", "Text"]);
        assert_eq!(on("Text canvas"), ["Canvas", "Colour"]);
    }

    #[test]
    fn a_switch_is_only_for_a_property_it_has_and_stays_on_a_shape_that_has_it_too() {
        let look = Look::solid(Rgba::WHITE);
        let mut engram = Engram::new("Box", Preset::named("Rectangle").unwrap(), look);
        for name in ["Width", "CornerRadius", "OuterRadius", "Text", "FillAlpha"] {
            engram.set_in_synapse(name, true);
        }
        let on = |engram: &Engram| -> Vec<String> {
            engram.properties_in_synapse().map(str::to_owned).collect()
        };
        assert_eq!(
            on(&engram),
            ["Colour", "CornerRadius", "FillAlpha", "Width"]
        );

        engram.apply_preset(Preset::named("Circle").unwrap());
        assert_eq!(on(&engram), ["Colour", "FillAlpha", "Width"]);
        engram.set_in_synapse("Colour", false);
        engram.apply_preset(Preset::named("Text box").unwrap());
        assert_eq!(on(&engram), ["FillAlpha", "Text"]);
        engram.set_in_synapse("Text", false);
        engram.apply_preset(Preset::named("Text box").unwrap());
        assert_eq!(on(&engram), ["FillAlpha"], "it was a Text box already");
    }

    #[test]
    fn a_setting_picked_from_a_list_is_read_and_picked_by_its_options_name() {
        let shaped = |preset: &str| {
            let look = Look::solid(Rgba::WHITE);
            Engram::new("New", Preset::named(preset).unwrap(), look)
        };
        let (mut star, mut line, mut label) = (shaped("Star"), shaped("Line"), shaped("Text box"));
        assert_eq!(star.option(FIELD_OUTLINE_STYLE), Some("Solid"));
        assert!(star.set_option(FIELD_OUTLINE_STYLE, "Dashed"));
        assert_eq!(star.look.outline_style, OutlineStyle::Dashed);
        assert!(!star.set_option(FIELD_OUTLINE_STYLE, "Dashed"), "no change");
        assert!(
            !star.set_option(FIELD_OUTLINE_STYLE, "dashed"),
            "written as it is"
        );
        assert!(star.set_option(FIELD_OUTLINE_ALIGN, "Inside"));
        assert_eq!(star.look.outline_align, OutlineAlign::Inside);
        assert_eq!(star.option(FIELD_END_CAPS), None, "a Star has no ends");
        assert!(!star.set_option(FIELD_END_CAPS, "Flat"));

        assert!(line.set_option(FIELD_END_CAPS, "Square"));
        assert_eq!(line.line_mut().unwrap().end_caps, EndCaps::Square);
        assert_eq!(label.option(FIELD_LINES_ALIGN), Some("Centre"));
        assert!(label.set_option(FIELD_LINES_ALIGN, "Left"));
        assert!(label.set_option(FIELD_LINES_GROW, "Up"));
        let text = label.shape().text().unwrap();
        assert_eq!(
            (text.alignment, text.grows),
            (TextAlignment::Left, TextGrowth::Up)
        );
        assert!(label.has_property(FIELD_LINES_GROW) && !star.has_property(FIELD_LINES_GROW));
        assert_eq!(label.option(FIELD_DIRECTION), Some("Horizontal"));
        assert!(label.set_option(FIELD_DIRECTION, "Up"));
        label.apply_preset(Preset::named("Text canvas").unwrap());
        assert_eq!(label.option(FIELD_DIRECTION), Some("Up"), "a canvas too");
        assert_eq!(star.option(FIELD_DIRECTION), None);
    }

    #[test]
    fn a_grid_uses_the_settings_of_its_style_and_its_size_only_in_pixels() {
        let grid = Preset::named("Grid").unwrap();
        let mut engram = Engram::new("Back", grid, Look::solid(Rgba::WHITE));
        let used = |engram: &Engram| -> Vec<String> {
            let used = engram.used_settings();
            used.map(|setting| setting.name().to_owned()).collect()
        };
        assert!(engram.fills_window());
        let lines = ["Columns", "Rows", "Subdivisions", "Thickness", "Border"];
        assert_eq!(used(&engram)[..5], lines);
        assert_eq!(used(&engram)[5..], ["CentreLines"]);

        engram.set_option("GridStyle", "Dots");
        assert_eq!(used(&engram), ["Columns", "Rows", "DotSize", "Border"]);

        engram.set_option("GridStyle", "Polar");
        engram.set_option("GridSize", "Pixels");
        assert!(!engram.fills_window());
        assert_eq!(used(&engram)[..2], ["Width", "Height"]);
        assert_eq!(used(&engram)[2..5], ["Rings", "Spokes", "StartAngle"]);
        assert_eq!(used(&engram)[5..], ["Thickness", "Border", "CentreLines"]);
    }

    #[test]
    fn a_setting_a_grid_stops_using_keeps_its_value_and_loses_its_switch() {
        let grid = Preset::named("Grid").unwrap();
        let mut engram = Engram::new("Back", grid, Look::solid(Rgba::WHITE));
        engram.set_number("Columns", 5.0);
        engram.set_in_synapse("Columns", true);
        engram.set_in_synapse("Border", true);
        engram.set_in_synapse("Rings", true);
        assert!(!engram.in_synapse("Rings") && !engram.has_property("Rings"));

        let mut driven = engram.clone();
        assert!(driven.drive_option("GridStyle", "Polar"));
        assert!(driven.in_synapse("Columns"), "a Synapse changes no switch");

        assert!(engram.set_option("GridStyle", "Polar"));
        assert!(engram.has_property("Rings") && !engram.has_property("Columns"));
        engram.set_option("GridStyle", "Lines");
        assert!(!engram.in_synapse("Columns") && engram.in_synapse("Border"));
        assert_eq!(engram.setting("Columns"), Some(SettingValue::Number(5.0)));
    }

    #[test]
    fn every_setting_picked_from_a_list_has_a_switch_and_its_options() {
        let look = Look::solid(Rgba::WHITE);
        for preset in PRESETS {
            let mut engram = Engram::new("New", preset, look.clone());
            for name in LIST_PROPERTIES {
                let options = list_options(name).unwrap();
                let Some(now) = engram.option(name) else {
                    continue;
                };
                assert!(options.contains(&now), "{name}: {now}");
                engram.set_in_synapse(name, true);
                assert!(engram.in_synapse(name), "{}: {name}", preset.name());
                for option in options {
                    engram.set_option(name, option);
                    assert_eq!(engram.option(name), Some(*option));
                }
            }
        }
        assert_eq!(list_options("Shape"), None, "the shape has no switch");
        let mut flower = custom();
        for name in LIST_PROPERTIES {
            assert_eq!(
                flower.add_value(name),
                Err(ValueNameError::Taken(name.to_owned()))
            );
        }
    }

    #[test]
    fn a_text_box_turned_into_a_canvas_keeps_everything_but_its_words() {
        let look = Look::solid(Rgba::WHITE);
        let mut engram = Engram::new("Label", Preset::named("Text box").unwrap(), look);
        let text = engram.text_mut().unwrap();
        text.content = "Hello".to_owned();
        text.font_family = Some("DejaVu Sans".to_owned());
        text.alignment = TextAlignment::Left;
        text.grows = TextGrowth::Up;
        for setting in engram.settings_mut() {
            match setting.name() {
                "FontSize" => setting.set(SettingValue::Number(30.0)).unwrap(),
                "Bold" => setting.set(SettingValue::OnOff(true)).unwrap(),
                "WrapWidth" => setting.set_formula("Thickness / 2").unwrap(),
                _ => {}
            }
        }
        engram.set_in_synapse("FontSize", true);
        let label = engram.clone();

        engram.apply_preset(Preset::named("Text canvas").unwrap());

        let on: Vec<&str> = engram.properties_in_synapse().collect();
        assert_eq!(on, ["Canvas", "Colour", "FontSize"]);
        assert!(!engram.has_property("Text"));
        assert_eq!(engram.settings, label.settings);
        let expected = Text {
            content: String::new(),
            ..label.shape.text().unwrap().clone()
        };
        assert_eq!(engram.shape(), &Shape::TextCanvas(expected.clone()));

        engram.apply_preset(Preset::named("Text box").unwrap());
        let content = "Text".to_owned();
        let back = Text {
            content,
            ..expected
        };
        assert_eq!(engram.shape(), &Shape::TextBox(back));
        assert_eq!(engram.settings, label.settings);
    }

    #[test]
    fn an_edited_setting_keeps_its_type() {
        let mut engram = Engram::new(
            "Box",
            Preset::named("Rectangle").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        let settings = engram.settings_mut();
        assert_eq!(settings[0].set(SettingValue::Number(7.0)), Ok(()));
        assert_eq!(settings[2].set(SettingValue::OnOff(true)), Ok(()));
        assert!(matches!(
            settings[0].set(SettingValue::OnOff(true)),
            Err(SettingError::WrongType { .. })
        ));
        assert_eq!(engram.setting("Width"), Some(SettingValue::Number(7.0)));
        assert_eq!(
            engram.setting("RoundedCorners"),
            Some(SettingValue::OnOff(true))
        );
    }

    #[test]
    fn a_number_can_have_a_formula_until_a_plain_value_takes_its_place() {
        let preset = Preset::named("Rectangle").unwrap();
        let mut engram = Engram::new("Box", preset, Look::solid(Rgba::WHITE));
        let settings = engram.settings_mut();
        assert_eq!(settings[0].set_formula("Thickness / 2"), Ok(()));
        assert_eq!(settings[0].formula(), Some("Thickness / 2"));
        assert_eq!(settings[0].value(), SettingValue::Number(40.0));
        assert!(settings[0].set(SettingValue::Number(f64::NAN)).is_err());
        assert!(settings[0].formula().is_some());
        settings[0].set(SettingValue::Number(7.0)).unwrap();
        assert_eq!(settings[0].formula(), None);
        assert!(matches!(
            settings[2].set_formula("Thickness"),
            Err(SettingError::WrongType { .. })
        ));
    }

    #[test]
    fn a_paths_points_are_renumbered_with_their_switches() {
        let look = Look::solid(Rgba::WHITE);
        let mut path = Engram::new("Zigzag", Preset::named("Path").unwrap(), look);
        path.set_in_synapse("P2", true);
        path.set_in_synapse("P3", true);
        let old = path.points().to_vec();
        let new = Point::new(1.0, 2.0);
        let renumbered = path.set_path_points(vec![
            (Some(0), old[0].clone()),
            (None, new.clone()),
            (Some(2), old[2].clone()),
        ]);
        let names = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
            let owned = pairs
                .iter()
                .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()));
            owned.collect()
        };
        assert_eq!(renumbered.renamed, names(&[]), "P3 stays P3");
        assert_eq!(renumbered.gone, ["P2"]);
        assert_eq!(path.points(), [old[0].clone(), new, old[2].clone()]);
        assert!(
            path.in_synapse("P3") && !path.in_synapse("P2"),
            "a new P2 is off"
        );
        assert!(path.in_synapse("Colour"), "other switches stay");

        let renumbered = path.set_path_points(vec![
            (None, Point::new(5.0, 5.0)),
            (Some(0), old[0].clone()),
            (Some(2), old[2].clone()),
        ]);
        assert_eq!(renumbered.renamed, names(&[("P1", "P2")]));
        assert_eq!(renumbered.gone, ["P2"]);
        assert!(path.in_synapse("P3"));

        let mut line = Engram::new(
            "Rule",
            Preset::named("Line").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        assert!(
            line.set_path_points(Vec::new()).is_empty(),
            "a Line keeps its two"
        );
        assert_eq!(line.points().len(), 2);
    }

    #[test]
    fn a_paths_bends_and_breaks_go_with_their_points() {
        let look = Look::solid(Rgba::WHITE);
        let mut path = Engram::new("Gauge", Preset::named("Path").unwrap(), look);
        let six = (0..6).map(|at| (None, Point::new(f64::from(at), 0.0)));
        path.set_path_points(six.collect());
        assert_eq!(path.parts().len(), 1);
        let bent = |bend| Join {
            bend,
            after_break: false,
        };
        let broken = |bend| Join {
            bend,
            after_break: true,
        };
        path.set_join(0, broken(1.0));
        path.set_join(2, broken(3.0));
        path.set_join(3, bent(4.0));
        path.set_join(4, broken(-0.0));
        path.set_join(5, bent(f64::NAN));
        path.set_join(9, bent(1.0));
        let joins = [1.0, 0.0, 3.0, 4.0, 0.0, 0.0].map(bent);
        assert_eq!(path.joins()[0], joins[0], "the first starts the first part");
        assert_eq!(path.parts(), [0..2, 2..4, 4..6]);

        let without = |path: &Engram, gone: &[usize]| {
            let mut path = path.clone();
            let points = path.points().to_vec().into_iter().enumerate();
            let kept = points.filter(|(was, _)| !gone.contains(was));
            let kept = kept.map(|(was, point)| (Some(was), point)).collect();
            path.set_path_points(kept);
            path
        };
        let shorter = without(&path, &[2]);
        assert_eq!(shorter.parts(), [0..2, 2..3, 3..5], "the break stays");
        assert_eq!(shorter.joins()[2], broken(4.0), "P4 starts the part now");
        assert_eq!(without(&path, &[2, 3]).parts(), [0..2, 2..4]);
        assert_eq!(without(&path, &[0, 1]).parts(), [0..2, 2..4]);

        let mut longer = path.clone();
        let points = path.points().to_vec().into_iter().enumerate();
        let mut points: Vec<_> = points.map(|(was, point)| (Some(was), point)).collect();
        points.insert(2, (None, Point::new(9.0, 9.0)));
        longer.set_path_points(points);
        assert_eq!(longer.parts(), [0..3, 3..5, 5..7], "last of the first part");

        let mut line = Engram::new(
            "Rule",
            Preset::named("Line").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        line.set_join(1, bent(5.0));
        assert!(line.joins().is_empty() && line.parts().is_empty());
    }

    #[test]
    fn a_points_coordinates_are_numbers_by_name_and_share_a_switch() {
        let look = Look::solid(Rgba::WHITE);
        let mut path = Engram::new("Zigzag", Preset::named("Path").unwrap(), look);
        assert!(path.set_number("P2X", 5.0));
        path.set_formula("P2Y", "Thickness / -4");
        path.set_formula("Thickness", "3");
        let plain = |value| EngramNumber {
            value,
            formula: None,
        };
        assert_eq!(path.number("P2X"), Some(plain(5.0)));
        assert_eq!(path.points()[1].y.value(), -10.0, "the value stays");
        assert_eq!(path.number("P4X"), None);
        assert_eq!(path.number("Closed"), None, "on/off");
        assert!(!path.set_number("P2X", f64::NAN));
        let formulas = [("Thickness", "3"), ("P2Y", "Thickness / -4")];
        assert_eq!(
            path.formulas(),
            formulas.map(|(name, formula)| (name.to_owned(), formula))
        );
        assert!(path.set_result("P2Y", -50.0));
        assert!(path.number("P2Y").unwrap().formula.is_some());
        assert!(path.set_number("P2Y", -50.0), "the formula goes");
        assert_eq!(path.number("P2Y"), Some(plain(-50.0)));

        path.set_in_synapse("P2", true);
        path.set_in_synapse("P4", true);
        assert!(path.in_synapse("P2X") && path.in_synapse("P2Y") && !path.in_synapse("P1X"));
        let on: Vec<&str> = path.properties_in_synapse().collect();
        assert_eq!(on, ["Colour", "P2"]);
        path.apply_preset(Preset::named("Line").unwrap());
        assert!(!path.in_synapse("P2"));
        path.set_in_synapse("End", true);
        assert!(path.in_synapse("EndX") && !path.in_synapse("StartX"));
    }

    #[test]
    fn a_setting_refuses_a_number_that_is_not_finite() {
        let mut engram = Engram::new(
            "Box",
            Preset::named("Rectangle").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        let width = &mut engram.settings_mut()[0];
        for value in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
            assert!(matches!(
                width.set(SettingValue::Number(value)),
                Err(SettingError::NotFinite { .. })
            ));
        }
        assert_eq!(width.value(), SettingValue::Number(40.0));
    }

    #[test]
    fn a_stored_engram_with_a_setting_that_is_not_finite_is_refused() {
        let engram = Engram::new(
            "Box",
            Preset::named("Rectangle").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        let mut stored = StoredEngram {
            id: engram.id,
            name: engram.name.clone(),
            shape: engram.shape.clone(),
            preset: engram.preset.clone(),
            settings: engram.settings.clone(),
            look: engram.look.clone(),
            in_synapse: engram.in_synapse.clone(),
            size_lock: engram.size_lock,
        };
        stored.settings[0].value = SettingValue::Number(f64::INFINITY);
        let error = Engram::try_from(stored).unwrap_err();
        assert!(error.contains("Width"), "{error}");
    }

    #[test]
    fn a_stored_engram_with_a_setting_its_shape_does_not_have_is_refused() {
        let engram = Engram::new(
            "Box",
            Preset::named("Rectangle").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        let saved = serde_json::to_value(&engram).unwrap();
        let refused = |change: &dyn Fn(&mut Vec<serde_json::Value>)| {
            let mut value = saved.clone();
            change(value["settings"].as_array_mut().unwrap());
            serde_json::from_value::<Engram>(value)
                .unwrap_err()
                .to_string()
        };
        let extra = refused(&|settings| {
            settings.push(serde_json::json!({"name": "Sparkle", "value": 1.0}));
        });
        assert!(extra.contains("Height"), "{extra}");
        refused(&|settings| settings[0]["value"] = serde_json::json!(true));
        refused(&|settings| {
            let again = settings[0].clone();
            settings.push(again);
        });
    }

    #[test]
    fn a_setting_a_shape_gained_since_its_file_was_saved_gets_its_default() {
        let mut engram = Engram::new(
            "Box",
            Preset::named("Rectangle").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        engram.settings_mut()[0]
            .set(SettingValue::Number(7.0))
            .unwrap();
        let mut value = serde_json::to_value(&engram).unwrap();
        value["settings"]
            .as_array_mut()
            .unwrap()
            .retain(|setting| setting["name"] != "Height");
        let loaded: Engram = serde_json::from_value(value).unwrap();
        assert_eq!(loaded.settings, engram.settings, "in the shape's order");
        assert_eq!(loaded.setting("Width"), Some(SettingValue::Number(7.0)));
    }

    #[test]
    fn a_new_circle_or_square_is_locked_and_picking_a_shape_starts_its_lock_over() {
        for preset in PRESETS {
            let engram = Engram::new("Any", preset, Look::solid(Rgba::WHITE));
            let locked = ["Circle", "Square"].contains(&preset.name());
            assert_eq!(engram.size_lock().is_some(), locked, "{}", preset.name());
        }
        let mut engram = Engram::new(
            "Any",
            Preset::named("Circle").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        engram.apply_preset(Preset::named("Ellipse").unwrap());
        assert_eq!(engram.size_lock(), None);
        engram.lock_sizes([20.0, 20.0]);
        engram.apply_preset(Preset::named("Trapezoid").unwrap());
        assert_eq!(engram.size_lock(), None);
        engram.lock_sizes([20.0, 20.0]);
        assert_eq!(engram.size_lock(), None, "it has no plain Width");
    }

    #[test]
    fn a_custom_shape_keeps_the_lock_until_a_size_is_taken_away() {
        let circle = Preset::named("Circle").unwrap();
        let mut engram = Engram::new("Any", circle, Look::solid(Rgba::WHITE));
        engram.set_formula("Width", "4 * 5");
        engram.follow(Size::Height, "4 * 5");
        engram.make_custom("x = t\ny = t");
        assert_eq!(engram.follower(), Some(Size::Height));
        assert!(engram.remove_value("Width"));
        assert_eq!(engram.size_lock(), None);
        let height = engram.number("Height").unwrap();
        assert_eq!((height.value, height.formula), (20.0, None));
    }

    #[test]
    fn a_lock_that_does_not_fit_the_sizes_is_refused() {
        let circle = Preset::named("Circle").unwrap();
        let engram = Engram::new("Any", circle, Look::solid(Rgba::WHITE));
        let mut stored = serde_json::to_value(&engram).unwrap();
        assert_eq!(
            serde_json::from_value::<Engram>(stored.clone()).unwrap(),
            engram
        );
        stored["size_lock"]["follower"] = "height".into();
        assert!(
            serde_json::from_value::<Engram>(stored.clone()).is_err(),
            "nothing to follow"
        );
        stored["size_lock"] = serde_json::json!({ "proportion": [0.0, 20.0], "follower": null });
        assert!(serde_json::from_value::<Engram>(stored).is_err());
    }
}
