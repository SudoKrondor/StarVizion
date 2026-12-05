//! The Editor view, laid out like the Unreal Blueprint editor: Signals on the left, document tabs
//! and the graph in the centre, the right panel with its two tabs (`docs/ui-layout.md`, Editor
//! View).

use eframe::egui::{self, Ui};

use crate::shell::RightTab;

/// A part of the Editor view, which the caller fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorPart {
    Signals,
    /// The document tabs and the graph.
    Graph,
    SelectedNode,
    VizletWindow,
}

/// Lays out the Editor and has `part` draw each part into its place. The right panel is drawn
/// before the graph, so an edit made there shows in the graph the same frame.
pub fn show(ui: &mut Ui, right_tab: &mut RightTab, mut part: impl FnMut(&mut Ui, EditorPart)) {
    egui::Panel::left("signals")
        .resizable(true)
        .default_size(280.0)
        .show(ui, |ui| part(ui, EditorPart::Signals));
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
                RightTab::SelectedNode => part(ui, EditorPart::SelectedNode),
                RightTab::VizletWindow => part(ui, EditorPart::VizletWindow),
            }
        });
    egui::CentralPanel::default().show(ui, |ui| part(ui, EditorPart::Graph));
}
