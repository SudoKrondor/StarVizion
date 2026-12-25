//! The numbered SQL scripts that build the tables and change them, each run once, in order, and
//! recorded in the database by name. This is how Elite Intel upgrades its database (Krondor,
//! 2026-12-24, D77).
//!
//! To change the tables, add the next script to [`UPGRADES`]; never change one that has been
//! released. A script runs completely or not at all.

use std::collections::HashSet;

use rusqlite::Connection;

use super::DatabaseError;

/// Every script, in the order they run. The layout number is how many there are.
const UPGRADES: &[Upgrade] = &[Upgrade {
    name: "0001__first_tables",
    sql: include_str!("upgrades/0001__first_tables.sql"),
}];

struct Upgrade {
    name: &'static str,
    sql: &'static str,
}

/// Runs every script this database has not had yet.
///
/// # Errors
///
/// [`DatabaseError::NewerVersion`] if the database has had a script this StarVizion does not
/// know: a newer one changed its tables, and nothing is touched.
pub(super) fn run(connection: &mut Connection) -> Result<(), DatabaseError> {
    run_scripts(connection, UPGRADES)
}

fn run_scripts(connection: &mut Connection, scripts: &[Upgrade]) -> Result<(), DatabaseError> {
    let done = already_run(connection)?;
    if done
        .iter()
        .any(|name| scripts.iter().all(|script| script.name != name))
    {
        let query = "SELECT app_version FROM about";
        let app_version = connection.query_row(query, [], |row| row.get(0))?;
        return Err(DatabaseError::NewerVersion { app_version });
    }
    for script in scripts.iter().filter(|script| !done.contains(script.name)) {
        let transaction = connection.transaction()?;
        transaction.execute_batch(script.sql)?;
        transaction.execute(
            "INSERT INTO upgrades (name, run_at) VALUES (?1, ?2)",
            (script.name, super::now()),
        )?;
        transaction.commit()?;
    }
    connection.execute(
        "INSERT INTO about (one, app_version, layout) VALUES (1, ?1, ?2) \
         ON CONFLICT (one) DO UPDATE SET app_version = excluded.app_version, \
         layout = excluded.layout \
         WHERE app_version <> excluded.app_version OR layout <> excluded.layout",
        (env!("CARGO_PKG_VERSION"), scripts.len()),
    )?;
    Ok(())
}

fn already_run(connection: &Connection) -> Result<HashSet<String>, DatabaseError> {
    connection.execute_batch(
        "CREATE TABLE IF NOT EXISTS upgrades \
         (name TEXT PRIMARY KEY, run_at TEXT NOT NULL) STRICT",
    )?;
    let mut names = connection.prepare("SELECT name FROM upgrades")?;
    let names = names.query_map([], |row| row.get(0))?;
    Ok(names.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has_table(connection: &Connection, name: &str) -> bool {
        let query = "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE name = ?1)";
        connection
            .query_row(query, [name], |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn a_script_that_fails_leaves_nothing_behind_and_runs_again() {
        let mut connection = Connection::open_in_memory().unwrap();
        run(&mut connection).unwrap();
        let with = |sql| {
            [
                Upgrade {
                    name: UPGRADES[0].name,
                    sql: UPGRADES[0].sql,
                },
                Upgrade {
                    name: "0002__more",
                    sql,
                },
            ]
        };

        let broken = with("CREATE TABLE more (a TEXT) STRICT; CREATE TABLE more (b TEXT) STRICT;");
        assert!(run_scripts(&mut connection, &broken).is_err());
        assert!(!has_table(&connection, "more"));

        let mended = with("CREATE TABLE more (a TEXT) STRICT;");
        run_scripts(&mut connection, &mended).unwrap();
        assert!(has_table(&connection, "more"));
        let layout: i64 = connection
            .query_row("SELECT layout FROM about", [], |row| row.get(0))
            .unwrap();
        assert_eq!(layout, 2);
        assert!(matches!(
            run(&mut connection),
            Err(DatabaseError::NewerVersion { .. })
        ));
    }
}
