//! The YouTube chat plugin (D31, D83): its settings, its connection while one is open, and the
//! items it feeds. Input sources shows and drives it as a [`Control`], from its description.

use std::time::Instant;

use crate::folders::Folders;
use crate::plugins::{self, Answers, Control, MadeUp, Plugin, State, Status, Trial};
use crate::settings_file::LatestSave;

use eframe::egui;
use serde::{Deserialize, Serialize};
use starvizion_provider_api::Description;
use starvizion_streaming::{ChatLine, Feed, SHOWING_SECONDS};
use starvizion_youtube::{
    ChatConnection, ChatEvent, ChatFeed, ChatMessage, ChatStatus, EndReason, EventKind, Membership,
    MembershipKind, Settings, SuperChat, video_id,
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
    /// What the connection's boxes edit. Saved when the pilot connects.
    settings: Settings,
    /// Saves the settings, or says why there is nowhere to save them.
    settings_save: LatestSave<StoredSettings>,
    connection: Option<ChatConnection>,
    chat: Chat,
}

/// What a chat has received, on a clock of its own, and its made-up events. The real one has one, and so
/// has each Try it (Refactor 25c).
pub struct Chat {
    feed: ChatFeed,
    /// The feed's clock: every event is timed from here, for `age` and `showing` (D53).
    started: Instant,
    /// How many of each made-up event were tried, to cycle through the examples.
    tried: Tried,
}

#[derive(Debug, Default)]
struct Tried {
    chat: usize,
    super_chat: usize,
    membership: usize,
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

impl Default for Chat {
    fn default() -> Chat {
        Chat {
            feed: ChatFeed::default(),
            started: Instant::now(),
            tried: Tried::default(),
        }
    }
}

impl Chat {
    /// The feed's clock now, in seconds.
    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    /// The plugin with what this chat has received, now.
    fn read(&self) -> plugins::YouTube<'_> {
        plugins::YouTube {
            feed: &self.feed,
            now: self.now(),
        }
    }

    /// The next made-up chat line, so a Vizlet can be tried without a live stream.
    fn try_chat_line(&mut self) {
        let (author, text) = CHAT_LINES[self.tried.chat % CHAT_LINES.len()];
        self.tried.chat += 1;
        self.receive(ChatMessage::Chat {
            author: author.to_owned(),
            text: text.to_owned(),
        });
    }

    /// The next made-up Super Chat, so a Vizlet can be tried without anyone paying for one.
    fn try_super_chat(&mut self) {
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
    fn try_membership(&mut self) {
        let (author, kind, message) = MEMBERSHIPS[self.tried.membership % MEMBERSHIPS.len()];
        self.tried.membership += 1;
        self.receive(ChatMessage::Membership(Membership {
            author: author.to_owned(),
            kind,
            message: message.to_owned(),
        }));
    }

    /// A made-up message, as if it came from the chat now. Never sent to YouTube.
    fn receive(&mut self, message: ChatMessage) {
        let now = self.now();
        self.feed.receive(message, now);
    }
}

/// How many of each made-up event [`examples`] has: a few lines of chat, and a Super Chat with two waiting.
const EXAMPLE_LINES: usize = 3;
const EXAMPLE_SUPER_CHATS: usize = 3;

/// A chat that has received a few of its made-up events just now, for the picture on a template's card.
pub fn examples() -> impl Trial {
    let mut chat = Chat::default();
    for _ in 0..EXAMPLE_LINES {
        chat.try_chat_line();
    }
    for _ in 0..EXAMPLE_SUPER_CHATS {
        chat.try_super_chat();
    }
    chat
}

impl MadeUp for ChatFeed {
    fn trial() -> Box<dyn Trial> {
        Box::new(Chat::default())
    }
}

impl Trial for Chat {
    fn try_event(&mut self, id: &str) {
        match id {
            "chat" => self.try_chat_line(),
            "superchat" => self.try_super_chat(),
            "membership" => self.try_membership(),
            _ => tracing::error!("YouTube has no Try button \"{id}\""),
        }
    }

    fn plugin(&self) -> Box<dyn Plugin + '_> {
        Box::new(self.read())
    }
}

