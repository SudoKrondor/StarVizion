//! Backups (D78): one a day by StarVizion itself up to a limit, the user's own never removed, each one file with all
//! the user made; and the sound files nothing uses any more.

mod common;

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use common::{StickDot, TempFolder};
use jiff::civil::{DateTime, date};
use starvizion_model::{
    Autosave, BackupKind, Backups, Database, Delays, Engram, Look, Part, Preset, Rgba, Saved,
    SoundFile, Template, WholeVizlet, remove_unused_sounds,
};
use zip::ZipArchive;

const NEVER: Delays = Delays {
    save: Duration::from_secs(3600),
    retry: Duration::from_secs(3600),
};

fn backups(folder: &TempFolder) -> Backups {
    let database = folder.database();
    Backups {
        sounds: database.with_file_name("sounds"),
        folder: database.with_file_name("backups"),
        database,
    }
}

fn save(path: &Path, make: impl FnOnce(&Autosave)) {
    let database = Database::open(path).unwrap();
    make(&Autosave::start(database, NEVER, |_| {}).unwrap());
}

/// A folder whose database has one Vizlet.
fn with_a_vizlet() -> (TempFolder, Backups, WholeVizlet) {
    let folder = TempFolder::new();
    let whole = StickDot::new().whole();
    save(&folder.database(), |autosave| {
        autosave.vizlet_changed(whole.clone());
    });
    let backups = backups(&folder);
    (folder, backups, whole)
}

fn december(day: i8, hour: i8) -> DateTime {
    date(2026, 12, day).at(hour, 5, 9, 0)
}

/// The names of the backups, the newest first.
fn names(backups: &Backups) -> Vec<String> {
    let list = backups.list().unwrap().into_iter();
    let name = |path: PathBuf| path.file_name().unwrap().to_str().unwrap().to_owned();
    list.map(|backup| name(backup.path)).collect()
}

fn audio(file: &str) -> Engram {
    let preset = Preset::named("Audio").unwrap();
    let mut engram = Engram::new(file, preset, Look::solid(Rgba::WHITE));
    engram.set_sound_file(SoundFile::try_from(file.to_owned()).unwrap());
    engram
}

fn save_audio(path: &Path, file: &str) {
    let saved = Saved::Part(Box::new(Part::Engram(audio(file))));
    save(path, |autosave| autosave.saved_changed(saved));
}

