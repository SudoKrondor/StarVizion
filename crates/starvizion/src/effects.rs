//! A Kinesis's effects (D69): Typewriter and Fade in bring a drawing in, Wave keeps it moving. They
//! combine, and an effect's In Synapse switch is what turns it on.
//!
//! - A text arrives letter by letter: the Typewriter types it at its speed, Fade in fades each letter
//!   in, one after another, and Wave moves each letter up and down, each a little behind the last.
//!   A shape fades in and waves as a whole. The Typewriter does nothing to a shape.
//! - They play when a drawing appears, when its words change, and when Typewriter or Fade in is
//!   switched on or off.
//! - The Typewriter's rules (D55, D56): words that only add to the old ones carry on from where they
//!   had got to, and so do words whose first lines are gone while the rest only adds, as a chat
//!   history scrolls. Other words start again. A letter not there yet keeps its place, so the words
//!   never jump.
//! - Once they have arrived nothing is drawn again, unless a Wave moves.
//! - In a chain of Synapses, a drawing has the effects of its own Synapse's Kinesis; a later one adds
//!   those that one does not have on (ours, 2026-12-26).

use eframe::egui::Vec2;
use starvizion_model::{
    EngramId, FIELD_FADE_IN, FIELD_TYPEWRITER, FIELD_WAVE, FIELD_WAVE_SPEED, Kinesis,
};
use starvizion_render::{Arriving, LetterWave, Letters, Motion, Primitive};

use crate::vizlet_picture::Picture;

/// The effects one drawing has, with the values its Synapse drove. Each is `None` while it is off.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Effects {
    /// Letters a second.
    pub typewriter: Option<f64>,
    /// Seconds.
    pub fade_in: Option<f64>,
    pub wave: Option<Wave>,
}

/// How a drawing goes up and down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wave {
    /// Logical pixels either way.
    pub height: f64,
    /// Waves a second.
    pub speed: f64,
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
}

/// What each drawing with effects of one Vizlet has done so far. Kept by the runtime between
/// frames, and when what the Vizlet runs is rebuilt.
#[derive(Debug, Default)]
pub struct Player {
    arrivals: Vec<Arrival>,
}

/// One drawing coming in: since when, on the runtime's clock, with which words and how many of
/// them were there already.
#[derive(Debug)]
struct Arrival {
    drawing: Drawing,
    since: f64,
    words: String,
    kept: usize,
    /// Whether Typewriter and Fade in were on: switching either plays it again.
    arriving: (bool, bool),
}

/// How far behind its start each next letter fades in, without a Typewriter, as a share of Fade in:
/// the last one starts at 70% of it, as in the mockup.
const STAGGER: f64 = 0.7;

impl Effects {
    pub const NONE: Effects = Effects {
        typewriter: None,
        fade_in: None,
        wave: None,
    };

    /// The effects `kinesis` has switched on, with the value `driven` gives one in place of the
    /// Kinesis's own number. A typewriter of 0 or less, or a Fade in of no time, shows the drawing at
    /// once, as if it were off.
    pub fn of(kinesis: &Kinesis, driven: impl Fn(&str) -> Option<f64>) -> Effects {
        let value = |name: &str| {
            let own = kinesis.value(name).unwrap_or_default();
            let value = driven(name).unwrap_or(own);
            // WHY: a formula can give infinity; nothing could be drawn from it.
            value.is_finite().then_some(value)
        };
        let on = |name: &str| kinesis.in_synapse(name).then(|| value(name)).flatten();
        let positive = |name: &str| on(name).filter(|value| *value > 0.0);
        Effects {
            typewriter: positive(FIELD_TYPEWRITER),
            fade_in: positive(FIELD_FADE_IN),
            wave: on(FIELD_WAVE).map(|height| Wave {
                height,
                speed: value(FIELD_WAVE_SPEED).unwrap_or_default(),
            }),
        }
    }

    /// These, with each one that is off taken from `later`, the effects of a later Synapse's Kinesis.
    pub fn or(self, later: Effects) -> Effects {
        Effects {
            typewriter: self.typewriter.or(later.typewriter),
            fade_in: self.fade_in.or(later.fade_in),
            wave: self.wave.or(later.wave),
        }
    }

    pub fn is_none(&self) -> bool {
        *self == Effects::NONE
    }

    /// Whether a Wave keeps it moving.
    fn waves(&self) -> bool {
        self.wave
            .is_some_and(|wave| wave.height != 0.0 && wave.speed != 0.0)
    }
}

impl Player {
    /// Sets how each layer with effects in `picture` shows at `now`, in seconds, and says whether
    /// one is still arriving or moving, so the window is drawn again next frame. Allocates only
    /// when a drawing appears, or its words grow longer than any it had.
    pub fn play(&mut self, picture: &mut Picture, now: f64) -> bool {
        let playing = &picture.effects;
        self.arrivals
            .retain(|arrival| playing.iter().any(|play| play.drawing == arrival.drawing));
        let mut moving = false;
        for play in &picture.effects {
            let Some(layer) = picture.layers.get_mut(play.layer) else {
                continue;
            };
            let effects = play.effects;
            let words = match &layer.primitive {
                Primitive::Text { content, .. } => content.as_str(),
                _ => "",
            };
            let arrival = self.arrival(play.drawing, &effects, words, now);
            let age = now - arrival.since;
            moving |= effects.waves();
            match &mut layer.primitive {
                Primitive::Text { letters, .. } => {
                    *letters = arrival.letters(&effects, age);
                    moving |= letters.arriving.is_some();
                }
                _ => {
                    layer.motion = motion(&effects, age);
                    moving |= layer.motion.fade < 1.0;
                }
            }
        }
        moving
    }

