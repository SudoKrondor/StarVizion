//! The Twitch plugin (D83, D111): the streamer's account, its connection while one is open, and the items it
//! feeds. Input sources shows and drives it as a [`Control`], from its description.

use std::time::Instant;

use eframe::egui;
use serde::{Deserialize, Serialize};
use starvizion_provider_api::Description;
use starvizion_streaming::{ChatLine, Feed, SHOWING_SECONDS};
use starvizion_twitch::{
    ChatConnection, ChatEvent, ChatFeed, ChatStatus, Cheer, Event, EventKind, Raid, SignIn,
    Subscription, SubscriptionKind, Tier,
};

use crate::browser;
use crate::folders::Folders;
use crate::plugins::{self, Account, Answers, Control, MadeUp, Plugin, State, Status, Trial};
use crate::settings_file::{self, LatestSave};

/// The settings file, `twitch.json` (D111). It holds the keys to the streamer's account, so it is kept out of the
/// database, which backups copy.
const SETTINGS_FILE: &str = "twitch.json";

/// The settings as stored.
#[derive(Serialize, Deserialize)]
struct StoredSettings {
    /// `None` once the streamer has signed out.
    sign_in: Option<SignIn>,
}

pub struct TwitchChat {
    /// `None` until the streamer has signed in.
    sign_in: Option<SignIn>,
    /// Saves the sign-in, or says why there is nowhere to save it.
    settings_save: LatestSave<StoredSettings>,
    /// Tells Twitch that a sign-in is no longer used.
    revoke: fn(SignIn),
    connection: Option<ChatConnection>,
    chat: Chat,
}

/// What came in from Twitch, on a clock of its own, and its made-up events. The real one has one, and so has
/// each Try it (Refactor 25c).
struct Chat {
    feed: ChatFeed,
    /// The feed's clock: every event is timed from here, for `age` and `showing` (D53).
    started: Instant,
    /// How many of each made-up event were tried, to cycle through the examples.
    tried: Tried,
}

#[derive(Debug, Default)]
struct Tried {
    chat: usize,
    cheer: usize,
    subscription: usize,
    follow: usize,
    raid: usize,
}

/// Made-up chat lines "Try chat line" goes through in turn: short and long, plain and not.
const CHAT_LINES: &[(&str, &str)] = &[
    ("starvizion_test", "o7 Commander!"),
    (
        "LongRangeLarry",
        "how long have you been flying this route?",
    ),
    ("JunoFlies", "nice run!"),
    (
        "a_viewer_with_a_long_name",
        "This is a much longer chat line, to see how a Vizlet copes when someone writes a \
         whole paragraph about their favourite ship and why it is the best one.",
    ),
    ("mossy_rock", "gg 🚀"),
];

/// Made-up cheers, one of bits alone.
const CHEERS: &[(&str, &str, u32)] = &[
    ("starvizion_test", "This is a test cheer. o7", 100),
    ("JunoFlies", "", 50),
    ("mossy_rock", "For the hull repairs", 500),
    ("LongRangeLarry", "Buy yourself a new ship!", 10_000),
];

/// Made-up subscriptions, one of each kind and a second gift, larger: who, kind, tier, months, gifts and message.
const SUBSCRIPTIONS: &[(&str, SubscriptionKind, Tier, u32, u32, &str)] = &[
    (
        "starvizion_test",
        SubscriptionKind::New,
        Tier::One,
        1,
        0,
        "Glad to be here!",
    ),
    (
        "JunoFlies",
        SubscriptionKind::Renewed,
        Tier::Prime,
        12,
        0,
        "A whole year already",
    ),
    ("mossy_rock", SubscriptionKind::Gifted, Tier::One, 0, 5, ""),
    (
        "LongRangeLarry",
        SubscriptionKind::Gifted,
        Tier::Three,
        0,
        50,
        "",
    ),
];

/// Made-up followers.
const FOLLOWERS: &[&str] = &["starvizion_test", "JunoFlies", "a_viewer_with_a_long_name"];

/// Made-up raids: the channel, and how many viewers it brings.
const RAIDS: &[(&str, u32)] = &[("starvizion_test", 12), ("LongRangeLarry", 1_450)];

impl Default for Chat {
    fn default() -> Chat {
        Chat {
            feed: ChatFeed::default(),
            started: Instant::now(),
            tried: Tried::default(),
        }
    }
}

/// The next of `examples`, going round, after `tried` of them.
fn next<T: Copy>(examples: &[T], tried: &mut usize) -> T {
    let example = examples[*tried % examples.len()];
    *tried += 1;
    example
}

