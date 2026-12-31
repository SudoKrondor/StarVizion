//! Exporting to files and importing them (D78): what the user picks to export, where what is imported goes, and saying how
//! it went where it was asked for. What is imported is always something new, which Undo takes back.

use std::path::PathBuf;

use eframe::egui::{self, Align2, FontId, Id, LayerId, Order, StrokeKind};
use starvizion_model::{ImportedItem, Item, Part, Saved, SavedKind, VizletId, WholeVizlet};

use super::put_back::said_of;
use super::{By, StarVizionApp};
use crate::exchange::{Done, Place, What};
use crate::shell::{RightTab, View};
use crate::{example_picture, storage, theme};

impl StarVizionApp {
    /// Asks where to export a Vizlet to, now or as soon as it is loaded.
    pub(super) fn export_vizlet(&mut self, id: VizletId) {
        let problems = self.load_problems.get(&id);
        let problems: Vec<String> = problems.map_or_else(Vec::new, |problems| {
            let messages = problems.iter().map(|problem| problem.message.clone());
            messages.collect()
        });
        match self.library.whole_vizlet(id) {
            Some(whole) => {
                let saved = Saved::Vizlet(Box::new(whole));
                self.exchange.export(saved, problems, Place::Vizlets);
            }
            None if problems.is_empty() => {
                self.to_export.insert(id);
            }
            None => {
                let name = storage::name_of(&self.library, id);
                let why = problems.join("; ");
                self.library_view
                    .refuse(format!("\"{name}\" was not exported: {why}"));
            }
        }
    }

    /// Imports the files dropped on the main window, and shows that they can be while they are over it.
    pub(super) fn files_dropped(&mut self, context: &egui::Context) {
        let dropped = context.input_mut(|input| std::mem::take(&mut input.raw.dropped_files));
        let paths: Vec<PathBuf> = (dropped.iter())
            .map(|file| file.path().to_owned())
            .collect();
        if !paths.is_empty() {
            self.exchange.import(paths, Place::Window);
        }
        if context.input(|input| !input.raw.hovered_files.is_empty()) {
            paint_drop_here(context);
        }
    }

    /// Takes what was exported and imported since the last frame.
    pub(super) fn take_exchanged(&mut self) {
        while let Some(Done { place, what }) = self.exchange.done() {
            match what {
                What::Exported(Ok((file, problems))) => {
                    let said = said_of(&format!("{file} is exported"), &problems);
                    self.say_shared(place, Ok(said));
                }
                What::Exported(Err(why)) => self.say_shared(place, Err(why)),
                What::Imported(files) => self.take_imported(place, files),
            }
        }
    }

    fn take_imported(&mut self, place: Place, files: Vec<(String, Result<ImportedItem, String>)>) {
        if self.autosave.is_err() {
            let why = "Nothing can be imported while nothing is saved.".to_owned();
            return self.say_shared(place, Err(why));
        }
        let (mut done, mut refused) = (Vec::new(), Vec::new());
        let mut goes_to = None;
        for (file, item) in files {
            // WHY: asked for a while ago, so not part of what the user is doing now; and each is a step of its own.
            self.gestures.single();
            match item {
                Ok(item) => {
                    goes_to = match item.saved.kind() {
                        SavedKind::HoloFrame => Some(Place::HoloFrames),
                        SavedKind::Vizlet => goes_to.or(Some(Place::Vizlets)),
                        _ => goes_to,
                    };
                    done.push(self.imported(item));
                }
                Err(why) => refused.push(format!("{file} was not imported: {why}.")),
            }
        }
        let place = match (goes_to, self.shell.view, place) {
            (Some(goes_to), View::Editor, _) => {
                // WHY: so the user sees that it is there, and where.
                self.shell.view = View::Library;
                goes_to
            }
            (Some(goes_to), View::Library, Place::Window) => goes_to,
            _ => place,
        };
        let said = if refused.is_empty() {
            Ok(done.join(" "))
        } else {
            Err([refused, done].concat().join(" "))
        };
        self.say_shared(place, said);
    }

