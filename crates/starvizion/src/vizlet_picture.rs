//! How a Vizlet's window draws the Engrams that reach its layers, as `render` takes them
//! (`docs/vizlet-and-node-system.md`, Engrams; D26). Which Engrams those are, and what the
//! Synapses changed on them, is the runtime's work (`runtime.rs`).
//!
//! Settings are in egui points, which are logical pixels (D33). Every shape and a gradient are
//! drawn natively (Render slice 12), and so are a drop shadow and a Text's font, bold and italic
//! (D55); glow, edge fade and edge line are not yet. How much a type-writer Text shows is
//! `typewriter.rs`'s work, each frame.

use eframe::egui::{Align, Align2, Color32, Pos2, Rect, Vec2, pos2};
use starvizion_model::{
    CaptureBackground, EndCaps, Engram, Look, Paint, Point, Rgba, SettingValue, Shape,
    TextAlignment, TextGrowth, Vizlet,
};
use starvizion_render::{
    Caps, Dashes, Form, GradientStop, Layer, Outline, Primitive, Shadow, TextFont, Turn,
};

/// The most sides, points or ticks a shape is drawn with.
// WHY: a count driven by a Synapse could run away to millions and stall the window's drawing
// (Krondor, 2026-12-12; Alan set it to 100 the same day).
const MAX_COUNT: f32 = 100.0;

/// The longest length a shape is drawn with, either way, as the Selected Node panel's fields allow.
// WHY: a Synapse can drive a length to any number, and one too large for f32 becomes infinite,
// which egui cannot tessellate.
const LONGEST: f64 = 10_000.0;

/// One Vizlet window's contents.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    /// Back to front.
    pub layers: Vec<Layer>,
    /// Filled before the layers: transparent, or a capture window's solid colour.
    pub background: Color32,
    /// The Texts whose type-writer is on.
    pub typewriters: Vec<TypeWriter>,
}

/// A Text layer whose words appear a character at a time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeWriter {
    /// Its place in [`Picture::layers`].
    pub layer: usize,
    /// Characters a second.
    pub speed: f64,
}

/// An Engram on its way to a window, as the Synapses before it left it: its stored values with
/// the driven ones replaced, and where its size anchor sits.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnEngram {
    pub engram: Engram,
    /// Logical pixels right of the window's centre. May lie past the edge between Synapses; only
    /// drawing stops it there.
    pub x: f64,
    /// Logical pixels below the window's centre.
    pub y: f64,
    /// Degrees, clockwise, around the Engram's pivot.
    pub rotation: f64,
}

impl DrawnEngram {
    /// As stored: centred, not turned.
    pub fn stored(engram: Engram) -> DrawnEngram {
        DrawnEngram {
            engram,
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
        }
    }
}

/// `engrams` in `vizlet`'s window, given back to front.
pub fn picture<'a>(vizlet: &Vizlet, engrams: impl Iterator<Item = &'a DrawnEngram>) -> Picture {
    let size = vizlet.window.size;
    let half = Vec2::new(size.width(), size.height()) / 2.0;
    let mut layers = Vec::new();
    let mut typewriters = Vec::new();
    for drawn in engrams {
        let Some(layer) = drawn_layer(drawn, half) else {
            continue;
        };
        if let Some(speed) = typewriter_speed(&drawn.engram) {
            typewriters.push(TypeWriter {
                layer: layers.len(),
                speed,
            });
        }
        layers.push(layer);
    }
    Picture {
        layers,
        background: background(vizlet),
        typewriters,
    }
}

/// The type-writer speed of a Text whose type-writer is on.
fn typewriter_speed(engram: &Engram) -> Option<f64> {
    let typing = engram.shape().text().is_some() && on_off(engram, "TypeWriter");
    typing.then(|| f64::from(number(engram, "TypeWriterSpeed")))
}

