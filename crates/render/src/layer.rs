//! One drawn Engram, placed in window coordinates, turned into egui shapes
//! (`docs/vizlet-and-node-system.md`, Engrams).

use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Shape, Stroke, Vec2};

/// One Engram as a Vizlet window draws it, with its values already worked out, in window
/// coordinates (egui points). An Engram that is not shown is not given to `render` at all.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub primitive: Primitive,
    /// 0.0 (invisible) to 1.0; anything outside is clamped.
    pub opacity: f32,
}

/// What a layer draws.
#[derive(Debug, Clone, PartialEq)]
pub enum Primitive {
    Circle {
        center: Pos2,
        radius: f32,
        color: Color32,
    },
    /// A filled bar along an axis through `center`: 0° points right, 90° down. Its whole length is
    /// shown as a faint track, and `fill` of it in full colour.
    Bar {
        center: Pos2,
        length: f32,
        thickness: f32,
        rotation_degrees: f32,
        /// 0.0 to 1.0 from the origin end, or −1.0 to 1.0 from the middle; clamped.
        fill: f32,
        origin: BarOrigin,
        color: Color32,
    },
    /// One line of text in the bundled font, `size` points high, placed at `anchor` by
    /// `alignment` (left-centre, centre or right-centre).
    Text {
        anchor: Pos2,
        alignment: Align2,
        content: String,
        size: f32,
        color: Color32,
    },
}

/// Where a Bar's fill starts (`docs/vizlet-and-node-system.md`, Bar Fill Options).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BarOrigin {
    /// From the low end (left at 0°), for values from zero to full, such as a throttle.
    #[default]
    Low,
    /// From the middle outwards, for an axis that rests at its centre.
    Midpoint,
    /// From the high end, so a full value looks empty: for countdowns.
    High,
}

/// How much of a Bar's colour its track keeps.
const TRACK_OPACITY: f32 = 0.2;

/// Draws `layer` with `painter`.
pub fn paint(painter: &Painter, layer: &Layer) {
    let Primitive::Text {
        anchor,
        alignment,
        content,
        size,
        color,
    } = &layer.primitive
    else {
        painter.extend(shapes(layer));
        return;
    };
    // WHY: egui cannot lay out text at size 0 or below; such a Text draws nothing.
    if *size <= 0.0 {
        return;
    }
    let color = color.gamma_multiply(layer.opacity.clamp(0.0, 1.0));
    painter.text(
        *anchor,
        *alignment,
        content,
        FontId::proportional(*size),
        color,
    );
}

/// The shapes that draw a Circle or a Bar, back to front. A Text needs the painter's fonts to be
/// laid out, so it has none here: [`paint`] draws it.
pub fn shapes(layer: &Layer) -> Vec<Shape> {
    let opacity = layer.opacity.clamp(0.0, 1.0);
    match &layer.primitive {
        Primitive::Circle {
            center,
            radius,
            color,
        } => vec![Shape::circle_filled(
            *center,
            radius.max(0.0),
            color.gamma_multiply(opacity),
        )],
        Primitive::Bar {
            center,
            length,
            thickness,
            rotation_degrees,
            fill,
            origin,
            color,
        } => {
            let axis = BarAxis::new(*center, *length, *thickness, *rotation_degrees);
            let color = color.gamma_multiply(opacity);
            let mut shapes = vec![axis.quad(
                -axis.half_length,
                axis.half_length,
                color.gamma_multiply(TRACK_OPACITY),
            )];
            let (from, to) = axis.filled(*fill, *origin);
            if from != to {
                shapes.push(axis.quad(from, to, color));
            }
            shapes
        }
        Primitive::Text { .. } => Vec::new(),
    }
}

/// A Bar's axis: positions along it run from −`half_length` to `half_length` around the centre.
struct BarAxis {
    center: Pos2,
    half_length: f32,
    half_thickness: f32,
    direction: Vec2,
}

impl BarAxis {
    fn new(center: Pos2, length: f32, thickness: f32, rotation_degrees: f32) -> BarAxis {
        BarAxis {
            center,
            half_length: length.max(0.0) / 2.0,
            half_thickness: thickness.max(0.0) / 2.0,
            direction: Vec2::angled(rotation_degrees.to_radians()),
        }
    }

    /// The stretch of the axis that `fill` covers, from where its origin puts it.
    fn filled(&self, fill: f32, origin: BarOrigin) -> (f32, f32) {
        let length = self.half_length * 2.0;
        match origin {
            BarOrigin::Low => (
                -self.half_length,
                -self.half_length + fill.clamp(0.0, 1.0) * length,
            ),
            BarOrigin::High => (
                self.half_length - fill.clamp(0.0, 1.0) * length,
                self.half_length,
            ),
            BarOrigin::Midpoint => {
                let end = fill.clamp(-1.0, 1.0) * self.half_length;
                (end.min(0.0), end.max(0.0))
            }
        }
    }

