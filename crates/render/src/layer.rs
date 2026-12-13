//! One drawn Engram, placed in window coordinates, turned into egui shapes
//! (`docs/vizlet-and-node-system.md`, Engrams and Shape Presets).
//!
//! Shapes are drawn natively, not through their StarCalc formulas, while their settings work as
//! settings (D36).

use eframe::egui::{
    Align2, Color32, CornerRadius, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind,
    Vec2,
    emath::Rot2,
    epaint::{Tessellator, TextShape},
};

use crate::{Figure, GradientStop, gradient};

/// One Engram as a Vizlet window draws it, with its values already worked out, in window
/// coordinates (egui points). An Engram that is not shown is not given to `render` at all.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub primitive: Primitive,
    pub paint: Paint,
    /// 0.0 (invisible) to 1.0; anything outside is clamped.
    pub opacity: f32,
    /// How far it is turned, and around which point; `None` as drawn.
    pub turn: Option<Turn>,
}

/// A rotation around a point in window coordinates, clockwise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turn {
    pub radians: f32,
    pub pivot: Pos2,
}

/// What a layer draws.
#[derive(Debug, Clone, PartialEq)]
pub enum Primitive {
    /// `radius` across and down.
    Ellipse {
        center: Pos2,
        radius: Vec2,
        style: Style,
    },
    /// `corner_radius` is cut to half the shorter side, so the largest makes a capsule.
    Rectangle {
        rect: Rect,
        corner_radius: f32,
        style: Style,
    },
    /// One line of text in the bundled font, `size` points high, placed at `anchor` by
    /// `alignment` (left-centre, centre or right-centre).
    Text {
        anchor: Pos2,
        alignment: Align2,
        content: String,
        size: f32,
    },
    /// Any other native shape ([`Form`](crate::Form)): its areas by `style`, its lines at their
    /// own thickness.
    Figure { figure: Figure, style: Style },
}

/// A layer's colour: one colour, or a gradient across what is drawn, left to right (D33).
#[derive(Debug, Clone, PartialEq)]
pub enum Paint {
    Solid(Color32),
    /// At least two stops, in order, the first at 0 and the last at 1.
    Gradient(Vec<GradientStop>),
}

/// Whether a shape is filled or drawn as its outline (an Engram's Fill, D33).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Style {
    Filled,
    /// `thickness` points wide, centred on the shape's edge.
    Outlined {
        thickness: f32,
    },
}

/// Draws `layer` with `painter`.
pub fn paint(painter: &Painter, layer: &Layer) {
    let opacity = layer.opacity;
    if let Primitive::Text {
        anchor,
        alignment,
        content,
        size,
    } = &layer.primitive
    {
        // WHY: egui cannot lay out text at size 0 or below; such a Text draws nothing.
        if *size <= 0.0 {
            return;
        }
        // WHY: a Text with a gradient is drawn in its start colour until laid-out glyphs can be
        // coloured (Alan, 2026-12-12).
        let color = faded(layer.paint.start_color(), opacity);
        let font = FontId::proportional(*size);
        let galley = painter.layout_no_wrap(content.clone(), font, color);
        let corner = alignment.anchor_size(*anchor, galley.size()).min;
        let text = match layer.turn {
            Some(turn) => {
                TextShape::new(turn.point(corner), galley, color).with_angle(turn.radians)
            }
            None => TextShape::new(corner, galley, color),
        };
        painter.add(text);
        return;
    }
    let mut mesh = match (&layer.paint, layer.turn) {
        (Paint::Solid(color), None) => {
            painter.extend(shapes(&layer.primitive, faded(*color, opacity)));
            return;
        }
        (Paint::Solid(color), Some(_)) => {
            tessellate(painter, shapes(&layer.primitive, faded(*color, opacity)))
        }
        (Paint::Gradient(stops), _) => {
            let white = shapes(&layer.primitive, faded(Color32::WHITE, opacity));
            gradient::apply(&tessellate(painter, white), stops)
        }
    };
    // WHY: turned after it is coloured, so a gradient turns with its shape.
    if let Some(turn) = layer.turn {
        mesh.rotate(Rot2::from_angle(turn.radians), turn.pivot);
    }
    painter.add(Shape::mesh(mesh));
}

impl Turn {
    /// Where `point` ends up.
    fn point(self, point: Pos2) -> Pos2 {
        self.pivot + Rot2::from_angle(self.radians) * (point - self.pivot)
    }
}

impl Paint {
    /// The colour, or a gradient's first.
    pub fn start_color(&self) -> Color32 {
        match self {
            Paint::Solid(color) => *color,
            Paint::Gradient(stops) => stops[0].color,
        }
    }
}

/// `shapes` as one mesh, anti-aliased as egui would draw them.
fn tessellate(painter: &Painter, shapes: Vec<Shape>) -> Mesh {
    let options = painter.ctx().tessellation_options(|options| *options);
    // WHY: the font texture's size is only read for text, and these shapes hold none.
    let mut tessellator = Tessellator::new(painter.pixels_per_point(), options, [1, 1], Vec::new());
    let mut mesh = Mesh::default();
    for shape in shapes {
        tessellator.tessellate_shape(shape, &mut mesh);
    }
    mesh
}

