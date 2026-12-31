//! Putting back what is in a backup (D78): one thing, which changes nothing that is there, or everything; and a backup
//! that cannot be used, which changes nothing at all.

mod common;

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use common::{StickDot, TempFolder};
use jiff::civil::date;
use starvizion_model::{
    ArchiveError, Autosave, BackupKind, Backups, Database, Delays, Engram, GraphPosition,
    HoloFrame, ItemId, Library, Look, NodeKind, OpenedBackup, Part, Preset, Rgba, Saved,
    SavedCortex, SavedSummary, SoundFile, UserLibrary, VizletId, WholeHoloFrame, WholeVizlet,
};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const LARGEST_SOUND: u64 = 6000;

fn backups(folder: &TempFolder) -> Backups {
    let database = folder.database();
    Backups {
        sounds: database.with_file_name("sounds"),
        folder: database.with_file_name("backups"),
        database,
    }
}

fn save(path: &Path, make: impl FnOnce(&Autosave)) {
    let never = Delays {
        save: Duration::from_secs(3600),
        retry: Duration::from_secs(3600),
    };
    let database = Database::open(path).unwrap();
    make(&Autosave::start(database, never, |_| {}).unwrap());
}

fn audio(name: &str, file: &str) -> Saved {
    let preset = Preset::named("Audio").unwrap();
    let mut engram = Engram::new(name, preset, Look::solid(Rgba::WHITE));
    engram.set_sound_file(SoundFile::try_from(file.to_owned()).unwrap());
    Saved::Part(Box::new(Part::Engram(engram)))
}

/// A backup with a Vizlet and two Audios, whose sounds are `horn.wav` and `horn (2).wav`.
struct Made {
    _folder: TempFolder,
    backups: Backups,
    path: PathBuf,
    whole: WholeVizlet,
    horns: [Saved; 2],
}

fn made() -> Made {
    let folder = TempFolder::new();
    let backups = backups(&folder);
    let whole = StickDot::new().whole();
    let horns = [audio("Horn", "horn.wav"), audio("Other", "horn (2).wav")];
    save(&backups.database, |autosave| {
        autosave.vizlet_changed(whole.clone());
        autosave.picture_changed(whole.vizlet.id(), vec![1, 2, 3]);
        for horn in &horns {
            autosave.saved_changed(horn.clone());
        }
    });
    fs::create_dir(&backups.sounds).unwrap();
    fs::write(backups.sounds.join("horn.wav"), "first").unwrap();
    fs::write(backups.sounds.join("horn (2).wav"), "second").unwrap();
    let now = date(2026, 12, 29).at(1, 2, 3, 0);
    let made = backups.make(BackupKind::Own, now).unwrap().unwrap();
    Made {
        _folder: folder,
        path: made.path,
        backups,
        whole,
        horns,
    }
}

impl Made {
    fn open(&self) -> Result<OpenedBackup, ArchiveError> {
        self.backups.open(&self.path, LARGEST_SOUND)
    }

    fn sound(&self, name: &str) -> String {
        fs::read_to_string(self.backups.sounds.join(name)).unwrap()
    }

    /// The backup with each file in it as `change` makes it; `None` leaves it out.
    fn changed(&self, change: impl Fn(&str, Vec<u8>) -> Option<Vec<u8>>) -> PathBuf {
        let mut from = ZipArchive::new(File::open(&self.path).unwrap()).unwrap();
        let names: Vec<String> = from
            .file_names()
            .map(|name| name.unwrap().into_owned())
            .collect();
        let path = self.backups.folder.join("changed.svb");
        let mut to = ZipWriter::new(File::create(&path).unwrap());
        for name in names {
            let mut bytes = Vec::new();
            let mut entry = from.by_name(&name).unwrap();
            entry.read_to_end(&mut bytes).unwrap();
            if let Some(bytes) = change(&name, bytes) {
                to.start_file(&name, SimpleFileOptions::default()).unwrap();
                to.write_all(&bytes).unwrap();
            }
        }
        to.finish().unwrap();
        path
    }

