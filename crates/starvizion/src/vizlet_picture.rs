//! How a Vizlet's window draws the Engrams that reach its layers, as `render` takes them
//! (`docs/vizlet-and-node-system.md`, Engrams; D26). Which Engrams those are, and what the
//! Synapses changed on them, is the runtime's work (`runtime.rs`).
//!
//! Settings are in egui points, which are logical pixels (D33). Every shape and a gradient are
//! drawn natively (Render slice 12), and so are a drop shadow and a Text's font, bold and italic
//! (D55). A Glia's glows, blurs, edge fade and blend mode are drawn by `gpu_effects.rs`, in the Vizlet's own window (D70) and off screen. What a Kinesis's effects do to it each frame
//! is `effects.rs`'s work.

use std::ops::Range;

use eframe::egui::{Align, Align2, Color32, Pos2, Rect, Vec2, pos2};
use starvizion_model::{
    BlendMode, CaptureBackground, EndCaps, Engram, EngramId, FIELD_GRID_SIZE, Gradient,
    GradientKind, GradientOver, GridSize, GridStyle, Look, OutlineAlign, OutlineStyle, Point, Rgba,
    SettingValue, Shape, SynapseId, TextAlignment, TextDirection, TextGrowth, Vizlet, WindowSize,
};
use starvizion_render::{
    Caps, Cut, Dashes, Form, GradientStop, Grid, GridPattern, Layer, Letters, LineScroll, Motion,
    Outline, Paint, PathPoint, Primitive, Shadow, Spread, TextFont, Transform,
};

use crate::custom_shape::{self, CustomShape};
use crate::effects::{Dimming, Drawing, Effects, Playing};
use crate::placement::{Laid, Moved, Placement};

/// The most sides, points or ticks a shape is drawn with.
// WHY: a count driven by a Synapse could run away to millions and stall the window's drawing
// (Krondor, 2026-12-12; Alan set it to 100 the same day).
const MAX_COUNT: f32 = 100.0;

/// The longest length a shape is drawn with, either way, as the Selected Node panel's fields allow.
// WHY: a Synapse can drive a length to any number, and one too large for f32 becomes infinite,
// which egui cannot tessellate.
const LONGEST: f64 = 10_000.0;

/// The most lines that divide a Grid's cell, as in the mockup.
const MAX_SUBDIVISIONS: u32 = 20;

/// How large a Grid that fills its window is drawn alone, both ways: as a new one in pixels is.
const FILLED_ALONE: f64 = 120.0;

/// The room around an Engram alone on its card, for its line too.
const MARGIN: f32 = 1.25;

/// How wide a letter and how tall a line is, for each point of the font's size, both on the wide side.
const LETTER_WIDTH: f32 = 0.6;
const LINE_HEIGHT: f32 = 1.3;

/// One Vizlet window's contents.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    /// Back to front.
    pub layers: Vec<Layer>,
    /// Filled before the layers: transparent, or a capture window's solid colour.
    pub background: Color32,
    /// The layers with a Kinesis's effects, a pulse or a flicker on.
    pub effects: Vec<Playing>,
    /// The runs of layers that share their soft effects, back to front; every other layer has none.
    pub soft: Vec<(Range<usize>, SoftEffects)>,
}

/// What Glias do to a drawing that takes the graphics card (D70), each from the one nearest the Vizlet
/// that has it (D88). Each drawing has its own glows (D92). For the edge fade and the blurs, the drawings of
/// one Synapse that lie on each other and have the same are one picture, whose edges are those of the whole.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SoftEffects {
    pub glow: Option<Glow>,
    pub inner_glow: Option<InnerGlow>,
    /// How far the drawing fades out towards its edges.
    pub edge_fade: Option<Soft>,
    pub blur: Option<Soft>,
    /// How blurred the drop shadow is.
    pub shadow_blur: Option<Soft>,
    /// How each drawing mixes with what is behind it. With any but Normal each has its shadow, its fade and its
    /// blur by itself too.
    pub blend: BlendMode,
}

impl SoftEffects {
    pub const NONE: SoftEffects = SoftEffects {
        glow: None,
        inner_glow: None,
        edge_fade: None,
        blur: None,
        shadow_blur: None,
        blend: BlendMode::Normal,
    };

    pub fn is_none(&self) -> bool {
        *self == SoftEffects::NONE
    }

    /// The same for a drawing drawn `times` as large.
    pub fn enlarged(self, times: f32) -> SoftEffects {
        let soft = |soft: Option<Soft>| {
            soft.map(|soft| Soft {
                size: soft.size * times,
                ..soft
            })
        };
        SoftEffects {
            glow: self.glow.map(|glow| Glow {
                size: glow.size * times,
                ..glow
            }),
            inner_glow: self.inner_glow.map(|inner| InnerGlow {
                size: inner.size * times,
                ..inner
            }),
            edge_fade: soft(self.edge_fade),
            blur: soft(self.blur),
            shadow_blur: soft(self.shadow_blur),
            blend: self.blend,
        }
    }

    /// Whether it has an outer or an inner glow.
    pub fn has_glows(&self) -> bool {
        self.glow.is_some() || self.inner_glow.is_some()
    }

    /// What the drawings have before they are blended, painted without their shadows; `None` for nothing.
    pub fn of_drawings(&self) -> Option<SoftEffects> {
        let of_drawings = SoftEffects {
            shadow_blur: None,
            blend: BlendMode::Normal,
            ..*self
        };
        Some(of_drawings).filter(|effects| !effects.is_none())
    }

    /// What their shadows have, painted alone; `None` for nothing.
    pub fn of_shadows(&self) -> Option<SoftEffects> {
        self.shadow_blur.map(|blur| SoftEffects {
            blur: Some(blur),
            ..SoftEffects::NONE
        })
    }
}

/// The colour a Glia gives a drawing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tint {
    /// Its alpha counts for nothing: it is in the amount.
    pub colour: Rgba,
    /// How far every colour goes towards it, above 0 to 1.
    pub amount: f64,
}

/// A fade or a blur of a Glia.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Soft {
    /// The Synapse that gives it.
    pub from: SynapseId,
    /// In logical pixels, above 0.
    pub size: f32,
}

/// The light of a Glia inside a drawing, along its edges.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InnerGlow {
    /// The Synapse that gives it.
    pub from: SynapseId,
    /// How strong it is, above 0; at 1 half as strong as its colour at the edge itself.
    pub amount: f32,
    /// How far it reaches in, in logical pixels, above 0.
    pub size: f32,
    pub colour: Rgba,
}

/// The light of a Glia around a drawing, outside it only.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glow {
    /// The Synapse that gives it.
    pub from: SynapseId,
    /// How strong it is, above 0; at 1 half as strong as its colour at the edge itself, as the inner one.
    pub amount: f32,
    /// How far it reaches, in logical pixels, above 0.
    pub size: f32,
    /// `None`: the colour of what is drawn.
    pub colour: Option<Rgba>,
}

/// An Engram on its way to a window, as the Synapses before it left it: its stored values with
/// the driven ones replaced, and where it goes.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnEngram {
    pub engram: Engram,
    /// Where its pivot is, and how it is turned and resized around that: the Kinesis of the Synapse
    /// it is wired into.
    pub place: Placement,
    /// How far a copy is from there, in logical pixels right and down (D73). It is not turned nor
    /// resized with `place`, and may go over the window's edge, where `place` stops.
    pub offset: [f64; 2],
    /// What the Kineses of later Synapses did to the picture it is in.
    pub moved: Moved,
    /// Once a Synapse smaller than the Vizlet had it: where it lies, `moved` being only what was done to it
    /// before that.
    pub laid: Option<Laid>,
    /// What none of it is drawn outside of, measured from the middle of the Vizlet: the areas of those Synapses.
    pub cut: Option<Cut>,
    /// The effects of those Kineses.
    pub effects: Effects,
    /// How solid the Glias of its Synapses leave it, all multiplied: 1 is solid, 0 not seen (D70).
    pub opacity: f64,
    /// The drop shadow of the Glia nearest the Vizlet that has one; `None` for none (D70, D88).
    pub shadow: Option<Shadow>,
    pub soft: SoftEffects,
    /// The gradient of the Glia nearest the Vizlet that has one; `None` for none (D88).
    pub gradient: Option<Gradient>,
    /// The tint of the Glia nearest the Vizlet that has one; `None` for none (D70, D88).
    pub tint: Option<Tint>,
    /// The pulse and the flicker, each of the Glia nearest the Vizlet that has it.
    pub dimming: Dimming,
    /// What a custom shape draws; `None` for any other shape, and for one whose formula is wrong.
    pub custom: Option<CustomShape>,
}

impl DrawnEngram {
    /// As stored: centred, not turned, at its own size. Its numbers are worked out already.
    pub fn stored(engram: Engram) -> DrawnEngram {
        DrawnEngram {
            custom: CustomShape::of(&engram),
            engram,
            place: Placement::CENTRED,
            offset: [0.0, 0.0],
            moved: Moved::NOT,
            laid: None,
            cut: None,
            effects: Effects::NONE,
            opacity: 1.0,
            shadow: None,
            soft: SoftEffects::NONE,
            gradient: None,
            tint: None,
            dimming: Dimming::NONE,
        }
    }
}

/// `engrams` in `vizlet`'s window, given back to front.
pub fn picture<'a>(vizlet: &Vizlet, engrams: impl Iterator<Item = &'a DrawnEngram>) -> Picture {
    let size = vizlet.window.size;
    let half = Vec2::new(size.width(), size.height()) / 2.0;
    let mut layers = Vec::new();
    let mut effects = Vec::new();
    let mut soft: Vec<(Range<usize>, SoftEffects)> = Vec::new();
    let mut drawn_before: Vec<EngramId> = Vec::new();
    for drawn in engrams {
        let engram = drawn.engram.id();
        let nth = drawn_before.iter().filter(|&&id| id == engram).count();
        drawn_before.push(engram);
        let Some(layer) = drawn_layer(drawn, half) else {
            continue;
        };
        let window = Rect::from_min_size(Pos2::ZERO, half * 2.0);
        let cut = layer.cut.as_ref().filter(|cut| !cut.is_empty());
        if !drawn.effects.is_none() || !drawn.dimming.is_none() {
            effects.push(Playing {
                layer: layers.len(),
                drawing: Drawing { engram, nth },
                effects: as_drawn(drawn),
                dimming: drawn.dimming,
                here: is_here(drawn),
                room: cut.map_or(window, Cut::bounds),
            });
        }
        if !drawn.soft.is_none() {
            let at = layers.len();
            match soft.last_mut() {
                Some((run, same))
                    if run.end == at
                        && *same == drawn.soft
                        && layers
                            .last()
                            .is_some_and(|last: &Layer| last.cut == layer.cut) =>
                {
                    run.end = at + 1;
                }
                _ => soft.push((at..at + 1, drawn.soft)),
            }
        }
        layers.push(layer);
    }
    Picture {
        layers,
        background: background(vizlet),
        effects,
        soft,
    }
}

impl Picture {
    /// Its layers, back to front: each run that shares its soft effects with them, and those between without
    /// any.
    pub fn runs(&self) -> impl Iterator<Item = (Option<SoftEffects>, &[Layer])> {
        let mut at = 0;
        let ends = std::iter::once((self.layers.len()..self.layers.len(), None));
        let soft = (self.soft.iter()).map(|(run, soft)| (run.clone(), Some(*soft)));
        soft.chain(ends)
            .flat_map(move |(run, soft)| {
                let before = std::mem::replace(&mut at, run.end)..run.start;
                [(None, before), (soft, run)]
            })
            .map(|(soft, run)| (soft, &self.layers[run]))
            .filter(|(_, layers)| !layers.is_empty())
    }

