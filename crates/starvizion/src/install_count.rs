//! Counts this installation once a day, as long as the user lets it (D119), on a thread of its own, so nothing waits for
//! the network. It sends the version and whether this is Windows or Linux, under a random id, and nothing else.
//!
//! The id is kept in `install-count.json`, beside the settings and outside the database, so that a backup put back on
//! another computer does not make one installation of two.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use starvizion_install_count::Counter;
use starvizion_updates::Installed;

use crate::folders::Folders;
use crate::settings_file;

const FILE: &str = "install-count.json";
const DAY: SignedDuration = SignedDuration::from_hours(24);
/// How often it looks whether a day is over, and tries again if counting failed.
const LOOK_EVERY: Duration = Duration::from_secs(60 * 60);

pub struct InstallCount {
    /// Tells the thread whether the user lets it count. `None` in a StarVizion that is never counted.
    wanted: Option<Sender<bool>>,
    /// What the thread was told last.
    is_on: bool,
}

/// What is kept of this installation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Installation {
    /// Signs in to its anonymous account.
    refresh_token: Option<String>,
    last_counted: Option<Timestamp>,
}

struct Worker {
    counter: Counter,
    file: PathBuf,
}

impl InstallCount {
    /// Starts the thread. Only a StarVizion that was installed or is an AppImage is counted, not one built for oneself.
    pub fn start(folders: &Folders) -> InstallCount {
        // WHY: one with a data folder of its own is a second one beside the daily one, or the one that the release
        // workflow starts to try the setup.
        if folders.named().is_some() || Installed::find(folders.updates()).is_none() {
            return InstallCount::none();
        }
        let (wanted, changes) = mpsc::channel();
        let worker = Worker {
            counter: Counter::firebase(),
            file: folders.settings_file(FILE),
        };
        // WHY: it is not waited for at the end. What it was sending then is sent at the next start.
        let thread = thread::Builder::new()
            .name("install-count".to_owned())
            .spawn(move || worker.run(&changes));
        if let Err(error) = &thread {
            tracing::error!(%error, "this installation cannot be counted");
        }
        InstallCount {
            wanted: thread.is_ok().then_some(wanted),
            is_on: false,
        }
    }

    /// For a StarVizion that is never counted.
    pub fn none() -> InstallCount {
        InstallCount {
            wanted: None,
            is_on: false,
        }
    }

    /// Whether this StarVizion is counted if the user lets it.
    pub fn can_count(&self) -> bool {
        self.wanted.is_some()
    }

    /// Counts, or no longer does, as the user wants it. Never blocks.
    pub fn follow(&mut self, is_on: bool) {
        let Some(wanted) = &self.wanted else {
            return;
        };
        if self.is_on == is_on {
            return;
        }
        self.is_on = is_on;
        if wanted.send(is_on).is_err() {
            tracing::error!("the thread that counts this installation has stopped");
        }
    }
}

impl Worker {
    fn run(&self, changes: &Receiver<bool>) {
        let mut is_on = false;
        loop {
            match changes.recv_timeout(LOOK_EVERY) {
                Ok(wanted) => is_on = wanted,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if !is_on {
                continue;
            }
            if let Err(error) = count_if_due(&self.counter, &self.file, Timestamp::now()) {
                // WHY: StarVizion works without internet, so the user is not told. It tries again in an hour.
                tracing::info!("this installation was not counted: {error}");
            }
        }
    }
}

/// Counts the installation that `file` is about, unless that was done within a day before `now`.
fn count_if_due(counter: &Counter, file: &Path, now: Timestamp) -> Result<(), String> {
    let mut installation: Installation = settings_file::load(file)?.unwrap_or_default();
    if !installation.is_due(now) {
        return Ok(());
    }
    let signed_in = counter
        .sign_in(installation.refresh_token.as_deref())
        .map_err(|error| error.to_string())?;
    installation.refresh_token = Some(signed_in.refresh_token.clone());
    // WHY: saved before it is counted. If it cannot be, it is not counted either, or every start would make one more
    // installation of this one.
    settings_file::save(file, &installation)?;
    let version = starvizion_updates::this_version().to_string();
    counter
        .count(&signed_in, &version)
        .map_err(|error| error.to_string())?;
    installation.last_counted = Some(now);
    settings_file::save(file, &installation)
}

impl Installation {
    fn is_due(&self, now: Timestamp) -> bool {
        // WHY: a time that is yet to come was saved while the clock was wrong, and could stop the count for years.
        self.last_counted
            .is_none_or(|last| last > now || now.duration_since(last) >= DAY)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::settings_file::tests::Folder;

    /// One that is counted, with the test in place of the thread: it gets what the thread is told.
    pub(crate) fn in_place_of_thread() -> (InstallCount, Receiver<bool>) {
        let (wanted, changes) = mpsc::channel();
        let count = InstallCount {
            wanted: Some(wanted),
            is_on: false,
        };
        (count, changes)
    }

    /// Nobody answers there.
    fn without_internet() -> Counter {
        let nowhere = "http://127.0.0.1:1".to_owned();
        Counter {
            sign_up: nowhere.clone(),
            sign_in: nowhere.clone(),
            database: nowhere,
        }
    }

    fn at(time: &str) -> Timestamp {
        time.parse().unwrap()
    }

    #[test]
    fn it_is_due_once_a_day_and_after_the_clock_was_wrong() {
        let mut installation = Installation::default();
        let now = at("2027-01-02T12:00:00Z");
        assert!(installation.is_due(now));
        for (last, is_due) in [
            ("2027-01-02T11:00:00Z", false),
            ("2027-01-01T12:00:01Z", false),
            ("2027-01-01T12:00:00Z", true),
            ("2031-01-01T00:00:00Z", true),
        ] {
            installation.last_counted = Some(at(last));
            assert_eq!(installation.is_due(now), is_due, "{last}");
        }
    }

    #[test]
    fn nothing_is_asked_of_the_network_before_it_is_due() {
        let folder = Folder::new("install-count-due");
        let counted = Installation {
            refresh_token: Some("again".to_owned()),
            last_counted: Some(at("2027-01-02T11:00:00Z")),
        };
        settings_file::save(&folder.file(), &counted).unwrap();
        let count = |now| count_if_due(&without_internet(), &folder.file(), at(now));
        assert_eq!(count("2027-01-02T12:00:00Z"), Ok(()));
        assert!(count("2027-01-03T12:00:00Z").is_err());
        // What was not counted is still due, and is still the same installation.
        assert_eq!(settings_file::load(&folder.file()), Ok(Some(counted)));
    }

    #[test]
    fn the_thread_is_told_only_what_changed() {
        let (mut count, told) = in_place_of_thread();
        for is_on in [false, true, true, false, false] {
            count.follow(is_on);
        }
        assert_eq!(told.try_iter().collect::<Vec<_>>(), [true, false]);
    }
}