impl YouTubeChat {
    /// Reads the saved settings. If they cannot be read, the tab starts empty and the Output Log
    /// says why.
    pub fn load(folders: &Folders) -> YouTubeChat {
        let settings_path = folders.settings_file(SETTINGS_FILE);
        let stored = settings_file::load::<StoredSettings>(&settings_path);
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
            settings_save: LatestSave::new(Ok(settings_path), "YouTube chat settings"),
            connection: None,
            chat: Chat::default(),
        }
    }

    /// A chat with nowhere to save its settings, never connected.
    #[cfg(test)]
    pub fn for_tests() -> YouTubeChat {
        YouTubeChat {
            settings: Settings::default(),
            settings_save: LatestSave::new(Err("no settings in a test".to_owned()), "test"),
            connection: None,
            chat: Chat::default(),
        }
    }

    #[cfg(test)]
    pub fn feed(&self) -> &ChatFeed {
        &self.chat.feed
    }

    /// The feed's clock now, in seconds.
    pub fn now(&self) -> f64 {
        self.chat.now()
    }

    /// The plugin as the graph and running Vizlets read it, now.
    pub fn plugin(&self) -> plugins::YouTube<'_> {
        self.chat.read()
    }

    /// The chat lines since the last time this was asked, made-up ones too, for the mixed chat.
    pub fn take_new_lines(&mut self) -> impl Iterator<Item = ChatLine> + use<> {
        self.chat.feed.take_new_lines()
    }

    /// Takes what the connection reported since the last frame. Never blocks.
    pub fn drain(&mut self) {
        let Some(connection) = &self.connection else {
            return;
        };
        let mut ended = false;
        let now = self.chat.now();
        for event in connection.events() {
            if let ChatEvent::Status(status) = &event {
                log_status(status);
                ended |= matches!(status, ChatStatus::Ended(_));
            }
            self.chat.feed.apply(event, now);
        }
        if ended {
            self.connection = None;
        }
    }

    /// The made-up event of the form `form`, as typed. Never sent to YouTube.
    fn send_typed(&mut self, form: &str, answers: &Answers) {
        let author = answers.text("author").trim().to_owned();
        let text = answers.text("message").to_owned();
        let message = match form {
            "chat" => ChatMessage::Chat { author, text },
            "superchat" => ChatMessage::SuperChat(SuperChat {
                author,
                comment: text,
                amount: answers.text("amount").trim().to_owned(),
                tier: u32::from(answers.number("tier").unwrap_or(1)),
            }),
            "membership" => ChatMessage::Membership(Membership {
                author,
                kind: membership_kind(answers.choice("kind")),
                message: text,
            }),
            _ => {
                tracing::error!("YouTube has no form \"{form}\"");
                return;
            }
        };
        self.chat.receive(message);
    }

    fn save_settings(&mut self) {
        let stored = StoredSettings {
            api_key: self.settings.api_key.clone(),
            stream: self.settings.stream.clone(),
        };
        self.settings_save.save(stored);
    }
}

/// The kind of membership a form's choice names; a new member for none.
fn membership_kind(choice: Option<&str>) -> MembershipKind {
    match choice {
        Some("milestone") => MembershipKind::Milestone,
        Some("gifting") => MembershipKind::Gifting,
        _ => MembershipKind::NewMember,
    }
}

impl Control for YouTubeChat {
    fn description(&self) -> &Description {
        starvizion_youtube::description()
    }

    fn status(&self) -> Status {
        let status = self.chat.feed.status();
        let state = match status {
            ChatStatus::Off
            | ChatStatus::Ended(EndReason::StreamOffline | EndReason::ChatEnded) => State::Off,
            ChatStatus::LookingUp | ChatStatus::Reconnecting { .. } => State::Busy,
            ChatStatus::Connected => State::Connected,
            ChatStatus::Ended(EndReason::Failed(_)) => State::Failed,
        };
        Status {
            words: status.to_string(),
            state,
        }
    }

    fn is_running(&self) -> bool {
        self.connection.is_some()
    }

    fn input(&mut self, id: &str) -> Option<&mut String> {
        match id {
            "api_key" => Some(&mut self.settings.api_key),
            "stream" => Some(&mut self.settings.stream),
            _ => None,
        }
    }

    fn input_problem(&self, id: &str) -> Option<String> {
        let stream = self.settings.stream.trim();
        let wrong = id == "stream" && !stream.is_empty() && video_id(stream).is_none();
        wrong.then(|| "Not a YouTube video address or id.".to_owned())
    }

    fn not_ready(&self) -> Option<String> {
        let ready =
            !self.settings.api_key.trim().is_empty() && video_id(&self.settings.stream).is_some();
        (!ready).then(|| "Enter an API key and your stream's address first".to_owned())
    }

    /// Saves the settings first.
    fn connect(&mut self, context: &egui::Context) {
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

    fn disconnect(&mut self) {
        self.connection = None;
        self.chat.feed.disconnected();
        tracing::info!("YouTube chat: disconnected");
    }

    fn try_event(&mut self, id: &str) {
        self.chat.try_event(id);
    }

    fn send(&mut self, form: &str, answers: &Answers) {
        self.send_typed(form, answers);
    }

    fn is_counting(&self) -> bool {
        let now = self.now();
        let kinds = [EventKind::Chat, EventKind::SuperChat, EventKind::Membership];
        kinds
            .iter()
            .any(|&kind| self.chat.feed.is_counting(kind, now, SHOWING_SECONDS))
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
    use starvizion_streaming::FieldValue;

    use super::*;
    use crate::plugins::Answer;

    fn chat() -> YouTubeChat {
        YouTubeChat::for_tests()
    }

    fn text<'a>(chat: &'a YouTubeChat, name: &str) -> &'a str {
        match chat.feed().field(name, chat.now(), SHOWING_SECONDS) {
            Some(FieldValue::Text(text)) => text,
            other => panic!("{name} is {other:?}"),
        }
    }

