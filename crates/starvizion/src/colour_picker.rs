//! The colour picker (D29, Refactor 7c): every colour box opens one dialog with the saved colours
//! first, then a wheel with a brightness bar and RGB, HSL and hex fields, Add to palette, OK and
//! Cancel. Nothing changes until OK.
//!
//! The palette is the user's, kept in `settings.json` (D77). The app puts it here at the start
//! with [`set_palette`] and saves it when [`changed_palette`] says so; in between it lives in the
//! egui context, as the theme does, so that every colour box reaches it.

use std::f32::consts::TAU;

use eframe::egui::{
    self, Color32, Id, Mesh, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use starvizion_model::Rgba;

use crate::number_box::{self, Numbers};

/// How wide the wheel is, and how high the brightness bar beside it.
const WHEEL: f32 = 160.0;
const BAR_WIDTH: f32 = 20.0;
/// How many pieces the wheel and the bar are drawn in.
const SEGMENTS: usize = 72;
const RINGS: usize = 12;
const BAR_STEPS: usize = 16;
/// How big a saved colour is in the palette, and how wide the dialog is.
const SWATCH: f32 = 22.0;
const WIDTH: f32 = 380.0;

/// Where a colour's alpha is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alpha {
    /// In a number box of its own, beside the button: the picker leaves it as it is.
    OwnBox,
    /// In the picker, with the colour.
    Picked,
}

/// A box that shows `color` and opens the picker when clicked. Returns whether OK changed it.
pub fn button(ui: &mut Ui, color: &mut Rgba, alpha: Alpha) -> bool {
    let size = ui.spacing().interact_size;
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    show_swatch(ui, rect, *color, response.hovered());
    pick(ui, &response, color, alpha)
}

/// Opens the picker for `color` when the thing drawn at `response` is clicked. Returns whether OK
/// changed it.
pub fn pick(ui: &Ui, response: &Response, color: &mut Rgba, alpha: Alpha) -> bool {
    if response.clicked() {
        open(ui.ctx(), response.id, *color, alpha);
    }
    let Some(mut dialog) = dialog_of(ui.ctx(), response.id) else {
        return false;
    };
    dialog.shown_in = ui.ctx().cumulative_pass_nr();
    let outcome = show(ui.ctx(), &mut dialog);
    if matches!(outcome, Outcome::Open) {
        ui.ctx()
            .data_mut(|data| data.insert_temp(dialog_id(), dialog));
        return false;
    }
    ui.ctx().data_mut(|data| data.remove::<Dialog>(dialog_id()));
    let Outcome::Picked(picked) = outcome else {
        return false;
    };
    let changed = picked != *color;
    *color = picked;
    changed
}

/// A [`button`] for a colour with no alpha box of its own, with the colour written beside it.
pub fn see_through_button(ui: &mut Ui, color: &mut Rgba) -> bool {
    ui.horizontal(|ui| {
        let changed = button(ui, color, Alpha::Picked);
        ui.monospace(color.to_string());
        changed
    })
    .inner
}

/// Gives the picker the palette as saved.
pub fn set_palette(context: &egui::Context, colours: Vec<Rgba>) {
    let palette = Palette {
        colours,
        changed: false,
    };
    context.data_mut(|data| data.insert_temp(palette_id(), palette));
}

/// The palette, if a colour was added to it or taken out of it since it was last asked.
pub fn changed_palette(context: &egui::Context) -> Option<Vec<Rgba>> {
    context.data_mut(|data| {
        let palette = data.get_temp_mut_or_default::<Palette>(palette_id());
        if !palette.changed {
            return None;
        }
        palette.changed = false;
        Some(palette.colours.clone())
    })
}

/// Adds `color` to the palette, as Add to palette does.
#[cfg(test)]
pub fn add_to_palette(context: &egui::Context, color: Rgba) {
    context.data_mut(|data| {
        let palette = data.get_temp_mut_or_default::<Palette>(palette_id());
        palette.toggle(color, Alpha::Picked);
    });
}

/// Whether the picker is open for the colour drawn at the part with the id `button`.
#[cfg(test)]
pub fn is_open_for(context: &egui::Context, button: Id) -> bool {
    dialog_of(context, button).is_some()
}

/// The saved colours.
#[cfg(test)]
pub fn palette(context: &egui::Context) -> Vec<Rgba> {
    context.data_mut(|data| {
        data.get_temp_mut_or_default::<Palette>(palette_id())
            .colours
            .clone()
    })
}

