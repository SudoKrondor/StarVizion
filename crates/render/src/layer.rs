//! One drawn Engram, placed in window coordinates, turned into egui shapes
//! (`docs/vizlet-and-node-system.md`, Engrams and Shape Presets).
//!
//! Shapes are drawn natively, not through their StarCalc formulas, while their settings work as
//! settings (D36).

use std::sync::Arc;

use eframe::egui::{
    Align, Align2, Color32, CornerRadius, FontFamily, FontId, Galley, Mesh, Painter, Pos2, Rect,
    Shape, Stroke, StrokeKind, TextFormat, Vec2,
    epaint::{Tessellator, TextShape},
    text::LayoutJob,
};

use crate::{Figure, GradientStop, Transform, gradient};

/// One Engram as a Vizlet window draws it, with its values already worked out, in window
/// coordinates (egui points). An Engram that is not shown is not given to `render` at all.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub primitive: Primitive,
    /// The colour of the fill, and of a shape's lines and a Text's words.
    pub paint: Paint,
    /// Whether areas are filled. Lines and words are drawn either way.
    pub filled: bool,
    /// Drawn over the fill, along the edge of areas; `None` for no outline. Lines and words have
    /// none.
    pub outline: Option<Outline>,
    /// 0.0 (invisible) to 1.0; anything outside is clamped.
    pub opacity: f32,
    /// How it is turned and resized, and around which point; `None` as drawn.
    pub transform: Option<Transform>,
    /// Drawn behind it; `None` for no shadow.
    pub shadow: Option<Shadow>,
}

/// A line `thickness` points wide, centred on the edge of a shape.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    pub thickness: f32,
    pub paint: Paint,
}

/// A drop shadow: the layer again, in one colour, moved by `offset` in window coordinates
/// (D55). The layer's opacity fades it too.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    pub offset: Vec2,
    pub color: Color32,
}

/// The font a Text asks for: an installed family by name (`None` for the bundled font), bold,
/// italic. Which face draws it is the painter's to say, as a [`Face`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct TextFont {
    pub family: Option<String>,
    pub bold: bool,
    pub italic: bool,
}

/// What a [`TextFont`] is laid out in: an egui font family, and whether bold and italic, which
/// that family has no face for, are faked (D55).
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    pub family: FontFamily,
    /// Drawn twice, a hair apart.
    pub fake_bold: bool,
    /// Slanted by egui.
    pub fake_italic: bool,
}

impl Face {
    /// egui's bundled font, which has no bold or italic face, so both are faked when asked for.
    pub fn bundled(font: &TextFont) -> Face {
        Face {
            family: FontFamily::Proportional,
            fake_bold: font.bold,
            fake_italic: font.italic,
        }
    }
}

/// What a layer draws.
#[derive(Debug, Clone, PartialEq)]
pub enum Primitive {
    /// `radius` across and down.
    Ellipse { center: Pos2, radius: Vec2 },
    /// `corner_radius` is cut to half the shorter side, so the largest makes a capsule.
    Rectangle { rect: Rect, corner_radius: f32 },
    /// Text in `font`, `size` points high, a line to each line break. `alignment` places the
    /// block at `anchor`, and its horizontal part also lines up the lines: a Text whose anchor is
    /// at its bottom grows up from it as lines are added (D56).
    Text {
        anchor: Pos2,
        alignment: Align2,
        content: String,
        size: f32,
        font: TextFont,
        /// How many characters a type-writer shows so far; `None` shows them all. The hidden
        /// ones keep their place, so the shown ones never move as more appear.
        shown: Option<usize>,
        /// The widest a line gets before its words wrap onto the next; infinite never wraps.
        wrap: f32,
    },
    /// Any other native shape ([`Form`](crate::Form)): its areas filled, outlined or both, its
    /// lines at their own thickness.
    Figure { figure: Figure },
}

/// A layer's colour: one colour, or a gradient across what is drawn, left to right (D33).
#[derive(Debug, Clone, PartialEq)]
pub enum Paint {
    Solid(Color32),
    /// At least two stops, in order, the first at 0 and the last at 1.
    Gradient(Vec<GradientStop>),
}

