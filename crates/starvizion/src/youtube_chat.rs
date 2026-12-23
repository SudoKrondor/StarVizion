//! The YouTube chat data source (D31): its settings, its connection while one is open, and the
//! fields it feeds. The Signals panel's YouTube tab shows and edits it.

use std::time::Instant;

use crate::settings_file::LatestSave;
use crate::sources::SourceFeeds;

use eframe::egui;
use serde::{Deserialize, Serialize};
use starvizion_youtube::{
    ChatConnection, ChatEvent, ChatFeed, ChatMessage, ChatStatus, EndReason, Membership,
    MembershipKind, Settings, SuperChat,
};

use crate::settings_file;

/// The settings file, `youtube.json` (D31). It holds the API key, so it is kept out of the User
/// Library, which users share.
const SETTINGS_FILE: &str = "youtube.json";

/// The settings as stored.
#[derive(Serialize, Deserialize)]
struct StoredSettings {
    api_key: String,
    stream: String,
}

pub struct YouTubeChat {
    /// What the tab's fields edit. Saved when the pilot connects.
    pub settings: Settings,
    /// Whether the tab shows the key instead of dots.
    pub show_key: bool,
    /// Saves the settings, or says why there is nowhere to save them.
    settings_save: LatestSave<StoredSettings>,
    connection: Option<ChatConnection>,
    feed: ChatFeed,
    /// The feed's clock: every event is timed from here, for `age` and `showing` (D53).
    started: Instant,
    /// How many of each made-up event were tried, to cycle through the examples.
    tried: Tried,
    /// The tab's form for typing a made-up event.
    pub test: TestEvent,
}

#[derive(Debug, Default)]
struct Tried {
    chat: usize,
    super_chat: usize,
    membership: usize,
}

/// A made-up event typed in the YouTube tab, to try a Vizlet with exactly this text.
#[derive(Debug)]
pub struct TestEvent {
    pub kind: TestKind,
    pub author: String,
    pub message: String,
    /// A Super Chat's amount, as a viewer would see it.
    pub amount: String,
    /// A Super Chat's colour tier, 1 to 7.
    pub tier: u32,
    pub membership: MembershipKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestKind {
    Chat,
    SuperChat,
    Membership,
}

impl Default for TestEvent {
    fn default() -> TestEvent {
        TestEvent {
            kind: TestKind::Chat,
            author: "StarVizion test".to_owned(),
            message: String::new(),
            amount: "$5.00".to_owned(),
            tier: 2,
            membership: MembershipKind::NewMember,
        }
    }
}

impl TestEvent {
    /// The chat message it makes.
    pub fn message(&self) -> ChatMessage {
        let author = self.author.trim().to_owned();
        let text = self.message.clone();
        match self.kind {
            TestKind::Chat => ChatMessage::Chat { author, text },
            TestKind::SuperChat => ChatMessage::SuperChat(SuperChat {
                author,
                comment: text,
                amount: self.amount.trim().to_owned(),
                tier: self.tier,
            }),
            TestKind::Membership => ChatMessage::Membership(Membership {
                author,
                kind: self.membership,
                message: text,
            }),
        }
    }
}

/// Made-up chat lines "Try chat line" goes through in turn: short and long, plain and not.
const CHAT_LINES: &[(&str, &str)] = &[
    ("StarVizion test", "o7 Commander!"),
    ("NightOwl", "How long have you been flying this route?"),
    ("Pixel_Pilot", "lol"),
    (
        "A viewer with a long name",
        "This is a much longer chat line, to see how a Vizlet copes when someone writes a \
         whole paragraph about their favourite ship and why it is the best one.",
    ),
    ("Émilie", "Bonne chance ! 🚀"),
];

/// Made-up Super Chats, from the cheapest tier up, one a Super Sticker with no message.
const SUPER_CHATS: &[(&str, &str, &str, u32)] = &[
    (
        "StarVizion test",
        "This is a test Super Chat. o7",
        "$2.00",
        1,
    ),
    ("NightOwl", "Fly safe out there!", "$5.00", 2),
    ("Pixel_Pilot", "", "€10.00", 3),
    (
        "Big Spender",
        "For the fuel bill. Keep streaming!",
        "$50.00",
        5,
    ),
    ("Whale", "Buy yourself a new ship!", "$500.00", 7),
];

/// Made-up membership events, one of each kind and a second new member.
const MEMBERSHIPS: &[(&str, MembershipKind, &str)] = &[
    (
        "StarVizion test",
        MembershipKind::NewMember,
        "Welcome to Pilots!",
    ),
    (
        "NightOwl",
        MembershipKind::Milestone,
        "Member for 12 months",
    ),
    (
        "Big Spender",
        MembershipKind::Gifting,
        "Gifted 5 memberships",
    ),
    (
        "Pixel_Pilot",
        MembershipKind::NewMember,
        "Upgraded to Aces!",
    ),
];

impl YouTubeChat {
    /// Reads the saved settings. If they cannot be read, the tab starts empty and the Output Log
    /// says why.
    pub fn load() -> YouTubeChat {
        let settings_path = settings_file::path(SETTINGS_FILE);
        let stored = settings_path
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|path| settings_file::load::<StoredSettings>(path));
        let settings = match stored {
            Ok(Some(stored)) => Settings {
                api_key: stored.api_key,
                stream: stored.stream,
            },
            Ok(None) => Settings::default(),
            Err(error) => {
                // WHY: the chat is optional; with unreadable settings the pilot types them again,
                // and the next Connect writes a good file over the bad one.
                tracing::error!("the YouTube chat settings were not loaded: {error}");
                Settings::default()
            }
        };
        YouTubeChat {
            settings,
            show_key: false,
            settings_save: LatestSave::new(settings_path, "YouTube chat settings"),
            connection: None,
            feed: ChatFeed::default(),
            started: Instant::now(),
            tried: Tried::default(),
            test: TestEvent::default(),
        }
    }

