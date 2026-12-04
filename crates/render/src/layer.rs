//! A layer's primitive, placed in window coordinates, turned into egui shapes
//! (`docs/vizlet-and-node-system.md`, Primitives).

use eframe::egui::{
    Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureId, Vec2, emath::Rot2,
};

/// One NeuroNode's evaluated values, in window coordinates (egui points). A layer that is not
/// visible is not given to `render` at all.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub primitive: Primitive,
    /// 0.0 (invisible) to 1.0; anything outside is clamped.
    pub opacity: f32,
}

/// What a layer draws.
#[derive(Debug, Clone, PartialEq)]
pub enum Primitive {
    Dot {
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
    /// An image whose longer side is `size`, keeping its proportions, rotated about its centre.
    Bitmap {
        center: Pos2,
        size: f32,
        rotation_degrees: f32,
        texture: TextureId,
        /// The image's own size, for its proportions.
        image_size: Vec2,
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
    painter.extend(shapes(layer));
}

/// The shapes that draw `layer`, back to front.
pub fn shapes(layer: &Layer) -> Vec<Shape> {
    let opacity = layer.opacity.clamp(0.0, 1.0);
    match &layer.primitive {
        Primitive::Dot {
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
        Primitive::Bitmap {
            center,
            size,
            rotation_degrees,
            texture,
            image_size,
        } => vec![bitmap(
            *center,
            *size,
            *rotation_degrees,
            *texture,
            *image_size,
            opacity,
        )],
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

fn bitmap(
    center: Pos2,
    size: f32,
    rotation_degrees: f32,
    texture: TextureId,
    image_size: Vec2,
    opacity: f32,
) -> Shape {
    let scale = size.max(0.0) / image_size.max_elem().max(1.0);
    let rect = Rect::from_center_size(center, image_size * scale);
    let mut mesh = Mesh::with_texture(texture);
    let whole_image = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    mesh.add_rect_with_uv(rect, whole_image, Color32::WHITE.gamma_multiply(opacity));
    mesh.rotate(Rot2::from_angle(rotation_degrees.to_radians()), center);
    Shape::mesh(mesh)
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
    fn a_dot_is_a_circle_with_its_opacity_applied() {
        let dot = Layer {
            primitive: Primitive::Dot {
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
            primitive: Primitive::Dot {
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

    #[test]
    fn a_bitmap_keeps_its_proportions_and_turns_about_its_centre() {
        let bitmap = |rotation_degrees| {
            let layer = Layer {
                primitive: Primitive::Bitmap {
                    center: Pos2::new(100.0, 100.0),
                    size: 50.0,
                    rotation_degrees,
                    texture: TextureId::Managed(7),
                    image_size: Vec2::new(200.0, 100.0),
                },
                opacity: 0.5,
            };
            let drawn = shapes(&layer);
            let [Shape::Mesh(mesh)] = drawn.as_slice() else {
                panic!("not one mesh");
            };
            mesh.as_ref().clone()
        };
        let flat = bitmap(0.0);
        assert_eq!(flat.texture_id, TextureId::Managed(7));
        let bounds = flat.calc_bounds();
        assert_eq!(
            bounds,
            Rect::from_center_size(Pos2::new(100.0, 100.0), Vec2::new(50.0, 25.0))
        );
        assert!(
            flat.vertices
                .iter()
                .all(|vertex| vertex.color == Color32::WHITE.gamma_multiply(0.5))
        );
        let turned = bitmap(90.0).calc_bounds();
        assert!((turned.width() - 25.0).abs() < 1e-3 && (turned.height() - 50.0).abs() < 1e-3);
        assert!((turned.center() - Pos2::new(100.0, 100.0)).length() < 1e-3);
    }
}