/// Draws `layer` with `painter`, its shadow first. `face_of` says which face draws a Text's font
/// in the painter's fonts.
pub fn paint(painter: &Painter, layer: &Layer, face_of: &dyn Fn(&TextFont) -> Face) {
    if layer.transform.is_some_and(Transform::is_flat) {
        return;
    }
    if let Primitive::Text { .. } = &layer.primitive {
        paint_text(painter, layer, face_of);
        return;
    }
    let detail = layer.transform.map_or(1.0, Transform::detail);
    if let Some(shadow) = layer.shadow {
        let color = faded(shadow.color, layer.opacity);
        let mut shapes = body(&layer.primitive, layer.filled, color, detail);
        if let Some(outline) = &layer.outline {
            shapes.extend(edge(&layer.primitive, outline.thickness, color));
        }
        let mut behind = tessellate(painter, shapes, detail);
        if let Some(transform) = layer.transform {
            transform.apply(&mut behind);
        }
        // WHY: moved last, so the shadow falls the same way however its shape is turned.
        behind.translate(shadow.offset);
        painter.add(Shape::mesh(behind));
    }
    paint_shapes(painter, layer, &layer.paint, |color| {
        body(&layer.primitive, layer.filled, color, detail)
    });
    if let Some(outline) = &layer.outline {
        paint_shapes(painter, layer, &outline.paint, |color| {
            edge(&layer.primitive, outline.thickness, color)
        });
    }
}

/// Draws `layer`'s Text, its shadow first; nothing for any other primitive.
fn paint_text(painter: &Painter, layer: &Layer, face_of: &dyn Fn(&TextFont) -> Face) {
    let Primitive::Text {
        anchor,
        alignment,
        content,
        size,
        font,
        shown,
        wrap,
    } = &layer.primitive
    else {
        return;
    };
    // WHY: egui cannot lay out text at size 0 or below; such a Text draws nothing.
    if *size <= 0.0 {
        return;
    }
    let face = face_of(font);
    let detail = (layer.transform).map_or(1.0, |transform| text_detail(transform.detail(), *size));
    let words = Words {
        content,
        shown: *shown,
        size: *size * detail,
        face: &face,
        halign: alignment.x(),
        wrap: *wrap * detail,
    };
    // WHY: a Text with a gradient is drawn in its start colour until laid-out glyphs can be
    // coloured (Alan, 2026-12-12).
    let color = faded(layer.paint.start_color(), layer.opacity);
    let mut at = Placed {
        anchor: *anchor,
        alignment: *alignment,
        transform: layer.transform,
        detail,
        offset: Vec2::ZERO,
        bold: face.fake_bold.then(|| bold_offset(*size)),
    };
    if let Some(shadow) = layer.shadow {
        at.offset = shadow.offset;
        let color = faded(shadow.color, layer.opacity);
        at.paint(painter, &painter.layout_job(words.job(color)));
        at.offset = Vec2::ZERO;
    }
    at.paint(painter, &painter.layout_job(words.job(color)));
}

/// Paints what `shapes` makes of one colour in `paint`, with `layer`'s opacity and transform.
fn paint_shapes(
    painter: &Painter,
    layer: &Layer,
    paint: &Paint,
    shapes: impl Fn(Color32) -> Vec<Shape>,
) {
    let drawn = shapes(faded(paint.shape_color(), layer.opacity));
    if drawn.is_empty() {
        return;
    }
    let detail = layer.transform.map_or(1.0, Transform::detail);
    let mut mesh = match (paint, layer.transform) {
        (Paint::Solid(_), None) => {
            painter.extend(drawn);
            return;
        }
        (Paint::Solid(_), Some(_)) => tessellate(painter, drawn, detail),
        (Paint::Gradient(stops), _) => gradient::apply(&tessellate(painter, drawn, detail), stops),
    };
    // WHY: turned after it is coloured, so a gradient turns with its shape.
    if let Some(transform) = layer.transform {
        transform.apply(&mut mesh);
    }
    painter.add(Shape::mesh(mesh));
}

/// The largest a resized Text is laid out, in points. Bigger ones are stretched from here, as
/// every size takes room in the texture its letters are kept in.
const LARGEST_LETTERS: f32 = 200.0;

/// The smallest a resized Text is laid out, in points.
const SMALLEST_LETTERS: f32 = 1.0;

