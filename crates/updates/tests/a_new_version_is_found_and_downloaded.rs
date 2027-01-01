//! Looking and downloading, from a server on this computer in place of GitHub. The files are signed with a key that was
//! made for these tests and thrown away.

use std::cell::RefCell;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

use starvizion_updates::{Release, Source, UpdateError, Version};

const KEY: &str = include_str!("files/key.pub");
const FILE: &str = "StarVizion-x86_64.AppImage";
const NEW: &[u8] = include_bytes!("files/StarVizion-x86_64.AppImage");
const SIGNED: &[u8] = include_bytes!("files/signed-as-0.6.0.minisig");
/// The same file, signed as an older version.
const SIGNED_AS_OLDER: &[u8] = include_bytes!("files/signed-as-0.5.0.minisig");

/// What the server answers to a path: how many bytes it says there are, and the bytes.
type Answer = (&'static str, usize, Vec<u8>);

/// Answers `answers`, and 404 to everything else. Also gives every path asked for.
fn serve(answers: Vec<Answer>) -> (Source, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let paths = Arc::clone(&asked);
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
            let first = lines.next().unwrap().unwrap();
            while lines.next().is_some_and(|line| !line.unwrap().is_empty()) {}
            let path = first.split(' ').nth(1).unwrap().to_owned();
            let answer = answers.iter().find(|(at, ..)| *at == path);
            let (status, length, body) = match answer {
                Some((_, length, body)) => ("200 OK", *length, body.as_slice()),
                None => ("404 Not Found", 0, &[][..]),
            };
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
            );
            paths.lock().unwrap().push(path);
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(body).unwrap();
        }
    });
    let source = Source {
        list: format!("{address}/releases"),
        downloads: format!("{address}/download"),
        pages: "https://example.org/tag".to_owned(),
        key: KEY.to_owned(),
    };
    (source, asked)
}

fn whole(path: &'static str, body: &[u8]) -> Answer {
    (path, body.len(), body.to_vec())
}

fn listed(tag: &str, draft: bool) -> String {
    format!(
        r###"{{"tag_name": "{tag}", "draft": {draft}, "prerelease": true,
            "body": "In {tag}\n\n## Install it on Windows\n\nDownload it"}}"###
    )
}

fn version(version: &str) -> Version {
    Version::parse(version).unwrap()
}

fn newer(source: &Source, than: &str, betas: bool) -> Option<Release> {
    source.newer(&version(than), betas).unwrap()
}

/// A release list whose newest version is not its first, with one that is not published, and 0.5.1 marked as the latest.
fn with_releases() -> (Source, Arc<Mutex<Vec<String>>>) {
    let all = [
        listed("v-0.5.2", false),
        listed("v-0.10.0", false),
        listed("v-0.11.0", true),
        listed("nightly", false),
    ];
    serve(vec![
        whole(
            "/releases?per_page=30",
            format!("[{}]", all.join(",")).as_bytes(),
        ),
        whole("/releases/latest", listed("v-0.5.1", false).as_bytes()),
    ])
}

#[test]
fn with_betas_the_newest_of_all_is_offered() {
    let (source, _) = with_releases();
    let release = newer(&source, "0.5.0", true).unwrap();
    assert_eq!(release.version, version("0.10.0"));
    assert_eq!(release.notes, "In v-0.10.0");
    assert_eq!(release.page, "https://example.org/tag/v-0.10.0");
}

#[test]
fn without_betas_only_the_latest_is_offered_and_no_other_is_asked_for() {
    let (source, asked) = with_releases();
    let release = newer(&source, "0.5.0", false).unwrap();
    assert_eq!(release.version, version("0.5.1"));
    assert_eq!(*asked.lock().unwrap(), ["/releases/latest"]);
}

