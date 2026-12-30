//! A backup opened to see what is in it and to put it back (D78), one thing or everything.
//!
//! The backup itself is only read. Its database is copied into a folder of its own, brought up to date there, and
//! read there. What is in the zip comes from outside, so all of it is checked and nothing of it is taken for a path.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use zip::ZipArchive;
use zip::result::ZipError;

use super::{ABOUT, BackupError, Backups, DATABASE, FORMAT, failed, name_in_zip};
use crate::{
    Database, DatabaseError, DeviceNaming, ItemId, Saved, SavedSummary, SoundFile, VizletSummary,
    add_sound,
};

/// More than any `about.json` has.
const LARGEST_ABOUT: u64 = 64 * 1024;
/// A thousand times what a full database has, so a damaged zip does not fill the disk.
const LARGEST_DATABASE: u64 = 1024 * 1024 * 1024;

/// An open backup. Only one is open at a time, in [`Backups::folder`].
pub struct OpenedBackup {
    path: PathBuf,
    archive: ZipArchive<File>,
    // WHY: before the folder it is in, which Windows only removes once the database is closed.
    database: Database,
    folder: OwnFolder,
    /// In bytes.
    largest_sound: u64,
}

/// What can be put back from a backup.
#[derive(Debug, Clone, PartialEq)]
pub struct BackupContents {
    pub vizlets: Vec<VizletSummary>,
    /// What is in the User Library.
    pub saved: Vec<SavedSummary>,
    /// The devices with their names, also those the user gave none.
    pub devices: Vec<DeviceNaming>,
    /// A line for each device whose names could not be read.
    pub problems: Vec<String>,
}

/// One Vizlet, or one thing in the User Library, out of a backup. Its sounds are in the `sounds` folder already.
#[derive(Debug, Clone, PartialEq)]
pub struct TakenItem {
    pub saved: Saved,
    /// The picture on its card, a PNG.
    pub picture: Option<Vec<u8>>,
    /// A line for each node that could not be read, and for each sound that is not in the backup.
    pub problems: Vec<String>,
}

/// The database of a backup, up to date and not in use, for [`Database::replace`]. Dropping it removes what is left
/// of it.
#[derive(Debug)]
pub struct ReadyDatabase {
    folder: OwnFolder,
}

/// A folder that goes with this.
#[derive(Debug)]
struct OwnFolder(PathBuf);

/// What has to be known of `about.json` before anything else is read.
#[derive(Deserialize)]
struct About {
    format: u32,
    starvizion: String,
}

impl Backups {
    /// Opens the backup at `path`. A sound in it that has more than `largest_sound` bytes counts as damaged.
    /// One opened before has to be dropped first.
    ///
    /// # Errors
    ///
    /// If it is damaged, no backup, or from a newer StarVizion; or if its database cannot be copied.
    pub fn open(&self, path: &Path, largest_sound: u64) -> Result<OpenedBackup, BackupError> {
        let file = File::open(path).map_err(failed(path))?;
        let mut archive = ZipArchive::new(file).map_err(|error| not_read(path, error))?;
        check_format(&mut archive, path)?;
        let folder = OwnFolder::new(self.folder.join("opened"))?;
        let copy = folder.database();
        extract(&mut archive, path, &copy)?;
        Database::check_is_ours(&copy).map_err(of_the_backup)?;
        let database = Database::open(&copy).map_err(of_the_backup)?;
        Ok(OpenedBackup {
            path: path.to_owned(),
            archive,
            database,
            folder,
            largest_sound,
        })
    }
}

impl OpenedBackup {
    /// What is in it, by name.
    ///
    /// # Errors
    ///
    /// If its database cannot be read.
    pub fn contents(&self) -> Result<BackupContents, BackupError> {
        let (devices, problems) = self.database.device_names().map_err(of_the_backup)?;
        Ok(BackupContents {
            vizlets: self.database.summaries().map_err(of_the_backup)?,
            saved: self.database.saved().map_err(of_the_backup)?,
            devices,
            problems,
        })
    }

    /// Reads a Vizlet or something in the User Library, and puts its sounds into the folder `sounds`. One whose name
    /// another file has there gets a number, and its Engram the new name.
    ///
    /// # Errors
    ///
    /// If it is not in the backup or cannot be read, or a sound is damaged or cannot be written.
    pub fn take(&mut self, id: impl Into<ItemId>, sounds: &Path) -> Result<TakenItem, BackupError> {
        let id = id.into();
        let read = self.database.read_saved(id).map_err(of_the_backup)?;
        let picture = self.database.picture(id).map_err(of_the_backup)?;
        let (mut saved, mut problems) = (read.saved, read.problems);
        for engram in saved.engrams_mut() {
            let Some(file) = engram.sound_file().cloned() else {
                continue;
            };
            match self.put_sound(&file, sounds)? {
                Some(new) => engram.set_sound_file(new),
                None => problems.push(format!("{file} is not in the backup")),
            }
        }
        Ok(TakenItem {
            saved,
            picture,
            problems,
        })
    }