impl Chat {
    /// The feed's clock now, in seconds.
    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    /// The plugin with what this chat has received, now.
    fn read(&self) -> plugins::Twitch<'_> {
        plugins::Twitch {
            feed: &self.feed,
            now: self.now(),
        }
    }

    /// The next made-up event of the Try button `id`, so a Vizlet can be tried without a stream.
    fn example(&mut self, id: &str) -> Option<Event> {
        let tried = &mut self.tried;
        Some(match id {
            "chat" => {
                let (author, text) = next(CHAT_LINES, &mut tried.chat);
                Event::Chat {
                    author: author.to_owned(),
                    text: text.to_owned(),
                }
            }
            "cheer" => {
                let (author, message, bits) = next(CHEERS, &mut tried.cheer);
                Event::Cheer(Cheer {
                    author: author.to_owned(),
                    message: message.to_owned(),
                    bits,
                })
            }
            "subscription" => {
                let (author, kind, tier, months, gifts, message) =
                    next(SUBSCRIPTIONS, &mut tried.subscription);
                Event::Subscription(Subscription {
                    author: author.to_owned(),
                    kind,
                    tier: Some(tier),
                    months,
                    gifts,
                    message: message.to_owned(),
                })
            }
            "follow" => Event::Follow {
                author: next(FOLLOWERS, &mut tried.follow).to_owned(),
            },
            "raid" => {
                let (author, viewers) = next(RAIDS, &mut tried.raid);
                Event::Raid(Raid {
                    author: author.to_owned(),
                    viewers,
                })
            }
            _ => return None,
        })
    }

    /// A made-up event, as if it came from Twitch now. Never sent there.
    fn receive(&mut self, event: Event) {
        let now = self.now();
        self.feed.receive(event, now);
    }
}

/// How many made-up chat lines [`examples`] has.
const EXAMPLE_LINES: usize = 3;

/// A chat that has received a few of its made-up lines just now, for the picture on a template's card.
pub fn examples() -> impl Trial {
    let mut chat = Chat::default();
    for _ in 0..EXAMPLE_LINES {
        chat.try_event("chat");
    }
    chat
}

/// The made-up event of the form `form`, as typed.
fn typed(form: &str, answers: &Answers) -> Option<Event> {
    let author = answers.text("author").trim().to_owned();
    let message = answers.text("message").to_owned();
    let number = |id| u32::from(answers.number(id).unwrap_or_default());
    Some(match form {
        "chat" => Event::Chat {
            author,
            text: message,
        },
        "cheer" => Event::Cheer(Cheer {
            author,
            message,
            bits: number("bits"),
        }),
        "subscription" => {
            let kind = match answers.choice("kind") {
                Some("renewed") => SubscriptionKind::Renewed,
                Some("gifted") => SubscriptionKind::Gifted,
                _ => SubscriptionKind::New,
            };
            // WHY: as Twitch has it: gifts have no months, and the others no gifts.
            let (months, gifts) = match kind {
                SubscriptionKind::Gifted => (0, number("gifts")),
                SubscriptionKind::New | SubscriptionKind::Renewed => (number("months"), 0),
            };
            Event::Subscription(Subscription {
                author,
                kind,
                tier: Some(match answers.choice("tier") {
                    Some("2") => Tier::Two,
                    Some("3") => Tier::Three,
                    Some("prime") => Tier::Prime,
                    _ => Tier::One,
                }),
                months,
                gifts,
                message,
            })
        }
        "follow" => Event::Follow { author },
        "raid" => Event::Raid(Raid {
            author,
            viewers: number("viewers"),
        }),
        _ => return None,
    })
}

impl MadeUp for ChatFeed {
    fn trial() -> Box<dyn Trial> {
        Box::new(Chat::default())
    }
}

impl Trial for Chat {
    fn try_event(&mut self, id: &str) {
        match self.example(id) {
            Some(event) => self.receive(event),
            None => tracing::error!("Twitch has no Try button \"{id}\""),
        }
    }

    fn plugin(&self) -> Box<dyn Plugin + '_> {
        Box::new(self.read())
    }
}

impl TwitchChat {
    /// Reads the saved sign-in. If it cannot be read, the streamer signs in again, and the Output Log says why.
    pub fn load(folders: &Folders) -> TwitchChat {
        let path = folders.settings_file(SETTINGS_FILE);
        let stored = settings_file::load::<StoredSettings>(&path);
        let sign_in = stored.unwrap_or_else(|error| {
            // WHY: signing in again writes a good file over the bad one.
            tracing::error!("the Twitch sign-in was not loaded: {error}");
            None
        });
        TwitchChat {
            sign_in: sign_in.and_then(|stored| stored.sign_in),
            settings_save: LatestSave::new(Ok(path), "Twitch sign-in"),
            revoke: starvizion_twitch::revoke,
            connection: None,
            chat: Chat::default(),
        }
    }

