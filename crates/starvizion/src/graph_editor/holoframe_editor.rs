//! The HoloFrame Editor (`docs/ui-layout.md`, The HoloFrame Editor; D113): a tab with a graph of one HoloFrame.
//! It runs from left to right, as a Vizlet's graph does (D117): a line goes from the right of each Vizlet in it, and of
//! each plugin whose states show and hide them, to the left of its own node. The left pane (`holoframe_pane.rs`) lists
//! what can be put in. To be on the graph is to be in the HoloFrame, so nothing is loose there, and the lines have no
//! pieces to pull at.

use std::collections::HashMap;

use eframe::egui::{
    self, Align, Color32, CornerRadius, Id, Key, Label, Layout, Painter, Pos2, Rect, RichText,
    Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2,
    emath::TSTransform,
    epaint::{CubicBezierShape, PathStroke},
    layers::ShapeIdx,
    pos2, vec2,
};
use egui_snarl::ui::{BackgroundPattern, PinInfo, SnarlPin, SnarlStyle, SnarlViewer, SnarlWidget};
use egui_snarl::{InPin, NodeId as SnarlId, OutPin, Snarl};
use starvizion_model::{
    GraphPosition, HoloFrame, HoloFrameId, HoloFrameNode, Library, ShowKind, ShowWhen, VizletId,
};

use super::graph_place::{self, GraphView, Place};
use super::holoframe_pane::DraggedPlugin;
use super::remove;
use super::selection::Click;
use super::title_bar::{self, BUTTON_ROW, NAME_ROW};
use crate::card::{self, CARD, INSET, Renaming};
use crate::card_pictures::{PictureOf, Shown};
use crate::graph_view::Tint;
use crate::holoframe_cards::{self, HoloFrameAction};
use crate::plugins::Plugins;
use crate::show_when_rows;
use crate::theme::{self, POSTER};
use crate::vizlet_windows::{HoloFrameState, VizletWindows};

/// The title bar of the HoloFrame's node (`docs/mockups/StarVizion_Mockup_v2_Graph.html`), dark in every theme as
/// those of the other nodes are.
const TITLE_BAR: Color32 = Color32::from_rgb(0x1C, 0x5E, 0x6B);
/// Between the two badges on it.
const BADGE_GAP: f32 = 4.0;
/// How wide a line is, and the farthest its ends run straight on.
const LINE: f32 = 2.0;
const BEND: f32 = 80.0;

/// What the tab of one HoloFrame keeps between frames.
pub(super) struct HoloFrameEditor {
    snarl: Snarl<HoloFrameNode>,
    view: GraphView,
    /// The Vizlet or plugin that Delete takes out.
    selected: Option<HoloFrameNode>,
    renaming: Option<Renaming<HoloFrameId>>,
    /// Where the nodes were last drawn, in graph space.
    frames: HashMap<HoloFrameNode, Rect>,
}

/// What the user did there.
#[derive(Default)]
pub(super) struct Done {
    pub(super) actions: Vec<HoloFrameAction>,
    /// Why a name was refused.
    pub(super) refused: Option<String>,
}

impl HoloFrameEditor {
    /// The editor of a HoloFrame whose tab was just opened, its view where it was left.
    pub(super) fn new(left_at: Option<Place>) -> HoloFrameEditor {
        HoloFrameEditor {
            snarl: Snarl::new(),
            view: GraphView::new(left_at),
            selected: None,
            renaming: None,
            frames: HashMap::new(),
        }
    }

    pub(super) fn place(&self) -> Option<Place> {
        self.view.place()
    }

    #[cfg(test)]
    pub(super) fn own_width(&self) -> f32 {
        self.frames[&HoloFrameNode::HoloFrame].width()
    }

    /// Has the name typed anew on the HoloFrame's node, and brings that into view.
    pub(super) fn start_renaming(&mut self, holoframe: &HoloFrame) {
        self.renaming = Some(Renaming::new(holoframe.id(), &holoframe.name));
        if let Some(&node) = self.frames.get(&HoloFrameNode::HoloFrame) {
            self.view.bring_into_view(node);
        }
    }

