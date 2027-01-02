//! The window of every Vizlet that is on (D18, D32, D47): one window per Vizlet, frameless, transparent,
//! without OS resize handles, at its saved size and position, always on top and click-through as
//! its settings say (`docs/vizlet-and-node-system.md`, The Vizlet). Left-drag moves it unless it
//! is locked; right-click gives Edit, Lock/Unlock and Close (`docs/ui-layout.md`, Live Vizlet
//! Context Menu). A window redraws only when what it shows changed.
//!
//! Which Vizlets are on, and who turned each on, the user or a HoloFrame, is saved in the database,
//! apart from the Vizlets (D77, D113). A Vizlet set
//! to open when StarVizion starts is switched on at start as well (D49, `storage.rs`).
//!
//! A Vizlet that is on is shown or hidden (D113). Hidden, its window stays where it is, empty and completely
//! transparent, and lets the mouse through, so OBS and Desktop+ keep it. It goes and comes back as its
//! [`Transition`] says, by its own window's clock (`visible.rs`). Hidden it is by its own show/hide trigger, or when
//! every HoloFrame that is on and has it is hidden, by the user or by that one's trigger.
//!
//! The windows are not eframe's (D47): `own_window.rs` draws them on StarVizion's own event loop
//! and timer. This module decides which windows there are and what each draws: the main window
//! hands each one what to draw through shared state, and the window hands back what the pilot
//! did there.

use std::cell::Cell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::Hash;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Color32, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, ViewportBuilder,
    ViewportCommand, ViewportId, WindowLevel, emath::TSTransform,
};

use crate::own_window::{OwnWindowsLink, Wanted};
use starvizion_model::{
    BlendMode, HoloFrame, HoloFrameId, Library, ShowWhen, SwitchedOn, Transition, TransitionKind,
    Vizlet, VizletId, WindowPosition,
};
use starvizion_render::{Cut, Face, Layer, Part, TextFont};

use crate::follow::StaysOpen;
use crate::fonts::{self, SystemFonts};
use crate::gpu_effects::{self, Mark};
use crate::plugins::Plugins;
use crate::runtime::Runtime;
use crate::settled::Settled;
use crate::visible::Visible;
use crate::vizlet_picture::{Picture, SoftEffects};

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

/// What a HoloFrame is. Hidden, it is on: its Vizlets keep their windows, and those that no other HoloFrame shows are
/// completely transparent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoloFrameState {
    Off,
    Shown,
    /// The user hides it, whatever its trigger says.
    Hidden,
    /// Only its trigger hides it.
    HiddenByTrigger,
}

impl HoloFrameState {
    pub fn is_hidden(self) -> bool {
        matches!(
            self,
            HoloFrameState::Hidden | HoloFrameState::HiddenByTrigger
        )
    }
}

pub struct VizletWindows {
    /// The Vizlets and HoloFrames switched on.
    on: SwitchedOn,
    /// `on` changed since it was last handed over to be saved.
    on_changed: bool,
    /// The HoloFrames the user hides, all of them on. Not saved: one is shown when it is turned on.
    hiding: HashSet<HoloFrameId>,
    /// What the show/hide trigger says of each HoloFrame that is on, and of each Vizlet that is on and loaded.
    holoframe_triggers: HashMap<HoloFrameId, Settled>,
    vizlet_triggers: HashMap<VizletId, Settled>,
    /// The Vizlets that are on and hidden, as of the last update.
    hidden: HashSet<VizletId>,
    /// Those that Try hides if they are shown, and shows if they are hidden, and until when.
    trying: HashMap<VizletId, Instant>,
    /// How visible each Vizlet that is on and loaded is.
    visible: HashMap<VizletId, Visible>,
    open: HashMap<VizletId, OpenWindow>,
    /// The windows that cannot be closed by themselves, and why.
    stays_open: StaysOpen,
    /// The windows `own_window.rs` should have open, and what each draws.
    own: OwnWindowsLink,
    /// The installed fonts the windows' Texts are drawn in.
    fonts: Arc<SystemFonts>,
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

/// How long Try leaves a Vizlet hidden, once it is, before it shows it again.
const TRY_STAYS: Duration = Duration::from_millis(700);

/// What a window draws, how visible, and whether it may be dragged.
#[derive(Debug, Clone, PartialEq)]
struct Frame {
    picture: Picture,
    /// A line around the window's edge, over the picture (D90).
    outline: bool,
    locked: bool,
    visible: Visible,
    transition: TransitionKind,
    /// Why the window cannot be closed: the HoloFrames the Vizlet follows do that (D125).
    stays_open: Option<Arc<str>>,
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
    /// The last frame drawn has a line of text too long for its room, which goes by.
    lines_go_by: AtomicBool,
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
        self.wake_main();
    }

    /// The window drew a frame with, or without, a line that goes by.
    fn report_lines(&self, go_by: bool) {
        if self.lines_go_by.swap(go_by, Ordering::AcqRel) != go_by {
            self.wake_main();
        }
    }

    fn wake_main(&self) {
        if let Some(main) = self.main.get() {
            main.request_repaint_of(ViewportId::ROOT);
        }
    }
}

impl VizletWindows {
    /// With no Vizlet switched on.
    pub fn new(own: OwnWindowsLink, fonts: Arc<SystemFonts>) -> VizletWindows {
        VizletWindows {
            on: SwitchedOn::default(),
            on_changed: false,
            hiding: HashSet::new(),
            holoframe_triggers: HashMap::new(),
            vizlet_triggers: HashMap::new(),
            hidden: HashSet::new(),
            trying: HashMap::new(),
            visible: HashMap::new(),
            open: HashMap::new(),
            stays_open: StaysOpen::default(),
            own,
            fonts,
        }
    }

    /// Switches on what is on at start.
    pub fn start_with(&mut self, on: SwitchedOn) {
        self.on = on;
    }

    pub fn is_on(&self, id: VizletId) -> bool {
        self.on.vizlets().contains(&id)
    }

    /// The Vizlets switched on.
    pub fn switched_on(&self) -> &[VizletId] {
        self.on.vizlets()
    }

