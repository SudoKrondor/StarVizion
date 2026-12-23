//! The chat's fields: the latest chat line, Super Chat and membership event, and the connection.
//! These are the YouTube Signals a Vizlet reads (`docs/signals-and-synapses.md`, YouTube Chat
//! Signals).

use std::collections::VecDeque;

use crate::connection::{ChatEvent, ChatStatus};
use crate::message::{ChatMessage, Membership, SuperChat};

/// The most an `age` field counts to, in seconds: ten minutes. It stays there, as it reads before
/// the first event of its kind, so an idle stream gives a Vizlet nothing to evaluate.
pub const AGE_LIMIT: f64 = 600.0;

/// How long a `showing` field is true after its event, in seconds, unless the Signal node reading
/// it says otherwise. What the Signals panel shows.
pub const SHOWING_SECONDS: f64 = 5.0;

/// How many lines `chat.history` holds unless the Signal node reading it says otherwise. What the
/// Signals panel shows.
pub const HISTORY_LINES: usize = 5;

/// The most chat lines kept for `chat.history`.
pub const MOST_HISTORY_LINES: usize = 50;

/// What the chat connection has reported, kept as fields. Values stay after a disconnect, like a
/// missing device's last values.
///
/// Times are on the caller's clock, in seconds: whatever `now` it passes, as long as it only
/// rises.
#[derive(Debug, Default)]
pub struct ChatFeed {
    status: ChatStatus,
    chat_author: String,
    chat_message: String,
    chat_count: u32,
    chat_at: Option<f64>,
    history: History,
    super_chat: Option<SuperChat>,
    super_chat_count: u32,
    super_chat_at: Option<f64>,
    membership: Option<Membership>,
    membership_count: u32,
    membership_at: Option<f64>,
}

/// The three kinds of chat event, each with its own fields, count, `age` and `showing`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Chat,
    SuperChat,
    Membership,
}

impl EventKind {
    /// The kind whose fields start with this field's prefix: `superchat.age` is a Super Chat's.
    /// `None` for `connected` and `status`.
    pub fn of_field(name: &str) -> Option<EventKind> {
        let (prefix, _) = name.split_once('.')?;
        match prefix {
            "chat" => Some(EventKind::Chat),
            "superchat" => Some(EventKind::SuperChat),
            "membership" => Some(EventKind::Membership),
            _ => None,
        }
    }
}

/// One field: its name, as Vizlets bind it, and its value now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Field<'a> {
    pub name: &'static str,
    pub value: FieldValue<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldValue<'a> {
    Boolean(bool),
    Number(f64),
    Text(&'a str),
}

impl ChatFeed {
    /// Takes what the connection reported, at `now`.
    pub fn apply(&mut self, event: ChatEvent, now: f64) {
        match event {
            ChatEvent::Status(status) => self.status = status,
            ChatEvent::Message(message) => self.receive(message, now),
        }
    }

    /// Takes a message as if it came from the chat at `now`; how a Super Chat or membership is
    /// tried out without one being paid for.
    pub fn receive(&mut self, message: ChatMessage, now: f64) {
        match message {
            ChatMessage::Chat { author, text } => {
                self.history.add(&author, &text);
                self.chat_author = author;
                self.chat_message = text;
                self.chat_count = self.chat_count.saturating_add(1);
                self.chat_at = Some(now);
            }
            ChatMessage::SuperChat(super_chat) => {
                self.super_chat = Some(super_chat);
                self.super_chat_count = self.super_chat_count.saturating_add(1);
                self.super_chat_at = Some(now);
            }
            ChatMessage::Membership(membership) => {
                self.membership = Some(membership);
                self.membership_count = self.membership_count.saturating_add(1);
                self.membership_at = Some(now);
            }
        }
    }

    /// Back to [`ChatStatus::Off`], for when the app drops the connection.
    pub fn disconnected(&mut self) {
        self.status = ChatStatus::Off;
    }

    pub fn status(&self) -> &ChatStatus {
        &self.status
    }

    pub fn is_connected(&self) -> bool {
        self.status == ChatStatus::Connected
    }

    /// When the latest event of `kind` arrived.
    fn arrived(&self, kind: EventKind) -> Option<f64> {
        match kind {
            EventKind::Chat => self.chat_at,
            EventKind::SuperChat => self.super_chat_at,
            EventKind::Membership => self.membership_at,
        }
    }

    /// Seconds since the latest event of `kind`, at most [`AGE_LIMIT`], which it also reads
    /// before the first one.
    pub fn age(&self, kind: EventKind, now: f64) -> f64 {
        self.arrived(kind)
            .map_or(AGE_LIMIT, |at| (now - at).clamp(0.0, AGE_LIMIT))
    }

