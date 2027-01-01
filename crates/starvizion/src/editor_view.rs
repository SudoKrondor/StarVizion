//! The Editor view: the left pane, which changes with the tab, the tabs in the centre, and the
//! right pane with Library, Selected Node and Vizlet Window (D61; `docs/ui-layout.md`, The 0.5 Layout).
//! Both side panes fold away to a strip on their edge, and a click on the strip brings one back.

use eframe::egui::{self, Align2, Id, Sense, TextStyle, Ui, epaint::TextShape, vec2};

use crate::editor_tab::{EditorTab, LeftPane};
use crate::shell::{RightTab, Shell};

/// How wide the strip of a folded pane is, as in the mockup.
const STRIP_WIDTH: f32 = 26.0;

/// A part of the Editor view, which the caller fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorPart {
    Left(LeftPane),
    /// The toolbar, the tabs and what the tab holds.
    Centre,
    Library,
    SelectedNode,
    VizletWindow,
}

/// The widths of the Editor's side panes, as the user dragged them (D46). `None` is the
/// built-in width.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PanelWidths {
    pub left: Option<f32>,
    pub right: Option<f32>,
}

/// One of the two side panes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

impl Side {
    fn strip_id(self) -> Id {
        match self {
            Side::Left => Id::unique("left_strip"),
            Side::Right => Id::unique("right_strip"),
        }
    }

    fn fold_id(self) -> Id {
        match self {
            Side::Left => Id::unique("left_fold"),
            Side::Right => Id::unique("right_fold"),
        }
    }

    /// The arrow that folds it away, towards its edge.
    fn fold_arrow(self) -> &'static str {
        match self {
            Side::Left => "«",
            Side::Right => "»",
        }
    }

    /// The arrow on its strip, away from the edge.
    fn open_arrow(self) -> &'static str {
        match self {
            Side::Left => "»",
            Side::Right => "«",
        }
    }
}

/// Lays out the Editor around `tab`, the one in focus, and has `part` draw each part into its
/// place. The right pane is drawn before the centre, so an edit made there shows in the graph
/// the same frame. `widths` sets the side panes' widths when they first show, and takes their
/// widths back every frame.
pub fn show(
    ui: &mut Ui,
    tab: Option<EditorTab>,
    shell: &mut Shell,
    widths: &mut PanelWidths,
    mut part: impl FnMut(&mut Ui, EditorPart),
) {
    let left = tab.map_or(LeftPane::InputSources, EditorTab::left_pane);
    left_pane(ui, left, shell, widths, &mut part);
    match tab {
        None => library_alone(ui, widths, &mut part),
        Some(tab) if tab.graph().is_some() => right_pane(ui, shell, widths, &mut part),
        Some(_) => {}
    }
    egui::CentralPanel::default().show(ui, |ui| part(ui, EditorPart::Centre));
}

fn left_pane(
    ui: &mut Ui,
    pane: LeftPane,
    shell: &mut Shell,
    widths: &mut PanelWidths,
    part: &mut impl FnMut(&mut Ui, EditorPart),
) {
    let title = match pane {
        LeftPane::InputSources => "Input sources",
        LeftPane::Shapes => "Shapes",
        LeftPane::Attached => "Attached",
        LeftPane::HoloFrame => "Plugins and Vizlets",
    };
    if shell.left_folded {
        shell.left_folded = !strip(ui, Side::Left, title);
        return;
    }
    let panel = egui::Panel::left("signals")
        .resizable(true)
        .default_size(widths.left.unwrap_or(280.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong(title);
                shell.left_folded = fold_button(ui, Side::Left);
            });
            ui.separator();
            part(ui, EditorPart::Left(pane));
        });
    widths.left = Some(panel.response.rect.width());
}