/// `drawn` in a window whose centre is `half` from its top left corner. Its size anchor stops at
/// the window's edge, whatever its Synapses said (Alan, 2026-12-12).
fn drawn_layer(drawn: &DrawnEngram, half: Vec2) -> Option<Layer> {
    let from_centre = Vec2::new(to_f32(drawn.x), to_f32(drawn.y)).clamp(-half, half);
    let anchor_at = half.to_pos2() + from_centre;
    let mut layer = layer(&drawn.engram, anchor_at)?;
    if let Primitive::Text {
        anchor,
        alignment,
        size,
        wrap,
        ..
    } = &mut layer.primitive
    {
        let (left, right) = text_box(&drawn.engram, anchor.x, *size, half.x * 2.0);
        anchor.x = match alignment.x() {
            Align::Min => left,
            Align::Center => (left + right) / 2.0,
            Align::Max => right,
        };
        *wrap = right - left;
    }
    let degrees = drawn.rotation.rem_euclid(360.0);
    if degrees != 0.0 {
        layer.turn = Some(Turn {
            radians: to_f32(degrees).to_radians(),
            pivot: pivot_at(&drawn.engram, anchor_at),
        });
    }
    Some(layer)
}

/// The left and right edges of a Text's box (D57): `WrapWidth` wide, or the window's width when
/// it is 0, placed at `x` by the Engram's size anchor as any shape is, and stopped at the
/// window's edges. Its lines are aligned left, centre or right inside it and wrap at its edges.
/// Never narrower than the font size, so a word still shows a letter to a line.
fn text_box(engram: &Engram, x: f32, size: f32, window: f32) -> (f32, f32) {
    let asked = number(engram, "WrapWidth");
    let width = if asked > 0.0 { asked } else { window };
    // WHY: the size anchor runs from -1 (the box's left edge on X) to 1 (its right edge).
    let anchor = to_f32(engram.anchors.size.x());
    let left = (x - width * (anchor + 1.0) / 2.0).max(0.0);
    let right = (left + width).min(window);
    let left = left.min(right - size).max(0.0);
    (left, right.max(left + size))
}

/// Where the rotation pivot of `engram` is with its size anchor at `anchor_at`.
fn pivot_at(engram: &Engram, anchor_at: Pos2) -> Pos2 {
    let bounds = match engram.shape() {
        Shape::Ellipse | Shape::Rectangle => Rect::from_center_size(Pos2::ZERO, box_size(engram)),
        // WHY: a text's box is known only once egui lays it out, so it turns where it is placed.
        Shape::TextBox(_) | Shape::TextCanvas(_) => return anchor_at,
        shape => form(engram, shape).bounds(),
    };
    let (size, pivot) = (engram.anchors.size, engram.anchors.pivot());
    let apart = Vec2::new(to_f32(pivot.x() - size.x()), to_f32(pivot.y() - size.y()));
    anchor_at + apart * bounds.size() / 2.0
}

/// How `engram` is drawn with its size anchor at `center`; `None` if it is not shown.
fn layer(engram: &Engram, center: Pos2) -> Option<Layer> {
    let look = &engram.look;
    if !look.shown {
        return None;
    }
    let primitive = match engram.shape() {
        Shape::Ellipse => {
            let size = box_size(engram);
            Primitive::Ellipse {
                center: box_around(engram, center, size).center(),
                radius: size / 2.0,
            }
        }
        Shape::Rectangle => {
            let size = box_size(engram);
            let corner_radius = if on_off(engram, "RoundedCorners") {
                number(engram, "CornerRadius")
            } else {
                0.0
            };
            Primitive::Rectangle {
                rect: box_around(engram, center, size),
                corner_radius,
            }
        }
        // WHY: a text's box is known only once egui lays it out, so its alignment places it at
        // the centre instead of its anchor (Krondor, 2026-12-11).
        Shape::TextBox(text) | Shape::TextCanvas(text) => Primitive::Text {
            anchor: center,
            alignment: text_alignment(text.alignment, text.grows),
            content: text.content.clone(),
            size: number(engram, "FontSize"),
            font: TextFont {
                family: text.font_family.clone(),
                bold: on_off(engram, "Bold"),
                italic: on_off(engram, "Italic"),
            },
            shown: None,
            wrap: f32::INFINITY,
        },
        shape => {
            let form = form(engram, shape);
            Primitive::Figure {
                figure: form.figure(origin_for(engram, center, form.bounds())),
            }
        }
    };
    Some(Layer {
        primitive,
        paint: paint(&look.color, look.fill_alpha),
        filled: look.fill,
        outline: look.outline.then(|| outline(look)),
        opacity: to_f32(look.opacity),
        turn: None,
        shadow: look.shadow.map(|shadow| Shadow {
            offset: Vec2::new(to_f32(shadow.x), to_f32(shadow.y)),
            color: color32(shadow.color),
        }),
    })
}

