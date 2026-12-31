//! The connection against a pretend Twitch on this computer.

use std::sync::{Arc, Mutex};

use futures_util::SinkExt;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_tungstenite::accept_async;

use super::*;
use crate::connection::ChatConnection;
use crate::event::Event;

/// How long a test waits for something that is to happen.
const PATIENCE: Duration = Duration::from_secs(10);

/// What the pretend Twitch thinks.
#[derive(Default)]
struct Mind {
    /// How often it says that the streamer has not allowed it yet; `None` if they turn it down.
    pending: Option<u32>,
    /// The keys that work now.
    access: String,
    refresh: String,
    /// What was asked of it: the page, and the body.
    asked: Vec<(String, String)>,
}

struct Twitch {
    mind: Arc<Mutex<Mind>>,
    addresses: Addresses,
    sockets: TcpListener,
}

/// The pretend Twitch's end of a connection.
type Theirs = WebSocketStream<TcpStream>;

impl Twitch {
    async fn new(mind: Mind) -> Twitch {
        let web = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let sockets = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = format!("http://{}", web.local_addr().unwrap());
        let mind = Arc::new(Mutex::new(mind));
        let shared = Arc::clone(&mind);
        tokio::spawn(async move {
            loop {
                let (stream, _) = web.accept().await.unwrap();
                answer(stream, &shared).await;
            }
        });
        Twitch {
            mind,
            addresses: Addresses {
                id: at.clone(),
                api: at,
                socket: format!("ws://{}", sockets.local_addr().unwrap()),
            },
            sockets,
        }
    }

    fn connect(&self, sign_in: Option<SignIn>) -> ChatConnection {
        ChatConnection::start_at(self.addresses.clone(), sign_in, || {}).unwrap()
    }

    /// Takes StarVizion's next connection and welcomes it as `session`.
    async fn welcome(&self, session: &str) -> Theirs {
        let accepted = timeout(PATIENCE, self.sockets.accept()).await;
        let (stream, _) = accepted.expect("StarVizion connects").unwrap();
        let mut socket = accept_async(stream).await.unwrap();
        let details = json!({"session": {"id": session, "status": "connected", "keepalive_timeout_seconds": 10, "reconnect_url": null}});
        send(&mut socket, ("w", "session_welcome", None), details).await;
        socket
    }

    fn asked(&self, page: &str) -> Vec<String> {
        let mind = self.mind.lock().unwrap();
        let asked = mind.asked.iter().filter(|(at, _)| at == page);
        asked.map(|(_, body)| body.clone()).collect()
    }
}

/// Answers one request, as Twitch documents it.
async fn answer(mut stream: TcpStream, mind: &Mutex<Mind>) {
    let mut request = Vec::new();
    let (head, body) = loop {
        let mut part = [0; 4096];
        let read = stream.read(&mut part).await.unwrap();
        request.extend_from_slice(&part[..read]);
        let text = String::from_utf8(request.clone()).unwrap();
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let length = head.lines().find_map(|line| {
                let (name, value) = line.split_once(": ")?;
                let is_length = name.eq_ignore_ascii_case("content-length");
                is_length.then(|| value.parse::<usize>().unwrap())
            });
            if body.len() >= length.unwrap_or(0) {
                break (head.to_owned(), body.to_owned());
            }
        }
        assert!(read > 0, "the request is cut off");
    };
    let page = head.split_whitespace().nth(1).unwrap().to_owned();
    let (status, answer) = think(&mut mind.lock().unwrap(), &page, &head, &body);
    let answer = answer.to_string();
    let length = answer.len();
    let head =
        format!("HTTP/1.1 {status} X\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n");
    stream.write_all((head + &answer).as_bytes()).await.unwrap();
}

