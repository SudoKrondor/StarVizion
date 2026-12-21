//! The User Library folder: every item in its own file, read back as it was written, renamed with
//! the item, and loading what it can when a file or a node is broken. Also what a loaded Vizlet
//! takes over: copies of its own of what another Vizlet's file uses too (D44), and the serials of
//! its sticks (D43).

mod common;

use std::fs;
use std::num::NonZeroU16;

use common::{StickDot, TempFolder};
use starvizion_model::{
    DanglingReference, DeviceIdentity, FileErrorKind, Graph, GraphPosition, GraphSize, Item,
    ItemId, Library, LibraryFolder, LoadProblem, NodeKind, OpenedLibrary, Signal, SignalKind,
};

fn save_all(folder: &TempFolder, items: &[Item]) {
    let mut library = LibraryFolder::open(folder.path()).unwrap().folder;
    for item in items {
        library.save(item).unwrap();
    }
}

fn open(folder: &TempFolder) -> OpenedLibrary {
    LibraryFolder::open(folder.path()).unwrap()
}

/// The path of the one file whose name ends with `ending`.
fn file_ending(folder: &TempFolder, ending: &str) -> std::path::PathBuf {
    let names: Vec<String> = folder
        .file_names()
        .into_iter()
        .filter(|name| name.ends_with(ending))
        .collect();
    assert_eq!(names.len(), 1, "{names:?}");
    folder.path().join(&names[0])
}

#[test]
fn every_kind_reads_back_exactly_as_it_was_saved() {
    let folder = TempFolder::new();
    let stick = StickDot::new();
    save_all(&folder, &stick.items());

    let opened = open(&folder);

    assert!(opened.problems.is_empty(), "{:?}", opened.problems);
    let library = &opened.library;
    assert_eq!(library.synapse(stick.synapse.id()), Some(&stick.synapse));
    assert_eq!(library.engram(stick.engram.id()), Some(&stick.engram));
    assert_eq!(
        library.neuronode(stick.neuronode.id()),
        Some(&stick.neuronode)
    );
    assert_eq!(library.vizlet(stick.vizlet.id()), Some(&stick.vizlet));
}

#[test]
fn only_a_synapse_showing_other_than_its_usual_rows_says_so_in_the_file() {
    let folder = TempFolder::new();
    let stick = StickDot::new();
    save_all(&folder, &stick.items());

    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(file_ending(&folder, ".svvizlet")).unwrap())
            .unwrap();

    let views: Vec<&serde_json::Value> = json["graph"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|node| node.get("rows_view"))
        .collect();
    assert_eq!(views, vec![&serde_json::Value::from("filled")]);
}

#[test]
fn a_youtube_field_reads_back_with_its_showing_seconds() {
    let folder = TempFolder::new();
    let mut stick = StickDot::new();
    let mut showing = starvizion_model::SourceSignal::new("youtube", "superchat.showing");
    showing.showing_seconds = std::num::NonZeroU16::new(8);
    let kind = NodeKind::Source(showing);
    let library = Library::default();
    let node = stick
        .vizlet
        .graph
        .add_node(kind.clone(), GraphPosition::default(), &library)
        .unwrap();
    save_all(&folder, &stick.items());

    let text = fs::read_to_string(file_ending(&folder, ".svvizlet")).unwrap();
    assert!(text.contains("\"field\": \"superchat.showing\""), "{text}");
    let opened = open(&folder);

    let graph = &opened.library.vizlet(stick.vizlet.id()).unwrap().graph;
    assert_eq!(graph.node(node).unwrap().kind, kind);
}

#[test]
fn a_resized_node_reads_back_at_its_size() {
    let folder = TempFolder::new();
    let mut stick = StickDot::new();
    let node = stick.vizlet.graph.nodes()[0].id;
    let size = GraphSize {
        width: 420.0,
        height: 180.0,
    };
    stick.vizlet.graph.resize_node(node, Some(size)).unwrap();
    save_all(&folder, &stick.items());

    let opened = open(&folder);

    let graph = &opened.library.vizlet(stick.vizlet.id()).unwrap().graph;
    assert_eq!(graph.node(node).unwrap().size, Some(size));
    let unresized = graph.nodes().iter().filter(|shown| shown.id != node);
    assert!(unresized.into_iter().all(|shown| shown.size.is_none()));
}

