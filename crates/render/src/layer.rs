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

use crate::cut::{self, CutPainter};
use crate::figure::{EdgeStyle, closed_edge};
use crate::stacked::stacked;
use crate::{Cut, Figure, Gradient, GradientStop, Transform, gradient};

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
    /// What a Kinesis's effects do to all of it this frame: [`Motion::NONE`] as drawn.
    pub motion: Motion,
    /// What it is not drawn outside of, however it moves; `None` for all of the window.
    pub cut: Option<Cut>,
}

impl Layer {
    /// How see-through it is drawn: its opacity, and how far it has faded in.
    pub fn shown_opacity(&self) -> f32 {
        self.opacity * self.motion.fade
    }

    /// What there is to be seen of it, however see-through; `None` if it draws nothing.
    fn seen(&self) -> Option<Seen> {
        let own = self.paint.opaque();
        let lines = match &self.primitive {
            Primitive::Figure { figure } if figure.has_lines() => own.clone(),
            _ => None,
        };
        let outline = self.outline.as_ref().and_then(Outline::whole);
        let fill = own.filter(|_| self.filled);
        let body = lines.or(fill);
        let body = body.or_else(|| outline.as_ref().map(|outline| outline.paint.clone()))?;
        Some(Seen { body, outline })
    }

    /// Everything it can touch in the window but for sliding, when it fills `bounds` before its
    /// transform: its shadow too, and as far as it waves and shakes.
    fn reaches(&self, bounds: Rect) -> Rect {
        if !bounds.is_finite() {
            return bounds;
        }
        let corners = [
            bounds.left_top(),
            bounds.right_top(),
            bounds.right_bottom(),
            bounds.left_bottom(),
        ];
        let corners = corners.map(|corner| match self.transform {
            Some(transform) => transform.point(corner),
            None => corner,
        });
        let turned = Rect::from_points(&corners);
        let all = match self.shadow {
            Some(shadow) => turned.union(turned.translate(shadow.offset)),
            None => turned,
        };
        let wave = match &self.primitive {
            Primitive::Text { letters, .. } => letters.wave.map_or(0.0, |wave| wave.height.abs()),
            _ => 0.0,
        };
        all.expand2(self.motion.offset.abs() + Vec2::splat(wave + SOFT_EDGE))
    }
}

/// A shape as the light around it and in it goes by (D89): solid, with an inside though its fill is off, and
/// its outline whole though it is dashed.
struct Seen {
    /// The colour of its inside and its lines: the outline's if it has neither a fill nor lines.
    body: Paint,
    outline: Option<Outline>,
}

/// How far the soft edge of what is drawn may reach past it, in points.
const SOFT_EDGE: f32 = 2.0;

/// What a Kinesis's effects do to a whole layer in one frame (D69): Slide in and Shake, and a
/// shape's Fade in and Wave. A Text's are its [`Letters`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    /// How far it is moved, in window coordinates, after it is turned and placed, so it may go
    /// past the window's edge.
    pub offset: Vec2,
    /// 0 (not there yet) to 1 (wholly faded in), multiplied into its opacity.
    pub fade: f32,
    /// How far it still is from having slid in; `None`: it is in its place.
    pub slide: Option<Slide>,
}

/// A layer on its way in from outside the room it is drawn in, or out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slide {
    pub side: Side,
    /// 1 (just outside the room) to 0 (in its place).
    pub away: f32,
    /// What it slides into: the window, or the part of it that it is drawn in.
    pub room: Rect,
}

/// A side of that room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Slide {
    /// How far a layer whose drawing fills `drawn` in its place is moved.
    fn offset(self, drawn: Rect) -> Vec2 {
        // WHY: a layer that draws nothing has no bounds, and there is nothing to move.
        if !drawn.is_finite() {
            return Vec2::ZERO;
        }
        let room = self.room;
        let outside = match self.side {
            Side::Left => Vec2::new(-(drawn.right() - room.left()).max(0.0), 0.0),
            Side::Right => Vec2::new((room.right() - drawn.left()).max(0.0), 0.0),
            Side::Top => Vec2::new(0.0, -(drawn.bottom() - room.top()).max(0.0)),
            Side::Bottom => Vec2::new(0.0, (room.bottom() - drawn.top()).max(0.0)),
        };
        outside * self.away
    }
}

impl Motion {
    /// Still, and wholly there.
    pub const NONE: Motion = Motion {
        offset: Vec2::ZERO,
        fade: 1.0,
        slide: None,
    };
}

/// How each letter of a Text shows in one frame, as a Kinesis's Typewriter, Fade in and Wave have
/// it (D55, D69). A letter that is not there yet keeps its place, so the others never move. Letters
/// are counted in characters, a line break too.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Letters {
    /// How many letters, from the first, are there whatever is arriving: those of the words before,
    /// which the new ones only add to.
    pub kept: usize,
    /// How the letters after those come in; `None`: they are all there.
    pub arriving: Option<Arriving>,
    /// How they go up and down; `None`: they hold still.
    pub wave: Option<LetterWave>,
    /// How lines too long for their room go by; `None`: every line stays where it is.
    pub scroll: Option<LineScroll>,
}

/// Lines too long for the Text's box, each going by from its right side to its left and round again, and not
/// drawn outside of it. A line that fits stays where it is. The places are along the line, in the coordinates of
/// the Text's anchor, before its transform.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineScroll {
    /// The box's left and right edges.
    pub left: f32,
    pub right: f32,
    /// How far the lines have gone by, all rounds together. At 0 they are just outside, on the right.
    pub distance: f64,
}

impl LineScroll {
    /// Whether a line `width` wide is too long to stay still.
    fn moves(self, width: f32) -> bool {
        width > self.right - self.left
    }

    /// Where the left end of a line `width` wide is now.
    fn line_at(self, width: f32) -> f32 {
        let round = f64::from(self.right - self.left + width);
        self.right - self.distance.rem_euclid(round) as f32
    }
}

/// Letters that come in one after another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arriving {
    /// How far they have come, counted in letters after the kept ones: those before this are there,
    /// or on their way in.
    pub reached: f32,
    /// Over how many letters one goes from see-through to whole; 0 or less: each is there at once.
    pub soft: f32,
}

/// Letters that go up and down one after another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LetterWave {
    /// How far each goes either way, in points.
    pub height: f32,
    /// Where in its wave the first letter is, in radians. Each next one is a little behind it.
    pub phase: f32,
}

/// How far behind the letter before it each letter waves, in radians, as in the mockup.
const WAVE_LAG: f32 = 0.55;

impl Letters {
    fn is_plain(&self) -> bool {
        self.arriving.is_none() && self.wave.is_none() && self.scroll.is_none()
    }

    /// How much of the letter at `index` shows: 0 (none) to 1.
    pub fn alpha(&self, index: usize) -> f32 {
        let (Some(arriving), Some(after)) = (self.arriving, index.checked_sub(self.kept)) else {
            return 1.0;
        };
        let after = after as f32;
        if arriving.soft <= 0.0 {
            return if after < arriving.reached { 1.0 } else { 0.0 };
        }
        ((arriving.reached - after) / arriving.soft).clamp(0.0, 1.0)
    }

    /// How far the letter at `index` is moved down, in points; up below 0.
    pub fn drop(&self, index: usize) -> f32 {
        self.wave.map_or(0.0, |wave| {
            (wave.phase - WAVE_LAG * index as f32).sin() * wave.height
        })
    }
}

/// A line `thickness` points wide along the edge of a shape: on it, inside it or outside it, whole,
/// dashed or dotted.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    pub thickness: f32,
    pub paint: Paint,
    pub align: OutlineAlign,
    pub style: OutlineStyle,
    /// The gap between two dashes or two dots, in points.
    pub spacing: f32,
}

/// Where an outline lies on the edge of a shape.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OutlineAlign {
    /// Wholly inside the edge.
    Inside,
    /// Half inside and half outside.
    #[default]
    Centre,
    /// Wholly outside the edge.
    Outside,
}

/// How an outline is drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OutlineStyle {
    /// One whole line.
    #[default]
    Solid,
    /// Dashes three times as long as the line is thick, as in the mockup.
    Dashed,
    /// Round dots as wide as the line is thick.
    Dotted,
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
        /// How each letter shows: [`Letters::default`] shows them all, still.
        letters: Letters,
        /// The widest a line gets before its words wrap onto the next; infinite never wraps.
        wrap: f32,
        /// Whether each letter is turned back a quarter against its line, so that they stand upright under each
        /// other once the transform turns the line to run down (D107).
        stacked: bool,
    },
    /// Any other native shape ([`Form`](crate::Form)): its areas filled, outlined or both, its
    /// lines at their own thickness.
    Figure { figure: Figure },
}

/// A layer's colour: one colour, or a gradient over what is drawn (D70) or over the window (D103).
#[derive(Debug, Clone, PartialEq)]
pub enum Paint {
    Solid(Color32),
    Gradient(Gradient),
}

/// Which parts of a layer to draw. The light of a glow is not drawn here, but what it goes by is.
///
/// Only [`Part::Whole`] stops at the layer's [`Cut`]. The others are what the light and the blur of a Glia are worked
/// out from, and cut before that they would shine along the cut: whoever draws those cuts them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// All of it, its shadow first.
    Whole,
    Shadow,
    /// All but its shadow.
    Drawing,
    /// All that its edge goes around, solid and in its own colours: what light around it shines from. Its
    /// opacity and its fill's alpha change nothing, nor whether it is filled, as long as something of it is
    /// seen. A letter still arriving is as see-through as it is drawn.
    Silhouette,
    /// Its inside in white, with its outline over it in black, both as solid as in [`Part::Silhouette`]: where
    /// light in it goes. Nothing for what has no inside, such as a Line.
    Inside,
}

/// Draws all of `layer`, as [`paint_part`] does.
pub fn paint(painter: &Painter, layer: &Layer, face_of: &dyn Fn(&TextFont) -> Face) -> bool {
    paint_part(painter, layer, Part::Whole, face_of)
}

