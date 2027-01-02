//! A HoloFrame with all its Vizlets as one (D113): saved to the Library and used from there, exported and imported,
//! and put back from a backup. What is used or imported is always a new HoloFrame with new Vizlets, and one step of
//! Undo.

use eframe::egui::Rect;
use starvizion_model::{
    HoloFrame, HoloFrameId, Item, Saved, SavedKind, TakenHoloFrame, WholeHoloFrame,
};

use super::put_back::said_of;
use super::user_library::Place;
use super::{By, StarVizionApp};
use crate::shell::View;
use crate::{example_picture, exchange, new_vizlet_place, storage};

/// What is to be done with a HoloFrame once all its Vizlets are loaded.
#[derive(Debug, Clone, Copy)]
pub(super) enum ForWhole {
    Save,
    Export,
}

impl StarVizionApp {
    /// Does `what` with a HoloFrame and all its Vizlets, now or as soon as they are loaded.
    pub(super) fn with_whole_holoframe(&mut self, id: HoloFrameId, what: ForWhole) {
        self.to_gather.push((id, what));
        self.take_gathered();
    }

    /// Does what waited for all Vizlets of a HoloFrame to be loaded, if they are. One that cannot be read is named,
    /// and nothing is done.
    pub(super) fn take_gathered(&mut self) {
        for (id, what) in std::mem::take(&mut self.to_gather) {
            // WHY: it may have been deleted meanwhile.
            let Some(holoframe) = self.library.holoframe(id) else {
                continue;
            };
            if let Some(why) = self.unreadable_in(holoframe) {
                let done = match what {
                    ForWhole::Save => "saved to the Library",
                    ForWhole::Export => "exported",
                };
                let message = format!("\"{}\" was not {done}: {why}", holoframe.name);
                self.library_view.holoframes.refuse(message);
                continue;
            }
            let Some(whole) = self.library.whole_holoframe(id) else {
                self.to_gather.push((id, what));
                continue;
            };
            // WHY: it may have been asked for a while ago, and is then no part of what the user is doing now.
            self.gestures.single();
            match what {
                ForWhole::Save => self.save_holoframe(&whole),
                ForWhole::Export => {
                    let problems = self.problems_in(&whole.holoframe);
                    let saved = Saved::HoloFrame(Box::new(whole));
                    let place = exchange::Place::HoloFrames;
                    self.exchange.export(saved, problems, place);
                }
            }
        }
    }

    /// The first Vizlet in `holoframe` that could not be read at all, and why; `None` if there is none so far.
    fn unreadable_in(&self, holoframe: &HoloFrame) -> Option<String> {
        holoframe.vizlets().find_map(|id| {
            let problems = self.load_problems.get(&id)?;
            if self.library.vizlet(id).is_some() {
                return None;
            }
            let messages = problems.iter().map(|problem| problem.message.as_str());
            let messages: Vec<&str> = messages.collect();
            let name = storage::name_of(&self.library, id);
            Some(format!("its Vizlet \"{name}\" {}", messages.join("; ")))
        })
    }

    /// A line for each part of its Vizlets that could not be read.
    fn problems_in(&self, holoframe: &HoloFrame) -> Vec<String> {
        let with_problems = holoframe
            .vizlets()
            .filter_map(|id| Some((id, self.load_problems.get(&id)?)));
        with_problems
            .flat_map(|(id, problems)| {
                let name = storage::name_of(&self.library, id);
                let lines = problems.iter();
                lines.map(move |problem| format!("in \"{name}\", {}", problem.message))
            })
            .collect()
    }

    /// Saves a copy of a HoloFrame to the Library, with copies of its Vizlets that are only its own.
    fn save_holoframe(&mut self, whole: &WholeHoloFrame) {
        let name = &whole.holoframe.name;
        let name = self.user_library.free_name(SavedKind::HoloFrame, name);
        let copy = whole.copy(&name);
        let copies: Vec<_> = copy.holoframe.vizlets().collect();
        if self.add_saved(Saved::HoloFrame(Box::new(copy))) {
            for (from, to) in whole.holoframe.vizlets().zip(copies) {
                self.picture_for_copy(from, to);
            }
        }
    }

