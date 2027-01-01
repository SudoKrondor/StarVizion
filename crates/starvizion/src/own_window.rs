//! The Vizlet windows (D47). StarVizion owns the one winit event loop and runs eframe inside it
//! ([`Host`]); eframe draws only the main window and gets every event for it. Each Vizlet that is on
//! has a window of its own here ([`OwnWindow`]) with its own OpenGL context and egui context,
//! drawn with egui's glow painter on StarVizion's own timer. It never waits for
//! `RedrawRequested` / `WM_PAINT`: Windows holds that back from a click-through
//! (`WS_EX_TRANSPARENT`) window, and eframe skips painting a window whose redraw does not come
//! (`docs/click-through-problem.md`).
//!
//! What a window draws, and what the pilot does in it, goes through `vizlet_windows`' [`Shared`]
//! and [`vizlet_windows::draw`]; its attributes come from the `ViewportBuilder` made there.
//!
//! On X11 (XWayland included) an always-on-top overlay has no window manager at all, so it stays
//! above everything, a fullscreen game included, and never takes the keyboard; StarVizion drags
//! it itself (D52, [`above_everything`]).
//!
//! While the main window is minimised, eframe updates the app only ten times a second, and the Vizlets with it. So
//! the [`Host`] then sees to those updates itself ([`Host::update_minimized`]).
//!
//! One more window is never shown: the OpenGL of `off_screen.rs` belongs to it.
//!
//! The `unsafe` calls OpenGL needs are all in [`create_gl`].

use std::collections::{HashMap, HashSet};
use std::num::NonZeroU32;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};
use std::time::{Duration, Instant};

use eframe::egui::{self, Rect, ViewportBuilder, ViewportCommand, ViewportId, ViewportInfo};
use eframe::{EframeWinitApplication, UserEvent, egui_glow, glow};
use egui_winit::winit::application::ApplicationHandler;
use egui_winit::winit::dpi::{LogicalPosition, PhysicalPosition, PhysicalSize};
use egui_winit::winit::event::{
    DeviceEvent, DeviceId, ElementState, MouseButton, StartCause, WindowEvent,
};
use egui_winit::winit::event_loop::{ActiveEventLoop, ControlFlow};
use egui_winit::winit::window::{Window, WindowAttributes, WindowId, WindowLevel};
use glutin::config::{Config, ConfigTemplateBuilder, GlConfig as _};
use glutin::context::{
    ContextApi, ContextAttributesBuilder, NotCurrentContext, NotCurrentGlContext as _,
    PossiblyCurrentContext, PossiblyCurrentGlContext as _,
};
use glutin::display::{GetGlDisplay as _, GlDisplay as _};
use glutin::surface::{GlSurface as _, Surface, SwapInterval, WindowSurface};
use glutin_winit::{ApiPreference, DisplayBuilder, GlWindow as _};
use raw_window_handle::HasWindowHandle as _;
use starvizion_model::{VizletId, WindowSettings};

use crate::gpu_effects::{self, Effects, Fading};
use crate::off_screen::OffScreenLink;
use crate::screen_pointer::ScreenPointer;
use crate::vizlet_windows::{self, Shared};

/// The fastest a window drawn here redraws: 120 frames a second. A window with nothing new draws
/// nothing at all.
const MIN_FRAME_TIME: Duration = Duration::from_micros(8_333);

/// What the window of a Vizlet that is on should look like, published by `VizletWindows` on every update
/// and read by the [`Host`] between events.
pub struct Wanted {
    pub builder: ViewportBuilder,
    pub shared: Arc<Shared>,
    /// A capture window, which OBS and Desktop+ must find in their lists of windows.
    pub capture: bool,
}

/// The Vizlet windows the app wants now, by Vizlet.
pub type OwnWindowsLink = Arc<Mutex<HashMap<VizletId, Wanted>>>;

/// The monitors' areas in physical pixels, the primary one first, as winit lists them when
/// StarVizion starts. The app moves its main window onto one of them if it opens off screen.
pub type MonitorsLink = Arc<OnceLock<Vec<Rect>>>;

/// eframe's main window, once it is open.
pub type MainWindowLink = Arc<OnceLock<Weak<Window>>>;

/// The winit application: eframe, and between its events our own windows.
pub struct Host<'app> {
    eframe: EframeWinitApplication<'app>,
    link: OwnWindowsLink,
    monitors: MonitorsLink,
    main: MainWindowLink,
    /// When the app wants its next update, asked for while the main window is minimised.
    update_due: Option<Instant>,
    /// When [`Host::update_minimized`] last updated it.
    last_update: Option<Instant>,
    windows: HashMap<VizletId, OwnWindow>,
    off_screen: OffScreenLink,
    /// The window that OpenGL off screen belongs to, never shown; `None` before the start and if it could not
    /// be made.
    hidden: Option<Window>,
    /// Vizlets whose window could not be opened or lost its OpenGL context. They are not tried
    /// again until the pilot switches the window off, so the failure is logged once, not on
    /// every pass of the event loop.
    failed: HashSet<VizletId>,
}

