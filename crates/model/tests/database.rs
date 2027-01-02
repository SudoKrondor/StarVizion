//! The database: what is saved reads back exactly, each Vizlet has its own parts, a deleted one
//! leaves nothing behind, and nothing that cannot be read is ever written over (D77).

mod common;

use std::collections::HashSet;
use std::num::NonZeroU16;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use common::{StickDot, TempFolder};
use rusqlite::Connection;
use starvizion_model::{
    Anchor, Area, Autosave, BlendMode, Copies, Database, DatabaseError, Delays, DeviceIcon,
    DeviceIdentity, DeviceNaming, DeviceNode, Endpoint, Engram, Glia, Gradient, GradientKind,
    GradientOver, Graph, GraphPosition, GraphSize, HoloFrame, HoloFrameNode, Join,
    KINESIS_PROPERTIES, Kinesis, LIST_PROPERTIES, Length, Library, Local, Look, NodeId, NodeKind,
    OutlineAlign, OutlineStyle, PRESETS, Part, PartCounts, PinId, PluginNode, PluginState, Port,
    Preset, Rgba, RowInput, Saved, SavedCortex, SavedKind, SavedPlugin, Section, ShowKind,
    ShowWhen, SignalKind, SignalNaming, Size, Slots, SoundFile, StopAt, SwitchedOn, Synapse,
    Template, Transition, TransitionKind, Units, ValueType, VizletId, WholeHoloFrame, WholeVizlet,
    list_options,
};

/// Saved only when the Autosave stops.
const AT_THE_END: Delays = Delays {
    save: Duration::from_secs(3600),
    retry: Duration::from_secs(3600),
};

fn change(path: &Path, make: impl FnOnce(&Autosave)) {
    let database = Database::open(path).unwrap();
    let autosave = Autosave::start(database, AT_THE_END, |_| {}).unwrap();
    make(&autosave);
}

fn save(path: &Path, vizlets: &[&WholeVizlet]) {
    change(path, |autosave| {
        for vizlet in vizlets {
            autosave.vizlet_changed((*vizlet).clone());
        }
    });
}

fn read(path: &Path, vizlet: &WholeVizlet) -> WholeVizlet {
    let mut database = Database::open(path).unwrap();
    let read = database.read_vizlet(vizlet.vizlet.id()).unwrap();
    assert!(read.problems.is_empty(), "{:?}", read.problems);
    read.vizlet
}

fn with_on(vizlet: VizletId) -> SwitchedOn {
    let mut on = SwitchedOn::default();
    on.turn_on(vizlet);
    on
}

/// A Vizlet with everything a Vizlet can hold: every shape, two plugins, and each value that
/// is usually left as it is.
fn everything() -> WholeVizlet {
    let mut stick = StickDot::new();
    let synapse = &mut stick.synapse;
    synapse.locals.push(Local {
        name: "half".to_owned(),
        expression: "X / 2".to_owned(),
    });
    synapse.copies = Copies {
        on: true,
        text: "Dot * 4\n  Width = 40 * copy".to_owned(),
    };
    let length = |value, units| Length { value, units };
    synapse.area = Area {
        width: length(0.5, Units::Fit),
        height: length(120.5, Units::Pixels),
        x: length(-1.0, Units::Fit),
        y: length(7.0, Units::Pixels),
        anchor: Anchor { x: -1, y: 1 },
    };
    synapse.slots.set_formula("SynapseWidth", Some("X"));
    synapse.slots.color = Some("#FF0000FF".to_owned());
    synapse.slots.text = Some("\"it's\"".to_owned());
    synapse
        .slots
        .set_formula("OutlineStyle", Some("X > 0 ? Dotted : Solid"));
    synapse.slots.rows.push(RowInput {
        field: "X".to_owned(),
        input: synapse.inputs()[0].id(),
        inverted: true,
    });
    let mut whole = stick.whole();
    whole.vizlet.show_when = ShowWhen::new(ShowKind::HideWhile);
    for state in [state("youtube", "connected"), state("elite", "on_foot")] {
        whole.vizlet.show_when.set(&state, true);
    }
    let mut library = Library::default();
    library.load(whole.clone());
    let graph = &mut whole.vizlet.graph;
    let resized = graph.nodes()[1].id;
    let size = GraphSize {
        width: Some(240.5),
        height: Some(90.0),
    };
    graph.resize_node(resized, size).unwrap();
    let wider = GraphSize {
        width: Some(410.0),
        height: None,
    };
    let engram = graph.nodes()[0].id;
    graph.resize_node(engram, wider).unwrap();
    graph.vizlet_node_size = GraphSize {
        width: None,
        height: Some(333.25),
    };
    let at = GraphPosition { x: -5.5, y: 3.25 };
    graph.vizlet_node_position = at;
    let cortex = graph.cortexes()[0].id();
    graph.resize_cortex(cortex, wider);
    // A plugin with a switch on, a number set and a group folded, and one with nothing set.
    for plugin in [youtube_node(), PluginNode::new("twitch", "Twitch")] {
        graph
            .add_node(NodeKind::Plugin(plugin), at, &library)
            .unwrap();
    }
    for preset in PRESETS {
        let mut engram = Engram::new(preset.name(), preset, Look::solid(Rgba::WHITE));
        // WHY: the last option of each, which no new Engram starts on.
        for name in LIST_PROPERTIES {
            engram.set_in_synapse(name, true);
            engram.set_option(name, list_options(name).unwrap().last().unwrap());
        }
        // On an Audio only.
        let file = SoundFile::try_from("Air horn (2).mp3".to_owned()).unwrap();
        engram.set_sound_file(file);
        let kind = NodeKind::Engram(engram.id());
        graph.add_node(kind, at, &library).unwrap();
        whole.engrams.push(engram);
    }
    whole.kineses.push(with_a_kinesis(graph, &library));
    whole.glias.push(with_a_glia(graph, &library));
    with_another_device(graph);
    whole
}

/// Plugs a Kinesis with every value of its own into the first Synapse of `graph`.
fn with_a_kinesis(graph: &mut Graph, library: &Library) -> Kinesis {
    let mut kinesis = Kinesis::new("Swing");
    for (name, number) in KINESIS_PROPERTIES.into_iter().zip(1_u8..) {
        if let Some(value) = kinesis.value_mut(name) {
            *value = f64::from(number) / 4.0;
        }
    }
    kinesis.set_option("SlideFrom", "Top");
    kinesis.y_units = Units::Pixels;
    kinesis.set_in_synapse("PositionX", false);
    kinesis.set_in_synapse("PivotY", true);
    kinesis.leave_same_way = true;
    for property in ["FadeIn", "WaveSpeed", "SlideFrom"] {
        kinesis.set_in_synapse(property, true);
    }
    let at = GraphPosition { x: 1.0, y: 2.0 };
    let kind = NodeKind::Kinesis(kinesis.id());
    let node = graph.add_node(kind, at, library).unwrap();
    let mut nodes = graph.nodes().iter();
    let synapse = nodes.find(|node| matches!(node.kind, NodeKind::Synapse(_)));
    let socket = Endpoint {
        node: synapse.unwrap().id,
        port: Port::Kinesis,
    };
    let from = Endpoint {
        node,
        port: Port::Fixed,
    };
    graph.connect(from, socket, library).unwrap();
    assert_eq!(graph.kinesis_on(socket.node), Some(node));
    kinesis
}

/// Plugs a Glia with its opacity and its shadow on and every value set into the first Synapse of `graph`, its
/// DROP SHADOW folded and the whole node collapsed to its title bar.
fn with_a_glia(graph: &mut Graph, library: &Library) -> Glia {
    let mut glia = Glia::new("Faint");
    glia.outer_glow = 0.625;
    glia.outer_glow_colour = Some(Rgba::opaque(0x65, 0x43, 0x21));
    glia.outer_glow_size = 12.5;
    glia.opacity = 0.375;
    glia.edge_fade = 3.25;
    glia.inner_glow = 0.75;
    glia.inner_glow_colour = Rgba::opaque(0x24, 0x68, 0xAC);
    glia.inner_glow_size = 6.5;
    glia.shadow_blur = 9.5;
    glia.blur = 1.75;
    glia.blend_mode = BlendMode::Screen;
    glia.tint_amount = 0.125;
    glia.tint_colour = Rgba::opaque(0x13, 0x57, 0x9B);
    glia.pulse_amount = 0.5;
    glia.pulse_speed = 2.25;
    glia.flicker = 0.0625;
    glia.shadow_alpha = 0.25;
    glia.shadow_x = -3.5;
    glia.shadow_y = 7.0;
    glia.shadow_colour = Rgba::opaque(0x12, 0x34, 0x56);
    glia.gradient.amount = 0.875;
    glia.gradient.kind = GradientKind::Radial;
    glia.gradient.angle = 45.0;
    glia.gradient.over = GradientOver::Vizlet;
    glia.gradient.start = Rgba::WHITE;
    glia.gradient.end = Rgba::BLACK;
    glia.gradient.add_stop(0.25);
    glia.gradient.move_stop(StopAt::Middle(1), 0.75);
    // So the numbers left are not their places in the list.
    glia.gradient.remove_stop(StopAt::Middle(2));
    for property in [
        "Opacity",
        "ShadowAlpha",
        "ShadowX",
        "ShadowColour",
        "Gradient",
    ] {
        glia.set_in_synapse(property, true);
    }
    let at = GraphPosition { x: 3.0, y: 4.0 };
    let node = graph
        .add_node(NodeKind::Glia(glia.id()), at, library)
        .unwrap();
    graph.toggle_section(node, Section::Blending).unwrap();
    graph.toggle_section(node, Section::Node).unwrap();
    graph.toggle_section(node, Section::WhenPressed).unwrap();
    graph.toggle_section(node, Section::Area).unwrap();
    graph.toggle_section(node, Section::Copies).unwrap();
    let mut nodes = graph.nodes().iter();
    let synapse = nodes.find(|node| matches!(node.kind, NodeKind::Synapse(_)));
    let socket = Endpoint {
        node: synapse.unwrap().id,
        port: Port::Glia,
    };
    let from = Endpoint {
        node,
        port: Port::Fixed,
    };
    graph.connect(from, socket, library).unwrap();
    assert_eq!(graph.glia_on(socket.node), Some(node));
    glia
}

/// Puts another device in the place of the stick, its one line matched by hand and a Signal named.
fn with_another_device(graph: &mut Graph) {
    let mut nodes = graph.nodes().iter();
    let stick = nodes.find(|node| matches!(node.kind, NodeKind::Device(_)));
    let stick = stick.unwrap().id;
    let other = DeviceIdentity::new(0x3344, 0x0194, None, "my port");
    graph.change_device(stick, &DeviceNode::new(other, "Panel", 0, 2));
    let axis = graph.lines_to_match(stick)[0].1.clone();
    assert_eq!((axis.name.as_str(), axis.now), ("Roll", None));
    assert!(graph.set_match(stick, axis.id, NonZeroU16::new(2)));
    graph.device_mut(stick).unwrap().signals = vec![SignalNaming {
        kind: SignalKind::Button,
        number: NonZeroU16::MIN,
        name: "Gear".to_owned(),
    }];
}

#[test]
fn every_part_of_a_vizlet_reads_back_exactly_as_it_was_saved() {
    let folder = TempFolder::new();
    let whole = everything();
    save(&folder.database(), &[&whole]);
    assert_eq!(read(&folder.database(), &whole), whole);

    // Saved over itself, with a node and its wires gone.
    let mut whole = whole;
    let bar = whole.engrams.remove(0);
    let graph = &mut whole.vizlet.graph;
    let node = graph
        .nodes()
        .iter()
        .find(|node| node.kind == NodeKind::Engram(bar.id()))
        .unwrap()
        .id;
    graph.remove_node(node).unwrap();
    save(&folder.database(), &[&whole]);
    assert_eq!(read(&folder.database(), &whole), whole);
}

#[test]
fn a_wire_from_a_trigger_reads_back_with_the_item_it_had() {
    let folder = TempFolder::new();
    let mut whole = everything();
    let mut library = Library::default();
    let mut lamp = Synapse::new("Lamp");
    let on = lamp.add_input("On", ValueType::Boolean);
    library.insert_synapse(lamp.clone());
    library.load(whole.clone());
    let graph = &mut whole.vizlet.graph;
    let at = GraphPosition { x: 1.0, y: 2.0 };
    let youtube = graph
        .add_node(NodeKind::Plugin(youtube_node()), at, &library)
        .unwrap();
    let node = graph
        .add_node(NodeKind::Synapse(lamp.id()), at, &library)
        .unwrap();
    let node_kept = youtube_node();
    let mut triggers = node_kept.triggers();
    let (id, _) = triggers.find(|(_, item)| *item == "chat.showing").unwrap();
    let from = Endpoint {
        node: youtube,
        port: Port::Trigger(id),
    };
    let to = Endpoint {
        node,
        port: Port::Pin(on),
    };
    graph.connect(from, to, &library).unwrap();
    whole.synapses.push(lamp);

    save(&folder.database(), &[&whole]);

    let read = read(&folder.database(), &whole);
    assert_eq!(read, whole);
    let (_, item) = read.vizlet.graph.trigger_at(from).unwrap();
    assert_eq!(item, "chat.showing");
}

#[test]
fn the_order_of_what_a_vizlet_shows_survives_a_restart() {
    let folder = TempFolder::new();
    let mut whole = everything();
    let mut library = Library::default();
    library.load(whole.clone());
    let graph = &mut whole.vizlet.graph;
    let engrams: Vec<NodeId> = graph
        .nodes()
        .iter()
        .filter(|node| matches!(node.kind, NodeKind::Engram(_)))
        .map(|node| node.id)
        .take(3)
        .collect();
    for &engram in &engrams {
        graph.add_layer(engram, &library).unwrap();
    }
    assert!(graph.move_layer(engrams[2], 0));
    let order = graph.layers().to_vec();
    assert_eq!(order.len(), 4, "the Synapse and three Engrams");

    save(&folder.database(), &[&whole]);

    let read = read(&folder.database(), &whole);
    assert_eq!(read.vizlet.graph.layers(), order);
    assert_eq!(read.copy("A copy").vizlet.graph.layers(), order);
}

