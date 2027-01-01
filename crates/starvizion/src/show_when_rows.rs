//! The rows that set a show/hide trigger (D113): how it shows or hides, and a tick box for each lasting state of a
//! plugin. In the Vizlet Window tab for a Vizlet, and on the nodes of the HoloFrame Editor for a HoloFrame.

use eframe::egui::Ui;
use starvizion_model::{PluginState, ShowKind, ShowWhen};
use starvizion_provider_api::Description;

use crate::plugins::{self, Plugins};

/// A button for each of `kinds`.
pub fn kinds(ui: &mut Ui, kind: &mut ShowKind, kinds: &[ShowKind]) {
    ui.horizontal_wrapped(|ui| {
        for &each in kinds {
            let (word, hint) = match each {
                ShowKind::Always => ("Always", "No state hides it."),
                ShowKind::ShowWhile => {
                    ("Show while", "Shown while any of the ticked states is on.")
                }
                ShowKind::HideWhile => {
                    ("Hide while", "Hidden while any of the ticked states is on.")
                }
            };
            ui.selectable_value(kind, each, word).on_hover_text(hint);
        }
    });
}

/// A tick box for each lasting state of the plugin with this `description`.
pub fn states(ui: &mut Ui, description: &Description, when: &mut ShowWhen) {
    for item in plugins::states(description) {
        let state = plugins::state_of(description, item);
        let mut is_on = when.states().contains(&state);
        let tick = ui.checkbox(&mut is_on, &item.label);
        if tick.on_hover_text(&item.hint).changed() {
            when.set(&state, is_on);
        }
    }
}

/// A ticked box for each state in `when` that `is_here` holds for and that no plugin offers, for the user to take it
/// away.
pub fn unknown(
    ui: &mut Ui,
    plugins: Plugins<'_>,
    when: &mut ShowWhen,
    is_here: impl Fn(&PluginState) -> bool,
) {
    let states = when.states().iter().filter(|state| is_here(state));
    let states = states.filter(|state| !plugins.has_state(state));
    for state in states.cloned().collect::<Vec<_>>() {
        let mut is_on = true;
        let tick = ui.checkbox(&mut is_on, format!("{}: {}", state.plugin, state.state));
        let hint =
            "StarVizion does not have this state now, so it neither shows nor hides anything.";
        if tick.on_hover_text(hint).changed() {
            when.set(&state, is_on);
        }
    }
}