    /// The bar's thickness between two positions on the axis, its corners clockwise on screen.
    fn quad(&self, from: f32, to: f32, color: Color32) -> Shape {
        // WHY: perpendicular to the axis, pointing down the screen at 0°, which makes the corners
        // run clockwise: the winding egui fills fastest.
        let across = Vec2::new(-self.direction.y, self.direction.x) * self.half_thickness;
        let at = |position: f32| self.center + self.direction * position;
        let points = vec![
            at(from) - across,
            at(to) - across,
            at(to) + across,
            at(from) + across,
        ];
        Shape::convex_polygon(points, color, Stroke::NONE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREEN: Color32 = Color32::from_rgb(0, 255, 0);

    fn layer(primitive: Primitive) -> Layer {
        Layer {
            primitive,
            opacity: 1.0,
        }
    }

    fn bar(fill: f32, origin: BarOrigin, rotation_degrees: f32) -> Layer {
        layer(Primitive::Bar {
            center: Pos2::new(100.0, 50.0),
            length: 80.0,
            thickness: 10.0,
            rotation_degrees,
            fill,
            origin,
            color: GREEN,
        })
    }

    /// The corners of a polygon shape, rounded to whole points.
    fn corners(shape: &Shape) -> Vec<(f32, f32)> {
        let Shape::Path(path) = shape else {
            panic!("not a polygon: {shape:?}");
        };
        path.points
            .iter()
            .map(|p| (p.x.round(), p.y.round()))
            .collect()
    }

    fn fill_colour(shape: &Shape) -> Color32 {
        let Shape::Path(path) = shape else {
            panic!("not a polygon: {shape:?}");
        };
        path.fill
    }

    #[test]
    fn a_circle_has_its_opacity_applied() {
        let dot = Layer {
            primitive: Primitive::Circle {
                center: Pos2::new(10.0, 20.0),
                radius: 5.0,
                color: GREEN,
            },
            opacity: 0.5,
        };
        let drawn = shapes(&dot);
        let [Shape::Circle(circle)] = drawn.as_slice() else {
            panic!("not one circle");
        };
        assert_eq!(circle.center, Pos2::new(10.0, 20.0));
        assert_eq!(circle.radius, 5.0);
        assert_eq!(circle.fill, GREEN.gamma_multiply(0.5));
    }

    #[test]
    fn negative_sizes_and_out_of_range_opacity_are_clamped() {
        let dot = Layer {
            primitive: Primitive::Circle {
                center: Pos2::ZERO,
                radius: -5.0,
                color: GREEN,
            },
            opacity: 3.0,
        };
        let drawn = shapes(&dot);
        let [Shape::Circle(circle)] = drawn.as_slice() else {
            panic!("not one circle");
        };
        assert_eq!(circle.radius, 0.0);
        assert_eq!(circle.fill, GREEN);
    }

    #[test]
    fn a_bar_is_a_faint_track_and_its_fill() {
        let shapes = shapes(&bar(0.25, BarOrigin::Low, 0.0));
        assert_eq!(shapes.len(), 2);
        assert_eq!(
            corners(&shapes[0]),
            [(60.0, 45.0), (140.0, 45.0), (140.0, 55.0), (60.0, 55.0)]
        );
        assert_eq!(fill_colour(&shapes[0]), GREEN.gamma_multiply(TRACK_OPACITY));
        assert_eq!(
            corners(&shapes[1]),
            [(60.0, 45.0), (80.0, 45.0), (80.0, 55.0), (60.0, 55.0)]
        );
        assert_eq!(fill_colour(&shapes[1]), GREEN);
    }

    #[test]
    fn a_bar_fills_from_its_origin() {
        let fill_x = |fill, origin| {
            let shapes = shapes(&bar(fill, origin, 0.0));
            let corners = corners(&shapes[1]);
            (corners[0].0, corners[1].0)
        };
        assert_eq!(fill_x(0.25, BarOrigin::High), (120.0, 140.0));
        assert_eq!(fill_x(0.5, BarOrigin::Midpoint), (100.0, 120.0));
        assert_eq!(fill_x(-0.5, BarOrigin::Midpoint), (80.0, 100.0));
        assert_eq!(fill_x(2.0, BarOrigin::Low), (60.0, 140.0));
    }

    #[test]
    fn an_empty_bar_is_only_its_track() {
        assert_eq!(shapes(&bar(0.0, BarOrigin::Low, 0.0)).len(), 1);
        assert_eq!(shapes(&bar(0.0, BarOrigin::Midpoint, 0.0)).len(), 1);
    }

    #[test]
    fn a_bar_at_90_degrees_points_down() {
        let shapes = shapes(&bar(1.0, BarOrigin::Low, 90.0));
        assert_eq!(
            corners(&shapes[1]),
            [(105.0, 10.0), (105.0, 90.0), (95.0, 90.0), (95.0, 10.0)]
        );
    }
}
