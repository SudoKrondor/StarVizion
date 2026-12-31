//! Autosave: changes are written by a thread of its own, the latest version of each once; what
//! fails is reported and tried again rather than dropped; and a Vizlet read back has every
//! change in it, saved or not.

mod common;

use std::sync::mpsc;
use std::time::Duration;

use common::{StickDot, TempFolder};
use rusqlite::Connection;
use starvizion_model::{
    Autosave, Database, Delays, HoloFrame, Kinesis, Part, SaveStatus, Saved, SwitchedOn, TurnedOnBy,
};

/// Long enough that nothing is written before the test drops the Autosave.
const NEVER: Delays = Delays {
    save: Duration::from_secs(3600),
    retry: Duration::from_secs(3600),
};

const SOON: Delays = Delays {
    save: Duration::from_millis(1),
    retry: Duration::from_millis(20),
};

/// How long a test waits for the thread before failing.
const PATIENCE: Duration = Duration::from_secs(10);

#[test]
fn the_latest_change_is_written_when_it_stops_and_nothing_before_its_time() {
    let folder = TempFolder::new();
    let mut stick = StickDot::new();
    let id = stick.vizlet.id();
    let database = Database::open(&folder.database()).unwrap();
    let autosave = Autosave::start(database, NEVER, |_| {}).unwrap();

    autosave.vizlet_changed(stick.whole());
    stick.synapse.name = "XY Pos".to_owned();
    autosave.vizlet_changed(stick.whole());
    let mut on = SwitchedOn::default();
    on.turn_on(id, TurnedOnBy::User);
    autosave.switched_on_changed(on.clone());
    let other = Database::open(&folder.database()).unwrap();
    assert!(other.summaries().unwrap().is_empty());
    drop(autosave);

    let mut reopened = Database::open(&folder.database()).unwrap();
    assert_eq!(reopened.read_vizlet(id).unwrap().vizlet, stick.whole());
    assert_eq!(reopened.switched_on().unwrap(), on);
}

#[test]
fn a_vizlet_read_back_has_the_changes_that_are_not_saved_yet() {
    let folder = TempFolder::new();
    let stick = StickDot::new();
    let database = Database::open(&folder.database()).unwrap();
    let (asked, answered) = mpsc::channel();
    let report = move |_: &SaveStatus| asked.send(()).unwrap_or_default();
    let autosave = Autosave::start(database, NEVER, report).unwrap();

    autosave.vizlet_changed(stick.whole());
    autosave.load(stick.vizlet.id());

    let loaded = loop {
        answered.recv_timeout(PATIENCE).unwrap();
        if let Some(loaded) = autosave.loaded().next() {
            break loaded;
        }
    };
    assert_eq!(loaded.id, stick.vizlet.id());
    assert_eq!(loaded.vizlet.unwrap().vizlet, stick.whole());
}

#[test]
fn a_deleted_vizlet_handed_over_again_is_saved_also_when_its_delete_had_failed() {
    let folder = TempFolder::new();
    let stick = StickDot::new();
    let id = stick.vizlet.id();
    let database = Database::open(&folder.database()).unwrap();
    let autosave = Autosave::start(database, NEVER, |_| {}).unwrap();
    autosave.vizlet_changed(stick.whole());
    autosave.picture_changed(id, vec![7]);
    drop(autosave);
    let other = Connection::open(folder.database()).unwrap();
    other
        .execute_batch(
            "CREATE TRIGGER refuse BEFORE DELETE ON items \
             BEGIN SELECT RAISE(ABORT, 'refused by the test'); END",
        )
        .unwrap();
    let database = Database::open(&folder.database()).unwrap();
    let (reported, statuses) = mpsc::channel();
    let report = move |status: &SaveStatus| reported.send(status.clone()).unwrap_or_default();
    let autosave = Autosave::start(database, SOON, report).unwrap();
    autosave.delete(id);
    while !matches!(
        statuses.recv_timeout(PATIENCE).unwrap(),
        SaveStatus::Failed(_)
    ) {}

    autosave.vizlet_changed(stick.whole());
    other.execute_batch("DROP TRIGGER refuse").unwrap();
    drop(autosave);

    let mut reopened = Database::open(&folder.database()).unwrap();
    assert_eq!(reopened.read_vizlet(id).unwrap().vizlet, stick.whole());
    assert_eq!(reopened.picture(id).unwrap(), Some(vec![7]));
}

#[test]
fn a_failed_save_is_reported_and_tried_again_until_it_is_done() {
    let folder = TempFolder::new();
    let stick = StickDot::new();
    let id = stick.vizlet.id();
    let database = Database::open(&folder.database()).unwrap();
    let other = Connection::open(folder.database()).unwrap();
    other
        .execute_batch(
            "CREATE TRIGGER refuse BEFORE INSERT ON items \
             BEGIN SELECT RAISE(ABORT, 'refused by the test'); END",
        )
        .unwrap();
    let (reported, statuses) = mpsc::channel();
    let report = move |status: &SaveStatus| reported.send(status.clone()).unwrap_or_default();
    let autosave = Autosave::start(database, SOON, report).unwrap();
    let wait_for = |wanted: fn(&SaveStatus) -> bool| loop {
        let status = statuses.recv_timeout(PATIENCE).unwrap();
        if wanted(&status) {
            break status;
        }
    };

    autosave.vizlet_changed(stick.whole());

    let failed = wait_for(|status| matches!(status, SaveStatus::Failed(_)));
    assert!(format!("{failed:?}").contains("refused by the test"));

    other.execute_batch("DROP TRIGGER refuse").unwrap();
    wait_for(|status| *status == SaveStatus::Saved);
    drop(autosave);
    let mut reopened = Database::open(&folder.database()).unwrap();
    assert_eq!(reopened.read_vizlet(id).unwrap().vizlet, stick.whole());
}

