//! How a graph connection looks: a jigsaw piece (D43). A pin's name box is the piece. An output's
//! nib sticks out of the right edge of its box; an input's box has the matching hole cut into its
//! left edge, and wires attach at the nib's tip and in the hole. The nib and its colour say what
//! the connection carries. A receiver ends in a dashed drop socket that still shows its hole, so
//! it is clear what fits.
//!
//! Every outline is made of smooth curves: a narrow neck and a rounded head, no sharp corners.

use std::f32::consts::PI;
use std::sync::Arc;

use eframe::egui::{
    self, Color32, Galley, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Style, Ui,
    epaint::PathShape,
    pos2,
    text::{LayoutJob, TextWrapping},
    vec2,
};
use egui_snarl::ui::{PinWireInfo, SnarlPin, SnarlStyle, WireStyle};
use starvizion_model::ValueType;

use crate::graph_view::Nib;

/// The size of a nib, across and down, in graph points.
pub const NIB_SIZE: f32 = 14.0;

/// Space around a name inside its box.
const PADDING: f32 = 6.0;
const CORNER: f32 = 4.0;

/// What a pin is to egui-snarl: where its wires attach, and their colour. The piece itself is
/// drawn with its name ([`show_within`]).
pub struct PieceLook {
    pub nib: Nib,
    /// The nib's tip on an output, the hole's middle on an input.
    pub anchor: Pos2,
    /// A pin with nothing to show and no wire to take: the Synapse node's two halves are drawn
    /// by its first input and first output, and a row hidden under "+ More" has no place.
    pub hidden: bool,
}

impl PieceLook {
    /// A pin drawn somewhere else, at `anchor`.
    pub fn at(nib: Nib, anchor: Pos2) -> PieceLook {
        PieceLook {
            nib,
            anchor,
            hidden: false,
        }
    }

    /// A pin with no place on the node.
    pub fn hidden(nib: Nib, anchor: Pos2) -> PieceLook {
        PieceLook {
            nib,
            anchor,
            hidden: true,
        }
    }
}

/// What the pin is: a piece to plug in, or a slot that takes one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinState {
    /// An output: the nib sticks out.
    Piece,
    /// An input with a piece plugged in: the hole is filled.
    Plugged,
    /// An input with nothing plugged in: the hole shows what fits.
    Empty,
    /// A dashed drop socket: dropping a piece here adds a pin, or fills the only one.
    Socket,
}

/// The colour of what a nib carries (D43).
pub fn colour(nib: Nib) -> Color32 {
    match nib {
        Nib::Value(ValueType::Number) => Color32::from_rgb(0x3D, 0x9B, 0xFF),
        Nib::Value(ValueType::Boolean) => Color32::from_rgb(0xFF, 0xB3, 0x1A),
        Nib::Value(ValueType::Text) => Color32::from_rgb(0xFF, 0x6F, 0xB5),
        Nib::Value(ValueType::Color) => Color32::from_rgb(0xFF, 0x7F, 0x6B),
        Nib::Engram => Color32::from_rgb(0x4F, 0xC5, 0x6B),
        Nib::Drawing => Color32::from_rgb(0xA8, 0x6B, 0xFF),
        Nib::Layer => Color32::from_rgb(0xF2, 0xC1, 0x4E),
    }
}

/// A piece's body: its colour taken well down, so white names read clearly on every colour.
fn body_fill(colour: Color32) -> Color32 {
    let dark = |channel: u8| (f32::from(channel) * 0.32) as u8;
    Color32::from_rgb(dark(colour.r()), dark(colour.g()), dark(colour.b()))
}

impl SnarlPin for PieceLook {
    /// A nib-sized box around the anchor: the wire attaches at its centre, and dragging there
    /// draws a wire.
    fn pin_rect(&self, _x: f32, _y0: f32, _y1: f32, _size: f32) -> Rect {
        let size = if self.hidden { 0.0 } else { NIB_SIZE };
        Rect::from_center_size(self.anchor, vec2(size, size))
    }

