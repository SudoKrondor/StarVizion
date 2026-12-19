//! Saving as things change, with no Save button (D24): each change is handed to a saver thread,
//! which writes everything changed a short delay after the first unsaved change. Files are never
//! written on the caller's thread, so the render thread never waits on a disk.
//!
//! A delete that could not be done is tried again with every save and when the thread starts,
//! and reported until it is done (D51).

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::{DeleteProblem, FileError, Item, ItemId, LibraryFolder};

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
    /// These items could not be written, or these files of deleted items could not be removed,
    /// at the last attempt. They are tried again with the next change, a delete also at the next
    /// start, and stay here until they are done.
    Failed(Vec<SaveFailure>),
}

/// One item that could not be written, or one deleted item's file that could not be removed, and
/// why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveFailure {
    pub attempt: Attempt,
    /// The item's name; for a delete, its file's name.
    pub item: String,
    pub file: PathBuf,
    pub reason: String,
}

/// What a [`SaveFailure`] was trying to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attempt {
    Save,
    Delete,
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
    /// The items that could not be written at the last save.
    save_failures: Vec<SaveFailure>,
    /// The deletes still owed, as of the last delete or retry.
    delete_failures: Vec<SaveFailure>,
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
            save_failures: Vec::new(),
            delete_failures: Vec::new(),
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

    /// Deletes the item for good, on the saver thread, and drops any change to it still waiting.
    /// Never blocks. A file that cannot be removed is reported as a failure until it is, and the
    /// item never loads again (D51).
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
        // WHY: deletes owed from an earlier run are tried at once, and shown until they are done.
        self.retry_deletes();
        self.show_failures();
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
                    let problems = self.folder.delete(id);
                    self.delete_failures = problems.iter().map(SaveFailure::of_delete).collect();
                    self.show_failures();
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

    /// Writes every pending item, the ones that fail staying pending, and tries the deletes still
    /// owed again.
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
        self.save_failures = failures;
        self.retry_deletes();
        self.show_failures();
    }

    fn retry_deletes(&mut self) {
        let problems = self.folder.retry_deletes();
        self.delete_failures = problems.iter().map(SaveFailure::of_delete).collect();
    }

    /// Shows the failures of the last save and the deletes still owed; when there are none,
    /// whether changes are still waiting.
    fn show_failures(&self) {
        let failures: Vec<SaveFailure> = self
            .save_failures
            .iter()
            .chain(&self.delete_failures)
            .cloned()
            .collect();
        let status = if !failures.is_empty() {
            SaveStatus::Failed(failures)
        } else if self.pending.is_empty() {
            SaveStatus::Saved
        } else {
            SaveStatus::Saving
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
            attempt: Attempt::Save,
            item: item.name().to_owned(),
            file: error.path.clone(),
            reason: error.kind.to_string(),
        }
    }

    fn of_delete(problem: &DeleteProblem) -> SaveFailure {
        let (attempt, item, error) = match problem {
            DeleteProblem::FileKept(error) => {
                let file = error.path.file_name().unwrap_or_default();
                (Attempt::Delete, file.to_string_lossy().into_owned(), error)
            }
            DeleteProblem::ListNotWritten(error) => (
                Attempt::Save,
                "the list of files still to delete".to_owned(),
                error,
            ),
        };
        SaveFailure {
            attempt,
            item,
            file: error.path.clone(),
            reason: error.kind.to_string(),
        }
    }
}

impl std::fmt::Display for SaveFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.attempt {
            Attempt::Save => write!(
                f,
                "could not save \"{}\" to {}: {}",
                self.item,
                self.file.display(),
                self.reason
            ),
            Attempt::Delete => write!(
                f,
                "could not delete {}, the file of a deleted item: {}; it is tried again until it \
                 is gone",
                self.file.display(),
                self.reason
            ),
        }
    }
}
