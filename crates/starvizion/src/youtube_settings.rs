//! The YouTube chat settings file, `StarVizion/youtube.json` in the per-user config folder (D31).
//! It holds the API key, so it is kept out of the User Library, which users share, and on Linux
//! only its owner can read it.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use directories::BaseDirs;
use serde::{Deserialize, Serialize};
use starvizion_model::FORMAT_VERSION;
use starvizion_youtube::Settings;

/// The file as written: the shared format version first (D28).
#[derive(Serialize, Deserialize)]
struct SettingsFile {
    format: u64,
    api_key: String,
    stream: String,
}

/// `StarVizion/youtube.json` in the per-user config folder (`~/.config` on Linux, `%APPDATA%` on
/// Windows).
pub fn default_path() -> Result<PathBuf, String> {
    let base = BaseDirs::new().ok_or("the per-user config folder could not be found")?;
    Ok(base.config_dir().join("StarVizion").join("youtube.json"))
}

/// The saved settings; empty ones if nothing was saved yet.
pub fn load(path: &Path) -> Result<Settings, String> {
    let json = match fs::read_to_string(path) {
        Ok(json) => json,
        // WHY: no file is the first run, not a fault.
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Settings::default()),
        Err(error) => return Err(format!("{} could not be read: {error}", path.display())),
    };
    let file: SettingsFile = serde_json::from_str(&json)
        .map_err(|error| format!("{} is not a settings file: {error}", path.display()))?;
    if file.format > FORMAT_VERSION {
        return Err(format!(
            "{} was written by a newer StarVizion (format {}; this one reads format \
             {FORMAT_VERSION}), so it was not read",
            path.display(),
            file.format
        ));
    }
    Ok(Settings {
        api_key: file.api_key,
        stream: file.stream,
    })
}

/// Writes `settings` to a temporary file beside `path`, readable by its owner only, then renames
/// it over `path`, so a crash never leaves half a file.
pub fn save(path: &Path, settings: &Settings) -> Result<(), String> {
    let failed = |error: io::Error| format!("{} could not be written: {error}", path.display());
    let file = SettingsFile {
        format: FORMAT_VERSION,
        api_key: settings.api_key.clone(),
        stream: settings.stream.clone(),
    };
    let json = serde_json::to_string_pretty(&file)
        .expect("the settings file has string keys only, so it always serialises to JSON");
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
mod tests {
    use super::*;

    /// A folder of its own under the system temp folder, removed when the test ends.
    struct Folder(PathBuf);

    impl Folder {
        fn new(test: &str) -> Folder {
            let path =
                std::env::temp_dir().join(format!("starvizion-{test}-{}", std::process::id()));
            // WHY: a folder left by an earlier run that was stopped would make the test unreliable.
            let _ = fs::remove_dir_all(&path);
            Folder(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            // WHY: cleaning up after a test; a leftover temp folder is harmless.
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn settings() -> Settings {
        Settings {
            api_key: "key".to_owned(),
            stream: "https://youtu.be/dQw4w9WgXcQ".to_owned(),
        }
    }

    #[test]
    fn nothing_saved_yet_is_empty_settings() {
        let folder = Folder::new("youtube-none");
        assert_eq!(
            load(&folder.0.join("youtube.json")),
            Ok(Settings::default())
        );
    }

    #[test]
    fn saved_settings_load_again() {
        let folder = Folder::new("youtube-saved");
        let path = folder.0.join("youtube.json");
        save(&path, &settings()).unwrap();
        save(&path, &settings()).unwrap();
        assert_eq!(load(&path), Ok(settings()));
    }

    #[cfg(unix)]
    #[test]
    fn only_the_owner_can_read_the_file() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("youtube-private");
        let path = folder.0.join("youtube.json");
        save(&path, &settings()).unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn a_file_from_a_newer_starvizion_is_refused() {
        let folder = Folder::new("youtube-newer");
        let path = folder.0.join("youtube.json");
        fs::create_dir_all(&folder.0).unwrap();
        let newer = FORMAT_VERSION + 1;
        fs::write(
            &path,
            format!(r#"{{"format": {newer}, "api_key": "", "stream": ""}}"#),
        )
        .unwrap();
        assert!(load(&path).unwrap_err().contains("newer StarVizion"));
    }
}
