//! A wired input is named by what feeds it (D43): a Signal by the user's name for
//! it, a plugin's trigger by the plugin and its item (D104). When the source is renamed or replaced, the input and every
//! formula of its Synapse that reads it follow. Run on the Vizlets that are loaded (a window or
//! a tab open), so other files are never rewritten for a rename.

use std::collections::HashSet;
use std::num::NonZeroU16;

use starvizion_model::{
    DeviceIdentity, DeviceNode, FormerDevice, Graph, Library, NodeId, NodeKind, OldSignal, PinId,
    Port, SignalKind, Slots, Synapse, Vizlet,
};
use starvizion_starcalc::{self as starcalc, Context, FieldOwner};

use crate::devices::{Devices, piece_name};
use crate::plugins;
use crate::synapse_check::{formula_name, numbered_name};

/// The name a source gives an input, plainly and with something in front for a clash.
#[derive(Debug, Clone, PartialEq)]
struct Wanted {
    pin: PinId,
    plain: String,
    /// With the device in front for a Signal (`LeftStick_Trigger`); the same again for a trigger.
    prefixed: String,
    /// The number its name starts at: 2 where the plain name is taken by an item read by name.
    first: u32,
}

/// The Synapses of `vizlet` whose inputs are not named after their sources, renamed, with their
/// formulas changed to the new names. Empty when every name is as it should be.
pub fn sync(vizlet: &Vizlet, library: &Library, devices: Devices) -> Vec<Synapse> {
    let graph = &vizlet.graph;
    graph
        .nodes()
        .iter()
        .filter_map(|node| match node.kind {
            NodeKind::Synapse(id) => {
                let synapse = library.synapse(id)?;
                let wanted = wanted_names(graph, node.id, synapse, devices);
                renamed(synapse, &wanted)
            }
            _ => None,
        })
        .collect()
}

/// What each wired input of the Synapse at `node` should be called by its source.
fn wanted_names(graph: &Graph, node: NodeId, synapse: &Synapse, devices: Devices) -> Vec<Wanted> {
    let mut wanted = Vec::new();
    for input in synapse.inputs() {
        let Some(wire) = graph
            .wires()
            .iter()
            .find(|wire| wire.to.node == node && wire.to.port == Port::Pin(input.id()))
        else {
            continue;
        };
        let Some(from) = graph.node(wire.from.node) else {
            continue;
        };
        let source = match (&from.kind, graph.current(wire.from).port) {
            (NodeKind::Device(node), Port::Signal(kind, number)) => {
                Some(signal_names(node, (kind, number), devices))
            }
            (NodeKind::Device(_), Port::Old(_)) => {
                // WHY: formulas keep the old name until the Signal is matched (D65).
                let old = graph.old_signal(wire.from);
                old.map(|(device, signal)| old_names(device, signal))
            }
            (NodeKind::Plugin(_), Port::Trigger(_)) => {
                let trigger = graph.trigger_at(wire.from);
                trigger.map(|(plugin, item)| {
                    // WHY: the plugin's name is in it already, so there is nothing to put in front.
                    let name = plugins::item_name(&plugin.name, item);
                    (name.clone(), name)
                })
            }
            _ => None,
        };
        if let Some((plain, prefixed)) = source {
            wanted.push(Wanted {
                pin: input.id(),
                plain,
                prefixed,
                first: plugins::first_number(graph, node, wire.from),
            });
        }
    }
    wanted
}

/// A Signal's name for a pin, and with its device in front: the user's name for the device
/// (`LeftStick_Trigger`), or its ID while it has none.
fn signal_names(
    node: &DeviceNode,
    (kind, number): (SignalKind, NonZeroU16),
    devices: Devices,
) -> (String, String) {
    let plain = devices.piece_name(node, kind, number);
    let device = device_prefix(devices.name(node), &node.device);
    let prefixed = format!("{device}_{plain}");
    (plain, prefixed)
}

/// As [`signal_names`], for an old Signal still to match, from the names it had.
fn old_names(device: &FormerDevice, signal: &OldSignal) -> (String, String) {
    let plain = piece_name(Some(&signal.name), signal.kind, signal.number);
    let prefix = device_prefix(Some(&device.name), &device.device);
    let prefixed = format!("{prefix}_{plain}");
    (plain, prefixed)
}

