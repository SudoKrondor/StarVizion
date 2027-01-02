//! Which nodes of a graph are selected, and what goes for all of them (D75): a click, Ctrl or Shift with a click
//! or with a drag over the empty graph, and dragging them together.
//!
//! StarVizion keeps this itself. egui-snarl's own selection needs Shift, and code can only read it.

use eframe::egui::{
    self, Color32, CornerRadius, Id, LayerId, Order, PointerButton, Pos2, Rect, Response, Stroke,
    StrokeKind, Ui, Vec2, vec2,
};
use egui_snarl::Snarl;
use starvizion_model::{CortexId, Graph, GraphPosition, NodeId};

use super::{Document, Viewer};
use crate::graph_view::{self, GraphNode, Source};
use crate::theme;

/// What is selected on one graph.
#[derive(Debug, Default)]
pub(super) struct Selection {
    /// The one picked last, which Selected Node shows. There is one whenever anything is selected.
    last: Option<Source>,
    /// The others.
    others: Vec<Source>,
}

impl Selection {
    pub(super) fn last(&self) -> Option<Source> {
        self.last
    }

    pub(super) fn all(&self) -> Vec<Source> {
        self.others.iter().copied().chain(self.last).collect()
    }

    pub(super) fn contains(&self, source: Source) -> bool {
        self.last == Some(source) || self.others.contains(&source)
    }

    /// Selects `source` alone, or nothing. Returns whether that changed anything.
    pub(super) fn pick(&mut self, source: Option<Source>) -> bool {
        let changed = self.last != source || !self.others.is_empty();
        self.others.clear();
        self.last = source;
        changed
    }

    /// Selects `source` too.
    pub(super) fn add(&mut self, source: Source) {
        self.others.retain(|&other| other != source);
        let before = self.last.replace(source);
        self.others
            .extend(before.filter(|&before| before != source));
    }

    /// Selects `source` too, or no longer.
    pub(super) fn toggle(&mut self, source: Source) {
        if self.contains(source) {
            self.keep(|other| other != source);
        } else {
            self.add(source);
        }
    }

    /// Selects what `instead` gives for something in the place of that.
    fn replace(&mut self, instead: impl Fn(Source) -> Option<Source>) {
        let all = self.all();
        if !all.iter().any(|&source| instead(source).is_some()) {
            return;
        }
        self.pick(None);
        for source in all {
            self.add(instead(source).unwrap_or(source));
        }
    }

    /// Drops what `stays` says no to.
    pub(super) fn keep(&mut self, stays: impl Fn(Source) -> bool) {
        self.others.retain(|&source| stays(source));
        if self.last.is_some_and(|last| !stays(last)) {
            self.last = self.others.pop();
        }
    }
}

/// A click with the primary button.
#[derive(Debug, Clone, Copy)]
pub(super) struct Click {
    pub(super) at: Pos2,
    /// Ctrl or Shift was held: the node is selected too, or no longer.
    pub(super) adds: bool,
}

impl Click {
    pub(super) fn of(ui: &Ui) -> Option<Click> {
        // WHY: a click in a list or a colour picker opened on a node is not on what lies under it.
        if egui::Popup::is_any_open(ui.ctx()) {
            return None;
        }
        ui.input(|input| {
            let at = input.pointer.interact_pos()?;
            let click = Click {
                at,
                adds: adds(input.modifiers),
            };
            input.pointer.primary_clicked().then_some(click)
        })
    }
}

/// Whether what is done with `modifiers` held adds to what is selected.
pub(super) fn adds(modifiers: egui::Modifiers) -> bool {
    modifiers.shift || modifiers.command
}

impl Document {
    /// The nodes selected, those of a selected Cortex among them, each once.
    pub(super) fn selected_nodes(&self) -> Vec<NodeId> {
        nodes_of(&self.vizlet.graph, &self.selected.all())
    }

