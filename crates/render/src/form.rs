//! The native shapes beyond Ellipse, Rectangle and Text, built from their settings
//! (`docs/vizlet-and-node-system.md`, Shape Presets, "Drawn natively").
//!
//! Lengths are points (logical pixels), angles degrees: 0 points right, 90 down (clockwise).
//! A negative length counts as 0. Each shape is built around its own origin, then moved.

use std::f32::consts::TAU;

use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};

use crate::figure::{Area, Caps, Dashes, Dot, Figure, Polyline};

/// Points on a rounded corner, beside the two where it meets its sides.
const CORNER_SEGMENTS: u32 = 8;
/// Points around a Heart's edge.
const HEART_SEGMENTS: u32 = 64;
/// At most this many degrees between two points of an arc or a bent Line.
const ARC_STEP_DEGREES: f32 = 4.0;
/// Points along a bent Line, or a bent stretch of a Path.
const CURVE_SEGMENTS: u32 = 32;
/// The most points the bent stretches of a closed Path are drawn with together.
// WHY: filling takes four times as long for twice the points. 100 bent stretches of 32 took 9 ms
// (release build, 2026-12-26), which would slow a window down while a Signal moves a point.
const CLOSED_CURVES: u32 = 800;
/// The fewest points along each of them, however many there are.
const FEWEST_SEGMENTS: u32 = 4;

/// A native shape and its settings. Counts below 3 sides or points are drawn as 3.
#[derive(Debug, Clone, PartialEq)]
pub enum Form {
    /// The top point is over the left edge at −1, the centre at 0, the right edge at 1.
    Triangle {
        width: f32,
        height: f32,
        top_point: f32,
    },
    /// Its corners lie on the ellipse that fills `width` × `height`.
    Polygon {
        sides: u32,
        width: f32,
        height: f32,
        start_angle: f32,
        corner_radius: f32,
    },
    /// A positive `top_offset` moves the top edge right.
    Trapezoid {
        bottom_width: f32,
        top_width: f32,
        height: f32,
        top_offset: f32,
    },
    Star {
        points: u32,
        outer_radius: f32,
        inner_radius: f32,
        start_angle: f32,
    },
    /// `bend` moves the curve's middle that far to the left of start → end.
    Line {
        start: Pos2,
        end: Pos2,
        thickness: f32,
        bend: f32,
        caps: Caps,
        dashes: Option<Dashes>,
    },
    /// Each part is a line of its own, which `closed` closes; one of fewer than two points draws
    /// nothing.
    Path {
        parts: Vec<Vec<PathPoint>>,
        thickness: f32,
        closed: bool,
        dashes: Option<Dashes>,
    },
    /// `thickness` runs inward from `radius`; a sweep of 360 or more is a full ring, a negative
    /// one runs anticlockwise.
    Arc {
        radius: f32,
        start_angle: f32,
        sweep: f32,
        thickness: f32,
    },
    /// Each arm reaches `arm_length` from the centre, turned clockwise by `angle`.
    Cross {
        arm_length: f32,
        arm_thickness: f32,
        angle: f32,
    },
    /// Points right; with no shaft it is the head alone.
    Arrow {
        length: f32,
        head_width: f32,
        head_length: f32,
        shaft_thickness: Option<f32>,
        angle: f32,
    },
    /// Each arm runs from `centre_gap` to `centre_gap + arm_length`; the dot is twice
    /// `thickness` across.
    Crosshair {
        arm_length: f32,
        thickness: f32,
        centre_gap: f32,
        centre_dot: bool,
    },
    /// Ticks run inward from `radius`, evenly over `sweep` with both ends included (at 360 or
    /// more, the last does not repeat the first).
    TickMarks {
        count: u32,
        radius: f32,
        tick_length: f32,
        thickness: f32,
        start_angle: f32,
        sweep: f32,
    },
    BracketCorners {
        width: f32,
        height: f32,
        arm_length: f32,
        thickness: f32,
    },
    /// `size` high and `size × width_to_height` wide.
    Heart {
        size: f32,
        width_to_height: f32,
    },
    /// The inside of an outline through `points`, which may cross itself.
    Outline {
        points: Vec<Pos2>,
    },
    Grid(Grid),
}

/// A plain background of evenly spaced lines or dots, or of rings and spokes, `width` × `height` big.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    pub width: f32,
    pub height: f32,
    pub pattern: GridPattern,
    /// Whether it has the lines or dots along its edge; the outer ring of a polar one.
    pub border: bool,
    /// Whether those lie wholly inside its box, so a window as big as the box cuts none of them in half.
    pub border_inside: bool,
}

/// What a [`Grid`] is made of. Cells and rings are counted from 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GridPattern {
    /// `subdivisions` fainter lines divide each cell, across and down.
    Lines {
        columns: u32,
        rows: u32,
        subdivisions: u32,
        thickness: f32,
        /// A cross through the middle, twice as thick.
        centre_lines: bool,
    },
    /// A dot `size` across wherever two lines would cross.
    Dots { columns: u32, rows: u32, size: f32 },
    /// Rings evenly apart, which are ovals if the box is not square, and spokes from the middle to the
    /// edge, the first at `start_angle`.
    Polar {
        rings: u32,
        spokes: u32,
        start_angle: f32,
        thickness: f32,
        /// A cross through the middle, twice as thick.
        centre_lines: bool,
    },
}

/// A point of a part of a [`Form::Path`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathPoint {
    pub at: Pos2,
    /// How the stretch into it bends, as a Line's `bend`: the first point's is that of the stretch
    /// that closes the part.
    pub bend: f32,
}

impl Form {
    /// What it draws, with its own origin at `origin`.
    pub fn figure(&self, origin: Pos2) -> Figure {
        self.local().translated(origin.to_vec2())
    }

