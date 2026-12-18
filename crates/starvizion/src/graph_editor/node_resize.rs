//! A Synapse node resized by dragging its edges and corners, as a window is (Alan, 2026-12-18).
//! The size is the node's, inside its frame, kept in the graph (`Node::size`) and so saved with
//! it. Every other node fits what it shows.
//!
//! egui-snarl fits each node to what it shows and has no size of its own. The Synapse's title bar
//! and its two halves are drawn at the width asked for (`synapse_node`), and room under the last
//! row makes it as tall. Dragged smaller than its title and row icons need, its edge stops there,
//! as a window's does at its smallest.

use eframe::egui::{CursorIcon, Id, Pos2, Rect, Sense, Ui, Vec2, pos2, vec2};
use egui_snarl::{NodeId as SnarlId, Snarl};
use starvizion_model::GraphSize;

use super::Viewer;
use crate::graph_view::{GraphNode, Source};

/// How far into a node's frame its edges can be grabbed. The frame's margin is wider, so no
/// piece, slot or nib is under a grip.
const GRIP: f32 = 5.0;
/// How far along each edge from a corner its corner grip reaches.
const CORNER: f32 = 12.0;
/// The smallest size a drag asks for. What a Synapse shows keeps it larger.
const SMALLEST: Vec2 = vec2(60.0, 30.0);

/// Which edges of a node a grip moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Edges {
    left: bool,
    right: bool,
    top: bool,
    bottom: bool,
}

impl Edges {
    const fn new(left: bool, right: bool, top: bool, bottom: bool) -> Self {
        Self {
            left,
            right,
            top,
            bottom,
        }
    }

    fn cursor(self) -> CursorIcon {
        match (self.left || self.right, self.top || self.bottom) {
            (true, false) => CursorIcon::ResizeHorizontal,
            (false, true) => CursorIcon::ResizeVertical,
            _ if self.left == self.top => CursorIcon::ResizeNwSe,
            _ => CursorIcon::ResizeNeSw,
        }
    }
}

/// A node being resized, from the press on one of its grips to the release.
pub(super) struct Resizing {
    source: Source,
    edges: Edges,
    /// Where the pointer was pressed, in graph space.
    from: Pos2,
    /// The node's corner and its size inside its frame when the drag started.
    position: Pos2,
    size: Vec2,
    /// The size of what the node shows, once a drag has gone below it: the edge stops there.
    floor: Vec2,
    /// The size drawn the frame before, which the node's frame shows this frame.
    before: Vec2,
    /// Let go: the size is checked against what the node shows next frame, then the drag ends.
    settling: bool,
}

/// The grips of a node whose frame is `frame`, corners last so they are on top of the edges.
fn grips(frame: Rect) -> [(Edges, Rect); 8] {
    let (left, right, top, bottom) = (frame.left(), frame.right(), frame.top(), frame.bottom());
    let span = |x0: f32, x1: f32, y0: f32, y1: f32| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
    [
        (
            Edges::new(true, false, false, false),
            span(left, left + GRIP, top, bottom),
        ),
        (
            Edges::new(false, true, false, false),
            span(right - GRIP, right, top, bottom),
        ),
        (
            Edges::new(false, false, true, false),
            span(left, right, top, top + GRIP),
        ),
        (
            Edges::new(false, false, false, true),
            span(left, right, bottom - GRIP, bottom),
        ),
        (
            Edges::new(true, false, true, false),
            span(left, left + CORNER, top, top + CORNER),
        ),
        (
            Edges::new(false, true, true, false),
            span(right - CORNER, right, top, top + CORNER),
        ),
        (
            Edges::new(true, false, false, true),
            span(left, left + CORNER, bottom - CORNER, bottom),
        ),
        (
            Edges::new(false, true, false, true),
            span(right - CORNER, right, bottom - CORNER, bottom),
        ),
    ]
}

