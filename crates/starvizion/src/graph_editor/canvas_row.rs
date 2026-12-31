//! A Synapse's Canvas row, under its line (D68, D72): the buttons of the plugins' items switched on,
//! which a click adds to the text and which can be dragged into the formula, the formula, and what it
//! gives now in the running Vizlet.

use std::sync::Arc;

use std::fmt::Debug;
use std::hash::Hash;

use eframe::egui::{self, Galley, Id, Key, Pos2, RichText, Ui};
use egui_snarl::{InPinId, Snarl};
use starvizion_model::{FIELD_CANVAS, NodeId, NodeKind};
use starvizion_starcalc::Value;

use super::{Edits, Viewer};
use crate::graph_view::{GraphNode, Nib, Source};
use crate::pieces::{self, NIB_SIZE};
use crate::plugins::{self, ReadItem};
use crate::synapse_rows::{self, PropertyRow};
use crate::synapse_step::CanvasNow;
use crate::theme;

/// How many lines the Canvas formula shows at first.
const FORMULA_ROWS: usize = 2;

/// Why an item let go anywhere but on the Canvas row or into its formula is refused.
pub(super) const ITEM_GOES: &str =
    "a plugin's item goes into the Canvas formula: click its button, or drop it there";

/// Over the items' buttons.
const CLICK_TO_ADD: &str = "Click to add to the text";

/// What the line under an empty Canvas formula says, with buttons over it and without.
const EMPTY_WITH_BUTTONS: &str = "Nothing to show yet: click a button above";
const EMPTY: &str = "Nothing to show yet";

/// A button of a plugin's item being dragged: what it writes into the formula, and how it looks.
#[derive(Debug, Clone)]
pub(super) struct DraggedItem {
    pub(super) formula: String,
    pub(super) label: String,
    pub(super) nib: Nib,
}

/// The Canvas formula's box as it was drawn: what was typed, and where its text is, for a drop.
struct Drawn {
    typed: Option<String>,
    response: egui::Response,
    galley: Arc<Galley>,
    galley_pos: Pos2,
}

