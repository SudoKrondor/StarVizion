//! Cortexes on the graph (D75): nodes under one name. An open one is a frame behind its nodes, with a title
//! bar that names it, drags it, closes it and takes it away. It has no settings, and draws nothing in the Vizlet.
//! A closed one is a box (`cortex_box.rs`).

use eframe::egui::{
    self, Color32, CornerRadius, Id, Painter, PointerButton, Rect, Response, RichText, Sense,
    Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2,
};
use egui_snarl::{NodeId as SnarlId, Snarl};
use starvizion_model::{
    Cortex, CortexId, Graph, GraphPosition, Library, NodeId, NodeKind, PartCounts, ValueType,
    free_name,
};

use super::title_bar::{self, Needs};
use super::wires::OverFrame;
use super::{Document, Edits, NameField, Naming, Viewer};
use crate::graph_view::{GraphNode, Kind, NameOf, Nib, Source};
use crate::pieces::NIB_SIZE;
use crate::theme;

/// The mockup's title bar and the words on it. As a node's, they are the same in every theme.
pub(super) const BAR: Color32 = Color32::from_rgb(0x6B, 0x27, 0x47);
pub(super) const TAG: Color32 = Color32::from_rgb(0xFF, 0xC4, 0xDC);
/// The room between the edge of the title bar and its two rows.
const BAR_MARGIN: Vec2 = egui::vec2(8.0, 4.0);
const BAR_HEIGHT: f32 =
    title_bar::NAME_ROW + title_bar::BETWEEN_ROWS + title_bar::BUTTON_ROW + 2.0 * BAR_MARGIN.y;
/// The room between the frame and the nodes in it.
const MARGIN: f32 = 14.0;
const ROUNDING: u8 = 8;
/// How much of its edge's colour the frame is filled with.
const FILLED: f32 = 0.08;

/// Shown on Make Cortex.
pub(super) const MAKE_HINT: &str = "Puts the selected nodes under one name. To select several, Ctrl+click them, \
                                    or drag a box around them with Ctrl held";
const COLLAPSE_HINT: &str = "Closes it to one box, with a piece for each wire that goes in or out. \
                             A double-click on the title bar does it too";
const UNGROUP_HINT: &str = "Takes the frame away. The nodes and their wires stay";
const TOO_FEW: &str =
    "select two or more nodes first: Ctrl+click them, or drag a box around them with Ctrl held";
const NOT_NESTED: &str = "a Cortex cannot be in another Cortex";
const NOT_THE_VIZLET: &str =
    "the Vizlet node stays outside a Cortex: Ctrl+click it to leave it out";

impl Document {
    /// How many nodes Make Cortex would put under one name.
    pub(super) fn picked_for_cortex(&self) -> usize {
        self.selected_nodes().len()
    }

    /// Puts the selected nodes in a new Cortex, selects it and opens its name for typing.
    pub(super) fn make_cortex(&mut self, library: &Library) -> Edits {
        let selected = self.selected.all();
        if selected
            .iter()
            .any(|source| matches!(source, Source::Cortex(_)))
        {
            return Edits::refused(NOT_NESTED.to_owned());
        }
        let nodes = self.selected_nodes();
        if nodes.len() < 2 {
            return Edits::refused(TOO_FEW.to_owned());
        }
        if selected.contains(&Source::Vizlet) {
            return Edits::refused(NOT_THE_VIZLET.to_owned());
        }
        let graph = &mut self.vizlet.graph;
        let name = free_cortex_name("New Cortex", graph);
        let corner = top_left(
            nodes
                .iter()
                .filter_map(|&node| Some(graph.node(node)?.position)),
        );
        let id = match graph.add_cortex(&name, nodes, corner, library) {
            Ok(id) => id,
            Err(error) => return Edits::refused(error.to_string()),
        };
        self.selected.pick(Some(Source::Cortex(id)));
        self.naming = Some(Naming {
            field: NameField::Title(Source::Cortex(id)),
            of: NameOf::Cortex(id),
            text: name.clone(),
            before: name,
            focused: false,
        });
        Edits {
            graph_changed: true,
            ..Edits::default()
        }
    }

    /// Gives a Cortex the name `typed`; a blank one renames nothing.
    pub(super) fn rename_cortex(&mut self, id: CortexId, typed: &str) -> Edits {
        let name = typed.trim();
        Edits {
            graph_changed: !name.is_empty() && self.vizlet.graph.rename_cortex(id, name),
            ..Edits::default()
        }
    }
}

