//! Making backups (D78): one by itself on the first start of a day, and the user's own from Settings. They are made on a
//! thread of its own, so neither the main window nor a Vizlet waits, and saving goes on meanwhile.
//!
//! The same thread opens a backup, says what is in it, and reads what is to be put back. The app then puts it where
//! it goes ([`BackupMaker::taken`]) and says so ([`BackupMaker::put_back`]).

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use eframe::egui;
use jiff::ZonedDateTime;
use jiff::civil::DateTime;
use starvizion_model::{
    ArchiveError, Backup, BackupContents, BackupKind, Backups, DeviceNaming, HoloFrameId, ItemId,
    MadeBackup, OpenedBackup, ReadyDatabase, TakenHoloFrame, TakenItem, VizletId,
};
use starvizion_sound::Sound;

use crate::folders::Folders;
use crate::runtime::Problem;

/// The thread that makes backups. Dropping it waits for the one being made.
pub struct BackupMaker {
    backups: Backups,
    jobs: Option<Sender<Job>>,
    taken: Receiver<Taken>,
    state: Arc<Mutex<State>>,
    thread: Option<JoinHandle<()>>,
}

/// Whether everything is saved, or why each thing could not be.
type Saved = Receiver<Result<(), Vec<String>>>;

enum Job {
    /// Make today's if there is none yet, and keep this many of StarVizion's own.
    Todays {
        keep: usize,
    },
    /// Make one for the user once everything is saved.
    Own(Saved),
    /// See which there are.
    Look,
    /// Open this one and see what is in it.
    Open(PathBuf),
    Close,
    /// Read this out of the open one.
    Take(Wanted),
    /// Make a backup of now once everything is saved, then get the open one's database ready.
    TakeEverything(Saved),
}

/// One thing in a backup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wanted {
    Vizlet(VizletId),
    /// One of the user's HoloFrames, and these of its Vizlets: the ones the user no longer has.
    HoloFrame(HoloFrameId, Vec<VizletId>),
    /// Something in the User Library.
    Saved(ItemId),
    /// The names of all its devices.
    Names,
}

/// What was read out of a backup, for the app to put where it goes.
pub enum Taken {
    Vizlet(Box<TakenItem>),
    HoloFrame(TakenHoloFrame),
    /// Something in the User Library.
    Saved(Box<TakenItem>),
    Names(Vec<DeviceNaming>),
    /// What there is now is in a backup of its own.
    Everything(ReadyDatabase),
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
    /// The backup the user looks into.
    pub opened: Option<Opened>,
    /// What was put back last, or why something was not.
    pub said: Option<Result<String, String>>,
}

