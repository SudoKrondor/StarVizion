//! What a Glia does to a drawing that egui cannot draw (D70, D89, D92): its outer and inner glow, its edge
//! fade and blur, and the blur of its shadow. A Vizlet's own window draws them on the graphics card with
//! OpenGL (`own_window.rs`), and so does `off_screen.rs` for the main window, by the method the trial found (`docs/glow-blur-trial.md`): a shape goes into a
//! picture off screen, the card blurs that, and the light of it goes into the window.
//!
//! Each Engram has its own glows, which go by its shape and not by its pixels: the outer one shines from its
//! [`Silhouette`](starvizion_render::Part::Silhouette) and stops at its edge, the inner one lies in its
//! [`Inside`](starvizion_render::Part::Inside), over its fill and not over its outline. The edge fade and
//! the blur are those of all the drawings that share them, after their inner glows.
//!
//! With a blend mode each Engram goes into a picture of its own first, with its shadow and all its effects, and
//! that is mixed with what the window has by then. So it never mixes with what is behind the window.
//!
//! What is in a Synapse smaller than its Vizlet goes into such a picture too, and only what of that is inside the
//! Synapse goes on into the window (D108).
//!
//! [`paint_picture`](crate::vizlet_windows::paint_picture) puts a [`Mark`] before each part of a drawing that
//! has any; [`split`] finds them again among what egui made of the shapes. A window in which nothing has
//! makes no picture and draws as if none of this were here.
//!
//! Every picture holds premultiplied colour, so a see-through edge never darkens.
#![expect(
    unsafe_code,
    reason = "every OpenGL call is unsafe in glow; they are kept in this module (D70)"
)]

use std::cell::Cell;
use std::sync::Arc;

use eframe::egui::{
    ClippedPrimitive, Color32, ColorImage, PaintCallback, Pos2, Rect, Shape,
    epaint::{Primitive, Vertex},
};
use eframe::egui_glow::{self, ShaderVersion};
use eframe::glow::{self, HasContext as _, PixelPackData, PixelUnpackData};

use starvizion_model::{BlendMode, Rgba};
use starvizion_render::Cut;

use crate::vizlet_picture::{Glow, InnerGlow, SoftEffects};

/// A place among a window's shapes, and what comes after it.
#[derive(Debug, Clone, PartialEq)]
pub enum Mark {
    /// Drawings that share these.
    Begin(SoftEffects),
    /// An Engram with glows, its silhouette first. Its light is as see-through as it is itself: `opacity`.
    Silhouette {
        opacity: f32,
    },
    /// The inside of the same Engram.
    Inside,
    /// The same Engram as it is drawn.
    Drawing,
    /// Drawings without any.
    End,
    /// Drawings with their shadows that go into a picture of their own first, up to [`Mark::Together`]: one Engram
    /// that is mixed with what is behind it, or all of a Synapse smaller than its Vizlet.
    Apart {
        mode: BlendMode,
        /// What of the picture is shown, in parts of the window: 0 to 1 from its top left corner.
        // WHY: the mark is moved and enlarged with all that is painted, and its box says how.
        cut: Option<Cut>,
    },
    Together,
}

/// The shape that says what comes after it. `window` is all of the window.
// WHY: a paint callback is the one shape egui hands on as it is, in its place among the others. It is
// never called: `split` takes it out.
pub fn mark(window: Rect, mark: Mark) -> Shape {
    Shape::Callback(PaintCallback {
        rect: window,
        callback: Arc::new(mark),
    })
}

/// Drawings that lie on each other in the layers and share their soft effects.
#[derive(Debug)]
pub struct Run<'a> {
    pub soft: Option<SoftEffects>,
    /// The picture of its own that it goes into first, if it does.
    pub apart: Option<Apart>,
    /// Back to front: with a glow each Engram by itself, else all of them as one.
    pub drawings: Vec<Drawing<'a>>,
}

/// Drawings that go into a picture of their own first.
#[derive(Debug, Clone, PartialEq)]
pub struct Apart {
    /// How that picture is mixed with what is behind it.
    pub mode: BlendMode,
    /// What of it is shown, in the points of the window.
    cut: Option<Cut>,
    /// Which of the window's it is, from the back: its shadow and its drawing are two runs.
    nth: usize,
}

/// What egui made of an Engram, or of several without a glow.
#[derive(Debug, Clone, Copy)]
pub struct Drawing<'a> {
    opacity: f32,
    silhouette: &'a [ClippedPrimitive],
    inside: &'a [ClippedPrimitive],
    pub shapes: &'a [ClippedPrimitive],
}

impl<'a> Drawing<'a> {
    fn without_glows(shapes: &'a [ClippedPrimitive]) -> Drawing<'a> {
        Drawing {
            opacity: 1.0,
            silhouette: &[],
            inside: &[],
            shapes,
        }
    }

    fn is_empty(&self) -> bool {
        self.silhouette.is_empty() && self.inside.is_empty() && self.shapes.is_empty()
    }

    /// The part of a window of `size` pixels that it touches, without its light; `None` if it is nothing.
    fn drawn(&self, size: [i32; 2], scale: f32) -> Option<Region> {
        [self.silhouette, self.inside, self.shapes]
            .into_iter()
            .filter_map(|part| Region::drawn(part, size, scale))
            .reduce(Region::with)
    }
}

/// The mark `primitive` is, with the box it was painted in.
fn mark_of(primitive: &ClippedPrimitive) -> Option<(Rect, &Mark)> {
    match &primitive.primitive {
        Primitive::Callback(callback) => {
            let mark = callback.callback.downcast_ref::<Mark>()?;
            Some((callback.rect, mark))
        }
        Primitive::Mesh(_) => None,
    }
}

/// What a window draws, back to front, cut at the marks. `None` if there are none.
pub fn split(primitives: &[ClippedPrimitive]) -> Option<Vec<Run<'_>>> {
    let marks = primitives.iter().enumerate();
    let marks = marks.filter_map(|(at, primitive)| Some((at, mark_of(primitive)?)));
    let marks: Vec<(usize, (Rect, &Mark))> = marks.collect();
    let (first, _) = marks.first()?;
    let mut runs = vec![Run {
        soft: None,
        apart: None,
        drawings: vec![Drawing::without_glows(&primitives[..*first])],
    }];
    let mut apart = None;
    let mut pictures = 0;
    let ends = marks.iter().skip(1).map(|(at, _)| *at);
    for (&(at, (window, mark)), end) in marks.iter().zip(ends.chain([primitives.len()])) {
        let part = &primitives[at + 1..end];
        let soft = match mark {
            Mark::Begin(soft) => Some(*soft),
            Mark::End => None,
            Mark::Apart { mode, cut } => {
                let placed = |corner: Pos2| window.min + corner.to_vec2() * window.size();
                apart = Some(Apart {
                    mode: *mode,
                    cut: cut.as_ref().map(|cut| cut.moved(placed)),
                    nth: pictures,
                });
                pictures += 1;
                None
            }
            Mark::Together => {
                apart = None;
                None
            }
            Mark::Silhouette { .. } | Mark::Inside | Mark::Drawing => {
                let run = runs.last_mut().expect("there is one from the start");
                put(&mut run.drawings, mark, part);
                continue;
            }
        };
        runs.push(Run {
            soft,
            apart: apart.clone(),
            drawings: vec![Drawing::without_glows(part)],
        });
    }
    for run in &mut runs {
        run.drawings.retain(|drawing| !drawing.is_empty());
    }
    runs.retain(|run| !run.drawings.is_empty());
    Some(runs)
}

/// Puts the `part` of an Engram that comes after `mark` where it belongs.
fn put<'a>(drawings: &mut Vec<Drawing<'a>>, mark: &Mark, part: &'a [ClippedPrimitive]) {
    if let &Mark::Silhouette { opacity } = mark {
        drawings.push(Drawing {
            opacity,
            silhouette: part,
            ..Drawing::without_glows(&[])
        });
        return;
    }
    let Some(drawing) = drawings.last_mut() else {
        debug_assert!(false, "an Engram starts with its silhouette");
        return;
    };
    match mark {
        Mark::Inside => drawing.inside = part,
        _ => drawing.shapes = part,
    }
}

/// Engrams whose light does not reach each other, so that they are lit all at once and look as if each had been
/// lit by itself.
struct Batch<'a> {
    opacity: f32,
    drawings: Vec<Drawing<'a>>,
    /// What each touches with its light.
    lit: Vec<Region>,
    /// What they touch together, without their light.
    drawn: Region,
}

/// `drawings` in as few batches as that takes, back to front, in a window of `size` pixels. The light goes
/// `reach` pixels far. What is outside the window is left out.
fn batches<'a>(
    drawings: &[Drawing<'a>],
    reach: i32,
    (size, scale): ([i32; 2], f32),
) -> Vec<Batch<'a>> {
    let mut batches: Vec<Batch> = Vec::new();
    for &drawing in drawings {
        let Some(drawn) = drawing.drawn(size, scale) else {
            continue;
        };
        let lit = drawn.grown(reach, size);
        let over = |batch: &Batch| batch.lit.iter().any(|other| other.meets(lit));
        // WHY: in front of the last one it meets, so what is over what stays as it is.
        let from = batches.iter().rposition(over).map_or(0, |at| at + 1);
        let alike = |batch: &&mut Batch| batch.opacity == drawing.opacity;
        match batches[from..].iter_mut().find(alike) {
            Some(batch) => {
                batch.drawings.push(drawing);
                batch.lit.push(lit);
                batch.drawn = batch.drawn.with(drawn);
            }
            None => batches.push(Batch {
                opacity: drawing.opacity,
                drawings: vec![drawing],
                lit: vec![lit],
                drawn,
            }),
        }
    }
    batches
}

/// What draws the soft effects of a window, or of a [`Target`].
pub enum Effects {
    /// Nothing had any yet.
    NotNeeded,
    Ready(GpuEffects),
    /// The graphics card cannot do it.
    Failed,
}

impl Effects {
    /// Paints `runs`, back to front, each with its soft effects, into the window, or into `target` if there is
    /// one, which has so many pixels, and so many to a point. The painter's context is current.
    ///
    /// # Errors
    ///
    /// The first time the graphics card cannot do it. The drawings are then painted without, as they are from
    /// then on.
    pub fn paint(
        &mut self,
        painter: &mut egui_glow::Painter,
        (size, pixels_per_point): ([u32; 2], f32),
        runs: &[Run],
        target: Option<&Target>,
    ) -> Result<(), String> {
        let needs = runs.iter().filter_map(Needs::of_run).reduce(Needs::and);
        let ready = needs.map_or(Ok(()), |needs| self.ready(painter.gl(), size, needs));
        let onto = target.map(|target| target.0.framebuffer);
        // SAFETY: the caller has this context current, as for every call in this module.
        unsafe { (painter.gl()).bind_framebuffer(glow::FRAMEBUFFER, onto) };
        if let Effects::Ready(effects) = self {
            effects.onto.set(onto);
        }
        match self {
            Effects::Ready(effects) => effects.draw_all(painter, runs, pixels_per_point),
            // WHY: a drawing without its effects beats none at all.
            Effects::NotNeeded | Effects::Failed => {
                for run in runs {
                    let cut = run.apart.as_ref().and_then(|apart| apart.cut.as_ref());
                    for drawing in &run.drawings {
                        let shapes = cut.map(|cut| cut_at(drawing.shapes, cut.bounds()));
                        let shapes = shapes.as_deref().unwrap_or(drawing.shapes);
                        painter.paint_primitives(size, pixels_per_point, shapes);
                    }
                }
            }
        }
        ready
    }

    /// Makes what draws them, again if the window is not `size` any more or `needs` are new.
    fn ready(
        &mut self,
        gl: &Arc<glow::Context>,
        size: [u32; 2],
        mut needs: Needs,
    ) -> Result<(), String> {
        match self {
            Effects::Failed => return Ok(()),
            Effects::Ready(effects) => {
                // WHY: what was needed once is kept, so effects that take turns do not make it over and over.
                needs = needs.and(effects.needs());
                if effects.size() == size && effects.needs() == needs {
                    return Ok(());
                }
            }
            Effects::NotNeeded => {}
        }
        self.free();
        let made = GpuEffects::new(Arc::clone(gl), size, needs);
        let (effects, made) = match made {
            Ok(effects) => (Effects::Ready(effects), Ok(())),
            Err(error) => (Effects::Failed, Err(error)),
        };
        *self = effects;
        made
    }

    /// Frees what they hold; the context is current.
    pub fn free(&mut self) {
        if let Effects::Ready(effects) = std::mem::replace(self, Effects::NotNeeded) {
            effects.destroy();
        }
    }
}

/// What makes all that was drawn into a window more see-through at once, while its Vizlet fades (D113).
///
/// WHY: not each drawing by itself: one would show through another that lies over it.
pub enum Fading {
    /// The Vizlet has not faded yet.
    NotNeeded,
    Ready {
        program: glow::Program,
        vertices: glow::VertexArray,
    },
    /// The graphics card cannot do it: the Vizlet is there until it is gone.
    Failed,
}

