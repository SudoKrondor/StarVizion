//! Saving to the User Library, using what is in it or a template, and renaming and deleting there
//! (D60). Everything is a copy, so a Vizlet and what is in the Library never change each other.
//! What a saved thing holds is read by the autosave thread when it is needed, so what is asked for
//! is done a moment later.

use starvizion_model::{
    CortexId, GraphPosition, Item, ItemId, LoadedSaved, Part, ReadSaved, Saved, SavedCortex,
    SavedKind, SavedSummary, VizletId, WholeCortex, WholeVizlet, WindowSize,
};

use super::{By, StarVizionApp};
use crate::exchange;
use crate::graph_editor::{ToSave, left_behind};
use crate::library_panel::{self, PanelAction};
use crate::library_view::Column;
use crate::plugins::Plugins;
use crate::runtime::{Draws, Runtime};
use crate::shell::{RightTab, View};
use crate::synapse_rows;
use crate::synapse_step::Readings;
use crate::vizlet_picture::Picture;

const NOTHING_IS_SAVED: &str = "The Library cannot be used while nothing is saved.";

/// What is to be done with something in the User Library once it is read.
#[derive(Debug, Clone)]
pub(super) enum ForSaved {
    Use(Place),
    Rename(String),
    /// Read first, so Undo has all of it.
    Delete,
    Export,
}

/// Where a copy goes.
#[derive(Debug, Clone, Copy)]
pub(super) enum Place {
    /// Among the user's Vizlets or HoloFrames, switched off.
    Mine,
    /// A tab of its own, its window on.
    Tab,
    /// A graph.
    Graph(VizletId, GraphPosition),
}

impl StarVizionApp {
    /// Saves a copy of a Vizlet to the Library, now or as soon as it is loaded.
    pub(super) fn save_vizlet(&mut self, id: VizletId) {
        let Some(whole) = self.library.whole_vizlet(id) else {
            self.to_save.insert(id);
            return;
        };
        let taken = self
            .user_library
            .free_name(SavedKind::Vizlet, &whole.vizlet.name);
        let copy = whole.copy(&taken);
        let new = copy.vizlet.id();
        if self.add_saved(Saved::Vizlet(Box::new(copy))) {
            self.picture_for_copy(id, new);
        }
    }

    /// Saves a copy of what Save to Library was picked for on a graph.
    pub(super) fn save_from_graph(&mut self, asked: ToSave) {
        match asked {
            ToSave::Part(part) => self.save_part(&part),
            ToSave::Cortex(vizlet, cortex) => self.save_cortex(vizlet, cortex),
        }
    }

    /// Saves a copy of a Cortex to the Library, with only what is in it, and names what stays behind.
    fn save_cortex(&mut self, vizlet: VizletId, cortex: CortexId) {
        let Some(graph) = self.library.vizlet(vizlet).map(|vizlet| &vizlet.graph) else {
            return;
        };
        let Some(whole) = graph.whole_cortex(cortex, &self.library) else {
            return;
        };
        let left = left_behind(graph, cortex, &self.library);
        let name = (self.user_library).free_name(SavedKind::Cortex, &whole.cortex().name);
        let saved = SavedCortex::new(&name, &whole);
        let id = saved.id;
        if !self.add_from_graph(Saved::Cortex(Box::new(saved))) {
            return;
        }
        if let Some((picture, window)) = self.picture_of_cortex(vizlet, cortex) {
            self.card_pictures.take(id, &picture, window);
        }
        if !left.is_empty() {
            let left = left.join(", ");
            self.graph_editor.say_done(format!(
                "{name} is saved to the Library without what was plugged into it from outside: {left}"
            ));
        }
    }

    /// What goes out of a Cortex now, in a window of its Vizlet's size, as on its closed box; `None` if that is
    /// nothing to draw.
    fn picture_of_cortex(
        &self,
        vizlet: VizletId,
        cortex: CortexId,
    ) -> Option<(Picture, WindowSize)> {
        let mut vizlet = self.library.vizlet(vizlet)?.clone();
        // WHY: a capture window's solid colour is for OBS to take out.
        vizlet.window.capture_window = false;
        let streams = self.streams.now();
        let list = streams.plugins();
        let readings = Readings {
            signals: &self.signals,
            plugins: Plugins::new(&list),
            tried: None,
        };
        let mut runtime = Runtime::default();
        let draws = (&vizlet, Draws::Cortex(cortex));
        runtime.preview_of(draws, &self.library, readings, 0.0, true);
        let picture = runtime.picture(vizlet.id())?.clone();
        (!picture.layers.is_empty()).then_some((picture, vizlet.window.size))
    }

