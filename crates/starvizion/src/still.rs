//! A small still of what a Vizlet's window or an Engram draws, for its card (D60).
//!
//! It is drawn here on the processor, from the same [`Picture`] with the same
//! `starvizion_render::paint` as the window, and not read back from the window: a Vizlet's window
//! is what VR and OBS capture, so nothing about it may depend on a card. egui makes the triangles,
//! and [`Canvas`] fills them in as its painters do: colours premultiplied, blended as they are.
//! One with soft effects is drawn by `off_screen.rs`, as only the graphics card can ([`draw_soft`]).

use std::fmt;
use std::io::Cursor;
use std::sync::mpsc;

use eframe::egui::{
    self, Color32, ColorImage, Pos2, RawInput, Rect, Vec2, ViewportId,
    epaint::{Mesh, Primitive, Vertex},
};
use starvizion_model::WindowSize;
use starvizion_render::{Letters, Motion, Primitive as Drawn};

use crate::fonts::{self, SystemFonts};
use crate::off_screen::{OffScreen, View};
use crate::vizlet_picture::Picture;

/// The longer side of a still, in pixels: twice a card's, so it is sharp on a screen at 200%.
pub const LONGEST_SIDE: usize = 264;

/// The most a small window is enlarged; the card shows it with space around it.
pub const MOST_ENLARGED: f32 = 2.0;

/// The widest a font atlas may get, as on the graphics cards the windows are drawn with.
const FONT_ATLAS_WIDTH: usize = 16 * 1024;

/// A face new to the context is there from its next pass, and what it needs may take one more.
const PASSES: usize = 3;

/// A saved still that is not one.
#[derive(Debug)]
pub enum StillError {
    Png(png::DecodingError),
    /// Not the size or the kind of pixels a still has.
    NotAStill,
}

/// Draws `picture`, of a window of `window` points enlarged at most so much, see-through where the
/// window is. Its soft effects, which take the graphics card, are left out ([`draw_soft`]).
pub fn draw(
    context: &egui::Context,
    fonts: &SystemFonts,
    picture: &Picture,
    (window, most_enlarged): (WindowSize, f32),
) -> ColorImage {
    let picture = settled(picture);
    let (size, scale, pixels) = measured(window, most_enlarged);
    let mut drawn = Vec::new();
    for _ in 0..PASSES {
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            max_texture_side: Some(FONT_ATLAS_WIDTH),
            ..RawInput::default()
        };
        input
            .viewports
            .entry(ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(scale);
        let mut output = context.run_ui(input, |ui| paint(ui, fonts, &picture));
        output.textures_delta.clear();
        drawn = output.shapes;
    }
    let atlas = context.fonts(|fonts| fonts.image());
    let mut canvas = Canvas {
        image: ColorImage::filled(pixels, Color32::TRANSPARENT),
        atlas,
        scale,
    };
    for primitive in context.tessellate(drawn, scale) {
        if let Primitive::Mesh(mesh) = primitive.primitive {
            canvas.mesh(&mesh, primitive.clip_rect);
        }
    }
    canvas.image
}

/// The same still of a `picture` that has soft effects, with them; `None` if it has none, or if they cannot be
/// drawn. Waits for it.
pub fn draw_soft(
    off_screen: &OffScreen,
    picture: &Picture,
    (window, most_enlarged): (WindowSize, f32),
) -> Option<ColorImage> {
    if picture.soft.is_empty() {
        return None;
    }
    let (size, scale, pixels) = measured(window, most_enlarged);
    let view = View {
        size: pixels.map(|side| side as u32),
        pixels_per_point: scale,
        shown: Rect::from_min_size(Pos2::ZERO, size),
        enlarged: 1.0,
    };
    let (give, image) = mpsc::channel();
    let then = move |image| {
        // WHY: it is waited for below.
        let _ = give.send(image);
    };
    off_screen.draw(settled(picture), view, Box::new(then));
    // WHY: an error is a thread that has ended without drawing it.
    image.recv().ok().flatten()
}

