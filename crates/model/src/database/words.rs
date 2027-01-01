//! The words the database holds for the model's enums, such as `axis` or `center`. They are
//! written out here, not taken from the Rust names, so renaming a variant never changes what an
//! existing database means.

use crate::{
    BlendMode, DeviceIcon, EndCaps, GradientKind, GradientOver, GridSize, GridStyle, OutlineAlign,
    OutlineStyle, RowsView, SavedKind, Section, Shape, ShowKind, SignalKind, SlideFrom,
    TextAlignment, TextDirection, TextGrowth, TransitionKind, Units, ValueType,
};

/// A value the database holds as one word.
pub(super) trait Word: Sized {
    fn word(&self) -> &'static str;

    /// The value of a word, `None` if it is not one of them.
    fn from_word(word: &str) -> Option<Self>;
}

// WHY: both directions from one list, so a word can never be written and not read back. The
// `match` in `word` makes the compiler refuse a variant without one.
macro_rules! words {
    ($type:ty { $($variant:path => $word:literal),+ $(,)? }) => {
        impl Word for $type {
            fn word(&self) -> &'static str {
                match self {
                    $($variant => $word),+
                }
            }

            fn from_word(word: &str) -> Option<$type> {
                match word {
                    $($word => Some($variant),)+
                    _ => None,
                }
            }
        }
    };
}

words!(SavedKind {
    SavedKind::Vizlet => "vizlet",
    SavedKind::HoloFrame => "holoframe",
    SavedKind::Cortex => "cortex",
    SavedKind::Synapse => "synapse",
    SavedKind::Engram => "engram",
    SavedKind::Kinesis => "kinesis",
    SavedKind::Glia => "glia",
    SavedKind::Plugin => "plugin",
});

words!(SignalKind {
    SignalKind::Axis => "axis",
    SignalKind::Button => "button",
});

words!(DeviceIcon {
    DeviceIcon::LeftStick => "left_stick",
    DeviceIcon::RightStick => "right_stick",
    DeviceIcon::Throttle => "throttle",
    DeviceIcon::Pedals => "pedals",
    DeviceIcon::Wheel => "wheel",
    DeviceIcon::Gamepad => "gamepad",
    DeviceIcon::ButtonBox => "button_box",
    DeviceIcon::Other => "other",
});

words!(ValueType {
    ValueType::Number => "number",
    ValueType::Boolean => "boolean",
    ValueType::Color => "colour",
    ValueType::Text => "text",
});

words!(Units {
    Units::Fit => "fit",
    Units::Pixels => "pixels",
});

words!(SlideFrom {
    SlideFrom::Left => "left",
    SlideFrom::Right => "right",
    SlideFrom::Top => "top",
    SlideFrom::Bottom => "bottom",
});

words!(ShowKind {
    ShowKind::Always => "always",
    ShowKind::ShowWhile => "visible_in",
    ShowKind::HideWhile => "hidden_in",
});

words!(TransitionKind {
    TransitionKind::None => "none",
    TransitionKind::Fade => "fade",
    TransitionKind::Left => "left",
    TransitionKind::Right => "right",
    TransitionKind::Top => "top",
    TransitionKind::Bottom => "bottom",
});

words!(GradientKind {
    GradientKind::Linear => "linear",
    GradientKind::Radial => "radial",
});

words!(GradientOver {
    GradientOver::Shape => "shape",
    GradientOver::Vizlet => "vizlet",
});

words!(BlendMode {
    BlendMode::Normal => "normal",
    BlendMode::Add => "add",
    BlendMode::Screen => "screen",
    BlendMode::Multiply => "multiply",
});

words!(RowsView {
    RowsView::All => "all",
    RowsView::Filled => "filled",
});

