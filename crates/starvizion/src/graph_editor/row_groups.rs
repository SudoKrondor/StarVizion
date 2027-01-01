//! The groups of a Synapse's rows (D110): one for its Engrams, one for its Kinesis and one for its Glia, each under a
//! bar with the names and the colour of those nodes' title bars, so that it is plain which node a row belongs to.
//!
//! A click on the bar folds the group. Folded, the bar says what is in it, and the wires of its rows end there.

use eframe::egui::{
    self, Align, Color32, Layout, Rect, RichText, Sense, Ui, UiBuilder, pos2, vec2,
};
use egui_snarl::{NodeId as SnarlId, Snarl};
use starvizion_model::{NodeId, Section};

use super::engram_node::section_id;
use super::synapse_node::state_of;
use super::{Edits, Viewer, tint_colour};
use crate::graph_view::{GraphNode, SynapseView, Tint};
use crate::synapse_check::FormulaErrors;
use crate::synapse_rows::{self, PropertyRow};

/// The groups, top to bottom: as the nodes are listed under the box.
const GROUPS: [(Section, Tint); 3] = [
    (Section::EngramRows, Tint::Engram),
    (Section::KinesisRows, Tint::Kinesis),
    (Section::GliaRows, Tint::Glia),
];

const BAR_HEIGHT: f32 = 24.0;

/// The words on a bar after its name, a little weaker, on a dark bar in every theme.
const WEAK: Color32 = Color32::from_gray(0xD0);

/// A group's bar: which it is, and what it says.
struct Bar {
    section: Section,
    tint: Tint,
    name: String,
    /// After the name while it is folded.
    note: String,
}

impl Viewer<'_> {
    /// The rows of `view`, but for the Synapse's own size and place, each group under its bar. With "Filled only" a
    /// group with no row in use is left out.
    pub(super) fn row_groups(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        (node, model): (SnarlId, NodeId),
        view: &SynapseView,
        errors: &FormulaErrors,
    ) {
        for (section, tint) in GROUPS {
            let rows = || {
                let rows = view.rows.iter().enumerate();
                rows.filter(move |(_, row)| row.row.group() == Some(section))
            };
            let shown: Vec<&PropertyRow> = rows()
                .map(|(_, row)| &row.row)
                .filter(|row| row.shown_in(view.rows_view))
                .collect();
            if shown.is_empty() {
                continue;
            }
            let bar = Bar {
                section,
                tint,
                name: self.name_of_group(model, section),
                note: format!("{} · {}", state_of(&shown, errors), what_is_in(&shown)),
            };
            if !self.group_bar(ui, snarl, (node, model), view, &bar) {
                continue;
            }
            let mut gradient_open = None;
            for (at, row) in rows() {
                if row.row.gradient_part().is_some() {
                    // WHY: its rows lie together, so the first one draws the group's title and bar.
                    let open = *gradient_open.get_or_insert_with(|| {
                        self.gradient_group(ui, snarl, (node, model), view, errors)
                    });
                    if !open {
                        continue;
                    }
                }
                if row.row.shown_in(view.rows_view) {
                    self.row_and_formula(ui, snarl, (node, model), (at, row), errors);
                }
            }
        }
    }

    /// The names of the nodes the rows of `section` come from. One row drives every Engram, so they share a group.
    fn name_of_group(&self, model: NodeId, section: Section) -> String {
        let (graph, library) = (&*self.graph, &*self.library);
        let name = match section {
            Section::KinesisRows => {
                synapse_rows::kinesis_on(graph, model, library).map(|kinesis| kinesis.name.clone())
            }
            Section::GliaRows => {
                synapse_rows::glia_on(graph, model, library).map(|glia| glia.name.clone())
            }
            _ => {
                let engrams = synapse_rows::engrams_reaching(graph, model, library);
                let names: Vec<&str> = engrams.iter().map(|engram| engram.name.as_str()).collect();
                Some(names.join(", "))
            }
        };
        name.unwrap_or_default()
    }

    /// The bar of a group, which folds it or opens it when clicked. Whether it is folded is kept in the graph, so it is
    /// saved. Returns whether it is open.
    fn group_bar(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        (node, model): (SnarlId, NodeId),
        view: &SynapseView,
        bar: &Bar,
    ) -> bool {
        let section = bar.section;
        let open = (self.graph.node(model)).is_some_and(|node| !node.folded.contains(&section));
        ui.add_space(2.0);
        let (rect, _) = ui.allocate_exact_size(vec2(self.body_width, BAR_HEIGHT), Sense::hover());
        let id = section_id(self.drawn_in, model, section);
        let response = ui
            .interact(rect, id, Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        ui.painter().rect_filled(rect, 4.0, tint_colour(bar.tint));
        paint_words(ui, rect, bar, open);
        if response.clicked() {
            let result = self.graph.toggle_section(model, section);
            self.edits.merge(Edits::from_result(result));
            // WHY: this frame still shows it as it was.
            ui.ctx().request_repaint();
        }
        if open {
            return true;
        }
        response.on_hover_text(format!("{}{}", bar.name, bar.note));
        self.wires_end_at(rect, snarl, (node, view), |row| {
            row.group() == Some(section)
        });
        self.open_for_a_drop(ui, (model, section, &bar.name), rect);
        false
    }
}

