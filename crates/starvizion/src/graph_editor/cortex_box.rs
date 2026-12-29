//! The box of a closed Cortex (D75, Refactor 34b): its title bar with Expand, a piece for each wire that passes its
//! edge, a small picture of what goes out of it, and what is in it. It has no settings.
//!
//! It is a node of egui-snarl's, whose inputs and outputs are drawn as those of any other
//! (`graph_view/closed_cortex.rs` says what they are). Under them comes what is drawn here.

use std::collections::HashMap;

use eframe::egui::{self, Id, Rect, RichText, Sense, StrokeKind, Ui, vec2};
use egui_snarl::{InPinId, OutPinId, Snarl};
use starvizion_model::{Cortex, CortexId, Endpoint, GraphPosition, Library, NodeId, PinId, Vizlet};

use super::engram_editor::{Fitted, MOST_ENLARGED};
use super::synapse_preview::{MadeFrom, Run};
use super::{DraggedInput, DraggedItem, Edits, Viewer, cortex, synapse_rows, wires};
use crate::devices::Devices;
use crate::graph_view::{GraphNode, GraphPin, Nib, PinRole, Source};
use crate::off_screen::OffScreen;
use crate::pieces::{self, PieceLook};
use crate::plugins::Plugins;
use crate::runtime::{Draws, Runtime};
use crate::synapse_step::Readings;
use crate::theme;

/// The most height the picture takes, as in the mockup.
const PICTURE_HEIGHT: f32 = 150.0;
/// The size of the nibs beside the counts of what is in it.
const PART_NIB: f32 = 9.0;
const EXPAND_HINT: &str =
    "Shows the nodes in it again. A double-click on the title bar does it too";

/// The pictures on the boxes of one graph.
#[derive(Default)]
pub(super) struct CortexPictures {
    /// `None` if there is nothing to draw them with.
    off_screen: Option<OffScreen>,
    of: HashMap<CortexId, Run>,
    /// They follow what the Signals do.
    are_live: bool,
    evaluated: u32,
}

impl CortexPictures {
    pub(super) fn new(off_screen: Option<OffScreen>) -> CortexPictures {
        CortexPictures {
            off_screen,
            ..CortexPictures::default()
        }
    }

    /// Runs what goes out of each closed Cortex of `vizlet`, and forgets the others. `shown` is the `Runtime` of the
    /// shown Vizlets, which knows when the library changes.
    pub(super) fn update(
        &mut self,
        ui: &Ui,
        (vizlet, library): (&Vizlet, &Library),
        (devices, plugins, shown): (Devices, Plugins, &Runtime),
    ) {
        let closed = |id: &CortexId| vizlet.graph.cortex(*id).is_some_and(|cortex| !cortex.open);
        self.of.retain(|id, _| closed(id));
        // WHY: as the moving dashes, not behind a game, where they would keep drawing the main window.
        self.are_live = wires::is_watched(ui);
        if !self.are_live || self.off_screen.is_none() {
            return;
        }
        let readings = Readings {
            signals: devices.table,
            plugins,
            tried: None,
        };
        for cortex in vizlet.graph.cortexes().iter().filter(|cortex| !cortex.open) {
            let run =
                (self.of.entry(cortex.id())).or_insert_with(|| Run::new(self.off_screen.clone()));
            if !run.can_draw_image() {
                continue;
            }
            let made_from = MadeFrom {
                revision: shown.revision(),
                draws: Draws::Cortex(cortex.id()),
                size: vizlet.window.size,
            };
            let previewed = || made_from.previewed(vizlet);
            self.evaluated += run.update(ui.ctx(), made_from, previewed, library, readings);
        }
    }

    /// How many Synapses were evaluated for them since this was last asked.
    pub(super) fn take_evaluated(&mut self) -> u32 {
        std::mem::take(&mut self.evaluated)
    }
}

