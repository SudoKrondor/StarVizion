//! Exporting one item to a file and importing it (D78): a separate copy that says nothing of whose it was, also from a
//! file an older StarVizion made; and a file that cannot be used, which changes nothing.

mod common;

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use common::{StickDot, TempFolder};
use rusqlite::Connection;
use starvizion_model::{
    ArchiveError, DeviceIdentity, DeviceNode, Engram, GraphPosition, HoloFrame, HoloFrameNode,
    ImportedItem, ItemFiles, Kinesis, Library, Look, NodeKind, Part, PluginState, Preset, Rgba,
    Saved, SavedCortex, SavedKind, ShowKind, SoundFile, WholeHoloFrame, WholeVizlet, file_name_for,
};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

/// One made by each StarVizion that changed what is in the file. None is ever changed or removed once a StarVizion
/// that made it is released: people have such files.
const FROM_OLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/files");
const SERIAL: &str = "SN-0042-SECRET";
const PORT: &str = "usb-0000:2f:00.3-3.3.4/input0";
const HORN: &[u8] = b"the sound of a horn";

/// A computer: its `sounds` folder and where files are made.
struct Computer {
    folder: TempFolder,
    files: ItemFiles,
}

impl Computer {
    fn new() -> Computer {
        let folder = TempFolder::new();
        let beside = |name| folder.database().with_file_name(name);
        let files = ItemFiles {
            sounds: beside("sounds"),
            work: beside("work"),
        };
        Computer { folder, files }
    }

    fn with_horn() -> Computer {
        let computer = Computer::new();
        fs::create_dir(&computer.files.sounds).unwrap();
        fs::write(computer.files.sounds.join("horn.wav"), HORN).unwrap();
        computer
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.database().with_file_name(name)
    }

    fn import(&self, path: &Path) -> Result<ImportedItem, ArchiveError> {
        let imported = self.files.import(path, 1000, |_, bytes| {
            let is_fine = bytes != b"noise";
            is_fine.then_some(()).ok_or("is not a sound".to_owned())
        });
        assert!(!self.files.work.exists(), "nothing is left behind");
        imported
    }