    /// The box its anchors sit on, around its own origin: its Width × Height, the full circle
    /// of a round shape, or the bounds of what a Trapezoid, Arrow, Line, Path or Outline draws.
    pub fn bounds(&self) -> Rect {
        let centred = |width: f32, height: f32| {
            Rect::from_center_size(Pos2::ZERO, vec2(width.max(0.0), height.max(0.0)))
        };
        let round = |radius: f32| centred(2.0 * radius, 2.0 * radius);
        match self {
            Form::Triangle { width, height, .. }
            | Form::Polygon { width, height, .. }
            | Form::BracketCorners { width, height, .. }
            | Form::Grid(Grid { width, height, .. }) => centred(*width, *height),
            Form::Heart {
                size,
                width_to_height,
            } => centred(size * width_to_height, *size),
            Form::Star { outer_radius, .. } => round(*outer_radius),
            Form::Arc { radius, .. } | Form::TickMarks { radius, .. } => round(*radius),
            Form::Cross { arm_length, .. } => round(*arm_length),
            Form::Crosshair {
                arm_length,
                centre_gap,
                ..
            } => round(centre_gap.max(0.0) + arm_length.max(0.0)),
            Form::Trapezoid { .. }
            | Form::Arrow { .. }
            | Form::Line { .. }
            | Form::Path { .. }
            | Form::Outline { .. } => {
                let points: Vec<Pos2> = self.local().points().collect();
                if points.is_empty() {
                    centred(0.0, 0.0)
                } else {
                    Rect::from_points(&points)
                }
            }
        }
    }

    /// What it draws around its own origin.
    // WHY: one arm per shape, each a call or a few lines; split up it would only scatter the
    // list of shapes.
    fn local(&self) -> Figure {
        match self {
            Form::Triangle {
                width,
                height,
                top_point,
            } => {
                let (x, y) = (width.max(0.0) / 2.0, height.max(0.0) / 2.0);
                area(vec![pos2(top_point * x, -y), pos2(x, y), pos2(-x, y)])
            }
            Form::Polygon {
                sides,
                width,
                height,
                start_angle,
                corner_radius,
            } => {
                let corners = ring((*sides).max(3), *width, *height, |_| 1.0, *start_angle);
                area(round_corners(&corners, *corner_radius))
            }
            Form::Trapezoid {
                bottom_width,
                top_width,
                height,
                top_offset,
            } => {
                let (bottom, top, y) = (
                    bottom_width.max(0.0) / 2.0,
                    top_width.max(0.0) / 2.0,
                    height.max(0.0) / 2.0,
                );
                area(vec![
                    pos2(-bottom, y),
                    pos2(bottom, y),
                    pos2(top_offset + top, -y),
                    pos2(top_offset - top, -y),
                ])
            }
            Form::Star {
                points,
                outer_radius,
                inner_radius,
                start_angle,
            } => star(*points, *outer_radius, *inner_radius, *start_angle),
            Form::Line {
                start,
                end,
                thickness,
                bend,
                caps,
                dashes,
            } => stroked(Polyline {
                points: curve(*start, *end, *bend),
                closed: false,
                thickness: *thickness,
                caps: *caps,
                dashes: *dashes,
                strength: 1.0,
            }),
            Form::Path {
                parts,
                thickness,
                closed,
                dashes,
            } => path(parts, *thickness, *closed, *dashes),
            Form::Arc {
                radius,
                start_angle,
                sweep,
                thickness,
            } => arc(*radius, *start_angle, *sweep, *thickness),
            Form::Cross {
                arm_length,
                arm_thickness,
                angle,
            } => cross(*arm_length, *arm_thickness, *angle),
            Form::Arrow {
                length,
                head_width,
                head_length,
                shaft_thickness,
                angle,
            } => arrow(
                (*length, *head_width, *head_length),
                *shaft_thickness,
                *angle,
            ),
            Form::Crosshair {
                arm_length,
                thickness,
                centre_gap,
                centre_dot,
            } => crosshair(*arm_length, *thickness, *centre_gap, *centre_dot),
            Form::TickMarks {
                count,
                radius,
                tick_length,
                thickness,
                start_angle,
                sweep,
            } => tick_marks(
                *count,
                *radius,
                *tick_length,
                *thickness,
                *start_angle,
                *sweep,
            ),
            Form::BracketCorners {
                width,
                height,
                arm_length,
                thickness,
            } => bracket_corners(*width, *height, *arm_length, *thickness),
            Form::Heart {
                size,
                width_to_height,
            } => heart(*size, *width_to_height),
            Form::Outline { points } if points.len() < 3 => Figure::default(),
            Form::Outline { points } => area(points.clone()),
            Form::Grid(grid) => grid.figure(),
        }
    }
}

fn area(points: Vec<Pos2>) -> Figure {
    Figure {
        areas: vec![Area::polygon(points)],
        ..Figure::default()
    }
}

fn stroked(line: Polyline) -> Figure {
    Figure {
        strokes: vec![line],
        ..Figure::default()
    }
}

/// A flat-ended line of `thickness` through `points`.
fn plain(points: Vec<Pos2>, thickness: f32) -> Polyline {
    Polyline {
        points,
        closed: false,
        thickness,
        caps: Caps::Flat,
        dashes: None,
        strength: 1.0,
    }
}

/// The point at `degrees` on the ellipse with half-widths `x` and `y`.
fn at(degrees: f32, x: f32, y: f32) -> Pos2 {
    let radians = degrees.to_radians();
    pos2(x * radians.cos(), y * radians.sin())
}

/// `count` points evenly round the ellipse filling `width` × `height`, from `start` degrees;
/// `scale` shrinks the i-th point towards the centre.
fn ring(count: u32, width: f32, height: f32, scale: impl Fn(u32) -> f32, start: f32) -> Vec<Pos2> {
    let (x, y) = (width.max(0.0) / 2.0, height.max(0.0) / 2.0);
    (0..count)
        .map(|i| {
            let point = at(start + 360.0 * fraction(i, count), x, y);
            (point.to_vec2() * scale(i)).to_pos2()
        })
        .collect()
}

/// `i / count` as a float.
fn fraction(i: u32, count: u32) -> f32 {
    // WHY: counts are capped far below where f32 loses whole numbers (2^24).
    #[expect(clippy::cast_precision_loss, reason = "counts are small")]
    let (i, count) = (i as f32, count as f32);
    i / count
}

fn star(points: u32, outer: f32, inner: f32, start: f32) -> Figure {
    let count = points.max(3) * 2;
    let (outer, inner) = (outer.max(0.0), inner.max(0.0));
    let scale = |i: u32| {
        if i.is_multiple_of(2) || outer == 0.0 {
            1.0
        } else {
            inner / outer
        }
    };
    area(ring(count, 2.0 * outer, 2.0 * outer, scale, start))
}