impl<'app> Host<'app> {
    pub fn new(
        eframe: EframeWinitApplication<'app>,
        link: OwnWindowsLink,
        monitors: MonitorsLink,
        main: MainWindowLink,
        off_screen: OffScreenLink,
    ) -> Host<'app> {
        Host {
            eframe,
            link,
            monitors,
            main,
            update_due: None,
            last_update: None,
            windows: HashMap::new(),
            off_screen,
            hidden: None,
            failed: HashSet::new(),
        }
    }

    fn owner(&self, window: WindowId) -> Option<VizletId> {
        self.windows
            .iter()
            .find(|(_, own)| own.window.id() == window)
            .map(|(id, _)| *id)
    }

    /// Opens the windows newly wanted, closes the ones no longer wanted, and applies changed
    /// settings to the rest.
    fn sync(&mut self, event_loop: &ActiveEventLoop) {
        let link = self.link.lock().unwrap_or_else(PoisonError::into_inner);
        self.windows.retain(|id, _| link.contains_key(id));
        self.failed.retain(|id| link.contains_key(id));
        let x11 = is_x11(event_loop);
        for (&id, wanted) in link.iter() {
            if self.failed.contains(&id) {
                continue;
            }
            let above = above_everything(x11, wanted);
            // WHY: X11 takes a window out of the window manager's hands only when it is made, so
            // a window switched into or out of that is made again, where it is now.
            let mut reopen_at = None;
            if let Some(own) = self.windows.get(&id)
                && own.above_everything != above
            {
                reopen_at = own.position();
                self.windows.remove(&id);
            }
            match self.windows.get_mut(&id) {
                Some(own) => own.apply(wanted),
                None => match OwnWindow::open(event_loop, wanted, above, reopen_at) {
                    Ok(own) => {
                        tracing::info!(
                            title = ?wanted.builder.title,
                            above_everything = above,
                            "Vizlet window opened"
                        );
                        self.windows.insert(id, own);
                    }
                    Err(error) => {
                        // WHY: the log says why, and the Vizlet shows nothing; the editor goes on.
                        tracing::error!(
                            title = ?wanted.builder.title,
                            %error,
                            "a Vizlet window could not be opened; switch it off and on to try again"
                        );
                        self.failed.insert(id);
                    }
                },
            }
        }
    }

    /// Makes the OpenGL that `off_screen.rs` draws with, and the window it needs, which is never shown.
    ///
    /// WHY: here and not on the thread that uses it: winit makes windows only here, and on Windows a context
    /// needs one. It is made as a Vizlet window's is, so where those work it works.
    fn open_hidden(&mut self, event_loop: &ActiveEventLoop) {
        match hidden_window(event_loop) {
            Ok((window, gl)) => {
                self.hidden = Some(window);
                *lock_off_screen(&self.off_screen) = Some(gl);
            }
            Err(error) => {
                // WHY: only previews and cards go without their soft effects; the Vizlets have them.
                tracing::warn!(
                    %error,
                    "previews and cards cannot show the glows, blurs and blend modes of Glias"
                );
            }
        }
    }

    fn main_window(&self) -> Option<Arc<Window>> {
        self.main.get().and_then(Weak::upgrade)
    }

    /// Updates the app if that is due while the main window is minimised, and returns when it will be. The main
    /// window itself draws nothing then.
    ///
    /// WHY: what the Vizlets show is worked out in that update, and eframe lets a minimised window wait 100 ms for
    /// each. It runs one at once when the system asks for a redraw, so that is what it is told here. It still sleeps
    /// 10 ms after each, which keeps this under 100 a second.
    fn update_minimized(&mut self, event_loop: &ActiveEventLoop) -> Option<Instant> {
        let at = draw_time(self.update_due, self.last_update)?;
        let Some(main) = self.main_window() else {
            self.update_due = None;
            return None;
        };
        if !is_minimized(&main) {
            self.update_due = None;
            main.request_redraw();
            return None;
        }
        let now = Instant::now();
        if at > now {
            return Some(at);
        }
        self.update_due = None;
        self.last_update = Some(now);
        self.eframe
            .window_event(event_loop, main.id(), WindowEvent::RedrawRequested);
        None
    }

    /// Draws every window that is due, and returns when the next one will be. A window whose
    /// OpenGL context is lost is closed (see [`Host::failed`]).
    fn draw_due(&mut self) -> Option<Instant> {
        let now = Instant::now();
        let mut next = None;
        let mut lost = Vec::new();
        for (&id, own) in &mut self.windows {
            if own.shared.changed.swap(false, Ordering::AcqRel) {
                own.due = Some(now);
            }
            match draw_time(own.due, own.last_drawn) {
                None => continue,
                Some(at) if at > now => {
                    next = earliest(next, at);
                    continue;
                }
                Some(_) => {}
            }
            own.due = None;
            own.last_drawn = Some(now);
            own.draw_and_report();
            if own.gl.is_lost() {
                lost.push(id);
            } else if let Some(at) = draw_time(own.due, own.last_drawn) {
                next = earliest(next, at);
            }
        }
        for id in lost {
            if let Some(own) = self.windows.remove(&id) {
                tracing::error!(
                    title = ?own.builder.title,
                    "a Vizlet window lost its OpenGL context and was closed; switch it off and on \
                     to try again"
                );
            }
            self.failed.insert(id);
        }
        next
    }
}

