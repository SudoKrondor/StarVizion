//! A throwaway trial (Refactor slice 16): can glow, blur and blend modes be drawn in a see-through
//! Vizlet window, in every way to play, and what do they cost? See `README.md`.
//!
//! The windows are made and drawn as StarVizion's are (`crates/starvizion/src/own_window.rs`, D47
//! and D52): winit windows with their own OpenGL contexts, on a timer, never waiting for a redraw.

mod check;
mod effects;
mod scene;

use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::{Duration, Instant};

use check::Timer;
use effects::{Blend, Effects, Renderer};
use egui::{Context, ViewportId};
use egui_glow::{Painter, glow};
use egui_winit::winit;
use glutin::config::{Config, ConfigTemplateBuilder, GlConfig as _};
use glutin::context::{
    ContextApi, ContextAttributesBuilder, NotCurrentContext, NotCurrentGlContext as _,
    PossiblyCurrentContext, PossiblyCurrentGlContext as _,
};
use glutin::display::{GetGlDisplay as _, GlDisplay as _};
use glutin::surface::{GlSurface as _, Surface, SwapInterval, WindowSurface};
use glutin_winit::{ApiPreference, DisplayBuilder, GlWindow as _};
use raw_window_handle::HasWindowHandle as _;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowAttributes, WindowId, WindowLevel};

/// 120 frames a second at most, as StarVizion's Vizlet windows.
const FRAME: Duration = Duration::from_micros(8_333);
const CONTROL_FRAME: Duration = Duration::from_millis(100);
const STEP_SECONDS: f32 = 4.0;
const COSTS_FILE: &str = "effects-costs.txt";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut event_loop = EventLoop::builder();
    #[cfg(target_os = "linux")]
    if std::env::var_os("DISPLAY").is_some() {
        use winit::platform::x11::EventLoopBuilderExtX11 as _;
        event_loop.with_x11();
    }
    let event_loop = event_loop.build()?;
    let mut trial = Trial {
        check: arguments.iter().any(|argument| argument == "--check"),
        pictures: arguments
            .iter()
            .position(|argument| argument == "--pictures")
            .and_then(|at| arguments.get(at + 1).cloned()),
        failed: None,
        control: None,
        windows: Vec::new(),
        made_for: None,
        settings: Settings::default(),
        started: Instant::now(),
        drawn: Instant::now(),
        control_drawn: Instant::now(),
        saved: String::new(),
    };
    event_loop.run_app(&mut trial)?;
    match trial.failed {
        Some(error) => Err(error.into()),
        None => Ok(()),
    }
}

/// What the control window sets.
#[derive(Clone, PartialEq)]
struct Settings {
    in_turn: bool,
    moving: bool,
    effects: Effects,
    own_glow_colour: bool,
    glow_colour: egui::Color32,
    windows: usize,
    side: u32,
    on_top: bool,
    click_through: bool,
    capture: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            in_turn: true,
            moving: true,
            effects: Effects {
                glow: 1.5,
                glow_size: 8.0,
                ..Effects::NONE
            },
            own_glow_colour: true,
            glow_colour: egui::Color32::from_rgb(0x7F, 0xD4, 0xFF),
            windows: 1,
            side: 300,
            on_top: true,
            click_through: false,
            capture: false,
        }
    }
}

/// What a window can only be given when it is made.
type MadeFor = (u32, bool, bool);

struct Trial {
    check: bool,
    pictures: Option<String>,
    failed: Option<String>,
    control: Option<Pane>,
    windows: Vec<Pane>,
    made_for: Option<MadeFor>,
    settings: Settings,
    started: Instant,
    drawn: Instant,
    control_drawn: Instant,
    saved: String,
}

impl Trial {
    fn start(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let attributes = Window::default_attributes()
            .with_title("StarVizion effects trial: controls")
            .with_inner_size(LogicalSize::new(400.0, 620.0))
            .with_visible(!self.check);
        let mut control = Pane::open(event_loop, attributes, false)?;
        if !self.check {
            self.control = Some(control);
            return Ok(());
        }
        let card = control.card();
        let folder = self.pictures.as_deref();
        let (report, passed) = control.with_gl(|painter, _| check::run(painter, folder))??;
        let report = format!("{card}\n\n{report}");
        println!("{report}");
        std::fs::write(COSTS_FILE, &report).map_err(|error| error.to_string())?;
        println!("Written to {COSTS_FILE}");
        if passed {
            event_loop.exit();
            Ok(())
        } else {
            Err("a check failed".to_owned())
        }
    }