impl Fading {
    /// Leaves `left`, 0 to 1, of what is in the window of `size` pixels, whose context `gl` is and is current.
    ///
    /// # Errors
    ///
    /// The first time the graphics card cannot do it.
    pub fn leave(&mut self, gl: &glow::Context, size: [u32; 2], left: f32) -> Result<(), String> {
        if matches!(self, Fading::NotNeeded) {
            *self = Fading::Failed;
            let program = program(gl, LEFT)?;
            // SAFETY: the caller has this context current, as for every call in this module.
            let vertices = unsafe { gl.create_vertex_array() }.inspect_err(|_| {
                // SAFETY: as above; nothing uses it.
                unsafe { gl.delete_program(program) }
            })?;
            *self = Fading::Ready { program, vertices };
        }
        let &mut Fading::Ready { program, vertices } = self else {
            return Ok(());
        };
        blend_keep(gl);
        // SAFETY: as above; a program with its uniforms is one of this context's own.
        unsafe {
            for state in [glow::CULL_FACE, glow::DEPTH_TEST, glow::SCISSOR_TEST] {
                gl.disable(state);
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.viewport(0, 0, size[0] as i32, size[1] as i32);
            gl.use_program(Some(program));
            gl.uniform_1_f32(gl.get_uniform_location(program, "left").as_ref(), left);
            gl.bind_vertex_array(Some(vertices));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            // WHY: as in `GpuEffects::leave`.
            gl.bind_vertex_array(None);
        }
        Ok(())
    }

    /// Frees what it holds; the context is current.
    pub fn free(&mut self, gl: &glow::Context) {
        if let Fading::Ready { program, vertices } = std::mem::replace(self, Fading::NotNeeded) {
            // SAFETY: as in `leave`; nothing uses them any more.
            unsafe {
                gl.delete_program(program);
                gl.delete_vertex_array(vertices);
            }
        }
    }
}

/// `shapes` that stop at the edges of `bounds`.
fn cut_at(shapes: &[ClippedPrimitive], bounds: Rect) -> Vec<ClippedPrimitive> {
    let mut shapes = shapes.to_vec();
    for shape in &mut shapes {
        shape.clip_rect = shape.clip_rect.intersect(bounds);
    }
    shapes
}

/// A picture to draw into in place of a window, and to read back. As in [`GpuEffects`], every method needs the
/// context current, always the same.
pub struct Target(Picture);

impl Target {
    /// One of `size` pixels.
    ///
    /// # Errors
    ///
    /// If the graphics card cannot make it.
    pub fn new(gl: &glow::Context, size: [u32; 2]) -> Result<Target, String> {
        // WHY: 8 bits a channel, as a window has.
        let format = (glow::RGBA8, glow::UNSIGNED_BYTE);
        picture_of(gl, size.map(|side| side as i32), format).map(Target)
    }

    pub fn size(&self) -> [u32; 2] {
        self.0.size.map(|side| side as u32)
    }

    /// Empties it, and has what egui paints go into it.
    pub fn begin(&self, gl: &glow::Context) {
        // SAFETY: as in `GpuEffects::make`.
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.0.framebuffer));
            gl.disable(glow::SCISSOR_TEST);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
        }
    }

    pub fn read(&self, gl: &glow::Context) -> ColorImage {
        let [width, height] = self.0.size;
        let size = [width as usize, height as usize];
        let mut bytes = vec![0; size[0] * size[1] * 4];
        // SAFETY: as in `GpuEffects::make`; `bytes` has room for every pixel, 4 bytes each.
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.0.framebuffer));
            let into = PixelPackData::Slice(Some(&mut bytes));
            gl.read_pixels(0, 0, width, height, glow::RGBA, glow::UNSIGNED_BYTE, into);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        // WHY: OpenGL starts with the lowest row, an image with the highest.
        let rows = bytes.chunks_exact(size[0] * 4).rev();
        let pixels = rows.flat_map(|row| row.as_chunks::<4>().0);
        let colour = |&[r, g, b, a]: &[u8; 4]| Color32::from_rgba_premultiplied(r, g, b, a);
        ColorImage::new(size, pixels.map(colour).collect())
    }

    pub fn destroy(self, gl: &glow::Context) {
        // SAFETY: as in `GpuEffects::make`; nothing uses it any more.
        unsafe {
            gl.delete_framebuffer(self.0.framebuffer);
            gl.delete_texture(self.0.texture);
        }
    }
}

/// Which pictures the effects of a window take besides those of a blur.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Needs {
    /// For an outer and an inner glow.
    glows: bool,
    /// For an inner glow and an edge fade.
    edges: bool,
    /// For drawings with glows that fade or blur together after that.
    together: bool,
    /// For drawings that go into a picture of their own first.
    apart: bool,
}

impl Needs {
    pub fn of(soft: &SoftEffects) -> Needs {
        let softened = soft.edge_fade.is_some() || soft.blur.is_some();
        Needs {
            glows: soft.has_glows(),
            edges: soft.inner_glow.is_some() || soft.edge_fade.is_some(),
            together: soft.has_glows() && softened,
            apart: soft.blend != BlendMode::Normal,
        }
    }

    /// `None` for one that is drawn without them.
    fn of_run(run: &Run) -> Option<Needs> {
        let of_apart = Needs {
            apart: true,
            ..Needs::default()
        };
        let soft = run.soft.as_ref().map(Needs::of);
        let apart = run.apart.as_ref().map(|_| of_apart);
        soft.into_iter().chain(apart).reduce(Needs::and)
    }

    pub fn and(self, other: Needs) -> Needs {
        Needs {
            glows: self.glows || other.glows,
            edges: self.edges || other.edges,
            together: self.together || other.together,
            apart: self.apart || other.apart,
        }
    }
}

/// The most a blur's sigma may be, in pixels of the picture it runs on: larger blurs run on a picture
/// halved until they fit, so a large glow costs little more than a small one.
const MAX_SIGMA: f32 = 4.0;
const MOST_HALVINGS: usize = 4;
/// Pictures are a multiple of this many pixels wide and high, so each halving is exact.
const ALIGN: i32 = 1 << MOST_HALVINGS;

/// How a picture is blurred.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Blur {
    /// How often it is halved first.
    halvings: usize,
    /// The sigma there.
    sigma: f32,
    /// How far around it a pixel is looked for, in pixels of the whole picture, for each of the two ways.
    reach: i32,
}

impl Blur {
    /// For a size in pixels.
    fn of(size: f32) -> Blur {
        // WHY: the mockup's size is a CSS blur radius, twice the sigma. Next to none is kept above 0, by
        // whose square a weight is divided.
        let mut sigma = (size / 2.0).max(0.01);
        let mut halvings = 0;
        while sigma > MAX_SIGMA && halvings < MOST_HALVINGS {
            halvings += 1;
            sigma /= 2.0;
        }
        // WHY: the last term is for the pixels around that a halving and its smoothing take in.
        let reach = ((3.0 * sigma).ceil() as i32 + 4) << halvings;
        Blur {
            halvings,
            sigma,
            reach,
        }
    }
}

/// A part of a picture in its pixels, from the bottom left as OpenGL counts: left, bottom, right, top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Region([i32; 4]);

impl Region {
    /// The pixels in the upright box `bounds` of a window `size` pixels large, rounded as egui's painter rounds
    /// what it cuts at.
    fn of_box(bounds: Rect, size: [i32; 2], scale: f32) -> Region {
        let bounds = (bounds * scale).round();
        // WHY: casting a float that is too large gives the largest number there is, which is cut here.
        let [across, down] = [0, 1].map(|side| move |at: f32| (at as i32).clamp(0, size[side]));
        Region([
            across(bounds.left()),
            size[1] - down(bounds.bottom()),
            across(bounds.right()),
            size[1] - down(bounds.top()),
        ])
    }

    /// What both have; `None` for no pixel at all.
    fn within(self, Region(other): Region) -> Option<Region> {
        let Region([left, bottom, right, top]) = self;
        let (left, bottom) = (left.max(other[0]), bottom.max(other[1]));
        let (right, top) = (right.min(other[2]), top.min(other[3]));
        (left < right && bottom < top).then_some(Region([left, bottom, right, top]))
    }

    /// The part of a window of `size` pixels that `primitives` touch; `None` if it is nothing.
    fn drawn(primitives: &[ClippedPrimitive], size: [i32; 2], scale: f32) -> Option<Region> {
        let mut bounds = Rect::NOTHING;
        for primitive in primitives {
            let Primitive::Mesh(mesh) = &primitive.primitive else {
                continue;
            };
            let points = mesh.vertices.iter().map(|vertex: &Vertex| vertex.pos);
            let mut of_mesh = Rect::NOTHING;
            points
                .filter(|point| point.is_finite())
                .for_each(|point: Pos2| of_mesh.extend_with(point));
            bounds |= of_mesh.intersect(primitive.clip_rect);
        }
        let [width, height] = size.map(|side| side as f32);
        let bounds =
            (bounds * scale).intersect(Rect::from_min_max(Pos2::ZERO, Pos2::new(width, height)));
        if !bounds.is_positive() {
            return None;
        }
        Some(Region([
            bounds.left().floor() as i32,
            (height - bounds.bottom()).floor() as i32,
            bounds.right().ceil() as i32,
            (height - bounds.top()).ceil() as i32,
        ]))
    }

    /// It and `pixels` more on each side, as far as a picture of `size` goes.
    fn grown(self, pixels: i32, size: [i32; 2]) -> Region {
        let Region([left, bottom, right, top]) = self;
        Region([
            (left - pixels).max(0),
            (bottom - pixels).max(0),
            (right + pixels).min(size[0]),
            (top + pixels).min(size[1]),
        ])
    }

    /// The smallest part that holds both.
    fn with(self, Region(other): Region) -> Region {
        let Region([left, bottom, right, top]) = self;
        Region([
            left.min(other[0]),
            bottom.min(other[1]),
            right.max(other[2]),
            top.max(other[3]),
        ])
    }

    /// Whether they have a pixel in common.
    fn meets(self, Region(other): Region) -> bool {
        let Region([left, bottom, right, top]) = self;
        left < other[2] && other[0] < right && bottom < other[3] && other[1] < top
    }

    /// The same part of the picture after so many `halvings`.
    fn halved(self, halvings: usize) -> Region {
        let Region([left, bottom, right, top]) = self;
        let up = |side: i32| (side + (1 << halvings) - 1) >> halvings;
        Region([left >> halvings, bottom >> halvings, up(right), up(top)])
    }
}

struct Picture {
    texture: glow::Texture,
    framebuffer: glow::Framebuffer,
    size: [i32; 2],
}

/// One halving's pictures.
struct Level {
    /// The drawing, halved so often; for no halving the drawing itself.
    drawing: Picture,
    /// Blurred across, then also down.
    across: Picture,
    blurred: Picture,
}

/// The programs and the pictures of one window's context, for one size of the window. Every method, and
/// [`GpuEffects::destroy`], needs that context current.
pub struct GpuEffects {
    gl: Arc<glow::Context>,
    objects: Objects,
    size: [u32; 2],
    needs: Needs,
    /// What the drawings go into in the end; `None` for the window. An Engram that is mixed with what is behind it
    /// goes into its own picture first.
    onto: Cell<Option<glow::Framebuffer>>,
}

/// The glows of a run, each with how it is blurred.
#[derive(Clone, Copy)]
struct Lights {
    outer: Option<(Glow, Blur)>,
    inner: Option<(InnerGlow, Blur)>,
}

impl Lights {
    fn of(soft: &SoftEffects, scale: f32) -> Lights {
        let blur_of = |size: f32| Blur::of(size * scale);
        Lights {
            outer: soft.glow.map(|glow| (glow, blur_of(glow.size))),
            inner: soft.inner_glow.map(|inner| (inner, blur_of(inner.size))),
        }
    }

    /// How many pixels far the one that goes farthest shines.
    fn reach(self) -> i32 {
        let outer = self.outer.map_or(0, |(_, blur)| blur.reach);
        outer.max(self.inner.map_or(0, |(_, blur)| blur.reach))
    }
}

/// Where drawings go.
#[derive(Clone, Copy)]
enum Onto<'a> {
    Window,
    /// Into pictures, to be softened together.
    Together(&'a Together),
}

/// Drawings with glows before they fade or blur together. Their outer light does neither, and lies under them.
struct Together {
    /// The drawings with their inner light, and the outer light where it falls on one behind.
    drawings: Picture,
    /// The outer light of each outside its own silhouette.
    light: Picture,
    /// The outer light as if there were no silhouettes: what a softened edge lets through.
    light_beneath: Picture,
}

impl Together {
    fn pictures(&self) -> [&Picture; 3] {
        [&self.drawings, &self.light, &self.light_beneath]
    }
}

/// What is to be freed again.
#[derive(Default)]
struct Objects {
    vertices: Option<glow::VertexArray>,
    copy: Option<glow::Program>,
    blur: Option<glow::Program>,
    light: Option<glow::Program>,
    levels: Vec<Level>,
    /// For what `Needs::glows` says only: the drawings of a batch without their light.
    unlit: Option<Picture>,
    // For what `Needs::edges` says only.
    weigh: Option<glow::Program>,
    solid: Option<glow::Program>,
    inner: Option<glow::Program>,
    fade: Option<glow::Program>,
    /// What is blurred to find the drawing's edges, and a drawing before or after an effect.
    edges: Vec<Picture>,
    // For what `Needs::together` says only.
    under: Option<glow::Program>,
    together: Option<Together>,
    // For what `Needs::apart` says only.
    glass: Option<glow::Program>,
    side: Option<glow::Program>,
    /// Drawings with their shadows and their light before they are cut and mixed with what is behind them.
    alone: Option<Picture>,
}