/// Draws `part` of `layer` with `painter`. `face_of` says which face draws a Text's font
/// in the painter's fonts. Returns whether a line of it is too long for its room and goes by
/// ([`LineScroll`]), which only laying it out can tell.
pub fn paint_part(
    painter: &Painter,
    layer: &Layer,
    part: Part,
    face_of: &dyn Fn(&TextFont) -> Face,
) -> bool {
    if layer.transform.is_some_and(Transform::is_flat) || layer.shown_opacity() <= 0.0 {
        return false;
    }
    let cut = layer.cut.as_ref().filter(|_| part == Part::Whole);
    let Some(painter) = CutPainter::new(painter, cut) else {
        return false;
    };
    if let Primitive::Text { .. } = &layer.primitive {
        return paint_text(&painter, layer, part, face_of);
    }
    paint_shape(&painter, layer, part);
    false
}

/// Draws `part` of any `layer` but a Text.
fn paint_shape(painter: &CutPainter, layer: &Layer, part: Part) {
    let detail = layer.transform.map_or(1.0, Transform::detail);
    let slid = (layer.motion.slide).map_or(Vec2::ZERO, |slide| {
        slide.offset(layer.reaches(shape_bounds(layer, detail)))
    });
    let offset = layer.motion.offset + slid;
    if matches!(part, Part::Silhouette | Part::Inside) {
        paint_seen(painter, layer, part, offset);
        return;
    }
    if let Some(shadow) = layer.shadow.filter(|_| part != Part::Drawing) {
        let color = faded(shadow.color, layer.shown_opacity());
        let mut shapes = body(&layer.primitive, layer.filled, color, detail);
        if let Some(outline) = &layer.outline {
            shapes.extend(edge(&layer.primitive, outline, color, detail));
        }
        let mut behind = tessellate(&painter.painter, shapes, detail);
        if let Some(transform) = layer.transform {
            transform.apply(&mut behind);
        }
        // WHY: moved last, so the shadow falls the same way however its shape is turned.
        behind.translate(shadow.offset + offset);
        painter.add(Shape::mesh(behind));
    }
    if part == Part::Shadow {
        return;
    }
    let place = Place::of(layer, offset);
    paint_shapes(painter, &place, &layer.paint, |color| {
        body(&layer.primitive, layer.filled, color, detail)
    });
    if let Some(outline) = &layer.outline {
        paint_shapes(painter, &place, &outline.paint, |color| {
            edge(&layer.primitive, outline, color, detail)
        });
    }
}

/// Draws [`Part::Silhouette`] or [`Part::Inside`] of any `layer` but a Text, moved by `offset`.
fn paint_seen(painter: &CutPainter, layer: &Layer, part: Part, offset: Vec2) {
    let Some(seen) = layer.seen() else {
        return;
    };
    let primitive = &layer.primitive;
    let detail = layer.transform.map_or(1.0, Transform::detail);
    let place = Place {
        opacity: 1.0,
        ..Place::of(layer, offset)
    };
    if part == Part::Silhouette {
        paint_shapes(painter, &place, &seen.body, |color| {
            let mut shapes = inside(primitive, color, detail);
            shapes.extend(whole_lines(primitive, color));
            shapes
        });
        if let Some(outline) = &seen.outline {
            paint_shapes(painter, &place, &outline.paint, |color| {
                edge(primitive, outline, color, detail)
            });
        }
        return;
    }
    if inside(primitive, Color32::WHITE, detail).is_empty() {
        return;
    }
    paint_shapes(painter, &place, &Paint::Solid(Color32::WHITE), |color| {
        inside(primitive, color, detail)
    });
    paint_shapes(painter, &place, &Paint::Solid(Color32::BLACK), |color| {
        let mut shapes = whole_lines(primitive, color);
        if let Some(outline) = &seen.outline {
            shapes.extend(edge(primitive, outline, color, detail));
        }
        shapes
    });
}

/// What a `layer` that is not a Text fills, before its transform and without its shadow.
fn shape_bounds(layer: &Layer, detail: f32) -> Rect {
    let color = Color32::WHITE;
    let mut shapes = body(&layer.primitive, layer.filled, color, detail);
    if let Some(outline) = &layer.outline {
        shapes.extend(edge(&layer.primitive, outline, color, detail));
    }
    let bounds = shapes.iter().map(Shape::visual_bounding_rect);
    bounds.fold(Rect::NOTHING, Rect::union)
}

/// Draws `part` of `layer`'s Text; nothing for any other primitive. Returns whether a line of
/// it goes by.
fn paint_text(
    painter: &CutPainter,
    layer: &Layer,
    part: Part,
    face_of: &dyn Fn(&TextFont) -> Face,
) -> bool {
    let Primitive::Text {
        anchor,
        alignment,
        content,
        size,
        font,
        letters,
        wrap,
        stacked: is_stacked,
    } = &layer.primitive
    else {
        return false;
    };
    // WHY: egui cannot lay out text at size 0 or below; such a Text draws nothing.
    if *size <= 0.0 {
        return false;
    }
    let face = face_of(font);
    let detail = (layer.transform).map_or(1.0, |transform| text_detail(transform.detail(), *size));
    let words = Words {
        content,
        size: *size * detail,
        face: &face,
        halign: alignment.x(),
        wrap: *wrap * detail,
        is_stacked: *is_stacked,
    };
    let paint = match part {
        // WHY: a letter is a shape with a fill and nothing else, so its inside is all of it (D92).
        Part::Inside => layer.paint.opaque().map(|_| Paint::Solid(Color32::WHITE)),
        Part::Silhouette => layer.paint.opaque(),
        Part::Whole | Part::Shadow | Part::Drawing => Some(layer.paint.clone()),
    };
    let Some(paint) = paint else {
        return false;
    };
    let opacity = match part {
        Part::Inside | Part::Silhouette => 1.0,
        Part::Whole | Part::Shadow | Part::Drawing => layer.shown_opacity(),
    };
    let color = faded(paint.shape_color(), opacity);
    let mut at = Placed {
        anchor: *anchor,
        alignment: *alignment,
        transform: layer.transform,
        detail,
        offset: Vec2::ZERO,
        bold: (face.fake_bold).then(|| match is_stacked {
            true => Vec2::new(0.0, -bold_offset(*size)),
            false => Vec2::new(bold_offset(*size), 0.0),
        }),
        scroll: letters.scroll,
    };
    let corner_of = |galley: &Galley| at.corner(galley);
    let laid_out = |color, over_words: Option<&Gradient>| {
        let galley = words.laid_out(&painter.painter, color);
        if letters.is_plain() && over_words.is_none() {
            return (galley, None);
        }
        let mut lettered = lettered(&galley, letters, detail);
        let corner = corner_of(&galley).x;
        let longest = (letters.scroll)
            .and_then(|scroll| scroll_lines(&mut lettered, scroll, (corner, detail)));
        if let Some(gradient) = over_words {
            gradient::apply_to_words(&mut lettered, &galley, gradient);
        }
        (Arc::new(lettered), longest)
    };
    let gradient = match &paint {
        Paint::Gradient(gradient) => Some(gradient),
        Paint::Solid(_) => None,
    };
    // WHY: a gradient over the window colours the letters where they end up, so only once they are placed.
    let over_window = gradient.and_then(|gradient| Some((gradient, gradient.over?)));
    let over_words = gradient.filter(|gradient| gradient.over.is_none());
    let (galley, longest) = laid_out(color, over_words);
    let slid = (layer.motion.slide).map_or(Vec2::ZERO, |slide| {
        let mut drawn = at.bounds(&galley);
        if let (Some(longest), Some(scroll)) = (longest, letters.scroll) {
            // WHY: wherever a line going by is now, so sliding does not jump as it goes.
            drawn.min.x = drawn.min.x.min(scroll.left - longest);
            drawn.max.x = drawn.max.x.max(scroll.right + longest);
        }
        slide.offset(layer.reaches(drawn))
    });
    let offset = layer.motion.offset + slid;
    let shadow = (layer.shadow).filter(|_| matches!(part, Part::Whole | Part::Shadow));
    let shadow = shadow.map(|shadow| {
        let color = faded(shadow.color, layer.shown_opacity());
        (shadow.offset + offset, laid_out(color, None).0)
    });
    if let Some((offset, galley)) = shadow {
        at.offset = offset;
        at.paint(painter, &galley, None);
    }
    if part != Part::Shadow {
        at.offset = offset;
        at.paint(painter, &galley, over_window);
    }
    longest.is_some()
}

/// How the shapes of a layer are put in the window.
struct Place {
    opacity: f32,
    transform: Option<Transform>,
    /// How far they are moved after that.
    offset: Vec2,
}

impl Place {
    /// Where and how see-through `layer` is, moved by `offset`.
    fn of(layer: &Layer, offset: Vec2) -> Place {
        Place {
            opacity: layer.shown_opacity(),
            transform: layer.transform,
            offset,
        }
    }
}

/// Paints what `shapes` makes of one colour in `paint`, at `place`.
fn paint_shapes(
    painter: &CutPainter,
    place: &Place,
    paint: &Paint,
    shapes: impl Fn(Color32) -> Vec<Shape>,
) {
    let mut drawn = shapes(faded(paint.shape_color(), place.opacity));
    if drawn.is_empty() {
        return;
    }
    let offset = place.offset;
    let detail = place.transform.map_or(1.0, Transform::detail);
    let mut mesh = match (paint, place.transform) {
        (Paint::Solid(_), None) if !painter.is_turned() => {
            for shape in &mut drawn {
                shape.translate(offset);
            }
            painter.painter.extend(drawn);
            return;
        }
        (Paint::Solid(_), _) => tessellate(&painter.painter, drawn, detail),
        (Paint::Gradient(gradient), transform) => {
            let in_window =
                |point| transform.map_or(point, |transform| transform.point(point)) + offset;
            gradient::apply(
                &tessellate(&painter.painter, drawn, detail),
                gradient,
                in_window,
            )
        }
    };
    // WHY: turned after it is coloured, so a gradient over the shape turns with it.
    if let Some(transform) = place.transform {
        transform.apply(&mut mesh);
    }
    mesh.translate(offset);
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
    size: f32,
    face: &'a Face,
    /// Where each line sits in the block: lines of a centred Text are centred on each other.
    halign: Align,
    wrap: f32,
    is_stacked: bool,
}

