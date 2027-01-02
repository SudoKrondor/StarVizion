//! The main window: top bar, the current view, the drawer and the bottom bar
//! (`docs/ui-layout.md`). It repaints only on input or when something asks for it (D21).
//!
//! Edits made in the graph editor are kept in the library and handed to autosave. The library
//! holds in full only the Vizlets that are on or open in the Editor; the others are read when
//! they are needed (D77).
//!
//! It also keeps the window of every Vizlet that is on up to date. That happens in
//! [`eframe::App::logic`], which runs even while the main window is minimised; a window is
//! redrawn only when what it shows changed.

mod holoframes;
mod put_back;
mod share;
mod user_library;
mod whole_holoframes;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Color32, Key, Layout, Modifiers, Pos2, Rect, RichText, Ui, ViewportCommand,
    ViewportId,
};
use egui_winit::winit::window::Window;
use starvizion_input::InputThread;
use starvizion_model::{
    Autosave, Database, DatabaseError, DeviceIdentity, HoloFrame, HoloFrameId, Item, ItemId,
    Library, Loaded, SaveStatus, UserLibrary, Vizlet, VizletId, WholeVizlet, WindowPosition,
    WindowSettings,
};
use tracing::Level;

use crate::backup_page::Now;
use crate::backups::BackupMaker;
use crate::card_pictures::{CardPictures, Shown};
use crate::colour_picker;
use crate::device_names::DeviceNames;
use crate::devices::Devices;
use crate::editor_tab::LeftPane;
use crate::editor_view::{EditorPart, PanelWidths};
use crate::exchange::{self, Exchange};
use crate::folders::Folders;
use crate::fonts::SystemFonts;
use crate::graph_editor::{GraphEditor, Templates};
use crate::history::{Doing, Gestures, History, Way};
use crate::input_sources::{self, InputSourcesState};
use crate::install_count::InstallCount;
use crate::library_panel::LibraryPanel;
use crate::library_view::{LibraryAction, LibraryView};
use crate::multiplier;
use crate::off_screen::{OffScreen, OffScreenLink};
use crate::output_log::OutputLog;
use crate::own_window::{MonitorsLink, OwnWindowsLink};
use crate::per_second::PerSecond;
use crate::plugins::{self, Plugins};
use crate::problems::{self, InGraph};
use crate::runtime::{Problem, Runtime};
use crate::settings_dialog::{Offered, SettingsAction, SettingsDialog};
use crate::shell::{Drawer, RightTab, Shell, View};
use crate::signal_table::SignalTable;
use crate::sounds::{self, Sounds};
use crate::storage::{self, Opened};
use crate::streams::Streams;
use crate::synapse_step::Readings;
use crate::ui_layout::{Layout as UiLayout, LayoutFile, MainWindow, Placement};
use crate::unplugged::{self, UnpluggedDevice};
use crate::update_notice::UpdateNotice;
use crate::updates::Updates;
use crate::vizlet_windows::{VizletWindows, WindowAction};
use user_library::ForSaved;
use whole_holoframes::ForWhole;

use crate::{editor_view, main_screen, new_vizlet_place, pin_names, templates, theme, ui_layout};

pub struct StarVizionApp {
    shell: Shell,
    /// The input thread, or why it did not start. The editor works without controllers.
    input: Result<InputThread, String>,
    signals: SignalTable,
    /// The user's names for devices and Signals.
    names: DeviceNames,
    input_sources: InputSourcesState,
    /// The plugins built in: YouTube and Twitch.
    streams: Streams,
    output_log: OutputLog,
    library: Library,
    /// What the user saved to use again.
    user_library: UserLibrary,
    /// What waits for something in the User Library to be read, in the order asked for.
    saved_waiting: Vec<(ItemId, ForSaved)>,
    /// What reads and saves, or why the database could not be opened. The editor works without.
    autosave: Result<Autosave, DatabaseError>,
    database_path: PathBuf,
    backups: BackupMaker,
    exchange: Exchange,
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
    /// To be saved to the User Library once they are loaded.
    to_save: HashSet<VizletId>,
    /// To be exported once they are loaded.
    to_export: HashSet<VizletId>,
    /// HoloFrames that something is to be done with once all their Vizlets are loaded.
    to_gather: Vec<(HoloFrameId, ForWhole)>,
    /// To be deleted once they are loaded, so that Undo has all of them.
    to_delete: HashSet<VizletId>,
    history: History,
    gestures: Gestures,
    /// The revision of the names the history has.
    names_in_history: u64,
    /// The deleted Vizlets that were on: one brought back is on again, unless it follows HoloFrames that are off.
    on_when_deleted: HashSet<VizletId>,
    /// What could not be read of the Vizlets in use.
    load_problems: HashMap<VizletId, Vec<Problem>>,
    name_problems: Vec<Problem>,
    graph_editor: GraphEditor,
    library_view: LibraryView,
    library_panel: LibraryPanel,
    /// The still pictures on the Vizlets' cards.
    card_pictures: CardPictures,
    /// What draws previews and cards with soft effects, and its thread.
    off_screen: Option<(OffScreen, JoinHandle<()>)>,
    /// The last frame showed the LIBRARY: the pictures are taken as it opens.
    library_showed: bool,
    /// The windows of the Vizlets switched on.
    windows: VizletWindows,
    /// The installed fonts a Text Engram can be drawn in, looked for at start.
    fonts: Arc<SystemFonts>,
    /// Evaluates the Vizlets that are on.
    runtime: Runtime,
    /// The sound files of the Vizlets in use, and Listen.
    sounds: Sounds,
    /// How the Vizlets were in use when the sounds were last looked at, and the library's revision then.
    sounds_seen: (HashSet<sounds::Use>, u64),
    started: Instant,
    /// Synapses evaluated and Vizlet windows redrawn, for the bottom bar.
    evaluations: PerSecond,
    redraws: PerSecond,
    /// Where the window layout is saved (D46).
    layout_file: LayoutFile,
    settings: SettingsDialog,
    update_notice: UpdateNotice,
    install_count: InstallCount,
    /// The main window's place and size when not maximised; kept while it is maximised, so it
    /// opens there again when un-maximised after a restart.
    main_window: Option<MainWindow>,
    /// The text size as egui had it on the last frame, 1 at the start.
    zoom: f32,
    /// Where the main window is, as egui says it, is in points of the text size there is now.
    is_window_measured: bool,
    panel_widths: PanelWidths,
    drawer_height: Option<f32>,
    /// The monitors, to move the main window onto one if it opened off screen; `None` once that
    /// was checked.
    monitors: Option<MonitorsLink>,
    main_window_link: MainWindowLink,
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

/// What the app shares with the event loop: the Vizlets' windows, the monitors and the OpenGL off screen,
/// `None` for none at all, as in a test.
type Links = (OwnWindowsLink, MonitorsLink, Option<OffScreenLink>);

/// The main window, to ask it for the main monitor.
///
/// WHY: weak, so eframe's window still goes when eframe is done with it. A test has none.
type MainWindowLink = Weak<Window>;

/// Who made a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    /// The user, so Undo takes it back.
    User,
    /// StarVizion, to follow something else; or a window that says where it is.
    Itself,
}

impl StarVizionApp {
    /// Starts reading controllers; each batch of input events asks `context` for a repaint.
    pub fn new(
        context: &egui::Context,
        output_log: OutputLog,
        folders: Folders,
        (layout_file, layout): (LayoutFile, UiLayout),
        (own_windows, monitors, off_screen): Links,
        main_window: MainWindowLink,
        updates: Updates,
    ) -> StarVizionApp {
        let repaint = context.clone();
        let input = InputThread::start(move || repaint.request_repaint()).map_err(|error| {
            // WHY: without controllers the editor still works; the error shows in the Signals
            // panel and the Output Log.
            tracing::error!(%error, "controller input is off");
            error.to_string()
        });
        let install_count = InstallCount::start(&folders);
        let layout = (layout_file, layout);
        let links = (own_windows, monitors, off_screen);
        StarVizionApp {
            main_window_link: main_window,
            update_notice: UpdateNotice::new(updates),
            install_count,
            ..StarVizionApp::with_input(context, input, output_log, folders, layout, links)
        }
    }

    fn with_input(
        context: &egui::Context,
        input: Result<InputThread, String>,
        output_log: OutputLog,
        folders: Folders,
        (layout_file, layout): (LayoutFile, UiLayout),
        (own_windows, monitors, off_screen): Links,
    ) -> StarVizionApp {
        theme::main_window_look(context);
        let settings = SettingsDialog::load(&folders);
        settings.settings().theme.apply(context);
        settings.settings().text_size.apply(context);
        colour_picker::set_palette(context, settings.settings().palette.clone());
        let tabs: Vec<VizletId> = layout
            .tabs
            .iter()
            .flat_map(|tabs| tabs.iter_all_tabs().filter_map(|(_, tab)| tab.vizlet()))
            .collect();
        let fonts = SystemFonts::search();
        let off_screen = off_screen.and_then(|link| {
            OffScreen::start(Arc::clone(&fonts), link)
                // WHY: only previews and cards go without their soft effects.
                .inspect_err(|error| tracing::error!(%error, "nothing is drawn off screen"))
                .ok()
        });
        let to_draw = off_screen
            .as_ref()
            .map(|(off_screen, _)| off_screen.clone());
        let streams = Streams::load(&folders);
        let library_panel = LibraryPanel::new(&streams.descriptions());
        let sounds = Sounds::start(context, folders.sounds());
        sounds.share(context);
        let mut app = StarVizionApp {
            shell: layout.placement.shell.clone(),
            input,
            signals: SignalTable::default(),
            names: DeviceNames::default(),
            input_sources: InputSourcesState::default(),
            streams,
            output_log,
            library: Library::default(),
            user_library: UserLibrary::default(),
            saved_waiting: Vec::new(),
            autosave: Err(DatabaseError::Failed("it is not open yet".to_owned())),
            database_path: folders.database(),
            backups: BackupMaker::start(context, &folders),
            exchange: Exchange::start(context, &folders),
            new_database_failed: None,
            asked: HashSet::new(),
            to_open: None,
            to_rename: HashMap::new(),
            to_duplicate: HashSet::new(),
            to_save: HashSet::new(),
            to_export: HashSet::new(),
            to_gather: Vec::new(),
            to_delete: HashSet::new(),
            history: History::default(),
            gestures: Gestures::default(),
            names_in_history: 0,
            on_when_deleted: HashSet::new(),
            load_problems: HashMap::new(),
            name_problems: Vec::new(),
            graph_editor: GraphEditor::default(),
            library_view: LibraryView::default(),
            library_panel,
            card_pictures: CardPictures::start(context, Arc::clone(&fonts), to_draw),
            off_screen,
            library_showed: false,
            windows: VizletWindows::new(own_windows, Arc::clone(&fonts)),
            fonts,
            runtime: Runtime::default(),
            sounds,
            sounds_seen: (HashSet::new(), 0),
            started: Instant::now(),
            evaluations: PerSecond::default(),
            redraws: PerSecond::default(),
            main_window: layout.placement.window,
            zoom: 1.0,
            is_window_measured: false,
            panel_widths: PanelWidths {
                left: layout.placement.signals_width,
                right: layout.placement.right_width,
            },
            drawer_height: layout.placement.drawer_height,
            layout_file,
            settings,
            update_notice: UpdateNotice::new(Updates::none()),
            install_count: InstallCount::none(),
            monitors: Some(monitors),
            main_window_link: MainWindowLink::new(),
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
        app.graph_editor.off_screen = (app.off_screen.as_ref()).map(|(to_draw, _)| to_draw.clone());
        app
    }

    /// Opens the database and takes in what is in it, `tabs` being the Vizlets open in the
    /// Editor. When it cannot be used, nothing is saved: the top bar says why, and a damaged one
    /// is asked about ([`StarVizionApp::ask_about_database`]).
    fn open_database(&mut self, context: &egui::Context, tabs: &[VizletId]) {
        let paths = (self.database_path.as_path(), self.sounds.folder());
        match storage::open(context, paths, tabs) {
            Ok(opened) => {
                let Opened {
                    library,
                    saved,
                    templates,
                    autosave,
                    on,
                    names,
                    problems,
                    name_problems,
                } = opened;
                self.library = library;
                self.user_library = saved;
                self.library_panel.set_whole_templates(templates);
                self.autosave = Ok(autosave);
                self.backups.started(self.settings.settings().backups_kept);
                self.windows.start_with(on);
                self.names = DeviceNames::new(names);
                self.load_problems = problems;
                self.name_problems = name_problems;
                self.history = History::default();
                for id in self.library.loaded_vizlets() {
                    if let Some(whole) = self.library.whole_vizlet(id) {
                        self.history.seen(whole);
                    }
                }
                self.history.names_seen(self.names.all().to_vec());
                self.names_in_history = self.names.revision();
                self.library_revision += 1;
                self.runtime.library_changed();
            }
            Err(error) => {
                tracing::error!(path = %self.database_path.display(), "{error}");
                self.autosave = Err(error);
            }
        }
    }

    /// Whether there is anything for a backup: a Vizlet, a HoloFrame, something in the User Library or a name for
    /// a device.
    fn has_something_of_the_users(&self) -> bool {
        let mut devices = self.names.all().iter();
        self.library.vizlet_names().next().is_some()
            || self.library.holoframes().next().is_some()
            || !self.user_library.saved().is_empty()
            || devices.any(|device| !device.name.is_empty() || !device.signals.is_empty())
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
        self.take_saved();
        self.take_gathered();
        let to_gather = self.to_gather.iter();
        let to_gather = to_gather.filter_map(|&(id, _)| self.library.holoframe(id));
        let in_use: HashSet<VizletId> = self
            .loaded_vizlets()
            .chain(self.to_open)
            .chain(self.to_rename.keys().copied())
            .chain(self.to_duplicate.iter().copied())
            .chain(self.to_save.iter().copied())
            .chain(self.to_export.iter().copied())
            .chain(to_gather.flat_map(HoloFrame::vizlets))
            .chain(self.to_delete.iter().copied())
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

    /// Puts the sound files chosen on their Engrams, and has the files of the Vizlets in use read: those not
    /// known yet, and once more those of a Vizlet just switched on or opened (Krondor, 2026-12-29).
    fn keep_sounds(&mut self) {
        for (id, file) in self.sounds.take_chosen() {
            // WHY: its Vizlet may be closed, or it may be another shape, by the time a file is chosen.
            let engram = self.library.engram(id).filter(|engram| !engram.is_drawn());
            let Some(mut engram) = engram.cloned() else {
                continue;
            };
            engram.set_sound_file(file);
            self.library.insert_engram(engram.clone());
            self.gestures.single();
            self.library_changed(vec![Item::Engram(engram)], By::User);
        }
        let on = self.windows.switched_on().iter().map(|&id| (id, true));
        let open = self.graph_editor.open_vizlets().map(|id| (id, false));
        let uses: HashSet<sounds::Use> = on
            .chain(open)
            .filter(|&(id, _)| self.library.vizlet(id).is_some())
            .collect();
        if (&uses, self.library_revision) == (&self.sounds_seen.0, self.sounds_seen.1) {
            return;
        }
        let files_of = |&(id, _): &sounds::Use| sounds::files_of(&self.library, id);
        let files = uses.iter().flat_map(files_of).collect();
        let again = uses.difference(&self.sounds_seen.0);
        let again = again.flat_map(files_of).collect();
        self.sounds.keep_only(&files, &again);
        self.sounds_seen = (uses, self.library_revision);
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
        if let Some(whole) = self.library.whole_vizlet(id) {
            self.history.seen(whole);
        }
        self.library_revision += 1;
        self.runtime.library_changed();
        if self.to_open.take_if(|open| *open == id).is_some() {
            self.graph_editor.open(id, &self.library);
        }
        // WHY: asked for a while ago, so not part of what the user is doing now.
        if let Some(name) = self.to_rename.remove(&id) {
            self.gestures.single();
            self.rename_vizlet(id, name);
        }
        if self.to_duplicate.remove(&id) {
            self.gestures.single();
            self.duplicate_vizlet(id);
        }
        if self.to_save.remove(&id) {
            self.gestures.single();
            self.save_vizlet(id);
        }
        if self.to_export.remove(&id) {
            self.export_vizlet(id);
        }
        if self.to_delete.remove(&id) {
            self.gestures.single();
            self.delete_vizlet(id);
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

    /// Hands which Vizlets and HoloFrames are on, and the names of devices, over to be saved if they changed.
    fn save_shown_and_names(&mut self) {
        let on = self.windows.take_on_changed();
        let names = self.names.take_changed();
        let Ok(autosave) = &self.autosave else {
            return;
        };
        if let Some(on) = on {
            autosave.switched_on_changed(on);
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
        self.names_changed(By::Itself);
    }

    /// Takes the names of devices into the history, if they changed.
    fn names_changed(&mut self, by: By) {
        if self.names_in_history == self.names.revision() {
            return;
        }
        self.names_in_history = self.names.revision();
        let names = self.names.all().to_vec();
        match by {
            By::User => self.history.names_changed(names, self.gestures.now()),
            By::Itself => self.history.names_seen(names),
        }
    }

    /// Takes in items changed in the library: the runtime picks them up, the history keeps what
    /// the user did, and autosave writes the Vizlets they are in. Without a database nothing is
    /// saved; the top bar says so.
    fn library_changed(&mut self, changed: Vec<Item>, by: By) {
        if changed.is_empty() {
            return;
        }
        self.library_revision += 1;
        self.runtime.library_changed();
        let vizlets: HashSet<VizletId> = changed
            .iter()
            .filter_map(|item| self.library.vizlet_of(item))
            .collect();
        for id in vizlets {
            let Some(mut whole) = self.library.whole_vizlet(id) else {
                continue;
            };
            // WHY: here, so that every way to rename an Engram or to plug one in is followed, and in
            // the same step of Undo.
            let before = self.history.known(id);
            let follow = before.map(|before| multiplier::follow_names(before, &whole));
            for synapse in follow.unwrap_or_default() {
                let mut old = whole.synapses.iter_mut();
                if let Some(old) = old.find(|old| old.id() == synapse.id()) {
                    old.clone_from(&synapse);
                }
                self.library.insert_synapse(synapse);
            }
            if let Ok(autosave) = &self.autosave {
                autosave.vizlet_changed(whole.clone());
            }
            match by {
                By::User => {
                    let gesture = self.gestures.now();
                    self.history.changed(id, Some(whole), gesture);
                }
                By::Itself => self.history.seen(whole),
            }
        }
    }

    /// Deletes a Vizlet, also out of its HoloFrames, now or as soon as it is loaded. One that cannot be read is
    /// deleted too, and Undo cannot bring that one back.
    fn delete_vizlet(&mut self, id: VizletId) {
        let loaded = self.library.vizlet(id).is_some();
        let can_load = self.autosave.is_ok()
            && self.library.has_vizlet(id)
            && !self.load_problems.contains_key(&id);
        if !loaded && can_load {
            self.to_delete.insert(id);
            return;
        }
        self.remove_vizlet(id);
        self.leave_holoframes(id, loaded);
        tracing::info!("Vizlet deleted");
        if loaded {
            self.history.changed(id, None, self.gestures.now());
        }
    }

    /// Takes a Vizlet away: its window closes, its tab closes, and it goes from the database with
    /// everything in it.
    fn remove_vizlet(&mut self, id: VizletId) {
        if self.windows.is_on(id) {
            self.on_when_deleted.insert(id);
        }
        self.switch_window(id, false);
        let autosave = self.autosave.as_ref().ok();
        self.card_pictures.deleted(id, autosave);
        self.graph_editor.close(id);
        if !self.library.remove_vizlet(id) {
            return;
        }
        self.library_revision += 1;
        self.runtime.library_changed();
        if let Some(autosave) = autosave {
            autosave.delete(id);
        }
    }

    /// Undo or Redo: what the step changed is as it was before it, or after it, and is saved like
    /// any other change.
    fn go(&mut self, way: Way) {
        let Some(restored) = self.history.go(way) else {
            return;
        };
        tracing::info!("{}", if way == Way::Undo { "undone" } else { "redone" });
        self.forget_shared();
        if let Some(names) = restored.names {
            self.names.put_back(names);
            self.names_changed(By::Itself);
        }
        for (id, saved) in restored.saved {
            self.put_back_saved(id, saved);
        }
        for (id, vizlet) in restored.vizlets {
            match vizlet {
                Some(vizlet) => self.put_back(vizlet),
                None => self.remove_vizlet(id),
            }
        }
        // WHY: after the Vizlets, so one brought back is there to be in them.
        for (id, holoframe) in restored.holoframes {
            self.put_back_holoframe(id, holoframe);
        }
        self.follow_holoframes();
    }

    /// Puts a Vizlet back as it was, or brings back a deleted one: on, if it was on. Its tab comes
    /// forward if it is open, so the change is seen.
    fn put_back(&mut self, whole: WholeVizlet) {
        let id = whole.vizlet.id();
        let was_deleted = !self.library.has_vizlet(id);
        self.library.remove_vizlet(id);
        self.library.load(whole.clone());
        self.library_revision += 1;
        self.runtime.library_changed();
        self.graph_editor.vizlet_changed(&whole.vizlet);
        self.graph_editor.bring_forward(id);
        if let Ok(autosave) = &self.autosave {
            autosave.vizlet_changed(whole);
        }
        if was_deleted {
            self.card_pictures.restored(id, self.autosave.as_ref().ok());
            self.library_view.select(id);
            if self.on_when_deleted.remove(&id) {
                self.windows.switch(id, true);
            }
        }
    }

    /// Which way the keys pressed go: Ctrl+Z, and Ctrl+Y or Ctrl+Shift+Z.
    fn undo_keys(&self, context: &egui::Context) -> Option<Way> {
        // WHY: in a text field they undo the typing there. During a drag, or while a question is
        // open, what they would change is not what the user is looking at.
        let busy = context.text_edit_focused()
            || context.memory(|memory| memory.top_modal_layer().is_some())
            || context.input(|input| input.pointer.any_down());
        if busy {
            return None;
        }
        context.input_mut(|input| {
            // WHY: the one with Shift first, or Ctrl+Z would take it.
            if input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                || input.consume_key(Modifiers::COMMAND, Key::Y)
            {
                Some(Way::Redo)
            } else if input.consume_key(Modifiers::COMMAND, Key::Z) {
                Some(Way::Undo)
            } else {
                None
            }
        })
    }

    /// Makes a new Vizlet and opens it in the Editor, its window on.
    fn create_vizlet(&mut self) {
        let new = Rect::from_min_size(Pos2::ZERO, new_vizlet_place::NEW_SIZE);
        let at = self.places_of_new_windows(&[new])[0];
        let created = self.graph_editor.create_vizlet(&mut self.library, at);
        let id = created.id();
        self.library_changed(vec![Item::Vizlet(created)], By::User);
        self.shell.view = View::Editor;
        self.windows.switch(id, true);
    }

    /// Where the window of a new Vizlet opens: at the top right of the main monitor, clear of the new ones that are
    /// still there (D90).
    fn place_of_new_window(&self, window: &WindowSettings) -> WindowPosition {
        self.places_of_new_windows(&[new_vizlet_place::area(window)])[0]
    }

    /// The same for each of `windows`, which stay as they stand to each other if they fit there (D113).
    fn places_of_new_windows(&self, windows: &[Rect]) -> Vec<WindowPosition> {
        let window = self.main_window_link.upgrade();
        let screen = window.and_then(|window| main_screen::free_area(&window));
        let shown = self.windows.switched_on().iter();
        let taken = shown.filter_map(|&id| {
            let window = &self.library.vizlet(id)?.window;
            Some(new_vizlet_place::area(window))
        });
        new_vizlet_place::place_together(screen, windows, &taken.collect::<Vec<_>>())
    }

    /// Makes another Vizlet like this one, now or as soon as it is loaded: with its picture,
    /// switched off, and selected.
    fn duplicate_vizlet(&mut self, id: VizletId) {
        let Some(copy) = self.library.duplicate_vizlet(id) else {
            self.to_duplicate.insert(id);
            return;
        };
        tracing::info!(name = %copy.name, "Vizlet duplicated");
        let new = copy.id();
        self.library_changed(vec![Item::Vizlet(copy)], By::User);
        self.library_view.select(new);
        self.picture_for_copy(id, new);
    }

    /// Gives `new`, a copy just made of the loaded Vizlet `id`, a picture of what that one draws now, or the one on
    /// its card if it is off.
    fn picture_for_copy(&mut self, id: VizletId, new: VizletId) {
        let picture = self.runtime.picture(id);
        if let (Some(picture), Some(vizlet)) = (picture, self.library.vizlet(id)) {
            self.card_pictures.take(new, picture, vizlet.window.size);
        } else if let Ok(autosave) = &self.autosave {
            self.card_pictures.copy(id, new, autosave);
        }
    }

    /// Switches a Vizlet's window on or off for the user. One that follows its HoloFrames stays as they are (D125).
    fn switch(&mut self, id: VizletId, on: bool) {
        // WHY: here and not only on the buttons, as Alt+F4 in its window comes here too.
        if !self.library.follows_holoframes(id) {
            self.switch_window(id, on);
        }
    }

    /// Switches a Vizlet's window on or off. What it drew last stays on its card.
    fn switch_window(&mut self, id: VizletId, on: bool) {
        if !on {
            // WHY: before it is off, when the runtime drops what it draws.
            self.take_picture(id);
        }
        self.windows.switch(id, on);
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
        for id in self.windows.switched_on().to_vec() {
            self.take_picture(id);
        }
    }

    /// Gives each Vizlet that is on and has no picture its first one, once it has drawn.
    fn take_first_pictures(&mut self) {
        for id in self.windows.switched_on().to_vec() {
            if self.card_pictures.is_blank(id) {
                self.take_picture(id);
            }
        }
    }

    /// Gives each template whose card is in view and has no picture its first one, of what it draws with examples.
    fn take_template_pictures(&mut self) {
        for template in self.library_panel.whole_templates() {
            for (place, id) in template.saved.pictured().into_iter().enumerate() {
                if self.card_pictures.is_blank(id)
                    && let Some((picture, window)) = templates::picture(&template.saved, place)
                {
                    self.card_pictures.take(id, &picture, window);
                }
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
        let picture_of = &mut |shown: Shown<'_>| pictures.shown(shown, autosave);
        let (library, windows) = (&self.library, &self.windows);
        let panel = (&mut self.library_panel, &self.user_library);
        let view = &mut self.library_view;
        match view.show(ui, library, windows, panel, picture_of) {
            Some(LibraryAction::New) => self.create_vizlet(),
            Some(LibraryAction::Open(id)) => self.open_in_editor(id),
            Some(LibraryAction::Switch(id, on)) => self.switch(id, on),
            Some(LibraryAction::Duplicate(id)) => self.duplicate_vizlet(id),
            Some(LibraryAction::Delete(id)) => self.delete_vizlet(id),
            Some(LibraryAction::Rename(id, name)) => self.rename_vizlet(id, name),
            Some(LibraryAction::Save(id)) => self.save_vizlet(id),
            Some(LibraryAction::Export(id)) => self.export_vizlet(id),
            Some(LibraryAction::Import) => self.exchange.choose_files(exchange::Place::Vizlets),
            Some(LibraryAction::Panel(action)) => self.panel_action(action),
            Some(LibraryAction::Dropped(card, column)) => self.dropped_on(&card, column),
            Some(LibraryAction::HoloFrame(action)) => self.holoframe_action(action),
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
        self.vizlet_changed(vizlet, By::User);
    }

    /// Evaluates what changed in the Vizlets that are on and hands their windows what to draw. `tick`
    /// is true once per frame.
    fn run_vizlets(&mut self, context: &egui::Context, tick: bool) {
        let now = self.started.elapsed().as_secs_f64();
        let on = self.windows.switched_on();
        for &id in on {
            self.runtime.lines_go_by(id, self.windows.lines_go_by(id));
        }
        let streams = self.streams.now();
        let list = streams.plugins();
        let plugins = Plugins::new(&list);
        let readings = Readings {
            signals: &self.signals,
            plugins,
            tried: None,
        };
        let evaluated = self.runtime.update(on, &self.library, readings, now, tick);
        let settings = self.settings.settings();
        self.sounds.set_volume(settings.volume, settings.is_muted);
        let redrawn = self
            .windows
            .update(context, &self.library, &self.runtime, plugins);
        let visible = self.windows.visible();
        self.sounds.follow(visible);
        for (id, audio) in self.runtime.sounds_due(plugins) {
            if let Some(&visible) = visible.get(&id) {
                self.sounds.play(id, visible, &audio);
            }
        }
        let evaluated = evaluated + self.graph_editor.take_evaluated();
        self.evaluations.add(evaluated, now);
        self.redraws.add(redrawn, now);
        if self.runtime.ticks(plugins) {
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
        let by = match action {
            WindowAction::ToggleLock => {
                window.locked = !window.locked;
                self.gestures.single();
                By::User
            }
            // WHY: a window also says where it is when Undo moved it, or the system did. As a
            // step, that would leave nothing to redo.
            WindowAction::Moved(position) if position != window.position => {
                window.position = position;
                By::Itself
            }
            WindowAction::Moved(_) | WindowAction::Edit | WindowAction::Close => return,
        };
        self.vizlet_changed(vizlet, by);
    }

    /// A Vizlet was changed outside the editor: the library, the open document and the database take
    /// the change.
    fn vizlet_changed(&mut self, vizlet: Vizlet, by: By) {
        self.graph_editor.vizlet_changed(&vizlet);
        self.library.insert_vizlet(vizlet.clone());
        self.library_changed(vec![Item::Vizlet(vizlet)], by);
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
            self.vizlet_changed(vizlet, By::Itself);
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
        self.refresh_plugin_nodes(&loaded);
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
            self.library_changed(changed, By::Itself);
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
                self.vizlet_changed(vizlet, By::Itself);
            }
        }
    }

    /// Gives the plugins' nodes of the loaded Vizlets a piece for each trigger they have none for (D104).
    fn refresh_plugin_nodes(&mut self, loaded: &[VizletId]) {
        for &id in loaded {
            let Some(vizlet) = self.library.vizlet(id) else {
                continue;
            };
            let streams = self.streams.now();
            let list = streams.plugins();
            if let Some(graph) = plugins::with_triggers(&vizlet.graph, Plugins::new(&list)) {
                let mut vizlet = vizlet.clone();
                vizlet.graph = graph;
                self.vizlet_changed(vizlet, By::Itself);
            }
        }
    }

    /// The Vizlets loaded: shown in a window or open in a tab. A Vizlet both shown and open
    /// comes twice.
    fn loaded_vizlets(&self) -> impl Iterator<Item = VizletId> + '_ {
        let shown = self.windows.switched_on().iter().copied();
        shown.chain(self.graph_editor.open_vizlets())
    }

    /// The Editor view. Its right panel edits the node selected in the open Vizlet.
    fn editor(&mut self, ui: &mut Ui) {
        let input_error = self.input.as_ref().err().map(String::as_str);
        let mut open_window_tab = false;
        let mut changed = Vec::new();
        let mut selected_node_shown = false;
        let (mut save, mut in_panel) = (None, None);
        let tab = self.graph_editor.focused_tab();
        let (shell, widths) = (&mut self.shell, &mut self.panel_widths);
        editor_view::show(ui, tab, shell, widths, |ui, part| match part {
            EditorPart::Left(LeftPane::Shapes) => {
                if input_sources::line_above_shapes(ui, &mut self.input_sources) {
                    let sources = (&self.names, &self.signals, &mut self.streams);
                    // WHY: there is no graph on this tab to select a device's node on.
                    input_sources(ui, &mut self.input_sources, sources, input_error);
                }
                ui.separator();
                let streams = self.streams.now();
                let list = streams.plugins();
                let parts = (&*self.fonts, Plugins::new(&list));
                changed.extend(self.graph_editor.shapes(ui, &mut self.library, parts));
            }
            EditorPart::Left(LeftPane::Attached) => {
                if input_sources::line_above_shapes(ui, &mut self.input_sources) {
                    let sources = (&self.names, &self.signals, &mut self.streams);
                    signals_to_drag(ui, &mut self.input_sources, sources, input_error);
                }
                ui.separator();
                let of_devices = (&self.signals, &mut self.names);
                let fonts = &self.fonts;
                let streams = self.streams.now();
                let list = streams.plugins();
                let parts = (&**fonts, Plugins::new(&list), &self.runtime);
                let library = &mut self.library;
                changed.extend(self.graph_editor.attached(ui, library, of_devices, parts));
            }
            EditorPart::Left(LeftPane::HoloFrame) => {
                let autosave = self.autosave.as_ref().ok();
                let pictures = &mut self.card_pictures;
                let picture_of = &mut |shown: Shown<'_>| pictures.shown(shown, autosave);
                let streams = self.streams.now();
                let list = streams.plugins();
                let with = (&self.library, Plugins::new(&list));
                self.graph_editor.holoframe_pane(ui, with, picture_of);
            }
            EditorPart::Left(LeftPane::InputSources) => {
                let sources = (&self.names, &self.signals, &mut self.streams);
                let clicked = input_sources(ui, &mut self.input_sources, sources, input_error);
                if let Some(device) = clicked {
                    self.graph_editor.select_device(&device, &self.signals);
                }
            }
            EditorPart::Centre => {
                let (signals, names) = (&self.signals, &mut self.names);
                let (library, fonts) = (&mut self.library, &self.fonts);
                let streams = self.streams.now();
                let list = streams.plugins();
                let editor = (&**fonts, Plugins::new(&list), &self.runtime);
                let autosave = self.autosave.as_ref().ok();
                let pictures = &mut self.card_pictures;
                let templates = Templates {
                    vizlets: self.library_panel.template_vizlets(),
                    picture_of: &mut |shown| pictures.shown(shown, autosave),
                };
                let cards = (templates, &self.windows);
                let made = (self.graph_editor).show(ui, library, signals, names, editor, cards);
                changed.extend(made);
            }
            EditorPart::Library => {
                let autosave = self.autosave.as_ref().ok();
                let pictures = &mut self.card_pictures;
                let picture_of = &mut |shown: Shown<'_>| pictures.shown(shown, autosave);
                in_panel = self.library_panel.show(ui, &self.user_library, picture_of);
            }
            EditorPart::SelectedNode => {
                selected_node_shown = true;
                let streams = self.streams.now();
                let list = streams.plugins();
                let edits = self.graph_editor.selected_node(
                    ui,
                    &mut self.library,
                    &self.signals,
                    &mut self.names,
                    (&self.fonts, Plugins::new(&list)),
                );
                changed.extend(edits.items);
                open_window_tab |= edits.open_window_tab;
                save = edits.save;
            }
            EditorPart::VizletWindow => {
                let windows = &self.windows;
                let readout = |id| windows.readout(id);
                let library = &mut self.library;
                let streams = self.streams.now();
                let list = streams.plugins();
                let plugins = Plugins::new(&list);
                changed.extend((self.graph_editor).vizlet_window(ui, library, plugins, &readout));
            }
        });
        if !selected_node_shown {
            changed.extend(self.graph_editor.keep_typed_name(&mut self.library));
        }
        self.library_changed(changed, By::User);
        self.names_changed(By::User);
        let to_try = self.graph_editor.take_try_asked();
        if let Some(vizlet) = to_try.and_then(|id| self.library.vizlet(id)) {
            self.windows.try_transition(vizlet, Instant::now());
        }
        if let Some((id, on)) = self.graph_editor.take_turn_asked() {
            self.switch(id, on);
        }
        for action in self.graph_editor.take_holoframe_actions() {
            self.holoframe_action(action);
        }
        if open_window_tab {
            self.shell.right_tab = RightTab::VizletWindow;
        }
        if self.graph_editor.take_new_vizlet_asked() {
            self.create_vizlet();
        }
        if let Some(template) = self.graph_editor.take_template_picked() {
            self.use_template(template);
        }
        if let Some(asked) = save.or_else(|| self.graph_editor.take_save_asked()) {
            self.save_from_graph(asked);
        }
        if let Some(action) = in_panel {
            self.panel_action(action);
        }
        if let Some(dropped) = self.graph_editor.take_dropped_card() {
            self.use_in_editor(&dropped.card, dropped.at);
        }
    }
}

/// Input sources: the devices, and the plugins StarVizion has. Returns the device clicked.
fn input_sources(
    ui: &mut Ui,
    state: &mut InputSourcesState,
    (names, table, streams): (&DeviceNames, &SignalTable, &mut Streams),
    input_error: Option<&str>,
) -> Option<DeviceIdentity> {
    let devices = Devices {
        names,
        table,
        on_graph: &[],
    };
    let mut plugins = streams.controls();
    let clicked = input_sources::show(ui, state, devices, input_error, &mut plugins);
    streams.mix();
    clicked
}

/// Input sources on a Synapse's tab, with the Signals of the device clicked.
fn signals_to_drag(
    ui: &mut Ui,
    state: &mut InputSourcesState,
    (names, table, streams): (&DeviceNames, &SignalTable, &mut Streams),
    input_error: Option<&str>,
) {
    let devices = Devices {
        names,
        table,
        on_graph: &[],
    };
    let mut plugins = streams.controls();
    input_sources::show_with_signals(ui, state, devices, input_error, &mut plugins);
    streams.mix();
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
            && self.is_window_measured
        {
            // WHY: the window opens before the text size counts, so its place is kept in points of 100%. Otherwise it
            // would open smaller after every restart.
            let (outer, inner) = (outer * self.zoom, inner * self.zoom);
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

    /// Looks for a new version as the user wants it, and ends StarVizion once one has to take its place. Ending saves
    /// what waits, and the Vizlets that are on now are on again in the new one.
    fn update_itself(&mut self, context: &egui::Context) {
        let look = self.settings.settings().look();
        if self
            .update_notice
            .follow(look, unsaved(&self.autosave).is_none())
        {
            context.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
        }
    }

    /// Notes whether the main window was measured with the text size there is now.
    ///
    /// WHY: egui takes in a new one at the start of a frame, after the window was measured with the one before.
    fn follow_zoom(&mut self, context: &egui::Context) {
        // WHY: egui may run the pass again, with the window measured as in the first.
        if context.current_pass_index() != 0 {
            return;
        }
        let zoom = context.zoom_factor();
        self.is_window_measured = zoom == self.zoom;
        self.zoom = zoom;
        if !self.is_window_measured {
            context.request_repaint();
        }
    }

    /// Moves the main window onto a monitor if it opened where none is: its saved place was on
    /// a monitor since unplugged, or on a dock since left (D46). Checked once, on the first frame
    /// that knows where the window is.
    fn keep_on_screen(&mut self, context: &egui::Context) {
        if !self.is_window_measured {
            return;
        }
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
        self.follow_zoom(context);
        self.keep_on_screen(context);
        self.drain_input();
        self.save_serials();
        self.sync_pin_names();
        self.streams.drain();
        self.window_actions(context);
        self.put_back_from_backup(context);
        self.take_exchanged();
        self.keep_loaded();
        self.keep_sounds();
        self.save_shown_and_names();
        self.update_itself(context);
        (self.install_count).follow(self.settings.settings().count_installation);
        // WHY: egui runs the pass again when a layout asks for it; ticking the clock twice in one
        // frame would let the second run hide a `rising()` the first one saw.
        self.run_vizlets(context, context.current_pass_index() == 0);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        // WHY: egui may run the pass again; one press would then count as two.
        if ui.ctx().current_pass_index() == 0 {
            self.gestures.frame(doing(ui.ctx()));
        }
        self.files_dropped(ui.ctx());
        self.settings.text_size_keys(ui.ctx());
        let before = self.shell.view;
        let keys = self.undo_keys(ui.ctx());
        let clicked = egui::Panel::top("top_bar")
            .show(ui, |ui| {
                let is_muted = self.settings.settings().is_muted;
                let notice = &mut self.update_notice;
                let history = &self.history;
                top_bar(
                    ui,
                    &mut self.shell,
                    &self.autosave,
                    history,
                    is_muted,
                    notice,
                )
            })
            .inner;
        self.update_notice.what_is_new(ui);
        match clicked {
            Some(TopBarAction::Settings) => {
                self.settings.open();
                self.backups.look();
            }
            Some(TopBarAction::Mute) => self.settings.toggle_mute(),
            Some(TopBarAction::Go(way)) => self.go(way),
            None => {}
        }
        if let Some(way) = keys {
            self.go(way);
        }
        self.view_picked(before);
        if self.shell.view == View::Library && !self.library_showed {
            self.take_pictures();
        }
        self.library_showed = self.shell.view == View::Library;
        self.card_pictures.update(self.autosave.as_ref().ok());
        self.graph_editor.moving_dashes = self.settings.settings().moving_dashes;
        let mut problems = self.runtime.problems(&self.library);
        let mut in_use: Vec<VizletId> = self.windows.switched_on().to_vec();
        let open = self.graph_editor.open_vizlets();
        in_use.extend(open.filter(|id| !self.windows.is_on(*id)));
        problems.extend(self.sounds.problems(&self.library, &in_use));
        problems.extend(self.load_problems.values().flatten().cloned());
        problems.extend(self.name_problems.iter().cloned());
        problems.extend(self.backups.problem());
        let on = self.windows.switched_on().iter();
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
            let now = Now {
                library: &self.library,
                on: self.windows.on(),
                user_library: &self.user_library,
                can_save: self.autosave.is_ok(),
                has_something: self.has_something_of_the_users(),
            };
            let offered = Offered {
                updates: self.update_notice.can_look(),
                count: self.install_count.can_count(),
            };
            let asked = (self.settings).show(ui.ctx(), &self.backups, now, offered);
            if let (Some(asked), Ok(autosave)) = (asked, &self.autosave) {
                match asked {
                    SettingsAction::BackUp => self.backups.make_own(autosave.save_now()),
                    SettingsAction::PutEverythingBack => {
                        self.backups.take_everything(autosave.save_now());
                    }
                }
            }
            if let Some(palette) = colour_picker::changed_palette(ui.ctx()) {
                self.settings.set_palette(palette);
            }
            self.save_layout(ui.ctx());
        }
        self.keep_loaded();
        self.save_shown_and_names();
        // WHY: a window switched on or an item edited this pass is drawn in its window now, not
        // on the next input.
        self.run_vizlets(ui.ctx(), false);
        self.take_first_pictures();
        self.take_template_pictures();
    }

    /// The pictures are taken once more, and saved with everything else as `autosave` is dropped.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.take_pictures();
        self.card_pictures.finish(self.autosave.as_ref().ok());
        // WHY: after the cards, whose pictures it draws, and before the event loop takes its window away.
        if let Some((off_screen, thread)) = self.off_screen.take() {
            off_screen.end();
            if thread.join().is_err() {
                tracing::error!("the thread that draws off screen had failed");
            }
        }
    }

    /// Fully transparent, so the Vizlet window shows only its layer. The main window's panels
    /// paint over all of it.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }
}

/// What the user is doing, for the history to tell one step from the next.
///
/// WHY: asked as a frame starts, when the cursor is still in the field it is about to leave. What
/// was typed there and is kept by the click that leaves it is a step of its own.
fn doing(context: &egui::Context) -> Doing {
    if context.text_edit_focused()
        && let Some(field) = context.memory(|memory| memory.focused())
    {
        return Doing::Typing(field);
    }
    context.input(|input| {
        let pointer = &input.pointer;
        if pointer.any_down() || pointer.any_released() {
            Doing::Pressing {
                new: pointer.any_pressed(),
            }
        } else {
            Doing::Nothing
        }
    })
}

/// A button clicked in the top bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TopBarAction {
    Settings,
    Mute,
    Go(Way),
}

/// View switch and a new version on the left; save state, Undo/Redo, mute and settings on the right. No menus, no Save
/// button: everything is saved as it changes (D24). The arrows are lit while there is something to
/// undo or redo, saved or not.
fn top_bar(
    ui: &mut Ui,
    shell: &mut Shell,
    autosave: &Result<Autosave, DatabaseError>,
    history: &History,
    is_muted: bool,
    update_notice: &mut UpdateNotice,
) -> Option<TopBarAction> {
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.selectable_value(&mut shell.view, View::Library, "LIBRARY");
        ui.selectable_value(&mut shell.view, View::Editor, "EDITOR");
        update_notice.in_top_bar(ui, unsaved(autosave).as_deref());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("⚙").on_hover_text("Settings").clicked() {
                clicked = Some(TopBarAction::Settings);
            }
            let (sign, tip) = match is_muted {
                true => ("🔇", "Sounds are muted. Click to hear them again"),
                false => ("🔊", "Mute every sound StarVizion plays"),
            };
            let mute = egui::Button::new(sign).selected(is_muted);
            if ui.add(mute).on_hover_text(tip).clicked() {
                clicked = Some(TopBarAction::Mute);
            }
            for (way, arrow, name, keys) in [
                (Way::Redo, "↻", "Redo", "Ctrl+Y"),
                (Way::Undo, "↺", "Undo", "Ctrl+Z"),
            ] {
                let next = history.next(way);
                let button = ui.add_enabled(next.is_some(), egui::Button::new(arrow));
                let what = next.map_or(String::new(), |what| format!(": a change to {what}"));
                if button
                    .on_hover_text(format!("{name}{what} ({keys})"))
                    .on_disabled_hover_text(format!("{name} ({keys})"))
                    .clicked()
                {
                    clicked = Some(TopBarAction::Go(way));
                }
            }
            save_status(ui, autosave);
        });
    });
    clicked
}