/// `base`, numbered if a Cortex of `graph` has that name.
pub(super) fn free_cortex_name(base: &str, graph: &Graph) -> String {
    let names = graph.cortexes().iter().map(|cortex| cortex.name.clone());
    free_name(base, &names.collect::<Vec<_>>())
}

/// Where `cortex` is on `graph`: its box, or the top left corner around its nodes while it is open.
pub(super) fn corner(graph: &Graph, cortex: &Cortex) -> GraphPosition {
    if !cortex.open {
        return cortex.closed_position;
    }
    let nodes = cortex.members().iter().filter_map(|&id| graph.node(id));
    top_left(nodes.map(|node| node.position))
}

/// The top left corner around `places`.
fn top_left(places: impl Iterator<Item = GraphPosition>) -> GraphPosition {
    places
        .reduce(|a, b| GraphPosition {
            x: a.x.min(b.x),
            y: a.y.min(b.y),
        })
        .unwrap_or_default()
}

impl Viewer<'_> {
    /// Draws the frame of the open Cortex that `node`, about to be drawn, is in or lies on, if it was not drawn
    /// yet. So a frame is behind every node on it, and over whatever is behind those.
    pub(super) fn frame_under(&mut self, node: SnarlId, snarl: &Snarl<GraphNode>) {
        let its_own = match snarl[node].source {
            Source::Node(id) => self.graph.cortex_of(id).map(Cortex::id),
            Source::Vizlet | Source::Cortex(_) => None,
        };
        let Some(id) = its_own.or_else(|| self.on_frames.get(&node).copied()) else {
            return;
        };
        if self.stack.frame(id).is_some() {
            return;
        }
        let Some(cortex) = self.graph.cortex(id).filter(|cortex| cortex.open).cloned() else {
            return;
        };
        let (Some(frame), Some(canvas)) = (self.frame_around(&cortex), self.canvas.clone()) else {
            return;
        };
        self.nodes = self.nodes.union(frame);
        self.cortex_frame(&canvas.painter, &canvas.style, &cortex, frame);
        let ends = self.wire_starts.iter().map(|start| start.at);
        let ends = ends.chain(self.wire_ends.values().copied());
        let hidden = ends.filter(|&end| frame.contains(end)).collect();
        self.over_frames
            .push(OverFrame::new(&canvas.painter, frame, hidden));
        self.stack.push_frame(id, frame);
    }

    /// The frame around the nodes of `cortex`, as large as they were drawn last; `None` before that.
    fn frame_around(&self, cortex: &Cortex) -> Option<Rect> {
        let around = |&node: &NodeId| {
            let at = self.graph.node(node)?.position;
            let frame = self.frames.get(&Source::Node(node))?;
            Some(frame.translate(pos2(at.x, at.y).to_vec2()))
        };
        let nodes = (cortex.members().iter())
            .filter_map(around)
            .reduce(Rect::union)?;
        let mut frame = nodes.expand(MARGIN);
        frame.min.y -= BAR_HEIGHT;
        let title = self.titles.get(&Source::Cortex(cortex.id()));
        let needed = title.map_or(0.0, |needs| needs.least);
        frame.max.x = frame.max.x.max(frame.min.x + needed);
        Some(frame)
    }

    fn cortex_frame(
        &mut self,
        painter: &Painter,
        style: &egui::Style,
        cortex: &Cortex,
        frame: Rect,
    ) {
        let source = Source::Cortex(cortex.id());
        let edge = theme::palette(painter.ctx()).cortex;
        let bar = frame.with_max_y(frame.min.y + BAR_HEIGHT);
        // WHY: solid, as a node is, so what the frame lies over does not show through it.
        let canvas = theme::palette(painter.ctx()).canvas;
        let canvas = canvas.unwrap_or(style.visuals.extreme_bg_color);
        let fill = canvas.blend(edge.gamma_multiply(FILLED));
        painter.rect_filled(frame, ROUNDING, fill);
        let top = CornerRadius {
            sw: 0,
            se: 0,
            ..CornerRadius::same(ROUNDING)
        };
        painter.rect_filled(bar, top, BAR);
        let line = Stroke::new(1.5, edge);
        painter.rect_stroke(frame, ROUNDING, line, StrokeKind::Inside);
        self.outline_selected(painter, source, frame);
        let id = Id::unique(("cortex", self.drawn_in, cortex.id()));
        // WHY: made here and not by a node, so what is on it lies under the nodes on the frame.
        let builder = UiBuilder::new()
            .layer_id(painter.layer_id())
            .max_rect(bar.shrink2(BAR_MARGIN))
            .style(style.clone());
        let mut ui = Ui::new(painter.ctx().clone(), id, builder);
        ui.set_clip_rect(painter.clip_rect());
        let on_hidden = self.click_on_hidden(&ui, id, frame);
        let on_bar = ui.interact(bar, id.with("bar"), Sense::click_and_drag());
        if on_bar.dragged_by(PointerButton::Primary) && on_bar.drag_delta() != Vec2::ZERO {
            self.cortex_dragged = Some((source, on_bar.drag_delta()));
        }
        self.cortex_menu(&on_bar, source);
        let (on_name, closes) = self.cortex_title(&mut ui, cortex);
        if closes || on_bar.double_clicked() {
            self.close_cortex(&ui, cortex, frame);
        }
        if self.click.is_some() && (on_bar.clicked() || on_name || on_hidden) {
            self.clicked = Some(source);
        }
    }

    /// Takes the mouse from the nodes that `frame` lies over, where it does. The rest of the frame is as the empty
    /// graph. Returns whether it was clicked there.
    fn click_on_hidden(&self, ui: &Ui, id: Id, frame: Rect) -> bool {
        let mut clicked = false;
        for (node, rect) in self.stack.nodes() {
            // WHY: a node's nibs stick out of it.
            let hidden = rect.expand(NIB_SIZE).intersect(frame);
            if hidden.is_positive() {
                let taken = ui.interact(hidden, id.with(("over", node)), Sense::click_and_drag());
                clicked |= taken.clicked();
            }
        }
        clicked
    }

    /// The menu of the open Cortex `source`, for a right-click on `response`.
    fn cortex_menu(&mut self, response: &Response, source: Source) {
        if self.has_menu(Kind::Cortex) {
            response.context_menu(|ui| self.menu(ui, source));
        }
    }

    /// The name and the tag, and under them Collapse and Ungroup. Returns whether the name was clicked, and whether
    /// Collapse was.
    fn cortex_title(&mut self, ui: &mut Ui, cortex: &Cortex) -> (bool, bool) {
        let source = Source::Cortex(cortex.id());
        let (clicked, closes, width) = title_bar::rows(ui, |ui| {
            let clicked =
                title_bar::row(ui, title_bar::NAME_ROW, |ui| self.cortex_name(ui, cortex));
            let closes = title_bar::row(ui, title_bar::BUTTON_ROW, |ui| {
                self.cortex_buttons(ui, cortex.id())
            });
            (clicked, closes, ui.min_rect().width())
        });
        self.title_needs(ui, source, Needs::fixed(width + 2.0 * BAR_MARGIN.x));
        (clicked, closes)
    }

    fn cortex_name(&mut self, ui: &mut Ui, cortex: &Cortex) -> bool {
        let source = Source::Cortex(cortex.id());
        let field = NameField::Title(source);
        let mut clicked = false;
        if self.naming_at(field) {
            self.type_title(ui, field, super::TITLE_FIELD_WIDTH);
        } else {
            let text = RichText::new(&cortex.name).strong().color(Color32::WHITE);
            let name = ui
                .add(egui::Label::new(text).sense(Sense::click()).extend())
                .on_hover_text("Double-click to rename");
            // WHY: the name takes the clicks on it, so the bar's own menu does not open there.
            self.cortex_menu(&name, source);
            clicked = name.clicked();
            if name.double_clicked() {
                self.start_naming(field, NameOf::Cortex(cortex.id()));
            }
        }
        ui.add_space(super::KIND_GAP);
        ui.label(super::tag_text("CORTEX", TAG, ui));
        clicked
    }

    fn cortex_buttons(&mut self, ui: &mut Ui, cortex: CortexId) -> bool {
        let collapse = ui.small_button("Collapse").on_hover_text(COLLAPSE_HINT);
        let ungroup = ui.small_button("Ungroup").on_hover_text(UNGROUP_HINT);
        if title_bar::held(&ungroup).clicked() {
            self.edits.graph_changed |= self.graph.ungroup(cortex);
        }
        title_bar::held(&collapse).clicked()
    }
}

