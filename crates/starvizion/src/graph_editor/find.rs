//! Ctrl+F: going to a node of the graph in focus by a part of its name (D81;
//! `docs/ui-layout.md`, Finding a node). The field is in the toolbar's row, since nothing new
//! opens over the window (D80).

use eframe::egui::{
    self, Id, Key, Modifiers, Ui,
    text::{CCursor, CCursorRange},
    text_edit::TextEditState,
};

use super::{Document, GraphEditor};
use crate::graph_view::Source;

/// What is being looked for.
#[derive(Default)]
pub(super) struct Finding {
    text: String,
    /// The node gone to last.
    at: Option<Source>,
    /// The field is to be given the keyboard focus, with its text selected.
    to_focus: bool,
}

/// What the keyboard or a click in the field asked for.
enum Step {
    /// To the first match, unless the node gone to last still is one.
    Typed,
    Next,
    Previous,
    Close,
}

impl GraphEditor {
    /// Takes Ctrl+F while a graph is in focus: opens the field, or goes back to it.
    pub(super) fn find_key(&mut self, ui: &Ui) {
        if self.focused().is_none() {
            self.finding = None;
            return;
        }
        // WHY: under Settings or a question, a field that takes the keyboard would be out of reach.
        if ui.memory(|memory| memory.top_modal_layer().is_some()) {
            return;
        }
        if ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::F)) {
            self.finding.get_or_insert_default().to_focus = true;
        }
    }

    /// The field, while something is looked for, and what was done in it.
    pub(super) fn find_field(&mut self, ui: &mut Ui) {
        let index = self.focused().and_then(|id| self.document_index(id));
        let (Some(index), Some(finding)) = (index, &mut self.finding) else {
            return;
        };
        let document = &mut self.documents[index];
        ui.separator();
        ui.label("Find:");
        let step = field(ui, finding);
        let matches = document.named(&finding.text);
        let here = matches.iter().position(|&node| Some(node) == finding.at);
        let count = matches.len();
        let to = match step {
            Some(Step::Close) => {
                self.finding = None;
                return;
            }
            _ if count == 0 => None,
            Some(Step::Typed) => Some(here.unwrap_or(0)),
            Some(Step::Next) => Some(here.map_or(0, |here| (here + 1) % count)),
            Some(Step::Previous) => Some(here.map_or(count - 1, |here| (here + count - 1) % count)),
            None => None,
        };
        if let Some(to) = to {
            finding.at = Some(matches[to]);
            document.go_to(matches[to]);
        }
        if !finding.text.trim().is_empty() {
            ui.weak(match to.or(here) {
                Some(at) => format!("{} of {count}", at + 1),
                None => format!("{count} found"),
            });
        }
        if ui.small_button("×").on_hover_text("Close").clicked() {
            self.finding = None;
        }
    }
}

fn field(ui: &mut Ui, finding: &mut Finding) -> Option<Step> {
    let id = Id::unique("find_node");
    // WHY: Enter is taken before the field sees it, which would give up the keyboard focus. With
    // Shift first: without it, egui takes Shift+Enter for Enter.
    let enter = ui.memory(|memory| memory.has_focus(id)).then(|| {
        ui.input_mut(|input| {
            let previous = input.consume_key(Modifiers::SHIFT, Key::Enter);
            let next = input.consume_key(Modifiers::NONE, Key::Enter);
            (previous, next)
        })
    });
    let field = ui.add(
        egui::TextEdit::singleline(&mut finding.text)
            .id(id)
            .desired_width(140.0)
            .hint_text("Name of a node"),
    );
    if std::mem::take(&mut finding.to_focus) {
        field.request_focus();
        let mut state = TextEditState::load(ui.ctx(), id).unwrap_or_default();
        let end = CCursor::new(finding.text.chars().count());
        let all = CCursorRange::two(CCursor::new(0), end);
        state.cursor.set_char_range(Some(all));
        state.store(ui.ctx(), id);
    }
    if field.lost_focus() && ui.input(|input| input.key_pressed(Key::Escape)) {
        return Some(Step::Close);
    }
    match enter {
        Some((true, _)) => Some(Step::Previous),
        Some((_, true)) => Some(Step::Next),
        _ => field.changed().then_some(Step::Typed),
    }
}