fn device_prefix(name: Option<&str>, device: &DeviceIdentity) -> String {
    let name = name.map(formula_name).unwrap_or_default();
    if name.is_empty() {
        return device_id(device);
    }
    name
}

/// A device's ID as part of a name: `D3344_080E2000`.
fn device_id(device: &DeviceIdentity) -> String {
    // WHY: a StarCalc name cannot start with a digit, so a fixed letter goes first (D43).
    match device.serial().map(formula_part) {
        Some(serial) if !serial.is_empty() => format!("D{:04X}_{serial}", device.vendor_id()),
        _ => format!("D{:04X}_{:04X}", device.vendor_id(), device.product_id()),
    }
}

/// The letters, digits and `_` of a serial, which go into a name as they are.
fn formula_part(serial: &str) -> String {
    serial
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect()
}

/// `synapse` with each wired input named as `wanted` says, its formulas following; `None` if
/// every input already has its name.
fn renamed(synapse: &Synapse, wanted: &[Wanted]) -> Option<Synapse> {
    let changes = name_changes(synapse, wanted);
    if changes.is_empty() {
        return None;
    }
    let mut synapse = synapse.clone();
    for change in &changes {
        if let Some(input) = synapse.input_mut(change.pin) {
            input.name.clone_from(&change.new);
        }
    }
    let renames: Vec<(&str, &str)> = changes
        .iter()
        .filter(|change| !change.old.is_empty())
        .map(|change| (change.old.as_str(), change.new.as_str()))
        .collect();
    rename_in_formulas(&mut synapse, &renames);
    Some(synapse)
}

/// One wired input whose name changes.
struct NameChange {
    pin: PinId,
    old: String,
    new: String,
}

/// The wired inputs of `synapse` whose name is not yet the one `wanted` gives them.
///
/// A name two wired inputs want gets its prefix on both; one still tied, or taken by a Variable, an
/// unwired input or a word StarCalc keeps, gets `_2` and on (Alan's 13b answer 4A).
fn name_changes(synapse: &Synapse, wanted: &[Wanted]) -> Vec<NameChange> {
    let wired: HashSet<PinId> = wanted.iter().map(|wanted| wanted.pin).collect();
    let mut taken: HashSet<String> = synapse
        .inputs()
        .iter()
        .filter(|input| !wired.contains(&input.id()))
        .map(|input| input.name.clone())
        .chain(synapse.locals.iter().map(|local| local.name.clone()))
        .collect();
    let mut changes = Vec::new();
    for want in wanted {
        let clashes = wanted
            .iter()
            .filter(|other| other.plain == want.plain)
            .count()
            > 1;
        let base = if clashes { &want.prefixed } else { &want.plain };
        let name = (want.first..)
            .map(|number| numbered_name(base, number))
            .find(|name| !taken.contains(name) && is_allowed(name))
            .expect("some number is free");
        taken.insert(name.clone());
        let old = synapse
            .inputs()
            .iter()
            .find(|input| input.id() == want.pin)
            .map(|input| input.name.clone())
            .unwrap_or_default();
        if old != name {
            changes.push(NameChange {
                pin: want.pin,
                old,
                new: name,
            });
        }
    }
    changes
}

/// Whether StarCalc lets an input have this name: not `time`, `engram` or a function's name.
fn is_allowed(name: &str) -> bool {
    Context::synapse()
        .add_input(name, starcalc::ValueType::Number)
        .is_ok()
}

/// Renames the names in every formula of `synapse`: its Variables, slots and Multiplier box. An input's
/// default is a plain value and names nothing.
pub fn rename_in_formulas(synapse: &mut Synapse, renames: &[(&str, &str)]) {
    if renames.is_empty() {
        return;
    }
    each_formula(synapse, |text| starcalc::rename_names(text, renames));
}

/// Renames what every formula of `synapse` reads of its Engrams, `engram.P5X`, as
/// [`rename_in_formulas`] renames names (Refactor 23c).
pub fn rename_engram_fields(synapse: &mut Synapse, renames: &[(&str, &str)]) {
    if renames.is_empty() {
        return;
    }
    each_formula(synapse, |text| {
        starcalc::rename_fields(text, FieldOwner::Engram, renames)
    });
}