    /// Opens, closes and remakes the effect windows as the settings ask.
    fn sync(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let settings = &self.settings;
        let made_for = (settings.side, settings.on_top, settings.capture);
        if self.made_for != Some(made_for) {
            self.windows.clear();
            self.made_for = Some(made_for);
        }
        self.windows.truncate(settings.windows);
        while self.windows.len() < settings.windows {
            let index = self.windows.len();
            let side = f64::from(settings.side);
            let level = if settings.on_top {
                WindowLevel::AlwaysOnTop
            } else {
                WindowLevel::Normal
            };
            let at = 60.0 * index as f64;
            let attributes = Window::default_attributes()
                .with_title(format!("StarVizion effects trial {}", index + 1))
                .with_decorations(false)
                .with_transparent(true)
                .with_resizable(false)
                .with_window_level(level)
                .with_inner_size(LogicalSize::new(side, side))
                .with_position(LogicalPosition::new(500.0 + at, 200.0 + at));
            // WHY: as D52: on X11 an overlay on top has no window manager, a capture window has.
            let unmanaged = settings.on_top && !settings.capture;
            self.windows
                .push(Pane::open(event_loop, attributes, unmanaged)?);
        }
        for pane in &mut self.windows {
            if pane.click_through != settings.click_through {
                pane.click_through = settings.click_through;
                if let Err(error) = pane.window.set_cursor_hittest(!settings.click_through) {
                    self.saved = format!("Click-through failed: {error}");
                }
            }
        }
        Ok(())
    }

    fn draw(&mut self) -> Result<(), String> {
        let now = Instant::now();
        if now - self.drawn >= FRAME {
            self.drawn = now;
            let time = (now - self.started).as_secs_f32();
            let (name, effects) = self.now_showing(time);
            let moving = if self.settings.moving { time } else { 0.6 };
            for pane in &mut self.windows {
                pane.draw_effects(moving, &name, effects)?;
            }
        }
        if now - self.control_drawn >= CONTROL_FRAME {
            self.control_drawn = now;
            self.draw_control()?;
        }
        Ok(())
    }

    fn now_showing(&self, time: f32) -> (String, Effects) {
        if self.settings.in_turn {
            let steps = scene::steps();
            let (name, effects) = steps[(time / STEP_SECONDS) as usize % steps.len()];
            return (name.to_owned(), effects);
        }
        let glow_colour = (!self.settings.own_glow_colour).then_some(self.settings.glow_colour);
        let effects = Effects {
            glow_colour,
            ..self.settings.effects
        };
        ("My settings".to_owned(), effects)
    }

    fn draw_control(&mut self) -> Result<(), String> {
        let costs = self.costs();
        let Some(control) = &mut self.control else {
            return Ok(());
        };
        let (settings, saved) = (&mut self.settings, &mut self.saved);
        let card = control.card.clone();
        control.draw_ui(|ui| controls(ui, settings, &card, &costs, saved))
    }

    fn costs(&self) -> String {
        let count = self.windows.len() as f32;
        let sum = |of: fn(&Pane) -> f32| self.windows.iter().map(of).sum::<f32>();
        let rate = if count > 0.0 {
            sum(|pane| pane.rate) / count
        } else {
            0.0
        };
        format!(
            "{} windows of {}: {rate:.0} frames a second each\nAll together, for one frame: \
             graphics card {:.2} ms, processor {:.2} ms",
            self.windows.len(),
            self.settings.side,
            sum(|pane| pane.card_ms),
            sum(|pane| pane.processor_ms),
        )
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, result: Result<(), String>) {
        if let Err(error) = result {
            self.failed = Some(error);
            event_loop.exit();
        }
    }
}

