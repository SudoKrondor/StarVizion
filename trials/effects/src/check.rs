//! `--check`: draws known shapes off screen, reads the pixels back and looks for a box, a dark or a
//! hard edge, and anything that would change what is behind the window. Then it measures the cost.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Instant;

use egui::epaint::Shape;
use egui::{Color32, Context, RawInput, Rect, Stroke, pos2, vec2};
use egui_glow::Painter;
use egui_glow::glow::{self, HasContext as _};

use crate::effects::{Blend, Effects, Layer, Renderer};
use crate::scene;

const SIDE: usize = 300;

struct Bench<'a> {
    context: Context,
    painter: &'a mut Painter,
    gl: Arc<glow::Context>,
}

impl Bench<'_> {
    fn layers(
        &mut self,
        side: usize,
        make: impl Fn(&Context) -> Vec<(Vec<Shape>, Effects)>,
    ) -> Vec<Layer> {
        let size = vec2(side as f32, side as f32);
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
            ..RawInput::default()
        };
        let mut scene = Vec::new();
        let mut output = self.context.run_ui(input, |ui| scene = make(ui.ctx()));
        crate::take_textures(self.painter, &mut output.textures_delta);
        scene::layers(&self.context, size, 1.0, scene)
    }

    fn pixels(&mut self, scene: Vec<(Vec<Shape>, Effects)>) -> Result<Vec<[u8; 4]>, String> {
        let layers = self.layers(SIDE, |_| scene.clone());
        let mut renderer = Renderer::new(Arc::clone(&self.gl), [SIDE as u32; 2])?;
        let pixels = renderer.read(self.painter, &layers, 1.0);
        renderer.destroy();
        Ok(pixels)
    }
}

fn dot(colour: Color32) -> Vec<Shape> {
    vec![Shape::circle_filled(pos2(150.0, 150.0), 40.0, colour)]
}

fn thin_line(colour: Color32) -> Vec<Shape> {
    let ends = [pos2(60.0, 150.0), pos2(240.0, 150.0)];
    vec![Shape::line_segment(ends, Stroke::new(3.0, colour))]
}