/// A native shape other than Ellipse, Rectangle and Text, from its settings.
// WHY: one arm per shape, each reading that shape's settings by name; split up it would only
// scatter the list of shapes.
fn form(engram: &Engram, shape: &Shape) -> Form {
    let n = |name| number(engram, name);
    match shape {
        Shape::Triangle => Form::Triangle {
            width: n("Width"),
            height: n("Height"),
            top_point: n("TopPointPosition"),
        },
        Shape::Polygon => Form::Polygon {
            sides: count(engram, "Sides"),
            width: n("Width"),
            height: n("Height"),
            start_angle: n("StartAngle"),
            corner_radius: n("CornerRadius"),
        },
        Shape::Trapezoid => Form::Trapezoid {
            bottom_width: n("BottomWidth"),
            top_width: n("TopWidth"),
            height: n("Height"),
            top_offset: n("TopOffset"),
        },
        Shape::Star => Form::Star {
            points: count(engram, "PointCount"),
            outer_radius: n("OuterRadius"),
            inner_radius: n("InnerRadius"),
            start_angle: n("StartAngle"),
        },
        Shape::Line(line) => Form::Line {
            start: pos(line.start),
            end: pos(line.end),
            thickness: n("Thickness"),
            bend: n("BendAmount"),
            caps: caps(line.end_caps),
            dashes: dashes(engram),
        },
        Shape::Path(path) => Form::Path {
            points: path.points.iter().copied().map(pos).collect(),
            thickness: n("Thickness"),
            closed: on_off(engram, "Closed"),
            dashes: dashes(engram),
        },
        Shape::Arc => Form::Arc {
            radius: n("Radius"),
            start_angle: n("StartAngle"),
            sweep: n("Sweep"),
            thickness: n("Thickness"),
        },
        Shape::Cross => Form::Cross {
            arm_length: n("ArmLength"),
            arm_thickness: n("ArmThickness"),
            angle: n("Angle"),
        },
        Shape::Arrow => Form::Arrow {
            length: n("Length"),
            head_width: n("HeadWidth"),
            head_length: n("HeadLength"),
            shaft_thickness: on_off(engram, "Shaft").then(|| n("ShaftThickness")),
        },
        Shape::Crosshair => Form::Crosshair {
            arm_length: n("ArmLength"),
            thickness: n("Thickness"),
            centre_gap: n("CentreGap"),
            centre_dot: on_off(engram, "CentreDot"),
        },
        Shape::TickMarks => Form::TickMarks {
            count: count(engram, "Count"),
            radius: n("Radius"),
            tick_length: n("TickLength"),
            thickness: n("Thickness"),
            start_angle: n("StartAngle"),
            sweep: n("Sweep"),
        },
        Shape::BracketCorners => Form::BracketCorners {
            width: n("Width"),
            height: n("Height"),
            arm_length: n("CornerArmLength"),
            thickness: n("Thickness"),
        },
        Shape::Heart => Form::Heart {
            size: n("Size"),
            width_to_height: n("WidthToHeightRatio"),
        },
        Shape::Ellipse | Shape::Rectangle | Shape::TextBox(_) | Shape::TextCanvas(_) => {
            unreachable!("Ellipse, Rectangle and Text are drawn as egui's own shapes")
        }
    }
}