/// The saved colours, and whether they changed since the app last saved them.
#[derive(Debug, Clone, Default)]
struct Palette {
    colours: Vec<Rgba>,
    changed: bool,
}

impl Palette {
    /// Whether `color` is saved. Where the alpha has its own box only the colour counts.
    fn has(&self, color: Rgba, alpha: Alpha) -> bool {
        self.colours.iter().any(|&saved| same(saved, color, alpha))
    }

    /// Adds `color`, or takes it out if it is there.
    fn toggle(&mut self, color: Rgba, alpha: Alpha) {
        if self.has(color, alpha) {
            self.colours.retain(|&saved| !same(saved, color, alpha));
        } else {
            // WHY: where the alpha has its own box, the picker never sets one, so it saves none.
            let color = match alpha {
                Alpha::OwnBox => Rgba { a: 0xFF, ..color },
                Alpha::Picked => color,
            };
            self.colours.push(color);
        }
        self.changed = true;
    }
}

fn same(saved: Rgba, color: Rgba, alpha: Alpha) -> bool {
    match alpha {
        Alpha::OwnBox => (saved.r, saved.g, saved.b) == (color.r, color.g, color.b),
        Alpha::Picked => saved == color,
    }
}

/// The open picker: which button opened it, the colour it had, and the colour dialled.
#[derive(Debug, Clone)]
struct Dialog {
    button: Id,
    before: Rgba,
    alpha: Alpha,
    hsv: Hsv,
    /// The alpha dialled, where the picker sets it.
    a: u8,
    /// What the hex field holds while it is typed in.
    hex: String,
    /// The last pass it was shown in.
    shown_in: u64,
}

impl Dialog {
    fn new(button: Id, before: Rgba, alpha: Alpha) -> Dialog {
        let rgb = [before.r, before.g, before.b];
        Dialog {
            button,
            before,
            alpha,
            hsv: Hsv::of_rgb(rgb, Hsv::default()),
            a: before.a,
            hex: String::new(),
            shown_in: 0,
        }
    }

    /// The colour dialled, with the alpha it would get.
    fn color(&self) -> Rgba {
        let [r, g, b] = self.hsv.rgb();
        let a = match self.alpha {
            Alpha::OwnBox => self.before.a,
            Alpha::Picked => self.a,
        };
        Rgba { r, g, b, a }
    }

    /// Dials a saved colour; where the alpha has its own box, it keeps its own.
    fn dial(&mut self, color: Rgba) {
        self.hsv = Hsv::of_rgb([color.r, color.g, color.b], self.hsv);
        if self.alpha == Alpha::Picked {
            self.a = color.a;
        }
    }

    fn hex_text(&self) -> String {
        let text = self.color().to_string();
        match self.alpha {
            Alpha::OwnBox => text[..7].to_owned(),
            Alpha::Picked => text,
        }
    }
}

enum Outcome {
    Open,
    Picked(Rgba),
    Cancelled,
}

fn dialog_id() -> Id {
    Id::unique("starvizion_colour_picker")
}

fn palette_id() -> Id {
    Id::unique("starvizion_colour_palette")
}

fn open(context: &egui::Context, button: Id, color: Rgba, alpha: Alpha) {
    let mut dialog = Dialog::new(button, color, alpha);
    dialog.shown_in = context.cumulative_pass_nr();
    context.data_mut(|data| data.insert_temp(dialog_id(), dialog));
}

/// The picker, if the button `button` opened it and it was shown in the last pass.
fn dialog_of(context: &egui::Context, button: Id) -> Option<Dialog> {
    let dialog: Option<Dialog> = context.data(|data| data.get_temp(dialog_id()));
    let dialog = dialog.filter(|dialog| dialog.button == button)?;
    // WHY: a button that was not drawn while its picker was open (its row went with an Undo)
    // cancelled it; it must not open again by itself when the button comes back.
    if dialog.shown_in + 1 < context.cumulative_pass_nr() {
        context.data_mut(|data| data.remove::<Dialog>(dialog_id()));
        return None;
    }
    Some(dialog)
}

