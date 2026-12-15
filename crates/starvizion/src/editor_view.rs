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

/// The widths of the Editor's side panels, as the user dragged them (D46). `None` is the
/// built-in width.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PanelWidths {
    pub signals: Option<f32>,
    pub right: Option<f32>,
}

/// Lays out the Editor and has `part` draw each part into its place. The right panel is drawn
/// before the graph, so an edit made there shows in the graph the same frame. `widths` sets the
/// side panels' widths when they first show, and takes their widths back every frame.
pub fn show(
    ui: &mut Ui,
    right_tab: &mut RightTab,
    widths: &mut PanelWidths,
    mut part: impl FnMut(&mut Ui, EditorPart),
) {
    let signals = egui::Panel::left("signals")
        .resizable(true)
        .default_size(widths.signals.unwrap_or(280.0))
        .show(ui, |ui| part(ui, EditorPart::Signals));
    widths.signals = Some(signals.response.rect.width());
    let right = egui::Panel::right("right_panel")
        .resizable(true)
        .default_size(widths.right.unwrap_or(320.0))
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
    widths.right = Some(right.response.rect.width());
    egui::CentralPanel::default().show(ui, |ui| part(ui, EditorPart::Graph));
}
