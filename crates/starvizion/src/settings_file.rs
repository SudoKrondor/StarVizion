//! The app's own small settings files, in `StarVizion/` in the per-user config folder
//! (`~/.config` on Linux, `%APPDATA%` on Windows): `youtube.json`, `shown-vizlets.json`, and
//! each device's `.svdevice` file in `Devices`.
//! Each is JSON with the shared format version first (D28), written whole to a temporary file
//! and renamed into place, so a crash never leaves half a file. Only their owner can read them,
//! as one holds the YouTube API key.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use directories::BaseDirs;
use serde::Serialize;
use serde::de::DeserializeOwned;
use starvizion_model::FORMAT_VERSION;

/// A file as written: the format version, then the settings' own fields.
#[derive(serde::Serialize, serde::Deserialize)]
struct Versioned<T> {
    format: u64,
    #[serde(flatten)]
    settings: T,
}

/// Where the settings file `name` lives.
pub fn path(name: &str) -> Result<PathBuf, String> {
    let base = BaseDirs::new().ok_or("the per-user config folder could not be found")?;
    Ok(base.config_dir().join("StarVizion").join(name))
}

/// The settings in `path`; `None` if nothing was saved there yet.
pub fn load<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, String> {
    let json = match fs::read_to_string(path) {
        Ok(json) => json,
        // WHY: no file is the first run, not a fault.
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("{} could not be read: {error}", path.display())),
    };
    let file: Versioned<T> = serde_json::from_str(&json)
        .map_err(|error| format!("{} is not a settings file: {error}", path.display()))?;
    if file.format > FORMAT_VERSION {
        return Err(format!(
            "{} was written by a newer StarVizion (format {}; this one reads format \
             {FORMAT_VERSION}), so it was not read",
            path.display(),
            file.format
        ));
    }
    Ok(Some(file.settings))
}

/// Writes `settings` to `path`.
pub fn save<T: Serialize>(path: &Path, settings: &T) -> Result<(), String> {
    let failed = |error: io::Error| format!("{} could not be written: {error}", path.display());
    let file = Versioned {
        format: FORMAT_VERSION,
        settings,
    };
    let json = serde_json::to_string_pretty(&file)
        .map_err(|error| format!("{} could not be written: {error}", path.display()))?;
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(failed)?;
    }
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = PathBuf::from(temporary);
    write_owner_only(&temporary, &json)
        .and_then(|()| fs::rename(&temporary, path))
        .map_err(failed)
}

/// Saves one settings file off the render thread, always ending with the latest value: two quick
/// saves never run at once, and one that comes while a save runs is written after it. Waits for
/// the last save when dropped, so closing the app loses nothing.
pub struct LatestSave<T> {
    path: Result<PathBuf, String>,
    /// Names the settings in log messages.
    what: &'static str,
    pending: Arc<Mutex<Pending<T>>>,
    thread: Option<JoinHandle<()>>,
}

/// What the saving thread is to write next, and whether one is running to write it.
struct Pending<T> {
    next: Option<T>,
    running: bool,
}

impl<T: Serialize + Send + 'static> LatestSave<T> {
    pub fn new(path: Result<PathBuf, String>, what: &'static str) -> LatestSave<T> {
        LatestSave {
            path,
            what,
            pending: Arc::new(Mutex::new(Pending {
                next: None,
                running: false,
            })),
            thread: None,
        }
    }

    /// Saves `settings`, replacing any value not yet written. A failure is logged.
    pub fn save(&mut self, settings: T) {
        let what = self.what;
        let path = match &self.path {
            Ok(path) => path.clone(),
            Err(error) => {
                tracing::warn!("the {what} were not saved: {error}");
                return;
            }
        };
        let start = {
            let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
            pending.next = Some(settings);
            !std::mem::replace(&mut pending.running, true)
        };
        if !start {
            return;
        }
        // WHY: not running any more, so this only collects a finished thread.
        if let Some(finished) = self.thread.take() {
            let _ = finished.join();
        }
        let pending = Arc::clone(&self.pending);
        let spawned = thread::Builder::new()
            .name("settings-save".to_owned())
            .spawn(move || write_latest(&path, &pending, what));
        match spawned {
            Ok(thread) => self.thread = Some(thread),
            Err(error) => {
                tracing::error!("the {what} were not saved: {error}");
                let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
                pending.running = false;
            }
        }
    }
}

