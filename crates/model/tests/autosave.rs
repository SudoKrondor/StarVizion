//! Autosave: changes are written by the saver thread, the latest version of each item once, and
//! a failed write is reported and tried again rather than dropped, and so is a failed delete,
//! whose item never loads again (D51).

mod common;

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use common::{StickDot, TempFolder};
use starvizion_model::{Attempt, Autosave, Item, ItemId, LibraryFolder, SaveStatus};

/// Long enough that nothing is written before the test drops the Autosave.
const NEVER: Duration = Duration::from_secs(3600);

/// How long a test waits for the saver thread before failing.
const PATIENCE: Duration = Duration::from_secs(10);

#[test]
fn the_latest_change_is_written_once_and_what_is_unsaved_is_written_when_it_stops() {
    let folder = TempFolder::new();
    let mut stick = StickDot::new();
    let library = LibraryFolder::open(folder.path()).unwrap().folder;
    let autosave = Autosave::start(library, NEVER, |_| {}).unwrap();

    for item in stick.items() {
        autosave.mark_dirty(item);
    }
    stick.synapse.name = "XY Pos".to_owned();
    autosave.mark_dirty(Item::Synapse(stick.synapse.clone()));
    assert_eq!(folder.file_names(), Vec::<String>::new());
    drop(autosave);

    let names = folder.file_names();
    assert_eq!(names.len(), 4, "{names:?}");
    assert!(names.contains(&format!("XY Pos-{}.svsynapse", stick.synapse.id())));
    let reopened = LibraryFolder::open(folder.path()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert_eq!(
        reopened.library.synapse(stick.synapse.id()),
        Some(&stick.synapse)
    );
    assert_eq!(
        reopened.library.vizlet(stick.vizlet.id()),
        Some(&stick.vizlet)
    );
}

#[test]
fn a_failed_write_is_reported_and_tried_again_with_the_next_change() {
    let folder = TempFolder::new();
    let stick = StickDot::new();
    let path = folder.path().join("User Library");
    let library = LibraryFolder::open(&path).unwrap().folder;
    let (statuses, reported) = mpsc::channel();
    let autosave = Autosave::start(library, Duration::ZERO, move |status: &SaveStatus| {
        statuses.send(status.clone()).unwrap();
    })
    .unwrap();
    let wait_for = |wanted: fn(&SaveStatus) -> bool| loop {
        let status = reported.recv_timeout(PATIENCE).unwrap();
        if wanted(&status) {
            return status;
        }
    };

    std::fs::remove_dir(&path).unwrap();
    autosave.mark_dirty(Item::Engram(stick.engram.clone()));
    let SaveStatus::Failed(failures) = wait_for(|s| matches!(s, SaveStatus::Failed(_))) else {
        unreachable!()
    };
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].item, "Orange Bar");
    assert_eq!(autosave.status(), SaveStatus::Failed(failures));

    std::fs::create_dir(&path).unwrap();
    autosave.mark_dirty(Item::NeuroNode(stick.neuronode.clone()));
    wait_for(|s| *s == SaveStatus::Saved);

    let reopened = LibraryFolder::open(&path).unwrap();
    assert!(reopened.library.engram(stick.engram.id()).is_some());
    assert!(reopened.library.neuronode(stick.neuronode.id()).is_some());
}

/// Puts a folder with a file in it where `file` was, so removing `file` fails on every system,
/// as it does for a file another program holds open. Returns what `file` held.
fn lock(file: &Path) -> String {
    let contents = std::fs::read_to_string(file).unwrap();
    std::fs::remove_file(file).unwrap();
    std::fs::create_dir(file).unwrap();
    std::fs::write(file.join("held"), "").unwrap();
    contents
}

fn unlock(file: &Path) {
    std::fs::remove_dir_all(file).unwrap();
}

/// The saved Stick Dot, the folder opened on it, and its Vizlet's file.
fn saved_stick_dot(folder: &TempFolder) -> (StickDot, LibraryFolder, PathBuf) {
    let stick = StickDot::new();
    let mut library = LibraryFolder::open(folder.path()).unwrap().folder;
    for item in stick.items() {
        library.save(&item).unwrap();
    }
    let file = folder
        .path()
        .join(format!("Stick-{}.svvizlet", stick.vizlet.id()));
    assert!(file.is_file());
    (stick, library, file)
}