/// The corners of a polygon, each replaced by an arc of `radius` that meets both its sides,
/// cut so it never takes more than half of either side.
fn round_corners(corners: &[Pos2], radius: f32) -> Vec<Pos2> {
    if radius <= 0.0 {
        return corners.to_vec();
    }
    let count = corners.len();
    let mut points = Vec::new();
    for i in 0..count {
        let (before, corner, after) = (
            corners[(i + count - 1) % count],
            corners[i],
            corners[(i + 1) % count],
        );
        let (to_before, to_after) = ((before - corner), (after - corner));
        let half_angle = angle_between(to_before, to_after) / 2.0;
        if half_angle.tan() <= f32::EPSILON {
            points.push(corner);
            continue;
        }
        let reach = (radius / half_angle.tan())
            .min(to_before.length() / 2.0)
            .min(to_after.length() / 2.0);
        let (u, v) = (to_before.normalized(), to_after.normalized());
        let rounded = reach * half_angle.tan();
        let centre = corner + (u + v).normalized() * (rounded / half_angle.sin());
        let (from, to) = (corner + u * reach - centre, corner + v * reach - centre);
        let turn = from.x.mul_add(to.y, -(from.y * to.x)).atan2(from.dot(to));
        points.extend((0..=CORNER_SEGMENTS).map(|step| {
            let angle = from.angle() + turn * fraction(step, CORNER_SEGMENTS);
            centre + Vec2::angled(angle) * rounded
        }));
    }
    points
}

/// The angle between two directions, 0 to π.
fn angle_between(a: Vec2, b: Vec2) -> f32 {
    (a.normalized().dot(b.normalized())).clamp(-1.0, 1.0).acos()
}

/// The points of a Line or of a stretch of a Path from `start` to `end`, bent into a quadratic curve whose middle moves
/// `bend` to the left of the direction of travel, evenly along it from 0 to 1.
pub fn curve(start: Pos2, end: Pos2, bend: f32) -> Vec<Pos2> {
    curve_of(CURVE_SEGMENTS, [start, end], bend)
}

/// [`curve`] in `segments` pieces, if it is bent.
fn curve_of(segments: u32, [start, end]: [Pos2; 2], bend: f32) -> Vec<Pos2> {
    let along = end - start;
    if bend == 0.0 || along.length() == 0.0 {
        return vec![start, end];
    }
    let left = Vec2::new(along.y, -along.x).normalized();
    // WHY: a quadratic curve's middle lies halfway to its control point.
    let control = start + along / 2.0 + left * (2.0 * bend);
    (0..=segments)
        .map(|step| {
            let t = fraction(step, segments);
            let (a, b) = (start.lerp(control, t), control.lerp(end, t));
            a.lerp(b, t)
        })
        .collect()
}

fn path(parts: &[Vec<PathPoint>], thickness: f32, closed: bool, dashes: Option<Dashes>) -> Figure {
    let bent = parts.iter().flatten().filter(|point| point.bend != 0.0);
    let bent = u32::try_from(bent.count()).unwrap_or(u32::MAX);
    let segments = match (closed, bent) {
        (false, _) | (_, 0) => CURVE_SEGMENTS,
        _ => (CLOSED_CURVES / bent).clamp(FEWEST_SEGMENTS, CURVE_SEGMENTS),
    };
    let mut figure = Figure::default();
    for part in parts.iter().filter(|part| part.len() >= 2) {
        let points = traced(part, closed, segments);
        if closed && points.len() >= 3 {
            figure.inside.push(Area::polygon(points.clone()));
        }
        figure.strokes.push(Polyline {
            points,
            closed,
            thickness,
            caps: Caps::Flat,
            dashes,
            strength: 1.0,
        });
    }
    figure
}

/// The points one part of a Path runs through, its bent stretches as curves of `segments` pieces. A closed one ends just
/// before its first point.
fn traced(part: &[PathPoint], closed: bool, segments: u32) -> Vec<Pos2> {
    let mut points = vec![part[0].at];
    for stretch in part.windows(2) {
        let bent = curve_of(segments, [stretch[0].at, stretch[1].at], stretch[1].bend);
        points.extend(&bent[1..]);
    }
    if closed {
        let ends = [part[part.len() - 1].at, part[0].at];
        let closing = curve_of(segments, ends, part[0].bend);
        points.extend(&closing[1..closing.len() - 1]);
    }
    points
}

fn arc(radius: f32, start: f32, sweep: f32, thickness: f32) -> Figure {
    let radius = radius.max(0.0);
    let inner = radius - thickness.clamp(0.0, radius);
    let sweep = sweep.clamp(-360.0, 360.0);
    let full = sweep.abs() >= 360.0;
    let steps = arc_steps(sweep);
    let angles: Vec<f32> = if full {
        (0..steps)
            .map(|i| start + sweep * fraction(i, steps))
            .collect()
    } else {
        (0..=steps)
            .map(|i| start + sweep * fraction(i, steps))
            .collect()
    };
    let outer_points = angles.iter().map(|&a| at(a, radius, radius)).collect();
    let inner_points = angles.iter().map(|&a| at(a, inner, inner)).collect();
    Figure {
        areas: vec![Area::band(outer_points, inner_points, full)],
        ..Figure::default()
    }
}

/// How many pieces an arc of `sweep` degrees is drawn in.
fn arc_steps(sweep: f32) -> u32 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "at most 360 / ARC_STEP_DEGREES, and at least 1"
    )]
    let steps = (sweep.abs() / ARC_STEP_DEGREES).ceil().max(1.0) as u32;
    steps
}

fn cross(arm: f32, thickness: f32, angle: f32) -> Figure {
    let arm = arm.max(0.0);
    let t = (thickness / 2.0).clamp(0.0, arm);
    let plus = [
        (t, -arm),
        (t, -t),
        (arm, -t),
        (arm, t),
        (t, t),
        (t, arm),
        (-t, arm),
        (-t, t),
        (-arm, t),
        (-arm, -t),
        (-t, -t),
        (-t, -arm),
    ];
    area(turned(plus.map(|(x, y)| pos2(x, y)), angle))
}

/// `points` turned clockwise around the origin by `angle` degrees.
fn turned(points: impl IntoIterator<Item = Pos2>, angle: f32) -> Vec<Pos2> {
    let turn = Vec2::angled(angle.to_radians());
    points
        .into_iter()
        .map(|Pos2 { x, y }| pos2(x * turn.x - y * turn.y, x * turn.y + y * turn.x))
        .collect()
}

