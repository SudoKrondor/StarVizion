//! Counting, with a server on this computer in place of Firebase.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;

use starvizion_install_count::{CountError, Counter};

const NEW_ACCOUNT: &str = r#"{"localId": "new", "idToken": "pass-new", "refreshToken": "again-new", "expiresIn": "3600"}"#;
const RENEWED: &str = r#"{"user_id": "old", "id_token": "pass-old", "refresh_token": "again-old", "expires_in": "3600"}"#;

/// The path of a request without its key, its `Authorization`, and its body.
type Request = (String, Option<String>, String);

/// Answers signing up, signing in and writing with these statuses, and keeps what was asked.
fn serve(sign_up: u16, sign_in: u16, write: u16) -> (Counter, Arc<Mutex<Vec<Request>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let requests = Arc::clone(&asked);
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let request = read(&mut BufReader::new(stream.try_clone().unwrap()));
            let (status, body) = match request.0.as_str() {
                "/sign-up" => (sign_up, NEW_ACCOUNT),
                "/sign-in" => (sign_in, RENEWED),
                _ => (write, "{}"),
            };
            requests.lock().unwrap().push(request);
            let length = body.len();
            write!(
                stream,
                "HTTP/1.1 {status} X\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
            )
            .unwrap();
        }
    });
    let counter = Counter {
        sign_up: format!("{address}/sign-up"),
        sign_in: format!("{address}/sign-in"),
        database: address,
    };
    (counter, asked)
}

fn read(stream: &mut impl BufRead) -> Request {
    let mut first = String::new();
    stream.read_line(&mut first).unwrap();
    let path = first.split([' ', '?']).nth(1).unwrap().to_owned();
    let (mut pass, mut length) = (None, 0);
    loop {
        let mut line = String::new();
        stream.read_line(&mut line).unwrap();
        let Some((name, value)) = line.trim_end().split_once(": ") else {
            break;
        };
        match name.to_ascii_lowercase().as_str() {
            "authorization" => pass = Some(value.to_owned()),
            "content-length" => length = value.parse().unwrap(),
            _ => {}
        }
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body).unwrap();
    (path, pass, String::from_utf8(body).unwrap())
}

fn paths(asked: &Mutex<Vec<Request>>) -> Vec<String> {
    let asked = asked.lock().unwrap();
    asked.iter().map(|(path, ..)| path.clone()).collect()
}

#[test]
fn a_new_installation_sends_its_version_and_system_and_nothing_else() {
    let (counter, asked) = serve(200, 200, 200);
    let signed_in = counter.sign_in(None).unwrap();
    assert_eq!(signed_in.refresh_token, "again-new");
    counter.count(&signed_in, "0.5.1").unwrap();

    let asked = asked.lock().unwrap();
    let (path, pass, body) = &asked[1];
    assert_eq!(asked.len(), 2);
    let documents = "projects/elite-intel-firebase/databases/(default)/documents";
    assert_eq!(*path, format!("/{documents}:commit"));
    assert_eq!(pass.as_deref(), Some("Bearer pass-new"));
    let sent: serde_json::Value = serde_json::from_str(body).unwrap();
    let expected = serde_json::json!({"writes": [{
        "update": {
            "name": format!("{documents}/starvizion-installs/new"),
            "fields": {
                "appVersion": {"stringValue": "0.5.1"},
                "os": {"stringValue": std::env::consts::OS},
            },
        },
        "updateTransforms": [{"fieldPath": "updatedAt", "setToServerValue": "REQUEST_TIME"}],
    }]});
    assert_eq!(sent, expected);
}

#[test]
fn one_counted_before_stays_the_same_one() {
    let (counter, asked) = serve(200, 200, 200);
    let signed_in = counter.sign_in(Some("again-old")).unwrap();
    assert_eq!(signed_in.refresh_token, "again-old");
    assert_eq!(paths(&asked), ["/sign-in"]);
    let form = &asked.lock().unwrap()[0].2;
    assert_eq!(form, "grant_type=refresh_token&refresh_token=again-old");
}

#[test]
fn one_that_firebase_no_longer_knows_gets_a_new_account() {
    let (counter, asked) = serve(200, 400, 200);
    let signed_in = counter.sign_in(Some("gone")).unwrap();
    assert_eq!(signed_in.refresh_token, "again-new");
    assert_eq!(paths(&asked), ["/sign-in", "/sign-up"]);
}

#[test]
fn trouble_at_firebase_makes_no_second_account() {
    let (counter, asked) = serve(200, 503, 200);
    let refused = counter.sign_in(Some("again-old"));
    assert_eq!(refused, Err(CountError::Refused(503)));
    assert_eq!(paths(&asked), ["/sign-in"]);
}

#[test]
fn a_second_count_on_the_same_day_is_refused_and_that_is_fine() {
    let (counter, _) = serve(200, 200, 403);
    let signed_in = counter.sign_in(None).unwrap();
    assert_eq!(counter.count(&signed_in, "0.5.1"), Ok(()));
    let (counter, _) = serve(200, 200, 429);
    let refused = counter.count(&signed_in, "0.5.1");
    assert_eq!(refused, Err(CountError::Refused(429)));
}
