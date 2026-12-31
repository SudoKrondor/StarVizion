//! What exporting and importing one item need of a database (D78): one with only that item in it, and a look at one
//! that comes from somebody else before anything in it is used.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use rusqlite::Connection;

use super::{Changes, Database, DatabaseError, for_backup, upgrades};
use crate::Saved;

/// Makes the database `to`, where there is no file, with only `saved` in it, in its User Library. `draft` is a file
/// beside it that is needed meanwhile.
pub(super) fn write_alone(saved: &Saved, draft: &Path, to: &Path) -> Result<(), DatabaseError> {
    let name = to.to_str().ok_or_else(|| {
        DatabaseError::Failed(format!("{} is not a name SQLite takes", to.display()))
    })?;
    let mut database = Database::open(draft)?;
    let mut changes = Changes {
        saved: HashMap::from([(saved.id(), saved.clone())]),
        ..Changes::default()
    };
    let failures = database.save(&mut changes);
    if !failures.is_empty() {
        return Err(DatabaseError::Failed(failures.join("; ")));
    }
    // WHY: the draft keeps its newest changes in a file beside it (WAL). This is one file with all of them.
    database.connection.execute("VACUUM INTO ?1", [name])?;
    Ok(())
}

/// Checks that the database at `path`, which is not in use, has nothing but what StarVizion's own scripts make, so it
/// can be opened: SQLite would run a trigger somebody else put there.
///
/// # Errors
///
/// [`DatabaseError::NewerVersion`] if a newer StarVizion made it; [`DatabaseError::Damaged`] if none did, or
/// something in it is not from one.
pub(super) fn check_from_outside(path: &Path) -> Result<(), DatabaseError> {
    for_backup::check_is_ours(path)?;
    let database = for_backup::open_to_read(path)?;
    database.pragma_update(None, "trusted_schema", false)?;
    let mut names = database.prepare("SELECT name FROM upgrades ORDER BY name")?;
    let names: Vec<String> = names
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    let Some(expected) = upgrades::database_after(&names)? else {
        let query = "SELECT app_version FROM about";
        let app_version = database.query_row(query, [], |row| row.get(0))?;
        return Err(DatabaseError::NewerVersion { app_version });
    };
    if objects(&database)? != objects(&expected)? {
        return Err(DatabaseError::Damaged(
            "there is something in it StarVizion did not put there".to_owned(),
        ));
    }
    Ok(())
}

/// Every table, index, view and trigger in `database`, by kind and name.
// WHY: not how each was made: another version of SQLite may word that otherwise after a script changed a table, and a
// file has to open in every later StarVizion.
fn objects(database: &Connection) -> Result<BTreeSet<(String, String)>, rusqlite::Error> {
    let query = "SELECT CASE WHEN sql LIKE 'CREATE VIRTUAL%' THEN 'virtual' ELSE type END, name \
                 FROM sqlite_schema";
    let mut objects = database.prepare(query)?;
    let objects = objects.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    objects.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::VizletId;

    #[test]
    fn a_database_from_any_older_starvizion_is_taken_and_brought_up_to_date() {
        let all = upgrades::names();
        for had in [1, all.len() / 2, all.len() - 1, all.len()] {
            let folder = std::env::temp_dir().join(format!("starvizion-{}", VizletId::generate()));
            std::fs::create_dir(&folder).unwrap();
            let path = folder.join("old.db");
            let old = upgrades::database_after(&all[..had]).unwrap().unwrap();
            for name in &all[..had] {
                let query = "INSERT INTO upgrades (name, run_at) VALUES (?1, '')";
                old.execute(query, [name]).unwrap();
            }
            old.execute("VACUUM INTO ?1", [path.to_str().unwrap()])
                .unwrap();

            let database = Database::open_from_outside(&path).unwrap();
            assert_eq!(database.saved().unwrap(), [], "{had} scripts");
            drop(database);
            assert_eq!(check_from_outside(&path), Ok(()), "{had} scripts");
            std::fs::remove_dir_all(&folder).unwrap();
        }
    }
}
