//! Every node resized by dragging its edges and corners, as a window is (D82). The size is the
//! node's, inside its frame, kept in the graph (`Node::size`, `Graph::vizlet_node_size`, `Cortex::size`) and so
//! saved with it. It is only the node's: never the drawing's or the Vizlet's window's.
//!
//! egui-snarl fits each node to what it shows and has no size of its own. The title bar and the
//! rows are drawn at [`Viewer::node_width`], and room under the last row makes the node as tall.
//! Dragged smaller than its title and rows need, its edge stops there, as a window's does at its
//! smallest. A new kind of node says how wide it is in [`usual_width`] and [`smallest_width`], and
//! draws its rows [`Viewer::inner_width`] wide.

use eframe::egui::{CursorIcon, Id, Pos2, Rect, Sense, Ui, Vec2, pos2, vec2};
use egui_snarl::{NodeId as SnarlId, Snarl};
use starvizion_model::{GraphSize, Section};

use super::Viewer;
use crate::graph_view::{GraphNode, Kind, Source};
use crate::pieces;

/// How far into a node's frame its edges can be grabbed. The frame's margin is wider, so no
/// piece, slot or nib is under a grip.
const GRIP: f32 = 5.0;
/// How far along each edge from a corner its corner grip reaches.
const CORNER: f32 = 12.0;
/// The smallest size a drag asks for. What a node shows keeps it larger.
const SMALLEST: Vec2 = vec2(60.0, 30.0);

/// The narrowest a piece on a resized node gets, its name cut short.
const SMALLEST_PIECE: f32 = 56.0;
/// The most of a resized NeuroNode's width its layer piece takes from the list beside it.
const PIECE_SHARE: f32 = 0.45;

/// How wide a node is inside its frame until it is resized; `None` for one that fits its names.
fn usual_width(kind: Kind) -> Option<f32> {
    match kind {
        Kind::Synapse => Some(330.0),
        Kind::Engram => Some(288.0),
        Kind::Kinesis | Kind::Glia => Some(288.0),
        Kind::Device => Some(298.0),
        Kind::Plugin => Some(300.0),
        Kind::Cortex => Some(340.0),
        Kind::NeuroNode | Kind::Vizlet => None,
    }
}

