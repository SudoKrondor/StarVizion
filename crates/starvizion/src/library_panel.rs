//! The Library (`docs/ui-layout.md`, Library): what can be used again, as cards. The same panel is the start screen's
//! Library column and the Editor's Library tab, with its filters and its search as they were left.
//!
//! Templates come with StarVizion and cannot be changed or deleted: the Vizlets and HoloFrames of `templates.rs`, an
//! empty node of each kind, a node of each plugin, and an Engram of each shape. The user's own are separate copies in
//! the database ([`UserLibrary`]). Using a card makes a copy: with its + or a double-click, or by dragging the card, a
//! [`SavedSummary`], to where it is to go. What a card can be used for depends on where the panel is, so the app
//! decides that.

use eframe::egui::{
    self, Align2, FontId, Id, Pos2, Rect, Role, Sense, Stroke, TextStyle, TextureHandle, Ui, Vec2,
    WidgetInfo, vec2,
};
use starvizion_model::{
    Engram, ItemId, PRESETS, Part, PartCounts, SavedKind, SavedPlugin, SavedSummary,
    TemplateSummary, UserLibrary,
};
use starvizion_provider_api::Description;

use crate::card::{self, CARD, GAP, NAME, Renaming};
use crate::card_pictures::{PictureOf, Shown};
use crate::graph_editor::{NewNode, new_engram, new_part, parts_counted};
use crate::pieces;
use crate::plugins;
use crate::theme::POSTER;

/// The room for one kind of part on a Cortex's card, and how many go beside each other, clear of the round button.
const PART: Vec2 = vec2(23.0, 14.0);
const PARTS_IN_A_ROW: usize = 3;

/// What the user asked for in the Library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanelAction {
    /// Make a copy of it where the user is.
    Use(SavedSummary),
    /// Give it this name, already checked and not its name now.
    Rename(ItemId, String),
    /// Delete it; for a Vizlet or a HoloFrame the user has confirmed.
    Delete(ItemId),
    /// Export it to a file.
    Export(ItemId),
    /// Ask for files to import.
    Import,
}

/// Which kinds of things show.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Shelf {
    #[default]
    Vizlets,
    Nodes,
    Cortexes,
}

impl Shelf {
    fn of(kind: SavedKind) -> Shelf {
        match kind {
            SavedKind::Vizlet | SavedKind::HoloFrame => Shelf::Vizlets,
            SavedKind::Cortex => Shelf::Cortexes,
            SavedKind::Synapse
            | SavedKind::Engram
            | SavedKind::Kinesis
            | SavedKind::Glia
            | SavedKind::Plugin => Shelf::Nodes,
        }
    }
}

/// Whose things show.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Whose {
    #[default]
    Template,
    User,
}

pub struct LibraryPanel {
    shelf: Shelf,
    whose: Whose,
    search: String,
    /// The nodes that come with StarVizion, made anew at each start.
    templates: Vec<Part>,
    /// The Vizlets that come with StarVizion, which are in the database.
    vizlets: Vec<TemplateSummary>,
    /// The HoloFrames, which are there too.
    holoframes: Vec<TemplateSummary>,
    renaming: Option<Renaming<ItemId>>,
    /// The Vizlet or HoloFrame the user is asked about deleting.
    deleting: Option<ItemId>,
    /// Why something was refused, until it is dismissed.
    refused: Option<String>,
    /// What was exported or imported last, until it is dismissed.
    done: Option<String>,
}

/// One card.
struct Card<'a> {
    summary: SavedSummary,
    /// The template of an Engram, whose picture is in no database.
    engram: Option<&'a Engram>,
    is_template: bool,
    /// What it is for and what it needs; empty for all but a template of a Vizlet or a HoloFrame.
    description: &'a str,
}

impl Card<'_> {
    /// Asks for what there is to see of it: one picture, or one for each of the first Vizlets in a HoloFrame.
    fn pictures(&self, picture_of: &mut PictureOf<'_>) -> Vec<Option<TextureHandle>> {
        let SavedSummary { id, kind, .. } = self.summary;
        if !has_picture(kind) {
            return Vec::new();
        }
        if let Some(engram) = self.engram {
            return vec![picture_of(Shown::Template(id, engram))];
        }
        let pictured = self.summary.pictured().into_iter();
        let pictured = pictured.take(card::MOST_PICTURES);
        pictured.map(|id| picture_of(Shown::Item(id))).collect()
    }
}

