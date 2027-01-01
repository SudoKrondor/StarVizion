//! A Glia's node (D70): its piece at the top right, then its groups, which fold, in the order of
//! [`GLIA_GROUPS`]. The rows are the Selected Node panel's (`glia_rows.rs`), and a change goes into the
//! library at once. Also what happens to a Glia dropped where it does not go; one dropped on a Synapse that
//! has one asks [`SecondOne`](super::second_one::SecondOne).
//!
//! egui-snarl draws the node's one output; that draws all of this.

use eframe::egui::{self, Align, Layout, Rect, Ui, vec2};
use egui_snarl::{OutPinId, Snarl};
use starvizion_model::{
    Endpoint, GLIA_GROUPS, Glia, Graph, Item, Library, NodeId, NodeKind, PinType,
};

use super::second_one::{OneEach, plug_one};
use super::{DraggedPiece, Edits, Viewer};
use crate::engram_rows::Place;
use crate::glia_rows::{self, GliaRows};
use crate::graph_view::{GraphNode, Kind, Nib, Source};
use crate::pieces::PieceLook;
use crate::synapse_rows;

const SYNAPSES_ONLY: &str = "A Glia plugs into a Synapse only. The Synapse goes into the Vizlet.";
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
        for (section, _) in GLIA_GROUPS {
            let folded = (self.graph.node(node)).is_some_and(|node| node.folded.contains(&section));
            let note = if folded && glia_rows::has_rows(glia, section) {
                " (in Synapse)"
            } else {
                ""
            };
            if self.section(ui, node, section, note).open {
                rows.group(ui, glia, section);
            }
        }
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

/// Why the Glia at `from` cannot go into `to`, which is no place for one; `None` if
/// what is at `from` is no Glia.
pub(super) fn refusal(graph: &Graph, from: Endpoint, to: Option<NodeId>) -> Option<&'static str> {
    let kind = |node| graph.node(node).map(|node| &node.kind);
    let Some(NodeKind::Glia(_)) = kind(from.node) else {
        return None;
    };
    Some(match to.and_then(kind) {
        Some(NodeKind::Synapse(_)) => synapse_rows::where_it_goes(PinType::Glia),
        _ => SYNAPSES_ONLY,
    })
}

