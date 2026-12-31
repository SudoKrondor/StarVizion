//! The Twitch thread: what it is started with, what it reports, and how it is stopped.

use std::fmt;
use std::future::Future;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, TryIter};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;

use crate::api::{Addresses, Api};
use crate::event::Event;
use crate::stream;

/// That the streamer allowed StarVizion to read their channel, to be kept until they sign out. It holds the keys to
/// that, so it is never logged.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignIn {
    /// The name of their account.
    pub login: String,
    pub(crate) access_token: String,
    pub(crate) refresh_token: String,
}

impl fmt::Debug for SignIn {
    /// Never shows the keys, so a logged `SignIn` cannot leak them.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignIn")
            .field("login", &self.login)
            .field("access_token", &"<hidden>")
            .field("refresh_token", &"<hidden>")
            .finish()
    }
}

/// What the Twitch thread reports, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum ChatEvent {
    Status(ChatStatus),
    Event(Event),
    /// To be kept in place of the one before, which no longer works.
    SignedIn(SignIn),
    /// The one that was kept no longer works.
    SignedOut,
}

/// Where the connection is.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ChatStatus {
    /// Not connected, and not trying.
    #[default]
    Off,
    Connecting,
    /// The streamer is to allow StarVizion on the page `address`, which shows them `code`.
    SigningIn {
        code: String,
        address: String,
    },
    Connected,
    /// The connection dropped; it is opened again after `after`.
    Reconnecting {
        after: Duration,
        why: String,
    },
    /// Stopped for good; Connect starts again.
    Ended(ChatError),
}

impl ChatStatus {
    /// How the field shows it.
    pub(crate) fn word(&self) -> &'static str {
        match self {
            ChatStatus::Off => "off",
            ChatStatus::Connecting | ChatStatus::SigningIn { .. } => "signing in",
            ChatStatus::Connected => "connected",
            ChatStatus::Reconnecting { .. } => "reconnecting",
            ChatStatus::Ended(_) => "ended",
        }
    }
}

impl fmt::Display for ChatStatus {
    /// Without the code, as this is logged.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChatStatus::Off => write!(f, "Not connected."),
            ChatStatus::Connecting => write!(f, "Connecting to Twitch…"),
            ChatStatus::SigningIn { .. } => {
                write!(f, "Waiting for you to allow StarVizion in your browser…")
            }
            ChatStatus::Connected => write!(f, "Connected to your channel."),
            ChatStatus::Reconnecting { after, why } => {
                write!(f, "Reconnecting in {} s: {why}", after.as_secs())
            }
            ChatStatus::Ended(error) => write!(f, "{error}"),
        }
    }
}

/// Why the connection stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatError {
    /// Twitch could not be reached to begin with; one that drops later is opened again.
    Unreachable(String),
    /// The streamer did not allow it, or not in time.
    NotAllowed,
    /// Twitch no longer accepts the sign-in: the streamer took it back, or changed their password.
    SignInEnded,
    /// Twitch does not send the events; its reason.
    Refused(String),
    /// The thread could not start its runtime, or failed in a way that is a bug.
    Internal(String),
}

impl fmt::Display for ChatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChatError::Unreachable(why) => write!(f, "Could not connect: {why}."),
            ChatError::NotAllowed => write!(
                f,
                "StarVizion was not allowed on Twitch. Click Connect to try again."
            ),
            ChatError::SignInEnded => write!(
                f,
                "Twitch has signed StarVizion out. Click Connect to sign in again."
            ),
            ChatError::Refused(why) => write!(f, "Twitch refused: {why}"),
            ChatError::Internal(why) => write!(f, "The Twitch connection failed: {why}"),
        }
    }
}

impl std::error::Error for ChatError {}

/// The Twitch thread for one connection. Dropping it disconnects.
pub struct ChatConnection {
    events: Receiver<ChatEvent>,
    stop: Option<oneshot::Sender<()>>,
}