    fn draw(
        self,
        snarl_style: &SnarlStyle,
        _style: &Style,
        _rect: Rect,
        _painter: &Painter,
    ) -> PinWireInfo {
        PinWireInfo {
            color: colour(self.nib),
            style: snarl_style.wire_style.unwrap_or(WireStyle::Bezier5),
        }
    }
}

/// A pin as a piece: its name in a box with the nib sticking out on the right (an output) or the
/// hole cut into the left (an input). Returns the box's response, which is dragged to take the
/// piece or to pull it off, and clicked to rename it, and the pin's [`PieceLook`].
///
/// It is `width` across, nib included: the box stretched to it, or the name cut short with "…" to
/// fit. An infinite width leaves the piece sized to its name.
pub fn show_within(
    ui: &mut Ui,
    id: egui::Id,
    label: &str,
    nib: Nib,
    state: PinState,
    width: f32,
) -> (Response, PieceLook) {
    let output = state == PinState::Piece;
    let hole = if output { 0.0 } else { NIB_SIZE };
    let nib_width = if output { NIB_SIZE } else { 0.0 };
    let room = width - hole - 2.0 * PADDING - nib_width;
    let galley = elided(ui, label, room);
    let mut text = galley.size();
    if room.is_finite() {
        text.x = text.x.max(room);
    }
    let (body, text_at, look) = place(ui, text, nib, state);
    let response = ui.interact(body, id, Sense::click_and_drag());
    ui.painter().galley(text_at, galley, text_colour(ui, state));
    (response, look)
}

/// A piece whose name is being typed: the same box, sized to `text`, with a text field in place of
/// the name. Returns the field's output and the pin's [`PieceLook`].
pub fn show_field(
    ui: &mut Ui,
    text: &mut String,
    id: egui::Id,
    nib: Nib,
    state: PinState,
) -> (egui::text_edit::TextEditOutput, PieceLook) {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let typed = ui
        .painter()
        .layout_no_wrap(text.clone(), font.clone(), Color32::PLACEHOLDER)
        .size();
    // WHY: room for the cursor, and for a name cleared to nothing.
    let size = vec2(typed.x.max(FIELD_MIN_WIDTH) + CURSOR_ROOM, typed.y);
    let (_, text_at, look) = place(ui, size, nib, state);
    let field = egui::TextEdit::singleline(text)
        .id(id)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(font)
        .text_color(text_colour(ui, state))
        .desired_width(size.x);
    let rect = Rect::from_min_size(text_at, size);
    let output = ui
        .scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| field.show(ui))
        .inner;
    (output, look)
}

/// The narrowest a name field gets, so a cleared name can still be clicked.
const FIELD_MIN_WIDTH: f32 = 40.0;
const CURSOR_ROOM: f32 = 4.0;

/// Lays out a piece around a name `text` big and paints it. Returns its body, where the name
/// goes, and the pin's [`PieceLook`].
fn place(ui: &mut Ui, text: egui::Vec2, nib: Nib, state: PinState) -> (Rect, Pos2, PieceLook) {
    let output = state == PinState::Piece;
    let hole = if output { 0.0 } else { NIB_SIZE };
    let height = (text.y + 6.0).max(NIB_SIZE + 6.0);
    let box_width = hole + PADDING + text.x + PADDING;
    let nib_width = if output { NIB_SIZE } else { 0.0 };
    let (whole, _) = ui.allocate_exact_size(vec2(box_width + nib_width, height), Sense::hover());
    let body = Rect::from_min_size(whole.min, vec2(box_width, height));
    let shape = PieceShape::new(nib, state, body);
    shape.paint(ui.painter(), ui.visuals().extreme_bg_color);
    let text_at = pos2(body.left() + hole + PADDING, body.center().y - text.y / 2.0);
    let look = PieceLook::at(nib, shape.anchor());
    (body, text_at, look)
}