impl Document {
    /// The nodes with `text` in their name as the graph shows it, whatever the capitals: the
    /// Vizlet node, then the closed Cortexes, then the others in the order they were added, also those in a closed
    /// Cortex. None for a blank text.
    fn named(&self, text: &str) -> Vec<Source> {
        let text = text.trim().to_lowercase();
        if text.is_empty() {
            return Vec::new();
        }
        let shown = self.snarl.node_ids().map(|(_, node)| node);
        let named = shown.flat_map(|node| {
            let inside = node.cortex.iter().flat_map(|cortex| &cortex.inside);
            let inside = inside.map(|(node, title)| (Source::Node(*node), title));
            [(node.source, &node.title)].into_iter().chain(inside)
        });
        let mut found: Vec<Source> = named
            .filter(|(_, title)| title.to_lowercase().contains(&text))
            .map(|(source, _)| source)
            .collect();
        let nodes = self.vizlet.graph.nodes();
        found.sort_by_key(|source| match source {
            Source::Vizlet => (0, None),
            Source::Cortex(_) => (1, None),
            Source::Node(id) => (2, nodes.iter().position(|node| node.id == *id)),
        });
        found
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::Event;
    use starvizion_model::{GraphPosition, Library, NodeId, VizletId, WindowPosition};

    use super::super::tests::{draw, node_rect};
    use super::super::{NewNode, add_node, new_vizlet};
    use super::*;

    /// An editor with one Vizlet open: two Synapses, the second far away, and an Engram.
    struct Bench {
        editor: GraphEditor,
        library: Library,
        context: egui::Context,
        vizlet: VizletId,
        nodes: [NodeId; 3],
    }

    impl Bench {
        fn new() -> Bench {
            let mut library = Library::default();
            let mut vizlet = new_vizlet(&library, WindowPosition::default());
            let mut add = |new, x, y| {
                let at = GraphPosition { x, y };
                let (_, node) = add_node(&mut vizlet.graph, new, at, &mut library);
                node.expect("the node was added")
            };
            let nodes = [
                add(NewNode::Synapse, 0.0, 0.0),
                add(NewNode::Synapse, 9000.0, 7000.0),
                add(NewNode::Engram, 0.0, 600.0),
            ];
            let id = vizlet.id();
            library.insert_vizlet(vizlet);
            let mut editor = GraphEditor::default();
            editor.open(id, &library);
            let mut bench = Bench {
                editor,
                library,
                context: crate::theme::main_window_context(),
                vizlet: id,
                nodes,
            };
            bench.frames();
            bench
        }

        fn frame(&mut self, events: Vec<Event>) {
            let (editor, library) = (&mut self.editor, &mut self.library);
            draw(editor, library, &self.context, events);
        }

        fn frames(&mut self) {
            for _ in 0..5 {
                self.frame(Vec::new());
            }
        }

        fn press(&mut self, key: Key, modifiers: Modifiers) {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }]);
            self.frames();
        }

        fn find(&mut self, text: &str) {
            self.press(Key::F, Modifiers::COMMAND);
            self.frame(vec![Event::Text(text.to_owned())]);
            self.frames();
        }

        fn selected(&self) -> Option<Source> {
            self.editor.documents[0].selected.last()
        }

        fn in_view(&self, node: NodeId) -> bool {
            let document = &self.editor.documents[0];
            let rect = node_rect(&self.context, document, Source::Node(node));
            document.view.area().contains_rect(rect)
        }
    }

    #[test]
    fn ctrl_f_goes_through_the_nodes_with_a_part_of_the_name_and_wraps_round() {
        let mut bench = Bench::new();
        let [first, far, engram] = bench.nodes.map(Source::Node);

        bench.find("SYNAP");
        assert_eq!(bench.selected(), Some(first));
        for (modifiers, expected) in [
            (Modifiers::NONE, far),
            (Modifiers::NONE, first),
            (Modifiers::SHIFT, far),
            (Modifiers::SHIFT, first),
        ] {
            bench.press(Key::Enter, modifiers);
            assert_eq!(bench.selected(), Some(expected), "{modifiers:?}");
            let Source::Node(node) = expected else {
                unreachable!("both are nodes");
            };
            assert!(bench.in_view(node), "{expected:?}");
        }

        bench.find("circ");
        assert_eq!(
            bench.selected(),
            Some(engram),
            "Ctrl+F selects the old text"
        );
        bench.find("no such node");
        assert_eq!(bench.selected(), Some(engram));
    }

    #[test]
    fn a_node_in_a_closed_cortex_is_found_and_its_cortex_stays_open_then() {
        let mut bench = Bench::new();
        let far = bench.nodes[1];
        let at = GraphPosition { x: 0.0, y: 0.0 };
        let document = &mut bench.editor.documents[0];
        let graph = &mut document.vizlet.graph;
        let members = vec![far, bench.nodes[2]];
        let id = graph
            .add_cortex("Gauges", members, at, &bench.library)
            .unwrap();
        graph.close_cortex(id, at);
        bench.frames();
        let is_open = |bench: &Bench| {
            let shown = &bench.editor.documents[0].vizlet.graph;
            let saved = &bench.library.vizlet(bench.vizlet).unwrap().graph;
            let open = [shown, saved].map(|graph| graph.cortex(id).map(|cortex| cortex.open));
            (open[0].unwrap(), open[1])
        };

        bench.find("gaug");
        assert_eq!(bench.selected(), Some(Source::Cortex(id)));
        assert!(!is_open(&bench).0);

        bench.find("synapse 2");
        assert_eq!(bench.selected(), Some(Source::Node(far)));
        assert!(bench.in_view(far));
        assert_eq!(is_open(&bench), (true, Some(true)), "and that is saved");
    }

    #[test]
    fn keys_in_the_field_leave_the_nodes_alone_and_escape_closes_it() {
        let mut bench = Bench::new();
        bench.find("synapse 2");
        assert_eq!(bench.selected(), Some(Source::Node(bench.nodes[1])));

        bench.press(Key::Backspace, Modifiers::NONE);
        bench.press(Key::Delete, Modifiers::NONE);
        let document = &bench.editor.documents[0];
        assert_eq!(document.vizlet.graph.nodes().len(), bench.nodes.len());

        bench.press(Key::Escape, Modifiers::NONE);
        assert!(bench.editor.finding.is_none());
        assert!(bench.selected().is_some());
    }

    #[test]
    fn a_node_is_shown_in_a_vizlet_just_opened_and_no_other_graph_moves() {
        let mut bench = Bench::new();
        let (first, far) = (bench.vizlet, bench.nodes[1]);
        let mut other = new_vizlet(&bench.library, WindowPosition::default());
        let at = GraphPosition { x: 0.0, y: 0.0 };
        add_node(&mut other.graph, NewNode::Synapse, at, &mut bench.library);
        let other_id = other.id();
        bench.library.insert_vizlet(other);
        bench.editor.close(first);
        bench.editor.open(other_id, &bench.library);
        bench.frames();
        let before = bench.editor.places()[&other_id.into()];

        bench.editor.open(first, &bench.library);
        bench.editor.show_node(first, far);
        bench.frames();

        assert_eq!(bench.editor.focused(), Some(first));
        let index = bench.editor.document_index(first).expect("it is open");
        let document = &bench.editor.documents[index];
        assert_eq!(document.selected.last(), Some(Source::Node(far)));
        let rect = node_rect(&bench.context, document, Source::Node(far));
        assert!(document.view.area().contains_rect(rect), "{rect:?}");
        assert_eq!(bench.editor.places()[&other_id.into()], before);
    }
}