/// The right pane with no tab open: the Library, from which a Vizlet can be opened. There is no
/// node and no window to show, and the pane is back as the user left it once there is.
fn library_alone(
    ui: &mut Ui,
    widths: &mut PanelWidths,
    part: &mut impl FnMut(&mut Ui, EditorPart),
) {
    let panel = right_panel(widths).show(ui, |ui| {
        ui.strong("Library");
        ui.separator();
        part(ui, EditorPart::Library);
    });
    widths.right = Some(panel.response.rect.width());
}

fn right_panel(widths: &PanelWidths) -> egui::Panel {
    egui::Panel::right("right_panel")
        .resizable(true)
        .default_size(widths.right.unwrap_or(320.0))
}

fn right_pane(
    ui: &mut Ui,
    shell: &mut Shell,
    widths: &mut PanelWidths,
    part: &mut impl FnMut(&mut Ui, EditorPart),
) {
    if shell.right_folded {
        shell.right_folded = !strip(ui, Side::Right, "Library · Selected Node · Vizlet Window");
        return;
    }
    let panel = right_panel(widths).show(ui, |ui| {
        ui.horizontal(|ui| {
            let tab = &mut shell.right_tab;
            ui.selectable_value(tab, RightTab::Library, "Library");
            ui.selectable_value(tab, RightTab::SelectedNode, "Selected Node");
            ui.selectable_value(tab, RightTab::VizletWindow, "Vizlet Window");
            shell.right_folded = fold_button(ui, Side::Right);
        });
        ui.separator();
        match shell.right_tab {
            RightTab::Library => part(ui, EditorPart::Library),
            RightTab::SelectedNode => part(ui, EditorPart::SelectedNode),
            RightTab::VizletWindow => part(ui, EditorPart::VizletWindow),
        }
    });
    widths.right = Some(panel.response.rect.width());
}

/// The arrow at the end of a pane's top row. Returns whether it was clicked.
fn fold_button(ui: &mut Ui, side: Side) -> bool {
    let layout = egui::Layout::right_to_left(egui::Align::Center);
    ui.with_layout(layout, |ui| {
        ui.push_id(side.fold_id(), |ui| {
            let button = ui.add(egui::Button::new(side.fold_arrow()).frame(false));
            button.on_hover_text("Fold this pane away").clicked()
        })
        .inner
    })
    .inner
}

