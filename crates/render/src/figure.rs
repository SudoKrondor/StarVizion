//! What a native shape draws, as areas and strokes in window coordinates, turned into egui
//! shapes (`docs/vizlet-and-node-system.md`, Shape Presets, "Drawn natively").
//!
//! egui fills only convex polygons, so an area is cut into triangles here (ear clipping) and its
//! edge is given a thin feathered rim, as egui gives its own convex fills, so it is not jagged.

use eframe::egui::{Color32, Mesh, Pos2, Shape, Stroke, Vec2};

/// The width of the rim that fades an area's edge out, in points of the window.
const FEATHER: f32 = 1.0;

/// A dash period shorter than this is drawn as a solid line: dashes that small cannot be seen,
/// and a long line would be cut into a great many pieces.
const MIN_DASH_PERIOD: f32 = 1.0;

/// A line that would be cut into more dashes than this is drawn solid: so many cannot be told
/// apart, and cutting a line far longer than its period loses f32 precision and never ends.
const MAX_DASHES: f32 = 10_000.0;

/// What a native shape draws.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Figure {
    /// Filled, outlined or both, as the layer says.
    pub areas: Vec<Area>,
    /// The inside of each part of a closed Path: filled while Fill is on, not drawn when it is off.
    pub inside: Vec<Area>,
    /// Drawn at their own thickness, filled or not.
    pub strokes: Vec<Polyline>,
    /// Round dots, filled whatever the layer says, as its lines are.
    pub dots: Vec<Dot>,
}

/// A round dot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dot {
    pub center: Pos2,
    pub radius: f32,
}

/// A filled region: its edges and the triangles that fill it.
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    /// Outer edges wind with a positive [`signed_area`], holes with a negative one.
    contours: Vec<Vec<Pos2>>,
    triangles: Vec<[Pos2; 3]>,
}

/// A line through `points`, `thickness` points wide.
#[derive(Debug, Clone, PartialEq)]
pub struct Polyline {
    pub points: Vec<Pos2>,
    /// The last point joins the first. A closed line has no ends, so no caps unless dashed.
    pub closed: bool,
    pub thickness: f32,
    /// On both ends of the line, or of every dash.
    pub caps: Caps,
    pub dashes: Option<Dashes>,
    /// How solid it is beside the figure's other lines: 1 as they are, 0 not seen.
    pub strength: f32,
}

/// How a line's ends are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Caps {
    /// Cut square at the end point.
    Flat,
    /// A half circle past the end point.
    Round,
    /// Cut square half the thickness past the end point.
    Square,
}

/// Dashes along a line: `dash` points drawn, then `gap` points left out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dashes {
    pub dash: f32,
    pub gap: f32,
}

impl Figure {
    /// The egui shapes that draw it in `color`, without its outline: its areas if `filled`, and
    /// its lines. It is drawn `detail` times as big as it is here.
    pub(crate) fn body(&self, filled: bool, color: Color32, detail: f32) -> Vec<Shape> {
        let mut shapes = if filled {
            self.inside(color, detail)
        } else {
            Vec::new()
        };
        for stroke in &self.strokes {
            stroke.shapes(color.gamma_multiply(stroke.strength), &mut shapes);
        }
        self.dot_shapes(color, &mut shapes);
        shapes
    }

    fn dot_shapes(&self, color: Color32, shapes: &mut Vec<Shape>) {
        let seen = self.dots.iter().filter(|dot| dot.radius > 0.0);
        shapes.extend(seen.map(|dot| Shape::circle_filled(dot.center, dot.radius, color)));
    }

    /// The inside of its areas and of a closed Path in `color`, filled or not.
    pub(crate) fn inside(&self, color: Color32, detail: f32) -> Vec<Shape> {
        let areas = self.areas.iter().chain(&self.inside);
        areas
            .map(|area| Shape::mesh(area.fill(color, FEATHER / detail)))
            .collect()
    }

    /// Its lines and dots in `color`, a closed line whole though it is dashed: that is the edge of an
    /// inside. A faint line is as solid as the others.
    pub(crate) fn whole_lines(&self, color: Color32) -> Vec<Shape> {
        let mut shapes = Vec::new();
        for stroke in &self.strokes {
            let dashes = stroke.dashes.filter(|_| !stroke.closed);
            let whole = Polyline {
                dashes,
                ..stroke.clone()
            };
            whole.shapes(color, &mut shapes);
        }
        self.dot_shapes(color, &mut shapes);
        shapes
    }