fn lock_off_screen(link: &OffScreenLink) -> std::sync::MutexGuard<'_, Option<Gl>> {
    link.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A window that is never shown, and its OpenGL.
fn hidden_window(event_loop: &ActiveEventLoop) -> Result<(Window, Gl), String> {
    let attributes = Window::default_attributes()
        .with_title("StarVizion off screen")
        .with_visible(false)
        .with_decorations(false)
        .with_inner_size(PhysicalSize::new(16, 16));
    // WHY: on Linux EGL, not GLX, which would share the main window's connection between two threads.
    let preference = if cfg!(target_os = "linux") {
        ApiPreference::PreferEgl
    } else {
        ApiPreference::FallbackEgl
    };
    let (window, config) = DisplayBuilder::new()
        .with_preference(preference)
        .with_window_attributes(Some(attributes))
        .build(event_loop, config_template(), pick_config)
        .map_err(|error| format!("no OpenGL configuration: {error}"))?;
    let window = window.ok_or("glutin made no window")?;
    let gl = Gl::new(&window, &config)?;
    Ok((window, gl))
}

fn is_minimized(window: &Window) -> bool {
    window.is_minimized() == Some(true)
}

/// When a window may draw next: not before something is due, and not sooner than
/// [`MIN_FRAME_TIME`] after its last frame. `None` while nothing is due.
fn draw_time(due: Option<Instant>, last_drawn: Option<Instant>) -> Option<Instant> {
    let due = due?;
    Some(last_drawn.map_or(due, |last| due.max(last + MIN_FRAME_TIME)))
}

fn earliest(a: Option<Instant>, b: Instant) -> Option<Instant> {
    Some(a.map_or(b, |a| a.min(b)))
}

/// Whether a window is kept above every other one, a fullscreen game included, by being an X11
/// override-redirect window, which no window manager handles: an always-on-top window that is
/// not a capture window, on X11 (D52). Such a window never takes the keyboard, is in no taskbar,
/// and is dragged by StarVizion itself.
///
/// WHY: a window manager puts a fullscreen game that has focus above "keep above" windows; KWin
/// and GNOME both keep override-redirect windows above it, as Elite Intel's overlay relies on.
/// A capture window stays managed: OBS and Desktop+ list only windows a window manager knows.
fn above_everything(x11: bool, wanted: &Wanted) -> bool {
    x11 && wanted.builder.window_level == Some(egui::WindowLevel::AlwaysOnTop) && !wanted.capture
}

/// Whether a game that fills the screen covers the window even while it is always on top: a
/// capture window on Linux, which the window manager keeps ([`above_everything`]).
///
/// WHY: borderless counts too. Proton marks a borderless game's window as fullscreen, and KWin
/// puts such a window, while it has focus, above "keep above" windows.
pub fn game_covers(window: &WindowSettings) -> bool {
    cfg!(target_os = "linux") && window.capture_window
}

#[cfg(target_os = "linux")]
fn is_x11(event_loop: &ActiveEventLoop) -> bool {
    use egui_winit::winit::platform::x11::ActiveEventLoopExtX11 as _;
    event_loop.is_x11()
}

#[cfg(not(target_os = "linux"))]
fn is_x11(_: &ActiveEventLoop) -> bool {
    false
}

/// The window as X11 override-redirect, so no window manager handles it ([`above_everything`]).
#[cfg(target_os = "linux")]
fn unmanaged(attributes: WindowAttributes) -> WindowAttributes {
    use egui_winit::winit::platform::x11::WindowAttributesExtX11 as _;
    attributes.with_override_redirect(true)
}

#[cfg(not(target_os = "linux"))]
fn unmanaged(attributes: WindowAttributes) -> WindowAttributes {
    attributes
}

/// Where the window goes while dragged: the pointer is at `pointer` on the screen, and was
/// `grab` from the window's corner when the drag started. Physical pixels.
fn dragged_to(pointer: (i32, i32), grab: (i32, i32)) -> PhysicalPosition<i32> {
    PhysicalPosition::new(pointer.0 - grab.0, pointer.1 - grab.1)
}

/// The monitors' areas in physical pixels, the primary one first.
fn monitor_areas(event_loop: &ActiveEventLoop) -> Vec<Rect> {
    let area = |monitor: egui_winit::winit::monitor::MonitorHandle| {
        let (at, size) = (monitor.position(), monitor.size());
        Rect::from_min_size(
            egui::pos2(at.x as f32, at.y as f32),
            egui::vec2(size.width as f32, size.height as f32),
        )
    };
    let primary = event_loop.primary_monitor().map(area);
    let mut areas: Vec<Rect> = primary.into_iter().collect();
    for other in event_loop.available_monitors().map(area) {
        if !areas.contains(&other) {
            areas.push(other);
        }
    }
    areas
}