#[test]
fn each_item_has_its_own_named_file_starting_with_the_format_version() {
    let folder = TempFolder::new();
    let stick = StickDot::new();
    save_all(&folder, &stick.items());

    let expected = [
        format!("Orange Bar-{}.svengram", stick.engram.id()),
        format!("Stick Dot-{}.svneuronode", stick.neuronode.id()),
        format!("Stick-{}.svvizlet", stick.vizlet.id()),
        format!("XY Position-{}.svsynapse", stick.synapse.id()),
    ];
    assert_eq!(folder.file_names(), expected);
    for name in expected {
        let text = fs::read_to_string(folder.path().join(&name)).unwrap();
        assert!(text.starts_with("{\n  \"format\": 2,\n"), "{name}: {text}");
    }
}

#[test]
fn renaming_an_item_renames_its_file() {
    let folder = TempFolder::new();
    let mut stick = StickDot::new();
    let mut library = open(&folder).folder;
    library.save(&Item::Vizlet(stick.vizlet.clone())).unwrap();

    stick.vizlet.name = "Left Stick".to_owned();
    library.save(&Item::Vizlet(stick.vizlet.clone())).unwrap();

    assert_eq!(
        folder.file_names(),
        [format!("Left Stick-{}.svvizlet", stick.vizlet.id())]
    );
    let reopened = open(&folder);
    assert_eq!(
        reopened.library.vizlet(stick.vizlet.id()).unwrap().name,
        "Left Stick"
    );
}

#[test]
fn a_renamed_item_from_an_earlier_run_still_has_one_file() {
    let folder = TempFolder::new();
    let mut stick = StickDot::new();
    save_all(&folder, &[Item::Synapse(stick.synapse.clone())]);

    stick.synapse.name = "XY Pos".to_owned();
    let mut library = open(&folder).folder;
    library.save(&Item::Synapse(stick.synapse.clone())).unwrap();

    assert_eq!(
        folder.file_names(),
        [format!("XY Pos-{}.svsynapse", stick.synapse.id())]
    );
}

#[test]
fn a_missing_synapse_is_reported_and_the_vizlet_still_loads() {
    let folder = TempFolder::new();
    let stick = StickDot::new();
    let [_synapse, engram, neuronode, vizlet] = stick.items();
    save_all(&folder, &[engram, neuronode, vizlet]);

    let opened = open(&folder);

    assert!(opened.library.vizlet(stick.vizlet.id()).is_some());
    let [LoadProblem::MissingItem { vizlet, item }] = opened.problems.as_slice() else {
        panic!("{:?}", opened.problems);
    };
    assert_eq!(vizlet, "Stick");
    assert_eq!(item, &format!("Synapse {}", stick.synapse.id()));
}

#[test]
fn a_malformed_node_is_skipped_with_its_wire_and_the_rest_of_the_vizlet_loads() {
    let folder = TempFolder::new();
    let stick = StickDot::new();
    save_all(&folder, &stick.items());
    let path = file_ending(&folder, ".svvizlet");
    let mut json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    // The axis Signal, node 0: Signal numbers start at 1.
    json["graph"]["nodes"][0]["kind"]["signal"]["number"] = 0.into();
    fs::write(&path, json.to_string()).unwrap();

    let opened = open(&folder);

    let [
        LoadProblem::MalformedNode { .. },
        LoadProblem::DanglingReference {
            reference: DanglingReference::Wire(wire),
            ..
        },
    ] = opened.problems.as_slice()
    else {
        panic!("{:?}", opened.problems);
    };
    let graph = &opened.library.vizlet(stick.vizlet.id()).unwrap().graph;
    assert!(
        !graph
            .nodes()
            .iter()
            .any(|node| matches!(node.kind, NodeKind::Signal(_)))
    );
    assert_eq!(graph.nodes().len(), 3);
    // WHY: the Vizlet's width wire stays: the Vizlet node is never a stored node (D50).
    assert_eq!(graph.wires().len(), 3);
    assert!(!graph.wires().contains(wire));
    assert!(
        graph
            .wires()
            .iter()
            .any(|kept| kept.from.node == starvizion_model::NodeId::VIZLET)
    );
}

