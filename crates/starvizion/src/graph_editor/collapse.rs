//! A node collapsed to its title bar (D85): the arrow at the left of the bar, or a double-click on
//! the bar anywhere but on its name, folds the whole node away and opens it again. A collapsed node
//! keeps its piece at the right end of the bar, so it still plugs in. The wires into it end at the
//! bar's left edge, the wires out of it start at its right edge.

use eframe::egui::{self, PointerButton, Pos2, Rect, Sense, Ui, collapsing_header, pos2, vec2};
use egui_snarl::{NodeId as SnarlId, Snarl};
use starvizion_model::{NodeId, Section};

use super::synapse_node::Side;
use super::{DraggedInput, DraggedItem, DraggedPiece, Edits, Viewer};
use crate::graph_view::{GraphNode, Kind, PinRole, Source};
use crate::pieces::PieceLook;

/// Shown on the arrow.
const ARROW_TIP: &str = "Collapse or expand. A double-click on the title bar does it too";

impl Viewer<'_> {
    /// Whether `shown` is collapsed to its title bar.
    pub(super) fn is_collapsed(&self, shown: &GraphNode) -> bool {
        let Source::Node(id) = shown.source else {
            return false;
        };
        self.graph
            .node(id)
            .is_some_and(|node| node.folded.contains(&Section::Node))
    }

    /// Collapses the node at `model`, or expands it.
    fn toggle_collapsed(&mut self, ui: &Ui, model: NodeId) {
        let result = self.graph.toggle_section(model, Section::Node);
        self.edits.merge(Edits::from_result(result));
        // WHY: the node was drawn this frame as it was.
        ui.ctx().request_repaint();
    }

    /// The arrow at the start of the title bar of `node`, which collapses or expands it. The
    /// Vizlet node, which is not in the graph's nodes, has the space but no arrow.
    pub(super) fn collapse_arrow(&mut self, ui: &mut Ui, snarl: &Snarl<GraphNode>, node: SnarlId) {
        let shown = &snarl[node];
        if shown.kind == Kind::Cortex {
            // WHY: a closed Cortex folds no further. It has Expand.
            return;
        }
        let size = ui.spacing().icon_width;
        let Source::Node(model) = shown.source else {
            ui.allocate_exact_size(vec2(size, size), Sense::hover());
            return;
        };
        let (_, arrow) = ui.allocate_exact_size(vec2(size, size), Sense::click());
        let openness = if self.is_collapsed(shown) { 0.0 } else { 1.0 };
        collapsing_header::paint_default_icon(ui, openness, &arrow);
        if arrow.on_hover_text(ARROW_TIP).clicked() {
            self.toggle_collapsed(ui, model);
        }
    }

    /// A double-click on the title bar `bar` of `node`, in graph space, where nothing on the bar
    /// took it: collapses or expands the node, or opens a closed Cortex.
    pub(super) fn double_click_on_bar(&mut self, ui: &Ui, node: (SnarlId, &GraphNode), bar: Rect) {
        let (node, shown) = node;
        let on_it = self.double_clicked(ui, node);
        if !on_it.is_some_and(|at| bar.contains(at)) {
            return;
        }
        match shown.source {
            Source::Node(model) => self.toggle_collapsed(ui, model),
            Source::Cortex(id) => self.open_cortex(ui, id),
            Source::Vizlet => {}
        }
    }

    /// Where on `node`, in graph space, a double-click landed that nothing on the node took.
    pub(super) fn double_clicked(&self, ui: &Ui, node: SnarlId) -> Option<Pos2> {
        let double = ui.input(|input| input.pointer.button_double_clicked(PointerButton::Primary));
        let pointer = ui.input(|input| input.pointer.interact_pos());
        let at = pointer.filter(|_| double && self.took_click(ui, node))?;
        Some(self.to_screen.inverse() * at)
    }

    /// Whether egui gave the click there was to the frame of `node`: the name, the piece, the boxes and the
    /// buttons take their own.
    pub(super) fn took_click(&self, ui: &Ui, node: SnarlId) -> bool {
        // WHY: egui-snarl gives the frame this id, under the graph's.
        let frame = self.graph_id.with(("snarl-node", node)).with("frame");
        (ui.ctx()).interaction_snapshot(|seen| seen.clicked == Some(frame))
    }

    /// Keeps where the frame of `node` was drawn, `rect` in graph space, from the node's corner: a
    /// collapsed node's pins go on its edges.
    pub(super) fn keep_frame(
        &mut self,
        ui: &Ui,
        snarl: &Snarl<GraphNode>,
        node: SnarlId,
        rect: Rect,
    ) {
        let Some(info) = snarl.get_node_info(node) else {
            return;
        };
        let shown = &snarl[node];
        let frame = rect.translate(-info.pos.to_vec2());
        let in_cortex =
            matches!(shown.source, Source::Node(id) if self.graph.cortex_of(id).is_some());
        if self.frames.insert(shown.source, frame) != Some(frame)
            && (in_cortex || self.is_collapsed(shown))
        {
            // WHY: its pins, and the frame of its Cortex, were put where last frame's frame had its edges.
            ui.ctx().request_repaint();
        }
    }

    /// Where the pin `index` on `side` of the collapsed `node` is: the node's piece where its
    /// title bar drew it, and every other pin on the bar's edge, hidden.
    pub(super) fn collapsed_pin(
        &self,
        snarl: &Snarl<GraphNode>,
        node: SnarlId,
        side: Side,
        index: usize,
    ) -> PieceLook {
        let shown = &snarl[node];
        let corner = snarl
            .get_node_info(node)
            .map_or(Pos2::ZERO, |info| info.pos);
        let nib = match side {
            Side::In => shown.inputs[index].nib,
            Side::Out => shown.outputs[index].nib,
        };
        if side == Side::Out
            && header_piece(shown, true) == Some(index)
            && let Source::Node(model) = shown.source
            && let Some(offset) = self.synapse_ui.header_piece(model)
        {
            return PieceLook::at(nib, corner + offset);
        }
        let frame = self
            .frames
            .get(&shown.source)
            .copied()
            .unwrap_or(Rect::ZERO);
        let x = match side {
            Side::In => frame.left(),
            Side::Out => frame.right(),
        };
        PieceLook::hidden(nib, corner + pos2(x, frame.center().y).to_vec2())
    }

    /// Something let go over the collapsed `shown`, whose frame is `rect` in graph space: the node
    /// opens, and says where to drop it. A node that takes nothing dropped is left to say so
    /// itself. Returns whether it opened.
    pub(super) fn open_on_drop(&mut self, ui: &Ui, shown: &GraphNode, rect: Rect) -> bool {
        let Source::Node(model) = shown.source else {
            return false;
        };
        if shown.inputs.is_empty() && shown.kind != Kind::Device {
            return false;
        }
        if !self.let_go_over(ui, rect) {
            return false;
        }
        egui::DragAndDrop::clear_payload(ui.ctx());
        self.toggle_collapsed(ui, model);
        self.edits.merge(open_again(&shown.title));
        true
    }

    /// Whether a piece, a wire or something from the panels is let go now over the frame `rect` of the node being
    /// drawn, in graph space.
    pub(super) fn let_go_over(&self, ui: &Ui, rect: Rect) -> bool {
        let released = ui.input(|input| input.pointer.any_released());
        let pointer = ui.input(|input| input.pointer.interact_pos());
        let over = self.drawing_in_front()
            && pointer.is_some_and(|at| rect.contains(self.to_screen.inverse() * at));
        let context = ui.ctx();
        let carried = self.wiring
            || egui::DragAndDrop::has_payload_of_type::<DraggedPiece>(context)
            || egui::DragAndDrop::has_payload_of_type::<DraggedInput>(context)
            || egui::DragAndDrop::has_payload_of_type::<DraggedItem>(context);
        released && over && carried
    }
}