    /// Whether it has a line or a dot thick enough to be drawn.
    pub(crate) fn has_lines(&self) -> bool {
        self.strokes.iter().any(|stroke| stroke.thickness > 0.0)
            || self.dots.iter().any(|dot| dot.radius > 0.0)
    }

    /// The edges of its areas, each moved `by` points outward, or inward when negative.
    // WHY: not of a closed Path's inside, whose edge is a line of its own.
    pub(crate) fn edge_contours(&self, by: f32) -> Vec<Vec<Pos2>> {
        let contours = self.areas.iter().flat_map(|area| &area.contours);
        contours
            .map(|contour| {
                if by == 0.0 {
                    return contour.clone();
                }
                let count = contour.len();
                (0..count)
                    .map(|i| {
                        let previous = contour[(i + count - 1) % count];
                        let next = contour[(i + 1) % count];
                        contour[i] + miter(previous, contour[i], next) * by
                    })
                    .collect()
            })
            .collect()
    }

    /// The same figure moved by `by`.
    pub(crate) fn translated(self, by: Vec2) -> Figure {
        let moved = |points: Vec<Pos2>| points.into_iter().map(|point| point + by).collect();
        Figure {
            areas: self
                .areas
                .into_iter()
                .map(|area| area.translated(by))
                .collect(),
            inside: self
                .inside
                .into_iter()
                .map(|area| area.translated(by))
                .collect(),
            strokes: self
                .strokes
                .into_iter()
                .map(|stroke| Polyline {
                    points: moved(stroke.points),
                    ..stroke
                })
                .collect(),
            dots: (self.dots.into_iter())
                .map(|dot| Dot {
                    center: dot.center + by,
                    ..dot
                })
                .collect(),
        }
    }

    /// Every point the figure's edges and lines pass through, and the middle of every dot.
    pub fn points(&self) -> impl Iterator<Item = Pos2> + '_ {
        let areas = self.areas.iter().chain(&self.inside);
        areas
            .flat_map(|area| area.contours.iter().flatten())
            .chain(self.strokes.iter().flat_map(|stroke| &stroke.points))
            .copied()
            .chain(self.dots.iter().map(|dot| dot.center))
    }
}

impl Area {
    /// The inside of a simple polygon, wound either way.
    pub(crate) fn polygon(points: Vec<Pos2>) -> Area {
        let mut contour = without_repeats(points);
        if signed_area(&contour) < 0.0 {
            contour.reverse();
        }
        Area {
            triangles: triangulate(&contour),
            contours: vec![contour],
        }
    }

    /// The band between two lines of matching points, such as an arc band. `closed` joins the
    /// ends into a ring with a hole. An inner line that is all one point (a pie wedge or a disc)
    /// has no hole.
    pub(crate) fn band(outer: Vec<Pos2>, inner: Vec<Pos2>, closed: bool) -> Area {
        debug_assert_eq!(
            outer.len(),
            inner.len(),
            "a band's lines match point for point"
        );
        let count = outer.len();
        let pairs = if closed { count } else { count - 1 };
        let triangles = (0..pairs)
            .flat_map(|i| {
                let j = (i + 1) % count;
                [
                    [outer[i], outer[j], inner[j]],
                    [outer[i], inner[j], inner[i]],
                ]
            })
            .collect();
        let contours = if closed {
            let mut outer = without_repeats(outer);
            let mut inner = without_repeats(inner);
            if signed_area(&outer) < 0.0 {
                outer.reverse();
            }
            if signed_area(&inner) > 0.0 {
                inner.reverse();
            }
            [outer, inner]
                .into_iter()
                .filter(|contour| contour.len() >= 3)
                .collect()
        } else {
            let mut edge =
                without_repeats(outer.into_iter().chain(inner.into_iter().rev()).collect());
            if signed_area(&edge) < 0.0 {
                edge.reverse();
            }
            vec![edge]
        };
        Area {
            contours,
            triangles,
        }
    }

    fn translated(self, by: Vec2) -> Area {
        Area {
            contours: self
                .contours
                .into_iter()
                .map(|contour| contour.into_iter().map(|point| point + by).collect())
                .collect(),
            triangles: self
                .triangles
                .into_iter()
                .map(|triangle| triangle.map(|point| point + by))
                .collect(),
        }
    }

