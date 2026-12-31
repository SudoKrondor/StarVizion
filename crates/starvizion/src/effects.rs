//! A Kinesis's effects (D69): Typewriter, Fade in and Slide in bring a drawing in, and Leave the
//! same way takes it out as it came; Wave, Shake and Scroll long lines keep it moving. They combine.
//! An effect works by its value, 0 being off, with its In Synapse switch on or off (D88).
//!
//! - A text arrives letter by letter: the Typewriter types it at its speed, Fade in fades each letter
//!   in, one after another, and Wave moves each letter up and down, each a little behind the last.
//!   A shape fades in and waves as a whole. The Typewriter does nothing to a shape. Slide in and
//!   Shake move any drawing in one piece.
//! - They play when a drawing appears, when its words change, and when Typewriter, Fade in or Slide
//!   in goes to 0 or from it. Words that carry on do not slide in again.
//! - With Leave the same way, a drawing whose Visible goes off, or a text whose words become empty,
//!   stays until its arrival has played backwards, with the words it had. Back halfway, it turns
//!   round from where it is.
//! - Only the window, which lays the words out, knows whether a line is too long and goes by; it says
//!   so through [`Player::lines_go_by`].
//! - The Typewriter's rules (D55, D56): words that only add to the old ones carry on from where they
//!   had got to, and so do words whose first lines are gone while the rest only adds, as a chat
//!   history scrolls. Other words start again. A letter not there yet keeps its place, so the words
//!   never jump.
//! - Once they have arrived nothing is drawn again, unless a Wave, a Shake or a long line moves.
//! - A Glia's pulse and flicker are played here too, as they go on by themselves ([`Dimming`], D70): they make the
//!   drawing more see-through, with its light and its shadow. A pulse starts with the drawing wholly there.
//! - In a chain of Synapses, a drawing has the effects of the Kinesis nearest the Vizlet; one it
//!   does not have goes through from the Synapse before (Alan, 2026-12-27, D88).

use std::f64::consts::TAU;

use eframe::egui::{Rect, Vec2};
use starvizion_model::{
    EngramId, FIELD_FADE_IN, FIELD_SCROLL_LONG, FIELD_SHAKE, FIELD_SLIDE_IN, FIELD_TYPEWRITER,
    FIELD_WAVE, FIELD_WAVE_SPEED, Kinesis, SlideFrom,
};
use starvizion_render::{
    Arriving, Layer, LetterWave, Letters, LineScroll, Motion, Primitive, Side, Slide,
};

use crate::vizlet_picture::Picture;

/// The effects one drawing has, with the values its Synapse drove. Each is `None` while it is off.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Effects {
    /// Letters a second.
    pub typewriter: Option<f64>,
    /// Seconds.
    pub fade_in: Option<f64>,
    pub slide_in: Option<SlideIn>,
    /// Whether it leaves as it arrived.
    pub leaves: bool,
    pub wave: Option<Wave>,
    /// How far it jumps about, in logical pixels.
    pub shake: Option<f64>,
    /// Logical pixels a second a line too long for its room goes by at.
    pub scroll: Option<f64>,
}

/// How a drawing comes in from outside the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlideIn {
    pub seconds: f64,
    pub from: SlideFrom,
}

/// How a drawing goes up and down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wave {
    /// Logical pixels either way.
    pub height: f64,
    /// Waves a second.
    pub speed: f64,
}

/// How a Glia keeps making a drawing more see-through and back.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Dimming {
    pub pulse: Option<Pulse>,
    /// How much of the drawing goes at most, at random, above 0 to 1.
    pub flicker: Option<f64>,
}

/// How a drawing goes and comes back, evenly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pulse {
    /// How much of the drawing goes at the faintest, above 0 to 1.
    pub amount: f64,
    /// Pulses a second.
    pub speed: f64,
}

impl Dimming {
    pub const NONE: Dimming = Dimming {
        pulse: None,
        flicker: None,
    };

    pub fn is_none(&self) -> bool {
        *self == Dimming::NONE
    }

    /// Whether it changes with time.
    fn keeps_moving(&self) -> bool {
        self.flicker.is_some() || self.pulse.is_some_and(|pulse| pulse.speed != 0.0)
    }

    /// How much is left of the drawing `now`, `pulsed` of the way through a pulse, both from 0 to 1.
    fn left(&self, pulsed: f64, now: f64) -> f32 {
        let pulse = self.pulse.map_or(0.0, |pulse| {
            pulse.amount * (1.0 - (pulsed * TAU).cos()) / 2.0
        });
        let flicker = self.flicker.map_or(0.0, |flicker| {
            // WHY: the mockup's, as for a Shake; all drawings that flicker do so together.
            let step = (now * FLICKERS).floor();
            flicker * ((step * 78.233).sin() * 43_758.5).abs().fract()
        });
        ((1.0 - pulse) * (1.0 - flicker)) as f32
    }
}

/// One drawing in a Vizlet's window: its Engram, and which of the drawings of that Engram it is,
/// counted from the back. It stays the same while what is in front of it or behind it comes and
/// goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Drawing {
    pub engram: EngramId,
    pub nth: usize,
}

/// A layer of a [`Picture`] with effects on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Playing {
    /// Its place in [`Picture::layers`].
    pub layer: usize,
    pub drawing: Drawing,
    pub effects: Effects,
    pub dimming: Dimming,
    /// Whether it is to be seen: its Visible is on and it has something to show. One that is not is
    /// in the picture only to leave.
    pub here: bool,
    /// What it slides in from outside of: the window, or the part of it that it is drawn in.
    pub room: Rect,
}

/// What each drawing with effects of one Vizlet has done so far. Kept by the runtime between
/// frames, and when what the Vizlet runs is rebuilt.
#[derive(Debug, Default)]
pub struct Player {
    arrivals: Vec<Arrival>,
    /// Whether the window has a line too long for its room.
    long_lines: bool,
    /// When such a line last moved on; `None` while there is none.
    scrolled_at: Option<f64>,
}

/// One drawing coming in or going out: since when, on the runtime's clock, with which words and how
/// many of them were there already.
#[derive(Debug)]
struct Arrival {
    drawing: Drawing,
    stage: Stage,
    /// When its letters, or a shape's fade, started.
    since: f64,
    /// When it started to slide in. Words that carry on start `since` again, but not this.
    slides_since: f64,
    /// When it appeared, which its Wave counts from.
    appeared: f64,
    words: String,
    kept: usize,
    ways_in: WaysIn,
    /// How far its long lines have gone by, in logical pixels.
    scrolled: f64,
    /// How far it is through a pulse, and when that was; `None` while it does not pulse.
    pulsed: Option<(f64, f64)>,
}

/// Whether a drawing is there, or on its way out.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Stage {
    /// There, or arriving.
    Here,
    /// Playing its arrival backwards, until it is gone at this time.
    Leaving {
        until: f64,
    },
    Gone,
}