#[test]
fn a_file_that_loaded_in_part_is_backed_up_before_it_is_first_overwritten() {
    let folder = TempFolder::new();
    let stick = StickDot::new();
    save_all(&folder, &stick.items());
    let path = file_ending(&folder, ".svvizlet");
    let mut json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    json["graph"]["nodes"][0]["kind"]["signal"]["number"] = 0.into();
    let broken = json.to_string();
    fs::write(&path, &broken).unwrap();
    let mut opened = open(&folder);
    let vizlet = Item::Vizlet(opened.library.vizlet(stick.vizlet.id()).unwrap().clone());
    let synapse = Item::Synapse(stick.synapse.clone());

    opened.folder.save(&synapse).unwrap();
    assert!(file_names_ending(&folder, ".bak").is_empty());
    opened.folder.save(&vizlet).unwrap();
    opened.folder.save(&vizlet).unwrap();

    let backup = file_ending(&folder, ".svvizlet.bak");
    assert_eq!(fs::read_to_string(backup).unwrap(), broken);
    assert_eq!(file_names_ending(&folder, ".bak").len(), 1);
    assert!(open(&folder).problems.is_empty());
}

#[test]
fn an_earlier_backup_is_never_overwritten() {
    let folder = TempFolder::new();
    let stick = StickDot::new();
    save_all(&folder, &stick.items());
    let path = file_ending(&folder, ".svvizlet");
    let mut json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    json["graph"]["nodes"][0]["kind"]["signal"]["number"] = 0.into();
    fs::write(&path, json.to_string()).unwrap();
    let mut earlier = path.as_os_str().to_owned();
    earlier.push(".bak");
    fs::write(&earlier, "earlier").unwrap();
    let mut opened = open(&folder);
    let vizlet = Item::Vizlet(opened.library.vizlet(stick.vizlet.id()).unwrap().clone());

    opened.folder.save(&vizlet).unwrap();

    assert_eq!(fs::read_to_string(&earlier).unwrap(), "earlier");
    assert!(file_ending(&folder, ".svvizlet.2.bak").exists());
}

fn file_names_ending(folder: &TempFolder, ending: &str) -> Vec<String> {
    folder
        .file_names()
        .into_iter()
        .filter(|name| name.ends_with(ending))
        .collect()
}

#[test]
fn a_file_from_a_newer_starvizion_is_refused_and_the_rest_loads() {
    let folder = TempFolder::new();
    let stick = StickDot::new();
    save_all(&folder, &stick.items());
    let path = file_ending(&folder, ".svengram");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replace("\"format\": 2,", "\"format\": 3,")).unwrap();

    let opened = open(&folder);

    assert!(opened.library.engram(stick.engram.id()).is_none());
    assert!(opened.library.vizlet(stick.vizlet.id()).is_some());
    assert!(
        opened.problems.iter().any(|problem| matches!(
            problem,
            LoadProblem::Unreadable(error)
                if error.path == path && matches!(error.kind, FileErrorKind::NewerFormat { found: 3 })
        )),
        "{:?}",
        opened.problems
    );
}

#[test]
fn a_file_without_a_format_version_or_not_json_is_reported() {
    let folder = TempFolder::new();
    fs::write(folder.path().join("a.svsynapse"), "{\"name\": \"A\"}").unwrap();
    fs::write(folder.path().join("b.svneuronode"), "not json").unwrap();

    let opened = open(&folder);

    assert_eq!(opened.problems.len(), 2, "{:?}", opened.problems);
    for problem in &opened.problems {
        assert!(
            matches!(
                problem,
                LoadProblem::Unreadable(error) if matches!(error.kind, FileErrorKind::Malformed(_))
            ),
            "{problem:?}"
        );
    }
}

