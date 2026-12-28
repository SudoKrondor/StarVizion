//! The preview of a Synapse's editor (Refactor 25a): what that Synapse gives now, evaluated and
//! painted by the code of the Vizlet's window, in a window of the size set here. It runs apart from
//! the Vizlet, so it also shows a Synapse of a Vizlet that is off, or one that no layer shows.

use eframe::egui::{self, Button, Id, Rect, Sense, StrokeKind, Ui, UiBuilder, Vec2, vec2};
use starvizion_model::{Library, NodeId, Vizlet, WindowSize};

use super::engram_editor::{Fitted, MARGIN, MOST_ENLARGED, centre_cross, paint_part, say_scale};
use crate::fonts::SystemFonts;
use crate::number_box::{self, Numbers};
use crate::runtime::Runtime;
use crate::synapse_step::Readings;
use crate::{theme, vizlet_picture};

/// The preview of one Synapse.
#[derive(Default)]
pub struct Preview {
    /// It has a `Runtime` of its own, so `smooth()` and the effects here do not touch the window's.
    runtime: Runtime,
    /// The Vizlet as it is previewed, its window as large as set here.
    vizlet: Option<Vizlet>,
    /// What that was made from.
    made_from: Option<MadeFrom>,
    /// The size set here; `None` while it is the Vizlet's own.
    size: Option<WindowSize>,
    view: View,
    /// How much of the window Close up showed last.
    close_up: Vec2,
}

/// The Vizlet is previewed again when one of these changes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct MadeFrom {
    /// Of the library ([`Runtime::revision`]).
    revision: u64,
    node: NodeId,
    size: WindowSize,
}

/// What the preview shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum View {
    /// The whole window, what goes over its edge cut off.
    #[default]
    Window,
    /// Only the drawing, wherever it is in the window.
    CloseUp,
}

/// The sizes the W and H boxes take, as in the mockup.
const SIDES: std::ops::RangeInclusive<f64> = 40.0..=4000.0;
/// The room around the drawing in Close up: this many times as large, and this much more, as in the
/// mockup.
const AROUND: f32 = 1.25;
const AROUND_MORE: f32 = 30.0;
/// How much of its size Close up keeps from one frame to the next as the drawing gets smaller.
const SHRINKS: f32 = 0.98;

impl Preview {
    /// Brings it up to date with the Synapse at `node` of `vizlet`, and asks for the next frame if it
    /// moves by itself. `shown` is the `Runtime` of the shown Vizlets, which knows when the library
    /// changes. Returns how many Synapses were evaluated.
    pub fn update(
        &mut self,
        context: &egui::Context,
        (vizlet, node): (&Vizlet, NodeId),
        library: &Library,
        (shown, readings): (&Runtime, Readings),
    ) -> u32 {
        let made_from = MadeFrom {
            revision: shown.revision(),
            node,
            size: self.size(vizlet.window.size),
        };
        if self.made_from != Some(made_from) {
            self.made_from = Some(made_from);
            self.runtime.library_changed();
            self.vizlet = None;
        }
        let previewed = self.vizlet.get_or_insert_with(|| {
            let mut previewed = vizlet.clone();
            previewed.window.size = made_from.size;
            // WHY: a capture window's solid colour is for OBS to take out.
            previewed.window.capture_window = false;
            previewed
        });
        let now = context.input(|input| input.time);
        // WHY: egui may run the pass again; a second tick would hide a `rising()` from this frame.
        let tick = context.current_pass_index() == 0;
        let on = (&*previewed, node);
        let evaluated = self.runtime.preview(on, library, readings, now, tick);
        if self.runtime.ticks(readings.plugins) {
            context.request_repaint();
        }
        evaluated
    }

    pub fn runtime(&self) -> &Runtime {
        &self.runtime
    }

    /// For Try it, which plays and hides what is previewed.
    pub fn runtime_mut(&mut self) -> &mut Runtime {
        &mut self.runtime
    }

    /// Runs the preview from the start, as when its tab was opened.
    pub fn start_again(&mut self) {
        self.runtime = Runtime::default();
        self.made_from = None;
    }

    /// The size of the window previewed; `own` is the Vizlet's.
    pub fn size(&self, own: WindowSize) -> WindowSize {
        self.size.unwrap_or(own)
    }