#[test]
fn one_vizlet_the_database_refuses_does_not_keep_another_from_being_saved() {
    let folder = TempFolder::new();
    let good = StickDot::new();
    let mut bad = StickDot::new();
    bad.vizlet.name = "Bad".to_owned();
    // WHY: SQLite stores a number that is not one as NULL, which the column refuses.
    bad.vizlet.window.position.x = f32::NAN;
    let database = Database::open(&folder.database()).unwrap();
    let autosave = Autosave::start(database, NEVER, |_| {}).unwrap();

    autosave.vizlet_changed(bad.whole());
    autosave.vizlet_changed(good.whole());
    drop(autosave);

    let mut reopened = Database::open(&folder.database()).unwrap();
    let names: Vec<String> = reopened
        .summaries()
        .unwrap()
        .into_iter()
        .map(|vizlet| vizlet.name)
        .collect();
    assert_eq!(names, ["Stick"]);
    let read = reopened.read_vizlet(good.vizlet.id()).unwrap();
    assert_eq!(read.vizlet, good.whole());
}

#[test]
fn a_holoframe_saved_without_a_vizlet_that_was_refused_gets_it_once_that_is_saved() {
    let folder = TempFolder::new();
    let stick = StickDot::new();
    let id = stick.vizlet.id();
    let database = Database::open(&folder.database()).unwrap();
    let other = Connection::open(folder.database()).unwrap();
    other
        .execute_batch(
            "CREATE TRIGGER refuse BEFORE INSERT ON items WHEN NEW.kind = 'vizlet' \
             BEGIN SELECT RAISE(ABORT, 'refused by the test'); END",
        )
        .unwrap();
    let (reported, statuses) = mpsc::channel();
    let report = move |status: &SaveStatus| reported.send(status.clone()).unwrap_or_default();
    let autosave = Autosave::start(database, SOON, report).unwrap();
    let mut racing = HoloFrame::new("Racing");
    racing.put_in(id);

    autosave.vizlet_changed(stick.whole());
    autosave.holoframe_changed(racing.clone());
    while !matches!(
        statuses.recv_timeout(PATIENCE).unwrap(),
        SaveStatus::Failed(_)
    ) {}
    other.execute_batch("DROP TRIGGER refuse").unwrap();
    drop(autosave);

    let reopened = Database::open(&folder.database()).unwrap();
    assert_eq!(reopened.holoframes().unwrap(), [racing]);
}

#[test]
fn a_picture_read_back_is_the_latest_one_saved_or_not() {
    let folder = TempFolder::new();
    let stick = StickDot::new();
    let id = stick.vizlet.id();
    let database = Database::open(&folder.database()).unwrap();
    let (asked, answered) = mpsc::channel();
    let report = move |_: &SaveStatus| asked.send(()).unwrap_or_default();
    let autosave = Autosave::start(database, NEVER, report).unwrap();
    let load = || {
        autosave.load_picture(id);
        loop {
            answered.recv_timeout(PATIENCE).unwrap();
            if let Some(loaded) = autosave.pictures().next() {
                break loaded.png.unwrap();
            }
        }
    };

    assert_eq!(load(), None);
    autosave.vizlet_changed(stick.whole());
    autosave.picture_changed(id, vec![7]);
    assert_eq!(load(), Some(vec![7]));
}

#[test]
fn a_saved_thing_is_read_as_it_was_handed_over_saved_or_not_and_can_come_back() {
    let folder = TempFolder::new();
    let database = Database::open(&folder.database()).unwrap();
    let (asked, answered) = mpsc::channel();
    let report = move |_: &SaveStatus| asked.send(()).unwrap_or_default();
    let autosave = Autosave::start(database, NEVER, report).unwrap();
    let load = |id| {
        autosave.load_saved(id);
        loop {
            answered.recv_timeout(PATIENCE).unwrap();
            if let Some(loaded) = autosave.loaded_saved().next() {
                break loaded.saved.map(|read| read.saved);
            }
        }
    };
    let swing = Saved::Part(Box::new(Part::Kinesis(Kinesis::new("Swing"))));

    assert!(load(swing.id()).is_err());
    autosave.saved_changed(swing.clone());
    assert_eq!(load(swing.id()).unwrap(), swing);
    autosave.delete(swing.id());
    assert!(load(swing.id()).is_err());
    autosave.saved_changed(swing.clone());
    drop(autosave);

    let mut reopened = Database::open(&folder.database()).unwrap();
    assert_eq!(reopened.read_saved(swing.id()).unwrap().saved, swing);
}