/// How much bigger than its `size` a Text is laid out when it is drawn `scale` times as big.
///
/// WHY: in four steps to a doubling, so a Text a Signal resizes reuses the letters it was drawn
/// with a moment ago instead of filling their texture with a new size every frame.
fn text_detail(scale: f32, size: f32) -> f32 {
    if scale == 1.0 {
        return 1.0;
    }
    let step = ((scale.log2() * 4.0).ceil() / 4.0).exp2();
    let smallest = (SMALLEST_LETTERS / size).min(1.0);
    step.clamp(smallest, (LARGEST_LETTERS / size).max(1.0))
}

/// A Text's words as they are laid out.
struct Words<'a> {
    content: &'a str,
    shown: Option<usize>,
    size: f32,
    face: &'a Face,
    /// Where each line sits in the block: lines of a centred Text are centred on each other.
    halign: Align,
    wrap: f32,
}

impl Words<'_> {
    /// The words in `color`, the characters a type-writer has not reached yet see-through.
    fn job(&self, color: Color32) -> LayoutJob {
        let format = |color| TextFormat {
            font_id: FontId::new(self.size, self.face.family.clone()),
            color,
            italics: self.face.fake_italic,
            ..TextFormat::default()
        };
        let split = self.shown.map_or(self.content.len(), |count| {
            let mut characters = self.content.char_indices();
            characters
                .nth(count)
                .map_or(self.content.len(), |(at, _)| at)
        });
        let (typed, to_come) = self.content.split_at(split);
        let mut job = LayoutJob {
            halign: self.halign,
            ..LayoutJob::default()
        };
        job.wrap.max_width = self.wrap;
        job.append(typed, 0.0, format(color));
        if !to_come.is_empty() {
            job.append(to_come, 0.0, format(Color32::TRANSPARENT));
        }
        job
    }
}

/// Where a Text's laid-out words go: at `anchor` by `alignment`, transformed, moved by `offset`,
/// and drawn again `bold` points to the right when bold is faked.
struct Placed {
    anchor: Pos2,
    alignment: Align2,
    transform: Option<Transform>,
    /// How many times bigger than they are drawn the words are laid out, before the transform.
    detail: f32,
    offset: Vec2,
    bold: Option<f32>,
}

impl Placed {
    fn paint(&self, painter: &Painter, galley: &Arc<Galley>) {
        // WHY: aligned lines are laid out around x = 0 (centred) or left of it (right), so the
        // galley's own corner is taken off where its box goes.
        let size = galley.size() / self.detail;
        let corner = self.alignment.anchor_size(self.anchor, size).min
            - galley.rect.min.to_vec2() / self.detail;
        for nudge in std::iter::once(0.0).chain(self.bold) {
            painter.add(self.words(corner + Vec2::new(nudge, 0.0), galley));
        }
    }

    /// `galley` with its corner at `corner` before the transform.
    // WHY: the bold nudge turns with the words; the shadow's offset does not, as the light it
    // falls from stays put.
    fn words(&self, corner: Pos2, galley: &Arc<Galley>) -> TextShape {
        let plain =
            |at: Pos2| TextShape::new(at + self.offset, Arc::clone(galley), Color32::PLACEHOLDER);
        let Some(transform) = self.transform else {
            return plain(corner);
        };
        if let Some(radians) = transform.only_turned() {
            return plain(transform.point(corner)).with_angle(radians);
        }
        let to =
            |point: Pos2| transform.point(corner + point.to_vec2() / self.detail) + self.offset;
        let moved = Arc::new(moved_letters(galley, to));
        TextShape::new(Pos2::ZERO, moved, Color32::PLACEHOLDER)
    }
}

/// `galley` with every letter's corners put where `to` says. egui's own text can only be turned.
fn moved_letters(galley: &Galley, to: impl Fn(Pos2) -> Pos2) -> Galley {
    let mut moved = galley.clone();
    moved.mesh_bounds = Rect::NOTHING;
    for row in &mut moved.rows {
        let corner = std::mem::take(&mut row.pos).to_vec2();
        let visuals = &mut Arc::make_mut(&mut row.row).visuals;
        visuals.mesh_bounds = Rect::NOTHING;
        for vertex in &mut visuals.mesh.vertices {
            vertex.pos = to(vertex.pos + corner);
            visuals.mesh_bounds.extend_with(vertex.pos);
        }
        moved.mesh_bounds |= visuals.mesh_bounds;
    }
    moved
}

