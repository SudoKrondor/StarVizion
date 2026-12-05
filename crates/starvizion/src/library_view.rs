//! The Library view, the landing page: Vizlets, HoloFrames and Properties, in thirds
//! (`docs/ui-layout.md`, Library View). Until the Library view slice, the Vizlets pane only names
//! the Vizlets read from the User Library; double-clicking one opens it in the Editor.

use eframe::egui::{self, Ui};
use starvizion_model::{Library, VizletId};

/// Returns the Vizlet the user double-clicked, to open in the Editor.
pub fn show(ui: &mut Ui, library: &Library) -> Option<VizletId> {
    let third = ui.available_width() / 3.0;
    let opened = egui::Panel::left("library_vizlets")
        .resizable(true)
        .default_size(third)
        .show(ui, |ui| vizlets(ui, library))
        .inner;
    egui::Panel::right("library_properties")
        .resizable(true)
        .default_size(third)
        .show(ui, |ui| {
            pane(ui, "Properties", "Select a Vizlet or a HoloFrame.")
        });
    egui::CentralPanel::default().show(ui, |ui| pane(ui, "HoloFrames", "No HoloFrames yet."));
    opened
}

fn pane(ui: &mut Ui, title: &str, empty: &str) {
    ui.heading(title);
    ui.separator();
    ui.weak(empty);
}

fn vizlets(ui: &mut Ui, library: &Library) -> Option<VizletId> {
    let mut vizlets: Vec<(&str, VizletId)> = library
        .vizlets()
        .map(|vizlet| (vizlet.name.as_str(), vizlet.id()))
        .collect();
    if vizlets.is_empty() {
        pane(ui, "Vizlets", "No Vizlets yet.");
        return None;
    }
    vizlets.sort_unstable_by_key(|&(name, _)| name);
    ui.heading("Vizlets");
    ui.separator();
    let mut opened = None;
    for (name, id) in vizlets {
        let label = ui
            .add(egui::Label::new(name).sense(egui::Sense::click()))
            .on_hover_text("Double-click to open it in the Editor");
        if label.double_clicked() {
            opened = Some(id);
        }
    }
    opened
}
