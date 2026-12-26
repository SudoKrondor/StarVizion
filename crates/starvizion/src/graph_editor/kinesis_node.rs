//! A Kinesis's node (D69): its piece at the top right, then its sections TRANSFORM, PIVOT,
//! TRANSITIONS and ANIMATIONS, which fold. The rows are the Selected Node panel's (`kinesis_rows.rs`), and a change goes into the
//! library at once. Also what happens to a Kinesis dropped where it does not go, or on a Synapse
//! that has one.
//!
//! egui-snarl draws the node's one output; that draws all of this.

use eframe::egui::{self, Align, Id, Layout, Rect, RichText, Ui, vec2};
use egui_snarl::{OutPinId, Snarl};
use starvizion_model::{
    Endpoint, Graph, Item, Kinesis, Library, NodeId, NodeKind, PinType, Port, Section,
};

use super::{DraggedPiece, Edits, Viewer};
use crate::engram_rows::Place;
use crate::graph_view::{GraphNode, Kind, Nib, Source};
use crate::kinesis_rows::{self, KinesisRows};
use crate::pieces::PieceLook;
use crate::synapse_rows;

const SYNAPSES_ONLY: &str =
    "A Kinesis plugs into a Synapse only. The Synapse goes into the NeuroNode.";
const NOT_AN_ENGRAM: &str = "An Engram does not plug into a Kinesis. Plug both into a Synapse.";

/// A Kinesis dropped on a Synapse that has one: the user is asked what to do (D69).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SecondKinesis {
    pub synapse: NodeId,
    pub dropped: NodeId,
}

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

    /// Edits the Kinesis plugged into the Synapse at `synapse`, from one of its rows.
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
        let over = pointer.is_some_and(|pos| rect.contains(self.to_screen.inverse() * pos));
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
        Ok(PinType::Plugin) => {
            return Edits::refused("a plugin goes into \"drop a Plugin here\"".to_owned());
        }
        Err(error) => return Edits::refused(error.to_string()),
    }
    match graph.kinesis_on(synapse) {
        Some(first) if first == from.node => Edits::default(),
        Some(_) => Edits {
            second_kinesis: Some(SecondKinesis {
                synapse,
                dropped: from.node,
            }),
            ..Edits::default()
        },
        None => {
            let to = Endpoint {
                node: synapse,
                port: Port::Kinesis,
            };
            Edits::from_result(graph.connect(from, to, library).map(|_| ()))
        }
    }
}

impl SecondKinesis {
    /// What the question says: about the Kinesis there, where else it is plugged in, and what
    /// becomes of the one dropped. `None` if either has gone.
    fn words(self, graph: &Graph, library: &Library) -> Option<String> {
        let first = graph.kinesis_on(self.synapse)?;
        graph.node(self.dropped)?;
        let name = |node| graph.label(node, library);
        let others: Vec<String> = graph
            .synapses_of_kinesis(first)
            .filter(|&synapse| synapse != self.synapse)
            .map(name)
            .collect();
        let mut words = format!(
            "Yes puts the settings of {} back to how a new Kinesis starts. Its In Synapse \
             switches and what is on their rows stay.",
            name(first)
        );
        if !others.is_empty() {
            words += &format!(" It is also plugged into {}.", others.join(", "));
        }
        words += " No leaves it as it is.";
        if self.goes(graph) {
            words += &format!(
                " Either way, {}, the one you dropped, goes away.",
                name(self.dropped)
            );
        }
        Some(words)
    }

    /// Whether the one dropped leaves the graph: it is plugged in nowhere (ours, 2026-12-25).
    fn goes(self, graph: &Graph) -> bool {
        graph.synapses_of_kinesis(self.dropped).next().is_none()
    }

