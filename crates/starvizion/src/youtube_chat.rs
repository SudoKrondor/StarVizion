//! The YouTube chat data source (D31): its settings, its connection while one is open, and the
//! fields it feeds. The Signals panel's YouTube tab shows and edits it.

use crate::settings_file::LatestSave;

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
}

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
        }
    }

    pub fn feed(&self) -> &ChatFeed {
        &self.feed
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
        for event in connection.events() {
            if let ChatEvent::Status(status) = &event {
                log_status(status);
                ended |= matches!(status, ChatStatus::Ended(_));
            }
            self.feed.apply(event);
        }
        if ended {
            self.connection = None;
        }
    }

    /// A made-up Super Chat, so a Vizlet can be tried without anyone paying for one.
    pub fn try_super_chat(&mut self) {
        self.feed.receive(ChatMessage::SuperChat(SuperChat {
            author: "StarVizion test".to_owned(),
            comment: "This is a test Super Chat. o7".to_owned(),
            amount: "$5.00".to_owned(),
            tier: 2,
        }));
    }

    /// A made-up new member, for the same reason.
    pub fn try_membership(&mut self) {
        self.feed.receive(ChatMessage::Membership(Membership {
            author: "StarVizion test".to_owned(),
            kind: MembershipKind::NewMember,
            message: "Welcome to the test membership!".to_owned(),
        }));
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