/// Puts what `renamed` gives in place of each formula of `synapse` it gives something for.
fn each_formula(synapse: &mut Synapse, renamed: impl Fn(&str) -> Option<String>) {
    let apply = |text: &mut String| {
        if let Some(new) = renamed(text) {
            *text = new;
        }
    };
    for local in &mut synapse.locals {
        apply(&mut local.expression);
    }
    slot_formulas(&mut synapse.slots, apply);
    let copies = &mut synapse.copies;
    if let Some(new) = starcalc::rename_in_copies(&copies.text, &[], &renamed) {
        copies.text = new;
    }
}

fn slot_formulas(slots: &mut Slots, mut apply: impl FnMut(&mut String)) {
    let Slots {
        color,
        text,
        settings,
        ..
    } = slots;
    for formula in [color, text].into_iter().flatten() {
        apply(formula);
    }
    for setting in settings {
        apply(&mut setting.formula);
    }
}

#[cfg(test)]
mod tests {
    use starvizion_input::{DeviceInfo, DeviceKey, InputEvent};
    use starvizion_model::{
        CaptureBackground, Endpoint, GraphPosition, Local, ValueType, WindowPosition,
        WindowSettings, WindowSize,
    };

    use super::*;
    use crate::device_names::DeviceNames;
    use crate::signal_table::SignalTable;

    fn left() -> DeviceIdentity {
        DeviceIdentity::new(0x3344, 0x83f4, Some("080E2000"), "a")
    }

    fn right() -> DeviceIdentity {
        DeviceIdentity::new(0x3344, 0x03f5, None, "b")
    }

    /// One axis of a device.
    fn axis(device: &DeviceIdentity, number: u16) -> (DeviceIdentity, NonZeroU16) {
        (device.clone(), NonZeroU16::new(number).unwrap())
    }

    /// A Vizlet being wired, the Library it uses, both sticks connected and no names yet.
    struct Bench {
        vizlet: Vizlet,
        library: Library,
        table: SignalTable,
        names: DeviceNames,
    }

    impl Bench {
        fn new() -> Bench {
            let window = WindowSettings {
                size: WindowSize::new(300.0, 200.0).unwrap(),
                position: WindowPosition::default(),
                always_on_top: true,
                click_through: false,
                locked: false,
                overlay: true,
                capture_window: false,
                capture_background: CaptureBackground::Transparent,
                open_at_start: false,
                outline: false,
                transition: starvizion_model::Transition::default(),
            };
            let mut table = SignalTable::default();
            for (key, device) in [left(), right()].into_iter().enumerate() {
                table.apply(InputEvent::DeviceAdded(DeviceInfo {
                    key: DeviceKey::new(u32::try_from(key).unwrap() + 1),
                    name: "Stick".to_owned(),
                    identity: device,
                    axes: vec![0.0, 0.0],
                    buttons: Vec::new(),
                }));
            }
            Bench {
                vizlet: Vizlet::new("Test", "", window),
                library: Library::default(),
                table,
                names: DeviceNames::default(),
            }
        }

        fn add(&mut self, kind: NodeKind) -> NodeId {
            let graph = &mut self.vizlet.graph;
            graph
                .add_node(kind, GraphPosition::default(), &self.library)
                .unwrap()
        }

        fn synapse(&mut self, synapse: &Synapse) -> NodeId {
            self.library.insert_synapse(synapse.clone());
            self.add(NodeKind::Synapse(synapse.id()))
        }

        fn wire(&mut self, from: (NodeId, Port), to: (NodeId, PinId)) {
            let from = Endpoint {
                node: from.0,
                port: from.1,
            };
            let to = Endpoint {
                node: to.0,
                port: Port::Pin(to.1),
            };
            let graph = &mut self.vizlet.graph;
            graph.connect(from, to, &self.library).unwrap();
        }

        fn signal_into(
            &mut self,
            (device, number): (DeviceIdentity, NonZeroU16),
            to: (NodeId, PinId),
        ) {
            let node = self.add(NodeKind::Device(DeviceNode::new(device, "Stick", 4, 8)));
            self.wire((node, Port::Signal(SignalKind::Axis, number)), to);
        }