fn arrow(
    (length, head_width, head_length): (f32, f32, f32),
    shaft: Option<f32>,
    angle: f32,
) -> Figure {
    let length = length.max(0.0);
    let (tip, tail) = (length / 2.0, -length / 2.0);
    let base = tip - head_length.clamp(0.0, length);
    let head = head_width.max(0.0) / 2.0;
    let outline = match shaft {
        None => vec![pos2(base, -head), pos2(tip, 0.0), pos2(base, head)],
        Some(thickness) => {
            let shaft = thickness.clamp(0.0, 2.0 * head) / 2.0;
            vec![
                pos2(tail, -shaft),
                pos2(base, -shaft),
                pos2(base, -head),
                pos2(tip, 0.0),
                pos2(base, head),
                pos2(base, shaft),
                pos2(tail, shaft),
            ]
        }
    };
    area(turned(outline, angle))
}

fn crosshair(arm: f32, thickness: f32, gap: f32, dot: bool) -> Figure {
    let (gap, arm) = (gap.max(0.0), arm.max(0.0));
    let mut strokes: Vec<Polyline> = [0.0_f32, 90.0, 180.0, 270.0]
        .iter()
        .map(|&angle| {
            plain(
                vec![at(angle, gap, gap), at(angle, gap + arm, gap + arm)],
                thickness,
            )
        })
        .collect();
    if dot {
        // WHY: a line of no length with round caps is a filled dot, drawn whatever the Fill.
        strokes.push(Polyline {
            points: vec![Pos2::ZERO, Pos2::ZERO],
            closed: false,
            thickness: 2.0 * thickness,
            caps: Caps::Round,
            dashes: None,
            strength: 1.0,
        });
    }
    Figure {
        strokes,
        ..Figure::default()
    }
}

fn tick_marks(
    count: u32,
    radius: f32,
    length: f32,
    thickness: f32,
    start: f32,
    sweep: f32,
) -> Figure {
    let radius = radius.max(0.0);
    let inner = radius - length.max(0.0);
    let spaces = match count {
        0 | 1 => 1,
        _ if sweep.abs() >= 360.0 => count,
        _ => count - 1,
    };
    let strokes = (0..count)
        .map(|i| {
            let angle = start + sweep * fraction(i, spaces);
            plain(
                vec![at(angle, inner, inner), at(angle, radius, radius)],
                thickness,
            )
        })
        .collect();
    Figure {
        strokes,
        ..Figure::default()
    }
}

fn bracket_corners(width: f32, height: f32, arm: f32, thickness: f32) -> Figure {
    let (x, y) = (width.max(0.0) / 2.0, height.max(0.0) / 2.0);
    let (arm_x, arm_y) = (arm.clamp(0.0, x), arm.clamp(0.0, y));
    let strokes = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .iter()
        .map(|&(sx, sy): &(f32, f32)| {
            let corner = pos2(sx * x, sy * y);
            plain(
                vec![
                    corner - vec2(0.0, sy * arm_y),
                    corner,
                    corner - vec2(sx * arm_x, 0.0),
                ],
                thickness,
            )
        })
        .collect();
    Figure {
        strokes,
        ..Figure::default()
    }
}

/// How solid the lines that divide a Grid's cells are beside its other lines, and a polar one's spokes, as
/// in the mockup.
const SUBDIVISION_STRENGTH: f32 = 0.35;
const SPOKE_STRENGTH: f32 = 0.6;

impl Grid {
    /// What it draws, back to front: the faint lines, the others, the border and the centre lines.
    fn figure(&self) -> Figure {
        let half = vec2(self.width.max(0.0), self.height.max(0.0)) / 2.0;
        match self.pattern {
            GridPattern::Lines {
                columns,
                rows,
                subdivisions,
                thickness,
                centre_lines,
            } => {
                let cells = [columns.max(1), rows.max(1)];
                let parts = subdivisions + 1;
                let mut strokes = Vec::new();
                if subdivisions > 0 {
                    let between = |i: u32| !i.is_multiple_of(parts);
                    let faint = |points| Polyline {
                        strength: SUBDIVISION_STRENGTH,
                        ..plain(points, thickness / 2.0)
                    };
                    let fine = cells.map(|count| count * parts);
                    strokes.extend(lines_across(half, fine, between).map(faint));
                }
                let whole = lines_across(half, cells, |_| true);
                strokes.extend(whole.map(|points| plain(points, thickness)));
                if self.border {
                    let edge = self.edge(half, thickness / 2.0).to_pos2();
                    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
                    let corners = corners.map(|(x, y)| pos2(x * edge.x, y * edge.y));
                    strokes.push(closed(corners.into(), thickness));
                }
                strokes.extend(centre_cross(half, thickness, centre_lines));
                Figure {
                    strokes,
                    ..Figure::default()
                }
            }
            GridPattern::Dots {
                columns,
                rows,
                size,
            } => {
                let radius = size.max(0.0) / 2.0;
                let edge = self.edge(half, radius);
                let along = |count: u32, half: f32, edge: f32| -> Vec<f32> {
                    let count = count.max(1);
                    let inner = (1..count).map(|i| half * (2.0 * fraction(i, count) - 1.0));
                    let ends = [-edge, edge].into_iter().filter(|_| self.border);
                    inner.chain(ends).collect()
                };
                let down = along(rows, half.y, edge.y);
                let across = along(columns, half.x, edge.x).into_iter();
                let centers = across.flat_map(|x| down.iter().map(move |&y| pos2(x, y)));
                Figure {
                    dots: centers.map(|center| Dot { center, radius }).collect(),
                    ..Figure::default()
                }
            }
            GridPattern::Polar {
                rings,
                spokes,
                start_angle,
                thickness,
                centre_lines,
            } => {
                let rings = rings.max(1);
                let ellipse = |size: Vec2| {
                    let steps = ellipse_steps(size.max_elem());
                    let points = ring(steps, 2.0 * size.x, 2.0 * size.y, |_| 1.0, 0.0);
                    closed(points, thickness)
                };
                let inner = (1..rings).map(|k| ellipse(half * fraction(k, rings)));
                let outer = self
                    .border
                    .then(|| ellipse(self.edge(half, thickness / 2.0)));
                let spokes = (0..spokes).map(|i| {
                    let end = at(start_angle + 360.0 * fraction(i, spokes), half.x, half.y);
                    Polyline {
                        strength: SPOKE_STRENGTH,
                        ..plain(vec![Pos2::ZERO, end], thickness)
                    }
                });
                let cross = centre_cross(half, thickness, centre_lines);
                Figure {
                    strokes: spokes.chain(inner).chain(outer).chain(cross).collect(),
                    ..Figure::default()
                }
            }
        }
    }

