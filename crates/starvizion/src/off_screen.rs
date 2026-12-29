//! Pictures with a Glia's soft effects (`gpu_effects.rs`) for the main window: a Synapse's preview and the
//! stills on cards. The main window may not draw with OpenGL (D32), so they are drawn off screen, on a
//! thread of their own with an OpenGL context of its own, and read back. The context is that of a window
//! which is never shown ([`own_window::Host`](crate::own_window::Host) makes both).

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use eframe::egui::{
    self, ClippedPrimitive, ColorImage, Pos2, RawInput, Rect, TexturesDelta, Vec2, ViewportId,
    emath::TSTransform,
};
use eframe::egui_glow;

use crate::fonts::{self, SystemFonts};
use crate::gpu_effects::{self, Effects, Target};
use crate::own_window::Gl;
use crate::vizlet_picture::Picture;
use crate::vizlet_windows::paint_picture;

/// Hands the OpenGL over from the event loop's thread, which makes it, to the one that draws with it.
pub type OffScreenLink = Arc<Mutex<Option<Gl>>>;

/// A face new to the context is there from its next pass, and what it needs may take one more.
const PASSES: usize = 3;

/// What part of a picture is drawn, and how large.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// How large the image is, in pixels.
    pub size: [u32; 2],
    pub pixels_per_point: f32,
    /// What is drawn, in the points of the picture's window; its corner is the image's.
    pub shown: Rect,
    /// How much larger than in its window.
    pub enlarged: f32,
}

/// Takes the image; `None` if it could not be drawn, which was logged.
type Then = Box<dyn FnOnce(Option<ColorImage>) + Send>;

enum Message {
    Draw(Box<(Picture, View)>, Then),
    End,
}

/// Has pictures drawn off screen.
#[derive(Clone)]
pub struct OffScreen {
    messages: Sender<Message>,
}

impl OffScreen {
    /// Starts the thread, which draws Texts in `fonts` with the OpenGL that `link` will have.
    ///
    /// # Errors
    ///
    /// If there can be no such thread.
    pub fn start(
        fonts: Arc<SystemFonts>,
        link: OffScreenLink,
    ) -> std::io::Result<(OffScreen, JoinHandle<()>)> {
        let (messages, to_do) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("off screen".to_owned())
            .spawn(move || work(&to_do, &fonts, &link))?;
        Ok((OffScreen { messages }, thread))
    }

    /// Has the thread draw `picture` and give the image to `then`, which it drops if it has ended.
    pub fn draw(&self, picture: Picture, view: View, then: Then) {
        let order = Message::Draw(Box::new((picture, view)), then);
        // WHY: a thread that has ended drops `then`, by which its owner sees that no image comes.
        let _ = self.messages.send(order);
    }

    /// Has the thread end once everything asked for before is drawn.
    pub fn end(&self) {
        // WHY: one that has ended already is what is wanted.
        let _ = self.messages.send(Message::End);
    }
}

fn work(to_do: &Receiver<Message>, fonts: &SystemFonts, link: &OffScreenLink) {
    let mut gl: Option<Gl> = None;
    let mut artist = Artist::default();
    let mut failed = false;
    while let Ok(Message::Draw(order, then)) = to_do.recv() {
        if gl.is_none() {
            gl = link.lock().unwrap_or_else(PoisonError::into_inner).take();
        }
        let (picture, view) = *order;
        let image = match &mut gl {
            Some(gl) if !failed => gl
                .with_current(|painter, effects| {
                    artist.draw((painter, effects), fonts, &picture, view)
                })
                .inspect_err(|error| {
                    failed = true;
                    tracing::warn!(
                        %error,
                        "previews and cards cannot show the glows, blurs and blend modes of Glias"
                    );
                })
                .ok(),
            _ => None,
        };
        then(image);
    }
}

/// What is kept from one image to the next.
#[derive(Default)]
struct Artist {
    /// With the fonts already in it.
    egui: egui::Context,
    target: Option<Target>,
}