/// Plugs the Glia at `from` into the Synapse at `synapse`. If that has another one already, the
/// user is asked instead.
pub(super) fn plug(graph: &mut Graph, library: &Library, from: Endpoint, synapse: NodeId) -> Edits {
    match graph.output_type(from, library) {
        Ok(PinType::Glia) => plug_one(graph, library, (from, OneEach::Glia), synapse),
        Ok(other) => Edits::refused(synapse_rows::where_it_goes(other).to_owned()),
        Err(error) => Edits::refused(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Id, Key, LayerId, Order, Pos2};
    use starvizion_model::{GraphPosition, Port, Section, StopAt};

    use super::super::second_one::{SecondOne, question_id};
    use starvizion_model::GradientOver;

    use super::super::tests::Bench;
    use super::super::{NewNode, add_node, graph_place};
    use super::*;
    use crate::colour_picker;
    use crate::glia_rows::ids;
    use crate::gradient_bar;
    use crate::synapse_rows::{NodeOf, NodeValue, PropertyRow};

    /// A graph with a Synapse, a circle on it and one Glia on it, and a second Glia beside it.
    struct Plugged {
        bench: Bench,
        synapse: NodeId,
        engram: NodeId,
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
            let graph = &mut bench.document.vizlet.graph;
            let circle = super::super::add_pin(graph, &mut bench.library, fixed(engram), synapse);
            assert_eq!(circle.refused, None);
            let edits = plug(graph, &bench.library, fixed(first), synapse);
            assert!(edits.graph_changed, "{:?}", edits.refused);
            for section in [Section::OuterGlow, Section::Blending, Section::Shadow] {
                graph.toggle_section(first, section).unwrap();
            }
            for _ in 0..4 {
                bench.frame(Vec::new());
            }
            Plugged {
                bench,
                synapse,
                engram,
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
    fn opacity_is_changed_with_its_switch_off_and_on_gives_the_synapse_its_row() {
        let mut plugged = Plugged::new();
        let first = plugged.glia(plugged.first);
        plugged.click(ids::number(&first, Place::Node, FIELD));
        plugged.bench.type_text("75");
        plugged.bench.press(Key::Enter);
        plugged.bench.frame(Vec::new());
        assert_eq!(plugged.glia(plugged.first).opacity, 0.75);
        assert_eq!(plugged.row(FIELD), None, "no row while off");

        plugged.switch_first();

        assert!(plugged.glia(plugged.first).in_synapse(FIELD));
        let on_node = plugged.row(FIELD).unwrap().on_node.unwrap();
        assert_eq!(
            (on_node.of, on_node.value),
            (NodeOf::Glia, NodeValue::Number(0.75))
        );
        assert_eq!(on_node.name, "New Glia");
    }

    #[test]
    fn a_number_typed_on_the_synapses_row_leaves_the_glia_its_own() {
        let mut plugged = Plugged::new();
        plugged.switch_first();
        let vizlet = plugged.bench.document.vizlet.id();
        plugged.click(Id::unique(("row_number", vizlet, plugged.synapse, FIELD)));
        plugged.bench.type_text("40");
        plugged.bench.press(Key::Enter);
        plugged.bench.frame(Vec::new());
        assert_eq!(plugged.glia(plugged.first).opacity, 1.0);
        let row = plugged.row(FIELD).unwrap();
        assert_eq!(row.only_here, Some(NodeValue::Number(0.4)));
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
        for to in [None, Some(plugged.engram)] {
            assert_eq!(refusal(graph, glia, to), Some(SYNAPSES_ONLY));
        }
        assert_eq!(
            refusal(graph, glia, Some(plugged.synapse)),
            Some("a Glia goes on \"drop here to attach\"")
        );
        assert_eq!(refusal(graph, engram, None), None);
        assert!(graph.add_layer(glia.node, &bench.library).is_err());
        let in_socket = plug(graph, &bench.library, engram, plugged.synapse);
        assert!(in_socket.refused.is_some() && !in_socket.graph_changed);
        let kinesis_socket =
            super::super::kinesis_node::plug(graph, &bench.library, glia, plugged.synapse);
        assert_eq!(
            kinesis_socket.refused.as_deref(),
            Some("a Glia goes on \"drop here to attach\"")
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

    #[test]
    fn each_switch_of_the_shadow_is_its_own_and_off_takes_only_its_row_and_formula() {
        let mut plugged = Plugged::new();
        let first = plugged.glia(plugged.first);
        plugged.click(ids::switch(&first, Place::Node, "ShadowX"));
        assert_eq!(plugged.row("ShadowX").unwrap().label, "Shadow X");
        assert_eq!(plugged.row("ShadowAlpha"), None);
        plugged.click(ids::switch(&first, Place::Node, "ShadowAlpha"));
        let NodeKind::Synapse(id) = plugged.graph().node(plugged.synapse).unwrap().kind else {
            unreachable!()
        };
        let mut synapse = plugged.bench.library.synapse(id).unwrap().clone();
        synapse.slots.set_formula("ShadowX", Some("4"));
        synapse.slots.set_formula("ShadowAlpha", Some("0.5"));
        plugged.bench.library.insert_synapse(synapse);
        plugged.bench.frame(Vec::new());

        plugged.click(ids::switch(&first, Place::Node, "ShadowAlpha"));

        assert_eq!(plugged.row("ShadowAlpha"), None);
        assert!(plugged.row("ShadowX").is_some());
        let synapse = plugged.bench.library.synapse(id).unwrap();
        assert_eq!(synapse.slots.formula("ShadowAlpha"), None);
        assert_eq!(synapse.slots.formula("ShadowX"), Some("4"));
    }

    #[test]
    fn a_glow_has_the_engrams_colour_until_one_is_picked_and_again_after_the_button() {
        let mut plugged = Plugged::new();
        let mut first = plugged.glia(plugged.first);
        first.set_in_synapse("OuterGlowColour", true);
        plugged.bench.library.insert_glia(first.clone());
        plugged.bench.frame(Vec::new());
        let orange = NodeValue::Colour(starvizion_model::Rgba::opaque(0xFF, 0x71, 0x00));
        let shown = |plugged: &Plugged| {
            plugged
                .row("OuterGlowColour")
                .unwrap()
                .on_node
                .unwrap()
                .value
        };
        assert_eq!(shown(&plugged), orange, "as the Engram is filled");

        let red = starvizion_model::Rgba::opaque(0xFF, 0, 0);
        first.outer_glow_colour = Some(red);
        plugged.bench.library.insert_glia(first.clone());
        plugged.bench.frame(Vec::new());
        assert_eq!(shown(&plugged), NodeValue::Colour(red));

        plugged.click(ids::glow_as_drawn(&first, Place::Node));
        assert_eq!(plugged.glia(plugged.first).outer_glow_colour, None);
        assert_eq!(shown(&plugged), orange);
    }

    #[test]
    fn the_glows_the_fade_and_the_blurs_are_typed_on_the_node_and_their_rows_say_what_they_are() {
        let mut plugged = Plugged::new();
        let first = plugged.first;
        let toggle = |plugged: &mut Plugged, section| {
            let graph = &mut plugged.bench.document.vizlet.graph;
            graph.toggle_section(first, section).unwrap();
            for _ in 0..4 {
                plugged.bench.frame(Vec::new());
            }
        };
        for open in [Section::OuterGlow, Section::Blending, Section::Shadow] {
            toggle(&mut plugged, open);
        }
        for (section, field, typed, value, label) in [
            (Section::OuterGlow, "OuterGlow", "62.5", 0.625, "Outer glow"),
            (Section::InnerGlow, "InnerGlow", "150", 1.0, "Inner glow"),
            (
                Section::InnerGlow,
                "InnerGlowSize",
                "250",
                100.0,
                "Inner glow size",
            ),
            (Section::Shadow, "ShadowBlur", "9", 9.0, "Shadow blur"),
            (Section::Blur, "Blur", "3", 3.0, "Blur"),
            (Section::EdgeFade, "EdgeFade", "6", 6.0, "Edge fade"),
        ] {
            // WHY: with every group open, the last ones are below the screen.
            toggle(&mut plugged, section);
            let glia = plugged.glia(first);
            plugged.click(ids::number(&glia, Place::Node, field));
            plugged.bench.type_text(typed);
            plugged.bench.press(Key::Enter);
            plugged.bench.frame(Vec::new());
            assert_eq!(plugged.glia(first).value(field), Some(value), "{field}");
            plugged.click(ids::switch(&glia, Place::Node, field));
            let row = plugged.row(field).unwrap();
            assert_eq!(row.label, label);
            assert_eq!(row.on_node.unwrap().value, NodeValue::Number(value));
            toggle(&mut plugged, section);
        }
    }

    /// A Glia with only `sections` open.
    fn with_open(sections: &[Section]) -> Plugged {
        let mut plugged = Plugged::new();
        let graph = &mut plugged.bench.document.vizlet.graph;
        for section in [Section::OuterGlow, Section::Blending, Section::Shadow] {
            graph.toggle_section(plugged.first, section).unwrap();
        }
        for section in sections {
            graph.toggle_section(plugged.first, *section).unwrap();
        }
        for _ in 0..4 {
            plugged.bench.frame(Vec::new());
        }
        plugged
    }

    #[test]
    fn a_blend_mode_is_clicked_on_the_node_and_a_button_on_its_row_switches_between_two() {
        let mut plugged = with_open(&[Section::Blending]);
        let first = plugged.first;
        let glia = plugged.glia(first);
        let modes = ids::number(&glia, Place::Node, "BlendMode");
        for mode in ["Multiply", "Add", "Normal"] {
            plugged.click(modes.with(mode));
            assert_eq!(plugged.glia(first).option("BlendMode"), Some(mode));
        }
        plugged.click(ids::switch(&glia, Place::Node, "BlendMode"));
        let row = plugged.row("BlendMode").unwrap();
        assert_eq!(row.label, "Blend mode");
        assert_eq!(row.on_node.unwrap().value, NodeValue::Option("Normal"));

        let stick = plugged.bench.stick_node();
        let one = std::num::NonZeroU16::MIN;
        let from = Endpoint {
            node: stick,
            port: Port::Signal(starvizion_model::SignalKind::Button, one),
        };
        let graph = &mut plugged.bench.document.vizlet.graph;
        let on = (plugged.synapse, "BlendMode");
        synapse_rows::plug_row(graph, &mut plugged.bench.library, on, from, "Fire").unwrap();
        plugged.bench.frame(Vec::new());
        let formula = plugged.row("BlendMode").unwrap().formula;
        assert_eq!(formula.as_deref(), Some("Fire ? Add : Normal"));
    }

    #[test]
    fn the_tint_the_pulse_and_the_flicker_are_typed_on_the_node_and_have_rows() {
        for (section, field, typed, value, label) in [
            (Section::Tint, "TintAmount", "40", 0.4, "Tint amount"),
            (Section::Pulse, "PulseAmount", "150", 1.0, "Pulse amount"),
            (Section::Pulse, "PulseSpeed", "2.5", 2.5, "Pulse speed"),
            (Section::Pulse, "Flicker", "30", 0.3, "Flicker"),
        ] {
            let mut plugged = with_open(&[section]);
            let first = plugged.first;
            let glia = plugged.glia(first);
            plugged.click(ids::number(&glia, Place::Node, field));
            plugged.bench.type_text(typed);
            plugged.bench.press(Key::Enter);
            plugged.bench.frame(Vec::new());
            assert_eq!(plugged.glia(first).value(field), Some(value), "{field}");
            plugged.click(ids::switch(&glia, Place::Node, field));
            let row = plugged.row(field).unwrap();
            assert_eq!(row.label, label);
            assert_eq!(row.on_node.unwrap().value, NodeValue::Number(value));
        }
        let mut plugged = with_open(&[Section::Tint]);
        let glia = plugged.glia(plugged.first);
        plugged.click(ids::switch(&glia, Place::Node, "TintColour"));
        let row = plugged.row("TintColour").unwrap();
        assert_eq!(row.label, "Tint colour");
        let colour = NodeValue::Colour(glia.tint_colour);
        assert_eq!(row.on_node.unwrap().value, colour);
    }

    /// A bench with the first Glia's GRADIENT open and nothing else on it.
    fn with_the_bar() -> Plugged {
        let mut plugged = Plugged::new();
        let graph = &mut plugged.bench.document.vizlet.graph;
        for section in [
            Section::OuterGlow,
            Section::Blending,
            Section::Shadow,
            Section::Gradient,
        ] {
            graph.toggle_section(plugged.first, section).unwrap();
        }
        for _ in 0..4 {
            plugged.bench.frame(Vec::new());
        }
        plugged
    }

    #[test]
    fn a_button_on_opacity_has_a_released_and_a_pressed_box_and_a_way_back_to_the_glia() {
        let mut plugged = Plugged::new();
        plugged.change_first();
        let stick = plugged.bench.stick_node();
        let one = std::num::NonZeroU16::MIN;
        let from = Endpoint {
            node: stick,
            port: Port::Signal(starvizion_model::SignalKind::Button, one),
        };
        let graph = &mut plugged.bench.document.vizlet.graph;
        let on = (plugged.synapse, FIELD);
        synapse_rows::plug_row(graph, &mut plugged.bench.library, on, from, "Fire").unwrap();
        for _ in 0..3 {
            plugged.bench.frame(Vec::new());
        }
        let vizlet = plugged.bench.document.vizlet.id();
        let on_row = |what: &str| Id::unique((what, vizlet, plugged.synapse, FIELD));
        let boxes = ["row_released", "row_pressed", "row_released_back"].map(on_row);
        let [released, pressed, back] = boxes;
        let formula = |plugged: &Plugged| plugged.row(FIELD).unwrap().formula.unwrap();
        assert_eq!(formula(&plugged), "Fire ? 1 : glia.Opacity");
        let is_drawn = |plugged: &Plugged, id| plugged.bench.context.read_response(id).is_some();
        assert!(!is_drawn(&plugged, back), "it follows the Glia already");
        assert_eq!(plugged.at(released).y, plugged.at(pressed).y, "on one line");

        for (id, typed, expected) in [
            (released, "20", "Fire ? 1 : 0.2"),
            (pressed, "90", "Fire ? 0.9 : 0.2"),
        ] {
            plugged.click(id);
            plugged.bench.type_text(typed);
            plugged.bench.press(Key::Enter);
            for _ in 0..3 {
                plugged.bench.frame(Vec::new());
            }
            assert_eq!(formula(&plugged), expected);
            assert!(!plugged.row(FIELD).unwrap().typed);
        }

        plugged.click(back);
        assert_eq!(formula(&plugged), "Fire ? 0.9 : glia.Opacity");
        assert_eq!(plugged.glia(plugged.first).opacity, 0.3, "it keeps its own");
    }

    /// The places of the first Glia's stops between the ends, in the order they were added.
    fn middle_stops(plugged: &Plugged) -> Vec<f64> {
        let stops = plugged.glia(plugged.first).gradient;
        let middle = stops
            .stops()
            .filter(|(at, _)| matches!(at, StopAt::Middle(_)));
        middle.map(|(_, stop)| stop.position).collect()
    }

    #[test]
    fn a_click_on_the_bar_adds_a_stop_and_a_drag_moves_one_past_another_or_off_the_bar() {
        let mut plugged = with_the_bar();
        let glia = plugged.glia(plugged.first);
        let bar = ids::gradient_bar(&glia, Place::Node);
        assert_eq!(middle_stops(&plugged), [0.3, 0.65]);

        plugged.click(bar);
        let added = middle_stops(&plugged);
        assert_eq!(added.len(), 3);
        assert!((added[2] - 0.5).abs() < 0.01, "in the middle: {added:?}");

        let stop = |number| gradient_bar::ids::stop(bar, StopAt::Middle(number));
        let (first, second) = (plugged.at(stop(1)), plugged.at(stop(2)));
        let beyond = second + vec2(second.x - first.x, 0.0) * 0.5;
        plugged.bench.drag(first, beyond);
        plugged.bench.frame(Vec::new());
        let moved = middle_stops(&plugged);
        assert!((moved[0] - 0.825).abs() < 0.03, "{moved:?}");
        assert_eq!(moved[1..], added[1..], "the others stay");

        let from = plugged.at(stop(2));
        plugged.bench.drag(from, from + vec2(0.0, 90.0));
        plugged.bench.frame(Vec::new());
        assert_eq!(middle_stops(&plugged), [moved[0], moved[2]]);

        let start = plugged.at(gradient_bar::ids::stop(bar, StopAt::Start));
        plugged.bench.drag(start, start + vec2(40.0, 90.0));
        plugged.bench.frame(Vec::new());
        let gradient = plugged.glia(plugged.first).gradient;
        assert_eq!(gradient.in_order()[0].position, 0.0);
        assert_eq!(gradient.in_order().len(), 4);
    }

    #[test]
    fn a_click_on_a_stop_opens_the_colour_picker_for_that_stop() {
        let mut plugged = with_the_bar();
        let glia = plugged.glia(plugged.first);
        let bar = ids::gradient_bar(&glia, Place::Node);
        for at in [StopAt::Start, StopAt::Middle(1), StopAt::End] {
            let stop = gradient_bar::ids::stop(bar, at);
            plugged.click(stop);
            assert!(colour_picker::is_open_for(&plugged.bench.context, stop));
            plugged.bench.press(Key::Escape);
            plugged.bench.frame(Vec::new());
            assert!(!colour_picker::is_open_for(&plugged.bench.context, stop));
        }
        assert_eq!(plugged.glia(plugged.first), glia, "nothing until OK");
    }

    #[test]
    fn the_amount_is_typed_in_its_box() {
        let mut plugged = with_the_bar();
        let glia = plugged.glia(plugged.first);
        plugged.click(ids::gradient_number(&glia, Place::Node, "Amount"));
        plugged.bench.type_text("60");
        plugged.bench.press(Key::Enter);
        plugged.bench.frame(Vec::new());
        assert_eq!(plugged.glia(plugged.first).gradient.amount, 0.6);
    }

    #[test]
    fn the_gradient_is_stretched_over_the_vizlet_by_its_button_on_the_node_and_on_the_row() {
        let mut plugged = with_the_bar();
        let glia = plugged.glia(plugged.first);
        assert_eq!(glia.gradient.over, GradientOver::Shape);
        plugged.click(ids::gradient_over(&glia, Place::Node, "Vizlet"));
        let over = |plugged: &Plugged| plugged.glia(plugged.first).gradient.over;
        assert_eq!(over(&plugged), GradientOver::Vizlet);

        let mut plugged = with_the_gradient_in_the_synapse();
        let vizlet = plugged.bench.document.vizlet.id();
        let row = Id::unique(("row_option", vizlet, plugged.synapse, "GradientOver"));
        // WHY: the row is at the lower edge of the graph, half out of view.
        let higher = graph_place::Place::full_size(vec2(525.0, 340.0));
        plugged.bench.document.view = graph_place::GraphView::new(Some(higher));
        for _ in 0..4 {
            plugged.bench.frame(Vec::new());
        }
        plugged.click(row.with("Vizlet"));
        assert_eq!(over(&plugged), GradientOver::Shape, "it keeps its own");
        let here = plugged.row("GradientOver").unwrap().only_here;
        assert_eq!(here, Some(NodeValue::Option("Vizlet")));
    }

    /// [`with_the_bar`] with the gradient switched In Synapse and its group open on the Synapse.
    fn with_the_gradient_in_the_synapse() -> Plugged {
        let mut plugged = with_the_bar();
        let first = plugged.glia(plugged.first);
        plugged.click(ids::switch(&first, Place::Node, "Gradient"));
        assert!(plugged.glia(plugged.first).in_synapse("GradientAmount"));
        plugged.click(gradient_title(&plugged));
        plugged
    }

    /// The title of the Synapse's GRADIENT.
    fn gradient_title(plugged: &Plugged) -> Id {
        let vizlet = plugged.bench.document.vizlet.id();
        super::super::engram_node::section_id(vizlet, plugged.synapse, Section::Gradient)
    }

    /// The stop `at` of the bar on the Synapse.
    fn stop_on_the_synapse(plugged: &Plugged, at: StopAt) -> Id {
        let vizlet = plugged.bench.document.vizlet.id();
        let bar = Id::unique(("gradient_bar", vizlet, plugged.synapse, "Gradient"));
        gradient_bar::ids::stop(bar, at)
    }

    fn synapse(plugged: &Plugged) -> starvizion_model::Synapse {
        let NodeKind::Synapse(id) = plugged.graph().node(plugged.synapse).unwrap().kind else {
            panic!("not a Synapse");
        };
        plugged.bench.library.synapse(id).unwrap().clone()
    }

    #[test]
    fn a_stop_dragged_on_the_synapses_bar_is_moved_in_that_synapse_only() {
        let mut plugged = with_the_gradient_in_the_synapse();
        let before = plugged.glia(plugged.first);
        let at = |plugged: &Plugged, number| {
            plugged.at(stop_on_the_synapse(plugged, StopAt::Middle(number)))
        };
        let (first, second) = (at(&plugged, 1), at(&plugged, 2));
        // Far under the bar, where the Glia's own would take it away.
        plugged.bench.drag(first, second + vec2(0.0, 90.0));

        assert_eq!(
            plugged.glia(plugged.first),
            before,
            "the Glia keeps its own"
        );
        let Some(NodeValue::Number(place)) = plugged.row("GradientStop1Place").unwrap().only_here
        else {
            panic!("nothing set on the row");
        };
        assert!((place - 0.65).abs() < 0.02, "{place}");
        assert_eq!(plugged.row("GradientStop2Place").unwrap().formula, None);
        assert!((at(&plugged, 1).x - second.x).abs() < 2.0, "shown there");
    }

    #[test]
    fn a_stop_a_formula_drives_cannot_be_dragged_on_the_synapses_bar() {
        let mut plugged = with_the_gradient_in_the_synapse();
        let mut driven = synapse(&plugged);
        let slots = &mut driven.slots;
        slots.set_formula("GradientStop1Place", Some("0.5 + time / 100"));
        plugged.bench.library.insert_synapse(driven.clone());
        plugged.bench.frame(Vec::new());
        let stop = plugged.at(stop_on_the_synapse(&plugged, StopAt::Middle(1)));
        plugged.bench.drag(stop, stop + vec2(40.0, 0.0));
        assert_eq!(synapse(&plugged), driven);
    }

    #[test]
    fn a_stop_removed_on_the_glia_takes_only_its_own_rows_off_the_synapse() {
        let mut plugged = with_the_gradient_in_the_synapse();
        let mut driven = synapse(&plugged);
        for (field, formula) in [
            ("GradientStop1Colour", "#FFFFFFFF"),
            ("GradientStop1Place", "0.4"),
            ("GradientStop2Place", "0.6"),
        ] {
            driven.slots.set_formula(field, Some(formula));
        }
        plugged.bench.library.insert_synapse(driven);
        plugged.bench.frame(Vec::new());
        let bar = ids::gradient_bar(&plugged.glia(plugged.first), Place::Node);
        let first = plugged.at(gradient_bar::ids::stop(bar, StopAt::Middle(1)));
        plugged.bench.drag(first, first + vec2(0.0, 90.0));

        assert_eq!(middle_stops(&plugged), [0.65]);
        assert_eq!(plugged.row("GradientStop1Place"), None);
        let left = synapse(&plugged).slots;
        assert_eq!(left.formula("GradientStop1Colour"), None);
        assert_eq!(left.formula("GradientStop1Place"), None);
        assert_eq!(left.formula("GradientStop2Place"), Some("0.6"));
    }

    #[test]
    fn a_signal_let_go_on_the_folded_gradient_opens_it_and_goes_on_a_row_there() {
        let mut plugged = with_the_gradient_in_the_synapse();
        plugged.click(gradient_title(&plugged));
        let is_folded = |plugged: &Plugged| {
            let node = plugged.graph().node(plugged.synapse).unwrap();
            node.folded.contains(&Section::Gradient)
        };
        assert!(is_folded(&plugged));
        let title = plugged.at(gradient_title(&plugged));
        let axis = plugged.bench.axis(1);
        let edits = plugged.bench.drop_at(axis, title);
        assert!(edits.refused.unwrap().starts_with("GRADIENT is open now"));
        assert!(!is_folded(&plugged));
        assert!(synapse(&plugged).inputs().is_empty());
    }
}
