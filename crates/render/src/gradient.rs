//! The gradient a Glia lays over a drawing, or over all of its window (D70, D88, D103;
//! `docs/vizlet-and-node-system.md`, Shape Presets, "Drawn natively"): in a line at an angle, or from the middle
//! out.
//!
//! What is drawn is made in white, then every triangle is cut at the stops so the colour is exact at
//! each: between two stops it is linear, as a triangle's colours are. From the middle out it is first
//! cut into wedges, narrow enough that the way out is a straight line in each.

use std::f32::consts::{PI, TAU};

use eframe::egui::{
    Color32, Galley, Mesh, Pos2, Rect, Vec2,
    epaint::{Vertex, text::Row},
};

/// A gradient over what is drawn, or over a part of the window.
#[derive(Debug, Clone, PartialEq)]
pub struct Gradient {
    /// At least two, in order, the first at 0 and the last at 1.
    pub stops: Vec<GradientStop>,
    pub spread: Spread,
    /// The box it lies over, in window coordinates, where it stays however a drawing is moved, turned and
    /// resized; past it are the colours of its ends. `None`: over each drawing, with which it moves and turns.
    pub over: Option<Rect>,
}

/// One colour of a gradient: `position` 0.0 is its start, 1.0 its end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientStop {
    pub position: f32,
    pub color: Color32,
}

/// The way a gradient goes over its box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Spread {
    /// From one side to the other, in a direction `radians` clockwise from right.
    Linear { radians: f32 },
    /// From the box's centre to its farther side.
    Radial,
}

/// The fewest and the most wedges a radial gradient is cut into: a circle of so many sides looks round.
const WEDGES: std::ops::RangeInclusive<f32> = 24.0..=64.0;

/// `mesh` with each vertex's colour multiplied by `gradient`'s there, laid over all of it or over its own box.
/// `in_window` says where in the window a point of `mesh` will be drawn.
pub(crate) fn apply(mesh: &Mesh, gradient: &Gradient, in_window: impl Fn(Pos2) -> Pos2) -> Mesh {
    if let Some(over) = gradient.over {
        let place = |index: usize| in_window(mesh.vertices[index].pos);
        return Laid::over(over, gradient).colour(mesh, place);
    }
    let mut bounds = Rect::NOTHING;
    for vertex in &mesh.vertices {
        bounds.extend_with(vertex.pos);
    }
    Laid::over(bounds, gradient).colour(mesh, |index| mesh.vertices[index].pos)
}

/// Colours the letters of `moved` in a `gradient` without a box of its own. It lies over all the words of
/// `resting`, the same letters where each has its place, so a letter keeps its colour as it moves.
pub(crate) fn apply_to_words(moved: &mut Galley, resting: &Galley, gradient: &Gradient) {
    let laid = Laid::over(resting.mesh_bounds, gradient);
    colour_rows(moved, &laid, |row, index, _| {
        let still = &resting.rows[row];
        still.visuals.mesh.vertices[index].pos + still.pos.to_vec2()
    });
}

/// Colours the letters of `words` in `gradient`, which lies over the box `over` in the window: each has the
/// colour of the place it is at. `in_window` says where a point of `words` will be drawn.
pub(crate) fn apply_to_words_in_window(
    words: &mut Galley,
    (gradient, over): (&Gradient, Rect),
    in_window: impl Fn(Pos2) -> Pos2,
) {
    let laid = Laid::over(over, gradient);
    colour_rows(words, &laid, |_, _, point| in_window(point));
}

/// Colours every letter of `words` as `laid` has it at the place `place` gives for a vertex: its row, its
/// index there, and where it is in `words`.
fn colour_rows(words: &mut Galley, laid: &Laid, place: impl Fn(usize, usize, Pos2) -> Pos2) {
    (words.num_vertices, words.num_indices) = (0, 0);
    for (at, placed) in words.rows.iter_mut().enumerate() {
        let corner = placed.pos.to_vec2();
        let row = std::sync::Arc::make_mut(&mut placed.row);
        let vertices = &row.visuals.mesh.vertices;
        let coloured = coloured_row(row, laid, |index| {
            place(at, index, vertices[index].pos + corner)
        });
        words.num_vertices += coloured.vertices.len();
        words.num_indices += coloured.indices.len();
        row.visuals.mesh = coloured;
        row.visuals.glyph_vertex_range = 0..0;
    }
}

