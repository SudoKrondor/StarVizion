//! A backup opened to see what is in it and to put it back (D78), one thing or everything.
//!
//! The backup itself is only read. Its database is copied into a folder of its own, brought up to date there, and
//! read there. What is in the zip comes from outside, so all of it is checked and nothing of it is taken for a path.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use zip::ZipArchive;

use super::{Backups, FORMAT};
use crate::archive::{self, ABOUT, ArchiveError, OwnFolder, failed, not_read, of_the_file};
use crate::{
    Database, DeviceNaming, HoloFrame, HoloFrameId, ItemId, Saved, SavedSummary, SoundFile,
    VizletId, VizletSummary, add_sound,
};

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
    pub holoframes: Vec<HoloFrame>,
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
    /// The pictures on its card, PNGs: one for each of [`SavedSummary::pictured`], `None` for one without.
    pub pictures: Vec<Option<Vec<u8>>>,
    /// A line for each node that could not be read, and for each sound that is not in the backup.
    pub problems: Vec<String>,
}

/// One of the user's HoloFrames out of a backup.
#[derive(Debug, Clone, PartialEq)]
pub struct TakenHoloFrame {
    pub holoframe: HoloFrame,
    /// Those of its Vizlets that were asked for.
    pub vizlets: Vec<TakenItem>,
}

/// The database of a backup, up to date and not in use, for [`Database::replace`]. Dropping it removes what is left
/// of it.
#[derive(Debug)]
pub struct ReadyDatabase {
    folder: OwnFolder,
}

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
    pub fn open(&self, path: &Path, largest_sound: u64) -> Result<OpenedBackup, ArchiveError> {
        let file = File::open(path).map_err(failed(path))?;
        let mut archive = ZipArchive::new(file).map_err(|error| not_read(path, error))?;
        check_format(&mut archive, path)?;
        let folder = OwnFolder::new(self.folder.join("opened"))?;
        let copy = folder.database();
        archive::extract_database(&mut archive, path, &copy, LARGEST_DATABASE)?;
        Database::check_is_ours(&copy).map_err(of_the_file)?;
        let database = Database::open(&copy).map_err(of_the_file)?;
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
    pub fn contents(&self) -> Result<BackupContents, ArchiveError> {
        let (devices, problems) = self.database.device_names().map_err(of_the_file)?;
        Ok(BackupContents {
            vizlets: self.database.summaries().map_err(of_the_file)?,
            holoframes: self.database.holoframes().map_err(of_the_file)?,
            saved: self.database.saved().map_err(of_the_file)?,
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
    pub fn take(
        &mut self,
        id: impl Into<ItemId>,
        sounds: &Path,
    ) -> Result<TakenItem, ArchiveError> {
        let id = id.into();
        let read = self.database.read_saved(id).map_err(of_the_file)?;
        let pictured = read.saved.summary().pictured();
        let pictures = pictured.into_iter().map(|id| self.database.picture(id));
        let pictures = pictures.collect::<Result<_, _>>().map_err(of_the_file)?;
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
            pictures,
            problems,
        })
    }

    /// Reads one of the user's HoloFrames, and those of its Vizlets that are in `vizlets` as [`OpenedBackup::take`]
    /// does.
    ///
    /// # Errors
    ///
    /// If it is not in the backup, or one of `vizlets` cannot be taken.
    pub fn take_holoframe(
        &mut self,
        id: HoloFrameId,
        vizlets: &[VizletId],
        sounds: &Path,
    ) -> Result<TakenHoloFrame, ArchiveError> {
        let holoframe = self.database.holoframe(id).map_err(of_the_file)?;
        let in_it = holoframe.vizlets().filter(|id| vizlets.contains(id));
        let taken = in_it.map(|id| self.take(id, sounds));
        let vizlets = taken.collect::<Result<_, _>>()?;
        Ok(TakenHoloFrame { holoframe, vizlets })
    }

    /// Puts every sound used into the folder `sounds`, as [`OpenedBackup::take`] does, and closes the database.
    ///
    /// # Errors
    ///
    /// If a sound is damaged or cannot be written, or the database's copy cannot be changed.
    pub fn take_everything(mut self, sounds: &Path) -> Result<ReadyDatabase, ArchiveError> {
        let mut new_names = HashMap::new();
        for name in self.database.sounds_used().map_err(of_the_file)? {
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
        renamed.map_err(of_the_file)?;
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
    ) -> Result<Option<SoundFile>, ArchiveError> {
        let found = archive::sound_in(&mut self.archive, &self.path, file, self.largest_sound)?;
        let Some(bytes) = found else {
            return Ok(None);
        };
        let added = add_sound(folder, file.name(), &bytes);
        added.map(Some).map_err(failed(&folder.join(file.name())))
    }
}

impl ReadyDatabase {
    pub fn path(&self) -> PathBuf {
        self.folder.database()
    }
}

fn check_format(archive: &mut ZipArchive<File>, path: &Path) -> Result<(), ArchiveError> {
    let about = archive::about_in(archive, path)?;
    let about: About = serde_json::from_slice(&about)
        .map_err(|error| ArchiveError::Damaged(format!("{ABOUT}: {error}")))?;
    if about.format > FORMAT {
        return Err(ArchiveError::Newer {
            version: about.starvizion,
        });
    }
    Ok(())
}