    /// Saves a copy of a node to the Library. A Synapse is saved without what is plugged into it.
    pub(super) fn save_part(&mut self, part: &Part) {
        let name = self.user_library.free_name(part.kind(), part.name());
        let copy = match part {
            Part::Synapse(synapse) => {
                Part::Synapse(synapse_rows::without_what_is_plugged_in(synapse)).copy(&name)
            }
            _ => part.copy(&name),
        };
        if self.add_from_graph(Saved::Part(Box::new(copy.clone())))
            && let Part::Engram(engram) = &copy
        {
            self.card_pictures.take_engram(copy.id(), engram);
        }
    }

    /// Adds something from a graph to the Library, and shows or says that it is there. Returns whether it could.
    fn add_from_graph(&mut self, saved: Saved) -> bool {
        let message = format!("{} is saved to the Library", saved.name());
        if !self.add_saved(saved) {
            // WHY: the Library, which says so too, may be folded away or behind another tab.
            self.graph_editor.refuse(NOTHING_IS_SAVED.to_owned());
            return false;
        }
        // WHY: so the user sees that it is there, and where.
        self.shell.right_tab = RightTab::Library;
        if self.shell.right_folded {
            self.graph_editor.say_done(message);
        }
        true
    }

    /// Adds something new to the Library and shows it there. Returns whether it could.
    pub(super) fn add_saved(&mut self, saved: Saved) -> bool {
        let Ok(autosave) = &self.autosave else {
            self.library_panel.refuse(NOTHING_IS_SAVED.to_owned());
            return false;
        };
        tracing::info!(name = saved.name(), "saved to the Library");
        autosave.saved_changed(saved.clone());
        self.user_library.insert(saved.summary());
        self.library_panel.show_saved(saved.kind());
        self.history
            .saved_changed(None, Some(saved), self.gestures.now());
        true
    }

    /// What was asked for in the Library, in the LIBRARY or the EDITOR.
    pub(super) fn panel_action(&mut self, action: PanelAction) {
        match action {
            PanelAction::Use(card) if self.shell.view == View::Library => {
                let column = match card.kind {
                    SavedKind::HoloFrame => Column::HoloFrames,
                    _ => Column::Vizlets,
                };
                self.dropped_on(&card, column);
            }
            PanelAction::Use(card) => {
                let middle = self.graph_editor.place_for_new();
                self.use_in_editor(&card, middle);
            }
            PanelAction::Rename(id, name) => self.ask_for_saved(id, ForSaved::Rename(name)),
            PanelAction::Delete(id) => self.ask_for_saved(id, ForSaved::Delete),
            PanelAction::Export(id) => self.ask_for_saved(id, ForSaved::Export),
            PanelAction::Import => self.exchange.choose_files(exchange::Place::Library),
        }
    }

    /// A card was dropped on a column of the LIBRARY, or its + clicked there, which is the same as
    /// dropping it on Vizlets, or a HoloFrame on HoloFrames.
    pub(super) fn dropped_on(&mut self, card: &SavedSummary, column: Column) {
        if column.takes(card.kind) {
            self.use_card(card.id, Place::Mine);
            return;
        }
        let goes = match card.kind {
            SavedKind::Vizlet => "Drop it on Vizlets. From there it can go into a HoloFrame.",
            SavedKind::HoloFrame => "Drop it on HoloFrames.",
            _ => "It goes inside a Vizlet, in the EDITOR.",
        };
        let what = library_panel::what_it_is(card);
        self.library_panel.refuse(format!("{what} {goes}"));
    }

