//! Finding the live chat and keeping its stream open. See
//! <https://developers.google.com/youtube/data/live/streaming-live-chat>.

use std::collections::{HashSet, VecDeque};
use std::time::Duration;

use jiff::Timestamp;
use tonic::metadata::{Ascii, MetadataValue};
use tonic::transport::{Channel, ClientTlsConfig};
use tonic::{Code, Request};

use crate::connection::{ChatError, ChatEvent, ChatStatus, EndReason, Publisher, Settings};
use crate::message::{self, Read};
use crate::proto::v3_data_live_chat_message_service_client::V3DataLiveChatMessageServiceClient;
use crate::proto::{LiveChatMessage, LiveChatMessageListRequest};
use crate::video_id;

const VIDEOS_URL: &str = "https://www.googleapis.com/youtube/v3/videos";
const CHAT_ENDPOINT: &str = "https://youtube.googleapis.com:443";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const FIRST_RETRY: Duration = Duration::from_secs(1);
const LONGEST_RETRY: Duration = Duration::from_secs(30);
/// How many message ids are remembered, so a reopened stream that overlaps shows nothing twice.
const REMEMBERED_IDS: usize = 500;

/// Reads the chat until it ends or fails for good, and says why it stopped.
pub(crate) async fn run(settings: &Settings, publisher: &Publisher) -> EndReason {
    let chat = match find_chat(settings, publisher).await {
        Ok(chat) => chat,
        Err(error) => return EndReason::Failed(error),
    };
    let mut place = Place::new(Timestamp::now());
    let mut retry = FIRST_RETRY;
    loop {
        match stream_once(&chat, &mut place, publisher, &mut retry).await {
            Outcome::End(reason) => return reason,
            Outcome::Retry(why) => {
                publisher.status(ChatStatus::Reconnecting { after: retry, why });
                tokio::time::sleep(retry).await;
                retry = (retry * 2).min(LONGEST_RETRY);
            }
        }
    }
}

/// The live chat to stream, and the key to stream it with.
struct Chat {
    id: String,
    api_key: MetadataValue<Ascii>,
}

/// Where the stream is: the page to resume from, and what has been shown already.
struct Place {
    connected_at: Timestamp,
    page_token: Option<String>,
    seen: Seen,
}

impl Place {
    fn new(connected_at: Timestamp) -> Place {
        Place {
            connected_at,
            page_token: None,
            seen: Seen::default(),
        }
    }
}

enum Outcome {
    End(EndReason),
    /// The stream dropped in a way a reconnect may fix.
    Retry(String),
}

async fn find_chat(settings: &Settings, publisher: &Publisher) -> Result<Chat, ChatError> {
    let api_key = settings.api_key.trim();
    if api_key.is_empty() {
        return Err(ChatError::NoApiKey);
    }
    let video = video_id(&settings.stream)
        .ok_or_else(|| ChatError::NotAVideo(settings.stream.trim().to_owned()))?;
    let header = MetadataValue::try_from(api_key).map_err(|_| ChatError::UnsendableApiKey)?;
    publisher.status(ChatStatus::LookingUp);
    let id = live_chat_id(api_key, video).await?;
    Ok(Chat {
        id,
        api_key: header,
    })
}