#[test]
fn a_vizlet_from_before_loses_its_neuronode_and_opens_with_the_rest() {
    let folder = TempFolder::new();
    let path = &folder.database();
    let stick = StickDot::new();
    save(path, &[&stick.whole()]);
    let connection = rusqlite::Connection::open(path).unwrap();
    connection.execute_batch(BEFORE_NO_NEURONODES).unwrap();
    connection
        .execute_batch(
            "UPDATE nodes SET layer = NULL;
             INSERT INTO nodes (item_id, number, kind, part_id, name, x, y, rows_view, layer)
                 SELECT id, 99, 'neuronode', 'a-neuronode', 'Stick Dot', 200, 10, 'all', 0 FROM items;
             INSERT INTO neuronodes SELECT id, 99, 1 FROM items;
             INSERT INTO wires (item_id, position, from_node, from_port, to_node, to_port)
                 SELECT item_id, 99, number, 'fixed', 99, 'fixed' FROM nodes WHERE kind = 'synapse';
             INSERT INTO items (id, section, kind, name, created_at, changed_at)
                 VALUES ('a-card', 'library', 'neuronode', 'Stick Dot', '', '');",
        )
        .unwrap();
    drop(connection);

    let mut before = stick.whole();
    before
        .vizlet
        .graph
        .set_layers(Vec::new(), &Library::default())
        .unwrap();
    let after = read(path, &stick.whole());
    assert_eq!(after, before, "every other node, and nothing on its list");
    assert!(Database::open(path).unwrap().saved().unwrap().is_empty());
}

#[test]
fn two_vizlets_each_have_their_own_xy_position() {
    let folder = TempFolder::new();
    let left = StickDot::new();
    let mut right = StickDot::new();
    right.vizlet.name = "Right".to_owned();
    assert_eq!(left.synapse.name, right.synapse.name);
    save(&folder.database(), &[&left.whole(), &right.whole()]);

    right.synapse.slots.set_formula("PositionX", Some("-X"));
    save(&folder.database(), &[&right.whole()]);

    assert_eq!(read(&folder.database(), &left.whole()), left.whole());
    assert_eq!(read(&folder.database(), &right.whole()), right.whole());
}

#[test]
fn two_vizlets_can_take_each_others_names_between_two_saves() {
    let folder = TempFolder::new();
    let mut left = StickDot::new();
    let mut right = StickDot::new();
    left.vizlet.name = "Left".to_owned();
    right.vizlet.name = "Right".to_owned();
    save(&folder.database(), &[&left.whole(), &right.whole()]);

    std::mem::swap(&mut left.vizlet.name, &mut right.vizlet.name);
    save(&folder.database(), &[&left.whole(), &right.whole()]);

    assert_eq!(read(&folder.database(), &left.whole()).vizlet.name, "Right");
    assert_eq!(read(&folder.database(), &right.whole()).vizlet.name, "Left");
}

/// How many rows each table has that a Vizlet writes to.
fn rows_of_vizlets(path: &Path) -> Vec<(String, u32)> {
    let connection = Connection::open(path).unwrap();
    let mut tables = connection
        .prepare(
            "SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%' \
             AND name NOT IN ('about', 'upgrades', 'devices', 'signal_names')",
        )
        .unwrap();
    let tables: Vec<String> = tables
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let count = |table: &String| {
        let query = format!("SELECT count(*) FROM {table}");
        connection.query_row(&query, [], |row| row.get(0)).unwrap()
    };
    tables
        .iter()
        .map(|table| (table.clone(), count(table)))
        .collect()
}

#[test]
fn a_deleted_vizlet_stays_deleted_and_leaves_no_part_behind() {
    let folder = TempFolder::new();
    let whole = everything();
    let id = whole.vizlet.id();
    let mut racing = HoloFrame::new("Racing");
    racing.put_in(id);
    racing.put_plugin_in("youtube", None);
    change(&folder.database(), |autosave| {
        autosave.vizlet_changed(whole.clone());
        autosave.holoframe_changed(racing.clone());
        autosave.switched_on_changed(with_on(id));
        autosave.picture_changed(id, vec![1]);
    });
    let filled = rows_of_vizlets(&folder.database());
    assert!(filled.iter().all(|(_, rows)| *rows > 0), "{filled:?}");

    change(&folder.database(), |autosave| {
        autosave.vizlet_changed(whole.clone());
        autosave.delete(id);
        autosave.delete(racing.id());
    });

    let left = rows_of_vizlets(&folder.database());
    assert!(left.iter().all(|(_, rows)| *rows == 0), "{left:?}");
}

#[test]
fn holoframes_read_back_with_their_vizlets_in_order_and_what_is_on() {
    let folder = TempFolder::new();
    let path = &folder.database();
    let [stick, throttle] = [(); 2].map(|()| StickDot::new());
    let (first, second) = (throttle.vizlet.id(), stick.vizlet.id());
    let mut throttle = throttle.whole();
    throttle.vizlet.name = "Throttle".to_owned();
    let mut racing = HoloFrame::new("Racing");
    racing.put_in(first);
    racing.put_in(second);
    let moved = GraphPosition { x: -40.5, y: 300.0 };
    for plugin in ["elite", "youtube"] {
        racing.put_plugin_in(plugin, None);
    }
    let elite = HoloFrameNode::Plugin("elite".to_owned());
    for node in [
        HoloFrameNode::HoloFrame,
        elite,
        HoloFrameNode::Vizlet(second),
    ] {
        racing.move_node(&node, moved);
    }
    racing.show_when.kind = ShowKind::ShowWhile;
    for state in [state("youtube", "connected"), state("elite", "star_map")] {
        racing.show_when.set(&state, true);
    }
    let flight = HoloFrame::new("Flight");
    let mut on = with_on(second);
    on.turn_holoframe_on(&racing);
    change(path, |autosave| {
        autosave.holoframe_changed(racing.clone());
        autosave.holoframe_changed(flight.clone());
        autosave.vizlet_changed(stick.whole());
        autosave.vizlet_changed(throttle.clone());
        autosave.switched_on_changed(on.clone());
    });

    let database = Database::open(path).unwrap();
    let there = database.holoframes().unwrap();
    assert_eq!(there, [flight.clone(), racing.clone()], "by name");
    assert_eq!(database.switched_on().unwrap(), on);
    drop(database);

    // Two take each other's names, a Vizlet is saved again, and one goes.
    let (mut racing, mut flight) = (racing, flight);
    std::mem::swap(&mut racing.name, &mut flight.name);
    racing.take_plugin_out("youtube");
    change(path, |autosave| {
        autosave.holoframe_changed(racing.clone());
        autosave.holoframe_changed(flight.clone());
        autosave.vizlet_changed(stick.whole());
        autosave.delete(first);
    });

    let database = Database::open(path).unwrap();
    racing.take_out(first);
    let there = database.holoframes().unwrap();
    assert_eq!(there, [racing.clone(), flight.clone()]);
    let on = database.switched_on().unwrap();
    assert_eq!(on.vizlets(), [second]);
    assert!(on.has_holoframe(racing.id()), "saving it leaves it on");
    drop(database);

    change(path, |autosave| autosave.delete(racing.id()));
    let database = Database::open(path).unwrap();
    assert_eq!(database.holoframes().unwrap(), [flight]);
    assert_eq!(database.summaries().unwrap().len(), 1, "its Vizlet stays");
}

#[test]
fn a_vizlet_that_was_on_before_there_were_holoframes_is_the_users() {
    let folder = TempFolder::new();
    let path = &folder.database();
    let stick = StickDot::new();
    let id = stick.vizlet.id();
    change(path, |autosave| {
        autosave.vizlet_changed(stick.whole());
        autosave.switched_on_changed(with_on(id));
    });
    let connection = Connection::open(path).unwrap();
    connection.execute_batch(BEFORE_NO_NEURONODES).unwrap();
    drop(connection);

    let database = Database::open(path).unwrap();
    assert_eq!(database.switched_on().unwrap(), with_on(id));
    assert_eq!(database.holoframes().unwrap(), []);
}

#[test]
fn a_node_that_cannot_be_read_is_reported_and_kept_as_it_is() {
    let folder = TempFolder::new();
    let path = folder.database();
    let stick = StickDot::new();
    save(&path, &[&stick.whole()]);
    let connection = Connection::open(&path).unwrap();
    connection
        .execute("UPDATE engrams SET shape = 'hypercube'", [])
        .unwrap();

    let mut database = Database::open(&path).unwrap();
    let mut read = database.read_vizlet(stick.vizlet.id()).unwrap();
    assert_eq!(read.problems.len(), 1, "{:?}", read.problems);
    assert!(
        read.problems[0].contains("Orange Bar"),
        "{:?}",
        read.problems
    );
    assert!(
        read.problems[0].contains("hypercube"),
        "{:?}",
        read.problems
    );
    let graph = &read.vizlet.vizlet.graph;
    assert_eq!(graph.nodes().len(), stick.vizlet.graph.nodes().len() - 1);
    assert_eq!(graph.wires().len(), stick.vizlet.graph.wires().len() - 1);

    // The Vizlet is changed and saved without it; then the Engram is mended.
    read.vizlet.vizlet.name = "Renamed".to_owned();
    let autosave = Autosave::start(database, AT_THE_END, |_| {}).unwrap();
    autosave.vizlet_changed(read.vizlet);
    drop(autosave);
    connection
        .execute("UPDATE engrams SET shape = 'rectangle'", [])
        .unwrap();

    let mut database = Database::open(&path).unwrap();
    let mended = database.read_vizlet(stick.vizlet.id()).unwrap();
    assert!(mended.problems.is_empty(), "{:?}", mended.problems);
    assert_eq!(mended.vizlet.vizlet.name, "Renamed");
    assert_eq!(mended.vizlet.engrams, [stick.engram]);
    let wires = mended.vizlet.vizlet.graph.wires();
    assert_eq!(wires.len(), stick.vizlet.graph.wires().len());
}

#[test]
fn a_damaged_database_is_refused_and_can_be_set_aside_as_it_is() {
    let folder = TempFolder::new();
    let path = folder.database();
    let damaged = "not a database at all, ".repeat(100);
    std::fs::write(&path, &damaged).unwrap();

    assert!(matches!(
        Database::open(&path),
        Err(DatabaseError::Damaged(_))
    ));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), damaged);

    let aside = Database::set_aside(&path).unwrap();
    assert_eq!(std::fs::read_to_string(aside).unwrap(), damaged);
    let new = Database::open(&path).unwrap();
    assert!(new.summaries().unwrap().is_empty());
}

#[test]
fn a_database_from_a_newer_starvizion_is_refused_and_left_as_it_is() {
    let folder = TempFolder::new();
    let path = folder.database();
    let stick = StickDot::new();
    save(&path, &[&stick.whole()]);
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "INSERT INTO upgrades VALUES ('9999__later', 'later'); \
             UPDATE about SET app_version = '7.0.0'",
        )
        .unwrap();

    let refused = Database::open(&path).unwrap_err();

    let app_version = "7.0.0".to_owned();
    assert_eq!(refused, DatabaseError::NewerVersion { app_version });
}

fn state(plugin: &str, state: &str) -> PluginState {
    PluginState {
        plugin: plugin.to_owned(),
        state: state.to_owned(),
    }
}

/// Takes back what the scripts that brought HoloFrames, gave Text its direction and a Synapse its size and place,
/// and that took the NeuroNodes away, did to the tables.
const BEFORE_NO_NEURONODES: &str = "
    DROP TABLE holoframe_plugins;
    DROP TABLE show_states;
    CREATE TABLE vizlet_modes (
        item_id  TEXT    NOT NULL REFERENCES items (id) ON DELETE CASCADE,
        position INTEGER NOT NULL,
        mode     TEXT    NOT NULL,
        PRIMARY KEY (item_id, position)
    ) STRICT;
    DELETE FROM upgrades WHERE name = '0044__show_when';
    DROP INDEX items_by_inside;
    ALTER TABLE items DROP COLUMN inside;
    ALTER TABLE items DROP COLUMN name_inside;
    DELETE FROM upgrades WHERE name = '0042__inside_a_holoframe';
    DELETE FROM upgrades WHERE name = '0041__holoframe_places';
    DROP TABLE holoframe_vizlets;
    DROP TABLE holoframes;
    DELETE FROM upgrades WHERE name = '0047__follow_holoframe';
    DELETE FROM upgrades WHERE name = '0040__holoframes';
    ALTER TABLE engrams DROP COLUMN direction;
    DELETE FROM upgrades WHERE name = '0039__text_direction';
    ALTER TABLE synapses DROP COLUMN width;
    ALTER TABLE synapses DROP COLUMN width_units;
    ALTER TABLE synapses DROP COLUMN height;
    ALTER TABLE synapses DROP COLUMN height_units;
    ALTER TABLE synapses DROP COLUMN x;
    ALTER TABLE synapses DROP COLUMN x_units;
    ALTER TABLE synapses DROP COLUMN y;
    ALTER TABLE synapses DROP COLUMN y_units;
    ALTER TABLE synapses DROP COLUMN anchor_x;
    ALTER TABLE synapses DROP COLUMN anchor_y;
    DELETE FROM upgrades WHERE name = '0038__synapse_area';
    DELETE FROM upgrades WHERE name = '0037__no_neuronodes';
    CREATE TABLE neuronodes (
        item_id TEXT    NOT NULL,
        node    INTEGER NOT NULL,
        shown   INTEGER NOT NULL CHECK (shown IN (0, 1)),
        PRIMARY KEY (item_id, node),
        FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
    ) STRICT;
";

