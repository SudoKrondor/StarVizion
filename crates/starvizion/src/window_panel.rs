//! The right panel's Vizlet Window tab (`docs/ui-layout.md`, Vizlet Window Panel). For now only
//! how the window behaves; its identity, size, background and when it shows come with slice 11.

use std::time::Duration;

use eframe::egui::Ui;
use starvizion_model::{Vizlet, WindowSettings};

use crate::vizlet_windows::Readout;

/// `vizlet`'s window switches, and what its window drew lately (`readout`, `None` while it has
/// no window). Returns its window settings if one was changed.
pub fn show(ui: &mut Ui, vizlet: &Vizlet, readout: Option<Readout>) -> Option<WindowSettings> {
    let mut window = vizlet.window.clone();
    ui.strong(&vizlet.name);
    ui.separator();
    ui.checkbox(&mut window.always_on_top, "Always on top");
    ui.checkbox(&mut window.click_through, "Click-through")
        .on_hover_text(
            "The mouse passes through the window to the game. Turn it off here to drag or \
             right-click the window.",
        );
    ui.checkbox(&mut window.locked, "Locked")
        .on_hover_text("The window cannot be dragged.");
    ui.separator();
    show_readout(ui, readout);
    ui.separator();
    ui.weak("Size, background and when to show come in a later slice.");
    (window != vizlet.window).then_some(window)
}

/// Frames the window drew in the last second and their average time, so a pilot can see a
/// Vizlet costs little beside the game.
fn show_readout(ui: &mut Ui, readout: Option<Readout>) {
    let Some(readout) = readout else {
        ui.weak("The window is off.");
        return;
    };
    ui.label(format!(
        "Window: {} frames/s, {:.2} ms per frame",
        readout.frames, readout.milliseconds
    ))
    .on_hover_text(
        "Frames this Vizlet's window drew in the last second, and the average time of each, from \
         reading input to showing the frame. A Vizlet with nothing moving draws nothing.",
    );
    // WHY: the readout changes while nothing else in the main window does.
    ui.ctx().request_repaint_after(Duration::from_secs(1));
}