/// The window's size in points, how many pixels of a still a point has, and the still's size in pixels.
fn measured(window: WindowSize, most_enlarged: f32) -> (Vec2, f32, [usize; 2]) {
    let size = Vec2::new(window.width(), window.height());
    let scale = (LONGEST_SIDE as f32 / size.max_elem()).min(most_enlarged);
    let pixels = |side: f32| ((side * scale).round() as usize).clamp(1, LONGEST_SIDE);
    (size, scale, [pixels(size.x), pixels(size.y)])
}

/// `picture` with every drawing there as it settles, and those on their way out gone.
///
/// WHY: a still of a drawing half arrived, or caught mid-wave or at the faintest of a pulse, says less than one of
/// all of it.
pub fn settled(picture: &Picture) -> Picture {
    let mut picture = picture.clone();
    for layer in &mut picture.layers {
        if let Drawn::Text { letters, .. } = &mut layer.primitive {
            *letters = Letters::default();
        }
        layer.motion = Motion::NONE;
    }
    for play in picture.effects.iter().filter(|play| !play.here) {
        // WHY: not taken out, as `soft` counts the layers.
        picture.layers[play.layer].opacity = 0.0;
    }
    picture
}

fn paint(ui: &egui::Ui, fonts: &SystemFonts, picture: &Picture) {
    let painter = ui.painter();
    painter.rect_filled(ui.max_rect(), 0.0, picture.background);
    let face_of = |font: &_| fonts::face(ui.ctx(), fonts, font);
    for layer in &picture.layers {
        starvizion_render::paint(painter, layer, &face_of);
    }
}

/// The still as it is saved.
pub fn to_png(image: &ColorImage) -> Result<Vec<u8>, png::EncodingError> {
    let side = |pixels: usize| u32::try_from(pixels).expect("a still is LONGEST_SIDE at most");
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, side(image.width()), side(image.height()));
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    let pixels: Vec<u8> = image
        .pixels
        .iter()
        .flat_map(Color32::to_srgba_unmultiplied)
        .collect();
    writer.write_image_data(&pixels)?;
    writer.finish()?;
    Ok(bytes)
}

/// Reads a saved still.
///
/// # Errors
///
/// If it is damaged, or not something [`to_png`] made.
pub fn from_png(bytes: &[u8]) -> Result<ColorImage, StillError> {
    let mut reader = png::Decoder::new(Cursor::new(bytes)).read_info()?;
    let (width, height) = reader.info().size();
    let size = [width as usize, height as usize];
    let rgba = (png::ColorType::Rgba, png::BitDepth::Eight);
    // WHY: before any room is made for it, so a wrong size in the file costs nothing.
    if size.iter().any(|&side| side > LONGEST_SIDE) || reader.output_color_type() != rgba {
        return Err(StillError::NotAStill);
    }
    let mut pixels = vec![0; size[0] * size[1] * 4];
    reader.next_frame(&mut pixels)?;
    Ok(ColorImage::from_rgba_unmultiplied(size, &pixels))
}

/// The still being drawn.
struct Canvas {
    image: ColorImage,
    /// egui's glyphs, and its one white pixel for what is no text.
    atlas: ColorImage,
    /// Pixels to a point.
    scale: f32,
}

impl Canvas {
    /// Draws `mesh`, only what of it is in `within`.
    fn mesh(&mut self, mesh: &Mesh, within: Rect) {
        // WHY: to whole pixels as egui's own painter has it, so a still is cut where the window is.
        let within = (within * self.scale).round();
        for corners in mesh.indices.as_chunks::<3>().0 {
            self.triangle(corners.map(|index| mesh.vertices[index as usize]), within);
        }
    }

