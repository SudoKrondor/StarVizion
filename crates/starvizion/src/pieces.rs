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
    self, Color32, Galley, Id, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind,
    Style, Ui,
    epaint::PathShape,
    pos2,
    text::{LayoutJob, TextWrapping},
    vec2,
};
use egui_snarl::ui::{PinWireInfo, SnarlPin, SnarlStyle, WireStyle};
use starvizion_model::ValueType;

use crate::graph_view::Nib;
use crate::theme::{self, Palette};

/// The size of a nib, across and down, in graph points.
pub const NIB_SIZE: f32 = 14.0;

/// How tall a [`button`] is.
const BUTTON_HEIGHT: f32 = 21.0;
/// Space around a name inside its box.
const PADDING: f32 = 6.0;
const CORNER: f32 = 4.0;

/// What a pin is to egui-snarl: where its wires attach, and their colour. The piece itself is
/// drawn with its name ([`show_within`]).
pub struct PieceLook {
    pub nib: Nib,
    /// The nib's tip on an output, the hole's middle on an input.
    pub anchor: Pos2,
    /// A pin with nothing to show and no wire to take: a Synapse's node is drawn by its first
    /// input, and a row "Filled only" hides has no place.
    pub hidden: bool,
    /// Where a wire can be let go, if that is more than its hole: a whole drop zone.
    pub zone: Option<Rect>,
}

impl PieceLook {
    /// A pin drawn somewhere else, at `anchor`.
    pub fn at(nib: Nib, anchor: Pos2) -> PieceLook {
        PieceLook {
            nib,
            anchor,
            hidden: false,
            zone: None,
        }
    }

    /// A drop zone, which takes a wire anywhere on `zone`.
    pub fn over(nib: Nib, zone: Rect) -> PieceLook {
        PieceLook {
            zone: Some(zone),
            ..PieceLook::at(nib, zone.center())
        }
    }

    /// A pin with no place on the node.
    pub fn hidden(nib: Nib, anchor: Pos2) -> PieceLook {
        PieceLook {
            nib,
            anchor,
            hidden: true,
            zone: None,
        }
    }

