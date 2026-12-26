//! The main window: top bar, the current view, the drawer and the bottom bar
//! (`docs/ui-layout.md`). It repaints only on input or when something asks for it (D21).
//!
//! Edits made in the graph editor are kept in the library and handed to autosave. The library
//! holds in full only the Vizlets that are on or open in the Editor; the others are read when
//! they are needed (D77).
//!
//! It also keeps every shown Vizlet's window up to date. That happens in
//! [`eframe::App::logic`], which runs even while the main window is minimised; a window is
//! redrawn only when what it shows changed.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, Layout, RichText, Ui, ViewportCommand, ViewportId};
use starvizion_input::InputThread;
use starvizion_model::{
    Autosave, Database, DatabaseError, Item, Library, Loaded, SaveStatus, Vizlet, VizletId,
};
use tracing::Level;

use crate::card_pictures::CardPictures;
use crate::device_names::DeviceNames;
use crate::devices::Devices;
use crate::editor_tab::LeftPane;
use crate::editor_view::{EditorPart, PanelWidths};
use crate::folders::Folders;
use crate::fonts::SystemFonts;
use crate::graph_editor::GraphEditor;
use crate::input_sources::{self, InputSourcesState};
use crate::library_view::{LibraryAction, LibraryView};
use crate::output_log::OutputLog;
use crate::own_window::{MonitorsLink, OwnWindowsLink};
use crate::per_second::PerSecond;
use crate::problems::{self, InGraph};
use crate::runtime::{Problem, Runtime};
use crate::settings_dialog::SettingsDialog;
use crate::shell::{Drawer, RightTab, Shell, View};
use crate::signal_table::SignalTable;
use crate::storage::{self, Opened};
use crate::synapse_step::Readings;
use crate::ui_layout::{Layout as UiLayout, LayoutFile, MainWindow, Placement};
use crate::unplugged::{self, UnpluggedDevice};
use crate::vizlet_windows::{VizletWindows, WindowAction};
use crate::youtube_chat::YouTubeChat;
use crate::{editor_view, pin_names, theme, ui_layout};

