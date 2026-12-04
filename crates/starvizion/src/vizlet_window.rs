//! The proof-of-concept Vizlet's own window: an egui viewport, frameless, transparent, always on
//! top, without OS resize handles, moved by dragging it with the left button
//! (`docs/vizlet-and-node-system.md`, The Vizlet; D18, D21). It is redrawn only when the layer it
//! shows changed.
//!
//! The window draws on its own schedule (a deferred viewport), so the main window hands it the
//! layer through shared state: the main window owns what is drawn, the window only reads it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use eframe::egui::{
    self, PointerButton, Sense, Ui, Vec2, ViewportBuilder, ViewportCommand, ViewportId, WindowLevel,
};
use starvizion_render::Layer;

pub struct VizletWindow {
    /// Shown or not; the Vizlet Window tab's switch.
    pub open: bool,
    /// Its size in egui points: what the window variables `width` and `height` read.
    pub size: Vec2,
    /// What the window last drew, which the main window compares against.
    published: Option<Layer>,
    shared: Arc<Shared>,
}

/// What the window callback reads. It never holds the lock while it draws.
#[derive(Default)]
struct Shared {
    layer: Mutex<Option<Layer>>,
    /// Set when the OS asks the window to close (Alt+F4); the main window then turns it off.
    close_requested: AtomicBool,
}

pub const DEFAULT_SIZE: Vec2 = Vec2::new(300.0, 300.0);

impl Default for VizletWindow {
    fn default() -> VizletWindow {
        VizletWindow {
            open: true,
            size: DEFAULT_SIZE,
            published: None,
            shared: Arc::default(),
        }
    }
}

impl VizletWindow {
    /// Hands the window `layer`, and asks it to redraw only if that differs from what it shows.
    pub fn publish(&mut self, context: &egui::Context, layer: Option<Layer>) {
        if layer == self.published {
            return;
        }
        *self
            .shared
            .layer
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = layer.clone();
        self.published = layer;
        context.request_repaint_of(viewport_id());
    }

    /// Keeps the window open while `open` is set. Called on every pass of the main window, as
    /// egui closes a viewport that is not shown.
    pub fn show(&mut self, context: &egui::Context) {
        if self.shared.close_requested.swap(false, Ordering::Relaxed) {
            self.open = false;
        }
        if !self.open {
            return;
        }
        let builder = ViewportBuilder::default()
            .with_title("Vizlet")
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_inner_size(self.size);
        let shared = Arc::clone(&self.shared);
        context.show_viewport_deferred(viewport_id(), builder, move |ui, _| draw(ui, &shared));
    }
}

fn viewport_id() -> ViewportId {
    ViewportId::from_hash_of("starvizion_poc_vizlet")
}

fn draw(ui: &mut Ui, shared: &Shared) {
    if ui.input(|input| input.viewport().close_requested()) {
        shared.close_requested.store(true, Ordering::Relaxed);
        ui.ctx().request_repaint_of(ViewportId::ROOT);
    }
    let whole_window = ui.max_rect();
    let response = ui.interact(whole_window, ui.scope_id().with("drag"), Sense::drag());
    if response.drag_started_by(PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    let layer = shared
        .layer
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    if let Some(layer) = layer {
        starvizion_render::paint(ui.painter(), &layer);
    }
}