    /// Where dragging starts a wire: a nib-sized box around the anchor, or the whole zone.
    pub fn nib_rect(&self) -> Rect {
        let nib = Rect::from_center_size(self.anchor, vec2(NIB_SIZE, NIB_SIZE));
        self.zone.unwrap_or(nib)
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

/// The colour of what a nib carries (D43), in the theme `context` has.
pub fn colour(context: &egui::Context, nib: Nib) -> Color32 {
    colour_in(theme::palette(context), nib)
}

fn colour_in(palette: &Palette, nib: Nib) -> Color32 {
    match nib {
        Nib::Value(ValueType::Number) => palette.number,
        Nib::Value(ValueType::Boolean) => palette.boolean,
        Nib::Value(ValueType::Text) => palette.text,
        Nib::Value(ValueType::Color) => palette.colour,
        Nib::Engram => palette.engram,
        Nib::Kinesis => palette.kinesis,
        Nib::Glia => palette.glia,
        Nib::Plugin => palette.plugin,
        Nib::Drawing => palette.drawing,
        Nib::Layer => palette.layer,
    }
}

/// A piece's body: its colour taken down, so white names read clearly on every colour.
pub fn body_fill(palette: &Palette, colour: Color32) -> Color32 {
    let dark = |channel: u8| (f32::from(channel) * palette.body) as u8;
    Color32::from_rgb(dark(colour.r()), dark(colour.g()), dark(colour.b()))
}

impl SnarlPin for PieceLook {
    /// A nib-sized box around the anchor, or a whole drop zone: the wire attaches at its centre, and
    /// dragging there draws a wire.
    fn pin_rect(&self, _x: f32, _y0: f32, _y1: f32, _size: f32) -> Rect {
        if self.hidden {
            Rect::from_center_size(self.anchor, egui::Vec2::ZERO)
        } else {
            self.nib_rect()
        }
    }

    fn draw(
        self,
        snarl_style: &SnarlStyle,
        _style: &Style,
        _rect: Rect,
        painter: &Painter,
    ) -> PinWireInfo {
        PinWireInfo {
            color: colour(painter.ctx(), self.nib),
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
    let shape = PieceShape::new(theme::palette(ui.ctx()), nib, state, body);
    shape.paint(ui.painter(), ui.visuals().extreme_bg_color);
    let text_at = pos2(body.left() + hole + PADDING, body.center().y - text.y / 2.0);
    let look = PieceLook::at(nib, shape.anchor());
    (body, text_at, look)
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

/// `text` cut to what a list `width` wide has room for beside its arrow.
///
/// WHY: egui's list grows with its text, also when told to cut it, and widened the whole node.
pub fn fitting(ui: &Ui, text: &str, width: f32) -> Arc<Galley> {
    let spacing = ui.spacing();
    let arrow = spacing.icon_width + spacing.icon_spacing + 2.0 * spacing.button_padding.x;
    elided(ui, text, width - arrow)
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

/// A row of a Synapse's Synapse properties box with the hole of what it takes cut into its left
/// edge, as a slot's is (D43, D48): filled with `fill`, the hole filled with the colour of what is
/// plugged on, or empty. Returns where a wire attaches: the hole's middle.
pub fn paint_row(painter: &Painter, rect: Rect, nib: Nib, plugged: bool, fill: Color32) -> Pos2 {
    let state = if plugged {
        PinState::Plugged
    } else {
        PinState::Empty
    };
    let shape = PieceShape::new(theme::palette(painter.ctx()), nib, state, rect);
    shape.paint_filled(painter, fill, fill);
    shape.anchor()
}

/// How tall a drop zone is.
const ZONE_HEIGHT: f32 = 44.0;

/// A drop zone `width` across that says `label` in its middle, with no hole, as it takes pieces of
/// several shapes. `hot` while something it takes is held over it.
pub fn show_zone(
    ui: &mut Ui,
    id: Id,
    label: &str,
    width: f32,
    hot: impl FnOnce(&Response) -> bool,
) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(width, ZONE_HEIGHT), Sense::hover());
    let response = ui.interact(rect, id, Sense::hover());
    let palette = theme::palette(ui.ctx());
    let (edge, colour) = if hot(&response) {
        ui.painter().rect_filled(rect, CORNER, palette.hot_fill);
        (2.0, palette.hot)
    } else {
        (1.0, palette.attach)
    };
    let inside = rect.shrink(1.0);
    let corners = [
        inside.left_top(),
        inside.right_top(),
        inside.right_bottom(),
        inside.left_bottom(),
        inside.left_top(),
    ];
    let line = Shape::dashed_line(&corners, Stroke::new(edge, colour), 6.0, 4.0);
    ui.painter().extend(line);
    let words = elided(ui, label, width - 2.0 * PADDING);
    let at = rect.center() - words.size() / 2.0;
    ui.painter().galley(at, words, ui.visuals().text_color());
    response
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
    PieceShape::new(theme::palette(context), nib, PinState::Piece, body)
        .paint(&painter, Color32::TRANSPARENT);
    let text_at = pos2(
        body.left() + PADDING,
        body.center().y - galley.size().y / 2.0,
    );
    painter.galley(text_at, galley, Color32::WHITE);
}

/// A name box with its nib or hole, as it is drawn.
struct PieceShape {
    palette: &'static Palette,
    kind: Nib,
    colour: Color32,
    state: PinState,
    body: Rect,
    /// Where the nib or the hole sits, on the body's right or left edge.
    nib_rect: Rect,
    nib: NibOutline,
}

impl PieceShape {
    fn new(palette: &'static Palette, nib: Nib, state: PinState, body: Rect) -> PieceShape {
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
            palette,
            kind: nib,
            colour: colour_in(palette, nib),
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
            PinState::Piece | PinState::Plugged => body_fill(self.palette, self.colour),
            PinState::Empty | PinState::Socket => Color32::TRANSPARENT,
        };
        self.paint_filled(painter, fill, hole);
    }

    /// As [`PieceShape::paint`], the box filled with `fill`.
    fn paint_filled(&self, painter: &Painter, fill: Color32, hole: Color32) {
        let colour = self.colour;
        let hole_fill = match self.state {
            PinState::Piece => body_fill(self.palette, colour),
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
        } else {
            let mut whole = box_edge;
            whole.extend(nib_edge);
            painter.add(PathShape::closed_line(whole, stroke));
        }
        self.paint_sign(painter);
    }

    /// Where a theme tells nothing apart by colour alone: a dot in the round nib of an on/off
    /// value and a bar in that of a text. A number's has none.
    fn paint_sign(&self, painter: &Painter) {
        if !self.palette.patterns {
            return;
        }
        let ink = match self.state {
            PinState::Plugged => body_fill(self.palette, self.colour),
            _ => self.colour,
        };
        let head = NECK_LENGTH + HEAD_RADIUS;
        let at = self.nib_rect.left_center() + vec2(head * NIB_SIZE, 0.0);
        match self.kind {
            Nib::Value(ValueType::Boolean) => {
                painter.circle_filled(at, 2.0, ink);
            }
            Nib::Value(ValueType::Text) => {
                let up = vec2(0.0, 3.0);
                painter.line_segment([at - up, at + up], Stroke::new(2.0, ink));
            }
            _ => {}
        }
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
        Nib::Value(_) => vec![jigsaw(NECK_WIDTH, round_head(NECK_WIDTH, 0.0, HEAD_RADIUS))],
        Nib::Engram => vec![jigsaw(NECK_WIDTH, square_head(NECK_WIDTH))],
        Nib::Kinesis => vec![cross()],
        Nib::Glia => vec![jigsaw(NECK_WIDTH, diamond_head(NECK_WIDTH))],
        Nib::Plugin => [-0.2, 0.2].into_iter().map(prong).collect(),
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

/// The nib alone, `size` across, as a sign of what it stands for.
pub fn show_nib(ui: &mut Ui, nib: Nib, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    paint_nib(ui.painter(), nib, rect);
}

/// The same, painted in `rect`.
pub fn paint_nib(painter: &Painter, nib: Nib, rect: Rect) {
    let colour = colour(painter.ctx(), nib);
    for part in nib_outline(nib, rect).fills {
        painter.add(PathShape::convex_polygon(part, colour, Stroke::NONE));
    }
}

/// The neck's width and length, as parts of the nib's size.
const NECK_WIDTH: f32 = 0.3;
const NECK_LENGTH: f32 = 0.22;
/// The radius of a value's round head, in the same parts.
const HEAD_RADIUS: f32 = 0.39;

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

/// One of a plug's two prongs, a bar out from the root at `y` (ours, D83): to fill, and its edge.
fn prong(y: f32) -> (Vec<Vec<Pos2>>, Vec<Pos2>) {
    let (half, long) = (0.08, NECK_LENGTH + 0.48);
    let bar = vec![
        pos2(0.0, y - half),
        pos2(long, y - half),
        pos2(long, y + half),
        pos2(0.0, y + half),
    ];
    (vec![bar.clone()], bar)
}

/// A cross, its left arm the neck: two bars to fill, and the edge round both.
fn cross() -> (Vec<Vec<Pos2>>, Vec<Pos2>) {
    let (half, long) = (NECK_WIDTH / 2.0, 0.42);
    let (left, right) = (NECK_LENGTH + 0.24, NECK_LENGTH + 0.24 + NECK_WIDTH);
    let edge = [
        pos2(0.0, -half),
        pos2(left, -half),
        pos2(left, -long),
        pos2(right, -long),
        pos2(right, -half),
        pos2(1.0, -half),
        pos2(1.0, half),
        pos2(right, half),
        pos2(right, long),
        pos2(left, long),
        pos2(left, half),
        pos2(0.0, half),
    ];
    let across = vec![edge[0], edge[5], edge[6], edge[11]];
    let down = vec![edge[2], edge[3], edge[8], edge[9]];
    (vec![across, down], rounded(&edge, 0.06))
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

/// A diamond head, its left corner cut off flat where it meets the neck, as in the mockup.
fn diamond_head(neck_width: f32) -> Head {
    let (left, half, cut) = (NECK_LENGTH, 0.45, 0.18);
    let middle = f32::midpoint(left, 1.0);
    let corners = [
        pos2(left, -neck_width / 2.0),
        pos2(left, -cut),
        pos2(middle, -half),
        pos2(1.0, 0.0),
        pos2(middle, half),
        pos2(left, cut),
        pos2(left, neck_width / 2.0),
    ];
    rounded(&corners, 0.1)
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

/// A piece without a name in `rect`, to drag: three nibs in a stack, for what stands for many.
pub fn pull_off(ui: &Ui, id: Id, rect: Rect, nib: Nib) -> Response {
    let response = ui.interact(rect, id, Sense::drag());
    let colour = colour(ui.ctx(), nib);
    let size = vec2(NIB_SIZE, NIB_SIZE) * 0.75;
    let painter = ui.painter();
    for step in [-1.0, 0.0, 1.0] {
        let at = rect.center() + vec2(step * 3.0, 0.0);
        let outline = nib_outline(nib, Rect::from_center_size(at, size));
        // WHY: an edge in the dark, so the three do not run into one.
        let edge = Stroke::new(1.0, ui.visuals().extreme_bg_color);
        for part in outline.fills {
            painter.add(Shape::convex_polygon(part, colour, edge));
        }
    }
    if response.hovered() {
        let edge = Stroke::new(1.5, colour);
        painter.rect_stroke(rect, 4.0, edge, StrokeKind::Outside);
    }
    response.on_hover_cursor(egui::CursorIcon::Grab)
}

/// A button to drag or double-click, called `name`, in the colour of `nib`; cut short if it would be
/// wider than `widest`.
pub fn button(ui: &mut Ui, id: Id, (name, nib): (&str, Nib), widest: f32) -> Response {
    let galley = elided(ui, name, widest);
    let size = vec2(galley.size().x + 12.0, BUTTON_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let colour = colour(ui.ctx(), nib);
    let fill = body_fill(theme::palette(ui.ctx()), colour);
    let width = if response.hovered() { 2.0 } else { 1.5 };
    let edge = Stroke::new(width, colour);
    let painter = ui.painter();
    painter.rect(rect, 4.0, fill, edge, StrokeKind::Inside);
    let text_at = pos2(rect.left() + 6.0, rect.center().y - galley.size().y / 2.0);
    painter.galley(text_at, galley, Color32::WHITE);
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;
    use crate::theme::tests::contrast;

    fn all_nibs() -> [Nib; 10] {
        [
            Nib::Value(ValueType::Number),
            Nib::Value(ValueType::Boolean),
            Nib::Value(ValueType::Text),
            Nib::Value(ValueType::Color),
            Nib::Engram,
            Nib::Kinesis,
            Nib::Glia,
            Nib::Plugin,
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
            Nib::Kinesis,
            Nib::Glia,
            Nib::Plugin,
            Nib::Drawing,
            Nib::Layer,
        ]
        .map(|nib| nib_outline(nib, rect));
        for (index, shape) in shapes.iter().enumerate() {
            assert!(!shapes[..index].contains(shape), "nib {index} repeats one");
        }
        for theme in Theme::ALL {
            let colours = all_nibs().map(|nib| colour_in(theme.palette(), nib));
            for (index, colour) in colours.iter().enumerate() {
                assert!(
                    !colours[..index].contains(colour),
                    "{theme:?}: colour {index} repeats one"
                );
            }
        }
    }

    #[test]
    fn an_outputs_nib_sticks_out_of_its_box_and_an_inputs_hole_is_cut_into_it() {
        let body = Rect::from_min_size(pos2(10.0, 20.0), vec2(80.0, 22.0));
        for nib in all_nibs() {
            let piece = PieceShape::new(Theme::Dark.palette(), nib, PinState::Piece, body);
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
                let slot = PieceShape::new(Theme::Dark.palette(), nib, state, body);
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
        for theme in Theme::ALL {
            // WHY: light keeps more of the colour, so its pieces stand out on a light graph.
            let least = if theme == Theme::Light { 4.5 } else { 7.0 };
            for nib in all_nibs() {
                let palette = theme.palette();
                let fill = body_fill(palette, colour_in(palette, nib));
                let contrast = contrast(Color32::WHITE, fill);
                assert!(contrast >= least, "{theme:?} {nib:?}: {contrast}");
            }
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
