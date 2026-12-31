//! Exporting an item to a file and importing such files (D78). The files are written and read on a thread of its own,
//! and the system's windows to choose one wait on another, so neither the main window nor a Vizlet waits. The app puts
//! what was imported where it goes, and says how it went ([`Exchange::done`]).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use eframe::egui;
use starvizion_model::{ImportedItem, ItemFiles, Saved, SavedKind, SoundFile, file_name_for};
use starvizion_sound::Sound;

use crate::folders::Folders;

/// What exports and imports.
pub struct Exchange {
    to_do: Sender<Job>,
    done: Receiver<Done>,
    to_app: Sender<Done>,
    /// One of the system's windows is open: one at a time.
    is_choosing: Arc<AtomicBool>,
    /// Asks the user for files.
    ask: Ask,
    context: egui::Context,
}

/// Shows the system's window for a question and waits for it. No path is Cancel.
pub type Ask = Arc<dyn Fn(&Question) -> Vec<PathBuf> + Send + Sync>;

/// What the system's window is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Question {
    /// Where to put an item of this kind, and the name to suggest.
    ExportTo { kind: SavedKind, name: String },
    /// Which files to import.
    Import,
}

/// Where the user asked for it, and so where it is said how it went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The Vizlets on the LIBRARY screen.
    Vizlets,
    /// The HoloFrames there.
    HoloFrames,
    /// The Library panel.
    Library,
    /// The window as a whole: a file was dropped on it.
    Window,
}

/// What was done, for the app.
pub struct Done {
    pub place: Place,
    pub what: What,
}

pub enum What {
    /// An item is in the file of this name, with a line for each part of it that is not; or why it is not.
    Exported(Result<(String, Vec<String>), String>),
    /// Each file by its name, with what was in it or why it was not read.
    Imported(Vec<(String, Result<ImportedItem, String>)>),
}

enum Job {
    /// With what is missing of it already.
    Export(Box<Saved>, Vec<String>, PathBuf, Place),
    Import(Vec<PathBuf>, Place),
}

impl Exchange {
    /// Starts the thread, which wakes `context` when something is done.
    pub fn start(context: &egui::Context, folders: &Folders) -> Exchange {
        let files = ItemFiles {
            sounds: folders.sounds(),
            work: folders.exchange(),
        };
        let (to_do, jobs) = mpsc::channel();
        let (to_app, done) = mpsc::channel();
        let (answers, repaint) = (to_app.clone(), context.clone());
        // WHY: not waited for at the end: a file is put in its place only once it is whole.
        let thread = thread::Builder::new()
            .name("export and import".to_owned())
            .spawn(move || {
                for job in jobs {
                    let done = work(&files, job);
                    // WHY: sending fails only when StarVizion closes, and then no one waits for it.
                    let _ = answers.send(done);
                    repaint.request_repaint();
                }
            });
        if let Err(error) = thread {
            tracing::error!(%error, "nothing can be exported or imported");
        }
        Exchange {
            to_do,
            done,
            to_app,
            is_choosing: Arc::default(),
            ask: Arc::new(ask_in_a_window),
            context: context.clone(),
        }
    }

    /// Asks where to, then exports `saved` there, `problems` being what could not be read of it. Never blocks.
    pub fn export(&self, saved: Saved, problems: Vec<String>, place: Place) {
        let Some(name) = file_name_for(saved.kind(), saved.name()) else {
            tracing::error!("a {:?} is not exported", saved.kind());
            return;
        };
        let kind = saved.kind();
        self.choose(Question::ExportTo { kind, name }, place, move |paths| {
            let path = paths.into_iter().next()?;
            let path = with_ending(path, kind);
            Some(path.map(|path| Job::Export(Box::new(saved), problems, path, place)))
        });
    }

    /// Asks which files, then imports them. Never blocks.
    pub fn choose_files(&self, place: Place) {
        self.choose(Question::Import, place, move |paths| {
            (!paths.is_empty()).then_some(Ok(Job::Import(paths, place)))
        });
    }

    /// Imports the files at `paths`. Never blocks.
    pub fn import(&self, paths: Vec<PathBuf>, place: Place) {
        // WHY: it fails only if the thread did not start, which was logged.
        let _ = self.to_do.send(Job::Import(paths, place));
    }

    /// What was done since the last call.
    pub fn done(&self) -> Option<Done> {
        self.done.try_recv().ok()
    }

    /// Asks `question` on a thread of its own and does what `then` makes of the answer, `None` being nothing.
    fn choose(
        &self,
        question: Question,
        place: Place,
        then: impl FnOnce(Vec<PathBuf>) -> Option<Result<Job, String>> + Send + 'static,
    ) {
        if self.is_choosing.swap(true, Ordering::AcqRel) {
            return;
        }
        let (ask, is_choosing) = (Arc::clone(&self.ask), Arc::clone(&self.is_choosing));
        let (to_do, to_app) = (self.to_do.clone(), self.to_app.clone());
        let repaint = self.context.clone();
        let refused = move |why| Done {
            place,
            what: What::Exported(Err(why)),
        };
        // WHY: the window blocks until it is closed, and the Vizlets go on meanwhile.
        let opened = thread::Builder::new()
            .name("choose a file".to_owned())
            .spawn(move || {
                let paths = ask(&question);
                is_choosing.store(false, Ordering::Release);
                // WHY: sending fails only when StarVizion closes, and then no one waits for it.
                match then(paths) {
                    None => {}
                    Some(Ok(job)) => drop(to_do.send(job)),
                    Some(Err(why)) => drop(to_app.send(refused(why))),
                }
                repaint.request_repaint();
            });
        if let Err(error) = opened {
            self.is_choosing.store(false, Ordering::Release);
            let why = format!("The window to choose a file could not open: {error}.");
            // WHY: this end is kept beside the other, so it cannot fail.
            let _ = self.to_app.send(refused(why));
        }
    }

