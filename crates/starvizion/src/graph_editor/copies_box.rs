//! Copies on a Synapse's node (D73), a section under its property rows that folds (D102). Its title
//! has the switch and, folded, what the box gives. Open, it has a button for each Engram plugged
//! straight in and each word for copies, which are dragged into the Multiplier box or
//! double-clicked, the box, and what it gives.

use std::fmt::Debug;
use std::hash::Hash;

use eframe::egui::text::{CCursor, CCursorRange, LayoutJob};
use eframe::egui::text_edit::TextEditOutput;
use eframe::egui::{
    self, Align, FontSelection, Id, Key, Layout, RichText, ScrollArea, TextBuffer, TextEdit, Ui,
};
use starvizion_model::{NodeId, Section, ValueType};

use super::engram_node::{fold_line_of, section_id, title};
use super::{Edits, Viewer, synapse_at};
use crate::engram_rows::Switches;
use crate::graph_view::Nib;
use crate::multiplier::{self, SPREAD, Status};
use crate::pieces::{self, NIB_SIZE};
use crate::theme;

/// How many lines the box shows at least.
const ROWS: usize = 3;
/// The name of the switch, as its id and its title have it.
const COPIES: &str = "Copies";
/// The words for copies, each with what it is.
const WORDS: [(&str, &str); 7] = [
    ("copy", "which copy this is: 1, 2, 3 and on"),
    ("copies", "how many copies there are"),
    ("column", "which column this copy is in, from 1"),
    ("columns", "how many columns there are"),
    ("row", "which row this copy is in, from 1"),
    ("rows", "how many rows there are"),
    (
        SPREAD,
        "spread(which, how many, distance): an even space between copies, around the middle",
    ),
];

