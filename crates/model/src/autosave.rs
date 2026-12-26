//! Saving as things change, with no Save button (D24): each change is handed to a thread of its
//! own, which writes everything changed a short delay after the first unsaved change. That thread
//! owns the database, so it also reads the Vizlets that are opened or switched on later. The
//! caller's thread never waits on a disk.
//!
//! What could not be saved is kept and tried again until it is.

use std::io;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::database::Changes;
use crate::{Database, DatabaseError, DeviceNaming, ReadVizlet, VizletId, WholeVizlet};

/// The thread that owns the database. Dropping it writes whatever is still unsaved, then stops
/// the thread.
pub struct Autosave {
    messages: Sender<Message>,
    loaded: Receiver<Loaded>,
    pictures: Receiver<LoadedPicture>,
    /// Written by the thread, read by whoever shows it.
    status: Arc<Mutex<SaveStatus>>,
    saver: Option<JoinHandle<()>>,
}

/// Where saving stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveStatus {
    Saved,
    /// Changes are waiting for the delay to pass.
    Saving,
    /// Why each thing could not be saved at the last attempt. They are tried again until they
    /// are.
    Failed(Vec<String>),
}

/// The answer to [`Autosave::load`].
#[derive(Debug)]
pub struct Loaded {
    pub id: VizletId,
    pub vizlet: Result<ReadVizlet, DatabaseError>,
}

/// The answer to [`Autosave::load_picture`].
#[derive(Debug)]
pub struct LoadedPicture {
    pub id: VizletId,
    /// A PNG; `None` if the Vizlet has no picture.
    pub png: Result<Option<Vec<u8>>, DatabaseError>,
}

/// When things are written.
#[derive(Debug, Clone, Copy)]
pub struct Delays {
    /// How long after the first unsaved change.
    pub save: Duration,
    /// How long after a failed save it is tried again.
    pub retry: Duration,
}

enum Message {
    Changed(Box<WholeVizlet>),
    Deleted(VizletId),
    Shown(Vec<VizletId>),
    Names(Vec<DeviceNaming>),
    Picture(VizletId, Vec<u8>),
    Load(VizletId),
    LoadPicture(VizletId),
    Stop,
}

/// The thread's own state.
struct Saver<R> {
    database: Database,
    delays: Delays,
    /// What is not saved yet, the latest of each.
    pending: Changes,
    /// When `pending` is to be written.
    due: Option<Instant>,
    loaded: Sender<Loaded>,
    pictures: Sender<LoadedPicture>,
    status: Arc<Mutex<SaveStatus>>,
    report: R,
}

impl Autosave {
    /// Starts the thread. `report` is called on it whenever the status changes and whenever a
    /// Vizlet or a picture was loaded, for example to log a failure and ask for a repaint.
    ///
    /// # Errors
    ///
    /// If the operating system cannot start a thread.
    pub fn start(
        database: Database,
        delays: Delays,
        report: impl Fn(&SaveStatus) + Send + 'static,
    ) -> io::Result<Autosave> {
        let (messages, received) = mpsc::channel();
        let (loaded, answers) = mpsc::channel();
        let (pictures, loaded_pictures) = mpsc::channel();
        let status = Arc::new(Mutex::new(SaveStatus::Saved));
        let saver = Saver {
            database,
            delays,
            pending: Changes::default(),
            due: None,
            loaded,
            pictures,
            status: Arc::clone(&status),
            report,
        };
        let handle = thread::Builder::new()
            .name("autosave".to_owned())
            .spawn(move || saver.run(&received))?;
        Ok(Autosave {
            messages,
            loaded: answers,
            pictures: loaded_pictures,
            status,
            saver: Some(handle),
        })
    }

    /// Hands over a Vizlet as it is now, to be written after the delay. One deleted before is
    /// there again. Never blocks.
    pub fn vizlet_changed(&self, vizlet: WholeVizlet) {
        self.send(Message::Changed(Box::new(vizlet)));
    }

    /// Deletes a Vizlet for good, with everything in it, and drops any change to it still
    /// waiting. Never blocks.
    pub fn delete(&self, id: VizletId) {
        self.send(Message::Deleted(id));
    }

    /// Hands over which Vizlets are on now. Never blocks.
    pub fn shown_changed(&self, shown: Vec<VizletId>) {
        self.send(Message::Shown(shown));
    }

    /// Hands over all the names of devices and Signals as they are now. Never blocks.
    pub fn names_changed(&self, names: Vec<DeviceNaming>) {
        self.send(Message::Names(names));
    }

    /// Asks for a Vizlet to be read. Never blocks; the answer comes in [`Autosave::loaded`], with
    /// every change handed over before this in it, saved or not.
    pub fn load(&self, id: VizletId) {
        self.send(Message::Load(id));
    }

