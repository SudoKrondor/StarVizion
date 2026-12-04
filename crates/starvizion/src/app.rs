//! The main window: top bar, the current view, the drawer and the bottom bar
//! (`docs/ui-layout.md`). It repaints only on input or when something asks for it (D21).

use eframe::egui::{self, Align, Color32, Layout, RichText, Ui};
use starvizion_input::InputThread;
use tracing::Level;

use crate::output_log::OutputLog;
use crate::shell::{Drawer, Shell, View};
use crate::signal_table::SignalTable;
use crate::signals_panel::{self, SignalsPanelState};
use crate::{editor_view, library_view};

pub struct StarVizionApp {
    shell: Shell,
    /// The input thread, or why it did not start. The editor works without controllers.
    input: Result<InputThread, String>,
    signals: SignalTable,
    signals_panel: SignalsPanelState,
    output_log: OutputLog,
}

impl StarVizionApp {
    /// Starts reading controllers; each batch of input events asks `context` for a repaint.
    pub fn new(context: &egui::Context, output_log: OutputLog) -> StarVizionApp {
        let repaint = context.clone();
        let input = InputThread::start(move || repaint.request_repaint()).map_err(|error| {
            // WHY: without controllers the editor still works; the error shows in the Signals
            // panel and the Output Log.
            tracing::error!(%error, "controller input is off");
            error.to_string()
        });
        StarVizionApp {
            shell: Shell::default(),
            input,
            signals: SignalTable::default(),
            signals_panel: SignalsPanelState::default(),
            output_log,
        }
    }

    /// Takes what the input thread published since the last frame. Never blocks.
    fn drain_input(&mut self) {
        let Ok(input) = &self.input else {
            return;
        };
        for event in input.events() {
            self.signals.apply(event);
        }
    }
}

impl eframe::App for StarVizionApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.drain_input();
        egui::Panel::top("top_bar").show(ui, |ui| top_bar(ui, &mut self.shell));
        egui::Panel::bottom("bottom_bar").show(ui, |ui| bottom_bar(ui, &mut self.shell));
        if let Some(drawer) = self.shell.drawer() {
            egui::Panel::bottom("drawer")
                .resizable(true)
                .default_size(180.0)
                .show(ui, |ui| drawer_contents(ui, drawer, &self.output_log));
        }
        match self.shell.view {
            View::Library => library_view::show(ui),
            View::Editor => {
                let input_error = self.input.as_ref().err().map(String::as_str);
                editor_view::show(ui, &mut self.shell.right_tab, |ui| {
                    signals_panel::show(ui, &mut self.signals_panel, &self.signals, input_error);
                });
            }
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

fn drawer_contents(ui: &mut Ui, drawer: Drawer, output_log: &OutputLog) {
    match drawer {
        Drawer::Library => {
            ui.heading("Library");
            ui.weak("Template Library and User Library: Synapses, NeuroNodes and Vizlets.");
        }
        Drawer::OutputLog => {
            ui.heading("Output Log");
            output_log_lines(ui, output_log);
        }
        Drawer::Problems => {
            ui.heading("Problems");
            ui.weak("Nothing needs fixing.");
        }
    }
}

fn output_log_lines(ui: &mut Ui, output_log: &OutputLog) {
    let lines = output_log.lines();
    let row_height = ui.text_style_height(&egui::TextStyle::Monospace);
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .stick_to_bottom(true)
        .show_rows(ui, row_height, lines.len(), |ui, rows| {
            for line in lines.range(rows) {
                let text = format!("{} {:>5} {}", line.time, line.level, line.text);
                ui.label(
                    RichText::new(text)
                        .monospace()
                        .color(level_colour(ui, line.level)),
                );
            }
        });
}

fn level_colour(ui: &Ui, level: Level) -> Color32 {
    match level {
        Level::ERROR => ui.visuals().error_fg_color,
        Level::WARN => ui.visuals().warn_fg_color,
        _ => ui.visuals().text_color(),
    }
}
