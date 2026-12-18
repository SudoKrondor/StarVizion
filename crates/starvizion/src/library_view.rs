//! The Library view, the landing page: Vizlets, HoloFrames and Properties, in thirds
//! (`docs/ui-layout.md`, Library View). Until the Library view slice, the Vizlets pane is a plain
//! list of the Vizlets read from the User Library: each with a play button that switches its
//! window on or off and its ON/OFF status; double-clicking a name opens it in the Editor; its
//! "more" menu deletes it, after asking.

use eframe::egui::{self, Id, RichText, Ui};
use starvizion_model::{Library, VizletId};

use crate::signals_panel::{CONNECTED, MISSING};
use crate::vizlet_windows::VizletWindows;

/// What the user asked for in the Library view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryAction {
    /// Open the Vizlet in the Editor.
    Open(VizletId),
    /// Switch its window on (`true`) or off.
    Show(VizletId, bool),
    /// Delete it for good, with its file; the user has confirmed.
    Delete(VizletId),
}

pub fn show(ui: &mut Ui, library: &Library, windows: &VizletWindows) -> Option<LibraryAction> {
    let third = ui.available_width() / 3.0;
    let opened = egui::Panel::left("library_vizlets")
        .resizable(true)
        .default_size(third)
        .show(ui, |ui| vizlets(ui, library, windows))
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

fn vizlets(ui: &mut Ui, library: &Library, windows: &VizletWindows) -> Option<LibraryAction> {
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
    let mut action = None;
    let asking = Id::unique("library_delete_vizlet");
    for &(name, id) in &vizlets {
        ui.horizontal(|ui| {
            let shown = windows.is_shown(id);
            let (play, hint) = if shown {
                ("⏹", "Switch its window off")
            } else {
                ("▶", "Switch its window on")
            };
            if ui.button(play).on_hover_text(hint).clicked() {
                action = Some(LibraryAction::Show(id, !shown));
            }
            let (status, colour) = if shown {
                ("ON", CONNECTED)
            } else {
                ("OFF", MISSING)
            };
            ui.label(RichText::new(status).small().strong().color(colour));
            let label = ui
                .add(egui::Label::new(name).sense(egui::Sense::click()))
                .on_hover_text("Double-click to open it in the Editor");
            if label.double_clicked() {
                action = Some(LibraryAction::Open(id));
            }
            ui.menu_button("…", |ui| {
                if ui.button("Delete…").clicked() {
                    ui.data_mut(|data| data.insert_temp(asking, id));
                    ui.close();
                }
            })
            .response
            .on_hover_text("More");
        });
    }
    let pending = ui.data(|data| data.get_temp::<VizletId>(asking));
    if let Some(id) = pending {
        let name = vizlets
            .iter()
            .find(|&&(_, other)| other == id)
            .map_or("this Vizlet", |&(name, _)| name);
        match confirm_delete(ui, name) {
            Some(true) => {
                ui.data_mut(|data| data.remove::<VizletId>(asking));
                action = Some(LibraryAction::Delete(id));
            }
            Some(false) => ui.data_mut(|data| data.remove::<VizletId>(asking)),
            None => {}
        }
    }
    action
}

/// "Are you sure?" for deleting the Vizlet `name`: `Some(true)` when confirmed, `Some(false)`
/// when cancelled (Cancel, Escape or a click outside), `None` while it is still open.
fn confirm_delete(ui: &mut Ui, name: &str) -> Option<bool> {
    let mut answer = None;
    let modal = egui::Modal::new(Id::unique("library_delete_vizlet_modal")).show(ui.ctx(), |ui| {
        ui.set_max_width(360.0);
        ui.heading("Delete this Vizlet?");
        ui.label(format!(
            "Are you sure? \"{name}\" and its file are deleted from the User Library for good, \
             with its own Synapses, Engrams and NeuroNodes. Its window closes."
        ));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Delete").clicked() {
                answer = Some(true);
            }
            if ui.button("Cancel").clicked() {
                answer = Some(false);
            }
        });
    });
    if answer.is_none() && modal.should_close() {
        answer = Some(false);
    }
    answer
}
