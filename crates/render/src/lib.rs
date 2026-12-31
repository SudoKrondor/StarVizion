//! Evaluates nothing itself: takes each Engram a Vizlet window shows, with its values already
//! worked out, as a [`Layer`], and draws it into the window.
//!
//! The API uses egui's geometry, colour and painter types on purpose: Vizlet windows are egui
//! viewports (D21), so converting to a type of our own and back would only add a copy.

#![forbid(unsafe_code)]

mod cut;
mod figure;
mod form;
mod gradient;
mod layer;
mod stacked;
mod transform;

pub use cut::Cut;
pub use figure::{Caps, Dashes, Figure};
pub use form::{Form, Grid, GridPattern, PathPoint, curve};
pub use gradient::{Gradient, GradientStop, Spread};
pub use layer::{
    Arriving, Face, Layer, LetterWave, Letters, LineScroll, Motion, Outline, OutlineAlign,
    OutlineStyle, Paint, Part, Primitive, Shadow, Side, Slide, TextFont, paint, paint_part,
};
pub use transform::Transform;