/// An empty node of each kind, a node of each plugin in `plugins`, and an Engram of each shape in
/// the shape picker.
fn templates(plugins: &[&Description]) -> Vec<Part> {
    let nodes = [
        (NewNode::Synapse, "Synapse"),
        (NewNode::Kinesis, "Kinesis"),
        (NewNode::Glia, "Glia"),
    ];
    let nodes = nodes.map(|(new, name)| new_part(new).copy(name));
    let plugins = plugins.iter().map(|description| {
        let node = plugins::new_node(description);
        Part::Plugin(SavedPlugin::new(&description.name, node))
    });
    let engrams = PRESETS
        .iter()
        .map(|preset| Part::Engram(new_engram(preset.name(), preset)));
    nodes.into_iter().chain(plugins).chain(engrams).collect()
}

impl LibraryPanel {
    /// The panel as it starts, with a template card for each of `plugins`.
    pub fn new(plugins: &[&Description]) -> LibraryPanel {
        LibraryPanel {
            shelf: Shelf::default(),
            whose: Whose::default(),
            search: String::new(),
            templates: templates(plugins),
            vizlets: Vec::new(),
            holoframes: Vec::new(),
            renaming: None,
            deleting: None,
            refused: None,
            done: None,
        }
    }

    /// The template of a node with this id.
    pub fn template(&self, id: ItemId) -> Option<&Part> {
        self.templates.iter().find(|part| part.id() == id)
    }

    /// Shows `templates`, which are Vizlets and HoloFrames, as those under Vizlets.
    pub fn set_whole_templates(&mut self, templates: Vec<TemplateSummary>) {
        let is_vizlet = |template: &TemplateSummary| template.saved.kind == SavedKind::Vizlet;
        (self.vizlets, self.holoframes) = templates.into_iter().partition(is_vizlet);
    }

    pub fn template_vizlets(&self) -> &[TemplateSummary] {
        &self.vizlets
    }

    /// The templates of HoloFrames and of Vizlets.
    pub fn whole_templates(&self) -> impl Iterator<Item = &TemplateSummary> {
        self.holoframes.iter().chain(&self.vizlets)
    }

    /// The template of a HoloFrame or a Vizlet with this id.
    pub fn whole_template(&self, id: ItemId) -> Option<&TemplateSummary> {
        self.whole_templates()
            .find(|template| template.saved.id == id)
    }

    /// Says above the cards why something was not done.
    pub fn refuse(&mut self, message: String) {
        tracing::warn!("{message}");
        self.done = None;
        self.refused = Some(message);
    }

    /// Says above the cards that something was done, in place of what was said there.
    pub fn say_done(&mut self, message: String) {
        self.refused = None;
        self.done = Some(message);
    }

    /// Takes that away: something was undone.
    pub fn forget_done(&mut self) {
        self.done = None;
    }

    /// Something was done, so what was refused before no longer matters.
    pub fn accepted(&mut self) {
        self.refused = None;
    }

    /// Shows the user's own things of this kind, one of which was just saved.
    pub fn show_saved(&mut self, kind: SavedKind) {
        self.shelf = Shelf::of(kind);
        self.whose = Whose::User;
        self.search.clear();
        self.refused = None;
    }

