//! An Engram: one stored drawing, a shape with its named settings, its base look and two anchors,
//! with no pins. It reads nothing but the Vizlet's size; a Synapse moves and changes it (`docs/vizlet-and-node-system.md`,
//! Engrams and Shape Presets; D26, D33).
//!
//! An Engram has no size and no position of its own: its shape's settings say how big it is, and
//! a Synapse's X and Y place its size anchor.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{
    EngramId, FIELD_CANVAS, FIELD_COLOUR, FIELD_FILL, FIELD_FILL_ALPHA, FIELD_OUTLINE,
    FIELD_OUTLINE_ALPHA, FIELD_OUTLINE_COLOUR, FIELD_OUTLINE_ON, FIELD_TEXT, FIELD_VISIBLE, Preset,
    Rgba,
};

/// The properties of every Engram's look that have an In Synapse switch, by the name formulas
/// read them by, in the order its node shows them.
pub const LOOK_PROPERTIES: [&str; 8] = [
    FIELD_VISIBLE,
    FIELD_FILL,
    FIELD_COLOUR,
    FIELD_FILL_ALPHA,
    FIELD_OUTLINE_ON,
    FIELD_OUTLINE,
    FIELD_OUTLINE_COLOUR,
    FIELD_OUTLINE_ALPHA,
];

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
    pub anchors: Anchors,
    /// The properties whose In Synapse switch is on, each one the Engram has.
    in_synapse: BTreeSet<String>,
}

/// What an Engram draws, with the values a shape has that are not settings: points and text.
/// The 15 shapes of D33 and the two of the Text kind (D68); Bitmap comes later.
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
}

/// The three kinds of shape (D33). Bitmap comes later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeKind {
    /// Line and Path: drawn through their points.
    Points,
    /// Drawn by a formula with settings; natively in Rust first (D36).
    Formula,
    Text,
}

/// A point of a Line or Path, in logical pixels from the shape's own origin.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// A Line: strictly two points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub start: Point,
    pub end: Point,
    /// Set on the Engram only: no Synapse drives it (D33).
    pub end_caps: EndCaps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndCaps {
    Flat,
    Round,
    Square,
}

/// A Path: a line through any number of points, closed or not (its Closed setting).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Path {
    pub points: Vec<Point>,
}

/// What a Text box and a Text canvas have besides their settings, which are the same: the font size,
/// bold, italic, the type-writer effect and the wrap width.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Text {
    /// The words of a Text box. On a Text canvas they are empty, but in the copy a Synapse changes.
    pub content: String,
    /// `None` uses the bundled font.
    pub font_family: Option<String>,
    /// Where each line sits: left, centre or right of the point X and Y place.
    pub alignment: TextAlignment,
    /// Which way more lines grow from that point (D56). Left out of the file when both ways.
    #[serde(default, skip_serializing_if = "TextGrowth::is_both")]
    pub grows: TextGrowth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlignment {
    Left,
    Center,
    Right,
}

/// Which way a Text of several lines grows from the point X and Y place (D56): up, so its last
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
    /// StarCalc that gives the number from the Vizlet's size, such as `VizletWidth / 2` (D67).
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

/// Why a value cannot go into a setting.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingError {
    /// A number for an on/off setting, or on/off for a number.
    WrongType { name: String },
    /// Infinity or not a number, which no shape can draw and a file cannot hold.
    NotFinite { name: String },
}

/// The base look every shape has.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Look {
    /// Whether areas are filled. Lines and words are drawn either way.
    pub fill: bool,
    /// The fill's, and that of lines and words.
    pub color: Paint,
    /// 0.0 (invisible) to 1.0, on top of `color`'s own alpha.
    pub fill_alpha: f64,
    /// Whether the edge of areas is drawn, over the fill.
    pub outline: bool,
    /// In logical pixels.
    pub outline_thickness: f64,
    /// `None` while the outline has the fill's colour, whatever changes that.
    pub outline_color: Option<Rgba>,
    /// 0.0 (invisible) to 1.0.
    pub outline_alpha: f64,
    /// 0.0 (invisible) to 1.0: the resting value a Synapse's Opacity slot changes.
    pub opacity: f64,
    pub shown: bool,
    pub glow: f64,
    pub glow_color: Rgba,
    pub edge_fade: f64,
    pub edge_line: f64,
    pub edge_color: Rgba,
    /// A copy of the drawing behind it, offset and in one colour; `None` for no shadow (D55).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow: Option<Shadow>,
}