/// An output's piece with × inside it on the left, which deletes the output (D48): the name box,
/// the nib sticking out on the right. Returns the box's response (drag to take the piece, click to
/// rename it), the ×'s response and the pin's [`PieceLook`].
pub fn show_removable(
    ui: &mut Ui,
    id: egui::Id,
    label: &str,
    nib: Nib,
    width: f32,
) -> (Response, Response, PieceLook) {
    let close = CLOSE_SIZE + PADDING / 2.0;
    let galley = elided(ui, label, width - close - 2.0 * PADDING - NIB_SIZE);
    let text = galley.size();
    let (body, text_at, look) = place(ui, vec2(text.x + close, text.y), nib, PinState::Piece);
    let response = ui.interact(body, id, Sense::click_and_drag());
    ui.painter()
        .galley(text_at + vec2(close, 0.0), galley, Color32::WHITE);
    let close_rect = Rect::from_center_size(
        pos2(text_at.x + CLOSE_SIZE / 2.0, body.center().y),
        vec2(CLOSE_SIZE, CLOSE_SIZE),
    );
    let close = ui.interact(close_rect, id.with("remove"), Sense::click());
    paint_close(ui.painter(), close_rect, close.hovered());
    (response, close, look)
}

/// How wide [`show_removable`] draws a piece named `label`, nib included, at most `width`.
pub fn removable_width(ui: &Ui, label: &str, width: f32) -> f32 {
    let chrome = CLOSE_SIZE + PADDING / 2.0 + 2.0 * PADDING + NIB_SIZE;
    elided(ui, label, width - chrome).size().x + chrome
}

/// How wide a piece named `label` is with all of its name, nib included.
pub fn natural_width(ui: &Ui, label: &str) -> f32 {
    elided(ui, label, f32::INFINITY).size().x + 2.0 * PADDING + NIB_SIZE
}

/// `label` on one line in the body font, cut short with "…" where it is wider than `width`.
pub fn elided(ui: &Ui, label: &str, width: f32) -> Arc<Galley> {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let mut job = LayoutJob::simple_singleline(label.to_owned(), font, Color32::PLACEHOLDER);
    job.wrap = TextWrapping::truncate_at_width(width.max(1.0));
    ui.painter().layout_job(job)
}

/// The size of the round × inside a piece or a chip.
pub const CLOSE_SIZE: f32 = 14.0;

/// A round × on a dark piece: a light disc, brighter under the pointer, and the cross.
pub fn paint_close(painter: &Painter, rect: Rect, hovered: bool) {
    let alpha = if hovered { 90 } else { 45 };
    painter.circle_filled(
        rect.center(),
        rect.width() / 2.0,
        Color32::from_white_alpha(alpha),
    );
    let arm = rect.width() * 0.2;
    let stroke = Stroke::new(1.3, Color32::WHITE);
    for (a, b) in [
        (vec2(-arm, -arm), vec2(arm, arm)),
        (vec2(-arm, arm), vec2(arm, -arm)),
    ] {
        painter.line_segment([rect.center() + a, rect.center() + b], stroke);
    }
}

/// A row of a Synapse's Engram properties box with the hole of what it takes cut into its left
/// edge, as a slot's is (D43, D48): filled with `fill`, the hole filled with the colour of what is
/// plugged on, or empty. Returns where a wire attaches: the hole's middle.
pub fn paint_row(painter: &Painter, rect: Rect, nib: Nib, plugged: bool, fill: Color32) -> Pos2 {
    let state = if plugged {
        PinState::Plugged
    } else {
        PinState::Empty
    };
    let shape = PieceShape::new(nib, state, rect);
    shape.paint_filled(painter, fill, fill);
    shape.anchor()
}

fn text_colour(ui: &Ui, state: PinState) -> Color32 {
    match state {
        PinState::Piece | PinState::Plugged => Color32::WHITE,
        PinState::Empty => ui.visuals().strong_text_color(),
        PinState::Socket => ui.visuals().text_color(),
    }
}