impl Words<'_> {
    /// The words in `color`, in lines.
    fn laid_out(&self, painter: &Painter, color: Color32) -> Arc<Galley> {
        if !self.is_stacked {
            return painter.layout_job(self.job(color));
        }
        let beside = Words {
            halign: Align::LEFT,
            wrap: f32::INFINITY,
            ..*self
        };
        let beside = painter.layout_job(beside.job(color));
        Arc::new(stacked(&beside, self.halign, self.wrap))
    }

    /// The words in `color`.
    fn job(&self, color: Color32) -> LayoutJob {
        let format = TextFormat {
            font_id: FontId::new(self.size, self.face.family.clone()),
            color,
            italics: self.face.fake_italic,
            ..TextFormat::default()
        };
        let mut job = LayoutJob {
            halign: self.halign,
            ..LayoutJob::default()
        };
        job.wrap.max_width = self.wrap;
        job.append(self.content, 0.0, format);
        job
    }
}

/// `galley`, laid out `detail` times as big as it is drawn, with each letter as `letters` has it:
/// see-through as far as it has not arrived, and moved by its wave. Every letter keeps its place in
/// the line.
fn lettered(galley: &Galley, letters: &Letters, detail: f32) -> Galley {
    let mut lettered = galley.clone();
    lettered.mesh_bounds = Rect::NOTHING;
    let mut index = 0;
    for row in &mut lettered.rows {
        let corner = row.pos.to_vec2();
        let ends_line = row.ends_with_newline;
        let row = Arc::make_mut(&mut row.row);
        let visuals = &mut row.visuals;
        for glyph in &row.glyphs {
            let alpha = letters.alpha(index);
            let down = letters.drop(index) * detail;
            index += 1;
            // WHY: a glyph with nothing to draw, a space, has no vertices.
            if glyph.uv_rect.is_nothing() {
                continue;
            }
            let first = glyph.first_vertex as usize;
            let Some(corners) = visuals.mesh.vertices.get_mut(first..first + 4) else {
                continue;
            };
            for vertex in corners {
                vertex.color = vertex.color.gamma_multiply(alpha);
                vertex.pos.y += down;
            }
        }
        // WHY: a line break is a character too, but no glyph.
        index += usize::from(ends_line);
        visuals.mesh_bounds = Rect::NOTHING;
        for vertex in &visuals.mesh.vertices {
            visuals.mesh_bounds.extend_with(vertex.pos);
        }
        lettered.mesh_bounds |= visuals.mesh_bounds.translate(corner);
    }
    lettered
}

/// Moves each line of `galley` too long for its room to where `scroll` has it now, and gives the
/// width of the longest of them; `None` if every line fits. The galley's left edge is at `corner`,
/// and it is laid out `detail` times as big as it is drawn.
fn scroll_lines(
    galley: &mut Galley,
    scroll: LineScroll,
    (corner, detail): (f32, f32),
) -> Option<f32> {
    let mut longest: Option<f32> = None;
    galley.mesh_bounds = Rect::NOTHING;
    for row in &mut galley.rows {
        let line = row.rect();
        let width = line.width() / detail;
        if scroll.moves(width) {
            let left = corner + line.left() / detail;
            row.pos.x += (scroll.line_at(width) - left) * detail;
            longest = Some(longest.map_or(width, |longest| longest.max(width)));
        }
        let drawn = row.row.visuals.mesh_bounds;
        galley.mesh_bounds |= drawn.translate(row.pos.to_vec2());
    }
    longest
}

/// Where a Text's laid-out words go: at `anchor` by `alignment`, transformed, moved by `offset`,
/// and drawn again `bold` further when bold is faked: to the right of the letters.
struct Placed {
    anchor: Pos2,
    alignment: Align2,
    transform: Option<Transform>,
    /// How many times bigger than they are drawn the words are laid out, before the transform.
    detail: f32,
    offset: Vec2,
    bold: Option<Vec2>,
    /// What the lines that go by are cut at.
    scroll: Option<LineScroll>,
}

impl Placed {
    /// Paints `galley`, in the gradient that lies over a box of the window if there is one.
    fn paint(
        &self,
        painter: &CutPainter,
        galley: &Arc<Galley>,
        over_window: Option<(&Gradient, Rect)>,
    ) {
        for nudge in std::iter::once(Vec2::ZERO).chain(self.bold) {
            let corner = self.corner(galley) + nudge;
            let mut galley = Arc::clone(galley);
            if let Some(gradient) = over_window {
                gradient::apply_to_words_in_window(Arc::make_mut(&mut galley), gradient, |point| {
                    self.in_window(corner, point)
                });
            }
            // WHY: last, as a gradient finds an emoji by its place among the letters, which a cut adds to.
            if let Some(scroll) = self.scroll {
                self.cut_lines(Arc::make_mut(&mut galley), scroll, corner);
            }
            painter.add(self.words(corner, &galley));
        }
    }

    /// Takes off what of the lines going by in `galley`, with its corner at `corner`, is outside of their box.
    fn cut_lines(&self, galley: &mut Galley, scroll: LineScroll, corner: Pos2) {
        let side = |x: f32| (x - corner.x) * self.detail;
        galley.mesh_bounds = Rect::NOTHING;
        for row in &mut galley.rows {
            if scroll.moves(row.rect().width() / self.detail) {
                cut::cut_row(row, side(scroll.left)..=side(scroll.right));
            }
            let drawn = row.visuals.mesh_bounds;
            galley.mesh_bounds |= drawn.translate(row.pos.to_vec2());
        }
    }

    /// Where `point` of a galley with its corner at `corner` before the transform is drawn.
    fn in_window(&self, corner: Pos2, point: Pos2) -> Pos2 {
        let at = corner + point.to_vec2() / self.detail;
        self.transform.map_or(at, |transform| transform.point(at)) + self.offset
    }

    /// Where the point 0, 0 of `galley` goes before the transform.
    fn corner(&self, galley: &Galley) -> Pos2 {
        // WHY: aligned lines are laid out around x = 0 (centred) or left of it (right), so the
        // galley's own corner is taken off where its box goes.
        let size = galley.size() / self.detail;
        self.alignment.anchor_size(self.anchor, size).min - galley.rect.min.to_vec2() / self.detail
    }