    /// Fills the pixels `within` whose centre is in the triangle. One on an edge two triangles share is
    /// filled by one of them, or a see-through shape would show its seams.
    fn triangle(&mut self, mut corners: [Vertex; 3], within: Rect) {
        let scale = self.scale;
        let mut at = corners.map(|corner| corner.pos * scale);
        let area = cross(at[0], at[1], at[2]);
        if area == 0.0 || !area.is_finite() {
            return;
        }
        // WHY: egui's triangles turn either way; the rule for edges needs one.
        if area < 0.0 {
            corners.swap(1, 2);
            at.swap(1, 2);
        }
        let area = area.abs();
        let bounds = Rect::from_points(&at).intersect(within);
        let [width, height] = self.image.size;
        // WHY: casting a negative float to usize gives 0, and one too large is cut to the image.
        let rows = bounds.top() as usize..(bounds.bottom().ceil() as usize).min(height);
        let columns = bounds.left() as usize..(bounds.right().ceil() as usize).min(width);
        for y in rows {
            for x in columns.clone() {
                let centre = Pos2::new(x as f32 + 0.5, y as f32 + 0.5);
                let edges = [(1, 2), (2, 0), (0, 1)];
                let weights = edges.map(|(from, to)| cross(at[from], at[to], centre));
                let inside = edges.iter().zip(weights).all(|(&(from, to), weight)| {
                    weight > 0.0 || (weight == 0.0 && owns_its_pixels(at[to] - at[from]))
                });
                if inside {
                    let colour = self.colour(&corners, weights.map(|weight| weight / area));
                    let pixel = &mut self.image.pixels[y * width + x];
                    *pixel = over(colour, *pixel);
                }
            }
        }
    }

    /// The colour at the point `weights` of the way to each corner, 0 to 255, premultiplied.
    fn colour(&self, corners: &[Vertex; 3], weights: [f32; 3]) -> [f32; 4] {
        let mut uv = Vec2::ZERO;
        let mut colour = [0.0; 4];
        for (corner, weight) in corners.iter().zip(weights) {
            uv += corner.uv.to_vec2() * weight;
            for (sum, channel) in colour.iter_mut().zip(corner.color.to_array()) {
                *sum += f32::from(channel) * weight;
            }
        }
        let texel = self.texel(uv);
        std::array::from_fn(|channel| colour[channel] * texel[channel] / 255.0)
    }

    /// The atlas at `uv`, between its four nearest pixels.
    fn texel(&self, uv: Vec2) -> [f32; 4] {
        let [width, height] = self.atlas.size;
        let at = uv * Vec2::new(width as f32, height as f32) - Vec2::splat(0.5);
        let (left, top) = (at.x.floor(), at.y.floor());
        let (right_part, lower_part) = (at.x - left, at.y - top);
        let mut mixed = [0.0; 4];
        for (dx, dy, part) in [
            (0.0, 0.0, (1.0 - right_part) * (1.0 - lower_part)),
            (1.0, 0.0, right_part * (1.0 - lower_part)),
            (0.0, 1.0, (1.0 - right_part) * lower_part),
            (1.0, 1.0, right_part * lower_part),
        ] {
            let x = ((left + dx).max(0.0) as usize).min(width - 1);
            let y = ((top + dy).max(0.0) as usize).min(height - 1);
            let pixel = self.atlas.pixels[y * width + x].to_array();
            for (sum, channel) in mixed.iter_mut().zip(pixel) {
                *sum += f32::from(channel) * part;
            }
        }
        mixed
    }
}

