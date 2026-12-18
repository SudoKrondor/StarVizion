//! Saving as things change, with no Save button (D24): each change is handed to a saver thread,
//! which writes everything changed a short delay after the first unsaved change. Files are never
//! written on the caller's thread, so the render thread never waits on a disk.

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::{FileError, Item, ItemId, LibraryFolder};

/// The saver thread, owning the User Library folder. Dropping it writes whatever is still
/// unsaved, then stops the thread.
pub struct Autosave {
    messages: Sender<Message>,
    /// Written by the saver thread, read by whoever shows it.
    status: Arc<Mutex<SaveStatus>>,
    saver: Option<JoinHandle<()>>,
}

/// Where saving stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveStatus {
    Saved,
    /// Changes are waiting for the delay to pass.
    Saving,
    /// These items could not be written at the last attempt. They stay unsaved and are tried
    /// again with the next change.
    Failed(Vec<SaveFailure>),
}

/// One item that could not be written, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveFailure {
    pub item: String,
    pub file: PathBuf,
    pub reason: String,
}

enum Message {
    Changed(Box<Item>),
    Deleted(ItemId),
    Stop,
}

/// The saver thread's own state.
struct Saver<R> {
    folder: LibraryFolder,
    delay: Duration,
    /// The latest version of each changed item.
    pending: HashMap<ItemId, Item>,
    status: Arc<Mutex<SaveStatus>>,
    report: R,
}

impl Autosave {
    /// Starts the saver thread. `report` is called on that thread whenever the status changes,
    /// for example to log a failure and ask for a repaint.
    ///
    /// # Errors
    ///
    /// If the operating system cannot start a thread.
    pub fn start(
        folder: LibraryFolder,
        delay: Duration,
        report: impl Fn(&SaveStatus) + Send + 'static,
    ) -> io::Result<Autosave> {
        let (messages, received) = mpsc::channel();
        let status = Arc::new(Mutex::new(SaveStatus::Saved));
        let saver = Saver {
            folder,
            delay,
            pending: HashMap::new(),
            status: Arc::clone(&status),
            report,
        };
        let handle = thread::Builder::new()
            .name("autosave".to_owned())
            .spawn(move || saver.run(&received))?;
        Ok(Autosave {
            messages,
            status,
            saver: Some(handle),
        })
    }

    /// Hands over the item as it is now, to be written after the delay. Never blocks.
    pub fn mark_dirty(&self, item: Item) {
        self.messages
            .send(Message::Changed(Box::new(item)))
            .expect("the saver thread runs until the Autosave is dropped");
    }

    /// Deletes the item's file, on the saver thread, and drops any change to it still waiting.
    /// Never blocks. A file that cannot be deleted is reported as a failure.
    pub fn delete(&self, id: ItemId) {
        self.messages
            .send(Message::Deleted(id))
            .expect("the saver thread runs until the Autosave is dropped");
    }

    pub fn status(&self) -> SaveStatus {
        self.status
            .lock()
            .expect("the saver thread never panics while holding the status")
            .clone()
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
        let mut due: Option<Instant> = None;
        loop {
            let message = match due {
                None => messages.recv().map_err(|_| RecvTimeoutError::Disconnected),
                Some(due) => messages.recv_timeout(due.saturating_duration_since(Instant::now())),
            };
            match message {
                Ok(Message::Changed(item)) => {
                    self.pending.insert(item.id(), *item);
                    due.get_or_insert_with(|| Instant::now() + self.delay);
                    if self.status() == SaveStatus::Saved {
                        self.set_status(SaveStatus::Saving);
                    }
                }
                Ok(Message::Deleted(id)) => {
                    self.pending.remove(&id);
                    if let Err(error) = self.folder.delete(id) {
                        self.set_status(SaveStatus::Failed(vec![SaveFailure {
                            item: "a deleted item".to_owned(),
                            file: error.path.clone(),
                            reason: error.kind.to_string(),
                        }]));
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    self.save_pending();
                    due = None;
                }
                Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => {
                    self.save_pending();
                    return;
                }
            }
        }
    }

    /// Writes every pending item; the ones that fail stay pending.
    fn save_pending(&mut self) {
        let mut failures = Vec::new();
        let folder = &mut self.folder;
        self.pending.retain(|_, item| match folder.save(item) {
            Ok(()) => false,
            Err(error) => {
                failures.push(SaveFailure::new(item, &error));
                true
            }
        });
        let status = if failures.is_empty() {
            SaveStatus::Saved
        } else {
            SaveStatus::Failed(failures)
        };
        self.set_status(status);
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

impl SaveFailure {
    fn new(item: &Item, error: &FileError) -> SaveFailure {
        SaveFailure {
            item: item.name().to_owned(),
            file: error.path.clone(),
            reason: error.kind.to_string(),
        }
    }
}

impl std::fmt::Display for SaveFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "could not save \"{}\" to {}: {}",
            self.item,
            self.file.display(),
            self.reason
        )
    }
}
