//! The Vizlet windows (D47). StarVizion owns the one winit event loop and runs eframe inside it
//! ([`Host`]); eframe draws only the main window and gets every event for it. Each shown Vizlet
//! has a window of its own here ([`OwnWindow`]) with its own OpenGL context and egui context,
//! drawn with egui's glow painter on StarVizion's own timer. It never waits for
//! `RedrawRequested` / `WM_PAINT`: Windows holds that back from a click-through
//! (`WS_EX_TRANSPARENT`) window, and eframe skips painting a window whose redraw does not come
//! (`docs/click-through-problem.md`).
//!
//! What a window draws, and what the pilot does in it, goes through `vizlet_windows`' [`Shared`]
//! and [`vizlet_windows::draw`]; its attributes come from the `ViewportBuilder` made there.

#![expect(
    unsafe_code,
    reason = "glutin's context and surface creation and glow's function loading are unsafe"
)]

use std::collections::HashMap;
use std::num::NonZeroU32;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use eframe::egui::{self, ViewportBuilder, ViewportCommand, ViewportId, ViewportInfo};
use eframe::{EframeWinitApplication, UserEvent, egui_glow, glow};
use egui_winit::winit::application::ApplicationHandler;
use egui_winit::winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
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
use starvizion_model::VizletId;

use crate::vizlet_windows::{self, Shared};

/// The fastest a window drawn here redraws: 120 frames a second. A window with nothing new draws
/// nothing at all.
const MIN_FRAME_TIME: Duration = Duration::from_micros(8_333);

/// What a shown Vizlet's window should look like, published by `VizletWindows` on every update
/// and read by the [`Host`] between events.
pub struct Wanted {
    pub builder: ViewportBuilder,
    pub shared: Arc<Shared>,
}

/// The Vizlet windows the app wants now, by Vizlet.
pub type OwnWindowsLink = Arc<Mutex<HashMap<VizletId, Wanted>>>;

/// The winit application: eframe, and between its events our own windows.
pub struct Host<'app> {
    eframe: EframeWinitApplication<'app>,
    link: OwnWindowsLink,
    windows: HashMap<VizletId, OwnWindow>,
}

impl<'app> Host<'app> {
    pub fn new(eframe: EframeWinitApplication<'app>, link: OwnWindowsLink) -> Host<'app> {
        Host {
            eframe,
            link,
            windows: HashMap::new(),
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
        for (&id, wanted) in link.iter() {
            match self.windows.get_mut(&id) {
                Some(own) => own.apply(wanted),
                None => match OwnWindow::open(event_loop, wanted) {
                    Ok(own) => {
                        tracing::info!(title = ?wanted.builder.title, "Vizlet window opened");
                        self.windows.insert(id, own);
                    }
                    Err(error) => {
                        // WHY: the log says why, and the Vizlet shows nothing; the editor goes on.
                        tracing::error!(%error, "a Vizlet window could not be opened");
                    }
                },
            }
        }
    }

    /// Draws every window that is due, and returns when the next one will be.
    fn draw_due(&mut self) -> Option<Instant> {
        let now = Instant::now();
        let mut next = None;
        for own in self.windows.values_mut() {
            if own.shared.changed.swap(false, Ordering::AcqRel) {
                own.due = Some(now);
            }
            let Some(due) = own.due else {
                continue;
            };
            let allowed = own
                .last_drawn
                .map_or(now, |last| (last + MIN_FRAME_TIME).max(due));
            if allowed <= now {
                own.due = None;
                own.last_drawn = Some(now);
                match own.draw() {
                    Ok(took) => own.shared.record_frame(took),
                    Err(error) => tracing::warn!(%error, "a Vizlet window did not draw"),
                }
                if let Some(again) = own.due {
                    next = earliest(next, again.max(now + MIN_FRAME_TIME));
                }
            } else {
                next = earliest(next, allowed);
            }
        }
        next
    }
}

fn earliest(a: Option<Instant>, b: Instant) -> Option<Instant> {
    Some(a.map_or(b, |a| a.min(b)))
}

impl ApplicationHandler<UserEvent> for Host<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.eframe.resumed(event_loop);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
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
        self.eframe.user_event(event_loop, event);
    }

    fn device_event(&mut self, event_loop: &ActiveEventLoop, id: DeviceId, event: DeviceEvent) {
        self.eframe.device_event(event_loop, id, event);
    }