fn files(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).unwrap();
    let name = |entry: std::io::Result<fs::DirEntry>| entry.unwrap().file_name();
    let mut names: Vec<String> = entries
        .map(|entry| name(entry).into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_second_start_on_the_same_day_makes_no_second_backup() {
    let (_folder, backups, _) = with_a_vizlet();
    // The user's own does not count.
    backups
        .make(BackupKind::Own, december(29, 0))
        .unwrap()
        .unwrap();

    assert!(backups.make_todays(december(29, 1), 7).unwrap().is_some());
    assert!(backups.make_todays(december(29, 23), 7).unwrap().is_none());
    assert!(backups.make_todays(december(30, 0), 7).unwrap().is_some());

    assert_eq!(
        names(&backups),
        [
            "starvizion-backup-2026-12-30-000509-automatic.svb",
            "starvizion-backup-2026-12-29-010509-automatic.svb",
            "starvizion-backup-2026-12-29-000509.svb",
        ]
    );
    let list = backups.list().unwrap();
    assert_eq!(list[1].made, Some(december(29, 1)));
    assert_eq!(
        [list[1].kind, list[2].kind],
        [BackupKind::Automatic, BackupKind::Own]
    );
    let size = fs::metadata(&list[0].path).unwrap().len();
    assert_eq!(list[0].size, size);
}

#[test]
fn at_the_limit_only_the_oldest_automatic_one_goes() {
    let (_folder, backups, _) = with_a_vizlet();
    let own = backups.make(BackupKind::Own, december(1, 0)).unwrap();
    // One the user gave another name is the user's.
    let first = backups.make_todays(december(2, 0), 2).unwrap().unwrap();
    fs::rename(first.path, backups.folder.join("Before the race.svb")).unwrap();
    fs::write(backups.folder.join("notes.txt"), "not a backup").unwrap();
    for day in 3..=5 {
        backups.make_todays(december(day, 0), 2).unwrap().unwrap();
    }

    let kept = [
        "starvizion-backup-2026-12-05-000509-automatic.svb",
        "starvizion-backup-2026-12-04-000509-automatic.svb",
        "starvizion-backup-2026-12-01-000509.svb",
        "Before the race.svb",
    ];
    assert_eq!(names(&backups), kept);
    assert!(own.unwrap().path.exists());

    // One that cannot be made removes none.
    fs::write(&backups.database, "not a database").unwrap();
    assert!(backups.make_todays(december(6, 0), 1).is_err());
    assert_eq!(names(&backups), kept);
    assert_eq!(files(&backups.folder).len(), 5, "nothing half made");
}

#[test]
fn a_backup_has_all_the_user_made_and_the_sounds_used_but_no_templates() {
    let (folder, backups, whole) = with_a_vizlet();
    save_audio(&folder.database(), "horn.wav");
    save_audio(&folder.database(), "gone.wav");
    fs::create_dir(&backups.sounds).unwrap();
    fs::write(backups.sounds.join("horn.wav"), [7; 5000]).unwrap();
    fs::write(backups.sounds.join("unused.wav"), "unused").unwrap();
    let mut database = Database::open(&folder.database()).unwrap();
    let template = Template {
        saved: Saved::Vizlet(Box::new(whole.copy("A template"))),
        description: String::new(),
    };
    database.replace_templates(3, &[template]).unwrap();

    let made = backups.make(BackupKind::Own, december(29, 1)).unwrap();

    let made = made.unwrap();
    assert_eq!(made.missing_sounds, ["gone.wav"]);
    assert_eq!(database.templates().unwrap().len(), 1, "still there");
    let mut zip = ZipArchive::new(File::open(&made.path).unwrap()).unwrap();
    let mut inside: Vec<String> = zip
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect();
    inside.sort();
    assert_eq!(inside, ["about.json", "sounds/horn.wav", "starvizion.db"]);
    let mut read = |name: &str| {
        let mut bytes = Vec::new();
        let mut file = zip.by_name(name).unwrap();
        assert!(file.compressed_size() < file.size(), "{name} is compressed");
        file.read_to_end(&mut bytes).unwrap();
        bytes
    };
    assert_eq!(read("sounds/horn.wav"), [7; 5000]);
    let about: serde_json::Value = serde_json::from_slice(&read("about.json")).unwrap();
    assert_eq!(
        (&about["format"], &about["kind"]),
        (&1.into(), &"own".into())
    );
    assert_eq!(about["made"], "2026-12-29T01:05:09");

    let elsewhere = TempFolder::new();
    fs::write(elsewhere.database(), read("starvizion.db")).unwrap();
    let mut copy = Database::open(&elsewhere.database()).unwrap();
    let id = whole.vizlet.id();
    assert_eq!(copy.read_vizlet(id).unwrap().vizlet, whole);
    assert_eq!(copy.saved().unwrap().len(), 2);
    assert!(copy.templates().unwrap().is_empty());
    assert_eq!(copy.templates_number().unwrap(), 0);
}

#[test]
fn a_change_not_saved_yet_is_in_the_backup_and_saving_goes_on_while_one_is_made() {
    let folder = TempFolder::new();
    let backups = backups(&folder);
    let database = Database::open(&folder.database()).unwrap();
    let autosave = Autosave::start(database, NEVER, |_| {}).unwrap();
    let mut stick = StickDot::new();
    autosave.vizlet_changed(stick.whole());
    assert_eq!(backups.make(BackupKind::Own, december(1, 0)), Ok(None));
    assert_eq!(autosave.save_now().recv().unwrap(), Ok(()));

    std::thread::scope(|scope| {
        let making = scope.spawn(|| {
            let make = |day| backups.make(BackupKind::Own, december(day, 0));
            (1..=10).all(|day| make(day).unwrap().is_some())
        });
        let mut number = 0;
        while !making.is_finished() {
            number += 1;
            stick.vizlet.name = format!("Stick {number}");
            autosave.vizlet_changed(stick.whole());
            assert_eq!(autosave.save_now().recv().unwrap(), Ok(()));
        }
        assert!(making.join().unwrap());
    });
    assert_eq!(backups.list().unwrap().len(), 10);
}

#[test]
fn a_change_that_cannot_be_saved_is_said() {
    let (folder, _, whole) = with_a_vizlet();
    let database = Database::open(&folder.database()).unwrap();
    let autosave = Autosave::start(database, NEVER, |_| {}).unwrap();
    autosave.vizlet_changed(whole.copy(&whole.vizlet.name));
    assert!(autosave.save_now().recv().unwrap().is_err());
}

#[test]
fn nothing_of_the_users_makes_no_backup() {
    let folder = TempFolder::new();
    let backups = backups(&folder);
    drop(Database::open(&folder.database()).unwrap());
    assert_eq!(backups.list(), Ok(Vec::new()));
    assert_eq!(backups.make_todays(december(1, 0), 7), Ok(None));
    assert!(files(&backups.folder).is_empty());
}

#[test]
fn two_backups_in_one_second_are_two_files() {
    let (_folder, backups, _) = with_a_vizlet();
    let made = || backups.make(BackupKind::Own, december(1, 0)).unwrap();
    assert_ne!(made().unwrap().path, made().unwrap().path);
    assert_eq!(backups.list().unwrap().len(), 2);
}

#[test]
fn a_sound_nothing_uses_is_removed_but_not_one_an_older_database_still_uses() {
    let (folder, backups, _) = with_a_vizlet();
    let path = folder.database();
    let removed = |database: &Database| remove_unused_sounds(database, &backups.sounds);
    assert_eq!(removed(&Database::open(&path).unwrap()), Ok(Vec::new()));

    save_audio(&path, "aside.wav");
    let aside = Database::set_aside(&path).unwrap();
    save_audio(&path, "Horn.wav");
    fs::create_dir(&backups.sounds).unwrap();
    for name in ["aside.wav", "horn.wav", "unused.wav", "cut off.wav.part"] {
        fs::write(backups.sounds.join(name), name).unwrap();
    }
    let database = Database::open(&path).unwrap();

    // While one cannot be read, no one knows what it uses.
    let damaged = path.with_file_name("starvizion-old-2026-01-01-000000.db");
    fs::write(&damaged, "not a database").unwrap();
    assert!(removed(&database).is_err());
    assert_eq!(files(&backups.sounds).len(), 4);
    fs::remove_file(damaged).unwrap();

    let gone: HashSet<String> = removed(&database).unwrap().into_iter().collect();
    assert_eq!(
        gone,
        ["unused.wav", "cut off.wav.part"].map(str::to_owned).into()
    );
    assert_eq!(files(&backups.sounds), ["aside.wav", "horn.wav"]);
    fs::remove_file(aside).unwrap();
    assert_eq!(removed(&database).unwrap(), ["aside.wav"]);
}