/// Twice the area of the triangle `a`, `b`, `c`: above 0 when it turns clockwise on the screen.
fn cross(a: Pos2, b: Pos2, c: Pos2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

/// Whether a pixel right on an edge that runs `along` is the triangle's: of the two triangles
/// that share an edge, which run along it in opposite ways, always one.
fn owns_its_pixels(along: Vec2) -> bool {
    along.y < 0.0 || (along.y == 0.0 && along.x > 0.0)
}

fn over(front: [f32; 4], behind: Color32) -> Color32 {
    let through = 1.0 - front[3] / 255.0;
    let behind = behind.to_array();
    let [r, g, b, a] = std::array::from_fn(|channel| {
        // WHY: casting a float to u8 cuts it to 0 to 255.
        (front[channel] + f32::from(behind[channel]) * through).round() as u8
    });
    Color32::from_rgba_premultiplied(r, g, b, a)
}

impl From<png::DecodingError> for StillError {
    fn from(error: png::DecodingError) -> StillError {
        StillError::Png(error)
    }
}

impl fmt::Display for StillError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StillError::Png(error) => write!(f, "{error}"),
            StillError::NotAStill => write!(f, "it is not a picture StarVizion made"),
        }
    }
}

impl std::error::Error for StillError {}

#[cfg(test)]
mod tests {
    use eframe::egui::{Align2, pos2, vec2};
    use starvizion_render::{Cut, Layer, Paint, TextFont};

    use super::*;

