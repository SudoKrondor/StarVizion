//! Signing in, and keeping the connection open on which Twitch sends the channel's events. See
//! <https://dev.twitch.tv/docs/eventsub/handling-websocket-events/>.

use std::time::Duration;

use futures_util::StreamExt;
use serde::Deserialize;
use serde_json::{Value, json};
use starvizion_streaming::Seen;
use tokio::net::TcpStream;
use tokio::time::{Instant, interval_at, sleep, timeout, timeout_at};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use crate::api::{Account, Addresses, Api, ApiError, REQUEST_TIMEOUT, Tokens};
use crate::connection::{ChatError, ChatEvent, ChatStatus, Publisher, SignIn};
use crate::message::{self, CHAT_MESSAGE, CHAT_NOTIFICATION, FOLLOW};

const FIRST_RETRY: Duration = Duration::from_secs(1);
const LONGEST_RETRY: Duration = Duration::from_secs(30);
/// How often Twitch wants to be asked whether the sign-in still holds.
const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);
/// How much later than promised a sign of life may come.
const GRACE: Duration = Duration::from_secs(5);
/// What Twitch promises when it does not say.
const USUAL_KEEPALIVE: u64 = 10;
/// How long the old connection is still read after a new one took its place.
const LAST_WORDS: Duration = Duration::from_secs(1);
/// The shortest wait between two questions whether the streamer has allowed it.
const SHORTEST_WAIT: Duration = Duration::from_secs(1);

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Reads the channel until it fails for good, and says why it stopped.
pub(crate) async fn run(
    addresses: Addresses,
    saved: Option<SignIn>,
    publisher: &Publisher,
) -> ChatError {
    publisher.status(ChatStatus::Connecting);
    let api = match Api::new(addresses) {
        Ok(api) => api,
        Err(error) => return ChatError::Internal(error.to_string()),
    };
    let mut reader = Reader {
        api,
        publisher,
        sign_in: saved,
        seen: Seen::default(),
        was_connected: false,
        retry: FIRST_RETRY,
    };
    loop {
        match reader.read_once().await {
            Stop::End(error) => return error,
            // WHY: the streamer has just clicked Connect, and is told at once that it does not work.
            Stop::Retry(why) if !reader.was_connected => return ChatError::Unreachable(why),
            Stop::Retry(why) => {
                let after = reader.retry;
                publisher.status(ChatStatus::Reconnecting { after, why });
                sleep(after).await;
                reader.retry = (after * 2).min(LONGEST_RETRY);
            }
        }
    }
}

/// Why the connection is not read any more.
#[derive(Debug, PartialEq)]
enum Stop {
    End(ChatError),
    /// Connecting again may fix it.
    Retry(String),
}

struct Reader<'a> {
    api: Api,
    publisher: &'a Publisher,
    /// `None` until the streamer has signed in.
    sign_in: Option<SignIn>,
    /// Twitch may send an event twice, and does while one connection takes over from another.
    seen: Seen,
    was_connected: bool,
    /// How long to wait before connecting again.
    retry: Duration,
}

/// What Twitch sends on the connection.
#[derive(Deserialize)]
struct Envelope {
    metadata: Metadata,
    #[serde(default)]
    payload: Value,
}

#[derive(Deserialize)]
struct Metadata {
    message_id: String,
    message_type: String,
    subscription_type: Option<String>,
}

/// An open connection, as its Welcome or its Reconnect tells of it.
#[derive(Deserialize)]
struct Session {
    id: String,
    keepalive_timeout_seconds: Option<u64>,
    reconnect_url: Option<String>,
}

impl Envelope {
    fn session(&self) -> Option<Session> {
        Session::deserialize(self.payload.get("session")?).ok()
    }
}

/// A connection that Twitch has welcomed.
struct Open {
    socket: Socket,
    id: String,
    /// It is lost when it is quiet for longer.
    quiet: Duration,
}

