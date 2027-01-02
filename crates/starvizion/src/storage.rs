//! Opening the database at start (D77), and the thread that reads and saves after that.
//! `app.rs` says what to do when the database cannot be used.

use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use eframe::egui;
use starvizion_model::{
    Autosave, Database, DatabaseError, Delays, DeviceNaming, Library, SaveStatus, SwitchedOn,
    TemplateSummary, UserLibrary, VizletId, remove_unused_sounds,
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
    /// The Vizlets and HoloFrames to switch on.
    pub on: SwitchedOn,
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
    let holoframes = database.holoframes()?;
    let start: Vec<_> = summaries.iter().filter(|it| it.open_at_start).collect();
    let start: Vec<VizletId> = start.into_iter().map(|vizlet| vizlet.id).collect();
    let mut library = Library::of(summaries);
    for holoframe in holoframes {
        library.insert_holoframe(holoframe);
    }
    let on = on_at_start(database.switched_on()?, &start, &library);
    let mut problems = HashMap::new();
    for &id in on.vizlets().iter().chain(tabs) {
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
        on,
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

/// What to switch on at start: what was on at the last quit, then `vizlets`, which are set to open when StarVizion
/// starts, then the HoloFrames set to (D120). Those of the Vizlets that follow HoloFrames are as these are (D125).
fn on_at_start(mut on: SwitchedOn, vizlets: &[VizletId], library: &Library) -> SwitchedOn {
    for &vizlet in vizlets {
        on.turn_on(vizlet);
    }
    for holoframe in library.holoframes().filter(|it| it.open_at_start) {
        on.mark_holoframe_on(holoframe.id());
    }
    on.follow(library);
    on
}

/// The Vizlet's name, for a message about it.
pub fn name_of(library: &Library, id: VizletId) -> String {
    let name = library.vizlet_name(id);
    name.map_or_else(|| id.to_string(), str::to_owned)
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
    use starvizion_model::HoloFrame;

    use super::*;

    fn starting(name: &str, vizlets: &[VizletId]) -> HoloFrame {
        let mut holoframe = HoloFrame::new(name);
        vizlets.iter().for_each(|&vizlet| holoframe.put_in(vizlet));
        holoframe.open_at_start = true;
        holoframe
    }

    #[test]
    fn vizlets_set_to_open_at_start_come_after_those_on_at_the_last_quit_and_each_once() {
        let [both, was_on, opens] = [(); 3].map(|()| VizletId::generate());
        let mut before = SwitchedOn::default();
        before.turn_on(was_on);
        before.turn_on(both);

        let on = on_at_start(before, &[both, opens], &Library::default());
        assert_eq!(on.vizlets(), [was_on, both, opens]);
    }

    #[test]
    fn a_holoframe_set_to_start_is_on_with_all_its_vizlets_each_once_and_another_is_not() {
        let [both, only_here, elsewhere] = [(); 3].map(|()| VizletId::generate());
        let starts = starting("Starts", &[both, only_here]);
        let mut stays_off = HoloFrame::new("Stays off");
        stays_off.put_in(elsewhere);
        let (starts_id, off_id) = (starts.id(), stays_off.id());
        let mut library = Library::default();
        library.insert_holoframe(starts);
        library.insert_holoframe(stays_off);

        let on = on_at_start(SwitchedOn::default(), &[both], &library);
        assert_eq!(on.vizlets(), [both, only_here]);
        assert!(on.has_holoframe(starts_id) && !on.has_holoframe(off_id));
    }

    #[test]
    fn the_start_setting_of_a_vizlet_counts_only_while_it_does_not_follow_its_holoframe() {
        let [follows, on_its_own] = [(); 2].map(|()| VizletId::generate());
        let mut racing = HoloFrame::new("Racing");
        racing.put_in(follows);
        racing.put_in(on_its_own);
        racing.set_follows(on_its_own, false);
        let mut library = Library::default();
        library.insert_holoframe(racing.clone());
        let both = [follows, on_its_own];
        let on = on_at_start(SwitchedOn::default(), &both, &library);
        assert_eq!(on.vizlets(), [on_its_own], "Racing is off");

        racing.open_at_start = true;
        library.insert_holoframe(racing);
        let on = on_at_start(SwitchedOn::default(), &[], &library);
        assert_eq!(
            on.vizlets(),
            [follows],
            "Racing starts only what follows it"
        );
    }
}