    /// Nothing in it is to be seen any more: what has effects leaves by them, the rest is gone.
    pub fn hide(&mut self) {
        for (at, layer) in self.layers.iter_mut().enumerate() {
            if !self.effects.iter().any(|play| play.layer == at) {
                layer.motion.fade = 0.0;
            }
        }
        for play in &mut self.effects {
            play.here = false;
        }
    }
}

/// The effects of `drawn`, with the speed of its long lines as they are before its scale, which its
/// lines are placed in too ([`place_text`]).
fn as_drawn(drawn: &DrawnEngram) -> Effects {
    let scale = f64::from(line_scale(drawn).abs());
    let scroll = drawn.effects.scroll.filter(|_| scale != 0.0);
    Effects {
        scroll: scroll.map(|speed| speed / scale),
        ..drawn.effects
    }
}

/// Whether `drawn` is to be seen. One that leaves as it came is not once its words are empty, so the
/// words it had leave.
fn is_here(drawn: &DrawnEngram) -> bool {
    let words = drawn.engram.shape().text();
    let empty = words.is_some_and(|text| text.content.is_empty());
    drawn.engram.look.shown && !(drawn.effects.leaves && empty)
}

/// `engram` alone, its numbers worked out already, in a square window that it fills. A Grid as big as its
/// window is a square, as an Engram does not know the Vizlet's size (D86).
pub fn of_engram(engram: &Engram) -> (Picture, WindowSize) {
    if !engram.is_drawn() {
        return sound_sign(&engram.look);
    }
    let mut drawn = DrawnEngram::stored(engram.clone());
    if engram.fills_window() {
        let alone = &mut drawn.engram;
        alone.drive_option(FIELD_GRID_SIZE, GridSize::Pixels.option_name());
        alone.set_number("Width", FILLED_ALONE);
        alone.set_number("Height", FILLED_ALONE);
    }
    let around_nothing = drawn_layer(&drawn, Vec2::ZERO);
    let reach = around_nothing.map_or(0.0, |layer| reach(&layer, engram).max_elem());
    let side = (2.0 * MARGIN * reach).max(1.0);
    let picture = Picture {
        layers: drawn_layer(&drawn, Vec2::splat(side / 2.0))
            .into_iter()
            .collect(),
        background: Color32::TRANSPARENT,
        effects: Vec::new(),
        soft: Vec::new(),
    };
    let window =
        WindowSize::new(side, side).expect("every length is kept to LONGEST, so a side is finite");
    (picture, window)
}

/// What stands for a sound where an Engram is shown alone, in a window of its own: a loudspeaker, in the
/// colour of `look`. It is never in a Vizlet.
fn sound_sign(look: &Look) -> (Picture, WindowSize) {
    const SIDE: f32 = 60.0;
    let straight = |(x, y): (f32, f32)| PathPoint {
        at: pos2(x, y),
        bend: 0.0,
    };
    // WHY: from the middle of an edge, as the ends of a line do not make a corner.
    let box_and_cone = [
        (-22.0, 0.0),
        (-22.0, -7.0),
        (-13.0, -7.0),
        (-2.0, -17.0),
        (-2.0, 17.0),
        (-13.0, 7.0),
        (-22.0, 7.0),
        (-22.0, 0.0),
    ];
    let wave = |x: f32, half: f32, bend: f32| {
        let end = PathPoint {
            at: pos2(x, half),
            bend,
        };
        vec![straight((x, -half)), end]
    };
    let form = Form::Path {
        parts: vec![
            box_and_cone.map(straight).into(),
            wave(6.0, 8.0, 5.0),
            wave(13.0, 15.0, 9.0),
        ],
        thickness: 3.0,
        closed: false,
        dashes: None,
    };
    let window = Vec2::splat(SIDE);
    let colouring = Colouring {
        gradient: None,
        tint: None,
        window,
    };
    let layer = Layer {
        primitive: Primitive::Figure {
            figure: form.figure((window / 2.0).to_pos2()),
        },
        paint: paint(look.color, look.fill_alpha, colouring),
        filled: true,
        outline: None,
        opacity: 1.0,
        transform: None,
        shadow: None,
        motion: Motion::NONE,
        cut: None,
    };
    let picture = Picture {
        layers: vec![layer],
        background: Color32::TRANSPARENT,
        effects: Vec::new(),
        soft: Vec::new(),
    };
    let size = WindowSize::new(SIDE, SIDE).expect("a window of 60 points is one");
    (picture, size)
}

/// How far `engrams` get in a window of `size`, in its points, also over its edges; `None` if none of
/// them is seen.
pub fn extent<'a>(
    engrams: impl Iterator<Item = &'a DrawnEngram>,
    size: WindowSize,
) -> Option<Rect> {
    let half = Vec2::new(size.width(), size.height()) / 2.0;
    let each = engrams.filter_map(|drawn| {
        let lies = lies(drawn, half);
        let sizes = (lies.room, half * 2.0);
        let reach = reach(&layer(drawn, Pos2::ZERO, sizes)?, &drawn.engram);
        // WHY: a square around any other shape, however it is turned. A Grid as big as the window would seem to
        // go far over its edges.
        let reach = match drawn.engram.fills_window() {
            true => reach,
            false => Vec2::splat(reach.max_elem()),
        };
        let placed = drawn_layer(drawn, half)?;
        let turned = placed.transform;
        let (x, y) = turned.map_or((Vec2::X, Vec2::Y), |turned| (turned.x_axis, turned.y_axis));
        let size = (x.abs() * reach.x + y.abs() * reach.y) * 2.0;
        let around = Rect::from_center_size(lies.pivot_at, size);
        let seen = placed
            .cut
            .map_or(around, |cut| around.intersect(cut.bounds()));
        (seen.min.x <= seen.max.x && seen.min.y <= seen.max.y).then_some(seen)
    });
    each.reduce(Rect::union)
}

/// Where `drawn` is in a window of `size`, in its points, also while it is hidden: its pivot, and the corners of a
/// box around it that is turned and resized with it.
pub fn boxed(drawn: &DrawnEngram, size: WindowSize) -> (Pos2, [Pos2; 4]) {
    let half = Vec2::new(size.width(), size.height()) / 2.0;
    let mut seen = drawn.clone();
    seen.engram.look.shown = true;
    let Lies { pivot_at, room } = lies(&seen, half);
    let around_nothing = layer(&seen, Pos2::ZERO, (room, half * 2.0));
    let reach = around_nothing.map_or(Vec2::ZERO, |layer| reach(&layer, &seen.engram));
    let turned = drawn_layer(&seen, half).and_then(|layer| layer.transform);
    let (x, y) = turned.map_or((Vec2::X, Vec2::Y), |turned| (turned.x_axis, turned.y_axis));
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let corners =
        corners.map(|(across, down)| pivot_at + x * (across * reach.x) + y * (down * reach.y));
    (pivot_at, corners)
}

/// How large `engram` is drawn in a window of `size`, as its node has it; `None` if it is not shown.
pub fn size_of(engram: &Engram, size: WindowSize) -> Option<Vec2> {
    let window = Vec2::new(size.width(), size.height());
    let drawn = DrawnEngram::stored(engram.clone());
    let layer = layer(&drawn, Pos2::ZERO, (window, window))?;
    let reach = reach(&layer, engram) * 2.0;
    Some(match Written::of(engram).is_vertical() {
        true => reach.yx(),
        false => reach,
    })
}

/// How far a layer drawn around 0, 0, that of `engram`, gets from there, across and down before it is turned: for a
/// Text, along its lines and across them.
fn reach(layer: &Layer, engram: &Engram) -> Vec2 {
    let of_rect = |rect: Rect| rect.min.to_vec2().abs().max(rect.max.to_vec2().abs());
    match &layer.primitive {
        Primitive::Ellipse { center, radius } => center.to_vec2().abs() + *radius,
        Primitive::Rectangle { rect, .. } => of_rect(*rect),
        // WHY: how wide words are is known only once they are laid out; this is on the wide side.
        Primitive::Text {
            content,
            size,
            alignment,
            stacked,
            ..
        } => {
            let letter = if *stacked { LINE_HEIGHT } else { LETTER_WIDTH };
            let wrap = number(engram, "WrapWidth") / (*size * letter);
            let letters = if wrap > 0.0 {
                wrap.max(1.0)
            } else {
                f32::INFINITY
            };
            let lines = content.lines().map(|line| wrapped(line, letters));
            let (longest, count) = lines.fold((0.0_f32, 0.0), |(longest, count), line| {
                (longest.max(line.0), count + line.1)
            });
            let all = Vec2::new(longest * letter, count * LINE_HEIGHT) * *size;
            // WHY: lines that grow up or down are all on one side of the centre.
            let down = if alignment.y() == Align::Center {
                0.5
            } else {
                1.0
            };
            Vec2::new(all.x / 2.0, all.y * down)
        }
        Primitive::Figure { figure } => figure.points().fold(Vec2::ZERO, |furthest, point| {
            furthest.max(point.to_vec2().abs())
        }),
    }
}

/// The longest line, in letters, and how many lines there are once `line` is wrapped between words
/// at `most` letters. A longer word is broken.
fn wrapped(line: &str, most: f32) -> (f32, f32) {
    let (mut longest, mut count, mut on_line) = (0.0_f32, 1.0, 0.0);
    for word in line.split(' ') {
        let word = word.chars().count() as f32;
        let with_word = if on_line == 0.0 {
            word
        } else {
            on_line + 1.0 + word
        };
        if with_word <= most {
            on_line = with_word;
        } else {
            count += (word / most).ceil();
            on_line = word.min(most);
        }
        longest = longest.max(on_line);
    }
    (longest, count)
}

/// Where a drawing lies in its window.
struct Lies {
    pivot_at: Pos2,
    /// How large the room is that its own Kinesis placed it in, which its words wrap in: the window, or a Synapse
    /// smaller than it (D108).
    room: Vec2,
}

/// Where `drawn` lies in a window whose centre is `half` from its top left corner. But for a copy's offset it
/// stops at the edge of its room, whatever its Synapses said (Alan, 2026-12-12).
fn lies(drawn: &DrawnEngram, half: Vec2) -> Lies {
    // WHY: a later Kinesis turns and resizes the copies as one picture, so the space between them
    // too; the way they are moved is in their pivot already.
    let offset = drawn.moved.in_place().point(drawn.offset);
    if let Some(laid) = &drawn.laid {
        let in_room = [laid.at[0] + offset[0], laid.at[1] + offset[1]];
        let [x, y] = laid.moved.point(in_room);
        let pivot_at = half.to_pos2() + Vec2::new(to_f32(x), to_f32(y));
        return Lies {
            pivot_at,
            room: Vec2::new(to_f32(laid.room.width), to_f32(laid.room.height)),
        };
    }
    let [x, y] = drawn.moved.point([drawn.place.x, drawn.place.y]);
    let from_centre = Vec2::new(to_f32(x), to_f32(y)).clamp(-half, half);
    let offset = Vec2::new(to_f32(offset[0]), to_f32(offset[1]));
    Lies {
        pivot_at: half.to_pos2() + from_centre + offset,
        room: half * 2.0,
    }
}

