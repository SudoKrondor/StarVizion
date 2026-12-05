//! Autosave: changes are written by the saver thread, the latest version of each item once, and
//! a failed write is reported and tried again rather than dropped.

mod common;

use std::sync::mpsc;
use std::time::Duration;

use common::{StickDot, TempFolder};
use starvizion_model::{Autosave, Item, LibraryFolder, SaveStatus};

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
    assert!(names.contains(&format!("XY Pos-{}.synapse.json", stick.synapse.id())));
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
