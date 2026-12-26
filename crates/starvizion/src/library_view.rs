//! The LIBRARY, the landing page (`docs/ui-layout.md`, Library View): Vizlets, HoloFrames and
//! Library, in thirds. The Vizlets are cards with a still picture of what each last drew
//! (`card_pictures.rs`): its play button switches its window on or off, a click selects it, a
//! double-click opens it in the Editor, and its "···" menu renames, duplicates or deletes it.
//! HoloFrames and Library are empty until they are built (Refactor slices 28 and 31).

use eframe::egui::{
    self, Align2, CornerRadius, FontId, Id, Key, Pos2, Rect, Response, Role, Sense, Shape,
    StrokeKind, TextureHandle, TextureId, Ui, UiBuilder, Vec2, WidgetInfo, epaint::RectShape, pos2,
    vec2,
};
use starvizion_model::{Library, VizletId};

use crate::still::LONGEST_SIDE;
use crate::theme::{self, POSTER};
use crate::vizlet_windows::VizletWindows;

/// A card's width, and its picture's height.
const CARD: f32 = 132.0;
/// The strip with the name, under the picture.
const NAME: f32 = 26.0;
const GAP: f32 = 14.0;
const ROUNDING: u8 = 6;
/// From the edge of the picture to what lies over it.
const INSET: f32 = 6.0;

/// What the user asked for in the LIBRARY.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryAction {
    /// Make a new Vizlet and open it in the Editor.
    New,
    /// Open the Vizlet in the Editor.
    Open(VizletId),
    /// Switch its window on (`true`) or off.
    Show(VizletId, bool),
    /// Make another one like it.
    Duplicate(VizletId),
    /// Delete it; the user has confirmed.
    Delete(VizletId),
    /// Give it this name, already checked and not its name now.
    Rename(VizletId, String),
}

/// A Vizlet whose name is being typed on its card, after "Rename…" in its menu.
struct Renaming {
    id: VizletId,
    name: String,
    /// The text field has been given the keyboard focus, with its text selected.
    focused: bool,
}

/// One card's Vizlet, as it is now.
struct Card<'a> {
    id: VizletId,
    name: &'a str,
    on: bool,
    selected: bool,
    picture: Option<TextureHandle>,
}

/// What the LIBRARY remembers while StarVizion runs, also while the Editor shows.
#[derive(Default)]
pub struct LibraryView {
    selected: Option<VizletId>,
    renaming: Option<Renaming>,
    /// Why a name was refused, until dismissed or the next "Rename…".
    refused: Option<String>,
    /// The Vizlet the user is asked about deleting.
    deleting: Option<VizletId>,
}

impl LibraryView {
    /// The Vizlet whose card is selected, if it is still there.
    pub fn selected(&self, library: &Library) -> Option<VizletId> {
        self.selected.filter(|&id| library.has_vizlet(id))
    }

    pub fn select(&mut self, id: VizletId) {
        self.selected = Some(id);
    }