/// Runs the checks. Returns the report's lines and whether every check passed.
pub fn run(painter: &mut Painter, folder: Option<&str>) -> Result<(String, bool), String> {
    let gl = Arc::clone(painter.gl());
    let mut bench = Bench {
        context: Context::default(),
        painter,
        gl,
    };
    let mut report = String::new();
    let mut passed = true;
    let mut check = |name: &str, ok: bool, found: String| {
        passed &= ok;
        let _ = writeln!(
            report,
            "{} {name}: {found}",
            if ok { "PASS" } else { "FAIL" }
        );
    };
    let mut effects = scene::steps();
    effects.extend(Blend::ALL.map(|blend| {
        let glow = Effects {
            glow: 4.0,
            glow_size: 20.0,
            blend,
            ..Effects::NONE
        };
        ("Strong glow, each blend mode", glow)
    }));
    let at = |x: usize, y: usize| y * SIDE + x;

    let mut brightest = 0;
    let mut scene_pixels = Vec::new();
    for (name, effect) in &effects {
        let layers = bench.layers(SIDE, |context| {
            scene::moving(context, vec2(300.0, 300.0), 0.6, name, *effect)
        });
        let mut renderer = Renderer::new(Arc::clone(&bench.gl), [SIDE as u32; 2])?;
        let pixels = renderer.read(bench.painter, &layers, 1.0);
        renderer.destroy();
        for [r, g, b, a] in &pixels {
            brightest = brightest.max(i32::from(*r.max(g).max(b)) - i32::from(*a));
        }
        scene_pixels.push((*name, pixels));
    }
    check(
        "nothing brightens what is behind the window",
        brightest <= 0,
        format!("colour above alpha by at most {brightest} of 255"),
    );

    let (mut darkest, mut border) = (0, 0);
    for (_, effect) in &effects {
        if effect.glow_size > 25.0 {
            continue;
        }
        let white = Effects {
            glow_colour: effect.glow_colour.map(|_| Color32::WHITE),
            ..*effect
        };
        let pixels = bench.pixels(vec![(dot(Color32::WHITE), white)])?;
        for [r, g, b, a] in &pixels {
            darkest = darkest.max(i32::from(*a) - i32::from(*r.min(g).min(b)));
        }
        for i in 0..SIDE {
            for edge in [at(i, 0), at(i, SIDE - 1), at(0, i), at(SIDE - 1, i)] {
                border = border.max(pixels[edge][3]);
            }
        }
    }
    check(
        "a white shape has no dark edge on white",
        darkest <= 1,
        format!("darker by at most {darkest} of 255"),
    );
    check(
        "no box: the window's border stays empty",
        border == 0,
        format!("alpha at most {border} of 255"),
    );

    for size in [3.0, 8.0, 20.0, 35.0] {
        let glow = Effects {
            glow: 1.0,
            glow_size: size,
            ..Effects::NONE
        };
        let pixels = bench.pixels(vec![(dot(Color32::WHITE), glow)])?;
        let ray: Vec<i32> = (195..SIDE)
            .map(|x| i32::from(pixels[at(x, 150)][3]))
            .collect();
        let rise = ray.windows(2).map(|two| two[1] - two[0]).max().unwrap_or(0);
        let step = ray.windows(2).map(|two| two[0] - two[1]).max().unwrap_or(0);
        check(
            &format!("a glow of size {size} only fades outwards, without a step"),
            rise <= 0 && step <= (140.0 / size) as i32 + 2,
            format!("largest rise {rise}, largest step {step} of 255"),
        );
    }

    let alone = |blend| Effects {
        blend,
        ..Effects::NONE
    };
    let normal = bench.pixels(vec![(dot(ORANGE), alone(Blend::Normal))])?;
    let differs = Blend::ALL.into_iter().try_fold(0, |most, blend| {
        let pixels = bench.pixels(vec![(dot(ORANGE), alone(blend))])?;
        Ok::<_, String>(most.max(difference(&normal, &pixels)))
    })?;
    check(
        "a blend mode over an empty part changes nothing",
        differs <= 1,
        format!("differs by at most {differs} of 255"),
    );
    for (blend, wanted) in [
        (Blend::Add, [255, 113 + 64, 128]),
        (Blend::Screen, [255, 113 + 64 - 28, 128]),
        (Blend::Multiply, [64, 28, 0]),
    ] {
        let base = Rect::from_min_size(pos2(50.0, 50.0), vec2(200.0, 200.0));
        let base = Shape::rect_filled(base, 0.0, Color32::from_rgb(64, 64, 128));
        let pixels = bench.pixels(vec![
            (vec![base], Effects::NONE),
            (dot(ORANGE), alone(blend)),
        ])?;
        let [r, g, b, a] = pixels[at(150, 150)];
        let off = [r, g, b]
            .into_iter()
            .zip(wanted)
            .map(|(found, wanted): (u8, i32)| (i32::from(found) - wanted).abs())
            .max()
            .unwrap_or(0);
        check(
            &format!("{blend:?} gives the colour it should"),
            off <= 1 && a == 255,
            format!("({r}, {g}, {b}), wanted {wanted:?}"),
        );
    }
    for size in [1.0, 2.0, 4.0] {
        let fade = Effects {
            edge_fade: size,
            ..Effects::NONE
        };
        let line = bench.pixels(vec![(thin_line(Color32::WHITE), fade)])?[at(150, 150)][3];
        let solid = bench.pixels(vec![(dot(Color32::WHITE), fade)])?[at(150, 150)][3];
        let _ = writeln!(
            report,
            "NOTE edge fade {size}: the middle of a 3 pixel line keeps {line} of 255, of a dot {solid}"
        );
    }

    if let Some(folder) = folder {
        for (name, pixels) in &scene_pixels {
            save_over_checks(&format!("{folder}/{name}.ppm"), pixels)?;
        }
    }
    report.push('\n');
    report.push_str(&costs(&mut bench)?);
    Ok((report, passed))
}

const ORANGE: Color32 = Color32::from_rgb(255, 113, 0);

fn difference(a: &[[u8; 4]], b: &[[u8; 4]]) -> u8 {
    let channels = a.iter().flatten().zip(b.iter().flatten());
    channels.map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0)
}

