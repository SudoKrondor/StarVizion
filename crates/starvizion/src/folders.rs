//! Where StarVizion keeps things: the database in `StarVizion/` in the per-user data folder
//! (`~/.local/share` on Linux, `%APPDATA%` on Windows), the settings files in `StarVizion/` in
//! the per-user config folder (`~/.config`, `%APPDATA%`). `--data-folder FOLDER` puts all of it
//! in that folder instead, so a development build can run beside the one in daily use.
//!
//! Only one StarVizion uses a folder at a time: two would write over each other's changes
//! (Krondor, 2026-12-24, D77).

use std::ffi::OsString;
use std::fs::{self, File, TryLockError};
use std::path::PathBuf;

use directories::BaseDirs;

const ARGUMENT: &str = "--data-folder";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    data: PathBuf,
    settings: PathBuf,
    /// The folder named at the start, if one was.
    named: Option<PathBuf>,
}

/// Held for as long as this StarVizion runs. The operating system lets go of it when the program
/// ends, also when it is stopped by force.
#[derive(Debug)]
pub struct Lock {
    _file: File,
}

impl Folders {
    /// The usual folders, or the one the program's `arguments` name.
    ///
    /// # Errors
    ///
    /// An argument that is not understood, or no per-user folders. The message is for the user.
    pub fn from_arguments(
        mut arguments: impl Iterator<Item = OsString>,
    ) -> Result<Folders, String> {
        let Some(argument) = arguments.next() else {
            let base = BaseDirs::new().ok_or("Your user folder could not be found.")?;
            return Ok(Folders {
                data: base.data_dir().join("StarVizion"),
                settings: base.config_dir().join("StarVizion"),
                named: None,
            });
        };
        if argument != ARGUMENT {
            return Err(format!(
                "\"{}\" is not something StarVizion knows. It takes {ARGUMENT} FOLDER.",
                argument.display()
            ));
        }
        let folder = arguments
            .next()
            .ok_or_else(|| format!("{ARGUMENT} needs a folder after it."))?;
        Ok(Folders {
            data: PathBuf::from(&folder),
            settings: PathBuf::from(&folder),
            named: Some(PathBuf::from(folder)),
        })
    }

    /// The folder named at the start, for a StarVizion that is to take the place of this one.
    pub fn named(&self) -> Option<PathBuf> {
        let named = self.named.as_ref()?;
        // WHY: on Windows the setup starts the new one, from another folder than this one was started in.
        Some(std::path::absolute(named).unwrap_or_else(|_| named.clone()))
    }

    pub fn database(&self) -> PathBuf {
        self.data.join("starvizion.db")
    }

    /// Where the copies of the sound files are, next to the database (D105).
    pub fn sounds(&self) -> PathBuf {
        self.data.join("sounds")
    }

    /// Where the backups are (D78).
    pub fn backups(&self) -> PathBuf {
        self.data.join("backups")
    }

    /// Where a file is packed to be exported, and unpacked when it is imported (D78).
    pub fn exchange(&self) -> PathBuf {
        self.data.join("exchange")
    }

    /// Where the setup of a new version is downloaded to on Windows (D114).
    pub fn updates(&self) -> PathBuf {
        self.data.join("updates")
    }

    /// Where the settings file `name` lives.
    pub fn settings_file(&self, name: &str) -> PathBuf {
        self.settings.join(name)
    }

    /// Takes the data folder for this StarVizion; `None` if another one has it.
    ///
    /// # Errors
    ///
    /// If the folder or the lock file in it cannot be made. The message is for the user.
    pub fn lock(&self) -> Result<Option<Lock>, String> {
        let path = self.data.join("starvizion.lock");
        let failed = |error| format!("{} could not be made: {error}", path.display());
        fs::create_dir_all(&self.data).map_err(failed)?;
        let file = File::create(&path).map_err(failed)?;
        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Ok(None),
            // WHY: some network drives have no locks. Not starting at all would be worse there
            // than not noticing a second StarVizion.
            Err(TryLockError::Error(error)) => {
                tracing::warn!("a second StarVizion will not be noticed: {error}");
            }
        }
        Ok(Some(Lock { _file: file }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_file::tests::Folder;

    fn from(arguments: &[&str]) -> Result<Folders, String> {
        Folders::from_arguments(arguments.iter().map(OsString::from))
    }

    #[test]
    fn a_folder_named_at_the_start_holds_everything() {
        let folders = from(&[ARGUMENT, "dev"]).unwrap();
        assert!(folders.database().starts_with("dev"));
        assert!(folders.sounds().starts_with("dev"));
        assert!(folders.backups().starts_with("dev"));
        assert!(folders.settings_file("ui-layout.json").starts_with("dev"));
        assert!(folders.updates().starts_with("dev"));
        assert_ne!(from(&[]).unwrap(), folders);
        assert!(from(&[ARGUMENT]).is_err());
        assert!(from(&["--help"]).is_err());
    }

    #[test]
    fn a_new_version_is_started_with_the_folder_named() {
        assert_eq!(from(&[]).unwrap().named(), None);
        let named = from(&[ARGUMENT, "dev"]).unwrap().named().unwrap();
        assert!(named.is_absolute() && named.ends_with("dev"));
    }

    #[test]
    fn a_second_starvizion_does_not_get_the_folder_until_the_first_is_gone() {
        let folder = Folder::new("lock");
        let name = folder.file().display().to_string();
        let folders = from(&[ARGUMENT, &name]).unwrap();
        let first = folders.lock().unwrap();
        assert!(first.is_some());
        assert!(folders.lock().unwrap().is_none());
        drop(first);
        assert!(folders.lock().unwrap().is_some());
    }
}
