//! The main window: top bar, the current view, the drawer and the bottom bar
//! (`docs/ui-layout.md`). It repaints only on input or when something asks for it (D21).

use eframe::egui::{self, Align, Layout, RichText, Ui};

use crate::shell::{Drawer, Shell, View};
use crate::{editor_view, library_view};

#[derive(Default)]
pub struct StarVizionApp {
    shell: Shell,
}

impl eframe::App for StarVizionApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("top_bar").show(ui, |ui| top_bar(ui, &mut self.shell));
        egui::Panel::bottom("bottom_bar").show(ui, |ui| bottom_bar(ui, &mut self.shell));
        if let Some(drawer) = self.shell.drawer() {
            egui::Panel::bottom("drawer")
                .resizable(true)
                .default_size(180.0)
                .show(ui, |ui| drawer_contents(ui, drawer));
        }
        match self.shell.view {
            View::Library => library_view::show(ui),
            View::Editor => editor_view::show(ui, &mut self.shell.right_tab),
        }
    }
}

/// View switch on the left; save state, Undo/Redo and settings on the right. No menus, no Save
/// button: everything is saved as it changes (D24).
fn top_bar(ui: &mut Ui, shell: &mut Shell) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("STARVIZION").strong());
        ui.separator();
        ui.selectable_value(&mut shell.view, View::Library, "LIBRARY");
        ui.selectable_value(&mut shell.view, View::Editor, "EDITOR");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // WHY: does nothing yet; Global Settings come in a later slice.
            let _ = ui.button("⚙").on_hover_text("Settings");
            ui.add_enabled(false, egui::Button::new("↷"))
                .on_disabled_hover_text("Redo (Ctrl+Y)");
            ui.add_enabled(false, egui::Button::new("↶"))
                .on_disabled_hover_text("Undo (Ctrl+Z)");
            ui.label("✓ All changes saved")
                .on_hover_text("Every change is saved the moment you make it");
        });
    });
}

fn bottom_bar(ui: &mut Ui, shell: &mut Shell) {
    ui.horizontal(|ui| {
        for (drawer, label) in [
            (Drawer::Library, "Library"),
            (Drawer::OutputLog, "Output Log"),
            (Drawer::Problems, "Problems"),
        ] {
            if ui
                .selectable_label(shell.drawer() == Some(drawer), label)
                .clicked()
            {
                shell.toggle_drawer(drawer);
            }
        }
    });
}

fn drawer_contents(ui: &mut Ui, drawer: Drawer) {
    let (title, empty) = match drawer {
        Drawer::Library => (
            "Library",
            "Template Library and User Library: Synapses, NeuroNodes and Vizlets.",
        ),
        Drawer::OutputLog => (
            "Output Log",
            "Devices found or lost, plugins loaded, saves and errors.",
        ),
        Drawer::Problems => ("Problems", "Nothing needs fixing."),
    };
    ui.heading(title);
    ui.weak(empty);
}
