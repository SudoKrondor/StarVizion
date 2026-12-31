//! The part of a window a layer may be drawn in: the area of its Synapse (D108), and where it is in the areas of
//! several, what they have in common.
//!
//! egui cuts only at upright boxes, so what an area that is turned cuts off is cut off its triangles here.

use std::ops::RangeInclusive;
use std::sync::Arc;

use eframe::egui::{
    Color32, Galley, Mesh, Painter, Pos2, Rect, Shape,
    emath::Rot2,
    epaint::{
        TextShape, Vertex,
        text::{Glyph, PlacedRow, RowVisuals},
    },
    lerp,
};

/// How far a side may be off, in points, and still be upright: less than anyone sees.
const UPRIGHT: f32 = 1e-3;

/// Straight sides without an inward bend, which nothing is drawn outside of. In window coordinates, or in
/// whatever its corners are given in.
#[derive(Debug, Clone, PartialEq)]
pub struct Cut {
    /// Clockwise as seen; none if there is nothing inside.
    corners: Vec<Pos2>,
}

impl Cut {
    pub fn rect(rect: Rect) -> Cut {
        let corners = [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ];
        Cut::around(corners.to_vec())
    }

    fn around(mut corners: Vec<Pos2>) -> Cut {
        let area = twice_the_area(&corners);
        if area < 0.0 {
            corners.reverse();
        }
        // WHY: also for a side that is no number.
        if area == 0.0 || !area.is_finite() {
            corners.clear();
        }
        Cut { corners }
    }

    /// With each corner where `to` puts it, which keeps straight lines straight.
    #[must_use]
    pub fn moved(&self, to: impl Fn(Pos2) -> Pos2) -> Cut {
        Cut::around(self.corners.iter().copied().map(to).collect())
    }

    /// What is inside both.
    #[must_use]
    pub fn and(&self, other: &Cut) -> Cut {
        if other.is_empty() {
            return other.clone();
        }
        // WHY: exact, so two edges that are the same stay the same.
        if let (Some(one), Some(two)) = (self.upright(), other.upright()) {
            let both = one.intersect(two);
            let corners = both.is_positive().then_some(both);
            return corners.map_or(
                Cut {
                    corners: Vec::new(),
                },
                Cut::rect,
            );
        }
        let corners = other.inside(
            self.corners.clone(),
            |pos| *pos,
            |a: Pos2, b, t| a.lerp(b, t),
        );
        Cut::around(corners)
    }

    /// Whether nothing at all is inside.
    pub fn is_empty(&self) -> bool {
        self.corners.is_empty()
    }

    pub fn corners(&self) -> &[Pos2] {
        &self.corners
    }

    /// The smallest upright box around it.
    pub fn bounds(&self) -> Rect {
        Rect::from_points(&self.corners)
    }

    /// The box it is, if its sides are upright.
    pub fn upright(&self) -> Option<Rect> {
        let bounds = self.bounds();
        let on_a_corner = |at: &Pos2| {
            let near = |value: f32, side: f32| (value - side).abs() < UPRIGHT;
            (near(at.x, bounds.left()) || near(at.x, bounds.right()))
                && (near(at.y, bounds.top()) || near(at.y, bounds.bottom()))
        };
        (!self.is_empty() && self.corners.iter().all(on_a_corner)).then_some(bounds)
    }

    /// Its sides, each from one corner to the next with the inside on its right.
    pub fn sides(&self) -> impl Iterator<Item = (Pos2, Pos2)> {
        let next = self.corners.iter().cycle().skip(1);
        self.corners.iter().copied().zip(next.copied())
    }

    /// The outline `points` without what lies outside. `pos` is where one is, and `between` one part of the way
    /// from the first to the second.
    fn inside<P: Copy>(
        &self,
        mut points: Vec<P>,
        pos: impl Fn(&P) -> Pos2,
        between: impl Fn(P, P, f32) -> P,
    ) -> Vec<P> {
        for (from, to) in self.sides() {
            let along = to - from;
            let inward = |point: &P| {
                let there = pos(point) - from;
                along.x * there.y - along.y * there.x
            };
            let mut kept = Vec::with_capacity(points.len() + 1);
            for (at, &point) in points.iter().enumerate() {
                let next = points[(at + 1) % points.len()];
                let (here, there) = (inward(&point), inward(&next));
                if here >= 0.0 {
                    kept.push(point);
                }
                if (here > 0.0 && there < 0.0) || (here < 0.0 && there > 0.0) {
                    kept.push(between(point, next, here / (here - there)));
                }
            }
            points = kept;
        }
        points
    }

    fn holds(&self, point: Pos2) -> bool {
        self.sides().all(|(from, to)| {
            let (along, there) = (to - from, point - from);
            along.x * there.y - along.y * there.x >= 0.0
        })
    }

