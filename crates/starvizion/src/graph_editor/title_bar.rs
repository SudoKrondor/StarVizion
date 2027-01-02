//! The title bar of a node on a Vizlet's graph, in two rows (D123). The first has the collapse arrow, the name and the
//! kind, the second the buttons and, at its right end, the node's piece. Both stay as they are when the node is
//! folded or opened. The nodes of a HoloFrame's graph (`holoframe_editor.rs`) have the same two rows.

use eframe::egui::{self, Align, Color32, Layout, Response, RichText, Sense, TextStyle, Ui, vec2};
use egui_snarl::{NodeId as SnarlId, Snarl};
use starvizion_model::{EngramId, NodeKind, SynapseId};

use super::{
    KIND_GAP, NameField, TITLE_FIELD_WIDTH, Viewer, device_match, kind_tag, title_name_of,
};
use crate::graph_view::{GraphNode, Kind, Source};

/// How high the row with the name is.
pub(super) const NAME_ROW: f32 = 20.0;
/// How high the row with the buttons is: a round button or a piece fits.
pub(super) const BUTTON_ROW: f32 = 24.0;
/// How far apart the two rows are.
pub(super) const BETWEEN_ROWS: f32 = 4.0;
/// The least of a name that is always there, cut short.
const SMALLEST_NAME: f32 = 40.0;
/// A name field's own margin, left and right.
const FIELD_MARGIN: f32 = 8.0;

/// What an Edit button opens.
#[derive(Debug, Clone, Copy)]
enum Editor {
    Engram(EngramId),
    Synapse(SynapseId),
}

/// How wide a title bar has to be.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Needs {
    /// For its buttons and its kind, with the names cut short.
    pub(super) least: f32,
    /// For its names in full too, which a node is made wide enough for until it is resized.
    pub(super) names: f32,
}

impl Needs {
    /// For a row that is always as wide.
    pub(super) fn fixed(width: f32) -> Needs {
        Needs {
            least: width,
            names: width,
        }
    }

    pub(super) fn max(self, other: Needs) -> Needs {
        Needs {
            least: self.least.max(other.least),
            names: self.names.max(other.names),
        }
    }
}

/// The two rows of a title bar, one under the other.
pub(super) fn rows<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.vertical(|ui| {
        // WHY: some nodes have no space between what is on them while they are folded, and the bar may not move.
        ui.spacing_mut().item_spacing.y = BETWEEN_ROWS;
        add(ui)
    })
    .inner
}

/// One row, `height` high.
pub(super) fn row<R>(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let size = vec2(ui.available_width(), height);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_height(height);
        add(ui)
    })
    .inner
}

/// A button that takes drags too, or one that starts on it would move the node under it.
pub(super) fn held(button: &Response) -> Response {
    button.interact(Sense::drag())
}

/// How wide what was added to the row of `ui` from `left` on is.
fn used(ui: &Ui, left: f32) -> f32 {
    ui.cursor().min.x - left - ui.spacing().item_spacing.x
}