/// Takes back what the script for the lock between Width and Height did to the tables.
const BEFORE_LOCK: &str = "
    ALTER TABLE windows DROP COLUMN transition;
    ALTER TABLE windows DROP COLUMN transition_seconds;
    DELETE FROM upgrades WHERE name = '0043__transition';
    ALTER TABLE windows DROP COLUMN outline;
    DELETE FROM upgrades WHERE name = '0029__window_outline';
    ALTER TABLE engrams DROP COLUMN sound_file;
    DELETE FROM upgrades WHERE name = '0034__audio';
    ALTER TABLE engrams DROP COLUMN grid_style;
    ALTER TABLE engrams DROP COLUMN grid_size;
    DELETE FROM upgrades WHERE name = '0028__grid';
    ALTER TABLE kineses DROP COLUMN leave_same_way;
    DELETE FROM upgrades WHERE name = '0022__effects_by_value';
    ALTER TABLE synapses DROP COLUMN copies_on;
    ALTER TABLE synapses DROP COLUMN copies_text;
    DELETE FROM upgrades WHERE name = '0021__copies';
    ALTER TABLE engrams DROP COLUMN sizes_locked;
    ALTER TABLE engrams DROP COLUMN locked_width;
    ALTER TABLE engrams DROP COLUMN locked_height;
    ALTER TABLE engrams DROP COLUMN following_size;
    DELETE FROM upgrades WHERE name = '0020__size_lock';
";

/// Takes back what the script for the Glia's blend mode, tint, pulse and flicker did to the tables.
const BEFORE_BLEND: &str = "
    ALTER TABLE glias DROP COLUMN gradient_over;
    DELETE FROM upgrades WHERE name = '0031__gradient_over';
    DELETE FROM folded_sections WHERE section IN ('tint', 'pulse');
    ALTER TABLE glias DROP COLUMN blend_mode;
    ALTER TABLE glias DROP COLUMN tint_amount;
    ALTER TABLE glias DROP COLUMN tint_colour;
    ALTER TABLE glias DROP COLUMN pulse_amount;
    ALTER TABLE glias DROP COLUMN pulse_speed;
    ALTER TABLE glias DROP COLUMN flicker;
    DELETE FROM upgrades WHERE name = '0030__glia_blend_tint_pulse';
";

/// Takes back what the scripts for the Glia's gradient, its glow and its soft effects did to the tables; the
/// Glias saved have no glow and no soft effects.
const BEFORE_GRADIENT: &str = "
    ALTER TABLE glias DROP COLUMN gradient_over;
    DELETE FROM upgrades WHERE name = '0031__gradient_over';
    DELETE FROM folded_sections WHERE section IN ('tint', 'pulse');
    ALTER TABLE glias DROP COLUMN blend_mode;
    ALTER TABLE glias DROP COLUMN tint_amount;
    ALTER TABLE glias DROP COLUMN tint_colour;
    ALTER TABLE glias DROP COLUMN pulse_amount;
    ALTER TABLE glias DROP COLUMN pulse_speed;
    ALTER TABLE glias DROP COLUMN flicker;
    DELETE FROM upgrades WHERE name = '0030__glia_blend_tint_pulse';
    DELETE FROM folded_sections WHERE section = 'edge_fade';
    UPDATE folded_sections SET section = 'glow' WHERE section = 'outer_glow';
    ALTER TABLE glias RENAME COLUMN outer_glow TO glow;
    ALTER TABLE glias RENAME COLUMN outer_glow_colour TO glow_colour;
    ALTER TABLE glias RENAME COLUMN outer_glow_size TO glow_size;
    DELETE FROM upgrades WHERE name = '0027__outer_glow';
    DELETE FROM folded_sections WHERE section IN ('inner_glow', 'blur');
    ALTER TABLE glias DROP COLUMN edge_fade;
    ALTER TABLE glias DROP COLUMN inner_glow;
    ALTER TABLE glias DROP COLUMN inner_glow_colour;
    ALTER TABLE glias DROP COLUMN inner_glow_size;
    ALTER TABLE glias DROP COLUMN shadow_blur;
    ALTER TABLE glias DROP COLUMN blur;
    DELETE FROM upgrades WHERE name = '0026__glia_soft_effects';
    DELETE FROM folded_sections WHERE section = 'glow';
    ALTER TABLE glias DROP COLUMN glow;
    ALTER TABLE glias DROP COLUMN glow_colour;
    ALTER TABLE glias DROP COLUMN glow_size;
    ALTER TABLE engrams ADD COLUMN glow REAL NOT NULL DEFAULT 0.5;
    ALTER TABLE engrams ADD COLUMN glow_colour TEXT NOT NULL DEFAULT '#FFFFFFFF';
    ALTER TABLE engrams ADD COLUMN edge_fade REAL NOT NULL DEFAULT 0;
    ALTER TABLE engrams ADD COLUMN edge_line REAL NOT NULL DEFAULT 0;
    ALTER TABLE engrams ADD COLUMN edge_colour TEXT NOT NULL DEFAULT '#000000FF';
    DELETE FROM upgrades WHERE name = '0025__glia_glow';
    DELETE FROM folded_sections
    WHERE section = 'gradient' AND (item_id, node) IN (SELECT item_id, node FROM synapses);
    DELETE FROM upgrades WHERE name = '0024__gradient_in_synapse';
    ALTER TABLE glias DROP COLUMN gradient_amount;
    ALTER TABLE glias DROP COLUMN gradient_kind;
    ALTER TABLE glias DROP COLUMN gradient_angle;
    ALTER TABLE glias DROP COLUMN gradient_start;
    ALTER TABLE glias DROP COLUMN gradient_end;
    DROP TABLE glia_gradient_stops;
    CREATE TABLE engram_gradient_stops (
        item_id TEXT NOT NULL, node INTEGER NOT NULL, position INTEGER NOT NULL,
        at REAL NOT NULL, colour TEXT NOT NULL,
        PRIMARY KEY (item_id, node, position),
        FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
    ) STRICT;
    DELETE FROM upgrades WHERE name = '0023__glia_gradient';
";

/// Takes back what the script for the Glia's shadow did to the tables; the Engrams saved have no
/// shadow.
const BEFORE_SHADOW: &str = "
    ALTER TABLE engrams ADD COLUMN shadow_x REAL;
    ALTER TABLE engrams ADD COLUMN shadow_y REAL;
    ALTER TABLE engrams ADD COLUMN shadow_colour TEXT;
    ALTER TABLE glias DROP COLUMN shadow_alpha;
    ALTER TABLE glias DROP COLUMN shadow_x;
    ALTER TABLE glias DROP COLUMN shadow_y;
    ALTER TABLE glias DROP COLUMN shadow_colour;
    DELETE FROM upgrades WHERE name = '0017__glia_shadow';
";

/// Takes back what the scripts for Glia and its shadow did to the tables; the Vizlets saved have
/// none.
const BEFORE_GLIA: &str = "
    ALTER TABLE engrams ADD COLUMN shadow_x REAL;
    ALTER TABLE engrams ADD COLUMN shadow_y REAL;
    ALTER TABLE engrams ADD COLUMN shadow_colour TEXT;
    DELETE FROM upgrades WHERE name = '0017__glia_shadow';
    DROP TABLE glia_in_synapse;
    DROP TABLE glias;
    ALTER TABLE engrams ADD COLUMN opacity REAL NOT NULL DEFAULT 1;
    DELETE FROM upgrades WHERE name = '0016__glia';
";

/// Takes back what the scripts for a Path's bends and breaks, Glia and its shadow, Kinesis effects and
/// Plugin nodes did to the tables; the Vizlets saved have none of them.
const BEFORE_PLUGINS: &str = "
    ALTER TABLE items DROP COLUMN description;
    ALTER TABLE about DROP COLUMN templates;
    DELETE FROM upgrades WHERE name = '0036__templates';
    ALTER TABLE cortexes DROP COLUMN width;
    ALTER TABLE cortexes DROP COLUMN height;
    DELETE FROM upgrades WHERE name = '0035__cortex_size';
    DROP TABLE plugin_picks_off;
    DELETE FROM upgrades WHERE name = '0033__plugin_picks';
    DROP TABLE plugin_triggers;
    DELETE FROM upgrades WHERE name = '0032__plugin_triggers';
    ALTER TABLE windows DROP COLUMN transition;
    ALTER TABLE windows DROP COLUMN transition_seconds;
    DELETE FROM upgrades WHERE name = '0043__transition';
    ALTER TABLE windows DROP COLUMN outline;
    DELETE FROM upgrades WHERE name = '0029__window_outline';
    ALTER TABLE engrams DROP COLUMN sound_file;
    DELETE FROM upgrades WHERE name = '0034__audio';
    ALTER TABLE engrams DROP COLUMN grid_style;
    ALTER TABLE engrams DROP COLUMN grid_size;
    DELETE FROM upgrades WHERE name = '0028__grid';
    ALTER TABLE kineses DROP COLUMN leave_same_way;
    DELETE FROM upgrades WHERE name = '0022__effects_by_value';
    ALTER TABLE synapses DROP COLUMN copies_on;
    ALTER TABLE synapses DROP COLUMN copies_text;
    DELETE FROM upgrades WHERE name = '0021__copies';
    ALTER TABLE engrams DROP COLUMN sizes_locked;
    ALTER TABLE engrams DROP COLUMN locked_width;
    ALTER TABLE engrams DROP COLUMN locked_height;
    ALTER TABLE engrams DROP COLUMN following_size;
    DELETE FROM upgrades WHERE name = '0020__size_lock';
    ALTER TABLE kineses DROP COLUMN slide_in;
    ALTER TABLE kineses DROP COLUMN slide_from;
    ALTER TABLE kineses DROP COLUMN shake;
    ALTER TABLE kineses DROP COLUMN scroll_long;
    DELETE FROM upgrades WHERE name = '0019__kinesis_effects_second';
    ALTER TABLE engrams ADD COLUMN shadow_x REAL;
    ALTER TABLE engrams ADD COLUMN shadow_y REAL;
    ALTER TABLE engrams ADD COLUMN shadow_colour TEXT;
    DELETE FROM upgrades WHERE name = '0017__glia_shadow';
    DROP TABLE glia_in_synapse;
    DROP TABLE glias;
    ALTER TABLE engrams ADD COLUMN opacity REAL NOT NULL DEFAULT 1;
    DELETE FROM upgrades WHERE name = '0016__glia';
    ALTER TABLE kineses DROP COLUMN typewriter;
    ALTER TABLE kineses DROP COLUMN fade_in;
    ALTER TABLE kineses DROP COLUMN wave;
    ALTER TABLE kineses DROP COLUMN wave_speed;
    DELETE FROM upgrades WHERE name = '0015__kinesis_effects';
    DROP TABLE plugin_node_items;
    DROP TABLE folded_plugin_groups;
    DROP TABLE plugin_nodes;
    CREATE TABLE source_fields (
        item_id TEXT NOT NULL, node INTEGER NOT NULL, source TEXT NOT NULL,
        field TEXT NOT NULL, showing_seconds INTEGER, history_lines INTEGER,
        PRIMARY KEY (item_id, node),
        FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
    ) STRICT;
    DELETE FROM upgrades WHERE name = '0014__plugin_nodes';
    ALTER TABLE engram_points DROP COLUMN bend;
    ALTER TABLE engram_points DROP COLUMN after_break;
    DELETE FROM upgrades WHERE name = '0018__path_bends_and_breaks';
";

/// Takes back what the script for Kinesis did to the tables; the Vizlets saved have none.
const BEFORE_KINESIS: &str = "
    ALTER TABLE engrams DROP COLUMN outline_align;
    ALTER TABLE engrams DROP COLUMN outline_style;
    ALTER TABLE engrams DROP COLUMN dash_spacing;
    ALTER TABLE engrams DROP COLUMN formula;
    ALTER TABLE engram_settings DROP COLUMN position;
    ALTER TABLE vizlets DROP COLUMN node_width;
    ALTER TABLE vizlets DROP COLUMN node_height;
    ALTER TABLE engram_points DROP COLUMN x_formula;
    ALTER TABLE engram_points DROP COLUMN y_formula;
    DROP TABLE kinesis_in_synapse;
    DROP TABLE kineses;
    ALTER TABLE synapses ADD COLUMN x_units TEXT NOT NULL DEFAULT 'fit';
    ALTER TABLE synapses ADD COLUMN y_units TEXT NOT NULL DEFAULT 'fit';
    ALTER TABLE engrams ADD COLUMN anchor_x REAL NOT NULL DEFAULT 0;
    ALTER TABLE engrams ADD COLUMN anchor_y REAL NOT NULL DEFAULT 0;
    ALTER TABLE engrams ADD COLUMN pivot_x REAL;
    ALTER TABLE engrams ADD COLUMN pivot_y REAL;
    DELETE FROM upgrades WHERE name > '0009';
";

/// `whole` as layout 3 had it: no switches, and the usual rows shown on every node.
fn save_in_layout_3(path: &Path, whole: &WholeVizlet) {
    save(path, &[whole]);
    let connection = Connection::open(path).unwrap();
    connection.execute_batch(BEFORE_GRADIENT).unwrap();
    connection.execute_batch(BEFORE_NO_NEURONODES).unwrap();
    connection.execute_batch(BEFORE_PLUGINS).unwrap();
    connection.execute_batch(BEFORE_KINESIS).unwrap();
    connection
        .execute_batch(
            "ALTER TABLE engram_settings DROP COLUMN formula;
             DROP TABLE engram_in_synapse;
             CREATE TABLE synapse_outputs (
                 item_id TEXT NOT NULL, node INTEGER NOT NULL, position INTEGER NOT NULL,
                 pin INTEGER NOT NULL, name TEXT NOT NULL, value_type TEXT NOT NULL,
                 formula TEXT NOT NULL,
                 PRIMARY KEY (item_id, node, position),
                 FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
             ) STRICT;
             UPDATE nodes SET rows_view = 'usual';
             UPDATE engrams SET shape = 'text', preset = 'Text' WHERE shape = 'text_box';
             DROP TABLE replaced_signals;
             DROP TABLE replaced_devices;
             ALTER TABLE device_nodes DROP COLUMN replacement;
             DROP TABLE pictures;
             DELETE FROM upgrades WHERE name > '0004';",
        )
        .unwrap();
}