/// `drawn` in a window whose centre is `half` from its top left corner.
fn drawn_layer(drawn: &DrawnEngram, half: Vec2) -> Option<Layer> {
    let place = &drawn.place;
    let lies = lies(drawn, half);
    let pivot_at = lies.pivot_at;
    let mut layer = layer(drawn, pivot_at, (lies.room, half * 2.0))?;
    place_text(&mut layer.primitive, drawn, &lies);
    let written = Written::of(&drawn.engram);
    let turned = place.turn_and_scale().after(&written.turned());
    let turned = drawn.moved.after(&turned);
    let turned = (drawn.laid).map_or(turned, |laid| laid.moved.after(&turned));
    layer.cut = (drawn.cut.as_ref()).map(|cut| cut.moved(|corner| corner + half));
    if !turned.keeps_shapes() {
        let axis = |[x, y]: [f64; 2]| Vec2::new(to_f32(x), to_f32(y));
        layer.transform = Some(Transform {
            x_axis: axis(turned.x_axis),
            y_axis: axis(turned.y_axis),
            pivot: pivot_at,
        });
    }
    Some(layer)
}

/// Puts a Text's lines in its box (D57) where it `lies`; any other shape stays as it is.
///
/// WHY: the box is worked out as large as it is drawn, so a Text made bigger wraps sooner and its
/// words stay in its room. Its place and width are then handed on as they are before the scale and the turn.
///
/// With Scroll long lines on and no `WrapWidth` its lines do not wrap: one too long for the box goes
/// by from its right side to its left.
///
/// The box is worked out where its own Kinesis puts it. So a later Synapse, which has it as a picture, gives it no
/// other lines (D106), and every copy wraps alike and goes over the edge with its box (D73).
///
/// All of it is along the Text's line, before its direction (D107) turns that around the pivot too.
fn place_text(primitive: &mut Primitive, drawn: &DrawnEngram, lies: &Lies) {
    let Primitive::Text {
        anchor,
        alignment,
        size,
        letters,
        wrap,
        ..
    } = primitive
    else {
        return;
    };
    let scale = line_scale(drawn);
    if scale == 0.0 {
        return;
    }
    let line = Written::of(&drawn.engram).line;
    let (behind, length) = along_the_text(&drawn.place, line, lies.room);
    let (left, right) = text_box(drawn, behind, *size * scale.abs(), length);
    let unscaled = |edge: f32| lies.pivot_at.x + (edge - behind) / scale;
    let (one, other) = (unscaled(left), unscaled(right));
    let (left, right) = (one.min(other), one.max(other));
    anchor.x = match alignment.x() {
        Align::Min => left,
        Align::Center => (left + right) / 2.0,
        Align::Max => right,
    };
    let longest = right - left;
    *wrap = longest;
    if drawn.effects.scroll.is_some() && number(&drawn.engram, "WrapWidth") <= 0.0 {
        *wrap = f32::INFINITY;
        letters.scroll = Some(LineScroll {
            left,
            right,
            distance: 0.0,
        });
    }
}

/// The two parts a Text's direction is made of (D107), in quarter turns to the right from text as it is usually read.
#[derive(Clone, Copy)]
struct Written {
    /// Which way its lines run. The next line is where that turn puts what is below.
    line: u8,
    /// How its letters are turned.
    letters: u8,
}

impl Written {
    /// How the words of `engram` are written; as usual for any other shape.
    fn of(engram: &Engram) -> Written {
        let text = engram.shape().text();
        let direction = text.map_or(TextDirection::Horizontal, |text| text.direction);
        let (line, letters) = match direction {
            TextDirection::Horizontal => (0, 0),
            TextDirection::Down => (1, 1),
            TextDirection::Upright => (1, 0),
            TextDirection::UpsideDown => (2, 2),
            TextDirection::Up => (3, 3),
        };
        Written { line, letters }
    }

    /// Whether its letters stand under each other, not turned with the line.
    fn is_stacked(self) -> bool {
        self.line != self.letters
    }

    fn is_vertical(self) -> bool {
        self.line % 2 == 1
    }

    /// Where a step of 1 along its line goes, across and down.
    fn along(self) -> [f64; 2] {
        match self.line {
            0 => [1.0, 0.0],
            1 => [0.0, 1.0],
            2 => [-1.0, 0.0],
            _ => [0.0, -1.0],
        }
    }

    /// The turn of its line.
    fn turned(self) -> Moved {
        let [x, y] = self.along();
        Moved {
            x_axis: [x, y],
            y_axis: [-y, x],
            ..Moved::NOT
        }
    }
}

/// How many times as long the own Kinesis of `drawn` makes a line of its words, below 0 if it mirrors them. Its two
/// scales are across and down whichever way the words run.
fn line_scale(drawn: &DrawnEngram) -> f32 {
    let place = &drawn.place;
    to_f32(match Written::of(&drawn.engram).is_vertical() {
        true => place.scale_y,
        false => place.scale_x,
    })
}

/// The room a Text at `place` has along its line (D106), in a `room` of this size: how much of it is behind its
/// pivot, and how much there is in all. The line runs `line` quarter turns from the right before its Kinesis turns
/// it, and that adds whole quarters too, the next one only past 45 degrees, so its lines stay the same while it rocks.
fn along_the_text(place: &Placement, line: u8, room: Vec2) -> (f32, f32) {
    let half = room / 2.0;
    // WHY: a drawing stops at the edge of its room (D42).
    let at = Vec2::new(to_f32(place.x), to_f32(place.y)).clamp(-half, half);
    let turned = place.rotation.rem_euclid(360.0);
    let quarters = if turned > 45.0 && turned <= 135.0 {
        1
    } else if turned > 135.0 && turned < 225.0 {
        2
    } else if (225.0..315.0).contains(&turned) {
        3
    } else {
        0
    };
    match (line + quarters) % 4 {
        0 => (half.x + at.x, room.x),
        1 => (half.y + at.y, room.y),
        2 => (half.x - at.x, room.x),
        _ => (half.y - at.y, room.y),
    }
}

/// The left and right edges of a Text's box as it is drawn (D57), in a room `window` long along the text:
/// `WrapWidth` wide, or all of the room when it is 0, with its pivot at `x` as any shape's, and stopped at the
/// room's edges. Its lines are aligned left, centre or right inside it and wrap at its edges.
/// Never narrower than the font `size`, so a word still shows a letter to a line.
fn text_box(drawn: &DrawnEngram, x: f32, size: f32, window: f32) -> (f32, f32) {
    let scale = line_scale(drawn);
    let asked = number(&drawn.engram, "WrapWidth") * scale.abs();
    let width = if asked > 0.0 { asked } else { window };
    // WHY: the pivot runs from -1 (the box's left edge) to 1 (its right edge); mirrored, the box
    // lies on the other side of it.
    // Along a vertical line that is the pivot's Y (D107): 0 in its place would centre the box there.
    let [across, down] = Written::of(&drawn.engram).along();
    let pivot = drawn.place.pivot_x * across + drawn.place.pivot_y * down;
    let pivot = to_f32(pivot) * scale.signum();
    let from = x - width * (pivot + 1.0) / 2.0;
    let left = from.max(0.0);
    // WHY: held right of its middle, a Text without a width of its own ends as far past its pivot as that says, at
    // it for the right end. Held elsewhere it keeps all of the room, or one placed left would get narrow lines (D106).
    let starts = if asked <= 0.0 && pivot > 0.0 {
        from
    } else {
        left
    };
    let right = (starts + width).min(window);
    let left = left.min(right - size).max(0.0);
    (left, right.max(left + size))
}

/// How `drawn` is drawn with its pivot at `pivot_at` in a room of size `room` of a window of size `window`, not
/// turned, resized or cut yet; `None` if it is not shown.
fn layer(drawn: &DrawnEngram, pivot_at: Pos2, (room, window): (Vec2, Vec2)) -> Option<Layer> {
    let (engram, place) = (&drawn.engram, &drawn.place);
    let look = &engram.look;
    let colouring = Colouring {
        gradient: drawn.gradient.as_ref(),
        tint: drawn.tint,
        window,
    };
    // WHY: a drawing that leaves as it came is still drawn while it does (`effects.rs`).
    if (!look.shown && !drawn.effects.leaves) || !engram.is_drawn() {
        return None;
    }
    let primitive = match engram.shape() {
        Shape::Ellipse => {
            let size = box_size(engram);
            Primitive::Ellipse {
                center: box_around(place, pivot_at, size).center(),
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
                rect: box_around(place, pivot_at, size),
                corner_radius,
            }
        }
        // WHY: a text's box is known only once egui lays it out, so its alignment places it at
        // the pivot (Krondor, 2026-12-11), and the pivot says nothing across the lines.
        Shape::TextBox(text) | Shape::TextCanvas(text) => Primitive::Text {
            anchor: pivot_at,
            alignment: text_alignment(text.alignment, text.grows),
            content: text.content.clone(),
            size: number(engram, "FontSize"),
            font: TextFont {
                family: text.font_family.clone(),
                bold: on_off(engram, "Bold"),
                italic: on_off(engram, "Italic"),
            },
            letters: Letters::default(),
            wrap: f32::INFINITY,
            stacked: Written::of(engram).is_stacked(),
        },
        shape => {
            let form = form(drawn, shape, room);
            Primitive::Figure {
                figure: form.figure(origin_for(place, pivot_at, form.bounds())),
            }
        }
    };
    Some(Layer {
        primitive,
        paint: paint(look.color, look.fill_alpha, colouring),
        filled: look.fill,
        outline: look.outline.then(|| outline(look, colouring)),
        opacity: to_f32(drawn.opacity),
        transform: None,
        shadow: drawn.shadow,
        motion: Motion::NONE,
        cut: None,
    })
}

/// A native shape other than Ellipse, Rectangle and Text, from its settings, in a room of size `room`.
// WHY: one arm per shape, each reading that shape's settings by name; split up it would only
// scatter the list of shapes.
fn form(drawn: &DrawnEngram, shape: &Shape, room: Vec2) -> Form {
    let engram = &drawn.engram;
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
            start: pos(&line.points[0]),
            end: pos(&line.points[1]),
            thickness: n("Thickness"),
            bend: n("BendAmount"),
            caps: caps(line.end_caps),
            dashes: dashes(engram),
        },
        Shape::Path(_) => Form::Path {
            parts: parts(engram),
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
            angle: n("Angle"),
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
        Shape::Grid(grid) => Form::Grid(sized_grid(engram, *grid, room)),
        Shape::Custom(_) => {
            let points = drawn.custom.as_ref().map_or(&[][..], CustomShape::points);
            let points = points.iter().map(|&[x, y]| within_reach(x, y));
            if custom_shape::is_closed(engram) {
                Form::Outline {
                    points: points.collect(),
                }
            } else {
                let straight = points.map(|at| PathPoint { at, bend: 0.0 });
                Form::Path {
                    parts: vec![straight.collect()],
                    thickness: n("Thickness"),
                    closed: false,
                    dashes: None,
                }
            }
        }
        Shape::Ellipse | Shape::Rectangle | Shape::TextBox(_) | Shape::TextCanvas(_) => {
            unreachable!("Ellipse, Rectangle and Text are drawn as egui's own shapes")
        }
        Shape::Audio(_) => unreachable!("a sound is not drawn (`layer`)"),
    }
}

