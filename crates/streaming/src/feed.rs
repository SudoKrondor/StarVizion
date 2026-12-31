//! What a streaming plugin has received, as the fields a Vizlet reads: the same rules for every platform, so
//! an event of one lasts and takes turns as an event of another does.

use starvizion_provider_api::Description;

/// The most an `age` field counts to, in seconds: ten minutes. It stays there, as it reads before
/// the first event of its kind, so an idle stream gives a Vizlet nothing to evaluate.
pub const AGE_LIMIT: f64 = 600.0;

/// How long an event shows, in seconds, unless the Plugin node reading it says otherwise. What Input
/// sources shows.
pub const SHOWING_SECONDS: f64 = 5.0;

/// How many lines `chat.history` holds unless the Plugin node reading it says otherwise. What
/// Input sources shows.
pub const HISTORY_LINES: usize = 5;

/// The most chat lines kept for `chat.history`.
pub const MOST_HISTORY_LINES: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldValue<'a> {
    Boolean(bool),
    Number(f64),
    /// Red, green and blue.
    Colour([u8; 3]),
    Text(&'a str),
}

impl<'a> FieldValue<'a> {
    /// The text of something that may not have been received yet: then it is empty.
    pub fn text(value: Option<&'a str>) -> FieldValue<'a> {
        FieldValue::Text(value.unwrap_or(""))
    }

    /// The number of something that may not have been received yet: then it is 0.
    pub fn number(value: Option<u32>) -> FieldValue<'a> {
        FieldValue::Number(f64::from(value.unwrap_or(0)))
    }
}

/// The event on the screen, or the last one that was.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown {
    /// When it began to show.
    pub began: f64,
    /// How many of its kind have shown, this one included.
    pub count: u32,
    /// How many wait behind it.
    pub waiting: u32,
}

/// What a streaming plugin has received, kept as fields.
///
/// Times are on the caller's clock, in seconds: whatever `now` it passes, as long as it only rises. How long
/// each event shows is up to whoever reads the feed, so it is asked for with the `seconds`.
pub trait Feed {
    /// The kinds of event it has, each with its own fields, count, `age` and `showing`.
    type Kind: Copy + PartialEq;

    /// What the plugin says about itself. Each of its items is a field.
    fn description() -> &'static Description;

    /// The kind whose event the field `name` tells of; `None` for one of the connection's.
    fn kind_of(name: &str) -> Option<Self::Kind>;

    /// The field `name` at `now`, if each event shows for `seconds`, and `chat.history` [`HISTORY_LINES`]
    /// long.
    fn field(&self, name: &str, now: f64, seconds: f64) -> Option<FieldValue<'_>>;

    /// The latest `lines` chat lines, "Author: message", oldest first, one to a line: fewer before that many
    /// have come. Only chat lines are among them.
    fn history(&self, lines: usize) -> &str;

    /// The event of `kind` that shows now, or showed last, if each shows for `seconds`; `None` before the
    /// first.
    fn shown(&self, kind: Self::Kind, now: f64, seconds: f64) -> Option<Shown>;

    /// The id of the pick, in the description of `kind`'s Showing, that the event on the screen or the last
    /// one there is (D104). `None` for a kind without picks, and before the first event.
    fn pick(&self, _kind: Self::Kind, _now: f64, _seconds: f64) -> Option<&'static str> {
        None
    }

    /// Seconds since the event of `kind` on the screen began to show, at most [`AGE_LIMIT`], which
    /// it also reads before the first one. Each shows for `seconds`.
    fn age(&self, kind: Self::Kind, now: f64, seconds: f64) -> f64 {
        self.shown(kind, now, seconds)
            .map_or(AGE_LIMIT, |shown| (now - shown.began).clamp(0.0, AGE_LIMIT))
    }

    /// Whether an event of `kind` is on the screen, if each shows for `seconds`: an event held like
    /// a button for that long. False before the first one.
    fn showing(&self, kind: Self::Kind, now: f64, seconds: f64) -> bool {
        // WHY: added up as `Turns` does, so it is not off for a frame between two turns.
        self.shown(kind, now, seconds)
            .is_some_and(|shown| now < shown.began + seconds)
    }

    /// Whether the `age` of `kind` is still counting, so what reads it changes every frame.
    fn is_counting(&self, kind: Self::Kind, now: f64, seconds: f64) -> bool {
        self.age(kind, now, seconds) < AGE_LIMIT
    }

    /// Whether an event of `kind` waits for its turn, so every field of that kind changes with time
    /// alone. Never for chat lines, which do not take turns.
    fn is_waiting(&self, kind: Self::Kind, now: f64, seconds: f64) -> bool {
        self.shown(kind, now, seconds)
            .is_some_and(|shown| shown.waiting > 0)
    }
}