    /// Whether the latest event of `kind` arrived less than `seconds` ago: an event held like a
    /// button for that long. False before the first one.
    pub fn showing(&self, kind: EventKind, now: f64, seconds: f64) -> bool {
        self.arrived(kind).is_some_and(|at| now - at < seconds)
    }

    /// Whether the `age` of `kind` is still counting, so what reads it changes every frame.
    pub fn is_counting(&self, kind: EventKind, now: f64) -> bool {
        self.age(kind, now) < AGE_LIMIT
    }

    /// The latest `lines` chat lines, "Author: message", oldest first, one to a line: fewer
    /// before that many have come.
    pub fn history(&self, lines: usize) -> &str {
        self.history.latest(lines)
    }

    /// The field `name` at `now`, with `showing` fields true for [`SHOWING_SECONDS`] and
    /// `chat.history` [`HISTORY_LINES`] long.
    pub fn field(&self, name: &str, now: f64) -> Option<FieldValue<'_>> {
        let fields = self.fields(now);
        let found = fields.into_iter().find(|field| field.name == name)?;
        Some(found.value)
    }

    // WHY: one list, so the order the panel shows is read in one place.
    /// Every field at `now`, in the order the Signals panel lists them. The counts rise by one
    /// with each event, so a Vizlet can tell a new one from the last one again; `age` and
    /// `showing` give an event a length, as holding a button does.
    pub fn fields(&self, now: f64) -> [Field<'_>; 21] {
        let super_chat = self.super_chat.as_ref();
        let membership = self.membership.as_ref();
        let age = |kind| FieldValue::Number(self.age(kind, now));
        let showing = |kind| FieldValue::Boolean(self.showing(kind, now, SHOWING_SECONDS));
        [
            field("connected", FieldValue::Boolean(self.is_connected())),
            field("chat.author", FieldValue::Text(&self.chat_author)),
            field("chat.message", FieldValue::Text(&self.chat_message)),
            field(
                "chat.history",
                FieldValue::Text(self.history(HISTORY_LINES)),
            ),
            field("chat.count", FieldValue::Number(f64::from(self.chat_count))),
            field("chat.age", age(EventKind::Chat)),
            field("chat.showing", showing(EventKind::Chat)),
            field(
                "superchat.author",
                text(super_chat.map(|s| s.author.as_str())),
            ),
            field(
                "superchat.message",
                text(super_chat.map(|s| s.comment.as_str())),
            ),
            field(
                "superchat.amount",
                text(super_chat.map(|s| s.amount.as_str())),
            ),
            field(
                "superchat.tier",
                FieldValue::Number(super_chat.map_or(0.0, |s| f64::from(s.tier))),
            ),
            field(
                "superchat.count",
                FieldValue::Number(f64::from(self.super_chat_count)),
            ),
            field("superchat.age", age(EventKind::SuperChat)),
            field("superchat.showing", showing(EventKind::SuperChat)),
            field(
                "membership.author",
                text(membership.map(|m| m.author.as_str())),
            ),
            field("membership.kind", text(membership.map(|m| m.kind.label()))),
            field(
                "membership.message",
                text(membership.map(|m| m.message.as_str())),
            ),
            field(
                "membership.count",
                FieldValue::Number(f64::from(self.membership_count)),
            ),
            field("membership.age", age(EventKind::Membership)),
            field("membership.showing", showing(EventKind::Membership)),
            field(
                "status",
                FieldValue::Text(match &self.status {
                    ChatStatus::Off => "off",
                    ChatStatus::LookingUp => "looking up",
                    ChatStatus::Connected => "connected",
                    ChatStatus::Reconnecting { .. } => "reconnecting",
                    ChatStatus::Ended(_) => "ended",
                }),
            ),
        ]
    }
}

/// The latest [`MOST_HISTORY_LINES`] chat lines as one text, so any number of the latest is a
/// slice of it, with no text built per Vizlet or per frame.
#[derive(Debug, Default)]
struct History {
    text: String,
    /// Where each line starts in `text`, oldest first.
    starts: VecDeque<usize>,
}