#[test]
fn two_files_holding_one_item_keep_the_first_and_report_the_second() {
    let folder = TempFolder::new();
    let stick = StickDot::new();
    save_all(&folder, &[Item::NeuroNode(stick.neuronode.clone())]);
    let original = file_ending(&folder, ".svneuronode");
    let copy = folder.path().join("Z copy.svneuronode");
    fs::copy(&original, &copy).unwrap();

    let opened = open(&folder);

    let [LoadProblem::DuplicateId { kept, skipped }] = opened.problems.as_slice() else {
        panic!("{:?}", opened.problems);
    };
    assert_eq!((kept, skipped), (&original, &copy));
}

#[test]
fn other_files_in_the_folder_are_left_alone() {
    let folder = TempFolder::new();
    fs::write(folder.path().join("notes.txt"), "mine").unwrap();
    fs::write(folder.path().join("A-1.svvizlet.tmp"), "half").unwrap();

    let opened = open(&folder);

    assert!(opened.problems.is_empty(), "{:?}", opened.problems);
}

#[test]
fn a_missing_folder_is_created() {
    let folder = TempFolder::new();
    let inner = folder.path().join("User Library");

    LibraryFolder::open(&inner).unwrap();

    assert!(inner.is_dir());
}

/// An Engram as Model slice 1 wrote it: a Bar with a size.
const FORMAT_1_ENGRAM: &str = r##"{
  "format": 1,
  "id": "6f0c1a52-3f0e-4a57-9d55-1c7a0a3e1b11",
  "name": "Old Bar",
  "shape": { "bar": { "thickness": 4.0, "fill": 0.5, "fill_origin": "midpoint" } },
  "look": {
    "size": 0.25, "color": "#FF8800FF", "opacity": 0.9, "shown": true, "glow": 0.1,
    "glow_color": "#FFFFFFFF", "edge_fade": 0.0, "edge_line": 1.5, "edge_color": "#000000FF"
  }
}
"##;

#[test]
fn a_format_1_engram_is_dropped_and_reported_while_the_rest_loads() {
    let folder = TempFolder::new();
    let stick = StickDot::new();
    save_all(&folder, &stick.items());
    let old = folder.path().join("Old Bar-1.svengram");
    fs::write(&old, FORMAT_1_ENGRAM).unwrap();

    let opened = open(&folder);

    let [LoadProblem::OldEngram { file }] = opened.problems.as_slice() else {
        panic!("{:?}", opened.problems);
    };
    assert_eq!(file, &old);
    assert_eq!(
        opened.library.engram(stick.engram.id()),
        Some(&stick.engram)
    );
    assert!(opened.library.vizlet(stick.vizlet.id()).is_some());
}