    /// `picture_of` gives the picture on a card, and is asked only for the cards in view.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        library: &Library,
        windows: &VizletWindows,
        picture_of: &mut dyn FnMut(VizletId) -> Option<TextureHandle>,
    ) -> Option<LibraryAction> {
        let third = ui.available_width() / 3.0;
        let action = egui::Panel::left("start_vizlets")
            .resizable(false)
            .exact_size(third)
            .show(ui, |ui| self.vizlets(ui, library, windows, picture_of))
            .inner;
        egui::Panel::right("start_library")
            .resizable(false)
            .exact_size(third)
            .show(ui, |ui| {
                heading(ui, "Library");
                ui.weak("Nothing of yours here yet.");
            });
        // WHY: the frame of the panels beside it, or its heading would sit lower than theirs.
        let frame = egui::Frame::side_top_panel(ui.style());
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            heading(ui, "HoloFrames");
            ui.weak("No HoloFrames yet.");
        });
        self.ask_about_deleting(ui, library).or(action)
    }

    fn vizlets(
        &mut self,
        ui: &mut Ui,
        library: &Library,
        windows: &VizletWindows,
        picture_of: &mut dyn FnMut(VizletId) -> Option<TextureHandle>,
    ) -> Option<LibraryAction> {
        heading(ui, "Vizlets");
        let mut action = None;
        if ui.button("+ New Vizlet").clicked() {
            action = Some(LibraryAction::New);
        }
        self.show_refusal(ui);
        ui.add_space(4.0);
        let mut vizlets: Vec<(&str, VizletId)> = library
            .vizlet_names()
            .map(|(id, name)| (name, id))
            .collect();
        if vizlets.is_empty() {
            ui.weak("No Vizlets yet.");
            return action;
        }
        vizlets.sort_unstable_by_key(|&(name, _)| name);
        ui.spacing_mut().item_spacing = Vec2::splat(GAP);
        let in_a_row = cards_in_a_row(ui.available_width());
        let rows = vizlets.len().div_ceil(in_a_row);
        egui::ScrollArea::vertical()
            .id_salt("vizlet_cards")
            .auto_shrink(false)
            .show_rows(ui, CARD + NAME, rows, |ui, rows| {
                for row in vizlets.chunks(in_a_row).skip(rows.start).take(rows.len()) {
                    ui.horizontal(|ui| {
                        for &(name, id) in row {
                            let card = Card {
                                id,
                                name,
                                on: windows.is_shown(id),
                                selected: self.selected == Some(id),
                                picture: picture_of(id),
                            };
                            let done = self.card(ui, library, &card);
                            action = done.or(action.take());
                        }
                    });
                }
            });
        action
    }

    fn show_refusal(&mut self, ui: &mut Ui) {
        let Some(message) = &self.refused else {
            return;
        };
        let dismissed = ui.horizontal_wrapped(|ui| {
            ui.colored_label(ui.visuals().warn_fg_color, format!("⚠ {message}"));
            ui.small_button("×").on_hover_text("Dismiss").clicked()
        });
        if dismissed.inner {
            self.refused = None;
        }
    }

    fn card(&mut self, ui: &mut Ui, library: &Library, card: &Card<'_>) -> Option<LibraryAction> {
        let (rect, response) = ui.allocate_exact_size(vec2(CARD, CARD + NAME), Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, card.selected, card.name));
        let poster = Rect::from_min_size(rect.min, Vec2::splat(CARD));
        paint_card(ui, rect, poster, card);
        let mut action = self.name(ui, library, card, rect.with_min_y(poster.bottom()));
        let clicked = response.clicked();
        let opened = response.double_clicked();
        // WHY: before the buttons on the card, whose own hints are then the ones to show.
        response.on_hover_text("Double-click to open it in the Editor");
        if opened {
            self.selected = Some(card.id);
            action = Some(LibraryAction::Open(card.id));
        } else if clicked {
            self.selected = (!card.selected).then_some(card.id);
        }
        if play_button(ui, poster, card).clicked() {
            action = Some(LibraryAction::Show(card.id, !card.on));
        }
        self.menu(ui, poster, card).or(action)
    }

    /// The name under the picture, or the field to type a new one in.
    fn name(
        &mut self,
        ui: &mut Ui,
        library: &Library,
        card: &Card<'_>,
        strip: Rect,
    ) -> Option<LibraryAction> {
        let inner = strip.shrink2(vec2(INSET, 3.0));
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        let mut ui = ui.new_child(UiBuilder::new().max_rect(inner).layout(layout));
        let typing = self.renaming.as_mut().filter(|typing| typing.id == card.id);
        let Some(typing) = typing else {
            let name = egui::RichText::new(card.name).strong();
            let name = egui::Label::new(name).selectable(false).truncate();
            ui.add(name);
            return None;
        };
        let typed = match rename_field(&mut ui, typing) {
            Renamed::Typing => return None,
            Renamed::Dropped => None,
            Renamed::Kept(typed) => Some(typed),
        };
        self.renaming = None;
        match library.new_name_of_vizlet(card.id, &typed?) {
            Ok(new) => new.map(|new| LibraryAction::Rename(card.id, new)),
            Err(error) => {
                tracing::warn!("{error}");
                self.refused = Some(error.to_string());
                None
            }
        }
    }

    fn menu(&mut self, ui: &mut Ui, poster: Rect, card: &Card<'_>) -> Option<LibraryAction> {
        let size = vec2(24.0, 18.0);
        let corner = poster.right_top() + vec2(-INSET - size.x, INSET);
        let rect = Rect::from_min_size(corner, size);
        let button = button_over(ui, rect, ("vizlet_menu", card.id), "More");
        if button.hovered() || button.has_focus() {
            ui.painter().rect_filled(rect, 3.0, POSTER.hovered);
        }
        let (at, font) = (rect.center(), FontId::proportional(14.0));
        ui.painter()
            .text(at, Align2::CENTER_CENTER, "···", font, POSTER.sign);
        let mut action = None;
        egui::Popup::menu(&button).show(|ui| {
            if ui.button("Rename…").clicked() {
                self.refused = None;
                self.renaming = Some(Renaming {
                    id: card.id,
                    name: card.name.to_owned(),
                    focused: false,
                });
            }
            if ui.button("Duplicate").clicked() {
                action = Some(LibraryAction::Duplicate(card.id));
            }
            if ui.button("Delete…").clicked() {
                self.deleting = Some(card.id);
            }
        });
        action
    }

    /// The question before a Vizlet is deleted, while it is open.
    fn ask_about_deleting(&mut self, ui: &mut Ui, library: &Library) -> Option<LibraryAction> {
        let id = self.deleting?;
        let name = library.vizlet_names().find(|&(other, _)| other == id);
        let Some((_, name)) = name else {
            self.deleting = None;
            return None;
        };
        let confirmed = confirm_delete(ui, name)?;
        self.deleting = None;
        confirmed.then_some(LibraryAction::Delete(id))
    }
}

