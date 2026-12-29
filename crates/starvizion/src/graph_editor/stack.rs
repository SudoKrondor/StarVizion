//! Which node is in front under the pointer. Nodes overlap, and egui counts the pointer as over
//! every widget under it, also one that a node in front covers. The node behind is drawn first,
//! so it took what was let go before the node in front was drawn. Whatever takes a drop asks
//! here first.

use eframe::egui::{Pos2, Rect, Response};
use egui_snarl::NodeId as SnarlId;

use super::Viewer;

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
    use eframe::egui::pos2;

    use super::*;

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