/// `whole` as layout 1 had it: one colour with its alpha, an outline only without a fill, and a
/// node for each Signal.
fn save_in_layout_1(path: &Path, whole: &WholeVizlet) {
    save_in_layout_3(path, whole);
    let connection = Connection::open(path).unwrap();
    connection
        .execute_batch(
            "DROP TABLE folded_sections;
             DROP TABLE device_nodes;
             DROP TABLE device_node_signals;
             DROP TABLE open_button_groups;
             ALTER TABLE devices DROP COLUMN model;
             ALTER TABLE devices DROP COLUMN icon;
             CREATE TABLE signals (
                 item_id TEXT NOT NULL, node INTEGER NOT NULL, vendor_id INTEGER NOT NULL,
                 product_id INTEGER NOT NULL, serial TEXT, path TEXT NOT NULL,
                 kind TEXT NOT NULL, number INTEGER NOT NULL,
                 PRIMARY KEY (item_id, node),
                 FOREIGN KEY (item_id, node) REFERENCES nodes (item_id, number) ON DELETE CASCADE
             ) STRICT;
             INSERT INTO signals SELECT item_id, number, 1, 2, NULL, 'a', 'axis', 1
                 FROM nodes WHERE kind = 'device';
             UPDATE nodes SET kind = 'signal' WHERE kind = 'device';
             UPDATE wires SET from_port = 'fixed', from_pin = NULL WHERE from_port = 'axis';
             ALTER TABLE engrams DROP COLUMN fill_alpha;
             ALTER TABLE engrams DROP COLUMN outline;
             ALTER TABLE engrams DROP COLUMN outline_colour;
             ALTER TABLE engrams DROP COLUMN outline_alpha;
             UPDATE engrams SET colour = '#4090C080';
             DELETE FROM upgrades WHERE name <> '0001__first_tables';",
        )
        .unwrap();
}

fn copies(path: &Path) -> Vec<String> {
    let mut copies: Vec<String> = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("starvizion-copy-"))
        .collect();
    copies.sort();
    copies
}

#[test]
fn an_engram_of_layout_1_looks_the_same_after_the_upgrade_and_a_copy_is_kept() {
    for fill in [true, false] {
        let folder = TempFolder::new();
        let path = folder.database();
        let mut stick = StickDot::new();
        stick.engram.look = Look::solid(Rgba::WHITE);
        stick.engram.look.fill = fill;
        let whole = stick.whole();
        save_in_layout_1(&path, &whole);
        for n in 0..4 {
            let old = format!("starvizion-copy-2020-01-0{n}-000000000-layout-1.db");
            std::fs::write(path.with_file_name(old), "").unwrap();
        }

        let upgraded = read(&path, &whole);

        let look = &upgraded.engrams[0].look;
        let blue = Rgba::opaque(0x40, 0x90, 0xC0);
        assert_eq!(look.color, blue);
        assert_eq!((look.fill, look.outline), (fill, !fill));
        assert_eq!(look.outline_color, None);
        assert_eq!(look.fill_alpha, 128.0 / 255.0);
        assert_eq!(look.outline_alpha, 128.0 / 255.0);
        // The Signal's node went with its wire (layout 3), and nothing else did.
        let mut without_signal = whole.vizlet.graph.clone();
        let signal = without_signal.nodes()[0].id;
        without_signal.remove_node(signal).unwrap();
        let graph = &upgraded.vizlet.graph;
        assert_eq!(graph.wires(), without_signal.wires());
        assert_eq!(graph.nodes().len(), without_signal.nodes().len());

        let copies = copies(&path);
        assert_eq!(copies.len(), 3, "{copies:?}");
        assert!(copies[0].contains("2020-01-02"), "{copies:?}");
        let copy = Connection::open(path.with_file_name(&copies[2])).unwrap();
        let colour: String = copy
            .query_row("SELECT colour FROM engrams", [], |row| row.get(0))
            .unwrap();
        assert_eq!(colour, "#4090C080", "the copy is as it was");
    }
}

/// A Synapse with `inputs` numbers, and its Engram input.
fn synapse_with(name: &str, inputs: &[&str]) -> (Synapse, Vec<PinId>, PinId) {
    let mut synapse = Synapse::new(name);
    let inputs = inputs
        .iter()
        .map(|input| synapse.add_input(input, ValueType::Number))
        .collect();
    let object = synapse.add_object();
    (synapse, inputs, object)
}

fn on_row(field: &str, input: PinId) -> RowInput {
    RowInput {
        field: field.to_owned(),
        input,
        inverted: false,
    }
}

/// Layout 3: a Bar and a Text go through Size, which has Width, a row fed by Speed's output and
/// a typed formula reading another of its outputs, and on through Shape, which has Height and
/// Fill. Speed is a Synapse of values only.
#[test]
fn a_vizlet_of_layout_3_gets_the_switches_it_uses_on_and_loses_what_outputs_fed() {
    let folder = TempFolder::new();
    let path = folder.database();
    let engram = |name: &str| {
        let look = Look::solid(Rgba::WHITE);
        Engram::new(name, Preset::named(name).unwrap(), look)
    };
    let (bar, text, loose) = (engram("Bar"), engram("Text box"), engram("Star"));
    let (mut size, inputs, size_object) = synapse_with("Size", &["Wide", "Speed", "Turn"]);
    let second_object = size.add_object();
    let slots = &mut size.slots;
    slots.set_setting("Width", "Wide");
    slots.set_formula("Opacity", Some("(Speed ? 1 : 0)"));
    slots.set_formula("Glow", Some("Turn * 90"));
    slots.rows = vec![
        on_row("Width", inputs[0]),
        on_row("Opacity", inputs[1]),
        on_row("Glow", inputs[2]),
    ];
    let (mut shape, _, shape_object) = synapse_with("Shape", &[]);
    shape.slots.set_setting("Height", "time");
    shape.slots.set_setting("Fill", "time > 3");
    let (speed, _, _) = synapse_with("Speed", &[]);
    let mut whole = StickDot::new().whole();
    whole.vizlet.graph = Graph::default();
    whole.synapses = vec![size.clone(), shape.clone(), speed.clone()];
    whole.engrams = vec![bar, text, loose];
    let mut library = Library::default();
    library.load(whole.clone());
    let graph = &mut whole.vizlet.graph;
    let at = GraphPosition::default();
    let mut add = |kind| graph.add_node(kind, at, &library).unwrap();
    let engrams: Vec<NodeId> = whole
        .engrams
        .iter()
        .map(|engram| add(NodeKind::Engram(engram.id())))
        .collect();
    let size_node = add(NodeKind::Synapse(size.id()));
    let shape_node = add(NodeKind::Synapse(shape.id()));
    let speed_node = add(NodeKind::Synapse(speed.id()));
    let fixed = |node| Endpoint {
        node,
        port: Port::Fixed,
    };
    let pin = |node, pin| Endpoint {
        node,
        port: Port::Pin(pin),
    };
    let drawn = [
        (engrams[0], pin(size_node, size_object)),
        (engrams[1], pin(size_node, second_object)),
        (size_node, pin(shape_node, shape_object)),
    ];
    for (from, to) in drawn {
        graph.connect(fixed(from), to, &library).unwrap();
    }
    let kept = graph.clone();
    save_in_layout_3(&path, &whole);
    let connection = Connection::open(&path).unwrap();
    for (position, input) in [(10, inputs[1]), (11, inputs[2])] {
        connection
            .execute(
                "INSERT INTO wires SELECT item_id, ?1, ?2, 'pin', 90, ?3, 'pin', ?4 \
                 FROM vizlets",
                (
                    position,
                    number(speed_node),
                    number(size_node),
                    number(input),
                ),
            )
            .unwrap();
    }
    drop(connection);

    let upgraded = read(&path, &whole);

    let on =
        |engram: usize| -> Vec<&str> { upgraded.engrams[engram].properties_in_synapse().collect() };
    assert_eq!(on(0), ["Colour", "Fill", "Height", "Width"]);
    assert_eq!(on(1), ["Colour", "Fill", "Text"], "a Text box has no Width");
    assert_eq!(on(2), ["Colour"], "it reaches no Synapse");
    assert_eq!(upgraded.vizlet.graph, kept, "the outputs' wires went");
    let after = &upgraded.synapses[0];
    let left: Vec<PinId> = after.inputs().iter().map(|input| input.id()).collect();
    assert_eq!(left, [inputs[0]]);
    assert_eq!(after.slots.rows, [on_row("Width", inputs[0])]);
    assert_eq!(after.slots.setting("Width"), Some("Wide"));
    assert_eq!(after.slots.formula("Opacity"), None, "StarVizion made it");
    let typed = after.slots.formula("Glow");
    assert_eq!(typed, Some("Turn * 90"), "the user typed it");
    assert_eq!(upgraded.synapses[1], shape);
}

/// Layout 16: an Engram had a drop shadow of its own, which is now on Glia. It goes, and a Glia
/// gets one with the values a new one started with then.
#[test]
fn an_engrams_shadow_of_layout_16_goes_and_a_glia_gets_one_of_its_own() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = everything();
    let fresh = Glia::new("Faint");
    let glia = &mut whole.glias[0];
    (glia.shadow_alpha, glia.shadow_x, glia.shadow_y) = (0.6, 2.0, 2.0);
    glia.shadow_colour = fresh.shadow_colour;
    for property in ["ShadowAlpha", "ShadowX", "ShadowColour"] {
        glia.set_in_synapse(property, false);
    }
    save(&path, &[&whole]);
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(BEFORE_SHADOW).unwrap();
    connection
        .execute_batch(
            "UPDATE engrams SET shadow_x = 2, shadow_y = 2, shadow_colour = '#00000099';
             DELETE FROM glia_in_synapse WHERE property LIKE 'Shadow%';",
        )
        .unwrap();
    drop(connection);

    assert_eq!(read(&path, &whole), whole);
}

/// Layout 22: an Engram could have a gradient, which is now on Glia. It keeps the first colour of it,
/// and a Glia gets the gradient a new one starts with. Its glow, never drawn, goes too, and a Glia gets
/// none (layout 24).
#[test]
fn an_engrams_gradient_and_glow_of_layout_22_go_and_a_glia_gets_the_starting_ones() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = everything();
    let glia = &mut whole.glias[0];
    glia.gradient = Gradient::new();
    (
        glia.outer_glow,
        glia.outer_glow_colour,
        glia.outer_glow_size,
    ) = (0.0, None, 8.0);
    without_soft_effects(glia);
    without_blend_tint_and_pulse(glia);
    save(&path, &[&whole]);
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(BEFORE_GRADIENT).unwrap();
    connection
        .execute_batch(
            "INSERT INTO engram_gradient_stops SELECT item_id, node, 0, 0, colour FROM engrams;
             INSERT INTO engram_gradient_stops SELECT item_id, node, 1, 1, '#0000FFFF' FROM engrams;
             UPDATE engrams SET colour = NULL;",
        )
        .unwrap();
    drop(connection);

    assert_eq!(read(&path, &whole), whole);
}

/// Gives `glia` what one made before layout 26 gets: no soft effects, and a shadow as sharp as it was.
fn without_soft_effects(glia: &mut Glia) {
    (glia.edge_fade, glia.blur, glia.shadow_blur) = (0.0, 0.0, 0.0);
    (glia.inner_glow, glia.inner_glow_size) = (0.0, 4.0);
    glia.inner_glow_colour = Rgba::WHITE;
}

/// Gives `glia` what one made before layout 30 gets.
fn without_blend_tint_and_pulse(glia: &mut Glia) {
    let fresh = Glia::new("Faint");
    glia.blend_mode = BlendMode::Normal;
    (glia.tint_amount, glia.tint_colour) = (0.0, fresh.tint_colour);
    (glia.pulse_amount, glia.pulse_speed, glia.flicker) = (0.0, 1.0, 0.0);
}

/// Layout 29: a Glia had no blend mode, tint, pulse or flicker, so a drawing there was before looks as it did.
#[test]
fn a_glia_of_layout_29_blends_as_normal_and_has_its_new_groups_folded() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = everything();
    save(&path, &[&whole]);
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(BEFORE_BLEND).unwrap();
    drop(connection);

    without_blend_tint_and_pulse(&mut whole.glias[0]);
    whole.glias[0].gradient.over = GradientOver::Shape;
    assert_eq!(read(&path, &whole), whole);
}

/// Layout 38: every Text was horizontal.
#[test]
fn a_text_of_layout_38_is_horizontal() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = everything();
    save(&path, &[&whole]);
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "ALTER TABLE engrams DROP COLUMN direction;
             DELETE FROM upgrades WHERE name = '0039__text_direction';",
        )
        .unwrap();
    drop(connection);

    let mut texts = 0;
    for engram in &mut whole.engrams {
        texts += usize::from(engram.set_option("Direction", "Horizontal"));
    }
    assert_eq!(texts, 2, "they were upright");
    assert_eq!(read(&path, &whole), whole);
}

/// Layout 30: a gradient was always stretched over each shape, so a drawing there was before looks as it did.
#[test]
fn a_gradient_of_layout_30_is_stretched_over_the_shape() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = everything();
    save(&path, &[&whole]);
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "ALTER TABLE glias DROP COLUMN gradient_over;
             DELETE FROM upgrades WHERE name = '0031__gradient_over';",
        )
        .unwrap();
    drop(connection);

    whole.glias[0].gradient.over = GradientOver::Shape;
    assert_eq!(read(&path, &whole), whole);
}