    /// Forgets what is no longer on the graph. For a node in a closed Cortex, that Cortex is selected.
    pub(super) fn drop_gone_from_selection(&mut self) {
        let graph = &self.vizlet.graph;
        self.selected.replace(|source| match source {
            Source::Node(node) => (graph.closed_cortex_of(node)).map(|c| Source::Cortex(c.id())),
            Source::Vizlet | Source::Cortex(_) => None,
        });
        self.selected.keep(|source| match source {
            Source::Vizlet => true,
            Source::Node(node) => graph.node(node).is_some(),
            Source::Cortex(cortex) => graph.cortex(cortex).is_some(),
        });
    }

    /// Takes in a click that landed on `clicked`, or on the empty graph.
    pub(super) fn select_by(&mut self, click: Click, clicked: Option<Source>) -> bool {
        match (click.adds, clicked) {
            (false, _) => self.selected.pick(clicked),
            (true, Some(source)) => {
                self.selected.toggle(source);
                true
            }
            (true, None) => false,
        }
    }

    /// Follows a box dragged over the empty graph with Ctrl or Shift: draws it, and selects the nodes it touches
    /// once it is let go. `graph` is egui-snarl's response for all that is no node.
    pub(super) fn drag_box(&mut self, ui: &Ui, graph: &Response, area: Rect) {
        if !self.press_adds {
            return;
        }
        let ends = ui.input(|input| {
            let pointer = &input.pointer;
            pointer.press_origin().zip(pointer.interact_pos())
        });
        if let Some((from, to)) = ends
            && graph.dragged_by(PointerButton::Primary)
        {
            self.box_dragged = Some(Rect::from_two_pos(from, to));
        }
        let Some(on_screen) = self.box_dragged else {
            return;
        };
        if ui.input(|input| input.pointer.primary_down()) {
            let colour = theme::palette(ui.ctx()).selected;
            let layer = LayerId::new(Order::Foreground, Id::unique("selection_box"));
            let painter = ui.ctx().layer_painter(layer).with_clip_rect(area);
            painter.rect(
                on_screen,
                CornerRadius::ZERO,
                colour.gamma_multiply(0.12),
                Stroke::new(1.0, colour),
                StrokeKind::Inside,
            );
            return;
        }
        self.box_dragged = None;
        let on_graph = self.view.to_screen().inverse() * on_screen;
        for node in self.stack.touching(on_graph) {
            if let Some(shown) = self.snarl.get_node(node) {
                self.selected.add(shown.source);
            }
        }
        // WHY: the nodes were drawn before they were selected.
        ui.ctx().request_repaint();
    }

    /// Takes where the user dragged a node, or a Cortex by its title, into the graph; what is selected with it
    /// goes along. Returns whether anything moved.
    pub(super) fn take_moves(&mut self, cortex: Option<(Source, Vec2)>, resized: bool) -> bool {
        if self.press_adds && !resized {
            // WHY: a drag with Ctrl or Shift selects. egui-snarl, which does not see them, moved the node; the
            // graph puts it back.
            return false;
        }
        let dragged = cortex.or_else(|| dragged_node(&self.snarl, &self.vizlet.graph));
        let graph = &mut self.vizlet.graph;
        let moved = graph_view::read_positions(&self.snarl, graph);
        // WHY: a node resized by its left or top edge has another corner, but was not moved.
        let Some((source, by)) = dragged.filter(|_| !resized) else {
            return moved;
        };
        let along = if self.selected.contains(source) {
            self.selected.all()
        } else {
            vec![source]
        };
        move_along(graph, &along, (source, by)) || moved
    }
}

