//! The chat thread: what it is started with, what it reports, and how it is stopped.

use std::fmt;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, TryIter};
use std::thread;
use std::time::Duration;

use tokio::sync::oneshot;

use crate::message::ChatMessage;
use crate::stream;

/// What the pilot types in to connect: their YouTube Data API key and their stream's address.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Settings {
    pub api_key: String,
    /// The live stream's address, or its bare video id ([`video_id`](crate::video_id)).
    pub stream: String,
}

impl fmt::Debug for Settings {
    /// Never shows the key, so a logged `Settings` cannot leak it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Settings")
            .field("api_key", &"<hidden>")
            .field("stream", &self.stream)
            .finish()
    }
}

/// What the chat thread reports, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum ChatEvent {
    Status(ChatStatus),
    Message(ChatMessage),
}

/// Where the connection is.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ChatStatus {
    /// Not connected, and not trying.
    #[default]
    Off,
    /// Asking YouTube for the stream's live chat.
    LookingUp,
    Connected,
    /// The stream dropped; it is reopened after `after`, where it left off.
    Reconnecting {
        after: Duration,
        why: String,
    },
    /// Stopped for good; Connect starts again.
    Ended(EndReason),
}

impl fmt::Display for ChatStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChatStatus::Off => write!(f, "Not connected."),
            ChatStatus::LookingUp => write!(f, "Looking up the stream's live chat…"),
            ChatStatus::Connected => write!(f, "Connected to the live chat."),
            ChatStatus::Reconnecting { after, why } => {
                write!(f, "Reconnecting in {} s: {why}", after.as_secs())
            }
            ChatStatus::Ended(reason) => write!(f, "{reason}"),
        }
    }
}

/// Why the connection stopped.
#[derive(Debug, Clone, PartialEq)]
pub enum EndReason {
    /// The broadcast went offline.
    StreamOffline,
    /// YouTube closed the live chat.
    ChatEnded,
    Failed(ChatError),
}

impl fmt::Display for EndReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EndReason::StreamOffline => write!(f, "The stream went offline."),
            EndReason::ChatEnded => write!(f, "The live chat ended."),
            EndReason::Failed(error) => write!(f, "{error}"),
        }
    }
}

/// Why the chat could not be read. Retrying the same settings would not help; a dropped stream
/// is retried on its own and is not an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatError {
    NoApiKey,
    /// The address names no video.
    NotAVideo(String),
    /// The key holds characters that cannot be sent in a request header.
    UnsendableApiKey,
    /// The live chat lookup did not get an answer, or YouTube refused it; YouTube's reason.
    LookupFailed(String),
    NoSuchVideo(String),
    /// The video exists but has no live chat open: not live yet, already over, or chat is off.
    NotLive(String),
    /// YouTube refused the chat stream: a bad key, no access, or no such chat; its reason.
    Refused(String),
    /// The secure connection could not be set up on this computer.
    Tls(String),
    /// The chat thread could not start its runtime, or failed in a way that is a bug.
    Internal(String),
}

impl fmt::Display for ChatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChatError::NoApiKey => write!(f, "Enter a YouTube Data API key first."),
            ChatError::NotAVideo(stream) => {
                write!(f, "\"{stream}\" is not a YouTube video address or id.")
            }
            ChatError::UnsendableApiKey => {
                write!(f, "The API key has characters YouTube cannot accept.")
            }
            ChatError::LookupFailed(why) => write!(f, "Could not look up the live chat: {why}"),
            ChatError::NoSuchVideo(video) => write!(f, "YouTube has no video {video}."),
            ChatError::NotLive(video) => write!(
                f,
                "Video {video} has no live chat open: not live yet, already over, or chat is off."
            ),
            ChatError::Refused(why) => write!(f, "YouTube refused the chat stream: {why}"),
            ChatError::Tls(why) => write!(f, "Could not set up a secure connection: {why}"),
            ChatError::Internal(why) => write!(f, "The chat connection failed: {why}"),
        }
    }
}

impl std::error::Error for ChatError {}

/// The chat thread for one connection. Dropping it disconnects.
pub struct ChatConnection {
    events: Receiver<ChatEvent>,
    stop: Option<oneshot::Sender<()>>,
}

impl ChatConnection {
    /// Starts reading the chat of `settings.stream`. Every problem, a wrong key included, arrives
    /// as [`ChatStatus::Ended`]. `wake` is called on the chat thread after each event, so the app
    /// can repaint without polling; it must return quickly.
    ///
    /// # Errors
    ///
    /// If the operating system will not start the thread.
    pub fn start(
        settings: Settings,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> std::io::Result<ChatConnection> {
        let (sender, events) = mpsc::channel();
        let (stop, stopped) = oneshot::channel();
        let publisher = Publisher {
            sender,
            wake: Arc::new(wake),
        };
        thread::Builder::new()
            .name("youtube-chat".to_owned())
            .spawn(move || run_contained(&settings, &publisher, stopped))?;
        Ok(ChatConnection {
            events,
            stop: Some(stop),
        })
    }

    /// Every event reported since the last call, oldest first. Never blocks.
    pub fn events(&self) -> TryIter<'_, ChatEvent> {
        self.events.try_iter()
    }
}

impl Drop for ChatConnection {
    /// Tells the thread to stop, without waiting for it: it may be in the middle of a network
    /// call, and waiting would hold up the caller (the render thread).
    fn drop(&mut self) {
        let Some(stop) = self.stop.take() else {
            return;
        };
        // WHY: the send fails only when the thread has already ended, which is what stopping it
        // is for.
        let _ = stop.send(());
    }
}

/// Hands events to the app and wakes it.
#[derive(Clone)]
pub(crate) struct Publisher {
    sender: Sender<ChatEvent>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Publisher {
    pub(crate) fn send(&self, event: ChatEvent) {
        // WHY: the send fails only once the app has dropped the connection; the thread is
        // stopping then and nobody is left to tell.
        if self.sender.send(event).is_ok() {
            (self.wake)();
        }
    }

    pub(crate) fn status(&self, status: ChatStatus) {
        self.send(ChatEvent::Status(status));
    }
}

/// The thread's body. A panic in the chat code ends the connection, never the app.
fn run_contained(settings: &Settings, publisher: &Publisher, stopped: oneshot::Receiver<()>) {
    // WHY: the chat thread is a provider boundary (CODING_STANDARD, Error Handling): whatever
    // panics in the network code or in what YouTube sent is caught here, logged and shown as an
    // ended connection.
    let outcome = panic::catch_unwind(AssertUnwindSafe(|| run(settings, publisher, stopped)));
    if outcome.is_err() {
        tracing::error!("the YouTube chat thread panicked");
        let error = ChatError::Internal("the chat thread stopped unexpectedly".to_owned());
        publisher.status(ChatStatus::Ended(EndReason::Failed(error)));
    }
}

fn run(settings: &Settings, publisher: &Publisher, stopped: oneshot::Receiver<()>) {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            let error = ChatError::Internal(format!("could not start its runtime: {error}"));
            publisher.status(ChatStatus::Ended(EndReason::Failed(error)));
            return;
        }
    };
    runtime.block_on(async {
        tokio::select! {
            end = stream::run(settings, publisher) => publisher.status(ChatStatus::Ended(end)),
            _ = stopped => {}
        }
    });
    // WHY: a name lookup may still be running on a blocking thread; the connection is over, so
    // it is not waited for.
    runtime.shutdown_background();
}
