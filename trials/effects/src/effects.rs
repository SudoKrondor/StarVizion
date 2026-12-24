//! The method on trial. Each drawing goes into an off-screen picture, the graphics card blurs that
//! picture, and the result is blended onto the Vizlet's canvas, which goes into the window last.
//! Every picture holds premultiplied colour, so a see-through edge never darkens.

use std::sync::Arc;

use egui::{ClippedPrimitive, Color32};
use egui_glow::glow::{self, HasContext as _, PixelPackData, PixelUnpackData};
use egui_glow::{Painter, ShaderVersion};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blend {
    Normal,
    Add,
    Screen,
    Multiply,
}

impl Blend {
    pub const ALL: [Blend; 4] = [Blend::Normal, Blend::Add, Blend::Screen, Blend::Multiply];
}

/// What one drawing gets. An amount or a size of 0 is off. Sizes are the blur's sigma, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Effects {
    pub glow: f32,
    pub glow_size: f32,
    /// `None` uses the drawing's own colour.
    pub glow_colour: Option<Color32>,
    pub inner_glow: f32,
    pub inner_size: f32,
    pub inner_colour: Color32,
    pub blur: f32,
    pub edge_fade: f32,
    pub blend: Blend,
}

impl Effects {
    pub const NONE: Effects = Effects {
        glow: 0.0,
        glow_size: 0.0,
        glow_colour: None,
        inner_glow: 0.0,
        inner_size: 0.0,
        inner_colour: Color32::WHITE,
        blur: 0.0,
        edge_fade: 0.0,
        blend: Blend::Normal,
    };
}

/// One drawing, ready to paint, and its effects.
pub struct Layer {
    pub primitives: Vec<ClippedPrimitive>,
    pub effects: Effects,
}

/// The most a blur's sigma may be, in pixels of the picture it runs on: larger blurs run on a
/// picture halved until they fit, so a large glow costs little more than a small one.
const MAX_SIGMA: f32 = 4.0;
/// Pictures are this many pixels' multiple wide and high, so each halving is exact.
const ALIGN: i32 = 16;
const MOST_HALVINGS: usize = 4;

struct Picture {
    texture: glow::Texture,
    framebuffer: glow::Framebuffer,
    size: [i32; 2],
}

/// Which blur a picture is kept for: a drawing can need all of them at once.
#[derive(Clone, Copy)]
enum BlurFor {
    Whole,
    Glow,
    Inner,
    Edge,
    EdgeAgain,
}

pub struct Renderer {
    gl: Arc<glow::Context>,
    vertices: glow::VertexArray,
    show: glow::Program,
    copy: glow::Program,
    blur: glow::Program,
    weigh: glow::Program,
    combine: glow::Program,
    blend: glow::Program,
    source: Picture,
    soft: Picture,
    combined: Picture,
    canvas: [Picture; 2],
    halved: Vec<Picture>,
    /// For each [`BlurFor`], at each halving: the picture between the two passes and the result.
    blurred: Vec<Vec<[Picture; 2]>>,
    size: [u32; 2],
}

impl Renderer {
    pub fn new(gl: Arc<glow::Context>, size: [u32; 2]) -> Result<Renderer, String> {
        let program = |fragment| program(&gl, fragment);
        let show = program(SHOW)?;
        let (copy, blur) = (program(COPY)?, program(BLUR)?);
        let weigh = program(WEIGH)?;
        let (combine, blend) = (program(COMBINE)?, program(BLEND)?);
        // SAFETY: the caller has this context current, as for every call in this module.
        let vertices = unsafe { gl.create_vertex_array() }?;
        let aligned = size.map(|side| (side as i32 + ALIGN - 1) / ALIGN * ALIGN);
        let at = |halvings: usize| aligned.map(|side| side >> halvings);
        let picture = |halvings| picture(&gl, at(halvings));
        let mut blurred = Vec::new();
        for _ in 0..5 {
            let mut levels = Vec::new();
            for halvings in 0..=MOST_HALVINGS {
                levels.push([picture(halvings)?, picture(halvings)?]);
            }
            blurred.push(levels);
        }
        Ok(Renderer {
            source: picture(0)?,
            soft: picture(0)?,
            combined: picture(0)?,
            canvas: [picture(0)?, picture(0)?],
            halved: (1..=MOST_HALVINGS).map(picture).collect::<Result<_, _>>()?,
            blurred,
            gl,
            vertices,
            show,
            copy,
            blur,
            weigh,
            combine,
            blend,
            size,
        })
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// Draws `layers`, the last in front, into the window's own framebuffer.
    pub fn draw(&mut self, painter: &mut Painter, layers: &[Layer], pixels_per_point: f32) {
        self.compose(painter, layers, pixels_per_point);
        // SAFETY: as in `new`.
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            self.gl
                .viewport(0, 0, self.size[0] as i32, self.size[1] as i32);
        }
        self.pass(self.show, &[("picture", &self.canvas[0])], |_, _| {});
        // WHY: an attribute array left bound would be egui's to trip over.
        unsafe { self.gl.bind_vertex_array(None) };
    }

