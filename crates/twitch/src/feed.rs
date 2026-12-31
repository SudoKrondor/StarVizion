//! What came in from Twitch, kept as fields: the latest chat line, and the cheer, subscription, follow and raid
//! whose turn it is (D94).

use starvizion_provider_api::Description;
use starvizion_streaming::{ChatLine, ChatLines, Feed, FieldValue, HISTORY_LINES, Shown, Turns};

use crate::connection::{ChatEvent, ChatStatus};
use crate::event::{Cheer, Event, Raid, Subscription, Tier};

/// The channel's events, kept as fields.
///
/// All but the chat lines take turns, each kind in a line of its own: the fields of that kind are those of the
/// one on the screen, and of the last one once nobody waits.
#[derive(Debug, Default)]
pub struct ChatFeed {
    status: ChatStatus,
    chat: ChatLines,
    cheers: Turns<Cheer>,
    subscriptions: Turns<Subscription>,
    /// Who followed.
    follows: Turns<String>,
    raids: Turns<Raid>,
}

/// The kinds of event, each with its own fields, count, `age` and `showing`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Chat,
    Cheer,
    Subscription,
    Follow,
    Raid,
}

impl EventKind {
    pub const ALL: [EventKind; 5] = [
        EventKind::Chat,
        EventKind::Cheer,
        EventKind::Subscription,
        EventKind::Follow,
        EventKind::Raid,
    ];

    /// What its fields start with, before the dot.
    fn prefix(self) -> &'static str {
        match self {
            EventKind::Chat => "chat",
            EventKind::Cheer => "cheer",
            EventKind::Subscription => "subscription",
            EventKind::Follow => "follow",
            EventKind::Raid => "raid",
        }
    }
}

impl ChatFeed {
    /// Takes one event of the connection, which arrived at `now`.
    pub fn apply(&mut self, event: ChatEvent, now: f64) {
        match event {
            ChatEvent::Status(status) => self.status = status,
            ChatEvent::Event(event) => self.receive(event, now),
            // WHY: whose account it is is no field.
            ChatEvent::SignedIn(_) | ChatEvent::SignedOut => {}
        }
    }

    /// The chat lines since the last time this was asked, oldest first, for the mixed chat.
    pub fn take_new_lines(&mut self) -> impl Iterator<Item = ChatLine> + use<> {
        self.chat.take_new().into_iter()
    }

    /// Back to [`ChatStatus::Off`], for when the app drops the connection.
    pub fn disconnected(&mut self) {
        self.status = ChatStatus::Off;
    }

    pub fn status(&self) -> &ChatStatus {
        &self.status
    }

    /// Takes `event` as if it came from Twitch at `now`.
    pub fn receive(&mut self, event: Event, now: f64) {
        match event {
            Event::Chat { author, text } => self.chat.add(author, text, now),
            // WHY: a cheer is a chat line on Twitch, but stays out of the history as a Super Chat does: it is
            // usually shown apart (D94).
            Event::Cheer(cheer) => self.cheers.arrive(cheer, now),
            Event::Subscription(subscription) => self.subscriptions.arrive(subscription, now),
            Event::Follow { author } => self.follows.arrive(author, now),
            Event::Raid(raid) => self.raids.arrive(raid, now),
        }
    }