/// Layout 28: a Vizlet's window had no outline, so one there was before looks as it did.
#[test]
fn a_window_of_layout_28_has_no_outline_and_one_switched_on_is_saved() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = everything();
    whole.vizlet.window.outline = true;
    save(&path, &[&whole]);
    assert_eq!(read(&path, &whole), whole);

    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "ALTER TABLE windows DROP COLUMN outline;
             DELETE FROM upgrades WHERE name = '0029__window_outline';",
        )
        .unwrap();
    drop(connection);

    whole.vizlet.window.outline = false;
    assert_eq!(read(&path, &whole), whole);
}

/// Layout 46: a HoloFrame turned off only the Vizlets it had turned on.
#[test]
fn every_vizlet_in_a_holoframe_of_layout_46_follows_it_and_keeps_its_start_setting() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = everything();
    whole.vizlet.window.open_at_start = true;
    let other = whole.copy("Another");
    let [first, second] = [&whole, &other].map(|whole| whole.vizlet.id());
    let mut racing = HoloFrame::new("Racing");
    racing.put_in(first);
    racing.put_in(second);
    let on = with_on(second);
    save(&path, &[&whole, &other]);
    change(&path, |autosave| {
        autosave.holoframe_changed(racing.clone());
        autosave.switched_on_changed(on.clone());
    });
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "ALTER TABLE holoframe_vizlets DROP COLUMN follows;
             ALTER TABLE shown_vizlets ADD COLUMN by_user INTEGER NOT NULL DEFAULT 1 CHECK (by_user IN (0, 1));
             DELETE FROM upgrades WHERE name = '0047__follow_holoframe';",
        )
        .unwrap();
    drop(connection);

    let database = Database::open(&path).unwrap();
    assert_eq!(database.holoframes().unwrap(), [racing.clone()]);
    assert!(racing.followers().eq([first, second]));
    assert_eq!(database.switched_on().unwrap(), on);
    assert!(
        database
            .summaries()
            .unwrap()
            .iter()
            .all(|it| it.open_at_start)
    );
    drop(database);

    racing.set_follows(first, false);
    change(&path, |autosave| autosave.holoframe_changed(racing.clone()));
    let database = Database::open(&path).unwrap();
    assert_eq!(database.holoframes().unwrap(), [racing]);
}

/// Layout 45: no HoloFrame started with StarVizion.
#[test]
fn a_holoframe_of_layout_45_does_not_start_with_starvizion_until_it_is_set_to() {
    let folder = TempFolder::new();
    let path = folder.database();
    let whole = everything();
    let mut racing = HoloFrame::new("Racing");
    racing.put_in(whole.vizlet.id());
    save(&path, &[&whole]);
    change(&path, |autosave| autosave.holoframe_changed(racing.clone()));
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "ALTER TABLE holoframes DROP COLUMN open_at_start;
             DELETE FROM upgrades WHERE name = '0046__holoframe_start';",
        )
        .unwrap();
    drop(connection);

    let database = Database::open(&path).unwrap();
    assert_eq!(database.holoframes().unwrap(), [racing.clone()]);
    assert!(!racing.open_at_start);
    drop(database);

    racing.open_at_start = true;
    change(&path, |autosave| autosave.holoframe_changed(racing.clone()));
    let database = Database::open(&path).unwrap();
    assert_eq!(database.holoframes().unwrap(), [racing]);
}

/// Layout 44: a HoloFrame was left of its Vizlets in its editor.
#[test]
fn a_holoframe_of_layout_44_goes_right_of_its_vizlets_and_one_that_was_there_stays() {
    let folder = TempFolder::new();
    let path = folder.database();
    let whole = everything();
    let other = whole.copy("Another");
    let [first, second] = [&whole, &other].map(|whole| whole.vizlet.id());
    save(&path, &[&whole, &other]);
    let at = |x, y| GraphPosition { x, y };
    let plugin = |id: &str| HoloFrameNode::Plugin(id.to_owned());

    let mut backwards = HoloFrame::new("Backwards");
    backwards.put_in_at(first, at(280.0, 0.0));
    backwards.put_in_at(second, at(430.0, 250.0));
    backwards.put_plugin_in("game", Some(at(-280.0, 0.0)));
    backwards.put_plugin_in("twitch", Some(at(-280.0, 200.0)));
    let mut right = HoloFrame::new("Right");
    right.put_in_at(first, at(-300.0, 20.0));
    right.put_plugin_in("game", Some(at(-600.0, 0.0)));
    let mut empty = HoloFrame::new("The empty one");
    empty.put_plugin_in("game", Some(at(-280.0, 0.0)));
    for holoframe in [&backwards, &right, &empty] {
        change(&path, |autosave| {
            autosave.holoframe_changed(holoframe.clone());
        });
    }
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch("DELETE FROM upgrades WHERE name = '0045__holoframe_on_the_right'")
        .unwrap();
    drop(connection);

    backwards.move_node(&HoloFrameNode::HoloFrame, at(710.0, 0.0));
    backwards.move_node(&plugin("game"), at(430.0, 450.0));
    backwards.move_node(&plugin("twitch"), at(430.0, 650.0));
    let database = Database::open(&path).unwrap();
    let there = database.holoframes().unwrap();
    for holoframe in [&backwards, &right, &empty] {
        let read = there.iter().find(|read| read.id() == holoframe.id());
        assert_eq!(read, Some(holoframe));
    }
}

/// Layout 43: there were no show/hide triggers, only game modes, which nothing set. Files exported then have them.
#[test]
fn what_is_from_layout_43_is_always_shown_until_it_gets_a_trigger() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = everything();
    let mut racing = HoloFrame::new("Racing");
    racing.put_in(whole.vizlet.id());
    save(&path, &[&whole]);
    change(&path, |autosave| autosave.holoframe_changed(racing.clone()));
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "DROP TABLE holoframe_plugins;
             DROP TABLE show_states;
             ALTER TABLE holoframes DROP COLUMN visibility;
             CREATE TABLE vizlet_modes (
                 item_id  TEXT    NOT NULL REFERENCES items (id) ON DELETE CASCADE,
                 position INTEGER NOT NULL,
                 mode     TEXT    NOT NULL,
                 PRIMARY KEY (item_id, position)
             ) STRICT;
             INSERT INTO vizlet_modes SELECT id, 0, 'on_foot' FROM items WHERE kind = 'vizlet';
             DELETE FROM upgrades WHERE name = '0044__show_when';",
        )
        .unwrap();
    drop(connection);

    whole.vizlet.show_when = ShowWhen::new(ShowKind::Always);
    assert_eq!(read(&path, &whole), whole);
    let database = Database::open(&path).unwrap();
    assert_eq!(database.holoframes().unwrap(), [racing]);
}

/// Layout 42: a Vizlet could not be hidden, so one there was before gets what a new one has.
#[test]
fn a_window_of_layout_42_fades_and_each_transition_is_saved() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = everything();
    for (kind, seconds) in [
        (TransitionKind::None, 2.25),
        (TransitionKind::Fade, *Transition::SECONDS.start()),
        (TransitionKind::Left, *Transition::SECONDS.end()),
        (TransitionKind::Right, 1.0),
        (TransitionKind::Top, 1.0),
        (TransitionKind::Bottom, 1.0),
    ] {
        whole.vizlet.window.transition = Transition { kind, seconds };
        save(&path, &[&whole]);
        assert_eq!(read(&path, &whole), whole);
    }

    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "ALTER TABLE windows DROP COLUMN transition;
             ALTER TABLE windows DROP COLUMN transition_seconds;
             DELETE FROM upgrades WHERE name = '0043__transition';",
        )
        .unwrap();
    drop(connection);

    whole.vizlet.window.transition = Transition::default();
    assert_eq!(read(&path, &whole), whole);
}

/// Layout 26: Outer glow was called Glow, both glows went up to 4, and Edge fade had no group of its own.
#[test]
fn a_glow_of_layout_26_keeps_its_number_up_to_1_and_loses_its_switch() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = everything();
    save(&path, &[&whole]);
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "DELETE FROM folded_sections WHERE section = 'edge_fade';
             UPDATE folded_sections SET section = 'glow' WHERE section = 'outer_glow';
             ALTER TABLE glias RENAME COLUMN outer_glow TO glow;
             ALTER TABLE glias RENAME COLUMN outer_glow_colour TO glow_colour;
             ALTER TABLE glias RENAME COLUMN outer_glow_size TO glow_size;
             DELETE FROM upgrades WHERE name = '0027__outer_glow';
             UPDATE glias SET inner_glow = 2.5;
             INSERT INTO glia_in_synapse SELECT item_id, node, 'GlowSize' FROM glias;",
        )
        .unwrap();
    drop(connection);

    whole.glias[0].inner_glow = 1.0;
    assert_eq!(read(&path, &whole), whole);
}

/// Layout 23: a stop of a gradient had no number, and a Synapse had no group for one.
#[test]
fn the_stops_of_layout_23_are_numbered_in_order_and_the_synapses_group_starts_folded() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = everything();
    whole.glias[0].gradient = Gradient::new();
    save(&path, &[&whole]);
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "DROP INDEX gradient_stop_numbers;
             ALTER TABLE glia_gradient_stops DROP COLUMN number;
             DELETE FROM folded_sections
             WHERE section = 'gradient' AND (item_id, node) IN (SELECT item_id, node FROM synapses);
             DELETE FROM upgrades WHERE name = '0024__gradient_in_synapse';",
        )
        .unwrap();
    drop(connection);

    assert_eq!(read(&path, &whole), whole);
}

/// Layout 14: a Text had a typewriter of its own, which is now on Kinesis.
#[test]
fn a_text_of_layout_14_loses_its_typewriter_and_still_loads() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = StickDot::new().whole();
    whole.engrams[0].apply_preset(Preset::named("Text box").unwrap());
    save(&path, &[&whole]);
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(BEFORE_GRADIENT).unwrap();
    connection.execute_batch(BEFORE_GLIA).unwrap();
    connection
        .execute_batch(
            "ALTER TABLE kineses DROP COLUMN typewriter;
             ALTER TABLE kineses DROP COLUMN fade_in;
             ALTER TABLE kineses DROP COLUMN wave;
             ALTER TABLE kineses DROP COLUMN wave_speed;
             ALTER TABLE kineses DROP COLUMN slide_in;
             ALTER TABLE kineses DROP COLUMN slide_from;
             ALTER TABLE kineses DROP COLUMN shake;
             ALTER TABLE kineses DROP COLUMN scroll_long;
             DELETE FROM upgrades WHERE name = '0019__kinesis_effects_second';
             DELETE FROM upgrades WHERE name = '0015__kinesis_effects';
             INSERT INTO engram_settings (item_id, node, name, is_on)
                 SELECT item_id, node, 'TypeWriter', 1 FROM engrams;
             INSERT INTO engram_settings (item_id, node, name, number)
                 SELECT item_id, node, 'TypeWriterSpeed', 30 FROM engrams;
             INSERT INTO engram_in_synapse SELECT item_id, node, 'TypeWriterSpeed' FROM engrams;",
        )
        .unwrap();
    drop(connection);

    assert_eq!(read(&path, &whole), whole);
}

/// Layout 13: a YouTube field was a node of its own, wired into an input of a Synapse.
#[test]
fn a_youtube_field_of_layout_13_goes_with_its_wire_and_nothing_else_does() {
    let folder = TempFolder::new();
    let path = folder.database();
    let stick = StickDot::new();
    let whole = stick.whole();
    save(&path, &[&whole]);
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(BEFORE_GRADIENT).unwrap();
    connection.execute_batch(BEFORE_NO_NEURONODES).unwrap();
    connection.execute_batch(BEFORE_PLUGINS).unwrap();
    let xy = whole.vizlet.graph.nodes()[1].id;
    let input = stick.synapse.inputs()[0].id();
    connection
        .execute_batch(
            "INSERT INTO nodes (item_id, number, kind, name, x, y, rows_view)
                 SELECT item_id, 90, 'source_field', '', 0, 0, 'all' FROM vizlets;
             INSERT INTO source_fields SELECT item_id, 90, 'youtube', 'chat.count', 8, NULL
                 FROM vizlets;",
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO wires SELECT item_id, 90, 90, 'fixed', NULL, ?1, 'pin', ?2 FROM vizlets",
            (number(xy), number(input)),
        )
        .unwrap();
    drop(connection);

    let upgraded = read(&path, &whole);

    assert_eq!(upgraded, whole);
}

/// Layout 12: an outline had a thickness, a colour and an alpha, and was a whole line. An ellipse's
/// lay outside its edge, as egui strokes one, and every other shape's on it.
#[test]
fn an_outline_of_layout_12_is_a_whole_line_where_it_was_drawn_and_the_new_look_is_kept() {
    let in_layout_12 = |preset: &str| {
        let folder = TempFolder::new();
        let path = folder.database();
        let mut whole = StickDot::new().whole();
        whole.engrams[0].apply_preset(Preset::named(preset).unwrap());
        whole.engrams[0].look.outline = true;
        save(&path, &[&whole]);
        let connection = Connection::open(&path).unwrap();
        connection.execute_batch(BEFORE_GRADIENT).unwrap();
        connection.execute_batch(BEFORE_NO_NEURONODES).unwrap();
        connection.execute_batch(BEFORE_PLUGINS).unwrap();
        connection
            .execute_batch(
                "ALTER TABLE engrams DROP COLUMN outline_align;
                 ALTER TABLE engrams DROP COLUMN outline_style;
                 ALTER TABLE engrams DROP COLUMN dash_spacing;
                 DELETE FROM upgrades WHERE name > '0013';",
            )
            .unwrap();
        drop(connection);
        let look = read(&path, &whole).engrams[0].look.clone();
        (look.outline_align, look.outline_style, look.dash_spacing)
    };
    let solid = (OutlineStyle::Solid, Look::DASH_SPACING);
    assert_eq!(
        in_layout_12("Bar"),
        (OutlineAlign::Centre, solid.0, solid.1)
    );
    assert_eq!(
        in_layout_12("Circle"),
        (OutlineAlign::Outside, solid.0, solid.1)
    );

    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = StickDot::new().whole();
    for (align, style) in [
        (OutlineAlign::Inside, OutlineStyle::Dashed),
        (OutlineAlign::Outside, OutlineStyle::Dotted),
    ] {
        let look = &mut whole.engrams[0].look;
        (look.outline_align, look.outline_style, look.dash_spacing) = (align, style, 7.5);
        save(&path, &[&whole]);
        assert_eq!(read(&path, &whole), whole);
    }
}

