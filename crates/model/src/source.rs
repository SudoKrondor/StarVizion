//! A field of a built-in data source as a Vizlet's graph stores it: which source, which field
//! (D53, `docs/signals-and-synapses.md`, Data Source Signals). The sources and their fields are
//! listed here, so a file names a field but never repeats its type.

use std::num::{NonZeroU8, NonZeroU16};

use serde::{Deserialize, Serialize};

use crate::ValueType;

/// How long a `showing` field is true after its event when its node does not say: 5 seconds.
pub const SHOWING_SECONDS: u16 = 5;

/// The most seconds a node can keep a `showing` field true, ten minutes, so a Super Chat can stay
/// on screen a while (D56); also where `age` stops counting.
pub const MOST_SHOWING_SECONDS: u16 = 600;

/// How many chat lines a `history` field holds when its node does not say (D56).
pub const HISTORY_LINES: u8 = 5;

/// The most chat lines a node can ask a `history` field for.
pub const MOST_HISTORY_LINES: u8 = 50;

/// One field of one data source, "YouTube's latest Super Chat author", found again by its names.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SourceSignal {
    /// The source's id: `youtube`.
    pub source: String,
    /// The field's name in that source: `superchat.author`.
    pub field: String,
    /// For a `showing` field, how many seconds it stays true after its event; `None` is
    /// [`SHOWING_SECONDS`]. Other fields ignore it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub showing_seconds: Option<NonZeroU16>,
    /// For a `history` field, how many of the latest lines it holds; `None` is
    /// [`HISTORY_LINES`]. Other fields ignore it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history_lines: Option<NonZeroU8>,
}

/// A built-in data source and the fields it offers.
#[derive(Debug)]
pub struct DataSource {
    /// What a file stores: `youtube`.
    pub id: &'static str,
    /// What the app shows: `YouTube`.
    pub name: &'static str,
    pub fields: &'static [SourceField],
}

/// One field a data source offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceField {
    pub name: &'static str,
    pub value_type: ValueType,
}

const fn field(name: &'static str, value_type: ValueType) -> SourceField {
    SourceField { name, value_type }
}

/// The YouTube live chat (D31). Each kind of event has its latest fields, a count that rises by
/// one with each, its `age` in seconds and `showing`, true for a while after it (D53). The chat
/// also has its latest lines, "Author: message", oldest first (D56).
pub const YOUTUBE: DataSource = DataSource {
    id: "youtube",
    name: "YouTube",
    fields: &[
        field("connected", ValueType::Boolean),
        field("chat.author", ValueType::Text),
        field("chat.message", ValueType::Text),
        field("chat.history", ValueType::Text),
        field("chat.count", ValueType::Number),
        field("chat.age", ValueType::Number),
        field("chat.showing", ValueType::Boolean),
        field("superchat.author", ValueType::Text),
        field("superchat.message", ValueType::Text),
        field("superchat.amount", ValueType::Text),
        field("superchat.tier", ValueType::Number),
        field("superchat.count", ValueType::Number),
        field("superchat.age", ValueType::Number),
        field("superchat.showing", ValueType::Boolean),
        field("membership.author", ValueType::Text),
        field("membership.kind", ValueType::Text),
        field("membership.message", ValueType::Text),
        field("membership.count", ValueType::Number),
        field("membership.age", ValueType::Number),
        field("membership.showing", ValueType::Boolean),
        field("status", ValueType::Text),
    ],
};

/// Every built-in data source.
pub const DATA_SOURCES: &[DataSource] = &[YOUTUBE];

/// The built-in data source with this id.
pub fn data_source(id: &str) -> Option<&'static DataSource> {
    DATA_SOURCES.iter().find(|source| source.id == id)
}

impl SourceSignal {
    pub fn new(source: &str, field: &str) -> SourceSignal {
        SourceSignal {
            source: source.to_owned(),
            field: field.to_owned(),
            showing_seconds: None,
            history_lines: None,
        }
    }