    /// The Vizlets read since the last call.
    pub fn loaded(&self) -> impl Iterator<Item = Loaded> + '_ {
        self.loaded.try_iter()
    }

    /// Hands over the picture on a Vizlet's card, a PNG. Never blocks.
    pub fn picture_changed(&self, id: VizletId, png: Vec<u8>) {
        self.send(Message::Picture(id, png));
    }

    /// Asks for the picture on a Vizlet's card. Never blocks; the answer comes in
    /// [`Autosave::pictures`], the latest one handed over before this, saved or not.
    pub fn load_picture(&self, id: VizletId) {
        self.send(Message::LoadPicture(id));
    }

    /// The pictures read since the last call.
    pub fn pictures(&self) -> impl Iterator<Item = LoadedPicture> + '_ {
        self.pictures.try_iter()
    }

    pub fn status(&self) -> SaveStatus {
        self.status
            .lock()
            .expect("the saver thread never panics while holding the status")
            .clone()
    }

    fn send(&self, message: Message) {
        self.messages
            .send(message)
            .expect("the saver thread runs until the Autosave is dropped");
    }
}

impl Drop for Autosave {
    fn drop(&mut self) {
        // WHY: sending fails only if the saver thread has already ended, and then there is
        // nothing left to stop.
        let _ = self.messages.send(Message::Stop);
        if let Some(saver) = self.saver.take() {
            // WHY: an error here means the saver thread panicked; the panic has already been
            // printed, and there is no one left to report it to while shutting down.
            let _ = saver.join();
        }
    }
}

impl<R: Fn(&SaveStatus)> Saver<R> {
    fn run(mut self, messages: &Receiver<Message>) {
        loop {
            // WHY: checked first, so a steady stream of changes never puts a save off.
            if self.due.is_some_and(|due| due <= Instant::now()) {
                self.save();
            }
            let message = match self.due {
                None => messages.recv().map_err(|_| RecvTimeoutError::Disconnected),
                Some(due) => messages.recv_timeout(due.saturating_duration_since(Instant::now())),
            };
            match message {
                Ok(Message::Load(id)) => self.load(id),
                Ok(Message::LoadPicture(id)) => self.load_picture(id),
                Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => {
                    if !self.pending.is_empty() {
                        self.save();
                    }
                    return;
                }
                // WHY: due now; saved at the top of the loop.
                Err(RecvTimeoutError::Timeout) => {}
                Ok(change) => self.keep(change),
            }
        }
    }

    /// Keeps a change until it is saved.
    fn keep(&mut self, change: Message) {
        match change {
            Message::Changed(vizlet) => {
                // WHY: a deleted Vizlet that comes back (Undo) must not go with a delete still
                // waiting, or tried again after it failed.
                self.pending.deleted.remove(&vizlet.vizlet.id());
                self.pending.vizlets.insert(vizlet.vizlet.id(), *vizlet);
            }
            Message::Deleted(id) => {
                self.pending.vizlets.remove(&id);
                self.pending.pictures.remove(&id);
                self.pending.deleted.insert(id);
            }
            Message::Shown(shown) => self.pending.shown = Some(shown),
            Message::Names(names) => self.pending.names = Some(names),
            Message::Picture(id, png) => {
                self.pending.pictures.insert(id, png);
            }
            Message::Load(_) | Message::LoadPicture(_) | Message::Stop => return,
        }
        let soon = Instant::now() + self.delays.save;
        self.due = Some(self.due.map_or(soon, |due| due.min(soon)));
        // WHY: a failure stays on show until a save succeeds.
        if self.status() == SaveStatus::Saved {
            self.set_status(SaveStatus::Saving);
        }
    }

    fn save(&mut self) {
        let failures = self.database.save(&mut self.pending);
        if failures.is_empty() {
            self.due = None;
            self.set_status(SaveStatus::Saved);
        } else {
            self.due = Some(Instant::now() + self.delays.retry);
            self.set_status(SaveStatus::Failed(failures));
        }
    }

    fn load(&mut self, id: VizletId) {
        let vizlet = match self.pending.vizlets.get(&id) {
            // WHY: newer than what the database has, which it may not even get for a while.
            Some(unsaved) => Ok(ReadVizlet {
                vizlet: unsaved.clone(),
                problems: Vec::new(),
            }),
            None => self.database.read_vizlet(id),
        };
        // WHY: sending fails only when the Autosave is being dropped, and then no one asks.
        let _ = self.loaded.send(Loaded { id, vizlet });
        (self.report)(&self.status());
    }

    fn load_picture(&mut self, id: VizletId) {
        let png = match self.pending.pictures.get(&id) {
            Some(unsaved) => Ok(Some(unsaved.clone())),
            None => self.database.picture(id),
        };
        // WHY: sending fails only when the Autosave is being dropped, and then no one asks.
        let _ = self.pictures.send(LoadedPicture { id, png });
        (self.report)(&self.status());
    }

    fn status(&self) -> SaveStatus {
        self.status
            .lock()
            .expect("the saver thread never panics while holding the status")
            .clone()
    }

    /// Sets the status and reports it if it changed. The lock is not held while reporting.
    fn set_status(&self, status: SaveStatus) {
        {
            let mut current = self
                .status
                .lock()
                .expect("the saver thread never panics while holding the status");
            if *current == status {
                return;
            }
            *current = status.clone();
        }
        (self.report)(&status);
    }
}