/// A button being dragged to the Multiplier box, and how it looks.
#[derive(Debug, Clone)]
pub(super) struct DraggedCopy {
    piece: CopyPiece,
    pub(super) label: String,
    pub(super) nib: Nib,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CopyPiece {
    /// An Engram, by its name in the box: a new block.
    Engram,
    /// A word for a formula.
    Word,
}

/// The id of the button `label` of the Synapse at `model`.
fn button_id(drawn_in: impl Hash + Debug, model: NodeId, label: &str) -> Id {
    Id::unique(("copies_button", drawn_in, model, label))
}

/// The id of the Multiplier box of the Synapse at `model`.
fn box_id(drawn_in: impl Hash + Debug, model: NodeId) -> Id {
    Id::unique(("multiplier_box", drawn_in, model))
}

/// The switch of Copies, under `id`. Returns whether it was clicked.
pub fn switch(ui: &mut Ui, id: Id, on: bool) -> bool {
    let tip = match on {
        true => "Copies: on. Switch off to draw every Engram once. What is in the box is kept.",
        false => {
            "Copies: draws an Engram several times, each copy with its own place, size and so on."
        }
    };
    let mut switches = Switches::new(id, on.then(|| COPIES.to_owned()).into_iter());
    switches.show_saying(ui, COPIES, tip);
    switches.flipped().is_some()
}

/// The Multiplier box, as wide as there is room: its lines do not wrap, so that each stays under its
/// Engram, and a long one scrolls. Enter starts the next line two spaces in.
pub fn text_box(ui: &mut Ui, id: Id, text: &mut String) -> TextEditOutput {
    let width = ui.available_width();
    let mut unwrapped = |ui: &Ui, text: &dyn TextBuffer, _: f32| {
        let font = FontSelection::from(egui::TextStyle::Monospace).resolve(ui.style());
        let colour = ui.visuals().widgets.inactive.text_color();
        let job = LayoutJob::simple(text.as_str().to_owned(), font, colour, f32::INFINITY);
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    };
    let area = ScrollArea::horizontal()
        .id_salt(id.with("scroll"))
        .max_width(width);
    let output = area.show(ui, |ui| {
        TextEdit::multiline(text)
            .id(id)
            .code_editor()
            .desired_rows(ROWS)
            .desired_width(width - 8.0)
            .hint_text("drag an Engram here")
            .layouter(&mut unwrapped)
            .show(ui)
    });
    let output = output.inner;
    let entered = output.response.changed() && ui.input(|input| input.key_pressed(Key::Enter));
    if let Some(range) = output.cursor_range.filter(|_| entered)
        && let Some((with, at)) = multiplier::indented(text, range.primary.index.0)
    {
        *text = with;
        select(ui, id, at..at);
    }
    output
}

/// What the box gives, or what is wrong with it.
pub fn status_line(ui: &mut Ui, status: &Status) {
    if status.words.is_empty() {
        return;
    }
    let words = RichText::new(&status.words).small();
    let words = match status.failed {
        true => words.color(ui.visuals().error_fg_color),
        false => words.color(theme::palette(ui.ctx()).note),
    };
    ui.add(egui::Label::new(words).wrap());
}

/// The words of Copies' title: its name and `note`, what the box gives or what is wrong, cut short
/// where there is no more room.
fn title_words(ui: &mut Ui, note: Option<&Status>) {
    ui.label(RichText::new(title(Section::Copies)).small().strong());
    let Some(note) = note.filter(|note| !note.words.is_empty()) else {
        return;
    };
    let words = match note.failed {
        true => RichText::new(format!("⚠ {}", note.words)).color(ui.visuals().error_fg_color),
        false => {
            RichText::new(note.words.trim_start_matches("= ")).color(theme::palette(ui.ctx()).note)
        }
    };
    ui.add(egui::Label::new(words.small()).truncate());
}

/// Selects these characters of the text field `id`.
fn select(ui: &Ui, id: Id, characters: std::ops::Range<usize>) {
    let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
    let range = CCursorRange::two(CCursor::new(characters.start), CCursor::new(characters.end));
    state.cursor.set_char_range(Some(range));
    state.store(ui.ctx(), id);
}

impl Viewer<'_> {
    /// Copies on the Synapse at `model`; nothing while no Engram is plugged straight in and the box
    /// is empty. "Filled only" does not hide it.
    pub(super) fn copies(&mut self, ui: &mut Ui, model: NodeId, status: &Status) {
        let Some(synapse) = synapse_at(self.graph, self.library, model) else {
            return;
        };
        let copies = synapse.copies.clone();
        let engrams = multiplier::straight_engrams(self.graph, model, self.library);
        let names = multiplier::box_names(&engrams);
        if names.is_empty() && !copies.on && copies.text.is_empty() {
            return;
        }
        let status = self.with_failure(model, status);
        ui.separator();
        if !self.copies_title(ui, model, copies.on, &status) {
            return;
        }
        self.copy_buttons(ui, model, &names);
        ui.label(RichText::new("Multiplier box").small().weak());
        self.copies_text(ui, model, copies.text, &names);
        status_line(ui, &status);
    }

