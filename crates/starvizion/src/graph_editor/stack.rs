//! Which node is in front under the pointer. Nodes overlap, and egui counts the pointer as over
//! every widget under it, also one that a node in front covers. The node behind is drawn first,
//! so it took what was let go before the node in front was drawn. Whatever takes a drop asks
//! here first.
//!
//! A selected node goes in front of those that are not selected (user, 2026-12-29). An open Cortex does so
//! as one thing, its frame and every node on it together (user, 2026-12-31).

use std::collections::HashMap;

use eframe::egui::{Event, Id, Pos2, Rect, Response, Ui, accesskit};
use egui_snarl::NodeId as SnarlId;
use starvizion_model::{Cortex, CortexId};

use super::{Document, Viewer};
use crate::graph_view::Source;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drawn {
    Node(SnarlId),
    /// The frame of an open Cortex.
    Frame(CortexId),
}

/// What is in front at a place on the graph.
#[derive(Debug, PartialEq, Eq)]
pub enum Front {
    Nothing,
    Node(SnarlId),
    /// The frame of an open Cortex, over the nodes it `hides`.
    Frame {
        hides: Vec<SnarlId>,
    },
}

/// The nodes and the frames of open Cortexes as drawn, back to front, in graph space.
#[derive(Debug, Default)]
pub struct Stack {
    drawn: Vec<(Drawn, Rect)>,
}

impl Stack {
    /// `node` was drawn at `rect`, in front of everything drawn before it.
    pub fn push(&mut self, node: SnarlId, rect: Rect) {
        self.drawn.push((Drawn::Node(node), rect));
    }

    /// The frame of `cortex` was drawn at `rect`, in front of everything drawn before it.
    pub(super) fn push_frame(&mut self, cortex: CortexId, rect: Rect) {
        self.drawn.push((Drawn::Frame(cortex), rect));
    }

    /// Where the frame of `cortex` was drawn, if it was.
    pub(super) fn frame(&self, cortex: CortexId) -> Option<Rect> {
        let mut drawn = self.drawn.iter();
        let found = drawn.find(|(what, _)| *what == Drawn::Frame(cortex));
        found.map(|&(_, rect)| rect)
    }

    /// The nodes, back to front, and where they were drawn.
    pub(super) fn nodes(&self) -> impl Iterator<Item = (SnarlId, Rect)> {
        nodes_among(&self.drawn)
    }

    /// What is in front at `at`, in graph space.
    pub fn front_at(&self, at: Pos2) -> Front {
        let Some(front) = self.drawn.iter().rposition(|(_, rect)| rect.contains(at)) else {
            return Front::Nothing;
        };
        match self.drawn[front].0 {
            Drawn::Node(node) => Front::Node(node),
            Drawn::Frame(_) => Front::Frame {
                hides: nodes_among(&self.drawn[..front])
                    .map(|(node, _)| node)
                    .collect(),
            },
        }
    }

    /// The nodes that `area`, in graph space, touches.
    pub(super) fn touching(&self, area: Rect) -> impl Iterator<Item = SnarlId> {
        let touched = self.nodes().filter(move |(_, rect)| rect.intersects(area));
        touched.map(|(node, _)| node)
    }
}

fn nodes_among(drawn: &[(Drawn, Rect)]) -> impl Iterator<Item = (SnarlId, Rect)> {
    drawn.iter().filter_map(|&(what, rect)| match what {
        Drawn::Node(node) => Some((node, rect)),
        Drawn::Frame(_) => None,
    })
}

/// A node as drawn last.
#[derive(Debug)]
struct Piled {
    node: SnarlId,
    rect: Rect,
    /// The open Cortex on whose frame it lies: the one it is in, or one whose frame is all around it.
    cortex: Option<CortexId>,
    /// That frame, or else its own.
    area: Rect,
    selected: bool,
}

/// The nodes as drawn last, back to front, and what has to stay together.
///
/// WHY: egui-snarl can only bring one node a frame to the front, so what is asked for next must never undo
/// what was asked for before. Each of the steps in [`Pile::next_up`] brings a node up once at most: the open
/// Cortexes are put together in an order that does not change, and one that is together stays so.
#[derive(Debug)]
pub(super) struct Pile {
    nodes: Vec<Piled>,
    /// The open Cortexes, in the graph's order.
    cortexes: Vec<CortexId>,
}

