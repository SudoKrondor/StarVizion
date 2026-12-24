//! Every shown Vizlet's window (D18, D32, D47): one window per Vizlet, frameless, transparent,
//! without OS resize handles, at its saved size and position, always on top and click-through as
//! its settings say (`docs/vizlet-and-node-system.md`, The Vizlet). Left-drag moves it unless it
//! is locked; right-click gives Edit, Lock/Unlock and Close (`docs/ui-layout.md`, Live Vizlet
//! Context Menu). A window redraws only when what it shows changed.
//!
//! Which Vizlets are shown is kept in `shown-vizlets.json` in the per-user config folder, not in
//! the Vizlet's own file. A Vizlet set to open when StarVizion starts is switched on at start as
//! well, and that setting is in its file, so it travels with it (D49).
//!
//! The windows are not eframe's (D47): `own_window.rs` draws them on StarVizion's own event loop
//! and timer. This module decides which windows there are and what each draws: the main window
//! hands each one what to draw through shared state, and the window hands back what the pilot
//! did there.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, PointerButton, Pos2, Sense, Ui, Vec2, ViewportBuilder, ViewportCommand, ViewportId,
    WindowLevel,
};

use crate::own_window::{OwnWindowsLink, Wanted};
use crate::settings_file::LatestSave;
use serde::{Deserialize, Serialize};
use starvizion_model::{Library, Vizlet, VizletId, WindowPosition};
use starvizion_render::{Face, TextFont};

use crate::fonts::{self, SystemFonts};
use crate::runtime::Runtime;
use crate::settings_file;
use crate::vizlet_picture::Picture;

const SHOWN_FILE: &str = "shown-vizlets.json";

/// What the pilot did in a Vizlet's window, for the main window to carry out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WindowAction {
    /// Open the Vizlet in the Editor.
    Edit,
    ToggleLock,
    /// Switch the Vizlet off: from the menu, or the OS closing the window (Alt+F4).
    Close,
    /// The window is now here. Never reported on native Wayland (no XWayland, D52), where a window
    /// cannot learn where it is.
    Moved(WindowPosition),
}

pub struct VizletWindows {
    /// The Vizlets switched on, in the order they were switched on.
    shown: Vec<VizletId>,
    shown_save: LatestSave<StoredShown>,
    open: HashMap<VizletId, OpenWindow>,
    /// The windows `own_window.rs` should have open, and what each draws.
    own: OwnWindowsLink,
    /// The installed fonts the windows' Texts are drawn in.
    fonts: Arc<SystemFonts>,
}

/// The shown list as stored.
#[derive(Serialize, Deserialize)]
struct StoredShown {
    shown: Vec<VizletId>,
}

struct OpenWindow {
    /// Where the window was opened, or last asked to move to by a position typed in. The
    /// viewport keeps this position: given the saved one each frame, egui would move the window
    /// back while the pilot drags it.
    placed_at: Pos2,
    /// Where the window is as far as the main window knows: where it was placed, or where it
    /// last said it had moved to. A saved position other than this was typed in, and moves it.
    known_at: Pos2,
    /// What the window was last handed, which the next frame is compared against.
    published: Option<Frame>,
    shared: Arc<Shared>,
}

/// What a window draws, and whether it may be dragged.
#[derive(Debug, Clone, PartialEq)]
struct Frame {
    picture: Picture,
    locked: bool,
}

/// What a window and the main window share. Neither holds a lock while drawing.
#[derive(Default)]
pub(crate) struct Shared {
    frame: Mutex<Option<Frame>>,
    actions: Mutex<Vec<WindowAction>>,
    /// The position last reported, so a window that did not move reports nothing.
    reported: Mutex<Option<Pos2>>,
    /// A new frame was handed over that the window has not drawn yet.
    pub(crate) changed: AtomicBool,
    /// The main window's context, woken when the pilot does something in the window. The window
    /// has an egui context of its own, which would not reach the main one.
    main: OnceLock<egui::Context>,
    /// The installed fonts its Texts are drawn in, set with `main`.
    fonts: OnceLock<Arc<SystemFonts>>,
    /// When the window drew its recent frames, and how long each took.
    frames: Mutex<VecDeque<(Instant, Duration)>>,
}

/// How far back the Vizlet Window tab's frames-per-second readout looks.
const READOUT_SPAN: Duration = Duration::from_secs(1);

/// What a Vizlet's window drew lately, for the Vizlet Window tab.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Readout {
    /// Frames drawn in the last second.
    pub frames: usize,
    /// Their average time, from reading input to showing the frame.
    pub milliseconds: f64,
}