    /// Its triangles in `color`, with a rim `rim` points wide along every edge fading out to
    /// transparent.
    fn fill(&self, color: Color32, rim: f32) -> Mesh {
        let mut mesh = Mesh::default();
        for triangle in &self.triangles {
            let first = next_index(&mesh);
            for point in triangle {
                mesh.colored_vertex(*point, color);
            }
            mesh.add_triangle(first, first + 1, first + 2);
        }
        for contour in &self.contours {
            feather(&mut mesh, contour, color, rim);
        }
        mesh
    }

    #[cfg(test)]
    pub(crate) fn triangles(&self) -> &[[Pos2; 3]] {
        &self.triangles
    }

    #[cfg(test)]
    pub(crate) fn contours(&self) -> &[Vec<Pos2>] {
        &self.contours
    }
}

impl Polyline {
    fn shapes(&self, color: Color32, shapes: &mut Vec<Shape>) {
        if self.points.is_empty() {
            return;
        }
        let stroke = Stroke::new(self.thickness.max(0.0), color);
        let Some(dashes) = self.drawable_dashes() else {
            if self.closed {
                shapes.push(Shape::closed_line(self.points.clone(), stroke));
                return;
            }
            piece_shapes(self.points.clone(), self.caps, stroke, shapes);
            return;
        };
        let mut points = self.points.clone();
        if self.closed {
            points.push(points[0]);
        }
        for piece in dash(&points, dashes) {
            piece_shapes(piece, self.caps, stroke, shapes);
        }
    }

    /// The dashes, unless the line is drawn solid: none were asked for, their period is under
    /// [`MIN_DASH_PERIOD`], or the line is not finite or would take more than [`MAX_DASHES`].
    fn drawable_dashes(&self) -> Option<Dashes> {
        let dashes = self.dashes?;
        let period = dashes.dash.max(0.0) + dashes.gap.max(0.0);
        let mut length: f32 = self
            .points
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .sum();
        if self.closed {
            length += self.points[self.points.len() - 1].distance(self.points[0]);
        }
        let drawable = period.is_finite()
            && period >= MIN_DASH_PERIOD
            && length.is_finite()
            && length / period <= MAX_DASHES;
        drawable.then_some(dashes)
    }
}

/// One unbroken piece of a line, with its caps.
fn piece_shapes(mut points: Vec<Pos2>, caps: Caps, stroke: Stroke, shapes: &mut Vec<Shape>) {
    let (first, last) = (points[0], points[points.len() - 1]);
    let half = stroke.width / 2.0;
    match caps {
        Caps::Flat => {}
        Caps::Round => {
            shapes.push(Shape::circle_filled(first, half, stroke.color));
            shapes.push(Shape::circle_filled(last, half, stroke.color));
        }
        Caps::Square => {
            let count = points.len();
            if count >= 2 {
                let start = (points[0] - points[1]).normalized();
                let end = (points[count - 1] - points[count - 2]).normalized();
                if start.is_finite() {
                    points[0] += start * half;
                }
                if end.is_finite() {
                    points[count - 1] += end * half;
                }
            }
        }
    }
    shapes.push(Shape::line(points, stroke));
}

/// How the edge of an area is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum EdgeStyle {
    Solid,
    /// `dash` points drawn, then `gap` left out, with flat ends.
    Dashed {
        dash: f32,
        gap: f32,
    },
    /// Round dots as wide as the line, `every` points from the middle of one to the next.
    Dotted {
        every: f32,
    },
}