/// What a drag of `edges` from `from` to `to` makes of a node at `position` sized `size`: its new
/// corner and the size asked for. A left or top edge moves the corner and keeps the opposite edge
/// where it was, also where the node stops at `floor`.
fn dragged(
    edges: Edges,
    position: Pos2,
    size: Vec2,
    floor: Vec2,
    from: Pos2,
    to: Pos2,
) -> (Pos2, Vec2) {
    let moved = to - from;
    let mut asked = size;
    if edges.right {
        asked.x += moved.x;
    }
    if edges.left {
        asked.x -= moved.x;
    }
    if edges.bottom {
        asked.y += moved.y;
    }
    if edges.top {
        asked.y -= moved.y;
    }
    let asked = asked.max(SMALLEST);
    let shown = asked.max(floor);
    let mut corner = position;
    if edges.left {
        corner.x = position.x + size.x - shown.x;
    }
    if edges.top {
        corner.y = position.y + size.y - shown.y;
    }
    (corner, asked)
}

impl Viewer<'_> {
    /// The grips on the edges and corners of `node`, if it is a Synapse, whose frame is `frame`;
    /// dragging one resizes the node and keeps its size in the graph.
    pub(super) fn resize_grips(
        &mut self,
        ui: &mut Ui,
        node: SnarlId,
        frame: Rect,
        snarl: &mut Snarl<GraphNode>,
    ) {
        let source = snarl[node].source;
        if snarl[node].synapse.is_none() {
            return;
        }
        let Some(info) = snarl.get_node_info(node) else {
            return;
        };
        let position = info.pos;
        // WHY: egui-snarl's node frame has the same margin on every side.
        let margin = position - frame.min;
        let inner = frame.size() - margin * 2.0;
        // WHY: the size drawn this frame, which the frame shows only next frame.
        let drawn = snarl[node]
            .size
            .map_or(inner, |size| vec2(size.width, size.height));
        if let Some(resizing) = self.resizing.as_ref()
            && resizing.source == source
            && resizing.settling
        {
            // WHY: a size kept below what the node shows would have to be dragged back across
            // before the node grew again. Within a point it is what was asked: taking the drawn
            // size then would add a rounding to every drag.
            let kept = |asked: f32, shown: f32| if shown > asked + 1.0 { shown } else { asked };
            let size = vec2(kept(drawn.x, inner.x), kept(drawn.y, inner.y));
            self.set_size(snarl, node, to_size(size));
            *self.resizing = None;
        }
        // WHY: the grips are in graph space, the pointer in screen space.
        let pointer = ui
            .input(|input| input.pointer.interact_pos())
            .map(|at| self.to_screen.inverse() * at);
        for (edges, area) in grips(frame) {
            let id = Id::unique(("resize", self.vizlet, source, edges));
            let response = ui
                .interact(area, id, Sense::drag())
                .on_hover_cursor(edges.cursor());
            let Some(pointer) = pointer else {
                continue;
            };
            if response.drag_started() {
                // WHY: egui starts a drag only once the pointer has moved a little; measured from
                // there, the edge would lag the pointer by that much.
                let pressed = ui.input(|input| input.pointer.press_origin());
                let from = pressed.map_or(pointer, |at| self.to_screen.inverse() * at);
                *self.resizing = Some(Resizing {
                    source,
                    edges,
                    from,
                    position,
                    size: inner,
                    floor: Vec2::ZERO,
                    before: inner,
                    settling: false,
                });
            }
            let Some(resizing) = self.resizing.as_mut() else {
                continue;
            };
            if resizing.source != source || resizing.edges != edges {
                continue;
            }
            if response.dragged() {
                ui.ctx().set_cursor_icon(edges.cursor());
                // WHY: the frame shows the size drawn the frame before; larger than that, the
                // node is at the size of what it shows.
                if inner.x > resizing.before.x + 1.0 {
                    resizing.floor.x = inner.x;
                }
                if inner.y > resizing.before.y + 1.0 {
                    resizing.floor.y = inner.y;
                }
                resizing.before = drawn;
                let (corner, asked) = dragged(
                    edges,
                    resizing.position,
                    resizing.size,
                    resizing.floor,
                    resizing.from,
                    pointer,
                );
                if let Some(info) = snarl.get_node_info_mut(node) {
                    info.pos = corner;
                }
                self.set_size(snarl, node, to_size(asked));
                ui.ctx().request_repaint();
            }
            if response.drag_stopped() {
                // WHY: whether the node stopped at what it shows can be told only once its frame
                // has caught up, next frame.
                if let Some(resizing) = self.resizing.as_mut() {
                    resizing.settling = true;
                }
                ui.ctx().request_repaint();
            }
        }
    }

    /// Gives `node` the size `size`, shown and in the graph.
    fn set_size(&mut self, snarl: &mut Snarl<GraphNode>, node: SnarlId, size: GraphSize) {
        if snarl[node].size == Some(size) {
            return;
        }
        let Source::Node(id) = snarl[node].source else {
            return;
        };
        if self.graph.resize_node(id, Some(size)).is_err() {
            return;
        }
        snarl[node].size = Some(size);
        self.edits.graph_changed = true;
    }
}