impl Viewer<'_> {
    /// Under the Canvas row of the Synapse at `model`: a button for each item switched on in the
    /// plugins plugged in, or what to do while none is. Nothing without a plugin.
    pub(super) fn canvas_buttons(&mut self, ui: &mut Ui, model: NodeId, row: &PropertyRow) {
        let names: Vec<String> = self
            .graph
            .plugins_on(model)
            .filter_map(|node| match &self.graph.node(node)?.kind {
                NodeKind::Plugin(plugin) => Some(plugin.name.clone()),
                _ => None,
            })
            .collect();
        if names.is_empty() {
            return;
        }
        let items: Vec<(ReadItem, String)> = plugins::switched_on(self.graph, model, self.plugins)
            .into_iter()
            .filter_map(|(_, read)| {
                let formula = synapse_rows::item_formula(&read.input)?;
                Some((read, formula))
            })
            .collect();
        if items.is_empty() {
            let hint = format!(
                "Switch items on in the {} node to get their buttons here.",
                names.join(" or ")
            );
            let text = RichText::new(hint).small().weak();
            ui.add(egui::Label::new(text).wrap());
            return;
        }
        ui.horizontal(|ui| {
            ui.add_space(NIB_SIZE);
            ui.label(RichText::new(CLICK_TO_ADD).small());
        });
        ui.horizontal_wrapped(|ui| {
            ui.add_space(NIB_SIZE);
            for (read, formula) in &items {
                self.item_button(ui, model, row, read, formula);
            }
        });
    }

    /// One item's button, called "Chat History", in the colour of its type.
    fn item_button(
        &mut self,
        ui: &mut Ui,
        model: NodeId,
        row: &PropertyRow,
        read: &ReadItem,
        formula: &str,
    ) {
        let name = &read.input.name;
        let described = self.plugins.description(&read.node);
        let described = described.and_then(|all| Some((all, all.item(&read.item)?)));
        let label = described.map_or_else(
            || name.clone(),
            |(all, item)| plugins::button_label(all, item),
        );
        let nib = Nib::Value(synapse_rows::model_type(read.input.value_type));
        let id = button_id(self.drawn_in, model, name);
        let widest = self.body_width - 2.0 * NIB_SIZE;
        let response = pieces::button(ui, id, (&label, nib), widest);
        let value = shown(self.plugins.value(&read.node, &read.item));
        let holds = described.map_or("", |(_, item)| item.hint.as_str());
        let response = response.on_hover_text(format!(
            "{holds}\nNow: {value}\nClick to add it to the text, or drag it to a place in the formula, \
             where it is called {name}."
        ));
        // WHY: whoever clicks twice, as this once needed, wants it once.
        if response.clicked() && !response.double_clicked() && !response.triple_clicked() {
            self.put_in_canvas(model, row, formula, None);
        } else if response.drag_started() {
            let dragged = DraggedItem {
                formula: formula.to_owned(),
                label,
                nib,
            };
            egui::DragAndDrop::set_payload(ui.ctx(), dragged);
        }
    }

    /// The Canvas formula, in a box of a few lines where an item is let go, and under it what it
    /// gives now.
    pub(super) fn canvas_formula(
        &mut self,
        ui: &mut Ui,
        model: NodeId,
        row: &PropertyRow,
        wrong: bool,
    ) {
        ui.horizontal_top(|ui| {
            ui.add_space(NIB_SIZE);
            ui.label(RichText::new("Canvas =").monospace().weak());
            let id = self.row_id("row_formula", model, &row.field);
            let current = row.formula.clone().unwrap_or_default();
            let width = ui.available_width();
            let drawn = committed_lines(ui, id, &current, width, wrong);
            if let Some(typed) = &drawn.typed {
                self.edit_synapse(model, |synapse| {
                    synapse_rows::set_row_formula(synapse, row, typed);
                });
            }
            self.take_item_at(ui, model, row, &drawn);
        });
        self.canvas_result(ui, model, row);
    }

    /// Puts an item let go over the Canvas formula's box where it was let go.
    fn take_item_at(&mut self, ui: &Ui, model: NodeId, row: &PropertyRow, drawn: &Drawn) {
        let released = ui.input(|input| input.pointer.any_released());
        let dragging = egui::DragAndDrop::has_payload_of_type::<DraggedItem>(ui.ctx());
        if !(released && dragging && self.pointer_on(&drawn.response)) {
            return;
        }
        let pointer = ui.input(|input| input.pointer.interact_pos());
        let Some(item) = egui::DragAndDrop::take_payload::<DraggedItem>(ui.ctx()) else {
            return;
        };
        // WHY: the pointer is on the screen, the box's text where the graph's view puts it.
        let at = pointer.map(|pointer| {
            let pointer = self.to_screen.inverse() * pointer;
            drawn
                .galley
                .cursor_from_pos(pointer - drawn.galley_pos)
                .index
                .0
        });
        self.put_in_canvas(model, row, &item.formula, at);
    }

    /// What the Canvas formula gives now in the running Vizlet, its error in red, under the box.
    fn canvas_result(&self, ui: &mut Ui, model: NodeId, row: &PropertyRow) {
        let now = self.runtime.canvas(self.vizlet, model);
        let has_buttons = plugins::switched_on(self.graph, model, self.plugins)
            .iter()
            .any(|(_, read)| synapse_rows::item_formula(&read.input).is_some());
        let empty = if has_buttons {
            EMPTY_WITH_BUTTONS
        } else {
            EMPTY
        };
        let (words, failed) = result_words(now.as_ref(), row.formula.is_some(), empty);
        let text = RichText::new(words).small();
        let text = if failed {
            text.color(ui.visuals().error_fg_color)
        } else {
            text.color(theme::palette(ui.ctx()).note)
        };
        ui.horizontal(|ui| {
            ui.add_space(NIB_SIZE);
            ui.add(egui::Label::new(text).wrap());
        });
    }

    /// Puts what an item writes into the Canvas formula at the character `at`, or at its end, and
    /// opens the formula to show it.
    fn put_in_canvas(&mut self, model: NodeId, row: &PropertyRow, piece: &str, at: Option<usize>) {
        self.synapse_ui.open(model, &row.field);
        self.edit_synapse(model, |synapse| {
            synapse_rows::put_in_formula(synapse, row, piece, at);
        });
    }

    /// An item let go on the row `to`: at the end of the formula on the Canvas row, refused on
    /// any other.
    pub(super) fn drop_item(&mut self, snarl: &Snarl<GraphNode>, item: &DraggedItem, to: InPinId) {
        let shown = &snarl[to.node];
        let row = shown.inputs[to.input].row.and_then(|at| {
            let view = shown.synapse.as_ref()?;
            Some(&view.rows.get(at)?.row)
        });
        match (row, shown.source) {
            (Some(row), Source::Node(model)) if row.field == FIELD_CANVAS => {
                self.put_in_canvas(model, row, &item.formula, None);
            }
            _ => self.edits.merge(Edits::refused(ITEM_GOES.to_owned())),
        }
    }
}