/// The nodes of one kind in a Cortex.
pub(super) struct Part {
    /// What one of them is called, and several.
    pub(super) one: &'static str,
    pub(super) several: &'static str,
    /// The piece that stands for them.
    pub(super) nib: Nib,
    pub(super) names: Vec<String>,
}

/// What the nodes of each kind that can be in a Cortex are called, one and several, and the piece that stands for them.
const KINDS: [(&str, &str, Nib); 6] = [
    ("Device", "Devices", Nib::Value(ValueType::Number)),
    ("Plugin", "Plugins", Nib::Plugin),
    ("Engram", "Engrams", Nib::Engram),
    ("Kinesis", "Kineses", Nib::Kinesis),
    ("Glia", "Glias", Nib::Glia),
    ("Synapse", "Synapses", Nib::Drawing),
];

/// Each kind there is any of among `counts`: its piece, how many, and what they are called.
pub fn counted(counts: PartCounts) -> impl Iterator<Item = (Nib, usize, &'static str)> {
    let PartCounts {
        devices,
        plugins,
        engrams,
        kineses,
        glias,
        synapses,
    } = counts;
    let counts = [devices, plugins, engrams, kineses, glias, synapses];
    let all = KINDS.into_iter().zip(counts);
    all.filter(|&(_, count)| count > 0)
        .map(|((one, several, nib), count)| (nib, count, if count == 1 { one } else { several }))
}