/// A piece being dragged, drawn at the pointer, which holds it by its nib.
pub fn paint_dragged(context: &egui::Context, at: Pos2, label: &str, nib: Nib) {
    let painter = context.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::unique("dragged_piece"),
    ));
    let galley = painter.layout_no_wrap(
        label.to_owned(),
        egui::FontId::proportional(13.0),
        Color32::WHITE,
    );
    let height = (galley.size().y + 6.0).max(NIB_SIZE + 6.0);
    let width = PADDING + galley.size().x + PADDING;
    let body = Rect::from_min_size(
        at - vec2(width + NIB_SIZE, height / 2.0),
        vec2(width, height),
    );
    PieceShape::new(nib, PinState::Piece, body).paint(&painter, Color32::TRANSPARENT);
    let text_at = pos2(
        body.left() + PADDING,
        body.center().y - galley.size().y / 2.0,
    );
    painter.galley(text_at, galley, Color32::WHITE);
}

/// A name box with its nib or hole, as it is drawn.
struct PieceShape {
    colour: Color32,
    state: PinState,
    body: Rect,
    /// Where the nib or the hole sits, on the body's right or left edge.
    nib_rect: Rect,
    nib: NibOutline,
}

impl PieceShape {
    fn new(nib: Nib, state: PinState, body: Rect) -> PieceShape {
        let edge = if state == PinState::Piece {
            body.right()
        } else {
            body.left()
        };
        let nib_rect = Rect::from_min_size(
            pos2(edge, body.center().y - NIB_SIZE / 2.0),
            vec2(NIB_SIZE, NIB_SIZE),
        );
        PieceShape {
            colour: colour(nib),
            state,
            body,
            nib_rect,
            nib: nib_outline(nib, nib_rect),
        }
    }

    /// Where wires attach: the tip of an output's nib, the middle of an input's hole.
    fn anchor(&self) -> Pos2 {
        match self.state {
            PinState::Piece => self.nib_rect.right_center(),
            _ => self.nib_rect.center(),
        }
    }

    /// Fills the box and the nib, or cuts the hole (filled with `hole` where nothing is plugged
    /// in), then strokes the outline; a socket's box is dashed, its hole drawn in full.
    fn paint(&self, painter: &Painter, hole: Color32) {
        let fill = match self.state {
            PinState::Piece | PinState::Plugged => body_fill(self.colour),
            PinState::Empty | PinState::Socket => Color32::TRANSPARENT,
        };
        self.paint_filled(painter, fill, hole);
    }

    /// As [`PieceShape::paint`], the box filled with `fill`.
    fn paint_filled(&self, painter: &Painter, fill: Color32, hole: Color32) {
        let colour = self.colour;
        let hole_fill = match self.state {
            PinState::Piece => body_fill(colour),
            PinState::Plugged => colour,
            PinState::Empty | PinState::Socket => hole,
        };
        painter.rect_filled(self.body, CORNER, fill);
        for part in &self.nib.fills {
            painter.add(PathShape::convex_polygon(
                part.clone(),
                hole_fill,
                Stroke::NONE,
            ));
        }
        let stroke = Stroke::new(1.5, colour);
        let (box_edge, nib_edge) = self.outline();
        if self.state == PinState::Socket {
            painter.extend(Shape::dashed_line(
                &box_edge,
                Stroke::new(1.0, colour),
                4.0,
                3.0,
            ));
            painter.add(PathShape::line(nib_edge, stroke));
            return;
        }
        let mut whole = box_edge;
        whole.extend(nib_edge);
        painter.add(PathShape::closed_line(whole, stroke));
    }

