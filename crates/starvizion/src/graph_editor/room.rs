//! How the panes of the Engram and the Synapse editor share a small window, or one with large text (D115). Each is
//! dragged by the user, and stops where the others would have too little left.

use eframe::egui::Ui;

/// What is always left for PREVIEW and the StarCalc area, beside the node.
const BESIDE_NODE: f32 = 330.0;
/// The narrowest the node's pane is made for that: a Synapse's rows still fit.
const NARROWEST_NODE: f32 = 290.0;
/// The lowest the StarCalc area is made for what is above it.
const LOWEST_STARCALC: f32 = 120.0;

/// The widest the node's pane gets in `ui`, which has both panes.
pub fn for_node(ui: &Ui) -> f32 {
    (ui.available_width() - BESIDE_NODE).max(NARROWEST_NODE)
}

/// The tallest the StarCalc area gets in `ui`, with `above` left over it.
pub fn for_starcalc(ui: &Ui, above: f32) -> f32 {
    (ui.available_height() - above).max(LOWEST_STARCALC)
}