    /// How far from the middle the border's own middle is, across and down, when it reaches `reach` to
    /// either side of it.
    fn edge(&self, half: Vec2, reach: f32) -> Vec2 {
        if self.border_inside {
            (half - Vec2::splat(reach.max(0.0))).max(Vec2::ZERO)
        } else {
            half
        }
    }
}

/// The lines down and then across that cut a box reaching `half` from its middle into `cells`, without
/// those on its edge: each whose number, counted from the edge, is `wanted`.
fn lines_across(
    half: Vec2,
    [columns, rows]: [u32; 2],
    wanted: impl Fn(u32) -> bool + Copy,
) -> impl Iterator<Item = Vec<Pos2>> {
    let place = |i, count, half: f32| half * (2.0 * fraction(i, count) - 1.0);
    let down = (1..columns).filter(move |&i| wanted(i)).map(move |i| {
        let x = place(i, columns, half.x);
        vec![pos2(x, -half.y), pos2(x, half.y)]
    });
    let across = (1..rows).filter(move |&i| wanted(i)).map(move |i| {
        let y = place(i, rows, half.y);
        vec![pos2(-half.x, y), pos2(half.x, y)]
    });
    down.chain(across)
}

/// The cross through the middle of a Grid, if it has one.
fn centre_cross(half: Vec2, thickness: f32, shown: bool) -> impl Iterator<Item = Polyline> {
    let lines = [vec2(half.x, 0.0), vec2(0.0, half.y)];
    let lines = lines.into_iter().filter(move |_| shown);
    lines.map(move |end| plain(vec![(-end).to_pos2(), end.to_pos2()], 2.0 * thickness))
}

fn closed(points: Vec<Pos2>, thickness: f32) -> Polyline {
    Polyline {
        closed: true,
        ..plain(points, thickness)
    }
}

/// How many points an ellipse reaching `radius` from its middle is drawn with, so its straight pieces
/// leave the curve by less than a tenth of a point.
fn ellipse_steps(radius: f32) -> u32 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 24..=360 first"
    )]
    let steps = (std::f32::consts::PI * (5.0 * radius.max(0.0)).sqrt())
        .ceil()
        .clamp(24.0, 360.0) as u32;
    steps
}