    /// What `drawing` has done so far, brought up to date: played again if its `words` changed in a
    /// way that does not carry on, or Typewriter or Fade in was switched.
    fn arrival(&mut self, drawing: Drawing, effects: &Effects, words: &str, now: f64) -> &Arrival {
        let arriving = (effects.typewriter.is_some(), effects.fade_in.is_some());
        let at = self
            .arrivals
            .iter()
            .position(|arrival| arrival.drawing == drawing);
        let Some(at) = at else {
            self.arrivals.push(Arrival {
                drawing,
                since: now,
                words: words.to_owned(),
                kept: 0,
                arriving,
            });
            return self.arrivals.last().expect("pushed just above");
        };
        let arrival = &mut self.arrivals[at];
        if arrival.arriving != arriving {
            (arrival.since, arrival.kept, arrival.arriving) = (now, 0, arriving);
        }
        if arrival.words != words {
            let there = arrival.there(effects, now - arrival.since);
            arrival.kept = carried_over(&arrival.words, words)
                .map_or(0, |dropped| there.saturating_sub(dropped));
            arrival.since = now;
            arrival.words.clear();
            arrival.words.push_str(words);
        }
        &self.arrivals[at]
    }
}

impl Arrival {
    /// How its letters show `age` seconds after it started.
    fn letters(&self, effects: &Effects, age: f64) -> Letters {
        let total = self.words.chars().count();
        let to_come = total.saturating_sub(self.kept);
        let arriving = arriving(effects, age, to_come)
            .filter(|arriving| self.kept + all_there(*arriving, to_come) < total);
        let wave = effects.wave.map(|wave| LetterWave {
            height: wave.height as f32,
            phase: phase(wave, age),
        });
        Letters {
            kept: self.kept,
            arriving,
            wave,
        }
    }

    /// How many of its letters are wholly there `age` seconds after it started.
    fn there(&self, effects: &Effects, age: f64) -> usize {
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

/// How a shape that is not a text shows `age` seconds after it appeared.
fn motion(effects: &Effects, age: f64) -> Motion {
    let fade = effects
        .fade_in
        .map_or(1.0, |seconds| (age / seconds).clamp(0.0, 1.0));
    let drop = effects
        .wave
        .map_or(0.0, |wave| f64::from(phase(wave, age).sin()) * wave.height);
    Motion {
        offset: Vec2::new(0.0, drop as f32),
        fade: fade as f32,
    }
}

/// Where in its wave a drawing is `age` seconds after it appeared, in radians.
fn phase(wave: Wave, age: f64) -> f32 {
    // WHY: within one wave, so the angle keeps its precision however long the drawing is up.
    ((age * wave.speed).rem_euclid(1.0) * std::f64::consts::TAU) as f32
}

/// Whether `new` keeps what `old` had: `new` starts with `old`, or with what is left of it once
/// whole lines are taken off its front. Gives how many letters were taken off.
fn carried_over(old: &str, new: &str) -> Option<usize> {
    if new.starts_with(old) {
        return Some(0);
    }
    let breaks = old
        .char_indices()
        .filter(|&(_, character)| character == '\n');
    let mut dropped = 0;
    let mut from = 0;
    for (at, _) in breaks {
        dropped += old[from..=at].chars().count();
        from = at + 1;
        if new.starts_with(&old[from..]) {
            return Some(dropped);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Align2, Color32, Pos2};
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
            }],
            background: Color32::TRANSPARENT,
            effects: vec![Playing {
                layer: 0,
                drawing,
                effects,
            }],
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
        assert_eq!(carried_over("a\nb\nc", "b\nc\nd"), Some(2));
        assert_eq!(carried_over("a\nb\nc", "c\nd\ne"), Some(4));
        assert_eq!(carried_over("é\nb", "b\nc"), Some(2), "counted in letters");
        assert_eq!(carried_over("a\nb", "x\ny"), None);
    }

    #[test]
    fn a_speed_or_a_fade_of_0_or_less_shows_everything_at_once() {
        let mut kinesis = Kinesis::new("Move");
        for name in [FIELD_TYPEWRITER, FIELD_FADE_IN] {
            kinesis.set_in_synapse(name, true);
        }
        for value in [0.0, -5.0] {
            let effects = Effects::of(&kinesis, |_| Some(value));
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
    fn only_switched_on_effects_play_with_the_value_a_synapse_drives() {
        let mut kinesis = Kinesis::new("Move");
        assert!(
            Effects::of(&kinesis, |_| None).is_none(),
            "a new one has none"
        );
        kinesis.set_in_synapse(FIELD_WAVE, true);
        let driven = |name: &str| (name == FIELD_WAVE).then_some(9.0);
        let effects = Effects::of(&kinesis, driven);
        let wave = Wave {
            height: 9.0,
            speed: 1.0,
        };
        assert_eq!(
            effects,
            Effects {
                wave: Some(wave),
                ..Effects::NONE
            }
        );
        let infinite = Effects::of(&kinesis, |_| Some(f64::INFINITY));
        assert_eq!(infinite.wave, None);
    }

    #[test]
    fn a_later_kinesis_adds_only_the_effects_the_nearer_one_has_off() {
        let nearer = Effects {
            fade_in: Some(1.0),
            ..typing(10.0)
        };
        let later = Effects {
            fade_in: Some(3.0),
            wave: Some(Wave {
                height: 2.0,
                speed: 1.0,
            }),
            ..Effects::NONE
        };
        let both = nearer.or(later);
        assert_eq!((both.typewriter, both.fade_in), (Some(10.0), Some(1.0)));
        assert_eq!(both.wave, later.wave);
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
}