impl Viewer<'_> {
    /// Closes `cortex`, whose frame is `frame` in graph space, to a box with the same corner.
    pub(super) fn close_cortex(&mut self, ui: &Ui, cortex: &Cortex, frame: Rect) {
        // WHY: a node's position is inside its frame, whose margin is the same for every kind.
        let margin = (cortex.members().iter())
            .find_map(|&node| self.frames.get(&Source::Node(node)))
            .map_or(vec2(0.0, 0.0), |frame| frame.min.to_vec2());
        let corner = frame.min - margin;
        let at = GraphPosition {
            x: corner.x,
            y: corner.y,
        };
        self.edits.graph_changed |= self.graph.close_cortex(cortex.id(), at);
        // WHY: the graph was drawn this frame with it open.
        ui.ctx().request_repaint();
    }

    pub(super) fn open_cortex(&mut self, ui: &Ui, id: CortexId) {
        self.edits.graph_changed |= self.graph.open_cortex(id);
        // WHY: the graph was drawn this frame with it closed.
        ui.ctx().request_repaint();
    }

    /// Expand, on the title bar of the box of `id`.
    pub(super) fn expand_button(&mut self, ui: &mut Ui, id: CortexId) {
        ui.add_space(super::KIND_GAP);
        let button = ui.small_button("Expand").on_hover_text(EXPAND_HINT);
        if button.clicked() {
            self.open_cortex(ui, id);
        }
    }

    /// A piece on the left of the box, for a wire into it.
    pub(super) fn box_input(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        pin: InPinId,
    ) -> PieceLook {
        let shown = &snarl[pin.node];
        let width = self.side_width(ui, shown, &shown.inputs[pin.input].label);
        ui.horizontal(|ui| self.slot(ui, snarl, pin, width)).inner
    }

    /// A piece on the right of the box, for what goes out of it.
    pub(super) fn box_output(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        pin: OutPinId,
    ) -> PieceLook {
        let shown = &snarl[pin.node];
        let width = self.side_width(ui, shown, &shown.outputs[pin.output].label);
        self.output_piece(ui, snarl, pin, width)
    }

    /// How wide the piece called `label` is on the box `shown`: as its name, but at most its side of the box.
    fn side_width(&self, ui: &Ui, shown: &GraphNode, label: &str) -> f32 {
        let has_both = !shown.inputs.is_empty() && !shown.outputs.is_empty();
        let share = if has_both { 0.5 } else { 1.0 };
        pieces::natural_width(ui, label).min(self.inner_width(ui, shown) * share)
    }

    /// Under the pieces of the box of `id`: the picture, if anything goes out of it to draw, and what is in it.
    pub(super) fn box_footer(&mut self, ui: &mut Ui, shown: &GraphNode, id: CortexId) {
        let width = self.node_width(shown).unwrap_or(0.0);
        let draws = |pin: &GraphPin| matches!(pin.nib, Nib::Engram | Nib::Drawing);
        ui.vertical(|ui| {
            ui.set_width(width);
            if shown.outputs.iter().any(draws) {
                self.box_picture(ui, id, width);
            }
            ui.horizontal_wrapped(|ui| self.box_parts(ui, id));
        });
    }

    fn box_picture(&mut self, ui: &mut Ui, id: CortexId, width: f32) {
        let live = self.pictures.are_live;
        let Some(run) = self.pictures.of.get_mut(&id) else {
            return;
        };
        if !run.can_draw_image() {
            return;
        }
        let window = vec2(self.window.size.width(), self.window.size.height());
        let height = (width * window.y / window.x).min(PICTURE_HEIGHT);
        let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let fitted = Fitted::of(window, area.shrink(1.0), MOST_ENLARGED);
        let edge = ui.visuals().widgets.noninteractive.bg_stroke;
        let back = theme::POSTER.back;
        (ui.painter()).rect(fitted.on_screen, 0.0, back, edge, StrokeKind::Outside);
        let at = Id::unique(("cortex_picture", self.drawn_in, id));
        let zoom = self.to_screen.scaling;
        run.paint_as_image(ui, (at, live), (fitted, zoom), self.fonts);
    }

    /// "1 Engram", "2 Synapses", each after its nib and with the names on hover.
    fn box_parts(&self, ui: &mut Ui, id: CortexId) {
        let Some(cortex) = self.graph.cortex(id) else {
            return;
        };
        for part in cortex::parts(self.graph, cortex, self.library) {
            pieces::show_nib(ui, part.nib, PART_NIB);
            let count = part.names.len();
            let word = if count == 1 { part.one } else { part.several };
            let text = RichText::new(format!("{count} {word}")).small().weak();
            ui.label(text).on_hover_text(part.names.join("\n"));
        }
    }

    /// Something let go over the box `shown`, whose frame is `rect` in graph space, but not on one of its pieces: it
    /// opens, and says where to drop it, as a collapsed node does (D85). Returns whether it opened.
    pub(super) fn open_box_on_drop(&mut self, ui: &Ui, shown: &GraphNode, rect: Rect) -> bool {
        let Source::Cortex(id) = shown.source else {
            return false;
        };
        if !self.let_go_over(ui, rect) {
            return false;
        }
        // WHY: a piece on the left has taken what goes there by now. A piece or a wire let go on the one it came
        // from was not meant to go anywhere.
        let from_the_inputs = egui::DragAndDrop::has_payload_of_type::<DraggedInput>(ui.ctx())
            || egui::DragAndDrop::has_payload_of_type::<DraggedItem>(ui.ctx());
        let pointer = ui.input(|input| input.pointer.interact_pos());
        let at = pointer.map(|at| self.to_screen.inverse() * at);
        let on_nib = at.is_some_and(|at| self.nibs.iter().any(|nib| nib.contains(at)));
        if (self.over_piece || on_nib) && !from_the_inputs {
            return false;
        }
        egui::DragAndDrop::clear_payload(ui.ctx());
        self.open_cortex(ui, id);
        self.edits.merge(super::collapse::open_again(&shown.title));
        true
    }

    /// Puts the Signal from `from`, called `label`, in the place of the one on `input` of the Synapse at `node`, on
    /// every row that one is on (D97).
    pub(super) fn swap_signal(
        &mut self,
        (node, input): (NodeId, PinId),
        from: Endpoint,
        label: &str,
    ) -> Edits {
        let at = (node, input);
        match synapse_rows::swap_signal(self.graph, self.library, at, from, label) {
            Ok(()) => Edits {
                graph_changed: true,
                ..Edits::default()
            },
            Err(reason) => Edits::refused(reason),
        }
    }
}