fn dashes(engram: &Engram) -> Option<Dashes> {
    on_off(engram, "Dashed").then(|| Dashes {
        dash: number(engram, "DashLength"),
        gap: number(engram, "GapLength"),
    })
}

fn caps(caps: EndCaps) -> Caps {
    match caps {
        EndCaps::Flat => Caps::Flat,
        EndCaps::Round => Caps::Round,
        EndCaps::Square => Caps::Square,
    }
}

fn pos(point: Point) -> Pos2 {
    pos2(to_f32(point.x), to_f32(point.y))
}

/// The shape's box, from its Width and Height.
fn box_size(engram: &Engram) -> Vec2 {
    Vec2::new(number(engram, "Width"), number(engram, "Height"))
}

/// The box of `size` whose size anchor is at `anchor_at`: an anchor of −1, 0 (the left edge's
/// middle) puts the box to the right of it.
fn box_around(engram: &Engram, anchor_at: Pos2, size: Vec2) -> Rect {
    let centred = Rect::from_center_size(Pos2::ZERO, size);
    Rect::from_center_size(origin_for(engram, anchor_at, centred), size)
}

/// Where a shape's own origin goes so that its size anchor, on `bounds` (its box around that
/// origin), lands at `anchor_at`.
fn origin_for(engram: &Engram, anchor_at: Pos2, bounds: Rect) -> Pos2 {
    let anchor = engram.anchors.size;
    let on_box =
        bounds.center() + Vec2::new(to_f32(anchor.x()), to_f32(anchor.y())) * bounds.size() / 2.0;
    anchor_at - on_box.to_vec2()
}

fn outline(look: &Look) -> Outline {
    let paint = match look.outline_color {
        Some(color) => paint(&Paint::Solid(color), look.outline_alpha),
        None => paint(&look.color, look.outline_alpha),
    };
    Outline {
        thickness: to_f32(look.outline_thickness),
        paint,
    }
}

/// `color`, with `alpha` (0 to 1) on top of its own.
fn paint(color: &Paint, alpha: f64) -> starvizion_render::Paint {
    let color32 = |color: Rgba| {
        let a = (f64::from(color.a) * alpha.clamp(0.0, 1.0)).round();
        // WHY: the cast cannot lose anything: 0 to 255, rounded.
        color32(Rgba {
            a: a as u8,
            ..color
        })
    };
    match color {
        Paint::Solid(color) => starvizion_render::Paint::Solid(color32(*color)),
        Paint::Gradient(gradient) => starvizion_render::Paint::Gradient(
            gradient
                .stops()
                .iter()
                .map(|stop| GradientStop {
                    position: to_f32(stop.position),
                    color: color32(stop.color),
                })
                .collect(),
        ),
    }
}

/// A number setting: an angle within one turn either way, so an ever-growing one keeps its
/// precision in f32; anything else within [`LONGEST`].
fn number(engram: &Engram, name: &str) -> f32 {
    match engram.setting(name) {
        Some(SettingValue::Number(value)) => to_f32(match name {
            "StartAngle" | "Angle" => value % 360.0,
            _ => value.clamp(-LONGEST, LONGEST),
        }),
        other => panic!("an Engram's settings always match its shape, but {name} is {other:?}"),
    }
}

/// A count setting, rounded, from 0 to [`MAX_COUNT`]. Shapes that need at least 3 raise it.
fn count(engram: &Engram, name: &str) -> u32 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=MAX_COUNT first"
    )]
    let count = number(engram, name).round().clamp(0.0, MAX_COUNT) as u32;
    count
}

fn on_off(engram: &Engram, name: &str) -> bool {
    match engram.setting(name) {
        Some(SettingValue::OnOff(on)) => on,
        other => panic!("an Engram's settings always match its shape, but {name} is {other:?}"),
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "Engram values are f64 as StarCalc's numbers are; egui draws in f32"
)]
fn to_f32(value: f64) -> f32 {
    value as f32
}