impl ApplicationHandler<UserEvent> for Host<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // WHY: before eframe opens the main window, so the app's first frame can check it.
        self.monitors.get_or_init(|| monitor_areas(event_loop));
        self.eframe.resumed(event_loop);
        if self.hidden.is_none() {
            self.open_hidden(event_loop);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if self.hidden.as_ref().is_some_and(|hidden| hidden.id() == id) {
            return;
        }
        match self.owner(id) {
            Some(vizlet) => {
                if let Some(own) = self.windows.get_mut(&vizlet) {
                    own.on_event(&event);
                }
            }
            None => self.eframe.window_event(event_loop, id, event),
        }
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        self.eframe.new_events(event_loop, cause);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        if let UserEvent::RequestRepaint { when, .. } = event
            && self.main_window().is_some_and(|main| is_minimized(&main))
        {
            self.update_due = earliest(self.update_due, when);
            return;
        }
        self.eframe.user_event(event_loop, event);
    }

    fn device_event(&mut self, event_loop: &ActiveEventLoop, id: DeviceId, event: DeviceEvent) {
        self.eframe.device_event(event_loop, id, event);
    }

    /// After every batch of events: eframe first, then our windows. Then the loop sleeps until
    /// whichever comes first, eframe's next repaint, a minimised app's next update or our next frame.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.eframe.about_to_wait(event_loop);
        let update = self.update_minimized(event_loop);
        self.sync(event_loop);
        let Some(ours) = [update, self.draw_due()].into_iter().flatten().min() else {
            return;
        };
        let flow = match event_loop.control_flow() {
            ControlFlow::Poll => ControlFlow::Poll,
            ControlFlow::Wait => ControlFlow::WaitUntil(ours),
            ControlFlow::WaitUntil(theirs) => ControlFlow::WaitUntil(theirs.min(ours)),
        };
        event_loop.set_control_flow(flow);
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.eframe.suspended(event_loop);
    }

    fn exiting(&mut self, event_loop: &ActiveEventLoop) {
        // WHY: our GL contexts go before eframe's, while the event loop still runs.
        self.windows.clear();
        self.eframe.exiting(event_loop);
        // WHY: the app has ended the thread that draws with it by now. Its OpenGL goes before the window.
        drop(lock_off_screen(&self.off_screen).take());
        self.hidden = None;
    }

    fn memory_warning(&mut self, event_loop: &ActiveEventLoop) {
        self.eframe.memory_warning(event_loop);
    }
}

/// One Vizlet's window.
struct OwnWindow {
    /// Dropped after `gl`: the surface and context belong to the window.
    gl: Gl,
    egui: egui::Context,
    input: egui_winit::State,
    info: ViewportInfo,
    window: Window,
    /// The settings the window was last given.
    builder: ViewportBuilder,
    shared: Arc<Shared>,
    /// When the window should draw next; `None` while nothing changed.
    due: Option<Instant>,
    last_drawn: Option<Instant>,
    /// The last frame failed. Further failures are not logged until a frame draws again.
    failing: bool,
    /// No window manager handles the window ([`above_everything`]), so StarVizion drags it.
    above_everything: bool,
    /// Where the pointer is on the screen, for that drag. `None` for any other window, or if
    /// the X11 display could not be reached.
    pointer: Option<ScreenPointer>,
    /// The drag StarVizion is carrying out: where the pointer took hold of the window, from its
    /// corner, in physical pixels.
    drag: Option<(i32, i32)>,
}

/// A window's OpenGL: its surface, its context (current only while drawing), and egui's painter.
pub struct Gl {
    surface: Surface<WindowSurface>,
    context: Option<NotCurrentContext>,
    painter: egui_glow::Painter,
    effects: Effects,
    fading: Fading,
}

/// Takes away what Windows draws around a frameless window: egui-winit asks for the drop shadow on
/// every undecorated window, and Windows 11 adds a 1-pixel border and rounds the corners. A Vizlet
/// window shows only what it draws, as on Linux.
#[cfg(windows)]
fn without_frame_effects(attributes: WindowAttributes) -> WindowAttributes {
    use egui_winit::winit::platform::windows::{CornerPreference, WindowAttributesExtWindows as _};
    attributes
        .with_undecorated_shadow(false)
        // WHY: `None` is winit's "no border" (DWMWA_COLOR_NONE), not "default".
        .with_border_color(None)
        .with_corner_preference(CornerPreference::DoNotRound)
}

#[cfg(not(windows))]
fn without_frame_effects(attributes: WindowAttributes) -> WindowAttributes {
    attributes
}