/// Which of Typewriter, Fade in and Slide in are on, and the side it slides from: a change plays a
/// drawing again.
type WaysIn = (bool, bool, Option<SlideFrom>);

/// How far behind its start each next letter fades in, without a Typewriter, as a share of Fade in:
/// the last one starts at 70% of it, as in the mockup.
const STAGGER: f64 = 0.7;

/// How many times a second a Shake jumps, as in the mockup.
const SHAKES: f64 = 24.0;

/// How many times a second a Flicker changes, as in the mockup.
const FLICKERS: f64 = 14.0;

impl Effects {
    pub const NONE: Effects = Effects {
        typewriter: None,
        fade_in: None,
        slide_in: None,
        leaves: false,
        wave: None,
        shake: None,
        scroll: None,
    };

    /// The effects `kinesis` has, with the value `driven` gives one in place of the
    /// Kinesis's own number, and `driven_from` in place of its Slide from. A typewriter of 0 or less,
    /// or a Fade in or Slide in of no time, shows the drawing at once, and Scroll long lines of 0 or
    /// less wraps them. A Wave or a Shake of 0 is off, but one that is In Synapse stays, held still, so
    /// a Signal going through 0 does not start it again.
    pub fn of(
        kinesis: &Kinesis,
        driven: impl Fn(&str) -> Option<f64>,
        driven_from: Option<SlideFrom>,
    ) -> Effects {
        let value = |name: &str| {
            let own = kinesis.value(name).unwrap_or_default();
            let value = driven(name).unwrap_or(own);
            // WHY: a formula can give infinity; nothing could be drawn from it.
            value.is_finite().then_some(value)
        };
        let on = |name: &str| value(name).filter(|value| *value != 0.0 || kinesis.in_synapse(name));
        let positive = |name: &str| value(name).filter(|value| *value > 0.0);
        Effects {
            typewriter: positive(FIELD_TYPEWRITER),
            fade_in: positive(FIELD_FADE_IN),
            slide_in: positive(FIELD_SLIDE_IN).map(|seconds| SlideIn {
                seconds,
                from: driven_from.unwrap_or(kinesis.slide_from),
            }),
            leaves: kinesis.leave_same_way,
            wave: on(FIELD_WAVE).map(|height| Wave {
                height,
                speed: value(FIELD_WAVE_SPEED).unwrap_or_default(),
            }),
            shake: on(FIELD_SHAKE),
            scroll: positive(FIELD_SCROLL_LONG),
        }
    }

    /// These, which `kinesis` gives, with each one it does not have taken from `earlier`, the effects
    /// of the Synapse before. One whose In Synapse switch is on is this Synapse's, also at 0, so
    /// the earlier one does not go through (Alan, 2026-12-27, D88).
    pub fn over(self, earlier: Effects, kinesis: &Kinesis) -> Effects {
        let goes_through = |name: &str| !kinesis.in_synapse(name);
        let number = |own: Option<f64>, earlier: Option<f64>, name: &str| {
            own.or(earlier.filter(|_| goes_through(name)))
        };
        let slide_in = (earlier.slide_in).filter(|_| goes_through(FIELD_SLIDE_IN));
        let wave = earlier.wave.filter(|_| goes_through(FIELD_WAVE));
        Effects {
            typewriter: number(self.typewriter, earlier.typewriter, FIELD_TYPEWRITER),
            fade_in: number(self.fade_in, earlier.fade_in, FIELD_FADE_IN),
            slide_in: self.slide_in.or(slide_in),
            leaves: self.leaves || earlier.leaves,
            wave: self.wave.or(wave),
            shake: number(self.shake, earlier.shake, FIELD_SHAKE),
            scroll: number(self.scroll, earlier.scroll, FIELD_SCROLL_LONG),
        }
    }

    pub fn is_none(&self) -> bool {
        *self == Effects::NONE
    }

    /// Whether a Wave or a Shake keeps it moving.
    fn keeps_moving(&self) -> bool {
        let waves = (self.wave).is_some_and(|wave| wave.height != 0.0 && wave.speed != 0.0);
        waves || self.shake.is_some_and(|shake| shake != 0.0)
    }

    fn ways_in(&self) -> WaysIn {
        let from = self.slide_in.map(|slide| slide.from);
        (self.typewriter.is_some(), self.fade_in.is_some(), from)
    }

    /// How many seconds a drawing with `letters` letters, a shape having none, takes to arrive.
    fn seconds(&self, letters: usize) -> f64 {
        let typed = self.typewriter.map_or(0.0, |speed| letters as f64 / speed);
        let slid = self.slide_in.map_or(0.0, |slide| slide.seconds);
        (typed + self.fade_in.unwrap_or_default()).max(slid)
    }

    /// How far it still is from having slid in, `age` seconds after it started, in `room`.
    fn slide(&self, age: f64, room: Rect) -> Option<Slide> {
        let slide = self.slide_in.filter(|slide| age < slide.seconds)?;
        let to_go = 1.0 - (age / slide.seconds).max(0.0);
        Some(Slide {
            side: match slide.from {
                SlideFrom::Left => Side::Left,
                SlideFrom::Right => Side::Right,
                SlideFrom::Top => Side::Top,
                SlideFrom::Bottom => Side::Bottom,
            },
            // WHY: it slows down as it gets there, as in the mockup.
            away: to_go.powi(3) as f32,
            room,
        })
    }
}

impl Player {
    /// The window has, or no longer has, a line too long for its room, so Scroll long lines moves it.
    pub fn lines_go_by(&mut self, long_lines: bool) {
        self.long_lines = long_lines;
    }

    /// Sets how each layer with effects in `picture` shows at `now`, in seconds, and says whether
    /// one is still arriving, leaving or moving, so the window is drawn again next frame. Allocates
    /// only when a drawing appears, or its words grow longer than any it had.
    pub fn play(&mut self, picture: &mut Picture, now: f64) -> bool {
        let playing = &picture.effects;
        self.arrivals
            .retain(|arrival| playing.iter().any(|play| play.drawing == arrival.drawing));
        let last = self.scrolled_at.unwrap_or(now);
        self.scrolled_at = self.long_lines.then_some(now);
        // WHY: `None` while every line fits, so none moves and the next one starts from the right.
        let passed = self.long_lines.then_some(now - last);
        let mut moving = false;
        for play in &picture.effects {
            let Some(layer) = picture.layers.get_mut(play.layer) else {
                continue;
            };
            let words = match &layer.primitive {
                Primitive::Text { content, .. } => content.as_str(),
                _ => "",
            };
            let arrival = self.arrival(play, words, now);
            if arrival.stage == Stage::Gone {
                arrival.pulsed = None;
                layer.motion = Motion {
                    fade: 0.0,
                    ..Motion::NONE
                };
                continue;
            }
            moving |= show(layer, play, arrival, (now, passed));
            layer.motion.fade *= play.dimming.left(arrival.pulse(&play.dimming, now), now);
            moving |= play.dimming.keeps_moving();
        }
        moving
    }

