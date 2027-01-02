//! The LIBRARY, the landing page (`docs/ui-layout.md`, Library View): Vizlets, HoloFrames and Library, in thirds. The
//! Vizlets are cards with a still picture of what each last drew (`card_pictures.rs`): its On/Off button switches its
//! window on or off, a click selects it, a double-click opens it in the Editor, and its "···" menu renames, duplicates,
//! saves, exports or deletes it. A Vizlet card dragged from the Library (`library_panel.rs`) onto the Vizlets makes one
//! there, and a HoloFrame card dragged onto the HoloFrames one there. The HoloFrames in the middle are in
//! `holoframe_cards.rs`; a Vizlet's card dragged there goes into one. Follow HoloFrame is beside On/Off (D125).

use eframe::egui::{
    self, Id, Rect, Role, Sense, StrokeKind, TextureHandle, Ui, Vec2, WidgetInfo, vec2,
};
use starvizion_model::{Library, SavedKind, SavedSummary, UserLibrary, VizletId};

use crate::card::{self, CARD, GAP, NAME, Renaming};
use crate::card_pictures::{PictureOf, Shown};
use crate::follow::{self, Follow};
use crate::graph_editor::window_controls::{self, ROUND};
use crate::holoframe_cards::{DraggedVizlet, HoloFrameAction, HoloFrameCards};
use crate::library_panel::{LibraryPanel, PanelAction};
use crate::theme::{self, POSTER};
use crate::vizlet_windows::VizletWindows;

/// What the user asked for in the LIBRARY.
#[derive(Debug, Clone, PartialEq)]
pub enum LibraryAction {
    /// Make a new Vizlet and open it in the Editor.
    New,
    /// Open the Vizlet in the Editor.
    Open(VizletId),
    /// Switch its window on (`true`) or off.
    Switch(VizletId, bool),
    /// Make another one like it.
    Duplicate(VizletId),
    /// Delete it; the user has confirmed.
    Delete(VizletId),
    /// Give it this name, already checked and not its name now.
    Rename(VizletId, String),
    /// Save a copy of it to the Library.
    Save(VizletId),
    /// Export it to a file.
    Export(VizletId),
    /// Ask for files to import.
    Import,
    /// Something in the Library column.
    Panel(PanelAction),
    /// A card from the Library was dropped on this column.
    Dropped(SavedSummary, Column),
    /// Something in the HoloFrames column.
    HoloFrame(HoloFrameAction),
}

/// A column that a card from the Library can be dropped on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Vizlets,
    HoloFrames,
}

impl Column {
    pub fn takes(self, kind: SavedKind) -> bool {
        match self {
            Column::Vizlets => kind == SavedKind::Vizlet,
            Column::HoloFrames => kind == SavedKind::HoloFrame,
        }
    }
}

/// One card's Vizlet, as it is now.
struct Card<'a> {
    id: VizletId,
    name: &'a str,
    on: bool,
    follow: Follow,
    /// What hides it, while it is on and hidden.
    hidden: Option<String>,
    selected: bool,
    picture: Option<TextureHandle>,
}

/// What the LIBRARY remembers while StarVizion runs, also while the Editor shows.
#[derive(Default)]
pub struct LibraryView {
    selected: Option<VizletId>,
    renaming: Option<Renaming<VizletId>>,
    /// Why a name or a file was refused, until dismissed or the next "Rename…".
    refused: Option<String>,
    /// What was exported or imported last, until dismissed.
    done: Option<String>,
    /// The Vizlet the user is asked about deleting.
    deleting: Option<VizletId>,
    pub holoframes: HoloFrameCards,
}

impl LibraryView {
    /// The Vizlet whose card is selected, if it is still there.
    pub fn selected(&self, library: &Library) -> Option<VizletId> {
        self.selected.filter(|&id| library.has_vizlet(id))
    }

    pub fn select(&mut self, id: VizletId) {
        self.selected = Some(id);
    }

