//! An Engram's gradient across what is drawn, left to right (D33; `docs/vizlet-and-node-system.md`,
//! Shape Presets, "Drawn natively").
//!
//! The shape is tessellated in white, then every triangle is cut at the stops' positions so the
//! colour is exact at each stop: between two stops it is linear, as a triangle's colours are.

use eframe::egui::{Color32, Mesh, epaint::Vertex};

/// One colour of a gradient: `position` 0.0 is the left edge, 1.0 the right.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientStop {
    pub position: f32,
    pub color: Color32,
}

/// `mesh` with each vertex's colour multiplied by the gradient's at its x. `stops` are at least
/// two, in order, the first at 0 and the last at 1, as `starvizion_model::Gradient` keeps them.
pub(crate) fn apply(mesh: &Mesh, stops: &[GradientStop]) -> Mesh {
    let mut out = Mesh::with_texture(mesh.texture_id);
    let (left, right) = mesh
        .vertices
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), vertex| {
            (min.min(vertex.pos.x), max.max(vertex.pos.x))
        });
    let width = right - left;
    if !width.is_finite() || width <= 0.0 {
        let color = stops[0].color;
        out.vertices = mesh
            .vertices
            .iter()
            .map(|vertex| Vertex {
                color: vertex.color * color,
                ..*vertex
            })
            .collect();
        out.indices.clone_from(&mesh.indices);
        return out;
    }
    for triangle in mesh.indices.as_chunks::<3>().0 {
        let corners: Vec<Vertex> = triangle
            .iter()
            .map(|&index| mesh.vertices[index as usize])
            .collect();
        for pair in stops.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let (a, b) = (left + from.position * width, left + to.position * width);
            if b <= a {
                continue;
            }
            let piece = clip(&clip(&corners, a, 1.0), -b, -1.0);
            if piece.len() < 3 {
                continue;
            }
            let first = u32::try_from(out.vertices.len())
                .expect("a shape's mesh has fewer than 4 billion vertices");
            for vertex in &piece {
                let t = (vertex.pos.x - a) / (b - a);
                let color = from.color.lerp_to_gamma(to.color, t.clamp(0.0, 1.0));
                out.vertices.push(Vertex {
                    color: vertex.color * color,
                    ..*vertex
                });
            }
            let count = u32::try_from(piece.len()).expect("a cut triangle has at most 5 corners");
            for i in 1..count - 1 {
                out.add_triangle(first, first + i, first + i + 1);
            }
        }
    }
    out
}

/// The part of the convex polygon `corners` where `sign × x ≥ limit` (Sutherland–Hodgman).
fn clip(corners: &[Vertex], limit: f32, sign: f32) -> Vec<Vertex> {
    let inside = |vertex: &Vertex| sign * vertex.pos.x >= limit;
    let mut kept = Vec::with_capacity(corners.len() + 1);
    for (i, current) in corners.iter().enumerate() {
        let next = &corners[(i + 1) % corners.len()];
        if inside(current) {
            kept.push(*current);
        }
        if inside(current) != inside(next) {
            let t = (limit - sign * current.pos.x) / (sign * (next.pos.x - current.pos.x));
            kept.push(between(current, next, t));
        }
    }
    kept
}

fn between(a: &Vertex, b: &Vertex, t: f32) -> Vertex {
    Vertex {
        pos: a.pos.lerp(b.pos, t),
        uv: a.uv.lerp(b.uv, t),
        color: a.color.lerp_to_gamma(b.color, t),
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Pos2, Rect, pos2};

    use super::*;

    const RED: Color32 = Color32::from_rgb(255, 0, 0);
    const BLUE: Color32 = Color32::from_rgb(0, 0, 255);

    fn stop(position: f32, color: Color32) -> GradientStop {
        GradientStop { position, color }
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
        let edge = top_edge(&apply(&square(), &stops));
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
        let gradient = apply(&square(), &stops);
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
        let edge = top_edge(&apply(&faded, &[stop(0.0, RED), stop(1.0, RED)]));
        assert_eq!(edge[0].1, Color32::WHITE.gamma_multiply(0.5) * RED);
    }
}