    /// Puts every sound used into the folder `sounds`, as [`OpenedBackup::take`] does, and closes the database.
    ///
    /// # Errors
    ///
    /// If a sound is damaged or cannot be written, or the database's copy cannot be changed.
    pub fn take_everything(mut self, sounds: &Path) -> Result<ReadyDatabase, BackupError> {
        let mut new_names = HashMap::new();
        for name in self.database.sounds_used().map_err(of_the_backup)? {
            // WHY: the Engram of a name that is a path cannot be read either, and says so.
            let Ok(file) = SoundFile::try_from(name.clone()) else {
                continue;
            };
            // WHY: a link to a sound that is gone stays (D105).
            if let Some(new) = self.put_sound(&file, sounds)?
                && new != file
            {
                new_names.insert(name, new);
            }
        }
        let renamed = self.database.rename_sounds(&new_names);
        renamed.map_err(of_the_backup)?;
        Ok(ReadyDatabase {
            folder: self.folder,
        })
    }

    /// Puts a sound of the backup into `folder` and returns its name there; `None` if the backup has none of
    /// this name.
    fn put_sound(
        &mut self,
        file: &SoundFile,
        folder: &Path,
    ) -> Result<Option<SoundFile>, BackupError> {
        let entry = match self.archive.by_name(&name_in_zip(file)) {
            Ok(entry) => entry,
            Err(ZipError::FileNotFound) => return Ok(None),
            Err(error) => return Err(not_read(&self.path, error)),
        };
        let bytes = read_up_to(entry, self.largest_sound, file.name())
            .map_err(|error| not_read(&self.path, error.into()))?;
        let added = add_sound(folder, file.name(), &bytes);
        added.map(Some).map_err(failed(&folder.join(file.name())))
    }
}

impl ReadyDatabase {
    pub fn path(&self) -> PathBuf {
        self.folder.database()
    }
}

impl OwnFolder {
    /// An empty folder at `path`. What was left there, as when StarVizion was stopped, is removed.
    fn new(path: PathBuf) -> Result<OwnFolder, BackupError> {
        match fs::remove_dir_all(&path) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(failed(&path)(error)),
            _ => {}
        }
        fs::create_dir_all(&path).map_err(failed(&path))?;
        Ok(OwnFolder(path))
    }

    fn database(&self) -> PathBuf {
        self.0.join(DATABASE)
    }
}

impl Drop for OwnFolder {
    fn drop(&mut self) {
        // WHY: only copies are in it, and what is left goes before the next one is opened.
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn check_format(archive: &mut ZipArchive<File>, path: &Path) -> Result<(), BackupError> {
    let entry = match archive.by_name(ABOUT) {
        Ok(entry) => entry,
        Err(ZipError::FileNotFound) => return Err(is_missing(ABOUT)),
        Err(error) => return Err(not_read(path, error)),
    };
    let about =
        read_up_to(entry, LARGEST_ABOUT, ABOUT).map_err(|error| not_read(path, error.into()))?;
    let about: About = serde_json::from_slice(&about)
        .map_err(|error| BackupError::Damaged(format!("{ABOUT}: {error}")))?;
    if about.format > FORMAT {
        return Err(BackupError::Newer {
            version: about.starvizion,
        });
    }
    Ok(())
}

/// Copies the database out of the zip at `path` to `to`.
fn extract(archive: &mut ZipArchive<File>, path: &Path, to: &Path) -> Result<(), BackupError> {
    let entry = match archive.by_name(DATABASE) {
        Ok(entry) => entry,
        Err(ZipError::FileNotFound) => return Err(is_missing(DATABASE)),
        Err(error) => return Err(not_read(path, error)),
    };
    let mut copy = File::create_new(to).map_err(failed(to))?;
    let copied = io::copy(&mut entry.take(LARGEST_DATABASE + 1), &mut copy);
    // WHY: a disk that is full is no fault of the backup, and the error says which it was.
    let copied = copied.map_err(|error| not_read(to, error.into()))?;
    if copied > LARGEST_DATABASE {
        return Err(BackupError::Damaged(format!("{DATABASE} is too large")));
    }
    Ok(())
}

/// All of `entry`, called `name`, which has at most `largest` bytes.
fn read_up_to(entry: impl Read, largest: u64, name: &str) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    entry.take(largest + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > largest {
        let why = format!("{name} is too large");
        return Err(io::Error::new(ErrorKind::InvalidData, why));
    }
    Ok(bytes)
}

fn is_missing(name: &str) -> BackupError {
    BackupError::Damaged(format!("{name} is not in it"))
}

/// Why something in the zip was not read: the zip is damaged, or the file at `path` could not be read or written.
fn not_read(path: &Path, error: ZipError) -> BackupError {
    match error {
        ZipError::Io(error) => match error.kind() {
            ErrorKind::InvalidData | ErrorKind::InvalidInput | ErrorKind::UnexpectedEof => {
                BackupError::Damaged(error.to_string())
            }
            _ => failed(path)(error),
        },
        error => BackupError::Damaged(error.to_string()),
    }
}

/// What is wrong with the copy of the backup's database, said of the backup.
fn of_the_backup(error: DatabaseError) -> BackupError {
    match error {
        DatabaseError::Damaged(why) => BackupError::Damaged(why),
        DatabaseError::Failed(why) => BackupError::NotRead(why),
        DatabaseError::NewerVersion { app_version } => BackupError::Newer {
            version: app_version,
        },
    }
}