    /// The graph. Only the tab in `focus` takes the Delete key.
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        holoframe: &HoloFrame,
        (library, plugins, windows): (&Library, Plugins<'_>, &VizletWindows),
        picture_of: &mut PictureOf<'_>,
        focus: bool,
    ) -> Done {
        self.sync(holoframe);
        // WHY: a selectable label takes the drag, so a node could not be moved by its name.
        ui.style_mut().interaction.selectable_labels = false;
        let id = ui.make_persistent_id(("holoframe_graph", holoframe.id()));
        let frame = graph_place::Frame::of(ui);
        let area = frame.graph;
        let click = Click::of(ui).filter(|click| area.contains(click.at));
        // WHY: with Ctrl or Shift egui-snarl would select nodes, and keep that to itself.
        let hidden_modifiers = ui.input_mut(|input| std::mem::take(&mut input.modifiers));
        self.frames.clear();
        let mut viewer = Viewer {
            holoframe,
            library,
            plugins,
            state: windows.holoframe(holoframe.id()),
            picture_of,
            view: &mut self.view,
            area,
            hidden_modifiers: Some(hidden_modifiers),
            selected: self.selected.as_ref(),
            renaming: &mut self.renaming,
            frames: &mut self.frames,
            click: click.map(|click| click.at),
            clicked: None,
            lines: None,
            done: Done::default(),
        };
        let mut graph_ui = ui.new_child(UiBuilder::new().max_rect(area));
        graph_ui.set_clip_rect(area.intersect(ui.clip_rect()));
        let widget = SnarlWidget::new().id(id).style(super::graph_style(ui));
        widget.show(&mut self.snarl, &mut viewer, &mut graph_ui);
        viewer.draw_lines(ui);
        let (clicked, mut done) = (viewer.clicked, viewer.done);
        if click.is_some() {
            self.select(ui, clicked, &mut done);
        }
        self.keep_in_view(ui, id, &frame);
        done.actions.extend(self.moves(holoframe));
        done.actions.extend(self.dropped(ui, area, holoframe));
        done.actions.extend(self.delete_key(ui, holoframe, focus));
        done
    }

    /// Makes the graph show what is in `holoframe`, where it is.
    fn sync(&mut self, holoframe: &HoloFrame) {
        let shown: Vec<(SnarlId, HoloFrameNode)> = self
            .snarl
            .nodes_ids_data()
            .map(|(id, node)| (id, node.value.clone()))
            .collect();
        for (id, node) in &shown {
            if !holoframe.nodes().any(|(there, _)| there == *node) {
                self.snarl.remove_node(*id);
            }
        }
        for (node, GraphPosition { x, y }) in holoframe.nodes() {
            let at = pos2(x, y);
            let known = shown.iter().find(|(_, other)| *other == node);
            match known.and_then(|&(id, _)| self.snarl.get_node_info_mut(id)) {
                Some(info) => info.pos = at,
                None => {
                    self.snarl.insert_node(at, node);
                }
            }
        }
        let stays = |node: &HoloFrameNode| holoframe.nodes().any(|(there, _)| there == *node);
        self.selected = self.selected.take().filter(stays);
    }

    /// A click on a Vizlet's or a plugin's node selects it, one anywhere else selects none, and a double-click opens
    /// the Vizlet.
    fn select(&mut self, ui: &Ui, clicked: Option<HoloFrameNode>, done: &mut Done) {
        let node = clicked.filter(|node| *node != HoloFrameNode::HoloFrame);
        let vizlet = match node {
            Some(HoloFrameNode::Vizlet(vizlet)) => Some(vizlet),
            _ => None,
        };
        if self.selected != node {
            self.selected = node;
            // WHY: the outline is drawn with the nodes, before this.
            ui.ctx().request_repaint();
        }
        let double = |input: &egui::InputState| {
            let button = egui::PointerButton::Primary;
            input.pointer.button_double_clicked(button)
        };
        if ui.input(double) {
            done.actions.extend(vizlet.map(HoloFrameAction::OpenVizlet));
        }
    }