        /// Runs the sync, keeps what it changed, and returns how many Synapses changed.
        fn sync(&mut self) -> usize {
            let changed = sync(
                &self.vizlet,
                &self.library,
                Devices {
                    names: &self.names,
                    table: &self.table,
                    on_graph: &self.vizlet.graph.device_identities(),
                },
            );
            let count = changed.len();
            for synapse in changed {
                self.library.insert_synapse(synapse);
            }
            count
        }

        fn current(&self, synapse: &Synapse) -> Synapse {
            self.library.synapse(synapse.id()).unwrap().clone()
        }
    }

    fn input_names(synapse: &Synapse) -> Vec<&str> {
        synapse
            .inputs()
            .iter()
            .map(|input| input.name.as_str())
            .collect()
    }

    /// Two inputs In1 and In2, an Object pin, `X = In1`, `Y = In2 * 2`, a local reading In1.
    fn xy() -> (Synapse, PinId, PinId) {
        let mut synapse = Synapse::new("XY Position");
        let one = synapse.add_input("In1", ValueType::Number);
        let two = synapse.add_input("In2", ValueType::Number);
        synapse.add_object();
        synapse.slots.set_formula("PositionX", Some("In1"));
        synapse.slots.set_formula("PositionY", Some("In2 * 2"));
        synapse.locals.push(Local {
            name: "both".to_owned(),
            expression: "In1 + In2 + engram.X".to_owned(),
        });
        (synapse, one, two)
    }

    #[test]
    fn a_wired_signal_names_its_input_and_the_formulas_follow() {
        let mut bench = Bench::new();
        let (mut synapse, one, two) = xy();
        synapse.copies.text = "In1 * 4\n  OffsetX = In1 * copy".to_owned();
        let node = bench.synapse(&synapse);
        bench.signal_into(axis(&left(), 1), (node, one));
        bench.signal_into(axis(&left(), 2), (node, two));

        assert_eq!(bench.sync(), 1);

        let now = bench.current(&synapse);
        assert_eq!(input_names(&now), ["Axis1", "Axis2"]);
        assert_eq!(now.slots.formula("PositionX"), Some("Axis1"));
        assert_eq!(now.slots.formula("PositionY"), Some("Axis2 * 2"));
        assert_eq!(now.locals[0].expression, "Axis1 + Axis2 + engram.X");
        assert_eq!(now.copies.text, "In1 * 4\n  OffsetX = Axis1 * copy");
        assert_eq!(bench.sync(), 0, "names already right change nothing");
    }

    #[test]
    fn two_signals_that_trade_places_trade_names_in_the_formulas_at_once() {
        let mut bench = Bench::new();
        let (synapse, one, two) = xy();
        let node = bench.synapse(&synapse);
        let old = DeviceIdentity::new(0x044f, 0x0404, None, "theirs");
        let stick = bench.add(NodeKind::Device(DeviceNode::new(old, "Warthog", 4, 8)));
        let numbers = [1, 2].map(|number| NonZeroU16::new(number).unwrap());
        for (number, pin) in numbers.into_iter().zip([one, two]) {
            bench.wire((stick, Port::Signal(SignalKind::Axis, number)), (node, pin));
        }
        let mine = DeviceNode::new(left(), "Stick", 2, 0);
        bench.vizlet.graph.change_device(stick, &mine);
        bench.sync();

        let line = bench.vizlet.graph.lines_to_match(stick)[0].1.id;
        assert!(bench.vizlet.graph.set_match(stick, line, Some(numbers[1])));
        bench.sync();

        let now = bench.current(&synapse);
        assert_eq!(input_names(&now), ["Axis2", "Axis1"]);
        assert_eq!(now.slots.formula("PositionX"), Some("Axis2"));
        assert_eq!(now.slots.formula("PositionY"), Some("Axis1 * 2"));

        bench.vizlet.graph.set_match(stick, line, None);
        bench.sync();
        let names = input_names(&bench.current(&synapse)).join(" ");
        assert!(names.contains("Axis1"), "the old name again: {names}");
        assert_eq!(bench.sync(), 0);
    }