impl ChatConnection {
    /// Starts reading the channel of `sign_in`, or lets the streamer sign in first. Every problem arrives as
    /// [`ChatStatus::Ended`]. `wake` is called on the Twitch thread after each event, so the app can repaint
    /// without polling; it must return quickly.
    ///
    /// # Errors
    ///
    /// If the operating system will not start the thread.
    pub fn start(
        sign_in: Option<SignIn>,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> std::io::Result<ChatConnection> {
        ChatConnection::start_at(Addresses::default(), sign_in, wake)
    }

    /// [`ChatConnection::start`] with Twitch at `addresses`.
    pub(crate) fn start_at(
        addresses: Addresses,
        sign_in: Option<SignIn>,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> std::io::Result<ChatConnection> {
        let (sender, events) = mpsc::channel();
        let (stop, stopped) = oneshot::channel();
        let publisher = Publisher {
            sender,
            wake: Arc::new(wake),
        };
        thread::Builder::new()
            .name("twitch".to_owned())
            .spawn(move || run_contained(addresses, sign_in, &publisher, stopped))?;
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
    /// Tells the thread to stop, without waiting for it: it may be in the middle of a network call, and waiting
    /// would hold up the caller (the render thread).
    fn drop(&mut self) {
        let Some(stop) = self.stop.take() else {
            return;
        };
        // WHY: the send fails only when the thread has already ended, which is what stopping it is for.
        let _ = stop.send(());
    }
}

/// Asks Twitch to make the keys of `sign_in` useless, on a thread of its own. If that fails they run out by
/// themselves, and StarVizion has forgotten them.
pub fn revoke(sign_in: SignIn) {
    let revoke = async move {
        let revoked = match Api::new(Addresses::default()) {
            Ok(api) => api.revoke(&sign_in.access_token).await,
            Err(error) => Err(error),
        };
        if let Err(error) = revoked {
            tracing::warn!("Twitch was not told that you signed out: {error}");
        }
    };
    let spawned = thread::Builder::new()
        .name("twitch-sign-out".to_owned())
        .spawn(move || {
            if let Err(error) = block_on(revoke) {
                tracing::warn!("Twitch was not told that you signed out: {error}");
            }
        });
    if let Err(error) = spawned {
        tracing::warn!("Twitch was not told that you signed out: {error}");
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
        // WHY: the send fails only once the app has dropped the connection; the thread is stopping then and
        // nobody is left to tell.
        if self.sender.send(event).is_ok() {
            (self.wake)();
        }
    }

    pub(crate) fn status(&self, status: ChatStatus) {
        self.send(ChatEvent::Status(status));
    }
}

/// The thread's body. A panic in the Twitch code ends the connection, never the app.
fn run_contained(
    addresses: Addresses,
    sign_in: Option<SignIn>,
    publisher: &Publisher,
    stopped: oneshot::Receiver<()>,
) {
    let run = async {
        tokio::select! {
            end = stream::run(addresses, sign_in, publisher) => publisher.status(ChatStatus::Ended(end)),
            _ = stopped => {}
        }
    };
    // WHY: the Twitch thread is a provider boundary (CODING_STANDARD, Error Handling): whatever panics in the
    // network code or in what Twitch sent is caught here, logged and shown as an ended connection.
    let failed = match panic::catch_unwind(AssertUnwindSafe(|| block_on(run))) {
        Ok(Ok(())) => return,
        Ok(Err(error)) => format!("could not start its runtime: {error}"),
        Err(_) => {
            tracing::error!("the Twitch thread panicked");
            "the thread stopped unexpectedly".to_owned()
        }
    };
    publisher.status(ChatStatus::Ended(ChatError::Internal(failed)));
}

/// Runs `future` on this thread to its end.
fn block_on(future: impl Future<Output = ()>) -> std::io::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(future);
    // WHY: a name lookup may still be running on a blocking thread; the connection is over, so it is not
    // waited for.
    runtime.shutdown_background();
    Ok(())
}