/// Moves what goes `along` with `source`, which was itself dragged by `by`. Returns whether anything moved.
fn move_along(graph: &mut Graph, along: &[Source], (source, by): (Source, Vec2)) -> bool {
    let further = |at: GraphPosition| GraphPosition {
        x: at.x + by.x,
        y: at.y + by.y,
    };
    let mut nodes = nodes_of(graph, along);
    // WHY: those in a closed Cortex go with its box.
    nodes.retain(|&node| source != Source::Node(node) && graph.closed_cortex_of(node).is_none());
    for &node in &nodes {
        let at = graph.node(node).expect("selected nodes are there").position;
        graph
            .move_node(node, further(at))
            .expect("it was just found");
    }
    let closed: Vec<(CortexId, GraphPosition)> = (graph.cortexes().iter())
        .filter(|cortex| !cortex.open)
        .map(|cortex| (cortex.id(), cortex.closed_position))
        .filter(|&(id, _)| source != Source::Cortex(id) && along.contains(&Source::Cortex(id)))
        .collect();
    for &(id, at) in &closed {
        graph.move_cortex(id, further(at));
    }
    let with_vizlet = source != Source::Vizlet && along.contains(&Source::Vizlet);
    if with_vizlet {
        graph.vizlet_node_position = further(graph.vizlet_node_position);
    }
    with_vizlet || !nodes.is_empty() || !closed.is_empty()
}

/// The nodes `sources` are, those of a Cortex among them, each once and without the Vizlet node.
pub(super) fn nodes_of(graph: &Graph, sources: &[Source]) -> Vec<NodeId> {
    let mut nodes = Vec::new();
    for source in sources {
        let its: &[NodeId] = match source {
            Source::Vizlet => &[],
            Source::Node(node) => &[*node],
            Source::Cortex(cortex) => graph.cortex(*cortex).map_or(&[], |cortex| cortex.members()),
        };
        for node in its {
            if !nodes.contains(node) {
                nodes.push(*node);
            }
        }
    }
    nodes
}

/// The node that egui-snarl has elsewhere than the graph, and how far from there: the one being dragged.
fn dragged_node(snarl: &Snarl<GraphNode>, graph: &Graph) -> Option<(Source, Vec2)> {
    snarl.nodes_pos_ids().find_map(|(_, now, node)| {
        let before = match node.source {
            Source::Vizlet => graph.vizlet_node_position,
            Source::Node(id) => graph.node(id)?.position,
            Source::Cortex(id) => graph.cortex(id)?.closed_position,
        };
        let by = vec2(now.x - before.x, now.y - before.y);
        (by != Vec2::ZERO).then_some((node.source, by))
    })
}

