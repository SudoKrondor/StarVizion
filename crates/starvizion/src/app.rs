//! The main window: top bar, the current view, the drawer and the bottom bar
//! (`docs/ui-layout.md`). It repaints only on input or when something asks for it (D21).
//!
//! Edits made in the graph editor are kept in the library and handed to autosave.
//!
//! It also runs the proof-of-concept Vizlet: its layer is evaluated in [`eframe::App::logic`],
//! which runs even while the main window is minimised, and its window is redrawn only when the
//! layer changed.

use std::time::Instant;

use eframe::egui::{self, Align, Color32, Layout, RichText, Ui};
use starvizion_input::InputThread;
use starvizion_model::{Autosave, Item, Library, SaveStatus};
use tracing::Level;

use crate::bitmap::BitmapImage;
use crate::editor_view::EditorPart;
use crate::graph_editor::{GraphEditor, Tab};
use crate::output_log::OutputLog;
use crate::poc_vizlet::{PocLayer, PrimitiveKind};
use crate::shell::{Drawer, RightTab, Shell, View};
use crate::signal_table::SignalTable;
use crate::signals_panel::{self, SignalsPanelState};
use crate::vizlet_window::VizletWindow;
use crate::youtube_chat::YouTubeChat;
use crate::{editor_view, layer_panel, library_view, user_library};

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
    layer: PocLayer,
    bitmap: BitmapImage,
    vizlet_window: VizletWindow,
    /// When the Vizlet started, for `time`.
    started: Instant,
    /// When the layer was last evaluated, for `deltaTime`; `None` before its first frame.
    last_evaluated: Option<Instant>,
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
        let (library, autosave) = match user_library::open(context) {
            Ok((library, autosave)) => (library, Ok(autosave)),
            Err(error) => {
                // WHY: the editor still works without its folder; nothing is saved, and the top
                // bar says why.
                tracing::error!(%error, "the User Library is off");
                (Library::default(), Err(error))
            }
        };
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
            layer: PocLayer::default(),
            bitmap: BitmapImage::default(),
            vizlet_window: VizletWindow::default(),
            started: Instant::now(),
            last_evaluated: None,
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

    /// Evaluates the layer against the current Signal values and hands it to its window, which
    /// redraws only if it changed. While the layer reads time, this runs again next frame.
    fn evaluate_vizlet(&mut self, context: &egui::Context) {
        let now = Instant::now();
        // WHY: on the Vizlet's first frame `time` and `deltaTime` are both 0 (StarCalc, Time
        // Variables).
        let (time, delta_time) = match self.last_evaluated {
            None => (0.0, 0.0),
            Some(last) => (
                now.duration_since(self.started).as_secs_f64(),
                now.duration_since(last).as_secs_f64(),
            ),
        };
        self.last_evaluated = Some(now);
        let signals = &self.signals;
        self.layer
            .evaluate(self.vizlet_window.size, time, delta_time, |signal| {
                signals.value(&signal.device, signal.kind, signal.number)
            });
        self.vizlet_window
            .publish(context, self.layer.layer(self.bitmap.texture()));
        if self.layer.reads_time() && self.vizlet_window.open {
            context.request_repaint();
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

    /// The Editor view. Its right panel edits the node selected in the open Vizlet, or the
    /// proof-of-concept Vizlet while that tab is shown.
    fn editor(&mut self, ui: &mut Ui) {
        let input_error = self.input.as_ref().err().map(String::as_str);
        let proof_of_concept = self.graph_editor.active == Tab::ProofOfConcept;
        let mut edited = false;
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
            EditorPart::SelectedNode if proof_of_concept => {
                edited = layer_panel::selected_node(
                    ui,
                    &mut self.layer,
                    &mut self.bitmap,
                    &self.signals,
                );
            }
            EditorPart::SelectedNode => {
                let edits = self
                    .graph_editor
                    .selected_node(ui, &mut self.library, &self.signals);
                changed.extend(edits.items);
                open_window_tab |= edits.open_window_tab;
            }
            EditorPart::VizletWindow if proof_of_concept => {
                layer_panel::vizlet_window(ui, &mut self.vizlet_window);
            }
            EditorPart::VizletWindow => {
                ui.weak("The Vizlet's window settings are edited here in a later slice.");
            }
        });
        self.save(changed);
        if open_window_tab {
            self.shell.right_tab = RightTab::VizletWindow;
        }
        if edited {
            // WHY: the edit is evaluated in `logic`, which runs before the next pass.
            ui.ctx().request_repaint();
        }
    }

    /// A file dropped on the main window becomes the Bitmap layer's image.
    fn take_dropped_file(&mut self, context: &egui::Context) {
        let dropped = context.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .find(|path| !path.as_os_str().is_empty())
        });
        let Some(path) = dropped else {
            return;
        };
        self.layer.kind = PrimitiveKind::Bitmap;
        self.bitmap.load(path, context);
    }
}

impl eframe::App for StarVizionApp {
    fn logic(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_input();
        self.youtube.drain();
        self.bitmap.poll(context);
        self.evaluate_vizlet(context);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("top_bar").show(ui, |ui| top_bar(ui, &mut self.shell, &self.autosave));
        egui::Panel::bottom("bottom_bar").show(ui, |ui| bottom_bar(ui, &mut self.shell));
        if let Some(drawer) = self.shell.drawer() {
            egui::Panel::bottom("drawer")
                .resizable(true)
                .default_size(180.0)
                .show(ui, |ui| drawer_contents(ui, drawer, &self.output_log));
        }
        match self.shell.view {
            View::Library => {
                if let Some(id) = library_view::show(ui, &self.library) {
                    self.graph_editor.open(id, &self.library);
                    self.shell.view = View::Editor;
                }
            }
            View::Editor => self.editor(ui),
        }
        self.take_dropped_file(ui.ctx());
        self.vizlet_window.show(ui.ctx());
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
            ui.add_enabled(false, egui::Button::new("↷"))
                .on_disabled_hover_text("Redo (Ctrl+Y)");
            ui.add_enabled(false, egui::Button::new("↶"))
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
            ui.label("✓ All changes saved")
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
