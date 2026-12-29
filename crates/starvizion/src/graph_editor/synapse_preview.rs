//! The preview of a Synapse's editor (Refactor 25a): what that Synapse gives now, evaluated and
//! painted by the code of the Vizlet's window, in a window of the size set here. It runs apart from
//! the Vizlet, so it also shows a Synapse of a Vizlet that is off, or one that no layer shows.

use std::sync::mpsc::{self, Receiver, TryRecvError};

use eframe::egui::{
    self, Button, ColorImage, Id, Rect, Sense, StrokeKind, TextureHandle, TextureOptions, Ui,
    UiBuilder, Vec2, vec2,
};
use starvizion_model::{Library, NodeId, Vizlet, WindowSize};

use super::engram_editor::{Fitted, MARGIN, MOST_ENLARGED, centre_cross, paint_part, say_scale};
use crate::fonts::SystemFonts;
use crate::number_box::{self, Numbers};
use crate::off_screen::{self, OffScreen};
use crate::runtime::Runtime;
use crate::synapse_step::Readings;
use crate::theme;
use crate::vizlet_picture::{self, Picture};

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
    softened: Softened,
}

/// The picture with its soft effects, which `off_screen.rs` draws: here a little later than it is asked for.
#[derive(Default)]
pub(super) struct Softened {
    /// `None` if there is nothing to draw it with.
    off_screen: Option<OffScreen>,
    /// What was asked for last.
    asked: Option<Asked>,
    /// Gives the image of that; `None` once it is here. The next one is asked for only then, so they never
    /// queue up.
    coming: Option<Receiver<Option<ColorImage>>>,
    /// The last one that came, until a picture has no soft effects.
    image: Option<TextureHandle>,
    /// One could not be drawn, so none is asked for any more.
    failed: bool,
}

#[derive(PartialEq)]
struct Asked {
    picture: Picture,
    view: off_screen::View,
    /// Whether the installed fonts were found: before that a Text is in the bundled one.
    fonts_found: bool,
}

impl Softened {
    pub(super) fn new(off_screen: Option<OffScreen>) -> Softened {
        Softened {
            off_screen,
            ..Softened::default()
        }
    }

    /// The newest image there is of `picture`, which has soft effects, and has the next one drawn if that is
    /// of something else.
    pub(super) fn image(
        &mut self,
        context: &egui::Context,
        picture: &Picture,
        view: off_screen::View,
        fonts_found: bool,
    ) -> Option<&TextureHandle> {
        self.take_in(context);
        let same = |asked: &Asked| {
            asked.picture == *picture && asked.view == view && asked.fonts_found == fonts_found
        };
        if self.can_draw() && self.coming.is_none() && !self.asked.as_ref().is_some_and(same) {
            self.ask(context, picture, view, fonts_found);
        }
        self.image.as_ref()
    }

    pub(super) fn can_draw(&self) -> bool {
        self.off_screen.is_some() && !self.failed
    }

    /// Takes in the image asked for, if it has come.
    fn take_in(&mut self, context: &egui::Context) {
        let Some(coming) = &self.coming else {
            return;
        };
        let image = match coming.try_recv() {
            Ok(image) => image,
            Err(TryRecvError::Empty) => return,
            // WHY: the thread has ended without drawing it.
            Err(TryRecvError::Disconnected) => None,
        };
        self.coming = None;
        let Some(image) = image else {
            self.failed = true;
            self.image = None;
            return;
        };
        match &mut self.image {
            Some(texture) => texture.set(image, TextureOptions::LINEAR),
            None => {
                let texture = context.load_texture("preview", image, TextureOptions::LINEAR);
                self.image = Some(texture);
            }
        }
    }