fn heading(ui: &mut Ui, title: &str) {
    ui.heading(title);
    ui.separator();
}

fn cards_in_a_row(width: f32) -> usize {
    // WHY: casting a float to usize cuts it to a whole number, 0 when it is negative.
    (((width + GAP) / (CARD + GAP)) as usize).max(1)
}

fn paint_card(ui: &Ui, rect: Rect, poster: Rect, card: &Card<'_>) {
    let painter = ui.painter();
    let visuals = ui.visuals();
    painter.rect_filled(rect, ROUNDING, visuals.widgets.inactive.weak_bg_fill);
    let top = CornerRadius {
        sw: 0,
        se: 0,
        ..CornerRadius::same(ROUNDING)
    };
    painter.rect_filled(poster, top, POSTER.back);
    if let Some(picture) = &card.picture {
        paint_picture(ui, poster, picture, top);
    }
    let edge = visuals.widgets.noninteractive.bg_stroke;
    painter.hline(poster.x_range(), poster.bottom(), edge);
    paint_badge(ui, poster, card.on);
    if card.selected {
        let line = (2.0, theme::palette(ui.ctx()).selected);
        painter.rect_stroke(rect, ROUNDING, line, StrokeKind::Outside);
    }
}

/// The whole window, in the middle of the poster.
fn paint_picture(ui: &Ui, poster: Rect, picture: &TextureHandle, corners: CornerRadius) {
    let size = picture.size_vec2() * (CARD / LONGEST_SIDE as f32);
    let rect = Rect::from_center_size(poster.center(), size);
    let corners = if size.min_elem() < CARD {
        CornerRadius::ZERO
    } else {
        corners
    };
    let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    let image = RectShape::filled(rect, corners, egui::Color32::WHITE);
    ui.painter()
        .add(image.with_texture(TextureId::from(picture), whole));
}

fn paint_badge(ui: &Ui, poster: Rect, on: bool) {
    let (text, colour) = if on {
        ("ON", POSTER.on)
    } else {
        ("OFF", POSTER.off)
    };
    let font = FontId::proportional(10.0);
    let painter = ui.painter();
    let text = painter.layout_no_wrap(text.to_owned(), font, colour);
    let padding = vec2(5.0, 1.0);
    let at = poster.min + Vec2::splat(INSET);
    let back = Rect::from_min_size(at, text.size() + 2.0 * padding);
    painter.rect_filled(back, 3.0, POSTER.badge);
    painter.galley(at + padding, text, colour);
}

