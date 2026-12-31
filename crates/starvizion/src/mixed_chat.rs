//! The Streaming plugin (D111): the chats of YouTube and Twitch as one. It connects to nothing itself.
//! [`crate::streams`] hands it their lines, and Input sources shows it as a [`Control`], from its description.

use std::time::Instant;

use eframe::egui;
use starvizion_provider_api::Description;
use starvizion_streaming::{AnyChatLine, ChatLine, Feed, MixedChat, Platform, SHOWING_SECONDS};

use crate::plugins::{self, Answers, Control, MadeUp, Plugin, State, Status, Trial};

#[derive(Default)]
pub struct StreamingChat {
    chat: Chat,
    /// The platforms that are connected now.
    connected: Vec<Platform>,
}

/// The lines of every platform, on a clock of their own, and made-up ones. The real one has one, and so has each
/// Try it (Refactor 25c).
struct Chat {
    feed: MixedChat,
    /// The feed's clock: every line is timed from here, for `age` and `showing` (D53).
    started: Instant,
    /// How many made-up lines were tried, to cycle through the examples.
    tried: usize,
}

/// Made-up chat lines "Try chat line" goes through in turn, from both platforms.
const CHAT_LINES: &[(Platform, &str, &str)] = &[
    (Platform::YouTube, "NightOwl", "o7 Commander!"),
    (Platform::Twitch, "JunoFlies", "nice run!"),
    (
        Platform::YouTube,
        "Émilie",
        "This is a much longer chat line, to see how a Vizlet copes when someone writes a \
         whole paragraph about their favourite ship and why it is the best one.",
    ),
    (Platform::Twitch, "mossy_rock", "gg 🚀"),
];

impl Default for Chat {
    fn default() -> Chat {
        Chat {
            feed: MixedChat::default(),
            started: Instant::now(),
            tried: 0,
        }
    }
}

impl Chat {
    /// The feed's clock now, in seconds.
    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn read(&self) -> plugins::Mixed<'_> {
        plugins::Mixed {
            feed: &self.feed,
            now: self.now(),
        }
    }

    fn receive(&mut self, platform: Platform, line: ChatLine) {
        let now = self.now();
        self.feed.add(platform, line, now);
    }
}

/// A chat that has received each of its made-up lines but the last just now, for the picture on a template's card.
pub fn examples() -> impl Trial {
    let mut chat = Chat::default();
    for _ in 1..CHAT_LINES.len() {
        chat.try_event("chat");
    }
    chat
}

impl MadeUp for MixedChat {
    fn trial() -> Box<dyn Trial> {
        Box::new(Chat::default())
    }
}

impl Trial for Chat {
    fn try_event(&mut self, id: &str) {
        if id != "chat" {
            tracing::error!("Streaming has no Try button \"{id}\"");
            return;
        }
        let (platform, author, message) = CHAT_LINES[self.tried % CHAT_LINES.len()];
        self.tried += 1;
        let line = ChatLine {
            author: author.to_owned(),
            message: message.to_owned(),
        };
        self.receive(platform, line);
    }

    fn plugin(&self) -> Box<dyn Plugin + '_> {
        Box::new(self.read())
    }
}

impl StreamingChat {
    /// The plugin as the graph and running Vizlets read it, now.
    pub fn plugin(&self) -> plugins::Mixed<'_> {
        self.chat.read()
    }

    /// Takes the new `lines` of `platform`, and whether that is connected.
    pub fn take(
        &mut self,
        platform: Platform,
        lines: impl Iterator<Item = ChatLine>,
        is_connected: bool,
    ) {
        for line in lines {
            self.chat.receive(platform, line);
        }
        self.connected.retain(|&other| other != platform);
        if is_connected {
            self.connected.push(platform);
        }
    }
}

impl Control for StreamingChat {
    fn description(&self) -> &Description {
        MixedChat::description()
    }

    fn status(&self) -> Status {
        let (words, state) = match self.connected.as_slice() {
            [] => (
                "Not connected. Go live with the YouTube or the Twitch icon.".to_owned(),
                State::Off,
            ),
            [one] => {
                let mut all = Platform::ALL.into_iter();
                let other = all
                    .find(|platform| platform != one)
                    .map_or("", Platform::label);
                let words = format!("{} is connected, {other} is not.", one.label());
                (words, State::Connected)
            }
            _ => (
                "YouTube and Twitch are connected.".to_owned(),
                State::Connected,
            ),
        };
        Status { words, state }
    }

    fn is_running(&self) -> bool {
        false
    }

    fn input(&mut self, _: &str) -> Option<&mut String> {
        None
    }

    fn input_problem(&self, _: &str) -> Option<String> {
        None
    }

    fn not_ready(&self) -> Option<String> {
        Some("Go live with the YouTube or the Twitch icon".to_owned())
    }

    fn connect(&mut self, _: &egui::Context) {}

    fn disconnect(&mut self) {}

    fn try_event(&mut self, id: &str) {
        self.chat.try_event(id);
    }

    fn send(&mut self, form: &str, answers: &Answers) {
        if form != "chat" {
            tracing::error!("Streaming has no form \"{form}\"");
            return;
        }
        let picked = answers.choice("platform");
        let mut all = Platform::ALL.into_iter();
        let platform = all.find(|platform| Some(platform.id()) == picked);
        let line = ChatLine {
            author: answers.text("author").trim().to_owned(),
            message: answers.text("message").to_owned(),
        };
        self.chat
            .receive(platform.unwrap_or(Platform::YouTube), line);
    }

    fn is_counting(&self) -> bool {
        let now = self.chat.now();
        self.chat
            .feed
            .is_counting(AnyChatLine, now, SHOWING_SECONDS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::Answer;

    #[test]
    fn it_says_which_platforms_are_connected() {
        let mut streaming = StreamingChat::default();
        let mut words = |platform, is_connected| {
            streaming.take(platform, std::iter::empty(), is_connected);
            (streaming.status().words, streaming.status().state)
        };
        use Platform::{Twitch, YouTube};
        assert_eq!(words(YouTube, false).1, State::Off);
        let one = "Twitch is connected, YouTube is not.".to_owned();
        assert_eq!(words(Twitch, true), (one, State::Connected));
        let both = "YouTube and Twitch are connected.".to_owned();
        assert_eq!(words(YouTube, true), (both, State::Connected));
        let one = "YouTube is connected, Twitch is not.".to_owned();
        assert_eq!(words(Twitch, false), (one, State::Connected));
    }

    #[test]
    fn a_typed_line_comes_from_the_platform_picked_and_tried_ones_from_both() {
        let mut streaming = StreamingChat::default();
        let connection = MixedChat::description().connection.as_ref().unwrap();
        let mut answers = Answers::first(&connection.forms[0]);
        *answers.get_mut("message").unwrap() = Answer::Text("o7".to_owned());
        *answers.get_mut("platform").unwrap() = Answer::Choice("twitch".to_owned());
        streaming.send("chat", &answers);
        assert_eq!(streaming.chat.feed.history(1), "TW StarVizion test: o7");
        for _ in 0..2 {
            Control::try_event(&mut streaming, "chat");
        }
        let tried = "YT NightOwl: o7 Commander!\nTW JunoFlies: nice run!";
        assert_eq!(streaming.chat.feed.history(2), tried);
        assert!(streaming.is_counting());
    }
}