    /// Answers every question with `ask` in place of the system's window.
    #[cfg(test)]
    pub fn answer_with(&mut self, ask: impl Fn(&Question) -> Vec<PathBuf> + Send + Sync + 'static) {
        self.ask = Arc::new(ask);
    }
}

/// `path` with the ending of `kind`, which not every system adds by itself.
///
/// # Errors
///
/// If there is a file of that name: the system's window asked about the name without the ending only.
fn with_ending(path: PathBuf, kind: SavedKind) -> Result<PathBuf, String> {
    let ending = kind.file_ending().unwrap_or_default();
    if path
        .extension()
        .is_some_and(|has| has.eq_ignore_ascii_case(ending))
    {
        return Ok(path);
    }
    let mut name = path.into_os_string();
    name.push(format!(".{ending}"));
    let path = PathBuf::from(name);
    if path.exists() {
        let name = name_of(&path);
        return Err(format!(
            "Nothing was exported: there is a {name} already. Pick another name."
        ));
    }
    Ok(path)
}

fn work(files: &ItemFiles, job: Job) -> Done {
    match job {
        Job::Export(saved, mut problems, path, place) => {
            let name = name_of(&path);
            let exported = files.export(&saved, &path);
            let what = exported
                .map(|missing| {
                    problems.extend(missing.iter().map(|sound| format!("{sound} is missing")));
                    (name.clone(), problems)
                })
                .map_err(|error| format!("{name} was not exported: {error}."));
            Done {
                place,
                what: What::Exported(what),
            }
        }
        Job::Import(paths, place) => {
            let read = |path: PathBuf| (name_of(&path), import(files, &path));
            Done {
                place,
                what: What::Imported(paths.into_iter().map(read).collect()),
            }
        }
    }
}

fn import(files: &ItemFiles, path: &Path) -> Result<ImportedItem, String> {
    let ending = path.extension().and_then(|ending| ending.to_str());
    if !ending.is_some_and(|ending| endings().any(|other| ending.eq_ignore_ascii_case(other))) {
        let endings: Vec<&str> = endings().collect();
        let endings = endings.join(", .");
        return Err(format!("only files that end in .{endings} can be"));
    }
    let imported = files.import(path, Sound::LARGEST as u64, check_sound);
    imported.map_err(|error| error.to_string())
}

/// What is wrong with a sound out of a file, after its name.
fn check_sound(file: &SoundFile, bytes: &[u8]) -> Result<(), String> {
    let ending = file
        .name()
        .rsplit_once('.')
        .map_or("", |(_, ending)| ending);
    // WHY: anybody can have made the file, and what is no sound by its name could be a program.
    if !Sound::ENDINGS
        .iter()
        .any(|other| ending.eq_ignore_ascii_case(other))
    {
        return Err("is not a sound by its name".to_owned());
    }
    let sound = Sound::read(bytes.to_vec());
    sound.map(drop).map_err(|error| error.to_string())
}

/// What the names of all files that can be imported end in.
fn endings() -> impl Iterator<Item = &'static str> {
    SavedKind::EXPORTED
        .into_iter()
        .filter_map(SavedKind::file_ending)
}

fn name_of(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.display().to_string()
}

fn ask_in_a_window(question: &Question) -> Vec<PathBuf> {
    // WHY: on Linux `GAUGE.SVVIZLET` does not end in `svvizlet`.
    let both = |ending: &str| [ending.to_owned(), ending.to_uppercase()];
    let window = rfd::FileDialog::new();
    match question {
        Question::ExportTo { kind, name } => {
            let endings: Vec<String> = kind.file_ending().into_iter().map(str::to_owned).collect();
            let window = window.set_title("Export").set_file_name(name);
            let path = window.add_filter("StarVizion", &endings).save_file();
            path.into_iter().collect()
        }
        Question::Import => {
            let endings: Vec<String> = endings().flat_map(both).collect();
            let window = window
                .set_title("Import")
                .add_filter("StarVizion", &endings);
            window.pick_files().unwrap_or_default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_file::tests::Folder;

    #[test]
    fn a_name_without_the_ending_gets_it_but_never_replaces_a_file_unasked() {
        let folder = Folder::new("exchange-ending");
        let path = |name| folder.file().with_file_name(name);
        std::fs::create_dir_all(path("Gauge").parent().unwrap()).unwrap();
        let with = |name| with_ending(path(name), SavedKind::Vizlet);
        assert_eq!(with("Gauge"), Ok(path("Gauge.svvizlet")));
        assert_eq!(with("v1.2"), Ok(path("v1.2.svvizlet")));
        assert_eq!(with("Gauge.SVVIZLET"), Ok(path("Gauge.SVVIZLET")));
        std::fs::write(path("Gauge.svvizlet"), "").unwrap();
        assert_eq!(with("Gauge.svvizlet"), Ok(path("Gauge.svvizlet")));
        assert!(with("Gauge").unwrap_err().contains("already"));
    }

    #[test]
    fn a_program_that_says_it_is_a_sound_is_not_taken() {
        const WAV: &[u8] = include_bytes!("../../sound/tests/files/beep.wav");
        let check = |name: &str, bytes| {
            let file = SoundFile::try_from(name.to_owned()).unwrap();
            check_sound(&file, bytes)
        };
        assert_eq!(check("beep.WAV", WAV), Ok(()));
        assert!(check("beep.exe", WAV).is_err());
        assert!(check("beep.wav", b"MZ this is a program").is_err());
    }
}