/// A drop shadow: the drawing again, behind it, in `color` (its alpha how dark it is), moved
/// `x` right and `y` down in logical pixels. The names follow the drop shadow of Alan's Glia
/// proposal, so it can move there (Krondor, 2026-12-21, D55).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Shadow {
    pub x: f64,
    pub y: f64,
    pub color: Rgba,
}

impl Shadow {
    /// The shadow a pilot switches on: 2 pixels right and down, black at 60%.
    pub const DEFAULT: Shadow = Shadow {
        x: 2.0,
        y: 2.0,
        color: Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 153,
        },
    };
}

/// A single colour, or a gradient across the shape. A Synapse never changes a gradient, though
/// its Colour slot can replace it with a plain colour (D33).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Paint {
    Solid(Rgba),
    Gradient(Gradient),
}

/// A gradient across the shape, left to right: a start stop at 0, an end stop at 1 and up to 3
/// stops between, in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Vec<GradientStop>", into = "Vec<GradientStop>")]
pub struct Gradient {
    stops: Vec<GradientStop>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GradientStop {
    /// 0.0 (left) to 1.0 (right).
    pub position: f64,
    pub color: Rgba,
}

/// Why a list of stops is not a [`Gradient`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GradientError {
    /// Fewer than 2 or more than [`Gradient::MAX_STOPS`].
    StopCount(usize),
    /// The first stop is not at 0 or the last not at 1.
    Ends,
    /// A stop lies before the one ahead of it.
    OutOfOrder,
}

/// The size anchor (the point the shape grows from, which a Synapse's X and Y place) and the
/// rotation pivot. The pivot follows the size anchor until it is moved (D33).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Anchors {
    pub size: Anchor,
    /// `None` while it follows the size anchor.
    pub pivot: Option<Anchor>,
}

/// A point on the shape's box: X and Y from −1 to 1, 0, 0 being the centre and −1, −1 the top
/// left corner.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "StoredAnchor")]
pub struct Anchor {
    x: f64,
    y: f64,
}

/// An X or Y outside −1..1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnchorError {
    pub x: f64,
    pub y: f64,
}

impl Engram {
    /// A new Engram drawing `preset`'s shape with its starting settings and anchor. A Synapse can
    /// change its Fill colour, and the words of a Text box or a Text canvas; every other In Synapse switch is off.
    pub fn new(name: &str, preset: &Preset, look: Look) -> Engram {
        let mut engram = Engram {
            id: EngramId::generate(),
            name: name.to_owned(),
            shape: Shape::Ellipse,
            preset: String::new(),
            settings: Vec::new(),
            look,
            anchors: Anchors::centre(),
            in_synapse: BTreeSet::from([FIELD_COLOUR.to_owned()]),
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

    /// Whether it has a property called `name` that a Synapse can change: one of its look, a
    /// setting of its shape, or the words of a Text box (`Text`) or a Text canvas (`Canvas`).
    pub fn has_property(&self, name: &str) -> bool {
        LOOK_PROPERTIES.contains(&name)
            || self.setting(name).is_some()
            || self.words_property() == Some(name)
    }

    /// Whether the In Synapse switch of the property called `name` is on: the Synapses this
    /// Engram reaches have a row for it, and may change it.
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
        } else if self.has_property(name) {
            self.in_synapse.insert(name.to_owned());
        }
    }

