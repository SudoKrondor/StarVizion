//! Backups (D78): each is one file, a zip that ends in `.svb`, with all that the user made: the database without the
//! templates, and the sound files used in it. It needs nothing beside it, so it can be kept anywhere.
//!
//! In it are `about.json`, `starvizion.db` and `sounds/`. A backup StarVizion made by itself says so in its name, and only
//! those are ever removed. [`OpenedBackup`] is one opened to put things back.

mod opened;

use std::collections::HashSet;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use jiff::ToSpan;
use jiff::civil::{Date, DateTime};
use serde::Serialize;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::database::copy_of_the_users;
use crate::{DatabaseError, SoundFile};
pub use opened::{BackupContents, OpenedBackup, ReadyDatabase, TakenItem};

/// Raised when what is in a backup changes so that an older StarVizion cannot read it.
const FORMAT: u32 = 1;
const ENDING: &str = "svb";
const NAME: &str = "starvizion-backup-";
const AUTOMATIC: &str = "-automatic";
const TIME: &str = "%Y-%m-%d-%H%M%S";
/// What is in the zip.
const ABOUT: &str = "about.json";
const DATABASE: &str = "starvizion.db";

/// Where backups are made from, and where they go.
#[derive(Debug, Clone)]
pub struct Backups {
    pub database: PathBuf,
    pub sounds: PathBuf,
    pub folder: PathBuf,
}

/// Who made a backup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupKind {
    /// StarVizion, on the first start of a day.
    Automatic,
    /// The user. StarVizion never removes it.
    Own,
}

/// A backup in the folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    pub path: PathBuf,
    pub kind: BackupKind,
    /// When it was made, by the user's clock; `None` if the user gave the file another name.
    pub made: Option<DateTime>,
    /// In bytes.
    pub size: u64,
}

/// A backup just made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadeBackup {
    pub path: PathBuf,
    /// The sound files that are used but were not there, so they are not in it.
    pub missing_sounds: Vec<String>,
}

/// Why a backup was not made, or nothing put back from one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackupError {
    /// The database could not be copied.
    Database(DatabaseError),
    /// A file could not be read or written.
    File { path: PathBuf, why: String },
    /// The backup is not one, or something in it makes no sense.
    Damaged(String),
    /// The copy of the backup's database could not be used, as on a full disk.
    NotRead(String),
    /// A newer StarVizion made the backup.
    Newer { version: String },
}

/// `about.json`.
#[derive(Serialize)]
struct About {
    format: u32,
    starvizion: &'static str,
    /// The database's, as in its table `about`.
    layout: u32,
    made: DateTime,
    kind: BackupKind,
}

impl Backups {
    /// Every backup there is, the newest first, and those with a name of the user's own last.
    ///
    /// # Errors
    ///
    /// If the folder is there and cannot be read.
    pub fn list(&self) -> Result<Vec<Backup>, BackupError> {
        let failed = failed(&self.folder);
        let entries = match fs::read_dir(&self.folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(failed(error)),
        };
        let mut backups = Vec::new();
        for entry in entries {
            let entry = entry.map_err(&failed)?;
            let path = entry.path();
            let details = entry.metadata().map_err(&failed)?;
            if !details.is_file() || path.extension().is_none_or(|ending| ending != ENDING) {
                continue;
            }
            let stem = path.file_stem().and_then(|stem| stem.to_str());
            let known = stem.and_then(made_and_kind);
            backups.push(Backup {
                kind: known.map_or(BackupKind::Own, |(_, kind)| kind),
                made: known.map(|(made, _)| made),
                size: details.len(),
                path,
            });
        }
        backups.sort_by(|one, other| (other.made, &one.path).cmp(&(one.made, &other.path)));
        Ok(backups)
    }

    /// Makes the backup of `now`'s day if StarVizion has not made one that day, then removes the oldest of its own
    /// until `keep` are left. `None` if there is one already, or nothing of the user's to keep.
    ///
    /// # Errors
    ///
    /// If it cannot be made, and then none is removed; or if an old one cannot be removed.
    pub fn make_todays(
        &self,
        now: DateTime,
        keep: usize,
    ) -> Result<Option<MadeBackup>, BackupError> {
        if self.days_with_one()?.contains(&now.date()) {
            return Ok(None);
        }
        let made = self.make(BackupKind::Automatic, now)?;
        if made.is_some() {
            self.remove_old(keep)?;
        }
        Ok(made)
    }

    fn days_with_one(&self) -> Result<HashSet<Date>, BackupError> {
        let automatic = self.list()?.into_iter().filter(Backup::is_automatic);
        Ok(automatic
            .filter_map(|backup| Some(backup.made?.date()))
            .collect())
    }

    fn remove_old(&self, keep: usize) -> Result<(), BackupError> {
        let backups = self.list()?;
        let automatic = backups.iter().filter(|backup| backup.is_automatic());
        for old in automatic.skip(keep) {
            fs::remove_file(&old.path).map_err(failed(&old.path))?;
        }
        Ok(())
    }

