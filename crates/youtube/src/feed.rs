//! The chat's fields: the latest chat line, Super Chat and membership event, and the connection.
//! These are the YouTube Signals a Vizlet reads (`docs/signals-and-synapses.md`, YouTube Chat
//! Signals).

use crate::connection::{ChatEvent, ChatStatus};
use crate::message::{ChatMessage, Membership, SuperChat};

/// What the chat connection has reported, kept as fields. Values stay after a disconnect, like a
/// missing device's last values.
#[derive(Debug, Default)]
pub struct ChatFeed {
    status: ChatStatus,
    chat_author: String,
    chat_message: String,
    super_chat: Option<SuperChat>,
    super_chat_count: u32,
    membership: Option<Membership>,
    membership_count: u32,
}

/// One field: its name, as Vizlets will bind it, and its value now.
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
    pub fn apply(&mut self, event: ChatEvent) {
        match event {
            ChatEvent::Status(status) => self.status = status,
            ChatEvent::Message(message) => self.receive(message),
        }
    }

    /// Takes a message as if it came from the chat; how a Super Chat or membership is tried out
    /// without one being paid for.
    pub fn receive(&mut self, message: ChatMessage) {
        match message {
            ChatMessage::Chat { author, text } => {
                self.chat_author = author;
                self.chat_message = text;
            }
            ChatMessage::SuperChat(super_chat) => {
                self.super_chat = Some(super_chat);
                self.super_chat_count = self.super_chat_count.saturating_add(1);
            }
            ChatMessage::Membership(membership) => {
                self.membership = Some(membership);
                self.membership_count = self.membership_count.saturating_add(1);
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

    // WHY: one list, so the order the panel shows is read in one place.
    /// Every field, in the order the Signals panel lists them. The counts rise by one with each
    /// Super Chat or membership event, so a Vizlet can tell a new one from the last one again.
    pub fn fields(&self) -> [Field<'_>; 13] {
        let super_chat = self.super_chat.as_ref();
        let membership = self.membership.as_ref();
        [
            field("connected", FieldValue::Boolean(self.is_connected())),
            field("chat.author", FieldValue::Text(&self.chat_author)),
            field("chat.message", FieldValue::Text(&self.chat_message)),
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
        feed.fields()
            .into_iter()
            .find(|field| field.name == name)
            .unwrap()
            .value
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
            feed.receive(ChatMessage::Chat {
                author: "Viewer".to_owned(),
                text: text.to_owned(),
            });
        }
        assert_eq!(value(&feed, "chat.author"), FieldValue::Text("Viewer"));
        assert_eq!(value(&feed, "chat.message"), FieldValue::Text("second"));
    }

    #[test]
    fn every_super_chat_counts_even_when_it_repeats_the_last() {
        let mut feed = ChatFeed::default();
        feed.receive(super_chat("Fly safe!"));
        feed.receive(super_chat("Fly safe!"));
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
        feed.receive(ChatMessage::Membership(Membership {
            author: "Viewer".to_owned(),
            kind: MembershipKind::Milestone,
            message: "12 months!".to_owned(),
        }));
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

    #[test]
    fn values_stay_after_a_disconnect() {
        let mut feed = ChatFeed::default();
        feed.apply(ChatEvent::Status(ChatStatus::Connected));
        feed.receive(super_chat("o7"));
        assert_eq!(value(&feed, "connected"), FieldValue::Boolean(true));
        feed.disconnected();
        assert_eq!(value(&feed, "connected"), FieldValue::Boolean(false));
        assert_eq!(value(&feed, "superchat.message"), FieldValue::Text("o7"));
    }
}
