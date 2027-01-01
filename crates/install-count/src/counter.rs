//! The three requests it takes: a new anonymous account, signing in to it again, and writing its one record. See
//! <https://firebase.google.com/docs/reference/rest/auth> and
//! <https://firebase.google.com/docs/firestore/reference/rest/v1/projects.databases.documents/commit>.

use std::time::Duration;

use reqwest::{Client, RequestBuilder};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::CountError;

/// Names the project to Firebase.
///
/// WHY: no secret. It is in every copy of Elite Intel too, and allows nothing by itself: the rules of the database let
/// an account write only its own record, in one form, about once a day, and read nothing.
const API_KEY: &str = "AIzaSyAhgP5LnyLGTY-s9JHkuKFuxDwHL6rV1Mg";
const DOCUMENTS: &str = "projects/elite-intel-firebase/databases/(default)/documents";
const COLLECTION: &str = "starvizion-installs";
const TIMEOUT: Duration = Duration::from_secs(20);

const BAD_REQUEST: u16 = 400;
const FORBIDDEN: u16 = 403;

/// Where installations are counted. Another place in the tests.
#[derive(Debug, Clone)]
pub struct Counter {
    /// Makes an account.
    pub sign_up: String,
    /// Signs in to one there is.
    pub sign_in: String,
    /// Before the name of the database.
    pub database: String,
}

/// This installation's anonymous account, signed in for an hour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedIn {
    account: String,
    token: String,
    /// Signs in to the same account the next time. Without it this installation would be counted as a new one.
    pub refresh_token: String,
}

/// Firebase's answer to a new account.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewAccount {
    local_id: String,
    id_token: String,
    refresh_token: String,
}

/// Firebase's answer to signing in again, which names the same things otherwise.
#[derive(Deserialize)]
struct Renewed {
    user_id: String,
    id_token: String,
    refresh_token: String,
}

impl Counter {
    pub fn firebase() -> Counter {
        Counter {
            sign_up: "https://identitytoolkit.googleapis.com/v1/accounts:signUp".to_owned(),
            sign_in: "https://securetoken.googleapis.com/v1/token".to_owned(),
            database: "https://firestore.googleapis.com/v1".to_owned(),
        }
    }

    /// Signs in to the account that `refresh_token` belongs to, or makes one: the first time, and when Firebase no
    /// longer knows that account.
    ///
    /// # Errors
    ///
    /// Without internet, or if Firebase refuses it.
    pub fn sign_in(&self, refresh_token: Option<&str>) -> Result<SignedIn, CountError> {
        wait_for(async {
            let client = self.client()?;
            let Some(refresh_token) = refresh_token else {
                return self.new_account(&client).await;
            };
            match self.renew(&client, refresh_token).await {
                Err(CountError::Refused(BAD_REQUEST)) => self.new_account(&client).await,
                renewed => renewed,
            }
        })
    }

    /// Counts this installation as one of `version`, on the operating system it was built for.
    ///
    /// # Errors
    ///
    /// Without internet, or if Firebase refuses it.
    pub fn count(&self, signed_in: &SignedIn, version: &str) -> Result<(), CountError> {
        let record = record(&signed_in.account, version, std::env::consts::OS);
        let written = wait_for(async {
            let address = format!("{}/{DOCUMENTS}:commit", self.database);
            let request = self.client()?.post(address);
            send(request.bearer_auth(&signed_in.token).json(&record)).await
        });
        match written {
            // WHY: how the rules refuse a second record within a day, so this installation is counted already.
            Ok(_) | Err(CountError::Refused(FORBIDDEN)) => Ok(()),
            Err(error) => Err(error),
        }
    }

    async fn new_account(&self, client: &Client) -> Result<SignedIn, CountError> {
        let request = client.post(&self.sign_up).query(&[("key", API_KEY)]);
        let account: NewAccount = read(request.json(&json!({"returnSecureToken": true}))).await?;
        Ok(SignedIn {
            account: account.local_id,
            token: account.id_token,
            refresh_token: account.refresh_token,
        })
    }

    async fn renew(&self, client: &Client, refresh_token: &str) -> Result<SignedIn, CountError> {
        let request = client.post(&self.sign_in).query(&[("key", API_KEY)]);
        let form = [
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
        ];
        let renewed: Renewed = read(request.form(&form)).await?;
        Ok(SignedIn {
            account: renewed.user_id,
            token: renewed.id_token,
            refresh_token: renewed.refresh_token,
        })
    }

    fn client(&self) -> Result<Client, CountError> {
        Client::builder()
            .timeout(TIMEOUT)
            // WHY: only the tests' own server has no HTTPS.
            .https_only(self.database.starts_with("https:"))
            .build()
            .map_err(unreachable)
    }
}

/// The whole of what is sent about an installation. The time is the server's own, which the rules ask for.
fn record(account: &str, version: &str, system: &str) -> Value {
    json!({"writes": [{
        "update": {
            "name": format!("{DOCUMENTS}/{COLLECTION}/{account}"),
            "fields": {
                "appVersion": {"stringValue": version},
                "os": {"stringValue": system},
            },
        },
        "updateTransforms": [{"fieldPath": "updatedAt", "setToServerValue": "REQUEST_TIME"}],
    }]})
}

/// Runs `work` on this thread until it is done.
fn wait_for<T>(work: impl Future<Output = Result<T, CountError>>) -> Result<T, CountError> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| CountError::Unreachable(error.to_string()))?
        .block_on(work)
}

async fn read<T: DeserializeOwned>(request: RequestBuilder) -> Result<T, CountError> {
    send(request).await?.json().await.map_err(unreachable)
}

async fn send(request: RequestBuilder) -> Result<reqwest::Response, CountError> {
    let answer = request.send().await.map_err(unreachable)?;
    match answer.status() {
        status if status.is_success() => Ok(answer),
        status => Err(CountError::Refused(status.as_u16())),
    }
}

fn unreachable(error: reqwest::Error) -> CountError {
    CountError::Unreachable(error.without_url().to_string())
}