    /// Why the backup at `path` is refused, which leaves nothing behind.
    fn refused(&self, path: &Path) -> ArchiveError {
        let refused = self.backups.open(path, LARGEST_SOUND).err();
        assert!(!self.backups.folder.join("opened").exists());
        refused.unwrap()
    }
}

fn sound_of(saved: &Saved) -> &str {
    let Saved::Part(part) = saved else {
        panic!("a Vizlet");
    };
    let Part::Engram(engram) = &**part else {
        panic!("not an Engram");
    };
    engram.sound_file().unwrap().name()
}

#[test]
fn a_backup_says_what_is_in_it_and_gives_each_thing_as_it_was() {
    let made = made();
    let before = fs::read(&made.path).unwrap();
    let mut opened = made.open().unwrap();

    let contents = opened.contents().unwrap();
    let names: Vec<&str> = contents.saved.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Horn", "Other"]);
    assert_eq!(contents.vizlets.len(), 1);
    assert_eq!(contents.vizlets[0].id, made.whole.vizlet.id());

    let taken = opened.take(made.whole.vizlet.id(), &made.backups.sounds);
    let taken = taken.unwrap();
    assert_eq!(
        taken.saved,
        Saved::Vizlet(Box::new(made.whole.clone())),
        "with its own id"
    );
    assert_eq!(taken.pictures, [Some(vec![1, 2, 3])]);
    assert!(taken.problems.is_empty());
    let nothing = opened.take(ItemId::generate(), &made.backups.sounds);
    assert!(nothing.is_err());

    drop(opened);
    assert!(!made.backups.folder.join("opened").exists());
    assert_eq!(fs::read(&made.path).unwrap(), before, "only read");
}

#[test]
fn a_sound_that_is_there_is_not_copied_again_and_another_of_its_name_stays() {
    let made = made();
    let [horn, _] = &made.horns;
    let mut opened = made.open().unwrap();
    let mut take = || opened.take(horn.id(), &made.backups.sounds).unwrap();

    assert_eq!(sound_of(&take().saved), "horn.wav");
    assert_eq!(fs::read_dir(&made.backups.sounds).unwrap().count(), 2);

    fs::write(made.backups.sounds.join("horn.wav"), "another").unwrap();
    assert_eq!(sound_of(&take().saved), "horn (3).wav");
    assert_eq!(made.sound("horn (3).wav"), "first");
    assert_eq!(made.sound("horn.wav"), "another");

    fs::remove_dir_all(&made.backups.sounds).unwrap();
    assert_eq!(sound_of(&take().saved), "horn.wav");
    assert_eq!(made.sound("horn.wav"), "first");
}

#[test]
fn a_cortex_is_put_back_with_the_sound_in_it() {
    let folder = TempFolder::new();
    let backups = backups(&folder);
    let Saved::Part(part) = audio("Horn", "horn.wav") else {
        panic!("not a part");
    };
    let Part::Engram(horn) = *part else {
        panic!("not an Engram");
    };
    let (mut library, mut graph) = (Library::default(), starvizion_model::Graph::default());
    let (at, kind) = (GraphPosition::default(), NodeKind::Engram(horn.id()));
    library.insert_engram(horn);
    let node = graph.add_node(kind, at, &library).unwrap();
    let id = graph.add_cortex("Alarm", vec![node], at, &library).unwrap();
    let whole = graph.whole_cortex(id, &library).unwrap();
    let cortex = Saved::Cortex(Box::new(SavedCortex::new("Alarm", &whole)));
    save(&backups.database, |autosave| {
        autosave.saved_changed(cortex.clone());
    });
    fs::create_dir(&backups.sounds).unwrap();
    fs::write(backups.sounds.join("horn.wav"), "first").unwrap();
    let now = date(2026, 12, 29).at(1, 2, 3, 0);
    let path = backups.make(BackupKind::Own, now).unwrap().unwrap().path;
    fs::write(backups.sounds.join("horn.wav"), "another").unwrap();

    let mut opened = backups.open(&path, LARGEST_SOUND).unwrap();
    let taken = opened.take(cortex.id(), &backups.sounds).unwrap();
    assert!(taken.problems.is_empty(), "{:?}", taken.problems);
    let Saved::Cortex(taken) = taken.saved else {
        panic!("not a Cortex");
    };
    let NodeKind::Engram(engram) = taken.whole.graph().nodes()[0].kind else {
        panic!("not an Engram");
    };
    let sound = taken.whole.parts().engram(engram).unwrap().sound_file();
    assert_eq!(sound.unwrap().name(), "horn (2).wav");
    let sound = fs::read_to_string(backups.sounds.join("horn (2).wav"));
    assert_eq!(sound.unwrap(), "first");
}