/// The classic heart curve, fitted into its box.
fn heart(size: f32, width_to_height: f32) -> Figure {
    let curve: Vec<Pos2> = (0..HEART_SEGMENTS)
        .map(|i| {
            let t = TAU * fraction(i, HEART_SEGMENTS);
            let x = 16.0 * t.sin().powi(3);
            let y =
                -(13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos());
            pos2(x, y)
        })
        .collect();
    let drawn = Rect::from_points(&curve);
    let fitted = Form::Heart {
        size,
        width_to_height,
    }
    .bounds();
    area(
        curve
            .iter()
            .map(|&point| {
                let unit = (point - drawn.min) / drawn.size();
                fitted.min + unit * fitted.size()
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::signed_area;

    /// The edge of the figure's only area.
    fn outline(form: &Form) -> Vec<Pos2> {
        let figure = form.figure(Pos2::ZERO);
        let [area] = figure.areas.as_slice() else {
            panic!("not one area: {figure:?}");
        };
        area.contours()[0].clone()
    }

    fn strokes(form: &Form) -> Vec<Vec<Pos2>> {
        let figure = form.figure(Pos2::ZERO);
        assert!(figure.areas.is_empty());
        figure
            .strokes
            .into_iter()
            .map(|stroke| stroke.points)
            .collect()
    }

    fn assert_near(actual: Pos2, expected: Pos2) {
        assert!(
            actual.distance(expected) < 1e-3,
            "{actual:?} is not {expected:?}"
        );
    }

    fn assert_all_near(actual: &[Pos2], expected: &[Pos2]) {
        assert_eq!(actual.len(), expected.len(), "{actual:?}");
        for (a, e) in actual.iter().zip(expected) {
            assert_near(*a, *e);
        }
    }

    #[test]
    fn a_triangles_top_point_follows_its_position() {
        let right = Form::Triangle {
            width: 40.0,
            height: 40.0,
            top_point: -1.0,
        };
        assert_eq!(
            outline(&right),
            [pos2(-20.0, -20.0), pos2(20.0, 20.0), pos2(-20.0, 20.0)]
        );
        assert_eq!(
            right.bounds(),
            Rect::from_center_size(Pos2::ZERO, vec2(40.0, 40.0))
        );
    }

    #[test]
    fn a_polygons_corners_lie_on_the_ellipse_filling_its_box() {
        let diamond = Form::Polygon {
            sides: 4,
            width: 30.0,
            height: 40.0,
            start_angle: 270.0,
            corner_radius: 0.0,
        };
        // Wound clockwise on screen: top, right, bottom, left.
        assert_all_near(
            &outline(&diamond),
            &[
                pos2(0.0, -20.0),
                pos2(15.0, 0.0),
                pos2(0.0, 20.0),
                pos2(-15.0, 0.0),
            ],
        );
        let two = Form::Polygon {
            sides: 2,
            width: 30.0,
            height: 40.0,
            start_angle: 0.0,
            corner_radius: 0.0,
        };
        assert_eq!(outline(&two).len(), 3);
    }

    #[test]
    fn a_rounded_polygon_stays_inside_its_corners() {
        let square = |radius| Form::Polygon {
            sides: 4,
            width: 40.0,
            height: 40.0,
            start_angle: 45.0,
            corner_radius: radius,
        };
        let sharp = outline(&square(0.0));
        let rounded = outline(&square(1000.0));
        assert!(rounded.len() > 4);
        let reach = sharp[0].distance(Pos2::ZERO);
        // The largest radius makes a circle through the sides' middles.
        let side_middle = reach * std::f32::consts::FRAC_1_SQRT_2;
        for point in &rounded {
            assert!((point.distance(Pos2::ZERO) - side_middle).abs() < 1e-2);
        }
    }

    #[test]
    fn a_parallelograms_top_edge_moves_right() {
        let parallelogram = Form::Trapezoid {
            bottom_width: 50.0,
            top_width: 50.0,
            height: 30.0,
            top_offset: 15.0,
        };
        let edge = outline(&parallelogram);
        assert!(edge.contains(&pos2(40.0, -15.0)) && edge.contains(&pos2(-10.0, -15.0)));
        assert_eq!(
            parallelogram.bounds(),
            Rect::from_min_max(pos2(-25.0, -15.0), pos2(40.0, 15.0))
        );
    }

    #[test]
    fn a_star_alternates_its_radii_and_is_filled_exactly() {
        let star = Form::Star {
            points: 5,
            outer_radius: 20.0,
            inner_radius: 8.0,
            start_angle: 270.0,
        };
        let edge = outline(&star);
        assert_eq!(edge.len(), 10);
        assert_near(edge[0], pos2(0.0, -20.0));
        for (i, point) in edge.iter().enumerate() {
            let expected = if i % 2 == 0 { 20.0 } else { 8.0 };
            assert!((point.distance(Pos2::ZERO) - expected).abs() < 1e-3);
        }
        // A non-convex outline: the triangles cover exactly its area, none folded over.
        let figure = star.figure(Pos2::ZERO);
        let triangles = figure.areas[0].triangles();
        assert_eq!(triangles.len(), 8);
        assert!(triangles.iter().all(|t| signed_area(t) > 0.0));
        let covered: f32 = triangles.iter().map(|t| signed_area(t)).sum();
        assert!((covered - signed_area(&edge)).abs() < 1e-2);
        assert_eq!(
            star.bounds(),
            Rect::from_center_size(Pos2::ZERO, vec2(40.0, 40.0))
        );
    }

    #[test]
    fn a_line_bends_to_the_left_of_its_direction() {
        let line = |bend| Form::Line {
            start: pos2(-30.0, 0.0),
            end: pos2(30.0, 0.0),
            thickness: 2.0,
            bend,
            caps: Caps::Round,
            dashes: None,
        };
        let curve = line(20.0);
        let [points] = strokes(&curve).try_into().unwrap();
        assert_eq!(points.len(), CURVE_SEGMENTS as usize + 1);
        assert_near(points[0], pos2(-30.0, 0.0));
        assert_near(points[CURVE_SEGMENTS as usize / 2], pos2(0.0, -20.0));
        assert_near(points[CURVE_SEGMENTS as usize], pos2(30.0, 0.0));
        assert_eq!(
            line(0.0).bounds(),
            Rect::from_min_max(pos2(-30.0, 0.0), pos2(30.0, 0.0))
        );
    }

    /// A part of a Path with no bends.
    fn straight(points: &[(f32, f32)]) -> Vec<PathPoint> {
        let points = points.iter().map(|&(x, y)| PathPoint {
            at: pos2(x, y),
            bend: 0.0,
        });
        points.collect()
    }

    #[test]
    fn a_path_without_bends_or_breaks_is_one_line_through_its_points_alone() {
        let corners = [(-30.0, 10.0), (0.0, -10.0), (30.0, 10.0)];
        for closed in [false, true] {
            let path = Form::Path {
                parts: vec![straight(&corners)],
                thickness: 2.0,
                closed,
                dashes: None,
            };
            let points = corners.map(|(x, y)| pos2(x, y)).to_vec();
            let line = Polyline {
                closed,
                ..plain(points.clone(), 2.0)
            };
            let figure = path.figure(Pos2::ZERO);
            assert_eq!(figure.strokes, [line]);
            let inside: Vec<Area> = closed.then(|| Area::polygon(points)).into_iter().collect();
            assert_eq!(figure.inside, inside);
        }
    }

    #[test]
    fn one_stretch_of_a_path_bends_and_the_others_stay_straight() {
        let mut part = straight(&[(-30.0, 0.0), (0.0, 0.0), (30.0, 0.0), (0.0, 50.0)]);
        part[1].bend = 10.0;
        part[0].bend = -5.0;
        let path = |closed| Form::Path {
            parts: vec![part.clone()],
            thickness: 2.0,
            closed,
            dashes: None,
        };
        let bent = CURVE_SEGMENTS as usize;
        let [open] = strokes(&path(false)).try_into().unwrap();
        assert_eq!(open.len(), bent + 3, "the closing bend waits for Closed");
        assert_near(open[bent / 2], pos2(-15.0, -10.0));
        assert_eq!(
            open[bent..],
            [pos2(0.0, 0.0), pos2(30.0, 0.0), pos2(0.0, 50.0)]
        );
        let [closed] = strokes(&path(true)).try_into().unwrap();
        assert_eq!(closed.len(), 2 * bent + 2, "it ends before its first point");

        let many = ring(100, 400.0, 400.0, |_| 1.0, 0.0);
        let many = many.into_iter().map(|at| PathPoint { at, bend: 5.0 });
        let many = Form::Path {
            parts: vec![many.collect()],
            thickness: 2.0,
            closed: true,
            dashes: None,
        };
        assert_eq!(strokes(&many)[0].len(), CLOSED_CURVES as usize);
    }

    #[test]
    fn the_parts_of_a_path_are_lines_apart_each_closed_and_filled_by_itself() {
        let square = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        let beside = square.map(|(x, y)| (x + 20.0, y));
        let path = |closed| Form::Path {
            parts: vec![
                straight(&square),
                straight(&[(5.0, 90.0)]),
                straight(&beside),
            ],
            thickness: 1.0,
            closed,
            dashes: None,
        };
        let open = path(false).figure(Pos2::ZERO);
        assert_eq!(open.strokes.len(), 2, "one point draws nothing");
        assert!(open.inside.is_empty());
        let closed = path(true).figure(Pos2::ZERO);
        assert!(closed.strokes.iter().all(|line| line.closed));
        let filled = closed.inside.iter().map(|area| {
            let triangles = area.triangles().iter();
            triangles.map(|t| signed_area(t)).sum::<f32>()
        });
        assert_eq!(filled.collect::<Vec<_>>(), [100.0, 100.0]);
    }

    #[test]
    fn only_a_closed_path_has_an_inside() {
        let parts = vec![straight(&[(-30.0, 10.0), (0.0, -10.0), (30.0, 10.0)])];
        let open = Form::Path {
            parts: parts.clone(),
            thickness: 2.0,
            closed: false,
            dashes: None,
        };
        assert!(open.figure(Pos2::ZERO).inside.is_empty());
        let closed = Form::Path {
            parts,
            thickness: 2.0,
            closed: true,
            dashes: None,
        };
        let figure = closed.figure(Pos2::ZERO);
        assert!(figure.inside.len() == 1 && figure.strokes[0].closed);
        assert_eq!(
            closed.bounds(),
            Rect::from_min_max(pos2(-30.0, -10.0), pos2(30.0, 10.0))
        );
    }

    #[test]
    fn an_arc_band_runs_inward_from_its_radius() {
        let half_circle = Form::Arc {
            radius: 20.0,
            start_angle: 180.0,
            sweep: 180.0,
            thickness: 4.0,
        };
        let edge = outline(&half_circle);
        assert_near(edge[0], pos2(-20.0, 0.0));
        assert_near(edge[edge.len() - 1], pos2(-16.0, 0.0));
        for point in &edge {
            let radius = point.distance(Pos2::ZERO);
            assert!((radius - 20.0).abs() < 1e-3 || (radius - 16.0).abs() < 1e-3);
            assert!(point.y <= 1e-3);
        }
    }

    #[test]
    fn a_ring_has_a_hole_and_a_pie_wedge_has_none() {
        let ring = Form::Arc {
            radius: 20.0,
            start_angle: 0.0,
            sweep: 360.0,
            thickness: 4.0,
        };
        assert_eq!(ring.figure(Pos2::ZERO).areas[0].contours().len(), 2);
        let wedge = Form::Arc {
            radius: 20.0,
            start_angle: 270.0,
            sweep: 90.0,
            thickness: 20.0,
        };
        let edge = outline(&wedge);
        assert_eq!(edge.iter().filter(|p| **p == Pos2::ZERO).count(), 1);
        let covered: f32 = wedge.figure(Pos2::ZERO).areas[0]
            .triangles()
            .iter()
            .map(|t| signed_area(t))
            .sum();
        let quarter_circle = std::f32::consts::PI * 400.0 / 4.0;
        assert!((covered - quarter_circle).abs() < 2.0, "{covered}");
    }

    #[test]
    fn an_x_is_a_cross_turned_45_degrees() {
        let x = Form::Cross {
            arm_length: 20.0,
            arm_thickness: 4.0,
            angle: 45.0,
        };
        let edge = outline(&x);
        assert_eq!(edge.len(), 12);
        let tip = (edge[0] + edge[11].to_vec2()) / 2.0;
        let reach = 20.0 * std::f32::consts::FRAC_1_SQRT_2;
        assert_near(tip, pos2(reach, -reach));
    }

    #[test]
    fn an_arrow_points_right_at_0_and_up_at_270_and_a_chevron_is_its_head() {
        let pointing = |shaft_thickness, angle| Form::Arrow {
            length: 40.0,
            head_width: 16.0,
            head_length: 12.0,
            shaft_thickness,
            angle,
        };
        let up = outline(&pointing(None, 270.0));
        assert_all_near(&up, &[pos2(-8.0, -8.0), pos2(0.0, -20.0), pos2(8.0, -8.0)]);
        let with_shaft = |shaft_thickness| pointing(shaft_thickness, 0.0);
        let arrow = with_shaft(Some(4.0));
        let edge = outline(&arrow);
        assert!(edge.contains(&pos2(20.0, 0.0)) && edge.contains(&pos2(-20.0, 2.0)));
        assert_eq!(
            arrow.bounds(),
            Rect::from_min_max(pos2(-20.0, -8.0), pos2(20.0, 8.0))
        );
        assert_eq!(
            outline(&with_shaft(None)),
            [pos2(8.0, -8.0), pos2(20.0, 0.0), pos2(8.0, 8.0)]
        );
    }

    #[test]
    fn a_crosshairs_arms_start_past_the_gap() {
        let crosshair = Form::Crosshair {
            arm_length: 12.0,
            thickness: 2.0,
            centre_gap: 4.0,
            centre_dot: true,
        };
        let lines = strokes(&crosshair);
        assert_eq!(lines.len(), 5);
        assert_all_near(&lines[0], &[pos2(4.0, 0.0), pos2(16.0, 0.0)]);
        assert_all_near(&lines[3], &[pos2(0.0, -4.0), pos2(0.0, -16.0)]);
        let dot = &crosshair.figure(Pos2::ZERO).strokes[4];
        assert_eq!((dot.thickness, dot.caps), (4.0, Caps::Round));
        assert_eq!(
            crosshair.bounds(),
            Rect::from_center_size(Pos2::ZERO, vec2(32.0, 32.0))
        );
    }

    #[test]
    fn tick_marks_include_both_ends_unless_they_go_all_round() {
        let ticks = |count, sweep| Form::TickMarks {
            count,
            radius: 40.0,
            tick_length: 6.0,
            thickness: 2.0,
            start_angle: 90.0,
            sweep,
        };
        let gauge = strokes(&ticks(3, 180.0));
        assert_all_near(&gauge[0], &[pos2(0.0, 34.0), pos2(0.0, 40.0)]);
        assert_all_near(&gauge[1], &[pos2(-34.0, 0.0), pos2(-40.0, 0.0)]);
        assert_all_near(&gauge[2], &[pos2(0.0, -34.0), pos2(0.0, -40.0)]);
        let clock = strokes(&ticks(4, 360.0));
        assert_all_near(&clock[2], &[pos2(0.0, -34.0), pos2(0.0, -40.0)]);
        assert!(strokes(&ticks(0, 180.0)).is_empty());
    }

    #[test]
    fn bracket_corners_meet_at_the_boxs_corners() {
        let brackets = Form::BracketCorners {
            width: 60.0,
            height: 40.0,
            arm_length: 10.0,
            thickness: 2.0,
        };
        let corners = strokes(&brackets);
        assert_eq!(
            corners[0],
            [pos2(-30.0, -10.0), pos2(-30.0, -20.0), pos2(-20.0, -20.0)]
        );
        assert_eq!(
            corners[2],
            [pos2(30.0, 10.0), pos2(30.0, 20.0), pos2(20.0, 20.0)]
        );
    }

    #[test]
    fn a_heart_fills_its_box() {
        let heart = Form::Heart {
            size: 30.0,
            width_to_height: 2.0,
        };
        let edge = outline(&heart);
        let drawn = Rect::from_points(&edge);
        let expected = Rect::from_center_size(Pos2::ZERO, vec2(60.0, 30.0));
        assert_near(drawn.min, expected.min);
        assert_near(drawn.max, expected.max);
        assert_eq!(heart.bounds(), expected);
    }

    #[test]
    fn a_figure_is_moved_to_its_origin() {
        let triangle = Form::Triangle {
            width: 2.0,
            height: 2.0,
            top_point: 0.0,
        };
        let moved = outline_at(&triangle, pos2(100.0, 50.0));
        assert_eq!(moved[0], pos2(100.0, 49.0));
    }

    fn outline_at(form: &Form, origin: Pos2) -> Vec<Pos2> {
        form.figure(origin).areas[0].contours()[0].clone()
    }

    #[test]
    fn an_outline_is_filled_inside_and_its_box_is_what_it_draws() {
        let points = vec![pos2(10.0, 10.0), pos2(30.0, 10.0), pos2(30.0, 50.0)];
        let outline = Form::Outline { points };
        let expected = Rect::from_min_max(pos2(10.0, 10.0), pos2(30.0, 50.0));
        assert_eq!(outline.bounds(), expected);
        let figure = outline.figure(Pos2::ZERO);
        assert_eq!(figure.areas[0].triangles().len(), 1);
        for points in [Vec::new(), vec![Pos2::ZERO, pos2(1.0, 0.0)]] {
            let nothing = Form::Outline { points }.figure(Pos2::ZERO);
            assert_eq!(nothing, Figure::default());
        }
    }

    fn grid(size: Vec2, border_inside: bool, pattern: GridPattern) -> Grid {
        Grid {
            width: size.x,
            height: size.y,
            pattern,
            border: true,
            border_inside,
        }
    }

    fn lines(columns: u32, rows: u32, subdivisions: u32) -> GridPattern {
        GridPattern::Lines {
            columns,
            rows,
            subdivisions,
            thickness: 4.0,
            centre_lines: false,
        }
    }

    #[test]
    fn a_grid_of_5_by_5_has_cells_of_a_fifth_each_way_and_its_border_can_lie_inside() {
        let mut five = grid(vec2(500.0, 200.0), false, lines(5, 5, 0));
        let drawn = strokes(&Form::Grid(five));
        let (down, across) = (&drawn[..4], &drawn[4..8]);
        for (i, x) in [-150.0, -50.0, 50.0, 150.0].into_iter().enumerate() {
            assert_all_near(&down[i], &[pos2(x, -100.0), pos2(x, 100.0)]);
        }
        for (i, y) in [-60.0, -20.0, 20.0, 60.0].into_iter().enumerate() {
            assert_all_near(&across[i], &[pos2(-250.0, y), pos2(250.0, y)]);
        }
        assert_eq!((drawn.len(), drawn[8][2]), (9, pos2(250.0, 100.0)));

        five.border_inside = true;
        let inside = strokes(&Form::Grid(five));
        assert_eq!(inside[..8], drawn[..8], "only the border moves");
        assert_eq!(inside[8][2], pos2(248.0, 98.0), "by half its thickness");

        five.border = false;
        assert_eq!(strokes(&Form::Grid(five)).len(), 8);
        assert_eq!(
            Form::Grid(five).bounds(),
            Rect::from_center_size(Pos2::ZERO, vec2(500.0, 200.0))
        );
    }

    #[test]
    fn subdivisions_are_thinner_and_fainter_and_never_on_a_line_of_the_grid() {
        let figure = grid(vec2(120.0, 120.0), false, lines(2, 3, 3)).figure();
        let (faint, whole): (Vec<&Polyline>, Vec<&Polyline>) =
            figure.strokes.iter().partition(|line| line.strength < 1.0);
        assert_eq!(faint.len(), 2 * 3 + 3 * 3);
        assert_eq!(whole.len(), 1 + 2 + 1);
        assert!(faint.iter().all(|line| line.thickness == 2.0));
        assert!(faint.iter().all(|line| line.points[0].x != 0.0));
    }

    #[test]
    fn a_dot_grid_has_a_dot_at_every_crossing_and_those_of_the_border_inside_the_box() {
        let dots = |columns, rows| GridPattern::Dots {
            columns,
            rows,
            size: 6.0,
        };
        let mut drawn = grid(vec2(80.0, 40.0), true, dots(4, 2));
        let figure = drawn.figure();
        assert_eq!(figure.dots.len(), 5 * 3);
        let boxed = Rect::from_center_size(Pos2::ZERO, vec2(80.0, 40.0));
        for dot in &figure.dots {
            let covers = Rect::from_center_size(dot.center, Vec2::splat(2.0 * dot.radius));
            assert!(boxed.contains_rect(covers), "{dot:?}");
        }
        drawn.border = false;
        let inner = drawn.figure().dots;
        let inner: Vec<Pos2> = inner.iter().map(|dot| dot.center).collect();
        assert_eq!(inner, [pos2(-20.0, 0.0), pos2(0.0, 0.0), pos2(20.0, 0.0)]);
    }

    #[test]
    fn a_polar_grid_that_is_not_square_has_ovals_and_its_outer_one_touches_all_four_edges() {
        let polar = |centre_lines| GridPattern::Polar {
            rings: 2,
            spokes: 4,
            start_angle: 270.0,
            thickness: 4.0,
            centre_lines,
        };
        let figure = grid(vec2(400.0, 100.0), true, polar(false)).figure();
        let [_, _, _, _, inner, outer] = figure.strokes.as_slice() else {
            panic!("not 4 spokes and 2 rings: {figure:?}");
        };
        let half = |line: &Polyline| Rect::from_points(&line.points).max;
        // The points of a ring need not lie on its very top.
        assert!(half(inner).distance(pos2(100.0, 25.0)) < 0.1, "{inner:?}");
        assert!(half(outer).distance(pos2(198.0, 48.0)) < 0.1, "{outer:?}");
        assert_near(figure.strokes[0].points[1], pos2(0.0, -50.0));
        assert!(figure.strokes[..4].iter().all(|line| line.strength < 1.0));

        let crossed = grid(vec2(400.0, 100.0), true, polar(true)).figure();
        assert_eq!(crossed.strokes.len(), 8);
        assert_eq!(crossed.strokes[7].thickness, 8.0);
    }

    #[test]
    fn a_grid_of_no_size_and_no_cells_is_drawn_without_a_panic() {
        for pattern in [
            lines(0, 0, 0),
            GridPattern::Dots {
                columns: 0,
                rows: 0,
                size: -1.0,
            },
            GridPattern::Polar {
                rings: 0,
                spokes: 0,
                start_angle: 0.0,
                thickness: 1.0,
                centre_lines: true,
            },
        ] {
            let figure = grid(vec2(-5.0, 0.0), true, pattern).figure();
            assert!(figure.points().all(|point| point == Pos2::ZERO));
        }
    }
}