impl<T> Drop for LatestSave<T> {
    fn drop(&mut self) {
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::error!("saving the {} stopped unexpectedly", self.what);
        }
    }
}

/// Writes the latest value until there is none left.
fn write_latest<T: Serialize>(path: &Path, pending: &Mutex<Pending<T>>, what: &str) {
    loop {
        let next = {
            let mut pending = pending.lock().unwrap_or_else(PoisonError::into_inner);
            match pending.next.take() {
                Some(next) => next,
                None => {
                    pending.running = false;
                    return;
                }
            }
        };
        if let Err(error) = save(path, &next) {
            tracing::error!("the {what} were not saved: {error}");
        }
    }
}

fn write_owner_only(path: &Path, contents: &str) -> io::Result<()> {
    match fs::remove_file(path) {
        // WHY: a temporary file left by a crash may have been made before files were owner-only;
        // a fresh one gets the permissions below.
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    owner_only(&mut options);
    let mut file = options.open(path)?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()
}

#[cfg(unix)]
fn owner_only(options: &mut OpenOptions) {
    use std::os::unix::fs::OpenOptionsExt;
    options.mode(0o600);
}

// WHY: on Windows the per-user config folder (%APPDATA%) is already readable only by its user.
#[cfg(not(unix))]
fn owner_only(_options: &mut OpenOptions) {}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A folder of its own under the system temp folder, removed when the test ends.
    pub(crate) struct Folder(PathBuf);

    impl Folder {
        pub(crate) fn new(test: &str) -> Folder {
            let path =
                std::env::temp_dir().join(format!("starvizion-{test}-{}", std::process::id()));
            // WHY: a folder left by an earlier run that was stopped would make the test unreliable.
            let _ = fs::remove_dir_all(&path);
            Folder(path)
        }

        pub(crate) fn file(&self) -> PathBuf {
            self.0.join("settings.json")
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            // WHY: cleaning up after a test; a leftover temp folder is harmless.
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    struct Example {
        name: String,
    }

    fn example() -> Example {
        Example {
            name: "value".to_owned(),
        }
    }

    #[test]
    fn quick_saves_end_with_the_latest_value() {
        let folder = Folder::new("settings-latest");
        let mut saver = LatestSave::new(Ok(folder.file()), "test settings");
        for number in 0..50 {
            saver.save(Example {
                name: number.to_string(),
            });
        }
        drop(saver);
        let saved = load::<Example>(&folder.file()).unwrap().unwrap();
        assert_eq!(saved.name, "49");
    }

    #[test]
    fn nothing_saved_yet_is_none() {
        let folder = Folder::new("settings-none");
        assert_eq!(load::<Example>(&folder.file()), Ok(None));
    }

    #[test]
    fn saved_settings_load_again_with_the_format_version_first() {
        let folder = Folder::new("settings-saved");
        save(&folder.file(), &example()).unwrap();
        save(&folder.file(), &example()).unwrap();
        assert_eq!(load(&folder.file()), Ok(Some(example())));
        let json = fs::read_to_string(folder.file()).unwrap();
        assert!(json.starts_with(&format!("{{\n  \"format\": {FORMAT_VERSION},")));
    }

    #[cfg(unix)]
    #[test]
    fn only_the_owner_can_read_the_file() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("settings-private");
        save(&folder.file(), &example()).unwrap();
        let mode = fs::metadata(folder.file()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn a_file_from_a_newer_starvizion_is_refused() {
        let folder = Folder::new("settings-newer");
        fs::create_dir_all(&folder.0).unwrap();
        let newer = FORMAT_VERSION + 1;
        fs::write(
            folder.file(),
            format!(r#"{{"format": {newer}, "name": ""}}"#),
        )
        .unwrap();
        assert!(
            load::<Example>(&folder.file())
                .unwrap_err()
                .contains("newer StarVizion")
        );
    }

    #[test]
    fn a_file_without_a_format_version_is_refused() {
        let folder = Folder::new("settings-unversioned");
        fs::create_dir_all(&folder.0).unwrap();
        fs::write(folder.file(), r#"{"name": ""}"#).unwrap();
        assert!(load::<Example>(&folder.file()).is_err());
    }
}