    fn keep_in_view(&mut self, ui: &mut Ui, id: Id, frame: &graph_place::Frame) {
        let nodes = self.frames.values();
        let nodes = nodes.fold(Rect::NOTHING, |all, node| all.union(*node));
        if self.view.nodes_drawn(nodes) {
            ui.ctx().request_repaint();
        }
        self.view.controls(ui, id, frame);
    }

    /// The nodes that were just dragged, for `holoframe` to have them there.
    fn moves(&self, holoframe: &HoloFrame) -> Vec<HoloFrameAction> {
        let mut moves = Vec::new();
        for (node, before) in holoframe.nodes() {
            let mut shown = self.snarl.nodes_pos();
            let Some((at, _)) = shown.find(|(_, other)| **other == node) else {
                continue;
            };
            let now = GraphPosition { x: at.x, y: at.y };
            if now != before {
                moves.push(HoloFrameAction::Move(holoframe.id(), node, now));
            }
        }
        moves
    }

    /// A Vizlet or a plugin from the left pane that was let go on the graph.
    fn dropped(&self, ui: &Ui, area: Rect, holoframe: &HoloFrame) -> Option<HoloFrameAction> {
        let pointer = ui.input(|input| input.pointer.interact_pos())?;
        let Pos2 { x, y } = self.view.to_screen().inverse() * pointer;
        let at = Some(GraphPosition { x, y });
        let id = holoframe.id();
        if let Some(vizlet) = holoframe_cards::dropped_on(ui, area, |vizlet| !holoframe.has(vizlet))
        {
            return Some(HoloFrameAction::PutIn(id, vizlet, at));
        }
        let is_new = |plugin: &DraggedPlugin| !holoframe.plugins().any(|id| id == plugin.id);
        let plugin = holoframe_cards::dropped(ui, area, is_new)?;
        let (plugin, state) = (plugin.id.clone(), plugin.only_state.clone());
        Some(HoloFrameAction::PutPluginIn(id, plugin, state, at))
    }

    fn delete_key(&self, ui: &Ui, holoframe: &HoloFrame, focus: bool) -> Option<HoloFrameAction> {
        let selected = self.selected.as_ref().filter(|_| focus)?;
        let is_typing = ui.memory(|memory| memory.focused().is_some());
        let pressed =
            ui.input(|input| input.key_pressed(Key::Delete) || input.key_pressed(Key::Backspace));
        if !pressed || is_typing {
            return None;
        }
        match selected {
            HoloFrameNode::HoloFrame => None,
            HoloFrameNode::Plugin(plugin) => {
                let plugin = plugin.clone();
                Some(HoloFrameAction::TakePluginOut(holoframe.id(), plugin))
            }
            HoloFrameNode::Vizlet(vizlet) => {
                Some(HoloFrameAction::TakeOut(holoframe.id(), *vizlet))
            }
        }
    }
}

/// Draws one frame of the graph.
struct Viewer<'a, 'p> {
    holoframe: &'a HoloFrame,
    library: &'a Library,
    plugins: Plugins<'a>,
    state: HoloFrameState,
    picture_of: &'a mut PictureOf<'p>,
    view: &'a mut GraphView,
    /// Where the graph is, on screen.
    area: Rect,
    /// Ctrl, Shift and Alt, until egui-snarl has looked for them.
    hidden_modifiers: Option<egui::Modifiers>,
    selected: Option<&'a HoloFrameNode>,
    renaming: &'a mut Option<Renaming<HoloFrameId>>,
    frames: &'a mut HashMap<HoloFrameNode, Rect>,
    /// Where the graph was clicked, on screen.
    click: Option<Pos2>,
    clicked: Option<HoloFrameNode>,
    /// The place kept for the lines, behind the nodes.
    lines: Option<(Painter, ShapeIdx)>,
    done: Done,
}