    /// The plugin as the graph and running Vizlets read it, now.
    pub fn plugin(&self) -> plugins::Twitch<'_> {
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
        let events: Vec<ChatEvent> = connection.events().collect();
        for event in events {
            if let ChatEvent::Status(ChatStatus::SigningIn { address, .. }) = &event {
                browser::open(address);
            }
            self.take(event);
        }
    }

    fn take(&mut self, event: ChatEvent) {
        match &event {
            ChatEvent::Status(status) => {
                log_status(status);
                if matches!(status, ChatStatus::Ended(_)) {
                    self.connection = None;
                }
            }
            ChatEvent::SignedIn(sign_in) => self.keep(Some(sign_in.clone())),
            ChatEvent::SignedOut => self.keep(None),
            ChatEvent::Event(_) => {}
        }
        let now = self.chat.now();
        self.chat.feed.apply(event, now);
    }

    fn keep(&mut self, sign_in: Option<SignIn>) {
        self.sign_in = sign_in.clone();
        self.settings_save.save(StoredSettings { sign_in });
    }
}

impl Control for TwitchChat {
    fn description(&self) -> &Description {
        starvizion_twitch::description()
    }

    fn status(&self) -> Status {
        let status = self.chat.feed.status();
        let state = match status {
            ChatStatus::Off => State::Off,
            ChatStatus::Connecting
            | ChatStatus::SigningIn { .. }
            | ChatStatus::Reconnecting { .. } => State::Busy,
            ChatStatus::Connected => State::Connected,
            ChatStatus::Ended(_) => State::Failed,
        };
        Status {
            words: status.to_string(),
            state,
        }
    }

    fn is_running(&self) -> bool {
        self.connection.is_some()
    }

    fn input(&mut self, _: &str) -> Option<&mut String> {
        None
    }

    fn input_problem(&self, _: &str) -> Option<String> {
        None
    }

    fn not_ready(&self) -> Option<String> {
        None
    }

    fn account(&self) -> Account {
        if let ChatStatus::SigningIn { code, address } = self.chat.feed.status() {
            return Account::Asked {
                code: code.clone(),
                address: address.clone(),
            };
        }
        let sign_in = self.sign_in.as_ref();
        sign_in.map_or(Account::None, |sign_in| Account::Of(sign_in.login.clone()))
    }

    fn sign_out(&mut self) {
        self.disconnect();
        if let Some(sign_in) = self.sign_in.take() {
            (self.revoke)(sign_in);
        }
        self.keep(None);
        tracing::info!("Twitch: signed out");
    }

    fn connect(&mut self, context: &egui::Context) {
        let repaint = context.clone();
        match ChatConnection::start(self.sign_in.clone(), move || repaint.request_repaint()) {
            Ok(connection) => self.connection = Some(connection),
            Err(error) => tracing::error!("the Twitch thread could not start: {error}"),
        }
    }

    fn disconnect(&mut self) {
        // WHY: a sign-in that was just renewed may still be waiting, and the one before it no longer works.
        self.drain();
        self.connection = None;
        self.chat.feed.disconnected();
        tracing::info!("Twitch: disconnected");
    }

    fn try_event(&mut self, id: &str) {
        self.chat.try_event(id);
    }

    fn send(&mut self, form: &str, answers: &Answers) {
        match typed(form, answers) {
            Some(event) => self.chat.receive(event),
            None => tracing::error!("Twitch has no form \"{form}\""),
        }
    }

    fn is_counting(&self) -> bool {
        let now = self.chat.now();
        let mut kinds = EventKind::ALL.into_iter();
        kinds.any(|kind| self.chat.feed.is_counting(kind, now, SHOWING_SECONDS))
    }
}

/// Status changes go to the Output Log. The code and the keys never do: no status says them.
fn log_status(status: &ChatStatus) {
    match status {
        ChatStatus::Ended(_) | ChatStatus::Reconnecting { .. } => {
            tracing::warn!("Twitch: {status}");
        }
        _ => tracing::info!("Twitch: {status}"),
    }
}

#[cfg(test)]
pub mod tests {
    use starvizion_provider_api::Connection;
    use starvizion_streaming::FieldValue;

    use super::*;
    use crate::plugins::Answer;