#[test]
fn a_holoframe_is_taken_with_those_of_its_vizlets_that_are_asked_for() {
    let folder = TempFolder::new();
    let backups = backups(&folder);
    let stick = StickDot::new().whole();
    let throttle = stick.copy("Throttle");
    let ids: [VizletId; 2] = [&stick, &throttle].map(|whole| whole.vizlet.id());
    let mut racing = HoloFrame::new("Racing");
    for id in ids {
        racing.put_in(id);
    }
    let whole = WholeHoloFrame {
        holoframe: racing.clone(),
        vizlets: vec![stick.clone(), throttle.clone()],
    };
    let in_library = Saved::HoloFrame(Box::new(whole.copy("Racing")));
    save(&backups.database, |autosave| {
        autosave.vizlet_changed(stick.clone());
        autosave.vizlet_changed(throttle.clone());
        autosave.holoframe_changed(racing.clone());
        autosave.picture_changed(ids[1], vec![2]);
        autosave.saved_changed(in_library.clone());
        autosave.picture_changed(in_library.summary().vizlets[1], vec![4]);
    });
    let now = date(2026, 12, 31).at(1, 2, 3, 0);
    let path = backups.make(BackupKind::Own, now).unwrap().unwrap().path;

    let mut opened = backups.open(&path, LARGEST_SOUND).unwrap();
    let contents = opened.contents().unwrap();
    assert_eq!(contents.holoframes, [racing.clone()]);
    assert_eq!(contents.vizlets.len(), 2);
    assert_eq!(contents.saved, [in_library.summary()]);

    let mut take = |vizlets: &[VizletId]| {
        let taken = opened.take_holoframe(racing.id(), vizlets, &backups.sounds);
        let taken = taken.unwrap();
        assert_eq!(taken.holoframe, racing);
        taken.vizlets
    };
    assert_eq!(take(&[]), []);
    let [missing] = &take(&ids[1..])[..] else {
        panic!("one was asked for");
    };
    assert_eq!(missing.saved, Saved::Vizlet(Box::new(throttle)));
    assert_eq!(missing.pictures, [Some(vec![2])]);

    let taken = opened.take(in_library.id(), &backups.sounds).unwrap();
    assert_eq!(taken.saved, in_library);
    assert_eq!(taken.pictures, [None, Some(vec![4])]);
}

#[test]
fn a_sound_missing_in_the_backup_keeps_its_link_and_is_said() {
    let made = made();
    let path = made.changed(|name, bytes| (name != "sounds/horn.wav").then_some(bytes));
    let mut opened = made.backups.open(&path, LARGEST_SOUND).unwrap();
    let taken = opened.take(made.horns[0].id(), &made.backups.sounds);
    let taken = taken.unwrap();
    assert_eq!(sound_of(&taken.saved), "horn.wav");
    assert_eq!(taken.problems, ["horn.wav is not in the backup"]);
}