impl Reader<'_> {
    /// Signs in as far as needed, connects, and reads until the connection stops.
    async fn read_once(&mut self) -> Stop {
        let account = match self.account().await {
            Ok(account) => account,
            Err(stop) => return stop,
        };
        let open = match open(&self.api.addresses.socket).await {
            Ok(open) => open,
            Err(why) => return Stop::Retry(why),
        };
        if let Err(stop) = self.subscribe(&account.user_id, &open.id).await {
            return stop;
        }
        self.publisher.status(ChatStatus::Connected);
        self.was_connected = true;
        self.retry = FIRST_RETRY;
        self.listen(open).await
    }

    /// Whose channel it is. The streamer signs in for it if StarVizion has no sign-in, or one that no longer holds.
    async fn account(&mut self) -> Result<Account, Stop> {
        if self.sign_in.is_some() {
            match self.check().await {
                Ok(account) => return Ok(account),
                // WHY: they have just clicked Connect, so a page to sign in on is what they expect. Later, in the
                // middle of a stream, a browser that opens by itself is not.
                Err(Stop::End(ChatError::SignInEnded)) if !self.was_connected => {}
                Err(stop) => return Err(stop),
            }
        }
        let tokens = self.allowed_by_streamer().await?;
        self.publisher.status(ChatStatus::Connecting);
        self.keep(tokens).await
    }

    /// Whether the sign-in still holds, with new keys for ones that ran out.
    async fn check(&mut self) -> Result<Account, Stop> {
        let Some(sign_in) = self.sign_in.clone() else {
            return Err(Stop::End(ChatError::SignInEnded));
        };
        match self.api.account(&sign_in.access_token).await {
            Ok(account) if account.allows_all() => return Ok(account),
            // WHY: an older StarVizion asked for less.
            Ok(_) => return Err(self.signed_out()),
            Err(ApiError::Refused { .. }) => {}
            Err(ApiError::Unreachable(why)) => return Err(Stop::Retry(why)),
        }
        match self.api.new_tokens(&sign_in.refresh_token).await {
            Ok(tokens) => {
                // WHY: the old ones are used up now, so these are kept before anything else can fail.
                self.keep_as(sign_in.login, &tokens);
                self.keep(tokens).await
            }
            Err(ApiError::Refused { .. }) => Err(self.signed_out()),
            Err(ApiError::Unreachable(why)) => Err(Stop::Retry(why)),
        }
    }

    /// Keeps `tokens`, with the name of the account they are for.
    async fn keep(&mut self, tokens: Tokens) -> Result<Account, Stop> {
        match self.api.account(&tokens.access_token).await {
            Ok(account) if account.allows_all() => {
                self.keep_as(account.login.clone(), &tokens);
                Ok(account)
            }
            Ok(_) | Err(ApiError::Refused { .. }) => Err(self.signed_out()),
            Err(ApiError::Unreachable(why)) => Err(Stop::Retry(why)),
        }
    }

    fn keep_as(&mut self, login: String, tokens: &Tokens) {
        let sign_in = SignIn {
            login,
            access_token: tokens.access_token.clone(),
            refresh_token: tokens.refresh_token.clone(),
        };
        if self.sign_in.as_ref() != Some(&sign_in) {
            self.publisher.send(ChatEvent::SignedIn(sign_in.clone()));
            self.sign_in = Some(sign_in);
        }
    }

    /// Forgets the sign-in, which no longer holds.
    fn signed_out(&mut self) -> Stop {
        self.sign_in = None;
        self.publisher.send(ChatEvent::SignedOut);
        Stop::End(ChatError::SignInEnded)
    }

    /// Shows the streamer the page to allow StarVizion on, and waits until they have.
    async fn allowed_by_streamer(&self) -> Result<Tokens, Stop> {
        let code = self.api.device_code().await.map_err(|error| match error {
            ApiError::Unreachable(why) => Stop::Retry(why),
            ApiError::Refused { .. } => Stop::End(ChatError::Refused(error.to_string())),
        })?;
        self.publisher.status(ChatStatus::SigningIn {
            code: code.user_code,
            address: code.verification_uri,
        });
        let end = Instant::now() + Duration::from_secs(code.expires_in);
        let wait = Duration::from_secs(code.interval).max(SHORTEST_WAIT);
        while Instant::now() < end {
            sleep(wait).await;
            match self.api.tokens(&code.device_code).await {
                Ok(tokens) => return Ok(tokens),
                Err(ApiError::Refused { reason, .. }) if reason == "authorization_pending" => {}
                // WHY: Twitch does not document what it says of a code that ran out or was turned down, so its
                // own word goes to the log.
                Err(ApiError::Refused { reason, .. }) => {
                    tracing::warn!("Twitch did not let StarVizion sign in: {reason}");
                    break;
                }
                // WHY: the page is still open in their browser, and the next question may get through.
                Err(ApiError::Unreachable(_)) => {}
            }
        }
        Err(Stop::End(ChatError::NotAllowed))
    }

    /// Asks for everything StarVizion shows of the channel `user`. Twitch gives 10 seconds for the first.
    async fn subscribe(&self, user: &str, session: &str) -> Result<(), Stop> {
        let Some(sign_in) = &self.sign_in else {
            return Err(Stop::End(ChatError::SignInEnded));
        };
        let as_chatter = || json!({"broadcaster_user_id": user, "user_id": user});
        let as_moderator = json!({"broadcaster_user_id": user, "moderator_user_id": user});
        let wanted = [
            (CHAT_MESSAGE, "1", as_chatter()),
            (CHAT_NOTIFICATION, "1", as_chatter()),
            (FOLLOW, "2", as_moderator),
        ];
        for subscription in wanted {
            let token = &sign_in.access_token;
            let asked = self.api.subscribe(token, subscription, session).await;
            asked.map_err(|error| match &error {
                ApiError::Unreachable(why) => Stop::Retry(why.clone()),
                // WHY: 400 is a connection that dropped meanwhile, and 401 keys that ran out, which are renewed as
                // it connects again.
                ApiError::Refused {
                    status: 400 | 401, ..
                } => Stop::Retry(error.to_string()),
                ApiError::Refused { .. } => Stop::End(ChatError::Refused(error.to_string())),
            })?;
        }
        Ok(())
    }

    /// Reads what Twitch sends until the connection stops.
    async fn listen(&mut self, mut open: Open) -> Stop {
        let mut check = interval_at(Instant::now() + CHECK_EVERY, CHECK_EVERY);
        let mut quiet_until = Instant::now() + open.quiet;
        loop {
            let next = tokio::select! {
                next = timeout_at(quiet_until, next_message(&mut open.socket)) => next,
                _ = check.tick() => {
                    match self.check().await {
                        Err(Stop::End(error)) => return Stop::End(error),
                        // WHY: with Twitch out of reach the connection drops by itself.
                        Err(Stop::Retry(_)) | Ok(_) => continue,
                    }
                }
            };
            let message = match next {
                Ok(Ok(message)) => message,
                Ok(Err(why)) => return Stop::Retry(why),
                Err(_) => return Stop::Retry("Twitch went quiet".to_owned()),
            };
            quiet_until = Instant::now() + open.quiet;
            match message.metadata.message_type.as_str() {
                "notification" => self.show(message),
                "session_reconnect" => match self.move_over(open, &message).await {
                    Ok(moved) => {
                        open = moved;
                        quiet_until = Instant::now() + open.quiet;
                    }
                    Err(why) => return Stop::Retry(why),
                },
                "revocation" => return self.revoked(&message),
                // WHY: a keepalive only says that it is still there.
                _ => {}
            }
        }
    }

    /// Hands on the event in `message`, unless it was shown before.
    fn show(&mut self, message: Envelope) {
        let Metadata {
            message_id,
            subscription_type,
            ..
        } = message.metadata;
        if !self.seen.insert(&message_id) {
            return;
        }
        let kind = subscription_type.unwrap_or_default();
        let mut payload = message.payload;
        match message::read(&kind, payload["event"].take()) {
            Ok(Some(event)) => self.publisher.send(ChatEvent::Event(event)),
            Ok(None) => {}
            // WHY: without what was wrong, which can quote what a viewer wrote.
            Err(_) => tracing::warn!("Twitch sent a {kind} that StarVizion cannot read"),
        }
    }

    /// The connection that Twitch asks to use in place of `old`, which it closes in 30 seconds. It keeps what was
    /// asked for.
    async fn move_over(&mut self, mut old: Open, message: &Envelope) -> Result<Open, String> {
        let address = message.session().and_then(|session| session.reconnect_url);
        let address = address.ok_or("Twitch did not say where to connect again")?;
        let new = open(&address).await?;
        // WHY: what came in on the old one until the Welcome is not sent again on the new one.
        let end = Instant::now() + LAST_WORDS;
        while let Ok(Ok(message)) = timeout_at(end, next_message(&mut old.socket)).await {
            if message.metadata.message_type == "notification" {
                self.show(message);
            }
        }
        Ok(new)
    }

    /// Twitch no longer sends one of the kinds of event.
    fn revoked(&mut self, message: &Envelope) -> Stop {
        let why = message.payload["subscription"]["status"].as_str();
        match why.unwrap_or("no reason given") {
            "authorization_revoked" => self.signed_out(),
            why => Stop::End(ChatError::Refused(why.to_owned())),
        }
    }
}