    /// Puts something out of a file where it goes. Returns what is said of it.
    fn imported(&mut self, item: ImportedItem) -> String {
        let ImportedItem {
            mut saved,
            problems,
        } = item;
        match &saved {
            Saved::Vizlet(whole) => return self.imported_vizlet(whole, &problems),
            Saved::HoloFrame(whole) => return self.imported_holoframe(whole, &problems),
            Saved::Cortex(_) | Saved::Part(_) => {}
        }
        let name = (self.user_library).free_name(saved.kind(), saved.name());
        saved.set_name(&name);
        let id = saved.id();
        if self.add_saved(saved.clone()) {
            self.shell.right_tab = RightTab::Library;
            match &saved {
                Saved::Cortex(cortex) => {
                    if let Some((picture, window)) = example_picture::of_cortex(&cortex.whole) {
                        self.card_pictures.take(id, &picture, window);
                    }
                }
                Saved::Part(part) => {
                    if let Part::Engram(engram) = &**part {
                        self.card_pictures.take_engram(id, engram);
                    }
                }
                Saved::Vizlet(_) | Saved::HoloFrame(_) => {}
            }
        }
        said_of(&format!("\"{name}\" is in the Library"), &problems)
    }

    /// Adds a Vizlet out of a file, switched off and selected. Its window opens where a new one does: where it was says
    /// nothing on another computer.
    fn imported_vizlet(&mut self, whole: &WholeVizlet, problems: &[String]) -> String {
        let mut vizlet = self.library.add_copy(whole);
        vizlet.window.position = self.place_of_new_window(&vizlet.window);
        self.library.insert_vizlet(vizlet.clone());
        let (id, name) = (vizlet.id(), vizlet.name.clone());
        self.library_changed(vec![Item::Vizlet(vizlet)], By::User);
        if let Some((picture, window)) = example_picture::of_vizlet(whole) {
            self.card_pictures.take(id, &picture, window);
        }
        self.library_view.select(id);
        said_of(
            &format!("\"{name}\" is with your Vizlets, switched off"),
            problems,
        )
    }

    /// Says how it went where it was asked for.
    fn say_shared(&mut self, place: Place, said: Result<String, String>) {
        match &said {
            Ok(done) => tracing::info!("{done}"),
            Err(why) => tracing::warn!("{why}"),
        }
        match (place, self.shell.view) {
            (Place::Library, _) => match said {
                Ok(done) => self.library_panel.say_done(done),
                Err(why) => self.library_panel.refuse(why),
            },
            (Place::HoloFrames, _) => match said {
                Ok(done) => self.library_view.holoframes.say_done(done),
                Err(why) => self.library_view.holoframes.refuse(why),
            },
            (Place::Vizlets, _) | (Place::Window, View::Library) => match said {
                Ok(done) => self.library_view.say_done(done),
                Err(why) => self.library_view.refuse(why),
            },
            (Place::Window, View::Editor) => match said {
                Ok(done) => self.graph_editor.say_done(done),
                Err(why) => self.graph_editor.refuse(why),
            },
        }
    }

    /// Something was undone or done again, so what was said of an import may no longer be so.
    pub(super) fn forget_shared(&mut self) {
        self.graph_editor.forget_done();
        self.library_view.forget_done();
        self.library_panel.forget_done();
    }
}

/// Over the whole main window while files are held over it.
fn paint_drop_here(context: &egui::Context) {
    let layer = LayerId::new(Order::Foreground, Id::unique("drop_files_here"));
    let (painter, rect) = (context.layer_painter(layer), context.content_rect());
    let visuals = context.global_style().visuals.clone();
    painter.rect_filled(rect, 0.0, visuals.extreme_bg_color.gamma_multiply(0.8));
    let hot = theme::palette(context).hot;
    painter.rect_stroke(rect, 0.0, (3.0, hot), StrokeKind::Inside);
    let font = FontId::proportional(24.0);
    let (at, colour) = (rect.center(), visuals.strong_text_color());
    painter.text(at, Align2::CENTER_CENTER, "Drop to import", font, colour);
}