    /// Draws `layers` and reads the canvas back: premultiplied RGBA bytes, the top row first.
    pub fn read(
        &mut self,
        painter: &mut Painter,
        layers: &[Layer],
        pixels_per_point: f32,
    ) -> Vec<[u8; 4]> {
        self.compose(painter, layers, pixels_per_point);
        let [width, height] = self.size.map(|side| side as usize);
        let mut bytes = vec![0; width * height * 4];
        // SAFETY: as in `new`; `bytes` holds exactly the pixels asked for.
        unsafe {
            let canvas = Some(self.canvas[0].framebuffer);
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, canvas);
            self.gl.read_pixels(
                0,
                0,
                width as i32,
                height as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                PixelPackData::Slice(Some(&mut bytes)),
            );
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        let (pixels, _) = bytes.as_chunks::<4>();
        pixels
            .chunks_exact(width)
            .rev()
            .flatten()
            .copied()
            .collect()
    }

    fn compose(&mut self, painter: &mut Painter, layers: &[Layer], pixels_per_point: f32) {
        self.clear(&self.canvas[0]);
        for layer in layers {
            self.clear(&self.source);
            painter.paint_primitives(self.size, pixels_per_point, &layer.primitives);
            self.apply(&layer.effects);
            self.target(&self.canvas[1]);
            let pictures = [("drawing", &self.combined), ("behind", &self.canvas[0])];
            self.pass(self.blend, &pictures, |gl, at| {
                // SAFETY: as in `new`.
                unsafe { gl.uniform_1_i32(at("mode").as_ref(), layer.effects.blend as i32) }
            });
            self.canvas.swap(0, 1);
        }
    }

    /// Everything but the blend mode, from `source` into `combined`.
    fn apply(&self, effects: &Effects) {
        let mut drawing = &self.source;
        if effects.blur > 0.0 {
            let blurred = self.blurred(drawing, effects.blur, BlurFor::Whole);
            self.target(&self.soft);
            self.pass(self.copy, &[("picture", blurred)], |_, _| {});
            drawing = &self.soft;
        }
        let edge = if effects.edge_fade > 0.0 {
            let once = self.blurred(drawing, effects.edge_fade, BlurFor::Edge);
            self.target(&self.combined);
            self.pass(
                self.weigh,
                &[("drawing", drawing), ("once", once)],
                |_, _| {},
            );
            let twice = self.blurred(&self.combined, effects.edge_fade, BlurFor::EdgeAgain);
            [once, twice]
        } else {
            [drawing; 2]
        };
        let blurred = |amount: f32, size: f32, why| {
            if amount > 0.0 && size > 0.0 {
                self.blurred(drawing, size, why)
            } else {
                drawing
            }
        };
        let pictures = [
            ("drawing", drawing),
            (
                "around",
                blurred(effects.glow, effects.glow_size, BlurFor::Glow),
            ),
            (
                "inside",
                blurred(effects.inner_glow, effects.inner_size, BlurFor::Inner),
            ),
            ("edge", edge[0]),
            ("edge_again", edge[1]),
        ];
        self.target(&self.combined);
        self.pass(self.combine, &pictures, |gl, at| {
            let unit = |colour: Color32| {
                [colour.r(), colour.g(), colour.b()].map(|channel| f32::from(channel) / 255.0)
            };
            let [r, g, b] = unit(effects.glow_colour.unwrap_or(Color32::WHITE));
            let own = if effects.glow_colour.is_none() {
                1.0
            } else {
                0.0
            };
            let [ir, ig, ib] = unit(effects.inner_colour);
            let fade = i32::from(effects.edge_fade > 0.0);
            // SAFETY: as in `new`.
            unsafe {
                gl.uniform_1_f32(at("glow").as_ref(), effects.glow);
                gl.uniform_4_f32(at("glow_colour").as_ref(), r, g, b, own);
                gl.uniform_1_f32(at("inner").as_ref(), effects.inner_glow);
                gl.uniform_3_f32(at("inner_colour").as_ref(), ir, ig, ib);
                gl.uniform_1_i32(at("fade").as_ref(), fade);
            }
        });
    }