    /// What the words of `galley` fill, before the transform.
    fn bounds(&self, galley: &Galley) -> Rect {
        let corner = self.corner(galley);
        let place = |point: Pos2| corner + point.to_vec2() / self.detail;
        let words = galley.rect.union(galley.mesh_bounds);
        let bounds = Rect::from_min_max(place(words.min), place(words.max));
        bounds.union(bounds.translate(self.bold.unwrap_or(Vec2::ZERO)))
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
        let moved = Arc::new(moved_letters(galley, |point| self.in_window(corner, point)));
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
    /// The colour its shapes and words are made in: a gradient's in white, which the stops then colour.
    fn shape_color(&self) -> Color32 {
        match self {
            Paint::Solid(color) => *color,
            Paint::Gradient(_) => Color32::WHITE,
        }
    }

    /// The same colours, none of them see-through; `None` if nothing of them is seen.
    fn opaque(&self) -> Option<Paint> {
        let solid = |color: Color32| {
            let [r, g, b, a] = color.to_srgba_unmultiplied();
            (a > 0).then(|| Color32::from_rgb(r, g, b))
        };
        let gradient = match self {
            Paint::Solid(color) => return solid(*color).map(Paint::Solid),
            Paint::Gradient(gradient) => gradient,
        };
        // WHY: a stop that is not seen has no colour left, so it takes that of the one before it, or the
        // first there is.
        let mut last = gradient.stops.iter().find_map(|stop| solid(stop.color))?;
        let stops = gradient.stops.iter().map(|stop| {
            last = solid(stop.color).unwrap_or(last);
            GradientStop {
                color: last,
                ..*stop
            }
        });
        Some(Paint::Gradient(Gradient {
            stops: stops.collect(),
            spread: gradient.spread,
            over: gradient.over,
        }))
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

/// The shapes that fill what `primitive`'s edge goes around, filled or not; none for a Text.
fn inside(primitive: &Primitive, color: Color32, detail: f32) -> Vec<Shape> {
    match primitive {
        Primitive::Figure { figure } => figure.inside(color, detail),
        _ => body(primitive, true, color, detail),
    }
}

/// The shapes that draw `primitive`'s own lines, those that close whole.
fn whole_lines(primitive: &Primitive, color: Color32) -> Vec<Shape> {
    match primitive {
        Primitive::Figure { figure } => figure.whole_lines(color),
        _ => Vec::new(),
    }
}

/// The shapes that draw the edge of `primitive`'s areas in `outline`'s place and style, `detail`
/// times as big as it is here.
fn edge(primitive: &Primitive, outline: &Outline, color: Color32, detail: f32) -> Vec<Shape> {
    let stroke = Stroke::new(outline.thickness.max(0.0), color);
    let (out, style) = (outline.outward(), outline.edge_style());
    let mut shapes = Vec::new();
    match primitive {
        Primitive::Ellipse { center, radius } => {
            let middle = *radius + Vec2::splat(out);
            match style {
                EdgeStyle::Solid => {
                    // WHY: egui strokes an ellipse wholly outside the radius it is given, so it
                    // is given the inner edge of the line.
                    let inner = (middle - Vec2::splat(stroke.width / 2.0)).max(Vec2::ZERO);
                    shapes.push(Shape::ellipse_stroke(*center, inner, stroke));
                }
                _ => {
                    let points = ellipse_points(*center, middle.max(Vec2::ZERO), detail);
                    closed_edge(points, style, stroke, &mut shapes);
                }
            }
        }
        Primitive::Rectangle {
            rect,
            corner_radius,
        } => {
            // WHY: the edge's middle stays on the rectangle as it always was, so an outline
            // made before is drawn exactly as before.
            if out == 0.0 && style == EdgeStyle::Solid {
                let corners = corners(*rect, *corner_radius);
                shapes.push(Shape::rect_stroke(
                    *rect,
                    corners,
                    stroke,
                    StrokeKind::Middle,
                ));
                return shapes;
            }
            let (rect, radius) = moved_rectangle(*rect, *corner_radius, out);
            match style {
                EdgeStyle::Solid => {
                    let corners = CornerRadius::from(radius);
                    shapes.push(Shape::rect_stroke(
                        rect,
                        corners,
                        stroke,
                        StrokeKind::Middle,
                    ));
                }
                _ => closed_edge(
                    rectangle_points(rect, radius, detail),
                    style,
                    stroke,
                    &mut shapes,
                ),
            }
        }
        Primitive::Figure { figure } => {
            for contour in figure.edge_contours(out) {
                closed_edge(contour, style, stroke, &mut shapes);
            }
        }
        Primitive::Text { .. } => {}
    }
    shapes
}

impl Outline {
    /// The same line without gaps and not see-through; `None` if nothing of it is seen.
    fn whole(&self) -> Option<Outline> {
        let paint = self.paint.opaque().filter(|_| self.thickness > 0.0)?;
        Some(Outline {
            paint,
            style: OutlineStyle::Solid,
            ..*self
        })
    }

    /// How far the middle of the line lies outside the edge; inside it when negative.
    fn outward(&self) -> f32 {
        let half = self.thickness.max(0.0) / 2.0;
        match self.align {
            OutlineAlign::Inside => -half,
            OutlineAlign::Centre => 0.0,
            OutlineAlign::Outside => half,
        }
    }

    fn edge_style(&self) -> EdgeStyle {
        let (thickness, gap) = (self.thickness.max(0.0), self.spacing.max(0.0));
        match self.style {
            OutlineStyle::Solid => EdgeStyle::Solid,
            OutlineStyle::Dashed => EdgeStyle::Dashed {
                dash: 3.0 * thickness,
                gap,
            },
            OutlineStyle::Dotted => EdgeStyle::Dotted {
                // WHY: from the middle of one dot to the next, so `gap` is left between them.
                every: gap + thickness,
            },
        }
    }
}

/// The most points an ellipse's or a rounded corner's edge is cut into.
const MOST_CURVE_POINTS: f32 = 1024.0;

/// The edge of an ellipse as points, clockwise from its right, about 2 points apart as drawn.
fn ellipse_points(center: Pos2, radius: Vec2, detail: f32) -> Vec<Pos2> {
    let (a, b) = (radius.x, radius.y);
    // WHY: Ramanujan's length of an ellipse, close enough to space the points.
    let length = std::f32::consts::PI * (3.0 * (a + b) - ((3.0 * a + b) * (a + 3.0 * b)).sqrt());
    let count = (length * detail / 2.0).ceil();
    let count = if count.is_finite() {
        count.clamp(16.0, MOST_CURVE_POINTS)
    } else {
        16.0
    };
    // WHY: the cast cannot lose anything: a whole number from 16 to 1024.
    let count = count as usize;
    (0..count)
        .map(|i| {
            let angle = std::f32::consts::TAU * i as f32 / count as f32;
            center + Vec2::new(a * angle.cos(), b * angle.sin())
        })
        .collect()
}

/// `rect` and its corners' radius with its edge moved `out` points outward, or inward when
/// negative. A sharp corner stays sharp. One moved inward past its middle is a line or a point.
fn moved_rectangle(rect: Rect, corner_radius: f32, out: f32) -> (Rect, f32) {
    let shortest = rect.size().min_elem().max(0.0);
    let radius = corner_radius.clamp(0.0, shortest / 2.0);
    let moved = rect.expand(out);
    let moved = Rect::from_center_size(moved.center(), moved.size().max(Vec2::ZERO));
    let radius = if radius > 0.0 { radius + out } else { 0.0 };
    let radius = radius.clamp(0.0, moved.size().min_elem() / 2.0);
    (moved, radius)
}

/// The edge of `rect` with corners `radius` round as points, clockwise from the top left.
fn rectangle_points(rect: Rect, radius: f32, detail: f32) -> Vec<Pos2> {
    use std::f32::consts::FRAC_PI_2;
    let steps = (radius * detail).ceil();
    let steps = if steps.is_finite() {
        steps.clamp(1.0, MOST_CURVE_POINTS / 4.0)
    } else {
        1.0
    };
    // WHY: the cast cannot lose anything: a whole number from 1 to 256.
    let steps = steps as usize;
    let centers = [
        (
            Pos2::new(rect.max.x - radius, rect.min.y + radius),
            -FRAC_PI_2,
        ),
        (Pos2::new(rect.max.x - radius, rect.max.y - radius), 0.0),
        (
            Pos2::new(rect.min.x + radius, rect.max.y - radius),
            FRAC_PI_2,
        ),
        (
            Pos2::new(rect.min.x + radius, rect.min.y + radius),
            2.0 * FRAC_PI_2,
        ),
    ];
    let mut points = vec![Pos2::new(rect.min.x + radius, rect.min.y)];
    for (center, from) in centers {
        for step in 0..=steps {
            let angle = from + FRAC_PI_2 * step as f32 / steps as f32;
            points.push(center + radius * Vec2::new(angle.cos(), angle.sin()));
        }
    }
    points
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
    use crate::Spread;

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
            motion: Motion::NONE,
            cut: None,
        }
    }

    /// What `layer`, without its outline, draws with a solid colour.
    fn drawn(layer: &Layer) -> Vec<Shape> {
        let color = faded(layer.paint.shape_color(), layer.opacity);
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
            align: OutlineAlign::Centre,
            style: OutlineStyle::Solid,
            spacing: 4.0,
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

    fn outline(align: OutlineAlign, style: OutlineStyle) -> Outline {
        Outline {
            thickness: 4.0,
            paint: Paint::Solid(Color32::RED),
            align,
            style,
            spacing: 6.0,
        }
    }

    fn disc(radius: f32) -> Primitive {
        Primitive::Ellipse {
            center: Pos2::ZERO,
            radius: Vec2::splat(radius),
        }
    }

    fn star() -> Primitive {
        let form = crate::Form::Star {
            points: 5,
            outer_radius: 40.0,
            inner_radius: 16.0,
            start_angle: 270.0,
        };
        Primitive::Figure {
            figure: form.figure(Pos2::ZERO),
        }
    }

    /// How far the middle of each line the shapes draw lies from the centre, nearest and farthest.
    fn reach(shapes: &[Shape]) -> (f32, f32) {
        let points: Vec<Pos2> = shapes
            .iter()
            .flat_map(|shape| match shape {
                Shape::Path(path) => path.points.clone(),
                Shape::LineSegment { points, .. } => points.to_vec(),
                Shape::Circle(circle) => vec![circle.center],
                other => panic!("not a line or a dot: {other:?}"),
            })
            .collect();
        let distances = points.iter().map(|point| point.to_vec2().length());
        distances.fold((f32::INFINITY, 0.0), |(near, far), d| {
            (near.min(d), far.max(d))
        })
    }

    #[test]
    fn an_outline_lies_on_inside_or_outside_the_edge_of_a_circle() {
        // WHY: egui strokes outside the radius it is given: Inside covers 16 to 20, Centre 18 to
        // 22 and Outside 20 to 24, which is how every circle's outline was drawn before Refactor 7a.
        for (align, expected) in [
            (OutlineAlign::Inside, 16.0),
            (OutlineAlign::Centre, 18.0),
            (OutlineAlign::Outside, 20.0),
        ] {
            let shapes = edge(
                &disc(20.0),
                &outline(align, OutlineStyle::Solid),
                GREEN,
                1.0,
            );
            let [Shape::Ellipse(ellipse)] = shapes.as_slice() else {
                panic!("not one ellipse: {shapes:?}");
            };
            assert_eq!(ellipse.radius, Vec2::splat(expected), "{align:?}");
            assert_eq!(ellipse.stroke, Stroke::new(4.0, GREEN));
        }
        let gone = edge(
            &disc(1.0),
            &outline(OutlineAlign::Inside, OutlineStyle::Solid),
            GREEN,
            1.0,
        );
        let [Shape::Ellipse(ellipse)] = gone.as_slice() else {
            panic!("not one ellipse: {gone:?}");
        };
        assert_eq!(
            ellipse.radius,
            Vec2::ZERO,
            "a circle smaller than its outline"
        );
    }

    #[test]
    fn a_rectangles_outline_inside_or_outside_keeps_its_corners_round_or_sharp() {
        let square = |corner_radius| Primitive::Rectangle {
            rect: Rect::from_center_size(Pos2::ZERO, Vec2::splat(40.0)),
            corner_radius,
        };
        let drawn = |corner_radius, align| {
            let shapes = edge(
                &square(corner_radius),
                &outline(align, OutlineStyle::Solid),
                GREEN,
                1.0,
            );
            let [Shape::Rect(rect)] = shapes.as_slice() else {
                panic!("not one rectangle: {shapes:?}");
            };
            (rect.rect.width(), rect.corner_radius, rect.stroke_kind)
        };
        assert_eq!(
            drawn(6.0, OutlineAlign::Centre),
            (40.0, CornerRadius::same(6), StrokeKind::Middle)
        );
        assert_eq!(
            drawn(6.0, OutlineAlign::Inside),
            (36.0, CornerRadius::same(4), StrokeKind::Middle)
        );
        assert_eq!(
            drawn(6.0, OutlineAlign::Outside),
            (44.0, CornerRadius::same(8), StrokeKind::Middle)
        );
        assert_eq!(
            drawn(0.0, OutlineAlign::Outside),
            (44.0, CornerRadius::ZERO, StrokeKind::Middle)
        );
    }

    #[test]
    fn a_stars_outline_moves_inside_or_outside_its_edge_and_its_points() {
        let points = |align| {
            reach(&edge(
                &star(),
                &outline(align, OutlineStyle::Solid),
                GREEN,
                1.0,
            ))
        };
        let (inner, outer) = points(OutlineAlign::Centre);
        assert!((inner - 16.0).abs() < 0.01 && (outer - 40.0).abs() < 0.01);
        let (inside_inner, inside_outer) = points(OutlineAlign::Inside);
        let (outside_inner, outside_outer) = points(OutlineAlign::Outside);
        assert!(inside_outer < outer && outside_outer > outer, "the points");
        assert!(
            inside_inner < inner && outside_inner > inner,
            "the corners between them"
        );
        // WHY: a point of this star is sharp, so the line's middle moves well over half the
        // thickness there to keep the line its width, but never more than four times that.
        let moved = outer - inside_outer;
        assert!(moved > 2.0 * 2.5 && moved <= 2.0 * 4.0, "{moved}");
    }

    /// The lines a dashed outline is drawn with, and the dots of a dotted one.
    fn pieces(primitive: &Primitive, style: OutlineStyle) -> (usize, usize) {
        let shapes = edge(primitive, &outline(OutlineAlign::Centre, style), GREEN, 1.0);
        let lines = shapes
            .iter()
            .filter(|shape| matches!(shape, Shape::Path(_) | Shape::LineSegment { .. }))
            .count();
        let dots = shapes
            .iter()
            .filter(|shape| matches!(shape, Shape::Circle(circle) if circle.radius == 2.0))
            .count();
        assert_eq!(lines + dots, shapes.len(), "{shapes:?}");
        (lines, dots)
    }

    #[test]
    fn a_dashed_outline_has_dashes_three_times_as_long_as_it_is_thick_and_spacing_between() {
        // WHY: around a circle of radius 20 there is room for 125.7 / (12 + 6) dashes.
        let (dashes, dots) = pieces(&disc(20.0), OutlineStyle::Dashed);
        assert_eq!((dashes, dots), (7, 0));
        let (dashes, _) = pieces(&star(), OutlineStyle::Dashed);
        let around: f32 = {
            let contour = &edge_points(&star())[0];
            let count = contour.len();
            (0..count)
                .map(|i| contour[i].distance(contour[(i + 1) % count]))
                .sum()
        };
        assert_eq!(dashes, (around / 18.0).ceil() as usize);
    }

    fn edge_points(primitive: &Primitive) -> Vec<Vec<Pos2>> {
        let Primitive::Figure { figure } = primitive else {
            panic!("not a figure");
        };
        figure.edge_contours(0.0)
    }

    #[test]
    fn a_dotted_outline_has_round_dots_as_wide_as_it_is_thick_and_spacing_between() {
        // WHY: from the middle of one dot to the next is 4 + 6, so 125.7 takes 13, the last one
        // closer to the first; round a square of 160 they meet exactly, and the first is not drawn twice.
        let (lines, dots) = pieces(&disc(20.0), OutlineStyle::Dotted);
        assert_eq!((lines, dots), (0, 13));
        let square = Primitive::Rectangle {
            rect: Rect::from_center_size(Pos2::ZERO, Vec2::splat(40.0)),
            corner_radius: 0.0,
        };
        assert_eq!(pieces(&square, OutlineStyle::Dotted), (0, 16));
    }

    #[test]
    fn a_line_has_no_outline_whatever_its_style_and_keeps_its_own_dashes() {
        let line = crate::Form::Line {
            start: Pos2::new(-30.0, 0.0),
            end: Pos2::new(30.0, 0.0),
            thickness: 2.0,
            bend: 0.0,
            caps: crate::Caps::Round,
            dashes: Some(crate::Dashes {
                dash: 6.0,
                gap: 4.0,
            }),
        };
        let line = Primitive::Figure {
            figure: line.figure(Pos2::ZERO),
        };
        for align in [
            OutlineAlign::Inside,
            OutlineAlign::Centre,
            OutlineAlign::Outside,
        ] {
            for style in [
                OutlineStyle::Solid,
                OutlineStyle::Dashed,
                OutlineStyle::Dotted,
            ] {
                assert!(edge(&line, &outline(align, style), GREEN, 1.0).is_empty());
            }
        }
        let dashes = body(&line, true, GREEN, 1.0);
        assert!(dashes.len() > 1, "its own dashes: {dashes:?}");
    }

    #[test]
    fn dashes_too_small_to_see_are_drawn_as_a_whole_line() {
        let mut fine = outline(OutlineAlign::Centre, OutlineStyle::Dotted);
        (fine.thickness, fine.spacing) = (0.2, 0.2);
        let shapes = edge(&star(), &fine, GREEN, 1.0);
        let [Shape::Path(path)] = shapes.as_slice() else {
            panic!("not one line: {shapes:?}");
        };
        assert!(path.closed);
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

    /// A drawn glyph: its character, its alpha and the top left corner of its box.
    type Glyphs = Vec<(char, u8, Pos2)>;

    /// `content` laid out in the bundled font, as a Text draws it, and again with `letters`.
    fn letters_of(content: &str, letters: Letters, wrap: f32) -> (Glyphs, Glyphs) {
        let context = eframe::egui::Context::default();
        let face = Face::bundled(&TextFont::default());
        let words = Words {
            content,
            size: 16.0,
            face: &face,
            halign: Align::LEFT,
            wrap,
            is_stacked: false,
        };
        let mut galley = None;
        let mut output = context.run_ui(eframe::egui::RawInput::default(), |ui| {
            galley = Some(ui.painter().layout_job(words.job(GREEN)));
        });
        output.textures_delta.clear();
        let galley = galley.expect("laid out");
        let glyphs = |galley: &Galley| {
            let mut found = Vec::new();
            for row in &galley.rows {
                for glyph in row.row.glyphs.iter().filter(|g| !g.uv_rect.is_nothing()) {
                    let vertex = row.row.visuals.mesh.vertices[glyph.first_vertex as usize];
                    found.push((glyph.chr, vertex.color.a(), vertex.pos + row.pos.to_vec2()));
                }
            }
            found
        };
        (glyphs(&galley), glyphs(&lettered(&galley, &letters, 1.0)))
    }

    #[test]
    fn a_typewriter_hides_the_letters_it_has_not_reached_and_they_keep_their_place() {
        let typed = |kept, reached| Letters {
            kept,
            arriving: Some(Arriving { reached, soft: 0.0 }),
            wave: None,
            ..Letters::default()
        };
        let (plain, shown) = letters_of("o7 Cmdr ✓", typed(0, 3.0), f32::INFINITY);
        let alphas: String = shown
            .iter()
            .map(|&(c, a, _)| if a == 255 { c } else { '_' })
            .collect();
        assert_eq!(alphas, "o7_____", "a space is counted but has no glyph");
        let places = |glyphs: &[(char, u8, Pos2)]| glyphs.iter().map(|g| g.2).collect::<Vec<_>>();
        assert_eq!(places(&shown), places(&plain), "nothing moves");

        let (_, shown) = letters_of("o7 Cmdr ✓", typed(0, 8.0), f32::INFINITY);
        assert_eq!(
            shown.last().unwrap(),
            &('✓', 0, plain.last().unwrap().2),
            "counted in characters"
        );
        let (_, shown) = letters_of("o7\nCmdr", typed(3, 1.0), f32::INFINITY);
        let alphas: Vec<u8> = shown.iter().map(|g| g.1).collect();
        assert_eq!(
            alphas,
            [255, 255, 255, 0, 0, 0],
            "the line break counts, and the kept ones show"
        );
    }

    #[test]
    fn letters_fade_in_one_after_another_and_wave_each_a_little_behind_the_last() {
        let letters = Letters {
            kept: 1,
            arriving: Some(Arriving {
                reached: 1.5,
                soft: 1.0,
            }),
            wave: Some(LetterWave {
                height: 4.0,
                phase: std::f32::consts::FRAC_PI_2,
            }),
            scroll: None,
        };
        let alphas = [0, 1, 2, 3].map(|index| letters.alpha(index));
        assert_eq!(
            alphas,
            [1.0, 1.0, 0.5, 0.0],
            "kept, there, half in, not yet"
        );
        assert_eq!(letters.drop(0), 4.0, "the first at the bottom of its wave");
        assert!(letters.drop(1) < 4.0 && letters.drop(1) > 0.0);

        let (plain, waved) = letters_of("Hi", letters, f32::INFINITY);
        assert_eq!(waved[0].2, plain[0].2 + Vec2::new(0.0, 4.0));
        assert_eq!(waved[1].2.x, plain[1].2.x, "only up and down");
    }

    #[test]
    fn wrapped_words_count_every_letter_in_their_order() {
        let first_hidden = |reached| {
            let typed = Letters {
                kept: 0,
                arriving: Some(Arriving { reached, soft: 0.0 }),
                ..Letters::default()
            };
            let (_, shown) = letters_of("aaaa bbbb cccc", typed, 40.0);
            shown.iter().find(|g| g.1 == 0).map(|g| g.0)
        };
        assert_eq!(first_hidden(5.0), Some('b'));
        assert_eq!(first_hidden(10.0), Some('c'), "the same on the next line");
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
            size: 16.0,
            face: &face,
            halign: Align::LEFT,
            wrap: f32::INFINITY,
            is_stacked: false,
        };
        assert_eq!(sections(&words.job(GREEN)), [("Gold", GREEN, true)]);
        assert_eq!(bold_offset(16.0), 0.8);
        assert_eq!(bold_offset(4.0), 0.5, "never thinner than half a point");
    }

    /// Paints `layer` in a pass of a fresh egui context and returns what it drew.
    fn painted(layer: &Layer) -> Vec<Shape> {
        painted_parts(layer, &[Part::Whole])
    }

    /// As [`painted`], but only `parts` of it, one after the other.
    fn painted_parts(layer: &Layer, parts: &[Part]) -> Vec<Shape> {
        let context = eframe::egui::Context::default();
        let mut drawn = Vec::new();
        let mut output = context.run_ui(eframe::egui::RawInput::default(), |ui| {
            let painter = ui.painter().clone();
            for part in parts {
                paint_part(&painter, layer, *part, &Face::bundled);
            }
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
    fn the_shadow_and_the_drawing_painted_apart_are_what_is_painted_together() {
        let ellipse = Primitive::Ellipse {
            center: Pos2::new(10.0, 20.0),
            radius: Vec2::splat(5.0),
        };
        let text = Primitive::Text {
            anchor: Pos2::new(50.0, 50.0),
            alignment: Align2::CENTER_CENTER,
            content: "Gear".to_owned(),
            size: 16.0,
            font: TextFont::default(),
            letters: Letters::default(),
            wrap: f32::INFINITY,
            stacked: false,
        };
        for primitive in [ellipse, text] {
            let mut drawing = layer(primitive, 1.0);
            drawing.shadow = Some(Shadow {
                offset: Vec2::new(2.0, 3.0),
                color: Color32::BLACK,
            });
            let whole = painted(&drawing);
            let apart = painted_parts(&drawing, &[Part::Shadow, Part::Drawing]);
            assert_eq!(apart, whole);
            let shadow = painted_parts(&drawing, &[Part::Shadow]);
            assert!(!shadow.is_empty() && shadow.len() < whole.len());
            assert_eq!(shadow, whole[..shadow.len()]);
        }
    }

    /// The colours in what `part` of `layer` draws, each once, without the see-through ones of soft edges.
    fn colours(layer: &Layer, part: Part) -> Vec<Color32> {
        let context = eframe::egui::Context::default();
        let shapes = painted_parts(layer, &[part]).into_iter();
        let clipped = shapes.map(|shape| eframe::egui::epaint::ClippedShape {
            clip_rect: Rect::EVERYTHING,
            shape,
            transform_after_tessellation: eframe::egui::emath::TSTransform::IDENTITY,
        });
        // WHY: a context has its fonts from its first frame on.
        let mut output = context.run_ui(eframe::egui::RawInput::default(), |_| {});
        output.textures_delta.clear();
        let mut colours: Vec<Color32> = Vec::new();
        for primitive in context.tessellate(clipped.collect(), 1.0) {
            if let eframe::egui::epaint::Primitive::Mesh(mesh) = primitive.primitive {
                for vertex in mesh.vertices {
                    if vertex.color.a() > 0 && !colours.contains(&vertex.color) {
                        colours.push(vertex.color);
                    }
                }
            }
        }
        colours
    }

    #[test]
    fn the_silhouette_is_solid_whatever_is_filled_and_none_if_nothing_is_seen() {
        let red = Color32::RED;
        let mut shape = layer(disc(20.0), 0.5);
        shape.paint = Paint::Solid(GREEN.gamma_multiply(0.35));
        shape.outline = Some(outline(OutlineAlign::Centre, OutlineStyle::Dashed));
        assert_eq!(colours(&shape, Part::Silhouette), [GREEN, red]);
        assert_eq!(
            colours(&shape, Part::Inside),
            [Color32::WHITE, Color32::BLACK]
        );

        for (filled, alpha) in [(false, 1.0), (true, 0.0)] {
            shape.filled = filled;
            shape.paint = Paint::Solid(GREEN.gamma_multiply(alpha));
            assert_eq!(
                colours(&shape, Part::Silhouette),
                [red],
                "only an outline is seen, so its inside has its colour"
            );
            let bare = Layer {
                outline: None,
                ..shape.clone()
            };
            for part in [Part::Silhouette, Part::Inside] {
                assert!(painted_parts(&bare, &[part]).is_empty(), "nothing is seen");
            }
        }
        shape.opacity = 0.0;
        assert!(painted_parts(&shape, &[Part::Silhouette]).is_empty());
    }

    #[test]
    fn only_what_closes_has_an_inside_and_its_dashes_count_as_a_whole_line() {
        let corners = [(0.0, 0.0), (40.0, 0.0), (40.0, 40.0)];
        let path = |closed: bool| {
            let points = corners.map(|(x, y)| crate::PathPoint {
                at: Pos2::new(x, y),
                bend: 0.0,
            });
            let form = crate::Form::Path {
                parts: vec![points.to_vec()],
                thickness: 2.0,
                closed,
                dashes: Some(crate::Dashes {
                    dash: 4.0,
                    gap: 4.0,
                }),
            };
            let figure = form.figure(Pos2::ZERO);
            let mut path = layer(Primitive::Figure { figure }, 1.0);
            path.filled = false;
            path
        };
        let (open, closed) = (path(false), path(true));
        assert!(painted_parts(&open, &[Part::Inside]).is_empty());
        let open_line = painted_parts(&open, &[Part::Silhouette]);
        assert_eq!(open_line, painted(&open), "as it is drawn, dashes too");

        let inside = colours(&closed, Part::Inside);
        assert_eq!(inside, [Color32::WHITE, Color32::BLACK]);
        assert_eq!(colours(&closed, Part::Silhouette), [GREEN]);
        assert_eq!(
            painted_parts(&closed, &[Part::Silhouette]).len(),
            2,
            "its inside and one whole line"
        );
        assert!(painted(&closed).len() > 10, "its dashes");
    }

    #[test]
    fn a_letter_is_all_inside_and_as_solid_as_it_has_arrived() {
        let letters = Letters {
            arriving: Some(Arriving {
                reached: 1.5,
                soft: 1.0,
            }),
            ..Letters::default()
        };
        let mut text = words("IIII", letters, f32::INFINITY);
        text.opacity = 0.5;
        let half = |colour: Color32| colour.gamma_multiply(0.5);
        for (part, colour) in [(Part::Silhouette, GREEN), (Part::Inside, Color32::WHITE)] {
            let shapes = painted_parts(&text, &[part]);
            let [Shape::Text(shape)] = shapes.as_slice() else {
                panic!("not one text: {shapes:?}");
            };
            let row = &shape.galley.rows[0].row;
            let mut seen: Vec<Color32> = Vec::new();
            for vertex in &row.visuals.mesh.vertices {
                if vertex.color.a() > 0 && !seen.contains(&vertex.color) {
                    seen.push(vertex.color);
                }
            }
            assert_eq!(seen, [colour, half(colour)], "{part:?}");
        }
        text.paint = Paint::Solid(Color32::TRANSPARENT);
        assert!(painted_parts(&text, &[Part::Silhouette]).is_empty());
    }

    #[test]
    fn a_gradient_that_ends_in_nothing_shines_in_its_last_colour() {
        let stop = |position, color| GradientStop { position, color };
        let paint = |colors: [Color32; 2]| {
            Paint::Gradient(Gradient {
                stops: vec![stop(0.0, colors[0]), stop(1.0, colors[1])],
                spread: Spread::Radial,
                over: None,
            })
        };
        let faint = Color32::RED.gamma_multiply(0.2);
        assert_eq!(
            paint([faint, Color32::TRANSPARENT]).opaque(),
            Some(paint([Color32::RED; 2]))
        );
        assert_eq!(paint([Color32::TRANSPARENT; 2]).opaque(), None);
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
    fn a_motion_moves_a_shape_and_its_shadow_and_fades_both() {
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
        dot.motion = Motion {
            offset: Vec2::new(0.0, -4.0),
            fade: 0.5,
            slide: None,
        };
        let drawn = painted(&dot);
        let [Shape::Mesh(behind), Shape::Ellipse(front)] = drawn.as_slice() else {
            panic!("not a shadow then the dot: {drawn:?}");
        };
        let middle = behind.calc_bounds().center();
        assert!(middle.distance(Pos2::new(12.0, 19.0)) < 0.5, "{middle:?}");
        let half_black = Color32::BLACK.gamma_multiply(0.5);
        // WHY: the edge's vertices are see-through, for a soft edge.
        let darkest = behind.vertices.iter().map(|vertex| vertex.color.a()).max();
        assert_eq!(darkest, Some(half_black.a()));
        assert_eq!(front.center, Pos2::new(10.0, 16.0));
        assert_eq!(front.fill, GREEN.gamma_multiply(0.5));
    }

    fn slid(side: Side, away: f32) -> Motion {
        Motion {
            slide: Some(Slide {
                side,
                away,
                room: Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 200.0)),
            }),
            ..Motion::NONE
        }
    }

    /// A Text at the middle of a 300 × 200 window.
    fn words(content: &str, letters: Letters, wrap: f32) -> Layer {
        let text = Primitive::Text {
            anchor: Pos2::new(150.0, 100.0),
            alignment: Align2::CENTER_CENTER,
            content: content.to_owned(),
            size: 16.0,
            font: TextFont::default(),
            letters,
            wrap,
            stacked: false,
        };
        layer(text, 1.0)
    }

    /// [`words`] with its letters under each other, on a line that runs down.
    fn column(content: &str, letters: Letters, wrap: f32) -> Layer {
        let mut column = words(content, letters, wrap);
        if let Primitive::Text { stacked, .. } = &mut column.primitive {
            *stacked = true;
        }
        let down = Transform::turned(std::f32::consts::FRAC_PI_2, Pos2::new(150.0, 100.0));
        Layer {
            transform: Some(down),
            ..column
        }
    }

    #[test]
    fn letters_under_each_other_arrive_wave_and_go_by_down_their_column() {
        let still = drawn_in(&column("Fuel", Letters::default(), 180.0));
        assert!(still.height() > 3.0 * still.width(), "{still:?}");
        assert!(still.center().distance(Pos2::new(150.0, 100.0)) < 3.0);

        let typed = Letters {
            arriving: Some(Arriving {
                reached: 2.0,
                soft: 0.0,
            }),
            ..Letters::default()
        };
        let seen = drawn_in(&column("Fuel", typed, 180.0));
        assert!((seen.top() - still.top()).abs() < 0.01, "in its place");

        let waving = Letters {
            wave: Some(LetterWave {
                height: 9.0,
                phase: 0.0,
            }),
            ..Letters::default()
        };
        let waved = drawn_in(&column("Fuel", waving, 180.0));
        assert!(waved.width() > still.width() + 5.0, "from side to side");
        assert!((waved.height() - still.height()).abs() < 1.0);

        // Its box is 60 long, in the middle: 70 to 130 down the window.
        let going_by = |distance| Letters {
            scroll: Some(LineScroll {
                left: 120.0,
                right: 180.0,
                distance,
            }),
            ..Letters::default()
        };
        let by = |distance| column("Fuel low, land", going_by(distance), f32::INFINITY);
        let (soon, later) = (drawn_in(&by(20.0)), drawn_in(&by(60.0)));
        assert!(soon.top() > 105.0 && soon.bottom() <= 130.01, "{soon:?}");
        assert!(later.top() < 80.0 && later.top() >= 69.99, "{later:?}");
    }

    #[test]
    fn faked_bold_goes_to_the_right_of_letters_under_each_other() {
        let plain = column("Fuel", Letters::default(), 180.0);
        let mut bold = plain.clone();
        if let Primitive::Text { font, .. } = &mut bold.primitive {
            font.bold = true;
        }
        let (plain, bold) = (drawn_in(&plain), drawn_in(&bold));
        assert!(bold.right() > plain.right() + 0.4, "{plain:?} {bold:?}");
        assert!((bold.left() - plain.left()).abs() < 0.01);
        assert!((bold.height() - plain.height()).abs() < 0.01);
    }

    /// Everything `layer` draws in the window, its shadow too.
    fn drawn_in(layer: &Layer) -> Rect {
        let shapes = painted(layer);
        assert!(!shapes.is_empty(), "it is drawn");
        let bounds = shapes.iter().map(Shape::visual_bounding_rect);
        bounds.fold(Rect::NOTHING, Rect::union)
    }

    #[test]
    fn a_slide_starts_wholly_outside_the_window_on_its_side_and_ends_in_place() {
        let window = Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 200.0));
        let square = Primitive::Rectangle {
            rect: Rect::from_min_max(Pos2::new(250.0, 20.0), Pos2::new(290.0, 60.0)),
            corner_radius: 0.0,
        };
        let turned = Transform::turned(1.0, Pos2::new(250.0, 20.0));
        let shape = Layer {
            transform: Some(turned),
            ..layer(square, 1.0)
        };
        let text = words("Fuel low, land soon", Letters::default(), 80.0);
        for mut drawing in [shape, text] {
            drawing.shadow = Some(Shadow {
                offset: Vec2::new(-9.0, 7.0),
                color: Color32::BLACK,
            });
            let place = drawn_in(&drawing);
            for side in [Side::Left, Side::Right, Side::Top, Side::Bottom] {
                drawing.motion = slid(side, 1.0);
                let start = drawn_in(&drawing);
                assert!(!window.intersects(start), "{side:?}: {start:?}");
                drawing.motion = slid(side, 0.5);
                let halfway = drawn_in(&drawing).center();
                let middle = start.center().lerp(place.center(), 0.5);
                assert!(halfway.distance(middle) < 1.0, "{side:?}");
                drawing.motion = slid(side, 0.0);
                let end = drawn_in(&drawing).center();
                assert!(end.distance(place.center()) < 0.01, "{side:?}");
            }
        }
    }

    /// The lines of the only Text `layer` draws, each with where its left end is.
    fn lines(layer: &Layer) -> Vec<(String, f32)> {
        let drawn = painted(layer);
        let [Shape::Text(text)] = drawn.as_slice() else {
            panic!("not one text: {drawn:?}");
        };
        let rows = text.galley.rows.iter();
        rows.map(|row| (row.row.text(), text.pos.x + row.pos.x))
            .collect()
    }

    #[test]
    fn a_text_sliding_past_the_edge_keeps_its_line_breaks() {
        let mut text = words("Fuel low, land soon", Letters::default(), 80.0);
        let breaks = |layer: &Layer| {
            let lines = lines(layer).into_iter();
            lines.map(|line| line.0).collect::<Vec<_>>()
        };
        let still = breaks(&text);
        assert!(still.len() > 1, "{still:?}");
        for away in [1.0, 0.4, 0.05] {
            text.motion = slid(Side::Right, away);
            assert_eq!(breaks(&text), still, "{away}");
        }
    }

    fn going_by(distance: f64) -> Letters {
        Letters {
            scroll: Some(LineScroll {
                left: 0.0,
                right: 300.0,
                distance,
            }),
            ..Letters::default()
        }
    }

    /// Paints `layer` and says whether a line of it goes by.
    fn goes_by(layer: &Layer) -> bool {
        let context = eframe::egui::Context::default();
        let mut goes_by = false;
        let mut output = context.run_ui(eframe::egui::RawInput::default(), |ui| {
            goes_by = paint(ui.painter(), layer, &Face::bundled);
        });
        output.textures_delta.clear();
        goes_by
    }

    #[test]
    fn only_a_line_too_long_for_its_room_goes_by_from_right_to_left_and_round() {
        let long = "A line far too long for a window of three hundred points to hold at once";
        let content = format!("Short\n{long}");
        let at = |distance| lines(&words(&content, going_by(distance), f32::INFINITY));
        let start = at(0.0);
        assert_eq!(start.len(), 2, "it does not wrap");
        assert!((start[1].1 - 300.0).abs() < 1.0, "just outside: {start:?}");
        let later = at(120.0);
        assert_eq!(later[0], start[0], "the short line stays");
        assert!((later[1].1 - 180.0).abs() < 1.0, "{later:?}");

        let still = lines(&words(long, Letters::default(), f32::INFINITY));
        let width = 2.0 * (150.0 - still[0].1);
        let round = at(f64::from(width) + 300.0 + 120.0);
        assert!((round[1].1 - 180.0).abs() < 2.0, "round again: {round:?}");

        assert!(goes_by(&words(&content, going_by(5.0), f32::INFINITY)));
        assert!(!goes_by(&words("Short", going_by(5.0), f32::INFINITY)));
        assert!(!goes_by(&words(
            &content,
            Letters::default(),
            f32::INFINITY
        )));
    }

    #[test]
    fn a_line_going_by_is_not_drawn_outside_its_box_and_one_that_fits_is_whole() {
        let long = "A line far too long for a box of a hundred points to hold at once";
        let in_a_box = |content: &str, distance| {
            let letters = Letters {
                scroll: Some(LineScroll {
                    left: 100.0,
                    right: 200.0,
                    distance,
                }),
                ..Letters::default()
            };
            words(content, letters, f32::INFINITY)
        };
        for distance in [20.0, 50.0, 150.0, 300.0] {
            let drawn = drawn_in(&in_a_box(long, distance));
            assert!(
                drawn.left() >= 99.9 && drawn.right() <= 200.1,
                "{distance}: {drawn:?}"
            );
            assert!(drawn.width() > 10.0, "{distance}: it is there");
        }
        let mut upwards = in_a_box(long, 150.0);
        upwards.transform = Some(Transform::turned(
            -std::f32::consts::FRAC_PI_2,
            Pos2::new(150.0, 100.0),
        ));
        for text in painted(&upwards) {
            let Shape::Text(text) = text else {
                panic!("not a text: {text:?}");
            };
            let bounds = text.galley.mesh_bounds;
            assert!(bounds.width() <= 100.1, "cut along itself: {bounds:?}");
        }
        let plain = drawn_in(&words("Short", Letters::default(), f32::INFINITY));
        assert_eq!(drawn_in(&in_a_box("Short", 50.0)), plain);
    }

    #[test]
    fn a_line_going_by_slides_in_from_outside_too() {
        let long = "A line far too long for a window of three hundred points to hold at once";
        let mut text = words(long, going_by(200.0), f32::INFINITY);
        for side in [Side::Left, Side::Right] {
            text.motion = slid(side, 1.0);
            let (_, left) = lines(&text)[0];
            let drawn = drawn_in(&text);
            let outside = drawn.right() <= 0.0 || left >= 300.0;
            assert!(outside, "{side:?}: {drawn:?}");
        }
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
                letters: Letters::default(),
                wrap: f32::INFINITY,
                stacked: false,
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
                letters: Letters::default(),
                wrap: f32::INFINITY,
                stacked: false,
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
                letters: Letters::default(),
                wrap: f32::INFINITY,
                stacked: false,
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
                letters: Letters::default(),
                wrap: 120.0,
                stacked: false,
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
                letters: Letters::default(),
                wrap: f32::INFINITY,
                stacked: false,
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

    /// Red, white in the middle, blue: from left to right.
    fn red_white_blue() -> Paint {
        let stop = |position, color| GradientStop { position, color };
        Paint::Gradient(Gradient {
            stops: vec![
                stop(0.0, Color32::RED),
                stop(0.5, Color32::WHITE),
                stop(1.0, Color32::BLUE),
            ],
            spread: Spread::Linear { radians: 0.0 },
            over: None,
        })
    }

    /// The colour the last triangle over `point` has there; `None` if none is.
    fn colour_at(mesh: &Mesh, point: Pos2) -> Option<[f32; 4]> {
        let mut over = mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter_map(|corners| {
                let [a, b, c] = corners.map(|index| mesh.vertices[index as usize]);
                let cross = |u: Vec2, v: Vec2| u.x * v.y - u.y * v.x;
                let area = cross(b.pos - a.pos, c.pos - a.pos);
                if area.abs() < 1e-6 {
                    return None;
                }
                let of_b = cross(point - a.pos, c.pos - a.pos) / area;
                let of_c = cross(b.pos - a.pos, point - a.pos) / area;
                let parts = [1.0 - of_b - of_c, of_b, of_c];
                if parts.iter().any(|part| *part < -1e-4) {
                    return None;
                }
                let mut mixed = [0.0; 4];
                for (vertex, part) in [a, b, c].iter().zip(parts) {
                    for (sum, channel) in mixed.iter_mut().zip(vertex.color.to_array()) {
                        *sum += part * f32::from(channel);
                    }
                }
                Some(mixed)
            });
        over.next_back()
    }

    fn assert_colour(mesh: &Mesh, (x, y): (f32, f32), expected: [f32; 4]) {
        let found = colour_at(mesh, Pos2::new(x, y)).expect("something is drawn there");
        let alike = found.iter().zip(expected).all(|(a, b)| (a - b).abs() < 3.0);
        assert!(alike, "{found:?}, not {expected:?}, at {x}, {y}");
    }

    fn meshes(layer: &Layer) -> Vec<Mesh> {
        let shapes = painted(layer).into_iter();
        let mesh = |shape| match shape {
            Shape::Mesh(mesh) => Arc::unwrap_or_clone(mesh),
            other => panic!("not a mesh: {other:?}"),
        };
        shapes.map(mesh).collect()
    }

    #[test]
    fn a_gradient_goes_over_the_fill_and_over_the_outline_and_turns_with_them() {
        let mut bar = layer(
            Primitive::Rectangle {
                rect: Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(100.0, 20.0)),
                corner_radius: 0.0,
            },
            0.5,
        );
        bar.paint = red_white_blue();
        bar.outline = Some(Outline {
            thickness: 10.0,
            paint: red_white_blue(),
            align: OutlineAlign::Outside,
            style: OutlineStyle::Solid,
            spacing: 4.0,
        });
        let half = 128.0;
        let quarter = 64.0;
        for turned in [false, true] {
            // WHY: a quarter turn around the corner at 0, 0 puts x, y at -y, x.
            let at = |x: f32, y: f32| if turned { (-y, x) } else { (x, y) };
            bar.transform =
                turned.then(|| Transform::turned(std::f32::consts::FRAC_PI_2, Pos2::ZERO));
            let drawn = meshes(&bar);
            let [fill, outline] = drawn.as_slice() else {
                panic!("not a fill and an outline: {}", drawn.len());
            };
            for y in [4.0, 16.0] {
                assert_colour(fill, at(1.0, y), [half, 3.0, 3.0, half]);
                assert_colour(fill, at(25.0, y), [half, quarter, quarter, half]);
                assert_colour(fill, at(50.0, y), [half; 4]);
                assert_colour(fill, at(75.0, y), [quarter, quarter, half, half]);
                assert_colour(fill, at(99.0, y), [3.0, 3.0, half, half]);
            }
            for y in [-5.0, 25.0] {
                assert_colour(outline, at(-9.0, y), [half, 2.0, 2.0, half]);
                assert_colour(outline, at(20.0, y), [half, quarter, quarter, half]);
                assert_colour(outline, at(50.0, y), [half; 4]);
                assert_colour(outline, at(80.0, y), [quarter, quarter, half, half]);
            }
        }
    }

    /// The words in `drawn`, each vertex where it is and its colour, but for the see-through ones.
    fn letter_colours(drawn: &[Shape]) -> Vec<(Pos2, Color32)> {
        let texts = drawn.iter().filter_map(|shape| match shape {
            Shape::Text(text) => Some(text),
            _ => None,
        });
        let rows = texts.flat_map(|text| {
            let rows = text.galley.rows.iter();
            rows.map(|row| (text.pos + row.pos.to_vec2(), row))
        });
        let vertices = rows.flat_map(|(corner, row)| {
            let vertices = row.visuals.mesh.vertices.iter();
            vertices.map(move |vertex| (corner + vertex.pos.to_vec2(), vertex.color))
        });
        vertices.filter(|(_, color)| color.a() > 0).collect()
    }

    #[test]
    fn words_are_in_the_gradient_over_all_of_their_lines_and_the_shadow_is_not() {
        let mut text = words("MMMM\nMM", Letters::default(), f32::INFINITY);
        text.paint = red_white_blue();
        let vertices = letter_colours(&painted(&text));
        let xs = || vertices.iter().map(|(pos, _)| pos.x);
        let left = xs().fold(f32::INFINITY, f32::min);
        let right = xs().fold(f32::NEG_INFINITY, f32::max);
        for (pos, color) in &vertices {
            let along = (pos.x - left) / (right - left) * 2.0;
            let expected = if along < 1.0 {
                Color32::RED.lerp_to_gamma(Color32::WHITE, along)
            } else {
                Color32::WHITE.lerp_to_gamma(Color32::BLUE, along - 1.0)
            };
            let pairs = color.to_array().into_iter().zip(expected.to_array());
            for (found, expected) in pairs {
                assert!(found.abs_diff(expected) <= 3, "{color:?} at {pos:?}");
            }
        }
        assert!(
            vertices.iter().any(|(_, color)| *color == Color32::WHITE),
            "cut at the middle stop"
        );

        text.shadow = Some(Shadow {
            offset: Vec2::splat(2.0),
            color: GREEN,
        });
        let drawn = painted(&text);
        assert_eq!(drawn.len(), 2);
        let shadow = letter_colours(&drawn[..1]);
        assert!(shadow.iter().all(|(_, color)| *color == GREEN));
    }

    #[test]
    fn a_letter_keeps_its_colour_as_it_waves_and_goes_by() {
        let mut text = words("MMMMMMMM", Letters::default(), f32::INFINITY);
        text.paint = red_white_blue();
        let colours = |text: &Layer| -> Vec<Color32> {
            let vertices = letter_colours(&painted(text)).into_iter();
            vertices.map(|(_, color)| color).collect()
        };
        let still = colours(&text);
        let Primitive::Text { letters, .. } = &mut text.primitive else {
            unreachable!()
        };
        letters.wave = Some(LetterWave {
            height: 9.0,
            phase: 1.0,
        });
        assert_eq!(colours(&text), still);
        let Primitive::Text { letters, .. } = &mut text.primitive else {
            unreachable!()
        };
        *letters = going_by(30.0);
        assert_eq!(colours(&text), still);
    }

    /// Every vertex `drawn` puts in the window that is wholly solid, and its colour.
    fn solid_vertices(drawn: &[Shape]) -> Vec<(Pos2, Color32)> {
        let mut vertices = Vec::new();
        for shape in drawn {
            match shape {
                Shape::Mesh(mesh) => {
                    vertices.extend(
                        mesh.vertices
                            .iter()
                            .map(|vertex| (vertex.pos, vertex.color)),
                    );
                }
                Shape::Text(text) => {
                    let turn = eframe::egui::emath::Rot2::from_angle(text.angle);
                    let turned = letter_colours(&[Shape::Text(text.clone())]).into_iter();
                    let place = |at: Pos2| text.pos + turn * (at - text.pos);
                    vertices.extend(turned.map(|(at, colour)| (place(at), colour)));
                }
                other => panic!("neither a mesh nor a text: {other:?}"),
            }
        }
        vertices.retain(|(_, colour)| colour.a() == 255);
        vertices
    }

    /// The window [`over_the_window`] lies over.
    const WINDOW: Vec2 = Vec2::new(300.0, 200.0);

    /// [`red_white_blue`] over the whole window.
    fn over_the_window() -> Paint {
        let Paint::Gradient(gradient) = red_white_blue() else {
            unreachable!()
        };
        Paint::Gradient(Gradient {
            over: Some(Rect::from_min_size(Pos2::ZERO, WINDOW)),
            ..gradient
        })
    }

    /// Everything solid in `drawn` has the colour of [`over_the_window`] at the place it is at.
    fn assert_in_the_windows_colours(drawn: &[Shape], what: &str) {
        let vertices = solid_vertices(drawn);
        assert!(!vertices.is_empty(), "{what}: nothing is drawn");
        for (at, colour) in vertices {
            let along = (at.x / WINDOW.x).clamp(0.0, 1.0) * 2.0;
            let expected = if along < 1.0 {
                Color32::RED.lerp_to_gamma(Color32::WHITE, along)
            } else {
                Color32::WHITE.lerp_to_gamma(Color32::BLUE, along - 1.0)
            };
            let mut pairs = colour.to_array().into_iter().zip(expected.to_array());
            // WHY: a letter that goes over the end of the gradient is blended straight across it, and a line going
            // by can be cut just there.
            let most = if (at.x - WINDOW.x).abs() < 0.1 { 6 } else { 3 };
            let alike = pairs.all(|(found, expected)| found.abs_diff(expected) <= most);
            assert!(alike, "{what}: {colour:?} at {at:?}, not {expected:?}");
        }
    }

    /// Ways a drawing around 150, 100 is turned, resized, mirrored, slanted and moved.
    fn ways_to_move() -> Vec<(&'static str, Option<Transform>, Motion)> {
        let pivot = Pos2::new(120.0, 90.0);
        let axes = |x: [f32; 2], y: [f32; 2]| {
            Some(Transform {
                x_axis: x.into(),
                y_axis: y.into(),
                pivot,
            })
        };
        let moved = Motion {
            offset: Vec2::new(60.0, -8.0),
            ..Motion::NONE
        };
        let slid = Motion {
            slide: Some(Slide {
                side: Side::Left,
                away: 0.4,
                room: Rect::from_min_size(Pos2::ZERO, WINDOW),
            }),
            ..Motion::NONE
        };
        vec![
            ("still", None, Motion::NONE),
            ("shaken", None, moved),
            ("sliding in", None, slid),
            ("turned", Some(Transform::turned(0.7, pivot)), moved),
            ("larger", axes([2.0, 0.0], [0.0, 1.5]), Motion::NONE),
            ("mirrored", axes([-1.0, 0.0], [0.0, 1.0]), slid),
            ("slanted", axes([1.0, 0.3], [-0.5, 1.2]), moved),
        ]
    }

    #[test]
    fn a_gradient_over_the_window_stays_while_a_shape_and_its_outline_move_turn_and_grow() {
        let mut bar = layer(
            Primitive::Rectangle {
                rect: Rect::from_center_size(Pos2::new(150.0, 100.0), Vec2::new(120.0, 30.0)),
                corner_radius: 6.0,
            },
            1.0,
        );
        bar.paint = over_the_window();
        bar.outline = Some(Outline {
            thickness: 6.0,
            paint: over_the_window(),
            align: OutlineAlign::Outside,
            style: OutlineStyle::Dashed,
            spacing: 4.0,
        });
        for (way, transform, motion) in ways_to_move() {
            (bar.transform, bar.motion) = (transform, motion);
            assert_in_the_windows_colours(&painted(&bar), way);
            let shines = painted_parts(&bar, &[Part::Silhouette]);
            assert_in_the_windows_colours(&shines, "what a glow goes by");
        }
    }

    #[test]
    fn a_letter_has_the_windows_colour_where_it_is_as_it_moves_waves_and_goes_by() {
        let wave = Letters {
            wave: Some(LetterWave {
                height: 9.0,
                phase: 1.0,
            }),
            ..Letters::default()
        };
        let long = "MMMM ".repeat(12);
        for (content, letters, bold) in [
            ("MMMM\nMM", Letters::default(), false),
            ("MMMM\nMM", Letters::default(), true),
            ("MMMMMMMM", wave, false),
            (long.as_str(), going_by(330.0), false),
        ] {
            let mut text = words(content, letters, f32::INFINITY);
            text.paint = over_the_window();
            if let Primitive::Text { font, .. } = &mut text.primitive {
                font.bold = bold;
            }
            for (way, transform, motion) in ways_to_move() {
                (text.transform, text.motion) = (transform, motion);
                assert_in_the_windows_colours(&painted(&text), way);
            }
        }
    }

    #[test]
    fn words_in_a_gradient_over_the_window_are_drawn_where_they_are_without_one() {
        let mut text = words("MMMM", Letters::default(), f32::INFINITY);
        for (way, transform, motion) in ways_to_move() {
            (text.transform, text.motion) = (transform, motion);
            text.paint = Paint::Solid(Color32::WHITE);
            let plain = drawn_in(&text);
            text.paint = over_the_window();
            let coloured = drawn_in(&text);
            let apart = (plain.min - coloured.min).length() + (plain.max - coloured.max).length();
            assert!(apart < 0.01, "{way}: {plain:?} {coloured:?}");
        }
    }
}
