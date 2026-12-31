//! The HoloFrame Editor (`docs/ui-layout.md`, The HoloFrame Editor; D113): a tab with a graph of one HoloFrame.
//! Its own node is joined by a line to each Vizlet in it, and the left pane lists the Vizlets to put in. To be on
//! the graph is to be in the HoloFrame, so no Vizlet is loose there, and the lines have no pieces to pull at.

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
    GraphPosition, HoloFrame, HoloFrameId, HoloFrameNode, Library, SwitchedOn, VizletId,
};

use super::graph_place::{self, GraphView, Place};
use super::selection::Click;
use crate::card::{self, CARD, Renaming};
use crate::card_pictures::{PictureOf, Shown};
use crate::graph_view::Tint;
use crate::holoframe_cards::{self, DraggedVizlet, HoloFrameAction};
use crate::pieces::{self, CLOSE_SIZE};
use crate::theme;

/// The title bar of the HoloFrame's node (`docs/mockups/StarVizion_Mockup_v2_Graph.html`), dark in every theme as
/// those of the other nodes are.
const TITLE_BAR: Color32 = Color32::from_rgb(0x1C, 0x5E, 0x6B);
/// How high the name on a title bar is.
const TITLE: f32 = 20.0;
/// How wide a line is, and the farthest its ends run straight on.
const LINE: f32 = 2.0;
const BEND: f32 = 80.0;
/// A line of the left pane, and the picture on it.
const ROW: f32 = 48.0;
const THUMBNAIL: f32 = 40.0;
/// The room for "+" or "✔" at the end of a line.
const ROW_END: f32 = 30.0;