    /// `picture` blurred by `sigma` pixels: halved until the blur is small, then blurred across
    /// and down.
    fn blurred<'a>(&'a self, mut picture: &'a Picture, sigma: f32, why: BlurFor) -> &'a Picture {
        let mut halvings = 0;
        let mut sigma = sigma;
        while sigma > MAX_SIGMA && halvings < MOST_HALVINGS {
            let half = &self.halved[halvings];
            self.target(half);
            self.pass(self.copy, &[("picture", picture)], |_, _| {});
            picture = half;
            halvings += 1;
            sigma /= 2.0;
        }
        let [between, result] = &self.blurred[why as usize][halvings];
        for (from, to, across, down) in [(picture, between, 1.0, 0.0), (between, result, 0.0, 1.0)]
        {
            self.target(to);
            self.pass(self.blur, &[("picture", from)], |gl, at| {
                let step = [across / to.size[0] as f32, down / to.size[1] as f32];
                // SAFETY: as in `new`.
                unsafe {
                    gl.uniform_2_f32(at("stride").as_ref(), step[0], step[1]);
                    gl.uniform_1_f32(at("sigma").as_ref(), sigma);
                }
            });
        }
        result
    }

    fn target(&self, picture: &Picture) {
        // SAFETY: as in `new`.
        unsafe {
            self.gl
                .bind_framebuffer(glow::FRAMEBUFFER, Some(picture.framebuffer));
            self.gl.viewport(0, 0, picture.size[0], picture.size[1]);
        }
    }

    fn clear(&self, picture: &Picture) {
        self.target(picture);
        // SAFETY: as in `new`.
        unsafe {
            self.gl.disable(glow::SCISSOR_TEST);
            self.gl.clear_color(0.0, 0.0, 0.0, 0.0);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
        }
    }

    /// Runs `program` over the whole target, reading `pictures` by their names in the shader.
    fn pass(
        &self,
        program: glow::Program,
        pictures: &[(&str, &Picture)],
        uniforms: impl FnOnce(&glow::Context, &dyn Fn(&str) -> Option<glow::UniformLocation>),
    ) {
        let gl = &*self.gl;
        // SAFETY: as in `new`.
        unsafe {
            for state in [
                glow::SCISSOR_TEST,
                glow::BLEND,
                glow::CULL_FACE,
                glow::DEPTH_TEST,
            ] {
                gl.disable(state);
            }
            gl.use_program(Some(program));
            let at = |name: &str| gl.get_uniform_location(program, name);
            for (unit, (name, picture)) in (0..).zip(pictures) {
                gl.active_texture(glow::TEXTURE0 + unit);
                gl.bind_texture(glow::TEXTURE_2D, Some(picture.texture));
                gl.uniform_1_i32(at(name).as_ref(), unit as i32);
            }
            uniforms(gl, &at);
            gl.bind_vertex_array(Some(self.vertices));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.active_texture(glow::TEXTURE0);
        }
    }

    /// Frees what the renderer holds, with its context current.
    pub fn destroy(self) {
        let mut pictures = vec![self.source, self.soft, self.combined];
        pictures.extend(self.canvas);
        pictures.extend(self.halved);
        pictures.extend(self.blurred.into_iter().flatten().flatten());
        // SAFETY: as in `new`.
        unsafe {
            for picture in pictures {
                self.gl.delete_framebuffer(picture.framebuffer);
                self.gl.delete_texture(picture.texture);
            }
            for program in [
                self.show,
                self.copy,
                self.blur,
                self.weigh,
                self.combine,
                self.blend,
            ] {
                self.gl.delete_program(program);
            }
            self.gl.delete_vertex_array(self.vertices);
        }
    }
}