impl OwnWindow {
    /// Opens the window `wanted`, at `at` instead of its own position if given (in egui points),
    /// and with no window manager if `above_everything`.
    fn open(
        event_loop: &ActiveEventLoop,
        wanted: &Wanted,
        above_everything: bool,
        at: Option<egui::Pos2>,
    ) -> Result<OwnWindow, String> {
        let egui = egui::Context::default();
        crate::theme::shared_look(&egui);
        // WHY: here and not in `wanted`, which is made and compared anew all the time.
        let mut builder = wanted
            .builder
            .clone()
            .with_icon(crate::window_icon::vizlet());
        if let Some(at) = at {
            builder = builder.with_position(at);
        }
        let mut attributes = without_frame_effects(egui_winit::create_winit_window_attributes(
            &egui,
            builder.clone(),
        ));
        if above_everything {
            attributes = unmanaged(attributes);
        }
        // WHY: as eframe: WGL on Windows, EGL elsewhere and as the fallback.
        let (window, config) = DisplayBuilder::new()
            .with_preference(ApiPreference::FallbackEgl)
            .with_window_attributes(Some(attributes))
            .build(event_loop, config_template(), pick_config)
            .map_err(|error| format!("no OpenGL configuration: {error}"))?;
        let window = window.ok_or("glutin made no window")?;
        if !is_transparent(&config) {
            // WHY: an opaque window still shows the Vizlet, which beats no window at all.
            tracing::warn!(
                title = ?wanted.builder.title,
                "no transparent OpenGL configuration: this Vizlet window has an opaque background"
            );
        }
        egui_winit::apply_viewport_builder_to_window(&egui, &window, &builder);
        let gl = Gl::new(&window, &config)?;
        let pointer = if above_everything {
            ScreenPointer::connect()
                .inspect_err(|error| {
                    tracing::warn!(
                        title = ?wanted.builder.title,
                        %error,
                        "this Vizlet window cannot be dragged"
                    );
                })
                .ok()
        } else {
            None
        };
        let input = egui_winit::State::new(
            egui.clone(),
            ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            Some(gl.painter.max_texture_side()),
        );
        let mut info = ViewportInfo::default();
        egui_winit::update_viewport_info(&mut info, &egui, &window, true);
        Ok(OwnWindow {
            gl,
            egui,
            input,
            info,
            window,
            builder: wanted.builder.clone(),
            shared: Arc::clone(&wanted.shared),
            due: Some(Instant::now()),
            last_drawn: None,
            failing: false,
            above_everything,
            pointer,
            drag: None,
        })
    }

    /// Where the window is, in egui points, as far as the window system says.
    fn position(&self) -> Option<egui::Pos2> {
        let at = self.window.outer_position().ok()?;
        let at: LogicalPosition<f32> = at.to_logical(self.window.scale_factor());
        Some(egui::pos2(at.x, at.y))
    }

    /// The pilot started dragging the window: StarVizion moves it from now until the button is
    /// let go ([`OwnWindow::follow_pointer`]).
    ///
    /// WHY: only while the button is still held. A press, a move and a release can all reach
    /// egui before one frame, which then still reports a drag that has already ended.
    fn start_drag(&mut self) {
        let Some(pointer) = &self.pointer else {
            return;
        };
        let (Ok(now), Ok(corner)) = (pointer.now(), self.window.outer_position()) else {
            tracing::warn!(title = ?self.builder.title, "a Vizlet window could not be dragged");
            return;
        };
        if now.left_held {
            self.drag = Some((now.at.0 - corner.x, now.at.1 - corner.y));
        }
    }

    /// Keeps the dragged window under the pointer, and ends the drag once the button is up, even
    /// if the window missed its release.
    fn follow_pointer(&mut self, grab: (i32, i32)) {
        let Some(now) = self.pointer.as_ref().and_then(|pointer| pointer.now().ok()) else {
            return;
        };
        if now.left_held {
            self.window.set_outer_position(dragged_to(now.at, grab));
        } else {
            self.drag = None;
        }
    }

    /// Draws a frame and records how long it took. A failed frame is logged once, and again
    /// only after a frame has drawn.
    fn draw_and_report(&mut self) {
        match self.draw() {
            Ok(took) => {
                self.shared.record_frame(took);
                if std::mem::take(&mut self.failing) {
                    tracing::info!(title = ?self.builder.title, "a Vizlet window draws again");
                }
            }
            Err(error) => {
                if !std::mem::replace(&mut self.failing, true) {
                    tracing::warn!(title = ?self.builder.title, %error, "a Vizlet window did not draw");
                }
            }
        }
    }

    /// Gives the window settings the pilot changed since. The position is the window's own once
    /// open, as with eframe's viewports, until a position is typed in (`vizlet_windows` then
    /// hands a new one).
    fn apply(&mut self, wanted: &Wanted) {
        if !Arc::ptr_eq(&self.shared, &wanted.shared) {
            self.shared = Arc::clone(&wanted.shared);
            self.due = Some(Instant::now());
        }
        let (before, after) = (&self.builder, &wanted.builder);
        if before == after {
            return;
        }
        if before.title != after.title
            && let Some(title) = &after.title
        {
            self.window.set_title(title);
        }
        if before.window_level != after.window_level {
            let level = match after.window_level {
                Some(egui::WindowLevel::AlwaysOnTop) => WindowLevel::AlwaysOnTop,
                Some(egui::WindowLevel::AlwaysOnBottom) => WindowLevel::AlwaysOnBottom,
                _ => WindowLevel::Normal,
            };
            self.window.set_window_level(level);
        }
        if before.mouse_passthrough != after.mouse_passthrough {
            let passthrough = after.mouse_passthrough.unwrap_or(false);
            if let Err(error) = self.window.set_cursor_hittest(!passthrough) {
                tracing::warn!(%error, "click-through could not be set");
            }
        }
        if before.position != after.position
            && let Some(at) = after.position
        {
            self.window
                .set_outer_position(LogicalPosition::new(at.x, at.y));
        }
        if before.inner_size != after.inner_size
            && let Some(size) = after.inner_size
        {
            let size = egui_winit::winit::dpi::LogicalSize::new(size.x, size.y);
            let _ = self.window.request_inner_size(size);
        }
        self.builder = after.clone();
        self.due = Some(Instant::now());
    }