/// The narrowest a node is dragged, `folded` with all its sections folded: every row on it still
/// fits.
pub(super) fn smallest_width(kind: Kind, folded: bool) -> f32 {
    match kind {
        Kind::Synapse => 180.0,
        Kind::Engram | Kind::Kinesis | Kind::Glia if folded => 180.0,
        Kind::Engram => 278.0,
        Kind::Kinesis => 274.0,
        Kind::Glia => 250.0,
        Kind::Device => 240.0,
        Kind::Plugin => 250.0,
        Kind::NeuroNode => 160.0,
        Kind::Vizlet => 170.0,
        Kind::Cortex => 200.0,
    }
}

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

    fn sideways(self) -> bool {
        self.left || self.right
    }

    fn up_or_down(self) -> bool {
        self.top || self.bottom
    }

    fn cursor(self) -> CursorIcon {
        match (self.sideways(), self.up_or_down()) {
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
    /// How wide `shown` is inside its frame: the width it was dragged to, or its kind's usual one,
    /// and never narrower than its title or its rows need. `None` for one that fits its names.
    pub(super) fn node_width(&self, shown: &GraphNode) -> Option<f32> {
        let asked = shown.size.width.or(usual_width(shown.kind))?;
        Some(asked.max(self.least_width(shown)))
    }

    /// The narrowest `shown` can be: what its title and its rows need.
    fn least_width(&self, shown: &GraphNode) -> f32 {
        let sections = match shown.kind {
            Kind::Engram => &[Section::Draws, Section::Look, Section::StarCalc][..],
            Kind::Kinesis => &[Section::Transform, Section::Pivot][..],
            _ => &[],
        };
        let folded = match shown.source {
            Source::Node(id) => self.graph.node(id).map(|node| &node.folded),
            Source::Vizlet | Source::Cortex(_) => None,
        };
        let folded =
            folded.is_some_and(|folded| sections.iter().all(|section| folded.contains(section)));
        let title = self.titles.get(&shown.source).copied().unwrap_or(0.0);
        smallest_width(shown.kind, folded).max(title)
    }

    /// How wide the rows of `shown` are; infinite for a node that fits its names.
    pub(super) fn inner_width(&self, ui: &Ui, shown: &GraphNode) -> f32 {
        // WHY: egui-snarl puts this space between a node's inputs and its outputs, also when it
        // has only one of them.
        self.node_width(shown)
            .map_or(f32::INFINITY, |width| width - ui.spacing().item_spacing.x)
    }

    /// How wide the piece coming out of `shown`, called `label`, can be beside the node's list.
    pub(super) fn piece_width(&self, ui: &Ui, shown: &GraphNode, label: &str) -> f32 {
        let inner = self.inner_width(ui, shown);
        if shown.inputs.is_empty() || !inner.is_finite() {
            return inner;
        }
        let most = (inner * PIECE_SHARE).max(SMALLEST_PIECE);
        pieces::natural_width(ui, label).min(most)
    }

    /// How wide the list on the left of `shown` is.
    pub(super) fn list_width(&self, ui: &Ui, shown: &GraphNode) -> f32 {
        let piece = shown.outputs.first();
        let piece = piece.map_or(0.0, |pin| self.piece_width(ui, shown, &pin.label));
        let inner = self.inner_width(ui, shown);
        if inner.is_finite() {
            inner - piece
        } else {
            inner
        }
    }

    /// Makes the title bar of `shown`, its left at `left`, as wide as the node.
    pub(super) fn widen_title(&self, ui: &mut Ui, shown: &GraphNode, left: f32) {
        if let Some(width) = self.node_width(shown) {
            // WHY: `set_min_width` counts from where the next widget goes, after the space
            // egui-snarl keeps at the start of the title bar; the width is from its left.
            let top = pos2(left, ui.min_rect().top());
            ui.expand_to_include_rect(Rect::from_min_size(top, vec2(width, 0.0)));
        }
    }

    /// Notes that the title bar of `source`'s node needs `width`, for the rows of the next frame.
    pub(super) fn title_needs(&mut self, ui: &Ui, source: Source, width: f32) {
        if self.titles.insert(source, width) != Some(width) {
            // WHY: the rows were drawn before the title, at the width from the frame before.
            ui.ctx().request_repaint();
        }
    }

    /// The grips on the edges and corners of `node`, whose frame is `frame`; dragging one resizes
    /// the node and keeps its size in the graph.
    pub(super) fn resize_grips(
        &mut self,
        ui: &mut Ui,
        node: SnarlId,
        frame: Rect,
        snarl: &mut Snarl<GraphNode>,
    ) {
        let source = snarl[node].source;
        let Some(info) = snarl.get_node_info(node) else {
            return;
        };
        let position = info.pos;
        // WHY: egui-snarl's node frame has the same margin on every side.
        let margin = position - frame.min;
        let inner = frame.size() - margin * 2.0;
        // WHY: the size drawn this frame, which the frame shows only next frame.
        let size = snarl[node].size;
        let drawn = vec2(
            size.width.unwrap_or(inner.x),
            size.height.unwrap_or(inner.y),
        );
        // The smallest this node can be, as far as this frame can tell.
        let least = vec2(
            self.least_width(&snarl[node]),
            self.rows_height.take().unwrap_or(0.0),
        );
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
                    resizing.floor.max(least),
                    resizing.from,
                    pointer,
                );
                if let Some(info) = snarl.get_node_info_mut(node) {
                    info.pos = corner;
                }
                // WHY: a node made wider still grows and shrinks with its rows.
                let size = GraphSize {
                    width: if edges.sideways() {
                        Some(asked.x)
                    } else {
                        size.width
                    },
                    height: if edges.up_or_down() {
                        Some(asked.y)
                    } else {
                        size.height
                    },
                };
                self.set_size(snarl, node, size);
                ui.ctx().request_repaint();
            }
            if response.drag_stopped() {
                let resized = self.resizing.take();
                let floor = resized.map_or(least, |resized| resized.floor.max(least));
                // WHY: a size kept below what the node shows would have to be dragged back across
                // before the node grew again. Pushed up against its last row, a node goes on
                // fitting its rows, also when a section folds. Both are settled on the release
                // itself: a frame later would be a second step for Undo.
                let width = size.width.map(|asked| asked.max(floor.x));
                let height = size.height.filter(|&asked| asked > floor.y + 1.0);
                self.set_size(snarl, node, GraphSize { width, height });
                ui.ctx().request_repaint();
            }
        }
    }

    /// Gives `node` the size `size`, shown and in the graph.
    fn set_size(&mut self, snarl: &mut Snarl<GraphNode>, node: SnarlId, size: GraphSize) {
        if snarl[node].size == size {
            return;
        }
        match snarl[node].source {
            Source::Vizlet => self.graph.vizlet_node_size = size,
            Source::Node(id) => {
                if self.graph.resize_node(id, size).is_err() {
                    return;
                }
            }
            Source::Cortex(id) => self.graph.resize_cortex(id, size),
        }
        snarl[node].size = size;
        self.edits.graph_changed = true;
    }
}

/// Fills the room under the last row of a node at `position` made `height` tall, down to its
/// bottom.
pub(super) fn heighten(ui: &mut Ui, position: Pos2, height: Option<f32>) {
    if let Some(height) = height {
        // WHY: egui-snarl makes the node as tall as this room reaches below its corner.
        let room = position.y + height - ui.max_rect().top();
        ui.set_min_height(room.max(0.0));
    }
}

/// The id of the grip that moves the given edges of `source`'s node in `vizlet`'s graph.
#[cfg(test)]
pub fn grip_id(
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
