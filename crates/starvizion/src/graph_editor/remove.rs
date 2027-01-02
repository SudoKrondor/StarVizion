//! Remove on a node, which takes it off its graph (D118, D123), and what Delete does, which is the same. It is on the
//! second row of the title bar, after Edit and before the piece at the bar's right end.

use eframe::egui::{Id, Response, Ui};
use starvizion_model::{Graph, HoloFrame, Item, Library, NodeKind};

use super::{DrawnIn, Edits, Viewer, selection, title_bar};
use crate::graph_view::{GraphNode, Source};
use crate::plugins::Plugins;
use crate::synapse_rows;

const HINT: &str = "Remove from this graph";

/// Remove on a node, here and in the HoloFrame Editor. A test finds it by `id`.
pub(super) fn button(ui: &mut Ui, id: Id) -> Response {
    let button = title_bar::held(&ui.small_button("Remove").on_hover_text(HINT));
    // WHY: where it is, for a test to read; nothing else reads it.
    #[cfg(test)]
    ui.data_mut(|data| data.insert_temp(id, button.id));
    #[cfg(not(test))]
    let _ = id;
    button
}

/// Said once something is off a graph that is nowhere else.
fn is_removed(name: &str) -> String {
    format!("{name} is removed from this graph. Undo brings it back until StarVizion closes")
}

/// Takes `sources` off `graph` with their wires, a Cortex with all its nodes. The Vizlet node stays: it is the
/// window. The Signals of a device and a plugin go off the Synapses that stay (D124). Nothing in the User Library
/// changes.
pub(super) fn from_graph(graph: &mut Graph, library: &mut Library, sources: &[Source]) -> Edits {
    let names: Vec<String> = sources
        .iter()
        .filter_map(|&source| own_name(graph, library, source))
        .collect();
    let mut edits = Edits::default();
    let mut nodes = selection::nodes_of(graph, sources);
    // WHY: a Synapse that goes too keeps its rows as they are.
    nodes.sort_by_key(|&node| {
        let kind = graph.node(node).map(|node| &node.kind);
        !matches!(kind, Some(NodeKind::Synapse(_)))
    });
    for node in nodes {
        let changed = synapse_rows::unplug_source(graph, library, node);
        edits.keep_newest(changed.into_iter().map(Item::Synapse).collect());
        edits.graph_changed |= graph.remove_node(node).is_ok();
    }
    edits.removed = match names.as_slice() {
        [] => None,
        [name] => Some(is_removed(name)),
        [name, others @ ..] => Some(is_removed(&format!("{name}, with {} more,", others.len()))),
    };
    edits
}

/// What `source` is called; `None` for one that has nothing of its own to lose.
fn own_name(graph: &Graph, library: &Library, source: Source) -> Option<String> {
    match source {
        Source::Vizlet => None,
        Source::Cortex(id) => graph.cortex(id).map(|cortex| cortex.name.clone()),
        Source::Node(id) => {
            let is_device = matches!(graph.node(id)?.kind, NodeKind::Device(_));
            (!is_device).then(|| graph.label(id, library))
        }
    }
}

/// What is said once `plugin` is taken out of `holoframe`: its ticked states go with it. `None` if it has none.
pub(super) fn ticked_plugin(
    holoframe: &HoloFrame,
    plugins: Plugins,
    plugin: &str,
) -> Option<String> {
    let mut states = holoframe.show_when.states().iter();
    states.any(|state| state.plugin == plugin).then(|| {
        let known = plugins.get(plugin);
        is_removed(known.map_or(plugin, |known| &known.description().name))
    })
}