impl Viewer<'_> {
    /// Notes that `source`, whose frame is `rect` in graph space, is what was clicked, if it was. Called in
    /// drawing order, so the last one is in front.
    pub(super) fn note_click(
        &mut self,
        ui: &Ui,
        node: egui_snarl::NodeId,
        source: Source,
        rect: Rect,
    ) {
        let Some(click) = self.click else {
            return;
        };
        // WHY: with Shift, a click on a number steps it further, and is not for the node.
        let is_on = if click.adds {
            self.took_click(ui, node)
        } else {
            rect.contains(self.to_screen.inverse() * click.at)
        };
        if is_on {
            self.clicked = Some(source);
        }
    }

    /// Outlines `source`, whose frame is `rect`, if it is selected.
    pub(super) fn outline_selected(&self, painter: &egui::Painter, source: Source, rect: Rect) {
        if !self.selected.contains(&source) {
            return;
        }
        let colour: Color32 = theme::palette(painter.ctx()).selected;
        painter.rect_stroke(
            rect.expand(2.0),
            6.0,
            Stroke::new(2.0, colour),
            StrokeKind::Outside,
        );
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
    use starvizion_model::{GraphPosition, NodeId};

    use super::super::remove;
    use super::super::tests::{Bench, bench_nodes, on_header};
    use crate::graph_view::Source;

    impl Bench {
        /// Holds `modifiers` from now on.
        fn hold(&mut self, modifiers: Modifiers) {
            self.frame(vec![Event::ModifiersChanged(modifiers)]);
        }

        fn at(&self, node: NodeId) -> GraphPosition {
            self.document.vizlet.graph.node(node).unwrap().position
        }

        fn bar_of(&self, node: NodeId) -> Pos2 {
            let remove = remove::tests::remove_button(self, Source::Node(node));
            // WHY: nothing is drawn between Remove and the piece at the end of the bar.
            remove.expect("it has Remove").right_center() + vec2(6.0, 0.0)
        }

        /// Clicks beside Remove on `nodes` with `modifiers` held.
        fn click_with(&mut self, modifiers: Modifiers, nodes: &[NodeId]) {
            self.hold(modifiers);
            for &node in nodes {
                self.click_screen(self.bar_of(node));
            }
            self.hold(Modifiers::NONE);
            self.frame(Vec::new());
        }

        fn press_with(&mut self, key: Key, modifiers: Modifiers) {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }]);
            self.frame(Vec::new());
        }

        fn has(&self, node: NodeId) -> bool {
            self.document.vizlet.graph.node(node).is_some()
        }
    }

    #[test]
    fn delete_takes_every_node_picked_with_shift() {
        let mut bench = Bench::new();
        let [first, engram, glia, second] = bench_nodes(&bench);
        bench.click_with(Modifiers::SHIFT, &[engram, glia]);
        bench.press_with(Key::Delete, Modifiers::NONE);
        assert!(!bench.has(engram) && !bench.has(glia));
        assert!(bench.has(first) && bench.has(second));
    }

    #[test]
    fn nodes_picked_together_are_dragged_together() {
        let mut bench = Bench::new();
        let [first, engram, glia, _] = bench_nodes(&bench);
        let before = [first, engram, glia].map(|node| bench.at(node));
        bench.click_with(Modifiers::SHIFT, &[engram, glia]);
        let from = bench.bar_of(engram);
        bench.drag(from, from + vec2(60.0, 40.0));
        let moved = |at: usize, node| {
            let now = bench.at(node);
            vec2(now.x - before[at].x, now.y - before[at].y)
        };
        assert_eq!(moved(0, first), vec2(0.0, 0.0));
        assert!(moved(1, engram).x > 40.0, "{:?}", moved(1, engram));
        assert!((moved(1, engram) - moved(2, glia)).length() < 0.01);
    }

    #[test]
    fn a_box_dragged_with_shift_picks_what_it_touches_and_ctrl_d_copies_it() {
        let mut bench = Bench::new();
        let [_, engram, ..] = bench_nodes(&bench);
        let count = bench.document.vizlet.graph.nodes().len();
        let (view, at) = (bench.document.view.to_screen(), bench.at(engram));
        bench.hold(Modifiers::SHIFT);
        bench.drag(
            view * pos2(at.x - 40.0, at.y + 80.0),
            view * pos2(at.x + 20.0, at.y + 10.0),
        );
        bench.hold(Modifiers::NONE);
        assert_eq!(bench.document.view.to_screen(), view);
        bench.press_with(Key::D, Modifiers::COMMAND);
        assert_eq!(bench.document.vizlet.graph.nodes().len(), count + 1);
    }

    #[test]
    fn a_plain_drag_on_the_empty_graph_moves_the_view() {
        let mut bench = Bench::new();
        let before = bench.document.view.to_screen();
        bench.drag(pos2(20.0, 700.0), pos2(80.0, 660.0));
        let moved = bench.document.view.to_screen().translation - before.translation;
        assert!(moved.x > 40.0 && moved.y < -20.0, "{moved:?}");
    }

    #[test]
    fn a_click_with_shift_on_a_button_of_a_node_does_not_pick_the_node() {
        let mut bench = Bench::new();
        let [_, engram, ..] = bench_nodes(&bench);
        let at = bench.at(engram);
        // The collapse arrow, at the start of the title bar.
        let arrow = bench.document.view.to_screen() * pos2(at.x + 8.0, at.y + 12.0);
        bench.hold(Modifiers::SHIFT);
        bench.frame(vec![Event::PointerMoved(arrow)]);
        for pressed in [true, false] {
            bench.frame(vec![Event::PointerButton {
                pos: arrow,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::SHIFT,
            }]);
        }
        bench.hold(Modifiers::NONE);
        bench.press_with(Key::Delete, Modifiers::NONE);
        assert!(bench.has(engram));
    }

    #[test]
    fn a_click_with_ctrl_picks_a_node_too_and_a_second_one_leaves_it_out() {
        let mut bench = Bench::new();
        let [first, engram, glia, _] = bench_nodes(&bench);
        bench.click_screen(bench.bar_of(first));
        bench.click_with(Modifiers::COMMAND, &[engram, glia]);
        let picked = |bench: &Bench| bench.document.selected_nodes();
        assert_eq!(picked(&bench), [first, engram, glia]);
        bench.click_with(Modifiers::COMMAND, &[engram]);
        assert_eq!(picked(&bench), [first, glia]);
        bench.click_with(Modifiers::COMMAND, &[glia]);
        assert_eq!(bench.document.selected.last(), Some(Source::Node(first)));

        bench.click_with(Modifiers::COMMAND, &[glia]);
        bench.click_screen(bench.bar_of(engram));
        assert_eq!(picked(&bench), [engram], "a plain click picks one alone");
    }

    #[test]
    fn a_box_dragged_with_ctrl_adds_to_what_is_selected_and_moves_nothing() {
        let mut bench = Bench::new();
        let [first, engram, ..] = bench_nodes(&bench);
        bench.click_screen(bench.bar_of(first));
        let (view, at) = (bench.document.view.to_screen(), bench.at(engram));
        let before = bench.document.vizlet.graph.clone();
        bench.hold(Modifiers::COMMAND);
        bench.drag(
            view * pos2(at.x - 40.0, at.y + 80.0),
            view * pos2(at.x + 20.0, at.y + 10.0),
        );
        assert_eq!(bench.document.selected_nodes(), [first, engram]);
        let on_node = bench.bar_of(engram);
        bench.drag(on_node, on_node + vec2(50.0, 30.0));
        bench.hold(Modifiers::NONE);
        bench.frame(Vec::new());
        assert_eq!(bench.document.vizlet.graph, before);
        assert_eq!(bench.document.view.to_screen(), view);
    }

    #[test]
    fn a_node_dragged_that_is_not_selected_leaves_the_selected_ones_where_they_are() {
        let mut bench = Bench::new();
        let [first, engram, glia, _] = bench_nodes(&bench);
        bench.click_with(Modifiers::COMMAND, &[engram, glia]);
        let before = [engram, glia].map(|node| bench.at(node));
        let (from, at) = (bench.bar_of(first), bench.at(first));
        bench.drag(from, from + vec2(0.0, 40.0));
        assert_ne!(bench.at(first), at);
        assert_eq!([engram, glia].map(|node| bench.at(node)), before);
    }

    #[test]
    fn copies_of_several_nodes_are_all_selected() {
        let mut bench = Bench::new();
        let [_, engram, _, second] = bench_nodes(&bench);
        bench.hold(Modifiers::COMMAND);
        for node in [engram, second] {
            // On its name.
            let at = on_header(bench.at(node));
            bench.click_screen(bench.document.view.to_screen() * pos2(at.x, at.y));
        }
        bench.hold(Modifiers::NONE);
        assert_eq!(bench.document.selected_nodes(), [engram, second]);
        bench.press_with(Key::D, Modifiers::COMMAND);
        let picked = bench.document.selected_nodes();
        assert_eq!(picked.len(), 2);
        assert!(!picked.contains(&engram) && !picked.contains(&second));
    }

    #[test]
    fn the_keys_held_are_still_held_for_what_is_on_a_node() {
        let mut bench = Bench::new();
        bench.hold(Modifiers::SHIFT);
        assert!(bench.context.input(|input| input.modifiers.shift));
    }
}