    /// `picture_of` is asked only for the cards in view.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        saved: &UserLibrary,
        picture_of: &mut PictureOf<'_>,
    ) -> Option<PanelAction> {
        let import = self.filters(ui).then_some(PanelAction::Import);
        card::refusal(ui, &mut self.refused);
        card::done(ui, &mut self.done);
        ui.add_space(4.0);
        // WHY: taken out while the cards borrow them and the rest of the panel changes.
        let nodes = std::mem::take(&mut self.templates);
        let vizlets = std::mem::take(&mut self.vizlets);
        let holoframes = std::mem::take(&mut self.holoframes);
        let templates = ([&holoframes[..], &vizlets[..]], &nodes[..]);
        let action = self.cards(ui, saved, templates, picture_of);
        (self.templates, self.vizlets, self.holoframes) = (nodes, vizlets, holoframes);
        paint_dragged(ui);
        self.ask_about_deleting(ui, saved).or(action).or(import)
    }

    /// The filters and the search, and the button to import, which was clicked if this returns `true`.
    fn filters(&mut self, ui: &mut Ui) -> bool {
        let import = ui.horizontal_wrapped(|ui| {
            for (shelf, label) in [
                (Shelf::Vizlets, "Vizlets"),
                (Shelf::Nodes, "Nodes"),
                (Shelf::Cortexes, "Cortexes"),
            ] {
                ui.selectable_value(&mut self.shelf, shelf, label);
            }
            ui.separator();
            ui.selectable_value(&mut self.whose, Whose::Template, "Template");
            ui.selectable_value(&mut self.whose, Whose::User, "User");
            ui.separator();
            card::import_button(ui)
        });
        let search = egui::TextEdit::singleline(&mut self.search)
            .id(Id::unique("library_search"))
            .desired_width(f32::INFINITY)
            .hint_text("Search library…");
        ui.add(search);
        import.inner
    }

    /// What the filters and the search leave: templates of HoloFrames and then of Vizlets by name, those of nodes in
    /// their own order.
    fn found<'a>(
        &self,
        saved: &UserLibrary,
        (whole, nodes): ([&'a [TemplateSummary]; 2], &'a [Part]),
    ) -> Vec<Card<'a>> {
        let search = self.search.trim().to_lowercase();
        let wanted = |kind: SavedKind, name: &str| {
            Shelf::of(kind) == self.shelf && name.to_lowercase().contains(&search)
        };
        match self.whose {
            Whose::Template => {
                let whole = (whole.into_iter().flatten())
                    .filter(|template| wanted(template.saved.kind, &template.saved.name))
                    .map(|template| Card {
                        summary: template.saved.clone(),
                        engram: None,
                        is_template: true,
                        description: &template.description,
                    });
                let nodes = (nodes.iter())
                    .filter(|part| wanted(part.kind(), part.name()))
                    .map(|part| Card {
                        summary: SavedSummary {
                            id: part.id(),
                            kind: part.kind(),
                            name: part.name().to_owned(),
                            parts: PartCounts::default(),
                            vizlets: Vec::new(),
                        },
                        engram: match part {
                            Part::Engram(engram) => Some(engram),
                            _ => None,
                        },
                        is_template: true,
                        description: "",
                    });
                whole.chain(nodes).collect()
            }
            Whose::User => saved
                .saved()
                .iter()
                .filter(|saved| wanted(saved.kind, &saved.name))
                .map(|saved| Card {
                    summary: saved.clone(),
                    engram: None,
                    is_template: false,
                    description: "",
                })
                .collect(),
        }
    }

    fn cards(
        &mut self,
        ui: &mut Ui,
        saved: &UserLibrary,
        templates: ([&[TemplateSummary]; 2], &[Part]),
        picture_of: &mut PictureOf<'_>,
    ) -> Option<PanelAction> {
        let found = self.found(saved, templates);
        if found.is_empty() {
            ui.weak(match (self.search.trim().is_empty(), self.whose) {
                (false, _) => "Nothing matches.",
                (true, Whose::User) => "Nothing of yours here yet.",
                (true, Whose::Template) => "No templates yet.",
            });
            return None;
        }
        let mut action = None;
        // WHY: in a scope, so the spacing stays the cards'.
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(GAP);
            let in_a_row = card::in_a_row(ui.available_width());
            let rows = found.len().div_ceil(in_a_row);
            egui::ScrollArea::vertical()
                .id_salt("library_cards")
                .auto_shrink(false)
                .show_rows(ui, CARD + NAME, rows, |ui, rows| {
                    let shown = found.chunks(in_a_row).skip(rows.start);
                    for row in shown.take(rows.len()) {
                        ui.horizontal(|ui| {
                            for card in row {
                                let pictures = card.pictures(picture_of);
                                let done = self.card(ui, saved, card, &pictures);
                                action = done.or(action.take());
                            }
                        });
                    }
                });
        });
        action
    }

    fn card(
        &mut self,
        ui: &mut Ui,
        saved: &UserLibrary,
        card: &Card<'_>,
        pictures: &[Option<TextureHandle>],
    ) -> Option<PanelAction> {
        let SavedSummary { id, kind, name, .. } = &card.summary;
        let size = vec2(CARD, CARD + NAME);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        // WHY: an id of its own, so a card scrolled out of view while it is dragged stays dragged.
        let id_of_card = Id::unique(("library_card", *id));
        let response = ui.interact(rect, id_of_card, Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        let poster = Rect::from_min_size(rect.min, Vec2::splat(CARD));
        card::paint(ui, rect, poster, pictures, false);
        if let Some(what) = what_it_does(*kind) {
            paint_words(ui, poster, what);
        }
        let in_it = words_for(&card.summary);
        if pictures.iter().any(Option::is_some) {
            paint_parts(ui, poster, card.summary.parts);
        } else {
            paint_words(ui, poster, &in_it);
        }
        let tag = word_of(*kind).to_uppercase();
        card::paint_badge(ui, poster, &tag, POSTER.kind_words, POSTER.kind);
        let mut action = self.name(ui, saved, card, rect.with_min_y(poster.bottom()));
        if response.drag_started() {
            egui::DragAndDrop::set_payload(ui.ctx(), card.summary.clone());
        }
        if response.double_clicked() {
            action = Some(PanelAction::Use(card.summary.clone()));
        }
        let hovered = ui.rect_contains_pointer(rect);
        // WHY: before the buttons on the card, whose own hints are then the ones to show.
        response.on_hover_ui(|ui| {
            if !card.description.is_empty() {
                ui.label(card.description);
            }
            if !in_it.is_empty() {
                ui.label(&in_it);
            }
            ui.label("Double-click or drag to use a copy");
        });
        if use_button(ui, poster, *id, hovered) {
            action = Some(PanelAction::Use(card.summary.clone()));
        }
        if card.is_template {
            return action;
        }
        self.menu(ui, poster, card).or(action)
    }

    /// The name under the picture, or the field to type a new one in.
    fn name(
        &mut self,
        ui: &mut Ui,
        saved: &UserLibrary,
        card: &Card<'_>,
        strip: Rect,
    ) -> Option<PanelAction> {
        let SavedSummary { id, name, .. } = &card.summary;
        let typed = card::name(ui, strip, (*id, name), &mut self.renaming)?;
        match saved.new_name(*id, &typed) {
            Ok(new) => new.map(|new| PanelAction::Rename(*id, new)),
            Err(error) => {
                self.refuse(error.to_string());
                None
            }
        }
    }

    /// The "···" menu, on the user's own cards only.
    fn menu(&mut self, ui: &mut Ui, poster: Rect, card: &Card<'_>) -> Option<PanelAction> {
        let SavedSummary { id, kind, name, .. } = &card.summary;
        let button = card::more_button(ui, poster, Id::unique(("library_menu", *id)));
        let mut action = None;
        egui::Popup::menu(&button).show(|ui| {
            if ui.button("Rename…").clicked() {
                self.refused = None;
                self.renaming = Some(Renaming::new(*id, name));
            }
            if kind.file_ending().is_some() && ui.button("Export…").clicked() {
                action = Some(PanelAction::Export(*id));
            }
            // WHY: only a Vizlet and a HoloFrame have the question (D80), and Undo brings the others back.
            if matches!(kind, SavedKind::Vizlet | SavedKind::HoloFrame) {
                if ui.button("Delete…").clicked() {
                    self.deleting = Some(*id);
                }
            } else if ui.button("Delete").clicked() {
                action = Some(PanelAction::Delete(*id));
            }
        });
        action
    }

    /// The question before a saved Vizlet or HoloFrame is deleted, while it is open.
    fn ask_about_deleting(&mut self, ui: &mut Ui, saved: &UserLibrary) -> Option<PanelAction> {
        let id = self.deleting?;
        let Some(asked) = saved.get(id) else {
            self.deleting = None;
            return None;
        };
        let made_from_it = match asked.kind {
            SavedKind::HoloFrame => "HoloFrames and Vizlets",
            _ => "Vizlets",
        };
        let text = format!(
            "Are you sure? \"{}\" is deleted from the Library. {made_from_it} made from it stay. \
             Undo brings it back until StarVizion closes.",
            asked.name
        );
        let title = "Delete this from the Library?";
        let confirmed = card::confirm_delete(ui, "library_delete_saved_modal", title, &text)?;
        self.deleting = None;
        confirmed.then_some(PanelAction::Delete(id))
    }
}