    /// Asks. `Some(true)` for Yes, `Some(false)` for No, Escape or a click outside, `None` while
    /// it is still open.
    pub(super) fn ask(self, ui: &Ui, graph: &Graph, library: &Library) -> Option<bool> {
        let Some(words) = self.words(graph, library) else {
            return Some(false);
        };
        let mut answer = None;
        let modal = egui::Modal::new(question_id()).show(ui.ctx(), |ui| {
            ui.set_max_width(400.0);
            ui.heading("This Synapse already has a Kinesis. Reset it to defaults?");
            ui.label(words);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Yes").clicked() {
                    answer = Some(true);
                }
                if ui.button("No").clicked() {
                    answer = Some(false);
                }
            });
        });
        if answer.is_none() && modal.should_close() {
            answer = Some(false);
        }
        answer
    }

    /// Does what was answered: resets the Kinesis there on `yes`, and takes the one dropped off the
    /// graph.
    pub(super) fn answered(
        self,
        yes: bool,
        graph: &mut Graph,
        library: &mut Library,
        size: starvizion_starcalc::VizletSize,
    ) -> Edits {
        let mut edits = Edits::default();
        if yes && let Some(before) = synapse_rows::kinesis_on(graph, self.synapse, library).cloned()
        {
            let mut after = before.clone();
            after.reset();
            if after != before {
                edits.items = save_kinesis(graph, library, &before, after, size);
            }
        }
        if self.goes(graph) {
            edits.graph_changed = graph.remove_node(self.dropped).is_ok();
        }
        edits
    }
}

fn question_id() -> Id {
    Id::unique("second_kinesis_modal")
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Key, LayerId, Order, Pos2};
    use starvizion_model::{GraphPosition, Units};

    use super::super::tests::{Bench, node_rect};
    use super::super::{NewNode, add_node};
    use super::*;
    use crate::kinesis_rows::ids;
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
            let kinesis = synapse_rows::kinesis_on(self.graph(), self.synapse, library);
            let synapse = library.synapse(id).unwrap();
            let mut rows = synapse_rows::property_rows(synapse, &engrams, kinesis).into_iter();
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
            let asked = SecondKinesis {
                synapse,
                dropped: self.second,
            };
            assert_eq!(edits.second_kinesis, Some(asked));
            assert!(!edits.graph_changed && edits.refused.is_none());
            self.bench.document.second_kinesis = Some(asked);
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
            assert_eq!(self.bench.document.second_kinesis, None);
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
        assert_eq!(row.kinesis.unwrap().value, half / 2.0, "the same place");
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
        assert_eq!(plugged.row("Rotation").kinesis.unwrap().value, 0.0);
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

        /// Whether the box of `field` on the first Kinesis's node can be changed, or is grey.
        fn enabled(&self, field: &str) -> bool {
            let first = self.kinesis(self.first);
            let id = ids::number(&first, Place::Node, field);
            self.bench
                .context
                .read_response(id)
                .expect("drawn")
                .enabled()
        }

        fn switch(&mut self, field: &str) {
            let first = self.kinesis(self.first);
            self.click(ids::switch(&first, Place::Node, field));
        }
    }

    #[test]
    fn an_effects_switch_turns_it_on_its_value_is_grey_until_then_and_the_node_keeps_its_length() {
        let mut plugged = Plugged::new();
        let before = plugged.height();
        for field in ["Typewriter", "FadeIn", "Wave", "WaveSpeed"] {
            assert!(!plugged.enabled(field), "{field} is grey");
        }
        assert!(plugged.enabled("Rotation"), "not an effect");

        plugged.switch("Typewriter");
        plugged.switch("Wave");

        let on: Vec<String> = (plugged.kinesis(plugged.first).properties_in_synapse())
            .map(str::to_owned)
            .collect();
        assert_eq!(on, ["PositionX", "PositionY", "Typewriter", "Wave"]);
        assert!(plugged.enabled("Typewriter") && !plugged.enabled("FadeIn"));
        assert!(plugged.enabled("Wave") && plugged.enabled("WaveSpeed"));
        assert_eq!(plugged.height(), before, "the same length");
        assert_eq!(plugged.row("Wave").kinesis.unwrap().value, 4.0);
    }

    #[test]
    fn wave_speeds_switch_works_only_while_wave_is_on_and_goes_off_with_it() {
        let mut plugged = Plugged::new();
        let speed_on = |plugged: &Plugged| plugged.kinesis(plugged.first).in_synapse("WaveSpeed");
        plugged.switch("WaveSpeed");
        assert!(!speed_on(&plugged), "Wave is off");

        plugged.switch("Wave");
        plugged.switch("WaveSpeed");
        assert!(speed_on(&plugged));
        assert_eq!(plugged.row("WaveSpeed").kinesis.unwrap().value, 1.0);

        plugged.switch("Wave");
        assert!(!speed_on(&plugged), "off with Wave");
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
                assert_eq!(plugged.bench.document.second_kinesis, None);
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
