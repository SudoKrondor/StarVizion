//! A Kinesis's node (D69): its piece at the top right, then its sections TRANSFORM, PIVOT,
//! TRANSITIONS and ANIMATIONS, which fold. The rows are the Selected Node panel's (`kinesis_rows.rs`), and a change goes into the
//! library at once. Also what happens to a Kinesis dropped where it does not go; one dropped on a
//! Synapse that has one asks [`SecondOne`](super::second_one::SecondOne).
//!
//! egui-snarl draws the node's one output; that draws all of this.

use eframe::egui::{self, Align, Layout, Rect, RichText, Ui, vec2};
use egui_snarl::{OutPinId, Snarl};
use starvizion_model::{
    Endpoint, Graph, Item, Kinesis, Library, NodeId, NodeKind, PinType, Section,
};

use super::second_one::{OneEach, plug_one};
use super::{DraggedPiece, Edits, Viewer};
use crate::engram_rows::Place;
use crate::graph_view::{GraphNode, Kind, Nib, Source};
use crate::kinesis_rows::{self, KinesisRows};
use crate::pieces::PieceLook;
use crate::synapse_rows;

const SYNAPSES_ONLY: &str =
    "A Kinesis plugs into a Synapse only. The Synapse goes into the NeuroNode.";
const NOT_AN_ENGRAM: &str = "An Engram does not plug into a Kinesis. Plug both into a Synapse.";

impl Viewer<'_> {
    /// All of a Kinesis's node under its title. Returns its piece.
    pub(super) fn kinesis_body(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        pin: OutPinId,
    ) -> PieceLook {
        let width = self.inner_width(ui, &snarl[pin.node]);
        let Some((node, before)) = self.kinesis_at(snarl[pin.node].source) else {
            return self.output_piece(ui, snarl, pin, width);
        };
        let mut kinesis = before.clone();
        let layout = Layout::top_down(Align::Min);
        let look = ui
            .allocate_ui_with_layout(vec2(width, 0.0), layout, |ui| {
                ui.set_width(width);
                let piece = Layout::right_to_left(Align::Center);
                let size = vec2(width, ui.spacing().interact_size.y);
                let look = ui
                    .allocate_ui_with_layout(size, piece, |ui| {
                        self.output_piece(ui, snarl, pin, width)
                    })
                    .inner;
                self.kinesis_sections(ui, node, &mut kinesis);
                look
            })
            .inner;
        self.kinesis_changed(&before, kinesis);
        look
    }

    fn kinesis_at(&self, source: Source) -> Option<(NodeId, Kinesis)> {
        let Source::Node(node) = source else {
            return None;
        };
        let NodeKind::Kinesis(kinesis) = self.graph.node(node)?.kind else {
            return None;
        };
        Some((node, self.library.kinesis(kinesis)?.clone()))
    }

    fn kinesis_sections(&mut self, ui: &mut Ui, node: NodeId, kinesis: &mut Kinesis) {
        let rows = KinesisRows::new(kinesis, Place::Node, self.size());
        let mut any_open = false;
        let sections = [
            Section::Transform,
            Section::Pivot,
            Section::Transitions,
            Section::Animations,
        ];
        for section in sections {
            let folded = (self.graph.node(node)).is_some_and(|node| node.folded.contains(&section));
            let note = if folded && kinesis_rows::has_rows(kinesis, section) {
                " (in Synapse)"
            } else {
                ""
            };
            if !self.section(ui, node, section, note).open {
                continue;
            }
            any_open = true;
            match section {
                Section::Pivot => rows.pivot(ui, kinesis),
                Section::Transitions => rows.transitions(ui, kinesis),
                Section::Animations => rows.animations(ui, kinesis),
                _ => rows.transform(ui, kinesis),
            }
        }
        if any_open {
            let note = "Switched-on settings become Synapse rows, so a Signal or formula can \
                        drive them.";
            ui.add(egui::Label::new(RichText::new(note).small().weak()).wrap());
        }
    }

    /// Edits the Kinesis plugged into the Synapse at `synapse`, from the units button of a row.
    pub(super) fn edit_kinesis_on(&mut self, synapse: NodeId, edit: impl FnOnce(&mut Kinesis)) {
        let Some(before) = synapse_rows::kinesis_on(self.graph, synapse, self.library).cloned()
        else {
            return;
        };
        let mut after = before.clone();
        edit(&mut after);
        self.kinesis_changed(&before, after);
    }

    /// Hands `after`, `before` as it was just edited, back to be saved, if it changed.
    fn kinesis_changed(&mut self, before: &Kinesis, after: Kinesis) {
        if after != *before {
            let size = self.size();
            let items = save_kinesis(self.graph, self.library, before, after, size);
            self.edits.items.extend(items);
        }
    }

    /// An Engram or a drawing let go on a Kinesis, which has no place for it: refused, saying
    /// where both go.
    pub(super) fn refuse_on_kinesis(&mut self, ui: &Ui, shown: &GraphNode, rect: Rect) {
        let released = ui.input(|input| input.pointer.any_released());
        if shown.kind != Kind::Kinesis || !released {
            return;
        }
        let drawing = egui::DragAndDrop::payload::<DraggedPiece>(ui.ctx())
            .is_some_and(|piece| matches!(piece.nib, Nib::Engram | Nib::Drawing));
        let pointer = ui.input(|input| input.pointer.interact_pos());
        // WHY: `rect` is in graph space, the pointer in screen space.
        let over = self.drawing_in_front()
            && pointer.is_some_and(|pos| rect.contains(self.to_screen.inverse() * pos));
        if drawing && over {
            egui::DragAndDrop::clear_payload(ui.ctx());
            self.edits.merge(Edits::refused(NOT_AN_ENGRAM.to_owned()));
        }
    }
}