/// The product's word for a kind.
pub fn word_of(kind: SavedKind) -> &'static str {
    match kind {
        SavedKind::Vizlet => "Vizlet",
        SavedKind::HoloFrame => "HoloFrame",
        SavedKind::Cortex => "Cortex",
        SavedKind::Synapse => "Synapse",
        SavedKind::Engram => "Engram",
        SavedKind::Kinesis => "Kinesis",
        SavedKind::Glia => "Glia",
        SavedKind::Plugin => "Plugin",
    }
}

/// "Gauge is an Engram.", the start of why a card does not go somewhere.
pub fn what_it_is(card: &SavedSummary) -> String {
    let article = match card.kind {
        SavedKind::Engram => "an",
        _ => "a",
    };
    format!("{} is {article} {}.", card.name, word_of(card.kind))
}

/// Whether there is something to see of it.
fn has_picture(kind: SavedKind) -> bool {
    what_it_does(kind).is_none()
}

/// What the card says in place of a picture, for what draws nothing by itself.
fn what_it_does(kind: SavedKind) -> Option<&'static str> {
    match kind {
        SavedKind::Vizlet | SavedKind::HoloFrame | SavedKind::Cortex | SavedKind::Engram => None,
        SavedKind::Synapse => Some("Signals change a drawing"),
        SavedKind::Kinesis => Some("Places, turns and scales a drawing"),
        SavedKind::Glia => Some("Gives a drawing its effects"),
        SavedKind::Plugin => Some("Data from a program, read by name in formulas"),
    }
}

