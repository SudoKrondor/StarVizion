//! The Library view, the landing page: Vizlets, HoloFrames and Properties, in thirds
//! (`docs/ui-layout.md`, Library View). Until the Library view slice, the Vizlets pane is a plain
//! list of the Vizlets read from the User Library: each with a play button that switches its
//! window on or off and its ON/OFF status; double-clicking a name opens it in the Editor; its
//! "more" menu renames it in place, or deletes it after asking.

use eframe::egui::{self, Id, Key, RichText, Ui};
use starvizion_model::{Library, VizletId};

use crate::signals_panel::{CONNECTED, MISSING};
use crate::vizlet_windows::VizletWindows;

/// What the user asked for in the Library view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryAction {
    /// Open the Vizlet in the Editor.
    Open(VizletId),
    /// Switch its window on (`true`) or off.
    Show(VizletId, bool),
    /// Delete it for good, with its file; the user has confirmed.
    Delete(VizletId),
    /// Give it this name, already checked and not its name now.
    Rename(VizletId, String),
}

/// A Vizlet whose name is being typed in its row, after "Rename…" in its menu.
#[derive(Clone)]
struct Renaming {
    id: VizletId,
    name: String,
    /// The text field has been given the keyboard focus, with its text selected.
    focused: bool,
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
    let renaming_id = Id::unique("library_rename_vizlet");
    let mut renaming = ui.data(|data| data.get_temp::<Renaming>(renaming_id));
    let refused_id = Id::unique("library_refused_name");
    let mut refused = ui.data(|data| data.get_temp::<String>(refused_id));
    if let Some(message) = refused.clone() {
        ui.horizontal(|ui| {
            ui.colored_label(ui.visuals().warn_fg_color, format!("⚠ {message}"));
            if ui.small_button("×").on_hover_text("Dismiss").clicked() {
                refused = None;
            }
        });
    }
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
            if let Some(typing) = renaming.as_mut().filter(|renaming| renaming.id == id) {
                match rename_field(ui, typing) {
                    Renamed::Typing => {}
                    Renamed::Dropped => renaming = None,
                    Renamed::Kept(typed) => {
                        match library.new_name_of_vizlet(id, &typed) {
                            Ok(new) => action = new.map(|new| LibraryAction::Rename(id, new)),
                            Err(error) => {
                                tracing::warn!("{error}");
                                refused = Some(error.to_string());
                            }
                        }
                        renaming = None;
                    }
                }
                return;
            }
            let label = ui
                .add(egui::Label::new(name).sense(egui::Sense::click()))
                .on_hover_text("Double-click to open it in the Editor");
            if label.double_clicked() {
                action = Some(LibraryAction::Open(id));
            }
            ui.menu_button("…", |ui| {
                if ui.button("Rename…").clicked() {
                    refused = None;
                    renaming = Some(Renaming {
                        id,
                        name: name.to_owned(),
                        focused: false,
                    });
                    ui.close();
                }
                if ui.button("Delete…").clicked() {
                    ui.data_mut(|data| data.insert_temp(asking, id));
                    ui.close();
                }
            })
            .response
            .on_hover_text("More");
        });
    }
    // WHY: a Vizlet deleted elsewhere while its name was being typed has no row to type it in.
    renaming.take_if(|renaming| !vizlets.iter().any(|&(_, id)| id == renaming.id));
    ui.data_mut(|data| match renaming {
        Some(renaming) => {
            data.insert_temp(renaming_id, renaming);
        }
        None => data.remove::<Renaming>(renaming_id),
    });
    ui.data_mut(|data| match refused {
        Some(message) => {
            data.insert_temp(refused_id, message);
        }
        None => data.remove::<String>(refused_id),
    });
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

/// Where typing a new name has got to.
enum Renamed {
    /// The user is still typing.
    Typing,
    /// Enter or a click elsewhere kept this text.
    Kept(String),
    /// Escape dropped it.
    Dropped,
}

/// The text field in place of the name of a Vizlet being renamed. It takes the focus with its
/// text selected, so typing replaces the name.
fn rename_field(ui: &mut Ui, renaming: &mut Renaming) -> Renamed {
    let mut output = egui::TextEdit::singleline(&mut renaming.name)
        .desired_width(180.0)
        .hint_text("Vizlet name")
        .show(ui);
    if !renaming.focused {
        output.response.request_focus();
        let all = egui::text::CCursorRange::select_all(&output.galley);
        output.state.cursor.set_char_range(Some(all));
        output.state.store(ui.ctx(), output.response.id);
        renaming.focused = true;
        return Renamed::Typing;
    }
    if !output.response.lost_focus() {
        return Renamed::Typing;
    }
    if ui.input(|input| input.key_pressed(Key::Escape)) {
        return Renamed::Dropped;
    }
    Renamed::Kept(renaming.name.clone())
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
