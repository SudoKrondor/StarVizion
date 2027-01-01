//! How a card looks and what is on every one: the LIBRARY's Vizlets (`library_view.rs`), what is in the
//! Library (`library_panel.rs`) and, for some of it, the HoloFrames (`holoframe_cards.rs`). A picture with
//! things laid over it, and a name under it that can be typed anew.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Key, Pos2, Rect, Response, Role,
    Sense, Shape, StrokeKind, TextStyle, TextureHandle, TextureId, Ui, UiBuilder, Vec2, WidgetInfo,
    epaint::RectShape, pos2, vec2,
};

use crate::still::LONGEST_SIDE;
use crate::theme::{self, POSTER};

/// A card's width, and its picture's height.
pub const CARD: f32 = 132.0;
/// The strip with the name, under the picture.
pub const NAME: f32 = 26.0;
pub const GAP: f32 = 14.0;
const ROUNDING: u8 = 6;
/// How many pictures a card has at most: a HoloFrame's, of the Vizlets in it.
pub const MOST_PICTURES: usize = 4;
/// Around and between them.
const CELL_GAP: f32 = 4.0;
/// From the edge of the picture to what lies over it.
pub const INSET: f32 = 6.0;
/// The round button's.
pub const RADIUS: f32 = 14.0;

/// How many cards fit beside each other.
pub fn in_a_row(width: f32) -> usize {
    // WHY: casting a float to usize cuts it to a whole number, 0 when it is negative.
    (((width + GAP) / (CARD + GAP)) as usize).max(1)
}

/// The card, its picture and the line under that.
pub fn paint(
    ui: &Ui,
    rect: Rect,
    poster: Rect,
    pictures: &[Option<TextureHandle>],
    selected: bool,
) {
    let painter = ui.painter();
    let visuals = ui.visuals();
    painter.rect_filled(rect, ROUNDING, visuals.widgets.inactive.weak_bg_fill);
    let top = CornerRadius {
        sw: 0,
        se: 0,
        ..CornerRadius::same(ROUNDING)
    };
    match pictures {
        [] => paint_poster(ui, poster, None, top),
        [picture] => paint_poster(ui, poster, picture.as_ref(), top),
        several => {
            paint_poster(ui, poster, None, top);
            for (cell, picture) in cells(poster, several.len()).zip(several) {
                if let Some(picture) = picture {
                    paint_picture(ui, cell, picture, CornerRadius::ZERO);
                }
            }
        }
    }
    let edge = visuals.widgets.noninteractive.bg_stroke;
    painter.hline(poster.x_range(), poster.bottom(), edge);
    if selected {
        let line = (2.0, theme::palette(ui.ctx()).selected);
        painter.rect_stroke(rect, ROUNDING, line, StrokeKind::Outside);
    }
}

/// The places for `count` pictures on one poster: two beside each other in the middle, or up to four in two rows.
fn cells(poster: Rect, count: usize) -> impl Iterator<Item = Rect> {
    let side = (poster.width() - 3.0 * CELL_GAP) / 2.0;
    let step = side + CELL_GAP;
    let top = if count > 2 {
        poster.top() + CELL_GAP
    } else {
        poster.center().y - side / 2.0
    };
    let first = pos2(poster.left() + CELL_GAP, top);
    (0..count.min(MOST_PICTURES)).map(move |at| {
        let place = first + vec2((at % 2) as f32 * step, (at / 2) as f32 * step);
        Rect::from_min_size(place, Vec2::splat(side))
    })
}

/// The picture's background, always the same, and the picture once there is one.
pub fn paint_poster(ui: &Ui, poster: Rect, picture: Option<&TextureHandle>, corners: CornerRadius) {
    ui.painter().rect_filled(poster, corners, POSTER.back);
    if let Some(picture) = picture {
        paint_picture(ui, poster, picture, corners);
    }
}

/// The whole window, in the middle of the poster.
fn paint_picture(ui: &Ui, poster: Rect, picture: &TextureHandle, corners: CornerRadius) {
    let size = picture.size_vec2() * (poster.width() / LONGEST_SIDE as f32);
    let rect = Rect::from_center_size(poster.center(), size);
    let corners = if size.min_elem() < poster.width() {
        CornerRadius::ZERO
    } else {
        corners
    };
    let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    let image = RectShape::filled(rect, corners, Color32::WHITE);
    ui.painter()
        .add(image.with_texture(TextureId::from(picture), whole));
}

/// What a card says about something that is on or off, and its colour. Hidden is on.
pub fn state_words(is_on: bool, is_hidden: bool) -> (&'static str, Color32) {
    match (is_on, is_hidden) {
        (false, _) => ("OFF", POSTER.off),
        (true, false) => ("ON", POSTER.on),
        (true, true) => ("ON, hidden", POSTER.on),
    }
}