pub struct StarVizionApp {
    shell: Shell,
    /// The input thread, or why it did not start. The editor works without controllers.
    input: Result<InputThread, String>,
    signals: SignalTable,
    /// The user's names for devices and Signals.
    names: DeviceNames,
    input_sources: InputSourcesState,
    /// The YouTube chat data source; connected only when the pilot asks.
    youtube: YouTubeChat,
    output_log: OutputLog,
    library: Library,
    /// What reads and saves, or why the database could not be opened. The editor works without.
    autosave: Result<Autosave, DatabaseError>,
    database_path: PathBuf,
    /// Why starting a new database did not work, while the user is asked about the old one.
    new_database_failed: Option<String>,
    /// The Vizlets asked for that did not come yet, or could not be read.
    asked: HashSet<VizletId>,
    /// To be opened in the Editor once it is loaded.
    to_open: Option<VizletId>,
    /// To be renamed once they are loaded.
    to_rename: HashMap<VizletId, String>,
    /// To be duplicated once they are loaded.
    to_duplicate: HashSet<VizletId>,
    /// What could not be read of the Vizlets in use.
    load_problems: HashMap<VizletId, Vec<Problem>>,
    name_problems: Vec<Problem>,
    graph_editor: GraphEditor,
    library_view: LibraryView,
    /// The still pictures on the Vizlets' cards.
    card_pictures: CardPictures,
    /// The last frame showed the LIBRARY: the pictures are taken as it opens.
    library_showed: bool,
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
    settings: SettingsDialog,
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
        folders: Folders,
        (layout_file, layout): (LayoutFile, UiLayout),
        (own_windows, monitors): (OwnWindowsLink, MonitorsLink),
    ) -> StarVizionApp {
        theme::shared_look(context);
        let settings = SettingsDialog::load(&folders);
        settings.settings().theme.apply(context);
        let repaint = context.clone();
        let input = InputThread::start(move || repaint.request_repaint()).map_err(|error| {
            // WHY: without controllers the editor still works; the error shows in the Signals
            // panel and the Output Log.
            tracing::error!(%error, "controller input is off");
            error.to_string()
        });
        let tabs: Vec<VizletId> = layout
            .tabs
            .iter()
            .flat_map(|tabs| tabs.iter_all_tabs().map(|(_, tab)| tab.vizlet()))
            .collect();
        let fonts = SystemFonts::search();
        let mut app = StarVizionApp {
            shell: layout.placement.shell.clone(),
            input,
            signals: SignalTable::default(),
            names: DeviceNames::default(),
            input_sources: InputSourcesState::default(),
            youtube: YouTubeChat::load(&folders),
            output_log,
            library: Library::default(),
            autosave: Err(DatabaseError::Failed("it is not open yet".to_owned())),
            database_path: folders.database(),
            new_database_failed: None,
            asked: HashSet::new(),
            to_open: None,
            to_rename: HashMap::new(),
            to_duplicate: HashSet::new(),
            load_problems: HashMap::new(),
            name_problems: Vec::new(),
            graph_editor: GraphEditor::default(),
            library_view: LibraryView::default(),
            card_pictures: CardPictures::start(context, Arc::clone(&fonts)),
            library_showed: false,
            windows: VizletWindows::new(own_windows, Arc::clone(&fonts)),
            fonts,
            runtime: Runtime::default(),
            started: Instant::now(),
            evaluations: PerSecond::default(),
            redraws: PerSecond::default(),
            main_window: layout.placement.window,
            panel_widths: PanelWidths {
                left: layout.placement.signals_width,
                right: layout.placement.right_width,
            },
            drawer_height: layout.placement.drawer_height,
            layout_file,
            settings,
            monitors: Some(monitors),
            library_revision: 0,
            pin_names_synced: None,
        };
        app.open_database(context, &tabs);
        if app.autosave.is_ok() {
            app.graph_editor = {
                let places = layout.placement.graph_places;
                GraphEditor::restore(layout.tabs, places, &app.library)
            };
        }
        app
    }

    /// Opens the database and takes in what is in it, `tabs` being the Vizlets open in the
    /// Editor. When it cannot be used, nothing is saved: the top bar says why, and a damaged one
    /// is asked about ([`StarVizionApp::ask_about_database`]).
    fn open_database(&mut self, context: &egui::Context, tabs: &[VizletId]) {
        match storage::open(context, &self.database_path, tabs) {
            Ok(opened) => {
                let Opened {
                    library,
                    autosave,
                    shown,
                    names,
                    problems,
                    name_problems,
                } = opened;
                self.library = library;
                self.autosave = Ok(autosave);
                self.windows.start_with(shown);
                self.names = DeviceNames::new(names);
                self.load_problems = problems;
                self.name_problems = name_problems;
                self.library_revision += 1;
                self.runtime.library_changed();
            }
            Err(error) => {
                tracing::error!(path = %self.database_path.display(), "{error}");
                self.autosave = Err(error);
            }
        }
    }

    /// Whether the database is there but cannot be used, so the user is asked what to do.
    fn database_unusable(&self) -> bool {
        matches!(
            self.autosave,
            Err(DatabaseError::Damaged(_) | DatabaseError::NewerVersion { .. })
        )
    }

    /// Asks what to do about a database that cannot be used. A new one is started only when the
    /// user says so, and the old one is renamed and kept.
    fn ask_about_database(&mut self, context: &egui::Context) {
        let Err(error) = &self.autosave else {
            return;
        };
        match database_question(context, error, self.new_database_failed.as_deref()) {
            None => {}
            Some(DatabaseAnswer::Quit) => context.send_viewport_cmd(ViewportCommand::Close),
            Some(DatabaseAnswer::StartNew) => match Database::set_aside(&self.database_path) {
                Ok(kept) => {
                    tracing::info!(kept = %kept.display(), "the old database was set aside");
                    self.new_database_failed = None;
                    self.open_database(context, &[]);
                }
                Err(error) => {
                    tracing::error!("{error}");
                    self.new_database_failed = Some(error.to_string());
                }
            },
        }
    }

    /// Reads the Vizlets that came into use, and forgets the parts of those no longer in use:
    /// only what is on, or open in the Editor, is in memory in full.
    fn keep_loaded(&mut self) {
        let Ok(autosave) = &self.autosave else {
            return;
        };
        let arrived: Vec<Loaded> = autosave.loaded().collect();
        for loaded in arrived {
            self.vizlet_loaded(loaded);
        }
        let in_use: HashSet<VizletId> = self
            .loaded_vizlets()
            .chain(self.to_open)
            .chain(self.to_rename.keys().copied())
            .chain(self.to_duplicate.iter().copied())
            .collect();
        self.asked.retain(|id| in_use.contains(id));
        self.load_problems.retain(|id, _| in_use.contains(id));
        let Ok(autosave) = &self.autosave else {
            return;
        };
        for &id in &in_use {
            let missing = self.library.vizlet(id).is_none() && self.library.has_vizlet(id);
            if missing && !self.load_problems.contains_key(&id) && self.asked.insert(id) {
                autosave.load(id);
            }
        }
        let unused: Vec<VizletId> = self
            .library
            .loaded_vizlets()
            .filter(|id| !in_use.contains(id))
            .collect();
        for id in unused {
            self.library.unload(id);
        }
    }

    /// A Vizlet was read: it goes into the library, and what waited for it is done.
    fn vizlet_loaded(&mut self, loaded: Loaded) {
        let Loaded { id, vizlet } = loaded;
        // WHY: asked for twice, as when switched off and on again quickly, it comes twice; the
        // second must not undo a change made since the first. One deleted meanwhile stays gone.
        if self.library.vizlet(id).is_some() || !self.library.has_vizlet(id) {
            return;
        }
        let name = storage::name_of(&self.library, id);
        let messages = match vizlet {
            Ok(read) => {
                self.library.load(read.vizlet);
                read.problems
            }
            Err(error) => vec![storage::not_read(&error)],
        };
        let problems = storage::problems_of(&name, storage::graph_of(&self.library, id), messages);
        if !problems.is_empty() {
            self.load_problems.insert(id, problems);
        }
        self.asked.remove(&id);
        self.library_revision += 1;
        self.runtime.library_changed();
        if self.to_open.take_if(|open| *open == id).is_some() {
            self.graph_editor.open(id, &self.library);
        }
        if let Some(name) = self.to_rename.remove(&id) {
            self.rename_vizlet(id, name);
        }
        if self.to_duplicate.remove(&id) {
            self.duplicate_vizlet(id);
        }
    }

    /// Opens a Vizlet in the Editor, now or as soon as it is loaded.
    fn open_in_editor(&mut self, id: VizletId) {
        self.shell.view = View::Editor;
        if self.library.vizlet(id).is_some() {
            self.graph_editor.open(id, &self.library);
        } else {
            self.to_open = Some(id);
        }
    }

    /// Goes to what a line in Problems is about: its Vizlet's tab, with the node selected and in
    /// view.
    fn show_in_graph(&mut self, place: InGraph) {
        self.open_in_editor(place.vizlet);
        if let Some(node) = place.node {
            self.graph_editor.show_node(place.vizlet, node);
        }
    }

    /// Hands which Vizlets are on, and the names of devices, over to be saved if they changed.
    fn save_shown_and_names(&mut self) {
        let shown = self.windows.take_shown_changed();
        let names = self.names.take_changed();
        let Ok(autosave) = &self.autosave else {
            return;
        };
        if let Some(shown) = shown {
            autosave.shown_changed(shown);
        }
        if let Some(names) = names {
            autosave.names_changed(names);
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
        self.names.devices_seen(&self.signals);
    }

    /// Takes in items changed in the library: the runtime picks them up, and autosave writes the
    /// Vizlets they are in. Without a database nothing is saved; the top bar says so.
    fn library_changed(&mut self, changed: Vec<Item>) {
        if changed.is_empty() {
            return;
        }
        self.library_revision += 1;
        self.runtime.library_changed();
        let Ok(autosave) = &self.autosave else {
            return;
        };
        let vizlets: HashSet<VizletId> = changed
            .iter()
            .filter_map(|item| self.library.vizlet_of(item))
            .collect();
        for id in vizlets {
            if let Some(vizlet) = self.library.whole_vizlet(id) {
                autosave.vizlet_changed(vizlet);
            }
        }
    }

    /// Deletes a Vizlet for good: its window closes, its tab closes, and it goes from the
    /// database with everything in it.
    fn delete_vizlet(&mut self, id: VizletId) {
        self.windows.set_shown(id, false);
        self.card_pictures.forget(id);
        self.graph_editor.close(id);
        if !self.library.remove_vizlet(id) {
            return;
        }
        tracing::info!("Vizlet deleted");
        self.library_revision += 1;
        self.runtime.library_changed();
        if let Ok(autosave) = &self.autosave {
            autosave.delete(id);
        }
    }

    /// Makes a new Vizlet and opens it in the Editor, its window on.
    fn create_vizlet(&mut self) {
        let created = self.graph_editor.create_vizlet(&mut self.library);
        self.library_changed(vec![created]);
        self.shell.view = View::Editor;
        self.show_created();
    }

    /// Switches the window of a Vizlet just made on.
    fn show_created(&mut self) {
        if let Some(created) = self.graph_editor.take_created() {
            self.windows.set_shown(created, true);
        }
    }

    /// Makes another Vizlet like this one, now or as soon as it is loaded: with its picture,
    /// switched off, and selected.
    fn duplicate_vizlet(&mut self, id: VizletId) {
        let Some(copy) = self.library.duplicate_vizlet(id) else {
            self.to_duplicate.insert(id);
            return;
        };
        tracing::info!(name = %copy.name, "Vizlet duplicated");
        let (new, window) = (copy.id(), copy.window.size);
        self.library_changed(vec![Item::Vizlet(copy)]);
        self.library_view.select(new);
        if let Some(picture) = self.runtime.picture(id) {
            self.card_pictures.take(new, picture, window);
        } else if let Ok(autosave) = &self.autosave {
            self.card_pictures.copy(id, new, autosave);
        }
    }

    /// Switches a Vizlet's window on or off. What it drew last stays on its card.
    fn switch(&mut self, id: VizletId, on: bool) {
        if !on {
            // WHY: before it is off, when the runtime drops what it draws.
            self.take_picture(id);
        }
        self.windows.set_shown(id, on);
    }

    /// Puts what a Vizlet draws now on its card, if it is on.
    fn take_picture(&mut self, id: VizletId) {
        let picture = self.runtime.picture(id);
        if let (Some(picture), Some(vizlet)) = (picture, self.library.vizlet(id)) {
            self.card_pictures.take(id, picture, vizlet.window.size);
        }
    }

    /// Puts what every Vizlet that is on draws now on its card.
    fn take_pictures(&mut self) {
        for id in self.windows.shown().to_vec() {
            self.take_picture(id);
        }
    }

    /// Gives each Vizlet that is on and has no picture its first one, once it has drawn.
    fn take_first_pictures(&mut self) {
        for id in self.windows.shown().to_vec() {
            if self.card_pictures.is_blank(id) {
                self.take_picture(id);
            }
        }
    }

    /// The top bar was used, `before` being the view until then. EDITOR opens the Vizlet selected
    /// in the LIBRARY; with none selected the Editor is as it was left.
    fn view_picked(&mut self, before: View) {
        if (before, self.shell.view) == (View::Library, View::Editor)
            && let Some(id) = self.library_view.selected(&self.library)
        {
            self.open_in_editor(id);
        }
    }

    /// The LIBRARY, and what was asked for in it.
    fn library(&mut self, ui: &mut Ui) {
        let autosave = self.autosave.as_ref().ok();
        let pictures = &mut self.card_pictures;
        let picture_of = &mut |id| pictures.of(id, autosave);
        let (library, windows) = (&self.library, &self.windows);
        match self.library_view.show(ui, library, windows, picture_of) {
            Some(LibraryAction::New) => self.create_vizlet(),
            Some(LibraryAction::Open(id)) => self.open_in_editor(id),
            Some(LibraryAction::Show(id, on)) => self.switch(id, on),
            Some(LibraryAction::Duplicate(id)) => self.duplicate_vizlet(id),
            Some(LibraryAction::Delete(id)) => self.delete_vizlet(id),
            Some(LibraryAction::Rename(id, name)) => self.rename_vizlet(id, name),
            None => {}
        }
    }

    /// Renames a Vizlet from the Library view, now or as soon as it is loaded: its open tab and
    /// its window take the name too.
    fn rename_vizlet(&mut self, id: VizletId, name: String) {
        let Some(mut vizlet) = self.library.vizlet(id).cloned() else {
            self.to_rename.insert(id, name);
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
                    self.open_in_editor(id);
                    context.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
                }
                WindowAction::Close => self.switch(id, false),
                WindowAction::ToggleLock | WindowAction::Moved(_) => {
                    self.change_window(id, action);
                }
            }
        }
    }

    /// A Vizlet's window was locked, unlocked or dragged: the change goes into the library, the
    /// open document's copy and the database.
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

    /// A Vizlet was changed outside the editor: the library, the open document and the database take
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

    /// Brings what the loaded Vizlets (a window or a tab) keep of their devices up to date (D64),
    /// names each wired input after its source, and renames what its formulas read to match (D43).
    /// Other Vizlets follow when they load.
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
        self.refresh_device_nodes(&loaded);
        let mut changed = Vec::new();
        for &id in &loaded {
            let Some(vizlet) = self.library.vizlet(id) else {
                continue;
            };
            let devices = Devices {
                names: &self.names,
                table: &self.signals,
                on_graph: &vizlet.graph.device_identities(),
            };
            for synapse in pin_names::sync(vizlet, &self.library, devices) {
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

    fn refresh_device_nodes(&mut self, loaded: &[VizletId]) {
        for &id in loaded {
            let Some(mut vizlet) = self.library.vizlet(id).cloned() else {
                continue;
            };
            let on_graph = vizlet.graph.device_identities();
            let devices = Devices {
                names: &self.names,
                table: &self.signals,
                on_graph: &on_graph,
            };
            if let Some(graph) = devices.refreshed(&vizlet.graph) {
                vizlet.graph = graph;
                self.vizlet_changed(vizlet);
            }
        }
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
        let mut selected_node_shown = false;
        let tab = self.graph_editor.focused_tab();
        let (shell, widths) = (&mut self.shell, &mut self.panel_widths);
        editor_view::show(ui, tab, shell, widths, |ui, part| match part {
            #[cfg(test)]
            EditorPart::Left(LeftPane::Test) => {}
            EditorPart::Left(LeftPane::InputSources) => {
                let devices = Devices {
                    names: &self.names,
                    table: &self.signals,
                    on_graph: &[],
                };
                let (state, youtube) = (&mut self.input_sources, &mut self.youtube);
                let clicked = input_sources::show(ui, state, devices, input_error, youtube);
                if let Some(device) = clicked {
                    self.graph_editor.select_device(&device, &self.signals);
                }
            }
            EditorPart::Centre => {
                let (signals, names) = (&self.signals, &mut self.names);
                let (library, fonts) = (&mut self.library, &self.fonts);
                changed.extend(self.graph_editor.show(ui, library, signals, names, fonts));
            }
            EditorPart::SelectedNode => {
                selected_node_shown = true;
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
        if !selected_node_shown {
            changed.extend(self.graph_editor.keep_typed_name(&mut self.library));
        }
        self.library_changed(changed);
        if open_window_tab {
            self.shell.right_tab = RightTab::VizletWindow;
        }
        self.show_created();
    }
}

impl StarVizionApp {
    /// Saves the window layout if anything in it moved: the main window, a panel, the view, the
    /// drawer, a tab (D46), or a graph's view (D61).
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
            signals_width: self.panel_widths.left,
            right_width: self.panel_widths.right,
            drawer_height: self.drawer_height,
            shell: self.shell.clone(),
            graph_places: self.graph_editor.places().clone(),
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

/// What the user wants done about a database that cannot be used.
enum DatabaseAnswer {
    StartNew,
    Quit,
}

/// The question about a database that cannot be used, `error` saying why; `failed` is why
/// starting a new one did not work the last time. `None` until the user answers.
fn database_question(
    context: &egui::Context,
    error: &DatabaseError,
    failed: Option<&str>,
) -> Option<DatabaseAnswer> {
    let mut answer = None;
    egui::Modal::new(egui::Id::unique("database_question")).show(context, |ui| {
        ui.set_max_width(420.0);
        ui.heading("StarVizion cannot open your Vizlets");
        ui.label(format!("The reason: {error}."));
        ui.add_space(4.0);
        ui.label(
            "You can start with a new, empty database. The old one is renamed and stays in the \
             same folder.",
        );
        if let Some(failed) = failed {
            ui.colored_label(ui.visuals().error_fg_color, failed);
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Start with a new one").clicked() {
                answer = Some(DatabaseAnswer::StartNew);
            }
            if ui.button("Quit").clicked() {
                answer = Some(DatabaseAnswer::Quit);
            }
        });
    });
    answer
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
        self.youtube.drain();
        self.window_actions(context);
        self.keep_loaded();
        self.save_shown_and_names();
        // WHY: egui runs the pass again when a layout asks for it; ticking the clock twice in one
        // frame would let the second run hide a `rising()` the first one saw.
        self.run_vizlets(context, context.current_pass_index() == 0);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let before = self.shell.view;
        egui::Panel::top("top_bar").show(ui, |ui| {
            if top_bar(ui, &mut self.shell, &self.autosave) {
                self.settings.open();
            }
        });
        self.view_picked(before);
        if self.shell.view == View::Library && !self.library_showed {
            self.take_pictures();
        }
        self.library_showed = self.shell.view == View::Library;
        self.card_pictures.update(self.autosave.as_ref().ok());
        self.graph_editor.moving_dashes = self.settings.settings().moving_dashes;
        let mut problems = self.runtime.problems(&self.library);
        problems.extend(self.load_problems.values().flatten().cloned());
        problems.extend(self.name_problems.iter().cloned());
        let on = self.windows.shown().iter();
        let on = on.filter_map(|&id| self.library.vizlet(id));
        let unplugged = unplugged::devices_of(on, &self.names, &self.signals);
        let rates = (self.evaluations.rate(), self.redraws.rate());
        egui::Panel::bottom("bottom_bar").show(ui, |ui| {
            bottom_bar(ui, &mut self.shell, problems.len() + unplugged.len(), rates)
        });
        if let Some(drawer) = self.shell.drawer() {
            let problems = (problems.as_slice(), unplugged.as_slice());
            let (rect, go_to) =
                drawer_panel(ui, drawer, self.drawer_height, &self.output_log, problems);
            self.drawer_height = Some(rect.height());
            if let Some(place) = go_to {
                self.show_in_graph(place);
            }
        }
        match self.shell.view {
            View::Library => self.library(ui),
            View::Editor => self.editor(ui),
        }
        if self.database_unusable() {
            // WHY: the layout is not saved meanwhile: without the Vizlets it has no tabs, and
            // the user may quit and mend the database.
            self.ask_about_database(ui.ctx());
        } else {
            self.settings.show(ui.ctx());
            self.save_layout(ui.ctx());
        }
        self.keep_loaded();
        self.save_shown_and_names();
        // WHY: a window switched on or an item edited this pass is drawn in its window now, not
        // on the next input.
        self.run_vizlets(ui.ctx(), false);
        self.take_first_pictures();
    }

    /// The pictures are taken once more, and saved with everything else as `autosave` is dropped.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.take_pictures();
        self.card_pictures.finish(self.autosave.as_ref().ok());
    }

    /// Fully transparent, so the Vizlet window shows only its layer. The main window's panels
    /// paint over all of it.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }
}

/// View switch on the left; save state, Undo/Redo and settings on the right. No menus, no Save
/// button: everything is saved as it changes (D24). Returns whether Settings was clicked.
fn top_bar(ui: &mut Ui, shell: &mut Shell, autosave: &Result<Autosave, DatabaseError>) -> bool {
    let mut settings = false;
    ui.horizontal(|ui| {
        ui.selectable_value(&mut shell.view, View::Library, "LIBRARY");
        ui.selectable_value(&mut shell.view, View::Editor, "EDITOR");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            settings = ui.button("⚙").on_hover_text("Settings").clicked();
            ui.add_enabled(false, egui::Button::new("↻"))
                .on_disabled_hover_text("Redo (Ctrl+Y)");
            ui.add_enabled(false, egui::Button::new("↺"))
                .on_disabled_hover_text("Undo (Ctrl+Z)");
            save_status(ui, autosave);
        });
    });
    settings
}