    /// What the field `detail` of `kind` says of the event that has its turn; `None` if that kind has no such
    /// field.
    fn detail(
        &self,
        kind: EventKind,
        detail: &str,
        (now, seconds): (f64, f64),
    ) -> Option<FieldValue<'_>> {
        let (text, number) = (FieldValue::text, FieldValue::number);
        Some(match kind {
            EventKind::Chat => FieldValue::Text(match detail {
                "author" => self.chat.author(),
                "message" => self.chat.message(),
                "history" => self.chat.history(HISTORY_LINES),
                _ => return None,
            }),
            EventKind::Cheer => {
                let cheer = self.cheers.turn(now, seconds).map(|turn| turn.event);
                match detail {
                    "author" => text(cheer.map(|cheer| cheer.author.as_str())),
                    "message" => text(cheer.map(|cheer| cheer.message.as_str())),
                    "bits" => number(cheer.map(|cheer| cheer.bits)),
                    _ => return None,
                }
            }
            EventKind::Subscription => {
                let turn = self.subscriptions.turn(now, seconds);
                return subscription_detail(turn.map(|turn| turn.event), detail);
            }
            EventKind::Follow => {
                let follow = self.follows.turn(now, seconds).map(|turn| turn.event);
                match detail {
                    "author" => text(follow.map(String::as_str)),
                    _ => return None,
                }
            }
            EventKind::Raid => {
                let raid = self.raids.turn(now, seconds).map(|turn| turn.event);
                match detail {
                    "author" => text(raid.map(|raid| raid.author.as_str())),
                    "viewers" => number(raid.map(|raid| raid.viewers)),
                    _ => return None,
                }
            }
        })
    }
}

fn subscription_detail<'a>(
    subscription: Option<&'a Subscription>,
    detail: &str,
) -> Option<FieldValue<'a>> {
    let (text, number) = (FieldValue::text, FieldValue::number);
    Some(match detail {
        "author" => text(subscription.map(|given| given.author.as_str())),
        "kind" => text(subscription.map(|given| given.kind.label())),
        "tier" => text(subscription.and_then(|given| given.tier).map(Tier::label)),
        "months" => number(subscription.map(|given| given.months)),
        "gifts" => number(subscription.map(|given| given.gifts)),
        "message" => text(subscription.map(|given| given.message.as_str())),
        _ => return None,
    })
}

impl Feed for ChatFeed {
    type Kind = EventKind;

    fn description() -> &'static Description {
        crate::description()
    }

    fn kind_of(name: &str) -> Option<EventKind> {
        let (prefix, _) = name.split_once('.')?;
        let mut kinds = EventKind::ALL.into_iter();
        kinds.find(|kind| kind.prefix() == prefix)
    }

    fn field(&self, name: &str, now: f64, seconds: f64) -> Option<FieldValue<'_>> {
        let Some(kind) = ChatFeed::kind_of(name) else {
            return match name {
                "connected" => {
                    let connected = matches!(self.status, ChatStatus::Connected);
                    Some(FieldValue::Boolean(connected))
                }
                "status" => Some(FieldValue::Text(self.status.word())),
                _ => None,
            };
        };
        let (_, detail) = name.split_once('.')?;
        let shown = || self.shown(kind, now, seconds);
        match detail {
            "count" => Some(FieldValue::number(shown().map(|shown| shown.count))),
            "waiting" => Some(FieldValue::number(shown().map(|shown| shown.waiting))),
            "age" => Some(FieldValue::Number(self.age(kind, now, seconds))),
            "showing" => Some(FieldValue::Boolean(self.showing(kind, now, seconds))),
            _ => self.detail(kind, detail, (now, seconds)),
        }
    }

    fn history(&self, lines: usize) -> &str {
        self.chat.history(lines)
    }

    fn shown(&self, kind: EventKind, now: f64, seconds: f64) -> Option<Shown> {
        match kind {
            EventKind::Chat => self.chat.shown(),
            EventKind::Cheer => Some(self.cheers.turn(now, seconds)?.shown()),
            EventKind::Subscription => Some(self.subscriptions.turn(now, seconds)?.shown()),
            EventKind::Follow => Some(self.follows.turn(now, seconds)?.shown()),
            EventKind::Raid => Some(self.raids.turn(now, seconds)?.shown()),
        }
    }
}

#[cfg(test)]
mod tests {
    use starvizion_streaming::{AGE_LIMIT, SHOWING_SECONDS};

    use super::*;
    use crate::event::SubscriptionKind;