/// The round button that switches the Vizlet's window on or off.
fn play_button(ui: &Ui, poster: Rect, card: &Card<'_>) -> Response {
    const RADIUS: f32 = 14.0;
    let centre = poster.max - Vec2::splat(INSET + RADIUS);
    let rect = Rect::from_center_size(centre, Vec2::splat(2.0 * RADIUS));
    let hint = if card.on {
        "Switch its window off"
    } else {
        "Switch its window on"
    };
    let button = button_over(ui, rect, ("vizlet_play", card.id), hint);
    let painter = ui.painter();
    painter.circle_filled(centre, RADIUS, POSTER.play);
    if button.hovered() || button.has_focus() {
        let ring = (2.0, theme::palette(ui.ctx()).hot);
        painter.circle_stroke(centre, RADIUS, ring);
    }
    if card.on {
        let stop = Rect::from_center_size(centre, Vec2::splat(9.0));
        painter.rect_filled(stop, 0.0, POSTER.play_sign);
    } else {
        // WHY: a little to the right, where a triangle looks centred.
        let corners = [vec2(-3.5, -6.0), vec2(6.5, 0.0), vec2(-3.5, 6.0)];
        let corners = corners.map(|corner| centre + corner).to_vec();
        let none = egui::Stroke::NONE;
        painter.add(Shape::convex_polygon(corners, POSTER.play_sign, none));
    }
    button
}

