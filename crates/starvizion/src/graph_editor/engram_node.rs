//! An Engram's node (Refactor 4): Edit (Refactor 23a) and its piece on the title bar (D121), and under it its
//! sections WHAT IT DRAWS, LOOK and STARCALC, which fold. Each property has an In Synapse switch (D66). The
//! rows are the Selected Node panel's (`engram_rows.rs`), and a change goes into the library at
//! once, so the panel shows it too.
//!
//! egui-snarl draws the node's one output; that draws the sections.

use std::fmt::Debug;
use std::hash::Hash;

use eframe::egui::{self, Align, Layout, RichText, Ui, vec2};
use egui_snarl::{OutPinId, Snarl};
use starvizion_model::{Engram, Graph, Item, Library, NodeId, NodeKind, Section};

use super::synapse_node::Side;
use super::{Edits, Viewer};
use crate::engram_rows::{Edge, EngramRows, Place};
use crate::graph_view::{GraphNode, Source};
use crate::pieces::PieceLook;
use crate::synapse_rows;

impl Viewer<'_> {
    /// All of an Engram's node under its title. Returns its piece, which is on the title bar.
    pub(super) fn engram_body(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        pin: OutPinId,
    ) -> PieceLook {
        let look = self.placed_pin(snarl, pin.node, Side::Out, pin.output);
        let width = self.inner_width(ui, &snarl[pin.node]);
        let Some((node, before)) = self.engram_at(snarl[pin.node].source) else {
            return look;
        };
        let mut engram = before.clone();
        let layout = Layout::top_down(Align::Min);
        ui.allocate_ui_with_layout(vec2(width, 0.0), layout, |ui| {
            ui.set_width(width);
            let summary = snarl[pin.node].summary.as_deref();
            let right = ui.max_rect().left() + width;
            self.engram_sections(ui, (node, right), &mut engram, summary);
        });
        if engram != before {
            let changed = engram_changed(self.graph, self.library, &before, engram);
            self.edits.items.extend(changed);
        }
        look
    }

    /// Edit on the title bar of an Engram's node `shown`. A Synapse too narrow for its own leaves it out; this one
    /// stays, as nothing else on the graph opens the Engram's editor.
    pub(super) fn edit_engram_button(&mut self, ui: &mut Ui, shown: &GraphNode) {
        let Some((_, engram)) = self.engram_at(shown.source) else {
            return;
        };
        if ui.small_button("Edit").on_hover_text(EDIT_HINT).clicked() {
            self.edits.open_engram = Some(engram.id());
        }
    }

    fn engram_at(&self, source: Source) -> Option<(NodeId, Engram)> {
        let Source::Node(node) = source else {
            return None;
        };
        let NodeKind::Engram(engram) = self.graph.node(node)?.kind else {
            return None;
        };
        Some((node, self.library.engram(engram)?.clone()))
    }

    /// WHAT IT DRAWS, LOOK and STARCALC, left of `right`; the rows of an Audio, which has only those, alone. Folded, the first leaves `summary`, the shape's name and size.
    fn engram_sections(
        &mut self,
        ui: &mut Ui,
        (node, right): (NodeId, f32),
        engram: &mut Engram,
        summary: Option<&str>,
    ) {
        let edge = Edge::of(engram.id(), self.graph);
        let rows = EngramRows::new(engram, Place::Node, self.fonts);
        let rows = rows.up_to(right).inside(edge);
        if !engram.is_drawn() {
            rows.what_it_draws(ui, engram);
            return;
        }
        if self.section(ui, node, Section::Draws, "").open {
            rows.what_it_draws(ui, engram);
        } else if let Some(summary) = summary {
            ui.weak(RichText::new(summary).small());
        }
        if self.section(ui, node, Section::Look, "").open {
            rows.look(ui, engram);
        }
        if self.section(ui, node, Section::StarCalc, "").open {
            rows.starcalc(ui, engram);
        }
    }

    /// The title of `section` with `note` after it, which folds it or opens it when clicked.
    /// Whether it is folded is kept in the graph, so it is saved.
    pub(super) fn section(
        &mut self,
        ui: &mut Ui,
        node: NodeId,
        section: Section,
        note: &str,
    ) -> Fold {
        let open = (self.graph.node(node)).is_some_and(|node| !node.folded.contains(&section));
        let title = RichText::new(format!("{}{note}", title(section)))
            .small()
            .strong();
        ui.separator();
        let line = fold_line(ui, section_id(self.drawn_in, node, section), open, title);
        if line.clicked() {
            let result = self.graph.toggle_section(node, section);
            self.edits.merge(Edits::from_result(result));
            // WHY: this frame still shows it as it was.
            ui.ctx().request_repaint();
        }
        Fold {
            open,
            line: line.rect,
        }
    }
}

/// What Edit says on hover.
const EDIT_HINT: &str = "Open this Engram in a tab of its own, beside the Vizlet's";

/// `engram`, changed from `before`, put into the library, with the Synapses whose Canvas formula a
/// change of shape took away (D68). Returns what changed, to be saved.
pub(super) fn engram_changed(
    graph: &Graph,
    library: &mut Library,
    before: &Engram,
    engram: Engram,
) -> Vec<Item> {
    library.insert_engram(engram.clone());
    let mut changed = vec![Item::Engram(engram)];
    let cleared = synapse_rows::clear_canvas_on_shape_change(graph, library, before);
    changed.extend(cleared.into_iter().map(Item::Synapse));
    changed
}