fn background(vizlet: &Vizlet) -> Color32 {
    let window = &vizlet.window;
    match window.capture_background {
        CaptureBackground::Solid(color) if window.capture_window => color32(color),
        CaptureBackground::Solid(_) | CaptureBackground::Transparent => Color32::TRANSPARENT,
    }
}

fn color32(color: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r, color.g, color.b, color.a)
}

/// Where the anchor sits on the text: its left end, its middle or its right end, and its bottom
/// for a Text growing up, its top for one growing down, its middle for one growing both ways.
fn text_alignment(alignment: TextAlignment, grows: TextGrowth) -> Align2 {
    let x = match alignment {
        TextAlignment::Left => Align::LEFT,
        TextAlignment::Center => Align::Center,
        TextAlignment::Right => Align::RIGHT,
    };
    let y = match grows {
        TextGrowth::Up => Align::BOTTOM,
        TextGrowth::Both => Align::Center,
        TextGrowth::Down => Align::TOP,
    };
    Align2([x, y])
}

#[cfg(test)]
mod tests {
    use starvizion_model::{Anchor, PRESETS, Preset, WindowPosition, WindowSettings, WindowSize};

    use super::*;

    const CENTER: Pos2 = Pos2::new(150.0, 100.0);

    fn engram(preset: &str, color: Rgba) -> Engram {
        Engram::new(preset, Preset::named(preset).unwrap(), Look::solid(color))
    }

    /// Sets the number setting called `name`.
    fn set(engram: &mut Engram, name: &str, value: f64) {
        let setting = engram
            .settings_mut()
            .iter_mut()
            .find(|setting| setting.name() == name)
            .unwrap();
        setting.set(SettingValue::Number(value)).unwrap();
    }

    fn circle(radius: f64) -> Engram {
        let mut circle = engram("Circle", Rgba::WHITE);
        set(&mut circle, "Width", radius * 2.0);
        set(&mut circle, "Height", radius * 2.0);
        circle
    }

    fn window() -> WindowSettings {
        WindowSettings {
            size: WindowSize::new(300.0, 200.0).unwrap(),
            position: WindowPosition::default(),
            always_on_top: true,
            click_through: false,
            locked: false,
            overlay: true,
            capture_window: false,
            capture_background: CaptureBackground::Transparent,
            open_at_start: false,
        }
    }

    /// A circle of radius 10 in the 300 × 200 window.
    fn drawn(x: f64, y: f64) -> Layer {
        let drawn = DrawnEngram {
            x,
            y,
            ..DrawnEngram::stored(circle(10.0))
        };
        let vizlet = Vizlet::new("Test", "", window());
        picture(&vizlet, std::iter::once(&drawn)).layers.remove(0)
    }

    fn center_of(layer: &Layer) -> Pos2 {
        match layer.primitive {
            Primitive::Ellipse { center, .. } => center,
            _ => panic!("not an ellipse"),
        }
    }

    #[test]
    fn an_engram_switched_off_is_not_drawn() {
        let mut hidden = circle(10.0);
        hidden.look.shown = false;
        let drawn = DrawnEngram::stored(hidden);
        let vizlet = Vizlet::new("Test", "", window());
        assert!(picture(&vizlet, std::iter::once(&drawn)).layers.is_empty());
    }

    #[test]
    fn x_goes_right_and_y_down_from_the_centre() {
        assert_eq!(center_of(&drawn(0.0, 0.0)), CENTER);
        assert_eq!(center_of(&drawn(30.0, 40.0)), Pos2::new(180.0, 140.0));
    }

    #[test]
    fn a_position_past_the_edge_stops_at_the_edge() {
        assert_eq!(center_of(&drawn(150.0, 100.0)), Pos2::new(300.0, 200.0));
        assert_eq!(center_of(&drawn(151.0, -500.0)), Pos2::new(300.0, 0.0));
        assert_eq!(center_of(&drawn(-1e300, 20.0)), Pos2::new(0.0, 120.0));
    }