impl Viewer<'_> {
    /// Both rows of the title bar of `node`, whose left is at `left`.
    pub(super) fn title_rows(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        node: SnarlId,
        left: f32,
    ) {
        let needs = rows(ui, |ui| {
            let name = row(ui, NAME_ROW, |ui| self.name_row(ui, snarl, (node, left)));
            name.max(row(ui, BUTTON_ROW, |ui| {
                self.button_row(ui, snarl, (node, left))
            }))
        });
        self.title_needs(ui, snarl[node].source, needs);
    }

    /// The collapse arrow, the name, which gets all there is room for, and the kind.
    fn name_row(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        (node, left): (SnarlId, f32),
    ) -> Needs {
        self.collapse_arrow(ui, snarl, node);
        let shown = &snarl[node];
        let (source, kind) = (shown.source, shown.kind);
        let tag = kind_tag(kind, ui);
        let tag_width = ui.painter().layout_job(tag.clone()).size().x;
        let beside = ui.cursor().min.x - left + ui.spacing().item_spacing.x + KIND_GAP + tag_width;
        let room = self.node_width(shown).unwrap_or(f32::INFINITY) - beside;
        let font = TextStyle::Body.resolve(ui.style());
        let whole = (ui.painter())
            .layout_no_wrap(shown.title.clone(), font, Color32::PLACEHOLDER)
            .size()
            .x
            .ceil();
        let field = NameField::Title(source);
        if self.naming_at(field) {
            self.type_title(ui, field, (room - FIELD_MARGIN).min(TITLE_FIELD_WIDTH));
        } else {
            let text = RichText::new(&shown.title).strong().color(Color32::WHITE);
            let label = egui::Label::new(text).sense(Sense::click());
            let title = if room < whole {
                // WHY: a name that is cut is shown whole by egui while the pointer is on it.
                ui.scope(|ui| {
                    ui.set_max_width(room);
                    ui.add(label.truncate())
                })
                .inner
            } else {
                ui.add(label)
            };
            let title = title.on_hover_text("Double-click to rename");
            if self.has_menu(kind) {
                // WHY: the name takes the clicks on it, so the node's own menu does not open there.
                title.context_menu(|ui| self.menu(ui, source));
            }
            if title.clicked() && self.click.is_some_and(|click| click.adds) {
                self.clicked = Some(source);
            }
            if title.double_clicked() {
                self.start_naming(field, title_name_of(shown));
            }
        }
        ui.add_space(KIND_GAP);
        ui.label(tag);
        let least = beside + SMALLEST_NAME.min(whole);
        // WHY: what a device calls itself can be long, and must not widen its node.
        let names = if kind == Kind::Device {
            least
        } else {
            beside + whole
        };
        Needs { least, names }
    }

    /// What can be done with the node, and its piece at the right end.
    fn button_row(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        (node, left): (SnarlId, f32),
    ) -> Needs {
        let shown = &snarl[node];
        match shown.source {
            Source::Vizlet => self.window_switches(ui),
            Source::Cortex(cortex) => self.expand_button(ui, cortex),
            Source::Node(_) => self.edit_button(ui, shown.source),
        }
        self.remove_button(ui, shown);
        if let Some(mark) = &shown.mark {
            device_match::mark(ui, shown.kind, mark);
        }
        let used = used(ui, left);
        self.draw_piece(ui, snarl, node, left)
            .unwrap_or(Needs::fixed(used))
    }

    /// What Edit opens for `source`, and what it says: an Engram or a Synapse has an editor.
    fn editor_of(&self, source: Source) -> Option<(Editor, &'static str)> {
        let Source::Node(node) = source else {
            return None;
        };
        match self.graph.node(node)?.kind {
            NodeKind::Engram(engram) => {
                self.library.engram(engram)?;
                Some((Editor::Engram(engram), super::engram_node::EDIT_HINT))
            }
            NodeKind::Synapse(synapse) => {
                self.library.synapse(synapse)?;
                Some((Editor::Synapse(synapse), super::synapse_editor::EDIT_HINT))
            }
            _ => None,
        }
    }

    fn open_editor(&mut self, editor: Editor) {
        match editor {
            Editor::Engram(engram) => self.edits.open_engram = Some(engram),
            Editor::Synapse(synapse) => self.edits.open_synapse = Some(synapse),
        }
    }

    fn edit_button(&mut self, ui: &mut Ui, source: Source) {
        let Some((editor, hint)) = self.editor_of(source) else {
            return;
        };
        let edit = ui.small_button("Edit").on_hover_text(hint);
        if held(&edit).clicked() {
            self.open_editor(editor);
        }
    }

    /// Edit in the menu of `source`, for a node that has the button.
    pub(super) fn edit_in_menu(&mut self, ui: &mut Ui, source: Source) {
        let Some((editor, hint)) = self.editor_of(source) else {
            return;
        };
        if ui.button("Edit").on_hover_text(hint).clicked() {
            self.open_editor(editor);
            ui.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Id, PointerButton, Pos2, Rect, Shape, Vec2};
    use starvizion_model::{NodeId, Section};

    use super::super::copy_paste::tests::find;
    use super::super::graph_place::{GraphView, Place};
    use super::super::readable::{every_kind, set_width, shapes_of, wrong_on};
    use super::super::tests::{Bench, out_pin};
    use super::super::{collapse, window_controls};
    use super::*;

    /// Makes `SECTIONS` of the sections named, which have to be all that fold inside a node.
    macro_rules! sections {
        ($($name:ident),* $(,)?) => {
            const SECTIONS: &[Section] = &[$(Section::$name),*];

            // WHY: a new section that is not in the list does not compile here.
            const _: fn(Section) = |section| match section {
                $(Section::$name)|* | Section::Node => {}
            };
        };
    }

    sections![
        Draws,
        Look,
        StarCalc,
        Transform,
        Pivot,
        Transitions,
        Animations,
        Blending,
        OuterGlow,
        InnerGlow,
        Shadow,
        Blur,
        Gradient,
        EdgeFade,
        Tint,
        Pulse,
        Axes,
        Buttons,
        DeviceInfo,
        MatchSignals,
        WhenPressed,
        Area,
        Copies,
        EngramRows,
        KinesisRows,
        GliaRows,
    ];

    const LONG: &str =
        "A name that is a good deal longer than any node is wide, which it has to fit";

    fn rename(bench: &mut Bench, source: Source, name: &str) {
        match source {
            Source::Vizlet => bench.document.vizlet.name = name.to_owned(),
            Source::Cortex(id) => {
                bench.document.vizlet.graph.rename_cortex(id, name);
            }
            Source::Node(node) => {
                let graph = &mut bench.document.vizlet.graph;
                let kind = graph.node(node).unwrap().kind.clone();
                let library = &mut bench.library;
                match kind {
                    NodeKind::Synapse(id) => {
                        let mut synapse = library.synapse(id).unwrap().clone();
                        synapse.name = name.to_owned();
                        library.insert_synapse(synapse);
                    }
                    NodeKind::Engram(id) => {
                        let mut engram = library.engram(id).unwrap().clone();
                        engram.name = name.to_owned();
                        library.insert_engram(engram);
                    }
                    NodeKind::Kinesis(id) => {
                        let mut kinesis = library.kinesis(id).unwrap().clone();
                        kinesis.name = name.to_owned();
                        library.insert_kinesis(kinesis);
                    }
                    NodeKind::Glia(id) => {
                        let mut glia = library.glia(id).unwrap().clone();
                        glia.name = name.to_owned();
                        library.insert_glia(glia);
                    }
                    NodeKind::Device(_) | NodeKind::Plugin(_) => {}
                }
            }
        }
    }

    /// The words on the title bar of `source`'s node, where they are, and whether they are cut.
    fn on_the_bar(bench: &mut Bench, source: Source) -> Vec<(String, Rect, bool)> {
        let (frame, shapes) = shapes_of(bench, source);
        let bar = frame.with_max_y(frame.top() + 64.0);
        let texts = shapes.iter().filter_map(|shape| match &shape.shape {
            Shape::Text(text) => {
                let at = text.galley.rect.translate(text.pos.to_vec2());
                let words = text.galley.text().to_owned();
                bar.contains(at.center())
                    .then_some((words, at, text.galley.elided))
            }
            _ => None,
        });
        texts.collect()
    }

    fn place_of(words: &[(String, Rect, bool)], word: &str) -> Rect {
        let found = words.iter().find(|(text, ..)| text == word);
        found.unwrap_or_else(|| panic!("no {word} in {words:?}")).1
    }

    /// Where the piece on the title bar of `source` is, if it has one.
    fn piece(bench: &Bench, source: Source) -> Option<Rect> {
        let node = bench.document.snarl.node_ids();
        let (node, shown) = node.into_iter().find(|(_, shown)| shown.source == source)?;
        let output = collapse::header_piece(shown)?;
        let pin = egui_snarl::OutPinId { node, output };
        Some(bench.piece_rect(NameField::Piece(pin)))
    }

    fn frame(bench: &Bench, source: Source) -> Rect {
        super::super::tests::node_rect(&bench.context, &bench.document, source)
    }

    fn toggle(bench: &mut Bench, node: NodeId, section: Section) {
        let graph = &mut bench.document.vizlet.graph;
        graph.toggle_section(node, section).unwrap();
    }

    #[test]
    fn left_stick_buttons_on_a_narrow_synapse_leaves_edit_remove_and_the_kind_whole() {
        let (mut bench, sources) = every_kind();
        let synapse = sources[0];
        rename(&mut bench, synapse, "Left Stick Buttons");
        set_width(&mut bench, synapse, Some(1.0));
        for text_size in [0.9, 1.2, 1.5] {
            bench.context.set_zoom_factor(text_size);
            let words = on_the_bar(&mut bench, synapse);
            let frame = frame(&bench, synapse);
            for word in ["SYNAPSE", "Edit", "Remove"] {
                let (_, at, is_cut) = words.iter().find(|(text, ..)| text == word).unwrap();
                assert!(!is_cut && frame.contains_rect(*at), "{word}: {at:?}");
            }
            let cut = words.iter().filter(|(text, _, is_cut)| {
                assert!(!is_cut || text == "Left Stick Buttons", "{text}");
                *is_cut
            });
            assert_eq!(cut.count(), 2, "its name and that on its piece");
            let piece = piece(&bench, synapse).unwrap();
            assert!(place_of(&words, "Remove").right() < piece.left());
            let least = super::super::synapse_node::SMALLEST_PIECE - crate::pieces::NIB_SIZE;
            assert!(piece.width() >= least - 0.5, "without its nib: {piece:?}");
        }
    }

    #[test]
    fn a_name_that_is_cut_is_shown_whole_under_the_pointer() {
        let (mut bench, sources) = every_kind();
        rename(&mut bench, sources[0], "Left Stick Buttons");
        set_width(&mut bench, sources[0], Some(1.0));
        let words = on_the_bar(&mut bench, sources[0]);
        let on_piece = piece(&bench, sources[0]).unwrap().center() - vec2(10.0, 0.0);
        for at in [place_of(&words, "Left Stick Buttons").center(), on_piece] {
            bench.frame(vec![Event::PointerMoved(at)]);
            for _ in 0..40 {
                bench.frame(Vec::new());
            }
            let (_, output) = bench.frame_as(Vec::new(), |_| {});
            let whole = output.shapes.iter().any(|shape| match &shape.shape {
                Shape::Text(text) => {
                    let first = text.galley.text().lines().next();
                    first == Some("Left Stick Buttons") && !text.galley.elided
                }
                _ => false,
            });
            assert!(whole, "{at:?}");
        }
    }

    #[test]
    fn a_node_is_as_wide_as_its_name_until_it_is_resized() {
        let (mut bench, sources) = every_kind();
        for source in sources {
            let has_own_name = match source {
                Source::Node(node) => !matches!(
                    bench.document.vizlet.graph.node(node).unwrap().kind,
                    NodeKind::Device(_) | NodeKind::Plugin(_)
                ),
                _ => true,
            };
            if !has_own_name {
                continue;
            }
            let usual = on_the_bar(&mut bench, source);
            assert!(!usual.iter().any(|(.., is_cut)| *is_cut), "{usual:?}");
            let before = frame(&bench, source).width();
            rename(&mut bench, source, LONG);
            let words = on_the_bar(&mut bench, source);
            assert!(!words.iter().any(|(.., is_cut)| *is_cut), "{words:?}");
            assert!(frame(&bench, source).width() > before + 50.0, "{source:?}");

            set_width(&mut bench, source, Some(360.0));
            let words = on_the_bar(&mut bench, source);
            assert!(words.iter().any(|(text, _, cut)| text == LONG && *cut));
            let width = frame(&bench, source).width();
            assert!((width - 374.0).abs() < 1.5, "{source:?}: {width}");
        }
    }

    #[test]
    fn nothing_on_the_bar_moves_when_a_node_is_folded_and_opened() {
        let (mut bench, sources) = every_kind();
        for source in sources {
            let Source::Node(node) = source else {
                continue;
            };
            for width in [None, Some(1.0)] {
                set_width(&mut bench, source, width);
                let open = (on_the_bar(&mut bench, source), piece(&bench, source));
                toggle(&mut bench, node, Section::Node);
                let folded = (on_the_bar(&mut bench, source), piece(&bench, source));
                let wrong = wrong_on(&mut bench, source);
                assert!(wrong.is_empty(), "{wrong:#?}");
                toggle(&mut bench, node, Section::Node);
                assert_eq!(open, folded, "{source:?} {width:?}");
            }
        }
    }

    #[test]
    fn a_node_with_all_its_sections_folded_cuts_no_words_off_at_its_narrowest() {
        let (mut bench, sources) = every_kind();
        for source in sources {
            let Source::Node(node) = source else {
                continue;
            };
            for &section in SECTIONS {
                toggle(&mut bench, node, section);
            }
            let folded = &bench.document.vizlet.graph.node(node).unwrap().folded;
            assert!(SECTIONS.iter().all(|section| folded.contains(section)));
            set_width(&mut bench, source, Some(1.0));
            let wrong = wrong_on(&mut bench, source);
            assert!(wrong.is_empty(), "{source:?}: {wrong:#?}");
        }
    }

    fn position(bench: &Bench, source: Source) -> Pos2 {
        let graph = &bench.document.vizlet.graph;
        let at = match source {
            Source::Vizlet => graph.vizlet_node_position,
            Source::Node(node) => graph.node(node).unwrap().position,
            Source::Cortex(id) => graph.cortex(id).unwrap().closed_position,
        };
        Pos2::new(at.x, at.y)
    }

    #[test]
    fn both_rows_drag_the_node_and_what_is_on_them_does_not() {
        let (mut bench, sources) = every_kind();
        let by = vec2(60.0, 40.0);
        for source in sources {
            // WHY: wide enough for an empty part on both rows.
            set_width(&mut bench, source, Some(460.0));
            let words = on_the_bar(&mut bench, source);
            let frame = frame(&bench, source);
            let mut held: Vec<Pos2> = ["Edit", "Remove", "Expand"]
                .into_iter()
                .filter_map(|word| words.iter().find(|(text, ..)| text == word))
                .map(|(_, at, _)| at.center())
                .collect();
            held.extend(piece(&bench, source).map(|piece| piece.center() - vec2(4.0, 0.0)));
            if matches!(source, Source::Node(_)) {
                held.push(frame.left_top() + vec2(22.0, 17.0));
            }
            if source == Source::Vizlet {
                let row = Id::unique(("window_controls", bench.document.vizlet.id()));
                let switches = window_controls::Switch::ALL.map(|switch| switch.id(row));
                for id in switches
                    .into_iter()
                    .chain([window_controls::on_off_id(row)])
                {
                    let button = bench.context.read_response(id).unwrap().rect;
                    held.push((bench.document.view.to_screen() * button).center());
                }
            }
            assert!(!held.is_empty(), "{source:?}");
            for at in held {
                let before = bench.document.vizlet.clone();
                bench.drag(at, at + by);
                assert_eq!(bench.document.vizlet, before, "{source:?} at {at:?}");
            }

            let second = frame.top() + 44.0;
            let end = piece(&bench, source).map_or(frame.right(), |piece| piece.left());
            for at in [
                Pos2::new(frame.right() - 30.0, frame.top() + 17.0),
                Pos2::new(end - 20.0, second),
            ] {
                let before = position(&bench, source);
                bench.drag(at, at + by);
                let moved: Vec2 = position(&bench, source) - before;
                assert!(moved.x > 30.0 && moved.y > 15.0, "{source:?}: {moved:?}");
                bench.drag(at + by, at);
            }
        }
    }

    #[test]
    fn the_menu_has_edit_first_and_remove_last_as_the_buttons_do() {
        let count = every_kind().1.len();
        for index in 0..count {
            let (mut bench, sources) = every_kind();
            let source = sources[index];
            set_width(&mut bench, source, Some(460.0));
            on_the_bar(&mut bench, source);
            let at = frame(&bench, source).right_top() + vec2(-30.0, 17.0);
            let has_menu = match source {
                Source::Vizlet => false,
                Source::Cortex(_) => true,
                Source::Node(node) => {
                    let kind = &bench.document.vizlet.graph.node(node).unwrap().kind;
                    !matches!(kind, NodeKind::Device(_))
                }
            };
            let texts = bench.right_click(at);
            assert_eq!(find(&texts, "Duplicate").is_some(), has_menu, "{source:?}");
            if !has_menu {
                continue;
            }
            // WHY: what is in the menu is the last that is drawn.
            let last = |word: &str| {
                let found = texts.iter().rposition(|(text, _)| text == word);
                found.map(|index| (index, texts[index].1))
            };
            let duplicate = last("Duplicate").unwrap().0;
            let edit = last("Edit").filter(|(index, _)| index + 1 == duplicate);
            let (remove, at) = last("Remove").unwrap();
            assert!(remove > last("Save to Library").unwrap().0);
            assert_eq!(edit.is_some(), index < 2, "{source:?}");
            if let Some((_, at)) = edit {
                let mut edits = bench.frame(vec![Event::PointerMoved(at)]);
                for pressed in [true, false] {
                    edits.merge(bench.frame(vec![Event::PointerButton {
                        pos: at,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: eframe::egui::Modifiers::NONE,
                    }]));
                }
                assert_eq!(edits.open_synapse.is_some(), index == 0);
                assert_eq!(edits.open_engram.is_some(), index == 1);
                continue;
            }
            bench.click_screen(at);
            let graph = &bench.document.vizlet.graph;
            let is_gone = match source {
                Source::Node(node) => graph.node(node).is_none(),
                Source::Cortex(id) => graph.cortex(id).is_none(),
                Source::Vizlet => false,
            };
            assert!(is_gone, "{source:?}");
        }
    }

    #[test]
    fn wires_start_at_the_piece_at_every_zoom_and_whether_folded_or_not() {
        let (mut bench, sources) = every_kind();
        let Source::Node(engram) = sources[1] else {
            panic!("not a node");
        };
        for zoom in [0.5, 1.0, 1.7] {
            for _ in 0..2 {
                on_the_bar(&mut bench, sources[1]);
                let at = position(&bench, sources[1]).to_vec2() * zoom;
                let place = Place::at_zoom(vec2(60.0, 60.0) - at, zoom);
                bench.document.view = GraphView::new(Some(place));
                for _ in 0..4 {
                    bench.frame(Vec::new());
                }
                let pin = out_pin(&bench, sources[1], 0);
                let piece = bench.piece_rect(NameField::Piece(pin));
                let offset = bench.document.synapse_ui.header_piece(engram).unwrap();
                let start = position(&bench, sources[1]) + offset;
                let start = bench.document.view.to_screen() * start;
                assert!((start.y - piece.center().y).abs() < 1.5 * zoom, "{zoom}");
                assert!((start.x - piece.right()).abs() < 16.0 * zoom, "{zoom}");
                toggle(&mut bench, engram, Section::Node);
            }
        }
    }
}