    /// The Vizlets and HoloFrames switched on.
    pub fn on(&self) -> &SwitchedOn {
        &self.on
    }

    /// The Vizlets and HoloFrames switched on, if that changed since the last call: to be saved.
    pub fn take_on_changed(&mut self) -> Option<SwitchedOn> {
        std::mem::take(&mut self.on_changed).then(|| self.on.clone())
    }

    /// Switches a Vizlet's window on or off.
    pub fn switch(&mut self, id: VizletId, on: bool) {
        self.change_on(|now_on| {
            if on {
                now_on.turn_on(id);
            } else {
                now_on.turn_off(id);
            }
        });
    }

    /// What Alt+F4 in the window of a Vizlet that is on does.
    #[cfg(test)]
    pub fn press_alt_f4(&self, id: VizletId) {
        self.open[&id].shared.close_requested();
    }

    /// Changes what is switched on.
    pub fn change_on(&mut self, change: impl FnOnce(&mut SwitchedOn)) {
        let before = self.on.clone();
        change(&mut self.on);
        self.on_changed |= self.on != before;
        self.hiding.retain(|&id| self.on.has_holoframe(id));
    }

    /// Hides or shows a HoloFrame that is on.
    pub fn hide_holoframe(&mut self, id: HoloFrameId, hide: bool) {
        if hide && self.on.has_holoframe(id) {
            self.hiding.insert(id);
        } else {
            self.hiding.remove(&id);
        }
    }

    pub fn holoframe(&self, id: HoloFrameId) -> HoloFrameState {
        if !self.on.has_holoframe(id) {
            HoloFrameState::Off
        } else if self.hiding.contains(&id) {
            HoloFrameState::Hidden
        } else if says_hide(&self.holoframe_triggers, id) {
            HoloFrameState::HiddenByTrigger
        } else {
            HoloFrameState::Shown
        }
    }

    /// Whether a Vizlet is on and hidden. Trying its transition does not count.
    pub fn is_hidden(&self, id: VizletId) -> bool {
        self.hidden.contains(&id)
    }

    /// What hides a Vizlet, if it is hidden: its own trigger, its HoloFrames, or both.
    pub fn why_hidden(&self, id: VizletId, library: &Library) -> Option<String> {
        if !self.is_hidden(id) {
            return None;
        }
        let with_it = self.on.holoframes().filter_map(|id| library.holoframe(id));
        let with_it = with_it.filter(|it| it.followers().any(|other| other == id));
        let hide = |holoframe: &&HoloFrame| self.holoframe(holoframe.id()).is_hidden();
        let (hiding, showing): (Vec<_>, Vec<_>) = with_it.partition(hide);
        let mut by: Vec<&str> = Vec::new();
        if says_hide(&self.vizlet_triggers, id) {
            by.push("its own trigger");
        }
        // WHY: while one of them shows it, the others do not hide it.
        if showing.is_empty() {
            by.extend(hiding.iter().map(|holoframe| holoframe.name.as_str()));
        }
        Some(format!("Hidden by {}.", by.join(", ")))
    }

    /// Hides a Vizlet that is shown and shows it again, or the other way round, for the user to see how it goes.
    pub fn try_transition(&mut self, vizlet: &Vizlet, now: Instant) {
        let until = now + time_of(&vizlet.window.transition) + TRY_STAYS;
        self.trying.insert(vizlet.id(), until);
    }

    /// How visible each Vizlet that is on and loaded is, as of the last update.
    pub fn visible(&self) -> &HashMap<VizletId, Visible> {
        &self.visible
    }

    /// Hears what every trigger says now.
    fn hear_triggers(&mut self, library: &Library, plugins: Plugins<'_>, now: Instant) {
        let says = |when: &ShowWhen| when.says_show(|state| plugins.is_on(state));
        let holoframes = self.on.holoframes();
        let holoframes =
            holoframes.filter_map(|id| Some((id, says(&library.holoframe(id)?.show_when))));
        hear(&mut self.holoframe_triggers, holoframes.collect(), now);
        let vizlets = self.on.vizlets().iter();
        let vizlets = vizlets.filter_map(|&id| Some((id, says(&library.vizlet(id)?.show_when))));
        hear(&mut self.vizlet_triggers, vizlets.collect(), now);
    }

    /// Works out which Vizlets are hidden, and has those that no longer are, or now are, go there.
    fn show_and_hide(&mut self, context: &egui::Context, library: &Library, now: Instant) {
        let hiding = self.on.holoframes();
        let hiding = hiding.filter(|&id| self.holoframe(id).is_hidden());
        self.hidden = self.on.hidden(library, &hiding.collect());
        let on = self.on.vizlets();
        let by_their_own = on
            .iter()
            .filter(|id| says_hide(&self.vizlet_triggers, **id));
        self.hidden.extend(by_their_own);
        self.trying
            .retain(|id, until| *until > now && on.contains(id));
        let holoframes = self.holoframe_triggers.values();
        let triggers = holoframes.chain(self.vizlet_triggers.values());
        let due = triggers.filter_map(Settled::due);
        if let Some(next) = due.chain(self.trying.values().copied()).min() {
            context.request_repaint_after(next.saturating_duration_since(now));
        }
        (self.visible).retain(|id, _| on.contains(id) && library.vizlet(*id).is_some());
        for &id in on {
            let Some(vizlet) = library.vizlet(id) else {
                continue;
            };
            let is_shown = self.hidden.contains(&id) == self.trying.contains_key(&id);
            // WHY: a window that opens is there, or is hidden, from the start.
            let visible = (self.visible.entry(id)).or_insert(Visible::at_once(is_shown, now));
            visible.turn(is_shown, time_of(&vizlet.window.transition), now);
        }
    }