fn controls(
    ui: &mut egui::Ui,
    settings: &mut Settings,
    card: &str,
    costs: &str,
    saved: &mut String,
) {
    egui::CentralPanel::default().show(ui, |ui| {
        ui.checkbox(&mut settings.in_turn, "Show each effect in turn");
        ui.checkbox(&mut settings.moving, "Moving");
        ui.separator();
        ui.add_enabled_ui(!settings.in_turn, |ui| {
            let effects = &mut settings.effects;
            let mut slider = |value: &mut f32, most: f32, name: &str| {
                ui.add(egui::Slider::new(value, 0.0..=most).text(name));
            };
            slider(&mut effects.glow, 4.0, "Glow");
            slider(&mut effects.glow_size, 60.0, "Glow size");
            slider(&mut effects.inner_glow, 2.0, "Inner glow");
            slider(&mut effects.inner_size, 20.0, "Inner glow size");
            slider(&mut effects.blur, 30.0, "Blur");
            slider(&mut effects.edge_fade, 20.0, "Edge fade");
            ui.horizontal(|ui| {
                ui.checkbox(&mut settings.own_glow_colour, "Glow in the shape's colour");
                ui.color_edit_button_srgba(&mut settings.glow_colour);
            });
            ui.horizontal(|ui| {
                for blend in Blend::ALL {
                    ui.selectable_value(&mut effects.blend, blend, format!("{blend:?}"));
                }
            });
        });
        ui.separator();
        ui.add(egui::Slider::new(&mut settings.windows, 1..=20).text("Windows"));
        ui.horizontal(|ui| {
            for side in [300, 600, 1000] {
                ui.selectable_value(&mut settings.side, side, format!("{side} x {side}"));
            }
        });
        ui.checkbox(&mut settings.on_top, "Always on top");
        ui.checkbox(&mut settings.click_through, "Click-through");
        ui.checkbox(
            &mut settings.capture,
            "Capture window (Linux: needed for OBS)",
        );
        ui.separator();
        ui.label(card);
        ui.label(costs);
        if ui.button("Add these costs to effects-costs.txt").clicked() {
            *saved = match add_to_file(&format!("{card}\n{costs}\n\n")) {
                Ok(()) => format!("Added to {COSTS_FILE}"),
                Err(error) => format!("Not saved: {error}"),
            };
        }
        ui.label(saved.as_str());
    });
}

fn add_to_file(text: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(COSTS_FILE)?;
    file.write_all(text.as_bytes())
}

impl ApplicationHandler for Trial {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let result = self.start(event_loop);
        self.fail(event_loop, result);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let Some(control) = self.control.as_mut().filter(|pane| pane.window.id() == id) {
            if matches!(event, WindowEvent::CloseRequested) {
                event_loop.exit();
                return;
            }
            if control
                .input
                .on_window_event(&control.window, &event)
                .repaint
            {
                self.control_drawn = Instant::now() - CONTROL_FRAME;
            }
        } else if let Some(pane) = self.windows.iter_mut().find(|pane| pane.window.id() == id) {
            pane.drag_with(&event);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if event_loop.exiting() || self.control.is_none() {
            return;
        }
        let result = self.sync(event_loop).and_then(|()| self.draw());
        self.fail(event_loop, result);
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.drawn + FRAME));
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        // WHY: the OpenGL contexts go while the event loop still runs.
        self.windows.clear();
        self.control = None;
    }
}

/// A window with its own OpenGL and egui.
struct Pane {
    /// Declared before `window`, so dropped before it: they belong to the window.
    surface: Surface<WindowSurface>,
    context: Option<NotCurrentContext>,
    painter: Painter,
    renderer: Option<Renderer>,
    timer: Option<Timer>,
    egui: Context,
    input: egui_winit::State,
    window: Window,
    unmanaged: bool,
    click_through: bool,
    /// Where the pointer took hold of the window, in physical pixels.
    grab: Option<PhysicalPosition<f64>>,
    pointer: PhysicalPosition<f64>,
    card: String,
    card_ms: f32,
    processor_ms: f32,
    rate: f32,
    last_frame: Instant,
}

impl Pane {
    fn open(
        event_loop: &ActiveEventLoop,
        attributes: WindowAttributes,
        unmanaged: bool,
    ) -> Result<Pane, String> {
        let attributes = platform_attributes(attributes, unmanaged);
        let template = if cfg!(windows) {
            ConfigTemplateBuilder::new()
                .with_alpha_size(8)
                .with_transparency(true)
        } else {
            ConfigTemplateBuilder::new()
        };
        let (window, config) = DisplayBuilder::new()
            .with_preference(ApiPreference::FallbackEgl)
            .with_window_attributes(Some(attributes))
            .build(event_loop, template, pick_config)
            .map_err(|error| format!("no OpenGL configuration: {error}"))?;
        let window = window.ok_or("glutin made no window")?;
        let (surface, current, gl) = create_gl(&window, &config)?;
        // WHY: as the app does. Not every driver has it, and the trial runs without.
        let _ = surface.set_swap_interval(&current, SwapInterval::DontWait);
        let painter =
            Painter::new(Arc::new(gl), "", None, false).map_err(|error| error.to_string())?;
        let card = describe(painter.gl(), &config);
        let egui = Context::default();
        let input = egui_winit::State::new(
            egui.clone(),
            ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            Some(painter.max_texture_side()),
        );
        Ok(Pane {
            surface,
            context: Some(not_current(current)?),
            painter,
            renderer: None,
            timer: None,
            egui,
            input,
            window,
            unmanaged,
            click_through: false,
            grab: None,
            pointer: PhysicalPosition::new(0.0, 0.0),
            card,
            card_ms: 0.0,
            processor_ms: 0.0,
            rate: 0.0,
            last_frame: Instant::now(),
        })
    }

