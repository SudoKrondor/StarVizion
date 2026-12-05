//! The YouTube chat data source (D31): its settings, its connection while one is open, and the
//! fields it feeds. The Signals panel's YouTube tab shows and edits it.

use std::path::PathBuf;
use std::thread;

use eframe::egui;
use starvizion_youtube::{
    ChatConnection, ChatEvent, ChatFeed, ChatMessage, ChatStatus, EndReason, Membership,
    MembershipKind, Settings, SuperChat,
};

use crate::youtube_settings;

pub struct YouTubeChat {
    /// What the tab's fields edit. Saved when the pilot connects.
    pub settings: Settings,
    /// Whether the tab shows the key instead of dots.
    pub show_key: bool,
    /// Where the settings are saved, or why there is nowhere to save them.
    settings_path: Result<PathBuf, String>,
    connection: Option<ChatConnection>,
    feed: ChatFeed,
}

impl YouTubeChat {
    /// Reads the saved settings. If they cannot be read, the tab starts empty and the Output Log
    /// says why.
    pub fn load() -> YouTubeChat {
        let settings_path = youtube_settings::default_path();
        let settings = match &settings_path {
            Ok(path) => youtube_settings::load(path).unwrap_or_else(|error| {
                // WHY: the chat is optional; with unreadable settings the pilot types them again,
                // and the next Connect writes a good file over the bad one.
                tracing::error!("the YouTube chat settings were not loaded: {error}");
                Settings::default()
            }),
            Err(error) => {
                tracing::error!("the YouTube chat settings cannot be saved: {error}");
                Settings::default()
            }
        };
        YouTubeChat {
            settings,
            show_key: false,
            settings_path,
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

    /// Writes the settings on a thread of its own: file I/O never runs on the render thread.
    fn save_settings(&self) {
        let path = match &self.settings_path {
            Ok(path) => path.clone(),
            Err(error) => {
                tracing::warn!("the YouTube chat settings were not saved: {error}");
                return;
            }
        };
        let settings = self.settings.clone();
        let spawned = thread::Builder::new()
            .name("youtube-settings".to_owned())
            .spawn(move || {
                if let Err(error) = youtube_settings::save(&path, &settings) {
                    tracing::error!("the YouTube chat settings were not saved: {error}");
                }
            });
        if let Err(error) = spawned {
            tracing::error!("the YouTube chat settings were not saved: {error}");
        }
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
