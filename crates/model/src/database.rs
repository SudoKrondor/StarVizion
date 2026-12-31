//! The database everything the user makes is in (D77): the Vizlets with all their parts, the HoloFrames, which of
//! them are on, and the names of devices and Signals. One SQLite file, `starvizion.db`.
//!
//! One thread writes it: [`crate::Autosave`] owns it after the start. Only a backup reads it besides, through a
//! connection of its own (D78). A change is saved whole or not
//! at all. A node that cannot be read is reported and left out, the rest of its Vizlet loads, and
//! its rows stay in the database as they are.

mod devices;
mod for_backup;
mod for_export;
mod read;
mod upgrades;
mod words;
mod write;

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use jiff::Timestamp;
use rusqlite::{Connection, ErrorCode, OpenFlags, Row, TransactionBehavior};

use crate::{
    DeviceNaming, HoloFrame, HoloFrameId, ItemId, Saved, SavedSummary, SoundFile, SwitchedOn,
    Template, TemplateSummary, VizletId, VizletSummary, WholeVizlet,
};
pub(crate) use for_backup::copy_of_the_users;
use words::Word;
use write::InSection;

/// How long a write waits for another program that has the database locked, such as a backup.
const BUSY: Duration = Duration::from_secs(5);

/// The open database.
#[derive(Debug)]
pub struct Database {
    connection: Connection,
    /// The nodes of each Vizlet read so far, in the User Library or not, that could not be read.
    /// Saving the Vizlet leaves their rows alone.
    unread: HashMap<ItemId, HashSet<u32>>,
}

/// Why the database cannot be used, or something in it not read or written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DatabaseError {
    /// The file is not a database, or is damaged.
    Damaged(String),
    /// A newer StarVizion changed its tables.
    NewerVersion { app_version: String },
    /// Anything else, such as a full disk or a file another program has locked.
    Failed(String),
}

/// A Vizlet as read, and a line for each node that could not be.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadVizlet {
    pub vizlet: WholeVizlet,
    pub problems: Vec<String>,
}

/// A thing in the User Library as read, and a line for each node of it that could not be.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadSaved {
    pub saved: Saved,
    pub problems: Vec<String>,
}

/// What is still to be saved. [`Database::save`] takes out what it saved.
#[derive(Debug, Default)]
pub(crate) struct Changes {
    pub vizlets: HashMap<VizletId, WholeVizlet>,
    /// Things in the User Library.
    pub saved: HashMap<ItemId, Saved>,
    pub holoframes: HashMap<HoloFrameId, HoloFrame>,
    pub deleted: HashSet<ItemId>,
    pub switched_on: Option<SwitchedOn>,
    pub names: Option<Vec<DeviceNaming>>,
    /// The pictures on cards, as PNGs.
    pub pictures: HashMap<ItemId, Vec<u8>>,
}