/// The strip a folded pane leaves on its edge, `title` written down it. Returns whether it was
/// clicked, anywhere on it.
fn strip(ui: &mut Ui, side: Side, title: &str) -> bool {
    let panel = match side {
        Side::Left => egui::Panel::left(side.strip_id()),
        Side::Right => egui::Panel::right(side.strip_id()),
    };
    panel
        .resizable(false)
        .exact_size(STRIP_WIDTH)
        .frame(egui::Frame::side_top_panel(ui.style()).inner_margin(0.0))
        .show(ui, |ui| {
            let rect = ui.available_rect_before_wrap();
            ui.allocate_rect(rect, Sense::hover());
            let response = ui.interact(rect, side.strip_id(), Sense::click());
            if response.hovered() {
                let fill = ui.visuals().widgets.hovered.weak_bg_fill;
                ui.painter().rect_filled(rect, 0.0, fill);
            }
            let colour = ui.style().interact(&response).text_color();
            let arrow = ui.painter().text(
                rect.center_top() + vec2(0.0, 8.0),
                Align2::CENTER_TOP,
                side.open_arrow(),
                TextStyle::Body.resolve(ui.style()),
                colour,
            );
            let font = TextStyle::Body.resolve(ui.style());
            let words = ui.painter().layout_no_wrap(title.to_owned(), font, colour);
            // WHY: turned a quarter to the right, text runs down and to the left of its corner.
            let corner = arrow.center_bottom() + vec2(words.size().y / 2.0, 10.0);
            let words = TextShape::new(corner, words, colour);
            ui.painter()
                .add(words.with_angle(std::f32::consts::FRAC_PI_2));
            response.on_hover_text("Show this pane").clicked()
        })
        .inner
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect};
    use starvizion_model::VizletId;

    use super::*;

    /// The Editor view on a 1200 × 800 screen, its parts empty.
    #[derive(Default)]
    struct Bench {
        context: egui::Context,
        shell: Shell,
        widths: PanelWidths,
    }

    impl Bench {
        /// Draws it around `tab`. Returns the parts drawn.
        fn frame(&mut self, tab: Option<EditorTab>, events: Vec<Event>) -> Vec<EditorPart> {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
                events,
                ..RawInput::default()
            };
            let mut drawn = Vec::new();
            let mut output = self.context.run_ui(input, |ui| {
                drawn.clear();
                show(ui, tab, &mut self.shell, &mut self.widths, |ui, part| {
                    ui.take_available_space();
                    drawn.push(part);
                });
            });
            output.textures_delta.clear();
            drawn
        }

        fn click(&mut self, tab: Option<EditorTab>, pos: Pos2) {
            self.frame(tab, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                let event = Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                self.frame(tab, vec![event]);
            }
        }
    }

    const INPUT_SOURCES: EditorPart = EditorPart::Left(LeftPane::InputSources);

    #[test]
    fn the_right_pane_starts_folded_and_its_strip_opens_it() {
        let mut bench = Bench::default();
        let tab = Some(EditorTab::Vizlet(VizletId::generate()));
        assert_eq!(
            bench.frame(tab, Vec::new()),
            [INPUT_SOURCES, EditorPart::Centre]
        );

        bench.click(tab, egui::pos2(1190.0, 400.0));

        assert!(!bench.shell.right_folded);
        assert_eq!(
            bench.frame(tab, Vec::new()),
            [INPUT_SOURCES, EditorPart::SelectedNode, EditorPart::Centre]
        );
    }

    #[test]
    fn with_no_tab_open_the_right_pane_is_the_library_and_then_as_it_was_left() {
        let mut bench = Bench::default();
        assert_eq!(
            bench.frame(None, Vec::new()),
            [INPUT_SOURCES, EditorPart::Library, EditorPart::Centre]
        );
        assert!(bench.shell.right_folded);

        bench.shell.right_folded = false;
        bench.shell.right_tab = RightTab::VizletWindow;
        bench.frame(None, Vec::new());
        let tab = Some(EditorTab::Vizlet(VizletId::generate()));
        assert_eq!(
            bench.frame(tab, Vec::new()),
            [INPUT_SOURCES, EditorPart::VizletWindow, EditorPart::Centre]
        );
    }

    #[test]
    fn the_left_pane_folds_with_its_arrow_and_keeps_its_width() {
        let mut bench = Bench::default();
        let tab = Some(EditorTab::Vizlet(VizletId::generate()));
        for _ in 0..2 {
            bench.frame(tab, Vec::new());
        }
        let width = bench.widths.left.expect("the pane was drawn");

        bench.click(tab, egui::pos2(width - 14.0, 12.0));

        assert!(bench.shell.left_folded);
        assert_eq!(bench.frame(tab, Vec::new()), [EditorPart::Centre]);
        assert_eq!(bench.widths.left, Some(width));

        bench.click(tab, egui::pos2(10.0, 400.0));
        assert!(!bench.shell.left_folded);
    }

    #[test]
    fn a_tab_that_is_no_graph_has_its_own_left_pane_and_no_right_pane() {
        let mut bench = Bench::default();
        bench.shell.right_folded = false;
        let vizlet = VizletId::generate();
        let graph = Some(EditorTab::Vizlet(vizlet));
        let engram = starvizion_model::EngramId::generate();
        let other = Some(EditorTab::Engram { vizlet, engram });
        let before = bench.frame(graph, Vec::new());

        assert_eq!(
            bench.frame(other, Vec::new()),
            [EditorPart::Left(LeftPane::Shapes), EditorPart::Centre]
        );

        assert_eq!(bench.frame(graph, Vec::new()), before);
        assert!(before.contains(&EditorPart::SelectedNode));
    }
}