    fn layer(primitive: Drawn, colour: Color32) -> Layer {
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

    fn circle(radius: f32, colour: Color32) -> Layer {
        let ellipse = Drawn::Ellipse {
            center: Pos2::new(100.0, 50.0),
            radius: Vec2::splat(radius),
        };
        layer(ellipse, colour)
    }

    /// `layers` in a window of 200 × 100 points.
    fn still(layers: Vec<Layer>, background: Color32) -> ColorImage {
        let picture = Picture {
            layers,
            background,
            effects: Vec::new(),
            soft: Vec::new(),
        };
        let window = WindowSize::new(200.0, 100.0).unwrap();
        draw(
            &egui::Context::default(),
            &SystemFonts::none(),
            &picture,
            (window, MOST_ENLARGED),
        )
    }

    fn pixel(image: &ColorImage, x: usize, y: usize) -> Color32 {
        image.pixels[y * image.width() + x]
    }

    #[test]
    fn a_still_has_the_windows_shape_and_is_see_through_around_what_is_drawn() {
        let image = still(vec![circle(30.0, Color32::RED)], Color32::TRANSPARENT);

        assert_eq!(image.size, [LONGEST_SIDE, LONGEST_SIDE / 2]);
        assert_eq!(pixel(&image, 132, 66), Color32::RED);
        assert_eq!(pixel(&image, 5, 5), Color32::TRANSPARENT);
        // The circle is 30 of 200 points across each way: 39.6 pixels.
        assert_eq!(pixel(&image, 132 + 37, 66), Color32::RED);
        assert_eq!(pixel(&image, 132 + 43, 66), Color32::TRANSPARENT);
    }

    #[test]
    fn nothing_is_drawn_past_the_edges_a_drawing_is_cut_at_also_when_those_are_turned() {
        let frame = Rect::from_center_size(pos2(100.0, 50.0), vec2(40.0, 20.0));
        let mut cut = circle(45.0, Color32::RED);
        cut.shadow = Some(starvizion_render::Shadow {
            offset: vec2(8.0, 0.0),
            color: Color32::BLUE,
        });
        cut.cut = Some(Cut::rect(frame));
        // The picture has 1.32 pixels to a point; the frame is 26.4 pixels each way from the middle, and 13.2 down.
        let image = still(vec![cut.clone()], Color32::TRANSPARENT);
        for (x, y) in [(132, 66), (132 + 24, 66), (132 - 24, 66), (132, 66 + 11)] {
            assert_eq!(pixel(&image, x, y), Color32::RED, "{x}, {y}");
        }
        for (x, y) in [
            (132 + 29, 66),
            (132 - 29, 66),
            (132, 66 + 16),
            (132, 66 - 16),
        ] {
            assert_eq!(pixel(&image, x, y), Color32::TRANSPARENT, "{x}, {y}");
        }

        let middle = frame.center();
        let turned = |corner: Pos2| middle + (corner - middle).rot90();
        cut.cut = Some(Cut::rect(frame).moved(turned));
        let image = still(vec![cut], Color32::TRANSPARENT);
        assert_eq!(pixel(&image, 132, 66 + 24), Color32::RED);
        assert_eq!(pixel(&image, 132 + 16, 66), Color32::TRANSPARENT);

        let mut words = layer(
            Drawn::Text {
                anchor: middle,
                alignment: eframe::egui::Align2::CENTER_CENTER,
                content: "MMMMMMMMMMMM".to_owned(),
                size: 30.0,
                font: starvizion_render::TextFont::default(),
                letters: starvizion_render::Letters::default(),
                wrap: f32::INFINITY,
                stacked: false,
            },
            Color32::RED,
        );
        words.cut = Some(Cut::rect(frame));
        let image = still(vec![words], Color32::TRANSPARENT);
        let is_inside = |x: usize, y: usize| x.abs_diff(132) <= 28 && y.abs_diff(66) <= 15;
        let mut drawn = 0;
        for y in 0..image.height() {
            for x in 0..image.width() {
                if pixel(&image, x, y) != Color32::TRANSPARENT {
                    assert!(is_inside(x, y), "{x}, {y}");
                    drawn += 1;
                }
            }
        }
        assert!(drawn > 200, "the words that are inside are there: {drawn}");
    }

    #[test]
    fn a_see_through_shape_has_no_seams_and_shows_what_is_behind_it() {
        let half_white = Color32::from_rgba_unmultiplied(255, 255, 255, 128);
        let image = still(vec![circle(40.0, half_white)], Color32::BLACK);

        let middle = pixel(&image, 132, 66);
        assert_eq!(middle, Color32::from_rgb(128, 128, 128));
        for y in 40..92 {
            for x in 106..158 {
                assert_eq!(pixel(&image, x, y), middle, "at {x}, {y}");
            }
        }
        assert_eq!(pixel(&image, 0, 0), Color32::BLACK);
    }

    #[test]
    fn words_are_drawn_whole_also_while_they_are_arriving_or_waving() {
        let words = |letters| {
            let text = Drawn::Text {
                anchor: Pos2::new(100.0, 50.0),
                alignment: Align2::CENTER_CENTER,
                content: "Fuel low".to_owned(),
                size: 30.0,
                font: TextFont::default(),
                letters,
                wrap: f32::INFINITY,
                stacked: false,
            };
            still(vec![layer(text, Color32::WHITE)], Color32::TRANSPARENT)
        };
        let all = words(Letters::default());

        let lit = all.pixels.iter().filter(|pixel| pixel.a() > 128).count();
        assert!((400..6000).contains(&lit), "{lit} pixels are lit");
        let arriving = Letters {
            kept: 0,
            arriving: Some(starvizion_render::Arriving {
                reached: 0.0,
                soft: 0.0,
            }),
            wave: Some(starvizion_render::LetterWave {
                height: 9.0,
                phase: 1.0,
            }),
            scroll: None,
        };
        assert_eq!(words(arriving), all);
    }

    #[test]
    fn a_drawing_on_its_way_out_is_not_on_a_still() {
        let still_of = |here| {
            let picture = Picture {
                layers: vec![circle(30.0, Color32::RED)],
                background: Color32::TRANSPARENT,
                effects: vec![crate::effects::Playing {
                    layer: 0,
                    drawing: crate::effects::Drawing {
                        engram: starvizion_model::EngramId::generate(),
                        nth: 0,
                    },
                    effects: crate::effects::Effects::NONE,
                    dimming: crate::effects::Dimming::NONE,
                    here,
                    room: Rect::from_min_size(Pos2::ZERO, Vec2::new(200.0, 100.0)),
                }],
                soft: Vec::new(),
            };
            let window = WindowSize::new(200.0, 100.0).unwrap();
            let context = egui::Context::default();
            let fonts = SystemFonts::none();
            draw(&context, &fonts, &picture, (window, MOST_ENLARGED))
        };
        assert_eq!(pixel(&still_of(true), 132, 66), Color32::RED);
        assert_eq!(pixel(&still_of(false), 132, 66), Color32::TRANSPARENT);
    }

    #[test]
    fn a_drawing_that_pulses_or_flickers_is_wholly_there_on_a_still() {
        let mut picture = Picture {
            layers: vec![circle(30.0, Color32::RED)],
            background: Color32::TRANSPARENT,
            effects: Vec::new(),
            soft: Vec::new(),
        };
        // As it is at the faintest.
        picture.layers[0].motion.fade = 0.0;
        let window = WindowSize::new(200.0, 100.0).unwrap();
        let context = egui::Context::default();
        let still = draw(
            &context,
            &SystemFonts::none(),
            &picture,
            (window, MOST_ENLARGED),
        );
        assert_eq!(pixel(&still, 132, 66), Color32::RED);
    }

    #[test]
    fn a_window_smaller_or_far_larger_than_a_card_has_a_still_too() {
        let picture = Picture {
            layers: vec![circle(500.0, Color32::GREEN)],
            background: Color32::TRANSPARENT,
            effects: Vec::new(),
            soft: Vec::new(),
        };
        for (width, height, expected) in [
            (20.0, 10.0, [40, 20]),
            (4000.0, 2.0, [LONGEST_SIDE, 1]),
            (0.5, 0.5, [1, 1]),
        ] {
            let window = WindowSize::new(width, height).unwrap();
            let context = egui::Context::default();
            let image = draw(
                &context,
                &SystemFonts::none(),
                &picture,
                (window, MOST_ENLARGED),
            );
            assert_eq!(image.size, expected);
        }
    }

    #[test]
    fn a_saved_still_reads_back_the_same_and_anything_else_is_refused() {
        let image = still(vec![circle(30.0, Color32::RED)], Color32::TRANSPARENT);
        let png = to_png(&image).unwrap();
        let read = from_png(&png).unwrap();
        assert_eq!(read.size, image.size);
        assert_eq!(pixel(&read, 132, 66), Color32::RED);
        assert_eq!(pixel(&read, 0, 0), Color32::TRANSPARENT);

        assert!(from_png(b"not a picture").is_err());
        assert!(from_png(&png[..png.len() / 2]).is_err());
        let too_large = ColorImage::filled([LONGEST_SIDE + 1, 1], Color32::RED);
        let too_large = to_png(&too_large).unwrap();
        assert!(matches!(from_png(&too_large), Err(StillError::NotAStill)));
    }

    #[test]
    fn a_still_with_soft_effects_is_asked_for_as_the_drawing_settles() {
        use crate::off_screen::tests::{glowing, stand_in};
        let window = (WindowSize::new(200.0, 100.0).unwrap(), MOST_ENLARGED);
        let (off_screen, asked) = stand_in();
        let mut picture = glowing();
        picture.layers[0].motion.offset = Vec2::new(9.0, 0.0);
        let moving = picture.clone();
        let asking = std::thread::spawn(move || draw_soft(&off_screen, &moving, window));
        let (drawn, view, then) = loop {
            if let Some(next) = asked.next() {
                break next;
            }
            std::thread::yield_now();
        };
        assert_eq!(drawn.soft, picture.soft);
        assert_eq!(drawn.layers[0].motion, Motion::NONE);
        assert_eq!(view.size, [LONGEST_SIDE as u32, LONGEST_SIDE as u32 / 2]);
        let image = ColorImage::filled([2, 2], Color32::RED);
        then(Some(image.clone()));
        assert_eq!(asking.join().unwrap(), Some(image));

        let (off_screen, asked) = stand_in();
        picture.soft.clear();
        assert_eq!(draw_soft(&off_screen, &picture, window), None);
        assert!(asked.next().is_none(), "the processor draws it");
        drop(asked);
        assert_eq!(draw_soft(&off_screen, &glowing(), window), None);
    }
}