/// What the piece `at` on one side of the box `shown` says when it is pointed at; `None` on another node.
pub(super) fn hint(shown: &GraphNode, at: Result<InPinId, OutPinId>) -> Option<&str> {
    let view = shown.cortex.as_ref()?;
    let hint = match at {
        Ok(input) => view.into.get(input.input),
        Err(output) => view.out.get(output.output),
    };
    hint.map(String::as_str)
}

/// The node of the model that the output `output` of `shown` comes from.
pub(super) fn node_behind(shown: &GraphNode, output: usize) -> Option<NodeId> {
    match (shown.source, shown.outputs.get(output)?.role) {
        (Source::Node(node), _) => Some(node),
        (Source::Cortex(_), PinRole::Out { from, .. }) => Some(from.node),
        _ => None,
    }
}

#[cfg(test)]
pub(super) mod tests {
    use eframe::egui::{Event, Modifiers, PointerButton, Pos2, Vec2};
    use starvizion_model::{Port, WayOut, Wire};

    use super::super::cortex::tests::{bar, with_cortex};
    use super::super::tests::{Bench, axis_of, drop_zone, node_rect, out_pin, plug_engram, row};
    use super::super::{DraggedPiece, NameField, NewNode};
    use super::*;
    use crate::graph_view::{self, Kind, Piece};
    use crate::off_screen::tests::stand_in;

