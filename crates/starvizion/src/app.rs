//! The main window: top bar, the current view, the drawer and the bottom bar
//! (`docs/ui-layout.md`). It repaints only on input or when something asks for it (D21).
//!
//! Edits made in the graph editor are kept in the library and handed to autosave.
//!
//! It also keeps every shown Vizlet's window up to date. That happens in
//! [`eframe::App::logic`], which runs even while the main window is minimised; a window is
//! redrawn only when what it shows changed.

use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, Layout, RichText, Ui, ViewportCommand, ViewportId};
use starvizion_input::InputThread;
use starvizion_model::{Attempt, Autosave, Item, Library, SaveStatus, Vizlet, VizletId};
use tracing::Level;

use crate::device_names::DeviceNames;
use crate::editor_view::{EditorPart, PanelWidths};
use crate::fonts::SystemFonts;
use crate::graph_editor::GraphEditor;
use crate::library_view::LibraryAction;
use crate::output_log::OutputLog;
use crate::own_window::{MonitorsLink, OwnWindowsLink};
use crate::per_second::PerSecond;
use crate::runtime::{Problem, Runtime};
use crate::shell::{Drawer, RightTab, Shell, View};
use crate::signal_table::SignalTable;
use crate::signals_panel::{self, SignalsPanelState};
use crate::synapse_step::Readings;
use crate::ui_layout::{Layout as UiLayout, LayoutFile, MainWindow, Placement};
use crate::vizlet_windows::{VizletWindows, WindowAction};
use crate::youtube_chat::YouTubeChat;
use crate::{editor_view, library_view, pin_names, theme, ui_layout, user_library};

pub struct StarVizionApp {
    shell: Shell,
    /// The input thread, or why it did not start. The editor works without controllers.
    input: Result<InputThread, String>,
    signals: SignalTable,
    /// The user's names for devices and Signals.
    names: DeviceNames,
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
    /// The installed fonts a Text Engram can be drawn in, looked for at start.
    fonts: Arc<SystemFonts>,
    /// Evaluates the shown Vizlets.
    runtime: Runtime,
    started: Instant,
    /// Synapses evaluated and Vizlet windows redrawn, for the bottom bar.
    evaluations: PerSecond,
    redraws: PerSecond,
    /// Where the window layout is saved (D46).
    layout_file: LayoutFile,
    /// The main window's place and size when not maximised; kept while it is maximised, so it
    /// opens there again when un-maximised after a restart.
    main_window: Option<MainWindow>,
    panel_widths: PanelWidths,
    drawer_height: Option<f32>,
    /// The monitors, to move the main window onto one if it opened off screen; `None` once that
    /// was checked.
    monitors: Option<MonitorsLink>,
    /// Counts the changes to the library: every one goes through `library_changed`.
    library_revision: u64,
    /// What the input names were last synced against, so they are synced only after a change.
    pin_names_synced: Option<PinNameSources>,
}

/// Everything a wired input's name comes from (D43): the library (the graph's wires and the
/// Synapses' output names), the device and Signal names, the connected devices, and which
/// Vizlets are loaded.
#[derive(Debug, PartialEq)]
struct PinNameSources {
    library: u64,
    names: u64,
    devices: u64,
    loaded: Vec<VizletId>,
}

