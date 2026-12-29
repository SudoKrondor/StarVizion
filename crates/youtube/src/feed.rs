//! The chat's fields: the latest chat line, the Super Chat and the membership event whose turn it is
//! (D94), and the connection. These are the YouTube Signals a Vizlet reads
//! (`docs/signals-and-synapses.md`, YouTube Chat Signals).

use std::collections::VecDeque;

use crate::connection::{ChatEvent, ChatStatus};
use crate::message::{ChatMessage, Membership, SuperChat};
use crate::turns::Turns;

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

/// What `superchat.colour` is for each tier, from 1 up, close to the colours YouTube gives them:
/// blue, light blue, green, yellow, orange, magenta, red. YouTube sends the tier only.
pub(crate) const TIER_COLOURS: [[u8; 3]; 7] = [
    [0x1E, 0x88, 0xE5],
    [0x00, 0xE5, 0xFF],
    [0x1D, 0xE9, 0xB6],
    [0xFF, 0xCA, 0x28],
    [0xF5, 0x7C, 0x00],
    [0xE9, 0x1E, 0x63],
    [0xE6, 0x21, 0x17],
];

/// The tiers of [`TIER_COLOURS`] by the ids of their picks, which saved nodes remember (D104).
pub(crate) const TIER_PICKS: [&str; 7] = ["1", "2", "3", "4", "5", "6", "7"];