    /// The bench's Synapse, with its Engram, Position X and Position Y on an axis each of a stick outside, in the
    /// closed Cortex "Dot" with that Engram and drawing into the NeuroNode.
    pub(in crate::graph_editor) struct Closed {
        pub(in crate::graph_editor) bench: Bench,
        pub(in crate::graph_editor) id: CortexId,
        pub(in crate::graph_editor) synapse: NodeId,
        engram: NodeId,
        pub(in crate::graph_editor) neuronode: NodeId,
        pub(in crate::graph_editor) second: NodeId,
        pub(in crate::graph_editor) stick: NodeId,
    }

    fn fixed(node: NodeId) -> Endpoint {
        let port = Port::Fixed;
        Endpoint { node, port }
    }

    impl Closed {
        pub(in crate::graph_editor) fn new() -> Closed {
            let (mut bench, id, [synapse, engram, neuronode, second]) = with_cortex();
            plug_engram(&mut bench, synapse);
            for (number, field) in [(1, "PositionX"), (2, "PositionY")] {
                let dragged = bench.axis(number);
                let to = row(&bench, synapse, field);
                let edits = super::super::tests::with_viewer(&mut bench, |viewer, snarl| {
                    let label = format!("Axis{number}");
                    viewer.edits = viewer.drop_piece(snarl, dragged.piece, &label, to);
                });
                assert_eq!(edits.refused, None);
            }
            let stick = bench.stick_node();
            let graph = &mut bench.document.vizlet.graph;
            let (from, to) = (fixed(synapse), fixed(neuronode));
            graph.connect(from, to, &bench.library).unwrap();
            for _ in 0..3 {
                bench.frame(Vec::new());
            }
            let mut closed = Closed {
                bench,
                id,
                synapse,
                engram,
                neuronode,
                second,
                stick,
            };
            closed.double_click(|closed| bar(&closed.bench, closed.id).right_center());
            assert!(!closed.cortex().open);
            closed
        }

        pub(in crate::graph_editor) fn cortex(&self) -> &Cortex {
            self.bench.document.vizlet.graph.cortex(self.id).unwrap()
        }

        fn wires(&self) -> &[Wire] {
            self.bench.document.vizlet.graph.wires()
        }

        /// A double-click a little left of `place`, and time for the next click to be another.
        fn double_click(&mut self, place: impl Fn(&Closed) -> Pos2) {
            let at = place(self) - vec2(8.0, 0.0);
            let at = self.bench.document.view.to_screen().inverse() * at;
            self.bench.double_click(GraphPosition { x: at.x, y: at.y });
            for _ in 0..10 {
                self.bench.frame(Vec::new());
            }
        }

        pub(in crate::graph_editor) fn source(&self) -> Source {
            Source::Cortex(self.id)
        }

        /// The frame of the box, on screen.
        pub(in crate::graph_editor) fn frame(&self) -> Rect {
            node_rect(&self.bench.context, &self.bench.document, self.source())
        }

        pub(in crate::graph_editor) fn shown(&self) -> &GraphNode {
            let mut nodes = self.bench.document.snarl.node_ids();
            let shown = nodes.find(|(_, node)| node.source == self.source());
            shown.expect("the box is shown").1
        }

        pub(in crate::graph_editor) fn labels(&self) -> [Vec<&str>; 2] {
            let shown = self.shown();
            [&shown.inputs, &shown.outputs]
                .map(|pins| pins.iter().map(|pin| pin.label.as_str()).collect())
        }

        fn input(&self, input: usize) -> InPinId {
            let node = out_pin(&self.bench, self.source(), 0).node;
            InPinId { node, input }
        }

        fn piece_in(&self, input: usize) -> Rect {
            (self.bench).piece_rect(NameField::Slot(self.input(input)))
        }

        fn piece_out(&self, output: usize) -> Rect {
            let pin = out_pin(&self.bench, self.source(), output);
            self.bench.piece_rect(NameField::Piece(pin))
        }

        pub(in crate::graph_editor) fn drop_on(
            &mut self,
            piece: DraggedPiece,
            input: usize,
        ) -> Edits {
            let to = self.input(input);
            super::super::tests::with_viewer(&mut self.bench, |viewer, snarl| {
                viewer.edits = viewer.drop_piece(snarl, piece.piece, &piece.label, to);
            })
        }