    /// What the drawing of `play` has done so far, brought up to date.
    fn arrival(&mut self, play: &Playing, words: &str, now: f64) -> &mut Arrival {
        let drawing = play.drawing;
        let mut known = self.arrivals.iter();
        let at = match known.position(|arrival| arrival.drawing == drawing) {
            Some(at) => at,
            None => {
                self.arrivals.push(Arrival::new(play, words, now));
                self.arrivals.len() - 1
            }
        };
        let arrival = &mut self.arrivals[at];
        if play.here {
            arrival.stay(&play.effects, words, now);
        } else {
            arrival.leave(&play.effects, now);
        }
        arrival
    }
}

/// Sets how the `layer` of `play`, which is there or on its way in or out, shows at `now`. A line too
/// long for its room goes on by as many seconds as have `passed`; `None` when there is none. Returns
/// whether it is moving.
fn show(
    layer: &mut Layer,
    play: &Playing,
    arrival: &mut Arrival,
    (now, passed): (f64, Option<f64>),
) -> bool {
    let effects = &play.effects;
    let slide = effects.slide(arrival.slide_age(now), play.room);
    let leaving = arrival.stage != Stage::Here;
    let moving = effects.keeps_moving() || slide.is_some() || leaving;
    let whole = Motion {
        offset: (effects.shake).map_or(Vec2::ZERO, |far| shake(far, now, play.layer)),
        fade: 1.0,
        slide,
    };
    let Primitive::Text {
        letters, content, ..
    } = &mut layer.primitive
    else {
        let ages = (arrival.age(now), now - arrival.appeared);
        layer.motion = shape_motion(whole, effects, ages);
        return moving || layer.motion.fade < 1.0;
    };
    layer.motion = whole;
    if leaving && *content != arrival.words {
        content.clone_from(&arrival.words);
    }
    let scroll = letters.scroll.zip(effects.scroll);
    let scrolling = scroll.zip(passed);
    arrival.scrolled = scrolling.map_or(0.0, |((_, speed), passed)| {
        arrival.scrolled + speed * passed
    });
    *letters = Letters {
        scroll: scroll.map(|(lines, _)| LineScroll {
            distance: arrival.scrolled,
            ..lines
        }),
        ..arrival.letters(effects, now)
    };
    moving || scrolling.is_some() || letters.arriving.is_some()
}

impl Arrival {
    /// The drawing of `play` appearing `now`; gone if it is not to be seen.
    fn new(play: &Playing, words: &str, now: f64) -> Arrival {
        Arrival {
            drawing: play.drawing,
            stage: if play.here { Stage::Here } else { Stage::Gone },
            since: now,
            slides_since: now,
            appeared: now,
            words: words.to_owned(),
            kept: 0,
            ways_in: play.effects.ways_in(),
            scrolled: 0.0,
            pulsed: None,
        }
    }

    /// It is to be seen, with `words`: played again if it was gone, if its words changed in a way
    /// that does not carry on, or if a way in was switched; turned round if it was leaving.
    fn stay(&mut self, effects: &Effects, words: &str, now: f64) {
        let same = self.ways_in == effects.ways_in();
        if let Stage::Leaving { until } = self.stage
            && until > now
            && same
            && self.words == words
        {
            self.stage = Stage::Here;
            self.since = now - (until - now);
            self.slides_since = self.since;
            return;
        }
        if self.stage != Stage::Here || !same {
            self.play_again(effects, words, now);
            return;
        }
        if self.words == words {
            return;
        }
        // WHY: every text begins with no words at all, so new ones after none do not carry on.
        let carried = carried_over(&self.words, words).filter(|_| !self.words.is_empty());
        let Some(moved) = carried else {
            self.play_again(effects, words, now);
            return;
        };
        self.kept = self.there(effects, now).saturating_add_signed(moved);
        self.since = now;
        self.set_words(words);
    }

    /// It is not to be seen any more: it starts to leave, or is gone once it has left.
    fn leave(&mut self, effects: &Effects, now: f64) {
        match self.stage {
            Stage::Here => {
                let seconds = self.seconds_to_leave(effects, now);
                self.kept = 0;
                self.stage = Stage::Leaving {
                    until: now + seconds,
                };
                if seconds <= 0.0 {
                    self.stage = Stage::Gone;
                }
            }
            Stage::Leaving { until } if until <= now => self.stage = Stage::Gone,
            Stage::Leaving { .. } | Stage::Gone => {}
        }
    }

    /// How long its arrival takes to play backwards from where it has got to.
    fn seconds_to_leave(&self, effects: &Effects, now: f64) -> f64 {
        let all = effects.seconds(self.words.chars().count());
        // WHY: the kept letters leave with the rest, so it starts from when they would have come.
        let letters = match effects.typewriter {
            _ if self.kept == 0 => now - self.since,
            Some(speed) => now - self.since + self.kept as f64 / speed,
            None => effects.fade_in.unwrap_or_default(),
        };
        let slid =
            (effects.slide_in).map_or(0.0, |slide| (now - self.slides_since).min(slide.seconds));
        letters.max(slid).min(all)
    }

    fn play_again(&mut self, effects: &Effects, words: &str, now: f64) {
        self.stage = Stage::Here;
        (self.since, self.slides_since, self.appeared) = (now, now, now);
        self.kept = 0;
        self.scrolled = 0.0;
        self.ways_in = effects.ways_in();
        self.set_words(words);
    }

    fn set_words(&mut self, words: &str) {
        self.words.clear();
        self.words.push_str(words);
    }

    /// How far it is through a pulse `now`, 0 to 1.
    // WHY: added up from frame to frame, so a Signal can change the speed without a jump.
    fn pulse(&mut self, dimming: &Dimming, now: f64) -> f64 {
        self.pulsed = dimming.pulse.map(|pulse| {
            let (pulsed, last) = self.pulsed.unwrap_or((0.0, now));
            ((pulsed + (now - last) * pulse.speed).rem_euclid(1.0), now)
        });
        self.pulsed.map_or(0.0, |(pulsed, _)| pulsed)
    }

    /// How many seconds of its arrival have played; while it leaves, how many are left.
    fn age(&self, now: f64) -> f64 {
        match self.stage {
            Stage::Leaving { until } => until - now,
            Stage::Here | Stage::Gone => now - self.since,
        }
    }

    /// The same for its slide.
    fn slide_age(&self, now: f64) -> f64 {
        match self.stage {
            Stage::Leaving { until } => until - now,
            Stage::Here | Stage::Gone => now - self.slides_since,
        }
    }

