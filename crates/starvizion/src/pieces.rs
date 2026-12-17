//! How a graph connection looks: a jigsaw piece (D43). An output is a piece whose nib bumps out
//! on the node's right edge; an input is a slot whose matching hole dents the left edge. The nib
//! and its colour say what the connection carries, and every piece shows its name. A receiver
//! ends in a dashed drop socket.
//!
//! Every outline is made of smooth curves: a narrow neck and a rounded head, no sharp corners.

use std::f32::consts::PI;

use eframe::egui::{
    self, Color32, CornerRadius, Painter, Pos2, Rect, Response, RichText, Sense, Shape, Stroke,
    Style, Ui, epaint::PathShape, pos2, vec2,
};
use egui_snarl::ui::{PinWireInfo, SnarlPin, SnarlStyle, WireStyle};
use starvizion_model::ValueType;

use crate::graph_view::Nib;

/// The size of a nib, across and down, in graph points.
pub const NIB_SIZE: f32 = 16.0;

/// A pin as egui-snarl places and draws it.
pub struct PieceLook {
    pub nib: Nib,
    pub state: PinState,
}

/// What the pin is: a piece to plug in, or a slot that takes one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinState {
    /// An output: the nib bumps out.
    Piece,
    /// An input with a piece plugged in: the hole is filled.
    Plugged,
    /// An input with nothing plugged in.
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

impl SnarlPin for PieceLook {
    /// The nib's box starts at the node's edge: outside it for an output, so the nib bumps out,
    /// inside it for an input, so the hole dents in.
    fn pin_rect(&self, x: f32, y0: f32, y1: f32, size: f32) -> Rect {
        let y = f32::midpoint(y0, y1);
        Rect::from_min_size(pos2(x, y - size / 2.0), vec2(size, size))
    }

    fn draw(
        self,
        snarl_style: &SnarlStyle,
        style: &Style,
        rect: Rect,
        painter: &Painter,
    ) -> PinWireInfo {
        let colour = colour(self.nib);
        let outline = nib_outline(self.nib, rect);
        let hole = style.visuals.extreme_bg_color;
        let (fill, stroke) = match self.state {
            PinState::Piece | PinState::Plugged => {
                (colour, Stroke::new(1.0, colour.gamma_multiply(0.6)))
            }
            PinState::Empty => (hole, Stroke::new(1.5, colour)),
            PinState::Socket => (hole, Stroke::new(1.0, colour.gamma_multiply(0.7))),
        };
        for part in &outline.fills {
            painter.add(PathShape::convex_polygon(part.clone(), fill, Stroke::NONE));
        }
        for path in &outline.edges {
            painter.add(PathShape::line(path.clone(), stroke));
        }
        PinWireInfo {
            color: colour,
            style: snarl_style.wire_style.unwrap_or(WireStyle::Bezier5),
        }
    }
}

/// A piece's or slot's name, on a body in its colour: what is dragged to pull a piece off or to
/// take a copy of an output. A socket's text sits in a dashed box.
pub fn body(ui: &mut Ui, label: &str, nib: Nib, state: PinState) -> Response {
    let colour = colour(nib);
    let (fill, stroke, text) = match state {
        PinState::Piece | PinState::Plugged => (
            colour.gamma_multiply(0.28),
            Stroke::new(1.0, colour.gamma_multiply(0.8)),
            RichText::new(label).color(Color32::WHITE),
        ),
        PinState::Empty => (
            Color32::TRANSPARENT,
            Stroke::new(1.0, colour.gamma_multiply(0.5)),
            RichText::new(label),
        ),
        PinState::Socket => (
            Color32::TRANSPARENT,
            Stroke::NONE,
            RichText::new(label).italics().weak(),
        ),
    };
    let frame = egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(5))
        .inner_margin(egui::Margin::symmetric(5, 1));
    let response = frame
        .show(ui, |ui| ui.label(text))
        .response
        .interact(Sense::click_and_drag());
    if state == PinState::Socket {
        let dash = Stroke::new(1.0, colour.gamma_multiply(0.7));
        ui.painter().extend(dashed_box(response.rect, dash));
    }
    response
}

/// A piece being dragged, drawn at the pointer: its nib and name.
pub fn paint_dragged(context: &egui::Context, at: Pos2, label: &str, nib: Nib) {
    let painter = context.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::unique("dragged_piece"),
    ));
    let colour = colour(nib);
    let galley = painter.layout_no_wrap(
        label.to_owned(),
        egui::FontId::proportional(13.0),
        Color32::WHITE,
    );
    let text_at = at + vec2(NIB_SIZE * 1.4, -galley.size().y / 2.0);
    let body = Rect::from_min_size(text_at, galley.size()).expand2(vec2(5.0, 2.0));
    painter.rect(
        body,
        5.0,
        colour.gamma_multiply(0.5),
        Stroke::new(1.0, colour),
        egui::StrokeKind::Outside,
    );
    painter.galley(text_at, galley, Color32::WHITE);
    let nib_rect = Rect::from_min_size(
        body.right_top() + vec2(0.0, (body.height() - NIB_SIZE) / 2.0),
        vec2(NIB_SIZE, NIB_SIZE),
    );
    let outline = nib_outline(nib, nib_rect);
    for part in outline.fills {
        painter.add(PathShape::convex_polygon(part, colour, Stroke::NONE));
    }
}

/// A nib's shape: convex parts to fill, which together make it, and its edge as open paths that
/// leave out the line where it joins the node.
#[derive(Debug, Clone, PartialEq)]
pub struct NibOutline {
    pub fills: Vec<Vec<Pos2>>,
    pub edges: Vec<Vec<Pos2>>,
}

/// The nib for `nib` in `rect`, rooted on its left side, where the node's edge is, and reaching
/// right: out of the node for an output, into it for an input's hole.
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
const NECK_WIDTH: f32 = 0.34;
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

/// The dashes of a rounded box around `rect`.
fn dashed_box(rect: Rect, stroke: Stroke) -> Vec<Shape> {
    let r = 5.0_f32.min(rect.height() / 2.0);
    let corners = [
        rect.left_top() + vec2(r, 0.0),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
        rect.left_top(),
        rect.left_top() + vec2(r, 0.0),
    ];
    let path = rounded(&corners, r);
    Shape::dashed_line(&path, stroke, 4.0, 3.0)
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