    /// Makes a backup, `now` being the time where the user is. Saving goes on meanwhile. `None` if nothing is the
    /// user's. Only one is made at a time.
    ///
    /// # Errors
    ///
    /// If the database cannot be copied, or a file not read or written. Nothing is left behind then.
    pub fn make(&self, kind: BackupKind, now: DateTime) -> Result<Option<MadeBackup>, BackupError> {
        fs::create_dir_all(&self.folder).map_err(failed(&self.folder))?;
        let copy = self.folder.join("making.db");
        let archive = self.folder.join("making.part");
        // WHY: left there if StarVizion was stopped while it made one, and SQLite copies into no file that is there.
        for left in [&copy, &archive] {
            remove_if_there(left).map_err(failed(left))?;
        }
        let made = self.make_with(&copy, &archive, kind, now);
        for unfinished in [&copy, &archive] {
            // WHY: whether there is a backup is told already; what is left goes before the next one.
            let _ = remove_if_there(unfinished);
        }
        made
    }

    fn make_with(
        &self,
        copy: &Path,
        archive: &Path,
        kind: BackupKind,
        now: DateTime,
    ) -> Result<Option<MadeBackup>, BackupError> {
        let Some(users) = copy_of_the_users(&self.database, copy).map_err(BackupError::Database)?
        else {
            return Ok(None);
        };
        let (path, made) = self.free_name(kind, now);
        let about = About {
            format: FORMAT,
            starvizion: env!("CARGO_PKG_VERSION"),
            layout: users.layout,
            made,
            kind,
        };
        let missing_sounds = self.write(archive, &about, copy, users.sounds)?;
        fs::rename(archive, &path).map_err(failed(&path))?;
        Ok(Some(MadeBackup {
            path,
            missing_sounds,
        }))
    }

    /// Writes the zip. Returns the names of the `sounds` that are not there.
    fn write(
        &self,
        archive: &Path,
        about: &About,
        copy: &Path,
        sounds: HashSet<String>,
    ) -> Result<Vec<String>, BackupError> {
        let failed_here = failed(archive);
        let mut zip = ZipWriter::new(File::create(archive).map_err(&failed_here)?);
        let about = serde_json::to_vec_pretty(about).map_err(|error| failed_here(error.into()))?;
        add(&mut zip, ABOUT, &mut about.as_slice()).map_err(&failed_here)?;
        let mut database = File::open(copy).map_err(failed(copy))?;
        add(&mut zip, DATABASE, &mut database).map_err(&failed_here)?;
        let mut missing = Vec::new();
        let mut sounds: Vec<String> = sounds.into_iter().collect();
        sounds.sort();
        for name in sounds {
            // WHY: a name that is a path would read a file from anywhere. Its Engram cannot be read either.
            let Ok(file) = SoundFile::try_from(name.clone()) else {
                missing.push(name);
                continue;
            };
            let path = self.sounds.join(file.name());
            let mut sound = match File::open(&path) {
                Ok(sound) => sound,
                // WHY: a Vizlet whose sound is gone still works, and says so (D105); so does its backup.
                Err(error) if error.kind() == ErrorKind::NotFound => {
                    missing.push(name);
                    continue;
                }
                Err(error) => return Err(failed(&path)(error)),
            };
            add(&mut zip, &name_in_zip(&file), &mut sound).map_err(failed(&path))?;
        }
        let written = zip.finish().map_err(|error| failed_here(error.into()))?;
        written.sync_all().map_err(failed_here)?;
        Ok(missing)
    }

    /// A name no backup has, and the time in it: `now`, or the next second that is free.
    fn free_name(&self, kind: BackupKind, now: DateTime) -> (PathBuf, DateTime) {
        let end = match kind {
            BackupKind::Automatic => AUTOMATIC,
            BackupKind::Own => "",
        };
        let mut made = now;
        loop {
            let name = format!("{NAME}{}{end}.{ENDING}", made.strftime(TIME));
            let path = self.folder.join(name);
            if !path.exists() {
                return (path, made);
            }
            made = made.saturating_add(1.second());
        }
    }
}

impl Backup {
    fn is_automatic(&self) -> bool {
        self.kind == BackupKind::Automatic
    }
}

/// What the name of a backup says, without its ending; `None` for a name StarVizion does not give.
fn made_and_kind(stem: &str) -> Option<(DateTime, BackupKind)> {
    let rest = stem.strip_prefix(NAME)?;
    let (time, kind) = match rest.strip_suffix(AUTOMATIC) {
        Some(time) => (time, BackupKind::Automatic),
        None => (rest, BackupKind::Own),
    };
    // WHY: a time that cannot be read means the user gave it that name, which is no fault.
    Some((DateTime::strptime(TIME, time).ok()?, kind))
}

fn add(zip: &mut ZipWriter<File>, name: &str, from: &mut impl io::Read) -> io::Result<()> {
    zip.start_file(name, SimpleFileOptions::default())?;
    io::copy(from, zip)?;
    zip.flush()
}

/// Where a sound file is in the zip.
fn name_in_zip(file: &SoundFile) -> String {
    format!("sounds/{file}")
}

fn remove_if_there(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// The error about the file or folder at `path`.
fn failed(path: &Path) -> impl Fn(io::Error) -> BackupError {
    move |error| BackupError::File {
        path: path.to_owned(),
        why: error.to_string(),
    }
}

impl fmt::Display for BackupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BackupError::Database(error) => write!(f, "the database could not be copied: {error}"),
            BackupError::File { path, why } => {
                write!(f, "{} could not be read or written: {why}", path.display())
            }
            BackupError::Damaged(why) => write!(f, "the backup is damaged ({why})"),
            BackupError::NotRead(why) => write!(f, "the backup could not be read: {why}"),
            BackupError::Newer { version } => {
                write!(f, "a newer StarVizion made the backup, version {version}")
            }
        }
    }
}

impl std::error::Error for BackupError {}
