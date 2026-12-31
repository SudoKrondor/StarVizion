//! The preview of a Synapse's editor (Refactor 25a): what that Synapse gives now, evaluated and
//! painted by the code of the Vizlet's window, in a window of the size set here. It runs apart from
//! the Vizlet, so it also shows a Synapse of a Vizlet that is off, or one that no layer shows.
//! Place buttons (D101) shows the rest of the Vizlet behind it; what is dragged there is in `place_buttons.rs`.

use std::sync::mpsc::{self, Receiver, TryRecvError};

use eframe::egui::{
    self, Button, ColorImage, Id, LayerId, Painter, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, TextureHandle, TextureOptions, Ui, UiBuilder, Vec2, vec2,
};
use starvizion_model::{Library, NodeId, NodeKind, Vizlet, WindowSize, Wire};

use super::buttons_tab::{self, Asked, ButtonsTab};
use super::engram_editor::{Fitted, MARGIN, MOST_ENLARGED, centre_cross, paint_part, say_scale};
use super::place_buttons::{self, Placing};
use super::synapse_at;
use crate::fonts::SystemFonts;
use crate::many_buttons;
use crate::number_box::{self, Numbers};
use crate::off_screen::{self, OffScreen};
use crate::runtime::{Draws, Runtime};
use crate::synapse_step::Readings;
use crate::theme;
use crate::vizlet_picture::{self, Picture};

/// The preview of one Synapse.
#[derive(Default)]
pub struct Preview {
    /// What the Synapse draws.
    drawing: Run,
    /// The rest of the Vizlet, behind the buttons while they are placed.
    behind: Run,
    placing: Placing,
    /// The size set here; `None` while it is the Vizlet's own.
    size: Option<WindowSize>,
    view: View,
    /// How much of the window Close up showed last.
    close_up: Vec2,
}

/// A Vizlet run for the preview.
#[derive(Default)]
pub(super) struct Run {
    /// It has a `Runtime` of its own, so `smooth()` and the effects here do not touch the window's.
    runtime: Runtime,
    /// The Vizlet as it is previewed.
    vizlet: Option<Vizlet>,
    /// What that was made from.
    made_from: Option<MadeFrom>,
    softened: Softened,
}

/// The picture with its soft effects, which `off_screen.rs` draws: here a little later than it is asked for.
#[derive(Default)]
pub(super) struct Softened {
    /// `None` if there is nothing to draw it with.
    off_screen: Option<OffScreen>,
    /// What was asked for last.
    asked: Option<AskedFor>,
    /// Gives the image of that; `None` once it is here. The next one is asked for only then, so they never
    /// queue up.
    coming: Option<Receiver<Option<ColorImage>>>,
    /// The last one that came, until a picture has no soft effects.
    image: Option<TextureHandle>,
    /// One could not be drawn, so none is asked for any more.
    failed: bool,
}