    /// Takes what lies outside off `mesh`. Its vertices keep their places in the list; new ones come after them.
    fn cut_mesh(&self, mesh: &mut Mesh) {
        let held: Vec<bool> = (mesh.vertices.iter())
            .map(|vertex| self.holds(vertex.pos))
            .collect();
        let mut indices = Vec::with_capacity(mesh.indices.len());
        for triangle in mesh.indices.as_chunks::<3>().0 {
            if triangle.iter().all(|&index| held[index as usize]) {
                indices.extend(triangle);
                continue;
            }
            let corners = triangle.map(|index| mesh.vertices[index as usize]);
            let left = self.inside(corners.to_vec(), |vertex| vertex.pos, vertex_between);
            let first = mesh.vertices.len() as u32;
            for second in 1..(left.len() as u32).saturating_sub(1) {
                indices.extend([first, first + second, first + second + 1]);
            }
            mesh.vertices.extend(left);
        }
        mesh.indices = indices;
    }

    /// `text` without what of its letters lies outside.
    fn cut_text(&self, text: &TextShape) -> TextShape {
        let turn = Rot2::from_angle(text.angle);
        let mut galley = Galley::clone(&text.galley);
        galley.mesh_bounds = Rect::NOTHING;
        for placed in &mut galley.rows {
            let corner = std::mem::take(&mut placed.pos).to_vec2();
            let row = Arc::make_mut(&mut placed.row);
            let visuals = &mut row.visuals;
            for vertex in &mut visuals.mesh.vertices {
                vertex.pos = text.pos + turn * (corner + vertex.pos.to_vec2());
            }
            whiten_emojis(&row.glyphs, visuals);
            self.cut_mesh(&mut visuals.mesh);
            visuals.mesh_bounds = visuals.mesh.calc_bounds();
            galley.mesh_bounds |= visuals.mesh_bounds;
        }
        TextShape {
            pos: Pos2::ZERO,
            angle: 0.0,
            galley: Arc::new(galley),
            ..text.clone()
        }
    }
}

/// egui gives an emoji its own colours by the place of its vertices in the list, which the new ones that a cut makes
/// do not have. So its vertices are white here, which leaves it its colours.
/// A gradient did so already, and says so with an empty range.
fn whiten_emojis(glyphs: &[Glyph], visuals: &mut RowVisuals) {
    for glyph in glyphs.iter().filter(|glyph| glyph.is_color) {
        let first = glyph.first_vertex as usize;
        if !visuals.glyph_vertex_range.contains(&first) {
            continue;
        }
        for vertex in visuals.mesh.vertices.iter_mut().skip(first).take(4) {
            vertex.color = Color32::from_white_alpha(vertex.color.a());
        }
    }
}

/// Takes what is left or right of `sides` off a line of a galley, in the galley's own coordinates.
pub(crate) fn cut_row(placed: &mut PlacedRow, sides: RangeInclusive<f32>) {
    let corner = placed.pos.x;
    let row = Arc::make_mut(&mut placed.row);
    let visuals = &mut row.visuals;
    let drawn = visuals.mesh.calc_bounds();
    if !drawn.is_positive() {
        return;
    }
    let sides = sides.start() - corner..=sides.end() - corner;
    // WHY: a line is cut at its sides only, so the cut is higher than it.
    let cut = Cut::rect(Rect::from_x_y_ranges(sides, drawn.y_range().expand(1.0)));
    whiten_emojis(&row.glyphs, visuals);
    if cut.is_empty() {
        visuals.mesh.indices.clear();
        visuals.mesh_bounds = Rect::NOTHING;
    } else {
        cut.cut_mesh(&mut visuals.mesh);
        visuals.mesh_bounds = drawn.intersect(cut.bounds());
    }
}

fn vertex_between(from: Vertex, to: Vertex, part: f32) -> Vertex {
    let (one, other) = (from.color.to_array(), to.color.to_array());
    // WHY: the cast cannot lose anything: between two channels, rounded.
    let channel = |at: usize| lerp(f32::from(one[at])..=f32::from(other[at]), part).round() as u8;
    Vertex {
        pos: from.pos.lerp(to.pos, part),
        uv: from.uv.lerp(to.uv, part),
        color: Color32::from_rgba_premultiplied(channel(0), channel(1), channel(2), channel(3)),
    }
}

/// Above 0 if `corners` go round clockwise as seen, with Y down.
fn twice_the_area(corners: &[Pos2]) -> f32 {
    let next = corners.iter().cycle().skip(1);
    let sides = corners.iter().zip(next);
    sides.map(|(a, b)| a.x * b.y - b.x * a.y).sum()
}

/// A painter whose shapes stop at a cut.
pub(crate) struct CutPainter<'a> {
    pub(crate) painter: Painter,
    /// The cut, if its sides are not upright: the painter does the others itself.
    turned: Option<&'a Cut>,
}

