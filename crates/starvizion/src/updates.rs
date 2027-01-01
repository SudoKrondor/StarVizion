//! Looks for a newer StarVizion and puts it in place of this one (D114), on a thread of its own, so neither the main
//! window nor a Vizlet waits for it. What the user sees of it is in `update_notice.rs`.
//!
//! The thread never closes anything. Once the new version is downloaded and checked it waits until the app says that
//! everything is saved ([`Updates::ends_now`]), and what has to run once StarVizion has ended is left in the
//! [`RestartLink`] for `main`.

use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use eframe::egui;
use starvizion_updates::{Installed, Next, Release, Source, UpdateError};

use crate::folders::Folders;

/// What `main` runs after StarVizion has ended and let go of its data folder: the new version.
pub type RestartLink = Arc<Mutex<Option<Command>>>;

/// Which new versions the user wants to hear of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Look {
    /// None: it does not look.
    #[default]
    No,
    /// Only the one marked as the latest.
    Latest,
    /// Betas too.
    Betas,
}

/// A newer version, and where updating to it stands.
#[derive(Debug, Clone)]
pub struct Offer {
    pub release: Arc<Release>,
    pub step: Step,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The user has not asked for it.
    Offered,
    /// This StarVizion cannot be replaced where it is, and why.
    CannotReplace(String),
    /// How much is there, in percent, if that is known.
    Downloading(Option<u8>),
    /// It is there and checked. It waits until everything is saved.
    Downloaded,
    PuttingInPlace,
    /// StarVizion has to end now.
    InPlace,
    /// Why it did not work. This StarVizion is as it was.
    Failed(String),
}

enum Job {
    /// With betas or not.
    Look(Look),
    Download(Arc<Release>),
    PutInPlace,
}

#[derive(Debug, Default)]
struct State {
    /// What was asked for last, so that the answer to an older question is not shown.
    look: Look,
    offer: Option<Offer>,
}

pub struct Updates {
    /// `None` in a StarVizion that cannot be replaced, which then never looks.
    jobs: Option<Sender<Job>>,
    state: Arc<Mutex<State>>,
}

/// Where the thread finds a new version and what it does with it.
struct Worker {
    source: Source,
    installed: Installed,
    /// The data folder this StarVizion was started with, if one was named.
    data_folder: Option<PathBuf>,
    restart: RestartLink,
    state: Arc<Mutex<State>>,
    repaint: egui::Context,
}

impl Updates {
    /// Starts the thread, which wakes `context` when something changed. A StarVizion that was neither installed nor is
    /// an AppImage, as one built for oneself, gets none.
    pub fn start(context: &egui::Context, folders: &Folders, restart: RestartLink) -> Updates {
        let Some(installed) = Installed::find(folders.updates()) else {
            return Updates::none();
        };
        let (jobs, to_do) = mpsc::channel();
        let state = Arc::new(Mutex::new(State::default()));
        let worker = Worker {
            source: Source::github(),
            installed,
            data_folder: folders.named(),
            restart,
            state: Arc::clone(&state),
            repaint: context.clone(),
        };
        // WHY: it is not waited for at the end, as a download can take minutes. What it leaves behind then is removed at
        // the next start, and a new version is put in place whole or not at all.
        let thread = thread::Builder::new()
            .name("updates".to_owned())
            .spawn(move || worker.run(&to_do));
        if let Err(error) = &thread {
            tracing::error!(%error, "StarVizion cannot look for a new version");
        }
        Updates {
            jobs: thread.is_ok().then_some(jobs),
            state,
        }
    }

    /// For a StarVizion that cannot be replaced.
    pub fn none() -> Updates {
        Updates {
            jobs: None,
            state: Arc::default(),
        }
    }

    /// Whether this StarVizion looks for new versions if the user wants it.
    pub fn can_look(&self) -> bool {
        self.jobs.is_some()
    }

