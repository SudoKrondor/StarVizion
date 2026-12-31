//! Putting back what was read out of a backup (D78): one Vizlet, one HoloFrame (`whole_holoframes.rs`), one thing in
//! the User Library or the names of devices, which Undo takes back, or everything, which it does not.

use std::collections::HashSet;
use std::sync::Arc;

use eframe::egui;
use starvizion_model::{
    Database, DatabaseError, DeviceNaming, Item, ReadyDatabase, Saved, TakenItem, VizletId,
};

use super::{By, StarVizionApp};
use crate::backups::Taken;
use crate::card_pictures::CardPictures;
use crate::graph_editor::GraphEditor;
use crate::library_view::LibraryView;

impl StarVizionApp {
    /// Takes what was read out of a backup since the last frame, puts it where it goes, and says so in Settings.
    pub(super) fn put_back_from_backup(&mut self, context: &egui::Context) {
        while let Some(taken) = self.backups.taken() {
            // WHY: asked for a while ago, so not part of what the user is doing now.
            self.gestures.single();
            match taken {
                Taken::Vizlet(item) => {
                    let said = self.vizlet_from_backup(*item);
                    self.backups.put_back(Ok(said));
                }
                Taken::HoloFrame(taken) => {
                    let said = self.holoframe_from_backup(taken);
                    self.backups.put_back(Ok(said));
                }
                Taken::Saved(item) => {
                    let said = self.saved_from_backup(*item);
                    self.backups.put_back(Ok(said));
                }
                Taken::Names(names) => {
                    let said = self.names_from_backup(names);
                    self.backups.put_back(Ok(said));
                }
                Taken::Everything(ready) => {
                    let said = self.everything_from_backup(context, &ready);
                    self.settings.everything_answered();
                    self.backups.put_everything_back(said);
                }
            }
        }
    }

    /// Adds a Vizlet out of a backup, switched off and selected. Returns what is said of it.
    fn vizlet_from_backup(&mut self, item: TakenItem) -> String {
        let (name, problems) = self.add_vizlet_from_backup(item);
        said_of(&format!("\"{name}\" is back, switched off"), &problems)
    }

    /// The same. Returns what it is called now, and a line for each part of it that is missing.
    pub(super) fn add_vizlet_from_backup(&mut self, item: TakenItem) -> (String, Vec<String>) {
        let TakenItem {
            saved,
            pictures,
            problems,
        } = item;
        let Saved::Vizlet(whole) = saved else {
            unreachable!("only a Vizlet is among the Vizlets of a backup");
        };
        let vizlet = self.library.add_old(*whole);
        let (id, name) = (vizlet.id(), vizlet.name.clone());
        // WHY: Redo would switch it on, as it does one that was on when it was deleted.
        self.on_when_deleted.remove(&id);
        self.library_changed(vec![Item::Vizlet(vizlet)], By::User);
        for picture in pictures.into_iter().flatten() {
            let autosave = self.autosave.as_ref().ok();
            self.card_pictures.give(id, picture, autosave);
        }
        self.library_view.select(id);
        (name, problems)
    }

    /// Adds something out of a backup to the User Library. Returns what is said of it.
    fn saved_from_backup(&mut self, item: TakenItem) -> String {
        let saved = self.user_library.as_new(item.saved);
        let (pictured, name) = (saved.summary().pictured(), saved.name().to_owned());
        if self.add_saved(saved) {
            let autosave = self.autosave.as_ref().ok();
            for (id, picture) in pictured.into_iter().zip(item.pictures) {
                if let Some(picture) = picture {
                    self.card_pictures.give(id, picture, autosave);
                }
            }
        }
        said_of(&format!("\"{name}\" is in the Library"), &item.problems)
    }

    /// Gives the devices in a backup the names they have there. Returns what is said of it.
    fn names_from_backup(&mut self, names: Vec<DeviceNaming>) -> String {
        let count = self.names.take_over(names, &self.signals);
        self.names_changed(By::User);
        match count {
            1 => "The names of 1 device are back.".to_owned(),
            _ => format!("The names of {count} devices are back."),
        }
    }

    /// Puts the database of a backup in the place of the one in use, and starts over with it. What there was is in
    /// a backup of its own by now.
    ///
    /// # Errors
    ///
    /// Why it was not done. The database from before is then in use again.
    fn everything_from_backup(
        &mut self,
        context: &egui::Context,
        ready: &ReadyDatabase,
    ) -> Result<String, String> {
        self.save_shown_and_names();
        // WHY: this closes the database, after everything is saved. One in use cannot be renamed on Windows.
        self.autosave = Err(DatabaseError::Failed("a backup is put back".to_owned()));
        let replaced = Database::replace(&self.database_path, &ready.path());
        self.start_over(context);
        let old = replaced.map_err(|error| format!("Nothing was put back: {error}."))?;
        if let Err(error) = &self.autosave {
            let why = format!("Nothing was put back: {error}.");
            if let Err(error) = Database::replace(&self.database_path, &old) {
                return Err(format!(
                    "{why} What you had is in {}: {error}.",
                    old.display()
                ));
            }
            self.start_over(context);
            return Err(why);
        }
        if let Err(error) = Database::remove(&old) {
            // WHY: it is in a backup too, and only takes up room.
            tracing::warn!("the database from before was kept: {error}");
        }
        Ok("Everything in the backup is back.".to_owned())
    }

    /// Opens the database as at the start of StarVizion, with nothing left of the one before. The tabs of Vizlets
    /// that are in this one too stay open.
    fn start_over(&mut self, context: &egui::Context) {
        let layout = self.graph_editor.layout().clone();
        let places = self.graph_editor.places().clone();
        let tabs: HashSet<VizletId> = layout
            .iter_all_tabs()
            .filter_map(|(_, tab)| tab.vizlet())
            .collect();
        self.saved_waiting.clear();
        self.asked.clear();
        self.to_open = None;
        self.to_rename.clear();
        self.to_duplicate.clear();
        self.to_save.clear();
        self.to_export.clear();
        self.to_gather.clear();
        self.to_delete.clear();
        self.on_when_deleted.clear();
        self.open_database(context, &tabs.into_iter().collect::<Vec<_>>());
        if self.autosave.is_err() {
            return;
        }
        let off_screen = self.off_screen.as_ref();
        let off_screen = off_screen.map(|(off_screen, _)| off_screen.clone());
        self.graph_editor = GraphEditor::restore(Some(layout), places, &self.library);
        self.graph_editor.off_screen.clone_from(&off_screen);
        self.library_view = LibraryView::default();
        self.card_pictures = CardPictures::start(context, Arc::clone(&self.fonts), off_screen);
        self.sounds_seen = (HashSet::new(), 0);
        self.pin_names_synced = None;
    }
}

/// `done`, and what of it could not be: `problems`.
pub(super) fn said_of(done: &str, problems: &[String]) -> String {
    for problem in problems {
        tracing::error!("{done}, but {problem}");
    }
    match problems {
        [] => format!("{done}."),
        [problem] => format!("{done}, but not all of it: {problem}."),
        more => format!(
            "{done}, but {} parts of it are missing: see the Output Log.",
            more.len()
        ),
    }
}
