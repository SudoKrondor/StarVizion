//! One drawn Engram, placed in window coordinates, turned into egui shapes
//! (`docs/vizlet-and-node-system.md`, Engrams and Shape Presets).
//!
//! Shapes are drawn natively, not through their StarCalc formulas, while their settings work as
//! settings (D36).

use eframe::egui::{
    Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2,
};

/// One Engram as a Vizlet window draws it, with its values already worked out, in window
/// coordinates (egui points). An Engram that is not shown is not given to `render` at all.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub primitive: Primitive,
    pub color: Color32,
    /// 0.0 (invisible) to 1.0; anything outside is clamped.
    pub opacity: f32,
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
    let Primitive::Text {
        anchor,
        alignment,
        content,
        size,
    } = &layer.primitive
    else {
        painter.extend(shapes(layer));
        return;
    };
    // WHY: egui cannot lay out text at size 0 or below; such a Text draws nothing.
    if *size <= 0.0 {
        return;
    }
    painter.text(
        *anchor,
        *alignment,
        content,
        FontId::proportional(*size),
        faded(layer),
    );
}

/// The shapes that draw an Ellipse or a Rectangle. A Text needs the painter's fonts to be laid
/// out, so it has none here: [`paint`] draws it.
pub fn shapes(layer: &Layer) -> Vec<Shape> {
    let color = faded(layer);
    match &layer.primitive {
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
            let corners =
                CornerRadius::from(corner_radius.clamp(0.0, rect.size().min_elem() / 2.0));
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
        Primitive::Text { .. } => Vec::new(),
    }
}

fn faded(layer: &Layer) -> Color32 {
    layer.color.gamma_multiply(layer.opacity.clamp(0.0, 1.0))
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
            color: GREEN,
            opacity,
        }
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
        let drawn = shapes(&dot);
        let [Shape::Ellipse(ellipse)] = drawn.as_slice() else {
            panic!("not one ellipse: {drawn:?}");
        };
        assert_eq!(ellipse.center, Pos2::new(10.0, 20.0));
        assert_eq!(ellipse.radius, Vec2::new(5.0, 3.0));
        assert_eq!(ellipse.fill, GREEN.gamma_multiply(0.5));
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
        let drawn = shapes(&dot);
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
        let drawn = shapes(&ring);
        let [Shape::Ellipse(ellipse)] = drawn.as_slice() else {
            panic!("not one ellipse: {drawn:?}");
        };
        assert_eq!(ellipse.fill, Color32::TRANSPARENT);
        assert_eq!(ellipse.stroke, Stroke::new(2.0, GREEN));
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
        let drawn = shapes(&capsule);
        let [Shape::Rect(rect)] = drawn.as_slice() else {
            panic!("not one rectangle: {drawn:?}");
        };
        assert_eq!(rect.corner_radius, CornerRadius::same(10));
        assert_eq!(rect.fill, GREEN);
    }
}