    /// How its letters show at `now`; its long lines are not in it.
    fn letters(&self, effects: &Effects, now: f64) -> Letters {
        let age = self.age(now);
        let total = self.words.chars().count();
        let to_come = total.saturating_sub(self.kept);
        let arriving = arriving(effects, age, to_come)
            .filter(|arriving| self.kept + all_there(*arriving, to_come) < total);
        let wave = effects.wave.map(|wave| LetterWave {
            height: wave.height as f32,
            phase: phase(wave, now - self.appeared),
        });
        Letters {
            kept: self.kept,
            arriving,
            wave,
            scroll: None,
        }
    }

    /// How many of its letters are wholly there at `now`.
    fn there(&self, effects: &Effects, now: f64) -> usize {
        let age = self.age(now);
        let total = self.words.chars().count();
        let to_come = total.saturating_sub(self.kept);
        let arrived = arriving(effects, age, to_come)
            .map_or(to_come, |arriving| all_there(arriving, to_come));
        (self.kept + arrived).min(total)
    }
}

/// How `to_come` letters come in `age` seconds after they started; `None` if they are all there at
/// once.
fn arriving(effects: &Effects, age: f64, to_come: usize) -> Option<Arriving> {
    let (reached, soft) = match (effects.typewriter, effects.fade_in) {
        (None, None) => return None,
        // WHY: as the type-writer before (D55): a letter is there once its time has come.
        (Some(speed), None) => ((age * speed).floor(), 0.0),
        // WHY: as in the mockup, letter n is typed at (n + 1) / speed and fades in from then.
        (Some(speed), Some(fade)) => (age * speed - 1.0, fade * speed),
        (None, Some(fade)) => {
            let letters = to_come.max(1) as f64;
            let each = STAGGER * fade / letters;
            (age / each, (1.0 - STAGGER) * fade / each)
        }
    };
    Some(Arriving {
        reached: reached as f32,
        soft: soft as f32,
    })
}

/// How many of `to_come` letters are wholly there.
fn all_there(arriving: Arriving, to_come: usize) -> usize {
    let Arriving { reached, soft } = arriving;
    let last = if soft <= 0.0 {
        reached.ceil()
    } else {
        (reached - soft).floor() + 1.0
    };
    // WHY: casting a negative or NaN float to usize gives 0, and one too large usize::MAX, which
    // `min` then cuts to the number of letters.
    (last.max(0.0) as usize).min(to_come)
}

/// How a shape that is not a text shows: `whole` with the Fade in it has had for `age` seconds, and
/// the Wave it has had since it `appeared`, in seconds.
fn shape_motion(whole: Motion, effects: &Effects, (age, appeared): (f64, f64)) -> Motion {
    let fade = effects
        .fade_in
        .map_or(1.0, |seconds| (age / seconds).clamp(0.0, 1.0));
    let drop = effects.wave.map_or(0.0, |wave| {
        f64::from(phase(wave, appeared).sin()) * wave.height
    });
    Motion {
        offset: whole.offset + Vec2::new(0.0, drop as f32),
        fade: fade as f32,
        ..whole
    }
}

/// Where a Shake of `far` logical pixels has the drawing at `now`. Each `layer` jumps its own way,
/// [`SHAKES`] times a second.
fn shake(far: f64, now: f64, layer: usize) -> Vec2 {
    let step = (now * SHAKES).floor();
    // WHY: the mockup's: the far digits of a sine, which look like chance and need no memory.
    let jump = |salt: f64| {
        let digits = ((step * salt + layer as f64).sin() * 43_758.5)
            .abs()
            .fract();
        ((digits * 2.0 - 1.0) * far) as f32
    };
    Vec2::new(jump(12.9), jump(78.2))
}

/// Where in its wave a drawing is `age` seconds after it appeared, in radians.
fn phase(wave: Wave, age: f64) -> f32 {
    // WHY: within one wave, so the angle keeps its precision however long the drawing is up.
    ((age * wave.speed).rem_euclid(1.0) * TAU) as f32
}

/// Whether `new` keeps what `old` had: `new` starts with `old`, or with what is left of it once
/// whole lines are taken off its front, or has the last line of `old` further on ([`past_last_line`]). Gives how
/// many letters what is kept moved: fewer than none where some were taken off before it.
fn carried_over(old: &str, new: &str) -> Option<isize> {
    if new.starts_with(old) {
        return Some(0);
    }
    let breaks = old
        .char_indices()
        .filter(|&(_, character)| character == '\n');
    let mut dropped = 0;
    let mut from = 0;
    for (at, _) in breaks {
        dropped += letters_in(&old[from..=at]);
        from = at + 1;
        if new.starts_with(&old[from..]) {
            return Some(-dropped);
        }
    }
    past_last_line(old, new)
}

fn letters_in(text: &str) -> isize {
    isize::try_from(text.chars().count()).unwrap_or(isize::MAX)
}

/// Whether at least half of the shorter of two lines is the same in both, counted from their ends.
fn share_an_ending(one: &str, other: &str) -> bool {
    let pairs = one.chars().rev().zip(other.chars().rev());
    let same = pairs.take_while(|(one, other)| one == other).count();
    let shorter = one.chars().count().min(other.chars().count());
    shorter > 0 && same * 2 >= shorter
}