    /// Uses a card in the EDITOR: a Vizlet or a HoloFrame opens in a tab, and a node goes to `at` on a graph,
    /// `None` with no Vizlet open.
    pub(super) fn use_in_editor(
        &mut self,
        card: &SavedSummary,
        at: Option<(VizletId, GraphPosition)>,
    ) {
        match (card.kind, at) {
            (SavedKind::Vizlet | SavedKind::HoloFrame, _) => self.use_card(card.id, Place::Tab),
            (_, Some((vizlet, at))) => self.use_card(card.id, Place::Graph(vizlet, at)),
            (_, None) => {
                let what = library_panel::what_it_is(card);
                let message = format!("{what} Open a Vizlet first.");
                self.library_panel.refuse(message);
            }
        }
    }

    /// Makes the user's own Vizlet from a template, open in the EDITOR as a new one.
    pub(super) fn use_template(&mut self, id: ItemId) {
        self.use_card(id, Place::Tab);
    }

    fn use_card(&mut self, id: ItemId, place: Place) {
        self.library_panel.accepted();
        match self.library_panel.template(id).cloned() {
            Some(part) => self.use_part(&part, place),
            None => self.ask_for_saved(id, ForSaved::Use(place)),
        }
    }

    /// Has something in the User Library read, for `what`.
    fn ask_for_saved(&mut self, id: ItemId, what: ForSaved) {
        let Ok(autosave) = &self.autosave else {
            return;
        };
        // WHY: one at a time. What is asked for next is read after this is done, so it has the
        // change this makes.
        if self.saved_waiting.iter().all(|&(other, _)| other != id) {
            autosave.load_saved(id);
        }
        self.saved_waiting.push((id, what));
    }

    /// Takes what was read of the User Library since the last frame, and does what waited for it.
    pub(super) fn take_saved(&mut self) {
        let Ok(autosave) = &self.autosave else {
            return;
        };
        let arrived: Vec<LoadedSaved> = autosave.loaded_saved().collect();
        for LoadedSaved { id, saved } in arrived {
            let mut waiting = self.saved_waiting.iter();
            let Some(first) = waiting.position(|&(other, _)| other == id) else {
                continue;
            };
            let (_, what) = self.saved_waiting.remove(first);
            // WHY: Undo may have taken it away meanwhile.
            let Some(name) = self.name_in_library(id) else {
                self.saved_waiting.retain(|&(other, _)| other != id);
                continue;
            };
            let in_editor = matches!(what, ForSaved::Use(Place::Tab));
            // WHY: asked for a while ago, so not part of what the user is doing now.
            self.gestures.single();
            match saved {
                Ok(read) => {
                    for problem in &read.problems {
                        tracing::error!("{name}, in the Library: {problem}");
                    }
                    let all_read = read.problems.is_empty();
                    self.do_with_saved(read, what);
                    if !all_read {
                        let message = format!("Part of \"{name}\" could not be read.");
                        self.could_not_read(message, in_editor);
                    }
                }
                Err(error) => {
                    if matches!(what, ForSaved::Delete) {
                        self.remove_saved(id);
                    }
                    let message = format!("\"{name}\" could not be read: {error}");
                    self.could_not_read(message, in_editor);
                }
            }
            if self.saved_waiting.iter().any(|&(other, _)| other == id)
                && let Ok(autosave) = &self.autosave
            {
                autosave.load_saved(id);
            }
        }
    }

    /// Says so in the Library, and for a Vizlet that was to open `in_editor` above the graph too.
    fn could_not_read(&mut self, message: String, in_editor: bool) {
        if in_editor {
            // WHY: the Library, which says so too, may be folded away or behind another tab.
            self.graph_editor.refuse(message.clone());
        }
        self.library_panel.refuse(message);
    }

    /// What something the database has for the Library is called: a thing of the user's, or a template.
    fn name_in_library(&self, id: ItemId) -> Option<String> {
        let saved = self.user_library.get(id).map(|saved| &saved.name);
        let template = || Some(&self.library_panel.whole_template(id)?.saved.name);
        saved.or_else(template).cloned()
    }