/// What the line under the Canvas formula says, and whether it is an error: what the running
/// Vizlet shows, `now`, which there is not while it is off, or `empty` without a formula.
fn result_words(now: Option<&CanvasNow>, has_formula: bool, empty: &str) -> (String, bool) {
    let Some(now) = now else {
        let words = match has_formula {
            true => "Switch the Vizlet on to see what this gives",
            false => empty,
        };
        return (words.to_owned(), false);
    };
    if let Some(failure) = &now.failure {
        return (failure.clone(), true);
    }
    let words = match (now.text.as_str(), has_formula) {
        ("", false) => empty.to_owned(),
        ("", true) => "= (nothing yet)".to_owned(),
        (text, _) => format!("= {}", text.replace('\n', " · ")),
    };
    (words, false)
}

/// An item's value now, for its button's hint.
fn shown(value: Option<Value<'_>>) -> String {
    match value {
        None | Some(Value::Text("")) => "(nothing yet)".to_owned(),
        Some(Value::Text(text)) => text.to_owned(),
        Some(Value::Number(number)) => format!("{number}"),
        Some(Value::Boolean(on)) => if on { "on" } else { "off" }.to_owned(),
        Some(Value::Color(_)) => "a colour".to_owned(),
    }
}

/// The id of the button of the item called `name` under the Canvas row of the Synapse at `model`.
pub(super) fn button_id(drawn_in: impl Hash + Debug, model: NodeId, name: &str) -> Id {
    Id::unique(("item_button", drawn_in, model, name))
}