    #[test]
    fn renaming_the_signal_renames_the_input_and_its_formulas() {
        let mut bench = Bench::new();
        let (synapse, one, _) = xy();
        let node = bench.synapse(&synapse);
        bench.signal_into(axis(&left(), 1), (node, one));
        bench.sync();

        let table = &bench.table;
        let number = NonZeroU16::MIN;
        let name = "Left roll".to_owned();
        bench
            .names
            .set_signal_name(&left(), SignalKind::Axis, number, table, name);
        bench.sync();

        let now = bench.current(&synapse);
        assert_eq!(input_names(&now), ["LeftRoll", "In2"]);
        assert_eq!(now.slots.formula("PositionX"), Some("LeftRoll"));
    }

    #[test]
    fn a_new_source_in_the_slot_renames_the_formulas() {
        let mut bench = Bench::new();
        let (synapse, one, _) = xy();
        let node = bench.synapse(&synapse);
        bench.signal_into(axis(&left(), 1), (node, one));
        bench.sync();
        let to = Endpoint {
            node,
            port: Port::Pin(one),
        };
        bench.vizlet.graph.disconnect(to);
        bench.signal_into(axis(&left(), 2), (node, one));

        bench.sync();

        let now = bench.current(&synapse);
        assert_eq!(input_names(&now)[0], "Axis2");
        assert_eq!(now.slots.formula("PositionX"), Some("Axis2"));
    }

    #[test]
    fn a_signal_named_like_the_vizlets_size_gets_a_number_and_formulas_keep_the_size() {
        let mut bench = Bench::new();
        let (mut synapse, one, _) = xy();
        synapse
            .slots
            .set_formula("PositionX", Some("In1 / VizletWidth"));
        synapse.input_mut(one).unwrap().name = "In1".to_owned();
        let node = bench.synapse(&synapse);
        bench.signal_into(axis(&left(), 1), (node, one));
        let (names, table) = (&mut bench.names, &bench.table);
        let named = "Vizlet Width".to_owned();
        names.set_signal_name(&left(), SignalKind::Axis, NonZeroU16::MIN, table, named);

        bench.sync();

        let now = bench.current(&synapse);
        assert_eq!(input_names(&now)[0], "VizletWidth_2");
        assert_eq!(
            now.slots.formula("PositionX"),
            Some("VizletWidth_2 / VizletWidth")
        );
    }

    #[test]
    fn a_clash_puts_the_device_in_front_until_it_is_gone() {
        let mut bench = Bench::new();
        let (synapse, one, two) = xy();
        let node = bench.synapse(&synapse);
        bench.signal_into(axis(&left(), 1), (node, one));
        bench.signal_into(axis(&right(), 1), (node, two));

        bench.sync();

        let now = bench.current(&synapse);
        assert_eq!(
            input_names(&now),
            ["D3344_080E2000_Axis1", "D3344_03F5_Axis1"]
        );
        assert_eq!(now.slots.formula("PositionY"), Some("D3344_03F5_Axis1 * 2"));

        let to = Endpoint {
            node,
            port: Port::Pin(two),
        };
        bench.vizlet.graph.disconnect(to);
        bench.sync();

        let now = bench.current(&synapse);
        assert_eq!(input_names(&now)[0], "Axis1");
        assert_eq!(now.slots.formula("PositionX"), Some("Axis1"));
    }

    #[test]
    fn a_clash_between_named_devices_puts_their_names_in_front() {
        let mut bench = Bench::new();
        let (synapse, one, two) = xy();
        let node = bench.synapse(&synapse);
        bench.signal_into(axis(&left(), 1), (node, one));
        bench.signal_into(axis(&right(), 1), (node, two));
        for (device, name) in [(left(), "Left stick"), (right(), "Right stick")] {
            let (names, table) = (&mut bench.names, &bench.table);
            names.set_device_name(&device, table, name.to_owned());
            let kind = SignalKind::Axis;
            names.set_signal_name(&device, kind, NonZeroU16::MIN, table, "Roll".to_owned());
        }

        bench.sync();

        let now = bench.current(&synapse);
        assert_eq!(input_names(&now), ["LeftStick_Roll", "RightStick_Roll"]);
        assert_eq!(now.slots.formula("PositionY"), Some("RightStick_Roll * 2"));
    }