impl Database {
    /// Opens the database at `path`, making it and its folder if there is none, and brings its
    /// tables up to date.
    ///
    /// # Errors
    ///
    /// If it is damaged or from a newer StarVizion, which leaves it as it is; or if the file
    /// cannot be opened or made.
    pub fn open(path: &Path) -> Result<Database, DatabaseError> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|error| {
                DatabaseError::Failed(format!("{} could not be made: {error}", folder.display()))
            })?;
        }
        let mut connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_CREATE
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        connection.busy_timeout(BUSY)?;
        let found: String = connection.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
        if found != "ok" {
            return Err(DatabaseError::Damaged(found));
        }
        connection.pragma_update(None, "journal_mode", "WAL")?;
        // WHY: FULL, not the usual NORMAL for WAL: a change is written at most twice a second, so
        // waiting for the disk costs nothing, and the last change survives a power cut.
        connection.pragma_update(None, "synchronous", "FULL")?;
        // WHY: a database out of an imported file may say it has tables of ours that were made otherwise (D78).
        connection.pragma_update(None, "trusted_schema", false)?;
        // WHY: SQLite has this off for every new connection, and deleting an item relies on it.
        connection.pragma_update(None, "foreign_keys", true)?;
        connection.set_transaction_behavior(TransactionBehavior::Immediate);
        connection.set_prepared_statement_cache_capacity(64);
        upgrades::run(&mut connection)?;
        Ok(Database {
            connection,
            unread: HashMap::new(),
        })
    }

    /// Moves a database that cannot be used out of the way, so a new one can be started, and
    /// returns where it is now. Nothing is deleted.
    ///
    /// # Errors
    ///
    /// If the file cannot be renamed. It is then still where it was.
    pub fn set_aside(path: &Path) -> Result<PathBuf, DatabaseError> {
        let time = Timestamp::now().strftime("%Y-%m-%d-%H%M%S");
        // WHY: two can be set aside in one second, and a rename would write over the first.
        let aside = (1..)
            .map(|number| match number {
                1 => path.with_file_name(format!("starvizion-old-{time}.db")),
                _ => path.with_file_name(format!("starvizion-old-{time}-{number}.db")),
            })
            .find(|aside| !aside.exists())
            .expect("some number is free");
        move_database(path, &aside)?;
        Ok(aside)
    }

    /// Puts the database at `new` in the place of the one at `path`, neither of them in use, and returns where
    /// the one from `path` is now, as [`Database::set_aside`] does. Both are on the same disk.
    ///
    /// # Errors
    ///
    /// If a file cannot be renamed. The one at `path` is then still there.
    pub fn replace(path: &Path, new: &Path) -> Result<PathBuf, DatabaseError> {
        let old = Database::set_aside(path)?;
        let Err(error) = move_database(new, path) else {
            return Ok(old);
        };
        match move_database(&old, path) {
            Ok(()) => Err(error),
            Err(second) => Err(DatabaseError::Failed(format!(
                "{error}; and the database from before is still at {}: {second}",
                old.display()
            ))),
        }
    }

    /// Removes the database at `path`, which is not in use.
    ///
    /// # Errors
    ///
    /// If a file of it cannot be removed.
    pub fn remove(path: &Path) -> Result<(), DatabaseError> {
        for file in files_of(path) {
            std::fs::remove_file(&file).map_err(|error| {
                DatabaseError::Failed(format!("{} could not be removed: {error}", file.display()))
            })?;
        }
        Ok(())
    }

    /// Every Vizlet's name and whether it opens at start; none is loaded.
    ///
    /// # Errors
    ///
    /// If the database cannot be read.
    pub fn summaries(&self) -> Result<Vec<VizletSummary>, DatabaseError> {
        Ok(read::summaries(&self.connection)?)
    }

    /// Every HoloFrame, by name.
    ///
    /// # Errors
    ///
    /// If the database cannot be read.
    pub fn holoframes(&self) -> Result<Vec<HoloFrame>, DatabaseError> {
        Ok(read::holoframes(&self.connection)?)
    }

    /// One HoloFrame.
    ///
    /// # Errors
    ///
    /// If it is not there or cannot be read.
    pub(crate) fn holoframe(&self, id: HoloFrameId) -> Result<HoloFrame, DatabaseError> {
        Ok(read::holoframe(&self.connection, id)?)
    }

    /// The Vizlets and HoloFrames that are on.
    ///
    /// # Errors
    ///
    /// If the database cannot be read.
    pub fn switched_on(&self) -> Result<SwitchedOn, DatabaseError> {
        Ok(read::switched_on(&self.connection)?)
    }

    /// The names of devices and their Signals, and a line for each device whose names could not be
    /// read.
    ///
    /// # Errors
    ///
    /// If the database cannot be read.
    pub fn device_names(&self) -> Result<(Vec<DeviceNaming>, Vec<String>), DatabaseError> {
        Ok(devices::read(&self.connection)?)
    }

    /// Reads one Vizlet with all its parts.
    ///
    /// # Errors
    ///
    /// If it is not there, or the Vizlet itself cannot be read. A node that cannot be read is a
    /// line in [`ReadVizlet::problems`].
    pub fn read_vizlet(&mut self, id: VizletId) -> Result<ReadVizlet, DatabaseError> {
        // WHY: one transaction, so what is read belongs together.
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Deferred)?;
        let (read, unread) = read::vizlet(&transaction, id)?;
        drop(transaction);
        self.unread.insert(id.into(), unread);
        Ok(read)
    }

    /// The names of everything in the User Library.
    ///
    /// # Errors
    ///
    /// If the database cannot be read.
    pub fn saved(&self) -> Result<Vec<SavedSummary>, DatabaseError> {
        Ok(read::saved_summaries(&self.connection)?)
    }

    /// Which set of templates is there, as given to [`Database::replace_templates`]; 0 is none yet.
    ///
    /// # Errors
    ///
    /// If the database cannot be read.
    pub fn templates_number(&self) -> Result<u32, DatabaseError> {
        Ok(read::templates_number(&self.connection)?)
    }

    /// The Vizlets and HoloFrames that come with StarVizion, by name. [`Database::read_saved`] reads one.
    ///
    /// # Errors
    ///
    /// If the database cannot be read.
    pub fn templates(&self) -> Result<Vec<TemplateSummary>, DatabaseError> {
        Ok(read::templates(&self.connection)?)
    }

    /// Puts `templates`, which are the set `number`, in place of all those there, with their pictures. The user's
    /// Vizlets and User Library are not touched.
    ///
    /// # Errors
    ///
    /// If they cannot all be written. Those there then stay as they were.
    pub fn replace_templates(
        &mut self,
        number: u32,
        templates: &[Template],
    ) -> Result<(), DatabaseError> {
        let transaction = self.connection.transaction()?;
        write::templates(&transaction, number, templates)?;
        Ok(transaction.commit()?)
    }

    /// Reads one thing in the User Library, a template, or one of the user's HoloFrames with all its Vizlets.
    ///
    /// # Errors
    ///
    /// If it is not there or cannot be read. A node of a Vizlet that cannot be read is a line in
    /// [`ReadSaved::problems`].
    pub fn read_saved(&mut self, id: ItemId) -> Result<ReadSaved, DatabaseError> {
        // WHY: one transaction, so what is read belongs together.
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Deferred)?;
        let (read, unread) = read::saved(&transaction, id)?;
        drop(transaction);
        self.unread.extend(unread);
        Ok(read)
    }

    /// The picture on an item's card, a PNG; `None` if it has none.
    ///
    /// # Errors
    ///
    /// If the database cannot be read.
    pub fn picture(&self, id: impl Into<ItemId>) -> Result<Option<Vec<u8>>, DatabaseError> {
        Ok(read::picture(&self.connection, id.into())?)
    }

    /// The names of the sound files used in it.
    pub(crate) fn sounds_used(&self) -> Result<HashSet<String>, DatabaseError> {
        Ok(for_backup::sounds_used(&self.connection)?)
    }

    /// The same of the database at `path`, which is not in use.
    pub(crate) fn sounds_used_in(path: &Path) -> Result<HashSet<String>, DatabaseError> {
        for_backup::sounds_used_in(path)
    }

    /// Gives every Engram whose sound file is a key in `new_names` the file it says.
    pub(crate) fn rename_sounds(
        &mut self,
        new_names: &HashMap<String, SoundFile>,
    ) -> Result<(), DatabaseError> {
        let transaction = self.connection.transaction()?;
        for_backup::rename_sounds(&transaction, new_names)?;
        Ok(transaction.commit()?)
    }

    /// Checks that the file at `path`, which is not in use, is a database StarVizion made.
    ///
    /// # Errors
    ///
    /// If it is not, or cannot be read.
    pub(crate) fn check_is_ours(path: &Path) -> Result<(), DatabaseError> {
        for_backup::check_is_ours(path)
    }

    /// Makes the database `to`, where there is no file, with only `saved` in it, in its User Library. `draft` is a
    /// file beside it that is needed meanwhile.
    ///
    /// # Errors
    ///
    /// If it cannot be written.
    pub(crate) fn write_alone(saved: &Saved, draft: &Path, to: &Path) -> Result<(), DatabaseError> {
        for_export::write_alone(saved, draft, to)
    }

    /// [`Database::open`] for a copy of a database that comes from somebody else.
    ///
    /// # Errors
    ///
    /// As there, and if there is anything in it that StarVizion did not put there.
    pub(crate) fn open_from_outside(path: &Path) -> Result<Database, DatabaseError> {
        for_export::check_from_outside(path)?;
        Database::open(path)
    }

    /// StarVizion's other databases in the same folder: the copies made before an upgrade, and those set aside.
    pub(crate) fn others_beside(&self) -> Result<Vec<PathBuf>, DatabaseError> {
        let folder = self
            .connection
            .path()
            .and_then(|path| Path::new(path).parent());
        let Some(folder) = folder.filter(|folder| !folder.as_os_str().is_empty()) else {
            return Ok(Vec::new());
        };
        let failed = |error: std::io::Error| {
            DatabaseError::Failed(format!("{} could not be read: {error}", folder.display()))
        };
        let mut others = Vec::new();
        for entry in std::fs::read_dir(folder).map_err(failed)? {
            let path = entry.map_err(failed)?.path();
            let name = path.file_name().and_then(|name| name.to_str());
            if name.is_some_and(|name| name.starts_with("starvizion-") && name.ends_with(".db")) {
                others.push(path);
            }
        }
        Ok(others)
    }

    /// Saves `changes`, all together. Returns why for each thing that could not be saved; those
    /// stay in `changes`.
    pub(crate) fn save(&mut self, changes: &mut Changes) -> Vec<String> {
        let Err(error) = self.save_together(changes) else {
            *changes = Changes::default();
            return Vec::new();
        };
        if !matches!(error, DatabaseError::Failed(_)) || changes.parts() == 1 {
            return vec![format!("could not save: {error}")];
        }
        // WHY: one thing the database refuses must not keep the others from being saved.
        self.save_apart(changes)
    }

    fn save_together(&mut self, changes: &Changes) -> Result<(), DatabaseError> {
        let transaction = self.connection.transaction()?;
        for id in &changes.deleted {
            write::delete(&transaction, *id)?;
        }
        // WHY: two items can have taken each other's old names since the last save. No item's
        // new name may meet another's old one halfway.
        for id in changes.vizlets.keys() {
            write::park_name(&transaction, (*id).into())?;
        }
        for id in changes.saved.keys() {
            write::park_name(&transaction, *id)?;
        }
        for id in changes.holoframes.keys() {
            write::park_name(&transaction, (*id).into())?;
        }
        for (id, vizlet) in &changes.vizlets {
            let unread = self.unread.get(&(*id).into());
            write::vizlet(&transaction, InSection::Mine, vizlet, unread)?;
        }
        for saved in changes.saved.values() {
            write::saved(&transaction, saved, &self.unread)?;
        }
        // WHY: after the Vizlets, so a new one is there to be in a HoloFrame.
        for holoframe in changes.holoframes.values() {
            write::holoframe(&transaction, InSection::Mine, holoframe)?;
        }
        // WHY: after the items, so a new one is there to have a picture.
        for (id, png) in &changes.pictures {
            write::picture(&transaction, *id, png)?;
        }
        if let Some(on) = &changes.switched_on {
            write::switched_on(&transaction, on)?;
        }
        if let Some(names) = &changes.names {
            devices::write(&transaction, names)?;
        }
        Ok(transaction.commit()?)
    }

    fn save_apart(&mut self, changes: &mut Changes) -> Vec<String> {
        let mut failures = Vec::new();
        for id in changes.deleted.clone() {
            let one = Changes {
                deleted: HashSet::from([id]),
                ..Changes::default()
            };
            match self.save_together(&one) {
                Ok(()) => {
                    changes.deleted.remove(&id);
                }
                Err(error) => failures.push(format!("could not delete an item: {error}")),
            }
        }
        for (id, vizlet) in std::mem::take(&mut changes.vizlets) {
            let name = vizlet.vizlet.name.clone();
            let mut one = Changes {
                vizlets: HashMap::from([(id, vizlet)]),
                ..Changes::default()
            };
            if let Err(error) = self.save_together(&one) {
                failures.push(format!("could not save the Vizlet \"{name}\": {error}"));
                changes.vizlets.extend(one.vizlets.drain());
            }
        }
        for (id, saved) in std::mem::take(&mut changes.saved) {
            let name = saved.name().to_owned();
            let one = Changes {
                saved: HashMap::from([(id, saved)]),
                ..Changes::default()
            };
            if let Err(error) = self.save_together(&one) {
                failures.push(format!("could not save \"{name}\" in the Library: {error}"));
                changes.saved.extend(one.saved);
            }
        }
        failures.extend(self.save_holoframes_apart(changes));
        let one = Changes {
            switched_on: changes.switched_on.take(),
            ..Changes::default()
        };
        if let Err(error) = self.save_together(&one) {
            failures.push(format!(
                "could not save which Vizlets and HoloFrames are on: {error}"
            ));
            changes.switched_on = one.switched_on;
        }
        let one = Changes {
            names: changes.names.take(),
            ..Changes::default()
        };
        if let Err(error) = self.save_together(&one) {
            failures.push(format!("could not save the device names: {error}"));
            changes.names = one.names;
        }
        let one = Changes {
            pictures: std::mem::take(&mut changes.pictures),
            ..Changes::default()
        };
        if let Err(error) = self.save_together(&one) {
            failures.push(format!("could not save the pictures on cards: {error}"));
            changes.pictures = one.pictures;
        }
        failures
    }

    /// The part of [`Database::save_apart`] for HoloFrames, after its Vizlets.
    fn save_holoframes_apart(&mut self, changes: &mut Changes) -> Vec<String> {
        let mut failures = Vec::new();
        for (id, holoframe) in std::mem::take(&mut changes.holoframes) {
            let one = Changes {
                holoframes: HashMap::from([(id, holoframe.clone())]),
                ..Changes::default()
            };
            let saved = self.save_together(&one);
            // WHY: a Vizlet that could not be saved was left out of it. Once that one is saved, it is put in.
            let is_saved = |vizlet| !changes.vizlets.contains_key(&vizlet);
            let is_whole = holoframe.vizlets().all(is_saved);
            if let Err(error) = &saved {
                let name = &holoframe.name;
                failures.push(format!("could not save the HoloFrame \"{name}\": {error}"));
            }
            if saved.is_err() || !is_whole {
                changes.holoframes.insert(id, holoframe);
            }
        }
        failures
    }
}