    #[test]
    fn an_engram_turns_around_its_pivot() {
        let mut bar = DrawnEngram::stored(engram("Bar", Rgba::WHITE));
        let half = CENTER.to_vec2();
        assert_eq!(drawn_layer(&bar, half).unwrap().turn, None);

        bar.rotation = 450.0;
        let turn = drawn_layer(&bar, half).unwrap().turn.unwrap();
        assert_eq!(turn.radians, std::f32::consts::FRAC_PI_2);
        assert_eq!(turn.pivot, CENTER, "the pivot follows the size anchor");

        bar.engram.anchors.pivot = Some(Anchor::new(1.0, 0.0).unwrap());
        let turn = drawn_layer(&bar, half).unwrap().turn.unwrap();
        assert_eq!(turn.pivot, CENTER + Vec2::new(100.0, 0.0), "its right end");
    }

    #[test]
    fn a_setting_driven_out_of_range_stays_drawable() {
        let mut arc = engram("Arc", Rgba::WHITE);
        set(&mut arc, "Radius", 1e300);
        set(&mut arc, "StartAngle", 3690.0);
        assert_eq!(number(&arc, "Radius"), 10_000.0);
        assert_eq!(number(&arc, "StartAngle"), 90.0);
    }

    #[test]
    fn a_bar_grows_from_its_size_anchor_at_the_left_end() {
        let bar = engram("Bar", Rgba::opaque(0, 255, 0));
        let layer = layer(&bar, CENTER).unwrap();
        assert_eq!(
            layer.primitive,
            Primitive::Rectangle {
                rect: Rect::from_min_max(Pos2::new(150.0, 95.0), Pos2::new(250.0, 105.0)),
                corner_radius: 0.0,
            }
        );
        assert_eq!(
            layer.paint,
            starvizion_render::Paint::Solid(Color32::from_rgb(0, 255, 0))
        );
    }

    #[test]
    fn an_unfilled_rounded_rectangle_is_its_outline_with_its_corners() {
        let mut capsule = engram("Capsule", Rgba::WHITE);
        capsule.look.fill = false;
        capsule.look.outline = true;
        capsule.look.outline_thickness = 3.0;
        capsule.anchors.size = Anchor::new(1.0, 1.0).unwrap();
        let layer = layer(&capsule, CENTER).unwrap();
        assert_eq!(
            layer.primitive,
            Primitive::Rectangle {
                rect: Rect::from_min_max(Pos2::new(90.0, 80.0), CENTER),
                corner_radius: 10.0,
            }
        );
        assert!(!layer.filled);
        assert_eq!(layer.outline.unwrap().thickness, 3.0);
    }

    #[test]
    fn a_text_is_placed_at_the_centre_at_its_font_size() {
        let label = engram("Text box", Rgba::WHITE);
        let layer = layer(&label, CENTER).unwrap();
        assert_eq!(
            layer.primitive,
            Primitive::Text {
                anchor: CENTER,
                alignment: Align2::CENTER_CENTER,
                content: "Text".to_owned(),
                size: 16.0,
                font: TextFont::default(),
                shown: None,
                wrap: f32::INFINITY,
            }
        );
    }

    #[test]
    fn a_texts_box_is_the_window_or_its_wrap_width_placed_by_its_size_anchor() {
        for preset in ["Text box", "Text canvas"] {
            let mut label = engram(preset, Rgba::WHITE);
            assert_eq!(
                text_box(&label, 150.0, 16.0, 300.0),
                (0.0, 300.0),
                "the window"
            );
            assert_eq!(
                text_box(&label, 250.0, 16.0, 300.0),
                (100.0, 300.0),
                "stopped at the window's edge"
            );
            for setting in label.settings_mut() {
                if setting.name() == "WrapWidth" {
                    setting.set(SettingValue::Number(100.0)).unwrap();
                }
            }
            assert_eq!(text_box(&label, 150.0, 16.0, 300.0), (100.0, 200.0));
            label.anchors.size = Anchor::new(-1.0, 0.0).unwrap();
            assert_eq!(
                text_box(&label, 150.0, 16.0, 300.0),
                (150.0, 250.0),
                "its left edge on X"
            );
            assert_eq!(
                text_box(&label, 299.0, 16.0, 300.0),
                (284.0, 300.0),
                "a letter still fits"
            );
        }
    }