/// A section's title as it was drawn.
pub(super) struct Fold {
    pub open: bool,
    /// Its whole line.
    pub line: egui::Rect,
}

/// A line that folds what is under it when clicked, with the arrow that says whether it is open.
pub(super) fn fold_line(ui: &mut Ui, id: egui::Id, open: bool, title: RichText) -> egui::Response {
    // WHY: cut short, a long title does not hold a node wider than the user drags it.
    fold_line_of(ui, id, open, |ui| {
        ui.add(egui::Label::new(title).truncate());
    })
}

/// As [`fold_line`], with what `title` draws after the arrow.
pub(super) fn fold_line_of(
    ui: &mut Ui,
    id: egui::Id,
    open: bool,
    title: impl FnOnce(&mut Ui),
) -> egui::Response {
    let mark = if open { "⏷" } else { "⏵" };
    let label = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(RichText::new(mark).small().strong());
            title(ui);
        })
        .response;
    // WHY: the whole line can be clicked, not only its words.
    let line = label.rect.with_max_x(ui.max_rect().right());
    ui.interact(line, id, egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn title(section: Section) -> &'static str {
    match section {
        Section::Draws => "WHAT IT DRAWS",
        Section::Look => "LOOK",
        Section::StarCalc => "STARCALC",
        Section::Transform => "TRANSFORM",
        Section::Pivot => "PIVOT",
        Section::Transitions => "TRANSITIONS",
        Section::Animations => "ANIMATIONS",
        Section::Blending => "OPACITY AND BLENDING",
        Section::OuterGlow => "OUTER GLOW",
        Section::InnerGlow => "INNER GLOW",
        Section::Shadow => "DROP SHADOW",
        Section::Blur => "BLUR",
        Section::Gradient => "GRADIENT",
        Section::EdgeFade => "EDGE FADE",
        Section::Tint => "COLOUR TINT",
        Section::Pulse => "PULSE AND FLICKER",
        Section::Axes => "AXES",
        Section::Buttons => "BUTTONS",
        Section::DeviceInfo => "DEVICE INFO",
        Section::WhenPressed => "WHEN PRESSED",
        Section::Area => "DRAWING SIZE AND PLACE",
        Section::Copies => "COPIES",
        Section::MatchSignals => "MATCH SIGNALS",
        // WHY: these are called by the names of their nodes (`row_groups.rs`).
        Section::EngramRows | Section::KinesisRows | Section::GliaRows => "",
        // WHY: never a section line: the whole node folds by its title bar.
        Section::Node => "",
    }
}