impl Artist {
    /// Draws `picture` as its window does, with the same painting and the same effects. The painter's context
    /// is current.
    fn draw(
        &mut self,
        (painter, effects): (&mut egui_glow::Painter, &mut Effects),
        fonts: &SystemFonts,
        picture: &Picture,
        view: View,
    ) -> Result<ColorImage, String> {
        let primitives = self.shapes(painter, fonts, picture, view);
        if self.target.as_ref().map(Target::size) != Some(view.size) {
            if let Some(old) = self.target.take() {
                old.destroy(painter.gl());
            }
            self.target = Some(Target::new(painter.gl(), view.size)?);
        }
        let target = self.target.as_ref().expect("just made");
        target.begin(painter.gl());
        let Some(mut runs) = gpu_effects::split(&primitives) else {
            painter.paint_primitives(view.size, view.pixels_per_point, &primitives);
            return Ok(target.read(painter.gl()));
        };
        for run in &mut runs {
            run.soft = run.soft.map(|soft| soft.enlarged(view.enlarged));
        }
        let screen = (view.size, view.pixels_per_point);
        effects.paint(painter, screen, &runs, Some(target))?;
        Ok(target.read(painter.gl()))
    }

    /// What egui makes of `picture`, its fonts given to `painter`.
    fn shapes(
        &self,
        painter: &mut egui_glow::Painter,
        fonts: &SystemFonts,
        picture: &Picture,
        view: View,
    ) -> Vec<ClippedPrimitive> {
        let [width, height] = view.size.map(|side| side as f32 / view.pixels_per_point);
        let to_image = TSTransform::new(-view.shown.min.to_vec2() * view.enlarged, view.enlarged);
        let mut shapes = Vec::new();
        for _ in 0..PASSES {
            let mut input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height))),
                max_texture_side: Some(painter.max_texture_side()),
                ..RawInput::default()
            };
            input
                .viewports
                .entry(ViewportId::ROOT)
                .or_default()
                .native_pixels_per_point = Some(view.pixels_per_point);
            let mut output = self.egui.run_ui(input, |ui| {
                // WHY: moved and enlarged as a whole, as the preview does with a picture without effects.
                ui.ctx().set_transform_layer(ui.layer_id(), to_image);
                // WHY: `with_clip_rect` would also cut it to the image's own size, before the layer is moved, and
                // a part far from the window's corner came out empty.
                let mut onto = ui.painter().clone();
                onto.set_clip_rect(view.shown);
                onto.rect_filled(view.shown, 0.0, picture.background);
                let face_of = |font: &_| fonts::face(ui.ctx(), fonts, font);
                paint_picture(&onto, view.shown, picture, &face_of);
            });
            give_textures(painter, &mut output.textures_delta);
            shapes = output.shapes;
            let again = (output.viewport_output.get(&ViewportId::ROOT))
                .is_some_and(|viewport| viewport.repaint_delay.is_zero());
            if !again {
                break;
            }
        }
        self.egui.tessellate(shapes, view.pixels_per_point)
    }
}