/// Starts saving into `library` with no delay, every status it reports sent to the receiver.
fn start_reporting(library: LibraryFolder) -> (Autosave, mpsc::Receiver<SaveStatus>) {
    let (statuses, reported) = mpsc::channel();
    let autosave = Autosave::start(library, Duration::ZERO, move |status: &SaveStatus| {
        statuses.send(status.clone()).unwrap();
    })
    .unwrap();
    (autosave, reported)
}

fn wait_for(reported: &mpsc::Receiver<SaveStatus>, wanted: fn(&SaveStatus) -> bool) -> SaveStatus {
    loop {
        let status = reported.recv_timeout(PATIENCE).unwrap();
        if wanted(&status) {
            return status;
        }
    }
}

#[test]
fn a_failed_delete_is_shown_through_later_saves_and_restarts_until_it_is_done() {
    let folder = TempFolder::new();
    let (mut stick, library, file) = saved_stick_dot(&folder);
    let pending = folder.path().join("pending-deletes.json");
    lock(&file);

    let (autosave, reported) = start_reporting(library);
    autosave.delete(ItemId::Vizlet(stick.vizlet.id()));
    let SaveStatus::Failed(failures) = wait_for(&reported, |s| matches!(s, SaveStatus::Failed(_)))
    else {
        unreachable!()
    };
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(failures[0].attempt, Attempt::Delete);
    assert_eq!(failures[0].file, file);
    assert!(pending.is_file(), "the delete still owed is listed");

    stick.engram.name = "Renamed Bar".to_owned();
    autosave.mark_dirty(Item::Engram(stick.engram.clone()));
    drop(autosave);
    let renamed = format!("Renamed Bar-{}.svengram", stick.engram.id());
    assert!(folder.file_names().contains(&renamed), "the save was done");
    let after: Vec<SaveStatus> = reported.try_iter().collect();
    assert!(
        !after.contains(&SaveStatus::Saved),
        "a later save does not hide the delete still owed: {after:?}"
    );

    let reopened = LibraryFolder::open(folder.path()).unwrap();
    assert!(reopened.library.vizlet(stick.vizlet.id()).is_none());
    let (autosave, reported) = start_reporting(reopened.folder);
    wait_for(&reported, |s| matches!(s, SaveStatus::Failed(_)));

    unlock(&file);
    autosave.mark_dirty(Item::NeuroNode(stick.neuronode.clone()));
    wait_for(&reported, |s| *s == SaveStatus::Saved);
    drop(autosave);
    assert!(!file.exists());
    assert!(!pending.exists(), "nothing is owed, so there is no list");
}

#[test]
fn a_deleted_vizlet_whose_file_stayed_never_loads_and_its_file_goes_at_the_next_start() {
    let folder = TempFolder::new();
    let (stick, mut library, file) = saved_stick_dot(&folder);
    let contents = lock(&file);
    let owed = library.delete(ItemId::Vizlet(stick.vizlet.id()));
    assert_eq!(owed.len(), 1, "{owed:?}");
    drop(library);
    unlock(&file);
    std::fs::write(&file, contents).unwrap();

    let reopened = LibraryFolder::open(folder.path()).unwrap();
    assert!(reopened.library.vizlet(stick.vizlet.id()).is_none());
    assert!(reopened.library.synapse(stick.synapse.id()).is_some());
    assert!(file.is_file(), "opening only leaves it out");

    drop(Autosave::start(reopened.folder, NEVER, |_| {}).unwrap());
    assert!(!file.exists(), "the saver removes it when it starts");
    let again = LibraryFolder::open(folder.path()).unwrap();
    assert!(again.problems.is_empty(), "{:?}", again.problems);
    assert!(again.library.vizlet(stick.vizlet.id()).is_none());
}

#[test]
fn a_deleted_item_is_never_written_again() {
    let folder = TempFolder::new();
    let (stick, mut library, file) = saved_stick_dot(&folder);
    assert!(library.delete(ItemId::Vizlet(stick.vizlet.id())).is_empty());

    library.save(&Item::Vizlet(stick.vizlet.clone())).unwrap();

    assert!(!file.exists());
}