    #[test]
    fn each_try_is_the_next_example_and_they_go_round() {
        let mut chat = chat();
        for _ in 0..=SUPER_CHATS.len() {
            chat.chat.try_super_chat();
        }
        assert_eq!(text(&chat, "superchat.amount"), "$2.00", "the rest wait");
        // WHY: half a second into each turn, as they were not all tried at the same moment.
        let amounts: Vec<_> = (0..=SUPER_CHATS.len())
            .map(|turn| chat.now() + turn as f64 * SHOWING_SECONDS + 0.5)
            .map(|now| chat.feed().field("superchat.amount", now, SHOWING_SECONDS))
            .collect();
        assert_eq!(amounts[1], Some(FieldValue::Text("$5.00")));
        assert_eq!(amounts[SUPER_CHATS.len()], amounts[0], "back to the first");
    }

    #[test]
    fn a_tried_event_starts_showing() {
        let mut chat = chat();
        chat.chat.try_chat_line();
        chat.chat.try_membership();
        let now = chat.now();
        let showing = |name| chat.feed().field(name, now, SHOWING_SECONDS);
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

    /// The answers of YouTube's form `form`, as it starts.
    fn form(form: &str) -> Answers {
        let connection = starvizion_youtube::description().connection.as_ref();
        let forms = &connection.expect("YouTube has a connection").forms;
        Answers::first(forms.iter().find(|each| each.id == form).unwrap())
    }

    fn typed(answers: &mut Answers, id: &str, answer: Answer) {
        *answers.get_mut(id).unwrap() = answer;
    }

    #[test]
    fn every_try_button_and_form_of_its_description_does_something() {
        let mut chat = chat();
        let connection = starvizion_youtube::description()
            .connection
            .as_ref()
            .unwrap();
        for (count, button) in connection.tries.iter().enumerate() {
            chat.try_event(&button.id);
            let counts = ["chat.count", "superchat.count", "membership.count"];
            let now = chat.now();
            let total: f64 = counts
                .iter()
                .map(
                    |count| match chat.feed().field(count, now, SHOWING_SECONDS) {
                        Some(FieldValue::Number(number)) => number,
                        other => panic!("{count} is {other:?}"),
                    },
                )
                .sum();
            assert_eq!(total, (count + 1) as f64, "{}", button.id);
        }
        for each in &connection.forms {
            chat.send(&each.id, &form(&each.id));
        }
        let now = chat.now();
        assert_eq!(
            chat.feed()
                .field("membership.waiting", now, SHOWING_SECONDS),
            Some(FieldValue::Number(1.0)),
            "the typed one waits behind the tried one"
        );
    }

    #[test]
    fn a_membership_form_sends_the_kind_picked() {
        let mut chat = chat();
        let mut answers = form("membership");
        typed(&mut answers, "kind", Answer::Choice("gifting".to_owned()));
        chat.send("membership", &answers);
        assert_eq!(text(&chat, "membership.kind"), "gifting");
    }

    #[test]
    fn connect_waits_for_a_key_and_a_video_address() {
        let mut chat = chat();
        assert!(chat.not_ready().is_some());
        *chat.input("api_key").unwrap() = "key".to_owned();
        *chat.input("stream").unwrap() = "not an address".to_owned();
        assert!(chat.input_problem("stream").is_some());
        assert!(chat.not_ready().is_some());
        *chat.input("stream").unwrap() = "https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_owned();
        assert_eq!(chat.input_problem("stream"), None);
        assert_eq!(chat.not_ready(), None);
        assert_eq!(chat.status().state, State::Off);
    }

    #[test]
    fn the_test_form_sends_what_was_typed() {
        let mut chat = chat();
        let mut answers = form("superchat");
        typed(
            &mut answers,
            "author",
            Answer::Text("  Krondor  ".to_owned()),
        );
        typed(
            &mut answers,
            "message",
            Answer::Text("Typed by hand".to_owned()),
        );
        typed(&mut answers, "amount", Answer::Text("¥1,000".to_owned()));
        typed(&mut answers, "tier", Answer::Number(4));
        chat.send("superchat", &answers);
        assert_eq!(text(&chat, "superchat.author"), "Krondor");
        assert_eq!(text(&chat, "superchat.message"), "Typed by hand");
        assert_eq!(text(&chat, "superchat.amount"), "¥1,000");
        let now = chat.now();
        assert_eq!(
            chat.feed().field("superchat.tier", now, SHOWING_SECONDS),
            Some(FieldValue::Number(4.0))
        );
    }
}