    #[test]
    fn left_centre_and_right_align_a_texts_lines_inside_its_box() {
        for preset in ["Text box", "Text canvas"] {
            let mut label = engram(preset, Rgba::WHITE);
            for setting in label.settings_mut() {
                if setting.name() == "WrapWidth" {
                    setting.set(SettingValue::Number(200.0)).unwrap();
                }
            }
            let placed = |label: &Engram| {
                let drawn = DrawnEngram {
                    engram: label.clone(),
                    x: 0.0,
                    y: 0.0,
                    rotation: 0.0,
                };
                let layer = drawn_layer(&drawn, Vec2::new(150.0, 100.0)).unwrap();
                let Primitive::Text { anchor, wrap, .. } = layer.primitive else {
                    panic!("{:?}", layer.primitive);
                };
                (anchor.x, wrap)
            };
            for (alignment, x) in [
                (TextAlignment::Left, 50.0),
                (TextAlignment::Center, 150.0),
                (TextAlignment::Right, 250.0),
            ] {
                label.text_mut().unwrap().alignment = alignment;
                assert_eq!(placed(&label), (x, 200.0), "{alignment:?}");
            }
        }
    }

    #[test]
    fn a_texts_font_bold_italic_shadow_and_type_writer_reach_its_layer() {
        for preset in ["Text box", "Text canvas"] {
            let mut label = engram(preset, Rgba::WHITE);
            label.text_mut().unwrap().font_family = Some("DejaVu Sans".to_owned());
            for setting in label.settings_mut() {
                let value = match setting.name() {
                    "Bold" | "Italic" | "TypeWriter" => SettingValue::OnOff(true),
                    "TypeWriterSpeed" => SettingValue::Number(30.0),
                    _ => continue,
                };
                setting.set(value).unwrap();
            }
            label.look.shadow = Some(starvizion_model::Shadow::DEFAULT);
            let layer = layer(&label, CENTER).unwrap();
            let Primitive::Text { font, .. } = &layer.primitive else {
                panic!("{:?}", layer.primitive);
            };
            let expected = TextFont {
                family: Some("DejaVu Sans".to_owned()),
                bold: true,
                italic: true,
            };
            assert_eq!(*font, expected);
            assert_eq!(
                layer.shadow,
                Some(Shadow {
                    offset: Vec2::new(2.0, 2.0),
                    color: Color32::from_rgba_unmultiplied(0, 0, 0, 153),
                })
            );
            assert_eq!(typewriter_speed(&label), Some(30.0));
            assert_eq!(typewriter_speed(&engram("Rectangle", Rgba::WHITE)), None);
        }
    }

    #[test]
    fn a_text_growing_up_is_anchored_at_its_bottom_and_down_at_its_top() {
        assert_eq!(
            text_alignment(TextAlignment::Left, TextGrowth::Up),
            Align2::LEFT_BOTTOM
        );
        assert_eq!(
            text_alignment(TextAlignment::Center, TextGrowth::Both),
            Align2::CENTER_CENTER
        );
        assert_eq!(
            text_alignment(TextAlignment::Right, TextGrowth::Down),
            Align2::RIGHT_TOP
        );
    }

    #[test]
    fn the_outline_has_the_fills_colour_until_it_has_its_own() {
        let solid = |r, g, b, a| {
            starvizion_render::Paint::Solid(Color32::from_rgba_unmultiplied(r, g, b, a))
        };
        let mut disc = engram("Circle", Rgba::opaque(0xFF, 0, 0));
        disc.look.outline = true;
        disc.look.fill_alpha = 0.2;
        disc.look.outline_alpha = 0.4;

        let drawn = layer(&disc, CENTER).unwrap();
        assert!(drawn.filled);
        assert_eq!(drawn.paint, solid(0xFF, 0, 0, 51));
        assert_eq!(drawn.outline.unwrap().paint, solid(0xFF, 0, 0, 102));

        disc.look.color = Paint::Solid(Rgba::opaque(0, 0xFF, 0));
        let drawn = layer(&disc, CENTER).unwrap();
        assert_eq!(drawn.outline.unwrap().paint, solid(0, 0xFF, 0, 102));

        disc.look.outline_color = Some(Rgba::opaque(0, 0, 0xFF));
        let drawn = layer(&disc, CENTER).unwrap();
        assert_eq!(drawn.outline.unwrap().paint, solid(0, 0, 0xFF, 102));
    }