/// Around the word on a badge.
const BADGE_PADDING: Vec2 = vec2(5.0, 1.0);

/// A word in the top left corner of the picture. Returns where it is.
pub fn paint_badge(ui: &Ui, poster: Rect, text: &str, colour: Color32, back: Color32) -> Rect {
    paint_badge_at(ui, poster.min + Vec2::splat(INSET), text, colour, back)
}

/// A badge with its top left corner at `at`. Returns where it is.
pub fn paint_badge_at(ui: &Ui, at: Pos2, text: &str, colour: Color32, back: Color32) -> Rect {
    let font = TextStyle::Small.resolve(ui.style());
    let painter = ui.painter();
    let text = painter.layout_no_wrap(text.to_owned(), font, colour);
    let behind = Rect::from_min_size(at, text.size() + 2.0 * BADGE_PADDING);
    painter.rect_filled(behind, 3.0, back);
    painter.galley(at + BADGE_PADDING, text, colour);
    behind
}

/// How large the badge with `text` is.
pub fn badge_size(ui: &Ui, text: &str) -> Vec2 {
    text_size(ui, text, TextStyle::Small) + 2.0 * BADGE_PADDING
}

/// How large `text` is on one line.
pub fn text_size(ui: &Ui, text: &str, style: TextStyle) -> Vec2 {
    let font = style.resolve(ui.style());
    let text = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, Color32::WHITE);
    text.size()
}

/// Where the round button in the bottom right corner of the picture is.
pub fn round_button_rect(poster: Rect) -> Rect {
    let centre = poster.max - Vec2::splat(INSET + RADIUS);
    Rect::from_center_size(centre, Vec2::splat(2.0 * RADIUS))
}

/// The round button itself; its caller paints the sign on it.
pub fn paint_round_button(ui: &Ui, button: &Response) {
    let centre = button.rect.center();
    let painter = ui.painter();
    painter.circle_filled(centre, RADIUS, POSTER.play);
    if button.hovered() || button.has_focus() {
        let ring = (2.0, theme::palette(ui.ctx()).hot);
        painter.circle_stroke(centre, RADIUS, ring);
    }
}

/// The round button that turns something on or off, with a triangle or a square on it.
pub fn paint_play_button(ui: &Ui, button: &Response, is_on: bool) {
    paint_round_button(ui, button);
    let (centre, painter) = (button.rect.center(), ui.painter());
    if is_on {
        let stop = Rect::from_center_size(centre, Vec2::splat(9.0));
        painter.rect_filled(stop, 0.0, POSTER.play_sign);
    } else {
        // WHY: a little to the right, where a triangle looks centred.
        let corners = [vec2(-3.5, -6.0), vec2(6.5, 0.0), vec2(-3.5, 6.0)];
        let corners = corners.map(|corner| centre + corner).to_vec();
        let none = egui::Stroke::NONE;
        painter.add(Shape::convex_polygon(corners, POSTER.play_sign, none));
    }
}

/// The name of the card being dragged, at the pointer.
pub fn paint_dragged(context: &egui::Context, name: &str) {
    let Some(at) = context.input(|input| input.pointer.hover_pos()) else {
        return;
    };
    context.set_cursor_icon(CursorIcon::Grabbing);
    let layer = egui::LayerId::new(egui::Order::Tooltip, Id::unique("dragged_card"));
    let painter = context.layer_painter(layer);
    let font = FontId::proportional(13.0);
    let words = painter.layout_no_wrap(name.to_owned(), font, POSTER.kind_words);
    let corner: Pos2 = at + vec2(12.0, 4.0);
    let padding = vec2(8.0, 4.0);
    let behind = Rect::from_min_size(corner, words.size() + 2.0 * padding);
    painter.rect_filled(behind, 4.0, POSTER.back);
    let edge = (1.0, theme::palette(context).hot);
    painter.rect_stroke(behind, 4.0, edge, egui::StrokeKind::Outside);
    painter.galley(corner + padding, words, POSTER.kind_words);
}

/// A button on a card's picture, which its caller paints.
pub fn button_over(ui: &Ui, rect: Rect, id: Id, hint: &str) -> Response {
    let button = ui.interact(rect, id, Sense::click());
    button.widget_info(|| WidgetInfo::labeled(Role::Button, true, hint));
    button.on_hover_text(hint)
}

/// The "···" in the top right corner of the picture.
pub fn more_button(ui: &Ui, poster: Rect, id: Id) -> Response {
    let size = vec2(24.0, 18.0);
    let corner = poster.right_top() + vec2(-INSET - size.x, INSET);
    let rect = Rect::from_min_size(corner, size);
    let button = button_over(ui, rect, id, "More");
    if button.hovered() || button.has_focus() {
        ui.painter().rect_filled(rect, 3.0, POSTER.hovered);
    }
    let (at, font) = (rect.center(), FontId::proportional(14.0));
    ui.painter()
        .text(at, Align2::CENTER_CENTER, "···", font, POSTER.sign);
    button
}