/// The Grid of `engram`, as big as its `room` if it fills that. The lines along the room's edge then lie
/// inside it, so none is cut off.
fn sized_grid(engram: &Engram, grid: starvizion_model::Grid, room: Vec2) -> Grid {
    let fills = grid.size == GridSize::Fill;
    let size = if fills { room } else { box_size(engram) };
    let centre_lines = on_off(engram, "CentreLines");
    let thickness = number(engram, "Thickness");
    Grid {
        width: size.x,
        height: size.y,
        pattern: match grid.style {
            GridStyle::Lines => GridPattern::Lines {
                columns: count(engram, "Columns"),
                rows: count(engram, "Rows"),
                subdivisions: count(engram, "Subdivisions").min(MAX_SUBDIVISIONS),
                thickness,
                centre_lines,
            },
            GridStyle::Dots => GridPattern::Dots {
                columns: count(engram, "Columns"),
                rows: count(engram, "Rows"),
                size: number(engram, "DotSize"),
            },
            GridStyle::Polar => GridPattern::Polar {
                rings: count(engram, "Rings"),
                spokes: count(engram, "Spokes"),
                start_angle: number(engram, "StartAngle"),
                thickness,
                centre_lines,
            },
        },
        border: on_off(engram, "Border"),
        border_inside: fills,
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

/// The parts of a Path, each point with the bend of the stretch into it.
fn parts(engram: &Engram) -> Vec<Vec<PathPoint>> {
    let (points, joins) = (engram.points(), engram.joins());
    let parts = engram.parts().into_iter().map(|part| {
        let points = part.map(|index| PathPoint {
            at: pos(&points[index]),
            bend: to_f32(joins[index].bend.clamp(-LONGEST, LONGEST)),
        });
        points.collect()
    });
    parts.collect()
}

fn pos(point: &Point) -> Pos2 {
    within_reach(point.x.value(), point.y.value())
}

fn within_reach(x: f64, y: f64) -> Pos2 {
    // WHY: a Signal or a formula can send a point any distance, as it can a setting.
    let within = |value: f64| to_f32(value.clamp(-LONGEST, LONGEST));
    pos2(within(x), within(y))
}

/// The shape's box, from its Width and Height.
fn box_size(engram: &Engram) -> Vec2 {
    Vec2::new(number(engram, "Width"), number(engram, "Height"))
}

/// The box of `size` whose pivot is at `pivot_at`: a pivot of −1, 0 (the left edge's middle) puts
/// the box to the right of it.
fn box_around(place: &Placement, pivot_at: Pos2, size: Vec2) -> Rect {
    let centred = Rect::from_center_size(Pos2::ZERO, size);
    Rect::from_center_size(origin_for(place, pivot_at, centred), size)
}

/// Where a shape's own origin goes so that its pivot, on `bounds` (its box around that origin) or
/// outside it, lands at `pivot_at`.
fn origin_for(place: &Placement, pivot_at: Pos2, bounds: Rect) -> Pos2 {
    let pivot = Vec2::new(to_f32(place.pivot_x), to_f32(place.pivot_y));
    let on_box = bounds.center() + pivot * bounds.size() / 2.0;
    pivot_at - on_box.to_vec2()
}

/// What a Glia lays over the colours of a drawing.
#[derive(Clone, Copy)]
struct Colouring<'a> {
    gradient: Option<&'a Gradient>,
    tint: Option<Tint>,
    /// The size of the window, which a gradient may lie over (D103).
    window: Vec2,
}

/// The outline of `look`, in the gradient too unless it has a colour of its own (D88).
fn outline(look: &Look, colouring: Colouring) -> Outline {
    let paint = match look.outline_color {
        Some(color) => {
            let alone = Colouring {
                gradient: None,
                ..colouring
            };
            paint(color, look.outline_alpha, alone)
        }
        None => paint(look.color, look.outline_alpha, colouring),
    };
    Outline {
        thickness: to_f32(look.outline_thickness),
        paint,
        align: match look.outline_align {
            OutlineAlign::Inside => starvizion_render::OutlineAlign::Inside,
            OutlineAlign::Centre => starvizion_render::OutlineAlign::Centre,
            OutlineAlign::Outside => starvizion_render::OutlineAlign::Outside,
        },
        style: match look.outline_style {
            OutlineStyle::Solid => starvizion_render::OutlineStyle::Solid,
            OutlineStyle::Dashed => starvizion_render::OutlineStyle::Dashed,
            OutlineStyle::Dotted => starvizion_render::OutlineStyle::Dotted,
        },
        spacing: to_f32(look.dash_spacing),
    }
}

/// `color` with as much of the gradient over it as its amount says, both in the tint, and `alpha` (0 to 1) on top
/// of the alphas of both.
fn paint(color: Rgba, alpha: f64, colouring: Colouring) -> Paint {
    let Colouring {
        gradient,
        tint,
        window,
    } = colouring;
    let shown = |color: Rgba| {
        let color = tint.map_or(color, |tint| tinted(color, tint));
        color32(with_alpha(color, alpha))
    };
    let own = shown(color);
    let Some(gradient) = gradient else {
        return Paint::Solid(own);
    };
    let amount = to_f32(gradient.amount.clamp(0.0, 1.0));
    let stops = gradient.in_order().into_iter().map(|stop| GradientStop {
        position: to_f32(stop.position),
        color: own.lerp_to_gamma(shown(stop.color), amount),
    });
    Paint::Gradient(starvizion_render::Gradient {
        stops: stops.collect(),
        spread: match gradient.kind {
            GradientKind::Linear => Spread::Linear {
                radians: to_f32(gradient.angle % 360.0).to_radians(),
            },
            GradientKind::Radial => Spread::Radial,
        },
        over: match gradient.over {
            GradientOver::Shape => None,
            GradientOver::Vizlet => Some(Rect::from_min_size(Pos2::ZERO, window)),
        },
    })
}

/// `color` as far towards that of `tint` as its amount says, as see-through as it was.
fn tinted(color: Rgba, Tint { colour, amount }: Tint) -> Rgba {
    let mixed = |own: u8, tint: u8| {
        let (own, tint) = (f64::from(own), f64::from(tint));
        // WHY: the cast cannot lose anything: between two channels, rounded.
        (own + (tint - own) * amount).round() as u8
    };
    Rgba {
        r: mixed(color.r, colour.r),
        g: mixed(color.g, colour.g),
        b: mixed(color.b, colour.b),
        a: color.a,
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

/// `color` with its alpha multiplied by `alpha`, 0 to 1.
fn with_alpha(color: Rgba, alpha: f64) -> Rgba {
    let a = (f64::from(color.a) * alpha.clamp(0.0, 1.0)).round();
    // WHY: the cast cannot lose anything: 0 to 255, rounded.
    Rgba {
        a: a as u8,
        ..color
    }
}

/// A drop shadow falling `x` right and `y` down in logical pixels, in `color` whose alpha is
/// multiplied by `alpha` (D70), as the fill's is by Fill alpha.
pub fn shadow(x: f64, y: f64, color: Rgba, alpha: f64) -> Shadow {
    let far = |offset: f64| to_f32(offset.clamp(-LONGEST, LONGEST));
    Shadow {
        offset: Vec2::new(far(x), far(y)),
        color: color32(with_alpha(color, alpha)),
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
    use starvizion_model::{PRESETS, Preset, WindowPosition, WindowSettings, WindowSize};

    use super::*;
    use crate::engram_starcalc;

    const CENTER: Pos2 = Pos2::new(150.0, 100.0);
    /// The room of a drawing and its window, both the same.
    const ROOMS: (Vec2, Vec2) = (
        Vec2::new(CENTER.x * 2.0, CENTER.y * 2.0),
        Vec2::new(CENTER.x * 2.0, CENTER.y * 2.0),
    );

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

    fn stored(engram: Engram) -> DrawnEngram {
        DrawnEngram::stored(engram)
    }

    fn placed(engram: Engram, place: Placement) -> DrawnEngram {
        DrawnEngram {
            place,
            ..stored(engram)
        }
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
            outline: false,
            transition: starvizion_model::Transition::default(),
        }
    }

    /// A circle of radius 10 in the 300 × 200 window.
    fn drawn(x: f64, y: f64) -> Layer {
        let drawn = DrawnEngram {
            place: at(x, y),
            ..stored(circle(10.0))
        };
        let vizlet = Vizlet::new("Test", "", window());
        picture(&vizlet, std::iter::once(&drawn)).layers.remove(0)
    }

    fn at(x: f64, y: f64) -> Placement {
        Placement {
            x,
            y,
            ..Placement::CENTRED
        }
    }

    fn pivoted(pivot_x: f64, pivot_y: f64) -> Placement {
        Placement {
            pivot_x,
            pivot_y,
            ..Placement::CENTRED
        }
    }

    fn center_of(layer: &Layer) -> Pos2 {
        match layer.primitive {
            Primitive::Ellipse { center, .. } => center,
            _ => panic!("not an ellipse"),
        }
    }

    #[test]
    fn the_extent_is_around_every_drawing_seen_as_large_and_turned_as_it_is_drawn() {
        let size = window().size;
        let mut large = placed(circle(10.0), Placement::CENTRED);
        large.place.scale_x = 3.0;
        large.place.scale_y = 3.0;
        let around = extent([&large].into_iter(), size).unwrap();
        assert_eq!(around, Rect::from_center_size(CENTER, Vec2::splat(60.0)));

        let mut right = placed(circle(10.0), Placement::CENTRED);
        right.place.x = 100.0;
        let both = extent([&large, &right].into_iter(), size).unwrap();
        assert_eq!((both.left(), both.right()), (120.0, 260.0));

        let mut hidden = circle(10.0);
        hidden.look.shown = false;
        assert_eq!(extent([&stored(hidden)].into_iter(), size), None);
    }

    #[test]
    fn a_box_is_turned_with_its_drawing_and_there_while_that_is_hidden() {
        let mut bar = engram("Bar", Rgba::WHITE);
        set(&mut bar, "Width", 100.0);
        set(&mut bar, "Height", 10.0);
        bar.look.shown = false;
        let mut drawn = placed(bar, at(20.0, 0.0));
        drawn.place.rotation = 90.0;
        drawn.offset = [0.0, 30.0];
        let (pivot, corners) = boxed(&drawn, window().size);
        let centre = Pos2::new(window().size.width(), window().size.height()) / 2.0;
        assert_eq!(pivot, centre + Vec2::new(20.0, 30.0));
        let around = Rect::from_points(&corners);
        assert!((around.width() - 10.0).abs() < 0.01, "{around:?}");
        assert!((around.height() - 100.0).abs() < 0.01, "{around:?}");
    }

    #[test]
    fn an_engram_switched_off_is_not_drawn() {
        let mut hidden = circle(10.0);
        hidden.look.shown = false;
        let drawn = stored(hidden);
        let vizlet = Vizlet::new("Test", "", window());
        assert!(picture(&vizlet, std::iter::once(&drawn)).layers.is_empty());
    }

    /// `drawn` alone in the 300 × 200 window.
    fn alone(drawn: &DrawnEngram) -> Picture {
        picture(&Vizlet::new("Test", "", window()), std::iter::once(drawn))
    }

    #[test]
    fn one_that_leaves_as_it_came_is_kept_while_switched_off_or_out_of_words() {
        let leaves = Effects {
            leaves: true,
            ..Effects::NONE
        };
        let mut hidden = circle(10.0);
        hidden.look.shown = false;
        let mut empty = engram("Text box", Rgba::WHITE);
        empty.text_mut().unwrap().content.clear();
        for (engram, here) in [(hidden, false), (empty, false), (circle(10.0), true)] {
            let drawn = DrawnEngram {
                effects: leaves,
                ..stored(engram)
            };
            let picture = alone(&drawn);
            assert_eq!(picture.layers.len(), 1);
            assert_eq!(picture.effects[0].here, here);
        }
    }

    #[test]
    fn scroll_long_lines_turns_wrapping_off_unless_a_wrap_width_is_set() {
        let scrolling = |wrap_width: f64, scale_x: f64| {
            let mut label = engram("Text box", Rgba::WHITE);
            set(&mut label, "WrapWidth", wrap_width);
            let drawn = DrawnEngram {
                effects: Effects {
                    scroll: Some(60.0),
                    ..Effects::NONE
                },
                place: Placement {
                    scale_x,
                    ..Placement::CENTRED
                },
                ..stored(label)
            };
            let mut picture = alone(&drawn);
            let speed = picture.effects[0].effects.scroll;
            match picture.layers.remove(0).primitive {
                Primitive::Text { letters, wrap, .. } => (letters.scroll, wrap, speed),
                other => panic!("not text: {other:?}"),
            }
        };
        let window = LineScroll {
            left: 0.0,
            right: 300.0,
            distance: 0.0,
        };
        assert_eq!(
            scrolling(0.0, 1.0),
            (Some(window), f32::INFINITY, Some(60.0))
        );
        assert_eq!(scrolling(120.0, 1.0).0, None);
        assert_eq!(scrolling(120.0, 1.0).1, 120.0, "it wraps as without it");

        let doubled = LineScroll {
            left: 75.0,
            right: 225.0,
            distance: 0.0,
        };
        let twice = scrolling(0.0, 2.0);
        assert_eq!(twice, (Some(doubled), f32::INFINITY, Some(30.0)));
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
        let mut bar = stored(engram("Bar", Rgba::WHITE));
        let half = CENTER.to_vec2();
        assert_eq!(drawn_layer(&bar, half).unwrap().transform, None);

        // Its right end, then a needle's point outside the box.
        for (pivot_x, centre) in [(1.0, -50.0), (-2.0, 100.0)] {
            bar.place = Placement {
                rotation: 450.0,
                ..pivoted(pivot_x, 0.0)
            };
            let layer = drawn_layer(&bar, half).unwrap();
            let Primitive::Rectangle { rect, .. } = layer.primitive else {
                panic!("{:?}", layer.primitive);
            };
            assert_eq!(rect.center(), CENTER + Vec2::new(centre, 0.0));
            let turned = layer.transform.unwrap();
            assert_eq!(turned.pivot, CENTER);
            let now = turned.point(rect.center());
            assert!((now - (CENTER + Vec2::new(0.0, centre))).length() < 1e-3);
        }
    }

    #[test]
    fn scale_grows_a_drawing_away_from_its_pivot() {
        let mut bar = stored(engram("Bar", Rgba::WHITE));
        bar.place = Placement {
            scale_x: 1.5,
            ..pivoted(-1.0, 0.0)
        };
        let layer = drawn_layer(&bar, CENTER.to_vec2()).unwrap();
        let Primitive::Rectangle { rect, .. } = layer.primitive else {
            panic!("{:?}", layer.primitive);
        };
        let transform = layer.transform.unwrap();
        assert_eq!(transform.point(rect.left_center()), CENTER);
        let right = CENTER + Vec2::new(150.0, 0.0);
        assert_eq!(transform.point(rect.right_center()), right);
    }

    #[test]
    fn a_picture_moved_by_a_later_synapse_takes_its_pivot_along_as_far_as_the_edge() {
        let mut dot = stored(circle(10.0));
        dot.place = at(50.0, 0.0);
        dot.moved = Placement {
            rotation: 90.0,
            ..at(0.0, 20.0)
        }
        .turn_and_scale();
        let half = CENTER.to_vec2();
        let layer = drawn_layer(&dot, half).unwrap();
        assert_eq!(center_of(&layer).round(), Pos2::new(150.0, 150.0));
        dot.place = at(500.0, 0.0);
        let layer = drawn_layer(&dot, half).unwrap();
        assert_eq!(center_of(&layer).round(), Pos2::new(150.0, 200.0));
    }

    #[test]
    fn a_scaled_text_keeps_its_words_in_the_window() {
        for scale_x in [3.0, -3.0, 0.5] {
            for (alignment, x) in [
                (TextAlignment::Left, 100.0),
                (TextAlignment::Center, 0.0),
                (TextAlignment::Right, -140.0),
            ] {
                let mut label = engram("Text box", Rgba::WHITE);
                label.text_mut().unwrap().alignment = alignment;
                let label = DrawnEngram {
                    place: Placement {
                        scale_x,
                        ..at(x, 0.0)
                    },
                    ..stored(label)
                };
                let layer = drawn_layer(&label, CENTER.to_vec2()).unwrap();
                let Primitive::Text { anchor, wrap, .. } = layer.primitive else {
                    panic!("{:?}", layer.primitive);
                };
                let left = match alignment {
                    TextAlignment::Left => anchor.x,
                    TextAlignment::Center => anchor.x - wrap / 2.0,
                    TextAlignment::Right => anchor.x - wrap,
                };
                let transform = layer.transform.unwrap();
                for edge in [left, left + wrap] {
                    let x = transform.point(Pos2::new(edge, 100.0)).x;
                    assert!(
                        (-0.01..=300.01).contains(&x),
                        "{alignment:?} {scale_x}: {x}"
                    );
                }
            }
        }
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
    fn a_bar_with_its_pivot_at_the_left_end_grows_to_the_right() {
        let bar = engram("Bar", Rgba::opaque(0, 255, 0));
        let layer = layer(&placed(bar.clone(), pivoted(-1.0, 0.0)), CENTER, ROOMS).unwrap();
        assert_eq!(
            layer.primitive,
            Primitive::Rectangle {
                rect: Rect::from_min_max(Pos2::new(150.0, 95.0), Pos2::new(250.0, 105.0)),
                corner_radius: 0.0,
            }
        );
        assert_eq!(layer.paint, Paint::Solid(Color32::from_rgb(0, 255, 0)));
    }

    #[test]
    fn an_unfilled_rounded_rectangle_is_its_outline_with_its_corners() {
        let mut capsule = engram("Capsule", Rgba::WHITE);
        capsule.look.fill = false;
        capsule.look.outline = true;
        capsule.look.outline_thickness = 3.0;
        let layer = layer(&placed(capsule.clone(), pivoted(1.0, 1.0)), CENTER, ROOMS).unwrap();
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
        let layer = layer(&stored(label.clone()), CENTER, ROOMS).unwrap();
        assert_eq!(
            layer.primitive,
            Primitive::Text {
                anchor: CENTER,
                alignment: Align2::CENTER_CENTER,
                content: "Text".to_owned(),
                size: 16.0,
                font: TextFont::default(),
                letters: Letters::default(),
                wrap: f32::INFINITY,
                stacked: false,
            }
        );
    }

    #[test]
    fn a_texts_box_is_the_window_or_its_wrap_width_placed_by_its_pivot() {
        for preset in ["Text box", "Text canvas"] {
            let mut label = stored(engram(preset, Rgba::WHITE));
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
            for setting in label.engram.settings_mut() {
                if setting.name() == "WrapWidth" {
                    setting.set(SettingValue::Number(100.0)).unwrap();
                }
            }
            assert_eq!(text_box(&label, 150.0, 16.0, 300.0), (100.0, 200.0));
            label.place = pivoted(-1.0, 0.0);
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
    fn a_text_held_by_its_right_end_ends_at_its_position() {
        let mut label = stored(engram("Text box", Rgba::WHITE));
        label.place = pivoted(1.0, 0.0);
        assert_eq!(text_box(&label, 150.0, 16.0, 300.0), (0.0, 150.0));
        assert_eq!(text_box(&label, 300.0, 16.0, 300.0), (0.0, 300.0));
        assert_eq!(
            text_box(&label, 2.0, 16.0, 300.0),
            (0.0, 16.0),
            "a letter still fits"
        );
        label.place = pivoted(0.0, 0.0);
        assert_eq!(
            text_box(&label, 100.0, 16.0, 300.0),
            (0.0, 300.0),
            "held in the middle it keeps the room"
        );
    }

    /// How long the lines of a white Text at `place` may get in a window of `size`, and where the two ends of its
    /// box are drawn.
    fn ends(place: Placement, size: Vec2) -> (f32, [Pos2; 2]) {
        let label = DrawnEngram {
            place,
            ..stored(engram("Text box", Rgba::WHITE))
        };
        ends_of(&label, size)
    }

    fn ends_of(label: &DrawnEngram, size: Vec2) -> (f32, [Pos2; 2]) {
        let layer = drawn_layer(label, size / 2.0).unwrap();
        let Primitive::Text {
            anchor,
            wrap,
            alignment,
            ..
        } = layer.primitive
        else {
            panic!("{:?}", layer.primitive);
        };
        assert_eq!(alignment.x(), Align::Center);
        let ends = [-0.5, 0.5].map(|side| {
            let end = anchor + Vec2::new(wrap * side, 0.0);
            layer.transform.map_or(end, |turned| turned.point(end))
        });
        (wrap, ends)
    }

    fn assert_near(found: Pos2, expected: Pos2, what: &str) {
        let near = (found - expected).length() < 0.01;
        assert!(near, "{what}: {found:?}, not {expected:?}");
    }

    #[test]
    fn a_text_turned_a_quarter_has_the_height_and_moves_only_sideways() {
        for size in [Vec2::new(30.0, 200.0), Vec2::new(200.0, 200.0)] {
            for (rotation, first, last) in [(-90.0, 200.0, 0.0), (90.0, 0.0, 200.0)] {
                for x in [0.0, -0.4, 0.4] {
                    let x = x * size.x;
                    let place = Placement {
                        rotation,
                        ..at(f64::from(x), 0.0)
                    };
                    let (wrap, ends) = ends(place, size);
                    assert!(
                        (wrap - 200.0).abs() < 0.01,
                        "{rotation} in {size:?}: {wrap}"
                    );
                    let across = size.x / 2.0 + x;
                    assert_near(ends[0], Pos2::new(across, first), "its first end");
                    assert_near(ends[1], Pos2::new(across, last), "its last end");
                }
            }
        }
    }

    #[test]
    fn a_text_turns_like_a_windmill_and_like_a_needle_from_either_end() {
        let size = Vec2::new(300.0, 200.0);
        for step in 0..24 {
            let rotation = f64::from(step) * 15.0;
            let turned = |pivot_x| Placement {
                rotation,
                ..pivoted(pivot_x, 0.0)
            };
            let (whole, [one, other]) = ends(turned(0.0), size);
            assert_near(one + (other - one) / 2.0, CENTER, "a windmill's middle");
            let (left, [held, _]) = ends(turned(-1.0), size);
            assert_near(held, CENTER, "a needle held by its left end");
            let (right, [_, held]) = ends(turned(1.0), size);
            assert_near(held, CENTER, "a needle held by its right end");
            for half in [left, right] {
                assert!((half - whole / 2.0).abs() < 0.01, "at {rotation}: {half}");
            }
        }
    }

    #[test]
    fn a_turned_text_has_the_room_on_the_side_it_runs_to() {
        let size = Vec2::new(300.0, 200.0);
        // Held by its left end, 50 right of the middle and 30 below it.
        for (rotation, room) in [(0.0, 100.0), (90.0, 70.0), (180.0, 200.0), (-90.0, 130.0)] {
            let place = Placement {
                rotation,
                pivot_x: -1.0,
                ..at(50.0, 30.0)
            };
            let (wrap, ends) = ends(place, size);
            assert!((wrap - room).abs() < 0.01, "at {rotation}: {wrap}");
            assert_near(ends[0], Pos2::new(200.0, 130.0), "its left end");
        }
    }

    #[test]
    fn a_texts_lines_change_only_as_it_passes_45_degrees() {
        let wrap = |rotation| {
            let place = Placement {
                rotation,
                ..Placement::CENTRED
            };
            ends(place, Vec2::new(300.0, 200.0)).0.round()
        };
        for rotation in [-45.0, -20.0, 0.0, 30.0, 45.0, 360.0 + 45.0, 136.0, 224.0] {
            assert_eq!(wrap(rotation), 300.0, "at {rotation}");
        }
        for rotation in [-46.0, 46.0, 90.0, 135.0, -135.0, 360.0 - 46.0] {
            assert_eq!(wrap(rotation), 200.0, "at {rotation}");
        }
    }

    /// A white Text that runs in `direction`, at `place`.
    fn directed(direction: TextDirection, place: Placement) -> DrawnEngram {
        let mut label = placed(engram("Text box", Rgba::WHITE), place);
        label.engram.text_mut().unwrap().direction = direction;
        label
    }

    #[test]
    fn a_vertical_text_has_the_height_and_moves_only_sideways_and_up_and_down() {
        let size = Vec2::new(30.0, 200.0);
        for (direction, first, last) in [
            (TextDirection::Up, 200.0, 0.0),
            (TextDirection::Down, 0.0, 200.0),
            (TextDirection::Upright, 0.0, 200.0),
        ] {
            for x in [0.0, -10.0, 10.0] {
                let (wrap, ends) = ends_of(&directed(direction, at(f64::from(x), 0.0)), size);
                assert_eq!(wrap, 200.0, "{direction:?}");
                assert_near(ends[0], Pos2::new(15.0 + x, first), "its first end");
                assert_near(ends[1], Pos2::new(15.0 + x, last), "its last end");
            }
            // Moved 50 the way it reads, the room in front of it ends at the edge.
            let further = directed(direction, at(0.0, f64::from(last - 100.0) / 2.0));
            let (wrap, [_, end]) = ends_of(&further, size);
            assert_eq!(wrap, 150.0, "stopped at the edge, {direction:?}");
            assert_near(end, Pos2::new(15.0, last), "its last end");
        }
    }

    #[test]
    fn the_next_line_is_where_the_direction_puts_it() {
        for (direction, next, stacked) in [
            (TextDirection::Horizontal, Vec2::DOWN, false),
            (TextDirection::UpsideDown, Vec2::UP, false),
            (TextDirection::Up, Vec2::RIGHT, false),
            (TextDirection::Down, Vec2::LEFT, false),
            (TextDirection::Upright, Vec2::LEFT, true),
        ] {
            let label = directed(direction, Placement::CENTRED);
            let layer = drawn_layer(&label, CENTER.to_vec2()).unwrap();
            let below = layer.transform.map_or(Vec2::DOWN, |turned| turned.y_axis);
            assert_eq!(below, next, "{direction:?}");
            let Primitive::Text { stacked: is, .. } = layer.primitive else {
                panic!("{:?}", layer.primitive);
            };
            assert_eq!(is, stacked, "{direction:?}");
        }
    }

    #[test]
    fn an_upside_down_text_is_the_horizontal_one_turned_half_round_in_its_place() {
        let size = Vec2::new(300.0, 200.0);
        let of = |direction, place| ends_of(&directed(direction, place), size);
        let (wrap, [one, other]) = of(TextDirection::Horizontal, Placement::CENTRED);
        let turned = of(TextDirection::UpsideDown, Placement::CENTRED);
        assert_eq!(turned, (wrap, [other, one]));

        // Held by its right end in the window, where it starts.
        let (wrap, ends) = of(TextDirection::UpsideDown, pivoted(1.0, 0.0));
        assert_eq!((wrap, ends[0]), (150.0, CENTER));
    }

    /// Answer A of the open question in D107: along its line the pivot's Y places a vertical Text's box.
    #[test]
    fn the_pivots_y_says_which_part_of_a_vertical_text_is_at_its_position() {
        let size = Vec2::new(300.0, 200.0);
        for direction in [
            TextDirection::Up,
            TextDirection::Down,
            TextDirection::Upright,
        ] {
            let span = |pivot_x, pivot_y| {
                let mut label = directed(direction, pivoted(pivot_x, pivot_y));
                set(&mut label.engram, "WrapWidth", 60.0);
                let (_, [one, other]) = ends_of(&label, size);
                (one.y.min(other.y), one.y.max(other.y))
            };
            assert_eq!(span(0.0, -1.0), (100.0, 160.0), "its top, {direction:?}");
            assert_eq!(span(0.0, 0.0), (70.0, 130.0), "its middle");
            assert_eq!(span(0.0, 1.0), (40.0, 100.0), "its bottom");
            assert_eq!(span(-1.0, 0.0), span(1.0, 0.0), "X does nothing");
        }
    }

    #[test]
    fn a_kinesis_turns_and_resizes_a_text_after_its_direction() {
        let size = Vec2::new(300.0, 200.0);
        let of = |direction, rotation, [scale_x, scale_y]: [f64; 2]| {
            let place = Placement {
                rotation,
                scale_x,
                scale_y,
                ..Placement::CENTRED
            };
            ends_of(&directed(direction, place), size)
        };
        for direction in [
            TextDirection::Up,
            TextDirection::Down,
            TextDirection::Upright,
        ] {
            for rocking in [-45.0, 30.0, 45.0] {
                assert_eq!(of(direction, rocking, [1.0, 1.0]).0, 200.0, "{direction:?}");
            }
            assert_eq!(of(direction, 50.0, [1.0, 1.0]).0, 300.0);
            // Twice as tall, its words wrap at half the length and still fill the height.
            let (wrap, [one, other]) = of(direction, 0.0, [1.0, 2.0]);
            assert_eq!((wrap, (one.y - other.y).abs()), (100.0, 200.0));
            assert_eq!(of(direction, 0.0, [2.0, 1.0]).0, 200.0, "only wider");
        }
        let (_, ends) = of(TextDirection::Up, 90.0, [1.0, 1.0]);
        assert_near(ends[0], Pos2::new(0.0, 100.0), "horizontal again");
        assert_near(ends[1], Pos2::new(300.0, 100.0), "horizontal again");
    }

    #[test]
    fn a_vertical_text_alone_is_whole_and_as_tall_as_it_was_wide() {
        let size = WindowSize::new(300.0, 200.0).unwrap();
        let large = |direction| {
            let mut label = directed(direction, Placement::CENTRED).engram;
            label.text_mut().unwrap().content = "Fuel low".to_owned();
            (size_of(&label, size).unwrap(), of_engram(&label).1)
        };
        let (wide, card) = large(TextDirection::Horizontal);
        for direction in [TextDirection::Up, TextDirection::Down] {
            assert_eq!(large(direction), (wide.yx(), card), "{direction:?}");
        }
        assert_eq!(large(TextDirection::UpsideDown), (wide, card));
        let (tall, card_of_tall) = large(TextDirection::Upright);
        assert!(tall.y > wide.x && tall.x == wide.y, "{tall:?}");
        assert!(card_of_tall.height() > tall.y);
    }

    #[test]
    fn a_later_synapse_gives_a_text_no_other_lines() {
        let size = Vec2::new(300.0, 200.0);
        let mut label = stored(engram("Text box", Rgba::WHITE));
        label.place = Placement {
            pivot_x: -1.0,
            ..at(-50.0, 0.0)
        };
        let own = ends_of(&label, size).0;
        assert_eq!(own, 200.0);
        for later in [
            at(80.0, 0.0),
            Placement {
                rotation: 90.0,
                ..Placement::CENTRED
            },
            Placement {
                scale_x: 2.0,
                scale_y: 2.0,
                ..Placement::CENTRED
            },
        ] {
            label.moved = later.of_picture(starvizion_starcalc::VizletSize {
                width: 300.0,
                height: 200.0,
            });
            assert_eq!(ends_of(&label, size).0, own, "{later:?}");
        }
    }

    #[test]
    fn a_long_line_goes_by_where_the_other_lines_are() {
        let mut label = stored(engram("Text canvas", Rgba::WHITE));
        label.engram.text_mut().unwrap().content = "o7".to_owned();
        label.effects.scroll = Some(60.0);
        label.place = at(24.0, 0.0);
        let scroll = |label: &DrawnEngram| {
            let layer = drawn_layer(label, CENTER.to_vec2()).unwrap();
            let Primitive::Text { letters, .. } = layer.primitive else {
                panic!("{:?}", layer.primitive);
            };
            let scroll = letters.scroll.unwrap();
            (scroll.left, scroll.right)
        };
        assert_eq!(scroll(&label), (24.0, 300.0));
        label.offset = [10.0, 0.0];
        assert_eq!(scroll(&label), (34.0, 310.0), "a copy's go with it");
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
                let drawn = stored(label.clone());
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
    fn a_texts_font_bold_italic_and_shadow_reach_its_layer() {
        for preset in ["Text box", "Text canvas"] {
            let mut label = engram(preset, Rgba::WHITE);
            label.text_mut().unwrap().font_family = Some("DejaVu Sans".to_owned());
            for setting in label.settings_mut() {
                let value = match setting.name() {
                    "Bold" | "Italic" => SettingValue::OnOff(true),
                    _ => continue,
                };
                setting.set(value).unwrap();
            }
            let drawn = DrawnEngram {
                shadow: Some(shadow(2.0, 2.0, Rgba::BLACK, 0.6)),
                ..stored(label.clone())
            };
            let layer = layer(&drawn, CENTER, ROOMS).unwrap();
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
        let solid = |r, g, b, a| Paint::Solid(Color32::from_rgba_unmultiplied(r, g, b, a));
        let mut disc = engram("Circle", Rgba::opaque(0xFF, 0, 0));
        disc.look.outline = true;
        disc.look.fill_alpha = 0.2;
        disc.look.outline_alpha = 0.4;

        let drawn = layer(&stored(disc.clone()), CENTER, ROOMS).unwrap();
        assert!(drawn.filled);
        assert_eq!(drawn.paint, solid(0xFF, 0, 0, 51));
        assert_eq!(drawn.outline.unwrap().paint, solid(0xFF, 0, 0, 102));

        disc.look.color = Rgba::opaque(0, 0xFF, 0);
        let drawn = layer(&stored(disc.clone()), CENTER, ROOMS).unwrap();
        assert_eq!(drawn.outline.unwrap().paint, solid(0, 0xFF, 0, 102));

        disc.look.outline_color = Some(Rgba::opaque(0, 0, 0xFF));
        let drawn = layer(&stored(disc.clone()), CENTER, ROOMS).unwrap();
        assert_eq!(drawn.outline.unwrap().paint, solid(0, 0, 0xFF, 102));
    }

    #[test]
    fn the_outlines_place_style_and_spacing_reach_its_layer() {
        let mut star = engram("Star", Rgba::opaque(0xFF, 0, 0));
        star.look.outline = true;
        let drawn = layer(&stored(star.clone()), CENTER, ROOMS)
            .unwrap()
            .outline
            .unwrap();
        assert_eq!(
            (drawn.align, drawn.style, drawn.spacing),
            (
                starvizion_render::OutlineAlign::Centre,
                starvizion_render::OutlineStyle::Solid,
                4.0
            )
        );
        star.look.outline_align = OutlineAlign::Outside;
        star.look.outline_style = OutlineStyle::Dotted;
        star.look.dash_spacing = 9.0;
        let drawn = layer(&stored(star), CENTER, ROOMS)
            .unwrap()
            .outline
            .unwrap();
        assert_eq!(
            (drawn.align, drawn.style, drawn.spacing),
            (
                starvizion_render::OutlineAlign::Outside,
                starvizion_render::OutlineStyle::Dotted,
                9.0
            )
        );
    }

    #[test]
    fn every_preset_but_audio_draws_something() {
        for preset in PRESETS {
            let engram = engram(preset.name(), Rgba::WHITE);
            let layer = layer(&stored(engram.clone()), CENTER, ROOMS);
            assert_eq!(
                layer.is_some(),
                preset.name() != "Audio",
                "{}",
                preset.name()
            );
            let Some(layer) = layer else {
                let (sign, _) = of_engram(&engram);
                assert_eq!(sign.layers.len(), 1, "alone, a sign stands for it");
                continue;
            };
            if let Primitive::Figure { figure, .. } = &layer.primitive {
                let drawn = figure.areas.len() + figure.strokes.len() + figure.dots.len();
                assert!(drawn > 0, "{} draws nothing", preset.name());
            }
        }
    }

    /// What `drawn` paints in the 300 × 200 window: how many vertices, then the sums of their X and Y,
    /// plain and weighted by their place in the list.
    fn painted(drawn: &DrawnEngram) -> [f64; 5] {
        let layer = drawn_layer(drawn, CENTER.to_vec2()).unwrap();
        let context = eframe::egui::Context::default();
        let mut output = context.run_ui(eframe::egui::RawInput::default(), |ui| {
            starvizion_render::paint(ui.painter(), &layer, &starvizion_render::Face::bundled);
        });
        output.textures_delta.clear();
        let meshes = context.tessellate(output.shapes, output.pixels_per_point);
        let vertices = meshes.iter().flat_map(|mesh| match &mesh.primitive {
            eframe::epaint::Primitive::Mesh(mesh) => mesh.vertices.as_slice(),
            eframe::epaint::Primitive::Callback(_) => &[],
        });
        let mut sums = [0.0; 5];
        for (at, vertex) in vertices.enumerate() {
            let (x, y) = (f64::from(vertex.pos.x), f64::from(vertex.pos.y));
            let weight = (at % 97) as f64;
            for (sum, more) in sums.iter_mut().zip([1.0, x, y, x * weight, y * weight]) {
                *sum += more;
            }
        }
        sums
    }

    /// `engram` a little off the centre, turned by `degrees`.
    fn off_centre(engram: Engram, degrees: f64) -> DrawnEngram {
        DrawnEngram {
            place: Placement {
                x: 20.0,
                y: 10.0,
                rotation: degrees,
                ..Placement::CENTRED
            },
            ..stored(engram)
        }
    }

    // WHY: `drawn_presets.txt` was written by the drawing code as it was before Kinesis (Refactor 9), so a
    // preset that is not scaled is drawn as it always was.
    #[test]
    fn every_preset_is_drawn_as_before_kinesis() {
        let mut lines = include_str!("drawn_presets.txt").lines();
        // WHY: there was no custom shape, no Grid and no Audio then.
        let later = |engram: &Engram| {
            let shape = engram.shape();
            matches!(shape, Shape::Custom(_) | Shape::Grid(_) | Shape::Audio(_))
        };
        let before = PRESETS
            .iter()
            .filter(|preset| !later(&engram(preset.name(), Rgba::WHITE)));
        for preset in before {
            for degrees in [0.0, 30.0] {
                let mut engram = engram(preset.name(), Rgba::WHITE);
                engram.look.outline = true;
                if *engram.shape() == Shape::Ellipse {
                    // WHY: an ellipse's outline lay outside its edge then, which is Outside now
                    // (Krondor, 2026-12-26, Refactor 7a).
                    engram.look.outline_align = OutlineAlign::Outside;
                }
                if *engram.shape() == Shape::Arrow {
                    // WHY: an arrow had no angle then, and pointed right (D96).
                    engram.set_number("Angle", 0.0);
                }
                let mut drawn = off_centre(engram, degrees);
                // WHY: the shadow an Engram had then, black at 60% 2 right and down.
                drawn.shadow = Some(shadow(2.0, 2.0, Rgba::BLACK, 0.6));
                if preset.name() == "Bar" {
                    // WHY: a Bar's anchor was its left end; the pivot of its Kinesis is now.
                    drawn.place.pivot_x = -1.0;
                }
                let now = painted(&drawn);
                let line = lines.next().unwrap_or_default();
                let before: Vec<f64> = (line.rsplit(':').next().unwrap_or_default())
                    .split_whitespace()
                    .map(|number| number.parse().unwrap())
                    .collect();
                let same = before.len() == now.len()
                    && before
                        .iter()
                        .zip(now)
                        .all(|(before, now)| (before - now).abs() <= now.abs() * 1e-5 + 0.01);
                assert!(same, "{} at {degrees}: {now:?}, was {line}", preset.name());
            }
        }
    }

    /// How far `point` is from the line through `line`, which goes back to its start.
    fn distance(point: Pos2, line: &[Pos2]) -> f32 {
        let ends = line.iter().zip(line.iter().cycle().skip(1));
        let distances = ends.map(|(&from, &to)| {
            let along = to - from;
            let part = (point - from).dot(along) / along.length_sq().max(f32::EPSILON);
            point.distance(from + along * part.clamp(0.0, 1.0))
        });
        distances.fold(f32::INFINITY, f32::min)
    }

    /// The outline a preset is drawn with, in order; its shape's origin is at (0, 0).
    fn built_in(engram: &Engram) -> Vec<Pos2> {
        match engram.shape() {
            Shape::Rectangle => {
                let half = box_size(engram) / 2.0;
                [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                    .map(|(x, y)| pos2(x * half.x, y * half.y))
                    .to_vec()
            }
            Shape::Ellipse => {
                let half = box_size(engram) / 2.0;
                let angles = (0..360_u16).map(|degrees| f32::from(degrees).to_radians());
                angles
                    .map(|angle| pos2(angle.cos() * half.x, angle.sin() * half.y))
                    .collect()
            }
            shape => {
                let form = form(&stored(engram.clone()), shape, Vec2::ZERO);
                form.figure(Pos2::ZERO).points().collect()
            }
        }
    }

    #[test]
    fn the_formula_shown_for_a_preset_draws_the_same_outline() {
        let mut shown = 0;
        for preset in PRESETS {
            let mut plain = engram(preset.name(), Rgba::WHITE);
            for setting in plain.settings_mut() {
                match setting.name() {
                    "RoundedCorners" => setting.set(SettingValue::OnOff(false)).unwrap(),
                    "CornerRadius" => setting.set(SettingValue::Number(0.0)).unwrap(),
                    _ => {}
                }
            }
            let is_custom = plain.custom_formula().is_some();
            let Some(formula) = custom_shape::formula(plain.shape()).filter(|_| !is_custom) else {
                continue;
            };
            shown += 1;
            let settings = crate::engram_formulas::readable(&plain).unwrap();
            let compiled = starvizion_starcalc::ShapeFormula::new(formula, &settings)
                .unwrap_or_else(|error| panic!("{}: {error}", preset.name()));
            let values: Vec<_> = crate::engram_formulas::setting_values(&plain).collect();
            let mut outline = starvizion_starcalc::Outline::default();
            let traced = compiled.trace(&values, (5040, true), &mut outline);
            traced.unwrap_or_else(|error| panic!("{}: {error}", preset.name()));
            let traced: Vec<Pos2> = outline
                .points
                .iter()
                .map(|&[x, y]| within_reach(x, y))
                .collect();
            let built_in = built_in(&plain);
            for &point in &built_in {
                let off = distance(point, &traced);
                assert!(off < 0.1, "{}: {point:?} is {off} off", preset.name());
            }
            // WHY: a Ring's edge is two circles, so its points are not one line.
            if preset.name() == "Ring" {
                continue;
            }
            for &point in &traced {
                let off = distance(point, &built_in);
                assert!(off < 0.1, "{}: {point:?} is {off} off", preset.name());
            }
        }
        assert_eq!(shown, 26);
    }

    #[test]
    fn a_preset_made_custom_draws_its_presets_outline_and_goes_back_to_it() {
        let fonts = crate::fonts::SystemFonts::none();
        let mut made = 0;
        for preset in PRESETS {
            let mut plain = engram(preset.name(), Rgba::WHITE);
            for setting in plain.settings_mut() {
                if setting.name() == "RoundedCorners" {
                    setting.set(SettingValue::OnOff(false)).unwrap();
                }
            }
            let Some(formula) = custom_shape::preset_formula(plain.shape()) else {
                continue;
            };
            made += 1;
            let mut custom = plain.clone();
            let edited = format!("{formula}\nunused = 1");
            let mut pins = Vec::new();
            let mut points = engram_starcalc::PointsTyped::new(&custom);
            let kept = (&mut pins, &mut points);
            let typed = engram_starcalc::type_text(&mut custom, kept, &edited, &fonts);
            assert_eq!(typed.wrong, None, "{}", preset.name());
            assert_eq!(custom.made_from(), Some(preset.name()));
            assert_eq!(custom_shape::error(&custom), None, "{}", preset.name());
            let drawn = custom_shape::CustomShape::of(&custom).unwrap();
            let traced: Vec<Pos2> = (drawn.points().iter())
                .map(|&[x, y]| within_reach(x, y))
                .collect();
            // WHY: every corner of a preset lands on one of the steps, so none is cut off. Curves
            // are met within the distance between two steps.
            for &point in &built_in(&plain) {
                let off = distance(point, &traced);
                assert!(off < 0.25, "{}: {point:?} is {off} off", preset.name());
            }
            assert!(custom.back_to_preset());
            assert_eq!(custom, plain, "{}", preset.name());
        }
        assert_eq!(made, 26);
    }

    #[test]
    fn a_custom_shape_is_filled_when_closed_and_a_line_when_open() {
        let mut flower = engram("Custom formula", Rgba::WHITE);
        flower.set_custom_formula("x = t < 0.5 ? 0 : 60\ny = t * 20");
        let figure = |flower: &Engram| {
            let layer = layer(&stored(flower.clone()), CENTER, ROOMS).unwrap();
            let Primitive::Figure { figure } = layer.primitive else {
                panic!("{:?}", layer.primitive);
            };
            figure
        };
        let closed = figure(&flower);
        assert_eq!((closed.areas.len(), closed.strokes.len()), (1, 0));
        let mut settings = flower.settings_mut().iter_mut();
        let closed = settings.find(|setting| setting.name() == "Closed").unwrap();
        closed.set(SettingValue::OnOff(false)).unwrap();
        set(&mut flower, "Thickness", 3.0);
        let open = figure(&flower);
        assert_eq!((open.areas.len(), open.strokes.len()), (0, 1));
        assert_eq!(open.strokes[0].thickness, 3.0);
        assert_eq!(
            open.strokes[0].points[0].x,
            CENTER.x - 30.0,
            "centred on what it draws"
        );

        flower.set_custom_formula("x = t");
        assert_eq!(figure(&flower), starvizion_render::Figure::default());
    }

    #[test]
    fn a_shape_is_placed_by_its_pivot_on_its_box() {
        let triangle = engram("Triangle", Rgba::WHITE);
        let layer = layer(
            &placed(triangle.clone(), pivoted(-1.0, -1.0)),
            CENTER,
            ROOMS,
        )
        .unwrap();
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
        let layer = layer(&stored(star.clone()), CENTER, ROOMS).unwrap();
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

    fn over(gradient: Option<&Gradient>, tint: Option<Tint>) -> Colouring<'_> {
        Colouring {
            gradient,
            tint,
            window: CENTER.to_vec2() * 2.0,
        }
    }

    #[test]
    fn a_tint_moves_every_colour_and_leaves_how_see_through_it_is() {
        let tint = |amount| {
            Some(Tint {
                colour: Rgba::opaque(0, 0, 200),
                amount,
            })
        };
        let red = Rgba {
            a: 128,
            ..Rgba::opaque(200, 0, 0)
        };
        let half = Paint::Solid(Color32::from_rgba_unmultiplied(100, 0, 100, 128));
        assert_eq!(paint(red, 1.0, over(None, tint(0.5))), half);

        let mut gradient = Gradient::new();
        gradient.amount = 1.0;
        let Paint::Gradient(shown) = paint(red, 1.0, over(Some(&gradient), tint(1.0))) else {
            panic!("not a gradient");
        };
        let blue = Color32::from_rgb(0, 0, 200);
        assert!(shown.stops.iter().all(|stop| stop.color == blue));

        let mut look = Look::solid(Rgba::WHITE);
        look.outline_color = Some(Rgba::opaque(200, 0, 0));
        let of_outline = |tint| outline(&look, over(Some(&gradient), tint)).paint;
        let purple = Paint::Solid(Color32::from_rgb(100, 0, 100));
        assert_eq!(of_outline(tint(0.5)), purple, "one of its own colour too");
        let own = Paint::Solid(Color32::from_rgb(200, 0, 0));
        assert_eq!(of_outline(None), own);
    }

    #[test]
    fn a_gradient_is_mixed_into_the_own_colour_by_its_amount_and_fill_alpha_goes_on_top() {
        let mut gradient = Gradient::new();
        gradient.amount = 1.0;
        gradient.start = Rgba::opaque(255, 0, 0);
        gradient.end = Rgba {
            a: 0,
            ..Rgba::BLACK
        };
        gradient.remove_stop(starvizion_model::StopAt::Middle(2));
        gradient.move_stop(starvizion_model::StopAt::Middle(1), 0.5);
        *gradient
            .colour_mut(starvizion_model::StopAt::Middle(1))
            .unwrap() = Rgba::WHITE;
        let colours = |gradient: &Gradient, alpha| -> Vec<(f32, Color32)> {
            let Paint::Gradient(gradient) = paint(Rgba::BLACK, alpha, over(Some(gradient), None))
            else {
                panic!("not a gradient");
            };
            let stops = gradient.stops.iter();
            stops.map(|stop| (stop.position, stop.color)).collect()
        };
        let none = Color32::TRANSPARENT;
        let all = [(0.0, Color32::RED), (0.5, Color32::WHITE), (1.0, none)];
        assert_eq!(colours(&gradient, 1.0), all);
        let half = Color32::from_rgba_unmultiplied(255, 255, 255, 128);
        assert_eq!(colours(&gradient, 0.5)[1].1, half);
        gradient.amount = 0.5;
        let mixed = colours(&gradient, 1.0);
        assert_eq!(mixed[0].1, Color32::from_rgb(128, 0, 0));
        assert_eq!(mixed[2].1.a(), 128, "half of the solid black is left");
    }

    #[test]
    fn an_outline_has_the_gradient_until_it_has_a_colour_of_its_own() {
        let mut disc = engram("Circle", Rgba::WHITE);
        disc.look.outline = true;
        let mut gradient = Gradient::new();
        gradient.amount = 1.0;
        let outline = |engram: &Engram| {
            let drawn = DrawnEngram {
                gradient: Some(gradient.clone()),
                ..DrawnEngram::stored(engram.clone())
            };
            let layer = drawn_layer(&drawn, Vec2::splat(50.0)).unwrap();
            assert!(matches!(layer.paint, Paint::Gradient(_)));
            layer.outline.unwrap().paint
        };
        assert!(matches!(outline(&disc), Paint::Gradient(_)));
        disc.look.outline_color = Some(Rgba::opaque(0xFF, 0, 0));
        assert_eq!(outline(&disc), Paint::Solid(Color32::RED));
    }

    #[test]
    fn a_gradient_over_the_vizlet_lies_over_its_window_for_the_fill_and_the_outline() {
        let mut disc = engram("Circle", Rgba::WHITE);
        disc.look.outline = true;
        let mut drawn = DrawnEngram::stored(disc);
        let mut gradient = Gradient::new();
        gradient.amount = 1.0;
        for (stretched, expected) in [
            (GradientOver::Shape, None),
            (
                GradientOver::Vizlet,
                Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 200.0))),
            ),
        ] {
            gradient.over = stretched;
            drawn.gradient = Some(gradient.clone());
            let layer = alone(&drawn).layers.remove(0);
            for paint in [layer.paint, layer.outline.unwrap().paint] {
                let Paint::Gradient(gradient) = paint else {
                    panic!("no gradient");
                };
                assert_eq!(gradient.over, expected);
            }
        }
    }

    #[test]
    fn a_solid_background_shows_only_on_a_capture_window() {
        let mut vizlet = Vizlet::new("Test", "", window());
        vizlet.window.capture_background = CaptureBackground::Solid(Rgba::opaque(0, 0, 0));
        assert_eq!(background(&vizlet), Color32::TRANSPARENT);
        vizlet.window.capture_window = true;
        assert_eq!(background(&vizlet), Color32::BLACK);
    }

    /// The figure `engram` is drawn as in a window of size `window`.
    fn figure_in(engram: &Engram, window: Vec2) -> starvizion_render::Figure {
        let layer = drawn_layer(&stored(engram.clone()), window / 2.0).unwrap();
        let Primitive::Figure { figure } = layer.primitive else {
            panic!("not a figure");
        };
        figure
    }

    #[test]
    fn full_stick_in_fit_lands_on_the_outer_oval_of_a_polar_grid_at_every_edge() {
        let mut polar = engram("Polar grid", Rgba::WHITE);
        polar.set_number("Thickness", 3.0);
        for window in [Vec2::new(640.0, 160.0), Vec2::new(200.0, 500.0)] {
            let half = window / 2.0;
            let figure = figure_in(&polar, window);
            let outer = figure.strokes.last().unwrap();
            assert!(outer.closed);
            for (x, y) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let mut dot = placed(circle(5.0), Placement::CENTRED);
                dot.place.x = f64::from(half.x) * x;
                dot.place.y = f64::from(half.y) * y;
                let at = lies(&dot, half).pivot_at;
                let off = distance(at, &outer.points);
                assert!((off - 1.5).abs() < 0.1, "{at:?} is {off} from its middle");
            }
        }
    }

    #[test]
    fn a_grid_in_pixels_keeps_its_size_and_its_cells_in_any_window() {
        let mut grid = engram("Dot grid", Rgba::WHITE);
        grid.set_option("GridSize", "Pixels");
        set(&mut grid, "Width", 90.0);
        set(&mut grid, "Height", 40.0);
        set(&mut grid, "Columns", 3.0);
        set(&mut grid, "Rows", 2.0);
        for window in [Vec2::new(300.0, 200.0), Vec2::new(50.0, 900.0)] {
            let figure = figure_in(&grid, window);
            assert_eq!(figure.dots.len(), 4 * 3);
            let centres: Vec<Pos2> = figure.dots.iter().map(|dot| dot.center).collect();
            let centre = (window / 2.0).to_pos2();
            let expected = Rect::from_center_size(centre, Vec2::new(90.0, 40.0));
            assert_eq!(Rect::from_points(&centres), expected);
        }
    }

    #[test]
    fn a_grid_that_fills_its_window_is_a_square_alone_and_reaches_only_its_windows_edges() {
        for name in ["Grid", "Dot grid", "Polar grid"] {
            let grid = engram(name, Rgba::WHITE);
            let (picture, window) = of_engram(&grid);
            assert_eq!(window.width(), window.height());
            let Primitive::Figure { figure } = &picture.layers[0].primitive else {
                panic!("not a figure");
            };
            let points: Vec<Pos2> = figure.points().collect();
            let drawn = Rect::from_points(&points).size();
            assert!((drawn - Vec2::splat(120.0)).length() < 0.1, "{name}");

            let size = WindowSize::new(400.0, 100.0).unwrap();
            let around = extent([&stored(grid)].into_iter(), size).unwrap();
            let all = Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 100.0));
            assert!(all.expand(0.01).contains_rect(around), "{name}: {around:?}");
            assert!(around.contains_rect(all.shrink(1.5)), "{name}: {around:?}");
        }
    }

    /// Run with `cargo test --release -p starvizion what_a_large_grid_costs -- --ignored --nocapture`.
    #[test]
    #[ignore = "measures how long the largest grids take to draw"]
    fn what_a_large_grid_costs() {
        let context = eframe::egui::Context::default();
        let window = Vec2::new(1920.0, 1080.0);
        for (style, turned) in [
            ("Lines", false),
            ("Dots", false),
            ("Polar", false),
            ("Dots", true),
        ] {
            let mut grid = engram("Grid", Rgba::WHITE);
            grid.set_option("GridStyle", style);
            for (name, most) in [
                ("Columns", 100.0),
                ("Rows", 100.0),
                ("Subdivisions", 20.0),
                ("Rings", 100.0),
                ("Spokes", 100.0),
            ] {
                set(&mut grid, name, most);
            }
            let mut drawn = stored(grid);
            drawn.place.rotation = if turned { 30.0 } else { 0.0 };
            let mut times: Vec<f64> = (0..20)
                .map(|_| {
                    let start = std::time::Instant::now();
                    let layer = drawn_layer(&drawn, window / 2.0).unwrap();
                    let output = context.run_ui(eframe::egui::RawInput::default(), |ui| {
                        starvizion_render::paint(ui.painter(), &layer, &|font| {
                            starvizion_render::Face::bundled(font)
                        });
                    });
                    let mesh = context.tessellate(output.shapes, output.pixels_per_point);
                    assert!(!mesh.is_empty());
                    start.elapsed().as_secs_f64() * 1000.0
                })
                .collect();
            times.sort_by(f64::total_cmp);
            println!("{style}, turned {turned}: {:.2} ms", times[10]);
        }
    }

    #[test]
    fn every_shape_alone_fits_its_card() {
        let context = eframe::egui::Context::default();
        let fonts = crate::fonts::SystemFonts::none();
        for preset in PRESETS {
            let name = preset.name();
            let engram = Engram::new(name, preset, Look::solid(Rgba::WHITE));
            let (picture, window) = of_engram(&engram);
            let image = crate::still::draw(&context, &fonts, &picture, (window, f32::INFINITY));

            let [width, height] = image.size;
            let drawn: Vec<usize> = (0..image.pixels.len())
                .filter(|&at| image.pixels[at] != Color32::TRANSPARENT)
                .collect();
            // WHY: a Text canvas has no words of its own.
            assert_eq!(drawn.is_empty(), name == "Text canvas", "{name}");
            let on_edge = |at: usize| {
                let (x, y) = (at % width, at / width);
                x == 0 || y == 0 || x == width - 1 || y == height - 1
            };
            assert!(!drawn.into_iter().any(on_edge), "{name} is cut off");
        }
    }

    #[test]
    fn a_wrapped_text_a_growing_one_and_a_very_large_shape_alone_are_not_cut_off() {
        let context = eframe::egui::Context::default();
        let fonts = crate::fonts::SystemFonts::none();
        let text = |wrap: f64, grows: TextGrowth| {
            let mut engram = engram("Text box", Rgba::WHITE);
            engram.set_number("WrapWidth", wrap);
            let text = engram.text_mut().unwrap();
            text.content = "Shields are down and the hull is at ten percent\nGet out".to_owned();
            text.grows = grows;
            engram
        };
        let mut path = engram("Path", Rgba::WHITE);
        path.set_number("P1X", LONGEST);
        path.set_number("P1Y", LONGEST);
        path.set_number("Thickness", 200.0);
        let mut cases = vec![("a far point", path)];
        for grows in [TextGrowth::Up, TextGrowth::Both, TextGrowth::Down] {
            cases.push(("a narrow text", text(80.0, grows)));
            cases.push(("one that is not wrapped", text(0.0, grows)));
        }
        for (what, engram) in cases {
            let (picture, window) = of_engram(&engram);
            let image = crate::still::draw(&context, &fonts, &picture, (window, f32::INFINITY));
            let [width, height] = image.size;
            let on_edge = |at: usize| {
                let (x, y) = (at % width, at / width);
                x == 0 || y == 0 || x == width - 1 || y == height - 1
            };
            let mut drawn = (0..image.pixels.len())
                .filter(|&at| image.pixels[at] != Color32::TRANSPARENT)
                .peekable();
            assert!(drawn.peek().is_some(), "{what} is drawn");
            assert!(!drawn.any(on_edge), "{what} is cut off");
        }
    }
}