    /// The box's edge, from where the nib or hole leaves it at the bottom round to where it
    /// meets it at the top, and the nib's or hole's edge on from there.
    fn outline(&self) -> (Vec<Pos2>, Vec<Pos2>) {
        let body = self.body;
        let mut edges = self.nib.edges.clone();
        edges.sort_by(|a, b| a[0].y.total_cmp(&b[0].y));
        let top = edges[0][0];
        let bottom = edges[edges.len() - 1][edges[edges.len() - 1].len() - 1];
        let mut nib_edge = Vec::new();
        if self.state == PinState::Piece {
            // Clockwise: down the right edge through the nib, round by the left.
            let corners = [
                bottom,
                body.right_bottom(),
                body.left_bottom(),
                body.left_top(),
                body.right_top(),
                top,
            ];
            for edge in edges {
                nib_edge.extend(edge);
            }
            return (rounded(&corners, CORNER), nib_edge);
        }
        // Clockwise: up the left edge through the hole, round by the right.
        let corners = [
            top,
            body.left_top(),
            body.right_top(),
            body.right_bottom(),
            body.left_bottom(),
            bottom,
        ];
        for edge in edges.into_iter().rev() {
            nib_edge.extend(edge.into_iter().rev());
        }
        (rounded(&corners, CORNER), nib_edge)
    }
}

/// A nib's shape: convex parts to fill, which together make it, and its edge as open paths that
/// leave out the line where it joins the name box.
#[derive(Debug, Clone, PartialEq)]
pub struct NibOutline {
    pub fills: Vec<Vec<Pos2>>,
    pub edges: Vec<Vec<Pos2>>,
}

/// The nib for `nib` in `rect`, rooted on its left side, where the name box's edge is, and
/// reaching right: out of the box for an output, into it for an input's hole.
pub fn nib_outline(nib: Nib, rect: Rect) -> NibOutline {
    let size = rect.height();
    let root = rect.left_center();
    let place = |points: Vec<Pos2>| -> Vec<Pos2> {
        points
            .into_iter()
            .map(|point| root + vec2(point.x, point.y) * size)
            .collect()
    };
    let parts = match nib {
        Nib::Value(ValueType::Color) => vec![jigsaw(NECK_WIDTH, teardrop_head(NECK_WIDTH))],
        Nib::Value(_) => vec![jigsaw(NECK_WIDTH, round_head(NECK_WIDTH, 0.0, 0.39))],
        Nib::Engram => vec![jigsaw(NECK_WIDTH, square_head(NECK_WIDTH))],
        Nib::Drawing => vec![jigsaw(NECK_WIDTH, arrow_head(NECK_WIDTH))],
        Nib::Layer => [-0.26, 0.26]
            .into_iter()
            .map(|y| jigsaw(0.16, round_head(0.16, y, 0.2)))
            .collect(),
    };
    let mut outline = NibOutline {
        fills: Vec::new(),
        edges: Vec::new(),
    };
    for (fills, edge) in parts {
        outline.fills.extend(fills.into_iter().map(&place));
        outline.edges.push(place(edge));
    }
    outline
}

/// The neck's width and length, as parts of the nib's size.
const NECK_WIDTH: f32 = 0.3;
const NECK_LENGTH: f32 = 0.22;

/// A head's edge, an open path from the top of the neck round the far side to its bottom, in
/// units of the nib's size, the root at (0, 0).
type Head = Vec<Pos2>;

/// The neck and the head as convex parts, and the whole edge from the root round to the root.
fn jigsaw(neck_width: f32, head: Head) -> (Vec<Vec<Pos2>>, Vec<Pos2>) {
    let half = neck_width / 2.0;
    let head_y = f32::midpoint(head[0].y, head[head.len() - 1].y);
    // WHY: the neck reaches a little into the head, so no seam shows between the two fills.
    let reach = NECK_LENGTH + 0.06;
    let neck = vec![
        pos2(0.0, head_y - half),
        pos2(reach, head_y - half),
        pos2(reach, head_y + half),
        pos2(0.0, head_y + half),
    ];
    let mut edge = vec![pos2(0.0, head_y - half)];
    edge.extend(head.iter().copied());
    edge.push(pos2(0.0, head_y + half));
    (vec![neck, head], edge)
}