impl Shared {
    /// The OS asked the window to close (Alt+F4).
    pub(crate) fn close_requested(&self) {
        self.push(WindowAction::Close);
    }

    /// The window drew a frame, which took `took`.
    pub(crate) fn record_frame(&self, took: Duration) {
        let now = Instant::now();
        let mut frames = lock(&self.frames);
        frames.push_back((now, took));
        while frames
            .front()
            .is_some_and(|(at, _)| now.duration_since(*at) > READOUT_SPAN)
        {
            frames.pop_front();
        }
    }

    fn readout(&self) -> Readout {
        let now = Instant::now();
        let frames = lock(&self.frames);
        let recent: Vec<Duration> = frames
            .iter()
            .filter(|(at, _)| now.duration_since(*at) <= READOUT_SPAN)
            .map(|(_, took)| *took)
            .collect();
        if recent.is_empty() {
            return Readout::default();
        }
        let total: Duration = recent.iter().sum();
        Readout {
            frames: recent.len(),
            milliseconds: total.as_secs_f64() * 1000.0 / recent.len() as f64,
        }
    }

    fn push(&self, action: WindowAction) {
        lock(&self.actions).push(action);
        if let Some(main) = self.main.get() {
            main.request_repaint_of(ViewportId::ROOT);
        }
    }
}

impl VizletWindows {
    /// Reads which Vizlets were shown when StarVizion last ran. Vizlets no longer in `library`
    /// are left out.
    pub fn load(library: &Library, own: OwnWindowsLink, fonts: Arc<SystemFonts>) -> VizletWindows {
        let shown_path = settings_file::path(SHOWN_FILE);
        let stored = shown_path
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|path| settings_file::load::<StoredShown>(path));
        let stored = match stored {
            Ok(Some(stored)) => stored.shown,
            Ok(None) => Vec::new(),
            Err(error) => {
                // WHY: losing which windows were open is an inconvenience, not a reason to stop.
                tracing::error!("which Vizlets were shown was not read: {error}");
                Vec::new()
            }
        };
        let shown = shown_at_start(stored, library);
        VizletWindows {
            shown,
            shown_save: LatestSave::new(shown_path, "shown Vizlets"),
            open: HashMap::new(),
            own,
            fonts,
        }
    }

    pub fn is_shown(&self, id: VizletId) -> bool {
        self.shown.contains(&id)
    }

    /// The Vizlets switched on.
    pub fn shown(&self) -> &[VizletId] {
        &self.shown
    }

    /// Switches a Vizlet's window on or off, and saves which are shown.
    pub fn set_shown(&mut self, id: VizletId, shown: bool) {
        if shown == self.is_shown(id) {
            return;
        }
        if shown {
            self.shown.push(id);
        } else {
            self.shown.retain(|&other| other != id);
        }
        let stored = StoredShown {
            shown: self.shown.clone(),
        };
        self.shown_save.save(stored);
    }

    /// Hands each shown window what it should draw now, and asks it to redraw only if that
    /// changed. Windows of Vizlets switched off or gone are forgotten. Returns how many windows
    /// were asked to redraw.
    pub fn update(&mut self, context: &egui::Context, library: &Library, runtime: &Runtime) -> u32 {
        let mut redrawn = 0;
        let shown = &self.shown;
        self.open
            .retain(|id, _| shown.contains(id) && library.vizlet(*id).is_some());
        let mut own = HashMap::new();
        for &id in shown {
            let (Some(vizlet), Some(picture)) = (library.vizlet(id), runtime.picture(id)) else {
                continue;
            };
            let window = self.open.entry(id).or_insert_with(|| OpenWindow {
                placed_at: position(vizlet),
                known_at: position(vizlet),
                published: None,
                shared: Arc::default(),
            });
            window.follow(position(vizlet));
            window.shared.main.get_or_init(|| context.clone());
            window.shared.fonts.get_or_init(|| Arc::clone(&self.fonts));
            own.insert(
                id,
                Wanted {
                    builder: builder(vizlet, window.placed_at),
                    shared: Arc::clone(&window.shared),
                    capture: vizlet.window.capture_window,
                },
            );
            let locked = vizlet.window.locked;
            let same = |frame: &Frame| frame.picture == *picture && frame.locked == locked;
            if window.published.as_ref().is_some_and(same) {
                continue;
            }
            let frame = Frame {
                picture: picture.clone(),
                locked,
            };
            *lock(&window.shared.frame) = Some(frame.clone());
            window.published = Some(frame);
            window.shared.changed.store(true, Ordering::Release);
            redrawn += 1;
        }
        *lock(&self.own) = own;
        redrawn
    }

    /// What the Vizlet's window drew lately, or `None` while it has no window.
    pub fn readout(&self, id: VizletId) -> Option<Readout> {
        self.open.get(&id).map(|window| window.shared.readout())
    }

    /// What the pilot did in the windows since the last call, oldest first.
    pub fn take_actions(&mut self) -> Vec<(VizletId, WindowAction)> {
        let mut actions = Vec::new();
        for (&id, window) in &mut self.open {
            let taken: Vec<WindowAction> = lock(&window.shared.actions).drain(..).collect();
            for action in &taken {
                if let WindowAction::Moved(at) = action {
                    window.known_at = Pos2::new(at.x, at.y);
                }
            }
            actions.extend(taken.into_iter().map(|action| (id, action)));
        }
        actions
    }
}

