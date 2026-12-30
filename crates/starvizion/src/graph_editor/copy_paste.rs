//! Copy and Paste (Refactor 34c, 42b), within a Vizlet and to another: one Cortex (D75), or nodes (`loose_nodes.rs`, D97).
//!
//! Of a Cortex only what is in it is copied. Where a Signal came in from outside, the copy keeps an empty place that takes
//! another; an Engram, a Kinesis, a Glia or a plugin outside stays behind. What is copied is kept here, not on the
//! system's clipboard, and is forgotten when StarVizion closes.

use eframe::egui::{self, Event, Ui, text_selection::LabelSelectionState};
use starvizion_model::{
    CortexId, Graph, GraphPosition, Library, NodeId, PinType, Vizlet, WayIn, WholeCortex,
};

use super::duplicate::{Originals, can_duplicate, free_step, keep_the_last};
use super::loose_nodes::LooseNodes;
use super::{Document, DrawnIn, Edits, Viewer, cortex};
use crate::graph_view::Source;
use crate::signal_table::SignalTable;

const COPY_CORTEX_HELP: &str =
    "Copies the Cortex with what is in it, to be pasted here or in another Vizlet";
const COPY_HELP: &str = "Copies the node, with the others selected if it is one of them, \
                         to be pasted here or in another Vizlet";
const PASTE_HELP: &str = "Puts what was copied here";
const NOTHING_COPIED: &str = "Copy something first: right-click a node or the title bar of a Cortex, \
                              or select it and press Ctrl+C";
const CORTEX_ALONE: &str = "a Cortex is copied by itself: select only that Cortex, or only nodes";
const NOT_THESE: &str = "a device, a NeuroNode and the Vizlet cannot be copied by themselves";

/// What was taken with Copy, as it was then.
pub(super) struct Copied {
    what: What,
    /// What stays behind, by name, besides the Signals a Cortex keeps an empty place for.
    left: Vec<String>,
    /// What the system's clipboard was given with it.
    text: String,
}

enum What {
    Cortex(Box<WholeCortex>),
    Nodes(Box<LooseNodes>),
}

impl Copied {
    fn cortex(graph: &Graph, id: CortexId, library: &Library) -> Option<Copied> {
        let whole = graph.whole_cortex(id, library)?;
        Some(Copied {
            left: left_behind(graph, id, library),
            text: format!("StarVizion Cortex: {}", whole.cortex().name),
            what: What::Cortex(Box::new(whole)),
        })
    }

    fn nodes(vizlet: &Vizlet, nodes: &[NodeId], library: &Library) -> Copied {
        let names = nodes.iter().map(|&node| vizlet.graph.label(node, library));
        let names: Vec<String> = names.collect();
        let nodes = LooseNodes::of(vizlet, nodes, library);
        Copied {
            left: nodes.left_behind(&vizlet.graph, library),
            text: format!("StarVizion nodes: {}", names.join(", ")),
            what: What::Nodes(Box::new(nodes)),
        }
    }

    /// What to say about what stayed behind, once it is pasted; `None` if nothing did.
    fn without(&self) -> Option<String> {
        if self.left.is_empty() {
            return None;
        }
        let left = self.left.join(", ");
        Some(match &self.what {
            What::Cortex(whole) => format!(
                "{} is pasted without what was plugged into it from outside: {left}",
                whole.cortex().name
            ),
            What::Nodes(_) => format!("pasted without what was plugged in and not copied: {left}"),
        })
    }
}

/// The names of the nodes outside the Cortex `id` that go into it and leave no empty place for a Signal.
pub fn left_behind(graph: &Graph, id: CortexId, library: &Library) -> Vec<String> {
    let mut left = Vec::new();
    let Some(cortex) = graph.cortex(id) else {
        return left;
    };
    for way in graph.ways_in(cortex, library) {
        let WayIn::Wire(wire) = way else {
            continue;
        };
        if matches!(graph.output_type(wire.from, library), Ok(PinType::Value(_))) {
            continue;
        }
        let name = graph.label(wire.from.node, library);
        if !left.contains(&name) {
            left.push(name);
        }
    }
    left
}