/// The letters of `row` in the gradient, each vertex coloured for the place `place` gives its index.
fn coloured_row(row: &Row, laid: &Laid, place: impl Fn(usize) -> Pos2) -> Mesh {
    let is_colourful = |index: usize| {
        let after = (row.glyphs).partition_point(|glyph| glyph.first_vertex as usize <= index);
        let glyph = after.checked_sub(1).map(|at| &row.glyphs[at]);
        glyph.is_some_and(|glyph| glyph.is_color && !glyph.uv_rect.is_nothing())
    };
    let mesh = &row.visuals.mesh;
    // WHY: a letter with colours of its own, an emoji, keeps them. egui finds those by their
    // place in the mesh, which the cuts move, so they are taken care of here.
    let (colourful, plain): (Vec<[u32; 3]>, Vec<[u32; 3]>) = (mesh.indices.as_chunks::<3>().0)
        .iter()
        .partition(|corners| is_colourful(corners[0] as usize));
    let part = |triangles: &[[u32; 3]]| Mesh {
        indices: triangles.as_flattened().to_vec(),
        vertices: mesh.vertices.clone(),
        texture_id: mesh.texture_id,
    };
    let mut coloured = laid.colour(&part(&plain), &place);
    if !colourful.is_empty() {
        let mut own = laid.colour(&part(&colourful), &place);
        for vertex in &mut own.vertices {
            vertex.color = Color32::from_white_alpha(vertex.color.a());
        }
        coloured.append(own);
    }
    coloured
}

/// A corner of a triangle, and where it is along the gradient.
#[derive(Clone, Copy)]
struct Corner {
    vertex: Vertex,
    /// From the gradient's centre, where the gradient is looked up.
    from_centre: Vec2,
    along: f32,
}

/// The most corners a triangle has once it is cut: two cuts for its wedge and two for its stops, each
/// adding one at most.
const MOST_CORNERS: usize = 7;

/// A convex piece of a triangle.
// WHY: not a Vec, as a radial gradient cuts thousands of pieces a frame.
#[derive(Clone, Copy)]
struct Piece {
    corners: [Corner; MOST_CORNERS],
    count: usize,
}

impl Piece {
    fn triangle(corners: [Corner; 3]) -> Piece {
        let mut all = [corners[0]; MOST_CORNERS];
        all[..3].copy_from_slice(&corners);
        Piece {
            corners: all,
            count: 3,
        }
    }

    fn corners(&self) -> &[Corner] {
        &self.corners[..self.count]
    }

    /// The same piece, each corner `along` the gradient as its way from the centre says.
    fn placed(mut self, along: impl Fn(Vec2) -> f32) -> Piece {
        for corner in &mut self.corners[..self.count] {
            corner.along = along(corner.from_centre);
        }
        self
    }

    /// The part of it where `value` is `limit` or more (Sutherland–Hodgman).
    fn clip(&self, limit: f32, value: impl Fn(&Corner) -> f32) -> Piece {
        if self.corners().iter().all(|corner| value(corner) >= limit) {
            return *self;
        }
        let mut kept = Piece { count: 0, ..*self };
        for (i, current) in self.corners().iter().enumerate() {
            let next = &self.corners[(i + 1) % self.count];
            let (here, there) = (value(current), value(next));
            if here >= limit {
                kept.push(*current);
            }
            if (here >= limit) != (there >= limit) {
                kept.push(between(current, next, (limit - here) / (there - here)));
            }
        }
        kept
    }

    fn push(&mut self, corner: Corner) {
        self.corners[self.count] = corner;
        self.count += 1;
    }
}