/// A box of a few lines that hands back what was typed only when the user is done: Enter or a
/// click elsewhere; Escape puts the text back, as [`super::synapse_node::committed_text`] does.
/// Lines wrap; Enter never makes a new one. `wrong` shows the text red.
fn committed_lines(ui: &mut Ui, id: Id, current: &str, width: f32, wrong: bool) -> Drawn {
    let mut text = ui
        .data_mut(|data| data.get_temp::<String>(id))
        .unwrap_or_else(|| current.to_owned());
    let mut field = egui::TextEdit::multiline(&mut text)
        .id(id)
        .code_editor()
        .desired_rows(FORMULA_ROWS)
        .desired_width(width.max(40.0))
        .return_key(None)
        .hint_text("click a button above, or type a formula");
    if wrong {
        field = field.text_color(ui.visuals().error_fg_color);
    }
    let output = field.show(ui);
    let response = output.response.response.clone();
    let typed = if response.has_focus() {
        if ui.input(|input| input.key_pressed(Key::Enter)) {
            response.surrender_focus();
        }
        ui.data_mut(|data| data.insert_temp(id, text));
        None
    } else {
        ui.data_mut(|data| data.remove::<String>(id));
        let escaped = ui.input(|input| input.key_pressed(Key::Escape));
        (response.lost_focus() && !escaped && text != current).then_some(text)
    };
    Drawn {
        typed,
        response,
        galley: output.galley,
        galley_pos: output.galley_pos,
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Id, Key, Modifiers, PointerButton, Pos2, Rect, pos2};
    use starvizion_model::{
        Endpoint, FIELD_CANVAS, GraphPosition, NodeId, NodeKind, Port, Preset, Synapse,
    };
    use starvizion_render::Primitive;
    use starvizion_youtube::ChatMessage;

    use super::super::tests::{Bench, row};
    use super::super::{NewNode, add_node, add_pin};
    use super::*;
    use crate::plugins::{self, Plugin, Plugins, YouTube};
    use crate::synapse_step::Readings;

    /// A graph with a Synapse, a Text canvas on it and YouTube plugged in, the Synapse on
    /// the Vizlet's list.
    struct Chat {
        bench: Bench,
        synapse: NodeId,
    }

    fn fixed(node: NodeId) -> Endpoint {
        Endpoint {
            node,
            port: Port::Fixed,
        }
    }

    impl Chat {
        fn new() -> Chat {
            let mut bench = Bench::new();
            let old = bench.document.vizlet.graph.nodes().to_vec();
            for node in old {
                bench.document.vizlet.graph.remove_node(node.id).unwrap();
            }
            let mut add = |new, x, y| {
                let graph = &mut bench.document.vizlet.graph;
                add_node(graph, new, GraphPosition { x, y }, &mut bench.library).1
            };
            let synapse = add(NewNode::Synapse, -100.0, -350.0).unwrap();
            let engram = add(NewNode::Engram, 2000.0, 2000.0).unwrap();
            let NodeKind::Engram(id) = bench.document.vizlet.graph.node(engram).unwrap().kind
            else {
                panic!("not an Engram");
            };
            let mut canvas = bench.library.engram(id).unwrap().clone();
            canvas.apply_preset(Preset::named("Text canvas").unwrap());
            bench.library.insert_engram(canvas);
            let graph = &mut bench.document.vizlet.graph;
            let plugged = add_pin(graph, &mut bench.library, fixed(engram), synapse);
            assert_eq!(plugged.refused, None);
            let youtube = plugins::new_node(starvizion_youtube::description());
            let at = GraphPosition {
                x: -600.0,
                y: 2000.0,
            };
            let youtube = graph
                .add_node(NodeKind::Plugin(youtube), at, &bench.library)
                .unwrap();
            let socket = Endpoint {
                node: synapse,
                port: Port::Plugin,
            };
            graph.plug(fixed(youtube), socket, &bench.library).unwrap();
            graph.set_layers(vec![synapse], &bench.library).unwrap();
            for _ in 0..4 {
                bench.frame(Vec::new());
            }
            Chat { bench, synapse }
        }

        fn synapse(&self) -> &Synapse {
            let graph = &self.bench.document.vizlet.graph;
            let NodeKind::Synapse(id) = graph.node(self.synapse).unwrap().kind else {
                panic!("not a Synapse");
            };
            self.bench.library.synapse(id).unwrap()
        }

        fn formula(&self) -> Option<&str> {
            self.synapse().slots.formula(FIELD_CANVAS)
        }

        /// Where the part with this id was last drawn on the graph, on screen; `None` if it was
        /// not.
        fn rect(&self, id: Id) -> Option<eframe::egui::Rect> {
            let response = self.bench.context.read_response(id)?;
            Some(self.bench.document.view.to_screen() * response.rect)
        }

        fn formula_box(&self) -> Option<eframe::egui::Rect> {
            let vizlet = self.bench.document.vizlet.id();
            self.rect(Id::unique((
                "row_formula",
                vizlet,
                self.synapse,
                FIELD_CANVAS,
            )))
        }

        /// Opens the Canvas formula with ƒ, at the right of its row, unless it is open.
        fn open_formula(&mut self) {
            if self.formula_box().is_some() {
                return;
            }
            let canvas = row(&self.bench, self.synapse, FIELD_CANVAS);
            let line = self.bench.row_rect(canvas);
            self.bench
                .click_screen(pos2(line.right() - 16.0, line.center().y));
            for _ in 0..2 {
                self.bench.frame(Vec::new());
            }
        }

        fn button(&self, name: &str) -> Rect {
            let vizlet = self.bench.document.vizlet.id();
            self.rect(button_id(vizlet, self.synapse, name))
                .unwrap_or_else(|| panic!("no button {name}"))
        }

        /// Clicks the button `name` `times` times, one just after the other.
        fn click(&mut self, name: &str, times: usize) {
            // WHY: a click just before would make this the second of a double-click.
            for _ in 0..20 {
                self.bench.frame(Vec::new());
            }
            let at = self.button(name).center();
            for _ in 0..times {
                self.bench.click_screen(at);
            }
            for _ in 0..2 {
                self.bench.frame(Vec::new());
            }
        }

        /// Drags the button `name` to `to`, on screen, and lets go there. Returns what was
        /// refused.
        fn drag(&mut self, name: &str, to: Pos2) -> Option<String> {
            let from = self.button(name).center();
            let button = |pressed, pos| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.bench.frame(vec![Event::PointerMoved(from)]);
            self.bench.frame(vec![button(true, from)]);
            for step in 1..=6 {
                let at = from + (to - from) * step as f32 / 6.0;
                self.bench.frame(vec![Event::PointerMoved(at)]);
            }
            let refused = self.bench.frame(vec![button(false, to)]).refused;
            for _ in 0..2 {
                self.bench.frame(Vec::new());
            }
            refused
        }

        /// Gives the Synapse's Canvas `formula`, as if typed.
        fn set_formula(&mut self, formula: &str) {
            let mut synapse = self.synapse().clone();
            synapse.slots.set_formula(FIELD_CANVAS, Some(formula));
            self.bench.library.insert_synapse(synapse);
            self.bench.runtime.library_changed();
            for _ in 0..2 {
                self.bench.frame(Vec::new());
            }
        }

        /// Runs the Vizlet as a shown window does, after YouTube got `author`'s `words`.
        fn chat(&mut self, author: &str, words: &str) {
            let message = ChatMessage::Chat {
                author: author.to_owned(),
                text: words.to_owned(),
            };
            self.bench.feed.receive(message, 0.0);
            let bench = &mut self.bench;
            bench.library.insert_vizlet(bench.document.vizlet.clone());
            let youtube = YouTube {
                feed: &bench.feed,
                now: 1.0,
            };
            let list: [&dyn Plugin; 1] = [&youtube];
            let readings = Readings {
                signals: &bench.table,
                plugins: Plugins::new(&list),
                tried: None,
            };
            let shown = [bench.document.vizlet.id()];
            bench.runtime.library_changed();
            bench
                .runtime
                .update(&shown, &bench.library, readings, 1.0, true);
            for _ in 0..2 {
                bench.frame(Vec::new());
            }
        }

        /// What the Vizlet's window draws.
        fn drawn(&self) -> String {
            let vizlet = self.bench.document.vizlet.id();
            let picture = self.bench.runtime.picture(vizlet).expect("it ran");
            let Primitive::Text { content, .. } = &picture.layers[0].primitive else {
                panic!("not text: {:?}", picture.layers[0].primitive);
            };
            content.clone()
        }

        /// Whether `words` is drawn on the graph.
        fn shows(&mut self, words: &str) -> bool {
            let (_, output) = self.bench.frame_as(Vec::new(), |_| {});
            output.shapes.iter().any(|shape| match &shape.shape {
                eframe::egui::Shape::Text(text) => text.galley.text() == words,
                _ => false,
            })
        }

        /// Clicks into the Canvas formula at `at`, on screen, types `text` and presses Enter.
        fn type_at(&mut self, at: Pos2, text: &str) {
            self.bench.click_screen(at);
            self.bench.frame(Vec::new());
            self.bench.type_text(text);
            self.bench.press(Key::Enter);
            for _ in 0..2 {
                self.bench.frame(Vec::new());
            }
        }
    }

    #[test]
    fn a_formula_typed_by_hand_on_the_canvas_row_is_kept() {
        let mut chat = Chat::new();
        chat.open_formula();
        let field = chat.formula_box().expect("the Canvas formula is open");
        let typed = "\"o7 \" + format(YouTubeChatCount, 0) + YouTubeChatAuthor";
        chat.type_at(field.center(), typed);
        assert_eq!(chat.formula(), Some(typed));
    }

    #[test]
    fn author_and_message_are_built_without_typing_a_name_and_show_a_live_chat_line() {
        let mut chat = Chat::new();
        assert!(
            chat.formula_box().is_some(),
            "the Canvas formula starts open"
        );
        assert!(chat.shows("Click to add to the text"));
        assert!(chat.shows("Nothing to show yet: click a button above"));
        assert!(chat.shows("Chat Author") && chat.shows("Super Chat Amount"));

        chat.click("YouTubeChatAuthor", 1);
        assert_eq!(chat.formula(), Some("YouTubeChatAuthor"));
        let field = chat.formula_box().unwrap();
        chat.bench.click_screen(field.center());
        chat.bench.press(Key::End);
        chat.bench.type_text(" + \": \"");
        chat.bench.press(Key::Enter);
        chat.click("YouTubeChatMessage", 1);
        let built = "YouTubeChatAuthor + \": \" + YouTubeChatMessage";
        assert_eq!(chat.formula(), Some(built));
        assert!(chat.shows("Switch the Vizlet on to see what this gives"));

        chat.chat("Pixel_Pilot", "lol");
        assert_eq!(chat.drawn(), "Pixel_Pilot: lol");
        assert!(chat.shows("= Pixel_Pilot: lol"), "the live result under it");
    }

    #[test]
    fn items_clicked_one_after_the_other_have_a_space_between_them_and_a_double_click_adds_one() {
        let mut chat = Chat::new();
        chat.click("YouTubeChatAuthor", 2);
        assert_eq!(chat.formula(), Some("YouTubeChatAuthor"));
        chat.click("YouTubeChatMessage", 3);
        let built = "YouTubeChatAuthor + \" \" + YouTubeChatMessage";
        assert_eq!(chat.formula(), Some(built));
        chat.chat("Pixel_Pilot", "lol");
        assert_eq!(chat.drawn(), "Pixel_Pilot lol");
    }

    #[test]
    fn a_button_let_go_in_the_formula_goes_where_it_was_let_go_and_on_another_row_is_refused() {
        let mut chat = Chat::new();
        chat.set_formula("\": \" + YouTubeChatMessage");
        let field = chat.formula_box().unwrap();
        let start = pos2(field.left() + 5.0, field.top() + 8.0);
        assert_eq!(chat.drag("YouTubeChatAuthor", start), None);
        let built = "YouTubeChatAuthor + \": \" + YouTubeChatMessage";
        assert_eq!(chat.formula(), Some(built));

        let canvas = chat
            .bench
            .row_rect(row(&chat.bench, chat.synapse, FIELD_CANVAS));
        assert_eq!(chat.drag("YouTubeChatAuthor", canvas.center()), None);
        assert_eq!(
            chat.formula(),
            Some("YouTubeChatAuthor + \": \" + YouTubeChatMessage + \" \" + YouTubeChatAuthor"),
            "on the row it goes at the end, as with a click"
        );

        let before = chat.formula().map(str::to_owned);
        let colour = chat
            .bench
            .row_rect(row(&chat.bench, chat.synapse, "Colour"));
        let refused = chat.drag("YouTubeChatAuthor", colour.center());
        assert_eq!(refused.as_deref(), Some(ITEM_GOES));
        assert_eq!(chat.formula().map(str::to_owned), before);
    }

    #[test]
    fn with_nothing_switched_on_the_canvas_row_says_where_the_buttons_come_from() {
        let mut chat = Chat::new();
        let graph = &mut chat.bench.document.vizlet.graph;
        let youtube = graph.plugins_on(chat.synapse).next().unwrap();
        let description = starvizion_youtube::description();
        let plugin = graph.plugin_mut(youtube).unwrap();
        for item in description.items() {
            plugin.switch(&item.id, false);
        }
        for _ in 0..2 {
            chat.bench.frame(Vec::new());
        }
        let vizlet = chat.bench.document.vizlet.id();
        let author = button_id(vizlet, chat.synapse, "YouTubeChatAuthor");
        assert!(chat.rect(author).is_none(), "no buttons");
        assert!(chat.shows("Switch items on in the YouTube node to get their buttons here."));
        assert!(chat.shows("Nothing to show yet"), "no button to click");
    }

    #[test]
    fn the_line_under_the_formula_says_what_it_gives_its_error_or_how_to_see_it() {
        let now = |text: &str, failure: Option<&str>| CanvasNow {
            text: text.to_owned(),
            failure: failure.map(str::to_owned),
        };
        let words = |now: Option<CanvasNow>, formula| result_words(now.as_ref(), formula, EMPTY);
        let said = |text: &str, failed| (text.to_owned(), failed);
        assert_eq!(words(None, false), said("Nothing to show yet", false));
        assert_eq!(
            words(None, true),
            said("Switch the Vizlet on to see what this gives", false)
        );
        assert_eq!(
            words(Some(now("", None)), false),
            said("Nothing to show yet", false)
        );
        assert_eq!(
            words(Some(now("", None)), true),
            said("= (nothing yet)", false)
        );
        assert_eq!(
            words(Some(now("Ann: hi\nBo: o7", None)), true),
            said("= Ann: hi · Bo: o7", false)
        );
        assert_eq!(
            words(Some(now("o7", None)), false),
            said("= o7", false),
            "what an earlier Synapse made"
        );
        assert_eq!(
            words(Some(now("", Some("no such name"))), true),
            said("no such name", true)
        );
    }
}