    fn ask(
        &mut self,
        context: &egui::Context,
        picture: &Picture,
        view: off_screen::View,
        fonts_found: bool,
    ) {
        let Some(off_screen) = &self.off_screen else {
            return;
        };
        let (give, coming) = mpsc::channel();
        let context = context.clone();
        let then = move |image| {
            // WHY: a preview closed meanwhile takes no image.
            if give.send(image).is_ok() {
                context.request_repaint();
            }
        };
        off_screen.draw(picture.clone(), view, Box::new(then));
        self.coming = Some(coming);
        self.asked = Some(Asked {
            picture: picture.clone(),
            view,
            fonts_found,
        });
    }

    /// The picture has no soft effects now: what is here is of an earlier one.
    fn clear(&mut self) {
        self.asked = None;
        self.coming = None;
        self.image = None;
    }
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
/// What the preview says of a picture whose soft effects it cannot show.
const LEFT_OUT: &str =
    "Glows, blur and soft edges cannot be drawn here, only in the Vizlet's window";
/// How much of its size Close up keeps from one frame to the next as the drawing gets smaller.
const SHRINKS: f32 = 0.98;

impl Preview {
    /// One whose soft effects `off_screen` draws.
    pub fn new(off_screen: Option<OffScreen>) -> Preview {
        Preview {
            softened: Softened::new(off_screen),
            ..Preview::default()
        }
    }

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
        let mut left_out = false;
        if let Some(picture) = self.runtime.picture(vizlet) {
            let mut image = None;
            if picture.soft.is_empty() {
                self.softened.clear();
            } else {
                let context = ui.ctx();
                let view = view_of(context.pixels_per_point(), shown, fitted);
                let fonts_found = fonts.families().is_some();
                image = (self.softened).image(context, picture, view, fonts_found);
            }
            // WHY: with an image it is laid out all the same, only not seen: whether a line goes by, and that
            // a font is still looked for, is found out here.
            let onto = (id.with("picture"), image.is_none());
            let goes_by = paint_part(ui, onto, (picture, shown), fitted, fonts);
            if let Some(image) = image {
                paint_image(ui, image, fitted.on_screen);
            }
            left_out = !picture.soft.is_empty() && !self.softened.can_draw();
            self.runtime.lines_go_by(vizlet, goes_by);
        }
        say_scale(ui, area, fitted.scale);
        if left_out {
            let at = area.left_bottom() + vec2(6.0, -4.0);
            let (font, colour) = (
                egui::TextStyle::Small.resolve(ui.style()),
                ui.visuals().weak_text_color(),
            );
            let words = LEFT_OUT;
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

/// The part `shown` of a picture, as large as `fitted` puts it on a screen of so many pixels to a point.
fn view_of(pixels_per_point: f32, shown: Rect, fitted: Fitted) -> off_screen::View {
    let size = fitted.on_screen.size() * pixels_per_point;
    // WHY: casting a float to u32 cuts it to 0 or more; an image has a pixel at least.
    let size = [size.x, size.y].map(|side| (side.ceil() as u32).max(1));
    off_screen::View {
        size,
        pixels_per_point,
        shown,
        enlarged: fitted.scale,
    }
}

/// Paints `image` where the picture it is of would be, a pixel of it on one of the screen.
fn paint_image(ui: &Ui, image: &TextureHandle, on_screen: Rect) {
    let pixels_per_point = ui.ctx().pixels_per_point();
    let corner = (on_screen.min.to_vec2() * pixels_per_point).round() / pixels_per_point;
    let rect = Rect::from_min_size(corner.to_pos2(), image.size_vec2() / pixels_per_point);
    let whole = Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
    let painter = ui
        .painter()
        .with_clip_rect(on_screen.intersect(ui.clip_rect()));
    painter.image(image.id(), rect, whole, egui::Color32::WHITE);
}

/// The id of the box of the side `name`, W or H, in the editor `editor`.
pub fn side_id(editor: Id, name: &str) -> Id {
    editor.with(("side", name))
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Color32, Context, Pos2, RawInput};

    use super::*;
    use crate::off_screen::tests::{Asked as ToDraw, glowing, stand_in};

    const VIEW: off_screen::View = off_screen::View {
        size: [20, 10],
        pixels_per_point: 1.0,
        shown: Rect::from_min_max(Pos2::ZERO, egui::pos2(20.0, 10.0)),
        enlarged: 1.0,
    };

    fn softened() -> (Softened, ToDraw) {
        let (off_screen, to_draw) = stand_in();
        let softened = Softened {
            off_screen: Some(off_screen),
            ..Softened::default()
        };
        (softened, to_draw)
    }

    fn image() -> Option<ColorImage> {
        Some(ColorImage::filled([20, 10], Color32::RED))
    }

    #[test]
    fn a_picture_that_does_not_change_is_drawn_once() {
        let (mut softened, to_draw) = softened();
        let (context, picture) = (Context::default(), glowing());
        assert!(softened.image(&context, &picture, VIEW, true).is_none());
        let (_, _, then) = to_draw.next().expect("it is asked for");
        then(image());
        for _ in 0..3 {
            assert!(softened.image(&context, &picture, VIEW, true).is_some());
            assert!(to_draw.next().is_none());
        }
        // The fonts were found, so a Text may look different.
        softened.image(&context, &picture, VIEW, false);
        assert!(to_draw.next().is_some());
    }

    #[test]
    fn only_the_newest_picture_is_drawn_after_the_one_being_drawn() {
        let (mut softened, to_draw) = softened();
        let context = Context::default();
        let mut picture = glowing();
        softened.image(&context, &picture, VIEW, true);
        let (_, _, then) = to_draw.next().unwrap();
        for opacity in [0.9, 0.8, 0.7] {
            picture.layers[0].opacity = opacity;
            softened.image(&context, &picture, VIEW, true);
            assert!(to_draw.next().is_none(), "one at a time");
        }
        then(image());
        assert!(softened.image(&context, &picture, VIEW, true).is_some());
        assert_eq!(to_draw.next().unwrap().0, picture);

        softened.clear();
        assert!(softened.image(&context, &picture, VIEW, true).is_none());
    }

    #[test]
    fn a_picture_that_cannot_be_drawn_is_not_asked_for_again() {
        let (context, picture) = (Context::default(), glowing());
        for thread_ended in [false, true] {
            let (mut softened, to_draw) = softened();
            softened.image(&context, &picture, VIEW, true);
            let (_, _, then) = to_draw.next().unwrap();
            if thread_ended {
                drop(then);
            } else {
                then(None);
            }
            assert!(softened.image(&context, &picture, VIEW, true).is_none());
            assert!(!softened.can_draw());
            assert!(to_draw.next().is_none());
        }
        assert!(!Softened::default().can_draw());
    }

    #[test]
    fn a_long_line_goes_by_also_when_an_image_shows_in_its_place() {
        use starvizion_render::{Letters, Primitive, TextFont};
        let mut picture = glowing();
        picture.layers[0].primitive = Primitive::Text {
            anchor: Pos2::new(10.0, 5.0),
            alignment: egui::Align2::CENTER_CENTER,
            content: "far too long for such a narrow box".to_owned(),
            size: 10.0,
            font: TextFont::default(),
            letters: Letters {
                scroll: Some(starvizion_render::LineScroll {
                    left: 0.0,
                    right: 20.0,
                    room: 20.0,
                    distance: 10.0,
                }),
                ..Letters::default()
            },
            wrap: f32::INFINITY,
        };
        let fonts = SystemFonts::none();
        let into = VIEW.shown;
        for seen in [true, false] {
            let mut goes_by = false;
            let context = Context::default();
            let mut output = context.run_ui(RawInput::default(), |ui| {
                let fitted = Fitted::of(into.size(), into, 1.0);
                goes_by = paint_part(
                    ui,
                    (Id::unique("part"), seen),
                    (&picture, into),
                    fitted,
                    &fonts,
                );
            });
            output.textures_delta.clear();
            assert!(goes_by, "seen: {seen}");
            let nothing = |shape: &egui::epaint::ClippedShape| shape.shape == egui::Shape::Noop;
            assert_eq!(output.shapes.iter().all(nothing), !seen);
        }
    }
}