    /// The property a Synapse changes its words by; `None` for a shape without words.
    fn words_property(&self) -> Option<&'static str> {
        match self.shape {
            Shape::TextBox(_) => Some(FIELD_TEXT),
            Shape::TextCanvas(_) => Some(FIELD_CANVAS),
            _ => None,
        }
    }

    /// Switches to `preset`'s shape, settings and size anchor. The look stays (*Krondor,
    /// 2026-12-05*); the pivot follows the new size anchor again. The In Synapse switches of the
    /// properties the new shape has too stay as they are, and a shape turned into a Text box or a
    /// Text canvas has its words on. Between those two everything stays but the words (D68).
    pub fn apply_preset(&mut self, preset: &Preset) {
        let words_before = self.words_property();
        let text_before = self.shape.text().cloned();
        self.shape = preset.shape();
        self.preset = preset.name().to_owned();
        match (text_before, self.text_mut()) {
            (Some(before), Some(text)) => {
                let content = std::mem::take(&mut text.content);
                *text = Text { content, ..before };
            }
            _ => {
                self.settings = preset.settings();
                self.anchors = Anchors {
                    size: preset.size_anchor(),
                    pivot: None,
                };
            }
        }
        let mut kept = std::mem::take(&mut self.in_synapse);
        kept.retain(|name| self.has_property(name));
        self.in_synapse = kept;
        if let Some(words) = self.words_property()
            && words_before != Some(words)
        {
            self.set_in_synapse(words, true);
        }
    }

    /// The words and formatting of a Text box or a Text canvas.
    pub fn text_mut(&mut self) -> Option<&mut Text> {
        match &mut self.shape {
            Shape::TextBox(text) | Shape::TextCanvas(text) => Some(text),
            _ => None,
        }
    }

    /// A Line Engram's points and end caps.
    pub fn line_mut(&mut self) -> Option<&mut Line> {
        match &mut self.shape {
            Shape::Line(line) => Some(line),
            _ => None,
        }
    }
}

