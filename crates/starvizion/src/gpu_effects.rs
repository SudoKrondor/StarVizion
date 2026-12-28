//! What a Glia does to a drawing that egui cannot draw: its glow (D70). A Vizlet's own window draws it on
//! the graphics card with OpenGL (`own_window.rs`), by the method the trial found
//! (`docs/glow-blur-trial.md`): the drawing goes into a picture off screen, the card blurs that, and both
//! go into the window, the light under the drawing.
//!
//! [`vizlet_windows::draw`](crate::vizlet_windows::draw) puts a mark before and after the shapes of a drawing
//! that glows ([`begin`], [`end`]); [`split`] finds them again among what egui made of the shapes. A
//! window in which nothing glows makes no picture and draws as if none of this were here.
//!
//! Every picture holds premultiplied colour, so a see-through edge never darkens.
#![expect(
    unsafe_code,
    reason = "every OpenGL call is unsafe in glow; they are kept in this module (D70)"
)]

use std::sync::Arc;

use eframe::egui::{
    ClippedPrimitive, PaintCallback, Pos2, Rect, Shape,
    epaint::{Primitive, Vertex},
};
use eframe::egui_glow::{self, ShaderVersion};
use eframe::glow::{self, HasContext as _, PixelUnpackData};

use crate::vizlet_picture::Glow;

/// A place among a window's shapes.
enum Mark {
    /// What follows glows.
    Begin(Glow),
    End,
}

/// The shape that says that those after it glow. `window` is all of the window.
pub fn begin(window: Rect, glow: Glow) -> Shape {
    mark(window, Mark::Begin(glow))
}

/// The shape that ends what [`begin`] began.
pub fn end(window: Rect) -> Shape {
    mark(window, Mark::End)
}

// WHY: a paint callback is the one shape egui hands on as it is, in its place among the others. It is
// never called: `split` takes it out.
fn mark(window: Rect, mark: Mark) -> Shape {
    Shape::Callback(PaintCallback {
        rect: window,
        callback: Arc::new(mark),
    })
}

/// What a window draws, back to front, cut at the marks: the glow of each run, if it has one. `None` if
/// there are no marks.
pub fn split(primitives: &[ClippedPrimitive]) -> Option<Vec<(Option<Glow>, &[ClippedPrimitive])>> {
    let mark_of = |primitive: &ClippedPrimitive| match &primitive.primitive {
        Primitive::Callback(callback) => match callback.callback.downcast_ref()? {
            Mark::Begin(glow) => Some(Some(*glow)),
            Mark::End => Some(None),
        },
        Primitive::Mesh(_) => None,
    };
    let mut runs = Vec::new();
    let (mut glow, mut from) = (None, 0);
    for (at, primitive) in primitives.iter().enumerate() {
        if let Some(next) = mark_of(primitive) {
            runs.push((glow, &primitives[from..at]));
            (glow, from) = (next, at + 1);
        }
    }
    if from == 0 {
        return None;
    }
    runs.push((glow, &primitives[from..]));
    runs.retain(|(_, run)| !run.is_empty());
    Some(runs)
}

/// The most a blur's sigma may be, in pixels of the picture it runs on: larger blurs run on a picture
/// halved until they fit, so a large glow costs little more than a small one.
const MAX_SIGMA: f32 = 4.0;
const MOST_HALVINGS: usize = 4;
/// Pictures are a multiple of this many pixels wide and high, so each halving is exact.
const ALIGN: i32 = 1 << MOST_HALVINGS;

/// How a glow is blurred: how often the picture is halved first, and the sigma there.
fn halvings(mut sigma: f32) -> (usize, f32) {
    let mut halvings = 0;
    while sigma > MAX_SIGMA && halvings < MOST_HALVINGS {
        halvings += 1;
        sigma /= 2.0;
    }
    (halvings, sigma)
}

/// A part of a picture in its pixels, from the bottom left as OpenGL counts: left, bottom, right, top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Region([i32; 4]);

impl Region {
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
}

/// What is to be freed again.
#[derive(Default)]
struct Objects {
    vertices: Option<glow::VertexArray>,
    copy: Option<glow::Program>,
    blur: Option<glow::Program>,
    glow: Option<glow::Program>,
    levels: Vec<Level>,
}