    /// Says above the Vizlets that something was done, in place of what was said there.
    pub fn say_done(&mut self, message: String) {
        self.refused = None;
        self.done = Some(message);
    }

    /// Takes that away: something was undone.
    pub fn forget_done(&mut self) {
        self.done = None;
        self.holoframes.forget_done();
    }

    /// Says above the Vizlets why something was not done.
    pub fn refuse(&mut self, message: String) {
        tracing::warn!("{message}");
        self.done = None;
        self.refused = Some(message);
    }

    #[cfg(test)]
    pub fn has_refused(&self) -> bool {
        self.refused.is_some()
    }

    /// `panel` is the Library column, which shows `saved`. `picture_of` gives the picture on a
    /// card, and is asked only for the cards in view.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        library: &Library,
        windows: &VizletWindows,
        (panel, saved): (&mut LibraryPanel, &UserLibrary),
        picture_of: &mut PictureOf<'_>,
    ) -> Option<LibraryAction> {
        let third = ui.available_width() / 3.0;
        let vizlets = egui::Panel::left("start_vizlets")
            .resizable(false)
            .exact_size(third)
            .show(ui, |ui| self.vizlets(ui, library, windows, picture_of));
        let in_panel = egui::Panel::right("start_library")
            .resizable(false)
            .exact_size(third)
            .show(ui, |ui| {
                heading(ui, "Library");
                panel.show(ui, saved, picture_of)
            })
            .inner;
        // WHY: the frame of the panels beside it, or its heading would sit lower than theirs.
        let frame = egui::Frame::side_top_panel(ui.style());
        let holoframes = egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            heading(ui, "HoloFrames");
            self.holoframes.show(ui, library, windows)
        });
        if let Some(dragged) = egui::DragAndDrop::payload::<DraggedVizlet>(ui.ctx()) {
            card::paint_dragged(ui.ctx(), &dragged.name);
        }
        let columns = [
            (Column::Vizlets, vizlets.response.rect),
            (Column::HoloFrames, holoframes.response.rect),
        ];
        self.ask_about_deleting(ui, library)
            .or(vizlets.inner)
            .or(in_panel.map(LibraryAction::Panel))
            .or(holoframes.inner.map(LibraryAction::HoloFrame))
            .or_else(|| dropped(ui, columns))
    }

    fn vizlets(
        &mut self,
        ui: &mut Ui,
        library: &Library,
        windows: &VizletWindows,
        picture_of: &mut PictureOf<'_>,
    ) -> Option<LibraryAction> {
        heading(ui, "Vizlets");
        let mut action = None;
        ui.horizontal(|ui| {
            if ui.button("+ New Vizlet").clicked() {
                action = Some(LibraryAction::New);
            }
            if card::import_button(ui) {
                action = Some(LibraryAction::Import);
            }
        });
        card::refusal(ui, &mut self.refused);
        card::done(ui, &mut self.done);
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
        let in_a_row = card::in_a_row(ui.available_width());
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
                                on: windows.is_on(id),
                                follow: Follow::of(library, id),
                                hidden: windows.why_hidden(id, library),
                                selected: self.selected == Some(id),
                                picture: picture_of(Shown::Item(id.into())),
                            };
                            let done = self.card(ui, library, &card);
                            action = done.or(action.take());
                        }
                    });
                }
            });
        action
    }

    fn card(&mut self, ui: &mut Ui, library: &Library, card: &Card<'_>) -> Option<LibraryAction> {
        let (rect, _) = ui.allocate_exact_size(vec2(CARD, CARD + NAME), Sense::hover());
        // WHY: an id of its own, so a card scrolled out of view while it is dragged stays dragged.
        let id_of_card = Id::unique(("vizlet_card", card.id));
        let response = ui.interact(rect, id_of_card, Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, card.selected, card.name));
        let poster = Rect::from_min_size(rect.min, Vec2::splat(CARD));
        let picture = std::slice::from_ref(&card.picture);
        card::paint(ui, rect, poster, picture, card.selected);
        let (word, colour) = card::state_words(card.on, card.hidden.is_some());
        let badge = card::paint_badge(ui, poster, word, colour, POSTER.badge);
        let mut action = self.name(ui, library, card, rect.with_min_y(poster.bottom()));
        if response.drag_started() {
            let (id, name) = (card.id, card.name.to_owned());
            egui::DragAndDrop::set_payload(ui.ctx(), DraggedVizlet { id, name });
        }
        let clicked = response.clicked();
        let opened = response.double_clicked();
        // WHY: before the buttons on the card, whose own hints are then the ones to show.
        response.on_hover_text(
            "Double-click to open it in the Editor. Drag it onto a HoloFrame to put it in.",
        );
        if let Some(why) = &card.hidden {
            let id = Id::unique(("vizlet_hidden", card.id));
            ui.interact(badge, id, Sense::hover()).on_hover_text(why);
        }
        if opened {
            self.selected = Some(card.id);
            action = Some(LibraryAction::Open(card.id));
        } else if clicked {
            self.selected = (!card.selected).then_some(card.id);
        }
        action = on_off_buttons(ui, poster, card).or(action);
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
        let typed = card::name(ui, strip, (card.id, card.name), &mut self.renaming)?;
        match library.new_name_of_vizlet(card.id, &typed) {
            Ok(new) => new.map(|new| LibraryAction::Rename(card.id, new)),
            Err(error) => {
                self.refuse(error.to_string());
                None
            }
        }
    }

    fn menu(&mut self, ui: &mut Ui, poster: Rect, card: &Card<'_>) -> Option<LibraryAction> {
        let button = card::more_button(ui, poster, Id::unique(("vizlet_menu", card.id)));
        let mut action = None;
        egui::Popup::menu(&button).show(|ui| {
            if ui.button("Rename…").clicked() {
                self.refused = None;
                self.renaming = Some(Renaming::new(card.id, card.name));
            }
            if ui.button("Duplicate").clicked() {
                action = Some(LibraryAction::Duplicate(card.id));
            }
            if ui.button("Save to Library").clicked() {
                action = Some(LibraryAction::Save(card.id));
            }
            if ui.button("Export…").clicked() {
                action = Some(LibraryAction::Export(card.id));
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
        let Some(name) = library.vizlet_name(id) else {
            self.deleting = None;
            return None;
        };
        let text = format!(
            "Are you sure? \"{name}\" is deleted, with everything in it, and its window closes. \
             {}Undo brings it back until StarVizion closes.",
            in_holoframes(library, id)
        );
        let title = "Delete this Vizlet?";
        let confirmed = card::confirm_delete(ui, "library_delete_vizlet_modal", title, &text)?;
        self.deleting = None;
        confirmed.then_some(LibraryAction::Delete(id))
    }
}

/// Which HoloFrames a Vizlet that is to be deleted is in, for the question before that; nothing if it is in none.
fn in_holoframes(library: &Library, vizlet: VizletId) -> String {
    let with_it = follow::named(&library.holoframes_with(vizlet));
    with_it.map_or_else(String::new, |holoframes| {
        format!("It is also taken out of the {holoframes}. ")
    })
}

fn heading(ui: &mut Ui, title: &str) {
    ui.heading(title);
    ui.separator();
}

/// The columns while a card from the Library is dragged: the one that takes it is outlined, and
/// one under the pointer that does not is red. Returns the card once it is dropped on one.
fn dropped(ui: &Ui, columns: [(Column, Rect); 2]) -> Option<LibraryAction> {
    let card = egui::DragAndDrop::payload::<SavedSummary>(ui.ctx())?;
    let (pointer, released) =
        ui.input(|input| (input.pointer.interact_pos(), input.pointer.any_released()));
    let mut on = None;
    for (column, rect) in columns {
        let over = pointer.is_some_and(|pos| rect.contains(pos));
        let colour = match (column.takes(card.kind), over) {
            (true, _) => theme::palette(ui.ctx()).hot,
            (false, true) => ui.visuals().error_fg_color,
            (false, false) => continue,
        };
        let painter = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            Id::unique("library_drop"),
        ));
        painter.rect_stroke(rect, 0.0, (2.0, colour), StrokeKind::Inside);
        on = over.then_some(column).or(on);
    }
    let column = on.filter(|_| released)?;
    Some(LibraryAction::Dropped((*card).clone(), column))
}

