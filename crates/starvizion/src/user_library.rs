//! The User Library: read from its folder once at start, then saved by [`Autosave`] as things
//! change (`docs/holoframes-and-persistence.md`, Vizlet Persistence; D24).

use std::path::PathBuf;
use std::time::Duration;

use directories::BaseDirs;
use eframe::egui;
use starvizion_model::{Autosave, Library, LibraryFolder, SaveStatus};

/// How long after the first unsaved change everything changed is written: a dragged slider is
/// saved at most twice a second, and never waits longer than this.
const SAVE_DELAY: Duration = Duration::from_millis(500);

/// The default folder: `StarVizion/User Library` in the per-user data folder
/// (`~/.local/share` on Linux, `%APPDATA%` on Windows).
pub fn default_folder() -> Result<PathBuf, String> {
    let base = BaseDirs::new().ok_or("the per-user data folder could not be found")?;
    Ok(base.data_dir().join("StarVizion").join("User Library"))
}

/// Reads the folder and starts saving into it. Every problem found while reading is logged; a
/// failed save is logged and repaints `context`, so the top bar shows it. Vizlets whose files
/// share a Synapse, Engram or NeuroNode get their own copies, saved at once (D44).
///
/// # Errors
///
/// If the folder cannot be found, created or listed, or the saver thread cannot start.
pub fn open(context: &egui::Context) -> Result<(Library, Autosave), String> {
    let path = default_folder()?;
    let mut opened = LibraryFolder::open(&path).map_err(|error| error.to_string())?;
    tracing::info!(
        folder = %path.display(),
        vizlets = opened.library.vizlets().count(),
        problems = opened.problems.len(),
        "User Library loaded"
    );
    for problem in &opened.problems {
        tracing::warn!("{problem}");
    }
    let repaint = context.clone();
    let autosave = Autosave::start(opened.folder, SAVE_DELAY, move |status| {
        if let SaveStatus::Failed(failures) = status {
            for failure in failures {
                tracing::error!("{failure}");
            }
        }
        repaint.request_repaint();
    })
    .map_err(|error| format!("autosave could not start: {error}"))?;
    for item in opened.library.separate_vizlets() {
        autosave.mark_dirty(item);
    }
    Ok((opened.library, autosave))
}
