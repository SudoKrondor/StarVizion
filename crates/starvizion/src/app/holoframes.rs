//! The user's HoloFrames: making, changing and deleting them, and turning them on and off (D113). What is on
//! because of one is worked out by [`starvizion_model::SwitchedOn`].

use std::collections::HashSet;

use starvizion_model::{
    GraphPosition, HoloFrame, HoloFrameId, Library, PluginState, SwitchedOn, VizletId,
};

use super::StarVizionApp;
use super::whole_holoframes::ForWhole;
use crate::exchange;
use crate::holoframe_cards::HoloFrameAction;
use crate::shell::View;

impl StarVizionApp {
    pub(super) fn holoframe_action(&mut self, action: HoloFrameAction) {
        match action {
            HoloFrameAction::New(vizlet) => self.create_holoframe(vizlet),
            HoloFrameAction::Switch(id, on) => self.switch_holoframe(id, on),
            HoloFrameAction::SetOpenAtStart(id, opens) => {
                self.edit_holoframe(id, |it| it.open_at_start = opens);
            }
            HoloFrameAction::Hide(id, hide) => self.windows.hide_holoframe(id, hide),
            HoloFrameAction::Rename(id, name) => self.edit_holoframe(id, |it| it.name = name),
            HoloFrameAction::Delete(id) => {
                let before = self.library.holoframe(id).cloned();
                self.set_holoframe(id, None, &HashSet::new());
                let gesture = self.gestures.now();
                self.history.holoframe_changed(before, None, gesture);
            }
            HoloFrameAction::PutIn(id, vizlet, None) => {
                self.edit_holoframe(id, |holoframe| holoframe.put_in(vizlet));
            }
            HoloFrameAction::PutIn(id, vizlet, Some(at)) => {
                self.edit_holoframe(id, |holoframe| holoframe.put_in_at(vizlet, at));
            }
            HoloFrameAction::TakeOut(id, vizlet) => {
                self.edit_holoframe(id, |holoframe| holoframe.take_out(vizlet));
            }
            HoloFrameAction::PutPluginIn(id, plugin, state, at) => {
                self.put_plugin_in(id, &plugin, state.as_ref(), at);
            }
            HoloFrameAction::TakePluginOut(id, plugin) => {
                self.edit_holoframe(id, |holoframe| holoframe.take_plugin_out(&plugin));
            }
            HoloFrameAction::SetShowWhen(id, when) => {
                self.edit_holoframe(id, |holoframe| holoframe.show_when = when);
            }
            HoloFrameAction::Move(id, node, to) => {
                self.edit_holoframe(id, |holoframe| holoframe.move_node(&node, to));
            }
            HoloFrameAction::Open(id) => {
                self.shell.view = View::Editor;
                self.graph_editor.open_holoframe(id, &self.library);
            }
            HoloFrameAction::OpenVizlet(vizlet) => self.open_in_editor(vizlet),
            HoloFrameAction::Save(id) => self.with_whole_holoframe(id, ForWhole::Save),
            HoloFrameAction::Export(id) => self.with_whole_holoframe(id, ForWhole::Export),
            HoloFrameAction::Import => self.exchange.choose_files(exchange::Place::HoloFrames),
        }
    }

    /// Puts a plugin into the HoloFrame `id` and ticks its `state`, as one Undo.
    fn put_plugin_in(
        &mut self,
        id: HoloFrameId,
        plugin: &str,
        state: Option<&PluginState>,
        at: Option<GraphPosition>,
    ) {
        self.edit_holoframe(id, |holoframe| {
            holoframe.put_plugin_in(plugin, at);
            if let Some(state) = state {
                holoframe.show_when.set(state, true);
            }
        });
    }

    /// Makes a new HoloFrame, off, with `vizlet` in it if there is one.
    fn create_holoframe(&mut self, vizlet: Option<VizletId>) {
        let mut holoframe = self.library.new_holoframe("New HoloFrame");
        if let Some(vizlet) = vizlet {
            holoframe.put_in(vizlet);
        }
        self.add_holoframe(holoframe);
    }

    /// Adds a new HoloFrame, off, for the user, and brings its card into view.
    pub(super) fn add_holoframe(&mut self, holoframe: HoloFrame) {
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
    /// but for those in `as_they_are`, and one no longer in it stays on.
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
            self.graph_editor.close_holoframe(id);
            self.switch_holoframe(id, false);
            if let Ok(autosave) = &self.autosave {
                autosave.delete(id);
            }
            return;
        };
        self.library.insert_holoframe(now.clone());
        if self.windows.on().has_holoframe(id) {
            let is_new = |vizlet: &VizletId| !was_in(*vizlet) && !as_they_are.contains(vizlet);
            let gone = before.iter().flat_map(HoloFrame::vizlets);
            let gone = gone.filter(|&vizlet| !now.has(vizlet));
            let library = &self.library;
            self.windows.change_on(|on| {
                now.vizlets()
                    .filter(is_new)
                    .for_each(|vizlet| on.put_into(vizlet, id));
                gone.for_each(|vizlet| on.taken_out_of(vizlet, id, library));
            });
        }
        if let Ok(autosave) = &self.autosave {
            autosave.holoframe_changed(now);
        }
    }

    /// Turns a HoloFrame on with all its Vizlets, or off with those that nothing else keeps on.
    pub(super) fn switch_holoframe(&mut self, id: HoloFrameId, on: bool) {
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
        let before = self.windows.switched_on().to_vec();
        let library = &self.library;
        self.windows.change_on(|on| change(on, library));
        for id in before {
            if !self.windows.is_on(id) {
                // WHY: the runtime still has it until it is run again.
                self.take_picture(id);
            }
        }
    }
}