impl Viewer<'_, '_> {
    /// Draws the lines, now that it is known where the nodes are.
    fn draw_lines(&self, ui: &Ui) {
        let own = self.frames.get(&HoloFrameNode::HoloFrame);
        let (Some((painter, place)), Some(own)) = (&self.lines, own) else {
            return;
        };
        let stroke = Stroke::new(LINE, ui.visuals().weak_text_color());
        let lines = self.frames.iter().filter_map(|(node, rect)| match node {
            HoloFrameNode::HoloFrame => None,
            HoloFrameNode::Plugin(_) | HoloFrameNode::Vizlet(_) => {
                Some(line(rect.right_center(), own.left_center(), stroke))
            }
        });
        painter.set(*place, Shape::Vec(lines.collect()));
    }

    /// The HoloFrame's name, which a double-click has typed anew, and the badges that say what it is.
    fn own_title(&mut self, ui: &mut Ui) {
        let (id, name) = (self.holoframe.id(), &self.holoframe.name);
        let size = vec2(CARD + INSET + badges_width(ui), NAME_ROW);
        let (bar, _) = ui.allocate_exact_size(size, Sense::hover());
        let (rect, badges) = bar.split_left_right_at_x(bar.left() + CARD);
        paint_badges(ui, badges.with_min_x(badges.left() + INSET), self.state);
        if self.renaming.is_none() {
            let title = title(ui, rect, name, "Double-click to rename");
            if title.double_clicked() {
                *self.renaming = Some(Renaming::new(id, name));
            }
            return;
        }
        let typed = card::name(ui, rect, (id, name), self.renaming);
        match typed.map(|typed| self.library.new_name_of_holoframe(self.holoframe, &typed)) {
            Some(Ok(new)) => {
                let renamed = new.map(|new| HoloFrameAction::Rename(id, new));
                self.done.actions.extend(renamed);
            }
            Some(Err(error)) => self.done.refused = Some(error.to_string()),
            None => {}
        }
    }

    /// The name of a Vizlet or a plugin, and under it Remove with the id `remove_id`, which asks for `take_out`.
    fn title_with_remove(
        &mut self,
        ui: &mut Ui,
        (name, hint): (&str, &str),
        (remove_id, take_out): (Id, HoloFrameAction),
    ) {
        title_bar::rows(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(CARD, NAME_ROW), Sense::hover());
            title(ui, rect, name, hint);
            let button = |ui: &mut Ui| remove::button(ui, remove_id);
            if title_bar::row(ui, BUTTON_ROW, button).clicked() {
                self.done.actions.push(take_out);
            }
        });
    }

    /// How many Vizlets are in it, and how its plugins' states show or hide them.
    fn own_body(&mut self, ui: &mut Ui) {
        ui.weak(match self.holoframe.vizlets().len() {
            0 => "Drag Vizlets here".to_owned(),
            1 => "1 Vizlet".to_owned(),
            several => format!("{several} Vizlets"),
        });
        if self.holoframe.plugins().next().is_none() {
            return;
        }
        let mut when = self.holoframe.show_when.clone();
        let kinds = [ShowKind::ShowWhile, ShowKind::HideWhile];
        show_when_rows::kinds(ui, &mut when.kind, &kinds);
        if when.states().is_empty() {
            ui.weak("Tick a state of a plugin");
        }
        self.set_when(when);
    }

    /// The states of a plugin, for the user to tick.
    fn plugin_body(&mut self, ui: &mut Ui, plugin: &str) {
        ui.set_width(CARD);
        let mut when = self.holoframe.show_when.clone();
        match self.plugins.get(plugin) {
            Some(plugin) => show_when_rows::states(ui, plugin.description(), &mut when),
            None => {
                ui.weak("StarVizion does not have this plugin.");
            }
        }
        show_when_rows::unknown(ui, self.plugins, &mut when, |state| state.plugin == plugin);
        self.set_when(when);
    }

    fn set_when(&mut self, when: ShowWhen) {
        if when != self.holoframe.show_when {
            let action = HoloFrameAction::SetShowWhen(self.holoframe.id(), when);
            self.done.actions.push(action);
        }
    }

    fn vizlet_body(&mut self, ui: &mut Ui, vizlet: VizletId) {
        let (rect, picture) = ui.allocate_exact_size(Vec2::splat(CARD), Sense::hover());
        let still = (self.picture_of)(Shown::Item(vizlet.into()));
        card::paint_poster(ui, rect, still.as_ref(), CornerRadius::ZERO);
        picture.on_hover_text(OPENS);
    }
}

