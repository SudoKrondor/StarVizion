//! The user's HoloFrames: making, changing and deleting them, and turning them on and off (D113). What is on
//! because of one is worked out by [`starvizion_model::SwitchedOn`].

use std::collections::HashSet;

use starvizion_model::{HoloFrame, HoloFrameId, Library, SwitchedOn, TurnedOnBy, VizletId};

use super::StarVizionApp;
use crate::holoframe_cards::HoloFrameAction;

impl StarVizionApp {
    pub(super) fn holoframe_action(&mut self, action: HoloFrameAction) {
        match action {
            HoloFrameAction::New(vizlet) => self.create_holoframe(vizlet),
            HoloFrameAction::Switch(id, on) => self.switch_holoframe(id, on),
            HoloFrameAction::Rename(id, name) => self.edit_holoframe(id, |it| it.name = name),
            HoloFrameAction::Delete(id) => {
                let before = self.library.holoframe(id).cloned();
                self.set_holoframe(id, None, &HashSet::new());
                let gesture = self.gestures.now();
                self.history.holoframe_changed(before, None, gesture);
            }
            HoloFrameAction::PutIn(id, vizlet) => {
                self.edit_holoframe(id, |holoframe| holoframe.put_in(vizlet));
            }
            HoloFrameAction::TakeOut(id, vizlet) => {
                self.edit_holoframe(id, |holoframe| holoframe.take_out(vizlet));
            }
        }
    }

    /// Makes a new HoloFrame, off, with `vizlet` in it if there is one.
    fn create_holoframe(&mut self, vizlet: Option<VizletId>) {
        let mut holoframe = self.library.new_holoframe("New HoloFrame");
        if let Some(vizlet) = vizlet {
            holoframe.put_in(vizlet);
        }
        let id = holoframe.id();
        tracing::info!(name = %holoframe.name, "HoloFrame made");
        self.library_view.holoframes.made(id);
        self.set_holoframe(id, Some(holoframe.clone()), &HashSet::new());
        let gesture = self.gestures.now();
        self.history
            .holoframe_changed(None, Some(holoframe), gesture);
    }

    /// Changes a HoloFrame for the user.
    fn edit_holoframe(&mut self, id: HoloFrameId, edit: impl FnOnce(&mut HoloFrame)) {
        let Some(before) = self.library.holoframe(id).cloned() else {
            return;
        };
        let mut after = before.clone();
        edit(&mut after);
        if after == before {
            return;
        }
        self.set_holoframe(id, Some(after.clone()), &HashSet::new());
        let gesture = self.gestures.now();
        self.history
            .holoframe_changed(Some(before), Some(after), gesture);
    }

    /// Takes a Vizlet that is being deleted out of every HoloFrame. `can_undo` is false for one that Undo cannot
    /// bring back.
    pub(super) fn leave_holoframes(&mut self, vizlet: VizletId, can_undo: bool) {
        let with_it = self.library.holoframes().filter(|it| it.has(vizlet));
        for before in with_it.cloned().collect::<Vec<_>>() {
            let mut after = before.clone();
            after.take_out(vizlet);
            self.set_holoframe(before.id(), Some(after.clone()), &HashSet::new());
            if can_undo {
                let gesture = self.gestures.now();
                self.history
                    .holoframe_changed(Some(before), Some(after), gesture);
            }
        }
    }

    /// Puts a HoloFrame as Undo or Redo makes it, `None` for one that is to go. One that was deleted comes back
    /// off. `brought_back` are the Vizlets that just came back, on or off as they were.
    pub(super) fn put_back_holoframe(
        &mut self,
        id: HoloFrameId,
        holoframe: Option<HoloFrame>,
        brought_back: &HashSet<VizletId>,
    ) {
        let holoframe = holoframe.map(|mut holoframe| {
            // WHY: a Vizlet that could not be read is deleted for good, and is still in the older steps.
            holoframe.keep_only(|vizlet| self.library.has_vizlet(vizlet));
            holoframe
        });
        self.set_holoframe(id, holoframe, brought_back);
    }

    /// Puts `now` in place of the HoloFrame as it was, and saves it. While it is on, a Vizlet new in it goes on,
    /// but for those in `as_they_are`, and one no longer in it goes off if nothing else keeps it on.
    fn set_holoframe(
        &mut self,
        id: HoloFrameId,
        now: Option<HoloFrame>,
        as_they_are: &HashSet<VizletId>,
    ) {
        let before = self.library.holoframe(id).cloned();
        let was_in = |vizlet| before.as_ref().is_some_and(|before| before.has(vizlet));
        let Some(now) = now else {
            self.library.remove_holoframe(id);
            self.switch_holoframe(id, false);
            if let Ok(autosave) = &self.autosave {
                autosave.delete(id);
            }
            return;
        };
        self.library.insert_holoframe(now.clone());
        if self.windows.on().has_holoframe(id) {
            let new = now.vizlets().iter().copied();
            let new = new.filter(|&vizlet| !was_in(vizlet) && !as_they_are.contains(&vizlet));
            self.windows.change_on(|on| {
                new.for_each(|vizlet| on.turn_on(vizlet, TurnedOnBy::HoloFrame));
            });
            self.turn_off_what_nothing_keeps_on();
        }
        if let Ok(autosave) = &self.autosave {
            autosave.holoframe_changed(now);
        }
    }

    /// Turns a HoloFrame on with all its Vizlets, or off with those that nothing else keeps on.
    fn switch_holoframe(&mut self, id: HoloFrameId, on: bool) {
        match self.library.holoframe(id) {
            Some(holoframe) if on => self
                .windows
                .change_on(|now_on| now_on.turn_holoframe_on(holoframe)),
            _ => {
                self.turn_off(|now_on, library| now_on.turn_holoframe_off(id, library));
            }
        }
    }

    pub(super) fn turn_off_what_nothing_keeps_on(&mut self) {
        self.turn_off(SwitchedOn::turn_off_what_nothing_keeps_on);
    }

    /// Lets `change` turn Vizlets off. What they drew last stays on their cards, as when the user turns one off.
    fn turn_off(&mut self, change: impl FnOnce(&mut SwitchedOn, &Library)) {
        let before = self.windows.shown().to_vec();
        let library = &self.library;
        self.windows.change_on(|on| change(on, library));
        for id in before {
            if !self.windows.is_shown(id) {
                // WHY: the runtime still has it until it is run again.
                self.take_picture(id);
            }
        }
    }
}