/// The shapes that draw any primitive but a Text in `color`. A Text needs the painter's fonts
/// to be laid out, so it has none here: [`paint`] draws it.
fn shapes(primitive: &Primitive, color: Color32) -> Vec<Shape> {
    match primitive {
        Primitive::Ellipse {
            center,
            radius,
            style,
        } => {
            let radius = radius.max(Vec2::ZERO);
            vec![match style {
                Style::Filled => Shape::ellipse_filled(*center, radius, color),
                Style::Outlined { thickness } => {
                    Shape::ellipse_stroke(*center, radius, stroke(*thickness, color))
                }
            }]
        }
        Primitive::Rectangle {
            rect,
            corner_radius,
            style,
        } => {
            // WHY: a Rectangle a Synapse sizes below 0 is drawn as nothing, not a panic in clamp.
            let shortest = rect.size().min_elem().max(0.0);
            let corners = CornerRadius::from(corner_radius.clamp(0.0, shortest / 2.0));
            vec![match style {
                Style::Filled => Shape::rect_filled(*rect, corners, color),
                Style::Outlined { thickness } => Shape::rect_stroke(
                    *rect,
                    corners,
                    stroke(*thickness, color),
                    StrokeKind::Middle,
                ),
            }]
        }
        Primitive::Figure { figure, style } => figure.shapes(*style, color),
        Primitive::Text { .. } => Vec::new(),
    }
}

fn faded(color: Color32, opacity: f32) -> Color32 {
    color.gamma_multiply(opacity.clamp(0.0, 1.0))
}

fn stroke(thickness: f32, color: Color32) -> Stroke {
    Stroke::new(thickness.max(0.0), color)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREEN: Color32 = Color32::from_rgb(0, 255, 0);

    fn layer(primitive: Primitive, opacity: f32) -> Layer {
        Layer {
            primitive,
            paint: Paint::Solid(GREEN),
            opacity,
            turn: None,
        }
    }

    /// What `layer` draws with a solid colour.
    fn drawn(layer: &Layer) -> Vec<Shape> {
        shapes(
            &layer.primitive,
            faded(layer.paint.start_color(), layer.opacity),
        )
    }

    #[test]
    fn a_filled_ellipse_has_its_opacity_applied() {
        let dot = layer(
            Primitive::Ellipse {
                center: Pos2::new(10.0, 20.0),
                radius: Vec2::new(5.0, 3.0),
                style: Style::Filled,
            },
            0.5,
        );
        let drawn = drawn(&dot);
        let [Shape::Ellipse(ellipse)] = drawn.as_slice() else {
            panic!("not one ellipse: {drawn:?}");
        };
        assert_eq!(ellipse.center, Pos2::new(10.0, 20.0));
        assert_eq!(ellipse.radius, Vec2::new(5.0, 3.0));
        assert_eq!(ellipse.fill, GREEN.gamma_multiply(0.5));
    }

    #[test]
    fn a_quarter_turn_is_clockwise_around_its_pivot() {
        let turn = Turn {
            radians: std::f32::consts::FRAC_PI_2,
            pivot: Pos2::new(10.0, 10.0),
        };
        let turned = turn.point(Pos2::new(30.0, 10.0));
        assert!(turned.distance(Pos2::new(10.0, 30.0)) < 1e-4, "{turned:?}");
    }

    #[test]
    fn negative_sizes_and_out_of_range_opacity_are_clamped() {
        let dot = layer(
            Primitive::Ellipse {
                center: Pos2::ZERO,
                radius: Vec2::new(-5.0, 2.0),
                style: Style::Filled,
            },
            3.0,
        );
        let drawn = drawn(&dot);
        let [Shape::Ellipse(ellipse)] = drawn.as_slice() else {
            panic!("not one ellipse: {drawn:?}");
        };
        assert_eq!(ellipse.radius, Vec2::new(0.0, 2.0));
        assert_eq!(ellipse.fill, GREEN);
    }

    #[test]
    fn an_outlined_shape_is_only_its_edge() {
        let ring = layer(
            Primitive::Ellipse {
                center: Pos2::ZERO,
                radius: Vec2::splat(10.0),
                style: Style::Outlined { thickness: 2.0 },
            },
            1.0,
        );
        let drawn = drawn(&ring);
        let [Shape::Ellipse(ellipse)] = drawn.as_slice() else {
            panic!("not one ellipse: {drawn:?}");
        };
        assert_eq!(ellipse.fill, Color32::TRANSPARENT);
        assert_eq!(ellipse.stroke, Stroke::new(2.0, GREEN));
    }

    #[test]
    fn a_rectangle_of_negative_size_does_not_panic() {
        let inside_out = layer(
            Primitive::Rectangle {
                rect: Rect::from_min_max(Pos2::new(10.0, 10.0), Pos2::ZERO),
                corner_radius: 6.0,
                style: Style::Filled,
            },
            1.0,
        );
        let drawn = drawn(&inside_out);
        let [Shape::Rect(rect)] = drawn.as_slice() else {
            panic!("not one rectangle: {drawn:?}");
        };
        assert_eq!(rect.corner_radius, CornerRadius::ZERO);
    }

    #[test]
    fn a_rectangles_corner_radius_is_cut_to_half_its_shorter_side() {
        let capsule = layer(
            Primitive::Rectangle {
                rect: Rect::from_min_size(Pos2::ZERO, Vec2::new(60.0, 20.0)),
                corner_radius: 50.0,
                style: Style::Filled,
            },
            1.0,
        );
        let drawn = drawn(&capsule);
        let [Shape::Rect(rect)] = drawn.as_slice() else {
            panic!("not one rectangle: {drawn:?}");
        };
        assert_eq!(rect.corner_radius, CornerRadius::same(10));
        assert_eq!(rect.fill, GREEN);
    }
}
