//! The page of the Settings dialog about one backup (D78): what is in it, with a button to put back each thing or
//! everything. It takes the place of the settings, as nothing more may open over the window (D80).

use eframe::egui::{self, Align, Layout, Ui, vec2};
use starvizion_model::{BackupContents, DeviceNaming, Library, UserLibrary};

use crate::backups::{BackupMaker, Opened, Wanted};
use crate::device_names;
use crate::library_panel;

/// How tall the list of what is in a backup is before it scrolls.
const HEIGHT: f32 = 320.0;

/// What there is now, which says what putting something back will do.
#[derive(Clone, Copy)]
pub struct Now<'a> {
    pub library: &'a Library,
    pub user_library: &'a UserLibrary,
    /// The database is open. Without it nothing is saved, so nothing can be put back.
    pub can_save: bool,
    /// There is something to back up.
    pub has_something: bool,
}

/// What was clicked that is not done here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageAction {
    Back,
    /// The user has confirmed it.
    PutEverythingBack,
}

/// Shows the backup `opened`, called `title`. `asks` is whether the user is asked about putting everything back.
pub fn show(
    ui: &mut Ui,
    (title, opened): (&str, &Opened),
    said: Option<&Result<String, String>>,
    asks: &mut bool,
    (backups, now): (&BackupMaker, Now<'_>),
) -> Option<PageAction> {
    let mut action = None;
    ui.horizontal(|ui| {
        let back = ui.add_enabled(!opened.is_busy, egui::Button::new("‹ Back"));
        if back.clicked() {
            action = Some(PageAction::Back);
        }
        ui.add(egui::Label::new(egui::RichText::new(title).strong()).truncate());
    });
    ui.add_space(6.0);
    self::said(ui, said);
    let Some(contents) = &opened.contents else {
        if opened.is_busy {
            ui.weak("Opening…");
        }
        return action;
    };
    let can_put_back = now.can_save && !opened.is_busy;
    if *asks {
        return question(ui, asks, opened.is_busy).or(action);
    }
    let everything = ui
        .add_enabled(can_put_back, egui::Button::new("Put everything back…"))
        .on_hover_text("Makes everything as it was when this backup was made. It asks first");
    if everything.clicked() {
        *asks = true;
    }
    ui.add_space(4.0);
    egui::ScrollArea::vertical()
        .id_salt("backup_contents")
        .max_height(HEIGHT)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.add_enabled_ui(can_put_back, |ui| {
                if let Some(wanted) = things(ui, contents, now) {
                    backups.take(wanted);
                }
            });
        });
    action
}

/// What was put back last, or why something was not.
pub fn said(ui: &mut Ui, said: Option<&Result<String, String>>) {
    match said {
        None => return,
        Some(Ok(done)) => ui.label(format!("✔ {done}")),
        Some(Err(why)) => ui.colored_label(ui.visuals().error_fg_color, format!("⚠ {why}")),
    };
    ui.add_space(4.0);
}

fn question(ui: &mut Ui, asks: &mut bool, is_busy: bool) -> Option<PageAction> {
    let mut action = None;
    ui.label(
        "Everything you have now is replaced with what is in this backup. StarVizion backs up what \
         you have now first. Undo cannot take this back.",
    );
    ui.add_space(4.0);
    if is_busy {
        ui.weak("Putting back…");
        return None;
    }
    ui.horizontal(|ui| {
        if ui.button("Put everything back").clicked() {
            action = Some(PageAction::PutEverythingBack);
        }
        if ui.button("Cancel").clicked() {
            *asks = false;
        }
    });
    action
}

/// A line for each thing in the backup. Returns the one to put back.
fn things(ui: &mut Ui, contents: &BackupContents, now: Now<'_>) -> Option<Wanted> {
    let mut wanted = None;
    if !contents.vizlets.is_empty() {
        ui.strong("Vizlets");
    }
    for vizlet in &contents.vizlets {
        if line(ui, &vizlet.name, "", now.library.has_vizlet(vizlet.id)) {
            wanted = Some(Wanted::Vizlet(vizlet.id));
        }
    }
    if !contents.holoframes.is_empty() {
        ui.strong("HoloFrames");
    }
    for holoframe in &contents.holoframes {
        let is_there = now.library.holoframe(holoframe.id()).is_some();
        if line(ui, &holoframe.name, "", is_there) {
            let vizlets = holoframe.vizlets();
            let gone = vizlets.filter(|&id| !now.library.has_vizlet(id)).collect();
            wanted = Some(Wanted::HoloFrame(holoframe.id(), gone));
        }
    }
    if !contents.saved.is_empty() {
        ui.strong("Library");
    }
    for saved in &contents.saved {
        let is_there = now.user_library.get(saved.id).is_some();
        let kind = library_panel::word_of(saved.kind);
        if line(ui, &saved.name, kind, is_there) {
            wanted = Some(Wanted::Saved(saved.id));
        }
    }
    if let Some(names) = names_in(&contents.devices) {
        ui.strong("Devices");
        let put_back = row(ui, &names, "", "Put back").on_hover_text(
            "Gives these devices the names and icons they had, in place of those they have now",
        );
        if put_back.clicked() {
            wanted = Some(Wanted::Names);
        }
    }
    wanted
}

/// One Vizlet, HoloFrame or thing in the Library. Returns whether it is to be put back.
fn line(ui: &mut Ui, name: &str, kind: &str, is_there: bool) -> bool {
    let (label, hint) = if is_there {
        ("Put back a copy", "It is still there, and stays as it is")
    } else {
        ("Put back", "It is not there any more")
    };
    row(ui, name, kind, label).on_hover_text(hint).clicked()
}

/// `name` and, weaker, `kind`, with a button at the right.
fn row(ui: &mut Ui, name: &str, kind: &str, button: &str) -> egui::Response {
    // WHY: a layout centred across the line would else be as tall as all the room there is.
    let line = vec2(ui.available_width(), ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(line, Layout::right_to_left(Align::Center), |ui| {
        let button = ui.button(button);
        ui.weak(kind);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.add(egui::Label::new(name).truncate())
                .on_hover_text(name);
        });
        button
    })
    .inner
}

/// "Names of 2 devices", or `None` if the user gave none.
fn names_in(devices: &[DeviceNaming]) -> Option<String> {
    match device_names::named(devices) {
        0 => None,
        1 => Some("Names of 1 device".to_owned()),
        count => Some(format!("Names of {count} devices")),
    }
}
