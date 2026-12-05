//! The Library view, the landing page: Vizlets, HoloFrames and Properties, in thirds
//! (`docs/ui-layout.md`, Library View). Until the Library view slice, the Vizlets pane only names
//! the Vizlets read from the User Library.

use eframe::egui::{self, Ui};
use starvizion_model::Library;

pub fn show(ui: &mut Ui, library: &Library) {
    let third = ui.available_width() / 3.0;
    egui::Panel::left("library_vizlets")
        .resizable(true)
        .default_size(third)
        .show(ui, |ui| vizlets(ui, library));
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

fn vizlets(ui: &mut Ui, library: &Library) {
    let mut names: Vec<&str> = library
        .vizlets()
        .map(|vizlet| vizlet.name.as_str())
        .collect();
    if names.is_empty() {
        pane(ui, "Vizlets", "No Vizlets yet.");
        return;
    }
    names.sort_unstable();
    ui.heading("Vizlets");
    ui.separator();
    for name in names {
        ui.label(name);
    }
}