    /// Looks as the user wants it, once at the start and again when that changed. Never blocks.
    pub fn follow(&self, look: Look) {
        let mut state = lock(&self.state);
        let is_busy = (state.offer.as_ref()).is_some_and(|offer| offer.step.is_busy());
        if !self.can_look() || state.look == look || is_busy {
            return;
        }
        // WHY: with betas switched off, one that is offered goes at once and not when GitHub has answered.
        *state = State { look, offer: None };
        drop(state);
        if look != Look::No {
            self.send(Job::Look(look));
        }
    }

    pub fn offer(&self) -> Option<Offer> {
        lock(&self.state).offer.clone()
    }

    /// The user wants the version offered, or wants it tried again. Never blocks.
    pub fn update(&self) {
        let release = {
            let mut state = lock(&self.state);
            let Some(offer) = state.offer.as_mut().filter(|offer| !offer.step.is_busy()) else {
                return;
            };
            offer.step = Step::Downloading(None);
            Arc::clone(&offer.release)
        };
        self.send(Job::Download(release));
    }

    /// Whether the new version is in place, so that StarVizion has to end. It is put there once it is downloaded and
    /// everything `is_saved`. Never blocks.
    pub fn ends_now(&self, is_saved: bool) -> bool {
        let mut state = lock(&self.state);
        let Some(offer) = &mut state.offer else {
            return false;
        };
        match offer.step {
            Step::InPlace => true,
            Step::Downloaded if is_saved => {
                offer.step = Step::PuttingInPlace;
                drop(state);
                self.send(Job::PutInPlace);
                false
            }
            _ => false,
        }
    }

    fn send(&self, job: Job) {
        if let Some(jobs) = &self.jobs
            && jobs.send(job).is_err()
        {
            tracing::error!("the thread for updates has stopped");
        }
    }
}

impl Step {
    /// The update goes on by itself, and nothing else may be asked for.
    fn is_busy(&self) -> bool {
        match self {
            Step::Offered | Step::CannotReplace(_) | Step::Failed(_) => false,
            Step::Downloading(_) | Step::Downloaded | Step::PuttingInPlace | Step::InPlace => true,
        }
    }
}

impl Worker {
    fn run(self, to_do: &Receiver<Job>) {
        if let Err(error) = self.installed.tidy() {
            // WHY: on Windows the setup that started this StarVizion may still be ending. The next start removes it.
            tracing::info!("what the last update left behind was not removed: {error}");
        }
        for job in to_do {
            match job {
                Job::Look(look) => self.look(look),
                Job::Download(release) => {
                    let step = match self.download(&release) {
                        Ok(()) => Step::Downloaded,
                        Err(error) => failed(&error),
                    };
                    self.is_at(step);
                }
                Job::PutInPlace => {
                    let step = match self.installed.put_in_place(self.data_folder.as_deref()) {
                        Ok(next) => {
                            if let Next::EndAndRun(command) = next {
                                *lock(&self.restart) = Some(*command);
                            }
                            Step::InPlace
                        }
                        Err(error) => failed(&error),
                    };
                    self.is_at(step);
                }
            }
        }
    }

    fn look(&self, look: Look) {
        let this = starvizion_updates::this_version();
        let release = match self.source.newer(&this, look == Look::Betas) {
            Ok(Some(release)) => release,
            Ok(None) => return,
            Err(error) => {
                // WHY: StarVizion works without internet, so the user is not told. It looks again at the next start.
                tracing::info!("no new version was looked for: {error}");
                return;
            }
        };
        tracing::info!(version = %release.version, "there is a newer StarVizion");
        let step = match self.installed.place_for_download() {
            Ok(_) => Step::Offered,
            Err(error) => Step::CannotReplace(error.to_string()),
        };
        let mut state = lock(&self.state);
        state.found(look, release, step);
        drop(state);
        self.repaint.request_repaint();
    }

    fn download(&self, release: &Release) -> Result<(), UpdateError> {
        let to = self.installed.place_for_download()?;
        let file = self.installed.file_name();
        self.source.download(release, file, &to, |percent| {
            self.is_at(Step::Downloading(Some(percent)));
        })
    }

    fn is_at(&self, step: Step) {
        if let Some(offer) = &mut lock(&self.state).offer
            && offer.step != step
        {
            offer.step = step;
            self.repaint.request_repaint();
        }
    }
}

