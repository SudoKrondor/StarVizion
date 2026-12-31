//! The streaming plugins built into StarVizion: YouTube and Twitch, in the order Input sources shows them.

use starvizion_provider_api::Description;

use crate::folders::Folders;
use crate::plugins::{self, Control, Plugin};
use crate::twitch_chat::TwitchChat;
use crate::youtube_chat::YouTubeChat;

pub struct Streams {
    /// Each is connected only when the streamer asks.
    pub youtube: YouTubeChat,
    pub twitch: TwitchChat,
}

/// Both as the graph and running Vizlets read them, now.
pub struct StreamsNow<'a> {
    youtube: plugins::YouTube<'a>,
    twitch: plugins::Twitch<'a>,
}

impl Streams {
    /// With their saved settings.
    pub fn load(folders: &Folders) -> Streams {
        Streams {
            youtube: YouTubeChat::load(folders),
            twitch: TwitchChat::load(folders),
        }
    }

    pub fn descriptions(&self) -> [&Description; 2] {
        [
            Control::description(&self.youtube),
            Control::description(&self.twitch),
        ]
    }

    /// Takes what their connections reported since the last frame. Never blocks.
    pub fn drain(&mut self) {
        self.youtube.drain();
        self.twitch.drain();
    }

    pub fn now(&self) -> StreamsNow<'_> {
        StreamsNow {
            youtube: self.youtube.plugin(),
            twitch: self.twitch.plugin(),
        }
    }

    /// As Input sources shows and drives them.
    pub fn controls(&mut self) -> [&mut dyn Control; 2] {
        [&mut self.youtube, &mut self.twitch]
    }
}

impl StreamsNow<'_> {
    pub fn plugins(&self) -> [&dyn Plugin; 2] {
        [&self.youtube, &self.twitch]
    }
}
