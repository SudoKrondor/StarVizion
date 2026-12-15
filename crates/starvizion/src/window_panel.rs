//! The right panel's Vizlet Window tab (`docs/ui-layout.md`, Vizlet Window Panel). For now only
//! how the window behaves; its identity, size, background and when it shows come with slice 11.

use eframe::egui::Ui;
use starvizion_model::{Vizlet, WindowSettings};

use crate::click_through;

/// `vizlet`'s window switches. Returns its window settings if one was changed.
pub fn show(ui: &mut Ui, vizlet: &Vizlet) -> Option<WindowSettings> {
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
    // TEMPORARY: the click-through experiment (click_through.rs).
    ui.separator();
    ui.label("Test: click-through method");
    let mut method = click_through::method(vizlet.id());
    for choice in click_through::Method::ALL {
        ui.radio_value(&mut method, choice, choice.label());
    }
    click_through::set_method(vizlet.id(), method);
    ui.weak("Pick one, tick Click-through, move the stick: does the dot move, and do clicks reach the game?");
    ui.separator();
    ui.weak("Size, background and when to show come in a later slice.");
    (window != vizlet.window).then_some(window)
}