    fn value<'a>(feed: &'a ChatFeed, name: &str) -> FieldValue<'a> {
        feed.field(name, 0.0, SHOWING_SECONDS).unwrap()
    }

    fn cheer(author: &str) -> Event {
        Event::Cheer(Cheer {
            author: author.to_owned(),
            message: "o7".to_owned(),
            bits: 100,
        })
    }

    #[test]
    fn every_item_of_the_node_has_a_field_that_is_empty_at_first() {
        let feed = ChatFeed::default();
        for item in crate::description().items() {
            let empty = match value(&feed, &item.id) {
                FieldValue::Text(text) => text.is_empty() || item.id == "status",
                FieldValue::Number(number) => {
                    number
                        == if item.id.ends_with(".age") {
                            AGE_LIMIT
                        } else {
                            0.0
                        }
                }
                FieldValue::Boolean(on) => !on,
                FieldValue::Colour(_) => false,
            };
            assert!(empty, "{} is {:?}", item.id, value(&feed, &item.id));
        }
        for wrong in ["chat.bits", "follow.message", "ban.author", "nothing"] {
            assert_eq!(feed.field(wrong, 0.0, 5.0), None, "{wrong}");
        }
    }

    #[test]
    fn only_chat_lines_are_in_the_history() {
        let mut feed = ChatFeed::default();
        for (author, text) in [("Ann", "hi"), ("Bo", "o7")] {
            let (author, text) = (author.to_owned(), text.to_owned());
            feed.receive(Event::Chat { author, text }, 0.0);
        }
        feed.receive(cheer("Cy"), 0.0);
        assert_eq!(feed.history(5), "Ann: hi\nBo: o7");
        assert_eq!(value(&feed, "chat.author"), FieldValue::Text("Bo"));
        assert_eq!(value(&feed, "chat.count"), FieldValue::Number(2.0));
        assert_eq!(value(&feed, "cheer.bits"), FieldValue::Number(100.0));
    }

    #[test]
    fn a_kind_takes_turns_and_does_not_hold_up_another() {
        let mut feed = ChatFeed::default();
        feed.receive(cheer("Ann"), 0.0);
        feed.receive(cheer("Bo"), 0.0);
        let author = "Cy".to_owned();
        feed.receive(Event::Follow { author }, 1.0);
        let read = |name, now| feed.field(name, now, 5.0).unwrap();
        assert_eq!(read("cheer.author", 4.0), FieldValue::Text("Ann"));
        assert_eq!(read("cheer.waiting", 4.0), FieldValue::Number(1.0));
        assert_eq!(read("cheer.author", 5.0), FieldValue::Text("Bo"));
        assert_eq!(read("cheer.showing", 9.0), FieldValue::Boolean(true));
        assert_eq!(read("cheer.showing", 10.0), FieldValue::Boolean(false));
        assert_eq!(read("follow.author", 4.0), FieldValue::Text("Cy"));
        assert_eq!(read("follow.age", 4.0), FieldValue::Number(3.0));
        assert_eq!(read("raid.count", 4.0), FieldValue::Number(0.0));
    }

    #[test]
    fn fifty_gifts_at_once_are_one_event() {
        let mut feed = ChatFeed::default();
        let gifts = Subscription {
            author: "Ann".to_owned(),
            kind: SubscriptionKind::Gifted,
            tier: Some(Tier::One),
            months: 0,
            gifts: 50,
            message: String::new(),
        };
        feed.receive(Event::Subscription(gifts), 0.0);
        let expected = [
            ("subscription.author", FieldValue::Text("Ann")),
            ("subscription.kind", FieldValue::Text("gifted")),
            ("subscription.tier", FieldValue::Text("Tier 1")),
            ("subscription.gifts", FieldValue::Number(50.0)),
            ("subscription.count", FieldValue::Number(1.0)),
            ("subscription.waiting", FieldValue::Number(0.0)),
        ];
        for (name, expected) in expected {
            assert_eq!(value(&feed, name), expected, "{name}");
        }
    }

    #[test]
    fn a_raid_says_who_came_with_how_many() {
        let mut feed = ChatFeed::default();
        let raid = Raid {
            author: "Ann".to_owned(),
            viewers: 240,
        };
        feed.receive(Event::Raid(raid), 0.0);
        assert_eq!(value(&feed, "raid.author"), FieldValue::Text("Ann"));
        assert_eq!(value(&feed, "raid.viewers"), FieldValue::Number(240.0));
    }
}