impl Shape {
    pub fn kind(&self) -> ShapeKind {
        match self {
            Shape::Line(_) | Shape::Path(_) => ShapeKind::Points,
            Shape::TextBox(_) | Shape::TextCanvas(_) => ShapeKind::Text,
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
            | Shape::Heart => ShapeKind::Formula,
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
    /// A filled, fully opaque shape of one colour, shown, with no outline and no effects.
    pub fn solid(color: Rgba) -> Look {
        Look {
            fill: true,
            color: Paint::Solid(color),
            fill_alpha: 1.0,
            outline: false,
            outline_thickness: 2.0,
            outline_color: None,
            outline_alpha: 1.0,
            opacity: 1.0,
            shown: true,
            glow: 0.0,
            glow_color: color,
            edge_fade: 0.0,
            edge_line: 0.0,
            edge_color: Rgba::BLACK,
            shadow: None,
        }
    }
}

impl Gradient {
    /// A start, an end and up to 3 stops between (D33).
    pub const MAX_STOPS: usize = 5;

    /// # Errors
    ///
    /// If there are fewer than 2 stops or more than [`Gradient::MAX_STOPS`], the ends are not at 0
    /// and 1, or the stops are not in order.
    pub fn new(stops: Vec<GradientStop>) -> Result<Gradient, GradientError> {
        if !(2..=Gradient::MAX_STOPS).contains(&stops.len()) {
            return Err(GradientError::StopCount(stops.len()));
        }
        let (first, last) = (stops[0].position, stops[stops.len() - 1].position);
        if first != 0.0 || last != 1.0 {
            return Err(GradientError::Ends);
        }
        if stops
            .windows(2)
            .any(|pair| pair[1].position < pair[0].position)
        {
            return Err(GradientError::OutOfOrder);
        }
        Ok(Gradient { stops })
    }

    pub fn stops(&self) -> &[GradientStop] {
        &self.stops
    }

    /// The stops' colours to edit in place. Their positions stay.
    pub fn colors_mut(&mut self) -> impl Iterator<Item = &mut Rgba> {
        self.stops.iter_mut().map(|stop| &mut stop.color)
    }
}

impl Anchors {
    /// Both anchors at the centre of the shape's box.
    pub fn centre() -> Anchors {
        Anchors {
            size: Anchor::CENTRE,
            pivot: None,
        }
    }

    /// The rotation pivot: the size anchor until it was moved.
    pub fn pivot(&self) -> Anchor {
        self.pivot.unwrap_or(self.size)
    }
}

impl Anchor {
    pub const CENTRE: Anchor = Anchor { x: 0.0, y: 0.0 };

    /// # Errors
    ///
    /// If `x` or `y` lies outside −1..1.
    pub fn new(x: f64, y: f64) -> Result<Anchor, AnchorError> {
        let within = |value: f64| (-1.0..=1.0).contains(&value);
        if !within(x) || !within(y) {
            return Err(AnchorError { x, y });
        }
        Ok(Anchor { x, y })
    }

    /// For the preset table, whose anchors are known to be in range.
    pub(crate) const fn known(x: f64, y: f64) -> Anchor {
        Anchor { x, y }
    }

    pub fn x(&self) -> f64 {
        self.x
    }

    pub fn y(&self) -> f64 {
        self.y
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
    pub anchors: Anchors,
    #[serde(default)]
    pub in_synapse: BTreeSet<String>,
}

impl TryFrom<StoredEngram> for Engram {
    type Error = String;

    /// Refuses settings that are not the shape's (an extra, repeated or retyped one) and numbers
    /// that are not finite. A setting the shape has gained since the file was saved is added
    /// with its default, so a new setting never stops an old file loading (D57). An In Synapse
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
        let expected = Preset::shape_settings(&stored.shape);
        let its_own = stored.settings.iter().enumerate().all(|(at, setting)| {
            let once = !stored.settings[..at]
                .iter()
                .any(|earlier| earlier.name == setting.name);
            let wanted = expected
                .iter()
                .any(|wanted| wanted.name == setting.name && wanted.value.same_type(setting.value));
            once && wanted
        });
        if !its_own {
            let names: Vec<&str> = expected.iter().map(Setting::name).collect();
            return Err(format!(
                "the settings of a {:?} Engram must be {}",
                stored.shape.kind(),
                names.join(", ")
            ));
        }
        let settings = expected
            .into_iter()
            .map(|wanted| {
                let found = stored
                    .settings
                    .iter()
                    .find(|setting| setting.name == wanted.name);
                found.cloned().unwrap_or(wanted)
            })
            .collect();
        let mut engram = Engram {
            id: stored.id,
            name: stored.name,
            shape: stored.shape,
            preset: stored.preset,
            settings,
            look: stored.look,
            anchors: stored.anchors,
            in_synapse: BTreeSet::new(),
        };
        for name in &stored.in_synapse {
            engram.set_in_synapse(name, true);
        }
        Ok(engram)
    }
}

#[derive(Deserialize)]
struct StoredAnchor {
    x: f64,
    y: f64,
}

impl TryFrom<StoredAnchor> for Anchor {
    type Error = AnchorError;

    fn try_from(stored: StoredAnchor) -> Result<Anchor, AnchorError> {
        Anchor::new(stored.x, stored.y)
    }
}

impl TryFrom<Vec<GradientStop>> for Gradient {
    type Error = GradientError;

    fn try_from(stops: Vec<GradientStop>) -> Result<Gradient, GradientError> {
        Gradient::new(stops)
    }
}

impl From<Gradient> for Vec<GradientStop> {
    fn from(gradient: Gradient) -> Vec<GradientStop> {
        gradient.stops
    }
}

impl fmt::Display for GradientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GradientError::StopCount(count) => write!(
                f,
                "a gradient has 2 to {} stops, not {count}",
                Gradient::MAX_STOPS
            ),
            GradientError::Ends => write!(f, "a gradient's first stop is at 0 and its last at 1"),
            GradientError::OutOfOrder => {
                write!(f, "a gradient's stops are in order, left to right")
            }
        }
    }
}

impl std::error::Error for GradientError {}

impl fmt::Display for AnchorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "an anchor's X and Y are from -1 to 1, not {}, {}",
            self.x, self.y
        )
    }
}

impl std::error::Error for AnchorError {}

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

#[cfg(test)]
mod tests {
    use super::*;

    fn stop(position: f64) -> GradientStop {
        GradientStop {
            position,
            color: Rgba::WHITE,
        }
    }

    #[test]
    fn a_gradient_has_two_to_five_stops_from_0_to_1_in_order() {
        assert!(Gradient::new(vec![stop(0.0), stop(1.0)]).is_ok());
        let five = vec![stop(0.0), stop(0.2), stop(0.5), stop(0.5), stop(1.0)];
        assert!(Gradient::new(five).is_ok());
        assert_eq!(
            Gradient::new(vec![stop(0.0)]),
            Err(GradientError::StopCount(1))
        );
        assert_eq!(
            Gradient::new(vec![stop(0.0); 6]),
            Err(GradientError::StopCount(6))
        );
        assert_eq!(
            Gradient::new(vec![stop(0.1), stop(1.0)]),
            Err(GradientError::Ends)
        );
        assert_eq!(
            Gradient::new(vec![stop(0.0), stop(0.6), stop(0.4), stop(1.0)]),
            Err(GradientError::OutOfOrder)
        );
    }

