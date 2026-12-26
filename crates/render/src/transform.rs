//! How a layer is turned, resized, mirrored and slanted as it is drawn: what the Kinesis of the
//! Synapses before it add up to (D69).

use eframe::egui::{Mesh, Pos2, Vec2, emath::Rot2};

/// How far the drawing's detail follows its scale, either way. A curve is cut into ever more
/// pieces as it grows, and past this nobody sees the difference.
const DETAIL: std::ops::RangeInclusive<f32> = 0.01..=100.0;

/// How much of a whole turn or of its size a transform may be off and still count as only turned.
const ROUNDING: f32 = 1e-5;

/// Where a layer's points go: `pivot` stays where it is, and a step of 1 right or down of it
/// becomes `x_axis` or `y_axis`. In window coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    pub x_axis: Vec2,
    pub y_axis: Vec2,
    pub pivot: Pos2,
}

impl Transform {
    /// Turned by `radians`, clockwise, around `pivot`.
    pub fn turned(radians: f32, pivot: Pos2) -> Transform {
        let (sin, cos) = radians.sin_cos();
        Transform {
            x_axis: Vec2::new(cos, sin),
            y_axis: Vec2::new(-sin, cos),
            pivot,
        }
    }

    /// Where `point` ends up.
    pub fn point(self, point: Pos2) -> Pos2 {
        let from = point - self.pivot;
        self.pivot + self.x_axis * from.x + self.y_axis * from.y
    }

    /// The turn in radians, if turning is all it does.
    pub(crate) fn only_turned(self) -> Option<f32> {
        // WHY: `rot90` turns the other way, so for a turn the two cancel out.
        let square = self.x_axis.rot90() + self.y_axis;
        let is_turn = (self.x_axis.length() - 1.0).abs() < ROUNDING && square.length() < ROUNDING;
        is_turn.then(|| self.x_axis.angle())
    }

    /// Whether it draws nothing: squashed to a line or a point, or not a finite size.
    pub(crate) fn is_flat(self) -> bool {
        let area = self.x_axis.x * self.y_axis.y - self.x_axis.y * self.y_axis.x;
        area == 0.0 || !area.is_finite() || !self.pivot.is_finite()
    }

    /// How many times finer the layer is worked out than it is drawn at: its largest scale, so a
    /// drawing made bigger keeps smooth curves and thin, soft edges.
    pub(crate) fn detail(self) -> f32 {
        if self.only_turned().is_some() {
            return 1.0;
        }
        self.largest_scale().clamp(*DETAIL.start(), *DETAIL.end())
    }

    /// The largest factor any line of the layer grows by: the matrix's largest singular value.
    fn largest_scale(self) -> f32 {
        let (x, y) = (self.x_axis, self.y_axis);
        let same = Vec2::new(x.x + y.y, x.y - y.x).length();
        let mirrored = Vec2::new(x.x - y.y, x.y + y.x).length();
        f32::midpoint(same, mirrored)
    }

    pub(crate) fn apply(self, mesh: &mut Mesh) {
        if let Some(radians) = self.only_turned() {
            mesh.rotate(Rot2::from_angle(radians), self.pivot);
            return;
        }
        for vertex in &mut mesh.vertices {
            vertex.pos = self.point(vertex.pos);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn axes(x_axis: [f32; 2], y_axis: [f32; 2]) -> Transform {
        Transform {
            x_axis: x_axis.into(),
            y_axis: y_axis.into(),
            pivot: Pos2::new(10.0, 10.0),
        }
    }

    #[test]
    fn a_quarter_turn_is_clockwise_around_its_pivot() {
        let turn = Transform::turned(std::f32::consts::FRAC_PI_2, Pos2::new(10.0, 10.0));
        let turned = turn.point(Pos2::new(30.0, 10.0));
        assert!(turned.distance(Pos2::new(10.0, 30.0)) < 1e-4, "{turned:?}");
    }

    #[test]
    fn a_turn_is_told_from_a_mirror_a_scale_and_a_slant() {
        for degrees in [-170.0_f32, -30.0, 0.0, 45.0, 90.0, 179.0] {
            let radians = degrees.to_radians();
            let found = Transform::turned(radians, Pos2::ZERO)
                .only_turned()
                .unwrap();
            assert!((found - radians).abs() < 1e-4, "{degrees}: {found}");
        }
        for other in [
            axes([-1.0, 0.0], [0.0, 1.0]),
            axes([2.0, 0.0], [0.0, 2.0]),
            axes([1.0, 0.0], [0.5, 1.0]),
        ] {
            assert_eq!(other.only_turned(), None, "{other:?}");
        }
    }

    #[test]
    fn the_detail_is_the_largest_scale_within_limits() {
        assert_eq!(axes([3.0, 0.0], [0.0, 0.5]).detail(), 3.0);
        assert_eq!(axes([-3.0, 0.0], [0.0, 0.5]).detail(), 3.0);
        assert_eq!(axes([5000.0, 0.0], [0.0, 1.0]).detail(), 100.0);
        assert_eq!(axes([1e-6, 0.0], [0.0, 1e-6]).detail(), 0.01);
        assert_eq!(Transform::turned(1.0, Pos2::ZERO).detail(), 1.0);
    }

    #[test]
    fn a_scale_of_nothing_is_flat() {
        assert!(axes([0.0, 0.0], [0.0, 1.0]).is_flat());
        assert!(axes([1.0, 1.0], [1.0, 1.0]).is_flat());
        assert!(axes([f32::NAN, 0.0], [0.0, 1.0]).is_flat());
        assert!(!axes([-1.0, 0.0], [0.0, 1.0]).is_flat());
    }
}
