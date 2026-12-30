//! Opening the database at start (D77), and the thread that reads and saves after that.
//! `app.rs` says what to do when the database cannot be used.

use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use eframe::egui;
use starvizion_model::{
    Autosave, Database, DatabaseError, Delays, DeviceNaming, Library, SaveStatus, TemplateSummary,
    UserLibrary, VizletId, VizletSummary, remove_unused_sounds,
};

use crate::problems::InGraph;
use crate::runtime::Problem;
use crate::templates;

const DELAYS: Delays = Delays {
    // A dragged slider is saved at most twice a second, and never waits longer than this.
    save: Duration::from_millis(500),
    retry: Duration::from_secs(5),
};

/// Everything there is at start.
pub struct Opened {
    /// The Vizlets that are on or open in the Editor, in full; the others by name.
    pub library: Library,
    /// The User Library, by name.
    pub saved: UserLibrary,
    /// The Vizlets that come with StarVizion, by name.
    pub templates: Vec<TemplateSummary>,
    pub autosave: Autosave,
    /// The Vizlets to switch on.
    pub shown: Vec<VizletId>,
    pub names: Vec<DeviceNaming>,
    /// What could not be read of each loaded Vizlet.
    pub problems: HashMap<VizletId, Vec<Problem>>,
    /// The device names that could not be read.
    pub name_problems: Vec<Problem>,
}

/// Opens the database and reads what is needed at start: `tabs` are the Vizlets open in the
/// Editor. The files in `sounds` that nothing uses any more are removed. Every problem and every failed save is logged; a save or a Vizlet read later repaints
/// `context`.
///
/// # Errors
///
/// If the database cannot be used, or the thread cannot start.
pub fn open(
    context: &egui::Context,
    (path, sounds): (&Path, &Path),
    tabs: &[VizletId],
) -> Result<Opened, DatabaseError> {
    let mut database = Database::open(path)?;
    let summaries = database.summaries()?;
    let shown = shown_at_start(database.shown()?, &summaries);
    let mut library = Library::of(summaries);
    let mut problems = HashMap::new();
    for &id in shown.iter().chain(tabs) {
        // WHY: the tab layout is kept apart from the database and can name a Vizlet it lacks.
        if library.vizlet(id).is_some() || !library.has_vizlet(id) {
            continue;
        }
        let name = name_of(&library, id);
        let (read, found) = match database.read_vizlet(id) {
            Ok(read) => (Some(read.vizlet), read.problems),
            Err(error) => (None, vec![not_read(&error)]),
        };
        if let Some(vizlet) = read {
            library.load(vizlet);
        }
        let found = problems_of(&name, graph_of(&library, id), found);
        if !found.is_empty() {
            problems.insert(id, found);
        }
    }
    let saved = UserLibrary::of(database.saved()?);
    let templates = up_to_date_templates(&mut database)?;
    let (names, name_problems) = database.device_names()?;
    clear_up(&database, sounds);
    tracing::info!(
        path = %path.display(),
        vizlets = library.vizlet_names().count(),
        loaded = library.loaded_vizlets().count(),
        "database opened"
    );
    let repaint = context.clone();
    let autosave = Autosave::start(database, DELAYS, move |status| {
        if let SaveStatus::Failed(failures) = status {
            for failure in failures {
                tracing::error!("{failure}");
            }
        }
        repaint.request_repaint();
    })
    .map_err(|error| DatabaseError::Failed(format!("saving could not start: {error}")))?;
    Ok(Opened {
        library,
        saved,
        templates,
        autosave,
        shown,
        names,
        problems,
        name_problems: problems_of("Device names", None, name_problems),
    })
}

/// Removes the sound files nothing uses (D105).
///
/// WHY: now, before anything can be chosen, changed or undone that could need one of them.
fn clear_up(database: &Database, sounds: &Path) {
    match remove_unused_sounds(database, sounds) {
        Ok(removed) => {
            for name in removed {
                tracing::info!("the sound file {name} was removed: nothing uses it any more");
            }
        }
        // WHY: they only take up room. The next start tries again.
        Err(error) => tracing::warn!("unused sound files were kept: {error}"),
    }
}

/// The templates in `database`, after those of another StarVizion were replaced by this one's.
fn up_to_date_templates(database: &mut Database) -> Result<Vec<TemplateSummary>, DatabaseError> {
    if database.templates_number()? != templates::NUMBER {
        match database.replace_templates(templates::NUMBER, &templates::all()) {
            Ok(()) => tracing::info!(number = templates::NUMBER, "templates replaced"),
            // WHY: those there still work, and so does everything of the user's.
            Err(error) => tracing::error!("the templates could not be replaced: {error}"),
        }
    }
    database.templates()
}

/// The Vizlets to switch on at start: those that were on at the last quit, then those set to open
/// when StarVizion starts.
fn shown_at_start(mut shown: Vec<VizletId>, vizlets: &[VizletSummary]) -> Vec<VizletId> {
    for vizlet in vizlets {
        if vizlet.open_at_start && !shown.contains(&vizlet.id) {
            shown.push(vizlet.id);
        }
    }
    shown
}

/// The Vizlet's name, for a message about it.
pub fn name_of(library: &Library, id: VizletId) -> String {
    library
        .vizlet_names()
        .find(|&(other, _)| other == id)
        .map_or_else(|| id.to_string(), |(_, name)| name.to_owned())
}

/// What is said of a Vizlet that could not be read at all.
pub fn not_read(error: &DatabaseError) -> String {
    format!("could not be read: {error}")
}

/// Where "Show in graph" goes for what could not be read of a Vizlet: its graph, or nowhere if
/// none of it was read. A node that was left out is not on the graph to go to.
pub fn graph_of(library: &Library, id: VizletId) -> Option<InGraph> {
    library.vizlet(id).map(|_| InGraph {
        vizlet: id,
        node: None,
    })
}

/// `messages` about the Vizlet `name`, logged, for the Problems drawer.
pub fn problems_of(name: &str, place: Option<InGraph>, messages: Vec<String>) -> Vec<Problem> {
    let problem = |message: String| {
        tracing::error!("{name}: {message}");
        Problem {
            vizlet: name.to_owned(),
            node: None,
            message,
            place,
        }
    };
    messages.into_iter().map(problem).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vizlets_set_to_open_at_start_come_after_those_on_at_the_last_quit_and_each_once() {
        let vizlet = |open_at_start| VizletSummary {
            id: VizletId::generate(),
            name: String::new(),
            open_at_start,
        };
        let vizlets = [vizlet(true), vizlet(false), vizlet(true), vizlet(false)];
        let [both, was_on, opens, off] = vizlets.each_ref().map(|vizlet| vizlet.id);

        let shown = shown_at_start(vec![was_on, both], &vizlets);

        assert_eq!(shown, [was_on, both, opens]);
        assert!(!shown.contains(&off));
    }
}