    #[test]
    fn an_anchor_lies_on_the_shapes_box() {
        assert!(Anchor::new(-1.0, 1.0).is_ok());
        assert!(Anchor::new(1.5, 0.0).is_err());
        assert!(Anchor::new(0.0, -1.01).is_err());
    }

    #[test]
    fn the_pivot_follows_the_size_anchor_until_moved() {
        let mut anchors = Anchors {
            size: Anchor::new(-1.0, 0.0).unwrap(),
            pivot: None,
        };
        assert_eq!(anchors.pivot(), anchors.size);
        anchors.pivot = Some(Anchor::CENTRE);
        assert_eq!(anchors.pivot(), Anchor::CENTRE);
    }

    #[test]
    fn switching_preset_keeps_the_look_and_takes_the_new_settings_and_anchor() {
        let mut engram = Engram::new(
            "Dot",
            Preset::named("Circle").unwrap(),
            Look::solid(Rgba::BLACK),
        );
        engram.look.opacity = 0.5;
        engram.anchors.pivot = Some(Anchor::new(1.0, 1.0).unwrap());

        engram.apply_preset(Preset::named("Bar").unwrap());

        assert_eq!(engram.shape(), &Shape::Rectangle);
        assert_eq!(engram.preset(), "Bar");
        assert_eq!(engram.setting("Width"), Some(SettingValue::Number(100.0)));
        assert_eq!(engram.setting("Height"), Some(SettingValue::Number(10.0)));
        assert_eq!(engram.look.opacity, 0.5);
        assert_eq!(engram.anchors.size, Anchor::new(-1.0, 0.0).unwrap());
        assert_eq!(engram.anchors.pivot, None);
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
                "WrapWidth" => setting.set_formula("VizletWidth / 2").unwrap(),
                _ => {}
            }
        }
        engram.anchors.size = Anchor::new(-1.0, 0.0).unwrap();
        engram.set_in_synapse("FontSize", true);
        let label = engram.clone();

        engram.apply_preset(Preset::named("Text canvas").unwrap());

        let on: Vec<&str> = engram.properties_in_synapse().collect();
        assert_eq!(on, ["Canvas", "Colour", "FontSize"]);
        assert!(!engram.has_property("Text"));
        assert_eq!(engram.settings, label.settings);
        assert_eq!(engram.anchors, label.anchors);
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
        assert_eq!(settings[0].set_formula("VizletWidth / 2"), Ok(()));
        assert_eq!(settings[0].formula(), Some("VizletWidth / 2"));
        assert_eq!(settings[0].value(), SettingValue::Number(40.0));
        assert!(settings[0].set(SettingValue::Number(f64::NAN)).is_err());
        assert!(settings[0].formula().is_some());
        settings[0].set(SettingValue::Number(7.0)).unwrap();
        assert_eq!(settings[0].formula(), None);
        assert!(matches!(
            settings[2].set_formula("VizletWidth"),
            Err(SettingError::WrongType { .. })
        ));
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
            anchors: engram.anchors,
            in_synapse: engram.in_synapse.clone(),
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
    fn a_shadow_is_saved_only_when_there_is_one_and_old_files_load_without() {
        let mut engram = Engram::new(
            "Chat",
            Preset::named("Text box").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        let plain = serde_json::to_value(&engram).unwrap();
        assert!(plain["look"].get("shadow").is_none(), "{plain}");
        let loaded: Engram = serde_json::from_value(plain).unwrap();
        assert_eq!(loaded.look.shadow, None);

        engram.look.shadow = Some(Shadow::DEFAULT);
        let saved = serde_json::to_value(&engram).unwrap();
        let loaded: Engram = serde_json::from_value(saved).unwrap();
        assert_eq!(loaded.look.shadow, Some(Shadow::DEFAULT));
    }
}