/// How many letters the end of `old` moved, if its last line is in `new`: what comes after that line is new, and
/// what stands before it is there already, also where it is not what it was, such as the author of the latest
/// message in front of a chat's history (D110). Where `new` has the line more than once, it is the one with
/// the most lines before it as they were. In the first line of `new` its beginning may have changed.
fn past_last_line(old: &str, new: &str) -> Option<isize> {
    let lines: Vec<&str> = old.split('\n').collect();
    // WHY: an empty line says nothing about which text this is.
    if lines.last()?.trim().is_empty() {
        return None;
    }
    let now: Vec<&str> = new.split('\n').collect();
    let mut best = None;
    let mut most = 0;
    for at in 0..now.len() {
        let pairs = now[..=at].iter().rev().zip(lines.iter().rev());
        let same = pairs.take_while(|(new, old)| new == old).count();
        if same > most {
            (best, most) = (Some(at), same);
        }
    }
    // WHY: the author before a chat's history is on the line of its first message, so with the second message
    // there is no line yet that stayed as it was.
    let in_first =
        || (now.len() > 1 && share_an_ending(lines[lines.len() - 1], now[0])).then_some(0);
    let up_to = now[..=best.or_else(in_first)?].join("\n");
    Some(letters_in(&up_to) - letters_in(old))
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Align2, Color32, Pos2};
    use starvizion_model::KINESIS_PROPERTIES;
    use starvizion_render::{Layer, Paint, TextFont};

    use super::*;

    fn drawing() -> Drawing {
        Drawing {
            engram: EngramId::generate(),
            nth: 0,
        }
    }

    fn typing(speed: f64) -> Effects {
        Effects {
            typewriter: Some(speed),
            ..Effects::NONE
        }
    }

    fn picture(words: &str, drawing: Drawing, effects: Effects) -> Picture {
        let text = Primitive::Text {
            anchor: Pos2::ZERO,
            alignment: Align2::CENTER_CENTER,
            content: words.to_owned(),
            size: 16.0,
            font: TextFont::default(),
            letters: Letters::default(),
            wrap: f32::INFINITY,
            stacked: false,
        };
        let dot = Primitive::Ellipse {
            center: Pos2::ZERO,
            radius: Vec2::splat(5.0),
        };
        let primitive = if words.is_empty() { dot } else { text };
        Picture {
            layers: vec![Layer {
                primitive,
                paint: Paint::Solid(Color32::WHITE),
                filled: true,
                outline: None,
                opacity: 1.0,
                transform: None,
                shadow: None,
                motion: Motion::NONE,
                cut: None,
            }],
            background: Color32::TRANSPARENT,
            effects: vec![Playing {
                layer: 0,
                drawing,
                effects,
                dimming: Dimming::NONE,
                here: true,
                room: Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 200.0)),
            }],
            soft: Vec::new(),
        }
    }

    /// Plays one frame of `words` at `now`, as the runtime does, and gives the letters and whether
    /// it is still moving.
    fn frame(
        player: &mut Player,
        (words, drawing, effects): (&str, Drawing, Effects),
        now: f64,
    ) -> (Letters, bool) {
        let mut picture = picture(words, drawing, effects);
        let moving = player.play(&mut picture, now);
        match &picture.layers[0].primitive {
            Primitive::Text { letters, .. } => (*letters, moving),
            other => panic!("not text: {other:?}"),
        }
    }

    /// How many letters show at once, for a Typewriter alone: `None` when all of them do.
    fn typed(letters: Letters) -> Option<usize> {
        let arriving = letters.arriving?;
        Some(letters.kept + all_there(arriving, usize::MAX))
    }

    #[test]
    fn new_words_appear_at_the_speed_and_then_stop_moving() {
        let mut player = Player::default();
        let one = drawing();
        let mut words = |now| frame(&mut player, ("o7 Cmdr", one, typing(20.0)), now);
        let shown = |(letters, moving)| (typed(letters), moving);
        assert_eq!(shown(words(10.0)), (Some(0), true));
        assert_eq!(shown(words(10.125)), (Some(2), true));
        assert_eq!(shown(words(10.3125)), (Some(6), true));
        assert_eq!(shown(words(10.5)), (None, false));
    }

    #[test]
    fn other_words_start_again_and_added_words_carry_on() {
        let mut player = Player::default();
        let one = drawing();
        let mut words = |text, now| typed(frame(&mut player, (text, one, typing(4.0)), now).0);
        words("o7", 0.0);
        assert_eq!(words("o7", 5.0), None);
        assert_eq!(
            words("o7 Commander", 5.0),
            Some(2),
            "the two already typed stay"
        );
        assert_eq!(words("o7 Commander", 5.5), Some(4));
        assert_eq!(words("Hello", 5.5), Some(0), "different words start again");
    }

    #[test]
    fn a_scrolling_history_keeps_the_lines_left_and_types_only_the_new_one() {
        let mut player = Player::default();
        let one = drawing();
        let mut words = |text, now| typed(frame(&mut player, (text, one, typing(4.0)), now).0);
        words("A: hi\nB: o7", 0.0);
        assert_eq!(words("A: hi\nB: o7", 5.0), None);
        // "A: hi\n" (6 letters) scrolls away and "C: gg" comes in below "B: o7".
        assert_eq!(words("B: o7\nC: gg", 5.0), Some(5), "\"B: o7\" stays typed");
        assert_eq!(words("B: o7\nC: gg", 5.5), Some(7));
        assert_eq!(
            words("Z: new\nY: lines", 5.5),
            Some(0),
            "lines that are not the old ones start again"
        );
    }

    #[test]
    fn what_carries_over_is_the_old_words_or_their_last_lines() {
        assert_eq!(carried_over("o7", "o7 Cmdr"), Some(0));
        assert_eq!(carried_over("a\nb\nc", "b\nc\nd"), Some(-2));
        assert_eq!(carried_over("a\nb\nc", "c\nd\ne"), Some(-4));
        assert_eq!(carried_over("é\nb", "b\nc"), Some(-2), "counted in letters");
        assert_eq!(carried_over("a\nb", "x\ny"), None);
    }

    #[test]
    fn what_carries_over_is_also_what_comes_before_the_last_line() {
        assert_eq!(carried_over("a1\nb", "xyz1\nb\nc"), Some(2));
        assert_eq!(carried_over("a1\nb\nc", "xb\nc\nd"), Some(-2), "scrolled");
        assert_eq!(
            carried_over("a\nb", "x\nb"),
            Some(0),
            "nothing new after it"
        );
        assert_eq!(
            carried_over("a1\nlol\nlol", "b1\nlol\nlol\nlol"),
            Some(0),
            "the third one is new"
        );
        assert_eq!(carried_over("7", "8"), None, "one line that changes");
        assert_eq!(
            carried_over("Al Al: hi", "Cato Al: hi\nCato: gg"),
            Some(2),
            "the second message of a chat, its author first"
        );
        assert_eq!(
            carried_over("Bo Al: hi\nBo: o7", "Cato Bo: o7\nCato: gg"),
            Some(-5),
            "a history of two lines"
        );
        assert_eq!(carried_over("Al Al: hi", "Cato Cato: gg"), None);
        assert_eq!(carried_over("Hello", "Bye now\nCmdr"), None);
        assert_eq!(past_last_line("a\n", "b\n"), None, "an empty last line");
        assert_eq!(carried_over("a\nb\n1", "a\nb\nc\n2"), None, "text after it");
    }

    #[test]
    fn a_history_with_the_latest_author_before_it_types_only_its_new_line() {
        let mut player = Player::default();
        let one = drawing();
        let mut words = |text, now| typed(frame(&mut player, (text, one, typing(4.0)), now).0);
        words("Bo Al: hi\nBo: o7", 0.0);
        assert_eq!(words("Bo Al: hi\nBo: o7", 9.0), None);
        // "Cato Al: hi\nBo: o7" is 18 letters, and "\nCato: gg" comes after it.
        assert_eq!(words("Cato Al: hi\nBo: o7\nCato: gg", 9.0), Some(18));
        assert_eq!(words("Cato Al: hi\nBo: o7\nCato: gg", 9.5), Some(20));
    }

    #[test]
    fn a_speed_or_a_fade_of_0_or_less_shows_everything_at_once() {
        let kinesis = Kinesis::new("Move");
        for value in [0.0, -5.0] {
            let ways_in = |name: &str| {
                [FIELD_TYPEWRITER, FIELD_FADE_IN]
                    .contains(&name)
                    .then_some(value)
            };
            let effects = Effects::of(&kinesis, ways_in, None);
            assert_eq!((effects.typewriter, effects.fade_in), (None, None));
            let mut player = Player::default();
            let (letters, moving) = frame(&mut player, ("o7", drawing(), effects), 0.0);
            assert_eq!((letters.arriving, moving), (None, false));
        }
    }

    #[test]
    fn letters_are_counted_not_bytes() {
        let mut player = Player::default();
        let one = drawing();
        frame(&mut player, ("ééé", one, typing(4.0)), 0.0);
        let (letters, moving) = frame(&mut player, ("ééé", one, typing(4.0)), 0.5);
        assert_eq!((typed(letters), moving), (Some(2), true));
    }

    #[test]
    fn an_effect_plays_by_its_value_with_no_switch_on_and_a_synapse_may_drive_it() {
        let mut kinesis = Kinesis::new("Move");
        let own = |kinesis: &Kinesis| Effects::of(kinesis, |_| None, None);
        assert!(own(&kinesis).is_none(), "a new one has none");
        kinesis.wave = 4.0;
        let wave = |height| Effects {
            wave: Some(Wave { height, speed: 1.0 }),
            ..Effects::NONE
        };
        assert_eq!(own(&kinesis), wave(4.0));
        let driven = |name: &str| (name == FIELD_WAVE).then_some(9.0);
        assert_eq!(Effects::of(&kinesis, driven, None), wave(9.0));
        let infinite = Effects::of(&kinesis, |_| Some(f64::INFINITY), None);
        assert_eq!(infinite.wave, None);
    }

    /// Plays one frame of a dot with `dimming` and `effects` at `now`, and gives how much of it is there and
    /// whether it is still moving.
    fn dimmed(
        player: &mut Player,
        (drawing, effects, dimming): (Drawing, Effects, Dimming),
        now: f64,
    ) -> (f32, bool) {
        let mut picture = picture("", drawing, effects);
        picture.effects[0].dimming = dimming;
        let moving = player.play(&mut picture, now);
        (picture.layers[0].motion.fade, moving)
    }

    fn pulse(amount: f64, speed: f64) -> Dimming {
        Dimming {
            pulse: Some(Pulse { amount, speed }),
            flicker: None,
        }
    }

    fn close(shown: f32, expected: f32) -> bool {
        (shown - expected).abs() < 0.001
    }

    #[test]
    fn a_pulse_starts_solid_goes_down_by_its_amount_and_comes_back_for_good() {
        let mut player = Player::default();
        let one = drawing();
        for (now, expected) in [(10.0, 1.0), (10.5, 0.7), (11.0, 0.4), (12.0, 1.0)] {
            let (shown, moving) = dimmed(&mut player, (one, Effects::NONE, pulse(0.6, 0.5)), now);
            assert!(close(shown, expected), "{shown} at {now}");
            assert!(moving);
        }
    }

    #[test]
    fn a_pulse_whose_speed_changes_goes_on_from_where_it_was() {
        let mut player = Player::default();
        let one = drawing();
        let mut at = |speed, now| dimmed(&mut player, (one, Effects::NONE, pulse(1.0, speed)), now);
        at(1.0, 0.0);
        assert!(close(at(1.0, 0.25).0, 0.5));
        assert!(close(at(4.0, 0.2501).0, 0.499), "no jump");
        assert!(
            close(at(4.0, 0.3126).0, 0.0),
            "four times as fast from there"
        );
        let (held, moving) = at(0.0, 5.0);
        assert!(close(held, 0.0) && !moving, "at 0 it stays as it is");
    }

    #[test]
    fn a_flicker_changes_14_times_a_second_never_by_more_than_its_amount() {
        let mut player = Player::default();
        let one = drawing();
        let half = Dimming {
            pulse: None,
            flicker: Some(0.5),
        };
        let mut seen = Vec::new();
        for frame in 0..140 {
            // The middle of a tenth of a step.
            let now = (f64::from(frame) + 0.5) / 140.0;
            let (shown, moving) = dimmed(&mut player, (one, Effects::NONE, half), now);
            assert!((0.5..=1.0).contains(&shown) && moving, "{shown}");
            seen.push(shown);
        }
        seen.dedup();
        assert_eq!(seen.len(), 14);
    }

    #[test]
    fn a_pulse_goes_with_a_fade_in_and_nothing_moves_without_either() {
        let mut player = Player::default();
        let one = drawing();
        let fading = Effects {
            fade_in: Some(1.0),
            ..Effects::NONE
        };
        dimmed(&mut player, (one, fading, pulse(1.0, 0.5)), 0.0);
        let faded = dimmed(&mut Player::default(), (one, fading, Dimming::NONE), 0.0).0;
        assert!(close(faded, 0.0));
        let mut alone = Player::default();
        dimmed(&mut alone, (one, fading, Dimming::NONE), 0.0);
        let half_in = dimmed(&mut alone, (one, fading, Dimming::NONE), 0.5).0;
        let (both, _) = dimmed(&mut player, (one, fading, pulse(1.0, 0.5)), 0.5);
        assert!(close(both, half_in / 2.0), "{both} of {half_in}");
        let (shown, moving) = dimmed(&mut player, (one, fading, Dimming::NONE), 5.0);
        assert!(close(shown, 1.0) && !moving);
    }

    #[test]
    fn a_later_kinesis_has_the_say_and_what_it_does_not_have_goes_through() {
        let later = Effects {
            fade_in: Some(1.0),
            ..typing(10.0)
        };
        let wave = Some(Wave {
            height: 2.0,
            speed: 1.0,
        });
        let earlier = Effects {
            fade_in: Some(3.0),
            wave,
            ..Effects::NONE
        };
        let both = later.over(earlier, &Kinesis::new("Later"));
        assert_eq!((both.typewriter, both.fade_in), (Some(10.0), Some(1.0)));
        assert_eq!(both.wave, wave);
    }

    #[test]
    fn an_effect_in_the_later_synapse_is_its_own_also_at_0() {
        let mut earlier = Kinesis::new("Earlier");
        for name in KINESIS_PROPERTIES {
            if let Some(value) = earlier.value_mut(name) {
                *value = 5.0;
            }
        }
        let own = |kinesis: &Kinesis| Effects::of(kinesis, |_| None, None);
        let mut later = Kinesis::new("Later");
        let through = own(&later).over(own(&earlier), &later);
        assert_eq!(through, own(&earlier));

        for name in KINESIS_PROPERTIES {
            later.set_in_synapse(name, true);
        }
        let held = own(&later).over(own(&earlier), &later);
        assert_eq!((held.typewriter, held.fade_in), (None, None));
        assert_eq!((held.slide_in, held.scroll), (None, None));
        assert_eq!(held.wave.map(|wave| wave.height), Some(0.0));
        assert_eq!(held.shake, Some(0.0));
        assert!(!held.keeps_moving());
    }

    #[test]
    fn all_three_run_together_and_only_the_wave_goes_on() {
        let effects = Effects {
            typewriter: Some(10.0),
            fade_in: Some(0.5),
            wave: Some(Wave {
                height: 4.0,
                speed: 1.0,
            }),
            ..Effects::NONE
        };
        let mut player = Player::default();
        let one = drawing();
        let (letters, _) = frame(&mut player, ("Hi Cmdr", one, effects), 0.0);
        assert!(letters.alpha(0) == 0.0 && letters.wave.is_some());
        let (letters, moving) = frame(&mut player, ("Hi Cmdr", one, effects), 0.35);
        let half_in = letters.alpha(2);
        assert!(letters.alpha(0) > half_in && half_in > 0.0 && letters.alpha(5) == 0.0);
        assert!(moving);
        let (letters, moving) = frame(&mut player, ("Hi Cmdr", one, effects), 2.0);
        assert_eq!(letters.arriving, None, "all there");
        assert!(moving, "the wave goes on");
        let still = Effects {
            wave: None,
            ..effects
        };
        let (_, moving) = frame(&mut player, ("Hi Cmdr", one, still), 2.1);
        assert!(!moving, "nothing keeps drawing once it has arrived");
    }

    #[test]
    fn fade_in_alone_brings_the_letters_in_one_after_another_in_its_time() {
        let fading = Effects {
            fade_in: Some(1.0),
            ..Effects::NONE
        };
        let mut player = Player::default();
        let one = drawing();
        let (letters, _) = frame(&mut player, ("abcd", one, fading), 0.0);
        assert_eq!(letters.alpha(0), 0.0);
        let (letters, moving) = frame(&mut player, ("abcd", one, fading), 0.5);
        assert!(letters.alpha(0) > letters.alpha(3) && moving);
        let (letters, moving) = frame(&mut player, ("abcd", one, fading), 1.0);
        assert_eq!(
            (letters.arriving, moving),
            (None, false),
            "in after its seconds"
        );
    }

    #[test]
    fn they_replay_when_the_words_change_or_an_effect_is_switched() {
        let mut player = Player::default();
        let one = drawing();
        let fading = Effects {
            fade_in: Some(1.0),
            ..Effects::NONE
        };
        frame(&mut player, ("o7", one, fading), 0.0);
        assert!(!frame(&mut player, ("o7", one, fading), 5.0).1);
        assert!(frame(&mut player, ("gg", one, fading), 5.0).1, "new words");
        assert!(!frame(&mut player, ("gg", one, fading), 7.0).1);
        let (letters, moving) = frame(&mut player, ("gg", one, typing(4.0)), 7.0);
        assert!(
            moving && letters.alpha(0) == 0.0,
            "switched to the typewriter"
        );
    }

    #[test]
    fn a_shape_fades_in_and_waves_as_a_whole() {
        let effects = Effects {
            fade_in: Some(2.0),
            wave: Some(Wave {
                height: 5.0,
                speed: 0.25,
            }),
            ..typing(10.0)
        };
        let mut player = Player::default();
        let one = drawing();
        let mut dot = picture("", one, effects);
        player.play(&mut dot, 3.0);
        assert!(player.play(&mut dot, 4.0));
        let motion = dot.layers[0].motion;
        assert_eq!(motion.fade, 0.5);
        assert!((motion.offset.y - 5.0).abs() < 1e-4, "a quarter wave down");

        let still = Effects {
            wave: Some(Wave {
                height: 0.0,
                speed: 0.25,
            }),
            ..Effects::NONE
        };
        let mut dot = picture("", drawing(), still);
        assert!(!player.play(&mut dot, 10.0), "a Wave of 0 does not redraw");
        assert_eq!(dot.layers[0].motion, Motion::NONE);
    }

    #[test]
    fn a_layer_without_effects_is_left_alone() {
        let mut player = Player::default();
        let mut still = picture("o7", drawing(), typing(10.0));
        still.effects.clear();
        assert!(!player.play(&mut still, 0.0));
        let Primitive::Text { letters, .. } = &still.layers[0].primitive else {
            panic!("not text");
        };
        assert_eq!(*letters, Letters::default());
    }

    fn sliding(seconds: f64) -> Effects {
        Effects {
            slide_in: Some(SlideIn {
                seconds,
                from: SlideFrom::Right,
            }),
            ..Effects::NONE
        }
    }

    fn leaving(effects: Effects) -> Effects {
        Effects {
            leaves: true,
            ..effects
        }
    }

    /// Plays one frame of a drawing at `now` that is `here` or not, and gives its layer and whether
    /// it is still moving. No words are a shape, unless it is a text that is to leave.
    fn seen(
        player: &mut Player,
        (words, drawing, effects): (&str, Drawing, Effects),
        here: bool,
        now: f64,
    ) -> (Layer, bool) {
        let mut picture = picture(words, drawing, effects);
        picture.effects[0].here = here;
        let moving = player.play(&mut picture, now);
        (picture.layers.remove(0), moving)
    }

    fn away(layer: &Layer) -> Option<f32> {
        layer.motion.slide.map(|slide| slide.away)
    }

    #[test]
    fn a_shape_and_a_text_slide_in_from_their_side_and_then_stop() {
        for words in ["", "o7 Cmdr"] {
            let mut player = Player::default();
            let one = drawing();
            let mut at = |now| seen(&mut player, (words, one, sliding(2.0)), true, now);
            let (start, moving) = at(5.0);
            let slide = start.motion.slide.unwrap();
            assert_eq!((slide.side, slide.away, moving), (Side::Right, 1.0, true));
            assert_eq!(slide.room.size(), Vec2::new(300.0, 200.0));
            let (halfway, _) = at(6.0);
            assert_eq!(away(&halfway), Some(0.125), "it slows down");
            let (there, moving) = at(7.0);
            assert_eq!((there.motion, moving), (Motion::NONE, false));
        }
    }

    #[test]
    fn new_words_slide_in_again_but_words_that_carry_on_do_not() {
        let mut player = Player::default();
        let one = drawing();
        let mut at = |words, now| seen(&mut player, (words, one, sliding(1.0)), true, now).0;
        at("o7", 0.0);
        assert_eq!(away(&at("o7", 3.0)), None);
        assert_eq!(away(&at("o7 Cmdr", 3.0)), None, "they carry on");
        assert_eq!(away(&at("Hello", 4.0)), Some(1.0));
    }

    #[test]
    fn a_shape_leaves_as_it_came_and_is_gone_only_when_it_has() {
        let effects = leaving(Effects {
            fade_in: Some(1.0),
            ..sliding(2.0)
        });
        let mut player = Player::default();
        let one = drawing();
        let mut at = |here, now| seen(&mut player, ("", one, effects), here, now);
        at(true, 0.0);
        assert!(!at(true, 10.0).1, "there, and at rest");

        let (start, moving) = at(false, 10.0);
        assert_eq!((start.motion, moving), (Motion::NONE, true), "still there");
        let (halfway, moving) = at(false, 11.0);
        assert_eq!((away(&halfway), moving), (Some(0.125), true));
        assert_eq!(
            halfway.motion.fade, 1.0,
            "its fade came first, so it is last"
        );
        let (late, _) = at(false, 11.5);
        assert_eq!(late.motion.fade, 0.5);
        let (gone, moving) = at(false, 12.0);
        assert_eq!((gone.motion.fade, moving), (0.0, false));
        assert!(!at(false, 20.0).1, "nothing is drawn again");

        let (back, moving) = at(true, 21.0);
        assert_eq!((away(&back), moving), (Some(1.0), true), "it arrives again");
    }

    #[test]
    fn a_text_untypes_the_words_it_had_when_they_become_empty() {
        let effects = leaving(typing(4.0));
        let mut player = Player::default();
        let one = drawing();
        seen(&mut player, ("o7 Cmdr", one, effects), true, 0.0);
        seen(&mut player, ("o7 Cmdr", one, effects), true, 5.0);
        // The words the picture has now stand in for the empty ones: they are not to be drawn.
        let mut at = |now| {
            let (layer, moving) = seen(&mut player, ("-", one, effects), false, now);
            let Primitive::Text {
                content, letters, ..
            } = layer.primitive
            else {
                panic!("not text");
            };
            (content, typed(letters), layer.motion.fade, moving)
        };
        assert_eq!(at(5.0).0, "o7 Cmdr");
        let (content, letters, _, moving) = at(6.0);
        assert_eq!(
            (content.as_str(), letters, moving),
            ("o7 Cmdr", Some(3), true)
        );
        let (_, _, fade, moving) = at(6.75);
        assert_eq!((fade, moving), (0.0, false));
    }

    #[test]
    fn a_drawing_back_halfway_turns_round_from_where_it_is() {
        let effects = leaving(sliding(2.0));
        let mut player = Player::default();
        let one = drawing();
        let mut at = |here, now| away(&seen(&mut player, ("o7", one, effects), here, now).0);
        at(true, 0.0);
        assert_eq!(at(true, 1.0), Some(0.125));
        assert_eq!(at(false, 1.0), Some(0.125), "it leaves from halfway in");
        let nearly_out = at(false, 1.5);
        assert!(nearly_out > Some(0.125));
        assert_eq!(at(true, 1.5), nearly_out, "and comes back from there");
        assert_eq!(at(true, 2.0), Some(0.125));
        assert_eq!(at(true, 3.0), None);
    }

    #[test]
    fn a_drawing_never_seen_and_one_without_a_way_in_do_not_linger() {
        let mut player = Player::default();
        let (never, moving) = seen(
            &mut player,
            ("", drawing(), leaving(sliding(1.0))),
            false,
            0.0,
        );
        assert_eq!((never.motion.fade, moving), (0.0, false));

        let one = drawing();
        let plain = leaving(Effects::NONE);
        seen(&mut player, ("", one, plain), true, 0.0);
        let (gone, moving) = seen(&mut player, ("", one, plain), false, 1.0);
        assert_eq!((gone.motion.fade, moving), (0.0, false));
    }

    #[test]
    fn a_shake_jumps_24_times_a_second_no_further_than_it_says_and_0_holds_still() {
        let shaking = |far| Effects {
            shake: Some(far),
            ..Effects::NONE
        };
        for words in ["", "o7"] {
            let mut player = Player::default();
            let one = drawing();
            let mut at = |now| seen(&mut player, (words, one, shaking(3.0)), true, now);
            let mut places = Vec::new();
            for step in 0..24 {
                let (layer, moving) = at((f64::from(step) + 0.25) / 24.0);
                let offset = layer.motion.offset;
                assert!(moving && offset.abs().max_elem() <= 3.0, "{offset:?}");
                let (same, _) = at((f64::from(step) + 0.75) / 24.0);
                assert_eq!(same.motion.offset, offset, "still between jumps");
                assert!(!places.contains(&offset), "a new place each time");
                places.push(offset);
            }
            let (still, moving) = seen(&mut player, (words, one, shaking(0.0)), true, 2.0);
            assert_eq!((still.motion.offset, moving), (Vec2::ZERO, false));
        }
        assert_ne!(shake(3.0, 1.0, 0), shake(3.0, 1.0, 1), "each its own way");
    }

    #[test]
    fn long_lines_go_by_at_the_speed_only_while_the_window_has_one() {
        let effects = Effects {
            scroll: Some(60.0),
            ..Effects::NONE
        };
        let mut text = picture("A long line", drawing(), effects);
        let Primitive::Text { letters, .. } = &mut text.layers[0].primitive else {
            panic!("not text");
        };
        letters.scroll = Some(LineScroll {
            left: 0.0,
            right: 300.0,
            distance: 0.0,
        });
        let mut player = Player::default();
        let mut at = |long_lines, now| {
            player.lines_go_by(long_lines);
            let moving = player.play(&mut text, now);
            let Primitive::Text { letters, .. } = &text.layers[0].primitive else {
                panic!("not text");
            };
            (letters.scroll.unwrap().distance, moving)
        };
        assert_eq!(at(false, 0.0), (0.0, false), "nothing moves while they fit");
        assert_eq!(at(true, 5.0), (0.0, true), "it starts outside");
        assert_eq!(at(true, 5.5), (30.0, true));
        assert_eq!(at(false, 6.0), (0.0, false));
    }

    #[test]
    fn the_later_slide_is_taken_with_its_side_and_either_may_make_it_leave() {
        let mut earlier = Kinesis::new("Earlier");
        (earlier.slide_in, earlier.shake) = (9.0, 2.0);
        earlier.leave_same_way = true;
        let mut later = Kinesis::new("Later");
        (later.slide_in, later.slide_from) = (0.5, SlideFrom::Top);
        let own = |kinesis: &Kinesis, from| Effects::of(kinesis, |_| None, from);
        let both = own(&later, None).over(own(&earlier, None), &later);
        let slide = SlideIn {
            seconds: 0.5,
            from: SlideFrom::Top,
        };
        assert_eq!(both.slide_in, Some(slide));
        assert!(both.leaves);
        assert_eq!(both.shake, Some(2.0));
        let driven = own(&later, Some(SlideFrom::Bottom)).slide_in.unwrap();
        assert_eq!(driven.from, SlideFrom::Bottom);
    }
}