        /// Where the wires into the Synapse in it come from.
        fn feeding(&self) -> Vec<Endpoint> {
            let into = self.wires().iter().filter(|w| w.to.node == self.synapse);
            into.map(|wire| wire.from).collect()
        }

        fn positions(&self) -> Vec<GraphPosition> {
            let nodes = self.bench.document.vizlet.graph.nodes().iter();
            nodes.map(|node| node.position).collect()
        }
    }

    #[test]
    fn a_closed_cortex_is_one_box_where_its_frame_was_and_opens_with_the_same_layout() {
        let mut closed = Closed::new();
        closed.double_click(|closed| closed.frame().right_top() + vec2(-14.0, 14.0));
        assert!(closed.cortex().open);
        let (positions, wires) = (closed.positions(), closed.wires().to_vec());
        let frame = bar(&closed.bench, closed.id);

        closed.double_click(|closed| bar(&closed.bench, closed.id).right_center());

        assert!((closed.frame().min - frame.min).length() < 1.0);
        let snarl = &closed.bench.document.snarl;
        let shows = |source| snarl.node_ids().any(|(_, node)| node.source == source);
        assert!(shows(closed.source()) && shows(Source::Node(closed.neuronode)));
        assert!(!shows(Source::Node(closed.synapse)) && !shows(Source::Node(closed.engram)));
        assert_eq!(closed.positions(), positions);
        closed.double_click(|closed| closed.frame().right_top() + vec2(-14.0, 14.0));
        assert_eq!(closed.positions(), positions);
        assert_eq!(closed.wires(), wires);
        assert_eq!(bar(&closed.bench, closed.id), frame);
    }

    #[test]
    fn every_wire_across_the_edge_has_a_piece_named_after_where_it_goes_or_what_it_is() {
        let closed = Closed::new();
        let graph = &closed.bench.document.vizlet.graph;
        let [synapse, neuronode] =
            [closed.synapse, closed.neuronode].map(|node| graph.label(node, &closed.bench.library));
        let [into, out] = closed.labels();
        let rows = ["Position X", "Position Y", "Kinesis"];
        assert_eq!(into, rows.map(|row| format!("{synapse}: {row}")));
        assert_eq!(out, [synapse.as_str()]);
        let shown = closed.shown();
        assert_eq!((shown.kind, &shown.mark), (Kind::Cortex, &None));
        let view = shown.cortex.as_ref().unwrap();
        assert!(view.into[0].ends_with(&format!(" goes to Position X on {synapse}")));
        assert_eq!(view.out, [format!("{synapse} goes into {neuronode}")]);
        let wires = closed.bench.document.snarl.wires();
        let of_the_box = closed.input(0).node;
        let across = wires.filter(|(from, to)| from.node == of_the_box || to.node == of_the_box);
        assert_eq!(across.count(), 4);
    }

    #[test]
    fn a_drawing_going_two_ways_has_two_pieces_and_one_plugged_in_nowhere_has_one() {
        let mut closed = Closed::new();
        let second = closed.bench.add(NewNode::NeuroNode);
        closed.bench.document.naming = None;
        let (from, to) = (fixed(closed.synapse), fixed(second));
        let (graph, library) = (
            &mut closed.bench.document.vizlet.graph,
            &closed.bench.library,
        );
        graph.connect(from, to, library).unwrap();
        closed.bench.frame(Vec::new());
        let name = closed.labels()[1][0].to_owned();
        assert_eq!(closed.labels()[1], [name.as_str(); 2]);

        let graph = &mut closed.bench.document.vizlet.graph;
        for wire in graph.wires().to_vec() {
            if wire.from == from {
                graph.unplug(wire);
            }
        }
        closed.bench.frame(Vec::new());
        assert_eq!(closed.labels()[1], [name.as_str()]);
        let way = WayOut::Drawing(from);
        assert_eq!(closed.shown().outputs[0].role, PinRole::Out { way, from });
    }

