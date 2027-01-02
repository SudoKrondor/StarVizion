//! The user's HoloFrames: making, changing and deleting them, and turning them on and off (D113). What is on
//! because of one is worked out by [`starvizion_model::SwitchedOn`].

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
                self.remove_holoframe(id);
                let gesture = self.gestures.now();
                self.history.holoframe_changed(before, None, gesture);
            }
            HoloFrameAction::PutIn(id, vizlet, None) => {
                self.put_in_holoframe(id, vizlet, |holoframe| holoframe.put_in(vizlet));
            }
            HoloFrameAction::PutIn(id, vizlet, Some(at)) => {
                self.put_in_holoframe(id, vizlet, |it| it.put_in_at(vizlet, at));
            }
            HoloFrameAction::TakeOut(id, vizlet) => {
                self.edit_holoframe(id, |holoframe| holoframe.take_out(vizlet));
            }
            HoloFrameAction::Follow(vizlet, follows) => {
                self.let_follow(vizlet, follows);
                self.follow_holoframes();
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

    /// Adds a new HoloFrame, off, for the user, and brings its card into view. The Vizlets in it that follow it
    /// follow every other they are in too.
    pub(super) fn add_holoframe(&mut self, holoframe: HoloFrame) {
        let id = holoframe.id();
        tracing::info!(name = %holoframe.name, "HoloFrame made");
        self.library_view.holoframes.made(id);
        for vizlet in holoframe.followers() {
            self.let_follow(vizlet, true);
        }
        self.set_holoframe(holoframe.clone());
        let gesture = self.gestures.now();
        self.history
            .holoframe_changed(None, Some(holoframe), gesture);
        self.follow_holoframes();
    }

    /// Puts a Vizlet into a HoloFrame with `put`. It follows every HoloFrame it is in from then on. One that is in it
    /// already stays as it is.
    fn put_in_holoframe(
        &mut self,
        id: HoloFrameId,
        vizlet: VizletId,
        put: impl FnOnce(&mut HoloFrame),
    ) {
        if self.library.holoframe(id).is_some_and(|it| !it.has(vizlet)) {
            self.change_holoframe(id, put);
            self.let_follow(vizlet, true);
            self.follow_holoframes();
        }
    }

    /// Lets a Vizlet follow every HoloFrame it is in, or none of them (D125).
    fn let_follow(&mut self, vizlet: VizletId, follows: bool) {
        let with_it = self.library.holoframes_with(vizlet);
        for id in with_it.iter().map(|it| it.id()).collect::<Vec<_>>() {
            self.change_holoframe(id, |holoframe| holoframe.set_follows(vizlet, follows));
        }
    }

    /// Changes a HoloFrame for the user, and has the Vizlets that follow it be as it is.
    fn edit_holoframe(&mut self, id: HoloFrameId, edit: impl FnOnce(&mut HoloFrame)) {
        self.change_holoframe(id, edit);
        self.follow_holoframes();
    }

    /// Changes a HoloFrame for the user. [`Self::follow_holoframes`] is to come after it.
    fn change_holoframe(&mut self, id: HoloFrameId, edit: impl FnOnce(&mut HoloFrame)) {
        let Some(before) = self.library.holoframe(id).cloned() else {
            return;
        };
        let mut after = before.clone();
        edit(&mut after);
        if after == before {
            return;
        }
        self.set_holoframe(after.clone());
        let gesture = self.gestures.now();
        self.history
            .holoframe_changed(Some(before), Some(after), gesture);
    }

    /// Takes a Vizlet that is being deleted out of every HoloFrame. `can_undo` is false for one that Undo cannot
    /// bring back.
    pub(super) fn leave_holoframes(&mut self, vizlet: VizletId, can_undo: bool) {
        let with_it = self.library.holoframes_with(vizlet);
        for before in with_it.into_iter().cloned().collect::<Vec<_>>() {
            let mut after = before.clone();
            after.take_out(vizlet);
            self.set_holoframe(after.clone());
            if can_undo {
                let gesture = self.gestures.now();
                self.history
                    .holoframe_changed(Some(before), Some(after), gesture);
            }
        }
    }

    /// Puts a HoloFrame as Undo or Redo makes it, `None` for one that is to go. One that was deleted comes back
    /// off. [`Self::follow_holoframes`] is to come after it.
    pub(super) fn put_back_holoframe(&mut self, id: HoloFrameId, holoframe: Option<HoloFrame>) {
        let Some(mut holoframe) = holoframe else {
            self.remove_holoframe(id);
            return;
        };
        // WHY: a Vizlet that could not be read is deleted for good, and is still in the older steps.
        holoframe.keep_only(|vizlet| self.library.has_vizlet(vizlet));
        self.set_holoframe(holoframe);
    }

    /// Puts `now` in place of the HoloFrame as it was, and saves it.
    fn set_holoframe(&mut self, now: HoloFrame) {
        self.library.insert_holoframe(now.clone());
        if let Ok(autosave) = &self.autosave {
            autosave.holoframe_changed(now);
        }
    }

    /// Takes a HoloFrame away. One that is on goes off first, with the Vizlets that follow it and no other that is on.
    fn remove_holoframe(&mut self, id: HoloFrameId) {
        // WHY: before it is gone, when it is no longer known which Vizlets followed it.
        if self.windows.on().has_holoframe(id) {
            self.switch_holoframe(id, false);
        }
        self.library.remove_holoframe(id);
        self.graph_editor.close_holoframe(id);
        if let Ok(autosave) = &self.autosave {
            autosave.delete(id);
        }
    }

    /// Turns a HoloFrame on or off, with the Vizlets that follow it. One of them that follows another that is on
    /// stays on.
    pub(super) fn switch_holoframe(&mut self, id: HoloFrameId, on: bool) {
        match self.library.holoframe(id) {
            Some(holoframe) if on => self
                .windows
                .change_on(|now_on| now_on.turn_holoframe_on(holoframe)),
            _ => self.change_what_is_on(|now_on, library| now_on.turn_holoframe_off(id, library)),
        }
    }

    /// Turns every Vizlet that follows its HoloFrames on or off, as they are (D125).
    pub(super) fn follow_holoframes(&mut self) {
        self.change_what_is_on(SwitchedOn::follow);
    }

    /// Lets `change` turn Vizlets on and off. What one that goes off drew last stays on its card, as when the user
    /// turns it off.
    fn change_what_is_on(&mut self, change: impl FnOnce(&mut SwitchedOn, &Library)) {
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
