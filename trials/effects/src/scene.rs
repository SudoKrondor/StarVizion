//! What the trial draws: a shape, a line and text that move, over a two-coloured panel that covers
//! the left of the window. The right is left empty, so what is behind the window shows there.

use egui::epaint::{ClippedShape, PathShape, Shape};
use egui::{Color32, Context, FontId, Pos2, Rect, Stroke, pos2, vec2};

use crate::effects::{Blend, Effects, Layer};

const ORANGE: Color32 = Color32::from_rgb(0xFF, 0x71, 0x00);
const BLUE: Color32 = Color32::from_rgb(0x7F, 0xD4, 0xFF);

/// The steps "Show each in turn" goes through.
pub fn steps() -> Vec<(&'static str, Effects)> {
    let none = Effects::NONE;
    let glow = Effects {
        glow: 1.5,
        glow_size: 8.0,
        ..none
    };
    vec![
        ("No effect", none),
        ("Glow, small", glow),
        (
            "Glow, large",
            Effects {
                glow: 2.0,
                glow_size: 30.0,
                ..none
            },
        ),
        (
            "Glow, blue",
            Effects {
                glow_colour: Some(BLUE),
                ..glow
            },
        ),
        (
            "Inner glow",
            Effects {
                inner_glow: 1.0,
                inner_size: 5.0,
                ..none
            },
        ),
        ("Blur", Effects { blur: 5.0, ..none }),
        (
            "Edge fade",
            Effects {
                edge_fade: 4.0,
                ..none
            },
        ),
        (
            "Add",
            Effects {
                blend: Blend::Add,
                ..none
            },
        ),
        (
            "Screen",
            Effects {
                blend: Blend::Screen,
                ..none
            },
        ),
        (
            "Multiply",
            Effects {
                blend: Blend::Multiply,
                ..none
            },
        ),
        (
            "Glow and Add",
            Effects {
                blend: Blend::Add,
                ..glow
            },
        ),
        (
            "All four",
            Effects {
                inner_glow: 1.0,
                inner_size: 4.0,
                blur: 1.0,
                edge_fade: 2.0,
                ..glow
            },
        ),
    ]
}

/// The moving scene at `time` seconds, in a pass of `context`, in points.
pub fn moving(
    context: &Context,
    size: egui::Vec2,
    time: f32,
    caption: &str,
    effects: Effects,
) -> Vec<(Vec<Shape>, Effects)> {
    let unit = size.min_elem() / 300.0;
    let sway = (time * 1.5).sin() * 60.0 * unit;
    let middle = size.x / 2.0;
    let panel = |top: f32, colour| {
        let rect = Rect::from_min_size(
            pos2(20.0 * unit, top * unit),
            vec2(middle - 20.0 * unit, 90.0 * unit),
        );
        Shape::rect_filled(rect, 0.0, colour)
    };
    let dot = Shape::circle_filled(pos2(middle + sway, 80.0 * unit), 28.0 * unit, ORANGE);
    let line = PathShape::line(
        (0..=40)
            .map(|i| {
                let x = i as f32 / 40.0;
                let y = 150.0 + 14.0 * (x * 12.0 + time * 2.0).sin();
                pos2((40.0 + 220.0 * x) * unit + sway * 0.2, y * unit)
            })
            .collect::<Vec<Pos2>>(),
        Stroke::new(3.0 * unit, BLUE),
    );
    let words = |text: &str, at: Pos2, height: f32, colour| {
        let font = FontId::proportional(height);
        let galley = context.fonts_mut(|fonts| fonts.layout_no_wrap(text.to_owned(), font, colour));
        Shape::galley(at - vec2(galley.size().x / 2.0, 0.0), galley, colour)
    };
    let text = words(
        "Speed 420",
        pos2(middle - sway * 0.4, 185.0 * unit),
        34.0 * unit,
        ORANGE,
    );
    let caption = words(
        caption,
        pos2(middle, 262.0 * unit),
        16.0 * unit,
        Color32::WHITE,
    );
    vec![
        (
            vec![
                panel(40.0, Color32::from_rgb(0x20, 0x60, 0xA0)),
                panel(
                    130.0,
                    Color32::from_rgba_unmultiplied(0xA0, 0x30, 0x60, 160),
                ),
            ],
            Effects::NONE,
        ),
        (vec![dot], effects),
        (vec![line.into()], effects),
        (vec![text], effects),
        (vec![caption], Effects::NONE),
    ]
}

/// Shapes as triangles the painter takes. The pass that made them must have ended.
pub fn layers(
    context: &Context,
    size: egui::Vec2,
    pixels_per_point: f32,
    scene: Vec<(Vec<Shape>, Effects)>,
) -> Vec<Layer> {
    let clip_rect = Rect::from_min_size(Pos2::ZERO, size);
    scene
        .into_iter()
        .map(|(shapes, effects)| {
            let clipped = shapes
                .into_iter()
                .map(|shape| ClippedShape::new(clip_rect, shape))
                .collect();
            Layer {
                primitives: context.tessellate(clipped, pixels_per_point),
                effects,
            }
        })
        .collect()
}