#[test]
fn a_format_1_synapse_loads_without_its_old_slots_each_reported() {
    let folder = TempFolder::new();
    let stick = StickDot::new();
    save_all(&folder, &[Item::Synapse(stick.synapse.clone())]);
    let path = file_ending(&folder, ".svsynapse");
    let mut value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    value["format"] = 1.into();
    value["slots"] = serde_json::json!({
        "position": "(X, 0)", "size": null, "color": "#FF0000FF", "glow": null,
        "opacity": null, "rotation": null, "fill": "X"
    });
    fs::write(&path, value.to_string()).unwrap();

    let opened = open(&folder);

    let synapse = opened.library.synapse(stick.synapse.id()).unwrap();
    assert_eq!(synapse.slots.color.as_deref(), Some("#FF0000FF"));
    assert_eq!(synapse.slots.x, None);
    let dropped: Vec<(&str, &str)> = opened
        .problems
        .iter()
        .map(|problem| match problem {
            LoadProblem::DroppedSlot { slot, formula, .. } => (slot.as_str(), formula.as_str()),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(dropped, [("position", "(X, 0)"), ("fill", "X")]);
}

fn library_of(dot: &StickDot) -> Library {
    let mut library = Library::default();
    library.insert_synapse(dot.synapse.clone());
    library.insert_engram(dot.engram.clone());
    library.insert_neuronode(dot.neuronode.clone());
    library.insert_vizlet(dot.vizlet.clone());
    library
}

#[test]
fn vizlets_that_shared_items_get_copies_wired_the_same() {
    let dot = StickDot::new();
    let mut library = library_of(&dot);
    let mut second = StickDot::new().vizlet;
    second.graph = dot.vizlet.graph.clone();
    library.insert_vizlet(second.clone());

    let changed = library.separate_vizlets();

    assert_eq!(changed.len(), 4, "three copies and the Vizlet using them");
    let graph_of = |id| &library.vizlet(id).unwrap().graph;
    let (first, second) = (graph_of(dot.vizlet.id()), graph_of(second.id()));
    assert_eq!(first.wires(), second.wires());
    for (a, b) in first.nodes().iter().zip(second.nodes()) {
        match (&a.kind, &b.kind) {
            (NodeKind::Signal(a), NodeKind::Signal(b)) => assert_eq!(a, b),
            (a, b) => assert_ne!(a, b),
        }
    }
    for graph in [first, second] {
        assert!(graph.analyse(&library).is_ok());
    }
    assert!(library.separate_vizlets().is_empty(), "nothing left shared");
}

#[test]
fn changing_a_copy_leaves_the_original() {
    let dot = StickDot::new();
    let mut library = library_of(&dot);
    let mut second = StickDot::new().vizlet;
    second.graph = dot.vizlet.graph.clone();
    library.insert_vizlet(second);

    for item in library.separate_vizlets() {
        if let Item::Synapse(mut copy) = item {
            copy.slots.x = Some("0".to_owned());
            library.insert_synapse(copy);
        }
    }

    assert_eq!(library.synapse(dot.synapse.id()), Some(&dot.synapse));
}

#[test]
fn a_vizlet_with_items_of_its_own_is_left_alone() {
    let dot = StickDot::new();
    let mut library = library_of(&dot);
    assert!(library.separate_vizlets().is_empty());
    assert_eq!(library.vizlet(dot.vizlet.id()), Some(&dot.vizlet));
}

fn graph_reading(device: &DeviceIdentity) -> Graph {
    let mut graph = Graph::default();
    let signal = Signal {
        device: device.clone(),
        kind: SignalKind::Axis,
        number: NonZeroU16::MIN,
    };
    graph
        .add_node(
            NodeKind::Signal(signal),
            GraphPosition::default(),
            &Library::default(),
        )
        .unwrap();
    graph
}

#[test]
fn a_signal_stored_without_a_serial_takes_it_from_the_stick_on_its_path_only() {
    let stored = DeviceIdentity::new(0x3344, 0x83f4, None, "left");
    let left = DeviceIdentity::new(0x3344, 0x83f4, Some("A1"), "left");
    let right = DeviceIdentity::new(0x3344, 0x83f4, Some("B2"), "right");
    let graph = graph_reading(&stored);

    assert_eq!(graph.with_serials([&right].into_iter()), None);
    let updated = graph.with_serials([&right, &left].into_iter()).unwrap();

    assert_eq!(updated, graph_reading(&left));
    assert_eq!(updated.with_serials([&right, &left].into_iter()), None);
}

#[test]
fn a_deleted_vizlet_takes_its_own_items_and_their_files_with_it() {
    let folder = TempFolder::new();
    let stick = StickDot::new();
    let other = StickDot::new();
    let mut items = stick.items().to_vec();
    items.extend(other.items());
    save_all(&folder, &items);
    let mut opened = open(&folder);
    assert_eq!(folder.file_names().len(), 8);

    let removed = opened.library.remove_vizlet(stick.vizlet.id());
    for id in &removed {
        let owed = opened.folder.delete(*id);
        assert!(owed.is_empty(), "{owed:?}");
    }

    assert_eq!(removed.len(), 4);
    assert_eq!(removed.last(), Some(&ItemId::Vizlet(stick.vizlet.id())));
    assert!(opened.library.vizlet(stick.vizlet.id()).is_none());
    assert!(opened.library.synapse(stick.synapse.id()).is_none());
    assert!(opened.library.vizlet(other.vizlet.id()).is_some());
    assert!(opened.library.synapse(other.synapse.id()).is_some());
    let reopened = open(&folder);
    assert_eq!(
        folder.file_names().len(),
        4,
        "only the other Vizlet's files are left"
    );
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert!(
        opened.library.remove_vizlet(stick.vizlet.id()).is_empty(),
        "a Vizlet already deleted deletes nothing"
    );
}