    /// Makes a HoloFrame like one in the Library, with Vizlets of its own. The windows of one like a template open
    /// where new Vizlets do, and those of one the user saved where they were.
    pub(super) fn use_holoframe(&mut self, whole: &WholeHoloFrame, place: Place) {
        let from = whole.holoframe.id().into();
        let is_template = self.library_panel.whole_template(from).is_some();
        let new = self.add_copy_of_holoframe(whole, is_template);
        if let Ok(autosave) = &self.autosave {
            for (from, to) in whole.holoframe.vizlets().zip(new.vizlets()) {
                self.card_pictures.copy(from, to, autosave);
            }
        }
        if matches!(place, Place::Tab) {
            self.shell.view = View::Editor;
            self.graph_editor.open_holoframe(new.id(), &self.library);
            self.switch_holoframe(new.id(), true);
        }
    }

    /// Adds a HoloFrame out of a file, off, with its Vizlets. Their windows open where new ones do: where they were
    /// says nothing on another computer. Returns what is said of it.
    pub(super) fn imported_holoframe(
        &mut self,
        whole: &WholeHoloFrame,
        problems: &[String],
    ) -> String {
        let new = self.add_copy_of_holoframe(whole, true);
        for (from, to) in whole.vizlets.iter().zip(new.vizlets()) {
            if let Some((picture, window)) = example_picture::of_vizlet(from) {
                self.card_pictures.take(to, &picture, window);
            }
        }
        let its_vizlets = match new.vizlets().len() {
            0 => String::new(),
            1 => ", and its Vizlet is with your Vizlets".to_owned(),
            count => format!(", and its {count} Vizlets are with your Vizlets"),
        };
        let name = &new.name;
        let done = format!("\"{name}\" is with your HoloFrames, switched off{its_vizlets}");
        said_of(&done, problems)
    }

    /// Adds a copy of `whole`, off, and returns it. With `as_new` its windows open where new Vizlets do.
    fn add_copy_of_holoframe(&mut self, whole: &WholeHoloFrame, as_new: bool) -> HoloFrame {
        let (holoframe, mut vizlets) = self.library.add_vizlets_of(whole);
        if as_new {
            let windows = vizlets.iter();
            let windows = windows.map(|vizlet| new_vizlet_place::area(&vizlet.window));
            let places = self.places_of_new_windows(&windows.collect::<Vec<Rect>>());
            for (vizlet, at) in vizlets.iter_mut().zip(places) {
                vizlet.window.position = at;
                self.library.insert_vizlet(vizlet.clone());
            }
        }
        let vizlets = vizlets.into_iter().map(Item::Vizlet).collect();
        self.library_changed(vizlets, By::User);
        self.add_holoframe(holoframe.clone());
        holoframe
    }

    /// Adds one of the user's HoloFrames out of a backup, off. The Vizlets the user still has go into it as when they
    /// are put in by hand, so they follow it, and only the others come back. Returns what is said of it.
    pub(super) fn holoframe_from_backup(&mut self, taken: TakenHoloFrame) -> String {
        let mut holoframe = self.library.holoframe_as_new(taken.holoframe);
        let vizlets: Vec<_> = holoframe.vizlets().collect();
        for vizlet in vizlets {
            if self.library.has_vizlet(vizlet) {
                holoframe.set_follows(vizlet, true);
            }
        }
        let (mut back, mut problems) = (0, Vec::new());
        for item in taken.vizlets {
            // WHY: Undo may have brought it back since it was asked for.
            let is_there = matches!(&item.saved, Saved::Vizlet(whole)
                if self.library.has_vizlet(whole.vizlet.id()));
            if !is_there {
                let (name, lines) = self.add_vizlet_from_backup(item);
                problems.extend(lines.iter().map(|line| format!("in \"{name}\", {line}")));
                back += 1;
            }
        }
        // WHY: one that was there when it was asked for may be deleted by now.
        holoframe.keep_only(|vizlet| self.library.has_vizlet(vizlet));
        let name = holoframe.name.clone();
        self.add_holoframe(holoframe);
        let with = match back {
            0 => String::new(),
            1 => ", with 1 Vizlet that was gone".to_owned(),
            _ => format!(", with {back} Vizlets that were gone"),
        };
        said_of(
            &format!("\"{name}\" is back, switched off{with}"),
            &problems,
        )
    }
}