    #[test]
    fn a_signal_let_go_on_a_piece_takes_the_place_of_the_one_there_on_every_row() {
        let mut closed = Closed::new();
        let (synapse, stick) = (closed.synapse, closed.stick);
        let first = closed.bench.axis(1);
        let graph = &mut closed.bench.document.vizlet.graph;
        let Piece::Output(from) = first.piece else {
            unreachable!("an axis is an output");
        };
        let at = (synapse, "PositionY");
        let library = &mut closed.bench.library;
        synapse_rows::plug_row(graph, library, at, from, "Axis1").unwrap();
        closed.bench.frame(Vec::new());
        let fed_by = |closed: &Closed, number| {
            let from = axis_of(stick, number);
            closed.feeding().iter().filter(|&&f| f == from).count()
        };
        assert_eq!([fed_by(&closed, 1), fed_by(&closed, 3)], [2, 0]);
        let pieces = closed.labels()[0].len();

        let third = closed.bench.axis(3);
        assert_eq!(closed.drop_on(third, 0).refused, None);

        assert_eq!([fed_by(&closed, 1), fed_by(&closed, 3)], [0, 2]);
        assert_eq!(fed_by(&closed, 2), 1, "the other Signal stays");
        assert_eq!(closed.labels()[0].len(), pieces);
    }

    #[test]
    fn a_piece_takes_only_what_the_node_in_it_takes_there() {
        let mut closed = Closed::new();
        let before = closed.wires().to_vec();
        let engram = DraggedPiece {
            piece: Piece::Output(fixed(closed.second)),
            label: "Second".to_owned(),
            nib: Nib::Drawing,
        };
        let axis = closed.bench.axis(3);
        for (piece, input) in [(engram, 0), (axis, 2)] {
            assert!(closed.drop_on(piece, input).refused.is_some(), "{input}");
        }
        assert_eq!(closed.wires(), before);
    }

    #[test]
    fn an_empty_place_has_a_dashed_piece_with_the_same_name_that_takes_a_signal() {
        let mut closed = Closed::new();
        let (synapse, stick) = (closed.synapse, closed.stick);
        let before = closed.labels()[0].join("; ");
        closed
            .bench
            .document
            .vizlet
            .graph
            .remove_node(stick)
            .unwrap();
        closed.bench.frame(Vec::new());
        assert_eq!(closed.labels()[0].join("; "), before);
        let dashed: Vec<bool> = (closed.shown().inputs.iter())
            .map(|pin| pin.socket)
            .collect();
        assert_eq!(dashed, [true, true, false], "the Kinesis is there");
        let view = closed.shown().cortex.as_ref().unwrap();
        assert!(view.into[0].starts_with("Nothing feeds Position X on "));

        let new = closed.bench.axis(3);
        let from = axis_of(closed.bench.stick_node(), 3);
        assert_eq!(closed.drop_on(new, 0).refused, None);
        assert_eq!(closed.labels()[0].join("; "), before);
        assert!(!closed.shown().inputs[0].socket && closed.shown().inputs[1].socket);
        let into_it = |wire: &&Wire| wire.from == from && wire.to.node == synapse;
        assert_eq!(closed.wires().iter().filter(into_it).count(), 1);
    }

    #[test]
    fn an_empty_notch_for_an_engram_has_a_piece_that_takes_a_drawing_and_no_signal() {
        let mut closed = Closed::new();
        let engram = closed.engram;
        closed
            .bench
            .document
            .vizlet
            .graph
            .remove_node(engram)
            .unwrap();
        closed.bench.frame(Vec::new());
        let is_empty = |pin: &GraphPin| pin.socket && pin.nib == Nib::Engram;
        let at = closed.shown().inputs.iter().position(is_empty);
        let at = at.expect("the notch shows");
        let axis = closed.bench.axis(3);
        assert!(closed.drop_on(axis, at).refused.is_some());
        let drawing = DraggedPiece {
            piece: Piece::Output(fixed(closed.second)),
            label: "Second".to_owned(),
            nib: Nib::Drawing,
        };
        let library = &mut closed.bench.library;
        let kind = &closed
            .bench
            .document
            .vizlet
            .graph
            .node(closed.second)
            .unwrap()
            .kind;
        let starvizion_model::NodeKind::Synapse(id) = *kind else {
            panic!("the second is a Synapse");
        };
        let mut second = library.synapse(id).unwrap().clone();
        second.add_object();
        library.insert_synapse(second);
        assert_eq!(closed.drop_on(drawing, at).refused, None);
        assert!(closed.feeding().contains(&fixed(closed.second)));
    }

