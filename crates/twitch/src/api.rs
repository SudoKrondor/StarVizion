//! What StarVizion asks Twitch over the web: signing in, and which events it wants. See
//! <https://dev.twitch.tv/docs/authentication/> and <https://dev.twitch.tv/docs/api/reference/eventsub>.

use std::fmt;
use std::time::Duration;

use reqwest::{Client, RequestBuilder, StatusCode};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// StarVizion's name at Twitch, for everyone who uses it. Twitch's word for it is "public": it is no secret, and
/// StarVizion has none.
const CLIENT_ID: &str = "3lmg72711a1zt9vna9tpb23yy571fj";

/// What StarVizion asks the streamer to allow. Both only read: the chat with its bits, subscriptions and raids,
/// and who follows.
const SCOPES: [&str; 2] = ["user:read:chat", "moderator:read:followers"];

const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
pub(crate) const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// Where Twitch is. Another place in the tests.
#[derive(Debug, Clone)]
pub(crate) struct Addresses {
    /// Signing in.
    pub id: String,
    /// The subscriptions.
    pub api: String,
    /// The events.
    pub socket: String,
}

impl Default for Addresses {
    fn default() -> Addresses {
        Addresses {
            id: "https://id.twitch.tv/oauth2".to_owned(),
            api: "https://api.twitch.tv/helix".to_owned(),
            socket: "wss://eventsub.wss.twitch.tv/ws".to_owned(),
        }
    }
}

pub(crate) struct Api {
    client: Client,
    pub addresses: Addresses,
}

/// Why a request came to nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ApiError {
    /// No answer, or one that says to try later. Asking again may work.
    Unreachable(String),
    /// Twitch said no, with its status and its reason.
    Refused { status: u16, reason: String },
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiError::Unreachable(why) => write!(f, "{why}"),
            ApiError::Refused { status, reason } => write!(f, "{reason} ({status})"),
        }
    }
}

/// The start of signing in: what the streamer allows StarVizion with, in their browser.
#[derive(Deserialize)]
pub(crate) struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    /// The page to allow it on, with the code already in its address.
    pub verification_uri: String,
    /// How long the code can be used, in seconds.
    pub expires_in: u64,
    /// How long to wait before asking again whether it was used, in seconds.
    pub interval: u64,
}

/// The keys to one account. Neither is ever logged, so there is no `Debug`.
#[derive(Deserialize)]
pub(crate) struct Tokens {
    pub access_token: String,
    /// Gets new ones, once.
    pub refresh_token: String,
}

/// Whose key it is.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(crate) struct Account {
    pub login: String,
    pub user_id: String,
    #[serde(default)]
    scopes: Vec<String>,
}

impl Account {
    /// Whether the streamer allowed all that StarVizion asks for now.
    pub fn allows_all(&self) -> bool {
        let has = |scope: &str| self.scopes.iter().any(|allowed| allowed == scope);
        SCOPES.iter().all(|scope| has(scope))
    }
}

/// Twitch's reason, in the body of a refusal.
#[derive(Deserialize)]
struct Refusal {
    message: String,
}

impl Api {
    pub fn new(addresses: Addresses) -> Result<Api, ApiError> {
        let client = Client::builder().timeout(REQUEST_TIMEOUT).build();
        Ok(Api {
            client: client.map_err(|error| unreachable(&error))?,
            addresses,
        })
    }

    pub async fn device_code(&self) -> Result<DeviceCode, ApiError> {
        let scopes = SCOPES.join(" ");
        let form = [("client_id", CLIENT_ID), ("scopes", &scopes)];
        read(self.sign_in_at("device").form(&form)).await
    }

    /// The keys, once the streamer has allowed `device_code`; until then Twitch refuses with
    /// `authorization_pending`.
    pub async fn tokens(&self, device_code: &str) -> Result<Tokens, ApiError> {
        let scopes = SCOPES.join(" ");
        let form = [
            ("client_id", CLIENT_ID),
            ("scopes", &scopes),
            ("device_code", device_code),
            ("grant_type", DEVICE_GRANT),
        ];
        read(self.sign_in_at("token").form(&form)).await
    }