/// A round head of radius `radius`, centred at height `y`, just past the neck.
fn round_head(neck_width: f32, y: f32, radius: f32) -> Head {
    let centre = pos2(NECK_LENGTH + radius, y);
    let open = (neck_width / 2.0 / radius).asin();
    arc(centre, radius, -(PI - open), PI - open, 24)
}

/// A rounded square head.
fn square_head(neck_width: f32) -> Head {
    let (left, right, half) = (NECK_LENGTH, 1.0, 0.39);
    let corners = [
        pos2(left, -neck_width / 2.0),
        pos2(left, -half),
        pos2(right, -half),
        pos2(right, half),
        pos2(left, half),
        pos2(left, neck_width / 2.0),
    ];
    rounded(&corners, 0.16)
}

/// A rounded arrow head, pointing away from the node.
fn arrow_head(neck_width: f32) -> Head {
    let (left, half) = (NECK_LENGTH, 0.44);
    let corners = [
        pos2(left, -neck_width / 2.0),
        pos2(left, -half),
        pos2(1.0, 0.0),
        pos2(left, half),
        pos2(left, neck_width / 2.0),
    ];
    rounded(&corners, 0.14)
}

/// A teardrop head: round near the node, its rounded point away from it.
fn teardrop_head(neck_width: f32) -> Head {
    let radius = 0.3;
    let centre = pos2(NECK_LENGTH + radius, 0.0);
    let tip = pos2(1.0, 0.0);
    let open = (neck_width / 2.0 / radius).asin();
    let tangent = (radius / (tip.x - centre.x)).acos();
    let mut head = arc(centre, radius, -(PI - open), -tangent, 16);
    head.push(tip);
    head.extend(arc(centre, radius, tangent, PI - open, 16));
    let tip_at = 17;
    let before = head[tip_at - 1];
    let after = head[tip_at + 1];
    let mut smooth = head[..tip_at].to_vec();
    smooth.extend(rounded(&[before, tip, after], 0.08).into_iter().skip(1));
    smooth.extend(head[tip_at + 2..].iter().copied());
    smooth
}

/// Points along a circle from angle `from` to `to` (radians, clockwise on screen).
fn arc(centre: Pos2, radius: f32, from: f32, to: f32, steps: usize) -> Vec<Pos2> {
    (0..=steps)
        .map(|step| {
            let angle = from + (to - from) * step as f32 / steps as f32;
            centre + vec2(angle.cos(), angle.sin()) * radius
        })
        .collect()
}