/// Adds the shapes that draw a closed line through `points` in `style` with `stroke`. Dashes and
/// dots that are too small or too many are drawn as a whole line, as a Line's are.
pub(crate) fn closed_edge(
    points: Vec<Pos2>,
    style: EdgeStyle,
    stroke: Stroke,
    shapes: &mut Vec<Shape>,
) {
    let dashes = match style {
        EdgeStyle::Solid => {
            shapes.push(Shape::closed_line(points, stroke));
            return;
        }
        EdgeStyle::Dashed { dash, gap } => Dashes { dash, gap },
        EdgeStyle::Dotted { every } => Dashes {
            dash: 0.0,
            gap: every,
        },
    };
    let points = without_repeats(points);
    if points.len() < 2 {
        return;
    }
    let line = Polyline {
        points,
        closed: true,
        thickness: stroke.width,
        caps: Caps::Flat,
        dashes: Some(dashes),
        strength: 1.0,
    };
    let EdgeStyle::Dotted { .. } = style else {
        line.shapes(stroke.color, shapes);
        return;
    };
    let Some(dashes) = line.drawable_dashes() else {
        shapes.push(Shape::closed_line(line.points, stroke));
        return;
    };
    let mut around = line.points.clone();
    around.push(around[0]);
    let dots: Vec<Pos2> = dash(&around, dashes).iter().map(|piece| piece[0]).collect();
    let radius = stroke.width / 2.0;
    for (i, dot) in dots.iter().enumerate() {
        // WHY: a dot that ends the way round where the first began would be drawn twice.
        let last = i + 1 == dots.len() && i > 0;
        if last && dot.distance(dots[0]) < radius.max(0.5) {
            break;
        }
        shapes.push(Shape::circle_filled(*dot, radius, stroke.color));
    }
}

/// Cuts a line into dashes, starting with a dash. A dash of length 0 is a single point, which
/// round caps draw as a dot.
fn dash(points: &[Pos2], dashes: Dashes) -> Vec<Vec<Pos2>> {
    let (dash, gap) = (dashes.dash.max(0.0), dashes.gap.max(0.0));
    let mut pieces = Vec::new();
    let mut piece = vec![points[0]];
    let mut drawing = true;
    let mut left = dash;
    for pair in points.windows(2) {
        let (mut from, to) = (pair[0], pair[1]);
        let mut length = from.distance(to);
        // WHY: this ends. `drawable_dashes` lets only a finite line through whose period is at
        // least 1/`MAX_DASHES` of its length, so every dash and gap but a 0-long one takes a
        // part of `length` that f32 can still subtract, and two turns never both take nothing.
        while left <= length {
            let at = if length > 0.0 {
                from.lerp(to, left / length)
            } else {
                from
            };
            if drawing {
                piece.push(at);
                pieces.push(std::mem::take(&mut piece));
            } else {
                piece = vec![at];
            }
            drawing = !drawing;
            length -= left;
            from = at;
            left = if drawing { dash } else { gap };
        }
        left -= length;
        if drawing {
            piece.push(to);
        }
    }
    // WHY: a dash that starts exactly at the line's end has no room; it is not a dot.
    if drawing && piece.len() >= 2 && piece.first() != piece.last() {
        pieces.push(piece);
    }
    pieces
}

/// Adds a rim outside `contour`, from `color` at the edge to transparent `rim` points out.
fn feather(mesh: &mut Mesh, contour: &[Pos2], color: Color32, rim: f32) {
    let count = contour.len();
    if count < 2 {
        return;
    }
    let first = next_index(mesh);
    for i in 0..count {
        let previous = contour[(i + count - 1) % count];
        let next = contour[(i + 1) % count];
        let normal = vertex_normal(previous, contour[i], next);
        mesh.colored_vertex(contour[i], color);
        mesh.colored_vertex(contour[i] + normal * rim, Color32::TRANSPARENT);
    }
    let count = u32::try_from(count).expect("a contour has fewer than 4 billion points");
    for i in 0..count {
        let j = (i + 1) % count;
        let (inner_i, outer_i) = (first + 2 * i, first + 2 * i + 1);
        let (inner_j, outer_j) = (first + 2 * j, first + 2 * j + 1);
        mesh.add_triangle(inner_i, outer_i, inner_j);
        mesh.add_triangle(inner_j, outer_i, outer_j);
    }
}

/// The outward direction at `point`, long enough that the rim keeps its width at a corner.
fn vertex_normal(previous: Pos2, point: Pos2, next: Pos2) -> Vec2 {
    let (before, after) = (outward(previous, point), outward(point, next));
    let sum = before + after;
    if sum.length() < 1e-3 {
        return before;
    }
    let normal = sum.normalized();
    // WHY: a sharp corner (a star's point) would send the rim far out; half the width's
    // stretch is enough to hide the step.
    normal / normal.dot(before).max(0.5)
}

/// The outward direction at `point`, as long as an edge moved one point outward needs there, but
/// at most four times as long, so a very sharp corner is cut off.
fn miter(previous: Pos2, point: Pos2, next: Pos2) -> Vec2 {
    let (before, after) = (outward(previous, point), outward(point, next));
    let sum = before + after;
    if !sum.is_finite() || sum.length() < 1e-3 {
        return if before.is_finite() {
            before
        } else {
            Vec2::ZERO
        };
    }
    let normal = sum.normalized();
    normal / normal.dot(before).max(0.25)
}