impl StarVizionApp {
    /// Starts reading controllers; each batch of input events asks `context` for a repaint.
    pub fn new(
        context: &egui::Context,
        output_log: OutputLog,
        (layout_file, layout): (LayoutFile, UiLayout),
        (own_windows, monitors): (OwnWindowsLink, MonitorsLink),
    ) -> StarVizionApp {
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
        let fonts = SystemFonts::search();
        let windows = VizletWindows::load(&library, own_windows, Arc::clone(&fonts));
        let graph_editor = GraphEditor::restore(layout.tabs.clone(), &library);
        StarVizionApp {
            shell: layout.placement.shell.clone(),
            input,
            signals: SignalTable::default(),
            names: DeviceNames::load(),
            signals_panel: SignalsPanelState::default(),
            youtube: YouTubeChat::load(),
            output_log,
            library,
            autosave,
            graph_editor,
            windows,
            fonts,
            runtime: Runtime::default(),
            started: Instant::now(),
            evaluations: PerSecond::default(),
            redraws: PerSecond::default(),
            main_window: layout.placement.window,
            panel_widths: PanelWidths {
                signals: layout.placement.signals_width,
                right: layout.placement.right_width,
            },
            drawer_height: layout.placement.drawer_height,
            layout_file,
            monitors: Some(monitors),
            library_revision: 0,
            pin_names_synced: None,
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

    /// Takes in items changed in the library: the runtime picks them up and autosave writes them.
    /// Without a User Library nothing is saved; the top bar says so.
    fn library_changed(&mut self, changed: Vec<Item>) {
        if changed.is_empty() {
            return;
        }
        self.library_revision += 1;
        self.runtime.library_changed();
        let Ok(autosave) = &self.autosave else {
            return;
        };
        for item in changed {
            autosave.mark_dirty(item);
        }
    }

    /// Deletes a Vizlet for good: its window closes, its tab closes, and it goes from the User
    /// Library with its own items and their files.
    fn delete_vizlet(&mut self, id: VizletId) {
        self.windows.set_shown(id, false);
        self.graph_editor.close(id);
        let removed = self.library.remove_vizlet(id);
        if removed.is_empty() {
            return;
        }
        tracing::info!(items = removed.len(), "Vizlet deleted");
        self.library_revision += 1;
        self.runtime.library_changed();
        if let Ok(autosave) = &self.autosave {
            for item in removed {
                autosave.delete(item);
            }
        }
    }

    /// Renames a Vizlet from the Library view: its open tab and its file take the name too.
    fn rename_vizlet(&mut self, id: VizletId, name: String) {
        let Some(mut vizlet) = self.library.vizlet(id).cloned() else {
            return;
        };
        tracing::info!(from = %vizlet.name, to = %name, "Vizlet renamed");
        vizlet.name = name;
        self.vizlet_changed(vizlet);
    }

    /// Evaluates what changed in the shown Vizlets and hands their windows what to draw. `tick`
    /// is true once per frame.
    fn run_vizlets(&mut self, context: &egui::Context, tick: bool) {
        let now = self.started.elapsed().as_secs_f64();
        let shown = self.windows.shown();
        let readings = Readings {
            signals: &self.signals,
            sources: self.youtube.sources(),
        };
        let evaluated = self
            .runtime
            .update(shown, &self.library, readings, now, tick);
        let redrawn = self.windows.update(context, &self.library, &self.runtime);
        self.evaluations.add(evaluated, now);
        self.redraws.add(redrawn, now);
        if self.runtime.ticks(&self.youtube.sources()) {
            context.request_repaint();
        } else if self.evaluations.is_settling() || self.redraws.is_settling() {
            // WHY: with nothing left to do no frame would come to show the counts fall to 0.
            context.request_repaint_after(Duration::from_secs(1));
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
        self.vizlet_changed(vizlet);
    }

    /// A Vizlet was changed outside the editor: the library, the open document and the file take
    /// the change.
    fn vizlet_changed(&mut self, vizlet: Vizlet) {
        self.graph_editor.vizlet_changed(&vizlet);
        self.library.insert_vizlet(vizlet.clone());
        self.library_changed(vec![Item::Vizlet(vizlet)]);
    }

    /// Saves the serials of connected devices in the loaded Vizlets (a window or a tab) that were
    /// made before serials were read (D43). Other Vizlets are left until they load.
    fn save_serials(&mut self) {
        let devices = self.signals.devices().iter().map(|device| &device.identity);
        let changed: Vec<Vizlet> = self
            .loaded_vizlets()
            .filter_map(|id| {
                let vizlet = self.library.vizlet(id)?;
                let graph = vizlet.graph.with_serials(devices.clone())?;
                let mut vizlet = vizlet.clone();
                vizlet.graph = graph;
                Some(vizlet)
            })
            .collect();
        for vizlet in changed {
            tracing::info!(name = %vizlet.name, "device serials saved in the Vizlet");
            self.vizlet_changed(vizlet);
        }
    }

    /// Names each wired input of the loaded Vizlets (a window or a tab) after its source, and
    /// renames what its formulas read to match (D43). Other Vizlets follow when they load.
    /// Runs only after something a name comes from changed ([`PinNameSources`]).
    fn sync_pin_names(&mut self) {
        let unchanged = self.pin_names_synced.as_ref().is_some_and(|synced| {
            synced.library == self.library_revision
                && synced.names == self.names.revision()
                && synced.devices == self.signals.revision()
                && self.loaded_vizlets().eq(synced.loaded.iter().copied())
        });
        if unchanged {
            return;
        }
        let loaded: Vec<VizletId> = self.loaded_vizlets().collect();
        let mut changed = Vec::new();
        for &id in &loaded {
            let Some(vizlet) = self.library.vizlet(id) else {
                continue;
            };
            for synapse in pin_names::sync(vizlet, &self.library, &self.names, &self.signals) {
                tracing::info!(synapse = %synapse.name, "inputs renamed after their sources");
                self.library.insert_synapse(synapse.clone());
                changed.push(Item::Synapse(synapse));
            }
        }
        if !changed.is_empty() {
            self.library_changed(changed);
        }
        // WHY: after `library_changed`, so the renames just made do not trigger another sync;
        // a second sync would find every name as it should be.
        self.pin_names_synced = Some(PinNameSources {
            library: self.library_revision,
            names: self.names.revision(),
            devices: self.signals.revision(),
            loaded,
        });
    }

    /// The Vizlets loaded: shown in a window or open in a tab. A Vizlet both shown and open
    /// comes twice.
    fn loaded_vizlets(&self) -> impl Iterator<Item = VizletId> + '_ {
        let shown = self.windows.shown().iter().copied();
        shown.chain(self.graph_editor.open_vizlets())
    }

    /// The Editor view. Its right panel edits the node selected in the open Vizlet.
    fn editor(&mut self, ui: &mut Ui) {
        let input_error = self.input.as_ref().err().map(String::as_str);
        let mut open_window_tab = false;
        let mut changed = Vec::new();
        let tab = &mut self.shell.right_tab;
        editor_view::show(ui, tab, &mut self.panel_widths, |ui, part| match part {
            EditorPart::Signals => {
                signals_panel::show(
                    ui,
                    &mut self.signals_panel,
                    (&self.signals, &mut self.names),
                    input_error,
                    &mut self.youtube,
                );
            }
            EditorPart::Graph => {
                let (signals, names) = (&self.signals, &mut self.names);
                let library = &mut self.library;
                changed.extend(self.graph_editor.show(ui, library, signals, names));
            }
            EditorPart::SelectedNode => {
                let edits = self.graph_editor.selected_node(
                    ui,
                    &mut self.library,
                    &self.signals,
                    &mut self.names,
                    &self.fonts,
                );
                changed.extend(edits.items);
                open_window_tab |= edits.open_window_tab;
            }
            EditorPart::VizletWindow => {
                let windows = &self.windows;
                let readout = |id| windows.readout(id);
                let library = &mut self.library;
                changed.extend(self.graph_editor.vizlet_window(ui, library, &readout));
            }
        });
        self.library_changed(changed);
        if open_window_tab {
            self.shell.right_tab = RightTab::VizletWindow;
        }
        if let Some(created) = self.graph_editor.take_created() {
            self.windows.set_shown(created, true);
        }
    }
}

impl StarVizionApp {
    /// Saves the window layout if anything in it moved: the main window, a panel, the view, the
    /// drawer, or a Vizlet tab (D46).
    fn save_layout(&mut self, context: &egui::Context) {
        let (outer, inner, maximized, minimized) = context.input(|input| {
            let viewport = input.viewport();
            (
                viewport.outer_rect,
                viewport.inner_rect,
                viewport.maximized.unwrap_or(false),
                viewport.minimized.unwrap_or(false),
            )
        });
        if let (Some(outer), Some(inner)) = (outer, inner)
            && !minimized
        {
            self.main_window = Some(main_window(self.main_window, outer, inner, maximized));
        }
        let placement = Placement {
            window: self.main_window,
            signals_width: self.panel_widths.signals,
            right_width: self.panel_widths.right,
            drawer_height: self.drawer_height,
            shell: self.shell.clone(),
        };
        // WHY: the pilot changes the tabs only with the pointer: a click on a tab or its ×, or
        // a drag that ends. Code that opens a tab says so. A drag that ends outside the window
        // is saved with the next click.
        let released = context.input(|input| input.pointer.any_released());
        let dock_may_have_changed = self.graph_editor.take_dock_touched() || released;
        let tabs = dock_may_have_changed.then(|| self.graph_editor.layout());
        self.layout_file.save_if_changed(placement, tabs);
    }

    /// Moves the main window onto a monitor if it opened where none is: its saved place was on
    /// a monitor since unplugged, or on a dock since left (D46). Checked once, on the first frame
    /// that knows where the window is.
    fn keep_on_screen(&mut self, context: &egui::Context) {
        let Some(monitors) = self.monitors.as_ref().and_then(|link| link.get()) else {
            return;
        };
        let (outer, maximized) = context.input(|input| {
            let viewport = input.viewport();
            (viewport.outer_rect, viewport.maximized.unwrap_or(false))
        });
        // WHY: not known yet; on Wayland never, where the compositor places windows itself.
        let Some(outer) = outer else {
            return;
        };
        let scale = context.pixels_per_point();
        let moved_to = ui_layout::onto_a_screen(outer * scale, monitors);
        self.monitors = None;
        // WHY: a maximised window fills a monitor that is there, whatever its saved place.
        if maximized {
            return;
        }
        if let Some(at) = moved_to {
            tracing::info!("the main window opened off screen and was moved onto a monitor");
            context
                .send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::OuterPosition(at / scale));
        }
    }
}

/// The main window to save: where it is now, or, while maximised, where it was before.
fn main_window(
    before: Option<MainWindow>,
    outer: egui::Rect,
    inner: egui::Rect,
    maximized: bool,
) -> MainWindow {
    match before {
        Some(before) if maximized => MainWindow {
            maximized: true,
            ..before
        },
        _ => MainWindow {
            x: outer.min.x,
            y: outer.min.y,
            width: inner.width(),
            height: inner.height(),
            maximized,
        },
    }
}

impl eframe::App for StarVizionApp {
    fn logic(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        self.keep_on_screen(context);
        self.drain_input();
        self.save_serials();
        self.sync_pin_names();
        self.names.save_when_due(context);
        self.youtube.drain();
        self.window_actions(context);
        // WHY: egui runs the pass again when a layout asks for it; ticking the clock twice in one
        // frame would let the second run hide a `rising()` the first one saw.
        self.run_vizlets(context, context.current_pass_index() == 0);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("top_bar").show(ui, |ui| top_bar(ui, &mut self.shell, &self.autosave));
        let problems = self.runtime.problems(&self.library);
        let rates = (self.evaluations.rate(), self.redraws.rate());
        egui::Panel::bottom("bottom_bar").show(ui, |ui| {
            bottom_bar(ui, &mut self.shell, problems.len(), rates)
        });
        if let Some(drawer) = self.shell.drawer() {
            let rect = drawer_panel(ui, drawer, self.drawer_height, &self.output_log, &problems);
            self.drawer_height = Some(rect.height());
        }
        match self.shell.view {
            View::Library => match library_view::show(ui, &self.library, &self.windows) {
                Some(LibraryAction::Open(id)) => {
                    self.graph_editor.open(id, &self.library);
                    self.shell.view = View::Editor;
                }
                Some(LibraryAction::Show(id, shown)) => self.windows.set_shown(id, shown),
                Some(LibraryAction::Delete(id)) => self.delete_vizlet(id),
                Some(LibraryAction::Rename(id, name)) => self.rename_vizlet(id, name),
                None => {}
            },
            View::Editor => self.editor(ui),
        }
        self.save_layout(ui.ctx());
        // WHY: a window switched on or an item edited this pass is drawn in its window now, not
        // on the next input.
        self.run_vizlets(ui.ctx(), false);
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
            let only_deletes = failures
                .iter()
                .all(|failure| failure.attempt == Attempt::Delete);
            let label = if only_deletes {
                "⚠ Not deleted"
            } else {
                "⚠ Not saved"
            };
            ui.colored_label(ui.visuals().error_fg_color, label)
                .on_hover_text(details.join("\n"));
        }
    }
}

