//! Evaluates nothing itself: takes each Engram a Vizlet window shows, with its values already
//! worked out, as a [`Layer`], and draws it into the window.
//!
//! The API uses egui's geometry, colour and painter types on purpose: Vizlet windows are egui
//! viewports (D21), so converting to a type of our own and back would only add a copy.

#![forbid(unsafe_code)]

mod layer;

pub use layer::{BarOrigin, Layer, Primitive, paint, shapes};