#[derive(serde::Deserialize)]
struct VideosResponse {
    items: Vec<VideoItem>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct VideoItem {
    live_streaming_details: Option<LiveStreamingDetails>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct LiveStreamingDetails {
    active_live_chat_id: Option<String>,
}

/// Google's error body: `{"error": {"message": "API key not valid. …"}}`.
#[derive(serde::Deserialize)]
struct GoogleError {
    error: GoogleErrorDetails,
}

#[derive(serde::Deserialize)]
struct GoogleErrorDetails {
    message: String,
}

/// The live chat id of `video`, from `videos.list`.
async fn live_chat_id(api_key: &str, video: &str) -> Result<String, ChatError> {
    // WHY: `without_url` on every error: the key is in the request's query, and reqwest puts
    // the whole URL into its error messages, which are shown and logged.
    let lookup_failed =
        |error: reqwest::Error| ChatError::LookupFailed(error.without_url().to_string());
    let client = reqwest::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(lookup_failed)?;
    let response = client
        .get(VIDEOS_URL)
        .query(&[
            ("part", "liveStreamingDetails"),
            ("id", video),
            ("key", api_key),
        ])
        .send()
        .await
        .map_err(lookup_failed)?;
    let status = response.status();
    if !status.is_success() {
        let reason = match response.json::<GoogleError>().await {
            Ok(body) => body.error.message,
            Err(error) => format!("an unreadable answer ({})", error.without_url()),
        };
        return Err(ChatError::LookupFailed(format!("{status}: {reason}")));
    }
    let videos: VideosResponse = response.json().await.map_err(lookup_failed)?;
    let Some(item) = videos.items.into_iter().next() else {
        return Err(ChatError::NoSuchVideo(video.to_owned()));
    };
    item.live_streaming_details
        .and_then(|details| details.active_live_chat_id)
        .ok_or_else(|| ChatError::NotLive(video.to_owned()))
}

/// Opens the stream once and reads it until it drops or the chat ends.
async fn stream_once(
    chat: &Chat,
    place: &mut Place,
    publisher: &Publisher,
    retry: &mut Duration,
) -> Outcome {
    let channel = match connect().await {
        Ok(channel) => channel,
        Err(outcome) => return outcome,
    };
    let mut request = Request::new(LiveChatMessageListRequest {
        live_chat_id: Some(chat.id.clone()),
        part: vec!["snippet".to_owned(), "authorDetails".to_owned()],
        page_token: place.page_token.clone(),
        ..Default::default()
    });
    request
        .metadata_mut()
        .insert("x-goog-api-key", chat.api_key.clone());
    let mut client = V3DataLiveChatMessageServiceClient::new(channel);
    let mut stream = match client.stream_list(request).await {
        Ok(response) => response.into_inner(),
        Err(status) => return classify(&status),
    };
    publisher.status(ChatStatus::Connected);
    loop {
        let response = match stream.message().await {
            Ok(Some(response)) => response,
            Ok(None) => return Outcome::Retry("YouTube closed the stream".to_owned()),
            Err(status) => return classify(&status),
        };
        *retry = FIRST_RETRY;
        if let Some(token) = response.next_page_token {
            place.page_token = Some(token);
        }
        if let Some(end) = show(&response.items, place, publisher) {
            return Outcome::End(end);
        }
        if response.offline_at.is_some() {
            return Outcome::End(EndReason::StreamOffline);
        }
    }
}

/// Hands on each message not shown before. `Some` if the chat ended.
fn show(items: &[LiveChatMessage], place: &mut Place, publisher: &Publisher) -> Option<EndReason> {
    for item in items {
        if item.id.as_deref().is_some_and(|id| !place.seen.insert(id)) {
            continue;
        }
        match message::read(item, place.connected_at) {
            Read::Message(message) => publisher.send(ChatEvent::Message(message)),
            Read::ChatEnded => return Some(EndReason::ChatEnded),
            Read::Skipped => {}
        }
    }
    None
}

async fn connect() -> Result<Channel, Outcome> {
    let endpoint = Channel::from_static(CHAT_ENDPOINT)
        .tls_config(ClientTlsConfig::new().with_native_roots())
        .map_err(|error| Outcome::End(EndReason::Failed(ChatError::Tls(error.to_string()))))?
        .connect_timeout(REQUEST_TIMEOUT)
        .http2_keep_alive_interval(Duration::from_secs(30))
        .keep_alive_while_idle(true);
    endpoint
        .connect()
        .await
        .map_err(|error| Outcome::Retry(format!("could not connect: {error}")))
}

/// A bad key, no access or no such chat stops for good; anything else is retried.
fn classify(status: &tonic::Status) -> Outcome {
    let why = format!("{:?}: {}", status.code(), status.message());
    match status.code() {
        Code::Unauthenticated
        | Code::PermissionDenied
        | Code::NotFound
        | Code::InvalidArgument
        | Code::FailedPrecondition => Outcome::End(EndReason::Failed(ChatError::Refused(why))),
        _ => Outcome::Retry(why),
    }
}

/// The ids of the last [`REMEMBERED_IDS`] messages shown.
#[derive(Default)]
struct Seen {
    order: VecDeque<String>,
    ids: HashSet<String>,
}

impl Seen {
    /// True if `id` is new.
    fn insert(&mut self, id: &str) -> bool {
        if !self.ids.insert(id.to_owned()) {
            return false;
        }
        self.order.push_back(id.to_owned());
        if self.order.len() > REMEMBERED_IDS
            && let Some(oldest) = self.order.pop_front()
        {
            self.ids.remove(&oldest);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_new_once() {
        let mut seen = Seen::default();
        assert!(seen.insert("a"));
        assert!(!seen.insert("a"));
    }

    #[test]
    fn only_the_last_ids_are_remembered() {
        let mut seen = Seen::default();
        for number in 0..=REMEMBERED_IDS {
            seen.insert(&number.to_string());
        }
        assert!(seen.insert("0"), "the oldest id is forgotten");
        assert!(!seen.insert(&REMEMBERED_IDS.to_string()));
    }

    /// Reaches YouTube's chat service over TLS with a key it refuses, which shows the
    /// connection and the gRPC client work up to the point a real key is needed.
    #[test]
    #[ignore = "needs the internet and YouTube"]
    fn youtube_refuses_a_made_up_key() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let status = runtime.block_on(async {
            let channel = connect().await.unwrap_or_else(|_| panic!("no connection"));
            let mut request = Request::new(LiveChatMessageListRequest {
                live_chat_id: Some("no-such-chat".to_owned()),
                part: vec!["snippet".to_owned()],
                ..Default::default()
            });
            request.metadata_mut().insert(
                "x-goog-api-key",
                MetadataValue::from_static("not-a-real-key"),
            );
            let mut client = V3DataLiveChatMessageServiceClient::new(channel);
            // WHY: YouTube may refuse at once or as the stream's first message.
            match client.stream_list(request).await {
                Err(status) => status,
                Ok(response) => response.into_inner().message().await.err().unwrap(),
            }
        });
        assert!(
            matches!(
                classify(&status),
                Outcome::End(EndReason::Failed(ChatError::Refused(_)))
            ),
            "{status:?}"
        );
    }

    #[test]
    fn a_refused_stream_stops_and_a_dropped_one_retries() {
        let refused = tonic::Status::unauthenticated("bad key");
        assert!(matches!(
            classify(&refused),
            Outcome::End(EndReason::Failed(ChatError::Refused(_)))
        ));
        let dropped = tonic::Status::unavailable("connection reset");
        assert!(matches!(classify(&dropped), Outcome::Retry(_)));
    }
}