impl GpuEffects {
    /// For a window of `size` pixels, whose context `gl` is. It can draw only effects whose [`Needs`] are in
    /// `needs`.
    ///
    /// # Errors
    ///
    /// If the graphics card cannot do it.
    pub fn new(gl: Arc<glow::Context>, size: [u32; 2], needs: Needs) -> Result<GpuEffects, String> {
        let mut effects = GpuEffects {
            gl,
            objects: Objects::default(),
            size,
            needs,
            onto: Cell::new(None),
        };
        match effects.make() {
            Ok(()) => Ok(effects),
            Err(error) => {
                effects.destroy();
                Err(error)
            }
        }
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    pub fn needs(&self) -> Needs {
        self.needs
    }

    fn make(&mut self) -> Result<(), String> {
        let (gl, objects) = (&*self.gl, &mut self.objects);
        // SAFETY: the caller has this context current, as for every call in this module.
        objects.vertices = Some(unsafe { gl.create_vertex_array() }?);
        objects.copy = Some(program(gl, COPY)?);
        objects.blur = Some(program(gl, BLUR)?);
        objects.light = Some(program(gl, LIGHT)?);
        let aligned = self
            .size
            .map(|side| (side as i32 + ALIGN - 1) / ALIGN * ALIGN);
        for halvings in 0..=MOST_HALVINGS {
            let picture = || picture(gl, aligned.map(|side| side >> halvings));
            objects.levels.push(Level {
                drawing: picture()?,
                across: picture()?,
                blurred: picture()?,
            });
        }
        if self.needs.glows {
            objects.unlit = Some(picture(gl, aligned)?);
        }
        if self.needs.edges {
            objects.weigh = Some(program(gl, WEIGH)?);
            objects.solid = Some(program(gl, SOLID)?);
            objects.inner = Some(program(gl, INNER)?);
            objects.fade = Some(program(gl, FADE)?);
            for _ in 0..2 {
                objects.edges.push(picture(gl, aligned)?);
            }
        }
        if self.needs.together {
            objects.under = Some(program(gl, UNDER)?);
            objects.together = Some(Together {
                drawings: picture(gl, aligned)?,
                light: picture(gl, aligned)?,
                light_beneath: picture(gl, aligned)?,
            });
        }
        if self.needs.apart {
            objects.glass = Some(program(gl, GLASS)?);
            objects.side = Some(program(gl, SIDE)?);
            objects.alone = Some(picture(gl, aligned)?);
        }
        Ok(())
    }

    /// Draws `runs`, back to front, into the window, each with its effects. `scale` is how many pixels a point
    /// has.
    fn draw_all(&self, painter: &mut egui_glow::Painter, runs: &[Run], scale: f32) {
        for runs in runs.chunk_by(|one, next| one.apart == next.apart) {
            match &runs[0].apart {
                Some(apart) => self.draw_apart(painter, runs, apart, scale),
                None => self.draw_runs(painter, runs, scale),
            }
        }
    }

    fn draw_runs(&self, painter: &mut egui_glow::Painter, runs: &[Run], scale: f32) {
        for Run { soft, drawings, .. } in runs {
            if let Some(soft) = soft {
                self.draw(painter, (drawings, *soft), scale);
                continue;
            }
            for drawing in drawings {
                painter.paint_primitives(self.size, scale, drawing.shapes);
            }
        }
    }

    /// Draws `runs`, all of them in `apart`, cut and mixed with what is there as that says.
    fn draw_apart(
        &self,
        painter: &mut egui_glow::Painter,
        runs: &[Run],
        apart: &Apart,
        scale: f32,
    ) {
        let touched = runs.iter().filter_map(|run| self.touched(run, scale));
        let Some(region) = touched.reduce(Region::with) else {
            return;
        };
        let Some(alone) = &self.objects.alone else {
            debug_assert!(false, "made without what a picture apart needs");
            return;
        };
        let bounds = (apart.cut.as_ref()).map(|cut| self.shown_of(cut, scale));
        let Some(shown) = bounds.map_or(Some(region), |bounds| region.within(bounds)) else {
            return;
        };
        self.clear(alone, region);
        let window = self.onto.replace(Some(alone.framebuffer));
        self.draw_runs(painter, runs, scale);
        self.onto.set(window);
        if let Some(cut) = apart.cut.as_ref().filter(|cut| cut.upright().is_none()) {
            self.target(alone, shown);
            self.cut_sides(cut, scale);
        }
        self.target_window(shown);
        self.mix(apart.mode);
        self.leave();
    }

    /// The pixels of the window that `cut` may leave something in.
    fn shown_of(&self, cut: &Cut, scale: f32) -> Region {
        let size = self.size.map(|side| side as i32);
        match cut.upright() {
            Some(upright) => Region::of_box(upright, size, scale),
            // WHY: a pixel more, as `cut_sides` leaves half of one along each side.
            None => Region::of_box(cut.bounds().expand(1.0 / scale), size, scale),
        }
    }

    /// Takes what is outside of `cut` off the target, a picture as large as the window.
    fn cut_sides(&self, cut: &Cut, scale: f32) {
        let height = self.size[1] as f32;
        for (from, to) in cut.sides() {
            let along = (to - from).normalized();
            // How many pixels a point is inside of this side: across * x + up * y + from_start, counted from the
            // bottom left as OpenGL counts.
            let (across, up) = (-along.y, -along.x);
            let start = from * scale;
            let from_start = -(across * start.x + up * (height - start.y));
            self.pass(self.objects.side, &[], |gl, at| {
                // SAFETY: as in `make`.
                unsafe { gl.uniform_3_f32(at("side").as_ref(), across, up, from_start) }
                blend_keep(gl);
            });
        }
    }

    /// The part of the window `run` touches with its light and its blur; `None` if it is nothing.
    fn touched(&self, run: &Run, scale: f32) -> Option<Region> {
        let size = self.size.map(|side| side as i32);
        let drawn = (run.drawings.iter()).filter_map(|drawing| drawing.drawn(size, scale));
        let reach = run.soft.map_or(0, |soft| {
            let blur = (soft.blur).map_or(0, |blur| Blur::of(blur.size * scale).reach);
            blur.max(Lights::of(&soft, scale).reach())
        });
        Some(drawn.reduce(Region::with)?.grown(reach, size))
    }

    /// Mixes what was drawn alone with what the target has, both premultiplied. No colour gets above its alpha, so
    /// what is behind the window gets no brighter.
    fn mix(&self, mode: BlendMode) {
        let Some(alone) = &self.objects.alone else {
            return;
        };
        let pictures = [("picture", alone)];
        let copy = |blend: fn(&glow::Context)| {
            self.pass(self.objects.copy, &pictures, |gl, at| {
                // SAFETY: as in `make`.
                unsafe { gl.uniform_2_f32(at("limit").as_ref(), 1.0, 1.0) }
                blend(gl);
            });
        };
        match mode {
            BlendMode::Normal => copy(blend_over),
            BlendMode::Add => copy(blend_add),
            BlendMode::Screen => copy(blend_screen),
            // WHY: in two steps, as a window cannot be read while it is drawn into: what is there seen through the
            // drawing as through a glass, then the drawing where there is nothing.
            BlendMode::Multiply => {
                self.pass(self.objects.glass, &pictures, |gl, _| blend_through(gl));
                copy(blend_where_nothing_is);
            }
        }
    }

    /// Leaves the context as egui's painter expects it.
    fn leave(&self) {
        // WHY: an attribute array left bound would be egui's to trip over.
        // SAFETY: as in `make`.
        unsafe {
            self.gl.bind_vertex_array(None);
            self.gl.disable(glow::SCISSOR_TEST);
        }
    }

    /// Draws `drawings`, back to front, into the window with the effects `soft`, over what is there. `scale` is
    /// how many pixels a point has.
    pub fn draw(
        &self,
        painter: &mut egui_glow::Painter,
        (drawings, soft): (&[Drawing], SoftEffects),
        scale: f32,
    ) {
        let lights = Lights::of(&soft, scale);
        let light = lights.reach();
        let fade = soft.edge_fade.map(|fade| Blur::of(fade.size * scale));
        let blur = soft.blur.map(|blur| Blur::of(blur.size * scale));
        let reach_of = |blur: Option<Blur>| blur.map_or(0, |blur| blur.reach);
        let size = self.size.map(|side| side as i32);
        let batches = batches(drawings, light, (size, scale));
        let Some(drawn) = (batches.iter().map(|batch| batch.drawn)).reduce(Region::with) else {
            return;
        };
        if fade.is_none() && blur.is_none() {
            for batch in &batches {
                self.draw_batch(painter, (batch, lights), Onto::Window, scale);
            }
        } else {
            // WHY: as in `draw_batch`.
            let work = drawn.grown(light + 3 * reach_of(fade).max(reach_of(blur)), self.whole());
            let sharp = &self.objects.levels[0].drawing;
            let together = (self.objects.together.as_ref()).filter(|_| soft.has_glows());
            let drawing = match together {
                Some(together) => {
                    for picture in together.pictures() {
                        self.clear(picture, work);
                    }
                    for batch in &batches {
                        let onto = Onto::Together(together);
                        self.draw_batch(painter, (batch, lights), onto, scale);
                    }
                    &together.drawings
                }
                None => {
                    self.clear(sharp, work);
                    for drawing in drawings {
                        painter.paint_primitives(self.size, scale, drawing.shapes);
                    }
                    sharp
                }
            };
            let mut softened = drawing;
            if let Some(fade) = fade {
                softened = self.faded(softened, fade, work);
            }
            if let Some(blur) = blur {
                softened = self.blurred(softened, blur, work);
            }
            let region = drawn.grown(light.max(reach_of(blur)), size);
            match together.filter(|_| lights.outer.is_some()) {
                Some(together) => self.show_over_light(softened, together, region),
                None => self.show(softened, region),
            }
        }
        self.leave();
    }

    /// Draws the Engrams of `batch` onto `onto`, each with its light.
    fn draw_batch(
        &self,
        painter: &mut egui_glow::Painter,
        (batch, lights): (&Batch, Lights),
        onto: Onto,
        scale: f32,
    ) {
        let size = self.size.map(|side| side as i32);
        let mut paint = |part: for<'a> fn(&Drawing<'a>) -> &'a [ClippedPrimitive]| {
            for drawing in &batch.drawings {
                painter.paint_primitives(self.size, scale, part(drawing));
            }
        };
        let Some(unlit) = &self.objects.unlit else {
            debug_assert!(false, "made without what a glow needs");
            return;
        };
        let scratch = &self.objects.levels[0].drawing;
        // WHY: the pictures still hold the drawing before outside of `work`. Nothing of that gets into a
        // blur of this one, which reads at most its `reach` further for each of its two passes.
        let work = |blur: Blur| batch.drawn.grown(3 * blur.reach, scratch.size);
        let around = lights.outer.map_or(0, |(_, blur)| blur.reach);
        self.clear(unlit, batch.drawn.grown(around, scratch.size));
        paint(|drawing| drawing.shapes);
        if let Some((glow, blur)) = lights.outer {
            self.clear(scratch, work(blur));
            paint(|drawing| drawing.silhouette);
            let pictures = [
                ("silhouette", scratch),
                ("drawing", unlit),
                ("around", self.blurred(scratch, blur, work(blur))),
            ];
            let region = batch.drawn.grown(blur.reach, size);
            self.light_around(&pictures, (glow, batch.opacity), onto, region);
        }
        let has_inside = (batch.drawings.iter()).any(|drawing| !drawing.inside.is_empty());
        let inner = lights.inner.filter(|_| has_inside);
        let (Some((inner, blur)), Some(solid)) = (inner, self.objects.edges.first()) else {
            debug_assert!(inner.is_none(), "made without what an inner glow needs");
            self.target_onto(onto, batch.drawn);
            self.copy_over(unlit);
            return;
        };
        self.clear(scratch, work(blur));
        paint(|drawing| drawing.inside);
        self.target(solid, work(blur));
        self.pass(self.objects.solid, &[("inside", scratch)], |_, _| {});
        let around = self.blurred(solid, blur, work(blur));
        self.target_onto(onto, batch.drawn);
        let pictures = [("drawing", unlit), ("inside", scratch), ("around", around)];
        self.pass(self.objects.inner, &pictures, |gl, at| {
            let [r, g, b, a] = unit(inner.colour);
            // SAFETY: as in `make`.
            unsafe {
                gl.uniform_1_f32(at("amount").as_ref(), inner.amount * a);
                gl.uniform_1_f32(at("opacity").as_ref(), batch.opacity);
                gl.uniform_3_f32(at("light").as_ref(), r, g, b);
            }
            blend_over(gl);
        });
    }

    /// The size of the pictures that are as large as the window.
    fn whole(&self) -> [i32; 2] {
        self.objects.levels[0].drawing.size
    }

    /// `picture`, one of the whole window's size, blurred in `work`: halved until the blur is small, then
    /// blurred across and down. The next blur takes its place.
    fn blurred(&self, picture: &Picture, blur: Blur, work: Region) -> &Picture {
        let Blur {
            halvings, sigma, ..
        } = blur;
        let levels = &self.objects.levels;
        let halved = |level: usize| match level {
            0 => picture,
            _ => &levels[level].drawing,
        };
        // WHY: past the window's edge the drawing goes on as it is at the edge; the picture is a little
        // larger than the window, and empty there.
        let inside = [0, 1].map(|side| (self.size[side] as f32 - 0.5) / picture.size[side] as f32);
        let limit = |level: usize| if level == 0 { inside } else { [1.0; 2] };
        for level in 1..=halvings {
            self.target(halved(level), work.halved(level));
            let from = halved(level - 1);
            self.pass(self.objects.copy, &[("picture", from)], |gl, at| {
                let [x, y] = limit(level - 1);
                // SAFETY: as in `make`.
                unsafe { gl.uniform_2_f32(at("limit").as_ref(), x, y) }
            });
        }
        let level = &levels[halvings];
        for (from, to, direction, limit) in [
            (halved(halvings), &level.across, [1.0, 0.0], limit(halvings)),
            (&level.across, &level.blurred, [0.0, 1.0], [1.0; 2]),
        ] {
            self.target(to, work.halved(halvings));
            self.pass(self.objects.blur, &[("picture", from)], |gl, at| {
                let step = [0, 1].map(|side| direction[side] / to.size[side] as f32);
                // SAFETY: as in `make`.
                unsafe {
                    gl.uniform_2_f32(at("stride").as_ref(), step[0], step[1]);
                    gl.uniform_2_f32(at("limit").as_ref(), limit[0], limit[1]);
                    gl.uniform_1_f32(at("sigma").as_ref(), sigma);
                }
            });
        }
        &level.blurred
    }

    /// `drawing` faded out towards its edges, as far in as `blur` reaches.
    fn faded<'a>(&'a self, drawing: &'a Picture, blur: Blur, work: Region) -> &'a Picture {
        let sharp = &self.objects.levels[0].drawing;
        let [weighed, other] = &self.objects.edges[..] else {
            debug_assert!(false, "made without what an edge needs");
            return drawing;
        };
        let to = if std::ptr::eq(drawing, sharp) {
            other
        } else {
            sharp
        };
        let once = self.blurred(drawing, blur, work);
        self.target(weighed, work);
        let pictures = [("drawing", drawing), ("once", once)];
        self.pass(self.objects.weigh, &pictures, |_, _| {});
        let nearby = self.blurred(weighed, blur, work);
        self.target(to, work);
        let pictures = [
            ("drawing", drawing),
            ("weighed", weighed),
            ("nearby", nearby),
        ];
        self.pass(self.objects.fade, &pictures, |_, _| {});
        to
    }

    /// Puts the light of what `pictures` have, by their names in [`LIGHT`], onto `onto` in `region`, outside the
    /// silhouette only, as see-through as `opacity`. The drawing itself comes over it next.
    fn light_around(
        &self,
        pictures: &[(&str, &Picture)],
        (glow, opacity): (Glow, f32),
        onto: Onto,
        region: Region,
    ) {
        let light = |outside_only: bool, blend: fn(&glow::Context)| {
            self.pass(self.objects.light, pictures, |gl, at| {
                let [r, g, b, a] = glow.colour.map_or([0.0, 0.0, 0.0, 1.0], unit);
                // SAFETY: as in `make`.
                unsafe {
                    gl.uniform_1_f32(at("amount").as_ref(), glow.amount * a);
                    gl.uniform_1_f32(at("opacity").as_ref(), opacity);
                    gl.uniform_3_f32(at("picked").as_ref(), r, g, b);
                    gl.uniform_1_i32(at("own").as_ref(), i32::from(glow.colour.is_none()));
                    gl.uniform_1_i32(at("outside_only").as_ref(), i32::from(outside_only));
                }
                blend(gl);
            });
        };
        let Onto::Together(together) = onto else {
            self.target_window(region);
            light(true, blend_over);
            return;
        };
        self.target(&together.drawings, region);
        light(true, blend_onto_what_is_there);
        self.target(&together.light, region);
        light(true, blend_over);
        self.target(&together.light_beneath, region);
        light(false, blend_over);
    }

    /// Puts `softened`, the drawings of `together` after their edge fade and blur, over what the window has in
    /// `region`, and the outer light under it.
    fn show_over_light(&self, softened: &Picture, together: &Together, region: Region) {
        self.target_window(region);
        let pictures = [
            ("softened", softened),
            ("drawings", &together.drawings),
            ("outer", &together.light),
            ("beneath", &together.light_beneath),
        ];
        self.pass(self.objects.under, &pictures, |gl, _| blend_over(gl));
    }

    /// Puts `picture` over what the window has in `region`.
    fn show(&self, picture: &Picture, region: Region) {
        self.target_window(region);
        self.copy_over(picture);
    }

    /// Puts `picture` over what the target has.
    fn copy_over(&self, picture: &Picture) {
        self.pass(self.objects.copy, &[("picture", picture)], |gl, at| {
            // SAFETY: as in `make`.
            unsafe { gl.uniform_2_f32(at("limit").as_ref(), 1.0, 1.0) }
            blend_over(gl);
        });
    }

    /// Makes `onto` what drawings go into, only in `region`.
    fn target_onto(&self, onto: Onto, region: Region) {
        match onto {
            Onto::Window => self.target_window(region),
            Onto::Together(together) => self.target(&together.drawings, region),
        }
    }

    /// Makes the window what is drawn into, only in `region`.
    fn target_window(&self, region: Region) {
        // WHY: as large as the pictures, which a window can be a little smaller than, so that a
        // pixel of theirs is a pixel of the window.
        let [width, height] = self.objects.levels[0].drawing.size;
        // SAFETY: as in `make`.
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, self.onto.get());
            self.gl.viewport(0, 0, width, height);
        }
        self.only(region);
    }

    /// Makes `picture` what is drawn into, only in `region`.
    fn target(&self, picture: &Picture, region: Region) {
        // SAFETY: as in `make`.
        unsafe {
            self.gl
                .bind_framebuffer(glow::FRAMEBUFFER, Some(picture.framebuffer));
            self.gl.viewport(0, 0, picture.size[0], picture.size[1]);
        }
        self.only(region);
    }

    fn only(&self, Region([left, bottom, right, top]): Region) {
        // SAFETY: as in `make`.
        unsafe {
            self.gl.enable(glow::SCISSOR_TEST);
            self.gl.scissor(left, bottom, right - left, top - bottom);
        }
    }

    fn clear(&self, picture: &Picture, region: Region) {
        self.target(picture, region);
        // SAFETY: as in `make`.
        unsafe {
            self.gl.clear_color(0.0, 0.0, 0.0, 0.0);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
        }
    }

    /// Runs `program` over the target, reading `pictures` by their names in the shader. It replaces what
    /// is there unless `uniforms` says otherwise.
    fn pass(
        &self,
        program: Option<glow::Program>,
        pictures: &[(&str, &Picture)],
        uniforms: impl FnOnce(&glow::Context, &dyn Fn(&str) -> Option<glow::UniformLocation>),
    ) {
        let gl = &*self.gl;
        // SAFETY: as in `make`; a program with its uniforms is one of this context's own.
        unsafe {
            for state in [glow::BLEND, glow::CULL_FACE, glow::DEPTH_TEST] {
                gl.disable(state);
            }
            gl.use_program(program);
            let at = |name: &str| gl.get_uniform_location(program?, name);
            for (unit, (name, picture)) in (0..).zip(pictures) {
                gl.active_texture(glow::TEXTURE0 + unit);
                gl.bind_texture(glow::TEXTURE_2D, Some(picture.texture));
                gl.uniform_1_i32(at(name).as_ref(), unit as i32);
            }
            uniforms(gl, &at);
            gl.bind_vertex_array(self.objects.vertices);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.active_texture(glow::TEXTURE0);
        }
    }

    /// Frees what it holds.
    pub fn destroy(self) {
        let gl = &*self.gl;
        let objects = self.objects;
        // SAFETY: as in `make`; nothing uses them any more.
        unsafe {
            for level in objects.levels {
                for picture in [level.drawing, level.across, level.blurred] {
                    gl.delete_framebuffer(picture.framebuffer);
                    gl.delete_texture(picture.texture);
                }
            }
            let together = objects.together.map(|together| {
                let Together {
                    drawings,
                    light,
                    light_beneath,
                } = together;
                [drawings, light, light_beneath]
            });
            let pictures = objects.edges.into_iter().chain(objects.unlit);
            let pictures = pictures.chain(objects.alone);
            for picture in pictures.chain(together.into_iter().flatten()) {
                gl.delete_framebuffer(picture.framebuffer);
                gl.delete_texture(picture.texture);
            }
            for program in [
                objects.copy,
                objects.blur,
                objects.light,
                objects.weigh,
                objects.solid,
                objects.inner,
                objects.fade,
                objects.under,
                objects.glass,
                objects.side,
            ] {
                program.inspect(|&program| gl.delete_program(program));
            }
            objects
                .vertices
                .inspect(|&vertices| gl.delete_vertex_array(vertices));
        }
    }
}