    fn card(&self) -> String {
        self.card.clone()
    }

    /// Runs `draw` with this window's context current, then lets the context go.
    fn with_gl<T>(
        &mut self,
        draw: impl FnOnce(&mut Painter, &mut Option<Renderer>) -> T,
    ) -> Result<T, String> {
        let context = self.context.take().ok_or("no OpenGL context")?;
        let current = context
            .make_current(&self.surface)
            .map_err(|error| error.to_string())?;
        let size = self.window.inner_size();
        if let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        {
            self.surface.resize(&current, width, height);
        }
        let result = draw(&mut self.painter, &mut self.renderer);
        let swapped = self.surface.swap_buffers(&current);
        self.context = Some(not_current(current)?);
        swapped.map_err(|error| error.to_string())?;
        Ok(result)
    }

    fn draw_effects(&mut self, time: f32, name: &str, effects: Effects) -> Result<(), String> {
        let started = Instant::now();
        let size = self.window.inner_size();
        let pixels = [size.width.max(1), size.height.max(1)];
        let points = self.window.scale_factor() as f32;
        let area = egui::vec2(pixels[0] as f32, pixels[1] as f32) / points;
        let mut raw = self.input.take_egui_input(&self.window);
        raw.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, area));
        let mut drawing = Vec::new();
        let mut output = self.egui.run_ui(raw, |ui| {
            drawing = scene::moving(ui.ctx(), area, time, name, effects)
        });
        let layers = scene::layers(&self.egui, area, output.pixels_per_point, drawing);
        let mut timer = self.timer.take();
        let mut card_ms = self.card_ms;
        self.with_gl(|painter, renderer| {
            take_textures(painter, &mut output.textures_delta);
            if renderer
                .as_ref()
                .is_none_or(|renderer| renderer.size() != pixels)
            {
                if let Some(old) = renderer.take() {
                    old.destroy();
                }
                *renderer = Some(Renderer::new(Arc::clone(painter.gl()), pixels)?);
            }
            // WHY: the last frame's cost is read only once the card has it, so nothing waits.
            if let Some(took) = timer.as_ref().and_then(Timer::ready) {
                card_ms += (took - card_ms) * 0.05;
                if let Some(done) = timer.take() {
                    done.delete();
                }
            }
            let measuring = if timer.is_none() {
                Some(Timer::start(painter.gl())?)
            } else {
                None
            };
            if let Some(renderer) = renderer {
                renderer.draw(painter, &layers, output.pixels_per_point);
            }
            if let Some(started) = measuring {
                started.stop();
                timer = Some(started);
            }
            Ok::<(), String>(())
        })??;
        self.timer = timer;
        self.card_ms = card_ms;
        let took = started.elapsed().as_secs_f32() * 1000.0;
        self.processor_ms += (took - self.processor_ms) * 0.05;
        let between = (started - self.last_frame).as_secs_f32();
        self.last_frame = started;
        if between > 0.0 {
            self.rate += (1.0 / between - self.rate) * 0.05;
        }
        Ok(())
    }

    fn draw_ui(&mut self, mut contents: impl FnMut(&mut egui::Ui)) -> Result<(), String> {
        let raw = self.input.take_egui_input(&self.window);
        let mut output = self.egui.run_ui(raw, |ui| contents(ui));
        self.input
            .handle_platform_output(&self.window, output.platform_output);
        let points = output.pixels_per_point;
        let primitives = self.egui.tessellate(output.shapes, points);
        let size = self.window.inner_size();
        let size = [size.width.max(1), size.height.max(1)];
        self.with_gl(|painter, _| {
            painter.clear(size, [0.0, 0.0, 0.0, 1.0]);
            painter.paint_and_update_textures(
                size,
                points,
                &primitives,
                &mut output.textures_delta,
            );
        })
    }

    /// Drags the window with the left button, itself where no window manager would.
    fn drag_with(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer = *position;
                let (Some(grab), Ok(at)) = (self.grab, self.window.outer_position()) else {
                    return;
                };
                self.window.set_outer_position(PhysicalPosition::new(
                    at.x + (position.x - grab.x) as i32,
                    at.y + (position.y - grab.y) as i32,
                ));
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                let pressed = *state == ElementState::Pressed;
                if self.unmanaged && cfg!(target_os = "linux") {
                    self.grab = pressed.then_some(self.pointer);
                } else if pressed && let Err(error) = self.window.drag_window() {
                    eprintln!("the window could not be dragged: {error}");
                }
            }
            _ => {}
        }
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        if let Some(context) = self.context.take()
            && let Ok(current) = context.make_current(&self.surface)
        {
            if let Some(renderer) = self.renderer.take() {
                renderer.destroy();
            }
            if let Some(timer) = self.timer.take() {
                timer.delete();
            }
            self.painter.destroy();
            // WHY: the context goes next, so one that cannot be let go changes nothing.
            let _ = current.make_not_current();
        }
    }
}