impl History {
    fn add(&mut self, author: &str, message: &str) {
        if !self.text.is_empty() {
            self.text.push('\n');
        }
        self.starts.push_back(self.text.len());
        self.text.push_str(author);
        self.text.push_str(": ");
        // WHY: a line break inside a message would read as two chat lines.
        let one_line = message.split(['\r', '\n']).filter(|part| !part.is_empty());
        for (at, part) in one_line.enumerate() {
            if at > 0 {
                self.text.push(' ');
            }
            self.text.push_str(part);
        }
        if self.starts.len() > MOST_HISTORY_LINES {
            self.starts.pop_front();
            let cut = self.starts[0];
            self.text.drain(..cut);
            for start in &mut self.starts {
                *start -= cut;
            }
        }
    }

    fn latest(&self, lines: usize) -> &str {
        let first = self.starts.len().saturating_sub(lines);
        self.starts.get(first).map_or("", |&at| &self.text[at..])
    }
}

/// A text field of something not received yet: empty.
fn text(value: Option<&str>) -> FieldValue<'_> {
    FieldValue::Text(value.unwrap_or(""))
}

fn field<'a>(name: &'static str, value: FieldValue<'a>) -> Field<'a> {
    Field { name, value }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::MembershipKind;

    fn value<'a>(feed: &'a ChatFeed, name: &str) -> FieldValue<'a> {
        feed.field(name, 0.0).unwrap()
    }

    fn super_chat(comment: &str) -> ChatMessage {
        ChatMessage::SuperChat(SuperChat {
            author: "Viewer".to_owned(),
            comment: comment.to_owned(),
            amount: "$5.00".to_owned(),
            tier: 2,
        })
    }

    #[test]
    fn starts_off_and_empty() {
        let feed = ChatFeed::default();
        assert_eq!(value(&feed, "connected"), FieldValue::Boolean(false));
        assert_eq!(value(&feed, "chat.message"), FieldValue::Text(""));
        assert_eq!(value(&feed, "superchat.count"), FieldValue::Number(0.0));
        assert_eq!(value(&feed, "status"), FieldValue::Text("off"));
    }

    #[test]
    fn the_latest_chat_line_replaces_the_last() {
        let mut feed = ChatFeed::default();
        for text in ["first", "second"] {
            feed.receive(
                ChatMessage::Chat {
                    author: "Viewer".to_owned(),
                    text: text.to_owned(),
                },
                0.0,
            );
        }
        assert_eq!(value(&feed, "chat.author"), FieldValue::Text("Viewer"));
        assert_eq!(value(&feed, "chat.message"), FieldValue::Text("second"));
    }

    #[test]
    fn every_super_chat_counts_even_when_it_repeats_the_last() {
        let mut feed = ChatFeed::default();
        feed.receive(super_chat("Fly safe!"), 0.0);
        feed.receive(super_chat("Fly safe!"), 0.0);
        assert_eq!(value(&feed, "superchat.count"), FieldValue::Number(2.0));
        assert_eq!(
            value(&feed, "superchat.message"),
            FieldValue::Text("Fly safe!")
        );
        assert_eq!(value(&feed, "superchat.amount"), FieldValue::Text("$5.00"));
        assert_eq!(value(&feed, "superchat.tier"), FieldValue::Number(2.0));
        assert_eq!(value(&feed, "chat.message"), FieldValue::Text(""));
    }

    #[test]
    fn a_membership_event_fills_the_membership_fields() {
        let mut feed = ChatFeed::default();
        feed.receive(
            ChatMessage::Membership(Membership {
                author: "Viewer".to_owned(),
                kind: MembershipKind::Milestone,
                message: "12 months!".to_owned(),
            }),
            0.0,
        );
        assert_eq!(
            value(&feed, "membership.kind"),
            FieldValue::Text("milestone")
        );
        assert_eq!(
            value(&feed, "membership.message"),
            FieldValue::Text("12 months!")
        );
        assert_eq!(value(&feed, "membership.count"), FieldValue::Number(1.0));
    }

    fn chat(feed: &mut ChatFeed, author: &str, text: &str) {
        let message = ChatMessage::Chat {
            author: author.to_owned(),
            text: text.to_owned(),
        };
        feed.receive(message, 0.0);
    }

    #[test]
    fn the_history_holds_the_latest_lines_oldest_first() {
        let mut feed = ChatFeed::default();
        assert_eq!(feed.history(5), "");
        chat(&mut feed, "Ann", "hi");
        chat(&mut feed, "Bo", "o7");
        chat(&mut feed, "Cy", "gg");
        assert_eq!(feed.history(5), "Ann: hi\nBo: o7\nCy: gg");
        assert_eq!(feed.history(2), "Bo: o7\nCy: gg");
        assert_eq!(feed.history(0), "");
        assert_eq!(
            value(&feed, "chat.history"),
            FieldValue::Text("Ann: hi\nBo: o7\nCy: gg")
        );
        feed.receive(super_chat("thanks"), 0.0);
        assert_eq!(feed.history(1), "Cy: gg", "a Super Chat is not a chat line");
    }

    #[test]
    fn the_history_keeps_fifty_lines_and_a_message_on_one_line() {
        let mut feed = ChatFeed::default();
        for number in 0..60 {
            chat(&mut feed, "Viewer", &number.to_string());
        }
        let all = feed.history(MOST_HISTORY_LINES + 10);
        assert_eq!(all.lines().count(), MOST_HISTORY_LINES);
        assert!(all.starts_with("Viewer: 10\n"), "{all}");
        assert!(all.ends_with("\nViewer: 59"), "{all}");
        chat(&mut feed, "Ann", "two\r\nlines\n");
        assert_eq!(feed.history(1), "Ann: two lines");
    }

    #[test]
    fn values_stay_after_a_disconnect() {
        let mut feed = ChatFeed::default();
        feed.apply(ChatEvent::Status(ChatStatus::Connected), 0.0);
        feed.receive(super_chat("o7"), 0.0);
        assert_eq!(value(&feed, "connected"), FieldValue::Boolean(true));
        feed.disconnected();
        assert_eq!(value(&feed, "connected"), FieldValue::Boolean(false));
        assert_eq!(value(&feed, "superchat.message"), FieldValue::Text("o7"));
    }

    #[test]
    fn age_counts_from_the_event_and_stops_at_the_limit() {
        let mut feed = ChatFeed::default();
        assert_eq!(feed.age(EventKind::SuperChat, 3.0), AGE_LIMIT);
        assert!(!feed.is_counting(EventKind::SuperChat, 3.0));
        feed.receive(super_chat("o7"), 10.0);
        assert_eq!(feed.age(EventKind::SuperChat, 12.5), 2.5);
        assert!(feed.is_counting(EventKind::SuperChat, 12.5));
        assert_eq!(
            feed.age(EventKind::SuperChat, 10.0 + AGE_LIMIT + 1.0),
            AGE_LIMIT
        );
        assert!(!feed.is_counting(EventKind::SuperChat, 10.0 + AGE_LIMIT));
        assert_eq!(feed.age(EventKind::Membership, 12.5), AGE_LIMIT);
    }

    #[test]
    fn showing_is_true_for_its_seconds_after_the_event_like_a_held_button() {
        let mut feed = ChatFeed::default();
        assert!(!feed.showing(EventKind::SuperChat, 0.0, 5.0));
        feed.receive(super_chat("o7"), 10.0);
        assert!(feed.showing(EventKind::SuperChat, 10.0, 5.0));
        assert!(feed.showing(EventKind::SuperChat, 14.9, 5.0));
        assert!(!feed.showing(EventKind::SuperChat, 15.0, 5.0));
        assert!(feed.showing(EventKind::SuperChat, 15.0, 8.0));
        assert_eq!(
            feed.field("superchat.showing", 11.0),
            Some(FieldValue::Boolean(true))
        );
        assert_eq!(
            feed.field("superchat.showing", 10.0 + SHOWING_SECONDS),
            Some(FieldValue::Boolean(false))
        );
    }

    #[test]
    fn a_new_event_starts_its_age_again() {
        let mut feed = ChatFeed::default();
        feed.receive(super_chat("first"), 0.0);
        feed.receive(super_chat("second"), 4.0);
        assert_eq!(feed.age(EventKind::SuperChat, 5.0), 1.0);
        assert!(feed.showing(EventKind::SuperChat, 8.0, 5.0));
    }

    #[test]
    fn every_chat_line_counts() {
        let mut feed = ChatFeed::default();
        let line = || ChatMessage::Chat {
            author: "Viewer".to_owned(),
            text: "o7".to_owned(),
        };
        feed.receive(line(), 0.0);
        feed.receive(line(), 1.0);
        assert_eq!(value(&feed, "chat.count"), FieldValue::Number(2.0));
    }

    #[test]
    fn a_fields_prefix_says_which_event_it_belongs_to() {
        assert_eq!(EventKind::of_field("chat.age"), Some(EventKind::Chat));
        assert_eq!(
            EventKind::of_field("superchat.showing"),
            Some(EventKind::SuperChat)
        );
        assert_eq!(
            EventKind::of_field("membership.kind"),
            Some(EventKind::Membership)
        );
        assert_eq!(EventKind::of_field("connected"), None);
        assert_eq!(EventKind::of_field("status"), None);
    }
}