/// The channels of `colour`, 0 to 1.
fn unit(colour: Rgba) -> [f32; 4] {
    [colour.r, colour.g, colour.b, colour.a].map(|channel| f32::from(channel) / 255.0)
}

/// Lays what is drawn next over what is there, both premultiplied.
fn blend_over(gl: &glow::Context) {
    // SAFETY: as in `GpuEffects::make`.
    unsafe {
        gl.enable(glow::BLEND);
        gl.blend_equation(glow::FUNC_ADD);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
    }
}

/// Lays what is drawn next over what is there, only as far as something is there, which gets no more solid.
fn blend_onto_what_is_there(gl: &glow::Context) {
    // SAFETY: as in `GpuEffects::make`.
    unsafe {
        gl.enable(glow::BLEND);
        gl.blend_equation(glow::FUNC_ADD);
        gl.blend_func_separate(
            glow::DST_ALPHA,
            glow::ONE_MINUS_SRC_ALPHA,
            glow::ZERO,
            glow::ONE,
        );
    }
}

/// Adds what is drawn next to what is there.
fn blend_add(gl: &glow::Context) {
    // SAFETY: as in `GpuEffects::make`.
    unsafe {
        gl.enable(glow::BLEND);
        gl.blend_equation(glow::FUNC_ADD);
        gl.blend_func(glow::ONE, glow::ONE);
    }
}

/// Adds what is drawn next to what is there, the less of that the brighter it is.
fn blend_screen(gl: &glow::Context) {
    // SAFETY: as in `GpuEffects::make`.
    unsafe {
        gl.enable(glow::BLEND);
        gl.blend_equation(glow::FUNC_ADD);
        gl.blend_func_separate(
            glow::ONE,
            glow::ONE_MINUS_SRC_COLOR,
            glow::ONE,
            glow::ONE_MINUS_SRC_ALPHA,
        );
    }
}

/// Multiplies what is there by the colour drawn next. It stays as solid as it is.
fn blend_through(gl: &glow::Context) {
    // SAFETY: as in `GpuEffects::make`.
    unsafe {
        gl.enable(glow::BLEND);
        gl.blend_equation(glow::FUNC_ADD);
        gl.blend_func_separate(glow::ZERO, glow::SRC_COLOR, glow::ZERO, glow::ONE);
    }
}

/// Leaves as much of what is there as what is drawn next is solid.
fn blend_keep(gl: &glow::Context) {
    // SAFETY: as in `GpuEffects::make`.
    unsafe {
        gl.enable(glow::BLEND);
        gl.blend_equation(glow::FUNC_ADD);
        gl.blend_func(glow::ZERO, glow::SRC_ALPHA);
    }
}

/// Puts what is drawn next under what is there.
fn blend_where_nothing_is(gl: &glow::Context) {
    // SAFETY: as in `GpuEffects::make`.
    unsafe {
        gl.enable(glow::BLEND);
        gl.blend_equation(glow::FUNC_ADD);
        gl.blend_func(glow::ONE_MINUS_DST_ALPHA, glow::ONE);
    }
}

/// One to work in.
fn picture(gl: &glow::Context, size: [i32; 2]) -> Result<Picture, String> {
    // WHY: 16 bits a channel, because a wide, faint glow shows steps with 8.
    picture_of(gl, size, (glow::RGBA16F, glow::HALF_FLOAT))
}

fn picture_of(
    gl: &glow::Context,
    size: [i32; 2],
    (format, channel): (u32, u32),
) -> Result<Picture, String> {
    // SAFETY: as in `GpuEffects::make`.
    unsafe {
        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            format as i32,
            size[0],
            size[1],
            0,
            glow::RGBA,
            channel,
            PixelUnpackData::Slice(None),
        );
        for (setting, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, setting, value as i32);
        }
        let framebuffer = gl
            .create_framebuffer()
            .inspect_err(|_| gl.delete_texture(texture))?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(texture),
            0,
        );
        let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        if status != glow::FRAMEBUFFER_COMPLETE {
            gl.delete_framebuffer(framebuffer);
            gl.delete_texture(texture);
            return Err(format!(
                "a picture off screen could not be made ({status:#x})"
            ));
        }
        Ok(Picture {
            texture,
            framebuffer,
            size,
        })
    }
}

fn program(gl: &glow::Context, fragment: &str) -> Result<glow::Program, String> {
    let version = if ShaderVersion::get(gl).is_embedded() {
        "#version 300 es\nprecision highp float;\n"
    } else {
        "#version 150\n"
    };
    // SAFETY: as in `GpuEffects::make`.
    unsafe {
        let program = gl.create_program()?;
        let failed = |error: String| {
            gl.delete_program(program);
            Err(error)
        };
        for (kind, text) in [
            (glow::VERTEX_SHADER, WHOLE_TARGET),
            (glow::FRAGMENT_SHADER, fragment),
        ] {
            let shader = match gl.create_shader(kind) {
                Ok(shader) => shader,
                Err(error) => return failed(error),
            };
            gl.shader_source(shader, &format!("{version}{text}"));
            gl.compile_shader(shader);
            let compiled = gl.get_shader_compile_status(shader);
            let log = gl.get_shader_info_log(shader);
            gl.attach_shader(program, shader);
            // WHY: OpenGL keeps it as long as the program has it.
            gl.delete_shader(shader);
            if !compiled {
                return failed(log);
            }
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return failed(gl.get_program_info_log(program));
        }
        Ok(program)
    }
}

/// One triangle that covers the whole target.
const WHOLE_TARGET: &str = "
out vec2 uv;
void main() {
    uv = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0);
}";

/// Into a picture of half the size: an average of 2 by 2.
const COPY: &str = "
uniform sampler2D picture;
uniform vec2 limit;
in vec2 uv;
out vec4 colour;
void main() { colour = texture(picture, min(uv, limit)); }";

/// What is left of each colour behind the picture, seen through it: all of it where there is no picture.
const GLASS: &str = "
uniform sampler2D picture;
in vec2 uv;
out vec4 colour;
void main() {
    vec4 glass = texture(picture, uv);
    colour = vec4(1.0 - glass.a + glass.rgb, 1.0);
}";

/// Solid on the inside of a straight side, with half a pixel of a soft edge each way.
const SIDE: &str = "
uniform vec3 side;
out vec4 colour;
void main() {
    colour = vec4(clamp(dot(side, vec3(gl_FragCoord.xy, 1.0)) + 0.5, 0.0, 1.0));
}";

/// As solid everywhere as is to be left of what is there.
const LEFT: &str = "
uniform float left;
out vec4 colour;
void main() { colour = vec4(left); }";

const BLUR: &str = "
uniform sampler2D picture;
uniform vec2 stride;
uniform vec2 limit;
uniform float sigma;
in vec2 uv;
out vec4 colour;
void main() {
    int reach = int(ceil(3.0 * sigma));
    vec4 sum = vec4(0.0);
    float weights = 0.0;
    for (int i = -reach; i <= reach; i++) {
        float weight = exp(-0.5 * float(i * i) / (sigma * sigma));
        sum += weight * texture(picture, min(uv + float(i) * stride, limit));
        weights += weight;
    }
    colour = sum / weights;
}";

