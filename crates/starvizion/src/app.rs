//! The main window: top bar, the current view, the drawer and the bottom bar
//! (`docs/ui-layout.md`). It repaints only on input or when something asks for it (D21).
//!
//! Edits made in the graph editor are kept in the library and handed to autosave.
//!
//! It also keeps every shown Vizlet's window up to date. That happens in
//! [`eframe::App::logic`], which runs even while the main window is minimised; a window is
//! redrawn only when what it shows changed.

use eframe::egui::{self, Align, Color32, Layout, RichText, Ui, ViewportCommand, ViewportId};
use starvizion_input::InputThread;
use starvizion_model::{Autosave, Item, Library, SaveStatus, VizletId};
use tracing::Level;

use crate::editor_view::EditorPart;
use crate::graph_editor::GraphEditor;
use crate::library_view::LibraryAction;
use crate::output_log::OutputLog;
use crate::shell::{Drawer, RightTab, Shell, View};
use crate::signal_table::SignalTable;
use crate::signals_panel::{self, SignalsPanelState};
use crate::vizlet_windows::{VizletWindows, WindowAction};
use crate::youtube_chat::YouTubeChat;
use crate::{editor_view, library_view, theme, user_library};

pub struct StarVizionApp {
    shell: Shell,
    /// The input thread, or why it did not start. The editor works without controllers.
    input: Result<InputThread, String>,
    signals: SignalTable,
    signals_panel: SignalsPanelState,
    /// The YouTube chat data source; connected only when the pilot asks.
    youtube: YouTubeChat,
    output_log: OutputLog,
    /// Everything read from the User Library folder at start.
    library: Library,
    /// The saver, or why the User Library could not be opened. The editor works without it.
    autosave: Result<Autosave, String>,
    graph_editor: GraphEditor,
    /// The windows of the Vizlets switched on.
    windows: VizletWindows,
}

impl StarVizionApp {
    /// Starts reading controllers; each batch of input events asks `context` for a repaint.
    pub fn new(context: &egui::Context, output_log: OutputLog) -> StarVizionApp {
        theme::apply(context);
        let repaint = context.clone();
        let input = InputThread::start(move || repaint.request_repaint()).map_err(|error| {
            // WHY: without controllers the editor still works; the error shows in the Signals
            // panel and the Output Log.
            tracing::error!(%error, "controller input is off");
            error.to_string()
        });
        let (library, autosave) = match user_library::open(context) {
            Ok((library, autosave)) => (library, Ok(autosave)),
            Err(error) => {
                // WHY: the editor still works without its folder; nothing is saved, and the top
                // bar says why.
                tracing::error!(%error, "the User Library is off");
                (Library::default(), Err(error))
            }
        };
        let windows = VizletWindows::load(&library);
        StarVizionApp {
            shell: Shell::default(),
            input,
            signals: SignalTable::default(),
            signals_panel: SignalsPanelState::default(),
            youtube: YouTubeChat::load(),
            output_log,
            library,
            autosave,
            graph_editor: GraphEditor::default(),
            windows,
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

    /// Hands every changed item to autosave. Without a User Library nothing is saved; the top bar
    /// says so.
    fn save(&self, changed: Vec<Item>) {
        let Ok(autosave) = &self.autosave else {
            return;
        };
        for item in changed {
            autosave.mark_dirty(item);
        }
    }

    /// Carries out what the pilot did in the Vizlet windows.
    fn window_actions(&mut self, context: &egui::Context) {
        for (id, action) in self.windows.take_actions() {
            match action {
                WindowAction::Edit => {
                    self.graph_editor.open(id, &self.library);
                    self.shell.view = View::Editor;
                    context.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
                }
                WindowAction::Close => self.windows.set_shown(id, false),
                WindowAction::ToggleLock | WindowAction::Moved(_) => {
                    self.change_window(id, action);
                }
            }
        }
    }

    /// A Vizlet's window was locked, unlocked or dragged: the change goes into the library, the
    /// open document's copy and the Vizlet's file.
    fn change_window(&mut self, id: VizletId, action: WindowAction) {
        let Some(mut vizlet) = self.library.vizlet(id).cloned() else {
            return;
        };
        let window = &mut vizlet.window;
        match action {
            WindowAction::ToggleLock => window.locked = !window.locked,
            WindowAction::Moved(position) if position != window.position => {
                window.position = position;
            }
            WindowAction::Moved(_) | WindowAction::Edit | WindowAction::Close => return,
        }
        self.graph_editor.window_changed(&vizlet);
        self.library.insert_vizlet(vizlet.clone());
        self.save(vec![Item::Vizlet(vizlet)]);
    }

    /// The Editor view. Its right panel edits the node selected in the open Vizlet.
    fn editor(&mut self, ui: &mut Ui) {
        let input_error = self.input.as_ref().err().map(String::as_str);
        let mut open_window_tab = false;
        let mut changed = Vec::new();
        editor_view::show(ui, &mut self.shell.right_tab, |ui, part| match part {
            EditorPart::Signals => {
                signals_panel::show(
                    ui,
                    &mut self.signals_panel,
                    &self.signals,
                    input_error,
                    &mut self.youtube,
                );
            }
            EditorPart::Graph => changed.extend(self.graph_editor.show(ui, &mut self.library)),
            EditorPart::SelectedNode => {
                let edits = self
                    .graph_editor
                    .selected_node(ui, &mut self.library, &self.signals);
                changed.extend(edits.items);
                open_window_tab |= edits.open_window_tab;
            }
            EditorPart::VizletWindow => {
                ui.weak("The Vizlet's window settings are edited here in a later slice.");
            }
        });
        self.save(changed);
        if open_window_tab {
            self.shell.right_tab = RightTab::VizletWindow;
        }
        if let Some(created) = self.graph_editor.take_created() {
            self.windows.set_shown(created, true);
        }
    }
}

impl eframe::App for StarVizionApp {
    fn logic(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_input();
        self.youtube.drain();
        self.window_actions(context);
        self.windows.update(context, &self.library);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("top_bar").show(ui, |ui| top_bar(ui, &mut self.shell, &self.autosave));
        egui::Panel::bottom("bottom_bar").show(ui, |ui| bottom_bar(ui, &mut self.shell));
        if let Some(drawer) = self.shell.drawer() {
            drawer_panel(ui, drawer, &self.output_log);
        }
        match self.shell.view {
            View::Library => match library_view::show(ui, &self.library, &self.windows) {
                Some(LibraryAction::Open(id)) => {
                    self.graph_editor.open(id, &self.library);
                    self.shell.view = View::Editor;
                }
                Some(LibraryAction::Show(id, shown)) => self.windows.set_shown(id, shown),
                None => {}
            },
            View::Editor => self.editor(ui),
        }
        // WHY: a window switched on or an item edited this pass is drawn in its window now, not
        // on the next input.
        self.windows.update(ui.ctx(), &self.library);
        self.windows.show(ui.ctx(), &self.library);
    }

    /// Fully transparent, so the Vizlet window shows only its layer. The main window's panels
    /// paint over all of it.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }
}

/// View switch on the left; save state, Undo/Redo and settings on the right. No menus, no Save
/// button: everything is saved as it changes (D24).
fn top_bar(ui: &mut Ui, shell: &mut Shell, autosave: &Result<Autosave, String>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("STARVIZION").strong());
        ui.separator();
        ui.selectable_value(&mut shell.view, View::Library, "LIBRARY");
        ui.selectable_value(&mut shell.view, View::Editor, "EDITOR");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // WHY: does nothing yet; Global Settings come in a later slice.
            let _ = ui.button("⚙").on_hover_text("Settings");
            ui.add_enabled(false, egui::Button::new("↻"))
                .on_disabled_hover_text("Redo (Ctrl+Y)");
            ui.add_enabled(false, egui::Button::new("↺"))
                .on_disabled_hover_text("Undo (Ctrl+Z)");
            save_status(ui, autosave);
        });
    });
}