/// What is in `cortex`, a part for each kind of node there.
pub(super) fn parts(graph: &Graph, cortex: &Cortex, library: &Library) -> Vec<Part> {
    let names_of = |one: &str| {
        let nodes = cortex.members().iter().filter_map(|&id| graph.node(id));
        nodes
            .filter(|node| kind_of(&node.kind) == one)
            .map(|node| graph.label(node.id, library))
            .collect()
    };
    let parts = KINDS.map(|(one, several, nib)| Part {
        one,
        several,
        nib,
        names: names_of(one),
    });
    (parts.into_iter())
        .filter(|part| !part.names.is_empty())
        .collect()
}

fn kind_of(kind: &NodeKind) -> &'static str {
    match kind {
        NodeKind::Device(_) => "Device",
        NodeKind::Plugin(_) => "Plugin",
        NodeKind::Engram(_) => "Engram",
        NodeKind::Kinesis(_) => "Kinesis",
        NodeKind::Glia(_) => "Glia",
        NodeKind::Synapse(_) => "Synapse",
    }
}

#[cfg(test)]
pub(super) mod tests {
    use eframe::egui::{Event, Key, vec2};
    use starvizion_model::GraphSize;

    use super::super::tests::{Bench, bench_nodes};
    use super::*;

    /// A bench with its Synapse and its Engram in a Cortex, the name typed as "Dot".
    pub(in crate::graph_editor) fn with_cortex() -> (Bench, CortexId, [NodeId; 4]) {
        let mut bench = Bench::new();
        let nodes = bench_nodes(&bench);
        for node in &nodes[..2] {
            bench.document.selected.add(Source::Node(*node));
        }
        assert_eq!(bench.document.picked_for_cortex(), 2);
        let edits = bench.document.make_cortex(&bench.library);
        assert!(edits.graph_changed && edits.refused.is_none());
        let id = bench.document.vizlet.graph.cortexes()[0].id();
        bench.frame(Vec::new());
        bench.frame(vec![Event::Text("Dot".to_owned())]);
        let edits = bench.press(Key::Enter);
        for (of, typed) in edits.renamed {
            assert_eq!(of, NameOf::Cortex(id));
            assert!(bench.document.rename_cortex(id, &typed).graph_changed);
        }
        bench.frame(Vec::new());
        bench.frame(Vec::new());
        (bench, id, nodes)
    }

    fn cortex(bench: &Bench, id: CortexId) -> &Cortex {
        bench.document.vizlet.graph.cortex(id).unwrap()
    }

    /// The title bar of the Cortex `id`, on screen.
    pub(in crate::graph_editor) fn bar(bench: &Bench, id: CortexId) -> Rect {
        let vizlet = bench.document.vizlet.id();
        let of_frame = Id::unique(("cortex", super::super::DrawnIn::Graph(vizlet), id));
        let bar = bench.context.read_response(of_frame.with("bar"));
        bench.document.view.to_screen() * bar.expect("the frame is drawn").rect
    }

    fn position(bench: &Bench, node: NodeId) -> GraphPosition {
        bench.document.vizlet.graph.node(node).unwrap().position
    }

    #[test]
    fn make_cortex_names_the_selected_nodes_and_selects_the_cortex() {
        let (bench, id, [first, engram, ..]) = with_cortex();
        assert_eq!(cortex(&bench, id).name, "Dot");
        assert_eq!(cortex(&bench, id).members(), [first, engram]);
        assert_eq!(bench.document.selected.all(), [Source::Cortex(id)]);
        let graph = &bench.document.vizlet.graph;
        let parts = parts(graph, cortex(&bench, id), &bench.library);
        let kinds: Vec<&str> = parts.iter().map(|part| part.several).collect();
        assert_eq!(kinds, ["Engrams", "Synapses"]);
    }