fn think(mind: &mut Mind, page: &str, head: &str, body: &str) -> (u16, Value) {
    mind.asked.push((page.to_owned(), body.to_owned()));
    let refused =
        |status: u16, message: &str| (status, json!({"status": status, "message": message}));
    let has_key = |kind: &str| head.contains(&format!("{kind} {}\r\n", mind.access));
    match page {
        "/device" => (
            200,
            json!({
                "device_code": "D", "user_code": "ABCDEFGH", "expires_in": 1800, "interval": 0,
                "verification_uri": "https://www.twitch.tv/activate?device-code=ABCDEFGH"
            }),
        ),
        "/token" if body.contains("refresh_token=") => {
            if mind.refresh.is_empty() || !body.contains(&format!("refresh_token={}", mind.refresh))
            {
                return refused(400, "Invalid refresh token");
            }
            (mind.access, mind.refresh) = ("renewed".to_owned(), "R2".to_owned());
            (
                200,
                json!({"access_token": "renewed", "refresh_token": "R2"}),
            )
        }
        "/token" => match &mut mind.pending {
            None => refused(400, "access_denied"),
            Some(0) => {
                (mind.access, mind.refresh) = ("allowed".to_owned(), "R1".to_owned());
                (
                    200,
                    json!({"access_token": "allowed", "refresh_token": "R1"}),
                )
            }
            Some(left) => {
                *left -= 1;
                refused(400, "authorization_pending")
            }
        },
        "/validate" if has_key("OAuth") => {
            let scopes = ["user:read:chat", "moderator:read:followers"];
            (
                200,
                json!({"login": "ann", "user_id": "1", "scopes": scopes, "expires_in": 14000}),
            )
        }
        "/eventsub/subscriptions" if has_key("Bearer") => (202, json!({"data": []})),
        _ => refused(401, "invalid access token"),
    }
}

async fn send(socket: &mut Theirs, (id, kind, about): (&str, &str, Option<&str>), payload: Value) {
    let mut metadata = json!({"message_id": id, "message_type": kind});
    if let Some(about) = about {
        metadata["subscription_type"] = json!(about);
    }
    let message = json!({"metadata": metadata, "payload": payload});
    let message = Message::text(message.to_string());
    socket.send(message).await.unwrap();
}

/// Sends that `name` followed, as the message `id`.
async fn follow(socket: &mut Theirs, id: &str, name: &str) {
    let payload = json!({"subscription": {}, "event": {"user_name": name}});
    send(socket, (id, "notification", Some(FOLLOW)), payload).await;
}

fn sign_in(access: &str, refresh: &str) -> SignIn {
    SignIn {
        login: "ann".to_owned(),
        access_token: access.to_owned(),
        refresh_token: refresh.to_owned(),
    }
}

/// A Twitch that takes `access` and `refresh`, and whose streamer allows StarVizion at once.
fn takes(access: &str, refresh: &str) -> Mind {
    Mind {
        pending: Some(0),
        access: access.to_owned(),
        refresh: refresh.to_owned(),
        asked: Vec::new(),
    }
}

