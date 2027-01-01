//! Where new versions come from: StarVizion's releases on GitHub.

use std::error::Error;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::Duration;

use minisign_verify::{PublicKey, Signature};
use reqwest::{Client, Response, StatusCode};
use semver::Version;

use crate::UpdateError;

/// How long GitHub may take to say which versions there are.
const LOOK_TIMEOUT: Duration = Duration::from_secs(20);
/// How long a download may stand still. It may take as long as it needs while it goes on.
const STALL_TIMEOUT: Duration = Duration::from_secs(30);
/// The newest releases asked for. The newest version is among them, as they come newest first.
const RELEASES: &str = "30";
// WHY: bounds on what a server may send. The program is about 16 MB.
const MOST_ANSWER: usize = 4 * 1024 * 1024;
const MOST_SIGNATURE: usize = 4 * 1024;
const MOST_DOWNLOAD: usize = 256 * 1024 * 1024;
/// How much of what is new is kept.
const MOST_NOTES: usize = 20_000;
/// The heading in `packaging/release-notes.md` where what is new ends and how to install begins.
const INSTALL_HEADING: &str = "## Install it on Windows";

/// Where releases are listed and downloaded, and the key they are signed with.
#[derive(Debug, Clone)]
pub struct Source {
    /// Lists the releases, as GitHub's API does.
    pub list: String,
    /// Before the tag and the name of a file.
    pub downloads: String,
    /// Before the tag, for the page a person reads.
    pub pages: String,
    /// The public key, as minisign writes it.
    pub key: String,
}

/// A version that can be downloaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// What is new, in Markdown, without how to install it.
    pub notes: String,
    /// The page to download it from by hand.
    pub page: String,
}

/// A release as GitHub's API describes it.
#[derive(serde::Deserialize)]
struct Listed {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    body: Option<String>,
}

impl Source {
    /// StarVizion's own releases, signed with the key in `packaging/update-key.pub`.
    pub fn github() -> Source {
        let page = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases");
        Source {
            list: "https://api.github.com/repos/SudoKrondor/StarVizion/releases".to_owned(),
            downloads: format!("{page}/download"),
            pages: format!("{page}/tag"),
            key: include_str!("../../../packaging/update-key.pub").to_owned(),
        }
    }

    /// The newest version if it is newer than `than`: of all releases with `betas`, otherwise the one marked as the
    /// latest.
    ///
    /// # Errors
    ///
    /// Without internet, or if GitHub answers with something else.
    pub fn newer(&self, than: &Version, betas: bool) -> Result<Option<Release>, UpdateError> {
        let listed = wait_for(async {
            match betas {
                true => self.all().await,
                false => self.latest().await,
            }
        })?;
        let newest = (listed.into_iter())
            .filter(|listed| !listed.draft)
            .filter_map(|listed| Some((version_of(&listed.tag_name)?, listed)))
            .max_by(|(one, _), (other, _)| one.cmp(other))
            .filter(|(version, _)| version > than);
        Ok(newest.map(|(version, listed)| Release {
            version,
            notes: what_is_new(&listed.body.unwrap_or_default()),
            page: format!("{}/{}", self.pages, listed.tag_name),
        }))
    }

    /// Downloads `file` of `release` to `to`, and checks that it is signed as that file of that version. `progress`
    /// gets how much is there, in percent, when the server says how much there is.
    ///
    /// # Errors
    ///
    /// If it is not there whole and signed. `to` is removed then.
    pub fn download(
        &self,
        release: &Release,
        file: &str,
        to: &Path,
        progress: impl Fn(u8),
    ) -> Result<(), UpdateError> {
        let done = self.download_and_check(release, file, to, progress);
        if done.is_err() {
            // WHY: what is left is no StarVizion. If it cannot be removed, the next update writes over it.
            let _ = std::fs::remove_file(to);
        }
        done
    }

    fn download_and_check(
        &self,
        release: &Release,
        file: &str,
        to: &Path,
        progress: impl Fn(u8),
    ) -> Result<(), UpdateError> {
        let address = format!("{}/v-{}/{file}", self.downloads, release.version);
        // WHY: made first, so that a folder StarVizion may not write to costs no download.
        let mut target = File::create(to).map_err(|error| not_written(to, error))?;
        let signature = wait_for(async {
            let client = self.client()?;
            let signature = get(&client, &format!("{address}.minisig")).await?;
            let signature = whole(signature, MOST_SIGNATURE).await?;
            let answer = get(&client, &address).await?;
            save(answer, (&mut target, to), progress).await?;
            Ok(signature)
        })?;
        target.sync_all().map_err(|error| not_written(to, error))?;
        drop(target);
        let expected = format!("StarVizion {} {file}", release.version);
        self.check(to, &String::from_utf8_lossy(&signature), &expected)
    }

    /// Whether `file`, as it is on the disk, has our `signature` with the comment `expected`.
    fn check(&self, file: &Path, signature: &str, expected: &str) -> Result<(), UpdateError> {
        let not_ours = |error: minisign_verify::Error| UpdateError::NotOurs(error.to_string());
        let key = PublicKey::decode(&self.key).map_err(not_ours)?;
        let signature = Signature::decode(signature).map_err(not_ours)?;
        let mut verifier = key.verify_stream(&signature).map_err(not_ours)?;
        let not_read = |error| not_written(file, error);
        let mut file = File::open(file).map_err(not_read)?;
        let mut chunk = vec![0; 64 * 1024];
        loop {
            match file.read(&mut chunk).map_err(not_read)? {
                0 => break,
                read => verifier.update(&chunk[..read]),
            }
        }
        verifier.finalize().map_err(not_ours)?;
        // WHY: after the signature, which covers it. An older StarVizion of ours is signed too, and must not be
        // given out as a new one.
        match signature.trusted_comment() {
            comment if comment == expected => Ok(()),
            comment => Err(UpdateError::NotOurs(format!(
                "it is signed as \"{comment}\", not as \"{expected}\""
            ))),
        }
    }

