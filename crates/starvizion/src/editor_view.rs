//! The Editor view, laid out like the Unreal Blueprint editor: Signals on the left, document tabs
//! and the graph in the centre, the right panel (`docs/ui-layout.md`, Editor View). The graph and
//! the right panel. Until the graph editor slice, the centre is empty and the right panel edits the
//! proof-of-concept Vizlet's one layer.

use eframe::egui::{self, Ui};

use crate::shell::RightTab;

/// `signals_panel` draws the Signals panel on the left, `graph` the document tabs and the graph in
/// the centre; `selected_node` and `vizlet_window` draw the right panel's two tabs.
pub fn show(
    ui: &mut Ui,
    right_tab: &mut RightTab,
    signals_panel: impl FnOnce(&mut Ui),
    graph: impl FnOnce(&mut Ui),
    selected_node: impl FnOnce(&mut Ui),
    vizlet_window: impl FnOnce(&mut Ui),
) {
    egui::Panel::left("signals")
        .resizable(true)
        .default_size(280.0)
        .show(ui, signals_panel);
    egui::Panel::right("right_panel")
        .resizable(true)
        .default_size(320.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(right_tab, RightTab::SelectedNode, "Selected Node");
                ui.selectable_value(right_tab, RightTab::VizletWindow, "Vizlet Window");
            });
            ui.separator();
            match right_tab {
                RightTab::SelectedNode => selected_node(ui),
                RightTab::VizletWindow => vizlet_window(ui),
            }
        });
    egui::CentralPanel::default().show(ui, graph);
}