/// Connects to `address` and waits for Twitch's Welcome.
async fn open(address: &str) -> Result<Open, String> {
    let connecting = async {
        let (mut socket, _) = connect_async(address).await.map_err(|error| {
            tracing::debug!("the connection for Twitch's events was not made: {error}");
            "there is no connection to Twitch".to_owned()
        })?;
        let welcome = next_message(&mut socket).await?;
        let session = welcome.session();
        let session = session.ok_or("Twitch did not say hello")?;
        let promised = session.keepalive_timeout_seconds.unwrap_or(USUAL_KEEPALIVE);
        Ok(Open {
            socket,
            id: session.id,
            quiet: Duration::from_secs(promised) + GRACE,
        })
    };
    let opened = timeout(REQUEST_TIMEOUT, connecting).await;
    opened.unwrap_or_else(|_| Err("Twitch did not answer in time".to_owned()))
}

/// The next message on `socket`; why there is none for one that closed. A ping is answered by reading on.
async fn next_message(socket: &mut Socket) -> Result<Envelope, String> {
    loop {
        match socket.next().await {
            Some(Ok(Message::Text(text))) => {
                let read = serde_json::from_str(text.as_str());
                return read.map_err(|_| "Twitch sent something that cannot be read".to_owned());
            }
            Some(Ok(Message::Close(Some(frame)))) => {
                let code = u16::from(frame.code);
                return Err(format!("Twitch closed the connection ({code})"));
            }
            Some(Ok(Message::Close(None))) | None => {
                return Err("Twitch closed the connection".to_owned());
            }
            Some(Ok(_)) => {}
            Some(Err(error)) => {
                tracing::debug!("the connection for Twitch's events broke: {error}");
                return Err("the connection to Twitch broke".to_owned());
            }
        }
    }
}

#[cfg(test)]
mod tests;