#[test]
fn the_same_or_an_older_version_is_never_offered() {
    let (source, _) = with_releases();
    assert_eq!(newer(&source, "0.10.0", true), None);
    assert_eq!(newer(&source, "0.10.1", true), None);
    // A beta whose user wants no more of them stays until production has caught up.
    assert_eq!(newer(&source, "0.5.2", false), None);
    // One that is being worked on comes before its release.
    assert!(newer(&source, "0.10.0-dev", true).is_some());
}

#[test]
fn nothing_is_offered_while_no_release_is_the_latest() {
    let (source, _) = serve(Vec::new());
    assert_eq!(newer(&source, "0.5.0", false), None);
}

#[test]
fn without_a_connection_or_with_another_answer_it_says_why() {
    let (mut source, _) = serve(vec![whole("/releases/latest", b"<html>Sign in</html>")]);
    let than = version("0.5.0");
    let error = source.newer(&than, false).unwrap_err();
    assert!(matches!(error, UpdateError::Refused(_)), "{error}");
    // WHY: bound and let go of, so nothing listens there.
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    source.list = format!("http://{}", free.local_addr().unwrap());
    drop(free);
    let error = source.newer(&than, true).unwrap_err();
    assert!(matches!(error, UpdateError::Unreachable(_)), "{error}");
}

/// Downloads 0.6.0 from a server with `file` and `signature`. Gives what came of it and what is on the disk then.
fn download(
    test: &str,
    file: Answer,
    signature: &[u8],
) -> (Result<(), UpdateError>, Option<Vec<u8>>, Vec<u8>) {
    let signature = whole(
        "/download/v-0.6.0/StarVizion-x86_64.AppImage.minisig",
        signature,
    );
    let (source, _) = serve(vec![file, signature]);
    let release = Release {
        version: version("0.6.0"),
        notes: String::new(),
        page: String::new(),
    };
    let name = format!("starvizion-download-{test}-{}", std::process::id());
    let to: PathBuf = std::env::temp_dir().join(name);
    let progress = RefCell::new(Vec::new());
    let done = source.download(&release, FILE, &to, |percent| {
        progress.borrow_mut().push(percent)
    });
    let there = fs::read(&to).ok();
    // WHY: cleaning up after a test; it is not there when the download was refused.
    let _ = fs::remove_file(&to);
    (done, there, progress.into_inner())
}

const AT: &str = "/download/v-0.6.0/StarVizion-x86_64.AppImage";

#[test]
fn a_signed_version_is_downloaded_whole() {
    let (done, there, progress) = download("signed", whole(AT, NEW), SIGNED);
    done.unwrap();
    assert_eq!(there.as_deref(), Some(NEW));
    assert_eq!(progress.last(), Some(&100));
}

/// It is refused as not ours, and nothing of it is left.
fn is_refused(test: &str, file: Answer, signature: &[u8]) {
    let (done, there, _) = download(test, file, signature);
    let error = done.unwrap_err();
    assert!(matches!(error, UpdateError::NotOurs(_)), "{test}: {error}");
    assert_eq!(there, None, "{test}");
}

#[test]
fn what_is_not_signed_as_this_version_is_refused() {
    let mut changed = NEW.to_vec();
    changed[0] ^= 1;
    is_refused("changed", whole(AT, &changed), SIGNED);
    is_refused("older", whole(AT, NEW), SIGNED_AS_OLDER);
    is_refused("no-signature", whole(AT, NEW), b"Not a signature");
    // The signed comment is changed to the version asked for.
    let forged = String::from_utf8_lossy(SIGNED_AS_OLDER).replace("0.5.0", "0.6.0");
    is_refused("forged", whole(AT, NEW), forged.as_bytes());
}

#[test]
fn a_download_that_stops_halfway_leaves_nothing() {
    let half = (AT, NEW.len(), NEW[..20].to_vec());
    let (done, there, _) = download("half", half, SIGNED);
    let error = done.unwrap_err();
    assert!(matches!(error, UpdateError::Unreachable(_)), "{error}");
    assert_eq!(there, None);
}