/// Space between the two round buttons on a card.
const BETWEEN: f32 = 6.0;

/// The round buttons for whether the Vizlet follows its HoloFrames and whether it is on.
fn on_off_buttons(ui: &Ui, poster: Rect, card: &Card<'_>) -> Option<LibraryAction> {
    let middle = card::round_button_rect(poster).center();
    let power = Rect::from_center_size(middle, Vec2::splat(ROUND));
    let follow = power.translate(vec2(-ROUND - BETWEEN, 0.0));
    // WHY: the picture can have any colour, and one that is grayed out lets it through.
    let behind = power.union(follow).expand(BETWEEN / 2.0);
    ui.painter().rect_filled(behind, 4.0, POSTER.back);

    let id = Id::unique(("vizlet_follow", card.id));
    if window_controls::follow_button(ui, follow, id, &card.follow)
        .is_some_and(|button| button.clicked())
    {
        let action = HoloFrameAction::Follow(card.id, !card.follow.is_on());
        return Some(LibraryAction::HoloFrame(action));
    }
    let id = Id::unique(("vizlet_on_off", card.id));
    let button = window_controls::vizlet_power_button(ui, power, id, card.on, &card.follow);
    let is_clicked = button.is_some_and(|button| button.clicked());
    is_clicked.then_some(LibraryAction::Switch(card.id, !card.on))
}