/// A backup the user looks into.
#[derive(Debug, Clone)]
pub struct Opened {
    pub backup: Backup,
    /// `None` until it is read, and if it cannot be.
    pub contents: Option<Arc<BackupContents>>,
    /// It is being read, or something of it put back.
    pub is_busy: bool,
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
        let (to_app, taken) = mpsc::channel();
        let state = Arc::new(Mutex::new(State::default()));
        let repaint = context.clone();
        let mut worker = Worker {
            backups: backups.clone(),
            state: Arc::clone(&state),
            taken: to_app,
            opened: None,
        };
        let thread = thread::Builder::new()
            .name("backups".to_owned())
            .spawn(move || {
                for job in to_do {
                    worker.work(job);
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
            taken,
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

    /// Opens a backup, so the user sees what is in it. Never blocks.
    pub fn open(&self, backup: Backup) {
        let path = backup.path.clone();
        {
            let mut state = lock(&self.state);
            state.said = None;
            state.opened = Some(Opened {
                backup,
                contents: None,
                is_busy: true,
            });
        }
        self.send(Job::Open(path));
    }

    /// The user is done with the backup opened, and has seen what was said. Never blocks.
    pub fn close(&self) {
        let was_open = {
            let mut state = lock(&self.state);
            state.said = None;
            state.opened.take().is_some()
        };
        if was_open {
            self.send(Job::Close);
        }
    }

    /// Reads something out of the backup opened. Never blocks: it comes in [`BackupMaker::taken`].
    pub fn take(&self, wanted: Wanted) {
        self.be_busy();
        self.send(Job::Take(wanted));
    }

    /// Makes a backup of now once `saved` says that everything is saved, then gets the database of the one opened
    /// ready, which comes in [`BackupMaker::taken`]. Never blocks.
    pub fn take_everything(&self, saved: Saved) {
        self.be_busy();
        self.send(Job::TakeEverything(saved));
    }

    /// Nothing else can be asked of the backup opened until the app says how this went.
    fn be_busy(&self) {
        let mut state = lock(&self.state);
        state.said = None;
        if let Some(opened) = &mut state.opened {
            opened.is_busy = true;
        }
    }

    /// What was read out of a backup since the last call.
    pub fn taken(&self) -> Option<Taken> {
        self.taken.try_recv().ok()
    }

    /// The app put one thing back, or could not.
    pub fn put_back(&self, said: Result<String, String>) {
        say(&mut lock(&self.state), said);
    }

    /// The app put everything back, or could not. The backup is closed either way, as its database is gone.
    pub fn put_everything_back(&self, said: Result<String, String>) {
        let mut state = lock(&self.state);
        say(&mut state, said);
        state.opened = None;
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
            state.opened = None;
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

/// Keeps what was put back, or why it was not, to be shown and in the Output Log.
fn say(state: &mut State, said: Result<String, String>) {
    match &said {
        Ok(done) => tracing::info!("{done}"),
        Err(why) => tracing::error!("{why}"),
    }
    state.said = Some(said);
    if let Some(opened) = &mut state.opened {
        opened.is_busy = false;
    }
}

/// The thread's own state.
struct Worker {
    backups: Backups,
    state: Arc<Mutex<State>>,
    taken: Sender<Taken>,
    /// The backup the user looks into.
    opened: Option<OpenedBackup>,
}

impl Worker {
    fn work(&mut self, job: Job) {
        match job {
            Job::Look => {}
            Job::Todays { keep } => {
                let made = self.backups.make_todays(now(), keep);
                // WHY: whether one was made, and why not, is in the state, for all who ask.
                let _ = self.made(made.map_err(|error| error.to_string()));
            }
            Job::Own(saved) => {
                // WHY: as above.
                let _ = self.make_own(&saved);
                lock(&self.state).is_making = false;
            }
            // WHY: what these do changes no backup, so none is looked for again.
            Job::Open(path) => return self.open(path),
            Job::Close => return self.opened = None,
            Job::Take(wanted) => return self.answer(|worker| worker.take(wanted)),
            Job::TakeEverything(saved) => self.answer(|worker| worker.take_everything(&saved)),
        }
        // WHY: not while the state is locked, as the window waits for that.
        match self.backups.list() {
            Ok(list) => lock(&self.state).list = list,
            Err(error) => tracing::error!("the backups could not be listed: {error}"),
        }
    }

    fn make_own(&self, saved: &Saved) -> Result<(), String> {
        let made = when_saved(saved).and_then(|()| {
            let made = self.backups.make(BackupKind::Own, now());
            made.map_err(|error| error.to_string())
        });
        self.made(made)
    }

    /// Takes in whether a backup was made. It is no fault if there was nothing to make one of.
    fn made(&self, made: Result<Option<MadeBackup>, String>) -> Result<(), String> {
        match made {
            // WHY: with today's there already, nothing was made, and what failed since is not mended.
            Ok(None) => {}
            Ok(Some(made)) => {
                say_made(&made);
                lock(&self.state).failed = None;
            }
            Err(why) => {
                tracing::error!("a backup was not made: {why}");
                lock(&self.state).failed = Some(why.clone());
                return Err(why);
            }
        }
        Ok(())
    }

    fn open(&mut self, path: PathBuf) {
        // WHY: before the next one is opened, whose files go where this one's are.
        self.opened = None;
        let opened = self.backups.open(&path, Sound::LARGEST as u64);
        let opened = opened.and_then(|opened| Ok((opened.contents()?, opened)));
        let mut state = lock(&self.state);
        // WHY: closed again meanwhile. The job for that comes next.
        let Some(shown) = state.opened.as_mut().filter(|it| it.backup.path == path) else {
            return;
        };
        match opened {
            Ok((contents, opened)) => {
                for problem in &contents.problems {
                    tracing::error!("in the backup {}: {problem}", path.display());
                }
                shown.contents = Some(Arc::new(contents));
                shown.is_busy = false;
                self.opened = Some(opened);
            }
            Err(error) => say(&mut state, Err(format!("It was not opened: {error}."))),
        }
    }

    /// Hands the app what `take` reads, or says why it could not be read.
    fn answer(&mut self, take: impl FnOnce(&mut Worker) -> Result<Taken, String>) {
        match take(self) {
            // WHY: sending fails only when StarVizion closes, and then no one waits for it.
            Ok(taken) => drop(self.taken.send(taken)),
            Err(why) => {
                let said = Err(format!("Nothing was put back: {why}."));
                say(&mut lock(&self.state), said);
            }
        }
    }

    fn take(&mut self, wanted: Wanted) -> Result<Taken, String> {
        let opened = self.opened.as_mut().ok_or(NOT_OPEN)?;
        let sounds = &self.backups.sounds;
        let taken = match wanted {
            Wanted::Vizlet(id) => {
                let item = opened.take(id, sounds);
                item.map(|item| Taken::Vizlet(Box::new(item)))
            }
            Wanted::HoloFrame(id, vizlets) => {
                let holoframe = opened.take_holoframe(id, &vizlets, sounds);
                holoframe.map(Taken::HoloFrame)
            }
            Wanted::Saved(id) => {
                let item = opened.take(id, sounds);
                item.map(|item| Taken::Saved(Box::new(item)))
            }
            Wanted::Names => {
                let contents = opened.contents();
                contents.map(|contents| Taken::Names(contents.devices))
            }
        };
        taken.map_err(|error| error.to_string())
    }

    fn take_everything(&mut self, saved: &Saved) -> Result<Taken, String> {
        self.make_own(saved)
            .map_err(|why| format!("what there is now could not be backed up first: {why}"))?;
        let opened = self.opened.take().ok_or(NOT_OPEN)?;
        let ready = opened.take_everything(&self.backups.sounds);
        if ready.is_err() {
            // WHY: its database is closed, and the list is where another can be picked.
            lock(&self.state).opened = None;
        }
        ready
            .map(Taken::Everything)
            .map_err(|error: ArchiveError| error.to_string())
    }
}

/// WHY: only a bug of ours could ask this.
const NOT_OPEN: &str = "no backup is open";

/// The time where the user is.
fn now() -> DateTime {
    ZonedDateTime::now().datetime()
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