/// Layout 11: there was no custom shape, and an Engram's node had no STARCALC section.
#[test]
fn an_engram_of_layout_11_gets_its_starcalc_folded_and_a_custom_shape_keeps_its_order() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = StickDot::new().whole();
    save(&path, &[&whole]);
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(BEFORE_GRADIENT).unwrap();
    connection.execute_batch(BEFORE_NO_NEURONODES).unwrap();
    connection.execute_batch(BEFORE_PLUGINS).unwrap();
    connection
        .execute_batch(
            "ALTER TABLE engrams DROP COLUMN outline_align;
             ALTER TABLE engrams DROP COLUMN outline_style;
             ALTER TABLE engrams DROP COLUMN dash_spacing;
             ALTER TABLE engrams DROP COLUMN formula;
             ALTER TABLE engram_settings DROP COLUMN position;
             DELETE FROM folded_sections WHERE section = 'starcalc';
             DELETE FROM upgrades WHERE name > '0012';",
        )
        .unwrap();
    drop(connection);
    let folded = |whole: &WholeVizlet| {
        let mut nodes = whole.vizlet.graph.nodes().iter();
        let engram = nodes.find(|node| matches!(node.kind, NodeKind::Engram(_)));
        engram.unwrap().folded.contains(&Section::StarCalc)
    };
    assert!(folded(&whole), "a new one starts folded");
    assert!(folded(&read(&path, &whole)));

    let engram = &mut whole.engrams[0];
    engram.apply_preset(Preset::named("Custom formula").unwrap());
    engram.remove_value("Wobble");
    for name in ["Zebra", "Apple", "Wobble"] {
        engram.add_value(name).unwrap();
        engram.set_in_synapse(name, true);
    }
    engram.set_formula("Zebra", "Steps / 4");
    engram.set_custom_formula("Zebra = Steps / 4\nx = t * Zebra\n\ny = Apple");
    save(&path, &[&whole]);
    assert_eq!(read(&path, &whole), whole);
}

#[test]
fn a_custom_shape_made_from_a_preset_reads_back_with_its_preset_and_values() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = StickDot::new().whole();
    let engram = &mut whole.engrams[0];
    engram.apply_preset(Preset::named("Chevron").unwrap());
    engram.set_in_synapse("Shaft", true);
    engram.make_custom("Length = 50\nx = t\ny = Shaft ? 1 : 0");
    save(&path, &[&whole]);
    let read = read(&path, &whole);
    assert_eq!(read, whole);
    assert_eq!(read.engrams[0].made_from(), Some("Chevron"));
}

#[test]
fn a_grid_reads_back_in_every_style_and_size_with_the_settings_it_does_not_use() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = StickDot::new().whole();
    whole.engrams[0].apply_preset(Preset::named("Radar").unwrap());
    whole.engrams[0].set_number("Columns", 5.0);
    for style in list_options("GridStyle").unwrap() {
        for size in list_options("GridSize").unwrap() {
            let engram = &mut whole.engrams[0];
            engram.set_option("GridStyle", style);
            engram.set_option("GridSize", size);
            engram.set_in_synapse("GridStyle", true);
            engram.set_in_synapse("Border", true);
            save(&path, &[&whole]);
            assert_eq!(read(&path, &whole), whole, "{style}, {size}");
        }
    }
}

/// Layout 19: a Width and a Height could not be locked together.
#[test]
fn a_lock_and_what_follows_read_back_and_an_engram_of_layout_19_stays_unlocked() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = StickDot::new().whole();
    let engram = &mut whole.engrams[0];
    engram.apply_preset(Preset::named("Capsule").unwrap());
    engram.lock_sizes([60.0, 20.0]);
    engram.set_formula("Width", "CornerRadius * 6");
    engram.follow(Size::Height, "(CornerRadius * 6) * 20 / 60");
    save(&path, &[&whole]);
    let locked = read(&path, &whole);
    assert_eq!(locked, whole);
    assert_eq!(locked.engrams[0].follower(), Some(Size::Height));

    let engram = &mut whole.engrams[0];
    engram.apply_preset(Preset::named("Circle").unwrap());
    engram.set_number("Width", 0.0);
    engram.lock_sizes([0.0, 20.0]);
    save(&path, &[&whole]);
    assert_eq!(read(&path, &whole), whole, "locked with a size of 0");

    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(BEFORE_GRADIENT).unwrap();
    connection.execute_batch(BEFORE_LOCK).unwrap();
    drop(connection);
    whole.engrams[0].unlock_sizes();
    assert_eq!(read(&path, &whole), whole);
}

/// Layout 10: the Vizlet node had no size of its own.
#[test]
fn the_nodes_of_layout_10_keep_their_sizes_and_the_vizlet_node_fits_what_it_shows() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = StickDot::new().whole();
    let graph = &mut whole.vizlet.graph;
    let size = GraphSize {
        width: Some(420.0),
        height: Some(250.0),
    };
    let node = graph.nodes()[1].id;
    graph.resize_node(node, size).unwrap();
    save(&path, &[&whole]);
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(BEFORE_GRADIENT).unwrap();
    connection.execute_batch(BEFORE_NO_NEURONODES).unwrap();
    connection.execute_batch(BEFORE_PLUGINS).unwrap();
    connection
        .execute_batch(
            "ALTER TABLE engrams DROP COLUMN outline_align;
             ALTER TABLE engrams DROP COLUMN outline_style;
             ALTER TABLE engrams DROP COLUMN dash_spacing;
             ALTER TABLE engrams DROP COLUMN formula;
             ALTER TABLE engram_settings DROP COLUMN position;
             ALTER TABLE vizlets DROP COLUMN node_width;
             ALTER TABLE vizlets DROP COLUMN node_height;
             DELETE FROM upgrades WHERE name > '0011';",
        )
        .unwrap();
    drop(connection);

    assert_eq!(read(&path, &whole), whole);
    assert_eq!(copies(&path).len(), 1);
}

/// Layout 9: a point was two plain numbers.
#[test]
fn the_points_of_layout_9_stay_where_they_were_and_a_formula_on_one_reads_back() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = StickDot::new().whole();
    whole.engrams[0].apply_preset(Preset::named("Path").unwrap());
    whole.engrams[0].set_number("P3X", 42.5);
    save(&path, &[&whole]);
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(BEFORE_GRADIENT).unwrap();
    connection.execute_batch(BEFORE_NO_NEURONODES).unwrap();
    connection.execute_batch(BEFORE_PLUGINS).unwrap();
    connection
        .execute_batch(
            "ALTER TABLE engrams DROP COLUMN outline_align;
             ALTER TABLE engrams DROP COLUMN outline_style;
             ALTER TABLE engrams DROP COLUMN dash_spacing;
             ALTER TABLE engrams DROP COLUMN formula;
             ALTER TABLE engram_settings DROP COLUMN position;
             ALTER TABLE engram_points DROP COLUMN x_formula;
             ALTER TABLE engram_points DROP COLUMN y_formula;
             ALTER TABLE vizlets DROP COLUMN node_width;
             ALTER TABLE vizlets DROP COLUMN node_height;
             DELETE FROM upgrades WHERE name > '0010';",
        )
        .unwrap();
    drop(connection);

    assert_eq!(read(&path, &whole), whole);
    assert_eq!(copies(&path).len(), 1);

    let engram = &mut whole.engrams[0];
    engram.set_formula("P2X", "Thickness / 4");
    engram.set_formula("P3Y", "Thickness * 2");
    engram.set_in_synapse("P2", true);
    save(&path, &[&whole]);
    assert_eq!(read(&path, &whole), whole);

    let join = |bend, after_break| Join { bend, after_break };
    whole.engrams[0].set_join(1, join(-12.5, false));
    whole.engrams[0].set_join(2, join(8.0, true));
    save(&path, &[&whole]);
    let back = read(&path, &whole);
    assert_eq!(back.engrams[0].joins()[1], join(-12.5, false));
    assert_eq!(back.engrams[0].parts(), [0..2, 2..3]);
    assert_eq!(back, whole);

    let engram = &mut whole.engrams[0];
    engram.apply_preset(Preset::named("Line").unwrap());
    engram.set_formula("EndY", "-Thickness");
    save(&path, &[&whole]);
    assert_eq!(read(&path, &whole), whole);
}

/// Layout 6: there was one Text shape, which a Synapse's Text row drives.
#[test]
fn a_text_of_layout_6_becomes_a_text_box_with_its_words_and_its_row() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = StickDot::new().whole();
    let mut label = whole.engrams[0].clone();
    label.apply_preset(Preset::named("Text box").unwrap());
    label.text_mut().unwrap().content = "Fuel".to_owned();
    whole.engrams[0] = label;
    whole.synapses[0].slots.text = Some("\"Low\"".to_owned());
    save(&path, &[&whole]);
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(BEFORE_GRADIENT).unwrap();
    connection.execute_batch(BEFORE_NO_NEURONODES).unwrap();
    connection.execute_batch(BEFORE_PLUGINS).unwrap();
    connection.execute_batch(BEFORE_KINESIS).unwrap();
    connection
        .execute_batch(
            "UPDATE engrams SET shape = 'text', preset = 'Text';
             DROP TABLE pictures;
             DELETE FROM upgrades WHERE name > '0007';",
        )
        .unwrap();
    drop(connection);

    assert_eq!(read(&path, &whole), whole);
}

#[test]
fn a_text_canvas_is_saved_without_words() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = StickDot::new().whole();
    whole.engrams[0].apply_preset(Preset::named("Text canvas").unwrap());
    let blank = whole.clone();
    whole.engrams[0].text_mut().unwrap().content = "stray".to_owned();
    save(&path, &[&whole]);
    assert_eq!(read(&path, &whole), blank);
}

/// Layout 5: the size fed inputs of its own on three rows, and Signals sat on no row.
#[test]
fn a_vizlet_of_layout_5_reads_its_size_by_name_and_has_every_signal_on_a_row() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = StickDot::new().whole();
    let synapse = &mut whole.synapses[0];
    let number = ValueType::Number;
    let on_a_row = synapse.inputs()[0].id();
    let sizes = [
        ("VizletWidth", "vizlet_width"),
        ("VizletWidth_2", "vizlet_width"),
        ("VizletWidth_10", "vizlet_width"),
        ("VizletHeight", "vizlet_height"),
    ]
    .map(|(name, port)| (synapse.add_input(name, number), port));
    let pulled_off = synapse.add_input("VizletHeight", number);
    let read = synapse.add_input("Read", number);
    let through = synapse.add_input("Through", number);
    let unread = synapse.add_input("Rea", number);
    let local = |name: &str, expression: &str| Local {
        name: name.to_owned(),
        expression: expression.to_owned(),
    };
    synapse.locals = vec![
        local("half", "Through / VizletWidth_10"),
        local("quarter", "half / 2"),
    ];
    let slots = &mut synapse.slots;
    slots.set_formula("X", Some("X * VizletWidth"));
    slots.set_formula("Y", Some("quarter"));
    slots.set_formula(
        "Opacity",
        Some("VizletWidth_2 / VizletWidth_10 + VizletHeight"),
    );
    slots.set_formula("Rotation", Some("engram.Rea + Read*2"));
    slots.rows = vec![
        on_row("X", on_a_row),
        on_row("Opacity", sizes[1].0),
        on_row("Opacity", pulled_off),
    ];
    let mut expected = whole.clone();
    save(&path, &[&whole]);
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(BEFORE_GRADIENT).unwrap();
    connection.execute_batch(BEFORE_NO_NEURONODES).unwrap();
    connection.execute_batch(BEFORE_PLUGINS).unwrap();
    connection.execute_batch(BEFORE_KINESIS).unwrap();
    connection
        .execute_batch(
            "ALTER TABLE engram_settings DROP COLUMN formula;
             DROP TABLE pictures;
             DELETE FROM upgrades WHERE name > '0006';",
        )
        .unwrap();
    let node = whole
        .vizlet
        .graph
        .nodes()
        .iter()
        .find(|node| matches!(node.kind, NodeKind::Synapse(_)))
        .unwrap()
        .id;
    let from_axis = "SELECT item_id, ?1, from_node, from_port, from_pin, to_node, to_port, ?2 \
                     FROM wires WHERE from_port = 'axis' LIMIT 1";
    for (position, input) in [(50, read), (51, through), (52, unread)] {
        let insert = format!("INSERT INTO wires {from_axis}");
        connection
            .execute(&insert, (position, self::number(input)))
            .unwrap();
    }
    for (position, (input, port)) in (60..).zip(sizes) {
        connection
            .execute(
                "INSERT INTO wires SELECT item_id, ?1, NULL, ?2, NULL, ?3, 'pin', ?4 FROM vizlets",
                (position, port, self::number(node), self::number(input)),
            )
            .unwrap();
    }
    drop(connection);

    let upgraded = self::read(&path, &whole);

    let after = &upgraded.synapses[0];
    let left: Vec<PinId> = after.inputs().iter().map(|input| input.id()).collect();
    assert_eq!(left, [on_a_row, read, through]);
    let slots = &mut expected.synapses[0].slots;
    slots.set_formula("Opacity", Some("VizletWidth / VizletWidth + VizletHeight"));
    slots.rows = vec![
        on_row("PositionX", on_a_row),
        on_row("Rotation", read),
        on_row("PositionY", through),
    ];
    for (old, now) in [("X", "PositionX"), ("Y", "PositionY")] {
        let formula = slots.formula(old).unwrap().to_owned();
        slots.set_formula(old, None);
        slots.set_formula(now, Some(&formula));
    }
    let in_order = |slots: &Slots| {
        let mut settings = slots.settings.clone();
        settings.sort_by(|a, b| a.name.cmp(&b.name));
        settings
    };
    slots.settings = in_order(slots);
    let mut now = after.slots.clone();
    now.settings = in_order(&now);
    assert_eq!(&now, slots);
    assert_eq!(after.locals[0].expression, "Through / VizletWidth");
    let wired = |input: PinId| {
        let mut wires = upgraded.vizlet.graph.wires().iter();
        wires.any(|wire| wire.to.port == Port::Pin(input))
    };
    assert!(left.into_iter().all(wired));
    assert!(!wired(unread));
    let before = whole.vizlet.graph.wires().len();
    assert_eq!(
        upgraded.vizlet.graph.wires().len(),
        before + 3,
        "and the Kinesis's"
    );
}