fn save_status(ui: &mut Ui, autosave: &Result<Autosave, DatabaseError>) {
    let status = match autosave {
        Ok(autosave) => autosave.status(),
        Err(error) => {
            ui.colored_label(ui.visuals().error_fg_color, "⚠ Not saving")
                .on_hover_text(error.to_string());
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
            ui.colored_label(ui.visuals().error_fg_color, "⚠ Not saved")
                .on_hover_text(failures.join("\n"));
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

/// The drawer above the bottom bar. Returns where it was drawn, and where to go if "Show in
/// graph" was clicked.
fn drawer_panel(
    ui: &mut Ui,
    drawer: Drawer,
    height: Option<f32>,
    output_log: &OutputLog,
    problems: (&[Problem], &[UnpluggedDevice]),
) -> (egui::Rect, Option<InGraph>) {
    let panel = egui::Panel::bottom("drawer")
        .resizable(true)
        .default_size(height.unwrap_or(180.0))
        .show(ui, |ui| {
            // WHY: a panel is only painted as tall as its contents, and the main window is
            // transparent (for Vizlet windows), so a short drawer showed the desktop through
            // the rest and then shrank.
            ui.take_available_height();
            drawer_contents(ui, drawer, output_log, problems)
        });
    (panel.response.rect, panel.inner)
}

fn drawer_contents(
    ui: &mut Ui,
    drawer: Drawer,
    output_log: &OutputLog,
    (problems, unplugged): (&[Problem], &[UnpluggedDevice]),
) -> Option<InGraph> {
    match drawer {
        Drawer::OutputLog => {
            ui.heading("Output Log");
            output_log_lines(ui, output_log);
            None
        }
        Drawer::Problems => {
            ui.heading("Problems");
            problems::show(ui, problems, unplugged)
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
        for drawer in [Drawer::OutputLog, Drawer::Problems, Drawer::OutputLog] {
            let mut output = context.run_ui(RawInput::default(), |ui| {
                let (rect, _) = drawer_panel(ui, drawer, None, &output_log, (&[], &[]));
                heights.push((drawer, rect.height()));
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