    async fn all(&self) -> Result<Vec<Listed>, UpdateError> {
        let address = format!("{}?per_page={RELEASES}", self.list);
        let answer = get(&self.client()?, &address).await?;
        read_json(&whole(answer, MOST_ANSWER).await?)
    }

    async fn latest(&self) -> Result<Vec<Listed>, UpdateError> {
        let request = self.client()?.get(format!("{}/latest", self.list));
        let answer = request.send().await.map_err(unreachable)?;
        // WHY: how GitHub says that no release is marked as the latest: so far all are betas.
        if answer.status() == StatusCode::NOT_FOUND {
            return Ok(Vec::new());
        }
        let latest = read_json(&whole(taken(answer)?, MOST_ANSWER).await?)?;
        Ok(vec![latest])
    }

    fn client(&self) -> Result<Client, UpdateError> {
        Client::builder()
            // WHY: GitHub answers only to a program that names itself. Nothing more is said, not even the version.
            .user_agent("StarVizion")
            .connect_timeout(LOOK_TIMEOUT)
            .read_timeout(STALL_TIMEOUT)
            // WHY: also where GitHub sends us on to. Only the tests' own server has no HTTPS.
            .https_only(self.list.starts_with("https:"))
            .build()
            .map_err(unreachable)
    }
}

/// Runs `work` on this thread until it is done.
fn wait_for<T>(work: impl Future<Output = Result<T, UpdateError>>) -> Result<T, UpdateError> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| UpdateError::Unreachable(error.to_string()))?
        .block_on(work)
}

/// The version a tag such as `v-0.5.1` names; `None` for any other tag.
fn version_of(tag: &str) -> Option<Version> {
    let version = Version::parse(tag.strip_prefix("v-")?).ok()?;
    version.pre.is_empty().then_some(version)
}

fn what_is_new(body: &str) -> String {
    let new = body
        .lines()
        .take_while(|line| line.trim() != INSTALL_HEADING);
    let new = new.collect::<Vec<_>>().join("\n");
    new.trim().chars().take(MOST_NOTES).collect()
}

async fn get(client: &Client, address: &str) -> Result<Response, UpdateError> {
    taken(client.get(address).send().await.map_err(unreachable)?)
}

fn taken(answer: Response) -> Result<Response, UpdateError> {
    match answer.status() {
        status if status.is_success() => Ok(answer),
        status => Err(UpdateError::Refused(format!("it answered {status}"))),
    }
}

/// All of an answer, of `most` bytes at most.
async fn whole(mut answer: Response, most: usize) -> Result<Vec<u8>, UpdateError> {
    let mut whole = Vec::new();
    while let Some(chunk) = answer.chunk().await.map_err(unreachable)? {
        whole.extend_from_slice(&chunk);
        if whole.len() > most {
            return Err(UpdateError::TooLarge);
        }
    }
    Ok(whole)
}

async fn save(
    mut answer: Response,
    (target, path): (&mut File, &Path),
    progress: impl Fn(u8),
) -> Result<(), UpdateError> {
    let all = answer.content_length().filter(|&all| all > 0);
    let mut saved = 0;
    while let Some(chunk) = answer.chunk().await.map_err(unreachable)? {
        saved += chunk.len();
        if saved > MOST_DOWNLOAD {
            return Err(UpdateError::TooLarge);
        }
        target
            .write_all(&chunk)
            .map_err(|error| not_written(path, error))?;
        if let Some(all) = all {
            progress((saved as u64 * 100 / all).min(100) as u8);
        }
    }
    Ok(())
}

fn read_json<T: serde::de::DeserializeOwned>(json: &[u8]) -> Result<T, UpdateError> {
    serde_json::from_slice(json)
        .map_err(|error| UpdateError::Refused(format!("its answer was not understood: {error}")))
}

fn not_written(path: &Path, error: io::Error) -> UpdateError {
    UpdateError::NotWritten {
        path: path.to_owned(),
        error,
    }
}

/// WHY: reqwest's own message only says that sending failed. The last reason under it says why.
fn unreachable(error: reqwest::Error) -> UpdateError {
    let mut why: &dyn Error = &error;
    while let Some(under) = why.source() {
        why = under;
    }
    UpdateError::Unreachable(why.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_tag_of_ours_names_a_version() {
        assert_eq!(version_of("v-0.5.1"), Some(Version::new(0, 5, 1)));
        for other in ["v0.5.1", "0.5.1", "v-0.5", "v-0.5.1-rc1", "v-"] {
            assert_eq!(version_of(other), None, "{other}");
        }
    }

    #[test]
    fn what_is_new_ends_where_how_to_install_begins() {
        // WHY: GitHub writes `\r\n` once the text was changed on its page.
        let body = "\nFaster.\r\n\r\n- Glow\r\n\r\n## Install it on Windows\r\n\r\n1. Download";
        assert_eq!(what_is_new(body), "Faster.\n\n- Glow");
        assert_eq!(what_is_new("All of it"), "All of it");
    }

    #[test]
    fn the_notes_in_the_repository_have_the_heading() {
        let notes = include_str!("../../../packaging/release-notes.md");
        assert!(notes.lines().any(|line| line == INSTALL_HEADING));
    }

    #[test]
    fn the_key_in_the_repository_is_one() {
        assert!(PublicKey::decode(&Source::github().key).is_ok());
    }
}