impl Pile {
    /// The nodes that lie on the frame of an open Cortex, and which.
    pub(super) fn on_frames(&self) -> HashMap<SnarlId, CortexId> {
        let on_frames = self.nodes.iter();
        on_frames
            .filter_map(|piled| Some((piled.node, piled.cortex?)))
            .collect()
    }

    /// The node to bring to the front next, if any.
    fn next_up(&self) -> Option<SnarlId> {
        let selected = self.nodes.iter().filter(|piled| piled.selected);
        let cortexes: Vec<CortexId> = selected.filter_map(|piled| piled.cortex).collect();
        let goes_up = |piled: &Piled| {
            piled.selected
                || piled
                    .cortex
                    .is_some_and(|cortex| cortexes.contains(&cortex))
        };
        self.apart()
            .or_else(|| self.under(goes_up))
            .or_else(|| self.under_its_own())
    }

    /// The node furthest back on a frame of which other nodes are further in front, with something between them that
    /// lies over the frame.
    fn apart(&self) -> Option<SnarlId> {
        self.cortexes.iter().find_map(|&cortex| {
            let is_on = |piled: &Piled| piled.cortex == Some(cortex);
            let front = self.nodes.iter().rposition(is_on)?;
            self.covered(&self.nodes[..front], is_on, |piled, over| {
                !is_on(over) && over.area.intersects(piled.area)
            })
        })
    }

    /// The node furthest back that `goes_up`, with something that does not lying over it or its frame.
    fn under(&self, goes_up: impl Fn(&Piled) -> bool) -> Option<SnarlId> {
        self.covered(&self.nodes, &goes_up, |piled, over| {
            !goes_up(over) && over.area.intersects(piled.area)
        })
    }

    /// The selected node furthest back that one on the same frame, not selected, lies over.
    fn under_its_own(&self) -> Option<SnarlId> {
        let is_picked = |piled: &Piled| piled.selected && piled.cortex.is_some();
        self.covered(&self.nodes, is_picked, |piled, over| {
            !over.selected && over.cortex == piled.cortex && over.rect.intersects(piled.rect)
        })
    }

    /// The one furthest back of `among` that `is_one`, with another of them in front that `covers` it.
    fn covered(
        &self,
        among: &[Piled],
        is_one: impl Fn(&Piled) -> bool,
        covers: impl Fn(&Piled, &Piled) -> bool,
    ) -> Option<SnarlId> {
        let mut back_to_front = among.iter().enumerate();
        let found = back_to_front.find(|(at, piled)| {
            is_one(piled) && among[at + 1..].iter().any(|over| covers(piled, over))
        });
        found.map(|(_, piled)| piled.node)
    }
}

/// The id egui-snarl gives the frame of `node`, on the graph with the id `graph`.
pub(super) fn frame_id(graph: Id, node: SnarlId) -> Id {
    graph.with(("snarl-node", node)).with("frame")
}

impl Document {
    /// The nodes as drawn last.
    pub(super) fn pile(&self) -> Pile {
        let graph = &self.vizlet.graph;
        let open = graph.cortexes().iter().filter(|cortex| cortex.open);
        let frames: Vec<(CortexId, Rect)> = open
            .filter_map(|cortex| Some((cortex.id(), self.stack.frame(cortex.id())?)))
            .collect();
        let selected = self.selected_nodes();
        let piled = |(node, rect): (SnarlId, Rect)| {
            let source = self.snarl.get_node(node)?.source;
            let (its_own, in_selected) = match source {
                Source::Node(id) => (graph.cortex_of(id).map(Cortex::id), selected.contains(&id)),
                Source::Vizlet | Source::Cortex(_) => (None, false),
            };
            let is_in = frames.iter().find(|&&(id, _)| Some(id) == its_own);
            // WHY: a node left out of a Cortex can lie between those in it (D75). It would be gone under the frame.
            let on = is_in.or_else(|| frames.iter().find(|(_, frame)| frame.contains_rect(rect)));
            Some(Piled {
                node,
                rect,
                cortex: on.map(|&(id, _)| id),
                area: on.map_or(rect, |&(_, frame)| frame),
                selected: in_selected || self.selected.contains(source),
            })
        };
        Pile {
            nodes: self.stack.nodes().filter_map(piled).collect(),
            cortexes: frames.iter().map(|&(id, _)| id).collect(),
        }
    }