    #[test]
    fn a_piece_pulled_off_the_left_goes_with_its_wire() {
        let mut closed = Closed::new();
        let from = closed.piece_in(1).center();
        let frame = closed.frame();
        closed
            .bench
            .drag(from, frame.left_bottom() + vec2(-20.0, 60.0));
        let left = closed.feeding();
        assert!(!left.contains(&axis_of(closed.stick, 2)));
        assert!(left.contains(&axis_of(closed.stick, 1)));
        assert_eq!(closed.labels()[0].len(), 2);
        assert!(!closed.cortex().open);
    }

    #[test]
    fn the_synapse_in_it_plugs_into_another_from_its_piece_on_the_box() {
        let mut closed = Closed::new();
        let zone = drop_zone(&closed.bench, closed.second);
        let pin = out_pin(&closed.bench, closed.source(), 0);
        let edits = super::super::tests::with_viewer(&mut closed.bench, |viewer, snarl| {
            let piece = graph_view::piece(snarl, pin).unwrap();
            viewer.edits = viewer.drop_piece(snarl, piece, "Synapse", zone);
        });
        assert_eq!(edits.refused, None);
        let (synapse, second) = (closed.synapse, closed.second);
        let goes_on = |wire: &Wire| wire.from == fixed(synapse) && wire.to.node == second;
        assert!(closed.wires().iter().any(goes_on));
        assert_eq!(closed.labels()[1].len(), 2, "to the NeuroNode still, too");
        super::super::tests::plug_kinesis(&mut closed.bench, second);
        closed.bench.frame(Vec::new());
        assert!(!closed.cortex().open);
        assert_eq!(closed.labels()[1].len(), 2, "that Kinesis is not the box's");
    }

    #[test]
    fn something_let_go_beside_the_pieces_opens_it_and_says_so() {
        let mut closed = Closed::new();
        let axis = closed.bench.axis(3);
        let before = closed.wires().to_vec();
        let at = closed.frame().left_bottom() + vec2(30.0, -8.0);
        egui::DragAndDrop::set_payload(&closed.bench.context, axis);
        closed.bench.frame(vec![Event::PointerMoved(at)]);
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        closed.bench.frame(vec![button(true)]);
        let edits = closed.bench.frame(vec![button(false)]);
        assert!(closed.cortex().open && edits.graph_changed);
        assert!(edits.refused.unwrap().contains("Dot is open again"));
        assert_eq!(closed.wires(), before);
    }

    #[test]
    fn a_piece_let_go_where_it_was_taken_opens_nothing() {
        let mut closed = Closed::new();
        let piece = closed.piece_out(0);
        closed
            .bench
            .drag(piece.left_center() + vec2(6.0, 0.0), piece.center());
        assert!(!closed.cortex().open);
    }

