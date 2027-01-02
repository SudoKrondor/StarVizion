//! The numbered SQL scripts that build the tables and change them, each run once, in order, and
//! recorded in the database by name. This is how Elite Intel upgrades its database (Krondor,
//! 2026-12-24, D77).
//!
//! To change the tables, add the next script to [`UPGRADES`]; never change one that has been
//! released. A script runs completely or not at all, and the database is copied before the first
//! one that changes it (Alan, D77).
//!
//! A file exported by StarVizion 1.0 has to open in every later version (Krondor, 2026-12-30, D78), so from 1.0 on no
//! script is ever removed or put together with another.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use rusqlite::Connection;

use super::DatabaseError;

/// Every script, in the order they run. The layout number is how many there are.
const UPGRADES: &[Upgrade] = &[
    Upgrade {
        name: "0001__first_tables",
        sql: include_str!("upgrades/0001__first_tables.sql"),
    },
    Upgrade {
        name: "0002__engram_look",
        sql: include_str!("upgrades/0002__engram_look.sql"),
    },
    Upgrade {
        name: "0003__device_nodes",
        sql: include_str!("upgrades/0003__device_nodes.sql"),
    },
    Upgrade {
        name: "0004__in_synapse",
        sql: include_str!("upgrades/0004__in_synapse.sql"),
    },
    Upgrade {
        name: "0005__replaced_devices",
        sql: include_str!("upgrades/0005__replaced_devices.sql"),
    },
    Upgrade {
        name: "0006__vizlet_size",
        sql: include_str!("upgrades/0006__vizlet_size.sql"),
    },
    Upgrade {
        name: "0007__text_box_and_canvas",
        sql: include_str!("upgrades/0007__text_box_and_canvas.sql"),
    },
    Upgrade {
        name: "0008__pictures",
        sql: include_str!("upgrades/0008__pictures.sql"),
    },
    Upgrade {
        name: "0009__kinesis",
        sql: include_str!("upgrades/0009__kinesis.sql"),
    },
    Upgrade {
        name: "0010__point_formulas",
        sql: include_str!("upgrades/0010__point_formulas.sql"),
    },
    Upgrade {
        name: "0011__vizlet_node_size",
        sql: include_str!("upgrades/0011__vizlet_node_size.sql"),
    },
    Upgrade {
        name: "0012__custom_shape",
        sql: include_str!("upgrades/0012__custom_shape.sql"),
    },
    Upgrade {
        name: "0013__outline",
        sql: include_str!("upgrades/0013__outline.sql"),
    },
    Upgrade {
        name: "0014__plugin_nodes",
        sql: include_str!("upgrades/0014__plugin_nodes.sql"),
    },
    Upgrade {
        name: "0015__kinesis_effects",
        sql: include_str!("upgrades/0015__kinesis_effects.sql"),
    },
    Upgrade {
        name: "0016__glia",
        sql: include_str!("upgrades/0016__glia.sql"),
    },
    Upgrade {
        name: "0017__glia_shadow",
        sql: include_str!("upgrades/0017__glia_shadow.sql"),
    },
    Upgrade {
        name: "0018__path_bends_and_breaks",
        sql: include_str!("upgrades/0018__path_bends_and_breaks.sql"),
    },
    Upgrade {
        name: "0019__kinesis_effects_second",
        sql: include_str!("upgrades/0019__kinesis_effects_second.sql"),
    },
    Upgrade {
        name: "0020__size_lock",
        sql: include_str!("upgrades/0020__size_lock.sql"),
    },
    Upgrade {
        name: "0021__copies",
        sql: include_str!("upgrades/0021__copies.sql"),
    },
    Upgrade {
        name: "0022__effects_by_value",
        sql: include_str!("upgrades/0022__effects_by_value.sql"),
    },
    Upgrade {
        name: "0023__glia_gradient",
        sql: include_str!("upgrades/0023__glia_gradient.sql"),
    },
    Upgrade {
        name: "0024__gradient_in_synapse",
        sql: include_str!("upgrades/0024__gradient_in_synapse.sql"),
    },
    Upgrade {
        name: "0025__glia_glow",
        sql: include_str!("upgrades/0025__glia_glow.sql"),
    },
    Upgrade {
        name: "0026__glia_soft_effects",
        sql: include_str!("upgrades/0026__glia_soft_effects.sql"),
    },
    Upgrade {
        name: "0027__outer_glow",
        sql: include_str!("upgrades/0027__outer_glow.sql"),
    },
    Upgrade {
        name: "0028__grid",
        sql: include_str!("upgrades/0028__grid.sql"),
    },
    Upgrade {
        name: "0029__window_outline",
        sql: include_str!("upgrades/0029__window_outline.sql"),
    },
    Upgrade {
        name: "0030__glia_blend_tint_pulse",
        sql: include_str!("upgrades/0030__glia_blend_tint_pulse.sql"),
    },
    Upgrade {
        name: "0031__gradient_over",
        sql: include_str!("upgrades/0031__gradient_over.sql"),
    },
    Upgrade {
        name: "0032__plugin_triggers",
        sql: include_str!("upgrades/0032__plugin_triggers.sql"),
    },
    Upgrade {
        name: "0033__plugin_picks",
        sql: include_str!("upgrades/0033__plugin_picks.sql"),
    },
    Upgrade {
        name: "0034__audio",
        sql: include_str!("upgrades/0034__audio.sql"),
    },
    Upgrade {
        name: "0035__cortex_size",
        sql: include_str!("upgrades/0035__cortex_size.sql"),
    },
    Upgrade {
        name: "0036__templates",
        sql: include_str!("upgrades/0036__templates.sql"),
    },
    Upgrade {
        name: "0037__no_neuronodes",
        sql: include_str!("upgrades/0037__no_neuronodes.sql"),
    },
    Upgrade {
        name: "0038__synapse_area",
        sql: include_str!("upgrades/0038__synapse_area.sql"),
    },
    Upgrade {
        name: "0039__text_direction",
        sql: include_str!("upgrades/0039__text_direction.sql"),
    },
    Upgrade {
        name: "0040__holoframes",
        sql: include_str!("upgrades/0040__holoframes.sql"),
    },
    Upgrade {
        name: "0041__holoframe_places",
        sql: include_str!("upgrades/0041__holoframe_places.sql"),
    },
    Upgrade {
        name: "0042__inside_a_holoframe",
        sql: include_str!("upgrades/0042__inside_a_holoframe.sql"),
    },
    Upgrade {
        name: "0043__transition",
        sql: include_str!("upgrades/0043__transition.sql"),
    },
    Upgrade {
        name: "0044__show_when",
        sql: include_str!("upgrades/0044__show_when.sql"),
    },
    Upgrade {
        name: "0045__holoframe_on_the_right",
        sql: include_str!("upgrades/0045__holoframe_on_the_right.sql"),
    },
    Upgrade {
        name: "0046__holoframe_start",
        sql: include_str!("upgrades/0046__holoframe_start.sql"),
    },
    Upgrade {
        name: "0047__follow_holoframe",
        sql: include_str!("upgrades/0047__follow_holoframe.sql"),
    },
];