const OPENS: &str = "Double-click to open this Vizlet in a tab of its own";

/// The badge beside ON while the HoloFrame is hidden.
const HIDDEN: &str = "hidden";

/// The room for the badges on the HoloFrame's title bar: for the most there can be, so that the name and the node keep
/// their width whatever it is.
fn badges_width(ui: &Ui) -> f32 {
    let width = |word| card::badge_size(ui, word).x;
    let [off, on] = [false, true].map(|is_on| width(card::state_words(is_on, false).0));
    off.max(on + BADGE_GAP + width(HIDDEN))
}

/// OFF, ON, or ON and "hidden", from the left of `room`.
fn paint_badges(ui: &Ui, room: Rect, state: HoloFrameState) {
    let (word, colour) = card::state_words(state != HoloFrameState::Off, false);
    let top = room.center().y - card::badge_size(ui, word).y / 2.0;
    let at = pos2(room.left(), top);
    let first = card::paint_badge_at(ui, at, word, colour, POSTER.badge);
    if state.is_hidden() {
        let at = pos2(first.right() + BADGE_GAP, top);
        card::paint_badge_at(ui, at, HIDDEN, colour, POSTER.badge);
    }
}

/// A name on a title bar, cut to fit `rect`.
fn title(ui: &mut Ui, rect: Rect, name: &str, hint: &str) -> egui::Response {
    let layout = Layout::left_to_right(Align::Center);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(rect).layout(layout));
    let name = RichText::new(name).strong().color(Color32::WHITE);
    let label = Label::new(name).truncate().sense(Sense::click());
    ui.add(label).on_hover_text(hint)
}

/// A line from the right of one node to the left of another.
fn line(from: Pos2, to: Pos2, stroke: Stroke) -> Shape {
    let bend = vec2((from.distance(to) / 2.0).min(BEND), 0.0);
    let points = [from, from + bend, to - bend, to];
    let none = Color32::TRANSPARENT;
    CubicBezierShape::from_points_stroke(points, false, none, PathStroke::from(stroke)).into()
}

impl SnarlViewer<HoloFrameNode> for Viewer<'_, '_> {
    fn title(&mut self, _node: &HoloFrameNode) -> String {
        // WHY: only egui-snarl's own title bar asks, and `show_header` takes its place.
        String::new()
    }

    fn header_frame(
        &mut self,
        default: egui::Frame,
        node: SnarlId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        snarl: &Snarl<HoloFrameNode>,
    ) -> egui::Frame {
        default.fill(match snarl[node] {
            HoloFrameNode::HoloFrame => TITLE_BAR,
            HoloFrameNode::Plugin(_) => super::tint_colour(Tint::Plugin),
            HoloFrameNode::Vizlet(_) => super::tint_colour(Tint::Vizlet),
        })
    }

    fn show_header(
        &mut self,
        node: SnarlId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        ui: &mut Ui,
        snarl: &mut Snarl<HoloFrameNode>,
    ) {
        let id = self.holoframe.id();
        match &snarl[node] {
            HoloFrameNode::HoloFrame => title_bar::rows(ui, |ui| {
                self.own_title(ui);
                let asked = holoframe_cards::switches(ui, self.holoframe, self.state);
                self.done.actions.extend(asked);
            }),
            HoloFrameNode::Plugin(plugin) => {
                let known = self.plugins.get(plugin);
                let name = known.map_or(plugin, |known| &known.description().name);
                let remove = Id::unique(("holoframe_take_plugin_out", id, plugin));
                let take_out = HoloFrameAction::TakePluginOut(id, plugin.clone());
                let hint = "Its states show and hide this HoloFrame's Vizlets";
                self.title_with_remove(ui, (name, hint), (remove, take_out));
            }
            HoloFrameNode::Vizlet(vizlet) => {
                let name = self.library.vizlet_name(*vizlet).unwrap_or("Unnamed");
                let remove = Id::unique(("holoframe_take_out", id, *vizlet));
                let take_out = HoloFrameAction::TakeOut(id, *vizlet);
                self.title_with_remove(ui, (name, OPENS), (remove, take_out));
            }
        }
    }