    /// New keys for a `refresh_token`, which works once.
    pub async fn new_tokens(&self, refresh_token: &str) -> Result<Tokens, ApiError> {
        let form = [
            ("client_id", CLIENT_ID),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
        ];
        read(self.sign_in_at("token").form(&form)).await
    }

    /// Whose `access_token` it is, and that it still works. Twitch wants this asked when an app begins to use one
    /// and every hour after.
    pub async fn account(&self, access_token: &str) -> Result<Account, ApiError> {
        let address = format!("{}/validate", self.addresses.id);
        let request = self.client.get(address);
        read(request.header("Authorization", format!("OAuth {access_token}"))).await
    }

    /// Makes `access_token` useless, for signing out.
    pub async fn revoke(&self, access_token: &str) -> Result<(), ApiError> {
        let form = [("client_id", CLIENT_ID), ("token", access_token)];
        send(self.sign_in_at("revoke").form(&form)).await.map(drop)
    }

    /// Asks for the events `kind` of the channel to be sent to the open connection `session`.
    pub async fn subscribe(
        &self,
        access_token: &str,
        (kind, version, condition): (&str, &str, Value),
        session: &str,
    ) -> Result<(), ApiError> {
        let address = format!("{}/eventsub/subscriptions", self.addresses.api);
        let request = self.client.post(address).bearer_auth(access_token);
        let body = json!({
            "type": kind,
            "version": version,
            "condition": condition,
            "transport": {"method": "websocket", "session_id": session},
        });
        let sent = send(request.header("Client-Id", CLIENT_ID).json(&body)).await;
        match sent {
            // WHY: it is there already, which is what was asked for.
            Err(ApiError::Refused { status: 409, .. }) => Ok(()),
            other => other.map(drop),
        }
    }

    fn sign_in_at(&self, what: &str) -> RequestBuilder {
        self.client.post(format!("{}/{what}", self.addresses.id))
    }
}

/// Sends `request` and reads the JSON of its answer.
async fn read<T: DeserializeOwned>(request: RequestBuilder) -> Result<T, ApiError> {
    let answer = send(request).await?.json().await;
    // WHY: what was wrong with it is not said, as the answer can hold the account's keys.
    answer
        .map_err(|_| ApiError::Unreachable("Twitch sent an answer that cannot be read".to_owned()))
}

/// Sends `request`; an answer other than success is an error.
async fn send(request: RequestBuilder) -> Result<reqwest::Response, ApiError> {
    let answer = request.send().await.map_err(|error| unreachable(&error))?;
    let status = answer.status();
    if status.is_success() {
        return Ok(answer);
    }
    if status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS {
        return Err(ApiError::Unreachable(format!("Twitch answered {status}")));
    }
    let refusal = answer.json::<Refusal>().await;
    Err(ApiError::Refused {
        status: status.as_u16(),
        reason: refusal.map_or_else(|_| "no reason given".to_owned(), |refusal| refusal.message),
    })
}

fn unreachable(error: &reqwest::Error) -> ApiError {
    let why = if error.is_timeout() {
        "Twitch did not answer in time"
    } else {
        "there is no connection to Twitch"
    };
    tracing::debug!("a request to Twitch failed: {error}");
    ApiError::Unreachable(why.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_must_allow_all_that_is_asked_for() {
        let account = |scopes: &[&str]| Account {
            login: "ann".to_owned(),
            user_id: "1".to_owned(),
            scopes: scopes.iter().map(|&scope| scope.to_owned()).collect(),
        };
        assert!(account(&SCOPES).allows_all());
        assert!(!account(&SCOPES[..1]).allows_all());
        assert!(!account(&[]).allows_all());
    }
}
