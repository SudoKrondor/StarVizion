//! A Text Engram's type-writer (Alan, D33; Krondor, 2026-12-21, D55): new words appear one
//! character at a time, at the Engram's `TypeWriterSpeed` in characters a second.
//!
//! - Words that are not the old ones with more added start again from their first character.
//! - Words that only add to the old ones carry on from where the old ones had got to.
//! - A speed of 0 or less shows the whole text at once.

use starvizion_render::Primitive;

use crate::vizlet_picture::Picture;

/// What each type-writer Text of one Vizlet has typed so far. Kept by the runtime between frames.
#[derive(Debug, Default)]
pub struct TypeWriters {
    typing: Vec<Typing>,
}

/// One type-writer Text: the words it is typing and when, on the runtime's clock, it would have
/// started them to have got as far as it has.
#[derive(Debug)]
struct Typing {
    /// The Text's place in [`Picture::layers`].
    layer: usize,
    words: String,
    since: f64,
}

impl TypeWriters {
    /// Sets how much of each type-writer Text in `picture` shows at `now`, in seconds, and says
    /// whether one still has characters to show. Allocates only when words grow longer than any
    /// that Text typed before.
    pub fn type_out(&mut self, picture: &mut Picture, now: f64) -> bool {
        let typing = &mut self.typing;
        typing.retain(|kept| {
            let mut typewriters = picture.typewriters.iter();
            typewriters.any(|typewriter| typewriter.layer == kept.layer)
        });
        let mut still_typing = false;
        for typewriter in &picture.typewriters {
            let Some(Primitive::Text { content, shown, .. }) = picture
                .layers
                .get_mut(typewriter.layer)
                .map(|layer| &mut layer.primitive)
            else {
                continue;
            };
            let speed = typewriter.speed;
            let kept = match typing
                .iter_mut()
                .position(|kept| kept.layer == typewriter.layer)
            {
                Some(at) => &mut typing[at],
                None => {
                    typing.push(Typing {
                        layer: typewriter.layer,
                        words: content.clone(),
                        since: now,
                    });
                    typing.last_mut().expect("pushed just above")
                }
            };
            if kept.words != *content {
                kept.since = if content.starts_with(&kept.words) {
                    // WHY: what was already typed stays; only the added characters appear.
                    now - typed(kept.words.chars().count(), kept.since, now, speed) as f64 / speed
                } else {
                    now
                };
                kept.words.clone_from(content);
            }
            let characters = content.chars().count();
            let count = typed(characters, kept.since, now, speed);
            *shown = (count < characters).then_some(count);
            still_typing |= count < characters;
        }
        still_typing
    }
}

/// How many of `characters` are typed at `now`, typing at `speed` characters a second since
/// `since`.
fn typed(characters: usize, since: f64, now: f64, speed: f64) -> usize {
    if speed <= 0.0 {
        return characters;
    }
    let reached = ((now - since) * speed).floor();
    // WHY: casting a negative or NaN float to usize gives 0, and one too large gives usize::MAX,
    // which `min` then cuts to the words' length.
    (reached as usize).min(characters)
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Align2, Color32, Pos2};
    use starvizion_render::{Layer, Paint, TextFont};

    use super::*;
    use crate::vizlet_picture::TypeWriter;

    fn picture(words: &str, speed: f64) -> Picture {
        Picture {
            layers: vec![Layer {
                primitive: Primitive::Text {
                    anchor: Pos2::ZERO,
                    alignment: Align2::CENTER_CENTER,
                    content: words.to_owned(),
                    size: 16.0,
                    font: TextFont::default(),
                    shown: None,
                },
                paint: Paint::Solid(Color32::WHITE),
                opacity: 1.0,
                turn: None,
                shadow: None,
            }],
            background: Color32::TRANSPARENT,
            typewriters: vec![TypeWriter { layer: 0, speed }],
        }
    }

    fn shown(picture: &Picture) -> Option<usize> {
        match &picture.layers[0].primitive {
            Primitive::Text { shown, .. } => *shown,
            other => panic!("not text: {other:?}"),
        }
    }

    /// Types `words` at `now` with `typewriters`, as a frame of the runtime does, and says how
    /// many characters show (`None`: all of them) and whether it is still typing.
    fn frame(
        typewriters: &mut TypeWriters,
        words: &str,
        now: f64,
        speed: f64,
    ) -> (Option<usize>, bool) {
        let mut picture = picture(words, speed);
        let typing = typewriters.type_out(&mut picture, now);
        (shown(&picture), typing)
    }

    #[test]
    fn new_words_appear_at_the_speed_and_then_stop_typing() {
        let mut typewriters = TypeWriters::default();
        assert_eq!(
            frame(&mut typewriters, "o7 Cmdr", 10.0, 20.0),
            (Some(0), true)
        );
        assert_eq!(
            frame(&mut typewriters, "o7 Cmdr", 10.125, 20.0),
            (Some(2), true)
        );
        assert_eq!(
            frame(&mut typewriters, "o7 Cmdr", 10.3125, 20.0),
            (Some(6), true)
        );
        assert_eq!(
            frame(&mut typewriters, "o7 Cmdr", 10.5, 20.0),
            (None, false)
        );
    }

    #[test]
    fn other_words_start_again_and_added_words_carry_on() {
        let mut typewriters = TypeWriters::default();
        frame(&mut typewriters, "o7", 0.0, 4.0);
        assert_eq!(frame(&mut typewriters, "o7", 5.0, 4.0), (None, false));

        assert_eq!(
            frame(&mut typewriters, "o7 Commander", 5.0, 4.0),
            (Some(2), true),
            "the two already typed stay"
        );
        assert_eq!(frame(&mut typewriters, "o7 Commander", 5.5, 4.0).0, Some(4));

        assert_eq!(
            frame(&mut typewriters, "Hello", 5.5, 4.0),
            (Some(0), true),
            "different words start again"
        );
    }

    #[test]
    fn a_speed_of_0_or_less_shows_everything_at_once() {
        for speed in [0.0, -5.0] {
            let mut typewriters = TypeWriters::default();
            assert_eq!(frame(&mut typewriters, "o7", 0.0, speed), (None, false));
        }
    }

    #[test]
    fn characters_are_counted_not_bytes() {
        let mut typewriters = TypeWriters::default();
        frame(&mut typewriters, "ééé", 0.0, 4.0);
        assert_eq!(frame(&mut typewriters, "ééé", 0.5, 4.0), (Some(2), true));
    }

    #[test]
    fn a_text_without_a_type_writer_is_left_alone() {
        let mut typewriters = TypeWriters::default();
        let mut still = picture("o7", 10.0);
        still.typewriters.clear();
        assert!(!typewriters.type_out(&mut still, 0.0));
        assert_eq!(shown(&still), None);
    }
}