    #[test]
    fn a_name_a_local_has_gets_a_number() {
        let mut bench = Bench::new();
        let (mut synapse, one, two) = xy();
        synapse.locals.push(Local {
            name: "Axis1".to_owned(),
            expression: "0".to_owned(),
        });
        let node = bench.synapse(&synapse);
        bench.signal_into(axis(&left(), 1), (node, one));
        bench.signal_into(axis(&left(), 2), (node, two));

        bench.sync();

        assert_eq!(input_names(&bench.current(&synapse)), ["Axis1_2", "Axis2"]);
    }

    /// StarCalc's own words are lower case and names from sources start with a capital, so
    /// "time" can only clash once typed by hand; `is_allowed` still guards it.
    #[test]
    fn a_word_starcalc_keeps_is_not_allowed() {
        assert!(!is_allowed("time"));
        assert!(is_allowed("Time"));
    }

    /// A YouTube node with its Super Chat's trigger, and that trigger.
    fn youtube(bench: &mut Bench, is_read_by_name: bool) -> (NodeId, Port) {
        let mut node = starvizion_model::PluginNode::new("youtube", "YouTube");
        node.switch("superchat.showing", is_read_by_name);
        node.add_trigger("superchat.showing");
        let (id, _) = node.triggers().next().unwrap();
        (bench.add(NodeKind::Plugin(node)), Port::Trigger(id))
    }

    /// Plugs the plugin at `node` into the Synapse at `synapse`, which then reads its items by name.
    fn attach(bench: &mut Bench, node: NodeId, synapse: NodeId) {
        let end = |node, port| Endpoint { node, port };
        let (from, to) = (end(node, Port::Fixed), end(synapse, Port::Plugin));
        let graph = &mut bench.vizlet.graph;
        graph.connect(from, to, &bench.library).unwrap();
    }

    #[test]
    fn a_trigger_is_named_by_its_plugin_and_shares_the_name_with_its_own_item() {
        let mut bench = Bench::new();
        let mut synapse = Synapse::new("Alert");
        let on = synapse.add_input("On", ValueType::Boolean);
        synapse.slots.set_formula("Visible", Some("On"));
        let node = bench.synapse(&synapse);
        let trigger = youtube(&mut bench, true);
        bench.wire(trigger, (node, on));
        attach(&mut bench, trigger.0, node);

        assert_eq!(bench.sync(), 1);
        let named = bench.current(&synapse);
        assert_eq!(input_names(&named), ["YouTubeSuperchatShowing"]);
        let formula = named.slots.formula("Visible");
        assert_eq!(formula, Some("YouTubeSuperchatShowing"));
        assert_eq!(bench.sync(), 0);
    }

    #[test]
    fn a_trigger_of_another_youtube_leaves_the_name_to_the_one_read_by_name() {
        use crate::synapse_rows::plug_row;
        let mut bench = Bench::new();
        let mut synapse = Synapse::new("Alert");
        let object = synapse.add_object();
        let typed = "YouTubeSuperchatShowing ? 1 : 0";
        synapse.slots.set_formula("PositionX", Some(typed));
        let node = bench.synapse(&synapse);
        let mut circle = starvizion_model::Engram::new(
            "Circle",
            starvizion_model::Preset::named("Circle").unwrap(),
            starvizion_model::Look::solid(starvizion_model::Rgba::WHITE),
        );
        circle.set_in_synapse(starvizion_model::FIELD_FILL, true);
        bench.library.insert_engram(circle.clone());
        let circle = bench.add(NodeKind::Engram(circle.id()));
        bench.wire((circle, Port::Fixed), (node, object));
        let (by_name, _) = youtube(&mut bench, true);
        attach(&mut bench, by_name, node);
        let (other, port) = youtube(&mut bench, false);

        let from = Endpoint { node: other, port };
        let on_row = (node, starvizion_model::FIELD_FILL);
        let (graph, library) = (&mut bench.vizlet.graph, &mut bench.library);
        plug_row(graph, library, on_row, from, "YouTubeSuperchatShowing").unwrap();
        assert_eq!(bench.sync(), 0, "it had the right name from the start");
        let named = bench.current(&synapse);
        assert_eq!(input_names(&named), ["YouTubeSuperchatShowing_2"]);
        assert_eq!(named.slots.formula("PositionX"), Some(typed));
    }
}