impl Viewer<'_> {
    /// Remove on the title bar of `shown`. The node a graph belongs to has none: the Vizlet's, and the Synapse in
    /// its own editor.
    pub(super) fn remove_button(&mut self, ui: &mut Ui, shown: &GraphNode) {
        if !self.has_remove(shown.source) {
            return;
        }
        let id = Id::unique(("remove", self.vizlet, shown.source));
        if button(ui, id).clicked() {
            // WHY: the rest of the node is still to be drawn in this frame.
            self.edits.remove = Some(shown.source);
            ui.ctx().request_repaint();
        }
    }

    fn has_remove(&self, source: Source) -> bool {
        let is_a_node = match source {
            Source::Vizlet => false,
            Source::Node(_) => true,
            // WHY: an open one is a frame around its nodes.
            Source::Cortex(id) => self.graph.cortex(id).is_some_and(|cortex| !cortex.open),
        };
        is_a_node && matches!(self.drawn_in, DrawnIn::Graph(_))
    }

    /// Remove in the menu of `source`, the same as the button.
    pub(super) fn remove_in_menu(&mut self, ui: &mut Ui, source: Source) {
        if self.has_remove(source) && ui.button("Remove").on_hover_text(HINT).clicked() {
            self.edits.remove = Some(source);
            ui.close();
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use eframe::egui::{Event, Modifiers, PointerButton, Pos2, Rect, vec2};
    use starvizion_model::{Endpoint, GraphPosition, NodeId, PluginNode, Port, Section};

    use super::super::cortex::tests::with_cortex;
    use super::super::tests::{Bench, bench_nodes, node_rect, out_pin, plug_engram, stick};
    use super::super::{NameField, NewNode, collapse};
    use super::*;

    const SAID: &str = "Undo brings it back until StarVizion closes";

    /// Where the Remove button of `source` is, on screen.
    pub(in crate::graph_editor) fn remove_button(bench: &Bench, source: Source) -> Option<Rect> {
        let vizlet = bench.document.vizlet.id();
        let of = Id::unique(("remove", vizlet, source));
        let button = bench.context.data(|data| data.get_temp::<Id>(of))?;
        let button = bench.context.read_response(button)?;
        Some(bench.document.view.to_screen() * button.rect)
    }

    fn remove_button_of(bench: &Bench, node: NodeId) -> Rect {
        remove_button(bench, Source::Node(node)).expect("it has Remove")
    }

    /// Presses at `at`, goes `by` from there and lets go. Returns what came of all of it.
    fn press_and_let_go(bench: &mut Bench, at: Pos2, by: eframe::egui::Vec2) -> Edits {
        let mut edits = bench.frame(vec![Event::PointerMoved(at)]);
        for (pos, pressed) in [(at, true), (at + by, false)] {
            edits.merge(bench.frame(vec![Event::PointerMoved(pos)]));
            edits.merge(bench.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]));
        }
        edits
    }

    /// A bench with one node of every kind, all but the folded Glia open.
    fn every_kind() -> (Bench, Vec<NodeId>) {
        let mut bench = Bench::new();
        let [synapse, engram, glia, _] = bench_nodes(&bench);
        let kinesis = bench.add(NewNode::Kinesis);
        bench.press(eframe::egui::Key::Enter);
        let more = [
            NodeKind::Device(stick()),
            NodeKind::Plugin(PluginNode::new("youtube", "YouTube")),
        ];
        let more = more.map(|kind| {
            let at = GraphPosition { x: 0.0, y: 0.0 };
            let graph = &mut bench.document.vizlet.graph;
            graph.add_node(kind, at, &bench.library).unwrap()
        });
        let mut nodes = vec![synapse, engram, glia, kinesis];
        nodes.extend(more);
        (bench, nodes)
    }

    /// The piece on the title bar of `node`, on screen, if it has one there.
    fn piece(bench: &Bench, node: NodeId) -> Option<Rect> {
        let at = out_pin(bench, Source::Node(node), 0).node;
        let output = collapse::header_piece(&bench.document.snarl[at])?;
        let pin = egui_snarl::OutPinId { node: at, output };
        Some(bench.piece_rect(NameField::Piece(pin)))
    }

    /// Puts `node` in view and the others out of it, and folds it or opens it.
    fn alone(bench: &mut Bench, node: NodeId, folded: bool) {
        let graph = &mut bench.document.vizlet.graph;
        let all: Vec<NodeId> = graph.nodes().iter().map(|node| node.id).collect();
        for (index, other) in all.into_iter().enumerate() {
            let away = GraphPosition {
                x: -4000.0,
                y: 900.0 * index as f32,
            };
            let here = GraphPosition {
                x: -400.0,
                y: -350.0,
            };
            let at = if other == node { here } else { away };
            graph.move_node(other, at).unwrap();
        }
        let is_folded = (graph.node(node).unwrap().folded).contains(&Section::Node);
        if is_folded != folded {
            graph.toggle_section(node, Section::Node).unwrap();
        }
        for _ in 0..6 {
            bench.frame(Vec::new());
        }
    }

    #[test]
    fn every_node_has_remove_on_its_title_bar_folded_or_open_and_it_covers_no_piece() {
        let (mut bench, nodes) = every_kind();
        // WHY: a Synapse has a piece once it draws something.
        plug_engram(&mut bench, nodes[0]);
        for node in nodes {
            for folded in [false, true] {
                alone(&mut bench, node, folded);
                let kind = bench.document.vizlet.graph.node(node).unwrap().kind.clone();
                let remove = remove_button_of(&bench, node);
                let frame = node_rect(&bench.context, &bench.document, Source::Node(node));
                assert!(
                    frame.contains_rect(remove),
                    "{kind:?}: {remove:?} {frame:?}"
                );
                assert!(remove.bottom() < frame.top() + 70.0, "{kind:?}: on the bar");
                let has_piece = !matches!(kind, NodeKind::Device(_));
                let piece = piece(&bench, node);
                assert_eq!(piece.is_some(), has_piece, "{kind:?}");
                if let Some(piece) = piece {
                    assert!(
                        remove.right() <= piece.left(),
                        "{kind:?}: {remove:?} {piece:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_node_as_narrow_as_it_goes_keeps_remove_beside_its_piece() {
        let mut bench = Bench::new();
        let [synapse, ..] = bench_nodes(&bench);
        plug_engram(&mut bench, synapse);
        alone(&mut bench, synapse, false);
        bench.set_width(synapse, Some(10.0));
        let remove = remove_button_of(&bench, synapse);
        let piece = piece(&bench, synapse).expect("it draws");
        let frame = node_rect(&bench.context, &bench.document, Source::Node(synapse));
        assert!(remove.right() <= piece.left() && piece.right() <= frame.right() + 8.0);
    }

    #[test]
    fn a_click_takes_only_that_node_off_with_its_wires_and_nothing_out_of_the_library() {
        for index in 0..every_kind().1.len() {
            let (mut bench, nodes) = every_kind();
            plug_engram(&mut bench, nodes[0]);
            let node = nodes[index];
            alone(&mut bench, node, false);
            let graph = bench.document.vizlet.graph.clone();
            let name = graph.label(node, &bench.library);
            let mut expected = graph.clone();
            expected.remove_node(node).unwrap();

            let at = remove_button_of(&bench, node).center();
            let edits = press_and_let_go(&mut bench, at, vec2(0.0, 0.0));

            assert!(edits.graph_changed && edits.refused.is_none(), "{name}");
            let now = &bench.document.vizlet.graph;
            assert_eq!(now.nodes().len(), expected.nodes().len(), "{name}");
            assert!(now.node(node).is_none(), "{name}");
            let on_it =
                |wire: &&starvizion_model::Wire| wire.from.node == node || wire.to.node == node;
            assert_eq!(now.wires().iter().filter(on_it).count(), 0, "{name}");
            let kind = &graph.node(node).unwrap().kind;
            if matches!(kind, NodeKind::Device(_)) {
                assert_eq!(edits.removed, None, "it has nothing to lose");
            } else {
                let said = edits.removed.expect("it is said");
                assert!(said.starts_with(&name) && said.ends_with(SAID), "{said}");
                assert!(bench.library.part(kind).is_some(), "{name}");
            }
            assert!(edits.open_synapse.is_none() && edits.open_engram.is_none());
            assert_eq!(bench.document.selected.last(), None);
        }
    }

    #[test]
    fn a_drag_that_starts_on_remove_moves_and_removes_nothing() {
        let (mut bench, nodes) = every_kind();
        for node in nodes {
            alone(&mut bench, node, false);
            let before = bench.document.vizlet.graph.clone();
            let from = remove_button_of(&bench, node).center();
            bench.drag(from, from + vec2(120.0, 90.0));
            assert_eq!(bench.document.vizlet.graph, before);
        }
    }

    #[test]
    fn the_vizlet_node_and_an_open_cortex_have_none() {
        let (bench, id, _) = with_cortex();
        assert!(remove_button(&bench, Source::Vizlet).is_none());
        assert!(
            remove_button(&bench, Source::Cortex(id)).is_none(),
            "it is open"
        );
    }

    #[test]
    fn remove_on_a_closed_cortex_takes_all_that_is_in_it() {
        let (mut bench, id, [first, engram, glia, second]) = with_cortex();
        let at = GraphPosition { x: -300.0, y: 0.0 };
        assert!(bench.document.vizlet.graph.close_cortex(id, at));
        for _ in 0..6 {
            bench.frame(Vec::new());
        }
        let at = remove_button(&bench, Source::Cortex(id)).expect("it has Remove");

        let edits = press_and_let_go(&mut bench, at.center(), vec2(0.0, 0.0));

        let said = edits.removed.expect("it is said");
        assert!(said.starts_with("Dot is removed"), "{said}");
        let graph = &bench.document.vizlet.graph;
        assert!(graph.node(first).is_none() && graph.node(engram).is_none());
        assert!(graph.node(glia).is_some() && graph.node(second).is_some());
        assert_eq!(graph.cortexes(), []);
    }

    #[test]
    fn delete_says_the_same_and_how_many_went() {
        let mut bench = Bench::new();
        let [_, engram, glia, _] = bench_nodes(&bench);
        for node in [engram, glia] {
            bench.document.selected.add(Source::Node(node));
        }
        let edits = bench.press(eframe::egui::Key::Delete);
        let said = edits.removed.expect("it is said");
        assert!(said.contains("with 1 more, is removed") && said.ends_with(SAID));
    }

    /// A bench whose first Synapse has an axis of each of two sticks on one row. Returns the Synapse and the sticks.
    fn two_sticks_on_a_row() -> (Bench, [NodeId; 3]) {
        let mut bench = Bench::new();
        let [synapse, engram, ..] = bench_nodes(&bench);
        plug_engram(&mut bench, synapse);
        let NodeKind::Engram(id) = bench.document.vizlet.graph.node(engram).unwrap().kind else {
            panic!("not an Engram");
        };
        let mut drawn = bench.library.engram(id).unwrap().clone();
        drawn.set_in_synapse("FillAlpha", true);
        bench.library.insert_engram(drawn);
        let sticks = ["Mine", "Other"].map(|name| {
            let at = GraphPosition::default();
            let (graph, library) = (&mut bench.document.vizlet.graph, &mut bench.library);
            let kind = NodeKind::Device(stick());
            let node = graph.add_node(kind, at, library).unwrap();
            let from = super::super::tests::axis_of(node, 1);
            synapse_rows::plug_row(graph, library, (synapse, "FillAlpha"), from, name).unwrap();
            node
        });
        bench.frame(Vec::new());
        (bench, [synapse, sticks[0], sticks[1]])
    }

    /// The names of the Signals the Synapse at `node` has.
    fn signals_on(bench: &Bench, node: NodeId) -> Vec<String> {
        let graph = &bench.document.vizlet.graph;
        let synapse = synapse_rows::synapse_at(graph, &bench.library, node).unwrap();
        let inputs = synapse.inputs().iter();
        inputs.map(|input| input.name.clone()).collect()
    }

    #[test]
    fn a_device_takes_its_signals_along_however_it_is_removed() {
        for way in ["button", "Delete", "Backspace", "Cortex"] {
            let (mut bench, [synapse, mine, other]) = two_sticks_on_a_row();
            assert_eq!(signals_on(&bench, synapse), ["Mine", "Other"]);
            alone(&mut bench, mine, false);
            let edits = match way {
                "button" => {
                    let at = remove_button_of(&bench, mine).center();
                    press_and_let_go(&mut bench, at, vec2(0.0, 0.0))
                }
                "Cortex" => {
                    let graph = &mut bench.document.vizlet.graph;
                    let at = GraphPosition { x: -300.0, y: 0.0 };
                    let cortex = graph
                        .add_cortex("Stick", vec![mine], at, &bench.library)
                        .unwrap();
                    graph.close_cortex(cortex, at);
                    bench.frame(Vec::new());
                    bench.document.selected.add(Source::Cortex(cortex));
                    bench.press(eframe::egui::Key::Delete)
                }
                key => {
                    bench.document.selected.add(Source::Node(mine));
                    bench.press(eframe::egui::Key::from_name(key).unwrap())
                }
            };
            assert!(edits.graph_changed, "{way}");
            let saved = edits
                .items
                .iter()
                .filter(|item| matches!(item, Item::Synapse(_)));
            assert_eq!(saved.count(), 1, "{way}: the Synapse is saved once");
            assert_eq!(signals_on(&bench, synapse), ["Other"], "{way}");
            let graph = &bench.document.vizlet.graph;
            assert!(graph.node(mine).is_none() && graph.node(other).is_some());
        }
    }

    #[test]
    fn remove_in_the_menu_of_a_plugin_takes_its_trigger_off_the_synapse() {
        let (mut bench, [synapse, ..]) = two_sticks_on_a_row();
        let mut plugin = PluginNode::new("youtube", "YouTube");
        plugin.add_trigger("superchat.showing");
        let (trigger, _) = plugin.triggers().next().unwrap();
        let (graph, library) = (&mut bench.document.vizlet.graph, &mut bench.library);
        let at = GraphPosition::default();
        let node = graph
            .add_node(NodeKind::Plugin(plugin), at, library)
            .unwrap();
        let from = Endpoint {
            node,
            port: Port::Trigger(trigger),
        };
        synapse_rows::plug_row(graph, library, (synapse, "FillAlpha"), from, "Chat").unwrap();
        assert_eq!(signals_on(&bench, synapse).len(), 3);
        alone(&mut bench, node, false);

        let beside = remove_button_of(&bench, node).right_center() + vec2(12.0, 0.0);
        let texts = bench.right_click(beside);
        let in_menu = texts.iter().rfind(|(text, _)| text == "Remove").unwrap();
        press_and_let_go(&mut bench, in_menu.1, vec2(0.0, 0.0));

        assert!(bench.document.vizlet.graph.node(node).is_none());
        assert_eq!(signals_on(&bench, synapse), ["Mine", "Other"]);
    }

    #[test]
    fn several_devices_go_at_once_and_a_synapse_that_goes_too_keeps_its_rows() {
        let (mut bench, [synapse, mine, other]) = two_sticks_on_a_row();
        for node in [mine, other] {
            bench.document.selected.add(Source::Node(node));
        }
        let edits = bench.press(eframe::egui::Key::Delete);
        assert_eq!(edits.items.len(), 1, "{:?}", edits.items);
        assert!(signals_on(&bench, synapse).is_empty());

        let (mut bench, [synapse, mine, _]) = two_sticks_on_a_row();
        for node in [mine, synapse] {
            bench.document.selected.add(Source::Node(node));
        }
        assert_eq!(bench.press(eframe::egui::Key::Delete).items, []);
    }
}