/// Shows the picker for one frame. Escape and a click beside it are Cancel.
fn show(context: &egui::Context, dialog: &mut Dialog) -> Outcome {
    let mut palette = context.data_mut(|data| {
        data.get_temp_mut_or_default::<Palette>(palette_id())
            .clone()
    });
    let modal = egui::Modal::new(dialog_id().with("modal"))
        .show(context, |ui| contents(ui, dialog, &mut palette));
    context.data_mut(|data| data.insert_temp(palette_id(), palette));
    match modal.inner {
        Outcome::Open if modal.should_close() => Outcome::Cancelled,
        outcome => outcome,
    }
}

fn contents(ui: &mut Ui, dialog: &mut Dialog, palette: &mut Palette) -> Outcome {
    ui.set_width(WIDTH);
    ui.heading("Colour");
    if palette_swatches(ui, dialog, palette) {
        return Outcome::Picked(dialog.color());
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        wheel(ui, &mut dialog.hsv);
        brightness_bar(ui, &mut dialog.hsv);
        ui.add_space(8.0);
        before_and_after(ui, dialog);
    });
    ui.add_space(6.0);
    fields(ui, dialog);
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let color = dialog.color();
        let words = if palette.has(color, dialog.alpha) {
            "Remove from palette"
        } else {
            "Add to palette"
        };
        if ui.button(words).clicked() {
            palette.toggle(color, dialog.alpha);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Cancel").clicked() {
                return Outcome::Cancelled;
            }
            if ui.button("OK").clicked() {
                return Outcome::Picked(color);
            }
            Outcome::Open
        })
        .inner
    })
    .inner
}

/// The saved colours: a click dials one, a double-click picks it. Returns whether one was
/// double-clicked.
fn palette_swatches(ui: &mut Ui, dialog: &mut Dialog, palette: &Palette) -> bool {
    ui.horizontal_wrapped(|ui| {
        // WHY: the line is there with no colour saved yet, so the dialog does not move when the
        // first one is added.
        ui.set_min_height(SWATCH);
        let mut picked = false;
        for (index, &saved) in palette.colours.iter().enumerate() {
            let id = dialog_id().with(("saved", index));
            let rect = ui.allocate_space(Vec2::splat(SWATCH)).1;
            let response = ui.interact(rect, id, Sense::click());
            show_swatch(ui, rect, saved, response.hovered());
            if response.clicked() || response.double_clicked() {
                dialog.dial(saved);
            }
            picked |= response.double_clicked();
        }
        picked
    })
    .inner
}

/// The colour as it was and as it is dialled, one over the other.
fn before_and_after(ui: &mut Ui, dialog: &Dialog) {
    ui.vertical(|ui| {
        let size = vec2(48.0, 32.0);
        let after = ui.allocate_space(size).1;
        show_swatch(ui, after, dialog.color(), false);
        let before = ui.allocate_space(size).1;
        show_swatch(ui, before, dialog.before, false);
    });
}

/// Hue around the wheel and saturation out from its middle, at the bar's brightness.
fn wheel(ui: &mut Ui, hsv: &mut Hsv) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(WHEEL), Sense::click_and_drag());
    let (centre, radius) = (rect.center(), WHEEL / 2.0);
    if let Some(pointer) = response.interact_pointer_pos() {
        let from_centre = pointer - centre;
        hsv.h = (-from_centre.y).atan2(from_centre.x).rem_euclid(TAU) / TAU;
        hsv.s = (from_centre.length() / radius).min(1.0);
    }
    ui.painter().add(wheel_mesh(centre, radius, hsv.v));
    let at = centre + radius * hsv.s * angle(hsv.h);
    ui.painter()
        .circle_stroke(at, 5.0, Stroke::new(2.0, marker_colour(*hsv)));
}

fn wheel_mesh(centre: Pos2, radius: f32, v: f32) -> Mesh {
    let mut mesh = Mesh::default();
    for ring in 0..=RINGS {
        let s = ring as f32 / RINGS as f32;
        for segment in 0..=SEGMENTS {
            let h = segment as f32 / SEGMENTS as f32;
            let [r, g, b] = Hsv { h, s, v }.rgb();
            let at = centre + radius * s * angle(h);
            mesh.colored_vertex(at, Color32::from_rgb(r, g, b));
        }
    }
    let row = (SEGMENTS + 1) as u32;
    for ring in 0..RINGS as u32 {
        for segment in 0..SEGMENTS as u32 {
            let inner = ring * row + segment;
            let outer = inner + row;
            mesh.add_triangle(inner, outer, outer + 1);
            mesh.add_triangle(inner, outer + 1, inner + 1);
        }
    }
    mesh
}