    /// Hands each window what it should draw now, and asks it to redraw only if that
    /// changed. Windows of Vizlets switched off or gone are forgotten. Returns how many windows
    /// were asked to redraw. `plugins` say which Vizlets and HoloFrames their triggers show.
    pub fn update(
        &mut self,
        context: &egui::Context,
        library: &Library,
        runtime: &Runtime,
        plugins: Plugins<'_>,
    ) -> u32 {
        let now = Instant::now();
        self.hear_triggers(library, plugins, now);
        self.show_and_hide(context, library, now);
        self.stays_open.update(library);
        let mut redrawn = 0;
        self.open.retain(|id, _| self.visible.contains_key(id));
        let mut own = HashMap::new();
        for (&id, &visible) in &self.visible {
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
                    builder: builder(vizlet, window.placed_at, visible),
                    shared: Arc::clone(&window.shared),
                    capture: vizlet.window.capture_window,
                },
            );
            let stays_open = self.stays_open.why(id);
            redrawn += u32::from(window.publish(vizlet, picture, visible, stays_open, now));
        }
        *lock(&self.own) = own;
        redrawn
    }

    /// Whether the Vizlet's window drew a line of text too long for its room, so it goes by.
    pub fn lines_go_by(&self, id: VizletId) -> bool {
        let window = self.open.get(&id);
        window.is_some_and(|window| window.shared.lines_go_by.load(Ordering::Acquire))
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

/// Takes what each trigger that there is now `says`, and forgets the others.
fn hear<Id: Copy + Eq + Hash>(
    triggers: &mut HashMap<Id, Settled>,
    says: HashMap<Id, bool>,
    now: Instant,
) {
    triggers.retain(|id, _| says.contains_key(id));
    for (id, says_show) in says {
        let trigger = triggers.entry(id);
        let trigger = trigger.or_insert_with(|| Settled::at_once(says_show));
        trigger.hear(says_show, now);
    }
}

fn says_hide<Id: Eq + Hash>(triggers: &HashMap<Id, Settled>, id: Id) -> bool {
    triggers
        .get(&id)
        .is_some_and(|trigger| !trigger.says_show())
}

impl OpenWindow {
    /// Hands the window what it should draw now, if that is something new. Returns whether it is.
    fn publish(
        &mut self,
        vizlet: &Vizlet,
        picture: &Picture,
        visible: Visible,
        stays_open: Option<&Arc<str>>,
        now: Instant,
    ) -> bool {
        let (outline, locked) = (vizlet.window.outline, vizlet.window.locked);
        let transition = vizlet.window.transition.kind;
        let same = |frame: &Frame| {
            // WHY: a hidden window shows nothing, so nothing is new to it until it is shown.
            frame.visible == visible
                && (visible.is_gone(now)
                    || (frame.picture == *picture
                        && frame.outline == outline
                        && frame.locked == locked
                        && frame.transition == transition
                        && frame.stays_open.as_ref() == stays_open))
        };
        if self.published.as_ref().is_some_and(same) {
            return false;
        }
        let frame = Frame {
            picture: picture.clone(),
            outline,
            locked,
            visible,
            transition,
            stays_open: stays_open.cloned(),
        };
        *lock(&self.shared.frame) = Some(frame.clone());
        self.published = Some(frame);
        self.shared.changed.store(true, Ordering::Release);
        true
    }

    /// The Vizlet's saved position is `saved`: if the window did not move there itself, it was
    /// typed in, and the window is moved there.
    fn follow(&mut self, saved: Pos2) {
        if saved != self.known_at {
            self.placed_at = saved;
            self.known_at = saved;
        }
    }
}

fn position(vizlet: &Vizlet) -> Pos2 {
    let position = vizlet.window.position;
    Pos2::new(position.x, position.y)
}

/// How long the whole way from shown to hidden takes, and back.
fn time_of(transition: &Transition) -> Duration {
    match transition.kind {
        TransitionKind::None => Duration::ZERO,
        _ => Duration::from_secs_f64(transition.seconds),
    }
}

/// The window as the pilot set it up, which `own_window.rs` opens and keeps it as. Hidden, it lets the mouse
/// through, whatever its own setting.
fn builder(vizlet: &Vizlet, opened_at: Pos2, visible: Visible) -> ViewportBuilder {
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
        .with_mouse_passthrough(window.click_through || !visible.is_shown())
        .with_position(opened_at)
        .with_inner_size(Vec2::new(window.size.width(), window.size.height()))
}

/// The window's own pass: report what the pilot did, then draw. Returns how much of what it draws is to be left, 0
/// to 1: less than all while the Vizlet fades.
pub(crate) fn draw(ui: &mut Ui, shared: &Shared) -> f32 {
    report_position(ui, shared);
    let Some(frame) = lock(&shared.frame).clone() else {
        return 1.0;
    };
    let now = Instant::now();
    let level = frame.visible.level(now);
    if frame.visible.is_on_the_way(now) {
        ui.ctx().request_repaint();
    }
    if level <= 0.0 {
        shared.report_lines(false);
        return 1.0;
    }
    let whole_window = ui.max_rect();
    let offset = slid(frame.transition, level, whole_window.size()) * ui.pixels_per_point();
    // WHY: whole pixels, so letters and thin lines stay as sharp as they are at rest.
    let offset = offset.round() / ui.pixels_per_point();
    let lines_go_by = if offset == Vec2::ZERO {
        paint_frame(ui, shared, whole_window, &frame)
    } else {
        let slide = TSTransform::from_translation(offset);
        let slid = |ui: &mut Ui| paint_frame(ui, shared, whole_window, &frame);
        ui.with_visual_transform(slide, slid).inner
    };
    shared.report_lines(lines_go_by);
    if frame.visible.is_shown() {
        interact(ui, shared, whole_window, &frame);
    }
    match frame.transition {
        TransitionKind::Fade => level,
        _ => 1.0,
    }
}

/// How far everything in a window of `size` is from its place while it is `level` visible: at 0 just outside of the
/// side it slides to.
fn slid(transition: TransitionKind, level: f32, size: Vec2) -> Vec2 {
    let side = match transition {
        TransitionKind::None | TransitionKind::Fade => return Vec2::ZERO,
        TransitionKind::Left => Vec2::LEFT,
        TransitionKind::Right => Vec2::RIGHT,
        TransitionKind::Top => Vec2::UP,
        TransitionKind::Bottom => Vec2::DOWN,
    };
    // WHY: it starts and stops gently.
    let there = level * level * (3.0 - 2.0 * level);
    side * size * (1.0 - there)
}

/// Paints all of a window: the background, the picture and the outline. Returns whether a line of text goes by.
fn paint_frame(ui: &Ui, shared: &Shared, whole_window: Rect, frame: &Frame) -> bool {
    let painter = ui.painter();
    painter.rect_filled(whole_window, 0.0, frame.picture.background);
    let context = ui.ctx();
    let face_of = |font: &TextFont| match shared.fonts.get() {
        Some(installed) => fonts::face(context, installed, font),
        None => Face::bundled(font),
    };
    let lines_go_by = paint_picture(painter, whole_window, &frame.picture, &face_of);
    if frame.outline {
        paint_outline(painter, whole_window);
    }
    lines_go_by
}

/// Lets the pilot drag the window, and gives it its menu.
fn interact(ui: &Ui, shared: &Shared, whole_window: Rect, frame: &Frame) {
    let response = ui.interact(
        whole_window,
        ui.scope_id().with("window"),
        Sense::click_and_drag(),
    );
    if !frame.locked && response.drag_started_by(PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    response.context_menu(|ui| menu(ui, shared, frame));
}

/// Paints the line around the window's edge, wholly inside it: a dark one and a light one inside
/// that, a screen pixel each.
///
/// WHY: two, so that one of them shows over whatever the game or the drawing has there (D90).
fn paint_outline(painter: &egui::Painter, whole_window: Rect) {
    let pixel = 1.0 / painter.ctx().pixels_per_point();
    let line = |rect, colour| {
        painter.rect_stroke(rect, 0.0, Stroke::new(pixel, colour), StrokeKind::Inside);
    };
    line(whole_window, Color32::BLACK);
    line(whole_window.shrink(pixel), Color32::WHITE);
}

/// Paints the layers of `picture`, with a mark at each place `gpu_effects.rs` needs one. Returns whether a line of
/// text goes by.
pub(crate) fn paint_picture(
    painter: &egui::Painter,
    whole_window: Rect,
    picture: &Picture,
    face_of: &dyn Fn(&TextFont) -> Face,
) -> bool {
    let lines_go_by = Cell::new(false);
    let paint = |layer: &Layer, part| {
        if starvizion_render::paint_part(painter, layer, part, face_of) {
            lines_go_by.set(true);
        }
    };
    for (soft, layers) in picture.runs() {
        let draw = |part| layers.iter().for_each(|layer| paint(layer, part));
        let Some(soft) = soft else {
            draw(Part::Whole);
            continue;
        };
        let mark = |mark| {
            painter.add(gpu_effects::mark(whole_window, mark));
        };
        let cut = layers.first().and_then(|layer| layer.cut.as_ref());
        if cut.is_some_and(Cut::is_empty) {
            continue;
        }
        let apart = |layers| {
            mark(Mark::Apart {
                mode: soft.blend,
                cut: cut.map(|cut| cut.moved(|corner| within(whole_window, corner))),
            });
            paint_soft((soft, layers), &mark, &paint);
            mark(Mark::Together);
        };
        match (soft.blend, cut) {
            (BlendMode::Normal, None) => paint_soft((soft, layers), &mark, &paint),
            // WHY: cut only once their light is there, or it would shine along the cut.
            (BlendMode::Normal, Some(_)) => apart(layers),
            // WHY: each by itself, so those on each other are mixed too (Refactor 19, D70).
            _ => layers.iter().map(std::slice::from_ref).for_each(apart),
        }
    }
    lines_go_by.get()
}

/// Where `point` is in `window`, 0 to 1 from its top left corner, as [`Mark::Apart`] has it.
fn within(window: Rect, point: Pos2) -> Pos2 {
    ((point - window.min) / window.size()).to_pos2()
}

/// Draws `layers`, which share the effects `soft`, with `paint`, and a `mark` before each part that has any.
fn paint_soft(
    (soft, layers): (SoftEffects, &[Layer]),
    mark: &dyn Fn(Mark),
    paint: &dyn Fn(&Layer, Part),
) {
    // WHY: every shadow is under every glow and every drawing (D70).
    for (part, soft) in [
        (Part::Shadow, soft.of_shadows()),
        (Part::Drawing, soft.of_drawings()),
    ] {
        let draw = || layers.iter().for_each(|layer| paint(layer, part));
        let Some(soft) = soft else {
            draw();
            continue;
        };
        mark(Mark::Begin(soft));
        if soft.has_glows() {
            for layer in layers {
                let opacity = layer.shown_opacity().clamp(0.0, 1.0);
                mark(Mark::Silhouette { opacity });
                if soft.glow.is_some() {
                    paint(layer, Part::Silhouette);
                }
                if soft.inner_glow.is_some() {
                    mark(Mark::Inside);
                    paint(layer, Part::Inside);
                }
                mark(Mark::Drawing);
                paint(layer, part);
            }
        } else {
            draw();
        }
        mark(Mark::End);
    }
}

fn menu(ui: &mut Ui, shared: &Shared, frame: &Frame) {
    let lock_label = if frame.locked { "Unlock" } else { "Lock" };
    for (label, action) in [
        ("Edit", WindowAction::Edit),
        (lock_label, WindowAction::ToggleLock),
        ("Close", WindowAction::Close),
    ] {
        let why_not = frame.stays_open.as_deref();
        let why_not = why_not.filter(|_| action == WindowAction::Close);
        let mut button = ui.add_enabled(why_not.is_none(), egui::Button::new(label));
        if let Some(why_not) = why_not {
            button = button.on_disabled_hover_text(why_not);
        }
        if button.clicked() {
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
    use starvizion_model::{PluginNode, PluginState, ShowKind};
    use starvizion_provider_api::{self as api, Description};
    use starvizion_starcalc::Value;

    use super::*;
    use crate::plugins::Plugin;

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

    #[test]
    fn a_blurred_shadow_is_drawn_apart_from_its_drawing_and_before_it() {
        use crate::vizlet_picture::{Soft, of_engram, shadow};
        use starvizion_model::{Engram, Look, Preset, Rgba, SynapseId};

        let look = Look::solid(Rgba::WHITE);
        let engram = Engram::new("Dot", Preset::named("Circle").unwrap(), look);
        let (mut picture, _) = of_engram(&engram);
        picture.layers[0].shadow = Some(shadow(2.0, 2.0, Rgba::BLACK, 1.0));
        let from = SynapseId::generate();
        let [shadow_blur, blur] = [6.0, 3.0].map(|size| Some(Soft { from, size }));
        let soft_of_window = |picture: Picture| {
            let shared = Shared::default();
            *lock(&shared.frame) = Some(Frame {
                picture,
                outline: false,
                locked: false,
                visible: Visible::at_once(true, Instant::now()),
                transition: TransitionKind::Fade,
                stays_open: None,
            });
            let context = egui::Context::default();
            let mut output = context.run_ui(egui::RawInput::default(), |ui| {
                draw(ui, &shared);
            });
            output.textures_delta.clear();
            let primitives = context.tessellate(output.shapes, 1.0);
            gpu_effects::split(&primitives).map(|runs| {
                let marked = runs.iter().filter_map(|run| run.soft);
                marked.map(|soft| soft.blur).collect::<Vec<_>>()
            })
        };
        assert_eq!(soft_of_window(picture.clone()), None, "nothing soft");

        let sharp = SoftEffects {
            blur,
            ..SoftEffects::NONE
        };
        picture.soft = vec![(0..1, sharp)];
        assert_eq!(soft_of_window(picture.clone()), Some(vec![blur]));

        let both = SoftEffects {
            shadow_blur,
            ..sharp
        };
        picture.soft = vec![(0..1, both)];
        assert_eq!(soft_of_window(picture), Some(vec![shadow_blur, blur]));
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
            outline: false,
            transition: starvizion_model::Transition::default(),
        }
    }

    /// The lines a window of 300 × 100 draws around its edge with `outline` on or off, at `scale`.
    fn lines_at_the_edge(outline: bool, scale: f32) -> Vec<egui::epaint::RectShape> {
        let shared = Shared::default();
        *lock(&shared.frame) = Some(Frame {
            picture: Picture {
                layers: Vec::new(),
                background: Color32::TRANSPARENT,
                effects: Vec::new(),
                soft: Vec::new(),
            },
            outline,
            locked: false,
            visible: Visible::at_once(true, Instant::now()),
            transition: TransitionKind::Fade,
            stays_open: None,
        });
        let context = egui::Context::default();
        context.set_pixels_per_point(scale);
        let size = Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 100.0));
        let input = || egui::RawInput {
            screen_rect: Some(size),
            ..Default::default()
        };
        // WHY: a new scale counts from the next frame on.
        context.run_ui(input(), |_| {}).textures_delta.clear();
        let mut output = context.run_ui(input(), |ui| {
            draw(ui, &shared);
        });
        output.textures_delta.clear();
        let shapes = output.shapes.into_iter().map(|clipped| clipped.shape);
        shapes
            .filter_map(|shape| match shape {
                egui::Shape::Rect(rect) if !rect.stroke.is_empty() => Some(rect),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_outline_is_a_dark_and_a_light_pixel_inside_the_edge() {
        assert!(lines_at_the_edge(false, 1.0).is_empty());

        for scale in [1.0, 1.5, 2.0] {
            let lines = lines_at_the_edge(true, scale);

            let [dark, light] = lines.as_slice() else {
                panic!("two lines, not {lines:?}");
            };
            let pixel = 1.0 / scale;
            assert_eq!(dark.stroke, Stroke::new(pixel, Color32::BLACK));
            assert_eq!(light.stroke, Stroke::new(pixel, Color32::WHITE));
            assert_eq!(light.rect, dark.rect.shrink(pixel), "beside each other");
            assert!(
                lines
                    .iter()
                    .all(|line| line.stroke_kind == StrokeKind::Inside)
            );
        }
    }

    #[test]
    fn only_a_change_of_the_outline_redraws_an_idle_window() {
        let mut library = Library::default();
        let mut vizlet = Vizlet::new("Idle", "", window());
        let id = vizlet.id();
        library.insert_vizlet(vizlet.clone());
        let mut windows = VizletWindows::new(OwnWindowsLink::default(), SystemFonts::none());
        windows.switch(id, true);
        let mut runtime = Runtime::default();
        let signals = crate::signal_table::SignalTable::default();
        let context = egui::Context::default();
        let mut redrawn = |library: &Library| {
            let readings = crate::synapse_step::Readings {
                signals: &signals,
                plugins: crate::plugins::Plugins::new(&[]),
                tried: None,
            };
            runtime.library_changed();
            runtime.update(&[id], library, readings, 0.0, true);
            windows.update(&context, library, &runtime, readings.plugins)
        };
        assert_eq!((redrawn(&library), redrawn(&library)), (1, 0));

        vizlet.window.outline = true;
        library.insert_vizlet(vizlet);

        assert_eq!((redrawn(&library), redrawn(&library)), (1, 0));
    }

    /// "Racing", which is on, with one Vizlet that is loaded and has run.
    struct Racing {
        library: Library,
        runtime: Runtime,
        windows: VizletWindows,
        holoframe: HoloFrameId,
        vizlet: Vizlet,
        game: Game,
        context: egui::Context,
    }

    /// A made-up plugin with two lasting states, and whether each is on.
    struct Game {
        description: Description,
        map: Option<bool>,
        docked: Option<bool>,
    }

    impl Game {
        fn new() -> Game {
            let state = |id, label| {
                let (on_off, lasting) = (api::ValueType::OnOff, api::Behaviour::Value);
                api::Item::new(id, label, on_off, lasting, "")
            };
            let modes = api::Group::new("modes", "MODES", true)
                .item(state("map", "On the map"))
                .item(state("docked", "Docked"));
            let icon = api::Icon::letters("G", [0, 0, 0]);
            Game {
                description: Description::new("game", "Game", "1.0.0", icon).group(modes),
                map: None,
                docked: None,
            }
        }
    }

    impl Plugin for Game {
        fn description(&self) -> &Description {
            &self.description
        }

        fn value(&self, item: &api::Item, _node: &PluginNode) -> Option<Value<'_>> {
            let is_on = if item.id == "map" {
                self.map
            } else {
                self.docked
            };
            is_on.map(Value::Boolean)
        }

        fn is_changing(&self, _item: &api::Item, _node: &PluginNode) -> bool {
            false
        }
    }

    fn while_on(kind: ShowKind, state: &str) -> ShowWhen {
        let mut when = ShowWhen::new(kind);
        let state = PluginState {
            plugin: "game".to_owned(),
            state: state.to_owned(),
        };
        when.set(&state, true);
        when
    }

    impl Racing {
        fn new(transition: Transition) -> Racing {
            let mut vizlet = Vizlet::new("Throttle", "", window());
            vizlet.window.transition = transition;
            let mut racing = starvizion_model::HoloFrame::new("Racing");
            racing.put_in(vizlet.id());
            let mut library = Library::default();
            library.insert_vizlet(vizlet.clone());
            library.insert_holoframe(racing.clone());
            let mut windows = VizletWindows::new(OwnWindowsLink::default(), SystemFonts::none());
            windows.change_on(|on| on.turn_holoframe_on(&racing));
            let mut bench = Racing {
                library,
                runtime: Runtime::default(),
                windows,
                holoframe: racing.id(),
                vizlet,
                game: Game::new(),
                context: egui::Context::default(),
            };
            bench.run();
            bench
        }

        /// Changes the Vizlet.
        fn change(&mut self, change: impl FnOnce(&mut Vizlet)) {
            change(&mut self.vizlet);
            self.library.insert_vizlet(self.vizlet.clone());
            self.runtime.library_changed();
        }

        /// Changes the trigger of the HoloFrame `id`.
        fn trigger(&mut self, id: HoloFrameId, when: ShowWhen) {
            let mut holoframe = self.library.holoframe(id).unwrap().clone();
            holoframe.show_when = when;
            self.library.insert_holoframe(holoframe);
        }

        /// Runs it until what the triggers say now counts.
        fn run_on(&mut self) {
            self.run();
            std::thread::sleep(Duration::from_millis(260));
            self.run();
        }

        fn is_hidden(&self) -> bool {
            self.windows.is_hidden(self.vizlet.id())
        }

        fn why(&self) -> Option<String> {
            (self.windows).why_hidden(self.vizlet.id(), &self.library)
        }

        /// Returns how many windows were asked to redraw.
        fn run(&mut self) -> u32 {
            let list: [&dyn Plugin; 1] = [&self.game];
            let signals = crate::signal_table::SignalTable::default();
            let readings = crate::synapse_step::Readings {
                signals: &signals,
                plugins: Plugins::new(&list),
                tried: None,
            };
            let on = [self.vizlet.id()];
            (self.runtime).update(&on, &self.library, readings, 0.0, true);
            (self.windows).update(
                &self.context,
                &self.library,
                &self.runtime,
                readings.plugins,
            )
        }

        fn hide(&mut self, hide: bool) -> u32 {
            self.windows.hide_holoframe(self.holoframe, hide);
            self.run()
        }

        fn visible(&self) -> Visible {
            self.windows.visible()[&self.vizlet.id()]
        }

        fn lets_the_mouse_through(&self) -> bool {
            let own = lock(&self.windows.own);
            own[&self.vizlet.id()].builder.mouse_passthrough == Some(true)
        }
    }

    const AT_ONCE: Transition = Transition {
        kind: TransitionKind::None,
        seconds: 5.0,
    };

    #[test]
    fn a_hidden_vizlet_keeps_its_window_which_lets_the_mouse_through_and_draws_no_more() {
        let mut bench = Racing::new(AT_ONCE);
        assert!(!bench.lets_the_mouse_through());
        let size = |bench: &Racing| {
            let own = lock(&bench.windows.own);
            let builder = &own[&bench.vizlet.id()].builder;
            (builder.position, builder.inner_size, builder.title.clone())
        };
        let before = size(&bench);

        assert_eq!(bench.hide(true), 1, "to be emptied");
        assert!(bench.visible().is_gone(Instant::now()) && bench.lets_the_mouse_through());
        assert!(bench.windows.is_on(bench.vizlet.id()));
        assert!(bench.windows.is_hidden(bench.vizlet.id()));
        assert_eq!(size(&bench), before);
        bench.change(|vizlet| vizlet.window.outline = true);
        assert_eq!(bench.run(), 0);

        assert_eq!(bench.hide(false), 1);
        assert!(!bench.lets_the_mouse_through());
        let shared = &bench.windows.open[&bench.vizlet.id()].shared;
        let frame = lock(&shared.frame).clone().unwrap();
        assert!(frame.outline, "it shows what changed meanwhile");
        assert_eq!(bench.run(), 0);
    }

    #[test]
    fn hiding_a_holoframe_is_not_saved_and_ends_when_it_is_turned_off() {
        let mut bench = Racing::new(AT_ONCE);
        bench.windows.take_on_changed();
        bench.hide(true);
        let state = |bench: &Racing| bench.windows.holoframe(bench.holoframe);
        assert_eq!(state(&bench), HoloFrameState::Hidden);
        assert_eq!(bench.windows.take_on_changed(), None);

        let racing = bench.library.holoframe(bench.holoframe).unwrap().clone();
        let library = &bench.library;
        (bench.windows).change_on(|on| on.turn_holoframe_off(racing.id(), library));
        assert_eq!(state(&bench), HoloFrameState::Off);
        bench.hide(true);
        assert_eq!(
            state(&bench),
            HoloFrameState::Off,
            "there is nothing to hide"
        );
        bench.windows.change_on(|on| on.turn_holoframe_on(&racing));
        bench.run();
        assert_eq!(state(&bench), HoloFrameState::Shown);
        assert!(!bench.windows.is_hidden(bench.vizlet.id()));
    }

    #[test]
    fn a_state_that_lasts_hides_a_holoframe_and_the_users_hide_wins() {
        let mut bench = Racing::new(AT_ONCE);
        let racing = bench.holoframe;
        bench.trigger(racing, while_on(ShowKind::HideWhile, "map"));
        let state = |bench: &Racing| bench.windows.holoframe(racing);
        bench.run_on();
        assert_eq!(state(&bench), HoloFrameState::Shown, "without a signal");

        bench.game.map = Some(true);
        bench.run();
        assert!(!bench.is_hidden(), "it has to last");
        bench.game.map = Some(false);
        bench.run();
        bench.game.map = Some(true);
        bench.run_on();
        assert_eq!(state(&bench), HoloFrameState::HiddenByTrigger);
        assert!(bench.is_hidden() && bench.lets_the_mouse_through());
        assert!(bench.windows.is_on(bench.vizlet.id()), "never turned off");
        assert_eq!(bench.why().unwrap(), "Hidden by Racing.");

        bench.hide(true);
        bench.game.map = Some(false);
        bench.run_on();
        assert_eq!(state(&bench), HoloFrameState::Hidden, "the user's stays");
        assert!(bench.is_hidden());
        bench.hide(false);
        assert_eq!(state(&bench), HoloFrameState::Shown);
        assert_eq!((bench.is_hidden(), bench.why()), (false, None));

        bench.game.map = Some(true);
        bench.run_on();
        bench.game.map = None;
        bench.run_on();
        assert!(!bench.is_hidden(), "the plugin says nothing any more");
    }

    #[test]
    fn a_vizlet_is_shown_when_its_own_trigger_and_one_of_its_holoframes_say_so() {
        let mut bench = Racing::new(AT_ONCE);
        bench.trigger(bench.holoframe, while_on(ShowKind::ShowWhile, "docked"));
        let mut flight = HoloFrame::new("Flight");
        flight.put_in(bench.vizlet.id());
        flight.show_when = while_on(ShowKind::HideWhile, "docked");
        bench.library.insert_holoframe(flight.clone());
        bench.game.docked = Some(false);
        bench.run_on();
        assert_eq!(bench.why().unwrap(), "Hidden by Racing.", "Flight is off");

        bench.windows.change_on(|on| on.turn_holoframe_on(&flight));
        bench.run();
        assert!(!bench.is_hidden(), "one that shows it is enough");

        bench.change(|vizlet| vizlet.show_when = while_on(ShowKind::HideWhile, "map"));
        bench.game.map = Some(true);
        bench.run_on();
        assert_eq!(bench.why().unwrap(), "Hidden by its own trigger.");
        bench.windows.hide_holoframe(flight.id(), true);
        bench.run();
        let why = bench.why().unwrap();
        assert!(why.starts_with("Hidden by its own trigger, "), "{why}");
        assert!(why.contains("Racing") && why.contains("Flight"), "{why}");
        bench.game.map = Some(false);
        bench.run_on();
        assert!(bench.is_hidden(), "no HoloFrame shows it");
    }

    #[test]
    fn what_is_turned_on_while_a_state_hides_it_is_hidden_from_the_start() {
        let mut bench = Racing::new(Transition::default());
        let id = bench.vizlet.id();
        bench.windows.switch(id, false);
        bench.run();
        bench.change(|vizlet| vizlet.show_when = while_on(ShowKind::ShowWhile, "map"));
        bench.game.map = Some(false);
        bench.windows.switch(id, true);
        bench.run();
        assert!(bench.is_hidden() && bench.visible().is_gone(Instant::now()));
        assert!(bench.windows.is_on(id));
    }

    #[test]
    fn a_vizlet_goes_in_its_own_time_and_one_turned_on_while_hidden_is_not_seen_at_all() {
        let long = Transition {
            kind: TransitionKind::Fade,
            seconds: 5.0,
        };
        let mut bench = Racing::new(long);
        assert_eq!(bench.visible().level(Instant::now()), 1.0, "it opens there");
        bench.hide(true);
        let now = Instant::now();
        let halfway = bench.visible().level(now + Duration::from_millis(2500));
        assert!(bench.visible().is_on_the_way(now));
        assert!((halfway - 0.5).abs() < 0.1, "{halfway}");
        assert!(bench.lets_the_mouse_through(), "from the start");

        let id = bench.vizlet.id();
        bench.windows.switch(id, false);
        bench.run();
        assert!(bench.windows.visible().is_empty());
        bench.windows.switch(id, true);
        bench.run();
        assert!(bench.visible().is_gone(Instant::now()));
    }

    #[test]
    fn try_hides_a_shown_vizlet_and_shows_a_hidden_one_and_both_come_back() {
        for hidden in [false, true] {
            let mut bench = Racing::new(AT_ONCE);
            bench.hide(hidden);
            let long_ago = Instant::now().checked_sub(TRY_STAYS).unwrap();
            let vizlet = bench.vizlet.clone();

            bench.windows.try_transition(&vizlet, Instant::now());
            bench.run();
            assert_eq!(bench.visible().is_shown(), hidden);
            assert_eq!(
                bench.windows.is_hidden(vizlet.id()),
                hidden,
                "not its state"
            );

            bench.windows.try_transition(&vizlet, long_ago);
            bench.run();
            assert_eq!(bench.visible().is_shown(), !hidden);
        }
    }

    /// What a window of 300 × 100 with a background and an outline draws when it has been going for `gone` of a
    /// second, and how much of it is left.
    fn drawn_while_going(transition: TransitionKind, gone: f32) -> (Vec<Rect>, f32) {
        let start = Instant::now()
            .checked_sub(Duration::from_secs_f32(gone))
            .unwrap();
        let mut visible = Visible::at_once(true, start);
        visible.turn(false, Duration::from_secs(1), start);
        let shared = Shared::default();
        *lock(&shared.frame) = Some(Frame {
            picture: Picture {
                layers: Vec::new(),
                background: Color32::GREEN,
                effects: Vec::new(),
                soft: Vec::new(),
            },
            outline: true,
            locked: false,
            visible,
            transition,
            stays_open: None,
        });
        let context = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 100.0))),
            ..Default::default()
        };
        let mut left = 0.0;
        let mut output = context.run_ui(input, |ui| left = draw(ui, &shared));
        output.textures_delta.clear();
        let shapes = output.shapes.into_iter().map(|clipped| clipped.shape);
        let rects = shapes.filter_map(|shape| match shape {
            egui::Shape::Rect(rect) => Some(rect.rect),
            _ => None,
        });
        (rects.collect(), left)
    }

    #[test]
    fn a_window_fades_or_slides_out_with_its_background_and_outline_and_is_empty_at_the_end() {
        let (rects, left) = drawn_while_going(TransitionKind::Fade, 0.5);
        assert_eq!(rects.len(), 3, "the background and two lines");
        assert_eq!(rects[0].min, Pos2::ZERO);
        assert!((0.2..=0.5).contains(&left), "{left}");

        for (side, x, y) in [
            (TransitionKind::Left, -1.0, 0.0),
            (TransitionKind::Right, 1.0, 0.0),
            (TransitionKind::Top, 0.0, -1.0),
            (TransitionKind::Bottom, 0.0, 1.0),
        ] {
            let (rects, left) = drawn_while_going(side, 0.5);
            assert_eq!((rects.len(), left), (3, 1.0));
            let at = rects[0].min.to_vec2() / Vec2::new(300.0, 100.0);
            let out = at.dot(Vec2::new(x, y));
            assert!((0.45..0.9).contains(&out), "{side:?}: {at:?}");
            assert_eq!(at, Vec2::new(x, y).abs() * at, "only that way");
        }
        for kind in [
            TransitionKind::None,
            TransitionKind::Fade,
            TransitionKind::Top,
        ] {
            assert_eq!(drawn_while_going(kind, 1.0).0, [], "{kind:?}");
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
    fn a_line_that_starts_or_stops_going_by_wakes_the_main_window_once() {
        let mut windows = VizletWindows::new(OwnWindowsLink::default(), SystemFonts::none());
        let id = VizletId::generate();
        let window = open_window();
        let main = egui::Context::default();
        window.shared.main.set(main.clone()).unwrap();
        let shared = Arc::clone(&window.shared);
        windows.open.insert(id, window);
        // WHY: a new context asks for its first frames itself.
        for _ in 0..3 {
            let mut output = main.run_ui(egui::RawInput::default(), |_| {});
            output.textures_delta.clear();
        }
        let reported = |go_by| {
            shared.report_lines(go_by);
            let woken = main.has_requested_repaint();
            for _ in 0..3 {
                let mut output = main.run_ui(egui::RawInput::default(), |_| {});
                output.textures_delta.clear();
            }
            (windows.lines_go_by(id), woken)
        };
        assert_eq!(reported(false), (false, false));
        assert_eq!(reported(true), (true, true));
        assert_eq!(reported(true), (true, false), "only a change does");
        assert_eq!(reported(false), (false, true));
    }

    #[test]
    fn a_position_typed_in_moves_the_window_there() {
        let mut window = open_window();

        window.follow(Pos2::new(640.0, 80.0));

        assert_eq!(window.placed_at, Pos2::new(640.0, 80.0));
    }

    #[test]
    fn a_position_the_window_reported_itself_does_not_move_it_back() {
        let mut windows = VizletWindows::new(OwnWindowsLink::default(), SystemFonts::none());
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

        let title = builder(&vizlet, Pos2::ZERO, Visible::at_once(true, Instant::now())).title;

        assert_eq!(title.as_deref(), Some("Left Stick"));
    }

    #[test]
    fn the_menu_says_what_controls_the_vizlet_now_and_the_text_is_made_only_after_a_change() {
        let mut bench = Racing::new(Transition::default());
        let id = bench.vizlet.id();
        let said = |bench: &Racing| {
            let frame = lock(&bench.windows.open[&id].shared.frame);
            frame.as_ref().unwrap().stays_open.clone()
        };
        let first = said(&bench).unwrap();
        assert!(first.contains("The HoloFrame \"Racing\""), "{first}");

        bench.change(|vizlet| vizlet.window.locked = true);
        bench.run();
        assert!(Arc::ptr_eq(&first, &said(&bench).unwrap()), "the same text");

        let mut racing = bench.library.holoframe(bench.holoframe).unwrap().clone();
        racing.name = "Flight".to_owned();
        bench.library.insert_holoframe(racing.clone());
        bench.run();
        let renamed = said(&bench).unwrap();
        assert!(renamed.contains("The HoloFrame \"Flight\""), "{renamed}");

        // Another with the same Vizlet, which then goes again.
        let mut other = starvizion_model::HoloFrame::new("Chat");
        other.put_in(id);
        bench.library.insert_holoframe(other.clone());
        bench.run();
        let both = said(&bench).unwrap();
        assert!(both.contains("\"Chat\" and \"Flight\""), "{both}");
        bench.library.remove_holoframe(other.id());
        bench.run();
        assert_eq!(said(&bench).unwrap(), renamed);

        racing.set_follows(id, false);
        bench.library.insert_holoframe(racing);
        bench.run();
        assert_eq!(said(&bench), None, "it can be closed");
    }

    #[test]
    fn the_menu_closes_a_window_unless_the_vizlet_follows_its_holoframes() {
        for follows in [false, true] {
            let shared = Shared::default();
            let frame = Frame {
                picture: Picture {
                    layers: Vec::new(),
                    background: Color32::TRANSPARENT,
                    effects: Vec::new(),
                    soft: Vec::new(),
                },
                outline: false,
                locked: false,
                visible: Visible::at_once(true, Instant::now()),
                transition: TransitionKind::Fade,
                stays_open: follows.then(|| "The HoloFrame controls this".into()),
            };
            let context = egui::Context::default();
            let mut area = Rect::NOTHING;
            let mut run = |events: Vec<egui::Event>| {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(300.0))),
                    events,
                    ..egui::RawInput::default()
                };
                let mut output = context.run_ui(input, |ui| {
                    area = ui.scope(|ui| menu(ui, &shared, &frame)).response.rect;
                });
                output.textures_delta.clear();
                area
            };
            run(Vec::new());
            // Close is the last of the three.
            let close = run(Vec::new()).left_bottom() + Vec2::new(8.0, -8.0);
            let button = |pressed| egui::Event::PointerButton {
                pos: close,
                button: PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            for event in [
                egui::Event::PointerMoved(close),
                button(true),
                button(false),
            ] {
                run(vec![event]);
            }
            let closes = lock(&shared.actions).contains(&WindowAction::Close);
            assert_eq!(closes, !follows);
        }
    }
}
