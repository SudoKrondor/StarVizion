//! A Glia's node (D70): its piece at the top right, then its groups OPACITY AND BLENDING and DROP
//! SHADOW, which fold. The rows are the Selected Node panel's (`glia_rows.rs`), and a change goes into the library
//! at once. Also what happens to a Glia dropped where it does not go; one dropped on a Synapse that
//! has one asks [`SecondOne`](super::second_one::SecondOne).
//!
//! egui-snarl draws the node's one output; that draws all of this.

use eframe::egui::{self, Align, Layout, Rect, Ui, vec2};
use egui_snarl::{OutPinId, Snarl};
use starvizion_model::{Endpoint, Glia, Graph, Item, Library, NodeId, NodeKind, PinType, Section};

use super::second_one::{OneEach, plug_one};
use super::{DraggedPiece, Edits, Viewer};
use crate::engram_rows::Place;
use crate::glia_rows::{self, GliaRows};
use crate::graph_view::{GraphNode, Kind, Nib, Source};
use crate::pieces::PieceLook;
use crate::synapse_rows;

const SYNAPSES_ONLY: &str =
    "A Glia plugs into a Synapse only. The Synapse goes into the NeuroNode.";
const NOT_AN_ENGRAM: &str = "An Engram does not plug into a Glia. Plug both into a Synapse.";