#[derive(PartialEq)]
struct AskedFor {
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
        let same = |asked: &AskedFor| {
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
        self.asked = Some(AskedFor {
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
pub(super) struct MadeFrom {
    /// Of the library ([`Runtime::revision`]).
    pub(super) revision: u64,
    /// Which of its drawings are shown.
    pub(super) draws: Draws,
    pub(super) size: WindowSize,
}

/// What the preview shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum View {
    /// The whole window, what goes over its edge cut off.
    #[default]
    Window,
    /// Only the drawing, wherever it is in the window.
    CloseUp,
    /// The whole Vizlet, on which the buttons are dragged to their places (D101).
    Place,
}

/// What stands before W and H.
pub(crate) const TRY_A_SIZE: &str = "Try a Vizlet of";
/// The sizes the W and H boxes take, as in the mockup.
const SIDES: std::ops::RangeInclusive<f64> = 40.0..=4000.0;
/// The room around the drawing in Close up: this many times as large, and this much more, as in the
/// mockup.
const AROUND: f32 = 1.25;
const AROUND_MORE: f32 = 30.0;
/// What the preview says of a picture whose soft effects it cannot show.
const LEFT_OUT: &str =
    "Glows, blur, soft edges and blend modes cannot be drawn here, only in the Vizlet's window";
/// What it says while the buttons are placed and another Synapse takes the drawing on.
const CHANGED_LATER: &str =
    "A Synapse after this one may move or change the buttons, which does not show here";
/// How much of what is behind the buttons is covered while they are placed.
const DIMMED: f32 = 0.6;
/// What Place buttons paints on, the lowest first: the image of a picture with soft effects, or that picture.
// WHY: a picture is on a layer of its own above all that its `Ui` paints, so the rest needs one too. egui keeps them in
// the order they are first made in, so all are made before any is painted on.
const LAYERS: [&str; 6] = [
    "behind image",
    "behind",
    "dim",
    "buttons image",
    "buttons",
    "markers",
];
/// How much of its size Close up keeps from one frame to the next as the drawing gets smaller.
const SHRINKS: f32 = 0.98;

impl MadeFrom {
    /// `vizlet` in the size it is previewed in.
    pub(super) fn previewed(&self, vizlet: &Vizlet) -> Vizlet {
        let mut previewed = vizlet.clone();
        previewed.window.size = self.size;
        // WHY: a capture window's solid colour is for OBS to take out.
        previewed.window.capture_window = false;
        previewed
    }
}

impl Run {
    pub(super) fn new(off_screen: Option<OffScreen>) -> Run {
        Run {
            softened: Softened::new(off_screen),
            ..Run::default()
        }
    }

    /// Brings it up to date, and asks for the next frame if it moves by itself. `previewed` gives the Vizlet to run,
    /// asked for when what it is `made_from` changes. Returns how many Synapses were evaluated.
    pub(super) fn update(
        &mut self,
        context: &egui::Context,
        made_from: MadeFrom,
        previewed: impl FnOnce() -> Vizlet,
        library: &Library,
        readings: Readings,
    ) -> u32 {
        if self.made_from != Some(made_from) {
            self.made_from = Some(made_from);
            self.runtime.library_changed();
            self.vizlet = None;
        }
        let vizlet = &*self.vizlet.get_or_insert_with(previewed);
        let now = context.input(|input| input.time);
        // WHY: egui may run the pass again; a second tick would hide a `rising()` from this frame.
        let tick = context.current_pass_index() == 0;
        let of = (vizlet, made_from.draws);
        let evaluated = (self.runtime).preview_of(of, library, readings, now, tick);
        if self.runtime.ticks(readings.plugins) {
            context.request_repaint();
        }
        evaluated
    }

    /// Runs it from the start again.
    fn start_again(&mut self) {
        self.runtime = Runtime::default();
        self.made_from = None;
    }

    /// Paints the part `shown` of its picture where `fitted` puts it, known by `id`; `image_on` is where the image of
    /// one with soft effects goes. Returns whether those are left out, as they cannot be drawn.
    fn paint(
        &mut self,
        ui: &Ui,
        (id, image_on): (Id, &Painter),
        (shown, fitted): (Rect, Fitted),
        fonts: &SystemFonts,
    ) -> bool {
        let Some(vizlet) = self.vizlet.as_ref().map(Vizlet::id) else {
            return false;
        };
        let Some(picture) = self.runtime.picture(vizlet) else {
            return false;
        };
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
        let onto = (id, image.is_none());
        let goes_by = paint_part(ui, onto, (picture, shown), fitted, fonts);
        if let Some(image) = image {
            paint_image(image_on, image, fitted.on_screen);
        }
        let left_out = !picture.soft.is_empty() && !self.softened.can_draw();
        self.runtime.lines_go_by(vizlet, goes_by);
        left_out
    }

    /// Whether there is anything to draw the image of a picture with, as [`Run::paint_as_image`] needs.
    pub(super) fn can_draw_image(&self) -> bool {
        self.softened.can_draw()
    }

    /// Paints all of its picture on the layer of `ui` where `fitted` puts it, known by `id`, `zoom` times as large as
    /// `ui` has it. While `is_live`, a new image of it is drawn whenever it changes.
    ///
    /// WHY: always as an image. On the graph, a layer of its own would lie over the nodes in front.
    pub(super) fn paint_as_image(
        &mut self,
        ui: &Ui,
        (id, is_live): (Id, bool),
        (fitted, zoom): (Fitted, f32),
        fonts: &SystemFonts,
    ) {
        if is_live
            && let Some((vizlet, size)) = (self.vizlet.as_ref()).map(|v| (v.id(), v.window.size))
            && let Some(picture) = self.runtime.picture(vizlet)
        {
            let context = ui.ctx();
            let view = view_of(context.pixels_per_point() * zoom, whole(size), fitted);
            let fonts_found = fonts.families().is_some();
            (self.softened).image(context, picture, view, fonts_found);
            // WHY: laid out but not seen, as in `paint`.
            let goes_by = paint_part(ui, (id, false), (picture, whole(size)), fitted, fonts);
            self.runtime.lines_go_by(vizlet, goes_by);
        }
        if let Some(image) = &self.softened.image {
            let uv = Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
            (ui.painter()).image(image.id(), fitted.on_screen, uv, egui::Color32::WHITE);
        }
    }
}

impl Preview {
    /// One whose soft effects `off_screen` draws.
    pub fn new(off_screen: Option<OffScreen>) -> Preview {
        Preview {
            drawing: Run::new(off_screen.clone()),
            behind: Run::new(off_screen),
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
        let has_buttons = || {
            let synapse = synapse_at(&vizlet.graph, library, node);
            synapse.is_some_and(many_buttons::is_picking)
        };
        if self.view == View::Place && !has_buttons() {
            self.view = View::Window;
        }
        let made_from = MadeFrom {
            revision: shown.revision(),
            draws: Draws::Synapse(node),
            size: self.size(vizlet.window.size),
        };
        let previewed = || made_from.previewed(vizlet);
        let evaluated = (self.drawing).update(context, made_from, previewed, library, readings);
        if self.view != View::Place {
            self.behind.start_again();
            return evaluated;
        }
        let without_it = || {
            let mut rest = previewed();
            let mut wires = vizlet.graph.wires().to_vec();
            wires.retain(|wire| wire.from.node == node);
            for wire in wires {
                rest.graph.unplug(wire);
            }
            rest.graph.remove_layer(node);
            rest
        };
        let rest = MadeFrom {
            draws: Draws::Layers,
            ..made_from
        };
        evaluated + (self.behind).update(context, rest, without_it, library, readings)
    }

    pub fn runtime(&self) -> &Runtime {
        &self.drawing.runtime
    }

    /// For Try it, which plays and hides what is previewed.
    pub fn runtime_mut(&mut self) -> &mut Runtime {
        &mut self.drawing.runtime
    }

    /// Runs the preview from the start, as when its tab was opened.
    pub fn start_again(&mut self) {
        self.drawing.start_again();
        self.behind.start_again();
    }

    /// The size of the window previewed; `own` is the Vizlet's.
    pub fn size(&self, own: WindowSize) -> WindowSize {
        match self.view {
            // WHY: the places are kept, so they are those in the Vizlet's own window.
            View::Place => own,
            View::Window | View::CloseUp => self.size.unwrap_or(own),
        }
    }

    /// PREVIEW, with its views and its size, then the picture. `own` is the Vizlet's size. `buttons` is there while
    /// the Synapse draws a copy for each of many buttons: BUTTONS, and what it shows. Returns what was asked for by
    /// placing them.
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        id: Id,
        own: WindowSize,
        fonts: &SystemFonts,
        buttons: Option<(&mut ButtonsTab, &buttons_tab::View)>,
    ) -> Option<Asked> {
        ui.horizontal_wrapped(|ui| {
            ui.strong("PREVIEW");
            for (view, name) in [
                (View::Window, "In the Vizlet window"),
                (View::CloseUp, "Close up"),
                (View::Place, "Place buttons"),
            ] {
                if view == View::Place && buttons.is_none() {
                    continue;
                }
                let button = Button::new(name).small().selected(self.view == view);
                if ui.add(button).clicked() {
                    self.view = view;
                    self.close_up = Vec2::ZERO;
                    // WHY: what this view shows is worked out as the next frame starts.
                    ui.ctx().request_repaint();
                }
            }
            let has_a_size = self.view != View::Place;
            ui.add_enabled_ui(has_a_size, |ui| self.size_boxes(ui, id, own));
        });
        let sense = match self.view {
            View::Place => Sense::click_and_drag(),
            View::Window | View::CloseUp => Sense::hover(),
        };
        let (area, response) = ui.allocate_exact_size(ui.available_size(), sense);
        let mut inside = ui.new_child(UiBuilder::new().max_rect(area));
        inside.set_clip_rect(area.intersect(ui.clip_rect()));
        match buttons.filter(|_| self.view == View::Place) {
            Some(buttons) => self.place(&inside, id, &response, fonts, buttons),
            None => {
                self.picture(&inside, id, area, fonts);
                None
            }
        }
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
        // WHY: without words they look like the size of the Synapse (Krondor, 2026-12-30).
        ui.weak(TRY_A_SIZE);
        for (side, name) in sides.iter_mut().zip(["W", "H"]) {
            ui.label(name);
            let (response, typed) = number_box::show(ui, side_id(id, name), side, &numbers, None);
            response
                .on_hover_text("Tries another size of the Vizlet, here only. The Vizlet keeps its own, and so does the Synapse.")
                .on_disabled_hover_text("Buttons are placed in the Vizlet's own size");
            changed |= typed;
        }
        if !changed || !ui.is_enabled() {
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
        let Some(vizlet) = &self.drawing.vizlet else {
            return;
        };
        let (vizlet, size) = (vizlet.id(), vizlet.window.size);
        let window = whole(size);
        let (shown, fitted) = match self.view {
            View::Window | View::Place => (window, window_in(ui, window, area)),
            View::CloseUp => {
                let drawn = vizlet_picture::extent(self.runtime().drawn(vizlet), size);
                self.close_up(ui.ctx(), drawn.unwrap_or(window), area)
            }
        };
        let onto = (id.with("picture"), ui.painter());
        let left_out = (self.drawing).paint(ui, onto, (shown, fitted), fonts);
        self.show_area(ui, id, (shown, fitted));
        say_scale(ui, area, fitted.scale);
        if left_out {
            say_under(ui, area, LEFT_OUT);
        }
    }

    /// A thin dashed line around the part of the Vizlet the Synapse draws in, if that is smaller (D108).
    fn show_area(&self, ui: &Ui, id: Id, (shown, fitted): (Rect, Fitted)) {
        let (Some(vizlet), Some(made_from)) = (&self.drawing.vizlet, self.drawing.made_from) else {
            return;
        };
        let Draws::Synapse(node) = made_from.draws else {
            return;
        };
        let Some(area) = self.runtime().area(vizlet.id(), node) else {
            return;
        };
        if area.is_whole() {
            return;
        }
        let on_screen = |at: Pos2| fitted.on_screen.min + (at - shown.min) * fitted.scale;
        let area = area.in_window();
        let mut corners = [
            area.left_top(),
            area.right_top(),
            area.right_bottom(),
            area.left_bottom(),
            area.left_top(),
        ];
        corners
            .iter_mut()
            .for_each(|corner| *corner = on_screen(*corner));
        let line = Stroke::new(1.0, theme::palette(ui.ctx()).note);
        // WHY: the picture is on a layer of its own above all that `ui` paints.
        let above = sublayer(ui, id.with("area"));
        above.extend(Shape::dashed_line(&corners, line, 4.0, 3.0));
    }

    /// The whole Vizlet, dimmed but for the buttons, which are placed there (D101).
    fn place(
        &mut self,
        ui: &Ui,
        id: Id,
        response: &Response,
        fonts: &SystemFonts,
        (tab, view): (&mut ButtonsTab, &buttons_tab::View),
    ) -> Option<Asked> {
        let vizlet = self.drawing.vizlet.as_ref()?;
        let Draws::Synapse(node) = self.drawing.made_from?.draws else {
            return None;
        };
        let area = response.rect;
        let window = whole(vizlet.window.size);
        let goes_on = |wire: &Wire| {
            let to = || vizlet.graph.node(wire.to.node).map(|node| &node.kind);
            wire.from.node == node && matches!(to(), Some(NodeKind::Synapse(_)))
        };
        let is_changed_later = vizlet.graph.wires().iter().any(goes_on);
        let vizlet = vizlet.id();
        let fitted = window_in(ui, window, area);
        // WHY: a drag goes by where the picture was as it started.
        let fitted = self.placing.held().unwrap_or(fitted);
        let [behind_image, behind, dim, image, buttons, markers_on] = LAYERS.map(|name| {
            let id = layer_id(id, name);
            (id, sublayer(ui, id))
        });
        let onto = (behind.0, &behind_image.1);
        let mut left_out = (self.behind).paint(ui, onto, (window, fitted), fonts);
        let cover = theme::POSTER.back.gamma_multiply(DIMMED);
        dim.1.rect_filled(fitted.on_screen, 0.0, cover);
        let onto = (buttons.0, &image.1);
        left_out |= (self.drawing).paint(ui, onto, (window, fitted), fonts);
        let copies = self.drawing.runtime.copies(vizlet, node);
        let markers = place_buttons::markers(view, copies);
        let on = (id, &markers_on.1);
        let asked = (self.placing).show(ui, on, (response, fitted), &markers, (tab, view));
        say_scale(ui, area, fitted.scale);
        if is_changed_later {
            say_under(ui, area, CHANGED_LATER);
        } else if left_out {
            say_under(ui, area, LEFT_OUT);
        }
        asked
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

/// All of a window of `size`.
fn whole(size: WindowSize) -> Rect {
    Rect::from_min_size(egui::Pos2::ZERO, vec2(size.width(), size.height()))
}

/// The empty `window`, fitted into `area`.
fn window_in(ui: &Ui, window: Rect, area: Rect) -> Fitted {
    let fitted = Fitted::of(window.size(), area.shrink(MARGIN), MOST_ENLARGED);
    let edge = ui.visuals().widgets.noninteractive.bg_stroke;
    let back = theme::POSTER.back;
    (ui.painter()).rect(fitted.on_screen, 0.0, back, edge, StrokeKind::Outside);
    centre_cross(ui, fitted.on_screen.center());
    fitted
}

/// Paints on a layer of its own just above that of `ui`, known by `id`.
fn sublayer(ui: &Ui, id: Id) -> Painter {
    let layer = LayerId::new(ui.layer_id().order, id);
    ui.ctx().set_sublayer(ui.layer_id(), layer);
    ui.painter().clone().with_layer_id(layer)
}

/// The id of the layer called `name`, one of [`LAYERS`], in the editor `editor`.
fn layer_id(editor: Id, name: &str) -> Id {
    editor.with(("placing", name))
}

/// Says `words` at the bottom left of `area`.
fn say_under(ui: &Ui, area: Rect, words: &str) {
    let at = area.left_bottom() + vec2(6.0, -4.0);
    let font = egui::TextStyle::Small.resolve(ui.style());
    let colour = ui.visuals().weak_text_color();
    (ui.painter()).text(at, egui::Align2::LEFT_BOTTOM, words, font, colour);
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
fn paint_image(painter: &Painter, image: &TextureHandle, on_screen: Rect) {
    let pixels_per_point = painter.ctx().pixels_per_point();
    let corner = (on_screen.min.to_vec2() * pixels_per_point).round() / pixels_per_point;
    let rect = Rect::from_min_size(corner.to_pos2(), image.size_vec2() / pixels_per_point);
    let whole = Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
    let painter = painter.with_clip_rect(on_screen.intersect(painter.clip_rect()));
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

    #[test]
    fn behind_the_buttons_is_the_vizlet_without_them_and_it_runs_only_in_that_view() {
        use super::super::buttons_tab::tests::Tab;
        let tab = Tab::new();
        let bench = &tab.pressing.bench;
        let mut vizlet = bench.document.vizlet.clone();
        let library = bench.library.clone();
        let layers = vec![tab.pressing.synapse, tab.pressing.engram];
        vizlet.graph.set_layers(layers, &library).unwrap();
        let readings = Readings {
            signals: &bench.table,
            plugins: crate::plugins::Plugins::none(),
            tried: None,
        };
        let mut preview = Preview::default();
        let context = Context::default();
        let update = |preview: &mut Preview| {
            let mut evaluated = 0;
            let mut output = context.run_ui(RawInput::default(), |ui| {
                let on = (&vizlet, tab.pressing.synapse);
                let run = (&bench.runtime, readings);
                evaluated = preview.update(ui.ctx(), on, &library, run);
            });
            output.textures_delta.clear();
            evaluated
        };
        let layers = |run: &Run| {
            let picture = run.runtime.picture(vizlet.id());
            picture.map(|picture| picture.layers.len())
        };
        assert!(update(&mut preview) > 0);
        assert_eq!(layers(&preview.behind), None, "not asked for yet");
        let drawn = layers(&preview.drawing).unwrap();
        assert!(drawn >= 12);

        preview.view = View::Place;
        update(&mut preview);
        assert_eq!(
            layers(&preview.behind),
            Some(1),
            "the Engram wired straight in"
        );
        assert_eq!(layers(&preview.drawing), Some(drawn));
        assert_eq!(update(&mut preview), 0, "nothing changes, so nothing runs");

        preview.view = View::Window;
        update(&mut preview);
        assert_eq!(layers(&preview.behind), None);
    }

    #[test]
    fn the_buttons_lie_over_what_is_dimmed_and_that_over_the_rest_of_the_vizlet() {
        use super::super::buttons_tab::tests::Tab;
        let mut tab = Tab::new();
        tab.click_text("Place buttons");
        for _ in 0..2 {
            tab.frame(Vec::new(), egui::Modifiers::NONE);
        }
        let context = &tab.pressing.bench.context;
        let order: Vec<Id> = context.memory(|memory| {
            let layers = memory.layer_ids();
            layers.map(|layer| layer.id).collect()
        });
        let expected = LAYERS.map(|name| layer_id(tab.id(), name));
        let ours: Vec<Id> = (order.into_iter())
            .filter(|id| expected.contains(id))
            .collect();
        assert_eq!(ours, expected);
    }
}