/// The drawers' buttons, and on the right how many Synapses were evaluated and Vizlet windows
/// redrawn in the last second.
fn bottom_bar(ui: &mut Ui, shell: &mut Shell, problems: usize, (evaluated, redrawn): (u32, u32)) {
    let problems = match problems {
        0 => "Problems".to_owned(),
        count => format!("Problems ({count})"),
    };
    ui.horizontal(|ui| {
        for (drawer, label) in [
            (Drawer::Library, "Library"),
            (Drawer::OutputLog, "Output Log"),
            (Drawer::Problems, problems.as_str()),
        ] {
            if ui
                .selectable_label(shell.drawer() == Some(drawer), label)
                .clicked()
            {
                shell.toggle_drawer(drawer);
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.weak(format!("{evaluated} evaluations/s · {redrawn} redraws/s"))
                .on_hover_text("Both are 0 while nothing changes");
        });
    });
}

/// The drawer above the bottom bar; returns where it was drawn.
fn drawer_panel(
    ui: &mut Ui,
    drawer: Drawer,
    height: Option<f32>,
    output_log: &OutputLog,
    problems: &[Problem],
) -> egui::Rect {
    egui::Panel::bottom("drawer")
        .resizable(true)
        .default_size(height.unwrap_or(180.0))
        .show(ui, |ui| {
            // WHY: a panel is only painted as tall as its contents, and the main window is
            // transparent (for Vizlet windows), so a short drawer showed the desktop through
            // the rest and then shrank.
            ui.take_available_height();
            drawer_contents(ui, drawer, output_log, problems);
        })
        .response
        .rect
}