/// The picture as it looks over a grey chequered background, half light and half dark.
fn save_over_checks(path: &str, pixels: &[[u8; 4]]) -> Result<(), String> {
    let mut bytes = format!("P6 {SIDE} {SIDE} 255\n").into_bytes();
    for (i, [r, g, b, a]) in pixels.iter().enumerate() {
        let (x, y) = (i % SIDE, i / SIDE);
        let square = (x / 15 + y / 15) % 2 == 0;
        let behind: u32 = match (x < 225, square) {
            (true, true) => 40,
            (true, false) => 60,
            (false, true) => 210,
            (false, false) => 235,
        };
        let through = behind * u32::from(255 - a) / 255;
        bytes.extend([r, g, b].map(|channel| (u32::from(*channel) + through).min(255) as u8));
    }
    std::fs::write(path, bytes).map_err(|error| format!("{path}: {error}"))
}

/// Milliseconds a frame takes, on the graphics card and on the processor, for each step at three
/// window sizes. Three of the five drawings have the effects, as in the moving windows.
fn costs(bench: &mut Bench) -> Result<String, String> {
    let mut report = String::from(
        "Cost of one frame of one window, three drawings with the effect.\n\
         Milliseconds on the graphics card / on the processor, the middle of 60 frames.\n\n",
    );
    let sides = [300, 600, 1000];
    let _ = writeln!(
        report,
        "{:<16}{:>16}{:>16}{:>16}",
        "", "300 x 300", "600 x 600", "1000 x 1000"
    );
    for (name, effect) in scene::steps() {
        let _ = write!(report, "{name:<16}");
        for side in sides {
            let mut renderer = Renderer::new(Arc::clone(&bench.gl), [side as u32; 2])?;
            let (mut card, mut processor) = (Vec::new(), Vec::new());
            for frame in 0..70 {
                let started = Instant::now();
                let size = vec2(side as f32, side as f32);
                let time = frame as f32 / 60.0;
                let layers = bench.layers(side, |context| {
                    scene::moving(context, size, time, name, effect)
                });
                let timer = Timer::start(&bench.gl)?;
                renderer.draw(bench.painter, &layers, 1.0);
                timer.stop();
                let took = started.elapsed().as_secs_f32() * 1000.0;
                let on_card = timer.wait();
                // WHY: the first frames also compile and upload.
                if frame >= 10 {
                    card.push(on_card);
                    processor.push(took);
                }
            }
            renderer.destroy();
            let cost = format!("{:.2} / {:.2}", median(card), median(processor));
            let _ = write!(report, "{cost:>16}");
        }
        report.push('\n');
    }
    Ok(report)
}

fn median(mut values: Vec<f32>) -> f32 {
    values.sort_by(f32::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or(0.0)
}

/// How long the graphics card works on what is drawn between `start` and `stop`.
pub struct Timer {
    gl: Arc<glow::Context>,
    query: glow::Query,
}

impl Timer {
    pub fn start(gl: &Arc<glow::Context>) -> Result<Timer, String> {
        // SAFETY: the context is current, as for every call here.
        let query = unsafe { gl.create_query() }?;
        unsafe { gl.begin_query(glow::TIME_ELAPSED, query) };
        Ok(Timer {
            gl: Arc::clone(gl),
            query,
        })
    }

    pub fn stop(&self) {
        // SAFETY: as in `start`.
        unsafe { self.gl.end_query(glow::TIME_ELAPSED) };
    }

    /// The milliseconds, once the card has finished; `None` until then.
    pub fn ready(&self) -> Option<f32> {
        // SAFETY: as in `start`.
        let done = unsafe {
            self.gl
                .get_query_parameter_u32(self.query, glow::QUERY_RESULT_AVAILABLE)
        };
        (done != 0).then(|| self.read())
    }

    fn wait(self) -> f32 {
        let took = self.read();
        self.delete();
        took
    }

    fn read(&self) -> f32 {
        // SAFETY: as in `start`.
        let nanoseconds = unsafe {
            self.gl
                .get_query_parameter_u32(self.query, glow::QUERY_RESULT)
        };
        nanoseconds as f32 / 1_000_000.0
    }

    pub fn delete(self) {
        // SAFETY: as in `start`.
        unsafe { self.gl.delete_query(self.query) };
    }
}
