//! The streaming plugins built into StarVizion, in the order Input sources shows them: YouTube, Twitch, and the
//! chats of both as one.

use starvizion_provider_api::Description;
use starvizion_streaming::Platform;

use crate::folders::Folders;
use crate::mixed_chat::StreamingChat;
use crate::plugins::{self, Control, Plugin, State};
use crate::twitch_chat::TwitchChat;
use crate::youtube_chat::YouTubeChat;

pub struct Streams {
    /// Each is connected only when the streamer asks.
    pub youtube: YouTubeChat,
    pub twitch: TwitchChat,
    mixed: StreamingChat,
}

/// All of them as the graph and running Vizlets read them, now.
pub struct StreamsNow<'a> {
    youtube: plugins::YouTube<'a>,
    twitch: plugins::Twitch<'a>,
    mixed: plugins::Mixed<'a>,
}

impl Streams {
    /// With their saved settings.
    pub fn load(folders: &Folders) -> Streams {
        Streams {
            youtube: YouTubeChat::load(folders),
            twitch: TwitchChat::load(folders),
            mixed: StreamingChat::default(),
        }
    }

    /// None of them connected, and nowhere to save.
    #[cfg(test)]
    pub fn for_tests() -> Streams {
        Streams {
            youtube: YouTubeChat::for_tests(),
            twitch: TwitchChat::for_tests(),
            mixed: StreamingChat::default(),
        }
    }

    pub fn descriptions(&self) -> [&Description; 3] {
        [
            Control::description(&self.youtube),
            Control::description(&self.twitch),
            Control::description(&self.mixed),
        ]
    }

    /// Takes what their connections reported since the last frame. Never blocks.
    pub fn drain(&mut self) {
        self.youtube.drain();
        self.twitch.drain();
        self.mix();
    }

    /// Hands the new chat lines of each platform on to the mixed chat, made-up ones too: after each frame's drain,
    /// and after Input sources, where some may have been tried.
    pub fn mix(&mut self) {
        let is_connected = |plugin: &dyn Control| plugin.status().state == State::Connected;
        let (youtube, twitch) = (is_connected(&self.youtube), is_connected(&self.twitch));
        let lines = self.youtube.take_new_lines();
        self.mixed.take(Platform::YouTube, lines, youtube);
        let lines = self.twitch.take_new_lines();
        self.mixed.take(Platform::Twitch, lines, twitch);
    }

    pub fn now(&self) -> StreamsNow<'_> {
        StreamsNow {
            youtube: self.youtube.plugin(),
            twitch: self.twitch.plugin(),
            mixed: self.mixed.plugin(),
        }
    }

    /// As Input sources shows and drives them.
    pub fn controls(&mut self) -> [&mut dyn Control; 3] {
        [&mut self.youtube, &mut self.twitch, &mut self.mixed]
    }
}

impl StreamsNow<'_> {
    pub fn plugins(&self) -> [&dyn Plugin; 3] {
        [&self.youtube, &self.twitch, &self.mixed]
    }
}