#[test]
fn everything_takes_the_place_of_the_database_with_each_sound_the_right_one() {
    let made = made();
    let Backups {
        database, sounds, ..
    } = &made.backups;
    // Both names are another sound's by now, and the first one's new name is the second one's old one.
    fs::write(sounds.join("horn.wav"), "another").unwrap();
    fs::remove_file(sounds.join("horn (2).wav")).unwrap();
    let since = StickDot::new().whole().copy("Made since");
    save(database, |autosave| autosave.vizlet_changed(since.clone()));

    let ready = made.open().unwrap().take_everything(sounds).unwrap();
    let old = Database::replace(database, &ready.path()).unwrap();
    drop(ready);

    let mut now = Database::open(database).unwrap();
    assert_eq!(now.summaries().unwrap().len(), 1);
    let id = made.whole.vizlet.id();
    assert_eq!(now.read_vizlet(id).unwrap().vizlet, made.whole);
    let mut sound_of_horn = |horn: &Saved| {
        let read = now.read_saved(horn.id()).unwrap().saved;
        made.sound(sound_of(&read))
    };
    assert_eq!(sound_of_horn(&made.horns[0]), "first");
    assert_eq!(sound_of_horn(&made.horns[1]), "second");
    assert_eq!(made.sound("horn.wav"), "another");

    assert_eq!(Database::open(&old).unwrap().summaries().unwrap().len(), 2);
    Database::remove(&old).unwrap();
    assert!(!old.exists());
}

#[test]
fn a_database_that_cannot_be_replaced_stays_and_none_set_aside_is_written_over() {
    let made = made();
    let path = &made.backups.database;
    let nowhere = path.with_file_name("not there.db");
    assert!(Database::replace(path, &nowhere).is_err());
    assert_eq!(Database::open(path).unwrap().summaries().unwrap().len(), 1);

    let first = Database::set_aside(path).unwrap();
    drop(Database::open(path).unwrap());
    let second = Database::set_aside(path).unwrap();
    assert_ne!(first, second);
    assert_eq!(
        Database::open(&first).unwrap().summaries().unwrap().len(),
        1
    );
}

#[test]
fn a_damaged_backup_or_something_else_is_refused() {
    let made = made();
    let is_damaged = |path: &Path| matches!(made.refused(path), ArchiveError::Damaged(_));

    let other = made.backups.folder.join("other.svb");
    fs::write(&other, "not a zip").unwrap();
    assert!(is_damaged(&other));
    for left_out in ["about.json", "starvizion.db"] {
        let path = made.changed(|name, bytes| (name != left_out).then_some(bytes));
        assert!(is_damaged(&path), "without {left_out}");
    }
    // SQLite would take an empty one for a new database.
    for database in [&b""[..], b"not a database, but long enough to be looked at"] {
        let path = made.changed(|name, bytes| {
            Some(match name {
                "starvizion.db" => database.to_vec(),
                _ => bytes,
            })
        });
        assert!(is_damaged(&path));
    }
    // One byte of the database is another: the zip's checksum finds it.
    let mut bytes = fs::read(&made.path).unwrap();
    let name = b"starvizion.db";
    let at = bytes.windows(name.len()).position(|part| part == name);
    let inside = at.unwrap() + name.len() + 2000;
    bytes[inside] ^= 0xff;
    fs::write(&other, bytes).unwrap();
    assert!(is_damaged(&other));

    let gone = made.refused(&made.backups.folder.join("gone.svb"));
    assert!(matches!(gone, ArchiveError::File { .. }));
}

#[test]
fn a_backup_from_a_newer_starvizion_is_refused_with_its_version() {
    let made = made();
    let newer = ArchiveError::Newer {
        version: "9.1".to_owned(),
    };
    // Of a newer format, all else in `about.json` can be different.
    let path = made.changed(|name, bytes| {
        Some(match name {
            "about.json" => br#"{ "format": 2, "starvizion": "9.1" }"#.to_vec(),
            _ => bytes,
        })
    });
    assert_eq!(made.refused(&path), newer);

    let elsewhere = TempFolder::new();
    let path = made.changed(|name, bytes| {
        if name != "starvizion.db" {
            return Some(bytes);
        }
        let database = elsewhere.database();
        fs::write(&database, bytes).unwrap();
        let connection = rusqlite::Connection::open(&database).unwrap();
        let script = "INSERT INTO upgrades (name, run_at) VALUES ('9999__later', '');
                      UPDATE about SET app_version = '9.1'";
        connection.execute_batch(script).unwrap();
        drop(connection);
        Some(fs::read(&database).unwrap())
    });
    assert_eq!(made.refused(&path), newer);
}