/// A gradient laid over a box.
struct Laid<'a> {
    gradient: &'a Gradient,
    centre: Pos2,
    /// From the centre to the end of the gradient; 0 for a box with no size, which is all start.
    reach: f32,
}

impl Laid<'_> {
    fn over(bounds: Rect, gradient: &Gradient) -> Laid<'_> {
        let half = bounds.size() / 2.0;
        let reach = match gradient.spread {
            Spread::Linear { radians } => {
                let (sin, cos) = radians.sin_cos();
                cos.abs() * half.x + sin.abs() * half.y
            }
            Spread::Radial => half.max_elem(),
        };
        Laid {
            gradient,
            centre: bounds.center(),
            // WHY: an empty box reaches to infinity.
            reach: if reach.is_finite() {
                reach.max(0.0)
            } else {
                0.0
            },
        }
    }

    /// `mesh` in the gradient, each vertex coloured for the place `place` gives its index.
    fn colour(&self, mesh: &Mesh, place: impl Fn(usize) -> Pos2) -> Mesh {
        let mut out = Mesh::with_texture(mesh.texture_id);
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let corners = triangle.map(|index| Corner {
                vertex: mesh.vertices[index as usize],
                from_centre: place(index as usize) - self.centre,
                along: 0.0,
            });
            let triangle = Piece::triangle(corners);
            if self.reach <= 0.0 {
                self.cut_at_stops(&triangle, &mut out);
                continue;
            }
            match self.gradient.spread {
                Spread::Linear { radians } => {
                    let way = Vec2::angled(radians) / self.reach;
                    let along = |corner: Vec2| f32::midpoint(corner.dot(way), 1.0);
                    self.cut_at_stops(&triangle.placed(along), &mut out);
                }
                Spread::Radial => self.cut_in_wedges(&triangle, &mut out),
            }
        }
        out
    }

    fn cut_in_wedges(&self, triangle: &Piece, out: &mut Mesh) {
        let wedges = wedges_for(self.reach);
        let step = TAU / wedges as f32;
        let corners = [0, 1, 2].map(|at| triangle.corners[at].from_centre);
        let (first, last) = wedges_of(corners, wedges);
        for wedge in first..=last {
            let from = Vec2::angled(wedge as f32 * step);
            let to = Vec2::angled((wedge + 1) as f32 * step);
            let piece = triangle
                .clip(0.0, |corner| cross(from, corner.from_centre))
                .clip(0.0, |corner| cross(corner.from_centre, to));
            if piece.count < 3 {
                continue;
            }
            let way = Vec2::angled((wedge as f32 + 0.5) * step) / self.reach;
            self.cut_at_stops(&piece.placed(|corner| corner.dot(way)), out);
        }
    }

    /// Adds the convex `piece` to `out`, cut at every stop and coloured.
    fn cut_at_stops(&self, piece: &Piece, out: &mut Mesh) {
        let pairs = self.gradient.stops.windows(2);
        let last = pairs.len() - 1;
        for (index, pair) in pairs.enumerate() {
            let (from, to) = (pair[0], pair[1]);
            let width = to.position - from.position;
            if width <= 0.0 {
                continue;
            }
            // WHY: what lies before the start or past the end has the colour of that end.
            let mut part = *piece;
            if index > 0 {
                part = part.clip(from.position, |corner| corner.along);
            }
            if index < last {
                part = part.clip(-to.position, |corner| -corner.along);
            }
            let colour = |corner: &Corner| {
                let t = (corner.along - from.position) / width;
                let colour = from.color.lerp_to_gamma(to.color, t.clamp(0.0, 1.0));
                Vertex {
                    color: corner.vertex.color * colour,
                    ..corner.vertex
                }
            };
            add_polygon(out, part.corners().iter().map(colour));
        }
    }
}

/// How many wedges a radial gradient that reaches `reach` points is cut into: as many as keep its rings
/// within a quarter of a point of round, which costs a small drawing far less than a big one.
fn wedges_for(reach: f32) -> i32 {
    let wedges = PI * (2.0 * reach).sqrt();
    // WHY: the cast cannot lose anything: a whole number from 24 to 64.
    wedges.ceil().clamp(*WEDGES.start(), *WEDGES.end()) as i32
}