/// The side of the edge from `a` to `b` that lies outside a contour of positive area.
fn outward(a: Pos2, b: Pos2) -> Vec2 {
    let along = (b - a).normalized();
    Vec2::new(along.y, -along.x)
}

fn next_index(mesh: &Mesh) -> u32 {
    u32::try_from(mesh.vertices.len()).expect("a shape's mesh has fewer than 4 billion vertices")
}

/// The area enclosed, positive when the points run clockwise on screen (y down).
pub(crate) fn signed_area(points: &[Pos2]) -> f32 {
    let count = points.len();
    (0..count)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % count]);
            a.x * b.y - b.x * a.y
        })
        .sum::<f32>()
        / 2.0
}

/// Drops points equal to the one before them, and a last point equal to the first.
fn without_repeats(mut points: Vec<Pos2>) -> Vec<Pos2> {
    points.dedup();
    if points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    points
}

/// Cuts a simple polygon of positive area into triangles (ear clipping).
fn triangulate(polygon: &[Pos2]) -> Vec<[Pos2; 3]> {
    let mut remaining = polygon.to_vec();
    let mut triangles = Vec::with_capacity(polygon.len().saturating_sub(2));
    while remaining.len() > 3 {
        let count = remaining.len();
        let corner = |i: usize| {
            [
                remaining[(i + count - 1) % count],
                remaining[i],
                remaining[(i + 1) % count],
            ]
        };
        if let Some(ear) = (0..count).find(|&i| is_ear(&remaining, i)) {
            triangles.push(corner(ear));
            remaining.remove(ear);
            continue;
        }
        // WHY: a point on a straight edge is never an ear; leaving it out changes nothing.
        if let Some(straight) = (0..count).find(|&i| {
            let [a, b, c] = corner(i);
            turn(a, b, c).abs() <= f32::EPSILON
        }) {
            remaining.remove(straight);
            continue;
        }
        // WHY: a Path whose edges cross itself has no ear left. What was cut so far is filled
        // and its edges are still drawn; the rest is left open rather than filled wrongly.
        return triangles;
    }
    if remaining.len() == 3 {
        triangles.push([remaining[0], remaining[1], remaining[2]]);
    }
    triangles
}

fn is_ear(polygon: &[Pos2], i: usize) -> bool {
    let count = polygon.len();
    let (before, after) = ((i + count - 1) % count, (i + 1) % count);
    let (a, b, c) = (polygon[before], polygon[i], polygon[after]);
    if turn(a, b, c) <= 0.0 {
        return false;
    }
    !polygon
        .iter()
        .enumerate()
        .filter(|&(j, _)| j != before && j != i && j != after)
        .any(|(_, &point)| inside_triangle(point, a, b, c))
}

/// Positive where `a → b → c` turns the way a contour of positive area runs (a convex corner).
fn turn(a: Pos2, b: Pos2, c: Pos2) -> f32 {
    (b - a).x * (c - b).y - (b - a).y * (c - b).x
}

fn inside_triangle(point: Pos2, a: Pos2, b: Pos2, c: Pos2) -> bool {
    turn(a, b, point) >= 0.0 && turn(b, c, point) >= 0.0 && turn(c, a, point) >= 0.0
}

#[cfg(test)]
mod tests {
    use eframe::egui::pos2;

    use super::*;

    fn triangle_area(triangle: &[Pos2; 3]) -> f32 {
        signed_area(triangle)
    }

    #[test]
    fn a_polygon_is_wound_positive_whichever_way_it_was_given() {
        let square = vec![
            pos2(0.0, 0.0),
            pos2(0.0, 1.0),
            pos2(1.0, 1.0),
            pos2(1.0, 0.0),
        ];
        let area = Area::polygon(square);
        assert_eq!(signed_area(&area.contours()[0]), 1.0);
        assert_eq!(area.triangles().len(), 2);
    }