    /// Its source, if it is one StarVizion has.
    pub fn data_source(&self) -> Option<&'static DataSource> {
        data_source(&self.source)
    }

    /// The field it names, if its source has one of that name.
    pub fn source_field(&self) -> Option<SourceField> {
        let fields = self.data_source()?.fields.iter();
        fields.copied().find(|field| field.name == self.field)
    }

    /// The type of value it carries; `None` for a source or field StarVizion does not have.
    pub fn value_type(&self) -> Option<ValueType> {
        self.source_field().map(|field| field.value_type)
    }

    /// Whether it is a `showing` field, true for a while after its event.
    pub fn is_showing(&self) -> bool {
        self.field.ends_with(".showing")
    }

    /// Whether it is an `age` field, counting the seconds since its event.
    pub fn is_age(&self) -> bool {
        self.field.ends_with(".age")
    }

    /// How many seconds a `showing` field stays true after its event, from 1 to
    /// [`MOST_SHOWING_SECONDS`].
    pub fn showing_seconds(&self) -> u16 {
        self.showing_seconds
            .map_or(SHOWING_SECONDS, NonZeroU16::get)
            .min(MOST_SHOWING_SECONDS)
    }

    /// Whether it is a `history` field, the latest chat lines.
    pub fn is_history(&self) -> bool {
        self.field.ends_with(".history")
    }

    /// How many of the latest lines a `history` field holds, from 1 to [`MOST_HISTORY_LINES`].
    pub fn history_lines(&self) -> u8 {
        self.history_lines
            .map_or(HISTORY_LINES, NonZeroU8::get)
            .min(MOST_HISTORY_LINES)
    }

    /// "YouTube superchat.author", or the source's id if StarVizion does not have it.
    pub fn label(&self) -> String {
        let source = self
            .data_source()
            .map_or(self.source.as_str(), |source| source.name);
        format!("{source} {}", self.field)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_youtube_field_has_its_type_from_the_list() {
        let signal = SourceSignal::new("youtube", "superchat.tier");
        assert_eq!(signal.value_type(), Some(ValueType::Number));
        assert_eq!(signal.label(), "YouTube superchat.tier");
    }

    #[test]
    fn an_unknown_source_or_field_has_no_type() {
        assert_eq!(
            SourceSignal::new("youtube", "raid.viewers").value_type(),
            None
        );
        assert_eq!(
            SourceSignal::new("twitch", "chat.message").value_type(),
            None
        );
        assert_eq!(
            SourceSignal::new("twitch", "chat.message").label(),
            "twitch chat.message"
        );
    }

    #[test]
    fn showing_seconds_default_to_five_and_stop_at_ten_minutes() {
        let mut signal = SourceSignal::new("youtube", "superchat.showing");
        assert!(signal.is_showing());
        assert_eq!(signal.showing_seconds(), SHOWING_SECONDS);
        signal.showing_seconds = NonZeroU16::new(300);
        assert_eq!(signal.showing_seconds(), 300);
        signal.showing_seconds = NonZeroU16::new(5000);
        assert_eq!(signal.showing_seconds(), MOST_SHOWING_SECONDS);
    }

    #[test]
    fn history_lines_default_to_five_and_stop_at_fifty() {
        let mut signal = SourceSignal::new("youtube", "chat.history");
        assert!(signal.is_history());
        assert_eq!(signal.value_type(), Some(ValueType::Text));
        assert_eq!(signal.history_lines(), HISTORY_LINES);
        signal.history_lines = NonZeroU8::new(200);
        assert_eq!(signal.history_lines(), MOST_HISTORY_LINES);
        let json = serde_json::to_string(&signal).unwrap();
        assert_eq!(
            json,
            r#"{"source":"youtube","field":"chat.history","history_lines":200}"#
        );
    }

    #[test]
    fn a_node_without_its_own_seconds_stores_none() {
        let signal = SourceSignal::new("youtube", "chat.message");
        let json = serde_json::to_string(&signal).unwrap();
        assert_eq!(json, r#"{"source":"youtube","field":"chat.message"}"#);
        assert_eq!(serde_json::from_str::<SourceSignal>(&json).unwrap(), signal);
    }

    #[test]
    fn every_field_name_is_listed_once() {
        for source in DATA_SOURCES {
            let mut names: Vec<&str> = source.fields.iter().map(|field| field.name).collect();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), source.fields.len(), "{}", source.id);
        }
    }
}