    fn on_event(&mut self, event: &WindowEvent) {
        if matches!(event, WindowEvent::CloseRequested) {
            self.shared.close_requested();
            return;
        }
        if let Some(grab) = self.drag {
            match event {
                WindowEvent::CursorMoved { .. } => self.follow_pointer(grab),
                WindowEvent::MouseInput {
                    state: ElementState::Released,
                    button: MouseButton::Left,
                    ..
                } => self.drag = None,
                _ => {}
            }
        }
        let response = self.input.on_window_event(&self.window, event);
        let moved = matches!(
            event,
            WindowEvent::Moved(_)
                | WindowEvent::Resized(_)
                | WindowEvent::ScaleFactorChanged { .. }
        );
        if response.repaint || moved {
            self.due = Some(Instant::now());
        }
    }

    /// One frame: egui's pass with the shared drawing code, then paint and swap. Never waits for
    /// the OS to ask for it. Returns how long the frame took.
    fn draw(&mut self) -> Result<Duration, String> {
        let started = Instant::now();
        egui_winit::update_viewport_info(&mut self.info, &self.egui, &self.window, false);
        let mut raw = self.input.take_egui_input(&self.window);
        raw.viewports = std::iter::once((ViewportId::ROOT, self.info.clone())).collect();
        let shared = Arc::clone(&self.shared);
        let mut left = 1.0;
        let output = (self.egui).run_ui(raw, |ui| left = vizlet_windows::draw(ui, &shared));
        self.info.events.clear();
        self.input
            .handle_platform_output(&self.window, output.platform_output);
        if let Some(viewport) = output.viewport_output.get(&ViewportId::ROOT) {
            let mut commands: Vec<ViewportCommand> = viewport.commands.clone();
            // WHY: egui asks the window manager to drag the window, and this window has none.
            if self.above_everything && commands.contains(&ViewportCommand::StartDrag) {
                commands.retain(|command| *command != ViewportCommand::StartDrag);
                self.start_drag();
            }
            let mut actions = Vec::new();
            egui_winit::process_viewport_commands(
                &self.egui,
                &mut self.info,
                commands,
                &self.window,
                &mut actions,
            );
            if viewport.repaint_delay < Duration::MAX {
                self.due = Some(Instant::now() + viewport.repaint_delay);
            }
        }
        let primitives = self.egui.tessellate(output.shapes, output.pixels_per_point);
        let size = self.window.inner_size();
        self.gl.paint(
            ([size.width, size.height], output.pixels_per_point),
            &primitives,
            output.textures_delta,
            left,
        )?;
        Ok(started.elapsed())
    }
}

/// The OpenGL configurations to choose from.
///
/// WHY: on Windows, WGL lists at most 256 pixel formats, so transparency is asked for in the
/// query, as eframe does for the main window there; asked for afterwards, the transparent formats
/// could be cut off the list.
#[cfg(windows)]
fn config_template() -> ConfigTemplateBuilder {
    ConfigTemplateBuilder::new()
        .with_alpha_size(8)
        .with_transparency(true)
}

/// The OpenGL configurations to choose from: all of them.
///
/// WHY: on Linux, EGL and GLX leave out every configuration that does not match the query, so
/// asking for transparency there could leave none, and the window could not open at all.
/// [`pick_config`] prefers a transparent one instead.
#[cfg(not(windows))]
fn config_template() -> ConfigTemplateBuilder {
    ConfigTemplateBuilder::new()
}

/// The first transparent configuration with an alpha channel, else the first with an alpha
/// channel, else the first at all.
fn pick_config(configs: Box<dyn Iterator<Item = Config> + '_>) -> Config {
    let (mut with_alpha, mut first) = (None, None);
    for config in configs {
        if is_transparent(&config) {
            return config;
        }
        if with_alpha.is_none() && config.alpha_size() >= 8 {
            with_alpha = Some(config);
        } else if first.is_none() {
            first = Some(config);
        }
    }
    // WHY: the query asks for nothing on Linux and on Windows for what eframe's main window
    // already got, so an empty list means OpenGL itself cannot be used on this system.
    with_alpha
        .or(first)
        .expect("OpenGL offers at least one configuration")
}

/// Whether windows drawn with `config` can be see-through.
fn is_transparent(config: &Config) -> bool {
    config.supports_transparency().unwrap_or(false) && config.alpha_size() >= 8
}

impl Gl {
    fn new(window: &Window, config: &Config) -> Result<Gl, String> {
        let (surface, current, gl) = create_gl(window, config)?;
        // WHY: a swap that waited for the screen would hold up eframe, which runs on this thread.
        if let Err(error) = surface.set_swap_interval(&current, SwapInterval::DontWait) {
            tracing::warn!(
                %error,
                "vsync could not be turned off for a Vizlet window, so it may slow down the editor"
            );
        }
        let painter = egui_glow::Painter::new(Arc::new(gl), "", None, false)
            .map_err(|error| format!("egui's painter failed: {error}"))?;
        let context = Some(not_current(current)?);
        Ok(Gl {
            surface,
            context,
            painter,
            effects: Effects::NotNeeded,
            fading: Fading::NotNeeded,
        })
    }

    /// The context was lost in a failed frame: the window cannot draw again.
    fn is_lost(&self) -> bool {
        self.context.is_none()
    }