    #[test]
    fn every_preset_draws_something() {
        for preset in PRESETS {
            let engram = engram(preset.name(), Rgba::WHITE);
            let layer =
                layer(&engram, CENTER).unwrap_or_else(|| panic!("{} is not drawn", preset.name()));
            if let Primitive::Figure { figure, .. } = &layer.primitive {
                let drawn = figure.areas.len() + figure.strokes.len();
                assert!(drawn > 0, "{} draws nothing", preset.name());
            }
        }
    }

    #[test]
    fn a_shape_is_placed_by_its_size_anchor_on_its_box() {
        let mut triangle = engram("Triangle", Rgba::WHITE);
        triangle.anchors.size = Anchor::new(-1.0, -1.0).unwrap();
        let layer = layer(&triangle, CENTER).unwrap();
        let expected = Form::Triangle {
            width: 40.0,
            height: 40.0,
            top_point: 0.0,
        }
        .figure(CENTER + Vec2::splat(20.0));
        assert_eq!(layer.primitive, Primitive::Figure { figure: expected });
    }

    #[test]
    fn a_star_is_centred_on_its_full_circle() {
        let star = engram("Star", Rgba::WHITE);
        let layer = layer(&star, CENTER).unwrap();
        let expected = Form::Star {
            points: 5,
            outer_radius: 20.0,
            inner_radius: 8.0,
            start_angle: 270.0,
        }
        .figure(CENTER);
        assert_eq!(layer.primitive, Primitive::Figure { figure: expected });
    }

    #[test]
    fn counts_are_rounded_and_capped() {
        let mut polygon = engram("Polygon", Rgba::WHITE);
        set(&mut polygon, "Sides", 4.6);
        assert_eq!(count(&polygon, "Sides"), 5);
        set(&mut polygon, "Sides", -3.0);
        assert_eq!(count(&polygon, "Sides"), 0);
        set(&mut polygon, "Sides", 1e12);
        assert_eq!(count(&polygon, "Sides"), 100);
    }

    #[test]
    fn a_gradient_keeps_its_stops() {
        let stops = vec![
            starvizion_model::GradientStop {
                position: 0.0,
                color: Rgba::opaque(255, 0, 0),
            },
            starvizion_model::GradientStop {
                position: 0.5,
                color: Rgba::WHITE,
            },
            starvizion_model::GradientStop {
                position: 1.0,
                color: Rgba::opaque(0, 0, 255),
            },
        ];
        let gradient = Paint::Gradient(starvizion_model::Gradient::new(stops).unwrap());
        assert_eq!(
            paint(&gradient, 1.0),
            starvizion_render::Paint::Gradient(vec![
                GradientStop {
                    position: 0.0,
                    color: Color32::RED,
                },
                GradientStop {
                    position: 0.5,
                    color: Color32::WHITE,
                },
                GradientStop {
                    position: 1.0,
                    color: Color32::BLUE,
                },
            ])
        );
    }

    #[test]
    fn a_solid_background_shows_only_on_a_capture_window() {
        let mut vizlet = Vizlet::new("Test", "", window());
        vizlet.window.capture_background = CaptureBackground::Solid(Rgba::opaque(0, 0, 0));
        assert_eq!(background(&vizlet), Color32::TRANSPARENT);
        vizlet.window.capture_window = true;
        assert_eq!(background(&vizlet), Color32::BLACK);
    }
}
