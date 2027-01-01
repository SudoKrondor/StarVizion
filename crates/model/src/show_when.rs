//! A show/hide trigger: lasting states of plugins, such as "on the star map", that show and hide a Vizlet or every
//! Vizlet of a HoloFrame while it is on (`docs/ui-layout.md`, Showing and Hiding by a State; D113). It never turns
//! anything on or off. What a state is now, only the app knows.

use serde::{Deserialize, Serialize};

/// When something that is on is shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShowWhen {
    pub kind: ShowKind,
    /// In the order they were added, each once. Nothing with [`ShowKind::Always`], which keeps them for the next kind
    /// that is chosen.
    states: Vec<PluginState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShowKind {
    Always,
    /// Shown while any of the states is on.
    ShowWhile,
    /// Hidden while any of the states is on.
    HideWhile,
}

/// A lasting state of a plugin that is on or off, by the ids the plugin gives in its description.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginState {
    pub plugin: String,
    /// The id of the plugin's item.
    pub state: String,
}

impl ShowWhen {
    /// One without any state, so always shown until it has some.
    pub fn new(kind: ShowKind) -> ShowWhen {
        ShowWhen {
            kind,
            states: Vec::new(),
        }
    }

    pub fn states(&self) -> &[PluginState] {
        &self.states
    }

    /// Adds the state if it is not there, or takes it away.
    pub fn set(&mut self, state: &PluginState, on: bool) {
        if !on {
            self.keep_only(|other| other != state);
        } else if !self.states.contains(state) {
            self.states.push(state.clone());
        }
    }

    /// Takes away every state that `stays` is false for.
    pub(crate) fn keep_only(&mut self, stays: impl Fn(&PluginState) -> bool) {
        self.states.retain(stays);
    }

    /// Whether it says "show" while `now` tells what each state is, `None` for one that gives no signal, such as that
    /// of a plugin StarVizion does not have. Without any signal it says "show".
    pub fn says_show(&self, now: impl Fn(&PluginState) -> Option<bool>) -> bool {
        let mut signals = self.states.iter().filter_map(now).peekable();
        match self.kind {
            ShowKind::Always => true,
            ShowKind::ShowWhile => signals.peek().is_none() || signals.any(|is_on| is_on),
            ShowKind::HideWhile => !signals.any(|is_on| is_on),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(state: &str) -> PluginState {
        PluginState {
            plugin: "game".to_owned(),
            state: state.to_owned(),
        }
    }

    /// What one of this kind with the states "map", "docked" and "gone" says while the first two are as given. The
    /// third gives no signal.
    fn says(kind: ShowKind, map: Option<bool>, docked: Option<bool>) -> bool {
        let mut when = ShowWhen::new(kind);
        for name in ["map", "docked", "gone"] {
            when.set(&state(name), true);
        }
        when.says_show(|state| match state.state.as_str() {
            "map" => map,
            "docked" => docked,
            _ => None,
        })
    }

    #[test]
    fn any_state_that_is_on_is_enough_and_without_a_signal_it_is_shown() {
        use ShowKind::{Always, HideWhile, ShowWhile};
        let (on, off) = (Some(true), Some(false));
        for (map, docked, is_any_on) in [
            (on, off, true),
            (off, on, true),
            (on, None, true),
            (off, off, false),
            (off, None, false),
        ] {
            assert!(says(Always, map, docked));
            assert_eq!(says(ShowWhile, map, docked), is_any_on);
            assert_eq!(says(HideWhile, map, docked), !is_any_on);
        }
        for kind in [Always, ShowWhile, HideWhile] {
            assert!(says(kind, None, None), "{kind:?} without a signal");
            assert!(
                ShowWhen::new(kind).says_show(|_| on),
                "{kind:?} of no state"
            );
        }
    }

    #[test]
    fn a_state_is_there_once() {
        let mut when = ShowWhen::new(ShowKind::HideWhile);
        for name in ["map", "docked", "map"] {
            when.set(&state(name), true);
        }
        assert_eq!(when.states(), [state("map"), state("docked")]);
        when.set(&state("docked"), false);
        assert_eq!(when.states(), [state("map")]);
    }
}
