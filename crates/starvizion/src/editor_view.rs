//! The Editor view, laid out like the Unreal Blueprint editor: Signals on the left, document tabs
//! and the graph in the centre, the right panel (`docs/ui-layout.md`, Editor View). The graph and
//! the right panel stay empty until the graph editor slice.

use eframe::egui::{self, Ui};

use crate::shell::RightTab;

/// `signals_panel` draws the Signals panel on the left.
pub fn show(ui: &mut Ui, right_tab: &mut RightTab, signals_panel: impl FnOnce(&mut Ui)) {
    egui::Panel::left("signals")
        .resizable(true)
        .default_size(280.0)
        .show(ui, signals_panel);
    egui::Panel::right("right_panel")
        .resizable(true)
        .default_size(320.0)
        .show(ui, |ui| right_panel(ui, right_tab));
    egui::CentralPanel::default().show(ui, |ui| {
        ui.horizontal(|ui| ui.weak("No Vizlet open."));
        ui.separator();
        ui.centered_and_justified(|ui| ui.weak("Graph"));
    });
}

fn right_panel(ui: &mut Ui, right_tab: &mut RightTab) {
    ui.horizontal(|ui| {
        ui.selectable_value(right_tab, RightTab::SelectedNode, "Selected Node");
        ui.selectable_value(right_tab, RightTab::VizletWindow, "Vizlet Window");
    });
    ui.separator();
    match right_tab {
        RightTab::SelectedNode => ui.weak("Nothing selected."),
        RightTab::VizletWindow => ui.weak("No Vizlet open."),
    };
}