/// The path through `corners` with every corner but the two ends rounded off by up to `radius`.
fn rounded(corners: &[Pos2], radius: f32) -> Vec<Pos2> {
    let mut path = vec![corners[0]];
    for window in corners.windows(3) {
        let [before, corner, after] = [window[0], window[1], window[2]];
        let cut = radius
            .min((before - corner).length() / 2.0)
            .min((after - corner).length() / 2.0);
        let start = corner + (before - corner).normalized() * cut;
        let end = corner + (after - corner).normalized() * cut;
        path.extend((0..=8).map(|step| {
            let t = step as f32 / 8.0;
            let a = start.lerp(corner, t);
            let b = corner.lerp(end, t);
            a.lerp(b, t)
        }));
    }
    path.push(corners[corners.len() - 1]);
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_nibs() -> [Nib; 7] {
        [
            Nib::Value(ValueType::Number),
            Nib::Value(ValueType::Boolean),
            Nib::Value(ValueType::Text),
            Nib::Value(ValueType::Color),
            Nib::Engram,
            Nib::Drawing,
            Nib::Layer,
        ]
    }

    #[test]
    fn every_nib_stays_in_its_box_and_starts_at_the_nodes_edge() {
        let rect = Rect::from_min_size(pos2(100.0, 50.0), vec2(NIB_SIZE, NIB_SIZE));
        for nib in all_nibs() {
            let outline = nib_outline(nib, rect);
            let points = outline.fills.iter().chain(&outline.edges).flatten();
            for point in points {
                assert!(rect.expand(0.01).contains(*point), "{nib:?}: {point:?}");
            }
            for edge in &outline.edges {
                assert_eq!(edge[0].x, rect.left(), "{nib:?}");
                assert_eq!(edge[edge.len() - 1].x, rect.left(), "{nib:?}");
            }
        }
    }

    #[test]
    fn every_filled_part_is_convex() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(NIB_SIZE, NIB_SIZE));
        for nib in all_nibs() {
            for part in nib_outline(nib, rect).fills {
                assert!(is_convex(&part), "{nib:?}: {part:?}");
            }
        }
    }

    #[test]
    fn each_kind_of_connection_has_a_nib_and_colour_of_its_own() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(NIB_SIZE, NIB_SIZE));
        let shapes = [
            Nib::Value(ValueType::Number),
            Nib::Value(ValueType::Color),
            Nib::Engram,
            Nib::Drawing,
            Nib::Layer,
        ]
        .map(|nib| nib_outline(nib, rect));
        for (index, shape) in shapes.iter().enumerate() {
            assert!(!shapes[..index].contains(shape), "nib {index} repeats one");
        }
        let colours = all_nibs()
            .iter()
            .map(|nib| colour(*nib))
            .collect::<Vec<_>>();
        for (index, colour) in colours.iter().enumerate() {
            assert!(
                !colours[..index].contains(colour),
                "colour {index} repeats one"
            );
        }
    }

    #[test]
    fn an_outputs_nib_sticks_out_of_its_box_and_an_inputs_hole_is_cut_into_it() {
        let body = Rect::from_min_size(pos2(10.0, 20.0), vec2(80.0, 22.0));
        for nib in all_nibs() {
            let piece = PieceShape::new(nib, PinState::Piece, body);
            assert_eq!(
                piece.anchor(),
                pos2(body.right() + NIB_SIZE, body.center().y)
            );
            let (box_edge, nib_edge) = piece.outline();
            assert!(nib_edge.iter().all(|point| point.x >= body.right() - 0.01));
            assert!(
                box_edge
                    .iter()
                    .all(|point| body.expand(0.01).contains(*point))
            );

            for state in [PinState::Plugged, PinState::Empty, PinState::Socket] {
                let slot = PieceShape::new(nib, state, body);
                assert_eq!(
                    slot.anchor(),
                    pos2(body.left() + NIB_SIZE / 2.0, body.center().y)
                );
                let (box_edge, hole_edge) = slot.outline();
                let inside = |point: &Pos2| body.expand(0.01).contains(*point);
                assert!(
                    box_edge.iter().chain(&hole_edge).all(inside),
                    "{nib:?} {state:?}"
                );
                assert_eq!(box_edge.last(), hole_edge.first(), "the hole joins the box");
            }
        }
    }

    #[test]
    fn white_names_read_clearly_on_every_piece() {
        let luminance = |colour: Color32| {
            let linear = |channel: u8| {
                let c = f32::from(channel) / 255.0;
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(colour.r()) + 0.7152 * linear(colour.g()) + 0.0722 * linear(colour.b())
        };
        for nib in all_nibs() {
            let fill = luminance(body_fill(colour(nib)));
            let contrast = 1.05 / (fill + 0.05);
            assert!(contrast >= 7.0, "{nib:?}: {contrast}");
        }
    }

    /// Whether every turn along the closed polygon goes the same way (or not at all).
    fn is_convex(points: &[Pos2]) -> bool {
        let turns: Vec<f32> = (0..points.len())
            .map(|i| {
                let a = points[i];
                let b = points[(i + 1) % points.len()];
                let c = points[(i + 2) % points.len()];
                (b - a).x * (c - b).y - (b - a).y * (c - b).x
            })
            .filter(|turn| turn.abs() > 1e-4)
            .collect();
        turns.iter().all(|turn| *turn > 0.0) || turns.iter().all(|turn| *turn < 0.0)
    }
}
