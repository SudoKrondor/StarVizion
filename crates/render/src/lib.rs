//! Evaluates nothing itself: takes a NeuroNode's already-evaluated values as a [`Layer`] and draws
//! it into a Vizlet window.
//!
//! The API uses egui's geometry, colour and painter types on purpose: Vizlet windows are egui
//! viewports (D21), so converting to a type of our own and back would only add a copy.

#![forbid(unsafe_code)]

mod layer;

pub use layer::{BarOrigin, Layer, Primitive, paint, shapes};