impl Document {
    /// Copies what is selected if Ctrl+C was pressed, or what a menu asked for, into `copied`. `takes_keys` says
    /// whether a key pressed is for this graph.
    pub(super) fn copy_asked(
        &self,
        ui: &Ui,
        library: &Library,
        (asked, takes_keys): (Option<Source>, bool),
        copied: &mut Option<Copied>,
    ) -> Edits {
        let selected = self.selected.all();
        let sources = match asked {
            Some(source @ Source::Cortex(_)) => vec![source],
            Some(source) if !selected.contains(&source) => vec![source],
            None if !(takes_keys && copy_pressed(ui)) => return Edits::default(),
            _ => selected,
        };
        if sources.is_empty() {
            return Edits::default();
        }
        let (taken, edits) = match self.taken(&sources, library) {
            Ok(taken) => taken,
            Err(reason) => return Edits::refused(reason.to_owned()),
        };
        // WHY: Ctrl+V comes to StarVizion only while there is text on the clipboard. It also tells whether
        // something else was copied since.
        ui.ctx().copy_text(taken.text.clone());
        *copied = Some(taken);
        edits
    }

    /// `sources` as Copy takes them, and what to say about it, or why they cannot be copied.
    fn taken(
        &self,
        sources: &[Source],
        library: &Library,
    ) -> Result<(Copied, Edits), &'static str> {
        let graph = &self.vizlet.graph;
        let mut nodes = Vec::new();
        for source in sources {
            match *source {
                Source::Cortex(id) if sources.len() == 1 => {
                    let taken = Copied::cortex(graph, id, library).ok_or(NOT_THESE)?;
                    return Ok((taken, Edits::default()));
                }
                Source::Cortex(_) => return Err(CORTEX_ALONE),
                Source::Node(node) => nodes.push(node),
                Source::Vizlet => {}
            }
        }
        let (nodes, others): (Vec<NodeId>, Vec<NodeId>) = (nodes.into_iter())
            .partition(|&id| graph.node(id).is_some_and(|node| can_duplicate(&node.kind)));
        if nodes.is_empty() {
            return Err(NOT_THESE);
        }
        let feeds = |device: NodeId| {
            let mut wires = graph.wires().iter();
            wires.any(|wire| wire.from.node == device && nodes.contains(&wire.to.node))
        };
        let mut devices = others.iter().filter(|&&node| graph.device(node).is_some());
        let idle = devices.find(|&&device| !feeds(device));
        let hint = idle.map(|&device| {
            format!(
                "{} is not copied: a device comes along with the nodes its Signals go into",
                graph.label(device, library)
            )
        });
        let edits = Edits {
            hint,
            ..Edits::default()
        };
        Ok((Copied::nodes(&self.vizlet, &nodes, library), edits))
    }

    /// Pastes `copied` where the graph's menu asked for it, or in the middle of the view if Ctrl+V was pressed.
    /// `table` has the devices StarVizion knows.
    pub(super) fn paste_asked(
        &mut self,
        ui: &Ui,
        (library, table): (&mut Library, &SignalTable),
        (asked, takes_keys): (Option<GraphPosition>, bool),
        copied: Option<&Copied>,
    ) -> Edits {
        let Some(copied) = copied else {
            return Edits::default();
        };
        let is_ours = |event: &Event| matches!(event, Event::Paste(text) if *text == copied.text);
        let pressed = takes_keys && ui.input(|input| input.events.iter().any(is_ours));
        let at = match asked {
            Some(at) => at,
            None if pressed => self.middle(),
            None => return Edits::default(),
        };
        ui.ctx().request_repaint();
        let mut edits = match &copied.what {
            What::Cortex(whole) => self.add_whole(whole, at, library),
            What::Nodes(nodes) => {
                let (edits, copies) = nodes.put(&mut self.vizlet, at, (library, table));
                self.select_all(copies.into_iter().map(Source::Node));
                edits
            }
        };
        let hints = [copied.without(), edits.hint.take()];
        let hints: Vec<String> = hints.into_iter().flatten().collect();
        edits.hint = (!hints.is_empty()).then(|| hints.join(". "));
        edits
    }

    /// Puts a copy of `whole` on this graph, closed, with its box at `at` or just beside it, and selects it.
    pub(super) fn add_whole(
        &mut self,
        whole: &WholeCortex,
        at: GraphPosition,
        library: &mut Library,
    ) -> Edits {
        let graph = &mut self.vizlet.graph;
        let by = free_step(graph, &[at], 0.0);
        let at = GraphPosition {
            x: at.x + by,
            y: at.y + by,
        };
        let from = cortex::corner(whole.graph(), whole.cortex());
        let place = |node: GraphPosition| GraphPosition {
            x: node.x + at.x - from.x,
            y: node.y + at.y - from.y,
        };
        let originals = Originals::of(whole.graph(), whole.cortex().members(), whole.parts());
        let mut copies = originals.copy_to(graph, place, library);
        let made = copies.put_in_cortex(graph, (whole.cortex(), at), library);
        self.select_all(made.map(Source::Cortex));
        let mut edits = copies.edits;
        keep_the_last(&mut edits.items);
        edits
    }
}