    #[test]
    fn make_cortex_says_why_it_makes_none() {
        let (mut bench, id, [first, _, glia, second]) = with_cortex();
        let node = Source::Node;
        for (picked, why) in [
            (vec![], TOO_FEW),
            (vec![node(second)], TOO_FEW),
            (vec![node(second), Source::Vizlet], TOO_FEW),
            (vec![node(second), Source::Cortex(id)], NOT_NESTED),
            (
                vec![node(second), node(first)],
                "already in the Cortex \"Dot\"",
            ),
            (
                vec![node(second), node(glia), Source::Vizlet],
                NOT_THE_VIZLET,
            ),
        ] {
            bench.document.selected.pick(None);
            for source in picked {
                bench.document.selected.add(source);
            }
            let edits = bench.document.make_cortex(&bench.library);
            assert!(!edits.graph_changed);
            let refused = edits.refused.unwrap();
            assert!(refused.contains(why), "{refused}");
        }
        assert_eq!(bench.document.vizlet.graph.cortexes().len(), 1);
    }

    #[test]
    fn the_frame_is_around_its_nodes_and_follows_one_that_grows() {
        let (mut bench, id, [first, engram, ..]) = with_cortex();
        let around = |bench: &Bench| {
            let of = |node| {
                super::super::tests::node_rect(&bench.context, &bench.document, Source::Node(node))
            };
            of(first).union(of(engram))
        };
        let (nodes, before) = (around(&bench), bar(&bench, id));
        assert!(before.left() < nodes.left() && before.right() > nodes.right());
        assert!(before.bottom() < nodes.top());

        let wide = GraphSize {
            width: Some(1500.0),
            ..GraphSize::default()
        };
        let graph = &mut bench.document.vizlet.graph;
        graph.resize_node(engram, wide).unwrap();
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
        assert!(bar(&bench, id).right() > around(&bench).right());
        assert!(bar(&bench, id).right() > before.right());
    }

    #[test]
    fn dragging_the_title_bar_moves_the_nodes_in_it_and_no_other() {
        let (mut bench, id, [first, engram, glia, _]) = with_cortex();
        let nodes = [first, engram, glia];
        let before = nodes.map(|node| position(&bench, node));
        let from = bar(&bench, id).right_center() - vec2(6.0, 0.0);
        bench.drag(from, from + vec2(60.0, 30.0));
        let moved: Vec<Vec2> = (nodes.iter().zip(before))
            .map(|(&node, before)| {
                let now = position(&bench, node);
                vec2(now.x - before.x, now.y - before.y)
            })
            .collect();
        assert!(moved[0].x > 40.0 && moved[0].y > 15.0, "{moved:?}");
        assert!((moved[0] - moved[1]).length() < 0.01, "{moved:?}");
        assert_eq!(moved[2], Vec2::ZERO);
    }

    #[test]
    fn a_click_on_the_title_bar_selects_the_cortex_and_delete_takes_its_nodes() {
        let (mut bench, id, [first, engram, glia, second]) = with_cortex();
        bench.document.selected.pick(None);
        bench.click_screen(bar(&bench, id).right_center() - vec2(6.0, 0.0));
        assert_eq!(bench.document.selected.last(), Some(Source::Cortex(id)));
        assert!(bench.press(Key::Delete).graph_changed);
        let graph = &bench.document.vizlet.graph;
        assert!(graph.node(first).is_none() && graph.node(engram).is_none());
        assert!(graph.node(glia).is_some() && graph.node(second).is_some());
        assert_eq!(graph.cortexes(), []);
        assert_eq!(bench.document.selected.last(), None);
    }

    #[test]
    fn a_double_click_on_the_name_opens_it_for_typing_and_a_blank_name_is_not_taken() {
        let (mut bench, id, _) = with_cortex();
        let name = bar(&bench, id).left_top() + vec2(14.0, 14.0);
        bench.click_screen(name);
        bench.click_screen(name);
        let naming = bench.document.naming.as_ref().expect("it is open");
        assert_eq!(naming.of, NameOf::Cortex(id));
        assert!(!bench.document.rename_cortex(id, "  ").graph_changed);
        assert_eq!(cortex(&bench, id).name, "Dot");
    }
}