impl Viewer<'_> {
    /// All of a Glia's node under its title. Returns its piece.
    pub(super) fn glia_body(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        pin: OutPinId,
    ) -> PieceLook {
        let width = self.inner_width(ui, &snarl[pin.node]);
        let Some((node, before)) = self.glia_at(snarl[pin.node].source) else {
            return self.output_piece(ui, snarl, pin, width);
        };
        let mut glia = before.clone();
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
                self.glia_sections(ui, node, &mut glia);
                look
            })
            .inner;
        self.glia_changed(&before, glia);
        look
    }

    fn glia_at(&self, source: Source) -> Option<(NodeId, Glia)> {
        let Source::Node(node) = source else {
            return None;
        };
        let NodeKind::Glia(glia) = self.graph.node(node)?.kind else {
            return None;
        };
        Some((node, self.library.glia(glia)?.clone()))
    }

    fn glia_sections(&mut self, ui: &mut Ui, node: NodeId, glia: &mut Glia) {
        let rows = GliaRows::new(glia, Place::Node);
        for section in [Section::Blending, Section::Shadow] {
            let folded = (self.graph.node(node)).is_some_and(|node| node.folded.contains(&section));
            let note = if folded && glia_rows::has_rows(glia, section) {
                " (in Synapse)"
            } else {
                ""
            };
            if !self.section(ui, node, section, note).open {
                continue;
            }
            match section {
                Section::Shadow => rows.shadow(ui, glia),
                _ => rows.blending(ui, glia),
            }
        }
    }

    /// Edits the Glia plugged into the Synapse at `synapse`, from one of its rows.
    pub(super) fn edit_glia_on(&mut self, synapse: NodeId, edit: impl FnOnce(&mut Glia)) {
        let Some(before) = synapse_rows::glia_on(self.graph, synapse, self.library).cloned() else {
            return;
        };
        let mut after = before.clone();
        edit(&mut after);
        self.glia_changed(&before, after);
    }

    /// Hands `after`, `before` as it was just edited, back to be saved, if it changed.
    fn glia_changed(&mut self, before: &Glia, after: Glia) {
        if after != *before {
            self.library.insert_glia(after.clone());
            self.edits.items.push(Item::Glia(after));
        }
    }

    /// An Engram or a drawing let go on a Glia, which has no place for it: refused, saying where
    /// both go.
    pub(super) fn refuse_on_glia(&mut self, ui: &Ui, shown: &GraphNode, rect: Rect) {
        let released = ui.input(|input| input.pointer.any_released());
        if shown.kind != Kind::Glia || !released {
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

/// Why the Glia at `from` cannot go into `to`, which is not a Synapse's socket for one; `None` if
/// what is at `from` is no Glia.
pub(super) fn refusal(graph: &Graph, from: Endpoint, to: NodeId) -> Option<&'static str> {
    let kind = |node| graph.node(node).map(|node| &node.kind);
    let Some(NodeKind::Glia(_)) = kind(from.node) else {
        return None;
    };
    Some(match kind(to) {
        Some(NodeKind::Synapse(_)) => "a Glia goes into \"drop a Glia here\"",
        _ => SYNAPSES_ONLY,
    })
}

/// Plugs the Glia at `from` into the Synapse at `synapse`. If that has another one already, the
/// user is asked instead.
pub(super) fn plug(graph: &mut Graph, library: &Library, from: Endpoint, synapse: NodeId) -> Edits {
    let words = match graph.output_type(from, library) {
        Ok(PinType::Glia) => return plug_one(graph, library, (from, OneEach::Glia), synapse),
        Ok(PinType::Object) => "an Engram or a drawing goes into \"drop an Engram here\"",
        Ok(PinType::Value(_)) => "a Signal or a value goes onto a row",
        Ok(PinType::Kinesis) => "a Kinesis goes into \"drop a Kinesis here\"",
        Ok(PinType::Plugin) => "a plugin goes into \"drop a Plugin here\"",
        Err(error) => return Edits::refused(error.to_string()),
    };
    Edits::refused(words.to_owned())
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Id, Key, LayerId, Order, Pos2};
    use starvizion_model::{GraphPosition, Port};

    use super::super::second_one::{SecondOne, question_id};
    use super::super::tests::Bench;
    use super::super::{NewNode, add_node};
    use super::*;
    use crate::glia_rows::ids;
    use crate::synapse_rows::{NodeOf, NodeValue, PropertyRow};

    /// A graph with a Synapse, a circle on it and one Glia on it, and a second Glia beside it.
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
            let first = add(NewNode::Glia, -480.0, -350.0);
            let second = add(NewNode::Glia, -480.0, 650.0);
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

        fn glia(&self, node: NodeId) -> Glia {
            let NodeKind::Glia(id) = self.graph().node(node).unwrap().kind else {
                panic!("not a Glia");
            };
            self.bench.library.glia(id).unwrap().clone()
        }

        fn graph(&self) -> &Graph {
            &self.bench.document.vizlet.graph
        }

        fn row(&self, field: &str) -> Option<PropertyRow> {
            let NodeKind::Synapse(id) = self.graph().node(self.synapse).unwrap().kind else {
                panic!("not a Synapse");
            };
            let library = &self.bench.library;
            let engrams = synapse_rows::engrams_reaching(self.graph(), self.synapse, library);
            let plugged = synapse_rows::plugged_on(self.graph(), self.synapse, library);
            let synapse = library.synapse(id).unwrap();
            let mut rows = synapse_rows::property_rows(synapse, &engrams, plugged).into_iter();
            rows.find(|row| row.field == field)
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

        fn switch_first(&mut self) {
            let first = self.glia(self.first);
            self.click(ids::switch(&first, Place::Node, FIELD));
        }

        /// Whether the Opacity box on the first Glia's node can be changed, or is grey.
        fn enabled(&self) -> bool {
            let first = self.glia(self.first);
            let id = ids::number(&first, Place::Node, FIELD);
            let response = self.bench.context.read_response(id);
            response.expect("drawn").enabled()
        }

        /// Drops the second Glia on the Synapse, as [`Viewer::drop_piece`] does.
        fn drop_second(&mut self) {
            let (from, synapse) = (fixed(self.second), self.synapse);
            let graph = &mut self.bench.document.vizlet.graph;
            let edits = plug(graph, &self.bench.library, from, synapse);
            let asked = SecondOne {
                synapse,
                dropped: self.second,
                of: OneEach::Glia,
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

        fn change_first(&mut self) -> Glia {
            let mut glia = self.glia(self.first);
            glia.opacity = 0.3;
            glia.set_in_synapse(FIELD, true);
            self.bench.library.insert_glia(glia.clone());
            self.bench.frame(Vec::new());
            glia
        }
    }

    const FIELD: &str = "Opacity";

    #[test]
    fn opacity_is_grey_until_its_switch_turns_it_on_which_gives_the_synapse_its_row() {
        let mut plugged = Plugged::new();
        assert!(!plugged.enabled(), "grey while off");
        assert_eq!(plugged.row(FIELD), None, "no row while off");

        plugged.switch_first();

        assert!(plugged.glia(plugged.first).in_synapse(FIELD));
        assert!(plugged.enabled());
        let on_node = plugged.row(FIELD).unwrap().on_node.unwrap();
        assert_eq!(
            (on_node.of, on_node.value),
            (NodeOf::Glia, NodeValue::Number(1.0))
        );
        assert_eq!(on_node.name, "New Glia");
    }

    #[test]
    fn a_number_typed_on_the_synapses_row_changes_on_the_glia_and_the_other_way() {
        let mut plugged = Plugged::new();
        plugged.switch_first();
        let vizlet = plugged.bench.document.vizlet.id();
        let on_row = Id::unique(("row_number", vizlet, plugged.synapse, FIELD));
        plugged.click(on_row);
        plugged.bench.type_text("40");
        plugged.bench.press(Key::Enter);
        plugged.bench.frame(Vec::new());
        assert_eq!(plugged.glia(plugged.first).opacity, 0.4);

        let first = plugged.glia(plugged.first);
        plugged.click(ids::number(&first, Place::Node, FIELD));
        plugged.bench.type_text("75");
        plugged.bench.press(Key::Enter);
        plugged.bench.frame(Vec::new());
        assert_eq!(plugged.glia(plugged.first).opacity, 0.75);
        assert_eq!(
            plugged.row(FIELD).unwrap().on_node.unwrap().value,
            NodeValue::Number(0.75)
        );
    }

    #[test]
    fn yes_resets_the_first_glia_and_the_second_one_goes() {
        let mut plugged = Plugged::new();
        let before = plugged.change_first();
        plugged.drop_second();
        plugged.answer(true);
        let mut reset = before;
        reset.reset();
        assert_eq!(reset.opacity, 1.0);
        assert!(reset.in_synapse(FIELD), "its switch stays");
        assert_eq!(plugged.glia(plugged.first), reset);
        assert!(plugged.graph().node(plugged.second).is_none());
        assert_eq!(
            plugged.graph().glia_on(plugged.synapse),
            Some(plugged.first)
        );
    }

    #[test]
    fn no_and_escape_leave_the_first_glia_as_it_is_and_the_second_one_goes() {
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
            assert_eq!(plugged.glia(plugged.first), before);
            assert!(plugged.graph().node(plugged.second).is_none());
        }
    }

    #[test]
    fn a_glia_goes_only_into_a_synapses_socket_for_one_and_nothing_else_does() {
        let mut plugged = Plugged::new();
        let (glia, engram) = (fixed(plugged.second), fixed(plugged.engram));
        let bench = &mut plugged.bench;
        let graph = &mut bench.document.vizlet.graph;
        for to in [plugged.neuronode, plugged.engram] {
            assert_eq!(refusal(graph, glia, to), Some(SYNAPSES_ONLY));
        }
        assert_eq!(
            refusal(graph, glia, plugged.synapse),
            Some("a Glia goes into \"drop a Glia here\"")
        );
        assert_eq!(refusal(graph, engram, plugged.neuronode), None);
        assert!(
            graph
                .connect(glia, fixed(plugged.neuronode), &bench.library)
                .is_err()
        );
        let in_socket = plug(graph, &bench.library, engram, plugged.synapse);
        assert!(in_socket.refused.is_some() && !in_socket.graph_changed);
        let kinesis_socket =
            super::super::kinesis_node::plug(graph, &bench.library, glia, plugged.synapse);
        assert_eq!(
            kinesis_socket.refused.as_deref(),
            Some("a Glia goes into \"drop a Glia here\"")
        );
    }

    #[test]
    fn switching_opacity_off_takes_its_row_and_its_signal_off_the_synapse() {
        let mut plugged = Plugged::new();
        plugged.switch_first();
        let graph = &mut plugged.bench.document.vizlet.graph;
        let library = &mut plugged.bench.library;
        let NodeKind::Synapse(id) = graph.node(plugged.synapse).unwrap().kind else {
            unreachable!()
        };
        let mut synapse = library.synapse(id).unwrap().clone();
        synapse.slots.set_formula(FIELD, Some("0.5"));
        library.insert_synapse(synapse);
        plugged.switch_first();
        assert_eq!(plugged.row(FIELD), None);
        let synapse = plugged.bench.library.synapse(id).unwrap();
        assert_eq!(synapse.slots.formula(FIELD), None, "its formula goes too");
    }

    /// Whether the part with this id on the first Glia's node can be changed, or is grey.
    fn enabled_at(plugged: &Plugged, id: Id) -> bool {
        let response = plugged.bench.context.read_response(id);
        response.expect("drawn").enabled()
    }

    #[test]
    fn the_shadows_offsets_wait_for_alpha_whose_switch_gives_the_synapse_its_row() {
        let mut plugged = Plugged::new();
        let first = plugged.glia(plugged.first);
        let (alpha, x) = ("ShadowAlpha", "ShadowX");
        assert!(!enabled_at(
            &plugged,
            ids::number(&first, Place::Node, alpha)
        ));
        assert!(!enabled_at(&plugged, ids::number(&first, Place::Node, x)));
        assert!(
            !enabled_at(&plugged, ids::switch(&first, Place::Node, x)),
            "Alpha first"
        );

        plugged.click(ids::switch(&first, Place::Node, alpha));

        assert!(plugged.glia(plugged.first).shadow_on());
        assert!(enabled_at(&plugged, ids::number(&first, Place::Node, x)));
        assert!(enabled_at(&plugged, ids::switch(&first, Place::Node, x)));
        let on_node = plugged.row(alpha).unwrap().on_node.unwrap();
        assert_eq!(on_node.value, NodeValue::Number(0.6));
        assert_eq!(plugged.row(x), None, "its value comes from the Glia");

        plugged.click(ids::switch(&first, Place::Node, x));
        assert_eq!(plugged.row(x).unwrap().label, "Shadow X");
        let vizlet = plugged.bench.document.vizlet.id();
        plugged.click(Id::unique(("row_number", vizlet, plugged.synapse, x)));
        plugged.bench.type_text("7");
        plugged.bench.press(Key::Enter);
        plugged.bench.frame(Vec::new());
        assert_eq!(
            plugged.glia(plugged.first).shadow_x,
            7.0,
            "typed on the row"
        );
    }

    #[test]
    fn switching_alpha_off_takes_every_row_of_the_shadow_and_their_formulas_off_the_synapse() {
        let mut plugged = Plugged::new();
        let mut glia = plugged.glia(plugged.first);
        for property in ["ShadowAlpha", "ShadowY", "ShadowColour"] {
            glia.set_in_synapse(property, true);
        }
        plugged.bench.library.insert_glia(glia.clone());
        plugged.bench.frame(Vec::new());
        let NodeKind::Synapse(id) = plugged.graph().node(plugged.synapse).unwrap().kind else {
            unreachable!()
        };
        let mut synapse = plugged.bench.library.synapse(id).unwrap().clone();
        synapse.slots.set_formula("ShadowY", Some("4"));
        synapse.slots.set_formula("ShadowColour", Some("#FF0000FF"));
        plugged.bench.library.insert_synapse(synapse);
        plugged.bench.frame(Vec::new());
        assert!(plugged.row("ShadowColour").is_some());

        plugged.click(ids::switch(&glia, Place::Node, "ShadowAlpha"));

        for field in ["ShadowAlpha", "ShadowY", "ShadowColour"] {
            assert_eq!(plugged.row(field), None, "{field}");
        }
        let synapse = plugged.bench.library.synapse(id).unwrap();
        assert_eq!(synapse.slots.formula("ShadowY"), None);
        assert_eq!(synapse.slots.formula("ShadowColour"), None);
    }
}