/// Why something the user made is not saved; `None` while all of it is, or is about to be.
fn unsaved(autosave: &Result<Autosave, DatabaseError>) -> Option<String> {
    match autosave.as_ref().map(Autosave::status) {
        Ok(SaveStatus::Saved | SaveStatus::Saving) => None,
        Ok(SaveStatus::Failed(failures)) => Some(failures.join("\n")),
        Err(error) => Some(error.to_string()),
    }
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
    mod holoframes;
    mod install_count;
    mod text_size;
    mod updates;

    use eframe::App as _;
    use eframe::egui::{Event, Id, PointerButton, Pos2, RawInput, Rect, Shape, pos2, vec2};
    use starvizion_model::{
        Cortex, CortexId, DeviceIdentity, DeviceNode, Endpoint, Engram, EngramId, Graph,
        GraphPosition, NodeId, NodeKind, Port, Preset, Rgba, Saved, SavedKind, SignalKind,
        TemplateSummary,
    };

    use super::*;
    use crate::editor_tab::EditorTab;
    use crate::engram_rows::{self, Place};
    use crate::graph_editor::{engram_editor, grip_id, place_synapse, synapse_editor};
    use crate::graph_view::Source;
    use crate::holoframe_cards::HoloFrameAction;
    use crate::library_panel::PanelAction;
    use crate::settings_file::tests::Folder;
    use crate::synapse_rows;

    /// The whole app without controllers, its database in a folder of its own.
    struct Bench {
        // WHY: before the folder, so what is unsaved is written before the folder goes.
        app: StarVizionApp,
        context: egui::Context,
        folder: Folder,
        time: f64,
        /// The texts on screen after the last frame, and where each is.
        texts: Vec<(String, Pos2)>,
        /// The app asked for its window to be closed, in the last frame.
        closes: bool,
        /// And to be moved.
        moves: bool,
        /// The main window on the desktop, in pixels, if its size there matters. Measured by egui as on a real one.
        window: Option<Rect>,
    }

    fn folders(data: PathBuf) -> Folders {
        let arguments = ["--data-folder".into(), data.into_os_string()];
        Folders::from_arguments(arguments.into_iter()).unwrap()
    }

    fn started(context: &egui::Context, folder: &Folder) -> StarVizionApp {
        let folders = folders(folder.file());
        let layout = LayoutFile::load(&folders);
        let input = Err("no controllers in a test".to_owned());
        let links = (OwnWindowsLink::default(), MonitorsLink::default(), None);
        StarVizionApp::with_input(context, input, OutputLog::default(), folders, layout, links)
    }

    impl Bench {
        fn new(name: &str) -> Bench {
            let context = egui::Context::default();
            let folder = Folder::new(name);
            let mut bench = Bench {
                app: started(&context, &folder),
                context,
                folder,
                time: 0.0,
                texts: Vec::new(),
                closes: false,
                moves: false,
                window: None,
            };
            bench.first_frames();
            bench
        }

        /// StarVizion is closed and started again.
        fn restart(&mut self) {
            self.close();
            self.app = started(&self.context, &self.folder);
            self.first_frames();
        }

        /// Closes the database and the settings files, with everything saved in them.
        fn close(&mut self) {
            self.app.autosave = Err(DatabaseError::Failed("closed".to_owned()));
            // WHY: a settings file is written on a thread of its own, which only dropping what
            // saves it waits for. The next start would read the file before that.
            let nowhere = folders(self.folder.file().with_file_name("closed"));
            self.app.settings = SettingsDialog::load(&nowhere);
            self.app.layout_file = LayoutFile::load(&nowhere).0;
            self.app.streams = Streams::load(&nowhere);
        }

        /// The first two: egui takes in the text size on the first, for which it makes the screen smaller.
        fn first_frames(&mut self) {
            self.frame(Vec::new());
            self.frame(Vec::new());
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.time += 0.05;
            // WHY: tall enough for a new Engram's node with its sections open, corners included.
            let mut size = vec2(1600.0, 1200.0);
            let mut input = RawInput::default();
            if let Some(window) = self.window {
                let measured = window / self.context.zoom_factor();
                size = measured.size();
                let root = input.viewports.get_mut(&ViewportId::ROOT).unwrap();
                root.native_pixels_per_point = Some(1.0);
                root.inner_rect = Some(measured);
                root.outer_rect = Some(measured);
            }
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                time: Some(self.time),
                events,
                ..input
            };
            let (app, context) = (&mut self.app, self.context.clone());
            let mut output = context.run_ui(input, |ui| {
                let mut frame = eframe::Frame::_new_kittest();
                app.logic(&ui.ctx().clone(), &mut frame);
                app.ui(ui, &mut frame);
            });
            output.textures_delta.clear();
            let root = &output.viewport_output[&ViewportId::ROOT];
            self.closes = root.commands.contains(&ViewportCommand::Close);
            let is_move =
                |command: &ViewportCommand| matches!(command, ViewportCommand::OuterPosition(_));
            self.moves = root.commands.iter().any(is_move);
            let texts = output.shapes.iter().filter_map(|clipped| {
                let Shape::Text(text) = &clipped.shape else {
                    return None;
                };
                let middle = clipped.shape.visual_bounding_rect().center();
                Some((text.galley.text().to_owned(), middle))
            });
            self.texts = texts.collect();
        }

        /// Frames until `done`, for 10 seconds at most, then one more, so what is on screen shows
        /// it.
        fn until(&mut self, done: impl Fn(&StarVizionApp) -> bool) {
            for _ in 0..1000 {
                self.frame(Vec::new());
                if done(&self.app) {
                    // WHY: what the autosave thread read may have been taken at the end of the
                    // frame, after it was drawn (keep_loaded runs after the UI too).
                    self.frame(Vec::new());
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            panic!("it did not happen in 10 seconds");
        }

        fn place_of(&self, text: &str) -> Pos2 {
            let found = self.texts.iter().find(|(shown, _)| shown == text);
            found
                .unwrap_or_else(|| panic!("no {text} in {:?}", self.texts))
                .1
        }

        fn button(&mut self, pos: Pos2, pressed: bool) {
            self.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }

        fn click(&mut self, text: &str) {
            self.click_at(self.place_of(text));
        }

        fn click_at(&mut self, pos: Pos2) {
            self.frame(vec![Event::PointerMoved(pos)]);
            self.button(pos, true);
            self.button(pos, false);
            self.frame(Vec::new());
        }

        fn press(&mut self, modifiers: Modifiers, key: Key) {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }]);
            self.frame(Vec::new());
        }

        fn undo(&mut self) {
            self.press(Modifiers::COMMAND, Key::Z);
        }

        /// Leaves the text being typed in, where Ctrl+Z only takes back the typing, and undoes.
        fn undo_outside_text(&mut self) {
            self.press(Modifiers::NONE, Key::Escape);
            self.undo();
        }

        /// Makes a Vizlet with "+ New Vizlet" and returns it.
        fn vizlet(&mut self) -> VizletId {
            self.click("+ New Vizlet");
            self.app.windows.switched_on().last().copied().unwrap()
        }

        fn rename(&mut self, id: VizletId, name: &str) {
            self.app.gestures.single();
            self.app.rename_vizlet(id, name.to_owned());
            self.frame(Vec::new());
        }

        fn name(&self, id: VizletId) -> Option<String> {
            let mut names = self.app.library.vizlet_names();
            let found = names.find(|&(other, _)| other == id)?;
            Some(found.1.to_owned())
        }

        /// Where each node of the Vizlet is.
        fn nodes(&self, id: VizletId) -> Vec<GraphPosition> {
            let graph = &self.app.library.vizlet(id).unwrap().graph;
            graph.nodes().iter().map(|node| node.position).collect()
        }

        fn lit(&self, way: Way) -> bool {
            self.app.history.next(way).is_some()
        }
    }

    /// Everything around the Library: saving, using, renaming, deleting.
    impl Bench {
        /// Drags what is called `text` to `to`.
        fn drag(&mut self, text: &str, to: Pos2) {
            let from = self.place_of(text);
            self.frame(vec![Event::PointerMoved(from)]);
            self.button(from, true);
            for step in [0.3, 0.7, 1.0] {
                self.frame(vec![Event::PointerMoved(from + (to - from) * step)]);
            }
            self.button(to, false);
            self.frame(Vec::new());
        }

        fn double_click(&mut self, text: &str) {
            // WHY: a click just before would make this the second and third.
            self.time += 1.0;
            let pos = self.place_of(text);
            self.frame(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false, true, false] {
                self.button(pos, pressed);
            }
            self.frame(Vec::new());
        }

        fn has_text(&self, text: &str) -> bool {
            self.texts.iter().any(|(shown, _)| shown.contains(text))
        }

        /// What is in the Library now, read from the database.
        fn saved(&mut self) -> Vec<Saved> {
            let ids: Vec<ItemId> = self.app.user_library.saved().iter().map(|s| s.id).collect();
            self.close();
            let mut database = Database::open(&self.app.database_path).unwrap();
            let read = ids.iter().map(|&id| database.read_saved(id).unwrap().saved);
            let read = read.collect();
            drop(database);
            self.app = started(&self.context, &self.folder);
            self.first_frames();
            read
        }

        fn is_idle(app: &StarVizionApp) -> bool {
            app.saved_waiting.is_empty()
        }

        fn vizlets(&self) -> usize {
            self.app.library.vizlet_names().count()
        }

        /// A Vizlet with an Engram, off and saved to the Library, seen in the LIBRARY.
        fn with_a_saved_vizlet(name: &str) -> (Bench, VizletId) {
            let mut bench = Bench::new(name);
            let id = bench.vizlet();
            bench.click("+ Engram");
            bench.press(Modifiers::NONE, Key::Enter);
            bench.rename(id, "Gauge");
            bench.click("LIBRARY");
            bench.app.gestures.single();
            bench.app.save_vizlet(id);
            bench.frame(Vec::new());
            (bench, id)
        }
    }

    #[test]
    fn a_colour_saved_to_the_palette_is_there_after_a_restart() {
        let mut bench = Bench::new("palette-restart");
        let saved = starvizion_model::Rgba::opaque(0x33, 0x66, 0x99);
        colour_picker::add_to_palette(&bench.context, saved);
        bench.frame(Vec::new());
        colour_picker::set_palette(&bench.context, Vec::new());

        bench.restart();
        assert_eq!(colour_picker::palette(&bench.context), [saved]);
    }

    #[test]
    fn a_vizlet_card_dropped_on_vizlets_makes_one_that_a_double_click_opens() {
        let (mut bench, id) = Bench::with_a_saved_vizlet("library-drop");
        assert_eq!(bench.app.user_library.saved().len(), 1);
        bench.app.delete_vizlet(id);
        bench.frame(Vec::new());
        assert_eq!(bench.vizlets(), 0, "and the Library's is still there");

        bench.drag("Gauge", pos2(200.0, 600.0));
        bench.until(|app| app.library.vizlet_names().count() == 1);

        let (new, _) = bench.app.library.vizlet_names().next().unwrap();
        assert_ne!(new, id);
        assert!(!bench.app.windows.is_on(new), "off until switched on");
        bench.double_click("Gauge");
        bench.until(|app| app.library.vizlet(new).is_some());
        assert_eq!(bench.app.shell.view, View::Editor);
        assert_eq!(bench.nodes(new).len(), 1);

        bench.undo();
        assert_eq!(bench.vizlets(), 0);
        assert_eq!(bench.app.user_library.saved().len(), 1);
    }

    #[test]
    fn an_engram_card_dropped_on_vizlets_and_a_vizlet_on_holoframes_are_refused() {
        let (mut bench, _) = Bench::with_a_saved_vizlet("library-refused");
        bench.app.library_panel.accepted();
        let last = |bench: &Bench| {
            let mut texts = bench.texts.iter().rev();
            texts.find(|(text, _)| text == "Gauge").unwrap().1
        };
        let from = last(&bench);
        bench.frame(vec![Event::PointerMoved(from)]);
        bench.button(from, true);
        bench.frame(vec![Event::PointerMoved(pos2(900.0, 600.0))]);
        bench.frame(vec![Event::PointerMoved(pos2(800.0, 600.0))]);
        bench.button(pos2(800.0, 600.0), false);
        bench.frame(Vec::new());
        assert!(bench.has_text("Gauge is a Vizlet. Drop it on Vizlets."));

        bench.click("Template");
        bench.click("Nodes");
        bench.drag("Ellipse", pos2(200.0, 600.0));
        let refused = "Ellipse is an Engram. It goes inside a Vizlet, in the EDITOR.";
        assert!(bench.has_text(refused));
        assert_eq!(bench.vizlets(), 1);
    }

    #[test]
    fn a_copy_and_what_is_in_the_library_never_change_each_other() {
        let (mut bench, id) = Bench::with_a_saved_vizlet("library-apart");
        bench.app.open_in_editor(id);
        bench.frame(Vec::new());
        bench.click("+ Synapse");
        bench.press(Modifiers::NONE, Key::Enter);
        bench.rename(id, "Changed");

        let saved = bench.saved();
        let [Saved::Vizlet(whole)] = saved.as_slice() else {
            panic!("one Vizlet was saved: {saved:?}");
        };
        assert_eq!(whole.vizlet.name, "Gauge");
        assert_eq!(whole.vizlet.graph.nodes().len(), 1);

        let item = whole.vizlet.id().into();
        bench
            .app
            .panel_action(PanelAction::Rename(item, "Dial".to_owned()));
        bench.until(Bench::is_idle);
        bench.app.panel_action(PanelAction::Delete(item));
        bench.until(Bench::is_idle);
        assert!(bench.app.user_library.saved().is_empty());
        assert_eq!(bench.name(id).as_deref(), Some("Changed"));
        assert_eq!(bench.nodes(id).len(), 2);
    }

    #[test]
    fn saving_renaming_and_deleting_in_the_library_are_undone_and_redone() {
        let (mut bench, _) = Bench::with_a_saved_vizlet("library-undo");
        let names = |bench: &Bench| -> Vec<String> {
            let saved = bench.app.user_library.saved().iter();
            saved.map(|saved| saved.name.clone()).collect()
        };
        let item = bench.app.user_library.saved()[0].id;
        bench
            .app
            .panel_action(PanelAction::Rename(item, "Dial".to_owned()));
        bench.until(Bench::is_idle);
        bench.app.panel_action(PanelAction::Delete(item));
        bench.until(Bench::is_idle);
        assert!(names(&bench).is_empty());

        bench.undo();
        assert_eq!(names(&bench), ["Dial"]);
        bench.undo();
        assert_eq!(names(&bench), ["Gauge"]);
        bench.undo();
        assert!(names(&bench).is_empty());
        assert_eq!(bench.vizlets(), 1);
        for expected in [&["Gauge"][..], &["Dial"], &[]] {
            bench.press(Modifiers::COMMAND, Key::Y);
            assert_eq!(names(&bench), expected);
        }

        bench.undo();
        let saved = bench.saved();
        assert_eq!(saved.len(), 1, "and it is in the database again");
        assert_eq!(saved[0].name(), "Dial");
    }

    #[test]
    fn a_template_goes_on_the_graph_where_it_is_dropped_and_has_no_menu() {
        let mut bench = Bench::new("library-template");
        bench.click("EDITOR");
        assert!(bench.has_text("Search library…"), "with no Vizlet open");
        bench.click("Nodes");
        assert!(!bench.has_text("···"), "a template has no menu");
        bench.double_click("Ellipse");
        assert!(bench.has_text("Ellipse is an Engram. Open a Vizlet first."));

        let id = bench.vizlet();
        bench.click("Library · Selected Node · Vizlet Window");
        bench.click("Library");
        bench.drag("Ellipse", pos2(600.0, 400.0));
        bench.double_click("Ellipse");
        let labels = |bench: &Bench| -> Vec<String> {
            let library = &bench.app.library;
            let graph = &library.vizlet(id).unwrap().graph;
            let nodes = graph.nodes().iter();
            nodes.map(|node| graph.label(node.id, library)).collect()
        };
        assert_eq!(labels(&bench).len(), 2);
        assert_ne!(labels(&bench)[0], labels(&bench)[1]);
        let nodes = bench.nodes(id);
        assert_ne!(nodes[0], nodes[1], "one where dropped, one in the middle");
        bench.undo();
        assert_eq!(labels(&bench), ["Ellipse"]);
    }

    #[test]
    fn a_template_vizlet_has_a_card_with_a_picture_and_a_double_click_makes_the_users_own() {
        let mut bench = Bench::new("template-vizlet");
        bench.click("LIBRARY");
        bench.click("Template");
        assert!(bench.has_text("Super Chat on Top"));
        assert!(!bench.has_text("···"), "a template has no menu");
        let gauge = |app: &StarVizionApp| {
            let mut templates = app.library_panel.template_vizlets().iter();
            let gauge = templates.find(|template| template.saved.name == "Throttle Gauge");
            gauge.unwrap().saved.id
        };
        let id = gauge(&bench.app);
        let mut frames = 0..1000;
        while (bench.app.card_pictures.shown(Shown::Item(id), None)).is_none() {
            assert!(frames.next().is_some(), "no picture in 10 seconds");
            std::thread::sleep(Duration::from_millis(10));
            bench.frame(Vec::new());
        }

        bench.double_click("Throttle Gauge");
        bench.until(|app| app.library.vizlet_names().count() == 1);
        let (new, name) = bench.app.library.vizlet_names().next().unwrap();
        assert_eq!(name, "Throttle Gauge");
        assert_ne!(ItemId::from(new), id);
        bench.app.open_in_editor(new);
        bench.until(|app| app.library.vizlet(new).is_some());
        let window = &bench.app.library.vizlet(new).unwrap().window;
        assert_eq!(
            window.position,
            new_vizlet_place::place(None, egui::Vec2::ZERO, &[]),
            "where a new Vizlet opens"
        );
        assert!(window.outline);

        bench.undo();
        assert_eq!(bench.vizlets(), 0);
        assert_eq!(gauge(&bench.app), id, "the template is still there");
    }

    const FROM_TEMPLATE: &str = "+ New Vizlet from template";
    /// Only the list of templates has it, not their cards in the Library.
    const IN_THE_LIST: &str =
        "Stands up or lies down with its window. Needs a throttle: pick yours on its node.";

    #[test]
    fn a_template_picked_in_the_toolbars_list_opens_as_the_users_own() {
        let mut bench = Bench::new("from-template");
        let empty = bench.vizlet();
        assert!(!bench.has_text(IN_THE_LIST));
        bench.click(FROM_TEMPLATE);
        assert!(
            bench.has_text(IN_THE_LIST),
            "what it needs is there to read"
        );
        let ids: Vec<ItemId> = {
            let templates = bench.app.library_panel.template_vizlets().iter();
            templates.map(|template| template.saved.id).collect()
        };
        assert_eq!(ids.len(), 10);
        bench.until(|app| !ids.iter().any(|&id| app.card_pictures.is_blank(id)));
        let mut frames = 0..1000;
        while ids.iter().any(|&id| {
            let pictures = &mut bench.app.card_pictures;
            pictures.shown(Shown::Item(id), None).is_none()
        }) {
            assert!(frames.next().is_some(), "not every picture in 10 seconds");
            std::thread::sleep(Duration::from_millis(10));
            bench.frame(Vec::new());
        }

        bench.click(IN_THE_LIST);
        bench.until(|app| app.library.vizlet_names().count() == 2);

        assert!(!bench.has_text(IN_THE_LIST), "the list is closed");
        let mut open = bench.app.graph_editor.open_vizlets();
        let new = open.find(|&id| id != empty).expect("it has a tab");
        drop(open);
        assert_eq!(bench.name(new).as_deref(), Some("Throttle Gauge"));
        assert_eq!(
            bench
                .app
                .graph_editor
                .focused_tab()
                .and_then(|tab| tab.vizlet()),
            Some(new)
        );
        assert!(
            bench.app.windows.switched_on().contains(&new),
            "its window is on"
        );
        let vizlet = bench.app.library.vizlet(new).unwrap();
        assert!(vizlet.window.outline);
        assert!(!vizlet.graph.nodes().is_empty());
        assert!(!ids.contains(&new.into()), "a copy");

        bench.undo();
        assert_eq!(bench.vizlets(), 1, "Undo takes it away again");
        assert!(bench.name(empty).is_some());
    }

    #[test]
    fn the_list_of_templates_closes_without_making_a_vizlet() {
        let mut bench = Bench::new("template-list-closes");
        bench.vizlet();
        let button = bench.place_of(FROM_TEMPLATE);
        for way in ["Esc", "a click elsewhere", "the button again"] {
            bench.click(FROM_TEMPLATE);
            assert!(bench.has_text(IN_THE_LIST), "open before {way}");
            match way {
                "Esc" => bench.press(Modifiers::NONE, Key::Escape),
                "a click elsewhere" => bench.click_at(pos2(1200.0, 1100.0)),
                _ => bench.click_at(button),
            }
            assert!(!bench.has_text(IN_THE_LIST), "closed by {way}");
        }
        bench.frame(Vec::new());
        assert_eq!(bench.vizlets(), 1);
    }

    #[test]
    fn a_template_that_cannot_be_read_says_so_above_the_graph() {
        let mut bench = Bench::new("template-unreadable");
        bench.vizlet();
        // WHY: gone from the database while the app still lists them.
        let mut database = Database::open(&bench.app.database_path).unwrap();
        database.replace_templates(0, &[]).unwrap();
        drop(database);
        bench.click(FROM_TEMPLATE);
        bench.click(IN_THE_LIST);
        bench.until(Bench::is_idle);
        assert!(bench.app.shell.right_folded, "the Library is not in view");
        assert!(bench.has_text("\"Throttle Gauge\" could not be read"));
        assert_eq!(bench.vizlets(), 1);
    }

    #[test]
    fn templates_of_another_number_are_replaced_at_start_and_the_same_are_left() {
        let (mut bench, id) = Bench::with_a_saved_vizlet("template-numbers");
        let saved = bench.app.user_library.saved().to_vec();
        let templates = |bench: &Bench| -> Vec<TemplateSummary> {
            let templates = bench.app.library_panel.whole_templates();
            templates.cloned().collect()
        };
        let first = templates(&bench);
        assert_eq!(first.len(), 12);
        bench.restart();
        assert_eq!(templates(&bench), first);

        bench.close();
        let mut database = Database::open(&bench.app.database_path).unwrap();
        database.replace_templates(0, &[]).unwrap();
        drop(database);
        bench.app = started(&bench.context, &bench.folder);
        bench.frame(Vec::new());

        let names = |templates: &[TemplateSummary]| -> Vec<String> {
            let names = templates.iter().map(|template| template.saved.name.clone());
            names.collect()
        };
        assert_eq!(names(&templates(&bench)), names(&first));
        assert_eq!(bench.app.user_library.saved(), saved);
        assert_eq!(bench.name(id).as_deref(), Some("Gauge"));
    }

    #[test]
    fn a_node_saved_from_selected_node_is_there_after_a_restart() {
        let mut bench = Bench::new("library-node");
        let id = bench.vizlet();
        bench.click("+ Kinesis");
        bench.press(Modifiers::NONE, Key::Enter);
        bench.click("Library · Selected Node · Vizlet Window");
        let graph = &bench.app.library.vizlet(id).unwrap().graph;
        let node = graph.nodes()[0].id;
        bench.app.graph_editor.show_node(id, node);
        bench.frame(Vec::new());
        bench.click("Save to Library");
        assert!(bench.has_text("···"), "its card shows at once");

        bench.restart();
        let saved = bench.app.user_library.saved();
        assert_eq!(saved.len(), 1);
        assert_eq!(
            (saved[0].kind, saved[0].name.as_str()),
            (SavedKind::Kinesis, "New Kinesis")
        );
        let card = saved[0].clone();
        bench.app.panel_action(PanelAction::Use(card));
        bench.until(Bench::is_idle);
        assert_eq!(bench.nodes(id).len(), 2);
    }

    /// Picks Save to Library in the menu of the node whose kind tag is `tag`.
    fn save_from_the_menu(bench: &mut Bench, tag: &str) {
        let title = bench.place_of(tag);
        click_with(bench, title, PointerButton::Secondary, Modifiers::NONE);
        bench.frame(Vec::new());
        assert!(bench.has_text("Duplicate"), "the menu is open");
        bench.click("Save to Library");
        assert!(!bench.has_text("Duplicate"), "the menu is closed");
    }

    #[test]
    fn a_node_saved_from_its_menu_is_there_after_a_restart_and_undo_takes_it_back() {
        let mut bench = Bench::new("library-menu");
        let id = bench.vizlet();
        bench.click("+ Kinesis");
        bench.press(Modifiers::NONE, Key::Enter);
        let nodes = bench.nodes(id);
        let done = "New Kinesis is saved to the Library";

        save_from_the_menu(&mut bench, "KINESIS");
        assert!(bench.has_text(done), "said, as the Library is folded away");
        assert!(bench.app.shell.right_folded);
        assert_eq!(bench.app.user_library.saved().len(), 1);
        assert_eq!(bench.nodes(id), nodes, "nothing changed on the graph");
        bench.undo();
        assert!(bench.app.user_library.saved().is_empty());
        assert!(!bench.has_text(done), "it is not there any more");

        bench.app.shell.right_folded = false;
        // WHY: the graph is fitted into the narrower area over a few frames.
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
        save_from_the_menu(&mut bench, "KINESIS");
        assert!(bench.has_text("···"), "its card shows at once");
        assert!(!bench.has_text(done), "so nothing has to be said");
        bench.restart();
        let saved = bench.app.user_library.saved();
        assert_eq!(saved.len(), 1);
        assert_eq!(
            (saved[0].kind, saved[0].name.as_str()),
            (SavedKind::Kinesis, "New Kinesis")
        );
    }

    #[test]
    fn a_node_taken_off_with_remove_comes_back_whole_with_one_undo() {
        let mut bench = Bench::new("remove-button");
        an_engram_through_two_synapses(&mut bench);
        bench.click("Fit all");
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
        let id = bench.app.windows.switched_on().last().copied().unwrap();
        let whole = |bench: &Bench| bench.app.library.whole_vizlet(id).unwrap();
        let before = whole(&bench);
        let said = "Undo brings it back until StarVizion closes";
        let nodes = before.vizlet.graph.nodes().iter();
        for node in nodes.map(|node| node.id) {
            let source = crate::graph_view::Source::Node(node);
            let of = egui::Id::unique(("remove", id, source));
            let button = bench.context.data(|data| data.get_temp::<egui::Id>(of));
            let button = bench.context.read_response(button.expect("it has Remove"));
            let button = button.expect("it is in view");
            let to_screen = bench.context.layer_transform_to_global(button.layer_id);

            bench.click_at(to_screen.unwrap_or_default() * button.rect.center());

            let after = whole(&bench);
            assert!(after.vizlet.graph.node(node).is_none());
            assert!(bench.has_text(said));
            bench.undo();
            assert_eq!(whole(&bench), before, "one Undo brings all of it back");
            assert!(!bench.has_text(said), "it is back");
            bench.press(Modifiers::COMMAND, Key::Y);
            assert_eq!(whole(&bench), after);
            bench.undo();
            for _ in 0..4 {
                bench.frame(Vec::new());
            }
        }
        assert!(bench.app.user_library.saved().is_empty());
        bench.restart();
        bench.until(|app| app.library.vizlet(id).is_some());
        assert_eq!(whole(&bench), before);
    }

    #[test]
    fn the_menu_saves_only_its_own_node_and_says_when_it_cannot() {
        let mut bench = Bench::new("library-menu-one");
        an_engram_through_two_synapses(&mut bench);
        bench.click("Fit all");
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
        let synapse = bench.place_of("SYNAPSE");
        click_with(&mut bench, synapse, PointerButton::Primary, Modifiers::NONE);
        save_from_the_menu(&mut bench, "ENGRAM");
        let kinds = |bench: &Bench| -> Vec<SavedKind> {
            let saved = bench.app.user_library.saved();
            saved.iter().map(|saved| saved.kind).collect()
        };
        assert_eq!(kinds(&bench), [SavedKind::Engram]);

        bench.app.autosave = Err(DatabaseError::Failed("closed".to_owned()));
        save_from_the_menu(&mut bench, "ENGRAM");
        assert!(bench.has_text("⚠ The Library cannot be used while nothing is saved."));
        assert_eq!(kinds(&bench).len(), 1);
    }

    /// A Vizlet with an Engram whose Width a stick changes, through the Synapse "First", the graph's view on all
    /// of it. The nodes `inside` picks of [Engram, Synapse, stick] are in the Cortex "Throttle".
    fn a_throttle_cortex(
        bench: &mut Bench,
        inside: &[usize],
        stick: DeviceIdentity,
    ) -> (VizletId, CortexId) {
        let (id, engram) = an_engram_through_two_synapses(bench);
        let library = &mut bench.app.library;
        let mut moved = library.engram(engram).unwrap().clone();
        moved.set_in_synapse("Width", true);
        library.insert_engram(moved.clone());
        let mut vizlet = library.vizlet(id).unwrap().clone();
        let graph = &mut vizlet.graph;
        let [engram, synapse, second] = [0, 1, 2].map(|at| graph.nodes()[at].id);
        // WHY: the first two go in it, and the other would lie on its title bar.
        for (node, x, y) in [
            (engram, 0.0, 0.0),
            (synapse, 600.0, 0.0),
            (second, 1200.0, 1500.0),
        ] {
            graph.move_node(node, GraphPosition { x, y }).unwrap();
        }
        let kind = NodeKind::Device(DeviceNode::new(stick, "Gladiator", 2, 2));
        let below = GraphPosition { x: 0.0, y: 1500.0 };
        let stick = graph.add_node(kind, below, library).unwrap();
        let at = (synapse, "Width");
        let synapse_changed =
            synapse_rows::plug_row(graph, library, at, axis_1(stick), "Axis1").unwrap();
        library.insert_synapse(synapse_changed.clone());
        let nodes = [engram, synapse, stick];
        let members = inside.iter().map(|&at| nodes[at]).collect();
        let cortex =
            (graph.add_cortex("Throttle", members, GraphPosition::default(), library)).unwrap();
        library.insert_vizlet(vizlet.clone());
        bench.app.graph_editor.vizlet_changed(&vizlet);
        let changed = vec![
            Item::Engram(moved),
            Item::Synapse(synapse_changed),
            Item::Vizlet(vizlet),
        ];
        bench.app.library_changed(changed, By::User);
        bench.click("Fit all");
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
        (id, cortex)
    }

    fn axis_1(node: NodeId) -> Endpoint {
        let number = std::num::NonZeroU16::MIN;
        let port = Port::Signal(SignalKind::Axis, number);
        Endpoint { node, port }
    }

    /// Uses the one card there is on the graph of `id`, and returns the Cortex that comes of it.
    fn use_the_cortex(bench: &mut Bench, id: VizletId) -> Cortex {
        let card = bench.app.user_library.saved()[0].clone();
        bench.app.panel_action(PanelAction::Use(card));
        bench.until(Bench::is_idle);
        let graph = &bench.app.library.vizlet(id).unwrap().graph;
        graph.cortexes().last().unwrap().clone()
    }

    /// The node of `cortex` that `is` picks.
    fn node_in(
        bench: &Bench,
        id: VizletId,
        cortex: &Cortex,
        is: impl Fn(&NodeKind) -> bool,
    ) -> NodeId {
        let graph = &bench.app.library.vizlet(id).unwrap().graph;
        let mut members = cortex.members().iter();
        let found = members.find(|&&node| is(&graph.node(node).unwrap().kind));
        *found.unwrap()
    }

    /// Changes the graph of `id`, as the user does.
    fn change_graph(
        bench: &mut Bench,
        id: VizletId,
        change: impl FnOnce(&mut Graph, &mut Library),
    ) {
        let library = &mut bench.app.library;
        let mut vizlet = library.vizlet(id).unwrap().clone();
        change(&mut vizlet.graph, library);
        library.insert_vizlet(vizlet.clone());
        bench.app.graph_editor.vizlet_changed(&vizlet);
        let changed = vec![Item::Vizlet(vizlet)];
        bench.app.library_changed(changed, By::User);
        bench.frame(Vec::new());
    }

    /// Plugs what `synapse` draws into the Vizlet.
    fn show_what_it_draws(bench: &mut Bench, id: VizletId, synapse: NodeId) {
        change_graph(bench, id, |graph, library| {
            graph.set_layers(vec![synapse], library).unwrap();
        });
    }

    /// Whether moving the first axis of the stick that is plugged in changes what the Vizlet draws.
    fn follows_the_stick(bench: &mut Bench, id: VizletId) -> bool {
        use starvizion_input::{DeviceKey, InputEvent, SignalId, SignalValue};
        let drawn = [0.25, 0.75].map(|position| {
            let signal = SignalId {
                device: DeviceKey::new(1),
                kind: starvizion_input::SignalKind::Axis,
                number: std::num::NonZeroU16::MIN,
            };
            let value = SignalValue::Axis(position);
            let moved = InputEvent::SignalChanged { signal, value };
            bench.app.signals.apply(moved);
            bench.frame(Vec::new());
            bench.frame(Vec::new());
            bench.app.runtime.picture(id).unwrap().clone()
        });
        drawn[0] != drawn[1]
    }

    fn is_synapse(kind: &NodeKind) -> bool {
        matches!(kind, NodeKind::Synapse(_))
    }

    #[test]
    fn a_throttle_cortex_from_the_library_works_in_another_vizlet_and_none_changes_another() {
        let mut bench = Bench::new("library-cortex");
        let stick = plug_in_a_stick(&mut bench);
        let (first, _) = a_throttle_cortex(&mut bench, &[0, 1], stick.clone());
        save_from_the_menu(&mut bench, "CORTEX");
        assert!(bench.has_text("Throttle is saved to the Library"));
        assert!(
            !bench.has_text("from outside"),
            "a Signal leaves an empty place"
        );
        let original = bench.app.library.whole_vizlet(first).unwrap();
        let saved = bench.saved();
        let stick = plug_in_a_stick(&mut bench);

        let second = bench.vizlet();
        let empty = bench.nodes(second);
        let copy = use_the_cortex(&mut bench, second);
        assert_eq!((copy.name.as_str(), copy.open), ("Throttle", false));
        bench.undo();
        assert_eq!(bench.nodes(second), empty, "one step");
        bench.press(Modifiers::COMMAND, Key::Y);
        let synapse = node_in(&bench, second, &copy, is_synapse);
        show_what_it_draws(&mut bench, second, synapse);
        assert!(!follows_the_stick(&mut bench, second), "its place is empty");

        change_graph(&mut bench, second, |graph, library| {
            let kind = NodeKind::Device(DeviceNode::new(stick, "Gladiator", 2, 2));
            let at = GraphPosition { x: -900.0, y: 0.0 };
            let node = graph.add_node(kind, at, library).unwrap();
            let NodeKind::Synapse(id) = graph.node(synapse).unwrap().kind else {
                panic!("not a Synapse");
            };
            let input = library.synapse(id).unwrap().inputs()[0].id();
            let port = Port::Pin(input);
            let to = Endpoint {
                node: synapse,
                port,
            };
            graph.connect(axis_1(node), to, library).unwrap();
        });
        assert!(follows_the_stick(&mut bench, second));

        // The copy is changed, then the first one, then the one in the Library.
        let rename = |bench: &mut Bench, id: VizletId, node: NodeId| {
            change_graph(bench, id, |graph, library| {
                let NodeKind::Synapse(id) = graph.node(node).unwrap().kind else {
                    panic!("not a Synapse");
                };
                let mut synapse = library.synapse(id).unwrap().clone();
                synapse.slots.set_formula("Width", Some("1"));
                library.insert_synapse(synapse);
            });
        };
        rename(&mut bench, second, synapse);
        assert_eq!(bench.app.library.whole_vizlet(first).unwrap(), original);
        let changed = bench.app.library.whole_vizlet(second).unwrap();
        rename(&mut bench, first, original.vizlet.graph.nodes()[1].id);
        assert_eq!(bench.app.library.whole_vizlet(second).unwrap(), changed);
        assert_eq!(bench.saved(), saved);
    }

    #[test]
    fn an_unknown_device_in_a_cortex_from_the_library_is_missing_until_another_is_matched() {
        let mut bench = Bench::new("library-cortex-device");
        let theirs = DeviceIdentity::new(0x231d, 0x0200, None, "theirs");
        a_throttle_cortex(&mut bench, &[0, 1, 2], theirs);
        save_from_the_menu(&mut bench, "CORTEX");
        let saved = bench.saved();

        let second = bench.vizlet();
        let copy = use_the_cortex(&mut bench, second);
        let device = |kind: &NodeKind| matches!(kind, NodeKind::Device(_));
        let device = node_in(&bench, second, &copy, device);
        let synapse = node_in(&bench, second, &copy, is_synapse);
        show_what_it_draws(&mut bench, second, synapse);
        change_graph(&mut bench, second, |graph, _| {
            graph.open_cortex(copy.id());
        });
        bench.click("Fit all");
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
        assert!(bench.has_text("missing"), "{:?}", bench.texts);

        let mine = plug_in_a_stick(&mut bench);
        assert!(!follows_the_stick(&mut bench, second));
        change_graph(&mut bench, second, |graph, _| {
            graph.change_device(device, &DeviceNode::new(mine, "Gladiator", 2, 2));
            let line = graph.lines_to_match(device)[0].1.id;
            graph.set_match(device, line, Some(std::num::NonZeroU16::MIN));
        });
        for _ in 0..3 {
            bench.frame(Vec::new());
        }
        assert!(!bench.has_text("missing"));
        assert!(follows_the_stick(&mut bench, second));
        assert_eq!(
            bench.saved(),
            saved,
            "the saved one has the unknown device still"
        );
    }

    #[test]
    fn an_engram_outside_a_saved_cortex_is_named_and_leaves_no_rows_behind() {
        let mut bench = Bench::new("library-cortex-left");
        let stick = plug_in_a_stick(&mut bench);
        let (first, cortex) = a_throttle_cortex(&mut bench, &[1], stick);
        bench.click("Library · Selected Node · Vizlet Window");
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
        let engram = bench.app.library.whole_vizlet(first).unwrap().engrams[0].clone();
        (bench.app).save_from_graph(crate::graph_editor::ToSave::Cortex(first, cortex));
        bench.frame(Vec::new());
        let left = format!("plugged into it from outside: {}", engram.name);
        assert!(bench.has_text(&left), "said beside the Library too");

        let second = bench.vizlet();
        let copy = use_the_cortex(&mut bench, second);
        let synapse = node_in(&bench, second, &copy, is_synapse);
        assert_eq!(formula(&bench, (second, synapse), "Width"), None);
        assert!(formula(&bench, (first, cortex_synapse(&bench, first)), "Width").is_some());
    }

    /// The Synapse in the first Cortex of `id`.
    fn cortex_synapse(bench: &Bench, id: VizletId) -> NodeId {
        let cortex = bench.app.library.vizlet(id).unwrap().graph.cortexes()[0].clone();
        node_in(bench, id, &cortex, is_synapse)
    }

    #[test]
    fn a_cortex_saved_from_selected_node_has_a_card_that_is_renamed_and_deleted_without_a_question()
    {
        let mut bench = Bench::new("library-cortex-card");
        let stick = plug_in_a_stick(&mut bench);
        // WHY: a device alone draws nothing, so its card has words.
        let (id, _) = a_throttle_cortex(&mut bench, &[2], stick);
        bench.click("Library · Selected Node · Vizlet Window");
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
        bench.click("CORTEX");
        bench.click("Selected Node");
        bench.click("Save to Library");
        bench.click("Library");
        assert!(bench.has_text("1 Device"), "{:?}", bench.texts);
        bench.click("Nodes");
        assert!(!bench.has_text("1 Device"));
        bench.click("Cortexes");
        assert!(bench.has_text("1 Device"));
        bench.click("Template");
        assert!(bench.has_text("No templates yet."));

        let names = |bench: &Bench| -> Vec<String> {
            let saved = bench.app.user_library.saved().iter();
            saved.map(|saved| saved.name.clone()).collect()
        };
        let item = bench.app.user_library.saved()[0].id;
        (bench.app).panel_action(PanelAction::Rename(item, "Lever".to_owned()));
        bench.until(Bench::is_idle);
        assert_eq!(names(&bench), ["Lever"]);
        assert_eq!(use_the_cortex(&mut bench, id).name, "Lever");
        bench.app.panel_action(PanelAction::Delete(item));
        bench.until(Bench::is_idle);
        assert!(names(&bench).is_empty());
        bench.undo();
        assert_eq!(names(&bench), ["Lever"]);
        let graph = &bench.app.library.vizlet(id).unwrap().graph;
        assert_eq!(graph.cortexes().len(), 2, "the copy is no part of it");
        assert_eq!(bench.saved()[0].name(), "Lever");
    }

    #[test]
    fn the_card_of_a_cortex_shows_what_it_draws_with_the_count_of_each_kind_in_it() {
        let mut bench = Bench::new("library-cortex-picture");
        let stick = plug_in_a_stick(&mut bench);
        let (id, cortex) = a_throttle_cortex(&mut bench, &[0, 1, 2], stick);
        bench.click("Library · Selected Node · Vizlet Window");
        bench.click("Library");
        (bench.app).save_from_graph(crate::graph_editor::ToSave::Cortex(id, cortex));
        let item = bench.app.user_library.saved()[0].id;
        let mut frames = 0..1000;
        while (bench.app.card_pictures.shown(Shown::Item(item), None)).is_none() {
            assert!(frames.next().is_some(), "no picture in 10 seconds");
            std::thread::sleep(Duration::from_millis(10));
            bench.frame(Vec::new());
        }
        bench.frame(Vec::new());
        assert!(!bench.has_text("1 Engram"));
        let card = bench
            .context
            .read_response(Id::unique(("library_card", item)));
        let card = card.unwrap().rect;
        let on_card = bench.texts.iter().filter(|(_, at)| card.contains(*at));
        let counts = on_card.filter(|(text, _)| text == "1").count();
        assert_eq!(counts, 3, "a device, an Engram and a Synapse");
    }

    #[test]
    fn a_node_added_and_dragged_goes_back_in_two_steps() {
        let mut bench = Bench::new("undo-drag");
        let id = bench.vizlet();
        bench.click("+ Engram");
        bench.press(Modifiers::NONE, Key::Escape);
        let placed = bench.nodes(id);
        assert_eq!(placed.len(), 1);

        // WHY: by its kind tag, since its piece has its name too.
        let title = bench.place_of("ENGRAM");
        bench.frame(vec![Event::PointerMoved(title)]);
        bench.button(title, true);
        for step in 1..6 {
            let at = title + vec2(0.0, 12.0 * step as f32);
            bench.frame(vec![Event::PointerMoved(at)]);
        }
        bench.button(title + vec2(0.0, 60.0), false);
        bench.frame(Vec::new());
        let dragged = bench.nodes(id);
        assert_ne!(dragged, placed);

        bench.undo();
        assert_eq!(bench.nodes(id), placed);
        bench.press(Modifiers::COMMAND, Key::Y);
        assert_eq!(bench.nodes(id), dragged);
        bench.click("↺");
        assert_eq!(bench.nodes(id), placed);
        bench.undo();
        assert_eq!(bench.nodes(id), []);
        bench.press(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
        assert_eq!(bench.nodes(id), placed);
        let whole = bench.app.library.whole_vizlet(id).unwrap();
        assert_eq!(whole.engrams.len(), 1, "with what it draws");
    }

    #[test]
    fn making_ungrouping_and_deleting_a_cortex_go_back_in_one_step_each_and_it_is_kept() {
        let mut bench = Bench::new("undo-cortex");
        let id = bench.vizlet();
        for (add, tag, to) in [
            ("+ Engram", "ENGRAM", pos2(600.0, 200.0)),
            ("+ Synapse", "SYNAPSE", pos2(1200.0, 200.0)),
        ] {
            bench.click(add);
            bench.press(Modifiers::NONE, Key::Escape);
            bench.drag(tag, to);
            bench.frame(Vec::new());
        }
        let graph = |bench: &Bench| bench.app.library.vizlet(id).unwrap().graph.clone();
        let alone = graph(&bench);
        bench.frame(vec![Event::ModifiersChanged(Modifiers::COMMAND)]);
        for tag in ["ENGRAM", "SYNAPSE"] {
            bench.click(tag);
        }
        bench.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        bench.frame(Vec::new());
        bench.click("Make Cortex (2)");
        bench.press(Modifiers::NONE, Key::Escape);
        let made = graph(&bench);
        assert_eq!(made.cortexes()[0].name, "New Cortex");
        assert_eq!(made.cortexes()[0].members().len(), 2);

        bench.undo();
        assert_eq!(graph(&bench), alone);
        bench.press(Modifiers::COMMAND, Key::Y);
        assert_eq!(graph(&bench), made);

        bench.click("Ungroup");
        assert_eq!(graph(&bench), alone);
        bench.undo();
        assert_eq!(graph(&bench), made);

        bench.click("CORTEX");
        bench.press(Modifiers::NONE, Key::Delete);
        assert!(graph(&bench).nodes().is_empty());
        bench.undo();
        assert_eq!(graph(&bench), made);
        bench.restart();
        bench.until(|app| app.library.vizlet(id).is_some());
        assert_eq!(graph(&bench), made);

        for _ in 0..3 {
            bench.frame(Vec::new());
        }
        bench.click("Collapse");
        let closed = graph(&bench);
        assert!(!closed.cortexes()[0].open);
        assert_eq!(closed.nodes(), made.nodes());
        bench.restart();
        bench.until(|app| app.library.vizlet(id).is_some());
        assert_eq!(graph(&bench), closed);
        bench.click("Expand");
        assert!(graph(&bench).cortexes()[0].open);
        assert_eq!(graph(&bench).nodes(), made.nodes());
    }

    #[test]
    fn a_node_resized_goes_back_in_one_step_also_when_pushed_past_its_smallest() {
        let mut bench = Bench::new("undo-resize");
        let id = bench.vizlet();
        bench.click("+ Engram");
        bench.press(Modifiers::NONE, Key::Escape);
        let graph = |bench: &Bench| bench.app.library.vizlet(id).unwrap().graph.clone();
        let engram = Source::Node(graph(&bench).nodes()[0].id);
        // WHY: with those open, the corner of the node is at the bottom of the graph.
        bench.click("WHAT IT DRAWS");
        bench.click("LOOK");
        for source in [engram, Source::Vizlet] {
            for by in [vec2(40.0, 5.0), vec2(-600.0, -600.0)] {
                let before = graph(&bench);
                let grip = grip_id(id, source, [false, true, false, true]);
                let grip = bench.context.read_response(grip).unwrap();
                let to_screen = bench.context.layer_transform_to_global(grip.layer_id);
                let at = to_screen.unwrap_or_default() * grip.rect.center();
                bench.frame(vec![Event::PointerMoved(at)]);
                bench.button(at, true);
                for step in 1..=5 {
                    let to = at + by * step as f32 / 5.0;
                    bench.frame(vec![Event::PointerMoved(to)]);
                }
                bench.button(at + by, false);
                for _ in 0..4 {
                    bench.frame(Vec::new());
                }
                let after = graph(&bench);
                assert_ne!(after, before, "{source:?} {by:?}");
                bench.undo();
                assert_eq!(graph(&bench), before, "{source:?} {by:?}");
                bench.press(Modifiers::COMMAND, Key::Y);
                assert_eq!(graph(&bench), after, "{source:?} {by:?}");
            }
        }
    }

    #[test]
    fn youtube_dragged_onto_the_graph_and_switched_on_its_node_goes_back_in_one_step_each() {
        let mut bench = Bench::new("undo-plugin");
        let id = bench.vizlet();
        let graph = |bench: &Bench| bench.app.library.vizlet(id).unwrap().graph.clone();
        let empty = graph(&bench);
        bench.drag("YouTube", pos2(600.0, 450.0));
        let dropped = graph(&bench);
        let plugin = dropped
            .nodes()
            .iter()
            .find(|node| matches!(node.kind, NodeKind::Plugin(_)))
            .expect("YouTube's node")
            .id;
        let plugin_node =
            |bench: &Bench| match graph(bench).node(plugin).map(|node| node.kind.clone()) {
                Some(NodeKind::Plugin(node)) => node,
                other => panic!("not a Plugin node: {other:?}"),
            };
        assert!(plugin_node(&bench).is_folded("membership"));

        // WHY: the graph settles on the node just dropped before its switches stay where drawn.
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
        let switch = crate::graph_editor::plugin_node::switch_id(id, plugin, "chat", "chat.count");
        let switch = bench
            .context
            .read_response(switch)
            .expect("the switch is drawn");
        let to_screen = bench.context.layer_transform_to_global(switch.layer_id);
        let at = to_screen.unwrap_or_default() * switch.rect.center();
        bench.frame(vec![Event::PointerMoved(at)]);
        bench.button(at, true);
        bench.button(at, false);
        bench.frame(Vec::new());
        assert!(plugin_node(&bench).is_on("chat.count"));
        bench.click("MEMBERSHIP");
        assert!(!plugin_node(&bench).is_folded("membership"));
        let opened = graph(&bench);

        bench.undo();
        assert!(plugin_node(&bench).is_folded("membership"), "folded again");
        assert!(plugin_node(&bench).is_on("chat.count"));
        bench.undo();
        assert_eq!(graph(&bench), dropped);
        bench.undo();
        assert_eq!(graph(&bench), empty);
        for _ in 0..3 {
            bench.press(Modifiers::COMMAND, Key::Y);
        }
        assert_eq!(graph(&bench), opened);
    }

    #[test]
    fn a_plugin_node_made_before_triggers_gets_their_pieces_and_undo_goes_on() {
        let mut bench = Bench::new("old-plugin-node");
        let id = bench.vizlet();
        let mut vizlet = bench.app.library.vizlet(id).unwrap().clone();
        let old = starvizion_model::PluginNode::new("youtube", "YouTube");
        let at = GraphPosition { x: 0.0, y: 0.0 };
        let kind = NodeKind::Plugin(old);
        let node = vizlet.graph.add_node(kind, at, &bench.app.library).unwrap();
        bench.app.gestures.single();
        bench.app.vizlet_changed(vizlet, By::User);
        bench.frame(Vec::new());
        bench.frame(Vec::new());
        let triggers = |bench: &Bench| {
            let graph = &bench.app.library.vizlet(id).unwrap().graph;
            match graph.node(node).map(|node| &node.kind) {
                Some(NodeKind::Plugin(plugin)) => Some(plugin.triggers().count()),
                _ => None,
            }
        };
        assert_eq!(triggers(&bench), Some(3));

        bench.undo();
        assert_eq!(triggers(&bench), None, "one step, with the node");
        bench.press(Modifiers::COMMAND, Key::Y);
        bench.frame(Vec::new());
        assert_eq!(triggers(&bench), Some(3));
    }

    #[test]
    fn an_item_clicked_into_the_canvas_formula_goes_back_in_one_step() {
        use starvizion_model::{Endpoint, FIELD_CANVAS, Look, Port, Synapse};

        let mut bench = Bench::new("undo-canvas-item");
        let id = bench.vizlet();
        let canvas = Engram::new(
            "Chat",
            Preset::named("Text canvas").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        let mut synapse = Synapse::new("Chat line");
        let object = synapse.add_object();
        let library = &mut bench.app.library;
        library.insert_engram(canvas.clone());
        library.insert_synapse(synapse.clone());
        let mut vizlet = library.vizlet(id).unwrap().clone();
        let graph = &mut vizlet.graph;
        let mut add = |kind, x| {
            let at = GraphPosition { x, y: -200.0 };
            graph.add_node(kind, at, library).unwrap()
        };
        let engram = add(NodeKind::Engram(canvas.id()), -900.0);
        let node = add(NodeKind::Synapse(synapse.id()), -300.0);
        let youtube = crate::plugins::new_node(starvizion_youtube::description());
        let youtube = add(NodeKind::Plugin(youtube), -1300.0);
        let fixed = |node| Endpoint {
            node,
            port: Port::Fixed,
        };
        let pin = Endpoint {
            node,
            port: Port::Pin(object),
        };
        graph.connect(fixed(engram), pin, library).unwrap();
        let socket = Endpoint {
            node,
            port: Port::Plugin,
        };
        graph.plug(fixed(youtube), socket, library).unwrap();
        bench.app.gestures.single();
        let parts = vec![Item::Engram(canvas), Item::Synapse(synapse.clone())];
        bench.app.library_changed(parts, By::User);
        bench.app.vizlet_changed(vizlet, By::User);
        bench.app.graph_editor.show_node(id, node);
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
        let formula = |bench: &Bench| {
            let synapse = bench.app.library.synapse(synapse.id()).unwrap();
            synapse.slots.formula(FIELD_CANVAS).map(str::to_owned)
        };

        bench.click("Chat Author");
        assert_eq!(formula(&bench).as_deref(), Some("YouTubeChatAuthor"));
        bench.undo();
        assert_eq!(formula(&bench), None);
        bench.press(Modifiers::COMMAND, Key::Y);
        assert_eq!(formula(&bench).as_deref(), Some("YouTubeChatAuthor"));
    }

    #[test]
    fn youtube_from_its_library_card_is_switched_in_selected_node_and_saved_with_its_switches() {
        let mut bench = Bench::new("library-plugin");
        let id = bench.vizlet();
        bench.click("Library · Selected Node · Vizlet Window");
        bench.click("Library");
        bench.click("Nodes");
        bench.double_click("Data from a program, read by name in formulas");
        let graph = |bench: &Bench| bench.app.library.vizlet(id).unwrap().graph.clone();
        let plugin_node = |bench: &Bench, at: usize| match &graph(bench).nodes()[at].kind {
            NodeKind::Plugin(node) => node.clone(),
            other => panic!("not a Plugin node: {other:?}"),
        };
        let first = plugin_node(&bench, 0);
        assert_eq!(
            (first.plugin.as_str(), first.name.as_str()),
            ("youtube", "YouTube")
        );
        assert!(first.is_on("chat.author") && first.is_folded("membership"));

        let node = graph(&bench).nodes()[0].id;
        bench.app.graph_editor.show_node(id, node);
        bench.click("Selected Node");
        let place = crate::graph_editor::plugin_node::rows_place(id, node).with("panel");
        let switch = place.with("chat").with("in_synapse").with("chat.count");
        let switch = bench
            .context
            .read_response(switch)
            .expect("Selected Node has the switch");
        let at = switch.rect.center();
        bench.frame(vec![Event::PointerMoved(at)]);
        bench.button(at, true);
        bench.button(at, false);
        bench.frame(Vec::new());
        assert!(plugin_node(&bench, 0).is_on("chat.count"), "switched there");
        bench.undo();
        assert!(!plugin_node(&bench, 0).is_on("chat.count"), "undone");
        bench.press(Modifiers::COMMAND, Key::Y);
        assert!(plugin_node(&bench, 0).is_on("chat.count"), "redone");

        let square = crate::graph_editor::plugin_node::pick_square(
            place,
            "superchat",
            "superchat.showing",
            "1",
        );
        let square = bench.context.read_response(square);
        let at = square.expect("Selected Node has the squares").rect.center();
        let is_picked = |bench: &Bench| plugin_node(bench, 0).is_picked("superchat.showing", "1");
        bench.frame(vec![Event::PointerMoved(at)]);
        bench.button(at, true);
        bench.button(at, false);
        bench.frame(Vec::new());
        assert!(!is_picked(&bench), "clicked off");
        bench.undo();
        assert!(is_picked(&bench), "undone");
        bench.press(Modifiers::COMMAND, Key::Y);
        assert!(!is_picked(&bench), "redone");

        bench.click("Save to Library");
        bench.restart();
        let saved = bench.app.user_library.saved();
        assert_eq!(
            (saved[0].kind, saved[0].name.as_str()),
            (SavedKind::Plugin, "YouTube")
        );
        let card = saved[0].clone();
        bench.app.panel_action(PanelAction::Use(card));
        bench.until(Bench::is_idle);
        let copy = plugin_node(&bench, 1);
        assert!(copy.is_on("chat.count"), "the copy keeps its switches");
        assert!(
            !copy.is_picked("superchat.showing", "1"),
            "and its picks, after a restart"
        );
        assert_eq!(copy.name, "YouTube", "and its plugin's name");
    }

    #[test]
    fn a_formula_typed_and_a_value_added_or_taken_away_go_back_in_one_step_each() {
        let mut bench = Bench::new("undo-custom-shape");
        let id = bench.vizlet();
        bench.click("+ Engram");
        bench.press(Modifiers::NONE, Key::Escape);
        let graph = &bench.app.library.vizlet(id).unwrap().graph;
        let NodeKind::Engram(item) = graph.nodes()[0].kind else {
            panic!("not an Engram");
        };
        let engram = |bench: &Bench| bench.app.library.engram(item).unwrap().clone();
        let mut flower = engram(&bench);
        flower.apply_preset(Preset::named("Custom formula").unwrap());
        bench.app.gestures.single();
        bench.app.library.insert_engram(flower.clone());
        let changed = vec![Item::Engram(flower)];
        bench.app.library_changed(changed, By::User);
        for _ in 0..4 {
            bench.frame(Vec::new());
        }

        let field = |bench: &Bench, id: Id| {
            let field = bench.context.read_response(id).unwrap();
            let to_screen = bench.context.layer_transform_to_global(field.layer_id);
            to_screen.unwrap_or_default() * field.rect.center()
        };
        let click = |bench: &mut Bench, at: Pos2| {
            bench.frame(vec![Event::PointerMoved(at)]);
            bench.button(at, true);
            bench.button(at, false);
            bench.frame(Vec::new());
        };
        let goes_back = |bench: &mut Bench, before: &Engram| {
            let after = engram(bench);
            assert_ne!(after, *before);
            bench.undo();
            assert_eq!(engram(bench), *before);
            bench.press(Modifiers::COMMAND, Key::Y);
            assert_eq!(engram(bench), after);
        };

        let before = engram(&bench);
        let name = field(&bench, engram_rows::your_value_id(&before, Place::Node));
        click(&mut bench, name);
        for letter in ["S", "p", "i", "k", "e"] {
            bench.frame(vec![Event::Text(letter.to_owned())]);
        }
        bench.press(Modifiers::NONE, Key::Enter);
        assert!(engram(&bench).is_added_value("Spike"));
        goes_back(&mut bench, &before);

        let before = engram(&bench);
        let remove = field(
            &bench,
            engram_rows::remove_id(&before, Place::Node, "Spike"),
        );
        click(&mut bench, remove);
        assert!(!engram(&bench).is_added_value("Spike"));
        goes_back(&mut bench, &before);

        let before = engram(&bench);
        let formula = engram_rows::starcalc_id(&before);
        if bench.context.read_response(formula).is_none() {
            // The right column starts folded.
            bench.click("Library · Selected Node · Vizlet Window");
            for _ in 0..4 {
                bench.frame(Vec::new());
            }
        }
        let formula = field(&bench, formula);
        click(&mut bench, formula);
        for letter in ["\n", "S", "i", "z", "e", "=", "7"] {
            bench.frame(vec![Event::Text(letter.to_owned())]);
        }
        let empty = pos2(20.0, 1090.0);
        click(&mut bench, empty);
        assert_ne!(engram(&bench).custom_formula(), before.custom_formula());
        goes_back(&mut bench, &before);
    }

    /// A Vizlet whose one Engram goes through two Synapses into the Vizlet, its graph's
    /// tab open. Returns the Vizlet and the Engram.
    fn an_engram_through_two_synapses(bench: &mut Bench) -> (VizletId, EngramId) {
        use starvizion_model::{Endpoint, Port, Synapse};
        let id = bench.vizlet();
        bench.click("+ Engram");
        bench.press(Modifiers::NONE, Key::Escape);
        let library = &mut bench.app.library;
        let mut vizlet = library.vizlet(id).unwrap().clone();
        let engram_node = vizlet.graph.nodes()[0].id;
        let NodeKind::Engram(engram) = vizlet.graph.nodes()[0].kind else {
            panic!("not an Engram");
        };
        let mut layers = Vec::new();
        let end = |node, port| Endpoint { node, port };
        // WHY: apart, as which of two nodes on one another is in front is not always the same.
        for (name, x) in [("First", 600.0), ("Second", 1200.0)] {
            let at = GraphPosition { x, y: 600.0 };
            let mut synapse = Synapse::new(name);
            synapse.add_object();
            let object = Port::Pin(synapse.objects()[0]);
            let kind = NodeKind::Synapse(synapse.id());
            library.insert_synapse(synapse);
            let node = vizlet.graph.add_node(kind, at, library).unwrap();
            let graph = &mut vizlet.graph;
            graph
                .connect(end(engram_node, Port::Fixed), end(node, object), library)
                .unwrap();
            layers.push(node);
        }
        vizlet.graph.set_layers(layers, library).unwrap();
        bench.app.vizlet_changed(vizlet, By::User);
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
        (id, engram)
    }

    /// The backups there are, once `count` are listed: the newest first, and whether each is the user's own.
    fn backups_of(bench: &mut Bench, count: usize) -> Vec<bool> {
        bench.until(|app| app.backups.state().list.len() == count);
        let list = bench.app.backups.state().list;
        let own = starvizion_model::BackupKind::Own;
        list.iter().map(|backup| backup.kind == own).collect()
    }

    #[test]
    fn a_start_backs_up_what_there_is_once_a_day_and_back_up_now_has_the_last_change() {
        let mut bench = Bench::new("app-backup");
        bench.click("⚙");
        bench.until(|_| true);
        assert!(bench.has_text("No backups yet."));
        bench.click("Back up now");
        assert!(!bench.app.backups.state().is_making, "nothing to back up");
        bench.click("Close");
        let id = bench.vizlet();
        bench.restart();
        assert_eq!(backups_of(&mut bench, 1), [false]);

        bench.rename(id, "Gauge");
        bench.click("⚙");
        bench.click("Back up now");
        assert_eq!(
            backups_of(&mut bench, 2).iter().filter(|own| **own).count(),
            1
        );
        assert!(bench.has_text("· yours ·") && bench.has_text("· automatic ·"));
        assert!(bench.has_text("Back up now"), "another can be made");
        let list = bench.app.backups.state().list;
        let own = list
            .iter()
            .find(|one| one.kind == starvizion_model::BackupKind::Own);
        let file = std::fs::File::open(&own.unwrap().path).unwrap();
        let aside = bench.folder.file().with_file_name("from-backup.db");
        let mut inside = zip::ZipArchive::new(file).unwrap();
        let mut copy = std::fs::File::create(&aside).unwrap();
        std::io::copy(&mut inside.by_name("starvizion.db").unwrap(), &mut copy).unwrap();
        let summaries = Database::open(&aside).unwrap().summaries().unwrap();
        assert_eq!(summaries[0].name, "Gauge");

        bench.click("Close");
        bench.restart();
        // WHY: looked at again on purpose, after what the start asked for.
        bench.app.backups.look();
        assert_eq!(backups_of(&mut bench, 2).len(), 2);
    }

    #[test]
    fn a_backup_that_fails_is_a_problem_until_one_is_made() {
        let mut bench = Bench::new("app-backup-fails");
        bench.vizlet();
        let backups = folders(bench.folder.file()).backups();
        // WHY: dropping the one there waits until it is done with the folder.
        let paths = folders(bench.folder.file());
        bench.app.backups = BackupMaker::start(&bench.context, &paths);
        std::fs::remove_dir(&backups).unwrap();
        std::fs::write(&backups, "a file where the folder goes").unwrap();
        bench.restart();
        bench.until(|app| app.backups.problem().is_some());
        assert!(bench.has_text("Problems (1)"));

        std::fs::remove_file(&backups).unwrap();
        bench.click("⚙");
        assert!(bench.has_text("The last backup was not made"));
        bench.click("Back up now");
        bench.until(|app| app.backups.problem().is_none());
        assert!(bench.has_text("· yours ·"));
    }

    /// Everything about putting back.
    impl Bench {
        /// Makes a backup, and opens it on its page in Settings, which stays open.
        fn look_into_a_new_backup(&mut self) {
            self.click("⚙");
            let before = self.app.backups.state().list.len();
            self.click("Back up now");
            self.until(|app| app.backups.state().list.len() > before);
            self.open_own_backup();
        }

        /// Opens the newest backup of the user's own, with Settings open.
        fn open_own_backup(&mut self) {
            let line = self
                .texts
                .iter()
                .find(|(text, _)| text.contains("· yours ·"));
            let line = line.unwrap().0.clone();
            self.click(&line);
            self.until(|app| {
                let opened = app.backups.state().opened;
                opened.is_some_and(|opened| !opened.is_busy)
            });
            self.settle();
        }

        /// The dialog is centred again, a frame after what is in it changed its size.
        fn settle(&mut self) {
            for _ in 0..3 {
                self.frame(Vec::new());
            }
        }

        /// Clicks a button of the page, and waits until it is done. Returns what is said then.
        fn put_back(&mut self, button: &str) -> Result<String, String> {
            self.click(button);
            self.until(|app| app.backups.state().said.is_some());
            self.settle();
            self.app.backups.state().said.unwrap()
        }
    }

    #[test]
    fn a_deleted_vizlet_out_of_a_backup_changes_no_other_and_is_undone_and_redone() {
        let mut bench = Bench::new("app-put-back");
        let other = bench.vizlet();
        let id = bench.vizlet();
        bench.click("+ Engram");
        bench.press(Modifiers::NONE, Key::Enter);
        bench.rename(id, "Gauge");
        bench.look_into_a_new_backup();
        assert!(bench.has_text("Put back a copy"), "both are still there");
        bench.click("Close");
        assert!(bench.app.backups.state().opened.is_none());
        let whole = bench.app.library.whole_vizlet(id).unwrap();
        bench.app.delete_vizlet(id);
        bench.rename(other, "Gauge");
        let others = bench.app.library.whole_vizlet(other).unwrap();

        bench.click("⚙");
        bench.open_own_backup();
        let said = bench.put_back("Put back");
        assert_eq!(said, Ok("\"Gauge 2\" is back, switched off.".to_owned()));
        assert!(bench.has_text("✔ \"Gauge 2\" is back, switched off."));
        assert!(!bench.app.windows.is_on(id), "it was on");
        assert_eq!(bench.app.library.whole_vizlet(other), Some(others.clone()));
        bench.click("Close");

        bench.app.go(Way::Undo);
        assert!(!bench.app.library.has_vizlet(id));
        bench.app.go(Way::Redo);
        assert!(!bench.app.windows.is_on(id));
        bench.restart();
        assert_eq!(bench.name(id).as_deref(), Some("Gauge 2"));
        assert_eq!(bench.app.library.whole_vizlet(other), Some(others));
        bench.app.open_in_editor(id);
        bench.until(|app| app.library.vizlet(id).is_some());
        let mut back = bench.app.library.whole_vizlet(id).unwrap();
        back.vizlet.name = "Gauge".to_owned();
        assert_eq!(back, whole);
    }

    #[test]
    fn a_vizlet_that_is_still_there_gets_a_copy_beside_it_and_so_does_a_thing_in_the_library() {
        let (mut bench, id) = Bench::with_a_saved_vizlet("app-put-back-copy");
        let saved = bench.app.user_library.saved()[0].id;
        bench.look_into_a_new_backup();
        let whole = bench.app.library.whole_vizlet(id);

        bench.put_back("Put back a copy").unwrap();
        assert_eq!(bench.vizlets(), 2);
        assert_eq!(bench.app.library.whole_vizlet(id), whole);
        bench.click("Close");
        bench.app.go(Way::Undo);
        assert_eq!(bench.vizlets(), 1);

        bench.app.backups.look();
        bench.click("⚙");
        bench.open_own_backup();
        bench.app.backups.take(crate::backups::Wanted::Saved(saved));
        bench.until(|app| app.user_library.saved().len() == 2);
        assert!(bench.app.user_library.get(saved).is_some());
        assert_eq!(bench.app.user_library.saved()[1].name, "Gauge 2");
        bench.app.go(Way::Undo);
        assert_eq!(bench.app.user_library.saved().len(), 1);
    }

    #[test]
    fn everything_put_back_is_there_after_a_restart_and_what_was_is_in_a_backup() {
        let mut bench = Bench::new("app-put-back-all");
        let id = bench.vizlet();
        bench.rename(id, "Before");
        let make = HoloFrameAction::New(Some(id));
        bench.app.holoframe_action(make);
        let racing = bench.app.library.holoframes().next().unwrap().clone();
        let turn_on = HoloFrameAction::Switch(racing.id(), true);
        bench.app.holoframe_action(turn_on);
        bench.frame(Vec::new());
        bench.look_into_a_new_backup();
        bench.click("Close");
        let delete = HoloFrameAction::Delete(racing.id());
        bench.app.holoframe_action(delete);
        let since = bench.vizlet();
        bench.rename(id, "After");

        bench.click("⚙");
        bench.open_own_backup();
        bench.click("Put everything back…");
        assert!(bench.has_text("Undo cannot take this back."));
        bench.settle();
        bench.click("Cancel");
        assert_eq!(bench.name(id).as_deref(), Some("After"));
        bench.settle();
        bench.click("Put everything back…");
        bench.settle();
        let said = bench.put_back("Put everything back");
        assert_eq!(said, Ok("Everything in the backup is back.".to_owned()));

        let check = |bench: &Bench| {
            assert_eq!(bench.name(id).as_deref(), Some("Before"));
            assert!(!bench.app.library.has_vizlet(since));
            assert_eq!(bench.app.windows.switched_on(), [id], "as it was on then");
            assert_eq!(bench.app.library.holoframe(racing.id()), Some(&racing));
            assert!(bench.app.windows.on().has_holoframe(racing.id()));
            let open: Vec<VizletId> = bench.app.graph_editor.open_vizlets().collect();
            assert_eq!(open, [id]);
        };
        check(&bench);
        assert!(!bench.lit(Way::Undo));
        assert!(bench.app.autosave.is_ok());
        assert!(!bench.app.library_panel.template_vizlets().is_empty());
        let data = bench.app.database_path.parent().unwrap().to_owned();
        let left = std::fs::read_dir(&data)
            .unwrap()
            .map(|entry| entry.unwrap());
        let left: Vec<_> = left.map(|entry| entry.file_name()).collect();
        let is_old = |name: &std::ffi::OsString| name.display().to_string().contains("-old-");
        assert!(!left.iter().any(is_old), "{left:?}");
        bench.click("Close");
        bench.restart();
        check(&bench);

        // What was there before is in the newest backup.
        bench.app.backups.look();
        bench.until(|app| app.backups.state().list.len() >= 2);
        let list = bench.app.backups.state().list;
        let own =
            |backup: &&starvizion_model::Backup| backup.kind == starvizion_model::BackupKind::Own;
        let newest = list.iter().find(own).unwrap().clone();
        bench.app.backups.open(newest);
        bench.until(|app| {
            let opened = app.backups.state().opened.unwrap();
            opened.contents.is_some()
        });
        let contents = bench.app.backups.state().opened.unwrap().contents.unwrap();
        let mut names: Vec<_> = contents.vizlets.iter().map(|v| (v.id, &*v.name)).collect();
        names.retain(|&(vizlet, _)| vizlet == id);
        assert_eq!(names, [(id, "After")]);
        assert_eq!(contents.vizlets.len(), 2);
    }

    #[test]
    fn when_everything_cannot_be_put_back_all_stays_as_it_was_and_is_still_saved() {
        let mut bench = Bench::new("app-put-back-fails");
        let id = bench.vizlet();
        bench.rename(id, "Before");
        bench.look_into_a_new_backup();
        bench.click("Close");
        bench.rename(id, "After");
        bench.click("⚙");
        bench.open_own_backup();

        // The database that was got ready is gone when it is to take the place of the other.
        let backups = folders(bench.folder.file()).backups();
        let maker = &bench.app.backups;
        maker.take_everything(bench.app.autosave.as_ref().unwrap().save_now());
        let database = backups.join("opened").join("starvizion.db");
        for _ in 0..1000 {
            // WHY: the app takes it only in a frame, and none is drawn here.
            if bench.app.backups.state().list.len() >= 2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        std::fs::remove_file(database).unwrap();
        bench.until(|app| app.backups.state().said.is_some());

        let said = bench.app.backups.state().said.unwrap().unwrap_err();
        assert!(said.starts_with("Nothing was put back:"), "{said}");
        assert_eq!(bench.name(id).as_deref(), Some("After"));
        bench.rename(id, "Later");
        bench.restart();
        assert_eq!(bench.name(id).as_deref(), Some("Later"));
    }

    #[test]
    fn a_damaged_backup_is_refused_on_its_page_and_changes_nothing() {
        let mut bench = Bench::new("app-put-back-damaged");
        let id = bench.vizlet();
        let backups = folders(bench.folder.file()).backups();
        std::fs::create_dir_all(&backups).unwrap();
        std::fs::write(backups.join("Broken.svb"), "not a backup").unwrap();
        bench.click("⚙");
        bench.until(|app| !app.backups.state().list.is_empty());
        bench.click("Broken · yours · 1 KB");
        bench.until(|app| app.backups.state().said.is_some());
        bench.settle();
        assert!(bench.has_text("⚠ It was not opened: the file is damaged"));
        assert!(!bench.has_text("Put everything back"));
        bench.click("‹ Back");
        assert!(bench.has_text("Back up now") && !bench.has_text("It was not opened"));
        assert!(bench.app.library.has_vizlet(id));
    }

    #[test]
    fn a_sound_that_nothing_uses_goes_at_the_next_start() {
        let mut bench = Bench::new("app-unused-sound");
        let sounds = folders(bench.folder.file()).sounds();
        std::fs::create_dir_all(&sounds).unwrap();
        std::fs::write(sounds.join("unused.wav"), "unused").unwrap();
        bench.frame(Vec::new());
        assert!(sounds.join("unused.wav").exists());
        bench.restart();
        assert!(!sounds.join("unused.wav").exists());
    }

    #[test]
    fn a_sound_chosen_is_on_its_engram_and_when_its_file_is_gone_the_link_stays_and_is_a_problem() {
        let mut bench = Bench::new("app-sound");
        let id = bench.vizlet();
        bench.click("+ Engram");
        bench.press(Modifiers::NONE, Key::Escape);
        let node = bench.app.library.vizlet(id).unwrap().graph.nodes()[0].clone();
        let NodeKind::Engram(horn) = node.kind else {
            panic!("not an Engram");
        };
        let mut engram = bench.app.library.engram(horn).unwrap().clone();
        engram.name = "Horn".to_owned();
        engram.apply_preset(starvizion_model::Preset::named("Audio").unwrap());
        bench.app.library.insert_engram(engram.clone());
        (bench.app).library_changed(vec![Item::Engram(engram)], By::User);
        let own = bench.folder.file().with_file_name("horn.wav");
        let beep = include_bytes!("../../sound/tests/files/beep.wav");
        std::fs::write(&own, beep).unwrap();
        bench.app.sounds.choose_at(horn, &own);
        let file = |app: &StarVizionApp| {
            let engram = app.library.engram(horn)?;
            engram.sound_file().map(ToString::to_string)
        };
        bench.until(|app| file(app).is_some());
        assert_eq!(file(&bench.app).unwrap(), "horn.wav");
        assert!(bench.has_text("Listen") && bench.has_text("horn.wav"));
        assert!(bench.has_text("Problems"));
        bench.undo();
        assert_eq!(file(&bench.app), None);
        bench.app.go(Way::Redo);
        assert_eq!(file(&bench.app).unwrap(), "horn.wav");

        let copy = folders(bench.folder.file()).sounds().join("horn.wav");
        std::fs::remove_file(&copy).unwrap();
        bench.restart();
        let problems = |app: &StarVizionApp| app.sounds.problems(&app.library, &[id]);
        bench.until(|app| !problems(app).is_empty());
        let said = Problem {
            vizlet: bench.name(id).unwrap(),
            node: Some("Horn".to_owned()),
            message: "horn.wav is missing".to_owned(),
            place: Some(InGraph {
                vizlet: id,
                node: Some(node.id),
            }),
        };
        assert_eq!(problems(&bench.app), [said]);
        assert_eq!(file(&bench.app).unwrap(), "horn.wav", "the link stays");
        assert!(bench.has_text("Problems (1)") && bench.has_text("⚠ horn.wav is missing"));

        std::fs::write(&copy, beep).unwrap();
        bench.app.switch(id, false);
        bench.frame(Vec::new());
        assert_eq!(problems(&bench.app).len(), 1, "it is not read again yet");
        bench.app.switch(id, true);
        bench.until(|app| problems(app).is_empty());
    }

    #[test]
    fn try_super_chat_plays_the_audio_and_mute_stops_it_and_is_there_after_a_restart() {
        use starvizion_model::{Endpoint, Port, Synapse};
        let mut bench = Bench::new("app-event-sound");
        // WHY: the test makes no noise.
        bench.app.settings.set_volume(0.0);
        let id = bench.vizlet();
        let own = bench.folder.file().with_file_name("horn.wav");
        std::fs::write(&own, include_bytes!("../../sound/tests/files/beep.wav")).unwrap();
        let look = starvizion_model::Look::solid(Rgba::WHITE);
        let horn = Engram::new("Horn", Preset::named("Audio").unwrap(), look);
        let engram = horn.id();
        let mut synapse = Synapse::new("Alert");
        let object = Port::Pin(synapse.add_object());
        let youtube = crate::plugins::new_node(starvizion_youtube::description());
        let mut triggers = youtube.triggers();
        let trigger = triggers.find(|(_, item)| *item == "superchat.showing");
        let trigger = Port::Trigger(trigger.unwrap().0);
        drop(triggers);
        let library = &mut bench.app.library;
        let mut vizlet = library.vizlet(id).unwrap().clone();
        let graph = &mut vizlet.graph;
        let kinds = [
            NodeKind::Engram(engram),
            NodeKind::Synapse(synapse.id()),
            NodeKind::Plugin(youtube),
        ];
        library.insert_engram(horn);
        library.insert_synapse(synapse);
        let at = GraphPosition { x: 0.0, y: 0.0 };
        let [horn, alert, youtube] = kinds.map(|kind| graph.add_node(kind, at, library).unwrap());
        let end = |node, port| Endpoint { node, port };
        graph
            .connect(end(horn, Port::Fixed), end(alert, object), library)
            .unwrap();
        let on = [(end(youtube, trigger), "SuperChat".to_owned())];
        let size = vizlet.window.size;
        crate::when_pressed::plug(graph, library, alert, &on, size).unwrap();
        bench.app.vizlet_changed(vizlet, By::User);
        bench.app.sounds.choose_at(engram, &own);
        bench.frame(Vec::new());
        assert_eq!(bench.app.sounds.played(), []);

        crate::plugins::Control::try_event(&mut bench.app.streams.youtube, "superchat");
        bench.frame(Vec::new());
        let played = bench.app.sounds.played();
        assert_eq!(played.len(), 1);
        assert_eq!((played[0].0, played[0].1), (id, engram));

        bench.click("🔊");
        bench.until(|app| app.sounds.played()[0].2);
        bench.app.switch(id, false);
        bench.frame(Vec::new());
        assert_eq!(bench.app.sounds.played(), []);
        bench.restart();
        assert!(bench.has_text("🔇") && !bench.has_text("🔊"));
        bench.click("🔇");
        assert!(!bench.app.settings.settings().is_muted);
    }

    #[test]
    fn twitch_is_tried_from_its_icon_without_signing_in_and_its_chat_reaches_a_vizlet() {
        use starvizion_model::{Endpoint, FIELD_CANVAS, Port};
        use starvizion_streaming::Feed as _;
        let mut bench = Bench::new("twitch");
        let (id, _) = an_engram_through_two_synapses(&mut bench);
        bench.click("Twitch");
        assert!(bench.has_text("⏺ Not connected."));
        assert!(!bench.has_text("Signed in as"));

        let mut vizlet = bench.app.library.vizlet(id).unwrap().clone();
        let synapse = vizlet.graph.layers()[0];
        let mut twitch = crate::plugins::new_node(starvizion_twitch::description());
        twitch.switch("chat.history", true);
        let at = GraphPosition { x: 0.0, y: 1200.0 };
        let library = &mut bench.app.library;
        let twitch = (vizlet.graph)
            .add_node(NodeKind::Plugin(twitch), at, library)
            .unwrap();
        let end = |node, port| Endpoint { node, port };
        let (from, to) = (end(twitch, Port::Fixed), end(synapse, Port::Plugin));
        vizlet.graph.plug(from, to, library).unwrap();
        let NodeKind::Synapse(synapse) = vizlet.graph.node(synapse).unwrap().kind else {
            panic!("not a Synapse");
        };
        let mut synapse = library.synapse(synapse).unwrap().clone();
        synapse
            .slots
            .set_formula(FIELD_CANVAS, Some("TwitchChatHistory"));
        library.insert_synapse(synapse);
        bench.app.vizlet_changed(vizlet, By::User);
        for _ in 0..2 {
            bench.click("Try chat line");
        }
        assert!(!bench.has_text("does not have"), "the name is known");
        let streams = bench.app.streams.now();
        let list = streams.plugins();
        let node = bench.app.library.vizlet(id).unwrap().graph.node(twitch);
        let Some(NodeKind::Plugin(node)) = node.map(|node| &node.kind) else {
            panic!("not a plugin");
        };
        let shown = Plugins::new(&list).value(node, "chat.history");
        let Some(starvizion_starcalc::Value::Text(shown)) = shown else {
            panic!("{shown:?}");
        };
        assert!(shown.starts_with("starvizion_test: o7 Commander!\nLongRangeLarry: "));

        let both = crate::plugins::new_node(starvizion_streaming::MixedChat::description());
        let both = Plugins::new(&list).value(&both, "chat.history");
        let Some(starvizion_starcalc::Value::Text(both)) = both else {
            panic!("{both:?}");
        };
        assert!(both.starts_with("TW starvizion_test: o7 Commander!\nTW LongRangeLarry: "));
    }

    /// Where the widget `id` is on screen.
    fn on_screen(bench: &Bench, id: Id) -> Pos2 {
        let widget = bench.context.read_response(id).unwrap();
        let to_screen = bench.context.layer_transform_to_global(widget.layer_id);
        to_screen.unwrap_or_default() * widget.rect.center()
    }

    fn click_at(bench: &mut Bench, at: Pos2) {
        bench.frame(vec![Event::PointerMoved(at)]);
        bench.button(at, true);
        bench.button(at, false);
        bench.frame(Vec::new());
    }

    #[test]
    fn edit_opens_the_engram_in_a_tab_whose_tiles_change_it_in_both_synapses() {
        use starvizion_render::Primitive;
        let mut bench = Bench::new("engram-editor");
        let (id, engram) = an_engram_through_two_synapses(&mut bench);
        let shapes = |bench: &Bench| {
            let picture = bench.app.runtime.picture(id).unwrap();
            let shape = |layer: &starvizion_render::Layer| match layer.primitive {
                Primitive::Ellipse { .. } => "ellipse",
                Primitive::Rectangle { .. } => "rectangle",
                _ => "other",
            };
            picture.layers.iter().map(shape).collect::<Vec<_>>()
        };
        assert_eq!(shapes(&bench), ["ellipse", "ellipse"]);
        let graph_was = bench.app.graph_editor.places().get(&id.into()).copied();
        let tab = EditorTab::Engram { vizlet: id, engram };

        bench.click("Edit");
        assert_eq!(bench.app.graph_editor.focused_tab(), Some(tab));
        assert!(bench.has_text("SHAPES"), "the shapes are in the left pane");
        assert!(
            bench.has_text("⏵ Input sources"),
            "folded to one line above them"
        );
        assert!(bench.has_text("PREVIEW"), "and the preview is there");
        for gone in ["Engram alone", "VIZLET"] {
            assert!(!bench.has_text(gone), "{gone}");
        }

        let square = on_screen(&bench, engram_editor::tile_id("Square"));
        click_at(&mut bench, square);
        let engram_now = |bench: &Bench| bench.app.library.engram(engram).unwrap().clone();
        assert_eq!(engram_now(&bench).preset(), "Square");
        assert_eq!(
            shapes(&bench),
            ["rectangle", "rectangle"],
            "the window shows it at once"
        );

        bench.undo();
        assert_eq!(engram_now(&bench).preset(), "Circle");
        assert_eq!(
            bench.app.graph_editor.focused_tab(),
            Some(tab),
            "Undo stays on its tab"
        );

        bench.app.graph_editor.open(id, &bench.app.library);
        for _ in 0..3 {
            bench.frame(Vec::new());
        }
        assert_eq!(
            bench.app.graph_editor.places().get(&id.into()).copied(),
            graph_was
        );
        bench.click("Edit");
        assert_eq!(bench.app.graph_editor.focused_tab(), Some(tab));
        let layout = bench.app.graph_editor.layout();
        let open = layout.iter_all_tabs().filter(|(_, open)| **open == tab);
        assert_eq!(open.count(), 1, "Edit again goes to the open tab");
    }

    /// One of two Synapses, opened in its editor with Edit. Returns the Vizlet, the Engram in both, and
    /// the Synapse's node.
    fn a_synapse_in_its_tab(bench: &mut Bench) -> (VizletId, EngramId, NodeId) {
        let (id, engram) = an_engram_through_two_synapses(bench);
        let mut faint = bench.app.library.engram(engram).unwrap().clone();
        faint.set_in_synapse("FillAlpha", true);
        bench.app.library.insert_engram(faint.clone());
        (bench.app).library_changed(vec![Item::Engram(faint)], By::User);
        bench.click("Fit all");
        for _ in 0..3 {
            bench.frame(Vec::new());
        }
        let edits = bench.texts.iter().filter(|(text, _)| text == "Edit");
        let lowest = edits.max_by(|a, b| a.1.y.total_cmp(&b.1.y)).unwrap().1;
        click_at(bench, lowest);
        for _ in 0..3 {
            bench.frame(Vec::new());
        }
        let tab = bench.app.graph_editor.focused_tab().unwrap();
        assert!(matches!(tab, EditorTab::Synapse { .. }), "{tab:?}");
        let graph = &bench.app.library.vizlet(id).unwrap().graph;
        (id, engram, tab.node_on(graph).unwrap())
    }

    #[test]
    fn a_synapses_tab_shows_what_is_attached_its_node_and_its_preview() {
        let mut bench = Bench::new("synapse-editor");
        let (id, engram, node) = a_synapse_in_its_tab(&mut bench);
        for shown in [
            "ENGRAMS",
            "SIGNALS",
            "Synapse properties",
            "PREVIEW",
            "WHAT IT DRAWS",
        ] {
            assert!(bench.has_text(shown), "{shown} in {:?}", bench.texts);
        }
        assert!(!bench.has_text("SYNAPSES"), "none is plugged into it");

        let editor = synapse_editor::editor_id(id, node);
        for words in [place_synapse::WHOSE, place_synapse::FILLS] {
            assert!(bench.has_text(words), "{words}");
        }
        let window = bench.app.library.vizlet(id).unwrap().window.clone();
        let width = on_screen(&bench, place_synapse::box_id(editor, "SynapseWidth"));
        // WHY: left of the middle, which is close to the arrows.
        click_at(&mut bench, width - vec2(12.0, 0.0));
        bench.press(Modifiers::COMMAND, Key::A);
        bench.frame(vec![Event::Text("50".to_owned())]);
        bench.press(Modifiers::NONE, Key::Enter);
        bench.frame(Vec::new());
        let drawn = bench.app.runtime.area(id, node).unwrap().size.width;
        assert_eq!(
            drawn,
            f64::from(window.size.width()) / 2.0,
            "in the real window"
        );
        let now = &bench.app.library.vizlet(id).unwrap().window;
        assert_eq!(*now, window, "the Vizlet keeps its own");
        assert!(!bench.has_text(place_synapse::FILLS));

        bench.click("Close up");
        bench.click("In the Vizlet window");
        let tile = on_screen(&bench, synapse_editor::tile_id(editor, "New Circle"));
        click_at(&mut bench, tile);
        bench.click("Edit");
        let engrams = EditorTab::Engram { vizlet: id, engram };
        assert_eq!(bench.app.graph_editor.focused_tab(), Some(engrams));
    }

    #[test]
    fn a_circle_made_a_text_canvas_beside_youtube_shows_the_chat_and_one_undo_takes_it_back() {
        use starvizion_model::{Endpoint, FIELD_CANVAS, Port};
        let mut bench = Bench::new("first-chat");
        let (id, engram) = an_engram_through_two_synapses(&mut bench);
        let mut vizlet = bench.app.library.vizlet(id).unwrap().clone();
        let first = vizlet.graph.layers()[0];
        let youtube = crate::plugins::new_node(starvizion_youtube::description());
        let at = GraphPosition { x: 0.0, y: 1200.0 };
        let library = &bench.app.library;
        let youtube = (vizlet
            .graph
            .add_node(NodeKind::Plugin(youtube), at, library))
        .unwrap();
        let end = |node, port| Endpoint { node, port };
        let (from, to) = (end(youtube, Port::Fixed), end(first, Port::Plugin));
        vizlet.graph.plug(from, to, library).unwrap();
        bench.app.gestures.single();
        bench.app.vizlet_changed(vizlet, By::User);
        bench.frame(Vec::new());
        // The Engram's name, the text of each Synapse, and whether History is on.
        let now = |bench: &Bench| {
            let library = &bench.app.library;
            let graph = &library.vizlet(id).unwrap().graph;
            let text = |&node: &NodeId| match graph.node(node).unwrap().kind {
                NodeKind::Synapse(id) => {
                    let slots = &library.synapse(id).unwrap().slots;
                    slots.formula(FIELD_CANVAS).map(str::to_owned)
                }
                _ => panic!("not a Synapse"),
            };
            let texts: Vec<_> = graph.layers().iter().map(text).collect();
            let NodeKind::Plugin(plugin) = &graph.node(youtube).unwrap().kind else {
                panic!("not a plugin");
            };
            let name = library.engram(engram).unwrap().name.clone();
            (name, texts, plugin.is_on("chat.history"))
        };
        let before = ("New Circle".to_owned(), vec![None, None], false);
        assert_eq!(now(&bench), before);

        bench.click("Edit");
        let tile = on_screen(&bench, engram_editor::tile_id("Text canvas"));
        click_at(&mut bench, tile);
        let history = Some("YouTubeChatHistory".to_owned());
        let shown = ("New Text canvas".to_owned(), vec![history, None], true);
        assert_eq!(now(&bench), shown, "only where YouTube is");

        bench.undo();
        assert_eq!(now(&bench), before);
        bench.press(Modifiers::COMMAND, Key::Y);
        assert_eq!(now(&bench), shown);
    }

    #[test]
    fn a_setting_changed_under_the_tiles_changes_the_engram_and_a_row_shows_its_value_now() {
        let mut bench = Bench::new("synapse-settings");
        let (id, engram, node) = a_synapse_in_its_tab(&mut bench);
        let editor = synapse_editor::editor_id(id, node);
        let tile = on_screen(&bench, synapse_editor::tile_id(editor, "New Circle"));
        click_at(&mut bench, tile);
        let now = |bench: &Bench| bench.app.library.engram(engram).unwrap().clone();
        let width = engram_rows::number_id(&now(&bench), Place::Panel, "Width");
        let width = on_screen(&bench, width) - vec2(12.0, 0.0);
        click_at(&mut bench, width);
        bench.press(Modifiers::COMMAND, Key::A);
        bench.frame(vec![Event::Text("70".to_owned())]);
        bench.press(Modifiers::NONE, Key::Enter);
        let engram_now = now(&bench);
        let setting = engram_now.setting("Width").unwrap();
        assert_eq!(setting, starvizion_model::SettingValue::Number(70.0));

        let mut brighter = now(&bench);
        brighter.look.fill_alpha = 0.75;
        bench.app.library.insert_engram(brighter.clone());
        bench
            .app
            .library_changed(vec![Item::Engram(brighter)], By::User);
        bench.frame(Vec::new());
        bench.frame(Vec::new());
        let shown = bench.texts.iter().filter(|(text, _)| text == "0.75");
        // WHY: the node's value under the tiles, the same on the Fill alpha row, and that row's value now.
        assert_eq!(shown.count(), 3);
    }

    #[test]
    fn the_cross_on_a_tile_unplugs_from_this_synapse_and_undo_plugs_it_in_again() {
        let mut bench = Bench::new("synapse-tiles");
        let (id, _, node) = a_synapse_in_its_tab(&mut bench);
        let tab = bench.app.graph_editor.focused_tab();
        let wires = |bench: &Bench| {
            let graph = &bench.app.library.vizlet(id).unwrap().graph;
            (graph.wires().len(), graph.layers().len())
        };
        assert_eq!(wires(&bench), (2, 2));
        let editor = synapse_editor::editor_id(id, node);
        let tile = synapse_editor::tile_id(editor, "New Circle");
        let close = on_screen(&bench, tile.with("unplug"));
        click_at(&mut bench, close);
        // WHY: a Synapse with nothing left to draw goes off the Vizlet's list too, as with × on its node.
        assert_eq!(wires(&bench), (1, 1), "the other Synapse keeps its own");
        assert!(bench.has_text("None yet"));

        bench.undo();
        assert_eq!(wires(&bench), (2, 2));
        assert_eq!(bench.app.graph_editor.focused_tab(), tab);
    }

    /// The formula `field` has in the Synapse at `node`.
    fn formula(bench: &Bench, (id, node): (VizletId, NodeId), field: &str) -> Option<String> {
        let graph = &bench.app.library.vizlet(id).unwrap().graph;
        let NodeKind::Synapse(synapse) = graph.node(node).unwrap().kind else {
            panic!("not a Synapse");
        };
        let synapse = bench.app.library.synapse(synapse).unwrap();
        synapse.slots.formula(field).map(str::to_owned)
    }

    #[test]
    fn pieces_dragged_and_double_clicked_into_a_synapses_text_build_a_formula_the_node_has_too() {
        use crate::graph_editor::synapse_text;
        use crate::starcalc_area;
        let mut bench = Bench::new("synapse-starcalc");
        let (id, engram, node) = a_synapse_in_its_tab(&mut bench);
        let mut switched = bench.app.library.engram(engram).unwrap().clone();
        switched.set_in_synapse("Width", true);
        bench.app.library.insert_engram(switched.clone());
        let changed = vec![Item::Engram(switched.clone())];
        bench.app.library_changed(changed, By::User);
        bench.frame(Vec::new());
        bench.frame(Vec::new());

        let area = synapse_text::starcalc_id(synapse_editor::editor_id(id, node));
        let field = bench.context.read_response(starcalc_area::field_id(area));
        let field = field.unwrap().rect;
        let from = on_screen(&bench, starcalc_area::piece_id(area, "ENGRAM", "Width"));
        let to = field.left_bottom() + vec2(30.0, -8.0);
        bench.frame(vec![Event::PointerMoved(from)]);
        bench.button(from, true);
        for step in [0.3, 0.7, 1.0] {
            bench.frame(vec![Event::PointerMoved(from + (to - from) * step)]);
        }
        bench.button(to, false);
        bench.frame(Vec::new());
        let at = (id, node);
        assert_eq!(formula(&bench, at, "Width"), None, "not changed yet");
        switched.set_number("Width", 64.0);
        bench.app.library.insert_engram(switched.clone());
        let changed = vec![Item::Engram(switched)];
        bench.app.library_changed(changed, By::User);
        bench.frame(Vec::new());
        assert!(
            bench.has_text("Width = 64"),
            "it follows: {:?}",
            bench.texts
        );

        bench.frame(vec![Event::Text(" * ".to_owned())]);
        assert_eq!(formula(&bench, at, "Width"), None, "not finished");
        let time = on_screen(
            &bench,
            starcalc_area::piece_id(area, "VIZLET AND TIME", "time"),
        );
        click_at(&mut bench, time);
        click_at(&mut bench, time);
        bench.frame(Vec::new());
        let typed = formula(&bench, at, "Width");
        assert_eq!(typed.as_deref(), Some("64 * time"));
        bench.undo_outside_text();
        assert_eq!(formula(&bench, at, "Width"), None, "Undo takes it back");
        assert!(!bench.has_text("Width = 64 * time"));
    }

    /// A stick with two axes and a button, and what it is called.
    fn plug_in_a_stick(bench: &mut Bench) -> starvizion_model::DeviceIdentity {
        use starvizion_input::{DeviceInfo, DeviceKey, InputEvent};
        let identity = starvizion_model::DeviceIdentity::new(0x3344, 0x83f4, Some("A1"), "a");
        bench.app.signals.apply(InputEvent::DeviceAdded(DeviceInfo {
            key: DeviceKey::new(1),
            name: "Gladiator".to_owned(),
            identity: identity.clone(),
            axes: vec![0.25, 0.0],
            buttons: vec![false; 2],
        }));
        bench.app.names.devices_seen(&bench.app.signals);
        bench.frame(Vec::new());
        identity
    }

    /// A Vizlet with a Synapse that has axis 1 of the stick just plugged in on a row, under a typed formula and under
    /// one StarVizion made. Returns the Vizlet and the stick's node.
    fn a_stick_on_two_rows(bench: &mut Bench) -> (VizletId, NodeId) {
        use starvizion_model::DeviceNode;
        let (id, engram) = an_engram_through_two_synapses(bench);
        let identity = plug_in_a_stick(bench);
        let library = &mut bench.app.library;
        let mut drawn = library.engram(engram).unwrap().clone();
        for field in ["FillAlpha", "Width"] {
            drawn.set_in_synapse(field, true);
        }
        library.insert_engram(drawn.clone());
        let mut vizlet = library.vizlet(id).unwrap().clone();
        let graph = &mut vizlet.graph;
        let is_synapse = |node: &&starvizion_model::Node| matches!(node.kind, NodeKind::Synapse(_));
        let synapse = graph.nodes().iter().find(is_synapse).unwrap().id;
        let stick = NodeKind::Device(DeviceNode::new(identity, "Gladiator", 2, 2));
        let at = GraphPosition { x: 0.0, y: 600.0 };
        let stick = graph.add_node(stick, at, library).unwrap();
        let mut plug = |field| {
            let from = axis_1(stick);
            synapse_rows::plug_row(graph, library, (synapse, field), from, "Axis1").unwrap()
        };
        plug("FillAlpha");
        let mut changed = plug("Width");
        let typed = (changed.slots.rows.last().unwrap().input, "40 + 2 * Axis1");
        let inputs = changed.inputs().iter();
        let name = inputs.clone().find(|input| input.id() == typed.0).unwrap();
        let formula = typed.1.replace("Axis1", &name.name);
        changed.slots.set_formula("Width", Some(&formula));
        library.insert_synapse(changed.clone());
        let items = vec![Item::Engram(drawn), Item::Synapse(changed)];
        bench.app.library_changed(items, By::User);
        bench.app.vizlet_changed(vizlet, By::User);
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
        (id, stick)
    }

    #[test]
    fn a_device_removed_with_its_signals_comes_back_with_them_in_one_undo() {
        let mut bench = Bench::new("remove-device");
        let (id, stick) = a_stick_on_two_rows(&mut bench);
        let before = bench.app.library.whole_vizlet(id).unwrap();
        bench.click("Fit all");
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
        let of = Id::unique(("remove", id, Source::Node(stick)));
        let button = bench.context.data(|data| data.get_temp::<Id>(of)).unwrap();
        let button = bench.context.read_response(button).unwrap();
        let to_screen = bench.context.layer_transform_to_global(button.layer_id);
        bench.click_at(to_screen.unwrap_or_default() * button.rect.center());

        let after = bench.app.library.whole_vizlet(id).unwrap();
        assert!(after.vizlet.graph.node(stick).is_none());
        let synapses = bench.app.library.vizlet(id).unwrap().graph.nodes().iter();
        for node in synapses {
            let NodeKind::Synapse(synapse) = node.kind else {
                continue;
            };
            let synapse = bench.app.library.synapse(synapse).unwrap();
            assert!(synapse.inputs().is_empty() && synapse.slots.rows.is_empty());
            assert_eq!(synapse.slots.formula("FillAlpha"), None);
        }
        bench.undo();
        assert_eq!(bench.app.library.whole_vizlet(id).unwrap(), before);
    }

    #[test]
    fn an_unplugged_controller_keeps_its_node_its_signals_and_its_wires() {
        use starvizion_input::{DeviceKey, InputEvent};
        let mut bench = Bench::new("unplugged-keeps");
        let (id, stick) = a_stick_on_two_rows(&mut bench);
        let before = bench.app.library.whole_vizlet(id).unwrap();
        let wires = before.vizlet.graph.wires().iter();
        assert_eq!(wires.filter(|wire| wire.from.node == stick).count(), 2);

        let unplugged = InputEvent::DeviceRemoved(DeviceKey::new(1));
        bench.app.signals.apply(unplugged);
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
        assert_eq!(bench.app.library.whole_vizlet(id).unwrap(), before);
        bench.restart();
        bench.until(|app| app.library.vizlet(id).is_some());
        assert_eq!(bench.app.library.whole_vizlet(id).unwrap(), before);
    }

    /// Drags from `from` to `to`, on screen.
    fn drag_from(bench: &mut Bench, from: Pos2, to: Pos2) {
        bench.frame(vec![Event::PointerMoved(from)]);
        bench.button(from, true);
        for step in [0.3, 0.7, 1.0] {
            bench.frame(vec![Event::PointerMoved(from + (to - from) * step)]);
        }
        bench.button(to, false);
        bench.frame(Vec::new());
        bench.frame(Vec::new());
    }

    /// Where the row called `row` is on the node in a Synapse's tab.
    fn row_of_the_node(bench: &Bench, row: &str) -> Pos2 {
        // WHY: the left pane and the pane of pieces have the same words.
        let middle = bench.context.content_rect().center().x;
        let rows = (bench.texts.iter()).filter(|(text, at)| text == row && at.x < middle);
        rows.max_by(|a, b| a.1.x.total_cmp(&b.1.x)).unwrap().1
    }

    /// Drags axis `number` of the stick from Input sources onto the row called `row` of the node.
    fn drag_axis(
        bench: &mut Bench,
        stick: &starvizion_model::DeviceIdentity,
        number: u16,
        row: &str,
    ) {
        let number = std::num::NonZeroU16::new(number).unwrap();
        let axis = input_sources::signal_id(stick, starvizion_input::SignalKind::Axis, number);
        let from = on_screen(bench, axis);
        let to = row_of_the_node(bench, row);
        drag_from(bench, from, to);
    }

    fn devices_on(bench: &Bench, id: VizletId) -> usize {
        let graph = &bench.app.library.vizlet(id).unwrap().graph;
        let nodes = graph.nodes().iter();
        nodes
            .filter(|node| matches!(node.kind, NodeKind::Device(_)))
            .count()
    }

    #[test]
    fn a_signal_dragged_from_input_sources_onto_a_row_is_attached_with_its_device_on_the_graph_once()
     {
        let mut bench = Bench::new("synapse-signal");
        let (id, _, node) = a_synapse_in_its_tab(&mut bench);
        let stick = plug_in_a_stick(&mut bench);
        bench.click("⏵ Input sources");
        bench.click("Gladiator");
        assert!(bench.has_text("SIGNALS OF Gladiator"));

        drag_axis(&mut bench, &stick, 1, "Fill alpha");
        assert_eq!(
            formula(&bench, (id, node), "FillAlpha").as_deref(),
            Some("Axis1")
        );
        assert_eq!(devices_on(&bench, id), 1);
        assert!(!bench.has_text("None yet"), "it has a tile");

        drag_axis(&mut bench, &stick, 2, "Fill alpha");
        assert_eq!(devices_on(&bench, id), 1, "the same node");
        drag_axis(&mut bench, &stick, 2, "Fill alpha");
        let wires = |bench: &Bench| {
            let graph = &bench.app.library.vizlet(id).unwrap().graph;
            graph.wires().len()
        };
        assert_eq!(wires(&bench), 2 + 2, "it is on the row already");

        bench.undo();
        assert_eq!((wires(&bench), devices_on(&bench, id)), (2 + 1, 1));
        bench.undo();
        assert_eq!((wires(&bench), devices_on(&bench, id)), (2, 0));
    }

    #[test]
    fn a_button_let_go_on_a_synapse_and_each_effect_are_one_undo_and_last_through_a_restart() {
        let mut bench = Bench::new("synapse-when-pressed");
        let (id, engram, node) = a_synapse_in_its_tab(&mut bench);
        let stick = plug_in_a_stick(&mut bench);
        bench.click("⏵ Input sources");
        bench.click("Gladiator");
        let before = bench.app.library.vizlet(id).unwrap().graph.clone();
        let in_synapse = |bench: &Bench, field: &str| {
            let engram = bench.app.library.engram(engram).unwrap();
            engram.in_synapse(field)
        };

        let first = std::num::NonZeroU16::MIN;
        let button = starvizion_input::SignalKind::Button;
        let from = on_screen(&bench, input_sources::signal_id(&stick, button, first));
        let to = row_of_the_node(&bench, "Synapse properties");
        drag_from(&mut bench, from, to);
        let at = (id, node);
        assert_eq!(formula(&bench, at, "Fill").as_deref(), Some("Button1"));
        assert!(in_synapse(&bench, "Fill"));
        assert_eq!(devices_on(&bench, id), 1);

        let light_up = row_of_the_node(&bench, "Light up");
        click_at(&mut bench, light_up);
        let glia = |bench: &Bench| {
            let graph = &bench.app.library.vizlet(id).unwrap().graph;
            graph.glia_on(node)
        };
        let shines = "Button1 ? 1 : glia.OuterGlow";
        assert_eq!(formula(&bench, at, "OuterGlow").as_deref(), Some(shines));
        assert!(glia(&bench).is_some());

        bench.undo();
        assert_eq!(formula(&bench, at, "OuterGlow"), None);
        assert!(glia(&bench).is_none(), "the Glia went with it");
        assert!(formula(&bench, at, "Fill").is_some());
        bench.undo();
        assert_eq!(formula(&bench, at, "Fill"), None);
        assert!(!in_synapse(&bench, "Fill"));
        assert_eq!(bench.app.library.vizlet(id).unwrap().graph, before);

        let from = on_screen(&bench, input_sources::signal_id(&stick, button, first));
        drag_from(&mut bench, from, to);
        let kept = formula(&bench, at, "Fill");
        assert!(kept.is_some());
        bench.restart();
        let synapse = bench
            .app
            .library
            .vizlet(id)
            .map(|vizlet| vizlet.graph.clone());
        assert!(synapse.is_some());
        assert_eq!(formula(&bench, at, "Fill"), kept);
    }

    #[test]
    fn a_second_button_and_how_the_copies_are_arranged_are_one_undo_each_and_last_through_a_restart()
     {
        let mut bench = Bench::new("synapse-many-buttons");
        let (id, _, node) = a_synapse_in_its_tab(&mut bench);
        let stick = plug_in_a_stick(&mut bench);
        bench.click("⏵ Input sources");
        bench.click("Gladiator");
        let to = row_of_the_node(&bench, "Synapse properties");
        let drop_button = |bench: &mut Bench, number| {
            let number = std::num::NonZeroU16::new(number).unwrap();
            let button = starvizion_input::SignalKind::Button;
            let from = on_screen(bench, input_sources::signal_id(&stick, button, number));
            drag_from(bench, from, to);
        };
        let now = |bench: &Bench| {
            let library = &bench.app.library;
            let graph = &library.vizlet(id).unwrap().graph;
            let synapse = crate::synapse_rows::synapse_at(graph, library, node).unwrap();
            (graph.wires().to_vec(), synapse)
        };
        drop_button(&mut bench, 1);
        let one = now(&bench);
        drop_button(&mut bench, 2);
        let two = now(&bench);
        let picks = "Pressed = pick(copy, Button1, Button2)";
        assert!(two.1.copies.text.contains(picks), "{}", two.1.copies.text);
        assert_eq!(two.1.slots.formula("Fill"), Some("Pressed"));

        bench.undo();
        assert_eq!(now(&bench), one);
        drop_button(&mut bench, 2);
        let two = now(&bench);

        bench.click("Column");
        let column = now(&bench);
        assert!(!column.1.copies.text.contains("OffsetX"));
        assert!(column.1.copies.text.contains("OffsetY"));
        bench.undo();
        assert_eq!(now(&bench), two);
        bench.click("Column");
        assert_eq!(now(&bench), column);
        bench.restart();
        assert_eq!(now(&bench), column);
    }

    #[test]
    fn a_place_typed_in_buttons_is_one_undo_and_lasts_through_a_restart() {
        use crate::graph_editor::buttons_tab;
        let mut bench = Bench::new("synapse-each-button");
        let (id, _, node) = a_synapse_in_its_tab(&mut bench);
        let stick = plug_in_a_stick(&mut bench);
        bench.click("⏵ Input sources");
        bench.click("Gladiator");
        let to = row_of_the_node(&bench, "Synapse properties");
        for number in [1, 2] {
            let number = std::num::NonZeroU16::new(number).unwrap();
            let button = starvizion_input::SignalKind::Button;
            let from = on_screen(&bench, input_sources::signal_id(&stick, button, number));
            drag_from(&mut bench, from, to);
        }
        let tabs = (bench.texts.iter()).filter(|(text, _)| text == "BUTTONS");
        let tab = tabs.max_by(|a, b| a.1.x.total_cmp(&b.1.x)).unwrap().1;
        click_at(&mut bench, tab);
        let now = |bench: &Bench| {
            let library = &bench.app.library;
            let graph = &library.vizlet(id).unwrap().graph;
            crate::synapse_rows::synapse_at(graph, library, node).unwrap()
        };
        let ring = now(&bench);
        assert!(!ring.copies.text.contains("OffsetX = pick("));

        let line = buttons_tab::line_id(synapse_editor::editor_id(id, node), "Button2");
        let x = bench.context.read_response(line.with("x")).unwrap().rect;
        click_at(&mut bench, x.left_center() + egui::vec2(8.0, 0.0));
        bench.frame(vec![Event::Text("33".to_owned())]);
        bench.press(Modifiers::NONE, Key::Enter);
        let placed = now(&bench);
        let text = &placed.copies.text;
        assert!(text.contains("OffsetX = pick(copy, 0, 33)"), "{text}");

        bench.undo();
        assert_eq!(now(&bench), ring);
        bench.press(Modifiers::COMMAND, Key::Y);
        assert_eq!(now(&bench), placed);
        bench.restart();
        assert_eq!(now(&bench), placed);
    }

    #[test]
    fn a_synapses_size_is_one_undo_and_lasts_through_a_restart() {
        let mut bench = Bench::new("synapse-area");
        let (id, _, node) = a_synapse_in_its_tab(&mut bench);
        let now = |bench: &Bench| {
            let library = &bench.app.library;
            let graph = &library.vizlet(id).unwrap().graph;
            crate::synapse_rows::synapse_at(graph, library, node).unwrap()
        };
        let whole = now(&bench);
        let row = row_of_the_node(&bench, "Synapse Width");
        let boxes =
            (bench.texts.iter()).filter(|(text, at)| text == "100" && (at.y - row.y).abs() < 6.0);
        let number = boxes.min_by(|a, b| a.1.x.total_cmp(&b.1.x)).unwrap().1;
        click_at(&mut bench, number);
        bench.frame(vec![Event::Text("40".to_owned())]);
        bench.press(Modifiers::NONE, Key::Enter);
        let narrow = now(&bench);
        assert_eq!(narrow.area.width.value, 0.4);
        let size = bench.app.library.vizlet(id).unwrap().window.size;
        let drawn = bench.app.runtime.area(id, node).unwrap();
        assert!((drawn.size.width - f64::from(size.width()) * 0.4).abs() < 1e-3);

        bench.undo();
        assert_eq!(now(&bench), whole);
        bench.press(Modifiers::COMMAND, Key::Y);
        assert_eq!(now(&bench), narrow);
        bench.restart();
        assert_eq!(now(&bench), narrow);
    }

    #[test]
    fn a_synapse_dragged_in_its_preview_changes_the_real_window_and_is_one_undo_a_drag() {
        use crate::synapse_area::Held;
        let mut bench = Bench::new("synapse-dragged");
        let (id, _, node) = a_synapse_in_its_tab(&mut bench);
        let area = |bench: &Bench| {
            let library = &bench.app.library;
            let graph = &library.vizlet(id).unwrap().graph;
            crate::synapse_rows::synapse_at(graph, library, node)
                .unwrap()
                .area
        };
        let drawn = |bench: &Bench| bench.app.runtime.area(id, node).unwrap().in_window();
        let editor = synapse_editor::editor_id(id, node);
        let corner = |bench: &Bench, x, y| {
            on_screen(
                bench,
                place_synapse::corner_id(editor, Held::Corner { x, y }),
            )
        };
        let (whole, whole_drawn) = (area(&bench), drawn(&bench));
        let (top_left, bottom_right) = (corner(&bench, -1, -1), corner(&bench, 1, 1));
        let middle = top_left + (bottom_right - top_left) / 2.0;
        drag_from(&mut bench, bottom_right, middle);
        bench.frame(Vec::new());
        let small = area(&bench);
        let quarter = drawn(&bench);
        assert_eq!(quarter.min, whole_drawn.min, "the other corner stays");
        assert!(
            (quarter.size() * 2.0 - whole_drawn.size()).length() < 4.0,
            "{quarter:?}"
        );

        let inside = top_left + (bottom_right - top_left) / 4.0;
        drag_from(&mut bench, inside, bottom_right);
        bench.frame(Vec::new());
        let moved = area(&bench);
        let now = drawn(&bench);
        assert!((now.max - whole_drawn.max).length() < 0.5, "{now:?}");
        assert!((now.size() - quarter.size()).length() < 0.5);

        bench.undo();
        assert_eq!(area(&bench), small);
        bench.undo();
        assert_eq!(area(&bench), whole);
        for _ in 0..2 {
            bench.press(Modifiers::COMMAND, Key::Y);
        }
        assert_eq!(area(&bench), moved);
        bench.restart();
        assert_eq!(area(&bench), moved);
    }

    #[test]
    fn a_button_dragged_in_the_picture_is_one_undo_and_lasts_through_a_restart() {
        use crate::graph_editor::place_buttons;
        let mut bench = Bench::new("synapse-place-buttons");
        let (id, _, node) = a_synapse_in_its_tab(&mut bench);
        let stick = plug_in_a_stick(&mut bench);
        bench.click("⏵ Input sources");
        bench.click("Gladiator");
        let to = row_of_the_node(&bench, "Synapse properties");
        for number in [1, 2] {
            let number = std::num::NonZeroU16::new(number).unwrap();
            let button = starvizion_input::SignalKind::Button;
            let from = on_screen(&bench, input_sources::signal_id(&stick, button, number));
            drag_from(&mut bench, from, to);
        }
        bench.click("Place buttons");
        bench.frame(Vec::new());
        let now = |bench: &Bench| {
            let library = &bench.app.library;
            let graph = &library.vizlet(id).unwrap().graph;
            crate::synapse_rows::synapse_at(graph, library, node).unwrap()
        };
        let ring = now(&bench);
        let marker = place_buttons::marker_id(synapse_editor::editor_id(id, node), "Button2");
        let from = on_screen(&bench, marker);
        drag_from(&mut bench, from, from + egui::vec2(-15.0, -20.0));
        let placed = now(&bench);
        assert_ne!(placed.copies, ring.copies);
        assert!(placed.copies.text.contains("OffsetX = pick(copy, 0, "));

        bench.undo();
        assert_eq!(now(&bench), ring);
        bench.press(Modifiers::COMMAND, Key::Y);
        assert_eq!(now(&bench), placed);
        bench.restart();
        assert_eq!(now(&bench), placed);
    }

    #[test]
    fn a_signal_dropped_on_another_takes_its_place_with_its_formula_and_one_undo_takes_it_back() {
        let mut bench = Bench::new("synapse-signal-swap");
        let (id, _, node) = a_synapse_in_its_tab(&mut bench);
        let stick = plug_in_a_stick(&mut bench);
        bench.click("⏵ Input sources");
        bench.click("Gladiator");
        drag_axis(&mut bench, &stick, 1, "Fill alpha");
        let at = (id, node);
        assert_eq!(formula(&bench, at, "FillAlpha").as_deref(), Some("Axis1"));
        let wires = |bench: &Bench| {
            let graph = &bench.app.library.vizlet(id).unwrap().graph;
            graph.wires().to_vec()
        };
        let before = wires(&bench);

        let middle = bench.context.content_rect().center().x;
        let on_the_row = row_of_the_node(&bench, "Fill alpha").y;
        let chip = bench.texts.iter().find(|(text, at)| {
            text.contains("Axis1") && at.x < middle && (at.y - on_the_row).abs() < 12.0
        });
        let chip = chip.unwrap_or_else(|| panic!("{:?}", bench.texts)).1;
        let second = std::num::NonZeroU16::new(2).unwrap();
        let axis = input_sources::signal_id(&stick, starvizion_input::SignalKind::Axis, second);
        let from = on_screen(&bench, axis);
        drag_from(&mut bench, from, chip);
        assert_eq!(wires(&bench).len(), before.len());
        assert_ne!(wires(&bench), before);
        assert_eq!(formula(&bench, at, "FillAlpha").as_deref(), Some("Axis2"));

        bench.undo();
        assert_eq!(wires(&bench), before);
        assert_eq!(formula(&bench, at, "FillAlpha").as_deref(), Some("Axis1"));
    }

    #[test]
    fn a_buttons_two_values_are_undone_redone_and_there_after_a_restart() {
        let mut bench = Bench::new("synapse-released-pressed");
        let (id, _, node) = a_synapse_in_its_tab(&mut bench);
        let stick = plug_in_a_stick(&mut bench);
        bench.click("⏵ Input sources");
        bench.click("Gladiator");
        let first = std::num::NonZeroU16::MIN;
        let button = input_sources::signal_id(&stick, starvizion_input::SignalKind::Button, first);
        let (from, to) = (
            on_screen(&bench, button),
            row_of_the_node(&bench, "Fill alpha"),
        );
        drag_from(&mut bench, from, to);
        let at = |bench: &Bench| formula(bench, (id, node), "FillAlpha").unwrap();
        let dim = at(&bench);
        assert!(
            dim.ends_with(" ? 1 : 0.35"),
            "it is full on its node: {dim}"
        );
        assert!(bench.has_text("Released") && bench.has_text("Pressed"));

        let released = bench.place_of("Released") + vec2(50.0, 0.0);
        click_at(&mut bench, released);
        bench.frame(vec![Event::Text("0.2".to_owned())]);
        bench.press(Modifiers::NONE, Key::Enter);
        bench.frame(Vec::new());
        let set = at(&bench);
        assert!(set.ends_with(" ? 1 : 0.2"), "{set}");
        bench.undo();
        assert_eq!(at(&bench), dim);
        bench.press(Modifiers::COMMAND, Key::Y);
        assert_eq!(at(&bench), set);
        bench.restart();
        assert_eq!(at(&bench), set);
    }

    /// A file as egui hands it over.
    #[derive(Debug)]
    struct Dropped(PathBuf);

    impl egui::DroppedFile for Dropped {
        fn path(&self) -> &std::path::Path {
            &self.0
        }

        fn bytes(&self) -> Result<Vec<u8>, String> {
            unreachable!("only its path is asked for")
        }
    }

    impl Bench {
        /// Where a test puts a file it exports, which the system's window then answers.
        fn answers(&mut self, name: &str) -> PathBuf {
            let path = self.folder.file().with_file_name(name);
            let answer = path.clone();
            self.app.exchange.answer_with(move |_| vec![answer.clone()]);
            path
        }

        fn drop_file(&mut self, path: &std::path::Path) {
            let file = Dropped(path.to_owned());
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1200.0))),
                dropped_files: vec![Arc::new(file)],
                ..RawInput::default()
            };
            let (app, context) = (&mut self.app, self.context.clone());
            let mut output = context.run_ui(input, |ui| app.files_dropped(ui.ctx()));
            output.textures_delta.clear();
        }
    }

    #[test]
    fn a_vizlet_exported_from_its_card_is_imported_as_another_one_with_a_picture_switched_off() {
        let (mut bench, id) = Bench::with_a_saved_vizlet("export-vizlet");
        bench.app.switch(id, false);
        bench.app.graph_editor.close(id);
        bench.frame(Vec::new());
        assert!(bench.app.library.vizlet(id).is_none(), "it is not loaded");
        let path = bench.answers("Gauge.svvizlet");
        bench.click("···");
        bench.click("Export…");
        bench.until(|_| path.exists());
        bench.until(|app| app.library.vizlet(id).is_none());
        assert!(bench.has_text("Gauge.svvizlet is exported."));

        bench.click("Import…");
        bench.until(|app| app.library.vizlet_names().count() == 2);
        assert!(bench.has_text("\"Gauge 2\" is with your Vizlets, switched off."));
        let new = bench.app.library_view.selected(&bench.app.library).unwrap();
        assert_eq!(bench.name(new).as_deref(), Some("Gauge 2"));
        assert!(new != id && !bench.app.windows.is_on(new));
        let path = bench.app.database_path.clone();
        bench.until(|_| {
            Database::open(&path)
                .unwrap()
                .picture(new)
                .unwrap()
                .is_some()
        });

        bench.undo();
        assert_eq!(bench.name(new), None, "one step");
        assert!(!bench.has_text("switched off."));
        bench.press(Modifiers::COMMAND, Key::Y);
        bench.restart();
        assert_eq!(bench.name(new).as_deref(), Some("Gauge 2"));
        assert_eq!(bench.name(id).as_deref(), Some("Gauge"));
        bench.app.open_in_editor(new);
        bench.until(|app| app.library.vizlet(new).is_some());
        let graph = &bench.app.library.vizlet(new).unwrap().graph;
        assert_eq!(graph.nodes().len(), 1, "with its Engram");
    }

    #[test]
    fn a_vizlet_dropped_on_the_editor_shows_in_the_library_and_an_engram_beside_the_graph() {
        let mut bench = Bench::new("import-dropped");
        bench.vizlet();
        let folder = bench.folder.file().with_file_name("theirs");
        std::fs::create_dir_all(&folder).unwrap();
        let files = starvizion_model::ItemFiles {
            sounds: folder.join("sounds"),
            work: folder.join("work"),
        };
        let engram = crate::graph_editor::new_engram("Dot", &starvizion_model::PRESETS[0]);
        let part = starvizion_model::Part::Engram(engram);
        let dot = folder.join("Dot.svengram");
        let saved = Saved::Part(Box::new(part));
        files.export(&saved, &dot).unwrap();
        let radar = folder.join("Radar.svvizlet");
        let template = templates::vizlets().into_iter();
        let mut radars = template.filter(|template| template.whole.vizlet.name == "Stick Radar");
        let whole = radars.next().unwrap().whole;
        let saved = Saved::Vizlet(Box::new(whole));
        files.export(&saved, &radar).unwrap();

        for name in ["Dot", "Dot 2"] {
            bench.drop_file(&dot);
            bench.until(|app| app.user_library.saved().iter().any(|s| s.name == name));
            assert_eq!(bench.app.shell.view, View::Editor);
            assert!(bench.has_text(&format!("\"{name}\" is in the Library.")));
        }
        bench.drop_file(&radar);
        bench.until(|app| app.library.vizlet_names().count() == 2);
        assert_eq!(bench.app.shell.view, View::Library);
        assert!(bench.has_text("\"Stick Radar\" is with your Vizlets, switched off."));
    }

    #[test]
    fn a_file_that_cannot_be_imported_says_why_and_changes_nothing() {
        let mut bench = Bench::new("import-refused");
        bench.click("LIBRARY");
        let folder = bench.folder.file();
        let damaged = folder.with_file_name("Broken.svvizlet");
        std::fs::write(&damaged, "not a zip").unwrap();
        bench.drop_file(&damaged);
        let said = "⚠ Broken.svvizlet was not imported: the file is damaged";
        bench.until(|app| app.library_view.has_refused());
        assert!(bench.has_text(said), "{:?}", bench.texts);
        bench.click("×");
        assert!(!bench.has_text("Broken"));

        let song = folder.with_file_name("song.mp3");
        std::fs::write(&song, "a song").unwrap();
        bench.drop_file(&song);
        bench.until(|app| app.library_view.has_refused());
        assert!(bench.has_text("song.mp3 was not imported: only files that end in .svvizlet,"));
        assert_eq!(bench.app.library.vizlet_names().count(), 0);
        assert!(!bench.lit(Way::Undo));
    }

    #[test]
    fn a_duplicate_goes_back_in_one_undo_comes_again_and_is_there_after_a_restart() {
        let mut bench = Bench::new("duplicate");
        let (id, _) = an_engram_through_two_synapses(&mut bench);
        let graph = |bench: &Bench| bench.app.library.vizlet(id).unwrap().graph.clone();
        let before = graph(&bench);
        let synapse = |node: &&starvizion_model::Node| matches!(node.kind, NodeKind::Synapse(_));
        let node = before.nodes().iter().find(synapse).unwrap().id;
        bench.app.graph_editor.show_node(id, node);
        bench.frame(Vec::new());

        bench.press(Modifiers::COMMAND, Key::D);
        let after = graph(&bench);
        assert_eq!(after.nodes().len(), before.nodes().len() + 1);
        assert_eq!(after.wires().len(), before.wires().len() + 1);
        assert_eq!(after.layers().len(), before.layers().len() + 1);
        bench.undo();
        assert_eq!(graph(&bench), before, "one step");
        bench.press(Modifiers::COMMAND, Key::Y);
        assert_eq!(graph(&bench), after);

        bench.click("Library · Selected Node · Vizlet Window");
        bench.app.graph_editor.show_node(id, node);
        bench.frame(Vec::new());
        bench.click("Duplicate");
        let twice = graph(&bench);
        assert_eq!(twice.nodes().len(), before.nodes().len() + 2);
        bench.restart();
        assert_eq!(graph(&bench), twice);
        let copy = twice.nodes().last().unwrap();
        assert!(
            bench.app.library.part(&copy.kind).is_some(),
            "its Synapse too"
        );
    }

    #[test]
    fn nodes_pasted_in_another_vizlet_look_the_same_follow_the_stick_and_go_back_in_one_undo() {
        let mut bench = Bench::new("paste-nodes");
        let stick = plug_in_a_stick(&mut bench);
        let (first, cortex) = a_throttle_cortex(&mut bench, &[0, 1], stick);
        let mut nodes = Vec::new();
        change_graph(&mut bench, first, |graph, _| {
            nodes = graph.cortex(cortex).unwrap().members().to_vec();
            graph.ungroup(cortex);
            // The other Synapse, which is not copied, draws too.
            let other = |node: &&starvizion_model::Node| {
                is_synapse(&node.kind) && !nodes.contains(&node.id)
            };
            let other = graph.nodes().iter().find(other).unwrap().id;
            graph.remove_node(other).unwrap();
        });
        let synapse = nodes[1];
        bench.app.graph_editor.show_node(first, synapse);
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
        bench.click("Fit all");
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
        bench.frame(vec![Event::ModifiersChanged(Modifiers::COMMAND)]);
        bench.click("ENGRAM");
        bench.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        bench.frame(vec![Event::Copy]);
        let original = bench.app.library.whole_vizlet(first).unwrap();
        let graph = &original.vizlet.graph;
        let names = [synapse, nodes[0]].map(|node| graph.label(node, &bench.app.library));
        let text = format!("StarVizion nodes: {}", names.join(", "));

        let second = bench.vizlet();
        let empty = bench.nodes(second);
        bench.frame(vec![Event::Paste(text)]);
        bench.frame(Vec::new());
        let pasted = bench.app.library.whole_vizlet(second).unwrap();
        let kinds = pasted.vizlet.graph.nodes().len();
        assert_eq!(kinds, 3, "with the stick");
        assert!(follows_the_stick(&mut bench, second));
        let picture = |bench: &Bench, id| bench.app.runtime.picture(id).unwrap().clone();
        assert_eq!(picture(&bench, second), picture(&bench, first));

        bench.undo();
        assert_eq!(bench.nodes(second), empty, "one step");
        bench.press(Modifiers::COMMAND, Key::Y);
        assert_eq!(bench.app.library.whole_vizlet(second).unwrap(), pasted);
        assert_eq!(bench.app.library.whole_vizlet(first).unwrap(), original);
        bench.restart();
        bench.until(|app| app.library.vizlet(second).is_some());
        assert_eq!(bench.app.library.whole_vizlet(second).unwrap(), pasted);
    }

    #[test]
    fn a_cortex_pasted_in_another_vizlet_goes_back_in_one_undo_and_is_there_after_a_restart() {
        let mut bench = Bench::new("paste-cortex");
        let (first, _) = an_engram_through_two_synapses(&mut bench);
        let graph = |bench: &Bench, id| bench.app.library.vizlet(id).unwrap().graph.clone();
        let mut vizlet = bench.app.library.vizlet(first).unwrap().clone();
        let nodes = [0, 1, 2].map(|at| vizlet.graph.nodes()[at].id);
        // WHY: the first two go in it, and the other would lie on its title bar.
        for (node, (x, y)) in nodes
            .into_iter()
            .zip([(0.0, 0.0), (600.0, 0.0), (600.0, 1500.0)])
        {
            let at = GraphPosition { x, y };
            vizlet.graph.move_node(node, at).unwrap();
        }
        let [engram, synapse, ..] = nodes;
        let at = GraphPosition::default();
        let library = &mut bench.app.library;
        (vizlet.graph)
            .add_cortex("Dot", vec![engram, synapse], at, library)
            .unwrap();
        library.insert_vizlet(vizlet.clone());
        bench.app.graph_editor.vizlet_changed(&vizlet);
        (bench.app).library_changed(vec![Item::Vizlet(vizlet)], By::User);
        bench.click("Fit all");
        for _ in 0..3 {
            bench.frame(Vec::new());
        }
        let original = graph(&bench, first);
        bench.click("CORTEX");
        bench.frame(vec![Event::Copy]);
        assert!(!bench.has_text("cannot be copied"));

        let second = bench.vizlet();
        let empty = graph(&bench, second);
        let paste = |bench: &mut Bench| {
            bench.frame(vec![Event::Paste("StarVizion Cortex: Dot".to_owned())]);
            bench.frame(Vec::new());
        };
        paste(&mut bench);
        let pasted = graph(&bench, second);
        assert_eq!((pasted.nodes().len(), pasted.cortexes().len()), (2, 1));
        bench.undo();
        assert_eq!(graph(&bench, second), empty, "one step");
        bench.press(Modifiers::COMMAND, Key::Y);
        assert_eq!(graph(&bench, second), pasted);
        assert_eq!(graph(&bench, first), original);

        bench.restart();
        bench.until(|app| app.library.vizlet(second).is_some());
        assert_eq!(graph(&bench, second), pasted);
        for node in pasted.nodes() {
            assert!(bench.app.library.part(&node.kind).is_some());
        }
        paste(&mut bench);
        assert_eq!(graph(&bench, second), pasted, "the copy is forgotten");
    }

    #[test]
    fn a_signal_refused_leaves_no_device_on_the_graph() {
        let mut bench = Bench::new("synapse-signal-refused");
        let (id, _, _) = a_synapse_in_its_tab(&mut bench);
        let stick = plug_in_a_stick(&mut bench);
        bench.click("⏵ Input sources");
        bench.click("Gladiator");
        drag_axis(&mut bench, &stick, 1, "drop a button here");
        assert_eq!(devices_on(&bench, id), 0);
    }

    #[test]
    fn a_slider_in_try_it_moves_the_preview_only_until_back_to_real() {
        let mut bench = Bench::new("synapse-try-signal");
        let (id, _, node) = a_synapse_in_its_tab(&mut bench);
        let stick = plug_in_a_stick(&mut bench);
        assert!(!bench.has_text("TRY IT"), "nothing to try yet");
        bench.click("⏵ Input sources");
        bench.click("Gladiator");
        drag_axis(&mut bench, &stick, 1, "Fill alpha");
        bench.click("⏷ Input sources");
        assert!(bench.has_text("TRY IT"));
        assert!(
            bench.has_text("+0.25"),
            "as the stick is: {:?}",
            bench.texts
        );
        assert!(!bench.has_text("Back to real"));
        let real = |bench: &Bench| {
            let row = bench.app.runtime.row(id, node, "FillAlpha").unwrap();
            let picture = bench.app.runtime.picture(id).unwrap().clone();
            let axes = bench.app.signals.devices()[0].axes.clone();
            (format!("{:?}", row.value), picture, axes)
        };
        let before = real(&bench);

        // WHY: the slider is between its name and its value.
        let at = bench.place_of("+0.25") - vec2(40.0, 0.0);
        click_at(&mut bench, at);
        assert!(bench.has_text("Back to real"));
        assert!(
            !bench.has_text("+0.25"),
            "the slider moved: {:?}",
            bench.texts
        );
        assert!(!bench.has_text("= 0.25"), "the preview follows it");
        assert_eq!(real(&bench), before, "the window and the stick do not");

        bench.click("Back to real");
        assert!(bench.has_text("+0.25") && bench.has_text("= 0.25"));
        assert!(!bench.has_text("Back to real"));
    }

    #[test]
    fn all_formulas_lists_every_row_takes_pieces_and_goes_to_a_line() {
        use crate::graph_editor::all_formulas::{Is, entry_id};
        use crate::graph_editor::synapse_text;
        use crate::starcalc_area;
        let mut bench = Bench::new("synapse-all-formulas");
        let (id, _, node) = a_synapse_in_its_tab(&mut bench);
        let at = (id, node);
        let area = synapse_text::starcalc_id(synapse_editor::editor_id(id, node));
        bench.click("ALL FORMULAS");
        assert!(bench.has_text("ROWS") && bench.has_text("own value"));

        bench.click("+ Add a Variable");
        bench.frame(Vec::new());
        assert!(bench.has_text("Variable = 0"), "{:?}", bench.texts);
        // WHY: its 0 is selected, so typing takes its place.
        bench.frame(vec![Event::Text("time".to_owned())]);
        bench.frame(Vec::new());
        assert!(bench.has_text("Variable = time"), "{:?}", bench.texts);

        bench.click("ALL FORMULAS");
        let fill = entry_id(area, &Is::Row("FillAlpha".to_owned()));
        let variable = starcalc_area::piece_id(area, "VARIABLES", "Variable");
        let (from, to) = (on_screen(&bench, variable), on_screen(&bench, fill));
        drag_from(&mut bench, from, to);
        assert_eq!(
            formula(&bench, at, "FillAlpha").as_deref(),
            Some("Variable")
        );
        let time = starcalc_area::piece_id(area, "VIZLET AND TIME", "time");
        let (from, to) = (on_screen(&bench, time), on_screen(&bench, fill));
        drag_from(&mut bench, from, to);
        let both = Some("Variable + time");
        assert_eq!(formula(&bench, at, "FillAlpha").as_deref(), both);

        click_at(&mut bench, to);
        bench.frame(vec![Event::Text(" * 2".to_owned())]);
        bench.frame(Vec::new());
        let typed = Some("Variable + time * 2");
        assert_eq!(formula(&bench, at, "FillAlpha").as_deref(), typed);

        bench.click("ALL FORMULAS");
        let close = entry_id(area, &Is::Variable(0)).with("close");
        let close = on_screen(&bench, close);
        click_at(&mut bench, close);
        bench.frame(Vec::new());
        assert!(!bench.has_text("Variable ="), "{:?}", bench.texts);
        assert_eq!(formula(&bench, at, "FillAlpha").as_deref(), typed);
    }

    #[test]
    fn a_piece_let_go_on_a_row_of_the_node_goes_into_its_formula() {
        use crate::graph_editor::synapse_text;
        use crate::starcalc_area;
        let mut bench = Bench::new("synapse-piece-on-row");
        let (id, _, node) = a_synapse_in_its_tab(&mut bench);
        let area = synapse_text::starcalc_id(synapse_editor::editor_id(id, node));
        let time = starcalc_area::piece_id(area, "VIZLET AND TIME", "time");
        let from = on_screen(&bench, time);
        let to = row_of_the_node(&bench, "Fill alpha");
        drag_from(&mut bench, from, to);
        assert_eq!(
            formula(&bench, (id, node), "FillAlpha").as_deref(),
            Some("time")
        );
    }

    #[test]
    fn copies_typed_in_a_synapses_text_are_those_of_its_box_and_an_error_names_its_line() {
        use crate::graph_editor::synapse_text;
        use crate::starcalc_area;
        let mut bench = Bench::new("synapse-text-copies");
        let (id, engram, node) = a_synapse_in_its_tab(&mut bench);
        let name = bench.app.library.engram(engram).unwrap().name.clone();
        let area = synapse_text::starcalc_id(synapse_editor::editor_id(id, node));
        let field = on_screen(&bench, starcalc_area::field_id(area));
        click_at(&mut bench, field);
        // WHY: the Engram that is plugged straight in is copied, whichever Synapse the tab has.
        let graph = &bench.app.library.vizlet(id).unwrap().graph;
        let straight = crate::multiplier::straight_engrams(graph, node, &bench.app.library);
        let name = straight.first().map_or(name, |engram| engram.name.clone());
        bench.frame(vec![Event::Text(format!("{name} * 3"))]);
        bench.press(Modifiers::NONE, Key::Enter);
        bench.frame(vec![Event::Text("OffsetX = copy * 10".to_owned())]);
        bench.frame(Vec::new());
        let copies = |bench: &Bench| {
            let graph = &bench.app.library.vizlet(id).unwrap().graph;
            let NodeKind::Synapse(synapse) = graph.node(node).unwrap().kind else {
                panic!("not a Synapse");
            };
            bench.app.library.synapse(synapse).unwrap().copies.clone()
        };
        let typed = format!("{name} * 3\n  OffsetX = copy * 10");
        assert_eq!(copies(&bench).text, typed, "Enter starts further in");
        assert!(copies(&bench).on);
        bench.frame(Vec::new());
        assert!(
            bench.has_text("= 10"),
            "the first copy's: {:?}",
            bench.texts
        );

        bench.frame(vec![Event::Text(" + nope".to_owned())]);
        bench.frame(Vec::new());
        assert_eq!(copies(&bench).text, typed, "held back while typing");
        let says = |(text, _): &(String, _)| text.contains("line 2: `nope`");
        assert!(bench.texts.iter().any(says), "{:?}", bench.texts);
    }

    #[test]
    fn a_line_taken_away_unplugs_its_signal_once_the_text_is_left() {
        use crate::graph_editor::synapse_text;
        use crate::starcalc_area;
        use starvizion_model::{DeviceIdentity, DeviceNode, Endpoint, Port, RowInput, SignalKind};
        let mut bench = Bench::new("synapse-line-gone");
        let (id, engram, node) = a_synapse_in_its_tab(&mut bench);
        let mut switched = bench.app.library.engram(engram).unwrap().clone();
        switched.set_in_synapse("Width", true);
        bench.app.library.insert_engram(switched.clone());
        let mut vizlet = bench.app.library.vizlet(id).unwrap().clone();
        let NodeKind::Synapse(synapse) = vizlet.graph.node(node).unwrap().kind else {
            panic!("not a Synapse");
        };
        let mut synapse = bench.app.library.synapse(synapse).unwrap().clone();
        let input = synapse.add_input("Axis1", starvizion_model::ValueType::Number);
        synapse.slots.rows.push(RowInput {
            field: "Width".to_owned(),
            input,
            inverted: false,
        });
        synapse.slots.set_formula("Width", Some("Axis1 * 9"));
        bench.app.library.insert_synapse(synapse.clone());
        let device = DeviceIdentity::new(0x231d, 0x0200, None, "/dev/input/event5");
        let stick = NodeKind::Device(DeviceNode::new(device, "Stick", 1, 1));
        let at = GraphPosition { x: 0.0, y: 0.0 };
        let library = &bench.app.library;
        let stick = vizlet.graph.add_node(stick, at, library).unwrap();
        let from = Endpoint {
            node: stick,
            port: Port::Signal(SignalKind::Axis, std::num::NonZeroU16::MIN),
        };
        let port = Port::Pin(input);
        let wires = vizlet.graph.wires().len();
        let to = Endpoint { node, port };
        vizlet.graph.connect(from, to, library).unwrap();
        let changed = vec![Item::Engram(switched), Item::Synapse(synapse.clone())];
        bench.app.library_changed(changed, By::User);
        bench.app.vizlet_changed(vizlet, By::User);
        bench.frame(Vec::new());
        bench.frame(Vec::new());
        assert!(bench.has_text("Width = Axis1 * 9"), "{:?}", bench.texts);

        let wires_now = |bench: &Bench| {
            let graph = &bench.app.library.vizlet(id).unwrap().graph;
            graph.wires().len()
        };
        for formula in [None, Some("Axis1 * 9")] {
            synapse.slots.set_formula("Width", formula);
            bench.app.library.insert_synapse(synapse.clone());
            let changed = vec![Item::Synapse(synapse.clone())];
            bench.app.library_changed(changed, By::User);
            bench.frame(Vec::new());
            bench.frame(Vec::new());
            assert_eq!(wires_now(&bench), wires + 1, "no line was taken away");
        }

        let area = synapse_text::starcalc_id(synapse_editor::editor_id(id, node));
        let field = on_screen(&bench, starcalc_area::field_id(area));
        click_at(&mut bench, field);
        bench.press(Modifiers::COMMAND, Key::A);
        bench.press(Modifiers::NONE, Key::Backspace);
        assert_eq!(formula(&bench, (id, node), "Width"), None, "at once");
        assert_eq!(wires_now(&bench), wires + 1, "still plugged in");
        bench.click("PREVIEW");
        bench.frame(Vec::new());
        assert_eq!(wires_now(&bench), wires);
    }

    #[test]
    fn a_synapses_tab_goes_with_the_synapse_and_its_preview_rests_when_nothing_changes() {
        let mut bench = Bench::new("synapse-gone");
        let (id, _, node) = a_synapse_in_its_tab(&mut bench);
        bench.app.switch(id, false);
        bench.frame(Vec::new());
        bench.app.graph_editor.take_evaluated();
        for _ in 0..3 {
            bench.frame(Vec::new());
            assert_eq!(bench.app.graph_editor.take_evaluated(), 0);
        }

        let mut vizlet = bench.app.library.vizlet(id).unwrap().clone();
        vizlet.graph.remove_node(node).unwrap();
        bench.app.vizlet_changed(vizlet, By::User);
        bench.frame(Vec::new());
        bench.frame(Vec::new());
        let tab = bench.app.graph_editor.focused_tab();
        assert_eq!(tab, Some(EditorTab::Vizlet(id)));
    }

    /// Where the handle of the point at `index` of `engram` is in its tab's preview.
    fn handle(bench: &Bench, engram: EngramId, index: usize) -> Pos2 {
        use crate::graph_editor::point_handles;
        let preview = engram_editor::preview_id(engram_editor::editor_id(engram));
        on_screen(bench, point_handles::handle_id(preview, index))
    }

    /// A click of `button` at `at` with `modifiers` held.
    fn click_with(bench: &mut Bench, at: Pos2, button: PointerButton, modifiers: Modifiers) {
        // WHY: a click just before would make this the second of a double-click.
        bench.time += 1.0;
        bench.frame(vec![
            Event::PointerMoved(at),
            Event::ModifiersChanged(modifiers),
        ]);
        for pressed in [true, false] {
            bench.frame(vec![Event::PointerButton {
                pos: at,
                button,
                pressed,
                modifiers,
            }]);
        }
        bench.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
    }

    /// The Engram in its tab, made a Path by its tile.
    fn a_path_in_its_tab(bench: &mut Bench) -> (VizletId, EngramId) {
        let (id, engram) = an_engram_through_two_synapses(bench);
        bench.click("Edit");
        let path = on_screen(bench, engram_editor::tile_id("Path"));
        click_at(bench, path);
        (id, engram)
    }

    /// Puts `text` in place of all of the StarCalc area's of `engram`, as a paste does.
    fn paste_into_starcalc(bench: &mut Bench, engram: EngramId, text: &str) {
        use crate::starcalc_area;
        let area = engram_editor::starcalc_id(engram_editor::editor_id(engram));
        let field = on_screen(bench, starcalc_area::field_id(area));
        click_at(bench, field);
        bench.press(Modifiers::COMMAND, Key::A);
        bench.frame(vec![Event::Paste(text.to_owned())]);
        bench.frame(Vec::new());
    }

    #[test]
    fn an_i_bar_is_drawn_as_one_path_by_placing_points_then_made_exact_by_typing() {
        use starvizion_model::Point;
        let mut bench = Bench::new("engram-points");
        let (id, engram) = a_path_in_its_tab(&mut bench);
        let engram_now = |bench: &Bench| bench.app.library.engram(engram).unwrap().clone();
        let points_now = |bench: &Bench| engram_now(bench).points().to_vec();
        assert_eq!(engram_now(&bench).preset(), "Path");
        let first = {
            let library = &mut bench.app.library;
            let mut path = library.engram(engram).unwrap().clone();
            path.set_in_synapse("P3", true);
            library.insert_engram(path);
            let graph = &library.vizlet(id).unwrap().graph;
            let first = graph.nodes().iter().find_map(|node| match node.kind {
                NodeKind::Synapse(synapse) => Some(synapse),
                _ => None,
            });
            let mut synapse = library.synapse(first.unwrap()).unwrap().clone();
            synapse.slots.set_setting("P3X", "engram.P3X + 1");
            library.insert_synapse(synapse.clone());
            synapse.id()
        };
        let slots = |bench: &Bench| {
            bench
                .app
                .library
                .synapse(first)
                .unwrap()
                .slots
                .settings
                .clone()
        };
        bench.frame(Vec::new());
        let was = points_now(&bench);

        let end = handle(&bench, engram, 2) + vec2(40.0, 0.0);
        click_with(&mut bench, end, PointerButton::Primary, Modifiers::NONE);
        let points = points_now(&bench);
        assert_eq!(points.len(), 4, "a plain click adds a point at the end");
        assert!(points[3].x.value() > was[2].x.value());
        assert_eq!(points[3].y.value(), was[2].y.value());

        let between = handle(&bench, engram, 0).lerp(handle(&bench, engram, 1), 0.5);
        click_with(&mut bench, between, PointerButton::Primary, Modifiers::CTRL);
        let points = points_now(&bench);
        assert_eq!(points.len(), 5, "Ctrl+click on an edge puts one in");
        assert_eq!(points[1], Point::new(-15.0, 0.0), "between its two ends");
        assert_eq!((&points[2], &points[3]), (&was[1], &was[2]));
        assert!(
            engram_now(&bench).in_synapse("P4"),
            "P3 is P4 now, with its switch"
        );
        let slot = &slots(&bench)[0];
        assert_eq!(
            (slot.name.as_str(), slot.formula.as_str()),
            ("P4X", "engram.P4X + 1")
        );

        let from = handle(&bench, engram, 0);
        let to = from + vec2(-30.0, -30.0);
        bench.frame(vec![Event::PointerMoved(from)]);
        bench.button(from, true);
        for step in [0.3, 0.7, 1.0] {
            bench.frame(vec![Event::PointerMoved(from + (to - from) * step)]);
        }
        bench.button(to, false);
        bench.frame(Vec::new());
        let dragged = points_now(&bench);
        assert!(dragged[0].x.value() < was[0].x.value() && dragged[0].y.value() < was[0].y.value());
        assert_eq!(&dragged[1..], &points[1..], "the others stay");

        let last = handle(&bench, engram, 4);
        click_with(&mut bench, last, PointerButton::Secondary, Modifiers::NONE);
        assert_eq!(points_now(&bench).len(), 4, "a right-click takes one away");
        assert_eq!(
            slots(&bench)[0].name,
            "P4X",
            "those before it keep their names"
        );

        let i_bar = "P1 = (-10, -50)\nP2 = (10, -50)\nP3 = (0, -50)\nP4 = (0, Thickness * 25)\nP5 = (-10, 50)\nP6 = (10, 50)";
        paste_into_starcalc(&mut bench, engram, i_bar);
        let exact = engram_now(&bench);
        assert_eq!(exact.points().len(), 6);
        assert_eq!(exact.number("P4Y").unwrap().formula, Some("Thickness * 25"));
        assert_eq!(exact.number("P6X").unwrap().value, 10.0);
        assert!(exact.in_synapse("P4"), "P4 kept its switch");
        assert_eq!(slots(&bench)[0].name, "P4X");

        bench.press(Modifiers::NONE, Key::Escape);
        bench.undo();
        assert_eq!(points_now(&bench).len(), 4, "the typing is one Undo step");
    }

    /// A drag of the left button from `from` to `to`.
    fn drag_along(bench: &mut Bench, from: Pos2, to: Pos2) {
        // WHY: a press just after a click would be the second of a double-click.
        bench.time += 1.0;
        bench.frame(vec![Event::PointerMoved(from)]);
        bench.button(from, true);
        for step in [0.3, 0.7, 1.0] {
            bench.frame(vec![Event::PointerMoved(from + (to - from) * step)]);
        }
        bench.button(to, false);
        bench.frame(Vec::new());
    }

    #[test]
    fn one_path_with_breaks_is_an_i_bar_and_its_ticks_and_one_stretch_of_it_is_bent() {
        use crate::graph_editor::point_handles;
        use starvizion_render::Primitive;
        let mut bench = Bench::new("engram-breaks");
        let (id, engram) = a_path_in_its_tab(&mut bench);
        let gauge = "P1 = (-10, -50)\nP2 = (10, -50)\nBreak\nP3 = (0, -50)\nP4 = (0, 50)\nBreak\nP5 = (-10, 50)\nP6 = (10, 50)\nBreak\nP7 = (5, 0)\nP8 = (15, 0)";
        paste_into_starcalc(&mut bench, engram, gauge);
        let lines = |bench: &Bench| -> Vec<Vec<usize>> {
            let picture = bench.app.runtime.picture(id).unwrap();
            let layers = picture.layers.iter().map(|layer| {
                let Primitive::Figure { figure } = &layer.primitive else {
                    panic!("a Path is a figure");
                };
                figure
                    .strokes
                    .iter()
                    .map(|line| line.points.len())
                    .collect()
            });
            layers.collect()
        };
        let drawn = lines(&bench);
        assert!(!drawn.is_empty());
        for layer in &drawn {
            assert_eq!(layer, &[2, 2, 2, 2], "four lines, in the Vizlet's window");
        }

        bench.press(Modifiers::NONE, Key::Escape);
        bench.frame(Vec::new());
        let preview = engram_editor::preview_id(engram_editor::editor_id(engram));
        // WHY: the tick's, as the bar's ends lie on the middles of the top and the bottom.
        let diamond = on_screen(&bench, point_handles::bend_id(preview, 7));
        let joins = |bench: &Bench| bench.app.library.engram(engram).unwrap().joins().to_vec();
        let straight = joins(&bench);
        drag_along(&mut bench, diamond, diamond + vec2(0.0, -40.0));
        let bent = joins(&bench);
        assert!(bent[7].bend >= 2.0, "{:?}", bent[7]);
        for index in 0..7 {
            assert_eq!(bent[index], straight[index], "the others stay");
        }
        for layer in lines(&bench) {
            assert_eq!(layer[..3], [2, 2, 2]);
            assert!(layer[3] > 2, "the bent one is a curve");
        }
        assert!(bench.has_text(&format!("Bend8 = {}", bent[7].bend)));

        let diamond = on_screen(&bench, point_handles::bend_id(preview, 7));
        click_with(&mut bench, diamond, PointerButton::Primary, Modifiers::NONE);
        assert_eq!(joins(&bench), bent, "a click on it adds no point");
        click_with(
            &mut bench,
            diamond,
            PointerButton::Secondary,
            Modifiers::NONE,
        );
        assert_eq!(joins(&bench), straight, "a right-click makes it straight");
        bench.undo();
        assert_eq!(joins(&bench), bent, "one Undo step");
        bench.undo();
        assert_eq!(joins(&bench), straight, "the drag is one too");
    }

    #[test]
    fn a_mistyped_point_says_how_to_write_one_and_a_flower_is_a_filled_closed_outline() {
        use starvizion_render::Primitive;
        let mut bench = Bench::new("engram-flower");
        let (id, engram) = a_path_in_its_tab(&mut bench);
        paste_into_starcalc(&mut bench, engram, "P1 = (0, 0)\nP2 = (10, \nP3 = (30, 10)");
        assert!(
            bench.has_text("line 2: write a point as `P2 = (x, y)`, each a number or a formula"),
            "{:?}",
            bench.texts
        );

        let petals: Vec<String> = (0..12)
            .map(|step| {
                let angle = f64::from(step) * std::f64::consts::PI / 6.0;
                let radius = if step % 2 == 0 { 40.0 } else { 15.0 };
                let (x, y) = (angle.cos() * radius, angle.sin() * radius);
                format!("P{} = ({:.0}, {:.0})", step + 1, x, y)
            })
            .collect();
        let flower = format!("Closed = true\n\n{}", petals.join("\n"));
        paste_into_starcalc(&mut bench, engram, &flower);
        let path = bench.app.library.engram(engram).unwrap().clone();
        assert_eq!(path.points().len(), 12);
        assert!(path.look.fill);
        let picture = bench.app.runtime.picture(id).unwrap();
        for layer in &picture.layers {
            let Primitive::Figure { figure } = &layer.primitive else {
                panic!("a Path is a figure");
            };
            assert!(
                layer.filled && figure.inside.len() == 1,
                "filled inside its outline"
            );
        }
    }

    #[test]
    fn a_switch_turned_off_in_the_engrams_tab_takes_its_row_off_the_synapses() {
        let mut bench = Bench::new("engram-switch");
        let (id, engram) = an_engram_through_two_synapses(&mut bench);
        let synapses: Vec<_> = {
            let graph = &bench.app.library.vizlet(id).unwrap().graph;
            let kinds = graph.nodes().iter().map(|node| &node.kind);
            kinds
                .filter_map(|kind| match *kind {
                    NodeKind::Synapse(synapse) => Some(synapse),
                    _ => None,
                })
                .collect()
        };
        for &synapse in &synapses {
            let library = &mut bench.app.library;
            let mut with = library.synapse(synapse).unwrap().clone();
            with.slots.set_formula("Colour", Some("#FF0000"));
            library.insert_synapse(with);
        }
        bench.click("Edit");
        let engram_now = bench.app.library.engram(engram).unwrap().clone();
        // WHY: the node's grid takes its widths in the frame after it is first drawn.
        bench.frame(Vec::new());
        let switch = engram_rows::switch_id(&engram_now, Place::Editor, "Colour");
        let switch = on_screen(&bench, switch);
        click_with(&mut bench, switch, PointerButton::Primary, Modifiers::NONE);
        assert!(
            !bench
                .app
                .library
                .engram(engram)
                .unwrap()
                .in_synapse("Colour")
        );
        for synapse in synapses {
            let slots = &bench.app.library.synapse(synapse).unwrap().slots;
            assert_eq!(slots.color, None, "its formula went, as on the graph");
        }
    }

    #[test]
    fn the_preview_says_how_large_it_shows_and_input_sources_opens_above_the_shapes() {
        let mut bench = Bench::new("engram-preview");
        let (_, engram) = an_engram_through_two_synapses(&mut bench);
        bench.click("Edit");
        bench.click("⏵ Input sources");
        assert!(bench.has_text("⏷ Input sources"));
        assert!(bench.has_text("DEVICES"));

        let mut shown_at = |side: f64| {
            let library = &mut bench.app.library;
            let mut circle = library.engram(engram).unwrap().clone();
            circle.set_number("Width", side);
            circle.set_number("Height", side);
            library.insert_engram(circle);
            bench.frame(Vec::new());
            bench.frame(Vec::new());
            let mut texts = bench.texts.iter();
            let says =
                texts.find_map(|(text, _)| text.strip_prefix("shown at ")?.strip_suffix('%'));
            says.unwrap().parse::<f64>().unwrap()
        };
        let (small, large) = (shown_at(1000.0), shown_at(2000.0));
        assert!((small / large - 2.0).abs() < 0.2, "{small}% and {large}%");
        assert!(shown_at(10_000.0) > 0.0, "a very large one still fits");
    }

    #[test]
    fn a_piece_dragged_into_starcalc_gives_its_line_which_changes_like_its_box() {
        use starvizion_model::SettingValue;

        use crate::starcalc_area;
        let mut bench = Bench::new("engram-starcalc");
        let (_, engram) = an_engram_through_two_synapses(&mut bench);
        bench.click("Edit");
        let engram_now = |bench: &Bench| bench.app.library.engram(engram).unwrap().clone();
        let width_now = |bench: &Bench| engram_now(bench).setting("Width").unwrap();
        let area = engram_editor::starcalc_id(engram_editor::editor_id(engram));
        let field = bench.context.read_response(starcalc_area::field_id(area));
        let field = field.unwrap().rect;
        let piece = starcalc_area::piece_id(area, "WHAT IT DRAWS", "Width");
        let from = on_screen(&bench, piece);
        let to = field.left_bottom() + vec2(30.0, -8.0);
        bench.frame(vec![Event::PointerMoved(from)]);
        bench.button(from, true);
        for step in [0.3, 0.7, 1.0] {
            bench.frame(vec![Event::PointerMoved(from + (to - from) * step)]);
        }
        bench.button(to, false);
        bench.frame(Vec::new());
        let SettingValue::Number(width) = width_now(&bench) else {
            panic!("Width is a number");
        };
        let line = format!("Width = {width}");
        assert!(bench.has_text(&line), "{line} in {:?}", bench.texts);
        assert_eq!(
            engram_now(&bench).custom_formula(),
            None,
            "still the preset"
        );

        for _ in 0..width.to_string().len() {
            bench.press(Modifiers::NONE, Key::Backspace);
        }
        bench.frame(vec![Event::Text("55".to_owned())]);
        assert_eq!(
            width_now(&bench),
            SettingValue::Number(55.0),
            "from the text"
        );

        bench.press(Modifiers::NONE, Key::Escape);
        let boxed = engram_rows::number_id(&engram_now(&bench), Place::Editor, "Width");
        let boxed = on_screen(&bench, boxed);
        click_at(&mut bench, boxed);
        bench.press(Modifiers::COMMAND, Key::A);
        for letter in ["7", "0"] {
            bench.frame(vec![Event::Text(letter.to_owned())]);
        }
        bench.press(Modifiers::NONE, Key::Enter);
        assert_eq!(
            width_now(&bench),
            SettingValue::Number(70.0),
            "from its box"
        );
        assert!(bench.has_text("Width = 70"), "and the text follows it");

        bench.undo();
        assert_eq!(width_now(&bench), SettingValue::Number(55.0));
        let tab = EditorTab::Engram {
            vizlet: bench
                .app
                .graph_editor
                .focused_tab()
                .unwrap()
                .vizlet()
                .unwrap(),
            engram,
        };
        assert_eq!(
            bench.app.graph_editor.focused_tab(),
            Some(tab),
            "Undo stays on its tab"
        );
    }

    #[test]
    fn undo_stays_lit_after_a_save_and_what_it_undid_is_saved() {
        let mut bench = Bench::new("undo-saved");
        let id = bench.vizlet();
        bench.rename(id, "Before");
        bench.rename(id, "After");
        let saved = |app: &StarVizionApp| {
            let status = app.autosave.as_ref().unwrap().status();
            status == SaveStatus::Saved
        };
        bench.until(saved);
        bench.time += 60.0;
        for _ in 0..3 {
            bench.frame(Vec::new());
        }

        assert!(bench.lit(Way::Undo));
        bench.undo();
        assert_eq!(bench.name(id).as_deref(), Some("Before"));

        bench.restart();
        assert_eq!(bench.name(id).as_deref(), Some("Before"));
        assert!(!bench.lit(Way::Undo), "only until StarVizion closes");
    }

    #[test]
    fn a_deleted_vizlet_that_was_not_loaded_comes_back_with_everything_in_it() {
        let mut bench = Bench::new("undo-delete");
        let id = bench.vizlet();
        bench.click("+ Engram");
        bench.press(Modifiers::NONE, Key::Escape);
        let whole = bench.app.library.whole_vizlet(id).unwrap();
        bench.app.switch(id, false);
        bench.app.graph_editor.close(id);
        bench.frame(Vec::new());
        bench.restart();
        assert!(bench.app.library.vizlet(id).is_none(), "not loaded");

        bench.app.delete_vizlet(id);
        bench.until(|app| !app.library.has_vizlet(id));
        bench.app.go(Way::Undo);
        assert_eq!(bench.app.library.whole_vizlet(id), Some(whole.clone()));
        assert!(!bench.app.windows.is_on(id), "it was off");

        bench.app.go(Way::Redo);
        assert!(!bench.app.library.has_vizlet(id));
        bench.app.go(Way::Undo);
        bench.restart();
        assert!(bench.app.library.has_vizlet(id));
        bench.app.open_in_editor(id);
        bench.until(|app| app.library.vizlet(id).is_some());
        assert_eq!(bench.app.library.whole_vizlet(id), Some(whole));
    }

    #[test]
    fn a_formula_on_a_point_is_undone_and_redone() {
        let mut bench = Bench::new("undo-point");
        let id = bench.vizlet();
        bench.click("+ Engram");
        bench.press(Modifiers::NONE, Key::Escape);
        let engram = |bench: &Bench| {
            let whole = bench.app.library.whole_vizlet(id).unwrap();
            whole.engrams[0].clone()
        };
        let mut path = engram(&bench);
        path.apply_preset(starvizion_model::Preset::named("Path").unwrap());
        let before = path.clone();
        let mut after = path.clone();
        after.set_formula("P2X", "Thickness * 3");
        for edited in [path, after.clone()] {
            bench.app.gestures.single();
            bench.app.library.insert_engram(edited.clone());
            bench
                .app
                .library_changed(vec![Item::Engram(edited)], By::User);
            bench.frame(Vec::new());
        }
        bench.app.go(Way::Undo);
        assert_eq!(engram(&bench), before);
        bench.app.go(Way::Redo);
        assert_eq!(engram(&bench), after);
    }

    #[test]
    fn the_outlines_alignment_style_and_spacing_are_undone_and_redone() {
        let mut bench = Bench::new("undo-outline");
        let id = bench.vizlet();
        bench.click("+ Engram");
        bench.press(Modifiers::NONE, Key::Escape);
        let engram = |bench: &Bench| {
            let whole = bench.app.library.whole_vizlet(id).unwrap();
            whole.engrams[0].clone()
        };
        let before = engram(&bench);
        let mut after = before.clone();
        after.look.outline_align = starvizion_model::OutlineAlign::Inside;
        after.look.outline_style = starvizion_model::OutlineStyle::Dotted;
        after.look.dash_spacing = 12.0;
        bench.app.gestures.single();
        bench.app.library.insert_engram(after.clone());
        bench
            .app
            .library_changed(vec![Item::Engram(after.clone())], By::User);
        bench.frame(Vec::new());
        bench.app.go(Way::Undo);
        assert_eq!(engram(&bench), before);
        bench.app.go(Way::Redo);
        assert_eq!(engram(&bench), after);
    }

    #[test]
    fn a_kinesis_effects_switch_and_value_are_undone_and_redone() {
        let mut bench = Bench::new("undo-effects");
        let id = bench.vizlet();
        bench.click("+ Kinesis");
        bench.press(Modifiers::NONE, Key::Escape);
        let kinesis = |bench: &Bench| {
            let whole = bench.app.library.whole_vizlet(id).unwrap();
            whole.kineses[0].clone()
        };
        let before = kinesis(&bench);
        let mut after = before.clone();
        after.set_in_synapse("Wave", true);
        after.wave = 9.5;
        bench.app.gestures.single();
        bench.app.library.insert_kinesis(after.clone());
        bench
            .app
            .library_changed(vec![Item::Kinesis(after.clone())], By::User);
        bench.frame(Vec::new());
        bench.app.go(Way::Undo);
        assert_eq!(kinesis(&bench), before);
        bench.app.go(Way::Redo);
        assert_eq!(kinesis(&bench), after);
    }

    #[test]
    fn a_glias_opacity_and_its_switch_are_undone_and_redone() {
        let mut bench = Bench::new("undo-glia");
        let id = bench.vizlet();
        bench.click("+ Glia");
        bench.press(Modifiers::NONE, Key::Escape);
        let glia = |bench: &Bench| {
            let whole = bench.app.library.whole_vizlet(id).unwrap();
            whole.glias[0].clone()
        };
        let before = glia(&bench);
        assert_eq!(before.name, "New Glia");
        let mut after = before.clone();
        after.set_in_synapse("Opacity", true);
        after.opacity = 0.25;
        bench.app.gestures.single();
        bench.app.library.insert_glia(after.clone());
        bench
            .app
            .library_changed(vec![Item::Glia(after.clone())], By::User);
        bench.frame(Vec::new());
        bench.app.go(Way::Undo);
        assert_eq!(glia(&bench), before);
        bench.app.go(Way::Redo);
        assert_eq!(glia(&bench), after);
    }

    #[test]
    fn a_glias_shadow_its_switches_its_colour_and_its_gradient_are_undone_and_redone() {
        let mut bench = Bench::new("undo-glia-shadow");
        let id = bench.vizlet();
        bench.click("+ Glia");
        bench.press(Modifiers::NONE, Key::Escape);
        let glia = |bench: &Bench| {
            let whole = bench.app.library.whole_vizlet(id).unwrap();
            whole.glias[0].clone()
        };
        let before = glia(&bench);
        let mut after = before.clone();
        after.set_in_synapse("ShadowAlpha", true);
        after.set_in_synapse("ShadowColour", true);
        after.shadow_x = -4.0;
        after.shadow_colour = Rgba::opaque(0, 0, 0xFF);
        after.gradient.amount = 1.0;
        after.gradient.add_stop(0.5);
        bench.app.gestures.single();
        bench.app.library.insert_glia(after.clone());
        bench
            .app
            .library_changed(vec![Item::Glia(after.clone())], By::User);
        bench.frame(Vec::new());
        bench.app.go(Way::Undo);
        assert_eq!(glia(&bench), before);
        bench.app.go(Way::Redo);
        assert_eq!(glia(&bench), after);
    }

    #[test]
    fn a_glias_blend_mode_tint_pulse_and_flicker_are_undone_and_redone() {
        let mut bench = Bench::new("undo-glia-blend");
        let id = bench.vizlet();
        bench.click("+ Glia");
        bench.press(Modifiers::NONE, Key::Escape);
        let glia = |bench: &Bench| {
            let whole = bench.app.library.whole_vizlet(id).unwrap();
            whole.glias[0].clone()
        };
        let before = glia(&bench);
        let mut after = before.clone();
        after.set_in_synapse("BlendMode", true);
        after.blend_mode = starvizion_model::BlendMode::Screen;
        (after.tint_amount, after.tint_colour) = (0.5, Rgba::opaque(0, 0, 0xFF));
        (after.pulse_amount, after.pulse_speed, after.flicker) = (0.6, 2.0, 0.1);
        bench.app.gestures.single();
        bench.app.library.insert_glia(after.clone());
        bench
            .app
            .library_changed(vec![Item::Glia(after.clone())], By::User);
        bench.frame(Vec::new());
        bench.app.go(Way::Undo);
        assert_eq!(glia(&bench), before);
        bench.app.go(Way::Redo);
        assert_eq!(glia(&bench), after);
    }

    #[test]
    fn a_glia_saved_to_the_library_is_there_after_a_restart() {
        let mut bench = Bench::new("library-glia");
        let id = bench.vizlet();
        bench.click("+ Glia");
        bench.press(Modifiers::NONE, Key::Enter);
        bench.click("Library · Selected Node · Vizlet Window");
        let graph = &bench.app.library.vizlet(id).unwrap().graph;
        let node = graph.nodes()[0].id;
        bench.app.graph_editor.show_node(id, node);
        bench.frame(Vec::new());
        bench.click("Save to Library");

        bench.restart();
        let saved = bench.app.user_library.saved();
        assert_eq!(saved.len(), 1);
        assert_eq!(
            (saved[0].kind, saved[0].name.as_str()),
            (SavedKind::Glia, "New Glia")
        );
        let card = saved[0].clone();
        bench.app.panel_action(PanelAction::Use(card));
        bench.until(Bench::is_idle);
        assert_eq!(bench.nodes(id).len(), 2);
    }

    #[test]
    fn a_list_settings_switch_and_its_two_pickers_are_undone_and_redone() {
        let mut bench = Bench::new("undo-list");
        let id = bench.vizlet();
        bench.click("+ Engram");
        bench.press(Modifiers::NONE, Key::Escape);
        bench.click("+ Synapse");
        bench.press(Modifiers::NONE, Key::Escape);
        let whole = |bench: &Bench| bench.app.library.whole_vizlet(id).unwrap();
        let before = whole(&bench);
        let mut engram = before.engrams[0].clone();
        engram.set_in_synapse("OutlineStyle", true);
        let mut synapse = before.synapses[0].clone();
        synapse.add_input("Fire", starvizion_model::ValueType::Boolean);
        synapse
            .slots
            .set_formula("OutlineStyle", Some("Fire ? Dashed : Solid"));
        let mut picked = synapse.clone();
        picked
            .slots
            .set_formula("OutlineStyle", Some("Fire ? Dotted : Solid"));
        for edited in [
            Item::Engram(engram.clone()),
            Item::Synapse(synapse.clone()),
            Item::Synapse(picked.clone()),
        ] {
            bench.app.gestures.single();
            match &edited {
                Item::Engram(engram) => bench.app.library.insert_engram(engram.clone()),
                Item::Synapse(synapse) => bench.app.library.insert_synapse(synapse.clone()),
                _ => unreachable!(),
            }
            bench.app.library_changed(vec![edited], By::User);
            bench.frame(Vec::new());
        }

        bench.app.go(Way::Undo);
        assert_eq!(whole(&bench).synapses[0], synapse, "the picker");
        bench.app.go(Way::Undo);
        bench.app.go(Way::Undo);
        assert!(
            !whole(&bench).engrams[0].in_synapse("OutlineStyle"),
            "the switch"
        );
        for _ in 0..3 {
            bench.app.go(Way::Redo);
        }
        assert!(whole(&bench).engrams[0].in_synapse("OutlineStyle"));
        assert_eq!(whole(&bench).synapses[0], picked);
    }

    /// Clicks the On/Off button on the Vizlet's node.
    fn click_on_off(bench: &mut Bench, id: VizletId) {
        let button = crate::graph_editor::on_off_id(id);
        let button = bench.context.read_response(button).unwrap();
        let to_screen = bench.context.layer_transform_to_global(button.layer_id);
        bench.click_at(to_screen.unwrap_or_default() * button.rect.center());
    }

    #[test]
    fn on_off_on_the_vizlet_node_closes_and_opens_the_window_and_leaves_the_rest() {
        let mut bench = Bench::new("on-off");
        let id = bench.vizlet();
        let moved = WindowAction::Moved(WindowPosition { x: 321.0, y: 123.0 });
        bench.app.change_window(id, moved);
        bench.frame(Vec::new());
        let before = bench.app.library.whole_vizlet(id);
        let steps = bench.app.history.next(Way::Undo);
        let is_open = |bench: &Bench| bench.app.windows.readout(id).is_some();
        assert!(bench.app.windows.is_on(id) && is_open(&bench));

        click_on_off(&mut bench, id);
        assert!(!bench.app.windows.is_on(id));
        assert!(!is_open(&bench), "there is no window, not an empty one");
        assert!(bench.app.graph_editor.open_vizlets().any(|it| it == id));
        assert_eq!(bench.app.library.whole_vizlet(id), before);

        click_on_off(&mut bench, id);
        assert!(bench.app.windows.is_on(id) && is_open(&bench));
        assert_eq!(bench.app.library.whole_vizlet(id), before, "same place");
        assert_eq!(bench.app.history.next(Way::Undo), steps, "no step to undo");

        // WHY: as the Library and Close in the window's menu do it.
        bench.app.switch(id, false);
        bench.frame(Vec::new());
        click_on_off(&mut bench, id);
        assert!(bench.app.windows.is_on(id), "it knew it was off");
    }

    #[test]
    fn a_vizlet_that_was_on_is_on_again_and_a_new_one_goes_with_undo() {
        let mut bench = Bench::new("undo-new");
        let id = bench.vizlet();
        bench.app.gestures.single();
        bench.app.delete_vizlet(id);
        bench.frame(Vec::new());
        assert!(!bench.app.windows.is_on(id));
        bench.undo();
        assert!(bench.app.windows.is_on(id));

        bench.undo();
        assert_eq!(bench.name(id), None);
        assert!(bench.app.graph_editor.open_vizlets().next().is_none());
        assert!(!bench.lit(Way::Undo) && bench.lit(Way::Redo));
    }

    #[test]
    fn new_vizlets_made_one_after_the_other_do_not_hide_each_other() {
        let mut bench = Bench::new("new-places");
        // WHY: a test has no monitor, so only the first place is there for all of them.
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1920.0, 1040.0));
        let place = |bench: &Bench, id| bench.app.library.vizlet(id).unwrap().window.position;
        let first = bench.vizlet();
        let (mut areas, mut places) = (Vec::new(), Vec::new());
        for id in [first, bench.vizlet()] {
            let at = new_vizlet_place::place(Some(screen), new_vizlet_place::NEW_SIZE, &areas);
            bench.app.change_window(id, WindowAction::Moved(at));
            bench.frame(Vec::new());
            let window = &bench.app.library.vizlet(id).unwrap().window;
            areas.push(new_vizlet_place::area(window));
            places.push(place(&bench, id));
        }
        assert_ne!(places[0], places[1]);

        bench.restart();

        assert_eq!(place(&bench, first), places[0], "it is back where it was");
    }

    #[test]
    fn the_outline_of_a_new_vizlet_is_undone_redone_saved_and_duplicated() {
        let mut bench = Bench::new("outline");
        let id = bench.vizlet();
        let outline = |bench: &Bench, id| bench.app.library.vizlet(id).unwrap().window.outline;
        assert!(outline(&bench, id), "on for a new one");
        bench.app.shell.right_tab = RightTab::VizletWindow;
        bench.app.shell.right_folded = false;
        bench.frame(Vec::new());

        bench.click("Show outline");
        assert!(!outline(&bench, id));
        bench.undo();
        assert!(outline(&bench, id));
        bench.press(Modifiers::COMMAND, Key::Y);
        assert!(!outline(&bench, id));

        bench.app.duplicate_vizlet(id);
        let copy = bench.app.library_view.selected(&bench.app.library).unwrap();
        assert_ne!(copy, id);
        assert!(!outline(&bench, copy), "as the original");

        bench.restart();
        assert!(!outline(&bench, id), "still off after a restart");
    }

    #[test]
    fn keys_in_a_text_field_undo_the_typing_there() {
        let mut bench = Bench::new("undo-typing");
        let id = bench.vizlet();
        bench.rename(id, "Named");
        bench.press(Modifiers::COMMAND, Key::F);
        bench.frame(vec![Event::Text("abc".to_owned())]);
        assert!(bench.context.text_edit_focused());

        bench.undo();

        assert_eq!(bench.name(id).as_deref(), Some("Named"));
        assert!(!bench.lit(Way::Redo));
    }

    #[test]
    fn a_dragged_window_leaves_what_can_be_redone() {
        let mut bench = Bench::new("undo-window");
        let id = bench.vizlet();
        bench.rename(id, "Named");
        bench.undo();
        let at = starvizion_model::WindowPosition { x: 7.0, y: 8.0 };

        bench.app.change_window(id, WindowAction::Moved(at));

        assert!(bench.lit(Way::Redo));
        bench.press(Modifiers::COMMAND, Key::Y);
        let vizlet = bench.app.library.vizlet(id).unwrap();
        assert_eq!(
            (vizlet.name.as_str(), vizlet.window.position),
            ("Named", at)
        );
    }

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

    #[test]
    fn one_undo_takes_back_both_locked_sizes_and_the_lock_itself() {
        let mut bench = Bench::new("size-lock");
        let (_, id) = an_engram_through_two_synapses(&mut bench);
        bench.click("Edit");
        let mut circle = bench.app.library.engram(id).unwrap().clone();
        circle.apply_preset(starvizion_model::Preset::named("Circle").unwrap());
        bench.app.library.insert_engram(circle);
        bench.frame(Vec::new());
        let now = |bench: &Bench| bench.app.library.engram(id).unwrap().clone();
        let boxed = engram_rows::number_id(&now(&bench), Place::Editor, "Width");
        let at = on_screen(&bench, boxed);
        click_at(&mut bench, at);
        bench.press(Modifiers::COMMAND, Key::A);
        bench.frame(vec![Event::Text("50".to_owned())]);
        bench.press(Modifiers::NONE, Key::Enter);
        assert_eq!(now(&bench).sizes(), Some([50.0, 50.0]));
        let chain = engram_rows::chain_id(&now(&bench), Place::Editor);
        let at = on_screen(&bench, chain);
        click_at(&mut bench, at);
        assert!(now(&bench).size_lock().is_none());
        bench.undo();
        assert!(now(&bench).size_lock().is_some());
        assert_eq!(now(&bench).sizes(), Some([50.0, 50.0]));
        bench.undo();
        assert_eq!(now(&bench).sizes(), Some([20.0, 20.0]));
    }

    #[test]
    fn a_renamed_engram_is_followed_in_the_multiplier_box_in_one_step_of_undo() {
        let mut bench = Bench::new("copies-rename");
        let id = bench.vizlet();
        let app = &mut bench.app;
        let mut synapse = starvizion_model::Synapse::new("Copying");
        let pin = synapse.add_object();
        synapse.copies.text = "Dot * 4\n  Width = 40 * copy".to_owned();
        let preset = starvizion_model::Preset::named("Circle").unwrap();
        let look = starvizion_model::Look::solid(starvizion_model::Rgba::WHITE);
        let mut dot = starvizion_model::Engram::new("Dot", preset, look);
        app.library.insert_synapse(synapse.clone());
        app.library.insert_engram(dot.clone());
        let mut vizlet = app.library.vizlet(id).unwrap().clone();
        let mut add = |kind| {
            let at = GraphPosition::default();
            vizlet.graph.add_node(kind, at, &app.library).unwrap()
        };
        let engram = add(starvizion_model::NodeKind::Engram(dot.id()));
        let node = add(starvizion_model::NodeKind::Synapse(synapse.id()));
        let end = |node, port| starvizion_model::Endpoint { node, port };
        let to = end(node, starvizion_model::Port::Pin(pin));
        let from = end(engram, starvizion_model::Port::Fixed);
        vizlet.graph.connect(from, to, &app.library).unwrap();
        app.library.insert_vizlet(vizlet.clone());
        app.graph_editor.vizlet_changed(&vizlet);
        app.gestures.single();
        app.library_changed(vec![Item::Vizlet(vizlet)], By::User);

        dot.name = "Range Ring".to_owned();
        app.library.insert_engram(dot.clone());
        app.gestures.single();
        app.library_changed(vec![Item::Engram(dot.clone())], By::User);

        let text = |app: &StarVizionApp| {
            app.library
                .synapse(synapse.id())
                .unwrap()
                .copies
                .text
                .clone()
        };
        assert_eq!(text(app), "Range Ring * 4\n  Width = 40 * copy");
        app.go(Way::Undo);
        assert_eq!(text(app), "Dot * 4\n  Width = 40 * copy");
        assert_eq!(app.library.engram(dot.id()).unwrap().name, "Dot");
        app.go(Way::Redo);
        assert_eq!(text(app), "Range Ring * 4\n  Width = 40 * copy");
    }
}