/// Said when something let go on the folded `title` opened it.
pub(super) fn open_again(title: &str) -> Edits {
    Edits::refused(format!("{title} is open again: drop it where it goes"))
}

/// The output of `shown` its title bar draws: a Synapse's draw piece always, and the one piece of
/// an Engram, a Kinesis, a Glia, a plugin or a NeuroNode while it is `collapsed`.
pub(super) fn header_piece(shown: &GraphNode, collapsed: bool) -> Option<usize> {
    if shown.synapse.is_some() {
        return shown
            .outputs
            .iter()
            .position(|pin| pin.role == PinRole::Port(starvizion_model::Port::Fixed));
    }
    // WHY: a plugin's own piece comes before those of its triggers.
    let one =
        shown.kind == Kind::Plugin || (shown.outputs.len() == 1 && shown.kind != Kind::Device);
    (collapsed && one).then_some(0)
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Modifiers, PointerButton, Pos2, pos2};
    use starvizion_model::{NodeId, Section};

    use super::super::tests::{
        Bench, bench_nodes, node_rect, on_header, out_pin, plug_engram, row, synapse, with_viewer,
    };
    use super::super::{NameField, Side, Source};

    fn is_collapsed(bench: &Bench, node: NodeId) -> bool {
        let node = bench.document.vizlet.graph.node(node).unwrap();
        node.folded.contains(&Section::Node)
    }

    fn frame(bench: &Bench, node: NodeId) -> eframe::egui::Rect {
        node_rect(&bench.context, &bench.document, Source::Node(node))
    }

    /// A point near the right end of the title bar of `node`, on screen, where nothing is drawn.
    fn bar_end(bench: &Bench, node: NodeId) -> Pos2 {
        let frame = frame(bench, node);
        pos2(frame.right() - 20.0, frame.top() + 14.0)
    }

    /// Where the collapse arrow of `node` is, on screen.
    fn arrow(bench: &Bench, node: NodeId) -> Pos2 {
        let corner = bench.document.vizlet.graph.node(node).unwrap().position;
        // WHY: after egui-snarl's empty space and the gap after it, half the arrow's width in.
        let spacing = bench.context.global_style().spacing.clone();
        let x = spacing.item_spacing.x + spacing.icon_width / 2.0;
        let y = spacing.icon_width / 2.0;
        bench.document.view.to_screen() * pos2(corner.x + x, corner.y + y)
    }

    /// A double-click near the right end of the title bar of `node`.
    fn double_click_bar(bench: &mut Bench, node: NodeId) {
        let at = bar_end(bench, node);
        bench.frame(vec![Event::PointerMoved(at)]);
        for pressed in [true, false, true, false] {
            bench.frame(vec![Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        // WHY: egui counts clicks by time; the next two must not make a triple click of these.
        for _ in 0..10 {
            bench.frame(Vec::new());
        }
    }

    #[test]
    fn a_double_click_on_the_title_bar_collapses_the_node_and_another_opens_it() {
        let mut bench = Bench::new();
        let [_, _, _, second] = bench_nodes(&bench);
        let open = frame(&bench, second);

        double_click_bar(&mut bench, second);

        assert!(is_collapsed(&bench, second));
        let collapsed = frame(&bench, second);
        assert!(collapsed.height() < 40.0, "{open:?} to {collapsed:?}");
        assert!(
            (collapsed.top() - open.top()).abs() < 1.0,
            "it stays where it was"
        );
        assert!(
            (collapsed.width() - open.width()).abs() < 1.0,
            "and as wide"
        );

        double_click_bar(&mut bench, second);

        assert!(!is_collapsed(&bench, second));
        let again = frame(&bench, second);
        assert!(
            (again.height() - open.height()).abs() < 1.0,
            "{open:?} to {again:?}"
        );
    }

    #[test]
    fn a_double_click_on_the_name_renames_and_collapses_nothing() {
        let mut bench = Bench::new();
        let [_, _, _, second] = bench_nodes(&bench);
        let position = bench.document.vizlet.graph.node(second).unwrap().position;

        bench.double_click(on_header(position));

        let naming = bench.document.naming.take().expect("the title is open");
        assert_eq!(naming.field, NameField::Title(Source::Node(second)));
        assert!(!is_collapsed(&bench, second));
    }

    #[test]
    fn one_click_on_the_arrow_collapses_the_node_and_another_opens_it() {
        let mut bench = Bench::new();
        let [_, engram, _, _] = bench_nodes(&bench);

        bench.click_screen(arrow(&bench, engram));
        assert!(is_collapsed(&bench, engram));
        for _ in 0..10 {
            bench.frame(Vec::new());
        }
        bench.click_screen(arrow(&bench, engram));

        assert!(!is_collapsed(&bench, engram));
    }

    #[test]
    fn a_collapsed_engram_keeps_its_piece_on_the_title_bar_and_it_still_plugs_in() {
        let mut bench = Bench::new();
        let [_, engram, neuronode, _] = bench_nodes(&bench);
        double_click_bar(&mut bench, engram);
        assert!(is_collapsed(&bench, engram));
        let socket = bench.line(Source::Node(neuronode), 0).center();
        let piece = bench.piece_rect(NameField::Piece(out_pin(&bench, Source::Node(engram), 0)));
        let bar = frame(&bench, engram);
        assert!(
            bar.contains_rect(piece),
            "{piece:?} on the title bar {bar:?}"
        );

        bench.drag(piece.center(), socket);

        assert_eq!(bench.drawings(neuronode), [engram]);
    }

    #[test]
    fn a_signal_let_go_on_a_collapsed_synapse_opens_it_and_says_to_drop_it_again() {
        let mut bench = Bench::new();
        let [xy, _, _, _] = bench_nodes(&bench);
        plug_engram(&mut bench, xy);
        double_click_bar(&mut bench, xy);
        assert!(is_collapsed(&bench, xy));
        let axis = bench.axis(1);

        let edits = bench.drop_at(axis.clone(), frame(&bench, xy).center());

        let refused = edits.refused.expect("nothing plugged in");
        assert!(refused.contains("open again"), "{refused}");
        assert!(!is_collapsed(&bench, xy));
        assert_eq!(synapse(&bench, xy).slots.formula("PositionY"), None);
        // Open, its rows take the Signal again.
        bench.frame(Vec::new());
        let at = bench.row_rect(row(&bench, xy, "PositionY")).center();
        let edits = bench.drop_at(axis, at);
        assert!(edits.refused.is_none(), "{:?}", edits.refused);
    }

    #[test]
    fn the_wires_of_a_collapsed_synapse_end_on_the_edges_of_its_title_bar() {
        let mut bench = Bench::new();
        let [xy, _, _, _] = bench_nodes(&bench);
        plug_engram(&mut bench, xy);
        bench.frame(Vec::new());
        let at = bench.row_rect(row(&bench, xy, "PositionY")).center();
        let axis = bench.axis(1);
        bench.drop_at(axis, at);
        double_click_bar(&mut bench, xy);
        let bar = bench.document.view.to_screen().inverse() * frame(&bench, xy);

        let (node, shown) = bench
            .document
            .snarl
            .node_ids()
            .find(|(_, shown)| shown.source == Source::Node(xy))
            .map(|(node, shown)| (node, shown.clone()))
            .unwrap();
        let mut ends = Vec::new();
        with_viewer(&mut bench, |viewer, snarl| {
            for input in 0..shown.inputs.len() {
                ends.push((Side::In, viewer.collapsed_pin(snarl, node, Side::In, input)));
            }
            for output in 0..shown.outputs.len() {
                ends.push((
                    Side::Out,
                    viewer.collapsed_pin(snarl, node, Side::Out, output),
                ));
            }
        });

        assert!(ends.iter().any(|(side, _)| *side == Side::Out), "it draws");
        for (side, end) in ends {
            let at = end.anchor;
            assert!(bar.y_range().contains(at.y), "{side:?} {at:?} on {bar:?}");
            if side == Side::In {
                assert!(
                    (at.x - bar.left()).abs() < 1.0,
                    "{at:?} on the left of {bar:?}"
                );
            } else {
                assert!(!end.hidden, "the draw piece, on the title bar");
            }
        }
    }
}