    /// After every batch of events: eframe first, then our windows. Then the loop sleeps until
    /// whichever comes first, eframe's next repaint or our next frame.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.eframe.about_to_wait(event_loop);
        self.sync(event_loop);
        let Some(ours) = self.draw_due() else {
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
}

/// A window's OpenGL: its surface, its context (current only while drawing), and egui's painter.
struct Gl {
    surface: Surface<WindowSurface>,
    context: Option<NotCurrentContext>,
    painter: egui_glow::Painter,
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
    fn open(event_loop: &ActiveEventLoop, wanted: &Wanted) -> Result<OwnWindow, String> {
        let egui = egui::Context::default();
        crate::theme::apply(&egui);
        let attributes = without_frame_effects(egui_winit::create_winit_window_attributes(
            &egui,
            wanted.builder.clone(),
        ));
        let template = ConfigTemplateBuilder::new()
            .with_alpha_size(8)
            .with_transparency(true);
        // WHY: as eframe: WGL on Windows, EGL elsewhere and as the fallback.
        let (window, config) = DisplayBuilder::new()
            .with_preference(ApiPreference::FallbackEgl)
            .with_window_attributes(Some(attributes))
            .build(event_loop, template, pick_config)
            .map_err(|error| format!("no OpenGL configuration: {error}"))?;
        let window = window.ok_or("glutin made no window")?;
        egui_winit::apply_viewport_builder_to_window(&egui, &window, &wanted.builder);
        let gl = Gl::new(&window, &config)?;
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
        })
    }

    /// Gives the window settings the pilot changed since. The position is the window's own once
    /// open, as with eframe's viewports.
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
        let output = self
            .egui
            .run_ui(raw, |ui| vizlet_windows::draw(ui, &shared));
        self.info.events.clear();
        self.input
            .handle_platform_output(&self.window, output.platform_output);
        if let Some(viewport) = output.viewport_output.get(&ViewportId::ROOT) {
            let commands: Vec<ViewportCommand> = viewport.commands.clone();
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
            [size.width, size.height],
            output.pixels_per_point,
            &primitives,
            output.textures_delta,
        )?;
        Ok(started.elapsed())
    }
}

/// The first configuration with an alpha channel and transparency, else the first at all.
fn pick_config(configs: Box<dyn Iterator<Item = Config> + '_>) -> Config {
    let mut first = None;
    for config in configs {
        if config.supports_transparency().unwrap_or(false) && config.alpha_size() >= 8 {
            return config;
        }
        first.get_or_insert(config);
    }
    first.expect("glutin offers at least one configuration")
}

impl Gl {
    fn new(window: &Window, config: &Config) -> Result<Gl, String> {
        let display = config.display();
        let handle = window
            .window_handle()
            .map_err(|error| format!("no window handle: {error}"))?
            .as_raw();
        let desktop = ContextAttributesBuilder::new().build(Some(handle));
        let gles = ContextAttributesBuilder::new()
            .with_context_api(ContextApi::Gles(None))
            .build(Some(handle));
        // SAFETY: the handle is of `window`, which is alive and outlives the context (the
        // context is dropped first, `OwnWindow` declares `gl` before `window`).
        let context = unsafe { display.create_context(config, &desktop) }
            // SAFETY: as above.
            .or_else(|_| unsafe { display.create_context(config, &gles) })
            .map_err(|error| format!("no OpenGL context: {error}"))?;
        let attributes = window
            .build_surface_attributes(Default::default())
            .map_err(|error| format!("no surface attributes: {error}"))?;
        // SAFETY: the surface is made for `window`, alive and outliving the surface, with the
        // same config as the context.
        let surface = unsafe { display.create_window_surface(config, &attributes) }
            .map_err(|error| format!("no OpenGL surface: {error}"))?;
        let current = context
            .make_current(&surface)
            .map_err(|error| format!("the context could not be made current: {error}"))?;
        // WHY: a swap that waited for the screen would hold up eframe, which runs on this thread.
        let _ = surface.set_swap_interval(&current, SwapInterval::DontWait);
        // SAFETY: the context is current on this thread, so the functions glutin returns are
        // the ones for it; `display` lives through the call.
        let gl = unsafe {
            glow::Context::from_loader_function_cstr(|name| display.get_proc_address(name))
        };
        let painter = egui_glow::Painter::new(Arc::new(gl), "", None, false)
            .map_err(|error| format!("egui's painter failed: {error}"))?;
        let context = Some(not_current(current)?);
        Ok(Gl {
            surface,
            context,
            painter,
        })
    }

    /// Makes the context current, paints a transparent frame with egui's shapes, swaps, and
    /// makes the context not current again, so eframe finds no context of ours current.
    fn paint(
        &mut self,
        size: [u32; 2],
        pixels_per_point: f32,
        primitives: &[egui::ClippedPrimitive],
        mut textures: egui::TexturesDelta,
    ) -> Result<(), String> {
        let context = self.context.take().ok_or("no OpenGL context")?;
        let current = context
            .make_current(&self.surface)
            .map_err(|error| format!("the context could not be made current: {error}"))?;
        if let (Some(width), Some(height)) = (NonZeroU32::new(size[0]), NonZeroU32::new(size[1])) {
            self.surface.resize(&current, width, height);
        }
        self.painter.clear(size, [0.0, 0.0, 0.0, 0.0]);
        self.painter
            .paint_and_update_textures(size, pixels_per_point, primitives, &mut textures);
        let swapped = self.surface.swap_buffers(&current);
        self.context = Some(not_current(current)?);
        swapped.map_err(|error| format!("the frame could not be shown: {error}"))
    }
}

impl Drop for Gl {
    fn drop(&mut self) {
        // WHY: egui's painter frees its GL objects only with its context current.
        if let Some(context) = self.context.take()
            && let Ok(current) = context.make_current(&self.surface)
        {
            self.painter.destroy();
            let _ = current.make_not_current();
        }
    }
}

fn not_current(context: PossiblyCurrentContext) -> Result<NotCurrentContext, String> {
    context
        .make_not_current()
        .map_err(|error| format!("the context could not be released: {error}"))
}