/// How far apart a faked bold draws its two copies: a twentieth of the size, at least half a
/// point.
fn bold_offset(size: f32) -> f32 {
    (size / 20.0).max(0.5)
}

impl Paint {
    /// The colour, or a gradient's first.
    pub fn start_color(&self) -> Color32 {
        match self {
            Paint::Solid(color) => *color,
            Paint::Gradient(stops) => stops[0].color,
        }
    }

    /// The colour its shapes are made in: a gradient's in white, which the stops then colour.
    fn shape_color(&self) -> Color32 {
        match self {
            Paint::Solid(color) => *color,
            Paint::Gradient(_) => Color32::WHITE,
        }
    }
}

/// `shapes` as one mesh, anti-aliased as egui would draw them `detail` times as big.
fn tessellate(painter: &Painter, shapes: Vec<Shape>, detail: f32) -> Mesh {
    let options = painter.ctx().tessellation_options(|options| *options);
    // WHY: the font texture's size is only read for text, and these shapes hold none.
    let pixels_per_point = painter.pixels_per_point() * detail;
    let mut tessellator = Tessellator::new(pixels_per_point, options, [1, 1], Vec::new());
    let mut mesh = Mesh::default();
    for shape in shapes {
        tessellator.tessellate_shape(shape, &mut mesh);
    }
    mesh
}

/// The shapes that draw any primitive but a Text in `color`, without its outline: its areas if
/// `filled`, and its lines. A Text needs the painter's fonts to be laid out, so it has none here:
/// [`paint`] draws it. It is drawn `detail` times as big.
fn body(primitive: &Primitive, filled: bool, color: Color32, detail: f32) -> Vec<Shape> {
    match primitive {
        Primitive::Figure { figure } => figure.body(filled, color, detail),
        Primitive::Ellipse { center, radius } if filled => {
            vec![Shape::ellipse_filled(
                *center,
                radius.max(Vec2::ZERO),
                color,
            )]
        }
        Primitive::Rectangle {
            rect,
            corner_radius,
        } if filled => vec![Shape::rect_filled(
            *rect,
            corners(*rect, *corner_radius),
            color,
        )],
        Primitive::Ellipse { .. } | Primitive::Rectangle { .. } | Primitive::Text { .. } => {
            Vec::new()
        }
    }
}

/// The shapes that draw the edge of `primitive`'s areas.
fn edge(primitive: &Primitive, thickness: f32, color: Color32) -> Vec<Shape> {
    let stroke = Stroke::new(thickness.max(0.0), color);
    match primitive {
        Primitive::Ellipse { center, radius } => vec![Shape::ellipse_stroke(
            *center,
            radius.max(Vec2::ZERO),
            stroke,
        )],
        Primitive::Rectangle {
            rect,
            corner_radius,
        } => vec![Shape::rect_stroke(
            *rect,
            corners(*rect, *corner_radius),
            stroke,
            StrokeKind::Middle,
        )],
        Primitive::Figure { figure } => figure.edge(stroke),
        Primitive::Text { .. } => Vec::new(),
    }
}

fn corners(rect: Rect, radius: f32) -> CornerRadius {
    // WHY: a Rectangle a Synapse sizes below 0 is drawn as nothing, not a panic in clamp.
    let shortest = rect.size().min_elem().max(0.0);
    CornerRadius::from(radius.clamp(0.0, shortest / 2.0))
}