/// A button on a card's picture, which its caller paints.
fn button_over(ui: &Ui, rect: Rect, id: (&'static str, VizletId), hint: &str) -> Response {
    let button = ui.interact(rect, Id::unique(id), Sense::click());
    button.widget_info(|| WidgetInfo::labeled(Role::Button, true, hint));
    button.on_hover_text(hint)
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

/// The text field in place of the name on a card. It takes the focus with its
/// text selected, so typing replaces the name.
fn rename_field(ui: &mut Ui, renaming: &mut Renaming) -> Renamed {
    let mut output = egui::TextEdit::singleline(&mut renaming.name)
        .desired_width(f32::INFINITY)
        .hint_text("Vizlet name")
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

/// "Are you sure?" for deleting the Vizlet `name`: `Some(true)` when confirmed, `Some(false)`
/// when cancelled (Cancel, Escape or a click outside), `None` while it is still open.
fn confirm_delete(ui: &mut Ui, name: &str) -> Option<bool> {
    let mut answer = None;
    let modal = egui::Modal::new(Id::unique("library_delete_vizlet_modal")).show(ui.ctx(), |ui| {
        ui.set_max_width(360.0);
        ui.heading("Delete this Vizlet?");
        ui.label(format!(
            "Are you sure? \"{name}\" is deleted, with everything in it, and its window closes. \
             Undo brings it back until StarVizion closes."
        ));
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

#[cfg(test)]
mod tests {
    use eframe::egui::{
        Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, epaint::ClippedShape, vec2,
    };
    use starvizion_model::VizletSummary;

    use super::*;
    use crate::fonts::SystemFonts;
    use crate::own_window::OwnWindowsLink;

    /// The view on a 1200 × 800 screen, with Vizlets that are not loaded.
    struct Bench {
        context: egui::Context,
        library: Library,
        view: LibraryView,
        /// The Vizlets whose pictures the last frame asked for.
        pictures: Vec<VizletId>,
        windows: VizletWindows,
        time: f64,
        /// Every text drawn in the last frame, and where.
        texts: Vec<(String, Rect)>,
    }

    impl Bench {
        fn new(names: &[&str]) -> (Bench, Vec<VizletId>) {
            let vizlets: Vec<VizletSummary> = names
                .iter()
                .map(|name| VizletSummary {
                    id: VizletId::generate(),
                    name: (*name).to_owned(),
                    open_at_start: false,
                })
                .collect();
            let ids = vizlets.iter().map(|vizlet| vizlet.id).collect();
            let mut bench = Bench {
                context: egui::Context::default(),
                library: Library::of(vizlets),
                view: LibraryView::default(),
                pictures: Vec::new(),
                windows: VizletWindows::new(OwnWindowsLink::default(), SystemFonts::none()),
                time: 0.0,
                texts: Vec::new(),
            };
            bench.settle();
            (bench, ids)
        }

        fn frame(&mut self, events: Vec<Event>) -> Option<LibraryAction> {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
                events,
                time: Some(self.time),
                ..RawInput::default()
            };
            self.time += 0.01;
            let mut action = None;
            let mut output = self.context.run_ui(input, |ui| {
                self.pictures.clear();
                let picture_of = &mut |id| {
                    self.pictures.push(id);
                    None
                };
                let view = &mut self.view;
                let asked = view.show(ui, &self.library, &self.windows, picture_of);
                action = asked.or(action.take());
            });
            output.textures_delta.clear();
            self.texts.clear();
            for ClippedShape { shape, .. } in &output.shapes {
                texts_in(shape, &mut self.texts);
            }
            action
        }

        fn settle(&mut self) -> Option<LibraryAction> {
            (0..4).fold(None, |action, _| self.frame(Vec::new()).or(action))
        }

        fn place_of(&self, text: &str) -> Option<Pos2> {
            let found = self.texts.iter().find(|(drawn, _)| drawn == text);
            found.map(|(_, rect)| rect.center())
        }

        fn click_at(&mut self, pos: Pos2) -> Option<LibraryAction> {
            let mut action = self.frame(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                let event = Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                action = self.frame(vec![event]).or(action);
            }
            action
        }

        /// Clicks a card's play button, which has no text to find it by.
        fn play(&mut self, id: VizletId) -> Option<LibraryAction> {
            let button = self
                .context
                .read_response(Id::unique(("vizlet_play", id)))
                .expect("the card is in view");
            let clicked = self.click_at(button.rect.center());
            self.settle().or(clicked)
        }

        fn click(&mut self, text: &str) -> Option<LibraryAction> {
            let pos = self
                .place_of(text)
                .unwrap_or_else(|| panic!("{text} is not on screen: {:?}", self.texts));
            let clicked = self.click_at(pos);
            self.settle().or(clicked)
        }

        fn press(&mut self, key: Key) -> Option<LibraryAction> {
            let pressed = self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
            self.settle().or(pressed)
        }

        fn type_name(&mut self, name: &str) {
            assert_eq!(self.frame(vec![Event::Text(name.to_owned())]), None);
        }
    }

    fn texts_in(shape: &Shape, texts: &mut Vec<(String, Rect)>) {
        match shape {
            Shape::Text(text) => {
                texts.push((text.galley.text().to_owned(), text.visual_bounding_rect()));
            }
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| texts_in(shape, texts)),
            _ => {}
        }
    }

    const MORE: &str = "···";

    #[test]
    fn a_vizlet_is_switched_on_and_off() {
        let (mut bench, ids) = Bench::new(&["Throttle"]);
        assert!(bench.place_of("OFF").is_some());
        assert_eq!(bench.play(ids[0]), Some(LibraryAction::Show(ids[0], true)));

        bench.windows.set_shown(ids[0], true);
        bench.settle();

        assert!(bench.place_of("ON").is_some());
        assert_eq!(bench.play(ids[0]), Some(LibraryAction::Show(ids[0], false)));
    }

    #[test]
    fn a_double_click_opens_a_vizlet() {
        let (mut bench, ids) = Bench::new(&["Throttle", "Stick"]);
        let name = bench.place_of("Stick").unwrap();

        assert_eq!(bench.click_at(name), None);
        assert_eq!(bench.click_at(name), Some(LibraryAction::Open(ids[1])));
        assert_eq!(bench.view.selected(&bench.library), Some(ids[1]));
    }

    #[test]
    fn a_click_selects_one_card_and_a_second_click_none() {
        let (mut bench, ids) = Bench::new(&["Throttle", "Stick"]);
        let selected = |bench: &Bench| bench.view.selected(&bench.library);
        for (name, expected) in [
            ("Throttle", Some(ids[0])),
            ("Stick", Some(ids[1])),
            ("Stick", None),
        ] {
            assert_eq!(bench.click(name), None);
            assert_eq!(selected(&bench), expected);
            // WHY: a click soon after would be the second half of a double-click.
            bench.time += 1.0;
        }

        bench.click("Stick");
        bench.library.remove_vizlet(ids[1]);
        assert_eq!(selected(&bench), None);
    }

    #[test]
    fn the_buttons_make_a_new_vizlet_and_another_like_one() {
        let (mut bench, ids) = Bench::new(&["Stick"]);
        assert_eq!(bench.click("+ New Vizlet"), Some(LibraryAction::New));
        bench.click(MORE);
        let duplicate = LibraryAction::Duplicate(ids[0]);
        assert_eq!(bench.click("Duplicate"), Some(duplicate));

        let (mut bench, _) = Bench::new(&[]);
        assert!(bench.place_of("No Vizlets yet.").is_some());
        assert_eq!(bench.click("+ New Vizlet"), Some(LibraryAction::New));
    }

    #[test]
    fn only_cards_in_view_have_their_pictures_read() {
        let names: Vec<String> = (100..400).map(|number| format!("V{number}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let (bench, ids) = Bench::new(&names);

        assert!(bench.pictures.contains(&ids[0]));
        assert!(bench.pictures.len() < 30, "{}", bench.pictures.len());
        for (_, rect) in &bench.texts {
            assert!(rect.left() >= 0.0 && rect.right() <= 1200.0);
        }
    }

    #[test]
    fn a_new_name_is_kept_when_the_editor_is_opened_while_it_is_typed() {
        let (mut bench, ids) = Bench::new(&["Stick"]);
        bench.click(MORE);
        bench.click("Rename…");
        bench.type_name("Left stick");
        for _ in 0..3 {
            bench.time += 0.01;
            let input = RawInput {
                time: Some(bench.time),
                ..RawInput::default()
            };
            let mut output = bench.context.run_ui(input, |_| {});
            output.textures_delta.clear();
        }
        let renamed = LibraryAction::Rename(ids[0], "Left stick".to_owned());
        assert_eq!(bench.settle(), Some(renamed));
    }

    #[test]
    fn renaming_keeps_a_free_name_and_refuses_a_taken_one() {
        let (mut bench, ids) = Bench::new(&["Stick"]);
        bench.click(MORE);
        bench.click("Rename…");
        bench.type_name("Left stick");
        let renamed = LibraryAction::Rename(ids[0], "Left stick".to_owned());
        assert_eq!(bench.press(Key::Enter), Some(renamed));

        bench.click(MORE);
        bench.click("Rename…");
        bench.type_name("Dropped");
        assert_eq!(bench.press(Key::Escape), None);
        assert!(bench.place_of("Stick").is_some());

        let (mut bench, _) = Bench::new(&["Stick", "Throttle"]);
        bench.click(MORE);
        bench.click("Rename…");
        bench.type_name("Throttle");
        assert_eq!(bench.press(Key::Enter), None);
        assert!(
            bench
                .place_of("⚠ The name \"Throttle\" is already taken.")
                .is_some()
        );
    }

    #[test]
    fn a_vizlet_is_deleted_only_after_the_question() {
        let (mut bench, ids) = Bench::new(&["Stick"]);
        for (answer, expected) in [
            ("Cancel", None),
            ("Delete", Some(LibraryAction::Delete(ids[0]))),
        ] {
            assert_eq!(bench.click(MORE), None);
            assert_eq!(bench.click("Delete…"), None);
            assert!(bench.place_of("Delete this Vizlet?").is_some());
            assert_eq!(bench.click(answer), expected);
            assert!(bench.place_of("Delete this Vizlet?").is_none());
        }
    }
}