/// The files of the database at `path` that are there: the two SQLite keeps the newest changes in, then the database.
fn files_of(path: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = ["-wal", "-shm"]
        .iter()
        .map(|end| beside(path, end))
        .filter(|file| file.exists())
        .collect();
    files.push(path.to_owned());
    files
}

fn beside(path: &Path, end: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(end);
    PathBuf::from(name)
}

/// Renames the database at `from`, which is not in use, to `to`.
fn move_database(from: &Path, to: &Path) -> Result<(), DatabaseError> {
    // WHY: the database goes last, so if one fails it is still found where it was.
    for end in ["-wal", "-shm", ""] {
        let file = beside(from, end);
        if !end.is_empty() && !file.exists() {
            continue;
        }
        std::fs::rename(&file, beside(to, end)).map_err(|error| {
            DatabaseError::Failed(format!("{} could not be renamed: {error}", file.display()))
        })?;
    }
    Ok(())
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.parts() == 0
    }

    /// How many things there are to save.
    fn parts(&self) -> usize {
        self.vizlets.len()
            + self.saved.len()
            + self.deleted.len()
            + self.holoframes.len()
            + usize::from(self.switched_on.is_some())
            + usize::from(self.names.is_some())
            + self.pictures.len()
    }
}

/// Now, to the second, as the database holds times: `2026-12-24T05:00:00Z`.
fn now() -> String {
    Timestamp::now().strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// Why a row was not read: SQLite failed, or what the row holds makes no sense.
enum RowError {
    Sql(rusqlite::Error),
    Invalid(String),
}

impl From<rusqlite::Error> for RowError {
    fn from(error: rusqlite::Error) -> RowError {
        match error {
            rusqlite::Error::FromSqlConversionFailure(..)
            | rusqlite::Error::IntegralValueOutOfRange(..)
            | rusqlite::Error::InvalidColumnType(..) => RowError::Invalid(error.to_string()),
            rusqlite::Error::QueryReturnedNoRows => {
                RowError::Invalid("a part of it is missing".to_owned())
            }
            error => RowError::Sql(error),
        }
    }
}

/// The enum value a column holds as a word.
fn word<T: Word>(row: &Row<'_>, column: usize) -> Result<T, RowError> {
    let word: String = row.get(column)?;
    T::from_word(&word).ok_or_else(|| unknown_word(&word))
}

fn unknown_word(word: &str) -> RowError {
    RowError::Invalid(format!("\"{word}\" is not something this StarVizion knows"))
}

impl From<rusqlite::Error> for DatabaseError {
    fn from(error: rusqlite::Error) -> DatabaseError {
        match error.sqlite_error_code() {
            Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => {
                DatabaseError::Damaged(error.to_string())
            }
            _ => DatabaseError::Failed(error.to_string()),
        }
    }
}

impl From<RowError> for DatabaseError {
    fn from(error: RowError) -> DatabaseError {
        match error {
            RowError::Sql(error) => error.into(),
            RowError::Invalid(why) => DatabaseError::Failed(why),
        }
    }
}

impl fmt::Display for DatabaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DatabaseError::Damaged(why) => write!(f, "the database is damaged ({why})"),
            DatabaseError::NewerVersion { app_version } => write!(
                f,
                "the database was made by a newer StarVizion, version {app_version}"
            ),
            DatabaseError::Failed(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for DatabaseError {}