#[cfg(test)]
mod tests {
    use eframe::egui::{
        Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, epaint::ClippedShape,
        vec2,
    };
    use starvizion_model::{ItemId, VizletSummary};

    use super::*;
    use crate::fonts::SystemFonts;
    use crate::own_window::OwnWindowsLink;

    /// The view on a 1200 × 800 screen, with Vizlets that are not loaded.
    struct Bench {
        context: egui::Context,
        library: Library,
        view: LibraryView,
        panel: LibraryPanel,
        saved: UserLibrary,
        /// The cards whose pictures the last frame asked for.
        pictures: Vec<ItemId>,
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
                context: crate::theme::main_window_context(),
                library: Library::of(vizlets),
                view: LibraryView::default(),
                panel: LibraryPanel::new(&[]),
                saved: UserLibrary::default(),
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
                let picture_of = &mut |shown: Shown<'_>| {
                    let (Shown::Item(id) | Shown::Template(id, _)) = shown;
                    self.pictures.push(id);
                    None
                };
                let (view, panel) = (&mut self.view, (&mut self.panel, &self.saved));
                let asked = view.show(ui, &self.library, &self.windows, panel, picture_of);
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

        /// Clicks a card's On/Off button, which has no text to find it by.
        fn click_power(&mut self, id: VizletId) -> Option<LibraryAction> {
            let button = self
                .context
                .read_response(Id::unique(("vizlet_on_off", id)))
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
        assert_eq!(
            bench.click_power(ids[0]),
            Some(LibraryAction::Switch(ids[0], true))
        );

        bench.windows.switch(ids[0], true);
        bench.settle();

        assert!(bench.place_of("ON").is_some());
        assert_eq!(
            bench.click_power(ids[0]),
            Some(LibraryAction::Switch(ids[0], false))
        );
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

        assert!(bench.pictures.contains(&ids[0].into()));
        assert!(bench.pictures.len() < 30, "{}", bench.pictures.len());
        // WHY: the search field is empty, and an empty text is nowhere.
        for (_, rect) in bench.texts.iter().filter(|(text, _)| !text.is_empty()) {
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