/// What the name of every copy starts with.
const COPY: &str = "starvizion-copy-";

/// How many copies are kept (D77).
const COPIES_KEPT: usize = 3;

struct Upgrade {
    name: &'static str,
    sql: &'static str,
}

/// Runs every script this database has not had yet.
///
/// # Errors
///
/// [`DatabaseError::NewerVersion`] if the database has had a script this StarVizion does not
/// know: a newer one changed its tables, and nothing is touched. Nothing is changed either if the
/// copy cannot be made.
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
    let to_run: Vec<&Upgrade> = scripts
        .iter()
        .filter(|script| !done.contains(script.name))
        .collect();
    let copied_to = if done.is_empty() || to_run.is_empty() {
        None
    } else {
        copy(connection, done.len())?
    };
    for script in to_run {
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
    // WHY: only now, so an upgrade that keeps failing never pushes out the older copies.
    if let Some(folder) = copied_to {
        // WHY: the database is fine, and one copy too many harms nothing: the next upgrade tries
        // again.
        let _ = remove_old_copies(&folder);
    }
    Ok(())
}

/// The name of every script, in order.
#[cfg(test)]
pub(super) fn names() -> Vec<String> {
    (UPGRADES.iter())
        .map(|script| script.name.to_owned())
        .collect()
}