impl GpuEffects {
    /// For a window of `size` pixels, whose context `gl` is.
    ///
    /// # Errors
    ///
    /// If the graphics card cannot do it.
    pub fn new(gl: Arc<glow::Context>, size: [u32; 2]) -> Result<GpuEffects, String> {
        let mut effects = GpuEffects {
            gl,
            objects: Objects::default(),
            size,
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

    fn make(&mut self) -> Result<(), String> {
        let (gl, objects) = (&*self.gl, &mut self.objects);
        // SAFETY: the caller has this context current, as for every call in this module.
        objects.vertices = Some(unsafe { gl.create_vertex_array() }?);
        objects.copy = Some(program(gl, COPY)?);
        objects.blur = Some(program(gl, BLUR)?);
        objects.glow = Some(program(gl, GLOW)?);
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
        Ok(())
    }

    /// Draws `primitives` into the window with `glow` around them, over what is there. `scale` is how many
    /// pixels a point has.
    pub fn draw(
        &self,
        painter: &mut egui_glow::Painter,
        (primitives, glow): (&[ClippedPrimitive], Glow),
        scale: f32,
    ) {
        let size = self.size.map(|side| side as i32);
        let Some(drawn) = Region::drawn(primitives, size, scale) else {
            return;
        };
        let levels = &self.objects.levels;
        let whole = levels[0].drawing.size;
        // WHY: the mockup's size is a CSS blur radius, twice the sigma.
        let (halvings, sigma) = halvings(glow.size * scale / 2.0);
        // WHY: the last term is for the pixels around that a halving and its smoothing take in.
        let reach = ((3.0 * sigma).ceil() as i32 + 4) << halvings;
        // WHY: the pictures still hold the drawing before outside of `work`. Nothing of that gets into the
        // glow, which reads at most `reach` further for each of its two passes.
        let work = drawn.grown(3 * reach, whole);

        self.clear(&levels[0].drawing, work);
        painter.paint_primitives(self.size, scale, primitives);
        // WHY: past the window's edge the drawing goes on as it is at the edge; the picture is a little
        // larger than the window, and empty there.
        let inside = [0, 1].map(|side| (size[side] as f32 - 0.5) / whole[side] as f32);
        let limit = |level: usize| if level == 0 { inside } else { [1.0; 2] };
        for level in 1..=halvings {
            let (from, to) = (&levels[level - 1].drawing, &levels[level].drawing);
            self.target(to, work.halved(level));
            self.pass(self.objects.copy, &[("picture", from)], |gl, at| {
                let [x, y] = limit(level - 1);
                // SAFETY: as in `make`.
                unsafe { gl.uniform_2_f32(at("limit").as_ref(), x, y) }
            });
        }
        let level = &levels[halvings];
        for (from, to, direction, limit) in [
            (&level.drawing, &level.across, [1.0, 0.0], limit(halvings)),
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
        self.show(
            &levels[0].drawing,
            &level.blurred,
            glow,
            drawn.grown(reach, size),
        );
    }

    /// Puts the light of `around` and then `drawing` over what the window has in `region`.
    fn show(&self, drawing: &Picture, around: &Picture, glow: Glow, region: Region) {
        // SAFETY: as in `make`.
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            // WHY: as large as the pictures, which a window can be a little smaller than, so that a
            // pixel of theirs is a pixel of the window.
            let [width, height] = drawing.size;
            self.gl.viewport(0, 0, width, height);
        }
        self.only(region);
        let pictures = [("drawing", drawing), ("around", around)];
        self.pass(self.objects.glow, &pictures, |gl, at| {
            let colour = glow.colour.map_or([0.0, 0.0, 0.0, 1.0], |colour| {
                [colour.r, colour.g, colour.b, colour.a].map(|channel| f32::from(channel) / 255.0)
            });
            let [r, g, b, a] = colour;
            // SAFETY: as in `make`.
            unsafe {
                gl.uniform_1_f32(at("amount").as_ref(), glow.amount * a);
                gl.uniform_3_f32(at("picked").as_ref(), r, g, b);
                gl.uniform_1_i32(at("own").as_ref(), i32::from(glow.colour.is_none()));
                gl.enable(glow::BLEND);
                gl.blend_equation(glow::FUNC_ADD);
                gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            }
        });
        // WHY: an attribute array left bound would be egui's to trip over.
        // SAFETY: as in `make`.
        unsafe {
            self.gl.bind_vertex_array(None);
            self.gl.disable(glow::SCISSOR_TEST);
        }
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
            for program in [objects.copy, objects.blur, objects.glow] {
                program.inspect(|&program| gl.delete_program(program));
            }
            objects
                .vertices
                .inspect(|&vertices| gl.delete_vertex_array(vertices));
        }
    }
}

fn picture(gl: &glow::Context, size: [i32; 2]) -> Result<Picture, String> {
    // SAFETY: as in `GpuEffects::make`.
    unsafe {
        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        // WHY: 16 bits a channel, because a wide, faint glow shows steps with 8.
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA16F as i32,
            size[0],
            size[1],
            0,
            glow::RGBA,
            glow::HALF_FLOAT,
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

/// The drawing over its light.
const GLOW: &str = "
uniform sampler2D drawing;
uniform sampler2D around;
uniform float amount;
uniform vec3 picked;
uniform int own;
in vec2 uv;
out vec4 colour;
void main() {
    vec4 top = texture(drawing, uv);
    vec4 soft = texture(around, uv);
    float strength = min(soft.a * amount, 1.0);
    vec3 light = own == 1 ? (soft.a > 0.0 ? soft.rgb / soft.a : vec3(0.0)) : picked;
    colour = top + vec4(light * strength, strength) * (1.0 - top.a);
}";

#[cfg(test)]
mod tests {
    use eframe::egui::{Color32, Context, Painter, RawInput, pos2, vec2};
    use starvizion_model::SynapseId;

    use super::*;

    fn glow(size: f32) -> Glow {
        Glow {
            from: SynapseId::generate(),
            amount: 1.0,
            size,
            colour: None,
        }
    }

    const SIDE: f32 = 200.0;

    /// What egui makes of what `draw` paints in a window of 200 by 200, two pixels to a point if
    /// `scale` is 2.
    fn made(scale: f32, draw: impl Fn(&Painter, Rect)) -> (Vec<ClippedPrimitive>, Context) {
        let context = Context::default();
        let window = Rect::from_min_size(Pos2::ZERO, vec2(SIDE, SIDE));
        let input = RawInput {
            screen_rect: Some(window),
            ..RawInput::default()
        };
        let mut output = context.run_ui(input, |ui| draw(ui.painter(), window));
        output.textures_delta.clear();
        (context.tessellate(output.shapes, scale), context)
    }

    fn square(painter: &Painter, from: f32, to: f32) {
        let rect = Rect::from_min_max(pos2(from, from), pos2(to, to));
        painter.rect_filled(rect, 0.0, Color32::WHITE);
    }

    #[test]
    fn shapes_without_a_mark_are_not_split() {
        let (primitives, _) = made(1.0, |painter, _| square(painter, 10.0, 20.0));
        assert!(!primitives.is_empty());
        assert!(split(&primitives).is_none());
    }

    #[test]
    fn what_glows_is_found_between_its_marks_in_its_place() {
        let light = glow(8.0);
        let (primitives, _) = made(1.0, |painter, window| {
            square(painter, 10.0, 20.0);
            painter.add(begin(window, light));
            square(painter, 30.0, 40.0);
            painter.add(end(window));
            painter.add(begin(window, light));
            painter.add(end(window));
            square(painter, 50.0, 60.0);
        });
        let runs = split(&primitives).unwrap();
        let glows: Vec<Option<Glow>> = runs.iter().map(|(glow, _)| *glow).collect();
        assert_eq!(glows, [None, Some(light), None], "nothing drawn, no run");
        let drawn = Region::drawn(runs[1].1, [200, 200], 1.0).unwrap();
        let Region([left, bottom, right, top]) = drawn;
        assert!((28..=30).contains(&left) && (40..=42).contains(&right));
        assert!((158..=160).contains(&bottom) && (170..=172).contains(&top));
    }

    #[test]
    fn a_drawing_outside_the_window_is_nowhere_and_one_over_its_edge_stops_there() {
        let (outside, _) = made(1.0, |painter, _| {
            painter.add(Shape::mesh(eframe::egui::Mesh::default()));
        });
        assert_eq!(Region::drawn(&outside, [200, 200], 1.0), None);
        let (over, _) = made(2.0, |painter, _| square(painter, 150.0, 400.0));
        let Region([left, bottom, right, top]) = Region::drawn(&over, [400, 400], 2.0).unwrap();
        assert!((298..=300).contains(&left), "{left}");
        assert_eq!((bottom, right), (0, 400));
        assert!((100..=102).contains(&top), "{top}");
    }

    #[test]
    fn a_large_glow_is_blurred_on_a_smaller_picture() {
        assert_eq!(halvings(4.0), (0, 4.0));
        assert_eq!(halvings(10.0), (2, 2.5));
        assert_eq!(halvings(200.0), (4, 12.5), "no smaller than that");
        let region = Region([3, 5, 17, 20]);
        assert_eq!(region.halved(2), Region([0, 1, 5, 5]));
        assert_eq!(region.grown(10, [24, 200]), Region([0, 0, 24, 30]));
    }

    /// A window's worth of OpenGL without a window, on the first graphics card that gives one.
    #[cfg(target_os = "linux")]
    struct OffScreen {
        painter: egui_glow::Painter,
        size: [u32; 2],
        // WHY: only kept: the painter draws while they live.
        _surface: glutin::api::egl::surface::Surface<glutin::surface::PbufferSurface>,
        _context: glutin::api::egl::context::PossiblyCurrentContext,
    }

    #[cfg(target_os = "linux")]
    impl OffScreen {
        fn new(size: [u32; 2]) -> OffScreen {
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
                        let surface = display.create_pbuffer_surface(&config, &attributes).ok()?;
                        let context = context.make_current(&surface).ok()?;
                        let gl = glow::Context::from_loader_function_cstr(|name| {
                            display.get_proc_address(name)
                        });
                        println!("on {}", gl.get_parameter_string(glow::RENDERER));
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

        /// Draws `shapes` as a Vizlet's window does, one pixel to a point.
        fn draw(&mut self, effects: &GpuEffects, shapes: impl Fn(&Painter, Rect)) {
            let context = Context::default();
            let [width, height] = self.size.map(|side| side as f32);
            let window = Rect::from_min_size(Pos2::ZERO, vec2(width, height));
            let input = RawInput {
                screen_rect: Some(window),
                ..RawInput::default()
            };
            let mut output = context.run_ui(input, |ui| shapes(ui.painter(), window));
            let primitives = context.tessellate(output.shapes, 1.0);
            self.painter.clear(self.size, [0.0; 4]);
            for (id, deltas) in output.textures_delta.set.drain() {
                for delta in deltas {
                    self.painter.set_texture(id, &delta);
                }
            }
            output.textures_delta.clear();
            for (glow, run) in split(&primitives).unwrap() {
                match glow {
                    Some(glow) => effects.draw(&mut self.painter, (run, glow), 1.0),
                    None => self.painter.paint_primitives(self.size, 1.0, run),
                }
            }
        }

        /// The colour at `x` right and `y` down.
        fn pixel(&self, x: i32, y: i32) -> [u8; 4] {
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

    #[cfg(target_os = "linux")]
    impl Drop for OffScreen {
        fn drop(&mut self) {
            self.painter.destroy();
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "needs a graphics card, which the build server has none of"]
    fn a_glow_is_light_around_the_drawing_in_its_colour_or_the_one_picked() {
        // WHY: not a multiple of 16, so the pictures are larger than the window.
        let mut screen = OffScreen::new([203, 201]);
        let effects = GpuEffects::new(Arc::clone(screen.painter.gl()), screen.size).unwrap();
        let red = |painter: &Painter| {
            let rect = Rect::from_min_max(pos2(80.0, 80.0), pos2(120.0, 120.0));
            painter.rect_filled(rect, 0.0, Color32::RED);
        };
        let blue = starvizion_model::Rgba::opaque(0, 0, 0xFF);
        for size in [8.0, 40.0] {
            for colour in [None, Some(blue)] {
                let light = Glow {
                    colour,
                    ..glow(size)
                };
                screen.draw(&effects, |painter, window| {
                    painter.add(begin(window, light));
                    red(painter);
                    painter.add(end(window));
                });
                assert_eq!(
                    screen.pixel(100, 100),
                    [255, 0, 0, 255],
                    "the drawing itself"
                );
                let near = screen.pixel(122, 100);
                let (lit, dark) = match colour {
                    None => (near[0], near[2]),
                    Some(_) => (near[2], near[0]),
                };
                assert!(lit > 60 && lit < 200 && dark == 0, "{size}: {near:?}");
                assert!(near[3].abs_diff(lit) <= 1, "premultiplied: {near:?}");
                let sides = [(77, 100), (100, 77), (100, 122)].map(|(x, y)| screen.pixel(x, y)[3]);
                for side in sides {
                    assert!(
                        side.abs_diff(near[3]) <= 6,
                        "even all round: {sides:?} {near:?}"
                    );
                }
                assert_eq!(screen.pixel(2, 2), [0; 4], "nothing far away");
            }
        }

        // At the window's edge the light is as strong as in the middle of a drawing.
        screen.draw(&effects, |painter, window| {
            painter.add(begin(window, glow(8.0)));
            let rect = Rect::from_min_max(pos2(100.0, -20.0), pos2(300.0, 50.0));
            painter.rect_filled(rect, 0.0, Color32::RED);
            painter.add(end(window));
        });
        let (inside, edge) = (screen.pixel(150, 52)[3], screen.pixel(202, 52)[3]);
        assert!(inside > 60 && inside.abs_diff(edge) <= 2, "{inside} {edge}");

        // Two that glow one after the other: the second has nothing left of the first.
        screen.draw(&effects, |painter, window| {
            for (at, light) in [(40.0, glow(8.0)), (150.0, glow(8.0))] {
                painter.add(begin(window, light));
                let rect = Rect::from_center_size(pos2(at, 100.0), vec2(20.0, 20.0));
                painter.rect_filled(rect, 0.0, Color32::RED);
                painter.add(end(window));
            }
        });
        let (first, second) = (screen.pixel(52, 100), screen.pixel(162, 100));
        assert!(first[3].abs_diff(second[3]) <= 1, "{first:?} {second:?}");
        assert_eq!(screen.pixel(95, 100), [0; 4]);
        effects.destroy();
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "measures how long the graphics card takes; run it with --release and --nocapture"]
    fn what_glows_cost() {
        for size in [[300, 300], [1920, 1080]] {
            let mut screen = OffScreen::new(size);
            let effects = GpuEffects::new(Arc::clone(screen.painter.gl()), size).unwrap();
            for (glows, reach) in [
                (0, 8.0),
                (1, 8.0),
                (1, 100.0),
                (20, 8.0),
                (100, 8.0),
                (100, 100.0),
            ] {
                let dots = |painter: &Painter, window: Rect| {
                    painter.add(end(window));
                    for number in 0..100 {
                        if number < glows {
                            painter.add(begin(window, glow(reach)));
                        }
                        let at = pos2((number % 10) as f32, (number / 10) as f32) / 10.0;
                        let at = at.to_vec2() * window.size() + vec2(15.0, 15.0);
                        painter.circle_filled(at.to_pos2(), 10.0, Color32::RED);
                        // WHY: with one glow, it is behind them all.
                        if number < glows && (glows > 1 || number == 99) {
                            painter.add(end(window));
                        }
                    }
                };
                let mut started = std::time::Instant::now();
                for frame in 0..60 {
                    if frame == 10 {
                        started = std::time::Instant::now();
                    }
                    screen.draw(&effects, dots);
                    screen.pixel(0, 0);
                }
                let each = started.elapsed().as_secs_f64() * 1000.0 / 50.0;
                println!("{size:?}, {glows} glows of {reach} px: {each:.2} ms a frame");
            }
            effects.destroy();
        }
    }
}