/// The next events, as many as expected, which these have to be.
async fn expect(connection: &ChatConnection, expected: &[ChatEvent]) {
    let mut events = Vec::new();
    let end = Instant::now() + PATIENCE;
    while events.len() < expected.len() && Instant::now() < end {
        events.extend(connection.events());
        sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(events, expected);
}

fn status(status: ChatStatus) -> ChatEvent {
    ChatEvent::Status(status)
}

fn followed(name: &str) -> ChatEvent {
    let author = name.to_owned();
    ChatEvent::Event(Event::Follow { author })
}

fn signing_in() -> ChatEvent {
    status(ChatStatus::SigningIn {
        code: "ABCDEFGH".to_owned(),
        address: "https://www.twitch.tv/activate?device-code=ABCDEFGH".to_owned(),
    })
}

fn reconnecting(why: &str) -> ChatEvent {
    status(ChatStatus::Reconnecting {
        after: FIRST_RETRY,
        why: why.to_owned(),
    })
}

fn ended(error: ChatError) -> ChatEvent {
    status(ChatStatus::Ended(error))
}

#[tokio::test]
async fn the_first_time_the_streamer_signs_in_and_then_events_arrive_once_each() {
    let mind = Mind {
        pending: Some(1),
        ..Mind::default()
    };
    let twitch = Twitch::new(mind).await;
    let connection = twitch.connect(None);
    let mut socket = twitch.welcome("s1").await;
    let connected = [
        status(ChatStatus::Connecting),
        signing_in(),
        status(ChatStatus::Connecting),
        ChatEvent::SignedIn(sign_in("allowed", "R1")),
        status(ChatStatus::Connected),
    ];
    expect(&connection, &connected).await;
    let wanted = twitch.asked("/eventsub/subscriptions");
    assert_eq!(wanted.len(), 3);
    for (wanted, kind) in wanted.iter().zip([CHAT_MESSAGE, CHAT_NOTIFICATION, FOLLOW]) {
        assert!(
            wanted.contains(kind) && wanted.contains("\"s1\""),
            "{wanted}"
        );
    }

    for (id, name) in [("1", "Bo"), ("1", "Bo"), ("2", "Cy")] {
        follow(&mut socket, id, name).await;
    }
    send(&mut socket, ("3", "session_keepalive", None), json!({})).await;
    let unreadable = json!({"subscription": {}, "event": {}});
    send(&mut socket, ("4", "notification", Some(FOLLOW)), unreadable).await;
    follow(&mut socket, "5", "Di").await;
    let shown = [followed("Bo"), followed("Cy"), followed("Di")];
    expect(&connection, &shown).await;
}

#[tokio::test]
async fn a_sign_in_that_holds_is_used_and_one_that_ran_out_is_renewed() {
    let twitch = Twitch::new(takes("good", "R0")).await;
    let connection = twitch.connect(Some(sign_in("good", "R0")));
    let _socket = twitch.welcome("s1").await;
    let connected = [
        status(ChatStatus::Connecting),
        status(ChatStatus::Connected),
    ];
    expect(&connection, &connected).await;

    let connection = twitch.connect(Some(sign_in("ran-out", "R0")));
    let _socket = twitch.welcome("s2").await;
    let renewed = [
        status(ChatStatus::Connecting),
        ChatEvent::SignedIn(sign_in("renewed", "R2")),
        status(ChatStatus::Connected),
    ];
    expect(&connection, &renewed).await;
    assert_eq!(twitch.asked("/device").len(), 0);
}

#[tokio::test]
async fn a_sign_in_that_was_taken_back_is_forgotten_and_asked_for_again() {
    let twitch = Twitch::new(takes("other", "other")).await;
    let connection = twitch.connect(Some(sign_in("old", "R0")));
    let _socket = twitch.welcome("s1").await;
    let expected = [
        status(ChatStatus::Connecting),
        ChatEvent::SignedOut,
        signing_in(),
        status(ChatStatus::Connecting),
        ChatEvent::SignedIn(sign_in("allowed", "R1")),
        status(ChatStatus::Connected),
    ];
    expect(&connection, &expected).await;
}

#[tokio::test]
async fn a_dropped_connection_is_opened_again_but_no_browser_in_the_middle_of_a_stream() {
    let twitch = Twitch::new(takes("good", "R0")).await;
    let connection = twitch.connect(Some(sign_in("good", "R0")));
    let socket = twitch.welcome("s1").await;
    let connected = [
        status(ChatStatus::Connecting),
        status(ChatStatus::Connected),
    ];
    expect(&connection, &connected).await;

    drop(socket);
    let mut socket = twitch.welcome("s2").await;
    let mut events = Vec::new();
    while events.len() < 2 {
        events.extend(connection.events());
        sleep(Duration::from_millis(5)).await;
    }
    assert!(matches!(
        events[0],
        ChatEvent::Status(ChatStatus::Reconnecting { .. })
    ));
    assert_eq!(events[1], status(ChatStatus::Connected));
    assert_eq!(twitch.asked("/eventsub/subscriptions").len(), 6);

    *twitch.mind.lock().unwrap() = takes("other", "other");
    socket.close(None).await.unwrap();
    let expected = [
        reconnecting("Twitch closed the connection"),
        ChatEvent::SignedOut,
        ended(ChatError::SignInEnded),
    ];
    expect(&connection, &expected).await;
    assert_eq!(twitch.asked("/device").len(), 0);
}

#[tokio::test]
async fn a_new_address_takes_over_without_losing_or_repeating_an_event() {
    let twitch = Twitch::new(takes("good", "R0")).await;
    let connection = twitch.connect(Some(sign_in("good", "R0")));
    let mut old = twitch.welcome("s1").await;
    let elsewhere = json!({"session": {"id": "s1", "status": "reconnecting", "keepalive_timeout_seconds": null, "reconnect_url": twitch.addresses.socket}});
    send(&mut old, ("r", "session_reconnect", None), elsewhere).await;
    follow(&mut old, "1", "Bo").await;
    let mut new = twitch.welcome("s1").await;
    follow(&mut new, "1", "Bo").await;
    follow(&mut new, "2", "Cy").await;
    let expected = [
        status(ChatStatus::Connecting),
        status(ChatStatus::Connected),
        followed("Bo"),
        followed("Cy"),
    ];
    expect(&connection, &expected).await;
    let asked = twitch.asked("/eventsub/subscriptions").len();
    assert_eq!(asked, 3, "what was asked for goes along");
}

#[tokio::test]
async fn what_cannot_work_ends_and_says_why() {
    let refuses = Twitch::new(Mind::default()).await;
    let connection = refuses.connect(None);
    let expected = [
        status(ChatStatus::Connecting),
        signing_in(),
        ended(ChatError::NotAllowed),
    ];
    expect(&connection, &expected).await;

    let nowhere = Addresses {
        id: "http://127.0.0.1:1".to_owned(),
        ..refuses.addresses.clone()
    };
    let connection = ChatConnection::start_at(nowhere, None, || {}).unwrap();
    let why = "there is no connection to Twitch".to_owned();
    let expected = [
        status(ChatStatus::Connecting),
        ended(ChatError::Unreachable(why)),
    ];
    expect(&connection, &expected).await;

    let twitch = Twitch::new(takes("good", "R0")).await;
    let connection = twitch.connect(Some(sign_in("good", "R0")));
    let mut socket = twitch.welcome("s1").await;
    let gone = json!({"subscription": {"status": "version_removed"}});
    send(&mut socket, ("1", "revocation", None), gone).await;
    let expected = [
        status(ChatStatus::Connecting),
        status(ChatStatus::Connected),
        ended(ChatError::Refused("version_removed".to_owned())),
    ];
    expect(&connection, &expected).await;
}

#[test]
fn what_is_logged_has_neither_the_keys_nor_the_code() {
    let event = ChatEvent::SignedIn(sign_in("KEY-NOT-TO-SHOW", "KEY-NOT-TO-SHOW"));
    assert!(!format!("{event:?}").contains("NOT-TO-SHOW"));
    let ChatEvent::Status(status) = signing_in() else {
        panic!("a status");
    };
    assert!(!status.to_string().contains("ABCDEFGH"));
}

/// StarVizion's name at Twitch is taken, and the connection for events works up to where a streamer has to sign in.
#[tokio::test]
#[ignore = "needs the internet and Twitch"]
async fn twitch_gives_a_code_to_sign_in_with_and_welcomes_a_connection() {
    let api = Api::new(Addresses::default()).unwrap();
    let code = api.device_code().await;
    let code = code.unwrap_or_else(|error| panic!("{error}"));
    assert!(code.verification_uri.starts_with("https://www.twitch.tv/"));
    assert!(code.verification_uri.contains(&code.user_code));
    let asked = api.tokens(&code.device_code).await.err().unwrap();
    assert_eq!(asked.to_string(), "authorization_pending (400)");
    let open = open(&api.addresses.socket)
        .await
        .unwrap_or_else(|why| panic!("{why}"));
    assert!(!open.id.is_empty());
}