/// What the chat connection has reported, kept as fields. Values stay after a disconnect, like a
/// missing device's last values.
///
/// Super Chats and membership events take turns (D94), each kind in a line of its own: the fields of
/// that kind are those of the one on the screen, and of the last one once nobody waits. How long
/// each shows is up to whoever reads the feed, so it is asked for with the seconds, on which the
/// line depends.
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
    super_chats: Turns<SuperChat>,
    memberships: Turns<Membership>,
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
    /// Red, green and blue.
    Colour([u8; 3]),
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
            // WHY: neither goes into the history: it is usually shown apart from them (D94).
            ChatMessage::SuperChat(super_chat) => self.super_chats.arrive(super_chat, now),
            ChatMessage::Membership(membership) => self.memberships.arrive(membership, now),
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

    /// When the event of `kind` that shows now, or showed last, began to, if each shows for
    /// `seconds`.
    fn began(&self, kind: EventKind, now: f64, seconds: f64) -> Option<f64> {
        match kind {
            EventKind::Chat => self.chat_at,
            EventKind::SuperChat => Some(self.super_chats.turn(now, seconds)?.began),
            EventKind::Membership => Some(self.memberships.turn(now, seconds)?.began),
        }
    }

    /// Seconds since the event of `kind` on the screen began to show, at most [`AGE_LIMIT`], which
    /// it also reads before the first one. Each shows for `seconds`.
    pub fn age(&self, kind: EventKind, now: f64, seconds: f64) -> f64 {
        self.began(kind, now, seconds)
            .map_or(AGE_LIMIT, |at| (now - at).clamp(0.0, AGE_LIMIT))
    }

    /// Whether an event of `kind` is on the screen, if each shows for `seconds`: an event held like
    /// a button for that long. False before the first one.
    pub fn showing(&self, kind: EventKind, now: f64, seconds: f64) -> bool {
        // WHY: added up as `Turns` does, so it is not off for a frame between two turns.
        self.began(kind, now, seconds)
            .is_some_and(|at| now < at + seconds)
    }

    /// Whether the `age` of `kind` is still counting, so what reads it changes every frame.
    pub fn is_counting(&self, kind: EventKind, now: f64, seconds: f64) -> bool {
        self.age(kind, now, seconds) < AGE_LIMIT
    }

    /// Whether an event of `kind` waits for its turn, so every field of that kind changes with time
    /// alone. Never for chat lines, which do not take turns.
    pub fn is_waiting(&self, kind: EventKind, now: f64, seconds: f64) -> bool {
        let waiting = match kind {
            EventKind::Chat => None,
            EventKind::SuperChat => self.super_chats.turn(now, seconds).map(|turn| turn.waiting),
            EventKind::Membership => self.memberships.turn(now, seconds).map(|turn| turn.waiting),
        };
        waiting.is_some_and(|waiting| waiting > 0)
    }

    /// The id of the pick, in the description of `kind`'s Showing, that the event on the screen or
    /// the last one there is (D104): a Super Chat's tier. `None` for a kind without picks, and before
    /// the first event.
    pub fn pick(&self, kind: EventKind, now: f64, seconds: f64) -> Option<&'static str> {
        match kind {
            EventKind::SuperChat => {
                let turn = self.super_chats.turn(now, seconds)?;
                Some(TIER_PICKS[tier_place(turn.event.tier)])
            }
            EventKind::Chat | EventKind::Membership => None,
        }
    }

    /// The latest `lines` chat lines, "Author: message", oldest first, one to a line: fewer
    /// before that many have come. Super Chats and memberships are not among them.
    pub fn history(&self, lines: usize) -> &str {
        self.history.latest(lines)
    }

    /// The field `name` at `now`, if each event shows for `seconds`, and `chat.history`
    /// [`HISTORY_LINES`] long.
    pub fn field(&self, name: &str, now: f64, seconds: f64) -> Option<FieldValue<'_>> {
        let fields = self.fields(now, seconds);
        let found = fields.into_iter().find(|field| field.name == name)?;
        Some(found.value)
    }

    // WHY: one list, so the order the panel shows is read in one place.
    /// Every field at `now`, if each event shows for `seconds`, in the order Input sources lists
    /// them. The counts rise by one with each event, so a Vizlet can tell a new one from the last
    /// one again; `age` and `showing` give an event a length, as holding a button does.
    pub fn fields(&self, now: f64, seconds: f64) -> [Field<'_>; 24] {
        let super_chat = self.super_chats.turn(now, seconds);
        let membership = self.memberships.turn(now, seconds);
        let (super_chat, membership) = (super_chat.as_ref(), membership.as_ref());
        let (paid, joined) = (super_chat.map(|t| t.event), membership.map(|t| t.event));
        let number = |value: Option<u32>| FieldValue::Number(f64::from(value.unwrap_or(0)));
        let age = |kind| FieldValue::Number(self.age(kind, now, seconds));
        let showing = |kind| FieldValue::Boolean(self.showing(kind, now, seconds));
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
            field("superchat.author", text(paid.map(|s| s.author.as_str()))),
            field("superchat.message", text(paid.map(|s| s.comment.as_str()))),
            field("superchat.amount", text(paid.map(|s| s.amount.as_str()))),
            field("superchat.tier", number(paid.map(|s| s.tier))),
            field(
                "superchat.colour",
                FieldValue::Colour(tier_colour(paid.map_or(0, |s| s.tier))),
            ),
            field("superchat.count", number(super_chat.map(|turn| turn.count))),
            field(
                "superchat.waiting",
                number(super_chat.map(|turn| turn.waiting)),
            ),
            field("superchat.age", age(EventKind::SuperChat)),
            field("superchat.showing", showing(EventKind::SuperChat)),
            field("membership.author", text(joined.map(|m| m.author.as_str()))),
            field("membership.kind", text(joined.map(|m| m.kind.label()))),
            field(
                "membership.message",
                text(joined.map(|m| m.message.as_str())),
            ),
            field(
                "membership.count",
                number(membership.map(|turn| turn.count)),
            ),
            field(
                "membership.waiting",
                number(membership.map(|turn| turn.waiting)),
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
    /// Adds the line "author: message".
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

/// The colour of a Super Chat's `tier`.
fn tier_colour(tier: u32) -> [u8; 3] {
    TIER_COLOURS[tier_place(tier)]
}

/// Where a Super Chat's `tier` is in [`TIER_COLOURS`]. Tiers above the last are red too, as on YouTube,
/// and 0, for none yet or one YouTube did not give, is the first, so a drawing can be seen before one
/// comes.
fn tier_place(tier: u32) -> usize {
    let last = TIER_COLOURS.len() - 1;
    usize::try_from(tier.saturating_sub(1)).map_or(last, |at| at.min(last))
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
        feed.field(name, 0.0, SHOWING_SECONDS).unwrap()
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
        assert_eq!(value(&feed, "superchat.count"), FieldValue::Number(1.0));
        assert_eq!(value(&feed, "superchat.waiting"), FieldValue::Number(1.0));
        assert_eq!(
            feed.field("superchat.count", SHOWING_SECONDS, SHOWING_SECONDS),
            Some(FieldValue::Number(2.0)),
            "once it has its turn"
        );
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
    }

    #[test]
    fn super_chats_and_memberships_are_not_in_the_history_and_have_their_own_fields() {
        let mut feed = ChatFeed::default();
        chat(&mut feed, "Ann", "hi");
        feed.receive(super_chat("first"), 0.0);
        feed.receive(super_chat("second"), 0.0);
        feed.receive(membership("Ann"), 0.0);
        assert_eq!(feed.history(5), "Ann: hi");
        assert_eq!(value(&feed, "superchat.message"), FieldValue::Text("first"));
        assert_eq!(value(&feed, "superchat.waiting"), FieldValue::Number(1.0));
        assert_eq!(value(&feed, "membership.count"), FieldValue::Number(1.0));
    }

    #[test]
    fn the_pick_is_the_tier_of_the_super_chat_whose_turn_it_is() {
        let mut feed = ChatFeed::default();
        assert_eq!(feed.pick(EventKind::SuperChat, 0.0, 5.0), None);
        for tier in [2, 0, 11] {
            let super_chat = SuperChat {
                author: "Viewer".to_owned(),
                comment: "o7".to_owned(),
                amount: "$5.00".to_owned(),
                tier,
            };
            feed.receive(ChatMessage::SuperChat(super_chat), 0.0);
        }
        let picks = [0.0, 5.0, 10.0].map(|now| feed.pick(EventKind::SuperChat, now, 5.0));
        assert_eq!(picks, [Some("2"), Some("1"), Some("7")]);
        feed.receive(membership("Ann"), 0.0);
        assert_eq!(feed.pick(EventKind::Membership, 0.0, 5.0), None);
    }

    fn membership(author: &str) -> ChatMessage {
        ChatMessage::Membership(Membership {
            author: author.to_owned(),
            kind: MembershipKind::NewMember,
            message: "Welcome!".to_owned(),
        })
    }

    #[test]
    fn three_super_chats_sent_together_take_turns() {
        let mut feed = ChatFeed::default();
        for comment in ["first", "second", "third"] {
            feed.receive(super_chat(comment), 10.0);
        }
        let at = |now| {
            let read = |name| feed.field(name, now, 8.0).unwrap();
            let kind = EventKind::SuperChat;
            let (showing, age) = (feed.showing(kind, now, 8.0), feed.age(kind, now, 8.0));
            let waits = feed.is_waiting(kind, now, 8.0);
            (
                read("superchat.message"),
                read("superchat.waiting"),
                showing,
                age,
                waits,
            )
        };
        let (text, number) = (FieldValue::Text, FieldValue::Number);
        assert_eq!(at(10.0), (text("first"), number(2.0), true, 0.0, true));
        assert_eq!(at(17.0), (text("first"), number(2.0), true, 7.0, true));
        assert_eq!(at(18.0), (text("second"), number(1.0), true, 0.0, true));
        assert_eq!(at(27.0), (text("third"), number(0.0), true, 1.0, false));
        assert_eq!(at(34.0), (text("third"), number(0.0), false, 8.0, false));
    }

    #[test]
    fn memberships_have_a_line_of_their_own() {
        let mut feed = ChatFeed::default();
        feed.receive(super_chat("o7"), 0.0);
        feed.receive(membership("Ann"), 0.0);
        feed.receive(membership("Bo"), 0.0);
        assert_eq!(value(&feed, "membership.author"), FieldValue::Text("Ann"));
        assert_eq!(value(&feed, "membership.waiting"), FieldValue::Number(1.0));
        assert_eq!(value(&feed, "superchat.waiting"), FieldValue::Number(0.0));
        assert_eq!(
            feed.field("membership.author", 5.0, 5.0),
            Some(FieldValue::Text("Bo"))
        );
    }

    #[test]
    fn a_super_chat_has_the_colour_of_its_tier() {
        assert_eq!(tier_colour(0), TIER_COLOURS[0]);
        assert_eq!(tier_colour(1), TIER_COLOURS[0]);
        assert_eq!(tier_colour(7), TIER_COLOURS[6]);
        assert_eq!(tier_colour(11), TIER_COLOURS[6]);
        let mut feed = ChatFeed::default();
        feed.receive(super_chat("o7"), 0.0);
        assert_eq!(
            value(&feed, "superchat.colour"),
            FieldValue::Colour(TIER_COLOURS[1])
        );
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
        assert_eq!(feed.age(EventKind::SuperChat, 3.0, 5.0), AGE_LIMIT);
        assert!(!feed.is_counting(EventKind::SuperChat, 3.0, 5.0));
        feed.receive(super_chat("o7"), 10.0);
        assert_eq!(feed.age(EventKind::SuperChat, 12.5, 5.0), 2.5);
        assert!(feed.is_counting(EventKind::SuperChat, 12.5, 5.0));
        assert_eq!(
            feed.age(EventKind::SuperChat, 10.0 + AGE_LIMIT + 1.0, 5.0),
            AGE_LIMIT
        );
        assert!(!feed.is_counting(EventKind::SuperChat, 10.0 + AGE_LIMIT, 5.0));
        assert_eq!(feed.age(EventKind::Membership, 12.5, 5.0), AGE_LIMIT);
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
            feed.field("superchat.showing", 11.0, SHOWING_SECONDS),
            Some(FieldValue::Boolean(true))
        );
        assert_eq!(
            feed.field("superchat.showing", 10.0 + SHOWING_SECONDS, SHOWING_SECONDS),
            Some(FieldValue::Boolean(false))
        );
    }

    #[test]
    fn a_new_event_starts_its_age_again() {
        let mut feed = ChatFeed::default();
        feed.receive(super_chat("first"), 0.0);
        feed.receive(super_chat("second"), 6.0);
        assert_eq!(feed.age(EventKind::SuperChat, 7.0, 5.0), 1.0);
        assert!(feed.showing(EventKind::SuperChat, 10.0, 5.0));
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
