//! The Library view, the landing page: Vizlets, HoloFrames and Properties, in thirds
//! (`docs/ui-layout.md`, Library View). Empty until the Library view slice.

use eframe::egui::{self, Ui};

pub fn show(ui: &mut Ui) {
    let third = ui.available_width() / 3.0;
    egui::Panel::left("library_vizlets")
        .resizable(true)
        .default_size(third)
        .show(ui, |ui| pane(ui, "Vizlets", "No Vizlets yet."));
    egui::Panel::right("library_properties")
        .resizable(true)
        .default_size(third)
        .show(ui, |ui| {
            pane(ui, "Properties", "Select a Vizlet or a HoloFrame.")
        });
    egui::CentralPanel::default().show(ui, |ui| pane(ui, "HoloFrames", "No HoloFrames yet."));
}

fn pane(ui: &mut Ui, title: &str, empty: &str) {
    ui.heading(title);
    ui.separator();
    ui.weak(empty);
}