    fn sounds(&self) -> Vec<String> {
        let Ok(files) = fs::read_dir(&self.files.sounds) else {
            return Vec::new();
        };
        let mut names: Vec<String> = files
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

fn audio(name: &str, file: &str) -> Engram {
    let preset = Preset::named("Audio").unwrap();
    let mut engram = Engram::new(name, preset, Look::solid(Rgba::WHITE));
    engram.set_sound_file(SoundFile::try_from(file.to_owned()).unwrap());
    engram
}

/// The Stick Dot with a sound, and two sticks of one model, one of them on two nodes.
fn vizlet() -> WholeVizlet {
    let mut whole = StickDot::new().whole();
    let horn = audio("Horn", "horn.wav");
    let mut library = Library::default();
    library.insert_engram(horn.clone());
    let kind = NodeKind::Engram(horn.id());
    whole.engrams.push(horn);
    let graph = &mut whole.vizlet.graph;
    let at = GraphPosition { x: 5.0, y: 400.0 };
    graph.add_node(kind, at, &library).unwrap();
    for (serial, port) in [(Some(SERIAL), PORT), (None, PORT), (Some(SERIAL), PORT)] {
        let device = DeviceIdentity::new(0x231d, 0x0200, serial, port);
        let node = DeviceNode::new(device, "Gladiator", 6, 33);
        graph
            .add_node(NodeKind::Device(node), at, &library)
            .unwrap();
    }
    whole
}

fn a_vizlet(saved: &Saved) -> &WholeVizlet {
    match saved {
        Saved::Vizlet(whole) => whole,
        other => panic!("{other:?} is no Vizlet"),
    }
}

fn on_the_star_map() -> PluginState {
    PluginState {
        plugin: "elite".to_owned(),
        state: "star_map".to_owned(),
    }
}

/// "Racing", with the [`vizlet`] and another like it called "Throttle", whose window is at another place.
fn holoframe() -> WholeHoloFrame {
    let stick = vizlet();
    let mut throttle = stick.copy("Throttle");
    throttle.vizlet.window.position.x += 400.0;
    let vizlets = vec![stick, throttle];
    let mut holoframe = HoloFrame::new("Racing");
    for (x, whole) in [50.0, 20.0].into_iter().zip(&vizlets) {
        let at = GraphPosition { x, y: 3.0 };
        holoframe.put_in_at(whole.vizlet.id(), at);
    }
    WholeHoloFrame { holoframe, vizlets }
}

/// The [`holoframe`] with a show/hide trigger, and one on its Throttle.
fn holoframe_with_triggers() -> WholeHoloFrame {
    let mut whole = holoframe();
    whole.holoframe.put_plugin_in("elite", None);
    whole.holoframe.show_when.set(&on_the_star_map(), true);
    let throttle = &mut whole.vizlets[1].vizlet.show_when;
    throttle.kind = ShowKind::ShowWhile;
    throttle.set(&on_the_star_map(), true);
    whole
}

fn a_holoframe(saved: &Saved) -> &WholeHoloFrame {
    match saved {
        Saved::HoloFrame(whole) => whole,
        other => panic!("{other:?} is no HoloFrame"),
    }
}

/// Checks that `copy`, out of a file, is `whole` but for its ids and which devices it has.
fn assert_same_holoframe(copy: &WholeHoloFrame, whole: &WholeHoloFrame) {
    assert_eq!(copy.holoframe.name, whole.holoframe.name);
    let places = |whole: &WholeHoloFrame| -> Vec<GraphPosition> {
        whole.holoframe.nodes().map(|(_, place)| place).collect()
    };
    assert_eq!(places(copy), places(whole));
    assert_eq!(copy.holoframe.show_when, whole.holoframe.show_when);
    let ids = copy.vizlets.iter().map(|whole| whole.vizlet.id());
    assert!(copy.holoframe.vizlets().eq(ids));
    assert_eq!(copy.vizlets.len(), whole.vizlets.len());
    for (copy, whole) in copy.vizlets.iter().zip(&whole.vizlets) {
        assert_ne!(copy.vizlet.id(), whole.vizlet.id());
        assert_eq!(copy.vizlet.name, whole.vizlet.name);
        assert_eq!(copy.vizlet.window, whole.vizlet.window);
        assert_eq!(copy.vizlet.show_when, whole.vizlet.show_when);
        assert_eq!(copy.vizlet.graph.wires(), whole.vizlet.graph.wires());
        assert_eq!(copy.synapses[0].slots, whole.synapses[0].slots);
        let settings = copy.engrams.iter().map(Engram::settings);
        assert!(settings.eq(whole.engrams.iter().map(Engram::settings)));
    }
}

/// The file at `from`, written to `to` with each file in it as `change` makes it.
fn changed(from: &Path, to: &Path, change: impl Fn(&str, Vec<u8>) -> Option<Vec<u8>>) {
    let mut from = ZipArchive::new(File::open(from).unwrap()).unwrap();
    let names: Vec<String> = from
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect();
    let mut to = ZipWriter::new(File::create(to).unwrap());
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
}

#[test]
fn a_vizlet_exported_here_is_imported_elsewhere_with_everything_in_it_and_ids_of_its_own() {
    let (here, there) = (Computer::with_horn(), Computer::new());
    let whole = vizlet();
    let path = here.path("Stick.svvizlet");
    let missing = here
        .files
        .export(&Saved::Vizlet(Box::new(whole.clone())), &path);
    assert_eq!(missing.unwrap(), [""; 0]);

    let one = there.import(&path).unwrap();
    assert_eq!(one.problems, [""; 0]);
    let copy = a_vizlet(&one.saved);
    assert_eq!(copy.vizlet.name, "Stick");
    assert_eq!(copy.vizlet.window, whole.vizlet.window);
    assert_eq!(copy.synapses[0].slots, whole.synapses[0].slots);
    let (nodes, wires) = (copy.vizlet.graph.nodes(), copy.vizlet.graph.wires());
    assert_eq!(nodes.len(), whole.vizlet.graph.nodes().len());
    assert_eq!(wires, whole.vizlet.graph.wires());
    assert_eq!(there.sounds(), ["horn.wav"]);
    assert_eq!(fs::read(there.files.sounds.join("horn.wav")).unwrap(), HORN);

    let two = there.import(&path).unwrap();
    assert_ne!(one.saved.id(), two.saved.id());
    assert_ne!(one.saved.id(), whole.vizlet.id().into());
    let parts = |saved: &Saved| {
        let whole = a_vizlet(saved);
        (whole.synapses[0].id(), whole.engrams[0].id())
    };
    assert_ne!(parts(&one.saved).0, parts(&two.saved).0);
    assert_ne!(parts(&one.saved).1, parts(&two.saved).1);
    assert_eq!(there.sounds(), ["horn.wav"], "it is there once");
}

#[test]
fn the_file_says_which_model_a_device_is_and_not_which_one() {
    let here = Computer::with_horn();
    let whole = vizlet();
    let path = here.path("Stick.svvizlet");
    let saved = Saved::Vizlet(Box::new(whole));
    here.files.export(&saved, &path).unwrap();

    let database = here.path("inside.db");
    changed(&path, &here.path("copy"), |name, bytes| {
        for secret in [SERIAL, PORT, "/dev/input/event5"] {
            let secret = secret.as_bytes();
            let mut parts = bytes.windows(secret.len());
            assert!(!parts.any(|part| part == secret), "in {name}");
        }
        if name == "starvizion.db" {
            fs::write(&database, &bytes).unwrap();
        }
        Some(bytes)
    });
    let pictures = "SELECT COUNT(*) FROM pictures";
    let inside = Connection::open(&database).unwrap();
    let pictures: u32 = inside.query_row(pictures, [], |row| row.get(0)).unwrap();
    assert_eq!(pictures, 0);

    let imported = here.import(&path).unwrap();
    let devices: Vec<DeviceNode> = (a_vizlet(&imported.saved).vizlet.graph.nodes().iter())
        .filter_map(|node| match &node.kind {
            NodeKind::Device(device) => Some(device.clone()),
            _ => None,
        })
        .collect();
    let stick = &devices[0];
    assert_eq!((stick.name.as_str(), stick.axes), ("Left stick", 6));
    assert_eq!(stick.signals[0].name, "Roll");
    assert_eq!(stick.device.vendor_id(), 0x231d);
    assert!(devices.iter().all(|node| node.device.serial().is_none()));
    let ports: Vec<&str> = devices.iter().map(|node| node.device.path()).collect();
    assert_eq!(ports, ["device 1", "device 2", "device 3", "device 2"]);
}

#[test]
fn a_device_another_took_the_place_of_is_known_without_its_serial_too() {
    let here = Computer::with_horn();
    let mut whole = vizlet();
    let graph = &mut whole.vizlet.graph;
    let is_device = |node: &&starvizion_model::Node| matches!(node.kind, NodeKind::Device(_));
    let node = graph.nodes().iter().find(is_device).unwrap().id;
    let device = |serial, port| DeviceIdentity::new(0x3344, 0x0194, Some(serial), port);
    let new = |serial, port| DeviceNode::new(device(serial, port), "STECS", 6, 40);
    // The one it was made with has no serial like these, so it is replaced twice.
    graph.change_device(node, &new(SERIAL, PORT));
    graph.change_device(node, &new("SN-0043", "port 2"));
    let formers = |graph: &starvizion_model::Graph| {
        let replacement = graph.replacement(node).unwrap();
        replacement.devices().to_vec()
    };
    let before = formers(graph);
    assert!(before.iter().any(|former| former.device.serial().is_some()));

    let path = here.path("Stick.svvizlet");
    let saved = Saved::Vizlet(Box::new(whole));
    here.files.export(&saved, &path).unwrap();
    changed(&path, &here.path("copy"), |name, bytes| {
        for secret in [SERIAL, PORT, "SN-0043", "/dev/input/event5"] {
            let mut parts = bytes.windows(secret.len());
            assert!(!parts.any(|part| part == secret.as_bytes()), "in {name}");
        }
        Some(bytes)
    });
    let imported = here.import(&path).unwrap();
    let after = formers(&a_vizlet(&imported.saved).vizlet.graph);
    assert_eq!(after.len(), before.len());
    for (after, before) in after.iter().zip(&before) {
        assert_eq!(after.device.serial(), None);
        assert_eq!(after.device.vendor_id(), before.device.vendor_id());
        assert_eq!(after.signals, before.signals);
    }
}

#[test]
fn a_cortex_and_each_kind_of_node_go_through_a_file_too() {
    let (here, there) = (Computer::with_horn(), Computer::new());
    let whole = vizlet();
    let mut library = Library::default();
    library.load(whole.clone());
    let cortex = whole.vizlet.graph.cortexes()[0].id();
    let cortex = whole.vizlet.graph.whole_cortex(cortex, &library).unwrap();
    let part = |part| Saved::Part(Box::new(part));
    let items = [
        Saved::Cortex(Box::new(SavedCortex::new("Dot", &cortex))),
        part(Part::Synapse(whole.synapses[0].clone())),
        part(Part::Engram(audio("Horn", "horn.wav"))),
        part(Part::Kinesis(Kinesis::new("Swing"))),
    ];
    for item in items {
        let name = file_name_for(item.kind(), item.name()).unwrap();
        let path = here.path(&name);
        here.files.export(&item, &path).unwrap();
        let imported = there.import(&path).unwrap();
        assert_eq!(imported.problems, [""; 0], "{name}");
        let summary = imported.saved.summary();
        assert_eq!(
            (summary.kind, summary.name),
            (item.kind(), item.name().to_owned())
        );
        assert_eq!(summary.parts, item.summary().parts);
        assert_ne!(summary.id, item.id());
    }
}

#[test]
fn a_holoframe_goes_through_a_file_with_its_vizlets_and_their_sounds() {
    let (here, there) = (Computer::with_horn(), Computer::new());
    fs::create_dir(&there.files.sounds).unwrap();
    fs::write(there.files.sounds.join("horn.wav"), "another horn").unwrap();
    let whole = holoframe_with_triggers();
    let saved = Saved::HoloFrame(Box::new(whole.clone()));
    let name = file_name_for(saved.kind(), saved.name()).unwrap();
    assert_eq!(name, "Racing.svholoframe");
    let path = here.path(&name);
    assert_eq!(here.files.export(&saved, &path).unwrap(), [""; 0]);
    changed(&path, &here.path("copy"), |name, bytes| {
        for secret in [SERIAL, PORT] {
            let mut parts = bytes.windows(secret.len());
            assert!(!parts.any(|part| part == secret.as_bytes()), "in {name}");
        }
        Some(bytes)
    });

    let one = there.import(&path).unwrap();
    assert_eq!(one.problems, [""; 0]);
    assert_same_holoframe(a_holoframe(&one.saved), &whole);
    assert_eq!(there.sounds(), ["horn (2).wav", "horn.wav"]);
    for vizlet in &a_holoframe(&one.saved).vizlets {
        let sounds = vizlet.engrams.iter().filter_map(Engram::sound_file);
        let sounds: Vec<&str> = sounds.map(SoundFile::name).collect();
        assert_eq!(sounds, ["horn (2).wav"]);
    }
    let two = there.import(&path).unwrap();
    assert_ne!(one.saved.id(), two.saved.id());
    assert_ne!(one.saved.summary().vizlets, two.saved.summary().vizlets);

    let bad = here.path("Bad.svholoframe");
    let of_the_second = whole.vizlets[1].vizlet.id();
    let too_large = format!("UPDATE windows SET width = 1000000 WHERE item_id = '{of_the_second}'");
    with_sql(&here, &path, &bad, &too_large);
    assert!(matches!(there.import(&bad), Err(ArchiveError::Damaged(_))));
}

#[test]
fn a_sound_whose_name_is_taken_gets_a_number_and_one_that_is_no_good_is_left_out() {
    let (here, there) = (Computer::with_horn(), Computer::with_horn());
    fs::write(there.files.sounds.join("horn.wav"), "another horn").unwrap();
    let horn = Saved::Part(Box::new(Part::Engram(audio("Horn", "horn.wav"))));
    let path = here.path("Horn.svengram");
    here.files.export(&horn, &path).unwrap();
    let file_of = |item: &ImportedItem| match &item.saved {
        Saved::Part(part) => match &**part {
            Part::Engram(engram) => engram.sound_file().unwrap().to_string(),
            other => panic!("{other:?} is no Engram"),
        },
        other => panic!("{other:?} is no Engram"),
    };
    let imported = there.import(&path).unwrap();
    assert_eq!(file_of(&imported), "horn (2).wav");
    assert_eq!(there.sounds(), ["horn (2).wav", "horn.wav"]);

    let noise = here.path("Noise.svengram");
    changed(&path, &noise, |name, bytes| {
        Some(match name {
            "sounds/horn.wav" => b"noise".to_vec(),
            _ => bytes,
        })
    });
    let imported = there.import(&noise).unwrap();
    assert_eq!(imported.problems, ["horn.wav is not a sound"]);
    assert_eq!(file_of(&imported), "horn.wav", "the link stays");
    assert_eq!(there.sounds(), ["horn (2).wav", "horn.wav"]);

    fs::remove_file(here.files.sounds.join("horn.wav")).unwrap();
    assert_eq!(here.files.export(&horn, &path).unwrap(), ["horn.wav"]);
    let imported = there.import(&path).unwrap();
    assert_eq!(imported.problems, ["horn.wav is not in the file"]);
}

#[test]
fn a_file_that_is_damaged_or_not_starvizions_is_refused() {
    let (here, there) = (Computer::with_horn(), Computer::new());
    let good = here.path("Stick.svvizlet");
    let saved = Saved::Vizlet(Box::new(vizlet()));
    here.files.export(&saved, &good).unwrap();
    let bad = here.path("Bad.svvizlet");
    let is_damaged = || matches!(there.import(&bad), Err(ArchiveError::Damaged(_)));

    fs::write(&bad, "not a zip").unwrap();
    assert!(is_damaged());
    for left_out in ["about.json", "starvizion.db"] {
        changed(&good, &bad, |name, bytes| {
            (name != left_out).then_some(bytes)
        });
        assert!(is_damaged(), "without {left_out}");
    }
    changed(&good, &bad, |name, bytes| {
        Some(match name {
            "about.json" => br#"{ "format": 1, "starvizion": "0.5.0", "kind": "own" }"#.to_vec(),
            _ => bytes,
        })
    });
    assert!(is_damaged(), "a backup");
    changed(&good, &bad, |name, bytes| {
        Some(match name {
            "sounds/horn.wav" => vec![0; 1001],
            _ => bytes,
        })
    });
    assert!(is_damaged(), "a sound that is too large");
    let gone = there.import(&here.path("gone.svvizlet"));
    assert!(matches!(gone, Err(ArchiveError::File { .. })));
    assert_eq!(there.sounds(), [""; 0]);
}

/// `good` at `to`, after `sql` was run in its database.
fn with_sql(computer: &Computer, good: &Path, to: &Path, sql: &str) {
    changed(good, to, |name, bytes| {
        if name != "starvizion.db" {
            return Some(bytes);
        }
        let path = computer.path("changed.db");
        fs::write(&path, bytes).unwrap();
        let database = Connection::open(&path).unwrap();
        database.execute_batch(sql).unwrap();
        drop(database);
        Some(fs::read(&path).unwrap())
    });
}

#[test]
fn a_database_with_something_starvizion_did_not_put_there_is_refused() {
    let here = Computer::with_horn();
    let good = here.path("Stick.svvizlet");
    let saved = Saved::Vizlet(Box::new(vizlet()));
    here.files.export(&saved, &good).unwrap();
    let bad = here.path("Bad.svvizlet");
    for sql in [
        "CREATE TRIGGER evil AFTER UPDATE ON items BEGIN DELETE FROM items; END;",
        "CREATE VIEW evil AS SELECT * FROM items;",
        "CREATE TABLE evil (a TEXT);",
        "DROP TABLE pictures;",
        "DROP TABLE pictures; CREATE VIEW pictures AS SELECT id AS item_id, '' AS png FROM items;",
        "DELETE FROM items;",
        "UPDATE windows SET width = 1000000;",
    ] {
        with_sql(&here, &good, &bad, sql);
        let refused = here.import(&bad);
        assert!(matches!(refused, Err(ArchiveError::Damaged(_))), "{sql}");
    }
}

#[test]
fn a_file_from_a_newer_starvizion_is_refused_with_its_version() {
    let here = Computer::with_horn();
    let good = here.path("Stick.svvizlet");
    let saved = Saved::Vizlet(Box::new(vizlet()));
    here.files.export(&saved, &good).unwrap();
    let newer = here.path("Newer.svvizlet");
    let expected = ArchiveError::Newer {
        version: "9.1".to_owned(),
    };
    // Of a newer format, all else can be different.
    changed(&good, &newer, |name, bytes| {
        Some(match name {
            "about.json" => br#"{ "format": 2, "starvizion": "9.1" }"#.to_vec(),
            _ => bytes,
        })
    });
    assert_eq!(here.import(&newer), Err(expected.clone()));
    // Of the same format, with a script this one does not have.
    let sql = "INSERT INTO upgrades VALUES ('9999__more', ''); CREATE TABLE more (a TEXT);
               UPDATE about SET app_version = '9.1';";
    with_sql(&here, &good, &newer, sql);
    assert_eq!(here.import(&newer), Err(expected));
}

#[test]
fn a_file_that_cannot_be_written_leaves_the_one_there() {
    let here = Computer::with_horn();
    let folder = here.path("a folder");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("in it"), "").unwrap();
    let saved = Saved::Vizlet(Box::new(vizlet()));
    assert!(here.files.export(&saved, &folder).is_err());
    assert!(folder.join("in it").exists());
    assert!(!here.path("a folder.part").exists());
}

#[test]
fn more_sounds_than_can_be_imported_are_not_exported() {
    let here = Computer::with_horn();
    // Of this size without taking the room on the disk.
    let sound = File::create(here.files.sounds.join("horn.wav")).unwrap();
    sound.set_len(512 * 1024 * 1024 + 1).unwrap();
    let path = here.path("Horn.svengram");
    let horn = Saved::Part(Box::new(Part::Engram(audio("Horn", "horn.wav"))));
    let refused = here.files.export(&horn, &path).unwrap_err();
    assert!(
        refused.to_string().contains("more than 512 MB"),
        "{refused}"
    );
    assert!(!path.exists());
}

#[test]
fn a_file_is_called_as_its_item_with_letters_every_system_allows() {
    let name = |name| file_name_for(SavedKind::Vizlet, name).unwrap();
    assert_eq!(name("Roll Gauge"), "Roll Gauge.svvizlet");
    assert_eq!(name("Roll/Yaw: v1.2"), "Roll_Yaw_ v1.2.svvizlet");
    assert_eq!(name(" ... "), "StarVizion.svvizlet");
    assert_eq!(file_name_for(SavedKind::Plugin, "YouTube"), None);
}

/// What StarVizion 1.0 exports, 2.0 has to import (Krondor, 2026-12-30).
#[test]
fn a_file_an_older_starvizion_exported_is_imported_with_everything_in_it() {
    let mut count = 0;
    for file in fs::read_dir(FROM_OLDER).unwrap() {
        let path = file.unwrap().path();
        let there = Computer::new();
        let imported = there.import(&path);
        let imported = imported.unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        assert_eq!(imported.problems, [""; 0], "{}", path.display());
        assert_eq!(there.sounds(), ["horn.wav"]);
        count += 1;
        if let Saved::HoloFrame(whole) = &imported.saved {
            let mut expected = holoframe();
            // WHY: it was left of its Vizlets, and goes to the right of them (D117).
            let right = GraphPosition { x: 330.0, y: 0.0 };
            (expected.holoframe).move_node(&HoloFrameNode::HoloFrame, right);
            assert_same_holoframe(whole, &expected);
            continue;
        }
        let whole = a_vizlet(&imported.saved);
        let expected = vizlet();
        assert_eq!(whole.vizlet.name, "Stick");
        assert_eq!(whole.vizlet.window, expected.vizlet.window);
        assert_eq!(whole.synapses[0].slots, expected.synapses[0].slots);
        let settings = whole.engrams.iter().map(Engram::settings);
        assert!(settings.eq(expected.engrams.iter().map(Engram::settings)));
        let graph = &whole.vizlet.graph;
        assert_eq!(graph.wires(), expected.vizlet.graph.wires());
        assert_eq!(graph.nodes().len(), expected.vizlet.graph.nodes().len());
        assert_eq!(graph.cortexes().len(), 1);
    }
    assert!(count > 1, "there is a Vizlet and a HoloFrame to try");
}

/// Run it by hand when what is in the file changed and the version that made the last one is released:
/// `cargo test -p starvizion-model --test exported -- --ignored`.
#[test]
#[ignore = "makes files for the test above"]
fn make_files_for_later_versions() {
    let items = [
        Saved::Vizlet(Box::new(vizlet())),
        Saved::HoloFrame(Box::new(holoframe())),
    ];
    for saved in items {
        let name = format!("exported-by-{}", env!("CARGO_PKG_VERSION"));
        let name = file_name_for(saved.kind(), &name).unwrap();
        let path = Path::new(FROM_OLDER).join(name);
        // WHY: one that is there is never changed.
        if !path.exists() {
            Computer::with_horn().files.export(&saved, &path).unwrap();
        }
    }
}