    fn inputs(&mut self, _node: &HoloFrameNode) -> usize {
        0
    }

    fn show_input(
        &mut self,
        _pin: &InPin,
        _ui: &mut Ui,
        _snarl: &mut Snarl<HoloFrameNode>,
    ) -> impl SnarlPin + 'static {
        // WHY: no node has pins, so this is never drawn; the trait wants it.
        PinInfo::circle()
    }

    fn outputs(&mut self, _node: &HoloFrameNode) -> usize {
        0
    }

    fn show_output(
        &mut self,
        _pin: &OutPin,
        _ui: &mut Ui,
        _snarl: &mut Snarl<HoloFrameNode>,
    ) -> impl SnarlPin + 'static {
        PinInfo::circle()
    }

    fn has_body(&mut self, _node: &HoloFrameNode) -> bool {
        true
    }

    fn show_body(
        &mut self,
        node: SnarlId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        ui: &mut Ui,
        snarl: &mut Snarl<HoloFrameNode>,
    ) {
        ui.vertical(|ui| match &snarl[node] {
            HoloFrameNode::HoloFrame => self.own_body(ui),
            HoloFrameNode::Plugin(plugin) => self.plugin_body(ui, plugin),
            HoloFrameNode::Vizlet(vizlet) => self.vizlet_body(ui, *vizlet),
        });
    }

    fn draw_background(
        &mut self,
        background: Option<&BackgroundPattern>,
        viewport: &Rect,
        snarl_style: &SnarlStyle,
        style: &egui::Style,
        painter: &Painter,
        _snarl: &Snarl<HoloFrameNode>,
    ) {
        if let Some(modifiers) = self.hidden_modifiers.take() {
            painter.ctx().input_mut(|input| input.modifiers = modifiers);
        }
        if let Some(background) = background {
            background.draw(viewport, snarl_style, style, painter);
        }
        self.lines = Some((painter.clone(), painter.add(Shape::Noop)));
    }

    fn current_transform(
        &mut self,
        to_global: &mut TSTransform,
        _snarl: &mut Snarl<HoloFrameNode>,
    ) {
        *to_global = self.view.draw_at(*to_global, self.area);
    }

    /// Called for each node in drawing order, so the last one under a click is the one in front.
    fn final_node_rect(
        &mut self,
        node: SnarlId,
        rect: Rect,
        ui: &mut Ui,
        snarl: &mut Snarl<HoloFrameNode>,
    ) {
        let node = &snarl[node];
        self.frames.insert(node.clone(), rect);
        let to_graph = self.view.to_screen().inverse();
        if self.click.is_some_and(|at| rect.contains(to_graph * at)) {
            self.clicked = Some(node.clone());
        }
        if self.selected == Some(node) {
            let line = (2.0, theme::palette(ui.ctx()).selected);
            let outline = rect.expand(2.0);
            ui.painter()
                .rect_stroke(outline, 6.0, line, StrokeKind::Outside);
        }
    }
}

#[cfg(test)]
mod tests {
    use starvizion_model::WindowPosition;

    use super::*;
    use crate::fonts::SystemFonts;
    use crate::own_window::OwnWindowsLink;

    /// The two ends of a line.
    type Ends = (Pos2, Pos2);

    /// Draws the graph of `holoframe`. Returns the ends of its lines, in graph space.
    fn draw(editor: &mut HoloFrameEditor, holoframe: &HoloFrame, library: &Library) -> Vec<Ends> {
        draw_at(editor, holoframe, library, 1.0).0
    }