    /// The title of Copies, which folds the box, with the switch at its right end. Switched off
    /// there is nothing to fold, and switching it on opens it. Returns whether the box shows.
    fn copies_title(&mut self, ui: &mut Ui, model: NodeId, on: bool, status: &Status) -> bool {
        let is_folded = self.is_folded(model, Section::Copies);
        let is_open = on && !is_folded;
        let mut toggled = false;
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let id = Id::unique(("copies_switch", self.drawn_in, model));
                if switch(ui, id, on) {
                    self.edit_synapse(model, |synapse| synapse.copies.on = !on);
                    toggled = !on && is_folded;
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    if !on {
                        title_words(ui, Some(status));
                        return;
                    }
                    let id = section_id(self.drawn_in, model, Section::Copies);
                    let note = (!is_open).then_some(status);
                    let line = fold_line_of(ui, id, is_open, |ui| title_words(ui, note));
                    toggled |= line.clicked();
                    if !is_open && !status.words.is_empty() {
                        line.on_hover_text(&status.words);
                    }
                });
            });
        });
        if toggled {
            let result = self.graph.toggle_section(model, Section::Copies);
            self.edits.merge(Edits::from_result(result));
            // WHY: this frame still shows it as it was.
            ui.ctx().request_repaint();
        }
        is_open
    }

    /// `status`, or why a line that is right failed as the Vizlet last ran.
    fn with_failure(&self, model: NodeId, status: &Status) -> Status {
        let failure = self.runtime.copies_failure(self.vizlet, model);
        match failure.filter(|_| !status.failed) {
            Some(words) => Status {
                words,
                failed: true,
            },
            None => status.clone(),
        }
    }

    fn copy_buttons(&mut self, ui: &mut Ui, model: NodeId, names: &[String]) {
        ui.horizontal_wrapped(|ui| {
            for name in names {
                let tip = format!("Drag {name} into the box to draw it several times.");
                let drawn = (name.as_str(), Nib::Engram, CopyPiece::Engram);
                self.copy_button(ui, model, drawn, &tip, names);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (word, tip) in WORDS {
                let drawn = (word, Nib::Value(ValueType::Number), CopyPiece::Word);
                self.copy_button(ui, model, drawn, tip, names);
            }
        });
    }

    fn copy_button(
        &mut self,
        ui: &mut Ui,
        model: NodeId,
        (label, nib, piece): (&str, Nib, CopyPiece),
        tip: &str,
        names: &[String],
    ) {
        let id = button_id(self.drawn_in, model, label);
        let widest = self.body_width - 2.0 * NIB_SIZE;
        let response = pieces::button(ui, id, (label, nib), widest)
            .on_hover_text(format!("{tip}\nOr double-click to add it."));
        let dragged = DraggedCopy {
            piece,
            label: label.to_owned(),
            nib,
        };
        if response.double_clicked() {
            let field = box_id(self.drawn_in, model);
            let state = TextEdit::load_state(ui.ctx(), field);
            let at = state.and_then(|state| state.cursor.char_range());
            self.put_in_box(ui, model, &dragged, at.map(|at| at.primary.index.0), names);
        } else if response.drag_started() {
            egui::DragAndDrop::set_payload(ui.ctx(), dragged);
        }
    }

    /// The box, which takes a button let go on it.
    fn copies_text(&mut self, ui: &mut Ui, model: NodeId, mut text: String, names: &[String]) {
        let before = text.clone();
        let output = text_box(ui, box_id(self.drawn_in, model), &mut text);
        if text != before {
            self.edit_synapse(model, |synapse| synapse.copies.text = text);
        }
        let released = ui.input(|input| input.pointer.any_released());
        let dragging = egui::DragAndDrop::has_payload_of_type::<DraggedCopy>(ui.ctx());
        if !(released && dragging && self.pointer_on(&output.response)) {
            return;
        }
        let Some(dragged) = egui::DragAndDrop::take_payload::<DraggedCopy>(ui.ctx()) else {
            return;
        };
        // WHY: the pointer is on the screen, the box's text where the graph's view puts it.
        let pointer = ui.input(|input| input.pointer.interact_pos());
        let at = pointer.map(|pointer| {
            let pointer = self.to_screen.inverse() * pointer - output.galley_pos;
            output.galley.cursor_from_pos(pointer).index.0
        });
        self.put_in_box(ui, model, &dragged, at, names);
    }

    /// Puts a button into the box of the Synapse at `model`: an Engram as a new block at the end, a
    /// word at the character `at`, or at the end.
    fn put_in_box(
        &mut self,
        ui: &Ui,
        model: NodeId,
        dragged: &DraggedCopy,
        at: Option<usize>,
        names: &[String],
    ) {
        let Some(synapse) = synapse_at(self.graph, self.library, model) else {
            return;
        };
        let text = &synapse.copies.text;
        let put = match dragged.piece {
            CopyPiece::Engram => multiplier::with_block(text, &dragged.label, names),
            CopyPiece::Word => multiplier::with_word(text, at, &dragged.label),
        };
        match put {
            Ok((text, selected)) => {
                self.edit_synapse(model, |synapse| synapse.copies.text = text);
                let field = box_id(self.drawn_in, model);
                select(ui, field, selected);
                ui.memory_mut(|memory| memory.request_focus(field));
            }
            Err(message) => self.edits.merge(Edits::refused(message)),
        }
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Modifiers, PointerButton, Rect};
    use starvizion_model::{NodeKind, Synapse};

    use super::super::add_pin;
    use super::super::tests::Bench;
    use super::*;

    struct Copying {
        bench: Bench,
        synapse: NodeId,
        engram: NodeId,
    }

    impl Copying {
        /// The first Synapse of the bench with an Engram called Dot plugged in and Copies on.
        fn new() -> Copying {
            let mut bench = Bench::new();
            let nodes = bench.document.vizlet.graph.nodes().to_vec();
            for node in &nodes[2..] {
                bench.document.vizlet.graph.remove_node(node.id).unwrap();
            }
            let (synapse, engram) = (nodes[0].id, nodes[1].id);
            let NodeKind::Engram(id) = nodes[1].kind else {
                panic!("not an Engram");
            };
            let mut dot = bench.library.engram(id).unwrap().clone();
            dot.name = "Dot".to_owned();
            bench.library.insert_engram(dot);
            let from = starvizion_model::Endpoint {
                node: engram,
                port: starvizion_model::Port::Fixed,
            };
            let graph = &mut bench.document.vizlet.graph;
            // WHY: a click only lands on the screen, and the box is at the node's lower end, beside the Engram.
            let up = starvizion_model::GraphPosition {
                x: -500.0,
                y: -560.0,
            };
            graph.move_node(synapse, up).unwrap();
            assert_eq!(
                add_pin(graph, &mut bench.library, from, synapse).refused,
                None
            );
            let mut copying = Copying {
                bench,
                synapse,
                engram,
            };
            copying.settle();
            copying
        }

        fn settle(&mut self) {
            for _ in 0..4 {
                self.bench.frame(Vec::new());
            }
        }

        fn item(&self) -> &Synapse {
            synapse_at(
                &self.bench.document.vizlet.graph,
                &self.bench.library,
                self.synapse,
            )
            .unwrap()
        }

        fn text(&self) -> &str {
            &self.item().copies.text
        }

        fn rect(&self, id: Id) -> Option<Rect> {
            let response = self.bench.context.read_response(id)?;
            Some(self.bench.document.view.to_screen() * response.rect)
        }

        fn flip(&mut self) {
            let vizlet = self.bench.document.vizlet.id();
            let id = Id::unique(("copies_switch", vizlet, self.synapse)).with(COPIES);
            let at = self.rect(id).expect("the switch is shown").center();
            self.bench.click_screen(at);
            self.settle();
        }

        fn button(&self, label: &str) -> Rect {
            let vizlet = self.bench.document.vizlet.id();
            self.rect(button_id(vizlet, self.synapse, label)).unwrap()
        }

        fn box_rect(&self) -> Option<Rect> {
            self.rect(box_id(self.bench.document.vizlet.id(), self.synapse))
        }

        fn double_click(&mut self, label: &str) -> Option<String> {
            let pos = self.button(label).center();
            self.bench.frame(vec![Event::PointerMoved(pos)]);
            let mut refused = None;
            for pressed in [true, false, true, false] {
                let click = Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                refused = refused.or(self.bench.frame(vec![click]).refused);
            }
            self.settle();
            refused
        }
    }

    #[test]
    fn the_switch_shows_the_box_and_switched_off_the_text_stays() {
        let mut copying = Copying::new();
        assert_eq!(copying.box_rect(), None);
        copying.flip();
        assert!(copying.item().copies.on);
        assert!(copying.box_rect().is_some());
        copying.double_click("Dot");
        copying.flip();
        assert!(!copying.item().copies.on);
        assert_eq!(copying.text(), "Dot * 4\n  ");
        assert_eq!(copying.box_rect(), None);
    }

    impl Copying {
        /// Clicks the title of Copies.
        fn fold(&mut self) {
            let vizlet = self.bench.document.vizlet.id();
            let at = self.rect(section_id(vizlet, self.synapse, Section::Copies));
            // WHY: at its name, as the Engram's wire may run over its middle.
            let at = at.expect("it folds").left_center() + egui::vec2(40.0, 0.0);
            self.bench.click_screen(at);
            self.settle();
        }

        fn write(&mut self, text: &str) {
            let mut synapse = self.item().clone();
            synapse.copies.text = text.to_owned();
            self.bench.library.insert_synapse(synapse);
            self.settle();
        }

        /// Whether `words` are drawn.
        fn says(&mut self, words: &str) -> bool {
            fn is_in(shape: &egui::Shape, words: &str) -> bool {
                match shape {
                    egui::Shape::Text(text) => text.galley.text() == words,
                    egui::Shape::Vec(shapes) => shapes.iter().any(|shape| is_in(shape, words)),
                    _ => false,
                }
            }
            let (_, output) = self.bench.frame_as(Vec::new(), |_| {});
            let mut shapes = output.shapes.iter();
            shapes.any(|clipped| is_in(&clipped.shape, words))
        }
    }

    #[test]
    fn folded_the_title_says_what_the_box_gives_or_what_is_wrong_and_the_copies_stay() {
        let mut copying = Copying::new();
        copying.flip();
        copying.write("Dot * 10");
        let (before, width) = (
            copying.item().clone(),
            copying.bench.inside(copying.synapse),
        );
        assert!(!copying.says("10 Dot"), "under the box while it is open");
        copying.fold();
        assert_eq!(copying.box_rect(), None);
        assert_eq!(*copying.item(), before, "the same copies are drawn");
        assert!(copying.says("10 Dot"));

        copying.write(&"Dot * 3 ".repeat(40));
        assert_eq!(copying.bench.inside(copying.synapse), width);
        copying.write("Dot * 3\n  Bogus = 4");
        let vizlet = &copying.bench.document.vizlet;
        let (graph, library) = (&vizlet.graph, &copying.bench.library);
        let on = (graph, library, crate::plugins::Plugins::none());
        let ui = &mut copying.bench.document.synapse_ui;
        let wrong = ui.errors_of(on, copying.synapse).copies;
        assert!(wrong.failed);
        assert!(copying.says(&format!("⚠ {}", wrong.words)));

        copying.fold();
        assert!(copying.box_rect().is_some());
        assert!(copying.says(&wrong.words), "under the box again");
    }

    #[test]
    fn switching_copies_on_opens_it() {
        let mut copying = Copying::new();
        copying.flip();
        copying.fold();
        copying.flip();
        assert_eq!(copying.box_rect(), None);
        copying.flip();
        assert!(copying.item().copies.on && copying.box_rect().is_some());
    }

    #[test]
    fn an_engram_dragged_in_starts_a_block_whose_count_is_typed_next() {
        let mut copying = Copying::new();
        copying.flip();
        let (from, to) = (copying.button("Dot"), copying.box_rect().unwrap());
        copying.bench.drag(from.center(), to.center());
        assert_eq!(copying.text(), "Dot * 4\n  ");
        copying.bench.type_text("12");
        assert_eq!(copying.text(), "Dot * 12\n  ");
        let refused = copying.double_click("Dot");
        assert_eq!(refused.as_deref(), Some("Dot has a block already"));
    }

    #[test]
    fn enter_indents_and_words_go_to_the_cursor() {
        let mut copying = Copying::new();
        copying.flip();
        let refused = copying.double_click("copy");
        assert_eq!(refused.as_deref(), Some("drag an Engram in first"));
        // WHY: the Engram's wire runs over the middle of the box.
        let at = copying.box_rect().unwrap().left_center() + egui::vec2(20.0, 0.0);
        copying.bench.click_screen(at);
        copying.bench.type_text("Dot * 3");
        copying.bench.press(Key::Enter);
        copying.bench.type_text("OffsetY = ");
        assert_eq!(copying.text(), "Dot * 3\n  OffsetY = ");
        copying.double_click(SPREAD);
        assert_eq!(
            copying.text(),
            "Dot * 3\n  OffsetY = spread(row, rows, SynapseHeight)"
        );
    }

    #[test]
    fn a_long_line_scrolls_and_leaves_the_node_as_wide_as_it_was() {
        let mut copying = Copying::new();
        copying.flip();
        let node = copying.synapse;
        let before = copying.bench.inside(node);
        let at = copying.box_rect().unwrap().center();
        copying.bench.click_screen(at);
        copying.bench.type_text(&"Dot * 3 ".repeat(40));
        copying.settle();
        assert_eq!(copying.bench.inside(node), before);
    }

    #[test]
    fn without_an_engram_there_is_no_copies_unless_the_box_has_text() {
        let mut copying = Copying::new();
        copying.flip();
        copying.double_click("Dot");
        let engram = copying.engram;
        let graph = &mut copying.bench.document.vizlet.graph;
        graph.remove_node(engram).unwrap();
        copying.settle();
        assert_eq!(copying.text(), "Dot * 4\n  ");
        assert!(copying.box_rect().is_some());
    }
}