    /// Makes the context current, paints a transparent frame with egui's shapes, leaves `left` of
    /// it, 0 to 1, swaps, and makes the context not current again, so eframe finds no context of
    /// ours current.
    fn paint(
        &mut self,
        (size, pixels_per_point): ([u32; 2], f32),
        primitives: &[egui::ClippedPrimitive],
        mut textures: egui::TexturesDelta,
        left: f32,
    ) -> Result<(), String> {
        let context = self.context.take().ok_or("no OpenGL context")?;
        let current = context
            .make_current(&self.surface)
            .map_err(|error| format!("the context could not be made current: {error}"))?;
        if let (Some(width), Some(height)) = (NonZeroU32::new(size[0]), NonZeroU32::new(size[1])) {
            self.surface.resize(&current, width, height);
        }
        self.painter.clear(size, [0.0, 0.0, 0.0, 0.0]);
        match gpu_effects::split(primitives) {
            None => self.painter.paint_and_update_textures(
                size,
                pixels_per_point,
                primitives,
                &mut textures,
            ),
            Some(runs) => {
                for (id, deltas) in textures.set.drain() {
                    for delta in deltas {
                        self.painter.set_texture(id, &delta);
                    }
                }
                let window = (size, pixels_per_point);
                if let Err(error) = self.effects.paint(&mut self.painter, window, &runs, None) {
                    tracing::warn!(%error, "a Vizlet window cannot draw the glows, blurs and blend modes of its Glias");
                }
                for id in textures.free.drain() {
                    self.painter.free_texture(id);
                }
            }
        }
        if left < 1.0
            && let Err(error) = self.fading.leave(self.painter.gl(), size, left)
        {
            tracing::warn!(%error, "a Vizlet window cannot fade");
        }
        let swapped = self.surface.swap_buffers(&current);
        self.context = Some(not_current(current)?);
        swapped.map_err(|error| format!("the frame could not be shown: {error}"))
    }
}

impl Gl {
    /// Has `act` draw with egui's painter and the soft effects while the context is current, for what goes
    /// into no window (`off_screen.rs`).
    pub fn with_current<T>(
        &mut self,
        act: impl FnOnce(&mut egui_glow::Painter, &mut Effects) -> Result<T, String>,
    ) -> Result<T, String> {
        let context = self.context.take().ok_or("no OpenGL context")?;
        let current = context
            .make_current(&self.surface)
            .map_err(|error| format!("the context could not be made current: {error}"))?;
        let done = act(&mut self.painter, &mut self.effects);
        self.context = Some(not_current(current)?);
        done
    }
}

impl Drop for Gl {
    fn drop(&mut self) {
        // WHY: egui's painter and ours free their GL objects only with their context current.
        if let Some(context) = self.context.take()
            && let Ok(current) = context.make_current(&self.surface)
        {
            self.effects.free();
            self.fading.free(self.painter.gl());
            self.painter.destroy();
            let _ = current.make_not_current();
        }
    }
}

/// The three steps of setting up OpenGL that glutin and glow offer only as `unsafe` calls: a
/// context and a surface for `window`, made current, and the functions of that context.
///
/// WHY: an OpenGL context and surface hold the window's raw handle, and loaded functions belong
/// to one context, so Rust cannot check them; drawing outside eframe needs them (D47). They are
/// kept in this one function. The only other `unsafe` drawing is in `gpu_effects.rs`.
#[expect(
    unsafe_code,
    reason = "glutin's context and surface creation and glow's function loading are unsafe"
)]
fn create_gl(
    window: &Window,
    config: &Config,
) -> Result<
    (
        Surface<WindowSurface>,
        PossiblyCurrentContext,
        glow::Context,
    ),
    String,
> {
    let display = config.display();
    let handle = window
        .window_handle()
        .map_err(|error| format!("no window handle: {error}"))?
        .as_raw();
    let desktop = ContextAttributesBuilder::new().build(Some(handle));
    let gles = ContextAttributesBuilder::new()
        .with_context_api(ContextApi::Gles(None))
        .build(Some(handle));
    // SAFETY: the handle is of `window`, which is alive and outlives the context (the context
    // is dropped first, `OwnWindow` declares `gl` before `window`).
    let context = unsafe { display.create_context(config, &desktop) }
        // SAFETY: as above.
        .or_else(|_| unsafe { display.create_context(config, &gles) })
        .map_err(|error| format!("no OpenGL context: {error}"))?;
    let attributes = window
        .build_surface_attributes(Default::default())
        .map_err(|error| format!("no surface attributes: {error}"))?;
    // SAFETY: the surface is made for `window`, alive and outliving the surface, with the same
    // config as the context.
    let surface = unsafe { display.create_window_surface(config, &attributes) }
        .map_err(|error| format!("no OpenGL surface: {error}"))?;
    let current = context
        .make_current(&surface)
        .map_err(|error| format!("the context could not be made current: {error}"))?;
    // SAFETY: the context is current on this thread, so the functions glutin returns are the
    // ones for it; `display` lives through the call.
    let gl =
        unsafe { glow::Context::from_loader_function_cstr(|name| display.get_proc_address(name)) };
    Ok((surface, current, gl))
}