impl State {
    /// Offers what was found, unless the user wants something else by now.
    fn found(&mut self, look: Look, release: Release, step: Step) {
        if self.look == look {
            self.offer = Some(Offer {
                release: Arc::new(release),
                step,
            });
        }
    }
}

fn failed(error: &UpdateError) -> Step {
    tracing::error!("StarVizion was not updated: {error}");
    Step::Failed(error.to_string())
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
pub(crate) mod tests {
    use starvizion_updates::Version;

    use super::*;

    /// The test in place of the thread: it gets the jobs, and says what came of them.
    pub(crate) struct InPlaceOfThread {
        jobs: Receiver<Job>,
        state: Arc<Mutex<State>>,
    }

    impl InPlaceOfThread {
        pub(crate) fn new() -> (Updates, InPlaceOfThread) {
            let (jobs, to_do) = mpsc::channel();
            let state = Arc::new(Mutex::new(State::default()));
            let updates = Updates {
                jobs: Some(jobs),
                state: Arc::clone(&state),
            };
            (updates, InPlaceOfThread { jobs: to_do, state })
        }

        /// What the thread was asked to do since the last time.
        pub(crate) fn asked(&self) -> Vec<&'static str> {
            let jobs = self.jobs.try_iter().map(|job| match job {
                Job::Look(Look::Betas) => "look for betas",
                Job::Look(_) => "look for the latest",
                Job::Download(_) => "download",
                Job::PutInPlace => "put in place",
            });
            jobs.collect()
        }

        /// 9.0.0 was found on looking for `look`.
        pub(crate) fn finds(&self, look: Look, step: Step) {
            let release = Release {
                version: Version::new(9, 0, 0),
                notes: "- **Glow** is brighter".to_owned(),
                page: "https://example.org".to_owned(),
            };
            lock(&self.state).found(look, release, step);
        }

        pub(crate) fn is_at(&self, step: Step) {
            lock(&self.state).offer.as_mut().unwrap().step = step;
        }
    }

    fn step(updates: &Updates) -> Option<Step> {
        updates.offer().map(|offer| offer.step)
    }

    #[test]
    fn it_looks_once_and_again_only_when_the_user_wants_something_else() {
        let (updates, thread) = InPlaceOfThread::new();
        updates.follow(Look::No);
        assert!(thread.asked().is_empty());
        for _ in 0..3 {
            updates.follow(Look::Betas);
        }
        assert_eq!(thread.asked(), ["look for betas"]);
        thread.finds(Look::Betas, Step::Offered);
        assert_eq!(step(&updates), Some(Step::Offered));

        updates.follow(Look::Latest);
        assert_eq!(step(&updates), None);
        assert_eq!(thread.asked(), ["look for the latest"]);
        // The answer to the first question comes late.
        thread.finds(Look::Betas, Step::Offered);
        assert_eq!(step(&updates), None);
    }

    #[test]
    fn a_new_version_is_put_in_place_only_once_everything_is_saved() {
        let (updates, thread) = InPlaceOfThread::new();
        updates.follow(Look::Latest);
        thread.finds(Look::Latest, Step::Offered);
        assert!(!updates.ends_now(true));
        updates.update();
        updates.update();
        // What it is busy with goes on, whatever is switched meanwhile.
        updates.follow(Look::No);
        assert_eq!(thread.asked(), ["look for the latest", "download"]);

        thread.is_at(Step::Downloaded);
        assert!(!updates.ends_now(false));
        assert!(thread.asked().is_empty());
        assert!(!updates.ends_now(true));
        assert!(!updates.ends_now(true));
        assert_eq!(thread.asked(), ["put in place"]);
        thread.is_at(Step::InPlace);
        assert!(updates.ends_now(true));
    }

    #[test]
    fn one_that_failed_can_be_tried_again() {
        let (updates, thread) = InPlaceOfThread::new();
        updates.follow(Look::Latest);
        thread.finds(Look::Latest, Step::Failed("no room".to_owned()));
        updates.update();
        assert_eq!(step(&updates), Some(Step::Downloading(None)));
    }
}