fn faded(color: Color32, opacity: f32) -> Color32 {
    color.gamma_multiply(opacity.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREEN: Color32 = Color32::from_rgb(0, 255, 0);

    fn layer(primitive: Primitive, opacity: f32) -> Layer {
        Layer {
            primitive,
            paint: Paint::Solid(GREEN),
            filled: true,
            outline: None,
            opacity,
            transform: None,
            shadow: None,
        }
    }

    /// What `layer`, without its outline, draws with a solid colour.
    fn drawn(layer: &Layer) -> Vec<Shape> {
        let color = faded(layer.paint.start_color(), layer.opacity);
        body(&layer.primitive, layer.filled, color, 1.0)
    }

    #[test]
    fn a_filled_ellipse_has_its_opacity_applied() {
        let dot = layer(
            Primitive::Ellipse {
                center: Pos2::new(10.0, 20.0),
                radius: Vec2::new(5.0, 3.0),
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
    fn negative_sizes_and_out_of_range_opacity_are_clamped() {
        let dot = layer(
            Primitive::Ellipse {
                center: Pos2::ZERO,
                radius: Vec2::new(-5.0, 2.0),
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
    fn the_fill_and_the_outline_are_drawn_apart_and_the_outline_on_top() {
        let red = Color32::RED;
        let mut disc = layer(
            Primitive::Ellipse {
                center: Pos2::ZERO,
                radius: Vec2::splat(10.0),
            },
            1.0,
        );
        disc.outline = Some(Outline {
            thickness: 2.0,
            paint: Paint::Solid(red),
        });
        let ellipses = |layer: &Layer| -> Vec<(Color32, Stroke)> {
            let shapes = painted(layer);
            let ellipse = |shape: &Shape| match shape {
                Shape::Ellipse(ellipse) => (ellipse.fill, ellipse.stroke),
                other => panic!("not an ellipse: {other:?}"),
            };
            shapes.iter().map(ellipse).collect()
        };
        let fill = (GREEN, Stroke::NONE);
        let edge = (Color32::TRANSPARENT, Stroke::new(2.0, red));

        assert_eq!(ellipses(&disc), [fill, edge]);
        disc.filled = false;
        assert_eq!(ellipses(&disc), [edge]);
        disc.outline = None;
        assert!(painted(&disc).is_empty());
    }

    #[test]
    fn a_rectangle_of_negative_size_does_not_panic() {
        let inside_out = layer(
            Primitive::Rectangle {
                rect: Rect::from_min_max(Pos2::new(10.0, 10.0), Pos2::ZERO),
                corner_radius: 6.0,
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

    fn sections(job: &LayoutJob) -> Vec<(&str, Color32, bool)> {
        job.sections
            .iter()
            .map(|section| {
                let range = &section.byte_range;
                let text = &job.text[range.start.0..range.end.0];
                (text, section.format.color, section.format.italics)
            })
            .collect()
    }

    #[test]
    fn a_type_writer_hides_the_characters_it_has_not_reached_and_keeps_their_place() {
        let face = Face::bundled(&TextFont::default());
        let words = |shown| Words {
            content: "o7 Cmdr ✓",
            shown,
            size: 16.0,
            face: &face,
            halign: Align::Center,
            wrap: f32::INFINITY,
        };
        assert_eq!(
            sections(&words(None).job(GREEN)),
            [("o7 Cmdr ✓", GREEN, false)]
        );
        assert_eq!(
            sections(&words(Some(3)).job(GREEN)),
            [
                ("o7 ", GREEN, false),
                ("Cmdr ✓", Color32::TRANSPARENT, false)
            ]
        );
        assert_eq!(
            sections(&words(Some(8)).job(GREEN)),
            [
                ("o7 Cmdr ", GREEN, false),
                ("✓", Color32::TRANSPARENT, false)
            ],
            "counted in characters, not bytes"
        );
        assert_eq!(
            sections(&words(Some(40)).job(GREEN)),
            [("o7 Cmdr ✓", GREEN, false)]
        );
    }

    #[test]
    fn the_bundled_font_fakes_bold_and_italic() {
        let font = TextFont {
            family: None,
            bold: true,
            italic: true,
        };
        let face = Face::bundled(&font);
        assert_eq!(face.family, FontFamily::Proportional);
        assert!(face.fake_bold && face.fake_italic);
        let words = Words {
            content: "Gold",
            shown: None,
            size: 16.0,
            face: &face,
            halign: Align::LEFT,
            wrap: f32::INFINITY,
        };
        assert_eq!(sections(&words.job(GREEN)), [("Gold", GREEN, true)]);
        assert_eq!(bold_offset(16.0), 0.8);
        assert_eq!(bold_offset(4.0), 0.5, "never thinner than half a point");
    }

    /// Paints `layer` in a pass of a fresh egui context and returns what it drew.
    fn painted(layer: &Layer) -> Vec<Shape> {
        let context = eframe::egui::Context::default();
        let mut drawn = Vec::new();
        let mut output = context.run_ui(eframe::egui::RawInput::default(), |ui| {
            let painter = ui.painter().clone();
            paint(&painter, layer, &Face::bundled);
            drawn = painter.ctx().graphics(|graphics| {
                let entries = graphics.get(painter.layer_id()).into_iter();
                entries
                    .flat_map(|list| list.all_entries())
                    .map(|clipped| clipped.shape.clone())
                    .collect()
            });
        });
        output.textures_delta.clear();
        drawn
    }

    #[test]
    fn a_shadow_is_drawn_first_offset_in_its_colour() {
        let mut dot = layer(
            Primitive::Ellipse {
                center: Pos2::new(10.0, 20.0),
                radius: Vec2::splat(5.0),
            },
            1.0,
        );
        dot.shadow = Some(Shadow {
            offset: Vec2::new(2.0, 3.0),
            color: Color32::BLACK,
        });
        let drawn = painted(&dot);
        let [Shape::Mesh(behind), Shape::Ellipse(front)] = drawn.as_slice() else {
            panic!("not a shadow then the dot: {drawn:?}");
        };
        let middle = behind.calc_bounds().center();
        assert!(middle.distance(Pos2::new(12.0, 23.0)) < 0.5, "{middle:?}");
        assert!(behind.vertices.iter().all(|vertex| vertex.color.r() == 0));
        assert_eq!(front.center, Pos2::new(10.0, 20.0));
    }

    #[test]
    fn a_text_with_a_shadow_and_faked_bold_is_drawn_four_times_shadow_first() {
        let mut label = layer(
            Primitive::Text {
                anchor: Pos2::new(50.0, 50.0),
                alignment: Align2::CENTER_CENTER,
                content: "o7".to_owned(),
                size: 20.0,
                font: TextFont {
                    family: None,
                    bold: true,
                    italic: false,
                },
                shown: None,
                wrap: f32::INFINITY,
            },
            1.0,
        );
        label.shadow = Some(Shadow {
            offset: Vec2::new(2.0, 2.0),
            color: Color32::BLACK,
        });
        let drawn = painted(&label);
        let corners: Vec<(Pos2, Color32)> = drawn
            .iter()
            .map(|shape| match shape {
                Shape::Text(text) => (text.pos, text.galley.job.sections[0].format.color),
                other => panic!("not text: {other:?}"),
            })
            .collect();
        let [
            (shadow, black),
            (shadow_bold, _),
            (front, green),
            (front_bold, _),
        ] = corners.as_slice()
        else {
            panic!("{corners:?}");
        };
        assert_eq!((*black, *green), (Color32::BLACK, GREEN));
        assert_eq!(*shadow - *front, Vec2::new(2.0, 2.0));
        assert_eq!(*front_bold - *front, Vec2::new(1.0, 0.0));
        assert_eq!(*shadow_bold - *shadow, Vec2::new(1.0, 0.0));
    }

    /// The laid-out lines of `drawn`'s one Text, in window coordinates.
    fn lines_of(drawn: &[Shape]) -> Vec<Rect> {
        let [Shape::Text(text)] = drawn else {
            panic!("not one text: {drawn:?}");
        };
        let rows = text.galley.rows.iter();
        rows.map(|row| row.rect().translate(text.pos.to_vec2()))
            .collect()
    }

    #[test]
    fn a_text_of_several_lines_grows_up_from_a_bottom_anchor_each_line_centred() {
        let anchor = Pos2::new(200.0, 300.0);
        let label = layer(
            Primitive::Text {
                anchor,
                alignment: Align2::CENTER_BOTTOM,
                content: "Ann: hi\nBo: a much longer line\nCy: gg".to_owned(),
                size: 16.0,
                font: TextFont::default(),
                shown: None,
                wrap: f32::INFINITY,
            },
            1.0,
        );
        let lines = lines_of(&painted(&label));
        assert_eq!(lines.len(), 3);
        for line in &lines {
            assert!((line.center().x - anchor.x).abs() <= 1.0, "{line:?}");
        }
        assert!(lines[1].width() > lines[0].width() + 20.0);
        let bottom = lines[2].bottom();
        assert!((bottom - anchor.y).abs() <= 1.0, "{bottom}");
        assert!(lines[0].top() < lines[1].top() && lines[1].top() < lines[2].top());
    }

    #[test]
    fn a_left_aligned_text_starts_each_line_at_its_anchor() {
        let anchor = Pos2::new(40.0, 60.0);
        let label = layer(
            Primitive::Text {
                anchor,
                alignment: Align2::LEFT_TOP,
                content: "first\nsecond line".to_owned(),
                size: 16.0,
                font: TextFont::default(),
                shown: None,
                wrap: f32::INFINITY,
            },
            1.0,
        );
        let lines = lines_of(&painted(&label));
        for line in &lines {
            assert!((line.left() - anchor.x).abs() <= 1.0, "{line:?}");
        }
        assert!((lines[0].top() - anchor.y).abs() <= 1.0, "{lines:?}");
    }

    #[test]
    fn a_long_line_wraps_its_words_at_its_wrap_width() {
        let anchor = Pos2::new(10.0, 10.0);
        let label = layer(
            Primitive::Text {
                anchor,
                alignment: Align2::LEFT_TOP,
                content: "Viewer: this message is far too long to fit on one line".to_owned(),
                size: 16.0,
                font: TextFont::default(),
                shown: None,
                wrap: 120.0,
            },
            1.0,
        );
        let lines = lines_of(&painted(&label));
        assert!(lines.len() >= 3, "{lines:?}");
        for line in &lines {
            assert!(line.right() <= anchor.x + 120.0 + 0.5, "{line:?}");
        }
    }

    /// A Text of `content` at size 20, resized by `x` and `y` around the point 100, 100 it is at.
    fn resized_text(x: f32, y: f32) -> Layer {
        let anchor = Pos2::new(100.0, 100.0);
        let mut label = layer(
            Primitive::Text {
                anchor,
                alignment: Align2::LEFT_TOP,
                content: "Gold".to_owned(),
                size: 20.0,
                font: TextFont::default(),
                shown: None,
                wrap: f32::INFINITY,
            },
            1.0,
        );
        label.transform = Some(Transform {
            x_axis: Vec2::new(x, 0.0),
            y_axis: Vec2::new(0.0, y),
            pivot: anchor,
        });
        label
    }

    fn letters(drawn: &[Shape]) -> Rect {
        let [Shape::Text(text)] = drawn else {
            panic!("not one text: {drawn:?}");
        };
        text.visual_bounding_rect()
    }

    #[test]
    fn a_resized_text_grows_and_is_mirrored_around_its_pivot() {
        let mut plain = resized_text(1.0, 1.0);
        plain.transform = None;
        let plain = letters(&painted(&plain));
        let wide = letters(&painted(&resized_text(3.0, 1.0)));
        let near = |a: f32, b: f32| (a - b).abs() < 3.0;
        assert!(
            near(wide.width(), plain.width() * 3.0),
            "{wide:?} {plain:?}"
        );
        assert!(near(wide.height(), plain.height()), "{wide:?} {plain:?}");
        let mirrored = letters(&painted(&resized_text(-1.0, 1.0)));
        assert!(near(mirrored.left(), 200.0 - plain.right()), "{mirrored:?}");
        assert!(painted(&resized_text(0.0, 1.0)).is_empty());
    }

    #[test]
    fn a_resized_text_is_laid_out_in_few_sizes_and_never_too_big_or_too_small() {
        assert_eq!(text_detail(1.0, 5000.0), 1.0);
        assert_eq!(text_detail(2.0, 16.0), 2.0);
        assert_eq!(text_detail(1.95, 16.0), text_detail(1.99, 16.0));
        assert!(text_detail(100.0, 16.0) * 16.0 <= LARGEST_LETTERS);
        assert!(text_detail(0.01, 16.0) * 16.0 >= SMALLEST_LETTERS);
    }

    #[test]
    fn a_shape_made_bigger_keeps_its_soft_edge_as_thin_as_before() {
        let mut dot = layer(
            Primitive::Ellipse {
                center: Pos2::ZERO,
                radius: Vec2::splat(5.0),
            },
            1.0,
        );
        dot.transform = Some(Transform {
            x_axis: Vec2::new(100.0, 0.0),
            y_axis: Vec2::new(0.0, 100.0),
            pivot: Pos2::ZERO,
        });
        let drawn = painted(&dot);
        let [Shape::Mesh(mesh)] = drawn.as_slice() else {
            panic!("not one mesh: {drawn:?}");
        };
        let reach = mesh.calc_bounds().width() / 2.0;
        assert!((499.0..502.0).contains(&reach), "{reach}");
        assert!(mesh.vertices.len() > 200, "smooth: {}", mesh.vertices.len());
    }
}