    fn connection() -> &'static Connection {
        let connection = starvizion_twitch::description().connection.as_ref();
        connection.expect("Twitch has Try buttons")
    }

    impl TwitchChat {
        /// One with nowhere to save its sign-in, never connected, that tells Twitch nothing.
        pub fn for_tests() -> TwitchChat {
            TwitchChat {
                sign_in: None,
                settings_save: LatestSave::new(Err("no settings in a test".to_owned()), "test"),
                revoke: |_| {},
                connection: None,
                chat: Chat::default(),
            }
        }

        /// As if its connection had reported `event`, without opening a browser.
        pub fn reported(&mut self, event: ChatEvent) {
            self.take(event);
        }
    }

    /// The sign-in of "ann", as it is in the file.
    pub fn sign_in() -> SignIn {
        let saved = r#"{"login": "ann", "access_token": "A", "refresh_token": "R"}"#;
        serde_json::from_str(saved).unwrap()
    }

    fn value<'a>(twitch: &'a TwitchChat, name: &str) -> FieldValue<'a> {
        let chat = &twitch.chat;
        let field = chat.feed.field(name, chat.now(), SHOWING_SECONDS);
        field.unwrap_or_else(|| panic!("no field {name}"))
    }

    #[test]
    fn every_try_button_and_form_of_its_description_does_something() {
        let mut twitch = TwitchChat::for_tests();
        for button in &connection().tries {
            let count = format!("{}.count", button.id);
            assert_eq!(value(&twitch, &count), FieldValue::Number(0.0));
            Control::try_event(&mut twitch, &button.id);
            assert_eq!(value(&twitch, &count), FieldValue::Number(1.0));
        }
        for form in connection().forms.iter().filter(|form| form.id != "chat") {
            twitch.send(&form.id, &Answers::first(form));
            let waiting = format!("{}.waiting", form.id);
            assert_eq!(
                value(&twitch, &waiting),
                FieldValue::Number(1.0),
                "the typed {} waits behind the tried one",
                form.id
            );
        }
        twitch.send("chat", &Answers::first(&connection().forms[0]));
        assert_eq!(value(&twitch, "chat.count"), FieldValue::Number(2.0));
        assert!(twitch.is_counting());
    }

    #[test]
    fn each_try_is_the_next_example_and_they_go_round() {
        let mut twitch = Chat::default();
        let lines: Vec<_> = (0..=CHAT_LINES.len())
            .map(|_| twitch.example("chat"))
            .collect();
        assert_ne!(lines[0], lines[1]);
        assert_eq!(lines[0], lines[CHAT_LINES.len()]);
        assert_eq!(twitch.example("ban"), None);
    }

    #[test]
    fn a_typed_subscription_has_months_or_gifts_but_not_both() {
        let form = connection()
            .forms
            .iter()
            .find(|form| form.id == "subscription");
        let mut answers = Answers::first(form.unwrap());
        let mut set = |id: &str, answer| *answers.get_mut(id).unwrap() = answer;
        set("author", Answer::Text("  Krondor ".to_owned()));
        set("tier", Answer::Choice("prime".to_owned()));
        set("months", Answer::Number(7));
        set("gifts", Answer::Number(20));
        let kinds = [("new", 7, 0), ("renewed", 7, 0), ("gifted", 0, 20)];
        for (kind, months, gifts) in kinds {
            *answers.get_mut("kind").unwrap() = Answer::Choice(kind.to_owned());
            let Some(Event::Subscription(sent)) = typed("subscription", &answers) else {
                panic!("not a subscription");
            };
            assert_eq!((sent.months, sent.gifts), (months, gifts), "{kind}");
            assert_eq!(
                (sent.author.as_str(), sent.tier),
                ("Krondor", Some(Tier::Prime))
            );
            assert_eq!(sent.kind.label(), kind);
        }
    }

    #[test]
    fn a_sign_in_is_kept_over_a_restart_until_the_streamer_signs_out() {
        let folder = crate::settings_file::tests::Folder::new("twitch-sign-in");
        let arguments = ["--data-folder".into(), folder.file().into_os_string()];
        let folders = Folders::from_arguments(arguments.into_iter()).unwrap();
        let load = || {
            let mut twitch = TwitchChat::load(&folders);
            twitch.revoke = |_| {};
            twitch
        };
        let mut twitch = load();
        assert_eq!(twitch.account(), Account::None);
        twitch.reported(ChatEvent::SignedIn(sign_in()));
        drop(twitch);
        let mut twitch = load();
        assert_eq!(twitch.account(), Account::Of("ann".to_owned()));
        twitch.sign_out();
        assert_eq!(twitch.account(), Account::None);
        drop(twitch);
        assert_eq!(load().account(), Account::None);
    }
}