impl OpenWindow {
    /// The Vizlet's saved position is `saved`: if the window did not move there itself, it was
    /// typed in, and the window is moved there.
    fn follow(&mut self, saved: Pos2) {
        if saved != self.known_at {
            self.placed_at = saved;
            self.known_at = saved;
        }
    }
}

/// The Vizlets to show at start: those `stored` as shown at the last quit, then those set to open
/// when StarVizion starts. Vizlets no longer in `library` are left out.
fn shown_at_start(stored: Vec<VizletId>, library: &Library) -> Vec<VizletId> {
    // WHY: a Vizlet deleted by hand since is simply no longer shown.
    let mut shown: Vec<VizletId> = stored
        .into_iter()
        .filter(|&id| library.vizlet(id).is_some())
        .collect();
    for vizlet in library.vizlets() {
        if vizlet.window.open_at_start && !shown.contains(&vizlet.id()) {
            shown.push(vizlet.id());
        }
    }
    shown
}

fn position(vizlet: &Vizlet) -> Pos2 {
    let position = vizlet.window.position;
    Pos2::new(position.x, position.y)
}

/// The window as the pilot set it up, which `own_window.rs` opens and keeps it as.
fn builder(vizlet: &Vizlet, opened_at: Pos2) -> ViewportBuilder {
    let window = &vizlet.window;
    let level = if window.always_on_top {
        WindowLevel::AlwaysOnTop
    } else {
        WindowLevel::Normal
    };
    ViewportBuilder::default()
        // WHY: the title is how OBS and Desktop+ list the window to capture.
        .with_title(&vizlet.name)
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_window_level(level)
        .with_mouse_passthrough(window.click_through)
        .with_position(opened_at)
        .with_inner_size(Vec2::new(window.size.width(), window.size.height()))
}

