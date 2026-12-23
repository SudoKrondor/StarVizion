//! The built-in data sources' fields as a running Vizlet reads them (D53): what a source Signal
//! node carries now, and whether it is still changing with time.

use starvizion_model::SourceSignal;
use starvizion_starcalc::Value;
use starvizion_youtube::{ChatFeed, EventKind, FieldValue};

/// Every data source as it is now. Each source keeps its own clock: `youtube_now` is the YouTube
/// chat's.
#[derive(Debug, Clone, Copy)]
pub struct SourceFeeds<'a> {
    pub youtube: &'a ChatFeed,
    pub youtube_now: f64,
}

impl<'a> SourceFeeds<'a> {
    /// What `signal` carries now; `None` for a source or field StarVizion does not have. A
    /// `showing` field is true for its node's own seconds.
    pub fn value(&self, signal: &SourceSignal) -> Option<Value<'a>> {
        if signal.source != starvizion_model::YOUTUBE.id {
            return None;
        }
        let (feed, now) = (self.youtube, self.youtube_now);
        if signal.is_showing() {
            let kind = EventKind::of_field(&signal.field)?;
            let seconds = f64::from(signal.showing_seconds());
            return Some(Value::Boolean(feed.showing(kind, now, seconds)));
        }
        if signal.is_history() {
            let lines = usize::from(signal.history_lines());
            return Some(Value::Text(feed.history(lines)));
        }
        Some(match feed.field(&signal.field, now)? {
            FieldValue::Boolean(value) => Value::Boolean(value),
            FieldValue::Number(value) => Value::Number(value),
            FieldValue::Text(value) => Value::Text(value),
        })
    }

    /// Whether `signal` changes with time alone: an `age` still counting, or a `showing` still
    /// true, which turns false when its seconds are up. What reads it is evaluated every frame
    /// until then.
    pub fn is_changing(&self, signal: &SourceSignal) -> bool {
        if signal.source != starvizion_model::YOUTUBE.id {
            return false;
        }
        let Some(kind) = EventKind::of_field(&signal.field) else {
            return false;
        };
        let (feed, now) = (self.youtube, self.youtube_now);
        if signal.is_age() {
            feed.is_counting(kind, now)
        } else if signal.is_showing() {
            feed.showing(kind, now, f64::from(signal.showing_seconds()))
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use std::num::{NonZeroU8, NonZeroU16};

    use starvizion_model::{HISTORY_LINES, MOST_HISTORY_LINES, SHOWING_SECONDS, YOUTUBE};
    use starvizion_youtube::{ChatMessage, SuperChat};

    use super::*;

    fn super_chat() -> ChatMessage {
        ChatMessage::SuperChat(SuperChat {
            author: "Viewer".to_owned(),
            comment: "o7".to_owned(),
            amount: "$5.00".to_owned(),
            tier: 2,
        })
    }

    fn at(feed: &ChatFeed, now: f64) -> SourceFeeds<'_> {
        SourceFeeds {
            youtube: feed,
            youtube_now: now,
        }
    }

    #[test]
    fn the_youtube_crate_has_every_field_the_model_lists_with_its_type() {
        let feed = ChatFeed::default();
        let fields = feed.fields(0.0);
        let names: Vec<&str> = fields.iter().map(|field| field.name).collect();
        let listed: Vec<&str> = YOUTUBE.fields.iter().map(|field| field.name).collect();
        assert_eq!(names, listed, "the same fields, in the same order");
        for field in YOUTUBE.fields {
            let signal = SourceSignal::new(YOUTUBE.id, field.name);
            let value = at(&feed, 0.0).value(&signal).unwrap();
            let same = matches!(
                (field.value_type, value),
                (starvizion_model::ValueType::Number, Value::Number(_))
                    | (starvizion_model::ValueType::Boolean, Value::Boolean(_))
                    | (starvizion_model::ValueType::Text, Value::Text(_))
            );
            assert!(same, "{} is a {:?}", field.name, field.value_type);
        }
    }

    #[test]
    fn the_default_showing_seconds_and_the_age_limit_agree_with_the_model() {
        assert_eq!(
            starvizion_youtube::SHOWING_SECONDS,
            f64::from(SHOWING_SECONDS)
        );
        assert_eq!(
            starvizion_youtube::AGE_LIMIT,
            f64::from(starvizion_model::MOST_SHOWING_SECONDS)
        );
        assert_eq!(
            starvizion_youtube::HISTORY_LINES,
            usize::from(HISTORY_LINES)
        );
        assert_eq!(
            starvizion_youtube::MOST_HISTORY_LINES,
            usize::from(MOST_HISTORY_LINES)
        );
    }

    #[test]
    fn a_history_holds_its_nodes_own_line_count() {
        let mut feed = ChatFeed::default();
        for author in ["Ann", "Bo", "Cy"] {
            let message = ChatMessage::Chat {
                author: author.to_owned(),
                text: "hi".to_owned(),
            };
            feed.receive(message, 1.0);
        }
        let mut signal = SourceSignal::new(YOUTUBE.id, "chat.history");
        let all = Value::Text("Ann: hi\nBo: hi\nCy: hi");
        assert_eq!(at(&feed, 1.0).value(&signal), Some(all));
        signal.history_lines = NonZeroU8::new(1);
        assert_eq!(at(&feed, 1.0).value(&signal), Some(Value::Text("Cy: hi")));
        assert!(!at(&feed, 1.0).is_changing(&signal));
    }

    #[test]
    fn showing_lasts_the_nodes_own_seconds() {
        let mut feed = ChatFeed::default();
        feed.receive(super_chat(), 10.0);
        let mut signal = SourceSignal::new(YOUTUBE.id, "superchat.showing");
        assert_eq!(at(&feed, 16.0).value(&signal), Some(Value::Boolean(false)));
        signal.showing_seconds = NonZeroU16::new(8);
        assert_eq!(at(&feed, 16.0).value(&signal), Some(Value::Boolean(true)));
        assert!(at(&feed, 16.0).is_changing(&signal));
        assert!(!at(&feed, 18.0).is_changing(&signal));
    }

    #[test]
    fn an_age_changes_until_the_limit_and_other_fields_never_do_by_themselves() {
        let mut feed = ChatFeed::default();
        let age = SourceSignal::new(YOUTUBE.id, "superchat.age");
        let author = SourceSignal::new(YOUTUBE.id, "superchat.author");
        assert!(!at(&feed, 0.0).is_changing(&age));
        feed.receive(super_chat(), 10.0);
        assert_eq!(at(&feed, 12.0).value(&age), Some(Value::Number(2.0)));
        assert!(at(&feed, 12.0).is_changing(&age));
        assert!(!at(&feed, 12.0).is_changing(&author));
        assert!(!at(&feed, 610.0).is_changing(&age));
    }

    #[test]
    fn an_unknown_source_or_field_reads_nothing() {
        let feed = ChatFeed::default();
        let feeds = at(&feed, 0.0);
        assert_eq!(
            feeds.value(&SourceSignal::new("twitch", "chat.message")),
            None
        );
        assert_eq!(
            feeds.value(&SourceSignal::new(YOUTUBE.id, "raid.viewers")),
            None
        );
        assert_eq!(
            feeds.value(&SourceSignal::new(YOUTUBE.id, "raid.showing")),
            None
        );
    }
}