/// Fills the room under the last row of a Synapse at `position` sized `size`, down to its bottom.
pub(super) fn heighten(ui: &mut Ui, position: Pos2, size: Option<GraphSize>) {
    if let Some(size) = size {
        // WHY: egui-snarl makes the node as tall as this room reaches below its corner.
        let room = position.y + size.height - ui.max_rect().top();
        ui.set_min_height(room.max(0.0));
    }
}

/// The id of the grip that moves the given edges of `source`'s node in `vizlet`'s graph.
#[cfg(test)]
pub(super) fn grip_id(
    vizlet: starvizion_model::VizletId,
    source: Source,
    [left, right, top, bottom]: [bool; 4],
) -> Id {
    Id::unique((
        "resize",
        vizlet,
        source,
        Edges::new(left, right, top, bottom),
    ))
}

fn to_size(size: Vec2) -> GraphSize {
    GraphSize {
        width: size.x,
        height: size.y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIGHT: Edges = Edges::new(false, true, false, false);
    const TOP_LEFT: Edges = Edges::new(true, false, true, false);

    #[test]
    fn a_right_edge_dragged_out_widens_the_node_and_leaves_its_corner() {
        let (corner, size) = dragged(
            RIGHT,
            pos2(10.0, 20.0),
            vec2(200.0, 100.0),
            Vec2::ZERO,
            pos2(210.0, 50.0),
            pos2(260.0, 90.0),
        );

        assert_eq!(corner, pos2(10.0, 20.0));
        assert_eq!(size, vec2(250.0, 100.0));
    }

    #[test]
    fn a_top_left_corner_moves_the_corner_and_keeps_the_bottom_right_edges() {
        let (corner, size) = dragged(
            TOP_LEFT,
            pos2(10.0, 20.0),
            vec2(200.0, 100.0),
            Vec2::ZERO,
            pos2(10.0, 20.0),
            pos2(-30.0, 40.0),
        );

        assert_eq!(size, vec2(240.0, 80.0));
        assert_eq!(corner + size, pos2(210.0, 120.0));
    }

    #[test]
    fn a_left_edge_dragged_past_what_the_node_shows_stops_its_corner_there() {
        let (corner, size) = dragged(
            TOP_LEFT,
            pos2(0.0, 0.0),
            vec2(200.0, 100.0),
            vec2(150.0, 90.0),
            pos2(0.0, 0.0),
            pos2(120.0, 30.0),
        );

        assert_eq!(size, vec2(80.0, 70.0));
        assert_eq!(corner, pos2(50.0, 10.0));
    }

    #[test]
    fn a_drag_never_asks_for_less_than_the_smallest_size() {
        let (_, size) = dragged(
            RIGHT,
            Pos2::ZERO,
            vec2(100.0, 50.0),
            Vec2::ZERO,
            Pos2::ZERO,
            pos2(-500.0, 0.0),
        );

        assert_eq!(size, vec2(SMALLEST.x, 50.0));
    }
}