/// The light around a silhouette, with `outside_only` nothing where that is.
///
/// WHY: the drawing comes over it, so where its soft edge half covers a point the light is as strong as it is
/// further out, for what is left after that to be the half outside.
const LIGHT: &str = "
uniform sampler2D silhouette;
uniform sampler2D drawing;
uniform sampler2D around;
uniform float amount;
uniform float opacity;
uniform vec3 picked;
uniform int own;
uniform int outside_only;
in vec2 uv;
out vec4 colour;
void main() {
    vec4 soft = texture(around, uv);
    float strength = min(soft.a * amount, 1.0) * opacity;
    if (outside_only == 1) {
        float outside = 1.0 - texture(silhouette, uv).a;
        float uncovered = 1.0 - texture(drawing, uv).a;
        strength *= clamp(outside / max(uncovered, 0.001), 0.0, 1.0);
    }
    vec3 light = own == 1 ? (soft.a > 0.0 ? soft.rgb / soft.a : vec3(0.0)) : picked;
    colour = vec4(light * strength, strength);
}";

/// Softened drawings with the outer light under them, also where softening took something of a drawing away,
/// so there is no dark gap between a softened edge and the light.
const UNDER: &str = "
uniform sampler2D softened;
uniform sampler2D drawings;
uniform sampler2D outer;
uniform sampler2D beneath;
in vec2 uv;
out vec4 colour;
void main() {
    vec4 top = texture(softened, uv);
    vec4 light = texture(outer, uv);
    float taken = max(texture(drawings, uv).a - top.a, 0.0);
    colour = top + light * (1.0 - top.a) + texture(beneath, uv) * taken * (1.0 - light.a);
}";

/// How much of the drawing is around each of its points (red), and that weighed by how solid it is there
/// (alpha).
const WEIGH: &str = "
uniform sampler2D drawing;
uniform sampler2D once;
in vec2 uv;
out vec4 colour;
void main() {
    float around = texture(once, uv).a;
    colour = vec4(around, 0.0, 0.0, texture(drawing, uv).a * around);
}";

/// How much of an inside there is (alpha) and that squared (red), to be blurred for [`INNER`].
const SOLID: &str = "
uniform sampler2D inside;
in vec2 uv;
out vec4 colour;
void main() {
    float solid = texture(inside, uv).r;
    colour = vec4(solid * solid, 0.0, 0.0, solid);
}";

/// The drawing with light over its inside where a point has little of that around it, all of a thin letter.
///
/// WHY: the squares over the plain is how solid the inside around is, so a letter still arriving is lit at
/// its edges as one that is there is, not all over.
const INNER: &str = "
uniform sampler2D drawing;
uniform sampler2D inside;
uniform sampler2D around;
uniform float amount;
uniform float opacity;
uniform vec3 light;
in vec2 uv;
out vec4 colour;
void main() {
    vec4 soft = texture(around, uv);
    float filled = min(soft.a * soft.a / max(soft.r, 0.000001), 1.0);
    float strength = min(amount * (1.0 - filled), 1.0);
    vec4 shape = texture(inside, uv);
    // Of what is drawn at this point, the light hides the inside's share and not the outline's.
    float hidden = strength * min(shape.r / max(shape.a, 0.000001), 1.0);
    colour = texture(drawing, uv) * (1.0 - hidden) + vec4(light, 1.0) * strength * shape.r * opacity;
}";

/// WHY: near an edge a point has less around it than its neighbours further in, whatever the thickness and
/// however see-through the drawing is. Fading by the plain blur, or shrinking the shape first as the mockup
/// does, wipes out thin lines and words.
const FADE: &str = "
uniform sampler2D drawing;
uniform sampler2D weighed;
uniform sampler2D nearby;
in vec2 uv;
out vec4 colour;
// At a straight edge a point has two thirds of what its neighbours have.
const float EDGE = 0.667;
void main() {
    float around = texture(weighed, uv).r;
    float neighbours = max(texture(nearby, uv).a, 0.000001);
    colour = texture(drawing, uv) * smoothstep(EDGE, 1.0, around * around / neighbours);
}";

#[cfg(test)]
pub(crate) mod tests {
    use eframe::egui::{Color32, Context, Painter, RawInput, Vec2, pos2, vec2};
    use starvizion_model::SynapseId;
    use starvizion_render::{Face, Layer, Motion, Paint, Primitive};

    use super::*;
    use crate::vizlet_picture::{self, Soft};
    use crate::vizlet_windows::paint_picture;

    /// The strength at 100% (`synapse_step.rs`).
    const FULL: f32 = 4.0;
    const ORANGE: Color32 = Color32::from_rgb(0xFF, 0x70, 0);
    const BLUE: Rgba = Rgba::opaque(0, 0, 0xFF);

    pub(crate) fn glow(size: f32, colour: Option<Rgba>) -> Option<Glow> {
        Some(Glow {
            from: SynapseId::generate(),
            amount: FULL,
            size,
            colour,
        })
    }

    pub(crate) fn inner_glow(size: f32, colour: Rgba) -> Option<InnerGlow> {
        Some(InnerGlow {
            from: SynapseId::generate(),
            amount: FULL,
            size,
            colour,
        })
    }

    pub(crate) fn soft(size: f32) -> Option<Soft> {
        let from = SynapseId::generate();
        Some(Soft { from, size })
    }

    fn layer(primitive: Primitive, colour: Color32) -> Layer {
        Layer {
            primitive,
            paint: Paint::Solid(colour),
            filled: true,
            outline: None,
            opacity: 1.0,
            transform: None,
            shadow: None,
            motion: Motion::NONE,
            cut: None,
        }
    }

    pub(crate) fn square(from: f32, to: f32, colour: Color32) -> Layer {
        let rect = Rect::from_min_max(pos2(from, from), pos2(to, to));
        let corner_radius = 0.0;
        layer(
            Primitive::Rectangle {
                rect,
                corner_radius,
            },
            colour,
        )
    }

    fn dot(at: Pos2, radius: f32, colour: Color32) -> Layer {
        let radius = Vec2::splat(radius);
        layer(Primitive::Ellipse { center: at, radius }, colour)
    }

    pub(crate) fn picture_of(layers: Vec<Layer>, soft: SoftEffects) -> vizlet_picture::Picture {
        vizlet_picture::Picture {
            soft: vec![(0..layers.len(), soft)],
            layers,
            background: Color32::TRANSPARENT,
            effects: Vec::new(),
        }
    }