fn picture(gl: &glow::Context, size: [i32; 2]) -> Result<Picture, String> {
    // SAFETY: as in `Renderer::new`.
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
        let framebuffer = gl.create_framebuffer()?;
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
            return Err(format!(
                "an off-screen picture could not be made ({status:#x})"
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
    // SAFETY: as in `Renderer::new`.
    unsafe {
        let program = gl.create_program()?;
        for (kind, text) in [
            (glow::VERTEX_SHADER, WHOLE_TARGET),
            (glow::FRAGMENT_SHADER, fragment),
        ] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, &format!("{version}{text}"));
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                return Err(gl.get_shader_info_log(shader));
            }
            gl.attach_shader(program, shader);
            gl.delete_shader(shader);
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return Err(gl.get_program_info_log(program));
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

/// Into the window, pixel by pixel: the window can be smaller than the picture.
const SHOW: &str = "
uniform sampler2D picture;
out vec4 colour;
void main() { colour = texelFetch(picture, ivec2(gl_FragCoord.xy), 0); }";

/// From a picture into one of its size, half its size (a 2 by 2 average) or larger (smoothed).
const COPY: &str = "
uniform sampler2D picture;
in vec2 uv;
out vec4 colour;
void main() { colour = texture(picture, uv); }";

const BLUR: &str = "
uniform sampler2D picture;
uniform vec2 stride;
uniform float sigma;
in vec2 uv;
out vec4 colour;
void main() {
    int reach = int(ceil(3.0 * sigma));
    vec4 sum = vec4(0.0);
    float weights = 0.0;
    for (int i = -reach; i <= reach; i++) {
        float weight = exp(-0.5 * float(i * i) / (sigma * sigma));
        sum += weight * texture(picture, uv + float(i) * stride);
        weights += weight;
    }
    colour = sum / weights;
}";

/// How much of the drawing is near each of its own points, for the edge fade.
///
/// WHY: near an edge a point has less around it than its neighbours further in, whatever the
/// thickness. Fading by the plain blur, or by shrinking the shape first as the mockup does, wipes
/// out thin lines and text.
const WEIGH: &str = "
uniform sampler2D drawing;
uniform sampler2D once;
in vec2 uv;
out vec4 colour;
void main() { colour = vec4(texture(drawing, uv).a * texture(once, uv).a); }";

const COMBINE: &str = "
// At a straight edge a point has two thirds of what its neighbours have.
const float EDGE = 0.667;
uniform sampler2D drawing;
uniform sampler2D around;
uniform sampler2D inside;
uniform sampler2D edge;
uniform sampler2D edge_again;
uniform float glow;
uniform vec4 glow_colour;
uniform float inner;
uniform vec3 inner_colour;
uniform int fade;
in vec2 uv;
out vec4 colour;
void main() {
    vec4 top = texture(drawing, uv);
    if (inner > 0.0) {
        float light = clamp(inner * 2.0 * (1.0 - texture(inside, uv).a), 0.0, 1.0);
        top.rgb = mix(top.rgb, inner_colour * top.a, light);
    }
    if (fade == 1) {
        float here = texture(edge, uv).a;
        float nearby = max(texture(edge_again, uv).a, 0.0001);
        top *= smoothstep(EDGE, 1.0, here * here / nearby);
    }
    vec4 light = vec4(0.0);
    if (glow > 0.0) {
        vec4 soft = texture(around, uv);
        float strength = min(soft.a * glow, 1.0);
        vec3 own = soft.a > 0.0 ? soft.rgb / soft.a : vec3(0.0);
        light = vec4(mix(glow_colour.rgb, own, glow_colour.a) * strength, strength);
    }
    colour = top + light * (1.0 - top.a);
}";

/// The blend modes for premultiplied colour. Each keeps colour at or below alpha, so none can
/// brighten or darken what is behind the window.
const BLEND: &str = "
uniform sampler2D drawing;
uniform sampler2D behind;
uniform int mode;
in vec2 uv;
out vec4 colour;
void main() {
    vec4 s = texture(drawing, uv);
    vec4 d = texture(behind, uv);
    vec4 over = s + d * (1.0 - s.a);
    if (mode == 1) over = min(s + d, vec4(1.0));
    if (mode == 2) over.rgb = s.rgb + d.rgb - s.rgb * d.rgb;
    if (mode == 3) over.rgb = s.rgb * (1.0 - d.a) + d.rgb * (1.0 - s.a) + s.rgb * d.rgb;
    colour = over;
}";