/// Layout 8: a Synapse placed and turned its drawings itself, and an Engram had two anchors.
#[test]
fn a_synapse_of_layout_8_that_placed_something_gets_a_kinesis_that_does_it_now() {
    let folder = TempFolder::new();
    let path = folder.database();
    let mut whole = StickDot::new().whole();
    let synapse = &mut whole.synapses[0];
    let input = synapse.inputs()[0].id();
    synapse.slots.set_formula("X", Some("X"));
    synapse
        .slots
        .set_formula("Rotation", Some("engram.Rotation + 5"));
    synapse
        .slots
        .set_formula("Width", Some("engram.X + engram.Width"));
    synapse.slots.rows = vec![on_row("X", input), on_row("Width", input)];
    // Two more that take nothing: one places in pixels, one does nothing to a drawing's place.
    let mut library = Library::default();
    let (pixels, idle) = (Synapse::new("Pixels"), Synapse::new("Idle"));
    library.load(whole.clone());
    library.insert_synapse(pixels.clone());
    library.insert_synapse(idle.clone());
    let at = GraphPosition { x: 500.0, y: 20.0 };
    let nodes = [&pixels, &idle].map(|synapse| {
        let kind = NodeKind::Synapse(synapse.id());
        whole.vizlet.graph.add_node(kind, at, &library).unwrap()
    });
    whole.synapses.extend([pixels, idle]);
    save(&path, &[&whole]);
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(BEFORE_GRADIENT).unwrap();
    connection.execute_batch(BEFORE_NO_NEURONODES).unwrap();
    connection.execute_batch(BEFORE_PLUGINS).unwrap();
    connection.execute_batch(BEFORE_KINESIS).unwrap();
    connection
        .execute_batch("UPDATE engrams SET anchor_x = -1, anchor_y = 0.5")
        .unwrap();
    connection
        .execute(
            "UPDATE synapses SET y_units = 'pixels' WHERE node = ?1",
            [number(nodes[0])],
        )
        .unwrap();
    drop(connection);

    let upgraded = read(&path, &whole);

    let [first, second] = upgraded.kineses.as_slice() else {
        panic!("{:?}", upgraded.kineses);
    };
    assert_ne!(first.id(), second.id());
    assert_eq!(
        (first.name.as_str(), second.name.as_str()),
        ("New Kinesis", "New Kinesis 2")
    );
    assert_eq!((first.pivot_x, first.pivot_y), (-1.0, 0.5));
    assert_eq!((second.pivot_x, second.pivot_y), (0.0, 0.0));
    assert_eq!((first.x_units, first.y_units), (Units::Fit, Units::Fit));
    assert_eq!(
        (second.x_units, second.y_units),
        (Units::Fit, Units::Pixels)
    );
    assert_eq!(
        (first.scale_x, first.scale_y, first.rotation),
        (1.0, 1.0, 0.0)
    );
    let on = |kinesis: &Kinesis| -> Vec<String> {
        kinesis.properties_in_synapse().map(str::to_owned).collect()
    };
    assert_eq!(on(first), ["PositionX", "PositionY", "Rotation"]);
    assert_eq!(on(second), ["PositionX", "PositionY"]);

    let slots = &upgraded.synapses[0].slots;
    assert_eq!(slots.formula("X"), None);
    assert_eq!(slots.formula("PositionX"), Some("X"));
    assert_eq!(slots.formula("Rotation"), Some("kinesis.Rotation + 5"));
    let width = slots.formula("Width");
    assert_eq!(width, Some("kinesis.PositionX + engram.Width"));
    assert_eq!(
        slots.rows,
        [on_row("PositionX", input), on_row("Width", input)]
    );

    let graph = &upgraded.vizlet.graph;
    let kinesis_of = |synapse: NodeId| {
        let node = graph.node(graph.kinesis_on(synapse)?)?;
        Some(node.kind.clone())
    };
    let xy = whole.vizlet.graph.nodes()[1].id;
    assert_eq!(kinesis_of(xy), Some(NodeKind::Kinesis(first.id())));
    assert_eq!(kinesis_of(nodes[0]), Some(NodeKind::Kinesis(second.id())));
    assert_eq!(kinesis_of(nodes[1]), None);
    assert!(graph.wires().starts_with(whole.vizlet.graph.wires()));
    assert_eq!(graph.nodes().len(), whole.vizlet.graph.nodes().len() + 2);

    // A node added after the upgrade gets a number of its own, and it all saves again.
    library.load(upgraded.clone());
    let mut again = upgraded.clone();
    let plugin = NodeKind::Plugin(PluginNode::new("youtube", "YouTube"));
    again.vizlet.graph.add_node(plugin, at, &library).unwrap();
    save(&path, &[&again]);
    assert_eq!(read(&path, &again), again);
}

/// The number a node or a pin is stored under.
fn number(id: impl serde::Serialize) -> u32 {
    let id = serde_json::to_value(id).unwrap();
    id.as_u64().unwrap().try_into().unwrap()
}

#[test]
fn a_new_or_up_to_date_database_is_not_copied() {
    let folder = TempFolder::new();
    let path = folder.database();
    let whole = StickDot::new().whole();
    save(&path, &[&whole]);
    read(&path, &whole);
    assert!(copies(&path).is_empty());
}

#[test]
fn devices_read_back_with_their_names_trimmed_and_without_blank_signal_names() {
    let folder = TempFolder::new();
    let device = |serial, path| DeviceIdentity::new(0x3344, 0x83f4, serial, path);
    let signal = |number, name: &str| SignalNaming {
        kind: SignalKind::Axis,
        number: NonZeroU16::new(number).unwrap(),
        name: name.to_owned(),
    };
    let naming = |device: &DeviceIdentity, name: &str, signals| DeviceNaming {
        device: device.clone(),
        model: "Stick".to_owned(),
        icon: Some(DeviceIcon::Throttle),
        name: name.to_owned(),
        signals,
    };
    let (left, right) = (device(Some("A1"), "a"), device(None, "b"));
    let seen = device(None, "c");
    let unnamed = DeviceNaming {
        icon: None,
        ..naming(&seen, "", Vec::new())
    };
    change(&folder.database(), |autosave| {
        autosave.names_changed(vec![
            naming(&left, " Left ", vec![signal(1, "Trigger "), signal(2, " ")]),
            naming(&right, "", vec![signal(1, "Trigger")]),
            DeviceNaming {
                name: " ".to_owned(),
                signals: vec![signal(1, "")],
                ..unnamed.clone()
            },
        ]);
    });

    let database = Database::open(&folder.database()).unwrap();

    let expected = vec![
        naming(&left, "Left", vec![signal(1, "Trigger")]),
        naming(&right, "", vec![signal(1, "Trigger")]),
        unnamed,
    ];
    assert_eq!(database.device_names().unwrap(), (expected, Vec::new()));
}

/// Set for the copy of this test program that is to be stopped by force, to the database it
/// writes.
const WRITER: &str = "STARVIZION_TEST_WRITER";

/// A Vizlet whose every part says `number`.
fn numbered(mut whole: WholeVizlet, number: u32) -> WholeVizlet {
    whole.vizlet.name = format!("{number}");
    for synapse in &mut whole.synapses {
        synapse.name = format!("{number}");
    }
    for engram in &mut whole.engrams {
        engram.name = format!("{number}");
    }
    whole
}

#[test]
fn stopping_starvizion_by_force_while_it_saves_leaves_a_whole_vizlet() {
    if let Some(path) = std::env::var_os(WRITER) {
        let database = Database::open(Path::new(&path)).unwrap();
        let now = Delays {
            save: Duration::ZERO,
            retry: Duration::ZERO,
        };
        let autosave = Autosave::start(database, now, |_| {}).unwrap();
        let whole = everything();
        for number in 0..=u32::MAX {
            autosave.vizlet_changed(numbered(whole.clone(), number));
            std::thread::sleep(Duration::from_micros(200));
        }
    }
    let test = "stopping_starvizion_by_force_while_it_saves_leaves_a_whole_vizlet";
    for round in 0..5 {
        let folder = TempFolder::new();
        let path = folder.database();
        let mut writer = Command::new(std::env::current_exe().unwrap())
            .args([test, "--exact"])
            .env(WRITER, &path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let started = Instant::now();
        let saved = || {
            // WHY: only reads; opening it as a Database would wait for the busy writer.
            let connection = Connection::open(&path).ok()?;
            let query = "SELECT count(*) FROM items";
            connection
                .query_row(query, [], |row| row.get::<_, u32>(0))
                .ok()
        };
        while saved().is_none_or(|items| items == 0) {
            assert!(started.elapsed() < Duration::from_secs(30), "nothing saved");
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(17 * round));
        writer.kill().unwrap();
        writer.wait().unwrap();

        let mut database = Database::open(&path).unwrap();
        let summaries = database.summaries().unwrap();
        assert_eq!(summaries.len(), 1);
        let read = database.read_vizlet(summaries[0].id).unwrap();
        assert!(read.problems.is_empty(), "{:?}", read.problems);
        let number = summaries[0].name.parse().unwrap();
        assert_eq!(numbered(read.vizlet.clone(), number), read.vizlet);
        assert_eq!(read.vizlet.engrams.len(), PRESETS.len() + 1);
    }
}

fn graph_reading(device: &DeviceIdentity) -> Graph {
    let mut graph = Graph::default();
    let library = Library::default();
    let kind = NodeKind::Device(DeviceNode::new(device.clone(), "Stick", 2, 0));
    let at = GraphPosition::default();
    graph.add_node(kind, at, &library).unwrap();
    graph
}

#[test]
fn a_device_stored_without_a_serial_takes_it_from_the_stick_on_its_path_only() {
    let stick = |serial, path| DeviceIdentity::new(0x231d, 0x0200, serial, path);
    let graph = graph_reading(&stick(None, "a"));
    let elsewhere = [stick(Some("B2"), "b")];
    assert_eq!(graph.with_serials(elsewhere.iter()), None);
    let here = [stick(Some("B2"), "b"), stick(Some("A1"), "a")];
    let found = graph.with_serials(here.iter()).unwrap();
    assert_eq!(found, graph_reading(&here[1]));
}

#[test]
fn a_part_of_no_vizlet_is_not_looked_for() {
    let library = Library::default();
    let item = starvizion_model::Item::Synapse(Synapse::new("Loose"));
    assert_eq!(library.vizlet_of(&item), None);
}

#[test]
fn a_duplicate_is_the_same_vizlet_with_parts_of_its_own() {
    let folder = TempFolder::new();
    let path = &folder.database();
    let original = everything();
    let mut library = Library::default();
    library.load(original.clone());

    let id = original.vizlet.id();
    let copy = library.duplicate_vizlet(id).unwrap();
    let again = library.duplicate_vizlet(copy.id()).unwrap();

    assert_eq!(
        (copy.name.as_str(), again.name.as_str()),
        ("Stick 2", "Stick 2 2")
    );
    let copy = library.whole_vizlet(copy.id()).unwrap();
    let parts = (
        original.synapses.len(),
        original.engrams.len(),
        original.kineses.len(),
    );
    assert_eq!(
        (copy.synapses.len(), copy.engrams.len(), copy.kineses.len()),
        parts
    );
    let (graph, copied) = (&original.vizlet.graph, &copy.vizlet.graph);
    assert_eq!(copied.wires(), graph.wires());
    assert_eq!(copied.layers(), graph.layers());
    assert_eq!(copied.cortexes(), graph.cortexes());
    assert_eq!(copy.vizlet.window, original.vizlet.window);
    let areas = |vizlet: &WholeVizlet| -> Vec<Area> {
        let synapses = vizlet.synapses.iter();
        synapses.map(|synapse| synapse.area).collect()
    };
    let areas_copied = areas(&copy);
    assert!(areas_copied.iter().any(|area| *area != Area::default()));
    assert!(
        areas(&original)
            .iter()
            .all(|area| areas_copied.contains(area))
    );
    // WHY: the database refuses a part that is in two Vizlets.
    save(path, &[&original, &copy]);
    assert_eq!(read(path, &original), original);
    assert_eq!(read(path, &copy), copy);
}

#[test]
fn a_picture_stays_when_its_vizlet_is_saved_again_and_goes_with_it() {
    let folder = TempFolder::new();
    let path = &folder.database();
    let stick = StickDot::new();
    let id = stick.vizlet.id();
    let picture = || Database::open(path).unwrap().picture(id).unwrap();
    change(path, |autosave| {
        autosave.vizlet_changed(stick.whole());
        autosave.picture_changed(id, vec![1]);
        autosave.picture_changed(id, vec![2, 3]);
    });
    assert_eq!(picture(), Some(vec![2, 3]));

    save(path, &[&stick.whole()]);
    assert_eq!(picture(), Some(vec![2, 3]));

    change(path, |autosave| {
        autosave.delete(id);
        autosave.picture_changed(id, vec![4]);
    });
    assert_eq!(picture(), None);
}

/// A YouTube node with a switch on, a number set, a group folded, two triggers and two picks off.
fn youtube_node() -> PluginNode {
    let mut youtube = PluginNode::new("youtube", "YouTube");
    youtube.switch("chat.author", true);
    youtube.switch("superchat.showing", true);
    youtube.set_number("superchat.showing", NonZeroU16::new(8).unwrap());
    youtube.set_number("chat.history", NonZeroU16::new(12).unwrap());
    youtube.toggle_group("membership");
    // WHY: not in the order of the alphabet, which a wire's place in the list must survive.
    youtube.add_trigger("superchat.showing");
    youtube.add_trigger("chat.showing");
    youtube.set_picked("superchat.showing", "1", false);
    youtube.set_picked("superchat.showing", "2", false);
    youtube
}

/// One of each kind of thing that can be saved to the User Library, as `whole` has them.
fn one_of_each(whole: &WholeVizlet) -> Vec<Saved> {
    let copy = whole.copy(&whole.vizlet.name);
    let parts = [
        Part::Synapse(whole.synapses[0].clone()),
        Part::Engram(whole.engrams[0].clone()),
        Part::Kinesis(whole.kineses[0].clone()),
        Part::Plugin(SavedPlugin::new("Stream chat", youtube_node())),
    ];
    let parts = parts.map(|part| Saved::Part(Box::new(part.copy(part.name()))));
    let mut each = vec![Saved::Vizlet(Box::new(copy))];
    each.extend(parts);
    each.push(Saved::Cortex(Box::new(everything_in_a_cortex(whole))));
    each.push(holoframe_of("Racing", whole));
    each
}

/// A HoloFrame with two Vizlets of its own that are like `whole` and have one name, each node moved.
fn holoframe_of(name: &str, whole: &WholeVizlet) -> Saved {
    let vizlets = [(); 2].map(|()| whole.copy(&whole.vizlet.name));
    let mut holoframe = HoloFrame::new(name);
    let at = |x| GraphPosition { x, y: -7.5 };
    holoframe.move_node(&HoloFrameNode::HoloFrame, at(1.0));
    for (x, vizlet) in [400.0, 300.0].into_iter().zip(&vizlets) {
        holoframe.put_in_at(vizlet.vizlet.id(), at(x));
    }
    Saved::HoloFrame(Box::new(WholeHoloFrame {
        holoframe,
        vizlets: vizlets.into(),
    }))
}

/// A Cortex with every node of `whole`.
fn everything_in_a_cortex(whole: &WholeVizlet) -> SavedCortex {
    let mut library = Library::default();
    library.load(whole.clone());
    let mut graph = whole.vizlet.graph.clone();
    graph.ungroup(graph.cortexes()[0].id());
    let members = graph.nodes().iter().map(|node| node.id).collect();
    let at = GraphPosition { x: 12.5, y: -3.0 };
    let id = graph.add_cortex("Throttle", members, at, &library).unwrap();
    graph.close_cortex(id, at);
    SavedCortex::new("Throttle", &graph.whole_cortex(id, &library).unwrap())
}

fn saved_as(path: &Path, saved: &Saved) -> Saved {
    let read = Database::open(path)
        .unwrap()
        .read_saved(saved.id())
        .unwrap();
    assert!(read.problems.is_empty(), "{:?}", read.problems);
    read.saved
}

#[test]
fn what_is_in_the_user_library_reads_back_and_is_none_of_the_users_vizlets() {
    let folder = TempFolder::new();
    let path = &folder.database();
    let vizlet = everything();
    let mut library = one_of_each(&vizlet);
    // WHY: with the names they have in the Vizlet, which a Library item may also have.
    change(path, |autosave| {
        autosave.vizlet_changed(vizlet.clone());
        for saved in &library {
            autosave.saved_changed(saved.clone());
        }
    });

    let database = Database::open(path).unwrap();
    let mine: Vec<_> = database.summaries().unwrap();
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].id, vizlet.vizlet.id());
    let kinds: HashSet<SavedKind> = database.saved().unwrap().iter().map(|s| s.kind).collect();
    assert_eq!(kinds.len(), 7);
    assert_eq!(database.holoframes().unwrap(), [], "none of the user's");
    let summaries = database.saved().unwrap();
    let cortex = summaries.iter().find(|s| s.kind == SavedKind::Cortex);
    let cortex = cortex.unwrap();
    assert_eq!(
        *cortex,
        library[5].summary(),
        "with the counts of its parts"
    );
    let expected = PartCounts {
        devices: 1,
        plugins: 2,
        engrams: vizlet.engrams.len(),
        kineses: 1,
        glias: 1,
        synapses: 1,
    };
    assert_eq!(cortex.parts, expected);
    let holoframe = summaries.iter().find(|s| s.kind == SavedKind::HoloFrame);
    assert_eq!(*holoframe.unwrap(), library[6].summary());
    assert_eq!(holoframe.unwrap().vizlets.len(), 2);
    drop(database);
    for saved in &library {
        assert_eq!(saved_as(path, saved), *saved);
    }

    let engram = &mut library[2];
    engram.set_name("Another name");
    change(path, |autosave| autosave.saved_changed(engram.clone()));
    assert_eq!(saved_as(path, engram), *engram);
    let cortex = &mut library[5];
    cortex.set_name("Another Cortex");
    change(path, |autosave| autosave.saved_changed(cortex.clone()));
    assert_eq!(saved_as(path, cortex), *cortex);
    assert_eq!(saved_as(path, cortex).name(), "Another Cortex");
    let holoframe = &mut library[6];
    holoframe.set_name("Another HoloFrame");
    change(path, |autosave| autosave.saved_changed(holoframe.clone()));
    assert_eq!(saved_as(path, holoframe), *holoframe);
    assert_eq!(read(path, &vizlet), vizlet);
}