    /// What egui makes of what `draw` paints in a window of 200 by 200, `scale` pixels to a point.
    fn made(scale: f32, draw: impl Fn(&Painter, Rect)) -> Vec<ClippedPrimitive> {
        let context = Context::default();
        let window = Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0));
        let input = RawInput {
            screen_rect: Some(window),
            ..RawInput::default()
        };
        let mut output = context.run_ui(input, |ui| draw(ui.painter(), window));
        output.textures_delta.clear();
        context.tessellate(output.shapes, scale)
    }

    fn made_of(picture: &vizlet_picture::Picture) -> Vec<ClippedPrimitive> {
        made(1.0, |painter, window| {
            paint_picture(painter, window, picture, &Face::bundled);
        })
    }

    fn filled(painter: &Painter, from: f32, to: f32) {
        let rect = Rect::from_min_max(pos2(from, from), pos2(to, to));
        painter.rect_filled(rect, 0.0, Color32::WHITE);
    }

    #[test]
    fn shapes_without_a_mark_are_not_split() {
        let primitives = made(1.0, |painter, _| filled(painter, 10.0, 20.0));
        assert!(!primitives.is_empty());
        assert!(split(&primitives).is_none());
    }

    #[test]
    fn each_engram_that_glows_is_found_with_its_own_parts_in_its_place() {
        let glows = SoftEffects {
            glow: glow(8.0, None),
            inner_glow: inner_glow(8.0, BLUE),
            ..SoftEffects::NONE
        };
        let mut faint = square(30.0, 40.0, ORANGE);
        faint.opacity = 0.5;
        let glowing = picture_of(vec![faint, square(60.0, 70.0, ORANGE)], glows);
        let primitives = made(1.0, |painter, window| {
            filled(painter, 10.0, 20.0);
            paint_picture(painter, window, &glowing, &Face::bundled);
            filled(painter, 80.0, 90.0);
        });
        let runs = split(&primitives).unwrap();
        let shared: Vec<Option<SoftEffects>> = runs.iter().map(|run| run.soft).collect();
        assert_eq!(shared, [None, Some(glows), None]);
        let of_run: Vec<usize> = runs.iter().map(|run| run.drawings.len()).collect();
        assert_eq!(of_run, [1, 2, 1], "each Engram by itself");
        for (drawing, (from, opacity)) in runs[1].drawings.iter().zip([(30, 0.5), (60, 1.0)]) {
            assert_eq!(drawing.opacity, opacity);
            for part in [drawing.silhouette, drawing.inside, drawing.shapes] {
                let Region([left, _, right, top]) = Region::drawn(part, [200, 200], 1.0).unwrap();
                assert!(left.abs_diff(from) <= 2 && right.abs_diff(from + 10) <= 2);
                assert!(top.abs_diff(200 - from) <= 2, "counted from below");
            }
        }

        let blurs = SoftEffects {
            blur: soft(3.0),
            ..SoftEffects::NONE
        };
        let blurred = picture_of(glowing.layers.clone(), blurs);
        let primitives = made_of(&blurred);
        let runs = split(&primitives).unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].drawings.len(), 1, "one picture without a glow");
    }

    #[test]
    fn each_engram_with_a_blend_mode_is_mixed_by_itself_with_its_own_shadow() {
        let add = SoftEffects {
            blend: BlendMode::Add,
            shadow_blur: soft(3.0),
            ..SoftEffects::NONE
        };
        let mut shaded = square(30.0, 40.0, ORANGE);
        shaded.shadow = Some(starvizion_render::Shadow {
            offset: vec2(5.0, 5.0),
            color: Color32::BLACK,
        });
        let primitives = made_of(&picture_of(vec![shaded, square(60.0, 70.0, ORANGE)], add));
        let runs = split(&primitives).unwrap();
        let drawn = |run: &Run| {
            run.drawings
                .iter()
                .any(|one| one.drawn([200, 200], 1.0).is_some())
        };
        let shown: Vec<_> = (runs.iter().filter(|run| drawn(run)))
            .map(|run| (run.apart.clone().unwrap(), run.soft.is_some()))
            .collect();
        let of = |nth| Apart {
            mode: BlendMode::Add,
            cut: None,
            nth,
        };
        assert_eq!(shown, [(of(0), true), (of(0), false), (of(1), false)]);
        let needs = runs.iter().filter_map(Needs::of_run).reduce(Needs::and);
        assert!(needs.unwrap().apart);
    }

    #[test]
    fn what_glows_in_a_smaller_synapse_goes_into_a_picture_that_is_cut_there() {
        let glows = SoftEffects {
            glow: glow(8.0, None),
            ..SoftEffects::NONE
        };
        let frame = Rect::from_min_max(pos2(20.0, 30.0), pos2(120.0, 80.0));
        let mut layers = vec![square(30.0, 40.0, ORANGE), square(60.0, 70.0, ORANGE)];
        for layer in &mut layers {
            layer.cut = Some(Cut::rect(frame));
        }
        let primitives = made_of(&picture_of(layers, glows));
        let runs = split(&primitives).unwrap();
        let lit: Vec<&Run> = runs.iter().filter(|run| run.soft.is_some()).collect();
        assert_eq!(lit.len(), 1, "both share one picture");
        let apart = lit[0].apart.as_ref().unwrap();
        assert_eq!(apart.mode, BlendMode::Normal);
        let cut = apart.cut.as_ref().unwrap().upright().unwrap();
        assert!((cut.min - frame.min).length() < 1e-3 && (cut.max - frame.max).length() < 1e-3);
        assert!(Needs::of_run(lit[0]).unwrap().apart);
    }

    #[test]
    fn engrams_whose_light_does_not_meet_are_lit_at_once_and_the_order_stays() {
        let glows = SoftEffects {
            glow: glow(8.0, None),
            ..SoftEffects::NONE
        };
        let at = |x: f32| dot(pos2(x, 100.0), 10.0, ORANGE);
        let batches_of = |layers: Vec<Layer>| {
            let primitives = made_of(&picture_of(layers, glows));
            let runs = split(&primitives).unwrap();
            let batches = batches(&runs[0].drawings, 16, ([200, 200], 1.0));
            let count = |batch: &Batch| (batch.opacity, batch.drawings.len());
            batches.iter().map(count).collect::<Vec<_>>()
        };
        assert_eq!(batches_of(vec![at(30.0), at(100.0), at(170.0)]), [(1.0, 3)]);
        assert_eq!(
            batches_of(vec![at(30.0), at(60.0), at(170.0), at(75.0)]),
            [(1.0, 2), (1.0, 1), (1.0, 1)],
            "the far one goes with the first; the last is over the second"
        );
        let mut faint = at(100.0);
        faint.opacity = 0.5;
        let apart = batches_of(vec![at(30.0), faint, at(170.0)]);
        assert_eq!(apart, [(1.0, 2), (0.5, 1)], "as see-through as each is");
        assert_eq!(batches_of(vec![at(30.0), at(400.0)]), [(1.0, 1)]);
    }

    #[test]
    fn a_drawing_outside_the_window_is_nowhere_and_one_over_its_edge_stops_there() {
        let outside = made(1.0, |painter, _| {
            painter.add(Shape::mesh(eframe::egui::Mesh::default()));
        });
        assert_eq!(Region::drawn(&outside, [200, 200], 1.0), None);
        let over = made(2.0, |painter, _| filled(painter, 150.0, 400.0));
        let Region([left, bottom, right, top]) = Region::drawn(&over, [400, 400], 2.0).unwrap();
        assert!((298..=300).contains(&left), "{left}");
        assert_eq!((bottom, right), (0, 400));
        assert!((100..=102).contains(&top), "{top}");
    }

    #[test]
    fn a_large_glow_is_blurred_on_a_smaller_picture() {
        let halvings = |size| (Blur::of(size).halvings, Blur::of(size).sigma);
        assert_eq!(halvings(8.0), (0, 4.0));
        assert_eq!(halvings(20.0), (2, 2.5));
        assert_eq!(halvings(400.0), (4, 12.5), "no smaller than that");
        let region = Region([3, 5, 17, 20]);
        assert_eq!(region.halved(2), Region([0, 1, 5, 5]));
        assert_eq!(region.grown(10, [24, 200]), Region([0, 0, 24, 30]));
    }

    /// What the graphics card draws, off screen. Linux only: there a context needs no window.
    #[cfg(target_os = "linux")]
    pub(crate) mod on_the_card {
        use eframe::egui::Align2;
        use starvizion_render::{Form, Letters, Outline, OutlineAlign, OutlineStyle, TextFont};

        use super::*;

        /// A window's worth of OpenGL without a window, on the first graphics card that gives one.
        pub(crate) struct OffScreen {
            pub(crate) painter: egui_glow::Painter,
            size: [u32; 2],
            // WHY: only kept: the painter draws while they live.
            _surface: glutin::api::egl::surface::Surface<glutin::surface::PbufferSurface>,
            _context: glutin::api::egl::context::PossiblyCurrentContext,
        }

        impl OffScreen {
            pub(crate) fn new(size: [u32; 2]) -> OffScreen {
                use glutin::api::egl::{device::Device, display::Display};
                use glutin::config::{ConfigSurfaceTypes, ConfigTemplateBuilder};
                use glutin::context::{ContextAttributesBuilder, NotCurrentGlContext as _};
                use glutin::display::GlDisplay as _;
                use glutin::surface::{PbufferSurface, SurfaceAttributesBuilder};
                use std::num::NonZeroU32;

                let sides = size.map(|side| NonZeroU32::new(side).unwrap());
                let template = ConfigTemplateBuilder::new()
                    .with_alpha_size(8)
                    .with_surface_type(ConfigSurfaceTypes::PBUFFER)
                    .build();
                let mut devices = Device::query_devices().unwrap();
                devices
                    .find_map(|device| {
                        // SAFETY: no display handle is given, and all of it is used on this thread, in
                        // order: a display, a context and a surface of one config, then their functions.
                        unsafe {
                            let display = Display::with_device(&device, None).ok()?;
                            let config = display.find_configs(template.clone()).ok()?.next()?;
                            let attributes = ContextAttributesBuilder::new().build(None);
                            let context = display.create_context(&config, &attributes).ok()?;
                            let attributes = SurfaceAttributesBuilder::<PbufferSurface>::new()
                                .build(sides[0], sides[1]);
                            let surface =
                                display.create_pbuffer_surface(&config, &attributes).ok()?;
                            let context = context.make_current(&surface).ok()?;
                            let gl = glow::Context::from_loader_function_cstr(|name| {
                                display.get_proc_address(name)
                            });
                            let painter =
                                egui_glow::Painter::new(Arc::new(gl), "", None, false).ok()?;
                            Some(OffScreen {
                                painter,
                                size,
                                _surface: surface,
                                _context: context,
                            })
                        }
                    })
                    .expect("a graphics card with EGL")
            }

            /// Draws `layer` with `soft`.
            fn show(&mut self, effects: &GpuEffects, layer: Layer, soft: SoftEffects) {
                self.show_all(effects, vec![layer], soft);
            }

            /// Draws `layers`, which share `soft`.
            fn show_all(&mut self, effects: &GpuEffects, layers: Vec<Layer>, soft: SoftEffects) {
                self.draw(effects, &picture_of(layers, soft));
            }

            /// Draws `picture` as a Vizlet's window does, one pixel to a point.
            pub(crate) fn draw(&mut self, effects: &GpuEffects, picture: &vizlet_picture::Picture) {
                let context = Context::default();
                let [width, height] = self.size.map(|side| side as f32);
                let window = Rect::from_min_size(Pos2::ZERO, vec2(width, height));
                let input = RawInput {
                    screen_rect: Some(window),
                    ..RawInput::default()
                };
                let mut output = context.run_ui(input, |ui| {
                    paint_picture(ui.painter(), window, picture, &Face::bundled);
                });
                let primitives = context.tessellate(output.shapes, 1.0);
                self.painter.clear(self.size, [0.0; 4]);
                for (id, deltas) in output.textures_delta.set.drain() {
                    for delta in deltas {
                        self.painter.set_texture(id, &delta);
                    }
                }
                output.textures_delta.clear();
                let Some(runs) = split(&primitives) else {
                    self.painter.paint_primitives(self.size, 1.0, &primitives);
                    return;
                };
                effects.draw_all(&mut self.painter, &runs, 1.0);
            }

            /// The colour at `x` right and `y` down.
            pub(crate) fn pixel(&self, x: i32, y: i32) -> [u8; 4] {
                let mut pixel = [0; 4];
                let up = self.size[1] as i32 - 1 - y;
                let into = glow::PixelPackData::Slice(Some(&mut pixel));
                // SAFETY: the context is current, and `pixel` has room for the one read.
                unsafe {
                    let gl = self.painter.gl();
                    gl.read_pixels(x, up, 1, 1, glow::RGBA, glow::UNSIGNED_BYTE, into);
                    assert_eq!(gl.get_error(), glow::NO_ERROR);
                }
                pixel
            }
        }

        impl Drop for OffScreen {
            fn drop(&mut self) {
                self.painter.destroy();
            }
        }

        const YELLOW: Rgba = Rgba::opaque(0xFF, 0xF0, 0);
        const SIZE: [u32; 2] = [203, 201];
        const GREEN: [u8; 4] = [0, 0xFF, 0, 0xFF];
        const NOTHING: [u8; 4] = [0; 4];

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn a_fading_window_keeps_as_much_of_colour_and_alpha_and_the_next_frame_is_whole() {
            let mut screen = OffScreen::new(SIZE);
            let mut fading = Fading::NotNeeded;
            let context = Context::default();
            let window = Rect::from_min_size(Pos2::ZERO, vec2(SIZE[0] as f32, SIZE[1] as f32));
            let mut frame = |left: f32| {
                let input = RawInput {
                    screen_rect: Some(window),
                    ..RawInput::default()
                };
                let mut output = context.run_ui(input, |ui| {
                    let half = window.with_max_x(100.0);
                    ui.painter().rect_filled(half, 0.0, Color32::GREEN);
                    // WHY: over the other, which would show through it if each faded by itself.
                    ui.painter().rect_filled(half, 0.0, Color32::GREEN);
                });
                let primitives = context.tessellate(output.shapes, 1.0);
                screen.painter.clear(SIZE, [0.0; 4]);
                let textures = &mut output.textures_delta;
                let painter = &mut screen.painter;
                painter.paint_and_update_textures(SIZE, 1.0, &primitives, textures);
                if left < 1.0 {
                    fading.leave(screen.painter.gl(), SIZE, left).unwrap();
                }
                [screen.pixel(50, 100), screen.pixel(150, 100)]
            };

            assert_eq!(frame(1.0), [GREEN, NOTHING]);
            let [[r, g, b, a], beside] = frame(0.5);
            assert_eq!((r, b, beside), (0, 0, NOTHING));
            assert!(g == a && (127..=128).contains(&a), "{g} {a}");
            assert_eq!(frame(1.0), [GREEN, NOTHING]);
            fading.free(screen.painter.gl());
        }

        // WHY: not a multiple of 16, so the pictures are larger than the window.
        fn screen_for(soft: &[SoftEffects]) -> (OffScreen, GpuEffects) {
            let screen = OffScreen::new(SIZE);
            let needs = soft.iter().map(Needs::of).reduce(Needs::and).unwrap();
            let gl = Arc::clone(screen.painter.gl());
            let effects = GpuEffects::new(gl, SIZE, needs).unwrap();
            (screen, effects)
        }

        fn glows(outer: Option<Glow>, inner: Option<InnerGlow>) -> SoftEffects {
            SoftEffects {
                glow: outer,
                inner_glow: inner,
                ..SoftEffects::NONE
            }
        }

        fn is_yellow([r, g, b, a]: [u8; 4]) -> bool {
            r > 200 && g > 180 && b < 20 && a > 200
        }

        fn is_blue([r, g, b, a]: [u8; 4]) -> bool {
            r < 60 && g < 60 && b > 200 && a > 200
        }

        /// Alan's rounded rectangle as a square from 50 to 150, its outline 5 thick on its edge.
        fn alans(fill: bool, outline: bool) -> Layer {
            let mut shape = square(50.0, 150.0, ORANGE);
            shape.filled = fill;
            if outline {
                shape = outlined(shape, 5.0, Color32::GREEN);
            }
            shape
        }

        fn outlined(layer: Layer, thickness: f32, colour: Color32) -> Layer {
            Layer {
                outline: Some(Outline {
                    thickness,
                    paint: Paint::Solid(colour),
                    align: OutlineAlign::Centre,
                    style: OutlineStyle::Solid,
                    spacing: 4.0,
                }),
                ..layer
            }
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn each_glow_lights_its_own_side_and_the_outline_keeps_its_colour() {
            let (yellow, blue) = (glow(10.0, Some(YELLOW)), inner_glow(25.0, BLUE));
            let (mut screen, effects) = screen_for(&[glows(yellow, blue)]);
            // Alan's six pictures, and both glows at once.
            for (fill, outline) in [(true, true), (true, false), (false, true)] {
                for (outer, inner) in [(yellow, None), (None, blue), (yellow, blue)] {
                    let said = format!("fill {fill}, outline {outline}, {outer:?}, {inner:?}");
                    screen.show(&effects, alans(fill, outline), glows(outer, inner));
                    let (outside, inside) = if outline { (45, 54) } else { (48, 51) };
                    for at in [(outside, 100), (100, outside), (200 - outside, 100)] {
                        let pixel = screen.pixel(at.0, at.1);
                        let as_said = match outer {
                            Some(_) => is_yellow(pixel),
                            None => pixel == NOTHING,
                        };
                        assert!(as_said, "outside at {at:?}: {pixel:?}, {said}");
                    }
                    let own = match fill {
                        true => ORANGE.to_array(),
                        false => NOTHING,
                    };
                    let pixel = screen.pixel(inside, 100);
                    match inner {
                        Some(_) => assert!(is_blue(pixel), "inside: {pixel:?}, {said}"),
                        None => assert_eq!(pixel, own, "inside, {said}"),
                    }
                    if outline {
                        assert_eq!(screen.pixel(50, 100), GREEN, "the outline, {said}");
                    }
                    assert_eq!(screen.pixel(100, 100), own, "the middle, {said}");
                    assert_eq!(screen.pixel(5, 5), NOTHING, "far away, {said}");
                }
            }
            effects.destroy();
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn the_two_glows_are_equally_strong_at_the_same_distance_from_the_edge() {
            let mut outer = glow(16.0, Some(BLUE)).unwrap();
            let mut inner = inner_glow(16.0, BLUE).unwrap();
            (outer.amount, inner.amount) = (1.0, 1.0);
            let soft = glows(Some(outer), Some(inner));
            let (mut screen, effects) = screen_for(&[soft]);
            screen.show(&effects, square(50.0, 150.0, Color32::BLACK), soft);
            for away in [1, 4, 8] {
                let outside = screen.pixel(49 - away, 100)[2];
                let inside = screen.pixel(50 + away, 100)[2];
                assert!(outside.abs_diff(inside) <= 3, "{away}: {outside} {inside}");
            }
            assert!((100..=130).contains(&screen.pixel(49, 100)[2]));
            effects.destroy();
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn a_see_through_fill_changes_neither_glow_and_what_is_not_seen_has_none() {
            let both = glows(glow(10.0, Some(YELLOW)), inner_glow(25.0, BLUE));
            let outer = glows(both.glow, None);
            let (mut screen, effects) = screen_for(&[both]);
            let filled = |alpha: f32| square(50.0, 150.0, ORANGE.gamma_multiply(alpha));
            let mut seen = Vec::new();
            for alpha in [1.0, 0.35] {
                screen.show(&effects, filled(alpha), outer);
                let fill = ORANGE.gamma_multiply(alpha).to_array();
                for inside in [52, 60, 100] {
                    let pixel = screen.pixel(inside, 100);
                    let off = (0..4).map(|channel| pixel[channel].abs_diff(fill[channel]));
                    assert!(off.max() <= Some(1), "no light in it: {pixel:?} {fill:?}");
                }
                let outside = screen.pixel(48, 100);
                screen.show(&effects, filled(alpha), both);
                seen.push((outside, screen.pixel(52, 100)));
            }
            let [(solid, lit), (faint, faint_lit)] = seen[..] else {
                panic!("two");
            };
            assert!(is_yellow(solid) && is_yellow(faint), "{solid:?} {faint:?}");
            assert!(is_blue(lit) && is_blue(faint_lit), "{lit:?} {faint_lit:?}");

            for nothing in [filled(0.0), alans(false, false)] {
                screen.show(&effects, nothing, both);
                for x in [48, 52, 100] {
                    assert_eq!(screen.pixel(x, 100), NOTHING);
                }
            }
            effects.destroy();
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn both_glows_are_as_see_through_as_their_engram() {
            let both = glows(glow(10.0, Some(YELLOW)), inner_glow(25.0, BLUE));
            let (mut screen, effects) = screen_for(&[both]);
            for opacity in [0.5, 0.25] {
                for fade in [false, true] {
                    let mut shape = alans(true, true);
                    if fade {
                        shape.motion.fade = opacity;
                    } else {
                        shape.opacity = opacity;
                    }
                    screen.show(&effects, shape, both);
                    let expected = (opacity * 255.0) as u8;
                    // WHY: not on the outline, which lies on the fill, so both are seen there.
                    for x in [45, 54, 100] {
                        let alpha = screen.pixel(x, 100)[3];
                        assert!(alpha.abs_diff(expected) <= 12, "{x}: {alpha} {expected}");
                    }
                    let light = screen.pixel(54, 100);
                    assert!(light[2].abs_diff(expected) <= 12, "{light:?}");
                }
            }
            effects.destroy();
        }

        fn letter_o() -> Layer {
            let text = Primitive::Text {
                anchor: pos2(100.0, 100.0),
                alignment: Align2::CENTER_CENTER,
                content: "O".to_owned(),
                size: 160.0,
                font: TextFont {
                    bold: true,
                    ..TextFont::default()
                },
                letters: Letters::default(),
                wrap: f32::INFINITY,
                stacked: false,
            };
            layer(text, Color32::WHITE)
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn a_letter_is_lit_inside_its_strokes_and_the_hole_in_an_o_is_outside() {
            let (outer, inner) = (glow(8.0, Some(YELLOW)), inner_glow(4.0, BLUE));
            let (mut screen, effects) = screen_for(&[glows(outer, inner)]);
            screen.show(&effects, letter_o(), SoftEffects::NONE);
            let solid: Vec<i32> = (0..200)
                .filter(|x| screen.pixel(*x, 100)[3] == 255)
                .collect();
            let first = solid[0];
            let last = (first..).find(|x| !solid.contains(&(x + 1))).unwrap();
            let middle = (first + last) / 2;
            assert!(last - first >= 8, "wide enough to tell: {first} {last}");
            assert!(solid.iter().any(|x| *x > last + 20), "it has a hole");

            screen.show(&effects, letter_o(), glows(outer, None));
            for outside in [first - 3, last + 3] {
                let pixel = screen.pixel(outside, 100);
                assert!(pixel[3] > 150 && pixel[2] < 40, "{outside}: {pixel:?}");
            }
            assert_eq!(screen.pixel(middle, 100), [255; 4], "none in the stroke");

            screen.show(&effects, letter_o(), glows(None, inner));
            for edge in [first, last] {
                let pixel = screen.pixel(edge, 100);
                assert!(pixel[0] < 60 && pixel[2] == 255, "{edge}: {pixel:?}");
            }
            assert!(screen.pixel(middle, 100)[0] > 200, "its own colour");
            assert_eq!(screen.pixel(last + 4, 100), NOTHING, "none in the hole");
            effects.destroy();
        }

        fn path(closed: bool) -> Layer {
            let corners = [(50.0, 50.0), (150.0, 50.0), (150.0, 150.0), (50.0, 150.0)];
            let points = corners.map(|(x, y)| starvizion_render::PathPoint {
                at: pos2(x, y),
                bend: 0.0,
            });
            let form = Form::Path {
                parts: vec![points.to_vec()],
                thickness: 5.0,
                closed,
                dashes: None,
            };
            let figure = form.figure(Pos2::ZERO);
            let mut path = layer(Primitive::Figure { figure }, Color32::GREEN);
            path.filled = false;
            path
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn an_open_path_glows_all_around_and_a_closed_one_has_an_inside() {
            let (outer, inner) = (glow(10.0, Some(YELLOW)), inner_glow(10.0, BLUE));
            let (mut screen, effects) = screen_for(&[glows(outer, inner)]);
            // The line down the right side, from 147.5 to 152.5.
            screen.show(&effects, path(false), glows(outer, inner));
            let sides = [145, 154].map(|x| screen.pixel(x, 100));
            assert!(sides.into_iter().all(is_yellow), "both sides: {sides:?}");
            assert_eq!(screen.pixel(150, 100), GREEN);

            screen.show(&effects, path(true), glows(outer, inner));
            let sides = [145, 154].map(|x| screen.pixel(x, 100));
            assert!(is_blue(sides[0]) && is_yellow(sides[1]), "{sides:?}");
            assert_eq!(screen.pixel(150, 100), GREEN);
            assert_eq!(screen.pixel(100, 100), NOTHING);
            effects.destroy();
        }

        /// Two squares on each other, the green one in front, from 90 to 160.
        fn two_squares(alpha: f32) -> Vec<Layer> {
            let green = Color32::GREEN.gamma_multiply(alpha);
            vec![square(40.0, 110.0, ORANGE), square(90.0, 160.0, green)]
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn of_two_engrams_each_has_its_glows_and_the_one_in_front_covers_the_other() {
            let both = glows(glow(6.0, Some(YELLOW)), inner_glow(6.0, BLUE));
            let (mut screen, effects) = screen_for(&[both]);
            screen.show_all(&effects, two_squares(1.0), both);
            for (behind, front) in [((38, 70), (125, 88)), ((38, 60), (161, 130))] {
                for at in [behind, front] {
                    let pixel = screen.pixel(at.0, at.1);
                    assert!(is_yellow(pixel), "around, at {at:?}: {pixel:?}");
                }
            }
            for at in [(41, 70), (91, 130), (91, 100)] {
                let pixel = screen.pixel(at.0, at.1);
                assert!(is_blue(pixel), "inside, at {at:?}: {pixel:?}");
            }
            let fallen = screen.pixel(88, 99);
            assert!(is_yellow(fallen), "the front one's light on the one behind");
            for covered in [(108, 105), (111, 105)] {
                let pixel = screen.pixel(covered.0, covered.1);
                assert_eq!(pixel, GREEN, "nothing of the one behind at {covered:?}");
            }
            effects.destroy();
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn drawings_put_together_to_be_softened_look_as_those_drawn_one_by_one() {
            let both = glows(glow(12.0, Some(YELLOW)), inner_glow(8.0, BLUE));
            // WHY: a blur of next to nothing goes the way of any other.
            let together = SoftEffects {
                blur: soft(0.001),
                ..both
            };
            let (mut screen, effects) = screen_for(&[both, together]);
            for alpha in [1.0, 0.35] {
                let mut layers = two_squares(alpha);
                layers.push(outlined(
                    dot(pos2(60.0, 140.0), 30.0, ORANGE),
                    4.0,
                    Color32::RED,
                ));
                layers[2].filled = false;
                let mut read = |soft| {
                    screen.show_all(&effects, layers.clone(), soft);
                    let at = (0..200).step_by(3);
                    let all = at.clone().flat_map(|x| at.clone().map(move |y| (x, y)));
                    all.map(|(x, y)| ((x, y), screen.pixel(x, y)))
                        .collect::<Vec<_>>()
                };
                for ((at, one), (_, other)) in read(both).into_iter().zip(read(together)) {
                    let off = (0..4).map(|channel| one[channel].abs_diff(other[channel]));
                    assert!(off.max() <= Some(3), "{alpha}, {at:?}: {one:?} {other:?}");
                }
            }
            effects.destroy();
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn a_softened_edge_leaves_no_dark_gap_before_the_light() {
            let outer = glows(glow(10.0, Some(YELLOW)), None);
            let blurred = SoftEffects {
                blur: soft(12.0),
                ..outer
            };
            let faded = SoftEffects {
                edge_fade: soft(12.0),
                ..outer
            };
            let (mut screen, effects) = screen_for(&[blurred, faded]);
            for soft in [blurred, faded] {
                screen.show(&effects, square(50.0, 150.0, ORANGE), soft);
                for x in 48..=100 {
                    let pixel = screen.pixel(x, 100);
                    assert!(pixel[3] > 225, "{x}: {pixel:?} with {soft:?}");
                }
                screen.show(&effects, alans(false, true), soft);
                let inside = screen.pixel(75, 100);
                assert_eq!(inside, NOTHING, "an outline's inside stays dark");
            }
            effects.destroy();
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn a_glow_is_even_all_round_in_its_colour_or_the_drawings_own() {
            let (mut screen, effects) = screen_for(&[glows(glow(8.0, None), None)]);
            let red = square(80.0, 120.0, Color32::RED);
            for size in [8.0, 40.0] {
                for colour in [None, Some(BLUE)] {
                    let mut light = glow(size, colour).unwrap();
                    light.amount = 1.0;
                    screen.show(&effects, red.clone(), glows(Some(light), None));
                    assert_eq!(screen.pixel(100, 100), [255, 0, 0, 255], "the drawing");
                    let near = screen.pixel(122, 100);
                    let (lit, dark) = match colour {
                        None => (near[0], near[2]),
                        Some(_) => (near[2], near[0]),
                    };
                    assert!(lit > 60 && lit < 200 && dark == 0, "{size}: {near:?}");
                    assert!(near[3].abs_diff(lit) <= 1, "premultiplied: {near:?}");
                    let sides = [(77, 100), (100, 77), (100, 122)];
                    for side in sides.map(|(x, y)| screen.pixel(x, y)[3]) {
                        assert!(side.abs_diff(near[3]) <= 6, "{side} {near:?}");
                    }
                    assert_eq!(screen.pixel(2, 2), NOTHING, "nothing far away");
                }
            }

            // At the window's edge the light is as strong as in the middle of a drawing.
            let mut light = glow(8.0, None).unwrap();
            light.amount = 1.0;
            let light = glows(Some(light), None);
            let rect = Rect::from_min_max(pos2(100.0, -20.0), pos2(300.0, 50.0));
            let corner_radius = 0.0;
            let over = Primitive::Rectangle {
                rect,
                corner_radius,
            };
            screen.show(&effects, layer(over, Color32::RED), light);
            let (inside, edge) = (screen.pixel(150, 52)[3], screen.pixel(202, 52)[3]);
            assert!(inside > 60 && inside.abs_diff(edge) <= 2, "{inside} {edge}");

            // Two glows, one after the other: the second has nothing left of the first.
            let layers = [30.0, 140.0].map(|left| {
                let rect = Rect::from_min_size(pos2(left, 90.0), vec2(20.0, 20.0));
                let corner_radius = 0.0;
                let small = Primitive::Rectangle {
                    rect,
                    corner_radius,
                };
                layer(small, Color32::RED)
            });
            let mut picture = picture_of(layers.to_vec(), light);
            let mut other = light;
            other.glow.as_mut().unwrap().amount = 0.99;
            picture.soft = vec![(0..1, light), (1..2, other)];
            screen.draw(&effects, &picture);
            let (first, second) = (screen.pixel(52, 100), screen.pixel(162, 100));
            assert!(first[3] > 60, "{first:?}");
            assert!(first[3].abs_diff(second[3]) <= 2, "{first:?} {second:?}");
            assert_eq!(screen.pixel(95, 100), NOTHING);
            effects.destroy();
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn the_light_around_a_dashed_outline_follows_the_edge_and_not_each_dash() {
            let both = glows(glow(10.0, Some(YELLOW)), inner_glow(10.0, BLUE));
            let (mut screen, effects) = screen_for(&[both]);
            for style in [OutlineStyle::Dashed, OutlineStyle::Dotted] {
                let mut shape = alans(false, true);
                shape.outline.as_mut().unwrap().style = style;
                screen.show(&effects, shape, both);
                let along = (70..130).map(|y| [45, 54, 50].map(|x| screen.pixel(x, y)));
                let along: Vec<_> = along.collect();
                for [outside, inside, _] in &along {
                    assert!(is_yellow(*outside), "{style:?}: {outside:?}");
                    assert!(is_blue(*inside), "{style:?}: {inside:?}");
                }
                let dashes = along.iter().filter(|[_, _, on]| *on == GREEN).count();
                assert!((5..55).contains(&dashes), "{style:?}: {dashes} of 60");
            }
            effects.destroy();
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn a_shadow_lies_under_the_light_and_neither_changes_the_other() {
            let outer = glows(glow(10.0, Some(YELLOW)), None);
            let (mut screen, effects) = screen_for(&[outer]);
            let mut shape = square(50.0, 120.0, ORANGE);
            shape.shadow = Some(starvizion_render::Shadow {
                offset: vec2(50.0, 0.0),
                color: Color32::RED,
            });
            screen.show(&effects, shape, outer);
            assert_eq!(screen.pixel(100, 80), ORANGE.to_array());
            assert!(is_yellow(screen.pixel(122, 80)), "the light on the shadow");
            assert_eq!(screen.pixel(150, 80), [255, 0, 0, 255], "the shadow");
            assert_eq!(screen.pixel(175, 80), NOTHING, "no light around it");
            effects.destroy();
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn a_round_edge_has_no_dim_ring_between_the_drawing_and_its_light() {
            let light = glows(glow(12.0, Some(YELLOW)), None);
            let (mut screen, effects) = screen_for(&[light]);
            screen.show(&effects, dot(pos2(100.0, 100.0), 30.3, ORANGE), light);
            for x in 64..136 {
                for y in 64..136 {
                    let away = (vec2(x as f32, y as f32) - vec2(99.5, 99.5)).length();
                    let pixel = screen.pixel(x, y);
                    assert!(away > 33.0 || pixel[3] >= 252, "{x}, {y}: {pixel:?}");
                }
            }
            effects.destroy();
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn a_fade_and_a_blur_go_by_the_edges_however_solid_the_drawing_is() {
            let fade = SoftEffects {
                edge_fade: soft(12.0),
                ..SoftEffects::NONE
            };
            let blur = SoftEffects {
                blur: soft(12.0),
                ..SoftEffects::NONE
            };
            let inner = glows(None, inner_glow(12.0, BLUE));
            let (mut screen, effects) = screen_for(&[inner, fade, blur]);
            for alpha in [255, 100] {
                let share = |of: u8| f32::from(of) / f32::from(alpha);
                let red = Color32::from_rgba_unmultiplied(0xFF, 0, 0, alpha);
                screen.show(&effects, square(60.0, 140.0, red), fade);
                let (edge, further) = (screen.pixel(61, 100), screen.pixel(66, 100));
                assert!(share(edge[3]) < 0.4, "{edge:?}");
                assert!(further[3] > edge[3], "{further:?} {edge:?}");
                assert!(further[0].abs_diff(further[3]) <= 1, "premultiplied");
                assert!(screen.pixel(100, 100)[3].abs_diff(alpha) <= 1);
                assert_eq!(screen.pixel(57, 100), NOTHING);

                screen.show(&effects, square(60.0, 140.0, red), blur);
                let (inside, outside) = (screen.pixel(62, 100), screen.pixel(57, 100));
                assert!(share(inside[3]) > 0.5 && share(inside[3]) < 0.8);
                assert!(share(outside[3]) > 0.2 && share(outside[3]) < 0.5);
                assert!(outside[0].abs_diff(outside[3]) <= 1, "premultiplied");
                assert!(screen.pixel(100, 100)[3].abs_diff(alpha) <= 1);
                assert_eq!(screen.pixel(20, 100), NOTHING, "nothing far away");
            }

            // A drawing that goes on past the window's edge has no edge there.
            for soft in [inner, fade, blur] {
                let rect = Rect::from_min_max(pos2(100.0, 50.0), pos2(300.0, 150.0));
                let corner_radius = 0.0;
                let over = Primitive::Rectangle {
                    rect,
                    corner_radius,
                };
                screen.show(&effects, layer(over, Color32::RED), soft);
                let [r, _, b, a] = screen.pixel(202, 100);
                assert!(r >= 254 && b <= 1 && a >= 254, "{r} {b} {a}");
            }
            effects.destroy();
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn thin_lines_and_words_stay_with_every_effect_and_nothing_is_brighter_than_it_is_solid() {
            let all = SoftEffects {
                glow: glow(8.0, None),
                inner_glow: inner_glow(4.0, BLUE),
                edge_fade: soft(4.0),
                blur: soft(2.0),
                shadow_blur: None,
                ..SoftEffects::NONE
            };
            let fade = SoftEffects {
                edge_fade: soft(12.0),
                ..SoftEffects::NONE
            };
            let (mut screen, effects) = screen_for(&[fade, all]);
            let line = Form::Line {
                start: pos2(30.0, 40.0),
                end: pos2(30.0, 160.0),
                thickness: 3.0,
                bend: 0.0,
                caps: starvizion_render::Caps::Flat,
                dashes: None,
            };
            let figure = line.figure(Pos2::ZERO);
            let line = layer(Primitive::Figure { figure }, Color32::WHITE);
            let mut words = letter_o();
            if let Primitive::Text { content, size, .. } = &mut words.primitive {
                (*content, *size) = ("HILL".to_owned(), 24.0);
            }
            for soft in [fade, all] {
                screen.show_all(&effects, vec![line.clone(), words.clone()], soft);
                assert!(screen.pixel(30, 100)[3] > 150, "the line");
                let row = (60..140).map(|x| screen.pixel(x, 100));
                let mut strongest = 0;
                for [r, g, b, a] in row {
                    assert!(r.max(g).max(b) <= a.saturating_add(1), "premultiplied");
                    strongest = strongest.max(a);
                }
                assert!(strongest > 150, "the words: {strongest}");
                assert_eq!(screen.pixel(190, 10), NOTHING, "nothing far away");
            }
            effects.destroy();
        }

        fn blending(blend: BlendMode) -> SoftEffects {
            SoftEffects {
                blend,
                ..SoftEffects::NONE
            }
        }

        const MODES: [BlendMode; 3] = [BlendMode::Add, BlendMode::Screen, BlendMode::Multiply];

        fn near(shown: [u8; 4], expected: [u8; 4]) -> bool {
            (shown.iter().zip(expected)).all(|(shown, expected)| shown.abs_diff(expected) <= 2)
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn each_mode_mixes_with_what_is_behind_it_and_changes_nothing_where_that_is_nothing() {
            let (mut screen, effects) = screen_for(&MODES.map(blending));
            let behind = Color32::from_rgb(200, 100, 50);
            let front = Color32::from_rgb(100, 200, 50);
            let faint = Color32::from_rgba_unmultiplied(100, 200, 50, 128);
            for (mode, solid, half) in [
                (BlendMode::Add, [255, 255, 100, 255], [250, 200, 75, 255]),
                (BlendMode::Screen, [222, 222, 90, 255], [211, 161, 70, 255]),
                (BlendMode::Multiply, [78, 78, 10, 255], [139, 89, 30, 255]),
            ] {
                for (colour, expected) in [(front, solid), (faint, half)] {
                    let layers = vec![square(50.0, 110.0, behind), square(80.0, 150.0, colour)];
                    let mut picture = picture_of(layers, blending(mode));
                    picture.soft[0].0 = 1..2;
                    screen.draw(&effects, &picture);
                    let mixed = screen.pixel(95, 95);
                    assert!(near(mixed, expected), "{mode:?}: {mixed:?}");
                    assert_eq!(screen.pixel(60, 60), [200, 100, 50, 255], "not on it");
                    let alone = screen.pixel(130, 130);
                    assert!(near(alone, colour.to_array()), "{mode:?}: {alone:?}");
                    assert_eq!(screen.pixel(170, 170), NOTHING);
                }
            }
            effects.destroy();
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn a_glow_and_a_blend_mode_stop_at_the_edges_of_their_synapse_upright_and_turned() {
            let lights = glows(glow(30.0, None), None);
            let add = blending(BlendMode::Add);
            let (mut screen, effects) = screen_for(&[lights, add]);
            let frame = Rect::from_min_max(pos2(60.0, 60.0), pos2(140.0, 140.0));
            let middle = frame.center();
            let turned = Cut::rect(frame).moved(|corner| {
                let turn = eframe::egui::emath::Rot2::from_angle(std::f32::consts::FRAC_PI_4);
                middle + turn * (corner - middle)
            });
            for soft in [lights, add] {
                let show = |screen: &mut OffScreen, cut: Option<Cut>| {
                    let mut inside = square(85.0, 115.0, ORANGE);
                    if soft == add {
                        inside = square(20.0, 180.0, ORANGE);
                    }
                    inside.cut = cut;
                    screen.show(&effects, inside, soft);
                };
                show(&mut screen, None);
                let whole = [screen.pixel(70, 100), screen.pixel(100, 100)];
                assert!(
                    screen.pixel(57, 100)[3] > 0,
                    "without a cut it goes further"
                );

                show(&mut screen, Some(Cut::rect(frame)));
                let cut = [screen.pixel(70, 100), screen.pixel(100, 100)];
                assert_eq!(cut, whole, "inside nothing changes");
                for (x, y) in [(58, 100), (142, 100), (100, 58), (100, 142), (20, 20)] {
                    assert_eq!(screen.pixel(x, y), NOTHING, "{x}, {y}");
                }

                // Its corners are now 56.6 from the middle, straight up, down and to the sides.
                show(&mut screen, Some(turned.clone()));
                assert_eq!(screen.pixel(70, 100), whole[0]);
                assert!(screen.pixel(55, 100)[3] > 0, "into its corner");
                for (x, y) in [(66, 66), (134, 66), (66, 134), (134, 134), (41, 100)] {
                    assert_eq!(screen.pixel(x, y), NOTHING, "{x}, {y}");
                }
            }
            effects.destroy();
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn engrams_of_one_glia_light_each_other_up_and_nothing_is_brighter_than_it_is_solid() {
            let (mut screen, effects) = screen_for(&MODES.map(blending));
            let dim = Color32::from_rgb(100, 40, 0);
            let three = || vec![square(50.0, 150.0, dim); 3];
            screen.show_all(&effects, three(), blending(BlendMode::Add));
            assert!(near(screen.pixel(100, 100), [255, 120, 0, 255]));
            let faint = Color32::from_rgba_unmultiplied(255, 255, 255, 100);
            for mode in MODES {
                let layers = vec![square(50.0, 150.0, faint); 3];
                screen.show_all(&effects, layers, blending(mode));
                let [r, g, b, a] = screen.pixel(100, 100);
                assert!(r.max(g).max(b) <= a.saturating_add(1), "{mode:?}");
                assert!(a > 100, "{mode:?}: more solid than one");
            }
            effects.destroy();
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn an_engram_is_mixed_with_its_glow_and_its_blur_and_never_with_its_own_shadow() {
            let glowing = SoftEffects {
                glow: glow(12.0, Some(Rgba::opaque(0, 200, 0))),
                blend: BlendMode::Add,
                ..SoftEffects::NONE
            };
            let blurred = SoftEffects {
                blur: soft(6.0),
                edge_fade: soft(4.0),
                shadow_blur: soft(6.0),
                ..glowing
            };
            let multiply = blending(BlendMode::Multiply);
            let (mut screen, effects) = screen_for(&[glowing, blurred, multiply]);
            let red = Color32::from_rgb(200, 0, 0);
            for soft in [glowing, blurred] {
                let layers = vec![square(20.0, 180.0, red), square(80.0, 120.0, ORANGE)];
                let mut picture = picture_of(layers, soft);
                picture.soft[0].0 = 1..2;
                screen.draw(&effects, &picture);
                let lit = screen.pixel(76, 100);
                assert!(lit[0] >= 200 && lit[1] > 60, "light added to red: {lit:?}");
                assert!(near(screen.pixel(100, 100), [255, 0x70, 0, 255]));
                assert!(near(screen.pixel(25, 25), [200, 0, 0, 255]), "far from it");
            }

            let mut shaded = square(50.0, 120.0, ORANGE);
            shaded.shadow = Some(starvizion_render::Shadow {
                offset: vec2(30.0, 30.0),
                color: Color32::BLACK,
            });
            screen.show(&effects, shaded, multiply);
            let on_its_shadow = screen.pixel(100, 100);
            assert!(
                near(on_its_shadow, [255, 0x70, 0, 255]),
                "{on_its_shadow:?}"
            );
            assert_eq!(screen.pixel(140, 140), [0, 0, 0, 255], "the shadow");
            effects.destroy();
        }

        #[test]
        #[ignore = "measures how long the graphics card takes; run it with --release and --nocapture"]
        fn what_blend_modes_cost() {
            let glowing = |blend| SoftEffects {
                glow: glow(8.0, None),
                ..blending(blend)
            };
            let kinds = [
                ("nothing", SoftEffects::NONE),
                ("Add", blending(BlendMode::Add)),
                ("Multiply", blending(BlendMode::Multiply)),
                ("outer 8", glowing(BlendMode::Normal)),
                ("outer 8, Add", glowing(BlendMode::Add)),
            ];
            for size in [[300, 300], [1920, 1080]] {
                let mut screen = OffScreen::new(size);
                let needs = kinds.iter().map(|(_, soft)| Needs::of(soft));
                let gl = Arc::clone(screen.painter.gl());
                let gpu = GpuEffects::new(gl, size, needs.reduce(Needs::and).unwrap()).unwrap();
                let middle = pos2(size[0] as f32 / 2.0, size[1] as f32 / 2.0);
                for (layout, count, radius) in [
                    ("20 dots on each other", 20, 10.0),
                    ("100 dots on each other", 100, 10.0),
                    ("100 large ones on each other", 100, 140.0),
                ] {
                    for (name, soft) in kinds {
                        let picture = picture_of(vec![dot(middle, radius, ORANGE); count], soft);
                        let mut started = std::time::Instant::now();
                        for frame in 0..40 {
                            if frame == 10 {
                                started = std::time::Instant::now();
                            }
                            screen.draw(&gpu, &picture);
                            screen.pixel(0, 0);
                        }
                        let each = started.elapsed().as_secs_f64() * 1000.0 / 30.0;
                        println!("{size:?}, {layout}, {name}: {each:.2} ms a frame");
                    }
                }
                gpu.destroy();
            }
        }

        #[test]
        #[ignore = "measures how long the graphics card takes; run it with --release and --nocapture"]
        fn what_glows_cost() {
            let with = |change: &dyn Fn(&mut SoftEffects)| {
                let mut soft = SoftEffects::NONE;
                change(&mut soft);
                soft
            };
            let effects = [
                ("nothing", SoftEffects::NONE),
                ("outer 8", with(&|s| s.glow = glow(8.0, None))),
                ("outer 100", with(&|s| s.glow = glow(100.0, None))),
                ("inner 8", with(&|s| s.inner_glow = inner_glow(8.0, BLUE))),
                ("both 8", glows(glow(8.0, None), inner_glow(8.0, BLUE))),
                (
                    "all four 8",
                    SoftEffects {
                        glow: glow(8.0, None),
                        inner_glow: inner_glow(8.0, BLUE),
                        edge_fade: soft(8.0),
                        blur: soft(8.0),
                        shadow_blur: None,
                        ..SoftEffects::NONE
                    },
                ),
            ];
            for size in [[300, 300], [1920, 1080]] {
                let mut screen = OffScreen::new(size);
                let needs = effects.iter().map(|(_, soft)| Needs::of(soft));
                let gl = Arc::clone(screen.painter.gl());
                let gpu = GpuEffects::new(gl, size, needs.reduce(Needs::and).unwrap()).unwrap();
                let window = vec2(size[0] as f32, size[1] as f32);
                for (layout, count, piled) in [
                    ("1 dot", 1, false),
                    ("100 dots, 10 by 10", 100, false),
                    ("20 dots on each other", 20, true),
                    ("100 dots on each other", 100, true),
                ] {
                    let place = |number: usize| {
                        let number = if piled { 0 } else { number };
                        let at = vec2((number % 10) as f32, (number / 10) as f32) / 10.0;
                        dot((at * window + vec2(15.0, 15.0)).to_pos2(), 10.0, ORANGE)
                    };
                    for (name, soft) in effects {
                        let picture = picture_of((0..count).map(place).collect(), soft);
                        let mut started = std::time::Instant::now();
                        for frame in 0..60 {
                            if frame == 10 {
                                started = std::time::Instant::now();
                            }
                            screen.draw(&gpu, &picture);
                            screen.pixel(0, 0);
                        }
                        let each = started.elapsed().as_secs_f64() * 1000.0 / 50.0;
                        println!("{size:?}, {layout}, {name}: {each:.2} ms a frame");
                    }
                }
                gpu.destroy();
            }
        }
    }
}