/// The window's own pass: report what the pilot did, then draw.
pub(crate) fn draw(ui: &mut Ui, shared: &Shared) {
    report_position(ui, shared);
    let Some(frame) = lock(&shared.frame).clone() else {
        return;
    };
    let whole_window = ui.max_rect();
    let painter = ui.painter();
    painter.rect_filled(whole_window, 0.0, frame.picture.background);
    let context = ui.ctx();
    let face_of = |font: &TextFont| match shared.fonts.get() {
        Some(installed) => fonts::face(context, installed, font),
        None => Face::bundled(font),
    };
    for layer in &frame.picture.layers {
        starvizion_render::paint(painter, layer, &face_of);
    }
    let response = ui.interact(
        whole_window,
        ui.scope_id().with("window"),
        Sense::click_and_drag(),
    );
    if !frame.locked && response.drag_started_by(PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    response.context_menu(|ui| menu(ui, shared, frame.locked));
}

fn menu(ui: &mut Ui, shared: &Shared, locked: bool) {
    let lock_label = if locked { "Unlock" } else { "Lock" };
    for (label, action) in [
        ("Edit", WindowAction::Edit),
        (lock_label, WindowAction::ToggleLock),
        ("Close", WindowAction::Close),
    ] {
        if ui.button(label).clicked() {
            shared.push(action);
        }
    }
}

fn report_position(ui: &Ui, shared: &Shared) {
    let Some(outer) = ui.input(|input| input.viewport().outer_rect) else {
        return;
    };
    let mut reported = lock(&shared.reported);
    if *reported == Some(outer.min) {
        return;
    }
    *reported = Some(outer.min);
    drop(reported);
    let moved = WindowPosition {
        x: outer.min.x,
        y: outer.min.y,
    };
    shared.push(WindowAction::Moved(moved));
}

/// The lock, whether or not a thread panicked holding it: what it guards is replaced whole.
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_readout_counts_the_last_seconds_frames_and_their_average_time() {
        let shared = Shared::default();
        assert_eq!(shared.readout(), Readout::default());

        shared.record_frame(Duration::from_millis(2));
        shared.record_frame(Duration::from_millis(4));

        let readout = shared.readout();
        assert_eq!(readout.frames, 2);
        assert!((readout.milliseconds - 3.0).abs() < 1e-9, "{readout:?}");
    }

    #[test]
    fn frames_older_than_a_second_leave_the_readout() {
        let shared = Shared::default();
        let long_ago = Instant::now()
            .checked_sub(Duration::from_secs(5))
            .expect("the clock is past five seconds");
        lock(&shared.frames).push_back((long_ago, Duration::from_millis(9)));
        shared.record_frame(Duration::from_millis(1));

        assert_eq!(shared.readout().frames, 1);
        assert_eq!(lock(&shared.frames).len(), 1, "the old frame was dropped");
    }

    fn window() -> starvizion_model::WindowSettings {
        starvizion_model::WindowSettings {
            size: starvizion_model::WindowSize::new(300.0, 100.0).unwrap(),
            position: WindowPosition { x: 10.0, y: 20.0 },
            always_on_top: true,
            click_through: false,
            locked: false,
            overlay: true,
            capture_window: false,
            capture_background: starvizion_model::CaptureBackground::Transparent,
            open_at_start: false,
        }
    }

    fn open_window() -> OpenWindow {
        OpenWindow {
            placed_at: Pos2::new(10.0, 20.0),
            known_at: Pos2::new(10.0, 20.0),
            published: None,
            shared: Arc::default(),
        }
    }

    #[test]
    fn a_position_typed_in_moves_the_window_there() {
        let mut window = open_window();

        window.follow(Pos2::new(640.0, 80.0));

        assert_eq!(window.placed_at, Pos2::new(640.0, 80.0));
    }

    #[test]
    fn a_position_the_window_reported_itself_does_not_move_it_back() {
        let mut windows = VizletWindows {
            shown: Vec::new(),
            shown_save: LatestSave::new(Err("no folder in tests".to_owned()), "shown Vizlets"),
            open: HashMap::new(),
            own: OwnWindowsLink::default(),
            fonts: SystemFonts::none(),
        };
        let id = VizletId::generate();
        windows.open.insert(id, open_window());
        let open = &windows.open[&id];
        open.shared
            .push(WindowAction::Moved(WindowPosition { x: 300.0, y: 400.0 }));

        let actions = windows.take_actions();
        let window = windows.open.get_mut(&id).unwrap();
        window.follow(Pos2::new(300.0, 400.0));

        assert_eq!(actions.len(), 1);
        assert_eq!(
            window.placed_at,
            Pos2::new(10.0, 20.0),
            "the window keeps its own place while dragged"
        );
    }

    #[test]
    fn a_window_is_titled_with_its_vizlets_name() {
        let mut vizlet = Vizlet::new("Stick", "", window());
        vizlet.name = "Left Stick".to_owned();

        let title = builder(&vizlet, Pos2::ZERO).title;

        assert_eq!(title.as_deref(), Some("Left Stick"));
    }

    #[test]
    fn vizlets_set_to_open_at_start_are_shown_after_those_shown_at_the_last_quit() {
        let mut library = Library::default();
        let mut ids = Vec::new();
        for (name, open_at_start) in [("Last", false), ("Starts", true), ("Off", false)] {
            let vizlet = Vizlet::new(
                name,
                "",
                starvizion_model::WindowSettings {
                    open_at_start,
                    ..window()
                },
            );
            ids.push(vizlet.id());
            library.insert_vizlet(vizlet);
        }
        let gone = VizletId::generate();

        let shown = shown_at_start(vec![gone, ids[0]], &library);

        assert_eq!(shown, vec![ids[0], ids[1]]);
    }

    #[test]
    fn a_vizlet_both_shown_at_the_last_quit_and_set_to_open_at_start_is_shown_once() {
        let mut library = Library::default();
        let vizlet = Vizlet::new(
            "Both",
            "",
            starvizion_model::WindowSettings {
                open_at_start: true,
                ..window()
            },
        );
        let id = vizlet.id();
        library.insert_vizlet(vizlet);

        assert_eq!(shown_at_start(vec![id], &library), vec![id]);
    }
}