/// Whether Ctrl+C was pressed, and not to copy words selected in a label.
fn copy_pressed(ui: &Ui) -> bool {
    let pressed = ui.input(|input| {
        input
            .events
            .iter()
            .any(|event| matches!(event, Event::Copy))
    });
    pressed && !(ui.ctx().plugin::<LabelSelectionState>().lock()).has_selection()
}

impl Viewer<'_> {
    /// Copy, in the menu of the node or the Cortex `source`.
    pub(super) fn copy_in_menu(&mut self, ui: &mut Ui, source: Source) {
        let copy = egui::Button::new("Copy").shortcut_text("Ctrl+C");
        let help = match source {
            Source::Cortex(_) => COPY_CORTEX_HELP,
            _ => COPY_HELP,
        };
        if ui.add(copy).on_hover_text(help).clicked() {
            self.edits.copy = Some(source);
            ui.close();
        }
    }

    /// Whether a right-click on the empty graph opens a menu.
    pub(super) fn has_paste_menu(&self) -> bool {
        matches!(self.drawn_in, DrawnIn::Graph(_))
    }

    /// That menu, opened at `at`.
    pub(super) fn paste_menu(&mut self, ui: &mut Ui, at: GraphPosition) {
        let paste = egui::Button::new("Paste").shortcut_text("Ctrl+V");
        let paste = ui.add_enabled(self.can_paste, paste);
        let paste = (paste.on_hover_text(PASTE_HELP)).on_disabled_hover_text(NOTHING_COPIED);
        if paste.clicked() {
            self.edits.paste = Some(at);
            ui.close();
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::num::NonZeroU16;

    use eframe::egui::{Key, Modifiers, OutputCommand, PointerButton, Pos2, pos2, vec2};
    use starvizion_model::{
        DeviceIdentity, DeviceNode, Endpoint, NodeId, NodeKind, Part, Port, SignalKind, VizletId,
        WindowPosition,
    };

    use super::super::cortex_box::tests::Closed;
    use super::super::tests::{Bench, axis_of, synapse};
    use super::super::{NewNode, new_vizlet};
    use super::*;

    const TEXT: &str = "StarVizion Cortex: Dot";

    /// The closed Cortex "Dot" with its Kinesis in it too, and only its two Signals outside.
    fn with_its_kinesis() -> Closed {
        let mut closed = Closed::new();
        let graph = &mut closed.bench.document.vizlet.graph;
        let mut members = graph.cortex(closed.id).unwrap().members().to_vec();
        let kinesis = graph.kinesis_on(closed.synapse).unwrap();
        // WHY: the bench puts it far away, and the open frame goes around all of them.
        let beside = graph.node(closed.synapse).unwrap().position;
        graph.move_node(kinesis, beside).unwrap();
        members.push(kinesis);
        let at = graph.cortex(closed.id).unwrap().closed_position;
        graph.ungroup(closed.id);
        closed.id = graph
            .add_cortex("Dot", members, at, &closed.bench.library)
            .unwrap();
        graph.close_cortex(closed.id, at);
        closed.bench.document.selected.pick(None);
        closed.bench.frame(Vec::new());
        closed
    }

    impl Bench {
        /// Ctrl+C with `sources` selected. Returns what was said, and what the system's clipboard got.
        pub(in crate::graph_editor) fn ctrl_c(
            &mut self,
            sources: &[Source],
        ) -> (Option<String>, Option<String>) {
            self.document.selected.pick(None);
            self.document.select_all(sources.iter().copied());
            let (edits, output) = self.frame_as(vec![Event::Copy], |_| {});
            assert!(!edits.graph_changed);
            let commands = output.platform_output.commands.into_iter();
            let mut texts = commands.filter_map(|command| match command {
                OutputCommand::CopyText(text) => Some(text),
                _ => None,
            });
            (edits.refused, texts.next())
        }

        pub(in crate::graph_editor) fn ctrl_v(&mut self, text: &str) -> Edits {
            let edits = self.frame(vec![Event::Paste(text.to_owned())]);
            self.frame(Vec::new());
            edits
        }

        /// Shows a new, empty Vizlet. Returns the one shown before.
        pub(in crate::graph_editor) fn other_vizlet(&mut self) -> VizletId {
            let other = new_vizlet(&self.library, WindowPosition::default());
            self.library.insert_vizlet(other.clone());
            let before = self.document.vizlet.clone();
            self.library.insert_vizlet(before.clone());
            self.document = Document::new(other, None, None);
            for _ in 0..3 {
                self.frame(Vec::new());
            }
            before.id()
        }

        /// The Cortex selected, alone.
        fn picked(&self) -> CortexId {
            let [Source::Cortex(id)] = self.document.selected.all()[..] else {
                panic!("not one Cortex: {:?}", self.document.selected);
            };
            id
        }

        fn parts_of(&self, graph: &Graph, id: CortexId) -> Vec<Option<Part>> {
            let members = graph.cortex(id).unwrap().members().iter();
            members
                .map(|&node| self.library.part(&graph.node(node).unwrap().kind))
                .collect()
        }

        /// A click with the secondary button at `at`, on screen, and the words that show then.
        pub(in crate::graph_editor) fn right_click(&mut self, at: Pos2) -> Vec<(String, Pos2)> {
            self.frame(vec![Event::PointerMoved(at)]);
            for pressed in [true, false] {
                self.frame(vec![Event::PointerButton {
                    pos: at,
                    button: PointerButton::Secondary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }]);
            }
            self.frame(Vec::new());
            let (_, output) = self.frame_as(Vec::new(), |_| {});
            let shapes = output.shapes.iter().map(|clipped| &clipped.shape);
            let texts = shapes.filter_map(|shape| match shape {
                egui::Shape::Text(text) => {
                    let at = shape.visual_bounding_rect().center();
                    Some((text.galley.text().to_owned(), at))
                }
                _ => None,
            });
            texts.collect()
        }
    }

    pub(in crate::graph_editor) fn find(texts: &[(String, Pos2)], word: &str) -> Option<Pos2> {
        let mut texts = texts.iter();
        texts
            .find(|(text, _)| text.contains(word))
            .map(|found| found.1)
    }

    impl Document {
        /// The right end of the title bar of `node`, where a Synapse's drawing comes out, in graph space.
        fn titles_place(&self, node: NodeId) -> Pos2 {
            let at = self.vizlet.graph.node(node).unwrap().position;
            let frame = self.frames[&Source::Node(node)];
            pos2(at.x + frame.right(), at.y + 12.0)
        }
    }

    #[test]
    fn a_right_click_on_a_pin_takes_its_wires_off_and_opens_no_menu() {
        let mut closed = with_its_kinesis();
        let id = closed.id;
        closed.bench.document.vizlet.graph.open_cortex(id);
        for _ in 0..3 {
            closed.bench.frame(Vec::new());
        }
        let synapse = closed.synapse;
        let drawn = |closed: &Closed| {
            let mut drawings = closed.bench.graph().drawings(closed.neuronode);
            drawings.any(|end| end.node == synapse)
        };
        assert!(drawn(&closed));
        let document = &closed.bench.document;
        let bar = document.titles_place(synapse);
        let nibs = document.nibs.iter().map(|nib| nib.center());
        let nib = nibs
            .min_by(|a, b| a.distance(bar).total_cmp(&b.distance(bar)))
            .unwrap();
        let at = document.view.to_screen() * nib;
        let texts = closed.bench.right_click(at);
        assert!(!drawn(&closed), "its wire is off");
        for word in ["Paste", "Duplicate"] {
            assert_eq!(find(&texts, word), None, "no menu");
        }
    }

    #[test]
    fn a_copy_in_another_vizlet_is_its_own_and_has_an_empty_place_for_each_signal() {
        let mut closed = with_its_kinesis();
        let source = closed.source();
        let labels = closed.labels().map(|side| side.join("; "));
        let (said, text) = closed.bench.ctrl_c(&[source]);
        assert_eq!((said, text.as_deref()), (None, Some(TEXT)));
        let first = closed.id;
        let vizlet = closed.bench.other_vizlet();
        let edits = closed.bench.ctrl_v(TEXT);
        assert!(edits.graph_changed && edits.refused.is_none() && edits.hint.is_none());

        closed.id = closed.bench.picked();
        let cortex = closed.cortex();
        assert_eq!((cortex.name.as_str(), cortex.open), ("Dot", false));
        let device = |node: &starvizion_model::Node| matches!(node.kind, NodeKind::Device(_));
        assert!(!closed.bench.graph().nodes().iter().any(device));
        assert_eq!(closed.labels().map(|side| side.join("; ")), labels);
        assert!(closed.shown().inputs.iter().all(|pin| pin.socket));
        let view = closed.shown().cortex.as_ref().unwrap();
        assert!(view.out[0].ends_with("is plugged in nowhere yet"));

        let bench = &mut closed.bench;
        let original = bench.library.vizlet(vizlet).unwrap().graph.clone();
        let before = bench.parts_of(&original, first);
        for part in bench
            .parts_of(bench.graph(), closed.id)
            .into_iter()
            .flatten()
        {
            assert!(!before.contains(&Some(part.clone())), "an id of its own");
            match part {
                Part::Synapse(mut synapse) => {
                    synapse.slots.set_formula("PositionX", Some("1"));
                    bench.library.insert_synapse(synapse);
                }
                Part::Engram(mut engram) => {
                    engram.name = "Changed".to_owned();
                    bench.library.insert_engram(engram);
                }
                Part::Kinesis(mut kinesis) => {
                    kinesis.rotation = 45.0;
                    bench.library.insert_kinesis(kinesis);
                }
                _ => panic!("not in it"),
            }
        }
        assert_eq!(bench.parts_of(&original, first), before);
        assert_eq!(bench.library.vizlet(vizlet).unwrap().graph, original);
    }

    #[test]
    fn an_empty_place_of_a_copy_takes_a_new_signal_and_its_formula_stays() {
        let mut closed = with_its_kinesis();
        let source = closed.source();
        closed.bench.ctrl_c(&[source]);
        closed.bench.other_vizlet();
        closed.bench.ctrl_v(TEXT);
        closed.id = closed.bench.picked();
        let is_synapse = |node: &NodeId| {
            let node = closed.bench.graph().node(*node).unwrap();
            matches!(node.kind, NodeKind::Synapse(_))
        };
        let node = *closed
            .cortex()
            .members()
            .iter()
            .find(|n| is_synapse(n))
            .unwrap();
        let before = synapse(&closed.bench, node).clone();
        assert!(before.slots.formula("PositionX").is_some());

        let axis = closed.bench.axis(4);
        assert_eq!(closed.drop_on(axis, 0).refused, None);
        let stick = closed.bench.stick_node();
        let wires = closed.bench.graph().wires().iter();
        let from: Vec<Endpoint> = (wires.filter(|wire| wire.from.node == stick))
            .map(|wire| wire.from)
            .collect();
        assert_eq!(from, [axis_of(stick, 4)]);
        let after = synapse(&closed.bench, node);
        for field in ["PositionX", "PositionY"] {
            assert_eq!(after.slots.formula(field), before.slots.formula(field));
        }
        let empty: Vec<bool> = closed.shown().inputs.iter().map(|pin| pin.socket).collect();
        assert_eq!(empty, [false, true]);
    }

    #[test]
    fn a_copy_in_the_same_vizlet_is_plugged_in_nowhere_and_pasted_twice_lies_apart() {
        let mut closed = with_its_kinesis();
        let source = closed.source();
        closed.bench.ctrl_c(&[source]);
        let before = closed.bench.graph().clone();
        closed.bench.ctrl_v(TEXT);
        let first = closed.bench.picked();
        closed.bench.ctrl_v(TEXT);
        let second = closed.bench.picked();

        let graph = closed.bench.graph();
        let [one, two] = [first, second].map(|id| graph.cortex(id).unwrap());
        assert_eq!([&*one.name, &*two.name], ["Dot 2", "Dot 3"]);
        assert_ne!(one.closed_position, two.closed_position);
        for cortex in [one, two] {
            let is_in = |end: Endpoint| cortex.members().contains(&end.node);
            let mut wires = graph.wires().iter();
            assert!(wires.all(|wire| is_in(wire.from) == is_in(wire.to)));
        }
        assert_eq!(graph.wires()[..before.wires().len()], *before.wires());
    }

    #[test]
    fn what_was_plugged_in_from_outside_stays_behind_and_is_named() {
        let mut closed = Closed::new();
        let (source, synapse_node) = (closed.source(), closed.synapse);
        let kinesis = closed.bench.graph().kinesis_on(synapse_node).unwrap();
        let name = closed.bench.graph().label(kinesis, &closed.bench.library);
        closed.bench.ctrl_c(&[source]);
        closed.bench.other_vizlet();
        let edits = closed.bench.ctrl_v(TEXT);
        let hint = edits.hint.unwrap();
        assert!(hint.ends_with(&format!("from outside: {name}")), "{hint}");
        closed.id = closed.bench.picked();
        assert_eq!(closed.shown().inputs.len(), 0, "its rows went with it");
        let saved: Vec<_> = (edits.items.iter())
            .filter(|item| matches!(item, starvizion_model::Item::Synapse(_)))
            .collect();
        let [starvizion_model::Item::Synapse(saved)] = saved[..] else {
            panic!("saved once: {saved:?}");
        };
        assert_eq!(closed.bench.library.synapse(saved.id()), Some(saved));
    }

    #[test]
    fn a_device_in_it_that_took_the_place_of_another_still_does_in_the_copy() {
        let mut closed = with_its_kinesis();
        let (id, stick) = (closed.id, closed.stick);
        let library = &closed.bench.library;
        let graph = &mut closed.bench.document.vizlet.graph;
        let mine = DeviceIdentity::new(0x3344, 0x0194, Some("M1"), "mine");
        graph.change_device(stick, &DeviceNode::new(mine, "Mine", 6, 0));
        let line = graph.lines_to_match(stick)[0].1.id;
        assert!(graph.set_match(stick, line, NonZeroU16::new(5)));
        let cortex = graph.cortex(id).unwrap().clone();
        let mut members = cortex.members().to_vec();
        members.push(stick);
        graph.ungroup(id);
        closed.id = graph
            .add_cortex("Dot", members, cortex.closed_position, library)
            .unwrap();
        let reads = |graph: &Graph| {
            let signals = graph
                .wires()
                .iter()
                .filter_map(|wire| graph.signal_at(wire.from));
            signals
                .map(|s| (s.device, s.kind, s.number))
                .collect::<Vec<_>>()
        };
        let before = reads(graph);
        assert_eq!(before.len(), 2);
        assert_eq!((before[0].1, before[0].2.get()), (SignalKind::Axis, 5));

        closed.bench.frame(Vec::new());
        let source = closed.source();
        closed.bench.ctrl_c(&[source]);
        closed.bench.other_vizlet();
        closed.bench.ctrl_v(TEXT);
        assert_eq!(reads(closed.bench.graph()), before);
        let nodes = closed.bench.graph().nodes().iter();
        let device = nodes
            .map(|node| node.id)
            .find(|&id| closed.bench.graph().device(id).is_some());
        let lines = closed.bench.graph().lines_to_match(device.unwrap()).len();
        assert_eq!(lines, 2, "and can be matched again");
        let id = closed.bench.picked();
        assert!(!closed.bench.graph().cortex(id).unwrap().open);
    }

    #[test]
    fn copy_takes_one_cortex_or_nodes_and_says_so_and_paste_only_what_was_copied_last() {
        let mut closed = with_its_kinesis();
        let (source, second) = (closed.source(), Source::Node(closed.second));
        let [neuronode, stick] = [closed.neuronode, closed.stick].map(Source::Node);
        let bench = &mut closed.bench;
        let before = bench.graph().clone();
        assert_eq!(bench.ctrl_c(&[]), (None, None));
        for (picked, why) in [
            (vec![neuronode, stick, Source::Vizlet], NOT_THESE),
            (vec![second, source], CORTEX_ALONE),
        ] {
            assert_eq!(bench.ctrl_c(&picked), (Some(why.to_owned()), None));
        }
        bench.ctrl_v(TEXT);
        assert_eq!(*bench.graph(), before, "nothing was copied");

        bench.ctrl_c(&[source]);
        bench.ctrl_v("words from elsewhere");
        assert_eq!(*bench.graph(), before);

        // The new node's name is being typed.
        bench.add(NewNode::Kinesis);
        assert!(bench.context.memory(|memory| memory.focused().is_some()));
        let before = bench.graph().clone();
        bench.document.selected.pick(Some(second));
        let edits = bench.frame(vec![Event::Copy]);
        assert_eq!(edits.refused, None);
        bench.ctrl_v(TEXT);
        assert_eq!(*bench.graph(), before);
        let naming = bench.document.naming.as_ref().unwrap();
        assert!(naming.text.contains(TEXT), "{}", naming.text);
    }

    #[test]
    fn the_menu_of_a_box_copies_it_and_the_one_of_the_empty_graph_pastes_it_there() {
        let mut closed = with_its_kinesis();
        let empty = pos2(40.0, 740.0);
        let texts = closed.bench.right_click(empty);
        let paste = find(&texts, "Paste").expect("the menu is open");
        closed.bench.click_screen(paste);
        assert_eq!(closed.bench.graph().cortexes().len(), 1, "greyed");
        closed.bench.press(Key::Escape);
        closed.bench.frame(Vec::new());

        let on_bar = closed.frame().right_top() + vec2(-14.0, 14.0);
        let texts = closed.bench.right_click(on_bar);
        assert!(find(&texts, "Save to Library").is_some());
        closed
            .bench
            .click_screen(find(&texts, "Copy").expect("it is there"));
        assert!(closed.bench.copied.is_some());
        for _ in 0..3 {
            closed.bench.frame(Vec::new());
        }

        let texts = closed.bench.right_click(empty);
        closed.bench.click_screen(find(&texts, "Paste").unwrap());
        let graph = closed.bench.graph();
        assert_eq!(graph.cortexes().len(), 2);
        let at = graph.cortexes()[1].closed_position;
        let on_screen = closed.bench.document.view.to_screen() * pos2(at.x, at.y);
        assert!((on_screen - empty).length() < 60.0, "{on_screen:?}");
    }

    #[test]
    fn an_open_cortex_is_copied_from_the_menu_of_its_title_bar() {
        let mut closed = with_its_kinesis();
        let id = closed.id;
        closed.bench.document.vizlet.graph.open_cortex(id);
        for _ in 0..3 {
            closed.bench.frame(Vec::new());
        }
        let bar = super::super::cortex::tests::bar(&closed.bench, id);
        let texts = closed
            .bench
            .right_click(bar.right_center() - vec2(8.0, 0.0));
        closed
            .bench
            .click_screen(find(&texts, "Copy").expect("it is there"));
        assert!(closed.bench.copied.is_some());
        let port = Port::Fixed;
        let node = closed.neuronode;
        assert!(
            closed
                .bench
                .graph()
                .drawings(node)
                .any(|end| end.port == port)
        );
    }
}