    #[test]
    fn a_non_convex_polygon_is_filled_exactly() {
        // An L shape: its reflex corner must not be cut across.
        let l_shape = vec![
            pos2(0.0, 0.0),
            pos2(2.0, 0.0),
            pos2(2.0, 1.0),
            pos2(1.0, 1.0),
            pos2(1.0, 2.0),
            pos2(0.0, 2.0),
        ];
        let area = Area::polygon(l_shape);
        let total: f32 = area.triangles().iter().map(triangle_area).sum();
        assert_eq!(total, 3.0);
        assert!(area.triangles().iter().all(|t| triangle_area(t) > 0.0));
    }

    #[test]
    fn a_ring_band_has_an_outer_edge_and_a_hole() {
        let square = |half: f32| {
            vec![
                pos2(-half, -half),
                pos2(half, -half),
                pos2(half, half),
                pos2(-half, half),
            ]
        };
        let ring = Area::band(square(2.0), square(1.0), true);
        let [outer, hole] = ring.contours() else {
            panic!("not two contours");
        };
        assert!(signed_area(outer) > 0.0);
        assert!(signed_area(hole) < 0.0);
        let total: f32 = ring.triangles().iter().map(triangle_area).sum();
        assert_eq!(total, 16.0 - 4.0);
    }

    #[test]
    fn the_feathered_rim_lies_outside_the_area() {
        let square = vec![
            pos2(0.0, 0.0),
            pos2(4.0, 0.0),
            pos2(4.0, 4.0),
            pos2(0.0, 4.0),
        ];
        let mesh = Area::polygon(square).fill(Color32::WHITE, FEATHER);
        let rim: Vec<Pos2> = mesh
            .vertices
            .iter()
            .filter(|vertex| vertex.color == Color32::TRANSPARENT)
            .map(|vertex| vertex.pos)
            .collect();
        assert_eq!(rim.len(), 4);
        assert!(
            rim.iter()
                .all(|p| !(0.0..=4.0).contains(&p.x) && !(0.0..=4.0).contains(&p.y))
        );
    }

    #[test]
    fn dashes_start_drawn_and_carry_over_corners() {
        let corner = [pos2(0.0, 0.0), pos2(5.0, 0.0), pos2(5.0, 5.0)];
        let pieces = dash(
            &corner,
            Dashes {
                dash: 4.0,
                gap: 2.0,
            },
        );
        assert_eq!(
            pieces,
            [
                vec![pos2(0.0, 0.0), pos2(4.0, 0.0)],
                vec![pos2(5.0, 1.0), pos2(5.0, 5.0)],
            ]
        );
    }

    #[test]
    fn a_dash_period_under_a_point_draws_a_solid_line() {
        let line = Polyline {
            points: vec![pos2(0.0, 0.0), pos2(100.0, 0.0)],
            closed: false,
            thickness: 2.0,
            caps: Caps::Flat,
            dashes: Some(Dashes {
                dash: 0.2,
                gap: 0.2,
            }),
            strength: 1.0,
        };
        let mut shapes = Vec::new();
        line.shapes(Color32::WHITE, &mut shapes);
        assert_eq!(shapes.len(), 1);
    }

    #[test]
    fn a_line_too_long_or_not_finite_for_its_dashes_draws_solid() {
        let line = |end: f32| Polyline {
            points: vec![pos2(0.0, 0.0), pos2(end, 0.0)],
            closed: false,
            thickness: 2.0,
            caps: Caps::Flat,
            dashes: Some(Dashes {
                dash: 6.0,
                gap: 4.0,
            }),
            strength: 1.0,
        };
        for end in [1e9, f32::INFINITY, f32::NAN] {
            let mut shapes = Vec::new();
            line(end).shapes(Color32::WHITE, &mut shapes);
            assert_eq!(shapes.len(), 1, "a line to {end}");
        }
        let mut shapes = Vec::new();
        line(100.0).shapes(Color32::WHITE, &mut shapes);
        assert_eq!(shapes.len(), 10);
    }

    #[test]
    fn square_caps_reach_half_the_thickness_past_each_end() {
        let mut shapes = Vec::new();
        piece_shapes(
            vec![pos2(0.0, 0.0), pos2(10.0, 0.0)],
            Caps::Square,
            Stroke::new(4.0, Color32::WHITE),
            &mut shapes,
        );
        let [Shape::Path(line)] = shapes.as_slice() else {
            panic!("not one line: {shapes:?}");
        };
        assert_eq!(line.points, [pos2(-2.0, 0.0), pos2(12.0, 0.0)]);
    }
}