/// Hands egui's new font pictures to the painter, which must be done before anything is painted.
fn take_textures(painter: &mut Painter, textures: &mut egui::TexturesDelta) {
    painter.paint_and_update_textures([1, 1], 1.0, &[], textures);
}

fn describe(gl: &glow::Context, config: &Config) -> String {
    use glow::HasContext as _;
    // SAFETY: the context is current: `Pane::open` has just made it.
    let (card, version) = unsafe {
        (
            gl.get_parameter_string(glow::RENDERER),
            gl.get_parameter_string(glow::VERSION),
        )
    };
    let transparent = is_transparent(config);
    format!("{card}\nOpenGL {version}\nSee-through window: {transparent}")
}

#[cfg(target_os = "linux")]
fn platform_attributes(attributes: WindowAttributes, unmanaged: bool) -> WindowAttributes {
    use winit::platform::x11::WindowAttributesExtX11 as _;
    attributes.with_override_redirect(unmanaged)
}

#[cfg(windows)]
fn platform_attributes(attributes: WindowAttributes, _: bool) -> WindowAttributes {
    use winit::platform::windows::{CornerPreference, WindowAttributesExtWindows as _};
    if attributes.decorations {
        return attributes;
    }
    attributes
        .with_undecorated_shadow(false)
        .with_border_color(None)
        .with_corner_preference(CornerPreference::DoNotRound)
}

fn pick_config(configs: Box<dyn Iterator<Item = Config> + '_>) -> Config {
    let configs: Vec<Config> = configs.collect();
    let best = configs.iter().find(|config| is_transparent(config));
    best.or(configs.first())
        .cloned()
        .expect("OpenGL offers at least one configuration")
}

fn is_transparent(config: &Config) -> bool {
    config.supports_transparency().unwrap_or(false) && config.alpha_size() >= 8
}

type GlParts = (
    Surface<WindowSurface>,
    PossiblyCurrentContext,
    glow::Context,
);

/// As `create_gl` in the app's `own_window.rs`.
fn create_gl(window: &Window, config: &Config) -> Result<GlParts, String> {
    let display = config.display();
    let handle = window
        .window_handle()
        .map_err(|error| error.to_string())?
        .as_raw();
    let desktop = ContextAttributesBuilder::new().build(Some(handle));
    let gles = ContextAttributesBuilder::new()
        .with_context_api(ContextApi::Gles(None))
        .build(Some(handle));
    // SAFETY: the handle is of `window`, which outlives the context (see `Pane`).
    let context = unsafe { display.create_context(config, &desktop) }
        // SAFETY: as above.
        .or_else(|_| unsafe { display.create_context(config, &gles) })
        .map_err(|error| format!("no OpenGL context: {error}"))?;
    let attributes = window
        .build_surface_attributes(Default::default())
        .map_err(|error| error.to_string())?;
    // SAFETY: the surface is made for `window`, which outlives it.
    let surface = unsafe { display.create_window_surface(config, &attributes) }
        .map_err(|error| format!("no OpenGL surface: {error}"))?;
    let current = context
        .make_current(&surface)
        .map_err(|error| error.to_string())?;
    // SAFETY: the context is current on this thread and `display` lives through the call.
    let gl =
        unsafe { glow::Context::from_loader_function_cstr(|name| display.get_proc_address(name)) };
    Ok((surface, current, gl))
}

fn not_current(context: PossiblyCurrentContext) -> Result<NotCurrentContext, String> {
    context
        .make_not_current()
        .map_err(|error| error.to_string())
}