    #[test]
    fn the_box_dragged_takes_the_nodes_in_it_along_once_also_with_others_selected() {
        let mut closed = Closed::new();
        let (synapse, second) = (closed.synapse, closed.second);
        for others in [vec![], vec![Source::Node(second), closed.source()]] {
            closed.bench.document.selected.pick(None);
            let goes_along = !others.is_empty();
            for source in others {
                closed.bench.document.selected.add(source);
            }
            let graph = |closed: &Closed| closed.bench.document.vizlet.graph.clone();
            let before = graph(&closed);
            let from = closed.frame().right_top() + vec2(-14.0, 14.0);
            closed.bench.drag(from, from + vec2(50.0, 30.0));
            let after = graph(&closed);
            let moved = |node| {
                let [a, b] = [&before, &after].map(|graph| graph.node(node).unwrap().position);
                vec2(b.x - a.x, b.y - a.y)
            };
            let [a, b] = [&before, &after].map(|g| g.cortexes()[0].closed_position);
            let by = vec2(b.x - a.x, b.y - a.y);
            assert!(by.length() > 20.0, "{by:?}");
            assert!((moved(synapse) - by).length() < 0.01);
            let expected = if goes_along { by } else { Vec2::ZERO };
            assert!((moved(second) - expected).length() < 0.01);
        }
        // The other way round: another node dragged takes the selected box along.
        let at = GraphPosition { x: 300.0, y: 0.0 };
        let graph = &mut closed.bench.document.vizlet.graph;
        graph.move_node(second, at).unwrap();
        closed.bench.frame(Vec::new());
        let before = closed.cortex().closed_position;
        let node = closed.positions();
        let rect = node_rect(
            &closed.bench.context,
            &closed.bench.document,
            Source::Node(second),
        );
        let from = rect.left_top() + vec2(190.0, 18.0);
        closed.bench.drag(from, from + vec2(40.0, 20.0));
        let after = closed.cortex().closed_position;
        let by = vec2(after.x - before.x, after.y - before.y);
        assert!(by.length() > 20.0, "{by:?}");
        let (old, new) = (node[0], closed.positions()[0]);
        assert!((vec2(new.x - old.x, new.y - old.y) - by).length() < 0.01);
    }

    #[test]
    fn a_node_selected_as_its_cortex_closes_gives_way_to_the_box() {
        let mut closed = Closed::new();
        let (source, synapse) = (closed.source(), closed.synapse);
        closed
            .bench
            .document
            .selected
            .pick(Some(Source::Node(synapse)));
        closed.bench.frame(Vec::new());
        assert_eq!(closed.bench.document.selected.all(), [source]);
    }

    #[test]
    fn the_title_counts_the_devices_in_it_that_are_not_there() {
        let mut closed = Closed::new();
        let (stick, second) = (closed.stick, closed.second);
        let at = GraphPosition { x: 0.0, y: 0.0 };
        let library = &closed.bench.library;
        let graph = &mut closed.bench.document.vizlet.graph;
        let other = graph
            .add_cortex("Input", vec![stick, second], at, library)
            .unwrap();
        graph.close_cortex(other, at);
        closed.id = other;
        closed.bench.frame(Vec::new());
        assert_eq!(closed.shown().mark.as_deref(), Some("1 unplugged"));
        assert_eq!(closed.shown().outputs.len(), 2, "both go to the first box");
        assert_eq!(closed.shown().inputs.len(), 0);
    }

    #[test]
    fn the_picture_is_drawn_off_screen_only_while_the_window_has_the_focus() {
        let mut closed = Closed::new();
        let frame = |closed: &mut Closed, focused| {
            let runtime = &mut closed.bench.runtime;
            runtime.library_changed();
            closed
                .bench
                .frame_as(Vec::new(), |input| input.focused = focused);
        };
        assert!(!closed.bench.document.pictures.of.contains_key(&closed.id));
        let without = closed.frame().height();

        let (off_screen, asked) = stand_in();
        closed.bench.document.pictures = CortexPictures::new(Some(off_screen));
        frame(&mut closed, false);
        assert!(asked.next().is_none());
        frame(&mut closed, true);
        let (picture, _, then) = asked.next().expect("it is asked for");
        assert_eq!(
            picture.layers.len(),
            1,
            "the Engram, as the Synapse draws it"
        );
        then(None);
        assert!(closed.bench.document.pictures.take_evaluated() > 0);
        for _ in 0..3 {
            closed.bench.frame(Vec::new());
        }
        assert!(
            asked.next().is_none(),
            "one that failed is not asked for again"
        );
        assert!(
            (closed.frame().height() - without).abs() < 1.0,
            "and takes no room"
        );
        let snarl = &closed.bench.document.snarl;
        assert!(
            snarl
                .node_ids()
                .any(|(_, node)| node.source == closed.source())
        );
    }
}