    /// Has egui-snarl bring a node of `pile` to the front that something lies over which should not, as it is
    /// about to draw the graph with the id `graph`. One in a frame: it takes no more.
    /// [`end_raise`] is to follow.
    pub(super) fn raise_covered(&self, ui: &Ui, graph: Id, pile: &Pile) -> Option<Id> {
        // WHY: a node that is dragged over a selected one stays in sight until it is let go. egui-snarl brings
        // that one up itself, but does not know of a Cortex.
        let up = if ui.input(|input| input.pointer.any_down()) {
            let held = self.cortex_held?;
            pile.under(|piled| piled.cortex == Some(held))
        } else {
            pile.next_up()
        };
        let frame = frame_id(graph, up?);
        // WHY: egui-snarl keeps its drawing order to itself, and changes it only for a node whose
        // frame is clicked. This is how a screen reader clicks one: no pointer is involved, so
        // nothing else takes it for a click.
        let click = accesskit::ActionRequest {
            action: accesskit::Action::Click,
            target_tree: accesskit::TreeId::ROOT,
            target_node: frame.accesskit_id(),
            data: None,
        };
        ui.input_mut(|input| input.events.push(Event::AccessKitActionRequest(click)));
        Some(frame)
    }
}

/// Takes back what [`Document::raise_covered`] asked for, once the graph is drawn.
pub(super) fn end_raise(ui: &Ui, frame: Id) {
    ui.input_mut(|input| input.consume_accesskit_action_requests(frame, |_| true));
    // WHY: the new order shows from the next frame on, and another node may be covered still.
    ui.ctx().request_repaint();
}