/// Puts `after`, an edited Kinesis, in the library, and converts what is typed on the rows it feeds
/// if its units changed. Returns everything changed, to be saved.
pub(super) fn save_kinesis(
    graph: &Graph,
    library: &mut Library,
    before: &Kinesis,
    after: Kinesis,
    size: starvizion_starcalc::VizletSize,
) -> Vec<Item> {
    let converted = synapse_rows::convert_typed_positions(graph, library, (before, &after), size);
    library.insert_kinesis(after.clone());
    let synapses = converted.into_iter().map(Item::Synapse);
    synapses.chain([Item::Kinesis(after)]).collect()
}

/// Why the Kinesis at `from` cannot go into `to`, which is not a Synapse's socket for one; `None`
/// if what is at `from` is no Kinesis.
pub(super) fn refusal(graph: &Graph, from: Endpoint, to: NodeId) -> Option<&'static str> {
    let kind = |node| graph.node(node).map(|node| &node.kind);
    let Some(NodeKind::Kinesis(_)) = kind(from.node) else {
        return None;
    };
    Some(match kind(to) {
        Some(NodeKind::Synapse(_)) => "a Kinesis goes into \"drop a Kinesis here\"",
        _ => SYNAPSES_ONLY,
    })
}

/// Plugs the Kinesis at `from` into the Synapse at `synapse`. If that has another one already, the
/// user is asked instead.
pub(super) fn plug(graph: &mut Graph, library: &Library, from: Endpoint, synapse: NodeId) -> Edits {
    match graph.output_type(from, library) {
        Ok(PinType::Kinesis) => {}
        Ok(PinType::Object) => {
            let words = "an Engram or a drawing goes into \"drop an Engram here\"";
            return Edits::refused(words.to_owned());
        }
        Ok(PinType::Value(_)) => {
            return Edits::refused("a Signal or a value goes onto a row".to_owned());
        }
        Ok(PinType::Glia) => {
            return Edits::refused("a Glia goes into \"drop a Glia here\"".to_owned());
        }
        Ok(PinType::Plugin) => {
            return Edits::refused("a plugin goes into \"drop a Plugin here\"".to_owned());
        }
        Err(error) => return Edits::refused(error.to_string()),
    }
    plug_one(graph, library, (from, OneEach::Kinesis), synapse)
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Id, Key, LayerId, Order, Pos2};
    use starvizion_model::{GraphPosition, Units};

    use starvizion_model::Port;

    use super::super::second_one::{SecondOne, question_id};
    use super::super::tests::{Bench, node_rect};
    use super::super::{NewNode, add_node};
    use super::*;
    use crate::kinesis_rows::ids;
    use crate::synapse_rows::NodeValue;
    use crate::synapse_rows::PropertyRow;

    /// A graph with a Synapse, a circle on it and one Kinesis on it, and a second one beside it.
    struct Plugged {
        bench: Bench,
        synapse: NodeId,
        engram: NodeId,
        neuronode: NodeId,
        first: NodeId,
        second: NodeId,
    }

    fn fixed(node: NodeId) -> Endpoint {
        Endpoint {
            node,
            port: Port::Fixed,
        }
    }

    impl Plugged {
        fn new() -> Plugged {
            let mut bench = Bench::new();
            let old = bench.document.vizlet.graph.nodes().to_vec();
            for node in old {
                bench.document.vizlet.graph.remove_node(node.id).unwrap();
            }
            let mut add = |new, x, y| {
                let graph = &mut bench.document.vizlet.graph;
                let at = GraphPosition { x, y };
                add_node(graph, new, at, &mut bench.library).1.unwrap()
            };
            let first = add(NewNode::Kinesis, -480.0, -350.0);
            // WHY: below the first one's four sections, so neither lies over the other.
            let second = add(NewNode::Kinesis, -480.0, 650.0);
            let synapse = add(NewNode::Synapse, -100.0, -350.0);
            let engram = add(NewNode::Engram, 2000.0, 2000.0);
            let neuronode = add(NewNode::NeuroNode, 2000.0, 3000.0);
            let graph = &mut bench.document.vizlet.graph;
            let circle = super::super::add_pin(graph, &mut bench.library, fixed(engram), synapse);
            assert_eq!(circle.refused, None);
            let edits = plug(graph, &bench.library, fixed(first), synapse);
            assert!(edits.graph_changed, "{:?}", edits.refused);
            for _ in 0..4 {
                bench.frame(Vec::new());
            }
            Plugged {
                bench,
                synapse,
                engram,
                neuronode,
                first,
                second,
            }
        }

        fn kinesis(&self, node: NodeId) -> Kinesis {
            let NodeKind::Kinesis(id) = self.graph().node(node).unwrap().kind else {
                panic!("not a Kinesis");
            };
            self.bench.library.kinesis(id).unwrap().clone()
        }

        fn graph(&self) -> &Graph {
            &self.bench.document.vizlet.graph
        }

        fn row(&self, field: &str) -> PropertyRow {
            let NodeKind::Synapse(id) = self.graph().node(self.synapse).unwrap().kind else {
                panic!("not a Synapse");
            };
            let library = &self.bench.library;
            let engrams = synapse_rows::engrams_reaching(self.graph(), self.synapse, library);
            let plugged = synapse_rows::plugged_on(self.graph(), self.synapse, library);
            let synapse = library.synapse(id).unwrap();
            let mut rows = synapse_rows::property_rows(synapse, &engrams, plugged).into_iter();
            rows.find(|row| row.field == field).unwrap()
        }

        /// The middle of the part with this id on the graph, on screen.
        fn at(&self, id: Id) -> Pos2 {
            let response = self.bench.context.read_response(id).expect("it was drawn");
            self.bench.document.view.to_screen() * response.rect.center()
        }

        fn click(&mut self, id: Id) {
            self.bench.click_screen(self.at(id));
            for _ in 0..3 {
                self.bench.frame(Vec::new());
            }
        }

        /// Drops the second Kinesis on the Synapse, as [`Viewer::drop_piece`] does.
        fn drop_second(&mut self) {
            let (from, synapse) = (fixed(self.second), self.synapse);
            let graph = &mut self.bench.document.vizlet.graph;
            let edits = plug(graph, &self.bench.library, from, synapse);
            let asked = SecondOne {
                synapse,
                dropped: self.second,
                of: OneEach::Kinesis,
            };
            assert_eq!(edits.second_one, Some(asked));
            assert!(!edits.graph_changed && edits.refused.is_none());
            self.bench.document.second_one = Some(asked);
            for _ in 0..3 {
                self.bench.frame(Vec::new());
            }
        }

        /// Clicks Yes or No in the question.
        fn answer(&mut self, yes: bool) {
            let layer = LayerId::new(Order::Foreground, question_id());
            let buttons: Vec<Rect> = self.bench.context.viewport(|viewport| {
                let widgets = viewport.prev_pass.widgets.get_layer(layer);
                widgets
                    .filter(|widget| widget.sense.is_focusable() && widget.sense.senses_click())
                    .map(|widget| widget.rect)
                    .collect()
            });
            assert_eq!(buttons.len(), 2, "Yes and No");
            let button = buttons[usize::from(!yes)];
            self.bench.click_screen(button.center());
            self.bench.frame(Vec::new());
            assert_eq!(self.bench.document.second_one, None);
        }

        fn change_first(&mut self) -> Kinesis {
            let mut kinesis = self.kinesis(self.first);
            kinesis.rotation = 45.0;
            kinesis.position_x = 0.5;
            self.bench.library.insert_kinesis(kinesis.clone());
            kinesis
        }
    }

    #[test]
    fn fit_and_pixels_stay_in_step_on_the_kinesis_and_the_synapses_row() {
        let mut plugged = Plugged::new();
        let half = f64::from(plugged.bench.document.vizlet.window.size.width()) / 2.0;
        plugged.change_first();
        plugged.bench.frame(Vec::new());
        assert_eq!(plugged.row("PositionX").units, Some(Units::Fit));

        let first = plugged.kinesis(plugged.first);
        plugged.click(ids::units(&first, Place::Node, "PositionX"));
        let row = plugged.row("PositionX");
        assert_eq!(row.units, Some(Units::Pixels));
        assert_eq!(
            row.on_node.unwrap().value,
            NodeValue::Number(half / 2.0),
            "the same place"
        );
        assert_eq!(plugged.row("PositionY").units, Some(Units::Fit));

        let vizlet = plugged.bench.document.vizlet.id();
        let on_row = Id::unique(("row_units", vizlet, plugged.synapse, "PositionX"));
        plugged.click(on_row);
        let first = plugged.kinesis(plugged.first);
        assert_eq!((first.x_units, first.position_x), (Units::Fit, 0.5));
    }

    #[test]
    fn a_dot_sets_the_pivot_and_a_switch_gives_the_synapse_a_row() {
        let mut plugged = Plugged::new();
        let first = plugged.kinesis(plugged.first);
        plugged.click(ids::dot(&first, Place::Node, -1.0, 1.0));
        plugged.click(ids::switch(&first, Place::Node, "Rotation"));
        plugged.click(ids::switch(&first, Place::Node, "PositionY"));
        let first = plugged.kinesis(plugged.first);
        assert_eq!((first.pivot_x, first.pivot_y), (-1.0, 1.0));
        let on: Vec<&str> = first.properties_in_synapse().collect();
        assert_eq!(on, ["PositionX", "Rotation"]);
        assert_eq!(
            plugged.row("Rotation").on_node.unwrap().value,
            NodeValue::Number(0.0)
        );
    }

    #[test]
    fn a_wired_axis_turns_the_drawing_as_far_as_the_box_on_its_row_says() {
        let mut plugged = Plugged::new();
        let first = plugged.kinesis(plugged.first);
        plugged.click(ids::switch(&first, Place::Node, "Rotation"));
        let axis = plugged.bench.axis(1).piece;
        let crate::graph_view::Piece::Output(axis) = axis else {
            panic!("an axis is an output");
        };
        let (graph, library) = (
            &mut plugged.bench.document.vizlet.graph,
            &mut plugged.bench.library,
        );
        synapse_rows::plug_row(graph, library, (plugged.synapse, "Rotation"), axis, "Yaw").unwrap();
        for _ in 0..3 {
            plugged.bench.frame(Vec::new());
        }
        assert_eq!(
            plugged.row("Rotation").formula.as_deref(),
            Some("kinesis.Rotation + Yaw * 90"),
            "nothing typed"
        );

        plugged.type_at(plugged.on_row("row_amount", "Rotation"), "450");
        let row = plugged.row("Rotation");
        assert_eq!(row.formula.as_deref(), Some("kinesis.Rotation + Yaw * 450"));
        assert_eq!((row.amount, row.typed), (Some(450.0), false));
    }

    #[test]
    fn a_position_is_typed_as_a_percentage_and_a_pivot_may_lie_outside_the_box() {
        let mut plugged = Plugged::new();
        let first = plugged.kinesis(plugged.first);
        for (field, typed) in [("PositionX", "100"), ("PivotY", "-3.5")] {
            plugged.click(ids::number(&first, Place::Node, field));
            plugged.bench.type_text(typed);
            plugged.bench.press(Key::Enter);
            plugged.bench.frame(Vec::new());
        }
        let first = plugged.kinesis(plugged.first);
        assert_eq!((first.position_x, first.pivot_y), (1.0, -3.5));
    }

    impl Plugged {
        fn height(&self) -> f32 {
            let document = &self.bench.document;
            node_rect(&self.bench.context, document, Source::Node(self.first)).height()
        }

        /// The part `what` of the row of `field` on the Synapse.
        fn on_row(&self, what: &str, field: &str) -> Id {
            let vizlet = self.bench.document.vizlet.id();
            Id::unique((what, vizlet, self.synapse, field))
        }

        fn type_at(&mut self, id: Id, typed: &str) {
            self.click(id);
            self.bench.type_text(typed);
            self.bench.press(Key::Enter);
            self.bench.frame(Vec::new());
        }

        fn switch(&mut self, field: &str) {
            let first = self.kinesis(self.first);
            self.click(ids::switch(&first, Place::Node, field));
        }
    }

    #[test]
    fn an_effects_value_can_always_be_changed_and_the_node_keeps_its_length() {
        let mut plugged = Plugged::new();
        let before = plugged.height();
        let first = plugged.kinesis(plugged.first);
        for field in ["Typewriter", "FadeIn", "SlideIn", "Shake", "ScrollLong"] {
            plugged.type_at(ids::number(&first, Place::Node, field), "3");
            let now = plugged.kinesis(plugged.first);
            assert_eq!(now.value(field), Some(3.0), "{field}");
            assert!(!now.in_synapse(field), "{field}");
        }
        plugged.switch("WaveSpeed");
        let now = plugged.kinesis(plugged.first);
        assert!(now.in_synapse("WaveSpeed") && !now.in_synapse("Wave"));
        assert_eq!(plugged.height(), before, "the same length");
    }

    #[test]
    fn a_number_typed_on_a_row_stays_in_that_synapse_and_the_cross_takes_it_off() {
        let mut plugged = Plugged::new();
        let before = plugged.change_first();
        plugged.type_at(plugged.on_row("row_number", "PositionX"), "20");
        assert_eq!(plugged.kinesis(plugged.first), before, "keeps its own");
        let row = plugged.row("PositionX");
        assert_eq!(row.formula.as_deref(), Some("0.2"));
        assert_eq!(row.only_here, Some(NodeValue::Number(0.2)));

        plugged.type_at(plugged.on_row("row_number", "PositionX"), "30");
        let row = plugged.row("PositionX");
        assert_eq!(row.only_here, Some(NodeValue::Number(0.3)), "again");

        let half = f64::from(plugged.bench.document.vizlet.window.size.width()) / 2.0;
        plugged.click(plugged.on_row("row_units", "PositionX"));
        let row = plugged.row("PositionX");
        assert_eq!(row.units, Some(Units::Pixels));
        let pixels = Some(NodeValue::Number(0.3 * half));
        assert_eq!(row.only_here, pixels, "the same place");

        plugged.click(plugged.on_row("row_back", "PositionX"));
        let row = plugged.row("PositionX");
        assert_eq!((row.formula, row.only_here), (None, None));
    }

    #[test]
    fn slide_from_is_picked_on_the_kinesis_or_for_one_synapse_on_its_row() {
        let mut plugged = Plugged::new();
        let side = |plugged: &Plugged| plugged.kinesis(plugged.first).option("SlideFrom");
        let first = plugged.kinesis(plugged.first);
        plugged.click(ids::side(&first, Place::Node, "Right"));
        assert_eq!(side(&plugged), Some("Right"));
        plugged.switch("SlideFrom");
        let row = plugged.row("SlideFrom");
        assert_eq!(row.on_node.unwrap().value, NodeValue::Option("Right"));
        assert_eq!(row.list.unwrap().now, "Right");

        plugged.click(plugged.on_row("row_option", "SlideFrom").with("Top"));
        assert_eq!(side(&plugged), Some("Right"), "keeps its own");
        let row = plugged.row("SlideFrom");
        assert_eq!(row.only_here, Some(NodeValue::Option("Top")));
    }

    #[test]
    fn leave_same_way_is_ticked_on_the_kinesis() {
        let mut plugged = Plugged::new();
        for on in [true, false] {
            let id = ids::leave(&plugged.kinesis(plugged.first), Place::Node);
            let data = |data: &eframe::egui::util::IdTypeMap| data.get_temp::<Rect>(id);
            let tick = plugged.bench.context.data(data).expect("it was drawn");
            let at = plugged.bench.document.view.to_screen() * tick.center();
            plugged.bench.click_screen(at);
            plugged.bench.frame(Vec::new());
            assert_eq!(plugged.kinesis(plugged.first).leave_same_way, on);
        }
    }

    #[test]
    fn yes_resets_the_first_kinesis_and_the_second_one_goes() {
        let mut plugged = Plugged::new();
        let before = plugged.change_first();
        plugged.drop_second();
        plugged.answer(true);
        let mut reset = before;
        reset.reset();
        assert_eq!(plugged.kinesis(plugged.first), reset);
        assert!(plugged.graph().node(plugged.second).is_none());
        assert_eq!(
            plugged.graph().kinesis_on(plugged.synapse),
            Some(plugged.first)
        );
    }

    #[test]
    fn no_and_escape_leave_the_first_kinesis_as_it_is_and_the_second_one_goes() {
        for escape in [false, true] {
            let mut plugged = Plugged::new();
            let before = plugged.change_first();
            plugged.drop_second();
            if escape {
                plugged.bench.press(Key::Escape);
                plugged.bench.frame(Vec::new());
                assert_eq!(plugged.bench.document.second_one, None);
            } else {
                plugged.answer(false);
            }
            assert_eq!(plugged.kinesis(plugged.first), before);
            assert!(plugged.graph().node(plugged.second).is_none());
        }
    }

    #[test]
    fn a_dropped_kinesis_another_synapse_has_stays_on_the_graph() {
        let mut plugged = Plugged::new();
        let bench = &mut plugged.bench;
        let graph = &mut bench.document.vizlet.graph;
        let at = GraphPosition { x: 3000.0, y: 0.0 };
        let (_, other) = add_node(graph, NewNode::Synapse, at, &mut bench.library);
        let edits = plug(graph, &bench.library, fixed(plugged.second), other.unwrap());
        assert!(edits.graph_changed);
        plugged.drop_second();
        plugged.answer(false);
        assert_eq!(
            plugged.graph().kinesis_on(other.unwrap()),
            Some(plugged.second)
        );
    }

    #[test]
    fn a_kinesis_goes_only_into_a_synapse_and_nothing_else_into_its_socket() {
        let mut plugged = Plugged::new();
        let (kinesis, engram) = (fixed(plugged.second), fixed(plugged.engram));
        let bench = &mut plugged.bench;
        let graph = &mut bench.document.vizlet.graph;
        for to in [plugged.neuronode, plugged.engram] {
            assert_eq!(refusal(graph, kinesis, to), Some(SYNAPSES_ONLY));
        }
        assert_eq!(refusal(graph, engram, plugged.neuronode), None);
        let onto_layer = graph.connect(kinesis, fixed(plugged.neuronode), &bench.library);
        assert!(onto_layer.is_err());
        let in_socket = plug(graph, &bench.library, engram, plugged.synapse);
        assert!(in_socket.refused.is_some() && !in_socket.graph_changed);
    }
}
