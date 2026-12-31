//! What a backup needs of a database (D78): a copy of it with only what is the user's, and which sound files it
//! uses. The database copied is only read, on a connection of its own, so saving goes on meanwhile.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use rusqlite::{Connection, OpenFlags};

use super::{BUSY, DatabaseError};
use crate::SoundFile;

/// The script that gave Engrams a sound file. A database without it has none.
const FIRST_WITH_SOUNDS: &str = "0034__audio";

/// A copy just made.
pub(crate) struct UsersCopy {
    /// How many upgrades the database has had.
    pub layout: u32,
    /// The names of the sound files used in it.
    pub sounds: HashSet<String>,
}

/// Copies the database at `from` to `to`, where there is no file, without the templates. `None` if nothing in it is
/// the user's; there may be a file at `to` then too.
pub(crate) fn copy_of_the_users(
    from: &Path,
    to: &Path,
) -> Result<Option<UsersCopy>, DatabaseError> {
    let name = to.to_str().ok_or_else(|| {
        DatabaseError::Failed(format!("{} is not a name SQLite takes", to.display()))
    })?;
    let database = open_to_read(from)?;
    if !has_something_of_the_users(&database)? {
        return Ok(None);
    }
    // WHY: unlike a copy of the file, this has the changes still in the file beside it (WAL), all of one moment.
    database.execute("VACUUM INTO ?1", [name])?;
    drop(database);
    let copy = Connection::open(to)?;
    copy.pragma_update(None, "foreign_keys", true)?;
    copy.execute("DELETE FROM items WHERE section = 'template'", [])?;
    // WHY: so a StarVizion that opens it puts its own there.
    copy.execute("UPDATE about SET templates = 0", [])?;
    copy.execute("VACUUM", [])?;
    let layout = copy.query_row("SELECT layout FROM about", [], |row| row.get(0))?;
    let sounds = sounds_used(&copy)?;
    Ok(Some(UsersCopy { layout, sounds }))
}

/// Vizlets, things in the User Library, or names given to devices and Signals.
fn has_something_of_the_users(database: &Connection) -> Result<bool, rusqlite::Error> {
    database.query_row(
        "SELECT EXISTS (SELECT 1 FROM items WHERE section <> 'template') \
         OR EXISTS (SELECT 1 FROM devices WHERE name <> '') \
         OR EXISTS (SELECT 1 FROM signal_names)",
        [],
        |row| row.get(0),
    )
}

/// The names of the sound files used in the database at `path`, which is not in use.
///
/// # Errors
///
/// If it is damaged, or not all of it can be read.
pub(super) fn sounds_used_in(path: &Path) -> Result<HashSet<String>, DatabaseError> {
    let database = open_to_read(path)?;
    // WHY: a damaged one could leave some out without an error.
    let found: String = database.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
    if found != "ok" {
        return Err(DatabaseError::Damaged(found));
    }
    Ok(sounds_used(&database)?)
}

/// The names of the sound files used anywhere in `database`, also by a node that cannot be read.
pub(super) fn sounds_used(database: &Connection) -> Result<HashSet<String>, rusqlite::Error> {
    let query = "SELECT EXISTS (SELECT 1 FROM upgrades WHERE name = ?1)";
    if !database.query_row(query, [FIRST_WITH_SOUNDS], |row| row.get(0))? {
        return Ok(HashSet::new());
    }
    let query = "SELECT DISTINCT sound_file FROM engrams WHERE sound_file IS NOT NULL";
    let mut names = database.prepare(query)?;
    let names = names.query_map([], |row| row.get(0))?;
    names.collect()
}

/// Gives every Engram whose sound file is a key in `new_names` the file it says.
pub(super) fn rename_sounds(
    database: &Connection,
    new_names: &HashMap<String, SoundFile>,
) -> Result<(), rusqlite::Error> {
    let query = "SELECT item_id, node, sound_file FROM engrams WHERE sound_file IS NOT NULL";
    let mut engrams = database.prepare(query)?;
    // WHY: all read before one is changed, as one file's new name can be another's old one.
    let engrams: Vec<(String, u32, String)> = engrams
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let mut update =
        database.prepare("UPDATE engrams SET sound_file = ?3 WHERE item_id = ?1 AND node = ?2")?;
    for (item, node, file) in engrams {
        if let Some(new) = new_names.get(&file) {
            update.execute((item, node, new.name()))?;
        }
    }
    Ok(())
}

/// Checks that the file at `path` is a database StarVizion made.
///
/// WHY: SQLite takes an empty file for a new database, and would then put nothing in the place of everything.
pub(super) fn check_is_ours(path: &Path) -> Result<(), DatabaseError> {
    let database = open_to_read(path)?;
    let query = "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)";
    let mut is_ours = database.query_row(query, ["upgrades"], |row| row.get(0))?;
    if is_ours {
        let query = "SELECT EXISTS (SELECT 1 FROM upgrades)";
        is_ours = database.query_row(query, [], |row| row.get(0))?;
    }
    if is_ours {
        return Ok(());
    }
    Err(DatabaseError::Damaged(
        "StarVizion did not make it".to_owned(),
    ))
}

pub(super) fn open_to_read(path: &Path) -> Result<Connection, rusqlite::Error> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let database = Connection::open_with_flags(path, flags)?;
    database.busy_timeout(BUSY)?;
    Ok(database)
}
