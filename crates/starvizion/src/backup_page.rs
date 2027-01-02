//! The page of the Settings dialog about one backup (D78): what is in it, with a button to put back each thing or
//! everything. It takes the place of the settings, as nothing more may open over the window (D80).

use eframe::egui::{self, Align, Layout, Ui, vec2};
use starvizion_model::{
    BackupContents, DeviceNaming, HoloFrame, HoloFrameId, Library, SwitchedOn, UserLibrary,
};

use crate::backups::{BackupMaker, Opened, Wanted};
use crate::device_names;
use crate::follow;
use crate::library_panel;

/// How tall the list of what is in a backup is before it scrolls.
const HEIGHT: f32 = 320.0;

/// What there is now, which says what putting something back will do.
#[derive(Clone, Copy)]
pub struct Now<'a> {
    pub library: &'a Library,
    /// The Vizlets and HoloFrames that are on.
    pub on: &'a SwitchedOn,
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

/// What the user is asked before it is put back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asks {
    Everything,
    /// This HoloFrame: windows that are on would close.
    HoloFrame(HoloFrameId),
}

/// Shows the backup `opened`, called `title`. `asks` is what the user is asked about, if anything.
pub fn show(
    ui: &mut Ui,
    (title, opened): (&str, &Opened),
    said: Option<&Result<String, String>>,
    asks: &mut Option<Asks>,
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
    match asks {
        None => {}
        Some(Asks::Everything) => return question(ui, asks, opened.is_busy).or(action),
        Some(Asks::HoloFrame(id)) => {
            let holoframe = contents.holoframes.iter().find(|it| it.id() == *id);
            if let Some(holoframe) = holoframe {
                match closes_windows(ui, holoframe, now) {
                    None => return action,
                    Some(goes_on) => {
                        if goes_on {
                            backups.take(holoframe_wanted(holoframe, now));
                        }
                    }
                }
            }
            *asks = None;
            return action;
        }
    }
    let everything = ui
        .add_enabled(can_put_back, egui::Button::new("Put everything back…"))
        .on_hover_text("Makes everything as it was when this backup was made. It asks first");
    if everything.clicked() {
        *asks = Some(Asks::Everything);
    }
    ui.add_space(4.0);
    egui::ScrollArea::vertical()
        .id_salt("backup_contents")
        .max_height(HEIGHT)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.add_enabled_ui(can_put_back, |ui| match things(ui, contents, now) {
                Some(Wanted::HoloFrame(id, _)) if would_close(contents, id, now) => {
                    *asks = Some(Asks::HoloFrame(id));
                }
                Some(wanted) => backups.take(wanted),
                None => {}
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

fn question(ui: &mut Ui, asks: &mut Option<Asks>, is_busy: bool) -> Option<PageAction> {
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
            *asks = None;
        }
    });
    action
}

/// Whether putting this HoloFrame back closes windows: it comes back off, and the Vizlets that go into it follow it.
fn would_close(contents: &BackupContents, id: HoloFrameId, now: Now<'_>) -> bool {
    let mut holoframes = contents.holoframes.iter();
    let holoframe = holoframes.find(|holoframe| holoframe.id() == id);
    holoframe.is_some_and(|it| !now.on.would_go_off(it.vizlets(), now.library).is_empty())
}

/// What putting `holoframe` back does, and which windows that closes. They can be closed by themselves while the user
/// is asked, and are not named then.
fn what_it_does(holoframe: &HoloFrame, library: &Library, on: &SwitchedOn) -> String {
    let mut does = format!(
        "\"{}\" comes back switched off, and the Vizlets you still have go into it and follow it.",
        holoframe.name
    );
    let closing = on.would_go_off(holoframe.vizlets(), library);
    let names = closing.iter().filter_map(|&id| library.vizlet_name(id));
    if let Some(names) = follow::listed(names) {
        let windows = if closing.len() == 1 {
            "window"
        } else {
            "windows"
        };
        does += &format!(" That closes the {windows} of {names}.");
    }
    does
}

/// Asks whether to put `holoframe` back though windows close. Returns the answer, once there is one.
fn closes_windows(ui: &mut Ui, holoframe: &HoloFrame, now: Now<'_>) -> Option<bool> {
    ui.label(what_it_does(holoframe, now.library, now.on));
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let goes_on = ui.button("Put back").clicked();
        let is_answered = ui.button("Cancel").clicked() || goes_on;
        is_answered.then_some(goes_on)
    })
    .inner
}

/// A HoloFrame to put back, with those of its Vizlets that are gone.
fn holoframe_wanted(holoframe: &HoloFrame, now: Now<'_>) -> Wanted {
    let vizlets = holoframe.vizlets();
    let gone = vizlets.filter(|&id| !now.library.has_vizlet(id)).collect();
    Wanted::HoloFrame(holoframe.id(), gone)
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
            wanted = Some(holoframe_wanted(holoframe, now));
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

#[cfg(test)]
mod tests {
    use starvizion_model::WindowPosition;

    use super::*;
    use crate::graph_editor::GraphEditor;

    #[test]
    fn the_question_names_the_windows_that_close_and_leaves_that_out_when_none_does_any_more() {
        let mut library = Library::default();
        let mut racing = HoloFrame::new("Racing");
        let mut on = SwitchedOn::default();
        let vizlets = ["Chat", "Stick", "Throttle"].map(|name| {
            let at = WindowPosition::default();
            let mut vizlet = GraphEditor::default().create_vizlet(&mut library, at);
            vizlet.name = name.to_owned();
            racing.put_in(vizlet.id());
            on.turn_on(vizlet.id());
            library.insert_vizlet(vizlet.clone());
            vizlet.id()
        });
        let begins = "\"Racing\" comes back switched off, and the Vizlets you still have go into it and follow it.";
        let closes = [
            " That closes the windows of \"Chat\", \"Stick\" and \"Throttle\".",
            " That closes the windows of \"Stick\" and \"Throttle\".",
            " That closes the window of \"Throttle\".",
        ];
        for (closes, vizlet) in closes.iter().zip(vizlets) {
            let does = what_it_does(&racing, &library, &on);
            assert_eq!(does, format!("{begins}{closes}"));
            on.turn_off(vizlet);
        }
        assert_eq!(what_it_does(&racing, &library, &on), begins);
    }
}