    /// PREVIEW, with its views and its size, then the picture. `own` is the Vizlet's size.
    pub fn show(&mut self, ui: &mut Ui, id: Id, own: WindowSize, fonts: &SystemFonts) {
        ui.horizontal_wrapped(|ui| {
            ui.strong("PREVIEW");
            for (view, name) in [
                (View::Window, "In the Vizlet window"),
                (View::CloseUp, "Close up"),
            ] {
                let button = Button::new(name).small().selected(self.view == view);
                if ui.add(button).clicked() {
                    self.view = view;
                    self.close_up = Vec2::ZERO;
                }
            }
            self.size_boxes(ui, id, own);
        });
        let (area, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let mut inside = ui.new_child(UiBuilder::new().max_rect(area));
        inside.set_clip_rect(area.intersect(ui.clip_rect()));
        self.picture(&inside, id, area, fonts);
    }

    /// W and H of the window previewed. They are not the Vizlet's and are not saved.
    fn size_boxes(&mut self, ui: &mut Ui, id: Id, own: WindowSize) {
        let size = self.size(own);
        let mut sides = [f64::from(size.width()), f64::from(size.height())];
        let numbers = Numbers {
            whole: true,
            ..Numbers::within(SIDES)
        };
        let mut changed = false;
        for (side, name) in sides.iter_mut().zip(["W", "H"]) {
            ui.label(name);
            let (response, typed) = number_box::show(ui, side_id(id, name), side, &numbers, None);
            response.on_hover_text("The size of the window here only. The Vizlet keeps its own.");
            changed |= typed;
        }
        if !changed {
            return;
        }
        let [width, height] = sides.map(|side| side as f32);
        if let Ok(size) = WindowSize::new(width, height) {
            // WHY: back at the Vizlet's own size it follows that again.
            self.size = (size != own).then_some(size);
            ui.ctx().request_repaint();
        }
    }

    fn picture(&mut self, ui: &Ui, id: Id, area: Rect, fonts: &SystemFonts) {
        let Some(vizlet) = &self.vizlet else {
            return;
        };
        let (vizlet, size) = (vizlet.id(), vizlet.window.size);
        let window = Rect::from_min_size(egui::Pos2::ZERO, vec2(size.width(), size.height()));
        let into = area.shrink(MARGIN);
        let (shown, fitted) = match self.view {
            View::Window => {
                let fitted = Fitted::of(window.size(), into, MOST_ENLARGED);
                let edge = ui.visuals().widgets.noninteractive.bg_stroke;
                let back = theme::POSTER.back;
                (ui.painter()).rect(fitted.on_screen, 0.0, back, edge, StrokeKind::Outside);
                centre_cross(ui, fitted.on_screen.center());
                (window, fitted)
            }
            View::CloseUp => {
                let drawn = vizlet_picture::extent(self.runtime.drawn(vizlet), size);
                self.close_up(ui.ctx(), drawn.unwrap_or(window), area)
            }
        };
        let mut soft = false;
        if let Some(picture) = self.runtime.picture(vizlet) {
            let goes_by = paint_part(ui, id.with("picture"), (picture, shown), fitted, fonts);
            soft = !picture.soft.is_empty();
            self.runtime.lines_go_by(vizlet, goes_by);
        }
        say_scale(ui, area, fitted.scale);
        if soft {
            // WHY: they are drawn by the Vizlet's own window; this one gets them in Refactor 18c.
            let at = area.left_bottom() + vec2(6.0, -4.0);
            let (font, colour) = (
                egui::TextStyle::Small.resolve(ui.style()),
                ui.visuals().weak_text_color(),
            );
            let words = "Glows, blur and soft edges show in the Vizlet's window, not here yet";
            (ui.painter()).text(at, egui::Align2::LEFT_BOTTOM, words, font, colour);
        }
    }

    /// The part of the window around `drawn` that fills `area`, and where it goes: `area`. It gets
    /// larger at once and smaller slowly, so it does not jump as words change (as in the mockup).
    fn close_up(&mut self, context: &egui::Context, drawn: Rect, area: Rect) -> (Rect, Fitted) {
        let needed = drawn.size() * AROUND + Vec2::splat(AROUND_MORE);
        self.close_up = needed.max(self.close_up * SHRINKS);
        if self.close_up != needed {
            context.request_repaint();
        }
        let scale = Fitted::of(self.close_up, area, MOST_ENLARGED).scale;
        let fitted = Fitted {
            scale,
            on_screen: area,
        };
        let shown = area.size() / scale.max(f32::EPSILON);
        (Rect::from_center_size(drawn.center(), shown), fitted)
    }
}

/// The id of the box of the side `name`, W or H, in the editor `editor`.
pub fn side_id(editor: Id, name: &str) -> Id {
    editor.with(("side", name))
}