/// An empty database in memory that has had just the scripts `done`; `None` if one of them is not known here.
pub(super) fn database_after(done: &[String]) -> Result<Option<Connection>, DatabaseError> {
    if (done.iter()).any(|name| UPGRADES.iter().all(|script| script.name != name)) {
        return Ok(None);
    }
    let connection = Connection::open_in_memory()?;
    already_run(&connection)?;
    for script in UPGRADES {
        if done.iter().any(|name| name == script.name) {
            connection.execute_batch(script.sql)?;
        }
    }
    Ok(Some(connection))
}

/// Copies the database, whose layout is number `layout`, into its own folder, and returns that
/// folder; `None` for one that is not in a file.
fn copy(connection: &Connection, layout: usize) -> Result<Option<PathBuf>, DatabaseError> {
    let Some(path) = connection.path().filter(|path| !path.is_empty()) else {
        return Ok(None);
    };
    let path = Path::new(path);
    let time = Timestamp::now().strftime("%Y-%m-%d-%H%M%S%3f");
    let copy = path.with_file_name(format!("{COPY}{time}-layout-{layout}.db"));
    let failed = |why: String| {
        DatabaseError::Failed(format!(
            "it was not changed, because it could not be copied to {} first: {why}",
            copy.display()
        ))
    };
    let name = copy
        .to_str()
        .ok_or_else(|| failed("not a name SQLite takes".to_owned()))?;
    // WHY: unlike a copy of the file, this has the changes still in the file beside it (WAL).
    connection
        .execute("VACUUM INTO ?1", [name])
        .map_err(|error| failed(error.to_string()))?;
    Ok(path.parent().map(Path::to_owned))
}

/// Removes all but the newest [`COPIES_KEPT`] copies in `folder`.
fn remove_old_copies(folder: &Path) -> std::io::Result<()> {
    let mut copies = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        let name = path.file_name().and_then(|name| name.to_str());
        if name.is_some_and(|name| name.starts_with(COPY) && name.ends_with(".db")) {
            copies.push(path);
        }
    }
    // WHY: the time comes first in their names, so by name is by age.
    copies.sort();
    for old in copies.iter().rev().skip(COPIES_KEPT) {
        std::fs::remove_file(old)?;
    }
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
            let known = UPGRADES.iter().map(|script| Upgrade { ..*script });
            let more = Upgrade {
                name: "9999__more",
                sql,
            };
            known.chain([more]).collect::<Vec<_>>()
        };

        let broken = with("CREATE TABLE more (a TEXT) STRICT; CREATE TABLE more (b TEXT) STRICT;");
        assert!(run_scripts(&mut connection, &broken).is_err());
        assert!(!has_table(&connection, "more"));

        let mended = with("CREATE TABLE more (a TEXT) STRICT;");
        run_scripts(&mut connection, &mended).unwrap();
        assert!(has_table(&connection, "more"));
        let layout: usize = connection
            .query_row("SELECT layout FROM about", [], |row| row.get(0))
            .unwrap();
        assert_eq!(layout, UPGRADES.len() + 1);
        assert!(matches!(
            run(&mut connection),
            Err(DatabaseError::NewerVersion { .. })
        ));
    }
}