    /// A chat with nowhere to save its settings, never connected.
    #[cfg(test)]
    pub fn for_tests() -> YouTubeChat {
        YouTubeChat {
            settings: Settings::default(),
            show_key: false,
            settings_save: LatestSave::new(Err("no settings in a test".to_owned()), "test"),
            connection: None,
            feed: ChatFeed::default(),
            started: Instant::now(),
            tried: Tried::default(),
            test: TestEvent::default(),
        }
    }

    pub fn feed(&self) -> &ChatFeed {
        &self.feed
    }

    /// The feed's clock now, in seconds.
    pub fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    /// The data sources as running Vizlets read them.
    pub fn sources(&self) -> SourceFeeds<'_> {
        SourceFeeds {
            youtube: &self.feed,
            youtube_now: self.now(),
        }
    }

    /// True from Connect until Disconnect, or until the connection ends by itself.
    pub fn is_running(&self) -> bool {
        self.connection.is_some()
    }

    /// Saves the settings and starts reading the chat. Every event repaints `context`.
    pub fn connect(&mut self, context: &egui::Context) {
        self.save_settings();
        let repaint = context.clone();
        match ChatConnection::start(self.settings.clone(), move || repaint.request_repaint()) {
            Ok(connection) => {
                tracing::info!(stream = %self.settings.stream, "YouTube chat: connecting");
                self.connection = Some(connection);
            }
            Err(error) => {
                tracing::error!("the YouTube chat thread could not start: {error}");
            }
        }
    }

    pub fn disconnect(&mut self) {
        self.connection = None;
        self.feed.disconnected();
        tracing::info!("YouTube chat: disconnected");
    }

    /// Takes what the connection reported since the last frame. Never blocks.
    pub fn drain(&mut self) {
        let Some(connection) = &self.connection else {
            return;
        };
        let mut ended = false;
        let now = self.started.elapsed().as_secs_f64();
        for event in connection.events() {
            if let ChatEvent::Status(status) = &event {
                log_status(status);
                ended |= matches!(status, ChatStatus::Ended(_));
            }
            self.feed.apply(event, now);
        }
        if ended {
            self.connection = None;
        }
    }

    /// The next made-up chat line, so a Vizlet can be tried without a live stream.
    pub fn try_chat_line(&mut self) {
        let (author, text) = CHAT_LINES[self.tried.chat % CHAT_LINES.len()];
        self.tried.chat += 1;
        self.receive(ChatMessage::Chat {
            author: author.to_owned(),
            text: text.to_owned(),
        });
    }

    /// The next made-up Super Chat, so a Vizlet can be tried without anyone paying for one.
    pub fn try_super_chat(&mut self) {
        let (author, comment, amount, tier) =
            SUPER_CHATS[self.tried.super_chat % SUPER_CHATS.len()];
        self.tried.super_chat += 1;
        self.receive(ChatMessage::SuperChat(SuperChat {
            author: author.to_owned(),
            comment: comment.to_owned(),
            amount: amount.to_owned(),
            tier,
        }));
    }

    /// The next made-up membership event, for the same reason.
    pub fn try_membership(&mut self) {
        let (author, kind, message) = MEMBERSHIPS[self.tried.membership % MEMBERSHIPS.len()];
        self.tried.membership += 1;
        self.receive(ChatMessage::Membership(Membership {
            author: author.to_owned(),
            kind,
            message: message.to_owned(),
        }));
    }

    /// The event typed in the tab's test form.
    pub fn send_test(&mut self) {
        let message = self.test.message();
        self.receive(message);
    }

    /// A made-up message, as if it came from the chat now. Never sent to YouTube.
    fn receive(&mut self, message: ChatMessage) {
        let now = self.now();
        self.feed.receive(message, now);
    }

    fn save_settings(&mut self) {
        let stored = StoredSettings {
            api_key: self.settings.api_key.clone(),
            stream: self.settings.stream.clone(),
        };
        self.settings_save.save(stored);
    }
}