/// What the tab of one HoloFrame keeps between frames.
pub(super) struct HoloFrameEditor {
    snarl: Snarl<HoloFrameNode>,
    view: GraphView,
    /// The Vizlet that Delete takes out.
    selected: Option<VizletId>,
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
        (library, on): (&Library, &SwitchedOn),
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
            is_on: on.has_holoframe(holoframe.id()),
            picture_of,
            view: &mut self.view,
            area,
            hidden_modifiers: Some(hidden_modifiers),
            selected: self.selected,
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
            .map(|(id, node)| (id, node.value))
            .collect();
        for &(id, node) in &shown {
            if !holoframe.nodes().any(|(there, _)| there == node) {
                self.snarl.remove_node(id);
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
        let stays = |vizlet: &VizletId| holoframe.has(*vizlet);
        self.selected = self.selected.filter(stays);
    }

    /// A click on a Vizlet's node selects it, one anywhere else selects none, and a double-click opens the Vizlet.
    fn select(&mut self, ui: &Ui, clicked: Option<HoloFrameNode>, done: &mut Done) {
        let vizlet = match clicked {
            Some(HoloFrameNode::Vizlet(vizlet)) => Some(vizlet),
            Some(HoloFrameNode::HoloFrame) | None => None,
        };
        if self.selected != vizlet {
            self.selected = vizlet;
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

    /// A Vizlet from the left pane that was let go on the graph.
    fn dropped(&self, ui: &Ui, area: Rect, holoframe: &HoloFrame) -> Option<HoloFrameAction> {
        let vizlet = holoframe_cards::dropped_on(ui, area, |vizlet| !holoframe.has(vizlet))?;
        let pointer = ui.input(|input| input.pointer.interact_pos())?;
        let Pos2 { x, y } = self.view.to_screen().inverse() * pointer;
        let at = Some(GraphPosition { x, y });
        Some(HoloFrameAction::PutIn(holoframe.id(), vizlet, at))
    }

    fn delete_key(&self, ui: &Ui, holoframe: &HoloFrame, focus: bool) -> Option<HoloFrameAction> {
        let vizlet = self.selected.filter(|_| focus)?;
        let is_typing = ui.memory(|memory| memory.focused().is_some());
        let pressed =
            ui.input(|input| input.key_pressed(Key::Delete) || input.key_pressed(Key::Backspace));
        (pressed && !is_typing).then(|| HoloFrameAction::TakeOut(holoframe.id(), vizlet))
    }
}

/// Draws one frame of the graph.
struct Viewer<'a, 'p> {
    holoframe: &'a HoloFrame,
    library: &'a Library,
    is_on: bool,
    picture_of: &'a mut PictureOf<'p>,
    view: &'a mut GraphView,
    /// Where the graph is, on screen.
    area: Rect,
    /// Ctrl, Shift and Alt, until egui-snarl has looked for them.
    hidden_modifiers: Option<egui::Modifiers>,
    selected: Option<VizletId>,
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
        let vizlets = self
            .frames
            .iter()
            .filter(|(node, _)| **node != HoloFrameNode::HoloFrame);
        let lines = vizlets.map(|(_, node)| line(own.right_center(), node.left_center(), stroke));
        painter.set(*place, Shape::Vec(lines.collect()));
    }

    /// The HoloFrame's name, which a double-click has typed anew.
    fn own_title(&mut self, ui: &mut Ui) {
        let (id, name) = (self.holoframe.id(), &self.holoframe.name);
        let (rect, _) = ui.allocate_exact_size(vec2(CARD, TITLE), Sense::hover());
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

    /// A Vizlet's name, and the × that takes it out.
    fn vizlet_title(&mut self, ui: &mut Ui, vizlet: VizletId) {
        let name = self.library.vizlet_name(vizlet).unwrap_or("Unnamed");
        let (rect, _) = ui.allocate_exact_size(vec2(CARD, TITLE), Sense::hover());
        let (words, end) = rect.split_left_right_at_x(rect.right() - TITLE);
        title(ui, words, name, OPENS);
        let cross = Rect::from_center_size(end.center(), Vec2::splat(CLOSE_SIZE));
        let id = Id::unique(("holoframe_take_out", self.holoframe.id(), vizlet));
        let hint = format!("Take {name} out of this HoloFrame");
        let button = card::button_over(ui, cross, id, &hint);
        pieces::paint_close(ui.painter(), cross, button.hovered() || button.has_focus());
        if button.clicked() {
            let id = self.holoframe.id();
            let take_out = HoloFrameAction::TakeOut(id, vizlet);
            self.done.actions.push(take_out);
        }
    }

    /// ON or OFF with its button, and how many Vizlets are in it.
    fn own_body(&mut self, ui: &mut Ui) {
        let size = vec2(holoframe_cards::SWITCH, holoframe_cards::HEADER);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let id = self.holoframe.id();
        if holoframe_cards::switch_button(ui, rect, id, self.is_on) {
            let switch = HoloFrameAction::Switch(id, !self.is_on);
            self.done.actions.push(switch);
        }
        ui.weak(match self.holoframe.vizlets().len() {
            0 => "Drag Vizlets here".to_owned(),
            1 => "1 Vizlet".to_owned(),
            several => format!("{several} Vizlets"),
        });
    }

    fn vizlet_body(&mut self, ui: &mut Ui, vizlet: VizletId) {
        let (rect, picture) = ui.allocate_exact_size(Vec2::splat(CARD), Sense::hover());
        let still = (self.picture_of)(Shown::Item(vizlet.into()));
        card::paint_poster(ui, rect, still.as_ref(), CornerRadius::ZERO);
        picture.on_hover_text(OPENS);
    }
}

const OPENS: &str = "Double-click to open this Vizlet in a tab of its own";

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
        match snarl[node] {
            HoloFrameNode::HoloFrame => self.own_title(ui),
            HoloFrameNode::Vizlet(vizlet) => self.vizlet_title(ui, vizlet),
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
        ui.vertical(|ui| match snarl[node] {
            HoloFrameNode::HoloFrame => self.own_body(ui),
            HoloFrameNode::Vizlet(vizlet) => self.vizlet_body(ui, vizlet),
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
        let node = snarl[node];
        self.frames.insert(node, rect);
        let to_graph = self.view.to_screen().inverse();
        if self.click.is_some_and(|at| rect.contains(to_graph * at)) {
            self.clicked = Some(node);
        }
        if self.selected.map(HoloFrameNode::Vizlet) == Some(node) {
            let line = (2.0, theme::palette(ui.ctx()).selected);
            let outline = rect.expand(2.0);
            ui.painter()
                .rect_stroke(outline, 6.0, line, StrokeKind::Outside);
        }
    }
}

/// The left pane: every Vizlet the user has, to be dragged onto the graph or put in with its +.
pub(super) fn vizlets(
    ui: &mut Ui,
    holoframe: &HoloFrame,
    library: &Library,
    picture_of: &mut PictureOf<'_>,
) -> Option<HoloFrameAction> {
    let vizlets = library.vizlet_names();
    let mut vizlets: Vec<(&str, VizletId)> = vizlets.map(|(id, name)| (name, id)).collect();
    if vizlets.is_empty() {
        ui.weak("No Vizlets yet.");
        return None;
    }
    vizlets.sort_unstable_by_key(|&(name, _)| name);
    let mut put_in = None;
    egui::ScrollArea::vertical()
        .id_salt("holoframe_vizlets")
        .auto_shrink(false)
        .show_rows(ui, ROW, vizlets.len(), |ui, rows| {
            for &(name, id) in &vizlets[rows] {
                let picture = picture_of(Shown::Item(id.into()));
                if row(ui, (id, name), holoframe.has(id), picture.as_ref()) {
                    put_in = Some(HoloFrameAction::PutIn(holoframe.id(), id, None));
                }
            }
        });
    if let Some(dragged) = egui::DragAndDrop::payload::<DraggedVizlet>(ui.ctx()) {
        card::paint_dragged(ui.ctx(), &dragged.name);
    }
    put_in
}

/// One Vizlet of the left pane. Returns whether its + was clicked.
fn row(
    ui: &mut Ui,
    (id, name): (VizletId, &str),
    is_in: bool,
    picture: Option<&egui::TextureHandle>,
) -> bool {
    let size = vec2(ui.available_width(), ROW);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    // WHY: an id of its own, so a line scrolled out of view while it is dragged stays dragged.
    let line = ui.interact(rect, Id::unique(("holoframe_vizlet", id)), Sense::drag());
    let at = pos2(rect.left(), rect.center().y - THUMBNAIL / 2.0);
    let thumbnail = Rect::from_min_size(at, Vec2::splat(THUMBNAIL));
    card::paint_poster(ui, thumbnail, picture, CornerRadius::same(4));
    let (words, end) = rect.split_left_right_at_x(rect.right() - ROW_END);
    let words = words.with_min_x(thumbnail.right() + ui.spacing().item_spacing.x);
    let layout = Layout::left_to_right(Align::Center);
    let mut words = ui.new_child(UiBuilder::new().max_rect(words).layout(layout));
    words.add(Label::new(name).selectable(false).truncate());
    // WHY: a child of its own, as what is put on `ui` itself moves the next line of the list.
    let place = Rect::from_center_size(end.center(), Vec2::splat(ROW_END - 6.0));
    let mut end = ui.new_child(UiBuilder::new().max_rect(place));
    if is_in {
        let mark = Label::new(RichText::new("✔").weak()).selectable(false);
        end.add_sized(place.size(), mark)
            .on_hover_text("It is in this HoloFrame");
        return false;
    }
    if line.drag_started() {
        let name = name.to_owned();
        egui::DragAndDrop::set_payload(ui.ctx(), DraggedVizlet { id, name });
    }
    line.on_hover_text("Drag it onto the graph to put it in this HoloFrame");
    end.add_sized(place.size(), egui::Button::new("+"))
        .on_hover_text("Put it in this HoloFrame")
        .clicked()
}
