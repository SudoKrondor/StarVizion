//! Which node is in front under the pointer. Nodes overlap, and egui counts the pointer as over
//! every widget under it, also one that a node in front covers. The node behind is drawn first,
//! so it took what was let go before the node in front was drawn. Whatever takes a drop asks
//! here first.
//!
//! A selected node goes in front of those that are not selected (user, 2026-12-29).

use eframe::egui::{Event, Id, Pos2, Rect, Response, Ui, accesskit};
use egui_snarl::NodeId as SnarlId;

use super::{Document, Viewer};
use crate::graph_view::Source;

/// The nodes as drawn, back to front, in graph space.
#[derive(Debug, Default)]
pub struct Stack {
    drawn: Vec<(SnarlId, Rect)>,
}

impl Stack {
    /// `node` was drawn at `rect`, in front of every node drawn before it.
    pub fn push(&mut self, node: SnarlId, rect: Rect) {
        self.drawn.push((node, rect));
    }

    /// The node in front at `at`, in graph space; none where no node is.
    pub fn front_at(&self, at: Pos2) -> Option<SnarlId> {
        self.drawn
            .iter()
            .rev()
            .find(|(_, rect)| rect.contains(at))
            .map(|&(node, _)| node)
    }

    /// The nodes that `area`, in graph space, touches.
    pub(super) fn touching(&self, area: Rect) -> impl Iterator<Item = SnarlId> {
        let touched = self
            .drawn
            .iter()
            .filter(move |(_, rect)| rect.intersects(area));
        touched.map(|&(node, _)| node)
    }

    /// The one furthest back that `is_selected` and that a node which is not lies over.
    fn covered(&self, is_selected: impl Fn(SnarlId) -> bool) -> Option<SnarlId> {
        let mut drawn = self.drawn.iter().enumerate();
        let found = drawn.find(|(at, (node, rect))| {
            let mut in_front = self.drawn[at + 1..].iter();
            is_selected(*node)
                && in_front.any(|(other, over)| over.intersects(*rect) && !is_selected(*other))
        });
        found.map(|(_, &(node, _))| node)
    }
}

/// The id egui-snarl gives the frame of `node`, on the graph with the id `graph`.
pub(super) fn frame_id(graph: Id, node: SnarlId) -> Id {
    graph.with(("snarl-node", node)).with("frame")
}

impl Document {
    /// Has egui-snarl bring a selected node to the front that one not selected lies over, as it is
    /// about to draw the graph with the id `graph`. One in a frame: it takes no more.
    /// [`end_raise`] is to follow.
    pub(super) fn raise_selected(&self, ui: &Ui, graph: Id) -> Option<Id> {
        // WHY: a node that is dragged over a selected one stays in sight until it is let go.
        if ui.input(|input| input.pointer.any_down()) {
            return None;
        }
        let nodes = self.selected_nodes();
        let is_selected = |node| {
            let shown = self.snarl.get_node(node);
            shown.is_some_and(|shown| {
                let in_selected = matches!(shown.source, Source::Node(id) if nodes.contains(&id));
                in_selected || self.selected.contains(shown.source)
            })
        };
        let frame = frame_id(graph, self.stack.covered(is_selected)?);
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

/// Takes back what [`Document::raise_selected`] asked for, once the graph is drawn.
pub(super) fn end_raise(ui: &Ui, frame: Id) {
    ui.input_mut(|input| input.consume_accesskit_action_requests(frame, |_| true));
    // WHY: the new order shows from the next frame on, and another node may be covered still.
    ui.ctx().request_repaint();
}

impl Viewer<'_> {
    /// Whether `node` may take what is let go: no other node covers it under the pointer.
    pub(super) fn in_front(&self, node: SnarlId) -> bool {
        // WHY: the nodes are where they were drawn last frame, which is where the pointer saw them.
        self.front.is_none_or(|front| front == node)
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

    use super::super::tests::{Bench, bench_nodes, on_header};
    use super::*;

    impl Bench {
        /// The nodes as drawn last, back to front.
        fn order(&self) -> Vec<Source> {
            let document = &self.document;
            let drawn = document.stack.drawn.iter();
            drawn
                .map(|(node, _)| document.snarl[*node].source)
                .collect()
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
            let is_selected = |node| bench.document.snarl[node].source == Source::Node(picked);
            assert_eq!(bench.document.stack.covered(is_selected), None);
        }
        let before = bench.order();
        bench.document.selected.pick(None);
        bench.settle();
        assert_eq!(bench.order(), before, "it stays where it is");
    }

    #[test]
    fn several_selected_nodes_all_come_over_the_others() {
        let mut bench = Bench::new();
        let [first, engram, neuronode, second] = bench.pile_up();
        for [a, b, c, d] in [
            [first, engram, neuronode, second],
            [neuronode, second, first, engram],
        ] {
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

    #[test]
    fn the_node_drawn_last_is_in_front_where_two_overlap() {
        let mut stack = Stack::default();
        let (back, front) = (SnarlId(0), SnarlId(1));
        stack.push(back, Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0)));
        stack.push(
            front,
            Rect::from_min_max(pos2(50.0, 50.0), pos2(150.0, 150.0)),
        );

        assert_eq!(stack.front_at(pos2(75.0, 75.0)), Some(front));
        assert_eq!(stack.front_at(pos2(25.0, 25.0)), Some(back));
        assert_eq!(stack.front_at(pos2(200.0, 200.0)), None);
    }
}