/// Status changes go to the Output Log. The key never does: no status carries it.
fn log_status(status: &ChatStatus) {
    match status {
        ChatStatus::Ended(EndReason::Failed(_)) => tracing::warn!("YouTube chat: {status}"),
        ChatStatus::Reconnecting { .. } => tracing::warn!("YouTube chat: {status}"),
        _ => tracing::info!("YouTube chat: {status}"),
    }
}

#[cfg(test)]
mod tests {
    use starvizion_youtube::FieldValue;

    use super::*;

    fn chat() -> YouTubeChat {
        YouTubeChat::for_tests()
    }

    fn text<'a>(chat: &'a YouTubeChat, name: &str) -> &'a str {
        match chat.feed.field(name, chat.now()) {
            Some(FieldValue::Text(text)) => text,
            other => panic!("{name} is {other:?}"),
        }
    }

    #[test]
    fn each_try_is_the_next_example_and_they_go_round() {
        let mut chat = chat();
        let mut seen = Vec::new();
        for _ in 0..=SUPER_CHATS.len() {
            chat.try_super_chat();
            seen.push(text(&chat, "superchat.amount").to_owned());
        }
        assert_eq!(seen[0], "$2.00");
        assert_eq!(seen[1], "$5.00");
        assert_eq!(seen[SUPER_CHATS.len()], seen[0], "back to the first");
    }

    #[test]
    fn a_tried_event_starts_showing() {
        let mut chat = chat();
        chat.try_chat_line();
        chat.try_membership();
        let now = chat.now();
        let showing = |name| chat.feed.field(name, now);
        assert_eq!(showing("chat.showing"), Some(FieldValue::Boolean(true)));
        assert_eq!(
            showing("membership.showing"),
            Some(FieldValue::Boolean(true))
        );
        assert_eq!(
            showing("superchat.showing"),
            Some(FieldValue::Boolean(false))
        );
    }

    #[test]
    fn the_test_form_sends_what_was_typed() {
        let mut chat = chat();
        chat.test.kind = TestKind::SuperChat;
        chat.test.author = "  Krondor  ".to_owned();
        chat.test.message = "Typed by hand".to_owned();
        chat.test.amount = "¥1,000".to_owned();
        chat.test.tier = 4;
        chat.send_test();
        assert_eq!(text(&chat, "superchat.author"), "Krondor");
        assert_eq!(text(&chat, "superchat.message"), "Typed by hand");
        assert_eq!(text(&chat, "superchat.amount"), "¥1,000");
        let now = chat.now();
        assert_eq!(
            chat.feed.field("superchat.tier", now),
            Some(FieldValue::Number(4.0))
        );
    }
}