    /// The same at `text_size`, with the words drawn too and where they are in graph space.
    fn draw_at(
        editor: &mut HoloFrameEditor,
        holoframe: &HoloFrame,
        library: &Library,
        text_size: f32,
    ) -> (Vec<Ends>, Vec<(String, Rect)>) {
        let windows = VizletWindows::new(OwnWindowsLink::default(), SystemFonts::none());
        let context = theme::main_window_context();
        context.set_zoom_factor(text_size);
        let mut words = Vec::new();
        let mut lines = Vec::new();
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
                ..egui::RawInput::default()
            };
            let mut output = context.run_ui(input, |ui| {
                let with = (library, Plugins::none(), &windows);
                editor.show(ui, holoframe, with, &mut |_| None, true);
            });
            output.textures_delta.clear();
            let to_graph = editor.view.to_screen().inverse();
            let texts = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    Shape::Text(text) => {
                        let at = text.galley.rect.translate(text.pos.to_vec2());
                        Some((text.galley.text().to_owned(), to_graph * at))
                    }
                    _ => None,
                });
            words = texts.collect();
            let shapes = output.shapes.into_iter().flat_map(|clipped| {
                let Shape::Vec(shapes) = clipped.shape else {
                    return Vec::new();
                };
                shapes
            });
            let curves = shapes.filter_map(|shape| match shape {
                Shape::CubicBezier(curve) => Some(curve.points),
                _ => None,
            });
            lines = curves
                .map(|points| (to_graph * points[0], to_graph * points[3]))
                .collect();
        }
        (lines, words)
    }

    #[test]
    fn the_words_on_every_title_bar_stay_on_it_and_apart_at_every_text_size() {
        let mut library = Library::default();
        let mut holoframe = HoloFrame::new("A name that is much too long for the title bar");
        let mut vizlet = super::super::new_vizlet(&library, WindowPosition::default());
        vizlet.name = "Another that is much too long".to_owned();
        holoframe.put_in(vizlet.id());
        library.insert_vizlet(vizlet);
        holoframe.put_plugin_in("game", None);
        for text_size in [0.9, 1.2, 1.5] {
            let mut editor = HoloFrameEditor::new(None);
            let (_, words) = draw_at(&mut editor, &holoframe, &library, text_size);
            assert_eq!(words.iter().filter(|(text, _)| text == "Remove").count(), 2);
            for frame in editor.frames.values() {
                let on_it = words.iter().filter(|(_, at)| frame.contains(at.center()));
                let on_it: Vec<_> = on_it.collect();
                assert!(on_it.len() >= 2, "{on_it:?}");
                for (index, (text, at)) in on_it.iter().enumerate() {
                    assert!(frame.contains_rect(*at), "{text}: {at:?} in {frame:?}");
                    for (other, over) in &on_it[index + 1..] {
                        let apart = !at.shrink(1.5).intersects(over.shrink(1.5));
                        assert!(apart, "{text} and {other}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_line_goes_from_the_right_of_each_vizlet_and_plugin_to_the_left_of_the_holoframe() {
        let mut library = Library::default();
        let mut holoframe = HoloFrame::new("Racing");
        for _ in 0..3 {
            let vizlet = super::super::new_vizlet(&library, WindowPosition::default());
            holoframe.put_in(vizlet.id());
            library.insert_vizlet(vizlet);
        }
        holoframe.put_plugin_in("game", None);
        let mut editor = HoloFrameEditor::new(None);

        let lines = draw(&mut editor, &holoframe, &library);

        assert_eq!(lines.len(), 4);
        let own = editor.frames[&HoloFrameNode::HoloFrame];
        let others = editor.frames.iter();
        let others = others.filter(|(node, _)| **node != HoloFrameNode::HoloFrame);
        for (node, frame) in others {
            assert!(frame.right() < own.left(), "{node:?} is left of it");
            let starts = |(from, _): &&(Pos2, Pos2)| from.distance(frame.right_center()) < 1.0;
            let (_, to) = lines.iter().find(starts).expect("it has a line");
            assert!(to.distance(own.left_center()) < 1.0, "{node:?}");
        }
        let frames: Vec<Rect> = editor.frames.values().copied().collect();
        for (at, frame) in frames.iter().enumerate() {
            let covers = |other: &Rect| frame.intersects(*other);
            assert!(!frames[at + 1..].iter().any(covers), "none covers another");
        }
    }
}