/// The first and the last of the `wedges` that a triangle with these corners reaches into, counted
/// clockwise from right. Every one if the centre is in it.
fn wedges_of(corners: [Vec2; 3], wedges: i32) -> (i32, i32) {
    let step = TAU / wedges as f32;
    let all = (0, wedges - 1);
    if corners.iter().any(|corner| corner.length() < 1e-3) {
        return all;
    }
    let [a, b, c] = corners.map(Vec2::angle);
    let turn = |from: f32, to: f32| (to - from + PI).rem_euclid(TAU) - PI;
    let turns = [turn(a, b), turn(b, c), turn(c, a)];
    let around = turns.iter().sum::<f32>().abs() > PI;
    if around || turns.iter().any(|turn| turn.abs() > PI - 1e-3) {
        return all;
    }
    let (to_b, to_c) = (turns[0], turns[0] + turns[1]);
    let first = a + to_b.min(to_c).min(0.0);
    let last = a + to_b.max(to_c).max(0.0);
    // WHY: the cast cannot lose anything: an angle is within three half turns either way.
    ((first / step).floor() as i32, (last / step).floor() as i32)
}

fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

fn add_polygon(out: &mut Mesh, corners: impl Iterator<Item = Vertex>) {
    let vertices = |mesh: &Mesh| {
        u32::try_from(mesh.vertices.len())
            .expect("a drawing's mesh has fewer than 4 billion vertices")
    };
    let first = vertices(out);
    out.vertices.extend(corners);
    let count = vertices(out) - first;
    if count < 3 {
        out.vertices.truncate(first as usize);
        return;
    }
    for i in 1..count - 1 {
        out.add_triangle(first, first + i, first + i + 1);
    }
}