fn not_current(context: PossiblyCurrentContext) -> Result<NotCurrentContext, String> {
    context
        .make_not_current()
        .map_err(|error| format!("the context could not be released: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_with_nothing_due_does_not_draw() {
        let now = Instant::now();
        assert_eq!(draw_time(None, None), None);
        assert_eq!(draw_time(None, Some(now)), None);
    }

    #[test]
    fn a_window_never_drawn_draws_when_due() {
        let now = Instant::now();
        assert_eq!(draw_time(Some(now), None), Some(now));
    }

    #[test]
    fn a_window_draws_at_most_120_times_a_second() {
        let drawn = Instant::now();
        let due = drawn + Duration::from_millis(1);
        assert_eq!(
            draw_time(Some(due), Some(drawn)),
            Some(drawn + MIN_FRAME_TIME)
        );
    }

    fn wanted(level: egui::WindowLevel, capture: bool) -> Wanted {
        Wanted {
            builder: ViewportBuilder::default().with_window_level(level),
            shared: Arc::default(),
            capture,
        }
    }

    #[test]
    fn an_always_on_top_overlay_on_x11_has_no_window_manager() {
        assert!(above_everything(
            true,
            &wanted(egui::WindowLevel::AlwaysOnTop, false)
        ));
    }

    #[test]
    fn a_capture_window_stays_managed_so_obs_can_list_it() {
        assert!(!above_everything(
            true,
            &wanted(egui::WindowLevel::AlwaysOnTop, true)
        ));
    }

    #[test]
    fn a_game_covers_only_a_capture_window_and_only_on_linux() {
        let mut window = WindowSettings {
            size: starvizion_model::WindowSize::new(300.0, 100.0).unwrap(),
            position: starvizion_model::WindowPosition::default(),
            always_on_top: true,
            click_through: false,
            locked: false,
            overlay: true,
            capture_window: false,
            capture_background: starvizion_model::CaptureBackground::Transparent,
            open_at_start: false,
            outline: false,
            transition: starvizion_model::Transition::default(),
        };
        assert!(!game_covers(&window));

        window.capture_window = true;
        assert_eq!(game_covers(&window), cfg!(target_os = "linux"));
    }

    #[test]
    fn a_window_not_on_top_stays_managed() {
        assert!(!above_everything(
            true,
            &wanted(egui::WindowLevel::Normal, false)
        ));
    }

    #[test]
    fn only_x11_takes_a_window_from_the_window_manager() {
        assert!(!above_everything(
            false,
            &wanted(egui::WindowLevel::AlwaysOnTop, false)
        ));
    }

    #[test]
    fn a_dragged_window_keeps_the_pointer_where_it_took_hold() {
        let grab = (30, 12);

        let at = dragged_to((1030, 512), grab);

        assert_eq!(at, PhysicalPosition::new(1000, 500));
    }

    #[test]
    fn a_later_repaint_is_kept() {
        let drawn = Instant::now();
        let due = drawn + Duration::from_millis(500);
        assert_eq!(draw_time(Some(due), Some(drawn)), Some(due));
    }

    /// Opens the hidden window as [`Host`] does, and has a thread draw with its OpenGL.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "needs a graphics card and a desktop, which the build server has none of"]
    fn a_thread_draws_with_the_opengl_of_the_hidden_window() {
        use crate::fonts::SystemFonts;
        use crate::off_screen::{OffScreen, View, tests::glowing};
        use egui_winit::winit::event_loop::EventLoop;
        use egui_winit::winit::platform::x11::EventLoopBuilderExtX11 as _;

        struct Once(Option<(Window, Gl)>);
        impl ApplicationHandler for Once {
            fn resumed(&mut self, event_loop: &ActiveEventLoop) {
                let started = Instant::now();
                self.0 = Some(hidden_window(event_loop).unwrap());
                println!("the hidden window and its OpenGL: {:?}", started.elapsed());
                event_loop.exit();
            }
            fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
        }
        let mut event_loop = EventLoop::builder();
        // WHY: a test is not on the main thread.
        event_loop.with_x11().with_any_thread(true);
        let mut once = Once(None);
        event_loop.build().unwrap().run_app(&mut once).unwrap();
        let (_window, gl) = once.0.unwrap();

        let link = Arc::new(Mutex::new(Some(gl)));
        let (off_screen, thread) = OffScreen::start(SystemFonts::none(), link).unwrap();
        for size in [[200, 200], [800, 600]] {
            let view = View {
                size,
                pixels_per_point: 1.0,
                shown: Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(200.0, 200.0)),
                enlarged: size[1] as f32 / 200.0,
            };
            let mut started = Instant::now();
            for frame in 0..60 {
                if frame == 10 {
                    started = Instant::now();
                }
                let (give, image) = std::sync::mpsc::channel();
                let then = move |image| give.send(image).unwrap();
                off_screen.draw(glowing(), view, Box::new(then));
                let image = image.recv().unwrap().expect("it is drawn");
                let middle = image.pixels[image.pixels.len() / 2 + size[1] as usize / 2];
                assert!(middle.r() > 200, "{middle:?}");
            }
            println!("{size:?}: {:?} an image", started.elapsed() / 50);
        }
        off_screen.end();
        thread.join().unwrap();
    }
}