/// The id of a section's title on the node `node` of `vizlet`.
pub fn section_id(drawn_in: impl Hash + Debug, node: NodeId, section: Section) -> egui::Id {
    egui::Id::unique(("section", drawn_in, node, section))
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Id, Key, Pos2, Rect};
    use starvizion_model::{
        Endpoint, FIELD_CANVAS, FIELD_TEXT, LIST_PROPERTIES, LOOK_PROPERTIES, Look, OutlineAlign,
        OutlineStyle, PRESETS, Port, Preset, Shape, Synapse,
    };

    use super::super::remove::tests::cross;
    use super::super::tests::{Bench, bench_nodes, node_rect, out_pin, plug_engram};
    use super::super::{NameField, NewNode, edit_node};
    use super::*;
    use crate::device_names::DeviceNames;
    use crate::engram_rows;
    use crate::fonts::SystemFonts;
    use crate::graph_editor::synapse_node::SynapseUi;
    use crate::plugins::Plugins;
    use crate::signal_table::SignalTable;
    use crate::synapse_check::CheckCache;

    /// A graph with an Engram of the shape `preset` clear of the other nodes, and its node.
    fn bench(preset: &str) -> (Bench, NodeId) {
        let mut bench = Bench::new();
        let others: Vec<NodeId> = bench
            .document
            .vizlet
            .graph
            .nodes()
            .iter()
            .map(|n| n.id)
            .collect();
        for other in others {
            bench.document.vizlet.graph.remove_node(other).unwrap();
        }
        let node = bench.add(NewNode::Engram);
        bench.press(Key::Escape);
        let mut engram = engram(&bench, node);
        engram.apply_preset(Preset::named(preset).unwrap());
        // WHY: short, so that its rows and not its title say how narrow the node gets.
        engram.name = "Dot".to_owned();
        bench.library.insert_engram(engram);
        // WHY: a click only lands on the screen, and a node is taller than half of it.
        let up = starvizion_model::GraphPosition { x: 0.0, y: -250.0 };
        let graph = &mut bench.document.vizlet.graph;
        graph.move_node(node, up).unwrap();
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
        (bench, node)
    }

    fn engram(bench: &Bench, node: NodeId) -> Engram {
        let NodeKind::Engram(id) = bench.document.vizlet.graph.node(node).unwrap().kind else {
            panic!("not an Engram");
        };
        bench.library.engram(id).unwrap().clone()
    }

    fn number(bench: &Bench, node: NodeId, label: &str) -> f64 {
        engram(bench, node).number(label).unwrap().value
    }

    /// Types `text` in the box called `label` and presses Enter.
    fn enter(bench: &mut Bench, node: NodeId, label: &str, text: &str) {
        let middle = box_rect(bench, node, label).unwrap().center();
        bench.click_screen(middle);
        bench.frame(Vec::new());
        bench.type_text(text);
        bench.press(Key::Enter);
        // WHY: the box is wider while a formula is typed, and the node takes some frames to shrink.
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
    }

    fn rect_of(bench: &Bench, id: Id) -> Option<Rect> {
        let response = bench.context.read_response(id)?;
        Some(bench.document.view.to_screen() * response.rect)
    }

    fn box_rect(bench: &Bench, node: NodeId, label: &str) -> Option<Rect> {
        let id = engram_rows::number_id(&engram(bench, node), Place::Node, label);
        rect_of(bench, id)
    }

    fn place(bench: &Bench, node: NodeId) -> starvizion_model::GraphPosition {
        bench.document.vizlet.graph.node(node).unwrap().position
    }

    #[test]
    fn dragging_a_number_changes_it_and_leaves_the_node_where_it_is() {
        let (mut bench, node) = bench("Rectangle");
        let (width, at) = (number(&bench, node, "Width"), place(&bench, node));
        let middle = box_rect(&bench, node, "Width").unwrap().center();
        bench.drag(middle, middle + vec2(60.0, 0.0));
        assert!(number(&bench, node, "Width") > width);
        assert_eq!(place(&bench, node), at);
    }

    #[test]
    fn typing_in_a_box_with_delete_and_backspace_keeps_the_node() {
        let (mut bench, node) = bench("Rectangle");
        let middle = box_rect(&bench, node, "Width").unwrap().center();
        bench.click_screen(middle);
        bench.frame(Vec::new());
        bench.press(Key::Delete);
        bench.press(Key::Backspace);
        bench.type_text("85");
        let edits = bench.press(Key::Enter);
        let kept = [edits, bench.frame(Vec::new())];
        assert_eq!(number(&bench, node, "Width"), 85.0);
        let saved = kept.iter().flat_map(|edits| &edits.items);
        assert_eq!(saved.count(), 1, "handed over once, to be saved");
    }

    #[test]
    fn a_formula_typed_in_a_box_is_kept_with_the_number_it_gives() {
        let (mut bench, node) = bench("Rectangle");
        let formula = |bench: &Bench| {
            let engram = engram(bench, node);
            let mut settings = engram.settings().iter();
            let width = settings.find(|setting| setting.name() == "Width").unwrap();
            width.formula().map(str::to_owned)
        };
        let expected = number(&bench, node, "CornerRadius") + 60.0;
        for (typed, number_now) in [("CornerRadius + 60", expected), ("VizletWidth", expected)] {
            let middle = box_rect(&bench, node, "Width").unwrap().center();
            bench.click_screen(middle);
            bench.frame(Vec::new());
            bench.type_text(typed);
            bench.press(Key::Enter);
            bench.frame(Vec::new());
            assert_eq!(formula(&bench).as_deref(), Some(typed));
            assert_eq!(number(&bench, node, "Width"), number_now);
        }
    }

    #[test]
    fn maths_on_another_setting_follows_it_until_a_number_is_typed() {
        let (mut bench, node) = bench("Rectangle");
        enter(&mut bench, node, "Width", "Height * 2");
        enter(&mut bench, node, "Height", "30");
        let drawn = crate::engram_formulas::resolved(&engram(&bench, node));
        assert_eq!(drawn.number("Width").unwrap().value, 60.0);

        enter(&mut bench, node, "Width", "45");
        let width = engram(&bench, node);
        let width = width.number("Width").unwrap();
        assert_eq!((width.value, width.formula), (45.0, None));
    }

    #[test]
    fn a_point_takes_numbers_and_formulas_and_one_with_a_formula_is_not_dragged() {
        for (preset, x, y) in [("Path", "P2X", "P2Y"), ("Line", "EndX", "EndY")] {
            let (mut bench, node) = bench(preset);
            enter(&mut bench, node, x, "-12.5");
            enter(&mut bench, node, y, "Thickness * 4");
            assert_eq!(number(&bench, node, x), -12.5);
            assert_eq!(number(&bench, node, y), 8.0);

            for name in [x, y] {
                let middle = box_rect(&bench, node, name).unwrap().center();
                bench.drag(middle, middle + vec2(40.0, 0.0));
            }
            assert!(number(&bench, node, x) > -12.5);
            let engram = engram(&bench, node);
            let y = engram.number(y).unwrap();
            assert_eq!((y.value, y.formula), (8.0, Some("Thickness * 4")));
        }
    }

    #[test]
    fn a_points_switch_is_for_both_its_coordinates() {
        let (mut bench, node) = bench("Path");
        let id = engram_rows::switch_id(&engram(&bench, node), Place::Node, "P2");
        let at = rect_of(&bench, id).unwrap().center();
        bench.click_screen(at);
        let engram = engram(&bench, node);
        assert!(engram.in_synapse("P2X") && engram.in_synapse("P2Y"));
        assert!(!engram.in_synapse("P1X") && !engram.in_synapse("P3Y"));
    }

    #[test]
    fn a_folded_section_hides_its_rows_and_is_kept_in_the_graph() {
        let (mut bench, node) = bench("Rectangle");
        let title = section_id(bench.document.vizlet.id(), node, Section::Draws);
        let height = |bench: &Bench| {
            let look = section_id(bench.document.vizlet.id(), node, Section::Look);
            rect_of(bench, look).unwrap().top() - rect_of(bench, title).unwrap().top()
        };
        let open = height(&bench);

        let at = rect_of(&bench, title).unwrap().right_center() - vec2(20.0, 0.0);
        bench.click_screen(at);
        for _ in 0..3 {
            bench.frame(Vec::new());
        }
        let folded = &bench.document.vizlet.graph.node(node).unwrap().folded;
        assert!(folded.contains(&Section::Draws) && !folded.contains(&Section::Look));
        assert!(box_rect(&bench, node, "Width").is_none());
        assert!(height(&bench) < open / 2.0);

        let at = rect_of(&bench, title).unwrap().center();
        bench.click_screen(at);
        for _ in 0..3 {
            bench.frame(Vec::new());
        }
        assert!(box_rect(&bench, node, "Width").is_some());
    }

    /// Draws the Selected Node panel for `node` on a screen of its own.
    fn panel(bench: &mut Bench, context: &egui::Context, node: NodeId, events: Vec<Event>) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 1200.0))),
            events,
            ..egui::RawInput::default()
        };
        let (signals, fonts) = (SignalTable::default(), SystemFonts::none());
        let mut names = DeviceNames::default();
        let mut changed = None;
        let mut output = context.run_ui(input, |ui| {
            let panel = (&signals, &mut names, &*fonts);
            let vizlet = &bench.document.vizlet;
            let mut check = CheckCache::default();
            changed = edit_node(
                ui,
                (vizlet, node),
                &bench.library,
                panel,
                ((&mut check, &mut SynapseUi::default()), Plugins::none()),
            );
        });
        output.textures_delta.clear();
        if let Some(Item::Engram(engram)) = changed {
            bench.library.insert_engram(engram);
        }
    }

    #[test]
    fn the_panel_and_the_node_change_the_same_engram() {
        let (mut bench, node) = bench("Rectangle");
        let context = crate::theme::main_window_context();
        let click = |pos, pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for _ in 0..3 {
            panel(&mut bench, &context, node, Vec::new());
        }
        let id = engram_rows::number_id(&engram(&bench, node), Place::Panel, "Width");
        let at = context.read_response(id).unwrap().rect.center();
        panel(&mut bench, &context, node, vec![Event::PointerMoved(at)]);
        panel(&mut bench, &context, node, vec![click(at, true)]);
        panel(&mut bench, &context, node, vec![click(at, false)]);
        panel(&mut bench, &context, node, Vec::new());
        panel(&mut bench, &context, node, Vec::new());
        panel(
            &mut bench,
            &context,
            node,
            vec![Event::Text("77".to_owned())],
        );
        let elsewhere = Pos2::new(390.0, 1190.0);
        panel(
            &mut bench,
            &context,
            node,
            vec![Event::PointerMoved(elsewhere)],
        );
        panel(&mut bench, &context, node, vec![click(elsewhere, true)]);
        assert_eq!(number(&bench, node, "Width"), 77.0);

        // The node's box starts from what the panel set.
        let up = box_rect(&bench, node, "Width").unwrap().right_top() + vec2(-3.0, 3.0);
        bench.click_screen(up);
        assert_eq!(number(&bench, node, "Width"), 78.0);
    }

    /// Where `words` are drawn on screen, from the top down.
    fn places_of(bench: &mut Bench, words: &str) -> Vec<Rect> {
        let (_, output) = bench.frame_as(Vec::new(), |_| {});
        let texts = output.shapes.iter().filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == words => {
                Some(shape.shape.visual_bounding_rect())
            }
            _ => None,
        });
        let mut places: Vec<Rect> = texts.collect();
        places.sort_by(|one, other| one.top().total_cmp(&other.top()));
        places
    }

    #[test]
    fn edit_and_the_piece_are_on_the_title_bar_folded_or_open_however_narrow_the_node() {
        let (mut bench, node) = bench("Rectangle");
        let bar = Section::Node;
        let widths = [None, Some(1.0), Some(500.0)];
        for (width, text_size) in widths
            .into_iter()
            .flat_map(|width| [0.9, 1.2, 1.5].map(|size| (width, size)))
        {
            bench.context.set_zoom_factor(text_size);
            bench.set_width(node, width);
            let mut pieces = Vec::new();
            for _ in 0..2 {
                let edit = places_of(&mut bench, "Edit");
                let [edit] = edit[..] else {
                    panic!("{width:?}: {edit:?}");
                };
                let cross = cross(&bench, Source::Node(node)).unwrap();
                let pin = out_pin(&bench, Source::Node(node), 0);
                let piece = bench.piece_rect(NameField::Piece(pin));
                let kind = places_of(&mut bench, "ENGRAM")[0];
                assert!(kind.right() < edit.left() && edit.right() < cross.left());
                assert!(cross.right() <= piece.left(), "{width:?}");
                assert!((edit.center().y - piece.center().y).abs() < 5.0);
                let wire = bench.document.synapse_ui.header_piece(node);
                pieces.push((piece, wire.expect("where its wires start")));
                toggle(&mut bench, node, bar);
            }
            assert_eq!(pieces[0], pieces[1], "{width:?}: folding moves it");
        }
    }

    #[test]
    fn edit_on_the_title_bar_opens_the_engram_and_drags_nothing() {
        let (mut bench, node) = bench("Rectangle");
        let (id, at) = (engram(&bench, node).id(), place(&bench, node));
        let edit = places_of(&mut bench, "Edit")[0].center();
        let mut edits = bench.frame(vec![Event::PointerMoved(edit)]);
        for pressed in [true, false] {
            edits.merge(bench.frame(vec![Event::PointerButton {
                pos: edit,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }]));
        }
        assert_eq!(edits.open_engram, Some(id));
        assert_eq!(place(&bench, node), at);
    }

    #[test]
    fn visible_is_the_first_row_of_what_it_draws_under_in_synapse() {
        let (mut bench, node) = bench("Rectangle");
        let switch = |bench: &Bench, name| {
            let id = engram_rows::switch_id(&engram(bench, node), Place::Node, name);
            rect_of(bench, id)
        };
        let (own, width) = (
            switch(&bench, "Visible").unwrap(),
            switch(&bench, "Width").unwrap(),
        );
        assert_eq!(own.x_range(), width.x_range());
        let name = places_of(&mut bench, "Visible")[0];
        let heading = places_of(&mut bench, "In Synapse")[0];
        let shape = places_of(&mut bench, "Shape")[0];
        assert!((name.center().y - own.center().y).abs() < 3.0);
        assert!(heading.bottom() <= own.top() && name.bottom() <= shape.top());
        assert!((name.left() - shape.left()).abs() < 1.5);

        bench.click_screen(own.center());
        assert!(engram(&bench, node).in_synapse("Visible"));
        toggle(&mut bench, node, Section::Draws);
        assert!(places_of(&mut bench, "Visible").is_empty());
    }

    #[test]
    fn the_first_words_of_a_synapse_are_as_far_under_its_title_bar_as_an_engrams() {
        let mut bench = Bench::new();
        let [synapse, engram, ..] = bench_nodes(&bench);
        // WHY: with a piece, as an Engram has, its title bar is as tall.
        plug_engram(&mut bench, synapse);
        bench.frame(Vec::new());
        let mut top = |node: NodeId, words: &str| {
            let frame = node_rect(&bench.context, &bench.document, Source::Node(node));
            places_of(&mut bench, words)[0].top() - frame.top()
        };
        let synapse = top(synapse, "Synapse properties");
        let engram = top(engram, "WHAT IT DRAWS");
        assert!((engram - synapse).abs() <= 1.0, "{engram} and {synapse}");
    }

    /// The line of a section on a new node, which is as wide as the node of any other shape.
    fn width_of_a_star() -> Rect {
        let (bench, node) = bench("Star");
        let title = section_id(bench.document.vizlet.id(), node, Section::Look);
        rect_of(&bench, title).unwrap()
    }

    #[test]
    fn every_property_has_an_in_synapse_switch_that_fits_on_the_node() {
        for preset in PRESETS {
            let (bench, node) = bench(preset.name());
            let engram = engram(&bench, node);
            // An Audio has no sections, and a node as wide as any other.
            let title = section_id(bench.document.vizlet.id(), node, Section::Look);
            let title = rect_of(&bench, title);
            assert_eq!(title.is_some(), engram.is_drawn(), "{}", preset.name());
            let line = title.unwrap_or_else(width_of_a_star);
            let look = LOOK_PROPERTIES.iter().copied();
            let look = look.chain(LIST_PROPERTIES);
            let settings = engram.settings().iter().map(|setting| setting.name());
            let points = 0..engram.points().len();
            let points: Vec<String> = points.map(|point| engram.point_name(point)).collect();
            for property in look
                .chain(settings)
                .chain([FIELD_TEXT, FIELD_CANVAS])
                .filter(|name| engram.has_property(name))
                .chain(points.iter().map(String::as_str))
            {
                let id = engram_rows::switch_id(&engram, Place::Node, property);
                let switch = rect_of(&bench, id)
                    .unwrap_or_else(|| panic!("{}: no switch for {property}", preset.name()));
                assert!(
                    switch.left() > line.left() && switch.right() <= line.right() + 1.0,
                    "{} {property}: {switch:?} in {line:?}",
                    preset.name()
                );
            }
        }
    }

    #[test]
    fn every_shape_has_all_its_numbers_on_its_node_and_none_of_them_changes_by_being_shown() {
        for preset in PRESETS {
            let (mut bench, node) = bench(preset.name());
            let before = engram(&bench, node);
            let edits = bench.frame(Vec::new());
            assert!(edits.items.is_empty(), "{}", preset.name());
            assert_eq!(engram(&bench, node), before);
            for setting in before.settings() {
                let is_number =
                    matches!(setting.value(), starvizion_model::SettingValue::Number(_));
                if is_number {
                    let shown = box_rect(&bench, node, setting.name());
                    // WHY: a Grid shows only those of its style, and its size only in pixels.
                    let is_used = before.uses_setting(setting.name());
                    assert_eq!(
                        shown.is_some(),
                        is_used,
                        "{} {}",
                        preset.name(),
                        setting.name()
                    );
                }
            }
            for label in [
                "Fill alpha",
                "Outline thickness",
                "Dash spacing",
                "Outline alpha",
            ] {
                let is_there = box_rect(&bench, node, label).is_some();
                assert_eq!(is_there, before.is_drawn(), "{} {label}", preset.name());
            }
        }
    }

    #[test]
    fn a_grids_style_and_size_are_picked_on_the_node_which_shows_what_they_use() {
        let (mut bench, node) = bench("Grid");
        let shows = |bench: &Bench, name: &str| box_rect(bench, node, name).is_some();
        assert!(shows(&bench, "Columns") && !shows(&bench, "DotSize"));
        assert!(!shows(&bench, "Width"));
        for (words, now) in [("dots", ["Dots", "Fill"]), ("pixels", ["Dots", "Pixels"])] {
            let at = drawn_at(&mut bench, words);
            bench.click_screen(at);
            let engram = engram(&bench, node);
            let picked = ["GridStyle", "GridSize"].map(|list| engram.option(list).unwrap());
            assert_eq!(picked, now);
        }
        bench.frame(Vec::new());
        assert!(shows(&bench, "Columns") && shows(&bench, "DotSize"));
        assert!(shows(&bench, "Width") && !shows(&bench, "Thickness"));
    }

    #[test]
    fn the_outlines_alignment_and_style_are_picked_on_the_node() {
        let (mut bench, node) = bench("Star");
        let look = engram(&bench, node).look;
        assert_eq!(
            (look.outline_align, look.outline_style, look.dash_spacing),
            (
                OutlineAlign::Centre,
                OutlineStyle::Solid,
                Look::DASH_SPACING
            ),
            "a new Engram's outline lies on the edge, whole"
        );
        let choice = |bench: &Bench, row: &str, name: &str| {
            let id = engram_rows::outline_choice_id(&engram(bench, node), Place::Node, row, name);
            rect_of(bench, id)
                .unwrap_or_else(|| panic!("no {name}"))
                .center()
        };
        for (align, name) in [
            (OutlineAlign::Outside, "Outside"),
            (OutlineAlign::Inside, "Inside"),
            (OutlineAlign::Centre, "Centre"),
        ] {
            let at = choice(&bench, "outline_align", name);
            bench.click_screen(at);
            assert_eq!(engram(&bench, node).look.outline_align, align, "{name}");
        }
        for (style, name) in [
            (OutlineStyle::Dashed, "Dashed"),
            (OutlineStyle::Dotted, "Dotted"),
            (OutlineStyle::Solid, "Solid"),
        ] {
            let at = choice(&bench, "outline_style", name);
            bench.click_screen(at);
            assert_eq!(engram(&bench, node).look.outline_style, style, "{name}");
        }
        let up = box_rect(&bench, node, "Dash spacing").unwrap().right_top() + vec2(-3.0, 3.0);
        bench.click_screen(up);
        assert_eq!(
            engram(&bench, node).look.dash_spacing,
            Look::DASH_SPACING + 1.0
        );
    }

    #[test]
    fn a_click_on_one_of_the_five_pictures_gives_a_text_that_direction() {
        use starvizion_model::TextDirection::{Down, Horizontal, Up, Upright, UpsideDown};
        for shape in ["Text box", "Text canvas"] {
            let (mut bench, node) = bench(shape);
            // WHY: the node of another shape takes a frame more to get its width.
            bench.frame(Vec::new());
            let direction = |bench: &Bench| engram(bench, node).shape().text().unwrap().direction;
            assert_eq!(direction(&bench), Horizontal, "a new {shape}");
            let mut last_right = f32::NEG_INFINITY;
            for picked in [UpsideDown, Up, Down, Upright] {
                let id = engram_rows::direction_id(&engram(&bench, node), Place::Node, picked);
                let button = rect_of(&bench, id).unwrap_or_else(|| panic!("no {picked:?}"));
                assert!(
                    button.left() > last_right,
                    "{picked:?} is beside the others"
                );
                last_right = button.right();
                bench.click_screen(button.center());
                assert_eq!(direction(&bench), picked, "{shape}");
            }
            let id = engram_rows::direction_id(&engram(&bench, node), Place::Node, Horizontal);
            bench.click_screen(rect_of(&bench, id).unwrap().center());
            assert_eq!(direction(&bench), Horizontal, "and back");
        }
    }

    /// Where `words` is drawn, on screen.
    fn drawn_at(bench: &mut Bench, words: &str) -> Pos2 {
        let (_, output) = bench.frame_as(Vec::new(), |_| {});
        let found = output
            .shapes
            .iter()
            .rev()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == words => {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            });
        found.unwrap_or_else(|| panic!("{words} is not drawn"))
    }

    #[test]
    fn picking_text_box_for_a_canvas_on_its_node_clears_the_canvas_formula() {
        let (mut bench, node) = bench("Text canvas");
        let mut synapse = Synapse::new("Chat");
        let object = synapse.add_object();
        synapse.slots.set_formula(FIELD_CANVAS, Some("\"o7\""));
        let id = synapse.id();
        bench.library.insert_synapse(synapse);
        let graph = &mut bench.document.vizlet.graph;
        let far = starvizion_model::GraphPosition { x: 900.0, y: 0.0 };
        let kind = NodeKind::Synapse(id);
        let to = graph.add_node(kind, far, &bench.library).unwrap();
        let from = Endpoint {
            node,
            port: Port::Fixed,
        };
        let to = Endpoint {
            node: to,
            port: Port::Pin(object),
        };
        graph.connect(from, to, &bench.library).unwrap();
        bench.frame(Vec::new());

        let list = drawn_at(&mut bench, "Text canvas");
        bench.click_screen(list);
        bench.frame(Vec::new());
        // WHY: the list is from A to Z, so it is scrolled down to T.
        let first = drawn_at(&mut bench, "Arc band");
        bench.frame(vec![
            egui::Event::PointerMoved(first),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, -5000.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        for _ in 0..20 {
            bench.frame(Vec::new());
        }
        let entry = drawn_at(&mut bench, "Text box");
        bench.click_screen(entry);

        assert!(matches!(engram(&bench, node).shape(), Shape::TextBox(_)));
        let synapse = bench.library.synapse(id).unwrap();
        assert_eq!(synapse.slots.formula(FIELD_CANVAS), None);
    }

    #[test]
    fn every_shape_fits_a_node_at_its_usual_and_its_smallest_width() {
        for preset in PRESETS {
            let (mut bench, node) = bench(preset.name());
            let mut engram = engram(&bench, node);
            engram.look.outline_color = Some(starvizion_model::Rgba::WHITE);
            bench.library.insert_engram(engram);
            for (asked, width) in [(None, 350.0), (Some(1.0), 278.0), (Some(500.0), 500.0)] {
                bench.set_width(node, asked);
                let inside = bench.inside(node);
                let name = preset.name();
                assert!(
                    (inside - width).abs() < 0.6,
                    "{name}: {inside}, not {width}"
                );
            }
        }
    }

    #[test]
    fn a_formula_typed_on_a_node_at_its_smallest_does_not_widen_it_and_has_more_room_on_a_wide_one()
    {
        for (preset, name) in [("Rectangle", "Width"), ("Path", "P2X"), ("Line", "StartX")] {
            let (mut bench, node) = bench(preset);
            let mut typed = Vec::new();
            for width in [278.0, 520.0] {
                bench.set_width(node, Some(width));
                let middle = box_rect(&bench, node, name).unwrap().center();
                bench.click_screen(middle);
                bench.frame(Vec::new());
                bench.type_text("CornerRadius / 2 + CornerRadius / 2");
                for _ in 0..4 {
                    bench.frame(Vec::new());
                }
                assert!((bench.inside(node) - width).abs() < 1.5, "{preset}");
                let id = engram_rows::number_id(&engram(&bench, node), Place::Node, name);
                typed.push(rect_of(&bench, id.with("typed")).unwrap().width());
                bench.press(Key::Escape);
            }
            assert!(typed[1] > typed[0] + 100.0, "{preset}: {typed:?}");
        }
    }

    #[test]
    fn a_widened_node_still_shrinks_when_a_section_folds() {
        let (mut bench, node) = bench("Rectangle");
        bench.set_width(node, Some(400.0));
        let id = Id::unique(("node_frame", bench.document.vizlet.id(), Source::Node(node)));
        let height = |bench: &Bench| -> f32 {
            let frame: Rect = bench.context.data(|data| data.get_temp(id)).unwrap();
            frame.height()
        };
        let open = height(&bench);
        let graph = &mut bench.document.vizlet.graph;
        graph.toggle_section(node, Section::Look).unwrap();
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
        assert!(height(&bench) < open - 80.0);

        let graph = &mut bench.document.vizlet.graph;
        graph.toggle_section(node, Section::Draws).unwrap();
        bench.set_width(node, Some(1.0));
        let folded = bench.inside(node);
        // WHY: its name, its kind, Edit, the × and its piece need more than the smallest width.
        assert!((180.0..275.0).contains(&folded), "{folded}");
    }

    /// Opens or folds a section of `node`, and waits until it is drawn so.
    fn toggle(bench: &mut Bench, node: NodeId, section: Section) {
        let graph = &mut bench.document.vizlet.graph;
        graph.toggle_section(node, section).unwrap();
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
    }

    #[test]
    fn starcalc_starts_folded_and_opened_keeps_the_nodes_width_for_every_shape() {
        for preset in PRESETS {
            let (mut bench, node) = bench(preset.name());
            let folded = &bench.document.vizlet.graph.node(node).unwrap().folded;
            assert!(folded.contains(&Section::StarCalc));
            toggle(&mut bench, node, Section::StarCalc);
            for (asked, width) in [(None, 350.0), (Some(1.0), 278.0), (Some(500.0), 500.0)] {
                bench.set_width(node, asked);
                let inside = bench.inside(node);
                let name = preset.name();
                assert!((inside - width).abs() < 0.6, "{name}: {inside}");
            }
        }
    }

    #[test]
    fn a_long_name_and_a_wrong_one_keep_the_nodes_width() {
        let (mut bench, node) = bench("Custom formula");
        let mut flower = engram(&bench, node);
        flower
            .add_value("AVeryLongNameForAValueOfMyOwnXYZ")
            .unwrap();
        bench.library.insert_engram(flower);
        type_name(&mut bench, node, "Colour");
        for (asked, width) in [(None, 350.0), (Some(1.0), 278.0)] {
            bench.set_width(node, asked);
            assert!((bench.inside(node) - width).abs() < 0.6);
        }
    }

    /// Types `name` in the field for a value of the user's own, without entering it.
    fn type_name(bench: &mut Bench, node: NodeId, name: &str) {
        let id = engram_rows::your_value_id(&engram(bench, node), Place::Node);
        let at = rect_of(bench, id).unwrap().center();
        bench.click_screen(at);
        bench.frame(Vec::new());
        bench.type_text(name);
        bench.frame(Vec::new());
    }

    #[test]
    fn a_value_is_added_on_the_node_set_in_its_box_switched_on_and_taken_away() {
        let (mut bench, node) = bench("Custom formula");
        type_name(&mut bench, node, "sin");
        bench.press(Key::Enter);
        assert_eq!(
            engram(&bench, node).settings().len(),
            6,
            "a function's name"
        );

        let (mut bench, node) = self::bench("Custom formula");
        type_name(&mut bench, node, "Spike");
        assert!(
            !engram(&bench, node).is_added_value("Spike"),
            "not until Enter"
        );
        bench.press(Key::Enter);
        for _ in 0..3 {
            bench.frame(Vec::new());
        }
        enter(&mut bench, node, "Spike", "-7.5");
        assert_eq!(number(&bench, node, "Spike"), -7.5);

        let id = engram_rows::switch_id(&engram(&bench, node), Place::Node, "Spike");
        let at = rect_of(&bench, id).unwrap().center();
        bench.click_screen(at);
        assert!(engram(&bench, node).in_synapse("Spike"));

        let id = engram_rows::remove_id(&engram(&bench, node), Place::Node, "Spike");
        let at = rect_of(&bench, id).unwrap().center();
        bench.click_screen(at);
        let flower = engram(&bench, node);
        assert!(!flower.is_added_value("Spike") && !flower.in_synapse("Spike"));
    }

    #[test]
    fn a_box_on_the_node_changes_the_line_typed_in_the_panel() {
        let (mut bench, node) = bench("Custom formula");
        let context = crate::theme::main_window_context();
        for _ in 0..3 {
            panel(&mut bench, &context, node, Vec::new());
        }
        let id = engram_rows::starcalc_id(&engram(&bench, node));
        context.memory_mut(|memory| memory.request_focus(id));
        panel(&mut bench, &context, node, Vec::new());
        let home = Event::Key {
            key: Key::Home,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        };
        let typed = Event::Text("Size = 25\n".to_owned());
        panel(&mut bench, &context, node, vec![home, typed]);
        let formula = |bench: &Bench| engram(bench, node).custom_formula().unwrap().to_owned();
        assert!(
            formula(&bench).contains("Size = 25\n"),
            "{}",
            formula(&bench)
        );
        assert_eq!(number(&bench, node, "Size"), 25.0);

        bench.frame(Vec::new());
        enter(&mut bench, node, "Size", "60");
        assert!(
            formula(&bench).contains("Size = 60\n"),
            "{}",
            formula(&bench)
        );
        assert!(!formula(&bench).contains("Size = 25"));
    }

    #[test]
    fn the_chain_locks_and_unlocks_and_a_size_that_follows_cannot_be_typed_in() {
        let (mut bench, node) = bench("Rectangle");
        let click_chain = |bench: &mut Bench| {
            let id = engram_rows::chain_id(&engram(bench, node), Place::Node);
            let middle = rect_of(bench, id).unwrap().center();
            bench.click_screen(middle);
            bench.frame(Vec::new());
        };
        enter(&mut bench, node, "Height", "20");
        assert_eq!(number(&bench, node, "Width"), 40.0, "not locked yet");
        click_chain(&mut bench);
        enter(&mut bench, node, "Width", "80");
        assert_eq!(number(&bench, node, "Height"), 40.0);
        enter(&mut bench, node, "Width", "CornerRadius * 10");
        assert_eq!(number(&bench, node, "Height"), 30.0);
        enter(&mut bench, node, "Height", "7");
        assert_eq!(number(&bench, node, "Height"), 30.0, "it follows");
        assert_eq!(number(&bench, node, "Width"), 60.0);
        enter(&mut bench, node, "CornerRadius", "2");
        let drawn = crate::engram_formulas::resolved(&engram(&bench, node));
        assert_eq!(drawn.sizes(), Some([20.0, 10.0]));
        click_chain(&mut bench);
        enter(&mut bench, node, "Height", "7");
        assert_eq!(number(&bench, node, "Height"), 7.0, "a plain number again");
        assert!(engram(&bench, node).size_lock().is_none());
    }
}
