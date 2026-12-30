//! Making backups (D78): one by itself on the first start of a day, and the user's own from Settings. They are made on a
//! thread of its own, so neither the main window nor a Vizlet waits, and saving goes on meanwhile.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use eframe::egui;
use jiff::ZonedDateTime;
use starvizion_model::{Backup, BackupKind, Backups, MadeBackup};

use crate::folders::Folders;
use crate::runtime::Problem;

/// The thread that makes backups. Dropping it waits for the one being made.
pub struct BackupMaker {
    backups: Backups,
    jobs: Option<Sender<Job>>,
    state: Arc<Mutex<State>>,
    thread: Option<JoinHandle<()>>,
}

/// Whether everything is saved, or why each thing could not be.
type Saved = Receiver<Result<(), Vec<String>>>;

enum Job {
    /// Make today's if there is none yet, and keep this many of StarVizion's own.
    Todays { keep: usize },
    /// Make one for the user once everything is saved.
    Own(Saved),
    /// See which there are.
    Look,
}

/// Where making backups stands.
#[derive(Debug, Clone, Default)]
pub struct State {
    /// Every backup, the newest first.
    pub list: Vec<Backup>,
    /// The user's own is being made.
    pub is_making: bool,
    /// Why the last one was not made.
    pub failed: Option<String>,
}

impl BackupMaker {
    /// Starts the thread, which wakes `context` when something changed.
    pub fn start(context: &egui::Context, folders: &Folders) -> BackupMaker {
        let backups = Backups {
            database: folders.database(),
            sounds: folders.sounds(),
            folder: folders.backups(),
        };
        let (jobs, to_do) = mpsc::channel();
        let state = Arc::new(Mutex::new(State::default()));
        let (from, shared, repaint) = (backups.clone(), Arc::clone(&state), context.clone());
        let thread = thread::Builder::new()
            .name("backups".to_owned())
            .spawn(move || {
                for job in to_do {
                    work(&from, job, &shared);
                    repaint.request_repaint();
                }
            });
        let thread = match thread {
            Ok(thread) => Some(thread),
            Err(error) => {
                tracing::error!(%error, "no backups can be made");
                lock(&state).failed = Some(format!("the thread for it could not start: {error}"));
                None
            }
        };
        BackupMaker {
            backups,
            jobs: thread.is_some().then_some(jobs),
            state,
            thread,
        }
    }

    /// StarVizion started and its database is open: makes today's backup if there is none yet. Never blocks.
    pub fn started(&self, keep: usize) {
        self.send(Job::Todays { keep });
    }

    /// Makes one of the user's own once `saved` says that everything is saved. Never blocks.
    pub fn make_own(&self, saved: Saved) {
        if self.jobs.is_some() {
            lock(&self.state).is_making = true;
        }
        self.send(Job::Own(saved));
    }

    /// Looks again which backups there are: the user may have moved some. Never blocks.
    pub fn look(&self) {
        self.send(Job::Look);
    }

    pub fn state(&self) -> State {
        lock(&self.state).clone()
    }

    /// Where the backups are, for people.
    pub fn folder(&self) -> String {
        self.backups.folder.display().to_string()
    }

    /// The backup that could not be made, for the Problems drawer.
    pub fn problem(&self) -> Option<Problem> {
        let why = lock(&self.state).failed.clone()?;
        Some(Problem {
            vizlet: "Backups".to_owned(),
            node: None,
            message: format!("The last backup was not made: {why}"),
            place: None,
        })
    }

    fn send(&self, job: Job) {
        let Some(jobs) = &self.jobs else {
            return;
        };
        if jobs.send(job).is_err() {
            // WHY: the thread ended by a bug of ours; its panic was printed. All else still works.
            let mut state = lock(&self.state);
            state.is_making = false;
            state.failed = Some("the thread for it had failed".to_owned());
        }
    }
}

impl Drop for BackupMaker {
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::error!("the thread that makes backups had failed");
        }
    }
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

fn work(backups: &Backups, job: Job, state: &Mutex<State>) {
    let now = ZonedDateTime::now().datetime();
    let is_own = matches!(job, Job::Own(_));
    let made = match job {
        Job::Look => None,
        Job::Todays { keep } => Some(
            backups
                .make_todays(now, keep)
                .map_err(|error| error.to_string()),
        ),
        Job::Own(saved) => Some(when_saved(&saved).and_then(|()| {
            let made = backups.make(BackupKind::Own, now);
            made.map_err(|error| error.to_string())
        })),
    };
    // WHY: not while the state is locked, as the window waits for that.
    let list = backups.list();
    let mut state = lock(state);
    if is_own {
        state.is_making = false;
    }
    match made {
        // WHY: with today's there already, nothing was made, and what failed since is not mended.
        None | Some(Ok(None)) => {}
        Some(Ok(Some(made))) => {
            say_made(&made);
            state.failed = None;
        }
        Some(Err(why)) => {
            tracing::error!("a backup was not made: {why}");
            state.failed = Some(why);
        }
    }
    match list {
        Ok(list) => state.list = list,
        Err(error) => tracing::error!("the backups could not be listed: {error}"),
    }
}

/// Waits until everything is saved: a backup without the last change would not be of now.
fn when_saved(saved: &Saved) -> Result<(), String> {
    match saved.recv() {
        Ok(Ok(())) => Ok(()),
        Ok(Err(failures)) => Err(failures.join("; ")),
        Err(_) => Err("saving had stopped".to_owned()),
    }
}

fn say_made(made: &MadeBackup) {
    tracing::info!(path = %made.path.display(), "backup made");
    for name in &made.missing_sounds {
        tracing::warn!("the sound file {name} is missing, so it is not in the backup");
    }
}