    fn do_with_saved(&mut self, ReadSaved { saved, problems }: ReadSaved, what: ForSaved) {
        match what {
            ForSaved::Export => {
                let place = exchange::Place::Library;
                self.exchange.export(saved, problems, place);
            }
            ForSaved::Use(place) => match &saved {
                Saved::Vizlet(whole) => self.use_vizlet(whole, place),
                Saved::HoloFrame(whole) => self.use_holoframe(whole, place),
                Saved::Cortex(cortex) => self.use_cortex(&cortex.whole, place),
                Saved::Part(part) => self.use_part(part, place),
            },
            ForSaved::Rename(name) => self.rename_saved(saved, &name),
            ForSaved::Delete => {
                self.remove_saved(saved.id());
                tracing::info!(name = saved.name(), "deleted from the Library");
                self.history
                    .saved_changed(Some(saved), None, self.gestures.now());
            }
        }
    }

    /// Makes a Vizlet like one in the Library. One like a template opens where a new Vizlet does (D90).
    fn use_vizlet(&mut self, whole: &WholeVizlet, place: Place) {
        let mut vizlet = self.library.add_copy(whole);
        let from = whole.vizlet.id().into();
        if self.library_panel.whole_template(from).is_some() {
            vizlet.window.position = self.place_of_new_window(&vizlet.window);
            self.library.insert_vizlet(vizlet.clone());
        }
        tracing::info!(name = %vizlet.name, "Vizlet made from the Library");
        let new = vizlet.id();
        self.library_changed(vec![Item::Vizlet(vizlet)], By::User);
        if let Ok(autosave) = &self.autosave {
            self.card_pictures.copy(whole.vizlet.id(), new, autosave);
        }
        self.library_view.select(new);
        if matches!(place, Place::Tab) {
            self.open_in_editor(new);
            self.windows.set_shown(new, true);
        }
    }

    /// Puts a node like `part` on a graph.
    fn use_part(&mut self, part: &Part, place: Place) {
        let Place::Graph(vizlet, at) = place else {
            return;
        };
        let library = &mut self.library;
        let changed = self.graph_editor.add_part((vizlet, at), part, library);
        self.library_changed(changed, By::User);
    }

    /// Puts a Cortex like `whole` on a graph.
    fn use_cortex(&mut self, whole: &WholeCortex, place: Place) {
        let Place::Graph(vizlet, at) = place else {
            return;
        };
        let library = &mut self.library;
        let changed = (self.graph_editor).add_cortex((vizlet, at), whole, library);
        self.library_changed(changed, By::User);
    }

    fn rename_saved(&mut self, before: Saved, name: &str) {
        // WHY: checked again, as another one may have taken the name since.
        let name = match self.user_library.new_name(before.id(), name) {
            Ok(Some(name)) => name,
            Ok(None) => return,
            Err(error) => {
                self.library_panel.refuse(error.to_string());
                return;
            }
        };
        tracing::info!(from = before.name(), to = %name, "renamed in the Library");
        let mut after = before.clone();
        after.set_name(&name);
        self.user_library.insert(after.summary());
        if let Ok(autosave) = &self.autosave {
            autosave.saved_changed(after.clone());
        }
        self.history
            .saved_changed(Some(before), Some(after), self.gestures.now());
    }

    /// Takes something out of the Library. No Vizlet is touched.
    fn remove_saved(&mut self, id: ItemId) {
        let pictured = self.user_library.get(id).map(SavedSummary::pictured);
        self.user_library.remove(id);
        let autosave = self.autosave.as_ref().ok();
        for id in pictured.into_iter().flatten() {
            self.card_pictures.deleted(id, autosave);
        }
        if let Some(autosave) = autosave {
            autosave.delete(id);
        }
    }

    /// Undo or Redo: something in the Library is to be `saved`, or gone.
    pub(super) fn put_back_saved(&mut self, id: ItemId, saved: Option<Saved>) {
        let Some(saved) = saved else {
            self.remove_saved(id);
            return;
        };
        let was_deleted = self.user_library.get(id).is_none();
        let summary = saved.summary();
        let pictured = summary.pictured();
        self.user_library.insert(summary);
        let autosave = self.autosave.as_ref().ok();
        if let Some(autosave) = autosave {
            autosave.saved_changed(saved);
        }
        if was_deleted {
            for id in pictured {
                self.card_pictures.restored(id, autosave);
            }
        }
    }
}