fn between(a: &Corner, b: &Corner, t: f32) -> Corner {
    Corner {
        vertex: Vertex {
            pos: a.vertex.pos.lerp(b.vertex.pos, t),
            uv: a.vertex.uv.lerp(b.vertex.uv, t),
            color: a.vertex.color.lerp_to_gamma(b.vertex.color, t),
        },
        from_centre: a.from_centre + (b.from_centre - a.from_centre) * t,
        along: a.along + (b.along - a.along) * t,
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::pos2;

    use super::*;

    const RED: Color32 = Color32::from_rgb(255, 0, 0);
    const BLUE: Color32 = Color32::from_rgb(0, 0, 255);

    fn stop(position: f32, color: Color32) -> GradientStop {
        GradientStop { position, color }
    }

    fn across(stops: &[GradientStop]) -> Gradient {
        Gradient {
            stops: stops.to_vec(),
            spread: Spread::Linear { radians: 0.0 },
            over: None,
        }
    }

    /// `mesh` in `gradient`, drawn where it is.
    fn laid_over(mesh: &Mesh, gradient: &Gradient) -> Mesh {
        apply(mesh, gradient, |point| point)
    }

    fn square() -> Mesh {
        let mut mesh = Mesh::default();
        mesh.add_colored_rect(
            Rect::from_min_max(Pos2::ZERO, pos2(100.0, 10.0)),
            Color32::WHITE,
        );
        mesh
    }

    /// The colours at the top edge, left to right, by x.
    fn top_edge(mesh: &Mesh) -> Vec<(f32, Color32)> {
        let mut edge: Vec<(f32, Color32)> = mesh
            .vertices
            .iter()
            .filter(|vertex| vertex.pos.y == 0.0)
            .map(|vertex| (vertex.pos.x, vertex.color))
            .collect();
        edge.sort_by(|a, b| a.0.total_cmp(&b.0));
        edge.dedup();
        edge
    }

    #[test]
    fn every_stop_shows_its_colour_at_its_position() {
        let stops = [stop(0.0, RED), stop(0.25, Color32::WHITE), stop(1.0, BLUE)];
        let edge = top_edge(&laid_over(&square(), &across(&stops)));
        assert_eq!(edge, [(0.0, RED), (25.0, Color32::WHITE), (100.0, BLUE)]);
    }

    #[test]
    fn two_stops_at_one_place_make_a_hard_edge() {
        let stops = [
            stop(0.0, RED),
            stop(0.5, RED),
            stop(0.5, BLUE),
            stop(1.0, BLUE),
        ];
        let gradient = laid_over(&square(), &across(&stops));
        for vertex in &gradient.vertices {
            let expected = if vertex.pos.x < 50.0 { RED } else { BLUE };
            if vertex.pos.x != 50.0 {
                assert_eq!(vertex.color, expected, "at {:?}", vertex.pos);
            }
        }
        let red_triangle = gradient.indices.as_chunks::<3>().0.iter().any(|triangle| {
            triangle
                .iter()
                .all(|&i| gradient.vertices[i as usize].color == RED)
        });
        assert!(red_triangle);
    }

    #[test]
    fn a_shape_is_dimmed_and_faded_by_its_own_colours() {
        let mut faded = square();
        for vertex in &mut faded.vertices {
            vertex.color = Color32::WHITE.gamma_multiply(0.5);
        }
        let edge = top_edge(&laid_over(
            &faded,
            &across(&[stop(0.0, RED), stop(1.0, RED)]),
        ));
        assert_eq!(edge[0].1, Color32::WHITE.gamma_multiply(0.5) * RED);
    }

    /// The colour of every vertex near `at`.
    fn colours_at(mesh: &Mesh, at: Pos2) -> Vec<Color32> {
        let near = |vertex: &&Vertex| vertex.pos.distance(at) < 0.01;
        let vertices = mesh.vertices.iter().filter(near);
        vertices.map(|vertex| vertex.color).collect()
    }

    fn assert_all(mesh: &Mesh, at: Pos2, colour: Color32) {
        let found = colours_at(mesh, at);
        assert!(!found.is_empty(), "nothing at {at:?}");
        assert!(
            found.iter().all(|found| *found == colour),
            "{found:?} at {at:?}"
        );
    }

    /// How much of the plane the triangles of `mesh` cover together.
    fn area(mesh: &Mesh) -> f32 {
        let triangles = mesh.indices.as_chunks::<3>().0.iter();
        let area = triangles.map(|corners| {
            let [a, b, c] = corners.map(|index| mesh.vertices[index as usize].pos);
            cross(b - a, c - a).abs() / 2.0
        });
        area.sum()
    }

    #[test]
    fn an_angle_turns_it_and_the_ends_are_the_farthest_corners() {
        let gradient = |degrees: f32| Gradient {
            stops: vec![stop(0.0, RED), stop(1.0, BLUE)],
            spread: Spread::Linear {
                radians: degrees.to_radians(),
            },
            over: None,
        };
        let down = laid_over(&square(), &gradient(90.0));
        assert_all(&down, pos2(100.0, 0.0), RED);
        assert_all(&down, pos2(0.0, 10.0), BLUE);
        let slanting = laid_over(&square(), &gradient(45.0));
        assert_all(&slanting, pos2(0.0, 0.0), RED);
        assert_all(&slanting, pos2(100.0, 10.0), BLUE);
        let back = laid_over(&square(), &gradient(180.0));
        assert_all(&back, pos2(0.0, 0.0), BLUE);
        assert_all(&back, pos2(100.0, 0.0), RED);
    }

    #[test]
    fn a_radial_one_goes_from_the_centre_to_the_farther_side_and_covers_all_of_it_once() {
        let gradient = Gradient {
            stops: vec![stop(0.0, RED), stop(0.5, Color32::WHITE), stop(1.0, BLUE)],
            spread: Spread::Radial,
            over: None,
        };
        let mesh = laid_over(&square(), &gradient);
        assert_all(&mesh, pos2(50.0, 5.0), RED);
        assert_all(&mesh, pos2(100.0, 0.0), BLUE);
        assert_all(&mesh, pos2(0.0, 10.0), BLUE);
        assert!((area(&mesh) - 1000.0).abs() < 0.5, "{}", area(&mesh));
        for vertex in &mesh.vertices {
            let out = vertex.pos.distance(pos2(50.0, 5.0)) / 50.0;
            let expected = if out < 0.5 {
                RED.lerp_to_gamma(Color32::WHITE, out * 2.0)
            } else {
                Color32::WHITE.lerp_to_gamma(BLUE, (out * 2.0 - 1.0).min(1.0))
            };
            let pairs = vertex.color.to_array().into_iter().zip(expected.to_array());
            for (found, expected) in pairs {
                assert!(found.abs_diff(expected) <= 3, "at {:?}", vertex.pos);
            }
        }
    }

    #[test]
    fn a_triangle_beside_the_centre_is_cut_in_its_own_wedges_only() {
        let at = |degrees: f32| Vec2::angled(degrees.to_radians()) * 10.0;
        assert_eq!(wedges_of([at(1.0), at(3.0), at(12.0)], 64), (0, 2));
        let (first, last) = wedges_of([at(-8.0), at(3.0), at(1.0)], 64);
        assert_eq!((first, last), (-2, 0), "past the right");
        let (first, last) = wedges_of([at(179.0), at(-179.0), at(180.0)], 64);
        assert_eq!(last - first, 1, "past the left");
        let all = (0, 63);
        assert_eq!(wedges_of([at(0.0), at(120.0), at(240.0)], 64), all);
        assert_eq!(wedges_of([Vec2::ZERO, at(1.0), at(3.0)], 64), all);
    }

    #[test]
    fn what_has_no_size_is_all_start() {
        let mut dot = square();
        for vertex in &mut dot.vertices {
            vertex.pos = pos2(3.0, 3.0);
        }
        for spread in [Spread::Linear { radians: 1.0 }, Spread::Radial] {
            let stops = vec![stop(0.0, RED), stop(1.0, BLUE)];
            let mesh = laid_over(
                &dot,
                &Gradient {
                    stops,
                    spread,
                    over: None,
                },
            );
            assert_all(&mesh, pos2(3.0, 3.0), RED);
        }
    }

    #[test]
    fn one_over_a_box_of_the_window_has_the_colour_of_the_place_and_past_the_box_that_of_its_end() {
        let mut gradient = across(&[stop(0.0, RED), stop(1.0, BLUE)]);
        gradient.over = Some(Rect::from_min_max(pos2(200.0, 0.0), pos2(400.0, 50.0)));
        let shifted = |by: f32| {
            let mesh = apply(&square(), &gradient, |point| point + Vec2::new(by, 0.0));
            top_edge(&mesh)
        };
        let half = RED.lerp_to_gamma(BLUE, 0.5);
        assert_eq!(shifted(200.0), [(0.0, RED), (100.0, half)]);
        assert_eq!(shifted(300.0), [(0.0, half), (100.0, BLUE)]);
        assert!(shifted(0.0).iter().all(|(_, colour)| *colour == RED));
        assert!(shifted(500.0).iter().all(|(_, colour)| *colour == BLUE));
    }

    #[test]
    fn a_radial_one_over_the_window_goes_around_the_windows_centre_also_in_a_shape_beside_it() {
        let gradient = Gradient {
            stops: vec![stop(0.0, RED), stop(1.0, BLUE)],
            spread: Spread::Radial,
            over: Some(Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, 200.0))),
        };
        let mesh = apply(&square(), &gradient, |point| point + Vec2::new(250.0, 20.0));
        assert!((area(&mesh) - 1000.0).abs() < 0.5, "{}", area(&mesh));
        for vertex in &mesh.vertices {
            let place = vertex.pos + Vec2::new(250.0, 20.0);
            let out = place.distance(pos2(200.0, 100.0)) / 200.0;
            let expected = RED.lerp_to_gamma(BLUE, out).to_array();
            for (found, expected) in vertex.color.to_array().into_iter().zip(expected) {
                assert!(found.abs_diff(expected) <= 3, "at {place:?}");
            }
        }
    }
}