fn paint_words(ui: &mut Ui, rect: Rect, bar: &Bar, open: bool) {
    let inside = Rect::from_min_max(
        pos2(rect.left() + 8.0, rect.top()),
        pos2(rect.right() - 6.0, rect.bottom()),
    );
    let layout = Layout::left_to_right(Align::Center);
    let mut line = ui.new_child(UiBuilder::new().max_rect(inside).layout(layout));
    line.spacing_mut().item_spacing.x = 4.0;
    let mark = if open { "⏷" } else { "⏵" };
    line.label(RichText::new(mark).small().color(Color32::WHITE));
    let name = RichText::new(&bar.name).strong().color(Color32::WHITE);
    let whole = line.available_width();
    line.scope(|line| {
        if !open {
            // WHY: the names of several Engrams leave room for what is in the group.
            line.set_max_width(whole * 0.6);
        }
        line.add(egui::Label::new(name).truncate());
    });
    if !open {
        let note = RichText::new(bar.note.trim_start()).small().color(WEAK);
        line.add(egui::Label::new(note).truncate());
    }
}

/// What `rows` are called, one after the other; those of the gradient are one.
fn what_is_in(rows: &[&PropertyRow]) -> String {
    let mut names: Vec<&str> = Vec::new();
    for row in rows {
        let name = match row.gradient_part() {
            Some(_) => "Gradient",
            None => row.label.as_str(),
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names.join(", ")
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Id, Pos2};
    use starvizion_model::{Endpoint, GraphPosition, NodeKind, Port, RowsView};

    use super::super::axis_box::LIST_WIDTH;
    use super::super::tests::{Bench, row, synapse, words_at};
    use super::super::{NewNode, add_node, add_pin};
    use super::*;

    /// A Synapse with a circle, a Kinesis, and a Glia with its Opacity In Synapse. The stick of the bench is not
    /// wired to it.
    struct Grouped {
        bench: Bench,
        synapse: NodeId,
    }

    fn fixed(node: NodeId) -> Endpoint {
        Endpoint {
            node,
            port: Port::Fixed,
        }
    }

    impl Grouped {
        fn new() -> Grouped {
            let mut bench = Bench::new();
            // WHY: the stick stays, for its Signals.
            let stick = bench.stick_node();
            let old = bench.document.vizlet.graph.nodes().to_vec();
            for node in old.iter().filter(|node| node.id != stick) {
                bench.document.vizlet.graph.remove_node(node.id).unwrap();
            }
            let away = GraphPosition {
                x: 4000.0,
                y: 4000.0,
            };
            bench.move_node(stick, away);
            let mut grouped = Grouped {
                synapse: Grouped::add(&mut bench, NewNode::Synapse, -100.0),
                bench,
            };
            grouped.attach_engram();
            let kinesis = Grouped::add(&mut grouped.bench, NewNode::Kinesis, 2400.0);
            let glia = Grouped::add(&mut grouped.bench, NewNode::Glia, 2800.0);
            let graph = &mut grouped.bench.document.vizlet.graph;
            if let NodeKind::Glia(id) = graph.node(glia).unwrap().kind {
                let mut glia = grouped.bench.library.glia(id).unwrap().clone();
                glia.set_in_synapse("Opacity", true);
                grouped.bench.library.insert_glia(glia);
            }
            for (node, port) in [(kinesis, Port::Kinesis), (glia, Port::Glia)] {
                let to = Endpoint {
                    node: grouped.synapse,
                    port,
                };
                let library = &grouped.bench.library;
                graph.connect(fixed(node), to, library).unwrap();
            }
            grouped.settle();
            grouped
        }

        fn add(bench: &mut Bench, new: NewNode, x: f32) -> NodeId {
            let at = GraphPosition { x, y: -350.0 };
            let graph = &mut bench.document.vizlet.graph;
            add_node(graph, new, at, &mut bench.library).1.unwrap()
        }

        fn attach_engram(&mut self) {
            let engram = Grouped::add(&mut self.bench, NewNode::Engram, 2000.0);
            let graph = &mut self.bench.document.vizlet.graph;
            let library = &mut self.bench.library;
            let edits = add_pin(graph, library, fixed(engram), self.synapse);
            assert_eq!(edits.refused, None);
        }

        fn settle(&mut self) {
            for _ in 0..4 {
                self.bench.frame(Vec::new());
            }
        }

        /// The bar of `section` on screen, `None` if it was not drawn.
        fn bar(&self, section: Section) -> Option<Rect> {
            let vizlet = self.bench.document.vizlet.id();
            let id: Id = section_id(vizlet, self.synapse, section);
            let response = self.bench.context.read_response(id)?;
            Some(self.bench.document.view.to_screen() * response.rect)
        }

        fn click_bar(&mut self, section: Section) {
            let at = self.bar(section).expect("the bar is drawn").center();
            self.bench.click_screen(at);
            self.settle();
        }

        fn is_folded(&self, section: Section) -> bool {
            let node = self.bench.document.vizlet.graph.node(self.synapse).unwrap();
            node.folded.contains(&section)
        }

        fn row_at(&self, field: &str) -> Rect {
            self.bench.row_rect(row(&self.bench, self.synapse, field))
        }

        fn says(&mut self, words: &str) -> bool {
            words_at(&mut self.bench, words).is_some()
        }
    }

    #[test]
    fn each_row_is_under_the_bar_of_the_node_it_comes_from() {
        let grouped = Grouped::new();
        let bar = |section| grouped.bar(section).expect("the bar is drawn").center().y;
        let line = |field| grouped.row_at(field).center().y;
        let down = [
            bar(Section::EngramRows),
            line("Colour"),
            bar(Section::KinesisRows),
            line("PositionX"),
            line("PositionY"),
            bar(Section::GliaRows),
            line("Opacity"),
        ];
        assert!(down.is_sorted(), "{down:?}");
    }

    #[test]
    fn the_bar_has_the_names_of_all_the_engrams_and_the_rows_have_theirs_in_words() {
        let mut grouped = Grouped::new();
        assert!(grouped.says("Position X") && grouped.says("Position Y"));
        assert!(grouped.says("Fill colour") && !grouped.says("on New Kinesis"));
        grouped.attach_engram();
        grouped.settle();
        assert!(grouped.says("New Circle, New Circle 2"));
    }

    #[test]
    fn a_click_on_a_bar_folds_its_group_and_the_bar_says_what_is_in_it() {
        let mut grouped = Grouped::new();
        grouped.click_bar(Section::KinesisRows);
        assert!(grouped.is_folded(Section::KinesisRows));
        assert!(grouped.says("· Position X, Position Y"));
        assert!(!grouped.says("Position X"), "the row itself is gone");
        assert!(grouped.says("Fill colour"), "the others stay");

        grouped.click_bar(Section::KinesisRows);
        assert!(!grouped.is_folded(Section::KinesisRows));
        assert!(grouped.says("Position X"));
    }

    #[test]
    fn a_signal_let_go_on_a_folded_bar_opens_it_and_one_on_a_row_there_is_said_on_the_bar() {
        let mut grouped = Grouped::new();
        grouped.click_bar(Section::KinesisRows);
        let bar = grouped.bar(Section::KinesisRows).unwrap().center();
        let axis = grouped.bench.axis(1);
        let refused = grouped.bench.drop_at(axis, bar).refused.expect("a hint");
        assert!(refused.starts_with("New Kinesis is open now"), "{refused}");
        assert!(!grouped.is_folded(Section::KinesisRows));
        assert!(synapse(&grouped.bench, grouped.synapse).inputs().is_empty());

        grouped.settle();
        let line = grouped.row_at("PositionX").center();
        let axis = grouped.bench.axis(1);
        assert_eq!(grouped.bench.drop_at(axis, line).refused, None);
        grouped.settle();
        grouped.click_bar(Section::KinesisRows);
        assert!(grouped.says("(in use) · Position X, Position Y"));
    }

    #[test]
    fn filled_only_leaves_out_the_groups_with_no_row_in_use() {
        let mut grouped = Grouped::new();
        let mut changed = synapse(&grouped.bench, grouped.synapse).clone();
        changed.slots.set_formula("Opacity", Some("time / 9"));
        grouped.bench.library.insert_synapse(changed);
        let graph = &mut grouped.bench.document.vizlet.graph;
        graph
            .set_rows_view(grouped.synapse, RowsView::Filled)
            .unwrap();
        grouped.settle();
        assert!(grouped.bar(Section::GliaRows).is_some());
        assert_eq!(grouped.bar(Section::EngramRows), None);
        assert_eq!(grouped.bar(Section::KinesisRows), None);
    }

    /// Where the round button after the name of the row `field` is.
    fn turn_button(grouped: &Grouped, field: &str) -> Pos2 {
        let line = grouped.row_at(field);
        let scale = grouped.bench.document.view.to_screen().scaling;
        // The hole, the space after it, the list of what the axis does and half the button.
        let along = crate::pieces::NIB_SIZE + 6.0 + LIST_WIDTH + 6.0 + 13.0;
        pos2(line.left() + along * scale, line.center().y)
    }

    #[test]
    fn a_position_is_turned_round_by_the_button_after_its_name_once_a_signal_is_on_it() {
        let mut grouped = Grouped::new();
        let formula = |grouped: &Grouped| {
            let synapse = synapse(&grouped.bench, grouped.synapse);
            synapse.slots.formula("PositionX").map(str::to_owned)
        };
        let line = grouped.row_at("PositionX").center();
        let axis = grouped.bench.axis(1);
        assert_eq!(grouped.bench.drop_at(axis, line).refused, None);
        grouped.settle();
        assert_eq!(formula(&grouped).as_deref(), Some("Axis1"));
        let button = turn_button(&grouped, "PositionX");
        grouped.bench.click_screen(button);
        grouped.settle();
        assert_eq!(formula(&grouped).as_deref(), Some("-Axis1"));
    }
}