#[test]
fn deleting_in_the_user_library_leaves_the_vizlet_and_the_other_way_round() {
    let folder = TempFolder::new();
    let path = &folder.database();
    let vizlet = everything();
    let library = one_of_each(&vizlet);
    change(path, |autosave| {
        autosave.vizlet_changed(vizlet.clone());
        for saved in &library {
            autosave.saved_changed(saved.clone());
        }
    });

    change(path, |autosave| autosave.delete(library[0].id()));
    assert_eq!(read(path, &vizlet), vizlet);
    assert_eq!(Database::open(path).unwrap().saved().unwrap().len(), 6);

    change(path, |autosave| autosave.delete(vizlet.vizlet.id()));
    for saved in &library[1..] {
        assert_eq!(saved_as(path, saved), *saved);
    }

    change(path, |autosave| {
        for saved in &library {
            autosave.delete(saved.id());
        }
    });
    let connection = Connection::open(path).unwrap();
    let tables = [
        "items",
        "nodes",
        "wires",
        "engrams",
        "synapses",
        "kineses",
        "glias",
        "cortexes",
        "holoframes",
        "holoframe_vizlets",
    ];
    let plugin_tables = [
        "plugin_nodes",
        "plugin_node_items",
        "folded_plugin_groups",
        "plugin_triggers",
        "plugin_picks_off",
    ];
    for table in tables.into_iter().chain(plugin_tables) {
        let count = format!("SELECT COUNT(*) FROM {table}");
        let left: u32 = connection.query_row(&count, [], |row| row.get(0)).unwrap();
        assert_eq!(left, 0, "{table}");
    }
}

#[test]
fn a_node_of_a_saved_cortex_that_cannot_be_read_is_left_out_and_kept_when_it_is_renamed() {
    let folder = TempFolder::new();
    let path = &folder.database();
    let mut saved = Saved::Cortex(Box::new(everything_in_a_cortex(&everything())));
    change(path, |autosave| autosave.saved_changed(saved.clone()));
    let connection = Connection::open(path).unwrap();
    let broken = "UPDATE nodes SET kind = 'later' WHERE kind = 'glia'";
    assert_eq!(connection.execute(broken, []).unwrap(), 1);

    let mut database = Database::open(path).unwrap();
    let read = database.read_saved(saved.id()).unwrap();
    assert_eq!(read.problems.len(), 1);
    assert_eq!(read.saved.summary().parts.glias, 0);
    saved = read.saved;
    saved.set_name("Renamed");
    let autosave = Autosave::start(database, AT_THE_END, |_| {}).unwrap();
    autosave.saved_changed(saved);
    drop(autosave);
    let count = "SELECT COUNT(*) FROM nodes WHERE kind = 'later'";
    let kept: u32 = connection.query_row(count, [], |row| row.get(0)).unwrap();
    assert_eq!(kept, 1);
}

#[test]
fn what_cannot_be_read_in_a_saved_holoframe_is_said_with_its_vizlets_name_and_kept() {
    let folder = TempFolder::new();
    let path = &folder.database();
    let saved = holoframe_of("Racing", &StickDot::new().whole());
    change(path, |autosave| autosave.saved_changed(saved.clone()));
    let first = saved.summary().vizlets[0].to_string();
    let connection = Connection::open(path).unwrap();
    let shape = |shape: &str| {
        let query = "UPDATE engrams SET shape = ?2 WHERE item_id = ?1";
        assert_eq!(connection.execute(query, [&first, shape]).unwrap(), 1);
    };
    shape("hypercube");

    let mut database = Database::open(path).unwrap();
    let read = database.read_saved(saved.id()).unwrap();
    let [problem] = read.problems.as_slice() else {
        panic!("{:?}", read.problems);
    };
    assert!(
        problem.starts_with("in \"Stick\", \"Orange Bar\""),
        "{problem}"
    );
    let mut renamed = read.saved;
    renamed.set_name("Renamed");
    let autosave = Autosave::start(database, AT_THE_END, |_| {}).unwrap();
    autosave.saved_changed(renamed);
    drop(autosave);
    shape("rectangle");
    let mut expected = saved.clone();
    expected.set_name("Renamed");
    assert_eq!(saved_as(path, &saved), expected);

    let query = "UPDATE items SET created_at = 'later' WHERE id = ?1";
    connection.execute(query, [&first]).unwrap();
    let refused = Database::open(path).unwrap().read_saved(saved.id());
    let refused = refused.unwrap_err().to_string();
    assert!(refused.contains("its Vizlet \"Stick\""), "{refused}");
}

#[test]
fn two_saved_things_can_take_each_others_names() {
    let folder = TempFolder::new();
    let path = &folder.database();
    let saved = |name| Saved::Part(Box::new(Part::Kinesis(Kinesis::new(name))));
    let (mut one, mut other) = (saved("One"), saved("Other"));
    let save_both = |one: &Saved, other: &Saved| {
        change(path, |autosave| {
            autosave.saved_changed(one.clone());
            autosave.saved_changed(other.clone());
        });
    };
    save_both(&one, &other);
    one.set_name("Other");
    other.set_name("One");
    save_both(&one, &other);

    assert_eq!(saved_as(path, &one).name(), "Other");
    assert_eq!(saved_as(path, &other).name(), "One");
}

/// `whole` as a template called `name`.
fn template(whole: &WholeVizlet, name: &str) -> Template {
    Template {
        saved: Saved::Vizlet(Box::new(whole.copy(name))),
        description: format!("{name} needs a stick."),
    }
}

fn template_names(database: &Database) -> Vec<String> {
    let templates = database.templates().unwrap().into_iter();
    templates.map(|template| template.saved.name).collect()
}

/// Slice 29: "Vizlets of the user are never changed when the templates are added or replaced."
#[test]
fn replacing_the_templates_changes_nothing_of_the_users() {
    let folder = TempFolder::new();
    let path = &folder.database();
    let vizlet = everything();
    let library = one_of_each(&vizlet);
    let id = vizlet.vizlet.id();
    change(path, |autosave| {
        autosave.vizlet_changed(vizlet.clone());
        for saved in &library {
            autosave.saved_changed(saved.clone());
        }
        autosave.switched_on_changed(with_on(id));
        autosave.picture_changed(id, vec![1, 2, 3]);
    });
    // WHY: with the name of the user's own, which a template may also have.
    let name = &vizlet.vizlet.name;
    let first = [template(&vizlet, name), template(&vizlet, "Going")];
    let mut database = Database::open(path).unwrap();
    assert_eq!(database.templates_number().unwrap(), 0);
    database.replace_templates(1, &first).unwrap();
    assert_eq!(database.templates().unwrap().len(), 2);

    // WHY: its Vizlets have the name of another template.
    let holoframe = Template {
        saved: holoframe_of("Together", &vizlet),
        description: "Two sticks.".to_owned(),
    };
    let second = [
        template(&vizlet, "Coming"),
        template(&vizlet, name),
        holoframe,
    ];
    database.replace_templates(2, &second).unwrap();

    assert_eq!(database.templates_number().unwrap(), 2);
    assert_eq!(
        template_names(&database),
        ["Coming", name.as_str(), "Together"]
    );
    let summary = &database.templates().unwrap()[2];
    assert_eq!(summary.saved, second[2].saved.summary());
    let summary = &database.templates().unwrap()[0];
    assert_eq!(summary.description, "Coming needs a stick.");
    for Template { saved, .. } in &second {
        let read = database.read_saved(saved.id()).unwrap();
        assert_eq!(read.problems, [""; 0]);
        assert_eq!(read.saved, *saved);
    }
    assert!(database.read_saved(first[1].saved.id()).is_err());
    assert_eq!(database.summaries().unwrap().len(), 1);
    assert_eq!(database.saved().unwrap().len(), library.len());
    assert_eq!(database.switched_on().unwrap(), with_on(id));
    assert_eq!(database.picture(id).unwrap(), Some(vec![1, 2, 3]));
    drop(database);
    assert_eq!(read(path, &vizlet), vizlet);
    for saved in &library {
        assert_eq!(saved_as(path, saved), *saved);
    }
}

#[test]
fn templates_that_cannot_all_be_written_leave_those_there() {
    let folder = TempFolder::new();
    let vizlet = everything();
    let mut database = Database::open(&folder.database()).unwrap();
    let there = [template(&vizlet, "There")];
    database.replace_templates(1, &there).unwrap();

    let same_name_twice = [template(&vizlet, "Twice"), template(&vizlet, "Twice")];
    assert!(database.replace_templates(2, &same_name_twice).is_err());

    assert_eq!(template_names(&database), ["There"]);
    assert_eq!(database.templates_number().unwrap(), 1);
}