/// "1 Device", "2 Synapses": what is in a Cortex, a line for each kind; "3 Vizlets" for a HoloFrame; empty for anything
/// else.
fn words_for(summary: &SavedSummary) -> String {
    if summary.kind == SavedKind::HoloFrame {
        return match summary.vizlets.len() {
            0 => "No Vizlets in it".to_owned(),
            1 => "1 Vizlet".to_owned(),
            count => format!("{count} Vizlets"),
        };
    }
    let lines = parts_counted(summary.parts).map(|(_, count, word)| format!("{count} {word}"));
    lines.collect::<Vec<_>>().join("\n")
}

/// The same as small pieces with their counts, at the bottom left over the picture.
fn paint_parts(ui: &Ui, poster: Rect, parts: PartCounts) {
    let parts: Vec<_> = parts_counted(parts).collect();
    let painter = ui.painter();
    let rows = parts.chunks(PARTS_IN_A_ROW);
    let top = poster.bottom() - card::INSET - PART.y * rows.len() as f32;
    for (row, parts) in rows.enumerate() {
        let corner = Pos2::new(poster.left() + card::INSET, top + PART.y * row as f32);
        let behind = Rect::from_min_size(corner, vec2(PART.x * parts.len() as f32, PART.y));
        painter.rect_filled(behind, 3.0, POSTER.badge);
        for (at, &(nib, count, _)) in parts.iter().enumerate() {
            let left = corner + vec2(PART.x * at as f32 + 2.0, PART.y / 2.0);
            let nib_rect = Rect::from_min_size(left - vec2(0.0, 4.5), Vec2::splat(9.0));
            pieces::paint_nib(painter, nib, nib_rect);
            let font = TextStyle::Small.resolve(ui.style());
            let count = count.to_string();
            let beside = left + vec2(11.0, 0.0);
            painter.text(beside, Align2::LEFT_CENTER, count, font, POSTER.sign);
        }
    }
}

fn paint_words(ui: &Ui, poster: Rect, words: &str) {
    let painter = ui.painter();
    let font = FontId::proportional(12.0);
    let wrap = poster.width() - 4.0 * card::INSET;
    let words = painter.layout(words.to_owned(), font, POSTER.sign, wrap);
    let at = Align2::CENTER_CENTER.anchor_size(poster.center(), words.size());
    painter.galley(at.min, words, POSTER.sign);
}

/// The round + on a card under the pointer. Returns whether it was clicked.
fn use_button(ui: &Ui, poster: Rect, id: ItemId, card_hovered: bool) -> bool {
    let rect = card::round_button_rect(poster);
    let id = Id::unique(("library_use", id));
    let button = card::button_over(ui, rect, id, "Use a copy");
    if card_hovered || button.has_focus() {
        card::paint_round_button(ui, &button);
        let (centre, sign) = (rect.center(), Stroke::new(2.0, POSTER.play_sign));
        for arm in [vec2(6.0, 0.0), vec2(0.0, 6.0)] {
            ui.painter()
                .line_segment([centre - arm, centre + arm], sign);
        }
    }
    button.clicked()
}

/// The name of the card being dragged, at the pointer.
fn paint_dragged(ui: &Ui) {
    let context = ui.ctx();
    let Some(card) = egui::DragAndDrop::payload::<SavedSummary>(context) else {
        return;
    };
    card::paint_dragged(context, &card.name);
}