/// The card `I` whose name is being typed, after "Rename…" in its menu.
pub struct Renaming<I> {
    id: I,
    name: String,
    /// The text field has been given the keyboard focus, with its text selected.
    focused: bool,
}

impl<I> Renaming<I> {
    pub fn new(id: I, name: &str) -> Renaming<I> {
        Renaming {
            id,
            name: name.to_owned(),
            focused: false,
        }
    }
}

/// Where typing a new name has got to.
enum Renamed {
    /// The user is still typing.
    Typing,
    /// Enter or a click elsewhere kept this text.
    Kept(String),
    /// Escape dropped it.
    Dropped,
}

/// The name in `strip`, under the picture, or the field to type a new one in. Returns what was
/// typed, once it is to be kept.
pub fn name<I: Copy + PartialEq>(
    ui: &mut Ui,
    strip: Rect,
    (id, name): (I, &str),
    renaming: &mut Option<Renaming<I>>,
) -> Option<String> {
    let inner = strip.shrink2(vec2(INSET, 3.0));
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(inner).layout(layout));
    let Some(typing) = renaming.as_mut().filter(|typing| typing.id == id) else {
        let name = egui::RichText::new(name).strong();
        ui.add(egui::Label::new(name).selectable(false).truncate());
        return None;
    };
    let typed = match rename_field(&mut ui, typing) {
        Renamed::Typing => return None,
        Renamed::Dropped => None,
        Renamed::Kept(typed) => Some(typed),
    };
    *renaming = None;
    typed
}

/// The text field in place of the name on a card. It takes the focus with its
/// text selected, so typing replaces the name.
fn rename_field<I>(ui: &mut Ui, renaming: &mut Renaming<I>) -> Renamed {
    let mut output = egui::TextEdit::singleline(&mut renaming.name)
        .desired_width(f32::INFINITY)
        .hint_text("Name")
        .show(ui);
    if !renaming.focused {
        output.response.request_focus();
        let all = egui::text::CCursorRange::select_all(&output.galley);
        output.state.cursor.set_char_range(Some(all));
        output.state.store(ui.ctx(), output.response.id);
        renaming.focused = true;
        return Renamed::Typing;
    }
    // WHY: not `lost_focus`, which a field out of view or behind the Editor never reports.
    if ui.memory(|memory| memory.has_focus(output.response.id)) {
        return Renamed::Typing;
    }
    if ui.input(|input| input.key_pressed(Key::Escape)) {
        return Renamed::Dropped;
    }
    Renamed::Kept(renaming.name.clone())
}

/// "Are you sure?" before something is deleted: `Some(true)` when confirmed, `Some(false)`
/// when cancelled (Cancel, Escape or a click outside), `None` while it is still open.
pub fn confirm_delete(ui: &mut Ui, id: &'static str, title: &str, text: &str) -> Option<bool> {
    let mut answer = None;
    let modal = egui::Modal::new(Id::unique(id)).show(ui.ctx(), |ui| {
        ui.set_max_width(360.0);
        ui.heading(title);
        ui.label(text);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Delete").clicked() {
                answer = Some(true);
            }
            if ui.button("Cancel").clicked() {
                answer = Some(false);
            }
        });
    });
    if answer.is_none() && modal.should_close() {
        answer = Some(false);
    }
    answer
}

/// That something was done, until it is dismissed.
pub fn done(ui: &mut Ui, done: &mut Option<String>) {
    let Some(message) = done.as_ref() else {
        return;
    };
    let dismissed = ui.horizontal_wrapped(|ui| {
        ui.label(message);
        ui.small_button("×").on_hover_text("Dismiss").clicked()
    });
    if dismissed.inner {
        *done = None;
    }
}

/// The button to import files with (D78). Returns whether it was clicked.
pub fn import_button(ui: &mut Ui) -> bool {
    let hint = "Bring in a file somebody exported. You can also drop it on this window.";
    ui.button("Import…").on_hover_text(hint).clicked()
}

/// Why something was refused, until it is dismissed.
pub fn refusal(ui: &mut Ui, refused: &mut Option<String>) {
    let Some(message) = refused.as_ref() else {
        return;
    };
    let dismissed = ui.horizontal_wrapped(|ui| {
        ui.colored_label(ui.visuals().warn_fg_color, format!("⚠ {message}"));
        ui.small_button("×").on_hover_text("Dismiss").clicked()
    });
    if dismissed.inner {
        *refused = None;
    }
}