fn save_status(ui: &mut Ui, autosave: &Result<Autosave, String>) {
    let status = match autosave {
        Ok(autosave) => autosave.status(),
        Err(error) => {
            ui.colored_label(ui.visuals().error_fg_color, "⚠ Not saving")
                .on_hover_text(error);
            return;
        }
    };
    match status {
        SaveStatus::Saved => {
            ui.label("✔ All changes saved")
                .on_hover_text("Every change is saved the moment you make it");
        }
        SaveStatus::Saving => {
            ui.weak("Saving…");
        }
        SaveStatus::Failed(failures) => {
            let details: Vec<String> = failures.iter().map(ToString::to_string).collect();
            ui.colored_label(ui.visuals().error_fg_color, "⚠ Not saved")
                .on_hover_text(details.join("\n"));
        }
    }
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

/// The drawer above the bottom bar; returns where it was drawn.
fn drawer_panel(ui: &mut Ui, drawer: Drawer, output_log: &OutputLog) -> egui::Rect {
    egui::Panel::bottom("drawer")
        .resizable(true)
        .default_size(180.0)
        .show(ui, |ui| {
            // WHY: a panel is only painted as tall as its contents, and the main window is
            // transparent (for Vizlet windows), so a short drawer showed the desktop through
            // the rest and then shrank.
            ui.take_available_height();
            drawer_contents(ui, drawer, output_log);
        })
        .response
        .rect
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

#[cfg(test)]
mod tests {
    use eframe::egui::RawInput;

    use super::*;

    /// Alan saw the window through the drawer: a drawer shorter than its contents' panel leaves
    /// the transparent window bare below it.
    #[test]
    fn every_drawer_fills_the_same_height() {
        let context = egui::Context::default();
        let output_log = OutputLog::default();
        let mut heights = Vec::new();
        for drawer in [
            Drawer::OutputLog,
            Drawer::Library,
            Drawer::Problems,
            Drawer::OutputLog,
        ] {
            let mut output = context.run_ui(RawInput::default(), |ui| {
                heights.push((drawer, drawer_panel(ui, drawer, &output_log).height()));
            });
            output.textures_delta.clear();
        }
        let full = heights[0].1;
        assert!(
            heights.iter().all(|&(_, height)| height == full),
            "{heights:?}"
        );
    }
}