fn give_textures(painter: &mut egui_glow::Painter, textures: &mut TexturesDelta) {
    for (id, deltas) in textures.set.drain() {
        for delta in deltas {
            painter.set_texture(id, &delta);
        }
    }
    for id in textures.free.drain() {
        painter.free_texture(id);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use eframe::egui::Color32;

    use super::*;
    use crate::gpu_effects::tests::{glow, inner_glow, picture_of, soft, square};
    use crate::vizlet_picture::SoftEffects;
    use starvizion_model::Rgba;

    /// What a preview or a card asked for, which a test draws itself, or not.
    pub struct Asked(Receiver<Message>);

    impl Asked {
        /// The next one asked for, if there is one now, and what takes its image.
        pub fn next(&self) -> Option<(Picture, View, Then)> {
            match self.0.try_recv().ok()? {
                Message::Draw(order, then) => Some((order.0, order.1, then)),
                Message::End => None,
            }
        }

        /// Answers every one with an image of one `colour`, or with none, until nobody can ask any more.
        pub fn answer_all(self, colour: Option<Color32>) {
            for message in self.0 {
                let Message::Draw(order, then) = message else {
                    return;
                };
                let size = order.1.size.map(|side| side as usize);
                then(colour.map(|colour| ColorImage::filled(size, colour)));
            }
        }
    }

    /// One without a thread.
    pub fn stand_in() -> (OffScreen, Asked) {
        let (messages, asked) = mpsc::channel();
        (OffScreen { messages }, Asked(asked))
    }

    /// An orange square from 50 to 150 with every soft effect.
    pub fn glowing() -> Picture {
        let effects = SoftEffects {
            glow: glow(12.0, Some(Rgba::opaque(0xFF, 0xF0, 0))),
            inner_glow: inner_glow(8.0, Rgba::opaque(0, 0, 0xFF)),
            edge_fade: soft(2.0),
            blur: soft(2.0),
            shadow_blur: None,
            ..SoftEffects::NONE
        };
        let orange = Color32::from_rgb(0xFF, 0x70, 0);
        picture_of(vec![square(50.0, 150.0, orange)], effects)
    }

    /// What the graphics card draws. Linux only, as `gpu_effects`'s `on_the_card` is.
    #[cfg(target_os = "linux")]
    mod drawn {
        use eframe::egui::{pos2, vec2};

        use super::*;
        use crate::gpu_effects::tests::on_the_card;
        use crate::gpu_effects::{GpuEffects, Needs};

        const SIZE: [u32; 2] = [203, 201];

        fn view(size: [u32; 2], pixels_per_point: f32, shown: Rect, enlarged: f32) -> View {
            View {
                size,
                pixels_per_point,
                shown,
                enlarged,
            }
        }

        fn window() -> Rect {
            Rect::from_min_size(Pos2::ZERO, vec2(SIZE[0] as f32, SIZE[1] as f32))
        }

        /// The images of `picture` as each of `views` has it, one after the other with the same OpenGL.
        fn images(picture: &Picture, views: &[View]) -> Vec<ColorImage> {
            let mut screen = on_the_card::OffScreen::new([16, 16]);
            let (mut artist, mut effects) = (Artist::default(), Effects::NotNeeded);
            let fonts = SystemFonts::none();
            let draw = |view: &View| {
                let with = (&mut screen.painter, &mut effects);
                artist.draw(with, &fonts, picture, *view).unwrap()
            };
            views.iter().map(draw).collect()
        }

        fn at(image: &ColorImage, x: usize, y: usize) -> [i32; 4] {
            (image.pixels[y * image.width() + x].to_array()).map(i32::from)
        }

        fn assert_close(one: [i32; 4], other: [i32; 4], most: i32, place: &str) {
            let apart = one.iter().zip(other).map(|(a, b)| (a - b).abs()).max();
            assert!(apart <= Some(most), "{place}: {one:?} and {other:?}");
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn a_picture_off_screen_is_the_same_as_in_its_window() {
            let picture = glowing();
            let mut screen = on_the_card::OffScreen::new(SIZE);
            let gl = Arc::clone(screen.painter.gl());
            let effects = GpuEffects::new(gl, SIZE, Needs::of(&picture.soft[0].1)).unwrap();
            screen.draw(&effects, &picture);
            let places = (0..SIZE[1] as usize).step_by(5);
            let places = places.flat_map(|y| (0..SIZE[0] as usize).step_by(5).map(move |x| (x, y)));
            let there = places.map(|(x, y)| ((x, y), screen.pixel(x as i32, y as i32)));
            // WHY: all read before `images` makes another context the current one.
            let there: Vec<_> = there.collect();
            effects.destroy();
            drop(screen);

            let image = &images(&picture, &[view(SIZE, 1.0, window(), 1.0)])[0];
            let lit = |x: usize, y: usize| at(image, x, y)[3] > 0;
            assert!(lit(100, 45) && !lit(5, 5), "it glows");
            for ((x, y), there) in there {
                let place = format!("at {x}, {y}");
                assert_close(at(image, x, y), there.map(i32::from), 1, &place);
            }
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn a_part_farther_from_the_corner_than_the_image_is_large_is_drawn() {
            let orange = Color32::from_rgb(0xFF, 0x70, 0);
            let around = Rect::from_min_max(pos2(70.0, 127.0), pos2(230.0, 173.0));
            let part = view([320, 92], 2.0, around, 1.0);
            for soft in [soft_glow(), SoftEffects::default()] {
                let picture = picture_of(vec![square(140.0, 160.0, orange)], soft);
                let image = &images(&picture, &[part])[0];
                assert_close(at(image, 160, 46), [0xFF, 0x70, 0, 0xFF], 2, "its middle");
                assert_eq!(at(image, 4, 4)[3], 0, "its corner");
            }
        }

        fn soft_glow() -> SoftEffects {
            SoftEffects {
                glow: glow(8.0, None),
                ..SoftEffects::default()
            }
        }

        /// How long Released and Pressed of 24 Synapses take, as large as WHEN PRESSED shows them and all with soft
        /// effects: `cargo test --release -- --ignored --nocapture forty_eight`.
        #[test]
        #[ignore = "needs a graphics card, measures and prints"]
        fn forty_eight_small_pictures() {
            let picture = glowing();
            let small = view([292, 92], 2.0, window(), 0.25);
            for _ in 0..3 {
                let start = std::time::Instant::now();
                let drawn = images(&picture, &[small; 48]);
                let took = start.elapsed().as_secs_f64() * 1000.0;
                let is_lit = |image: &ColorImage| image.pixels.iter().any(|pixel| pixel.a() > 0);
                assert!(drawn.len() == 48 && drawn.iter().all(is_lit));
                println!("48 pictures, the graphics card made ready first: {took:.1} ms");
            }
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn effects_are_as_much_larger_or_smaller_as_the_drawing() {
            let half = SIZE.map(|side| side / 2);
            let part = Rect::from_min_size(pos2(20.0, 30.0), vec2(100.0, 90.0));
            let views = [
                view(SIZE, 1.0, window(), 1.0),
                view(SIZE.map(|side| side * 2), 1.0, window(), 2.0),
                view(SIZE.map(|side| side * 2), 2.0, window(), 1.0),
                view(half, 0.5, window(), 1.0),
                view([200, 180], 1.0, part, 2.0),
            ];
            let images = images(&glowing(), &views);
            // Outside, in the light; inside, in the light; in the middle.
            for x in [36, 40, 44, 58, 62, 100] {
                let place = |image: &str| format!("{image} at {x}");
                let once = at(&images[0], x, 100);
                assert_close(at(&images[1], x * 2, 200), once, 14, &place("enlarged"));
                assert_close(
                    at(&images[2], x * 2, 200),
                    once,
                    14,
                    &place("a fine screen"),
                );
                assert_close(at(&images[3], x / 2, 50), once, 40, &place("a card"));
                let moved = at(&images[4], (x - 20) * 2, (100 - 30) * 2);
                assert_close(moved, at(&images[1], x * 2, 200), 2, &place("a part"));
            }
        }

        #[test]
        #[ignore = "needs a graphics card, which the build server has none of"]
        fn a_picture_without_soft_effects_after_one_with_them_is_drawn_too() {
            let mut screen = on_the_card::OffScreen::new([16, 16]);
            let (mut artist, mut effects) = (Artist::default(), Effects::NotNeeded);
            let fonts = SystemFonts::none();
            let mut plain = glowing();
            plain.soft.clear();
            plain.background = Color32::GREEN;
            for (picture, corner) in [(glowing(), [0; 4]), (plain, [0, 255, 0, 255])] {
                let with = (&mut screen.painter, &mut effects);
                let whole = view(SIZE, 1.0, window(), 1.0);
                let image = artist.draw(with, &fonts, &picture, whole).unwrap();
                assert_eq!(at(&image, 2, 2), corner);
                assert!(at(&image, 100, 100)[0] > 200);
            }
        }
    }
}