impl<'a> CutPainter<'a> {
    /// `None` if there is nothing inside `cut`.
    pub(crate) fn new(painter: &Painter, cut: Option<&'a Cut>) -> Option<CutPainter<'a>> {
        let Some(cut) = cut else {
            return Some(CutPainter {
                painter: painter.clone(),
                turned: None,
            });
        };
        if cut.is_empty() {
            return None;
        }
        let upright = cut.upright();
        Some(CutPainter {
            painter: painter.with_clip_rect(cut.bounds()),
            turned: upright.is_none().then_some(cut),
        })
    }

    /// Adds `shape`, which is a mesh or words if this one is [`CutPainter::is_turned`].
    pub(crate) fn add(&self, shape: impl Into<Shape>) {
        let shape = shape.into();
        self.painter.add(match (self.turned, shape) {
            (Some(cut), Shape::Mesh(mut mesh)) => {
                cut.cut_mesh(Arc::make_mut(&mut mesh));
                Shape::Mesh(mesh)
            }
            (Some(cut), Shape::Text(text)) => cut.cut_text(&text).into(),
            (_, shape) => shape,
        });
    }

    /// Whether what it adds is cut triangle by triangle.
    pub(crate) fn is_turned(&self) -> bool {
        self.turned.is_some()
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{pos2, vec2};

    use super::*;

    fn square(from: f32, to: f32) -> Cut {
        Cut::rect(Rect::from_min_max(pos2(from, from), pos2(to, to)))
    }

    /// A square from 0 to 10 on its tip.
    fn on_its_tip() -> Cut {
        let turn = Rot2::from_angle(std::f32::consts::FRAC_PI_4);
        square(0.0, 10.0).moved(|corner| pos2(5.0, 5.0) + turn * (corner - pos2(5.0, 5.0)))
    }

    fn area(mesh: &Mesh) -> f32 {
        let triangles = mesh.indices.as_chunks::<3>().0.iter();
        let area = |corners: &[u32; 3]| {
            let corners = corners.map(|index| mesh.vertices[index as usize].pos);
            twice_the_area(&corners).abs() / 2.0
        };
        triangles.map(area).sum()
    }

    #[test]
    fn two_have_in_common_what_is_inside_both() {
        let both = square(0.0, 10.0).and(&square(4.0, 20.0));
        assert_eq!(both.upright(), Some(square(4.0, 10.0).bounds()));
        assert!(square(0.0, 4.0).and(&square(5.0, 9.0)).is_empty());
        assert!(square(0.0, 4.0).and(&square(4.0, 9.0)).is_empty());
        let nothing = square(0.0, 0.0);
        assert!(nothing.is_empty() && square(0.0, 9.0).and(&nothing).is_empty());
        assert!(nothing.and(&square(0.0, 9.0)).is_empty());
        let cornered = square(0.0, 10.0).and(&on_its_tip());
        assert_eq!(cornered.corners().len(), 8);
        assert_eq!(cornered.upright(), None);
    }

    #[test]
    fn one_that_is_mirrored_or_turned_a_quarter_is_still_upright() {
        let mirrored = square(2.0, 6.0).moved(|corner| pos2(-corner.x, corner.y));
        let expected = Rect::from_min_max(pos2(-6.0, 2.0), pos2(-2.0, 6.0));
        assert_eq!(mirrored.upright(), Some(expected));
        assert!(!mirrored.and(&Cut::rect(expected.expand(1.0))).is_empty());
        let turn = Rot2::from_angle(std::f32::consts::FRAC_PI_2);
        let turned = square(2.0, 6.0).moved(|corner| (turn * corner.to_vec2()).to_pos2());
        assert!(turned.upright().is_some());
    }

    #[test]
    fn a_mesh_keeps_what_is_inside_with_its_colours() {
        let mut mesh = Mesh::default();
        let (dark, light) = (Color32::from_gray(0), Color32::from_gray(200));
        for (at, colour) in [
            (pos2(0.0, 0.0), dark),
            (pos2(10.0, 0.0), light),
            (pos2(10.0, 10.0), light),
            (pos2(0.0, 10.0), dark),
        ] {
            mesh.colored_vertex(at, colour);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        let whole = mesh.clone();

        square(-1.0, 11.0).cut_mesh(&mut mesh);
        assert_eq!(mesh, whole, "nothing to cut off");

        let mut half = whole.clone();
        Cut::rect(Rect::from_min_size(Pos2::ZERO, vec2(5.0, 10.0))).cut_mesh(&mut half);
        assert!((area(&half) - 50.0).abs() < 1e-3);
        let used = half
            .indices
            .iter()
            .map(|&index| half.vertices[index as usize]);
        for vertex in used {
            let expected = (vertex.pos.x * 20.0).round() as i32;
            assert!((i32::from(vertex.color.r()) - expected).abs() <= 1);
        }

        let mut tip = whole;
        on_its_tip().cut_mesh(&mut tip);
        // What is left of a square of 10 without its four corners.
        let corner = 5.0 * 2.0_f32.sqrt();
        let expected = 100.0 - 2.0 * (10.0 - corner).powi(2);
        assert!((area(&tip) - expected).abs() < 1e-2, "{}", area(&tip));
    }
}