/// From the full colour at the top down to black.
fn brightness_bar(ui: &mut Ui, hsv: &mut Hsv) {
    let size = vec2(BAR_WIDTH, WHEEL);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    if let Some(pointer) = response.interact_pointer_pos() {
        hsv.v = (1.0 - (pointer.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
    }
    let mut mesh = Mesh::default();
    for step in 0..=BAR_STEPS {
        let v = 1.0 - step as f32 / BAR_STEPS as f32;
        let [r, g, b] = Hsv { v, ..*hsv }.rgb();
        let y = rect.top() + rect.height() * (1.0 - v);
        let color = Color32::from_rgb(r, g, b);
        mesh.colored_vertex(pos2(rect.left(), y), color);
        mesh.colored_vertex(pos2(rect.right(), y), color);
    }
    for step in 0..BAR_STEPS as u32 {
        let top = step * 2;
        mesh.add_triangle(top, top + 1, top + 3);
        mesh.add_triangle(top, top + 3, top + 2);
    }
    ui.painter().add(mesh);
    let y = rect.top() + rect.height() * (1.0 - hsv.v);
    let marker = Rect::from_x_y_ranges(rect.x_range(), y - 2.0..=y + 2.0);
    let stroke = Stroke::new(2.0, marker_colour(*hsv));
    ui.painter()
        .rect_stroke(marker.expand(1.0), 1.0, stroke, StrokeKind::Outside);
}

/// RGB, HSL, the hex and, where the picker sets it, the alpha.
fn fields(ui: &mut Ui, dialog: &mut Dialog) {
    let id = dialog_id();
    let whole = |top: f64| Numbers {
        whole: true,
        ..Numbers::within(0.0..=top)
    };
    let [r, g, b] = dialog.hsv.rgb();
    let mut rgb = [r, g, b].map(f64::from);
    let hsl = dialog.hsv.hsl();
    let mut hsl = [hsl[0] * 360.0, hsl[1] * 100.0, hsl[2] * 100.0].map(f64::from);
    egui::Grid::new(id.with("fields"))
        .spacing(vec2(6.0, 4.0))
        .show(ui, |ui| {
            let mut changed = false;
            for (index, name) in ["R", "G", "B"].into_iter().enumerate() {
                ui.label(name);
                let box_id = id.with(name);
                changed |= number_box::show(ui, box_id, &mut rgb[index], &whole(255.0), None).1;
            }
            if changed {
                let rgb = rgb.map(|channel| channel as u8);
                dialog.hsv = Hsv::of_rgb(rgb, dialog.hsv);
            }
            ui.end_row();
            let mut changed = false;
            let tops = [360.0, 100.0, 100.0];
            for (index, name) in ["H", "S", "L"].into_iter().enumerate() {
                ui.label(name);
                let numbers = whole(tops[index]);
                changed |= number_box::show(ui, id.with(name), &mut hsl[index], &numbers, None).1;
            }
            if changed {
                let [h, s, l] = [hsl[0] / 360.0, hsl[1] / 100.0, hsl[2] / 100.0];
                dialog.hsv = Hsv::of_hsl([h as f32, s as f32, l as f32], dialog.hsv);
            }
            ui.end_row();
            hex_and_alpha(ui, dialog, &whole(255.0));
            ui.end_row();
        });
}

fn hex_and_alpha(ui: &mut Ui, dialog: &mut Dialog, numbers: &Numbers) {
    let id = dialog_id().with("hex");
    let typing = ui.memory(|memory| memory.has_focus(id));
    if !typing {
        dialog.hex = dialog.hex_text();
    }
    ui.label("Hex");
    let field = egui::TextEdit::singleline(&mut dialog.hex)
        .id(id)
        .desired_width(number_box::WIDTH);
    if ui.add(field).changed()
        && let Some((rgb, a)) = hex_of(&dialog.hex)
    {
        dialog.hsv = Hsv::of_rgb(rgb, dialog.hsv);
        if let (Some(a), Alpha::Picked) = (a, dialog.alpha) {
            dialog.a = a;
        }
    }
    if dialog.alpha == Alpha::OwnBox {
        return;
    }
    ui.label("A");
    let mut a = f64::from(dialog.a);
    if number_box::show(ui, dialog_id().with("A"), &mut a, numbers, None).1 {
        dialog.a = a as u8;
    }
}

/// `#RRGGBB` or `#RRGGBBAA`, the `#` and the case as typed.
fn hex_of(text: &str) -> Option<([u8; 3], Option<u8>)> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    if !matches!(digits.len(), 6 | 8) || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
    let rgb = [channel(0)?, channel(2)?, channel(4)?];
    let a = if digits.len() == 8 { channel(6) } else { None };
    Some((rgb, a))
}

/// A colour in a box, on a checkered ground where it is see-through, framed as egui frames its own.
fn show_swatch(ui: &Ui, rect: Rect, color: Rgba, hovered: bool) {
    let shown = Color32::from_rgba_unmultiplied(color.r, color.g, color.b, color.a);
    egui::widgets::color_picker::show_color_at(ui.painter(), shown, rect);
    let visuals = if hovered {
        ui.visuals().widgets.hovered
    } else {
        ui.visuals().widgets.inactive
    };
    let stroke = visuals.bg_stroke;
    ui.painter()
        .rect_stroke(rect, visuals.corner_radius, stroke, StrokeKind::Inside);
}

/// Where hue `h` is on the wheel: red to the right, going round anticlockwise.
fn angle(h: f32) -> Vec2 {
    let turned = h * TAU;
    vec2(turned.cos(), -turned.sin())
}

/// Black over a light colour, white over a dark one.
fn marker_colour(hsv: Hsv) -> Color32 {
    let [r, g, b] = hsv.rgb();
    let light = 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b) > 128.0;
    if light {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

/// A colour as hue, saturation and brightness, each from 0 to 1, in sRGB as it is shown and typed.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Hsv {
    h: f32,
    s: f32,
    v: f32,
}

impl Hsv {
    /// `rgb`, keeping the hue and saturation of `kept` where it has none of its own (grey and
    /// black), so the wheel's marker does not jump.
    fn of_rgb([r, g, b]: [u8; 3], kept: Hsv) -> Hsv {
        let [r, g, b] = [r, g, b].map(|channel| f32::from(channel) / 255.0);
        let max = r.max(g).max(b);
        let range = max - r.min(g).min(b);
        if max == 0.0 {
            return Hsv { v: 0.0, ..kept };
        }
        if range == 0.0 {
            return Hsv {
                s: 0.0,
                v: max,
                ..kept
            };
        }
        let sixths = if max == r {
            (g - b) / range
        } else if max == g {
            (b - r) / range + 2.0
        } else {
            (r - g) / range + 4.0
        };
        Hsv {
            h: (sixths / 6.0).rem_euclid(1.0),
            s: range / max,
            v: max,
        }
    }

    /// Hue, saturation and lightness, keeping the saturation of `kept` where brightness is 0.
    fn of_hsl([h, s, l]: [f32; 3], kept: Hsv) -> Hsv {
        let v = l + s * l.min(1.0 - l);
        let s = if v == 0.0 {
            kept.s
        } else {
            2.0 * (1.0 - l / v)
        };
        Hsv { h, s, v }
    }

    fn rgb(self) -> [u8; 3] {
        let Hsv { h, s, v } = self;
        let channel = |n: f32| {
            let k = (n + h * 6.0) % 6.0;
            let value = v - v * s * k.min(4.0 - k).clamp(0.0, 1.0);
            (value * 255.0).round() as u8
        };
        [channel(5.0), channel(3.0), channel(1.0)]
    }

    /// Hue, saturation and lightness, each from 0 to 1.
    fn hsl(self) -> [f32; 3] {
        let Hsv { h, s, v } = self;
        let l = v * (1.0 - s / 2.0);
        let s = if l == 0.0 || l == 1.0 {
            0.0
        } else {
            (v - l) / l.min(1.0 - l)
        };
        [h, s, l]
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Modifiers, PointerButton, RawInput, Shape};

    use super::*;

    #[test]
    fn rgb_goes_through_hsv_and_hsl_and_comes_back_the_same() {
        let colours = [
            [0, 0, 0],
            [255, 255, 255],
            [255, 0, 0],
            [0, 200, 100],
            [18, 52, 86],
            [128, 128, 128],
            [250, 1, 249],
        ];
        for rgb in colours {
            let hsv = Hsv::of_rgb(rgb, Hsv::default());
            assert_eq!(hsv.rgb(), rgb, "{rgb:?} through HSV");
            let back = Hsv::of_hsl(hsv.hsl(), hsv);
            assert_eq!(back.rgb(), rgb, "{rgb:?} through HSL");
        }
    }

    #[test]
    fn hsl_is_as_usually_written() {
        let hsv = Hsv::of_rgb([255, 0, 0], Hsv::default());
        assert_eq!(hsv.hsl(), [0.0, 1.0, 0.5]);
        let hsv = Hsv::of_rgb([0, 0, 255], Hsv::default());
        let [h, s, l] = hsv.hsl();
        assert!((h - 2.0 / 3.0).abs() < 1e-6 && s == 1.0 && l == 0.5);
    }

    #[test]
    fn grey_and_black_keep_the_hue_dialled() {
        let blue = Hsv::of_rgb([0, 0, 255], Hsv::default());
        let grey = Hsv::of_rgb([90, 90, 90], blue);
        assert_eq!((grey.h, grey.s), (blue.h, 0.0));
        let black = Hsv::of_rgb([0, 0, 0], blue);
        assert_eq!((black.h, black.s), (blue.h, blue.s));
    }

    #[test]
    fn hex_is_read_with_or_without_alpha_and_hash() {
        assert_eq!(hex_of("#12aBcD"), Some(([0x12, 0xAB, 0xCD], None)));
        assert_eq!(hex_of(" 12ABCD80 "), Some(([0x12, 0xAB, 0xCD], Some(0x80))));
        assert_eq!(hex_of("#12ABC"), None);
        assert_eq!(hex_of("#12ABCG"), None);
    }

    #[test]
    fn where_alpha_has_its_own_box_the_palette_goes_by_colour_alone() {
        let mut palette = Palette::default();
        let half_red = Rgba {
            a: 0x80,
            ..Rgba::opaque(255, 0, 0)
        };
        palette.toggle(half_red, Alpha::OwnBox);
        assert_eq!(palette.colours, [Rgba::opaque(255, 0, 0)]);
        assert!(palette.has(
            Rgba {
                a: 0x10,
                ..half_red
            },
            Alpha::OwnBox
        ));
        assert!(!palette.has(half_red, Alpha::Picked));
        palette.toggle(half_red, Alpha::Picked);
        assert_eq!(palette.colours, [Rgba::opaque(255, 0, 0), half_red]);
        palette.toggle(Rgba::opaque(255, 0, 0), Alpha::OwnBox);
        assert!(palette.colours.is_empty() && palette.changed);
    }

    /// A colour button in a window, and what the last frame showed.
    struct Bench {
        context: egui::Context,
        color: Rgba,
        alpha: Alpha,
        /// Whether the button said the colour changed, in any frame so far.
        changed: bool,
        time: f64,
        texts: Vec<(String, Pos2)>,
        /// Where the button is.
        button: Pos2,
    }

    impl Bench {
        fn new(color: Rgba, alpha: Alpha) -> Bench {
            let mut bench = Bench {
                context: egui::Context::default(),
                color,
                alpha,
                changed: false,
                time: 0.0,
                texts: Vec::new(),
                button: Pos2::ZERO,
            };
            bench.frame(Vec::new());
            bench
        }

        fn frame(&mut self, events: Vec<Event>) {
            // WHY: two clicks this far apart still make a double-click.
            self.time += 0.02;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                time: Some(self.time),
                events,
                ..RawInput::default()
            };
            let (color, alpha) = (&mut self.color, self.alpha);
            let (mut changed, mut at) = (false, Pos2::ZERO);
            let mut output = self.context.run_ui(input, |ui| {
                at = ui.cursor().min;
                changed = button(ui, color, alpha);
            });
            output.textures_delta.clear();
            self.changed |= changed;
            self.button = at;
            let texts = output.shapes.iter().filter_map(|clipped| {
                let Shape::Text(text) = &clipped.shape else {
                    return None;
                };
                let middle = clipped.shape.visual_bounding_rect().center();
                Some((text.galley.text().to_owned(), middle))
            });
            self.texts = texts.collect();
        }

        fn click_at(&mut self, pos: Pos2) {
            self.frame(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                self.frame(vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }]);
            }
        }

        fn click(&mut self, text: &str) {
            let found = self.texts.iter().find(|(shown, _)| shown == text);
            let pos = found
                .unwrap_or_else(|| panic!("no {text} in {:?}", self.texts))
                .1;
            self.click_at(pos);
            self.frame(Vec::new());
        }

        fn open(&mut self) {
            // WHY: not a double-click with the click before.
            self.time += 1.0;
            self.click_at(self.button + vec2(8.0, 8.0));
            // WHY: the dialog finds its size in the first frames and moves while it does.
            for _ in 0..3 {
                self.frame(Vec::new());
            }
            assert!(
                self.is_open(),
                "the button opened no picker: {:?}",
                self.texts
            );
        }

        fn is_open(&self) -> bool {
            self.texts.iter().any(|(text, _)| text == "Add to palette")
                || self
                    .texts
                    .iter()
                    .any(|(text, _)| text == "Remove from palette")
        }

        /// Types `text` into the hex field, in place of what it holds.
        fn type_hex(&mut self, text: &str) {
            let id = dialog_id().with("hex");
            let rect = self
                .context
                .read_response(id)
                .expect("the hex field is shown")
                .rect;
            self.click_at(rect.center());
            self.frame(vec![Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::COMMAND,
            }]);
            self.frame(vec![Event::Text(text.to_owned())]);
        }
    }

    #[test]
    fn ok_applies_the_colour_dialled_and_cancel_leaves_it() {
        let mut bench = Bench::new(Rgba::opaque(255, 255, 255), Alpha::OwnBox);
        bench.open();
        bench.type_hex("#336699");
        assert_eq!(
            bench.color,
            Rgba::opaque(255, 255, 255),
            "nothing changes before OK"
        );
        bench.click("Cancel");
        assert!(!bench.is_open());
        assert_eq!(bench.color, Rgba::opaque(255, 255, 255));

        bench.open();
        bench.type_hex("#336699");
        bench.click("OK");
        assert!(!bench.is_open());
        assert!(bench.changed, "OK says the colour changed");
        assert_eq!(bench.color, Rgba::opaque(0x33, 0x66, 0x99));
    }

    #[test]
    fn a_picker_whose_button_was_not_drawn_does_not_open_again() {
        let mut bench = Bench::new(Rgba::WHITE, Alpha::OwnBox);
        bench.open();
        // A pass that does not draw the button, as when its row went with an Undo.
        let mut output = bench.context.run_ui(RawInput::default(), |_| {});
        output.textures_delta.clear();
        bench.frame(Vec::new());
        assert!(!bench.is_open());
    }

    #[test]
    fn the_picker_leaves_an_alpha_with_its_own_box_alone_and_sets_one_without() {
        let half = Rgba {
            a: 0x80,
            ..Rgba::WHITE
        };
        let mut bench = Bench::new(half, Alpha::OwnBox);
        bench.open();
        bench.type_hex("#33669910");
        bench.click("OK");
        assert_eq!(
            bench.color,
            Rgba {
                a: 0x80,
                ..Rgba::opaque(0x33, 0x66, 0x99)
            }
        );

        let mut bench = Bench::new(half, Alpha::Picked);
        bench.open();
        bench.type_hex("#33669910");
        bench.click("OK");
        assert_eq!(
            bench.color,
            Rgba {
                a: 0x10,
                ..Rgba::opaque(0x33, 0x66, 0x99)
            }
        );
    }

    #[test]
    fn add_to_palette_saves_the_colour_and_a_saved_one_is_picked_from_there() {
        let mut bench = Bench::new(Rgba::opaque(0x33, 0x66, 0x99), Alpha::OwnBox);
        set_palette(&bench.context, Vec::new());
        bench.open();
        bench.click("Add to palette");
        assert!(
            bench
                .texts
                .iter()
                .any(|(text, _)| text == "Remove from palette")
        );
        let saved = changed_palette(&bench.context);
        assert_eq!(saved, Some(vec![Rgba::opaque(0x33, 0x66, 0x99)]));
        assert_eq!(changed_palette(&bench.context), None, "it is said once");
        bench.click("Cancel");

        // A double-click on the saved colour picks it at once.
        bench.color = Rgba::WHITE;
        bench.frame(Vec::new());
        bench.open();
        let swatch = bench
            .context
            .read_response(dialog_id().with(("saved", 0)))
            .expect("the saved colour is shown")
            .rect
            .center();
        // WHY: so soon after the click that opened the dialog, egui would count a third.
        bench.time += 1.0;
        bench.frame(vec![Event::PointerMoved(swatch)]);
        for _ in 0..2 {
            for pressed in [true, false] {
                bench.frame(vec![Event::PointerButton {
                    pos: swatch,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }]);
            }
        }
        bench.frame(Vec::new());
        assert!(!bench.is_open());
        assert_eq!(bench.color, Rgba::opaque(0x33, 0x66, 0x99));
    }
}