fn drawer_contents(ui: &mut Ui, drawer: Drawer, output_log: &OutputLog, problems: &[Problem]) {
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
            problem_lines(ui, problems);
        }
    }
}

/// What needs fixing in the Vizlets switched on.
fn problem_lines(ui: &mut Ui, problems: &[Problem]) {
    if problems.is_empty() {
        ui.weak("Nothing needs fixing in the Vizlets that are on.");
        return;
    }
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            for problem in problems {
                let place = match &problem.synapse {
                    Some(synapse) => format!("{} ▶ {synapse}", problem.vizlet),
                    None => problem.vizlet.clone(),
                };
                ui.horizontal_wrapped(|ui| {
                    ui.strong(place);
                    ui.colored_label(ui.visuals().error_fg_color, &problem.message);
                });
            }
        });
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
    use eframe::egui::{RawInput, Rect, pos2};

    use super::*;

    #[test]
    fn a_maximised_main_window_keeps_the_place_it_had_before() {
        let outer = Rect::from_min_max(pos2(100.0, 50.0), pos2(1100.0, 850.0));
        let inner = Rect::from_min_max(pos2(108.0, 80.0), pos2(1092.0, 842.0));
        let before = main_window(None, outer, inner, false);
        assert_eq!((before.x, before.y, before.width), (100.0, 50.0, 984.0));

        let screen = Rect::from_min_max(pos2(0.0, 0.0), pos2(2560.0, 1400.0));
        let maximized = main_window(Some(before), screen, screen, true);

        assert!(maximized.maximized);
        assert_eq!((maximized.x, maximized.width), (before.x, before.width));
    }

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
                heights.push((
                    drawer,
                    drawer_panel(ui, drawer, None, &output_log, &[]).height(),
                ));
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