words!(Section {
    Section::Draws => "draws",
    Section::Look => "look",
    Section::StarCalc => "starcalc",
    Section::Transform => "transform",
    Section::Pivot => "pivot",
    Section::Transitions => "transitions",
    Section::Animations => "animations",
    Section::Blending => "blending",
    Section::OuterGlow => "outer_glow",
    Section::InnerGlow => "inner_glow",
    Section::Shadow => "shadow",
    Section::Blur => "blur",
    Section::Gradient => "gradient",
    Section::EdgeFade => "edge_fade",
    Section::Tint => "tint",
    Section::Pulse => "pulse",
    Section::Axes => "axes",
    Section::Buttons => "buttons",
    Section::DeviceInfo => "device_info",
    Section::MatchSignals => "match_signals",
    Section::WhenPressed => "when_pressed",
    Section::Area => "area",
    Section::Copies => "copies",
    Section::EngramRows => "engram_rows",
    Section::KinesisRows => "kinesis_rows",
    Section::GliaRows => "glia_rows",
    Section::Node => "node",
});

words!(EndCaps {
    EndCaps::Flat => "flat",
    EndCaps::Round => "round",
    EndCaps::Square => "square",
});

words!(GridStyle {
    GridStyle::Lines => "lines",
    GridStyle::Dots => "dots",
    GridStyle::Polar => "polar",
});

words!(GridSize {
    GridSize::Fill => "fill",
    GridSize::Pixels => "pixels",
});

words!(TextDirection {
    TextDirection::Horizontal => "horizontal",
    TextDirection::UpsideDown => "upside_down",
    TextDirection::Up => "up",
    TextDirection::Down => "down",
    TextDirection::Upright => "upright",
});

words!(TextAlignment {
    TextAlignment::Left => "left",
    TextAlignment::Center => "center",
    TextAlignment::Right => "right",
});

words!(TextGrowth {
    TextGrowth::Up => "up",
    TextGrowth::Both => "both",
    TextGrowth::Down => "down",
});

words!(OutlineAlign {
    OutlineAlign::Inside => "inside",
    OutlineAlign::Centre => "centre",
    OutlineAlign::Outside => "outside",
});

words!(OutlineStyle {
    OutlineStyle::Solid => "solid",
    OutlineStyle::Dashed => "dashed",
    OutlineStyle::Dotted => "dotted",
});

pub(super) const LINE: &str = "line";
pub(super) const PATH: &str = "path";
pub(super) const TEXT_BOX: &str = "text_box";
pub(super) const TEXT_CANVAS: &str = "text_canvas";
pub(super) const GRID: &str = "grid";
pub(super) const CUSTOM: &str = "custom";
pub(super) const AUDIO: &str = "audio";

/// The shape's word. A Line, a Path, a Grid, an Audio and the two for text have more to them, in columns and tables of their
/// own.
pub(super) fn of_shape(shape: &Shape) -> &'static str {
    match shape {
        Shape::Ellipse => "ellipse",
        Shape::Rectangle => "rectangle",
        Shape::Triangle => "triangle",
        Shape::Polygon => "polygon",
        Shape::Trapezoid => "trapezoid",
        Shape::Star => "star",
        Shape::Line(_) => LINE,
        Shape::Path(_) => PATH,
        Shape::Arc => "arc",
        Shape::Cross => "cross",
        Shape::Arrow => "arrow",
        Shape::Crosshair => "crosshair",
        Shape::TickMarks => "tick_marks",
        Shape::BracketCorners => "bracket_corners",
        Shape::Heart => "heart",
        Shape::TextBox(_) => TEXT_BOX,
        Shape::TextCanvas(_) => TEXT_CANVAS,
        Shape::Grid(_) => GRID,
        Shape::Custom(_) => CUSTOM,
        Shape::Audio(_) => AUDIO,
    }
}

/// The shape a word stands for, if it is one that has nothing more to it.
pub(super) fn plain_shape(word: &str) -> Option<Shape> {
    [
        Shape::Ellipse,
        Shape::Rectangle,
        Shape::Triangle,
        Shape::Polygon,
        Shape::Trapezoid,
        Shape::Star,
        Shape::Arc,
        Shape::Cross,
        Shape::Arrow,
        Shape::Crosshair,
        Shape::TickMarks,
        Shape::BracketCorners,
        Shape::Heart,
    ]
    .into_iter()
    .find(|shape| of_shape(shape) == word)
}