#[test]
fn an_older_backup_is_upgraded_in_a_copy_and_stays_as_it_is() {
    let made = made();
    let elsewhere = TempFolder::new();
    let path = made.changed(|name, bytes| {
        if name != "starvizion.db" {
            return Some(bytes);
        }
        let database = elsewhere.database();
        fs::write(&database, bytes).unwrap();
        let connection = rusqlite::Connection::open(&database).unwrap();
        // What 0036__templates adds is taken away again.
        let script = "ALTER TABLE items DROP COLUMN description;
                      ALTER TABLE about DROP COLUMN templates;
                      DELETE FROM upgrades WHERE name = '0036__templates'";
        connection.execute_batch(script).unwrap();
        drop(connection);
        Some(fs::read(&database).unwrap())
    });
    let before = fs::read(&path).unwrap();
    let beside = || {
        let folder = made.backups.database.parent().unwrap();
        fs::read_dir(folder).unwrap().count()
    };
    let files = beside();

    let mut opened = made.backups.open(&path, LARGEST_SOUND).unwrap();
    let taken = opened.take(made.whole.vizlet.id(), &made.backups.sounds);
    assert_eq!(
        taken.unwrap().saved,
        Saved::Vizlet(Box::new(made.whole.clone()))
    );
    drop(opened);

    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(beside(), files, "no copy from before the upgrade is left");
}

#[test]
fn a_sound_that_is_too_large_is_refused_and_not_written() {
    let made = made();
    let path = made.changed(|name, bytes| {
        Some(match name {
            "sounds/horn.wav" => vec![0; LARGEST_SOUND as usize + 1],
            _ => bytes,
        })
    });
    fs::remove_dir_all(&made.backups.sounds).unwrap();
    let mut opened = made.backups.open(&path, LARGEST_SOUND).unwrap();
    let refused = opened.take(made.horns[0].id(), &made.backups.sounds);
    assert!(matches!(refused, Err(ArchiveError::Damaged(_))));
    assert!(!made.backups.sounds.exists());
}

#[test]
fn what_is_put_back_changes_nothing_that_is_there() {
    let whole = StickDot::new().whole();
    let id = whole.vizlet.id();
    let mut library = Library::default();
    let other = library.add_copy(&whole).id();
    let names = |library: &Library| -> HashMap<_, _> {
        let names = library.vizlet_names();
        names.map(|(id, name)| (id, name.to_owned())).collect()
    };

    let back = library.add_old(whole.clone());
    assert_eq!((back.id(), back.name.as_str()), (id, "Stick 2"));
    let copy = library.add_old(whole);
    assert_ne!(copy.id(), id);
    let now = names(&library);
    assert_eq!(now.len(), 3);
    assert_eq!((&*now[&other], &*now[&id]), ("Stick", "Stick 2"));
    assert_eq!(now[&copy.id()], "Stick 3");

    let racing = HoloFrame::new("Racing");
    library.insert_holoframe(library.new_holoframe("Racing"));
    let back = library.holoframe_as_new(racing.clone());
    assert_eq!((back.id(), back.name.as_str()), (racing.id(), "Racing 2"));
    library.insert_holoframe(back);
    let copy = library.holoframe_as_new(racing.clone());
    assert_ne!(copy.id(), racing.id());
    assert_eq!(copy.name, "Racing 3");

    let horn = audio("Horn", "horn.wav");
    let same_name: SavedSummary = audio("Horn", "horn.wav").summary();
    let mut saved = UserLibrary::of(vec![same_name]);
    let back = saved.as_new(horn.clone());
    assert_eq!((back.id(), back.name()), (horn.id(), "Horn 2"));
    saved.insert(back.summary());
    let copy = saved.as_new(horn.clone());
    assert_ne!(copy.id(), horn.id());
    assert_eq!(copy.name(), "Horn 3");
}