impl Viewer<'_> {
    /// Whether `node` may take what is let go: nothing else covers it under the pointer.
    pub(super) fn in_front(&self, node: SnarlId) -> bool {
        // WHY: the nodes are where they were drawn last frame, which is where the pointer saw them.
        match &self.front {
            Front::Nothing => true,
            Front::Node(front) => *front == node,
            Front::Frame { hides } => !hides.contains(&node),
        }
    }

    /// Whether the node being drawn may take what is let go.
    pub(super) fn drawing_in_front(&self) -> bool {
        self.drawing.is_none_or(|node| self.in_front(node))
    }

    /// Whether the pointer is on `response`, part of the node being drawn, and no node in front
    /// covers it there.
    pub(super) fn pointer_on(&self, response: &Response) -> bool {
        self.drawing_in_front() && response.contains_pointer()
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{PointerButton, pos2, vec2};
    use starvizion_model::{GraphPosition, NodeId};

    use super::super::cortex::tests::{bar, with_cortex};
    use super::super::tests::{Bench, bench_nodes, on_header};
    use super::*;

    impl Bench {
        /// The nodes as drawn last, back to front.
        fn order(&self) -> Vec<Source> {
            let document = &self.document;
            let drawn = document.stack.nodes();
            drawn.map(|(node, _)| document.snarl[node].source).collect()
        }

        fn is_over(&self, front: NodeId, back: NodeId) -> bool {
            let order = self.order();
            let place = |node| {
                order
                    .iter()
                    .position(|&source| source == Source::Node(node))
            };
            place(front) > place(back)
        }

        /// Puts every node of the bench on nearly the same place.
        fn pile_up(&mut self) -> [NodeId; 4] {
            let nodes = bench_nodes(self);
            for (step, node) in nodes.into_iter().enumerate() {
                let step = 30.0 * step as f32;
                let at = GraphPosition { x: step, y: step };
                self.document.vizlet.graph.move_node(node, at).unwrap();
            }
            self.settle();
            nodes
        }

        fn settle(&mut self) {
            for _ in 0..8 {
                self.frame(Vec::new());
            }
        }
    }

    #[test]
    fn a_selected_node_is_drawn_over_those_that_are_not_and_then_nothing_more_is_asked() {
        let mut bench = Bench::new();
        let nodes = bench.pile_up();
        for picked in nodes {
            bench.document.selected.pick(Some(Source::Node(picked)));
            bench.settle();
            for other in nodes.into_iter().filter(|&other| other != picked) {
                assert!(bench.is_over(picked, other), "{:?}", bench.order());
            }
            let selected = bench.document.selected.all();
            assert_eq!(selected, [Source::Node(picked)], "it was not clicked");
            assert_eq!(bench.document.pile().next_up(), None);
        }
        let before = bench.order();
        bench.document.selected.pick(None);
        bench.settle();
        assert_eq!(bench.order(), before, "it stays where it is");
    }

    #[test]
    fn several_selected_nodes_all_come_over_the_others() {
        let mut bench = Bench::new();
        let [first, engram, glia, second] = bench.pile_up();
        for [a, b, c, d] in [[first, engram, glia, second], [glia, second, first, engram]] {
            bench.document.selected.pick(Some(Source::Node(a)));
            bench.document.selected.add(Source::Node(b));
            bench.settle();
            for (front, back) in [(a, c), (a, d), (b, c), (b, d)] {
                assert!(bench.is_over(front, back), "{:?}", bench.order());
            }
        }
    }

    #[test]
    fn a_node_dragged_over_a_selected_one_stays_in_front_until_it_is_let_go() {
        let mut bench = Bench::new();
        let [first, engram, ..] = bench_nodes(&bench);
        bench.document.selected.pick(Some(Source::Node(engram)));
        bench.settle();
        let place = |bench: &Bench, node| {
            let at = on_header(bench.document.vizlet.graph.node(node).unwrap().position);
            bench.document.view.to_screen() * pos2(at.x + 150.0, at.y)
        };
        let (from, to) = (place(&bench, first), place(&bench, engram));
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: eframe::egui::Modifiers::NONE,
        };
        bench.frame(vec![Event::PointerMoved(from)]);
        bench.frame(vec![button(from, true)]);
        for step in 1..=6 {
            let at = from + (to - from) * step as f32 / 6.0;
            bench.frame(vec![Event::PointerMoved(at + vec2(4.0, 4.0))]);
        }
        bench.settle();
        assert!(bench.is_over(first, engram), "{:?}", bench.order());
        bench.frame(vec![button(to + vec2(4.0, 4.0), false)]);
        bench.settle();
        assert!(bench.is_over(engram, first), "{:?}", bench.order());
    }

    /// Which of the drawn is where, back to front, by what `node` and the frame of `cortex` are.
    fn place(bench: &Bench, what: Drawn) -> usize {
        let drawn = &bench.document.stack.drawn;
        let found = drawn.iter().position(|&(other, _)| other == what);
        found.expect("it is drawn")
    }

    fn drawn(bench: &Bench, node: NodeId) -> Drawn {
        let mut shown = bench.document.snarl.node_ids();
        let found = shown.find(|(_, shown)| shown.source == Source::Node(node));
        Drawn::Node(found.expect("it is shown").0)
    }

    /// Puts `node` over the right edge of the frame of `cortex`, clear of the nodes in it.
    fn put_on_edge(bench: &mut Bench, node: NodeId, cortex: CortexId) {
        let frame = bench.document.stack.frame(cortex).unwrap();
        let at = GraphPosition {
            x: frame.right() - 8.0,
            y: frame.top() + 40.0,
        };
        bench.document.vizlet.graph.move_node(node, at).unwrap();
        bench.settle();
    }

    #[test]
    fn a_selected_cortex_goes_over_a_node_with_its_frame_and_the_node_over_it_once_selected() {
        let (mut bench, id, [first, engram, glia, _]) = with_cortex();
        put_on_edge(&mut bench, glia, id);
        for _ in 0..2 {
            bench.document.selected.pick(Some(Source::Cortex(id)));
            bench.settle();
            let frame = place(&bench, Drawn::Frame(id));
            assert!(place(&bench, drawn(&bench, glia)) < frame);
            for node in [first, engram] {
                assert!(place(&bench, drawn(&bench, node)) > frame);
            }
            assert_eq!(bench.document.pile().next_up(), None);

            bench.document.selected.pick(Some(Source::Node(glia)));
            bench.settle();
            for node in [first, engram] {
                assert!(bench.is_over(glia, node), "{:?}", bench.order());
            }
            assert!(place(&bench, drawn(&bench, glia)) > place(&bench, Drawn::Frame(id)));
        }
    }

    #[test]
    fn a_node_picked_in_a_cortex_brings_all_of_it_along() {
        let (mut bench, id, [first, engram, glia, _]) = with_cortex();
        put_on_edge(&mut bench, glia, id);
        for picked in [first, engram] {
            bench.document.selected.pick(Some(Source::Node(glia)));
            bench.settle();
            bench.document.selected.pick(Some(Source::Node(picked)));
            bench.settle();
            let hidden = place(&bench, drawn(&bench, glia));
            assert!(hidden < place(&bench, Drawn::Frame(id)));
        }
    }

    #[test]
    fn a_node_left_out_that_lies_wholly_on_the_frame_is_not_hidden_by_it() {
        let (mut bench, id, [first, engram, glia, _]) = with_cortex();
        let graph = &mut bench.document.vizlet.graph;
        let far = GraphPosition {
            x: 1500.0,
            y: 1500.0,
        };
        graph
            .move_node(first, GraphPosition { x: 0.0, y: 0.0 })
            .unwrap();
        graph.move_node(engram, far).unwrap();
        let between = GraphPosition { x: 700.0, y: 700.0 };
        graph.move_node(glia, between).unwrap();
        bench.settle();
        for picked in [Source::Cortex(id), Source::Node(first), Source::Node(glia)] {
            bench.document.selected.pick(Some(picked));
            bench.settle();
            let frame = place(&bench, Drawn::Frame(id));
            assert!(place(&bench, drawn(&bench, glia)) > frame, "{picked:?}");
        }
    }

    #[test]
    fn two_cortexes_whose_nodes_are_mixed_come_apart_and_the_selected_one_is_in_front() {
        let (mut bench, one, [first, engram, glia, second]) = with_cortex();
        for node in [glia, second] {
            bench.document.selected.add(Source::Node(node));
        }
        bench
            .document
            .selected
            .keep(|source| source != Source::Cortex(one));
        assert!(bench.document.make_cortex(&bench.library).graph_changed);
        bench.document.naming = None;
        let other = bench.document.vizlet.graph.cortexes()[1].id();
        bench.pile_up();
        let picks = [
            (Source::Cortex(one), one, other),
            (Source::Cortex(other), other, one),
            (Source::Node(engram), one, other),
            (Source::Node(second), other, one),
            (Source::Node(first), one, other),
        ];
        for (picked, front, back) in picks {
            bench.document.selected.pick(Some(picked));
            for _ in 0..3 {
                bench.settle();
            }
            assert_eq!(bench.document.pile().next_up(), None, "{picked:?}");
            let frame = place(&bench, Drawn::Frame(front));
            assert!(frame > place(&bench, Drawn::Frame(back)), "{picked:?}");
            let nodes = bench.document.vizlet.graph.cortex(back).unwrap().members();
            for &node in nodes {
                assert!(place(&bench, drawn(&bench, node)) < frame, "{picked:?}");
            }
        }
    }

    #[test]
    fn a_click_where_a_frame_hides_a_node_is_for_the_cortex() {
        let (mut bench, id, [_, _, glia, _]) = with_cortex();
        put_on_edge(&mut bench, glia, id);
        bench.document.selected.pick(Some(Source::Cortex(id)));
        bench.settle();
        let frame = bench.document.stack.frame(id).unwrap();
        let hidden = pos2(frame.right() - 4.0, frame.top() + 60.0);
        let Front::Frame { hides } = bench.document.stack.front_at(hidden) else {
            panic!("the frame is in front there");
        };
        assert!(
            hides
                .iter()
                .any(|&node| Drawn::Node(node) == drawn(&bench, glia))
        );
        bench.document.selected.pick(None);
        bench.click_screen(bench.document.view.to_screen() * hidden);
        assert_eq!(bench.document.selected.all(), [Source::Cortex(id)]);
    }

    #[test]
    fn a_cortex_dragged_by_its_bar_goes_over_what_is_not_selected() {
        let (mut bench, id, [_, _, glia, _]) = with_cortex();
        put_on_edge(&mut bench, glia, id);
        bench.document.selected.pick(Some(Source::Node(glia)));
        bench.settle();
        bench.document.selected.pick(None);
        assert!(place(&bench, drawn(&bench, glia)) > place(&bench, Drawn::Frame(id)));
        let from = bar(&bench, id).right_center() - vec2(20.0, 0.0);
        bench.drag(from, from + vec2(6.0, 12.0));
        bench.settle();
        assert!(place(&bench, drawn(&bench, glia)) < place(&bench, Drawn::Frame(id)));
    }

    #[test]
    fn the_node_drawn_last_is_in_front_where_two_overlap() {
        let mut stack = Stack::default();
        let (back, front) = (SnarlId(0), SnarlId(1));
        stack.push(back, Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0)));
        stack.push(
            front,
            Rect::from_min_max(pos2(50.0, 50.0), pos2(150.0, 150.0)),
        );

        assert_eq!(stack.front_at(pos2(75.0, 75.0)), Front::Node(front));
        assert_eq!(stack.front_at(pos2(25.0, 25.0)), Front::Node(back));
        assert_eq!(stack.front_at(pos2(200.0, 200.0)), Front::Nothing);
    }
}
