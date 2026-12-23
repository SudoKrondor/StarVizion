//! A wired input is named by what feeds it (D43): a Signal by its name in the device names, a
//! data source's field by the field (D53), a Synapse output by its own name. When the source is renamed or replaced, the input and every
//! formula of its Synapse that reads it follow. Run on the Vizlets that are loaded (a window or
//! a tab open), so other files are never rewritten for a rename.

use std::collections::HashSet;

use starvizion_model::{
    Endpoint, Graph, Library, NodeId, NodeKind, PinId, Port, Signal, Slots, SourceSignal, Synapse,
    Vizlet, file_safe_name,
};
use starvizion_starcalc::{self as starcalc, Context};

use crate::device_names::{DeviceNames, numbered};
use crate::signal_table::SignalTable;
use crate::synapse_check::{formula_name, numbered_name};

/// The name a source gives an input, plainly and with something in front for a clash.
#[derive(Debug, Clone, PartialEq)]
struct Wanted {
    pin: PinId,
    plain: String,
    /// With the device ID in front for a Signal (`D3344_080E2000_Axis1`), the Synapse's name for
    /// a Synapse output (`Throttle_Out`).
    prefixed: String,
}

/// The Synapses of `vizlet` whose inputs are not named after their sources, renamed, with their
/// formulas changed to the new names. Empty when every name is as it should be.
pub fn sync(
    vizlet: &Vizlet,
    library: &Library,
    names: &DeviceNames,
    table: &SignalTable,
) -> Vec<Synapse> {
    let graph = &vizlet.graph;
    graph
        .nodes()
        .iter()
        .filter_map(|node| match node.kind {
            NodeKind::Synapse(id) => {
                let synapse = library.synapse(id)?;
                let wanted = wanted_names(graph, node.id, synapse, library, names, table);
                renamed(synapse, &wanted)
            }
            _ => None,
        })
        .collect()
}

/// What each wired input of the Synapse at `node` should be called by its source.
fn wanted_names(
    graph: &Graph,
    node: NodeId,
    synapse: &Synapse,
    library: &Library,
    names: &DeviceNames,
    table: &SignalTable,
) -> Vec<Wanted> {
    let mut wanted = Vec::new();
    for input in synapse.inputs() {
        let Some(wire) = graph
            .wires()
            .iter()
            .find(|wire| wire.to.node == node && wire.to.port == Port::Pin(input.id()))
        else {
            continue;
        };
        if let Some(name) = vizlet_output_name(wire.from) {
            wanted.push(Wanted {
                pin: input.id(),
                plain: name.to_owned(),
                prefixed: name.to_owned(),
            });
            continue;
        }
        let Some(from) = graph.node(wire.from.node) else {
            continue;
        };
        let source = match (&from.kind, wire.from.port) {
            (NodeKind::Signal(signal), _) => signal_names(signal, names, table),
            (NodeKind::Source(signal), _) => Some(source_names(signal)),
            (NodeKind::Synapse(id), Port::Pin(pin)) => library
                .synapse(*id)
                .and_then(|source| output_names(source, pin)),
            _ => None,
        };
        if let Some((plain, prefixed)) = source {
            wanted.push(Wanted {
                pin: input.id(),
                plain,
                prefixed,
            });
        }
    }
    wanted
}

/// The name an input fed by one of the Vizlet node's outputs gets, and the piece's name on the
/// node: `VizletWidth`, `VizletHeight` (D50). `None` for any other output.
pub fn vizlet_output_name(from: Endpoint) -> Option<&'static str> {
    if from.node != NodeId::VIZLET {
        return None;
    }
    match from.port {
        Port::VizletWidth => Some("VizletWidth"),
        Port::VizletHeight => Some("VizletHeight"),
        Port::Fixed | Port::Pin(_) => None,
    }
}

/// A Signal's name for a pin: the user's name for it, else `Axis1`; and with its device ID.
fn signal_names(
    signal: &Signal,
    names: &DeviceNames,
    table: &SignalTable,
) -> Option<(String, String)> {
    let plain = piece_name(signal, names, table);
    let device = &signal.device;
    // WHY: a StarCalc name cannot start with a digit, so a fixed letter goes first (D43).
    let id = match device.serial().map(formula_part) {
        Some(serial) if !serial.is_empty() => format!("D{:04X}_{serial}", device.vendor_id()),
        _ => format!("D{:04X}_{:04X}", device.vendor_id(), device.product_id()),
    };
    Some((plain.clone(), format!("{id}_{plain}")))
}

/// A Signal's piece name, the plain name an input it feeds gets: its name in the device names
/// as a StarCalc name, else `Axis1`, `Button3`.
pub fn piece_name(signal: &Signal, names: &DeviceNames, table: &SignalTable) -> String {
    let own = numbered(signal.kind, signal.number);
    let given = names.signal_name(&signal.device, signal.kind, signal.number, table);
    given
        .map(formula_name)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| formula_name(&own))
}

/// A data source field's name for a pin, and with its source in front:
/// `SuperchatAuthor`, `YouTube_SuperchatAuthor`.
fn source_names(signal: &SourceSignal) -> (String, String) {
    let plain = source_piece_name(signal);
    let source = signal.data_source().map_or_else(
        || formula_name(&signal.source),
        |source| source.name.to_owned(),
    );
    let prefixed = format!("{source}_{plain}");
    (plain, prefixed)
}

/// A data source field's piece name, the plain name an input it feeds gets: the field as a
/// StarCalc name, `superchat.author` as `SuperchatAuthor`. Fields keep their own names: they
/// are not renamed.
pub fn source_piece_name(signal: &SourceSignal) -> String {
    formula_name(&signal.field)
}

/// A Synapse output's name for a pin, and with its Synapse's name in front.
fn output_names(source: &Synapse, pin: PinId) -> Option<(String, String)> {
    let output = source.outputs().iter().find(|output| output.id() == pin)?;
    let plain = Some(formula_name(&output.name))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Out".to_owned());
    let synapse = formula_name(&source.name);
    let prefixed = if synapse.is_empty() {
        plain.clone()
    } else {
        format!("{synapse}_{plain}")
    };
    Some((plain, prefixed))
}

/// The letters, digits and `_` of a serial, which go into a name as they are.
fn formula_part(serial: &str) -> String {
    file_safe_name(serial)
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
/// A name two wired inputs want gets its prefix on both; one still tied, or taken by a local, an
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
        let name = (1..)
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

/// Renames the names in every formula of `synapse`: its locals, outputs and slots. An input's
/// default is a plain value and names nothing.
pub fn rename_in_formulas(synapse: &mut Synapse, renames: &[(&str, &str)]) {
    if renames.is_empty() {
        return;
    }
    let apply = |text: &mut String| {
        if let Some(new) = starcalc::rename_names(text, renames) {
            *text = new;
        }
    };
    for local in &mut synapse.locals {
        apply(&mut local.expression);
    }
    let outputs: Vec<PinId> = synapse.outputs().iter().map(|output| output.id()).collect();
    for pin in outputs {
        if let Some(output) = synapse.output_mut(pin) {
            apply(&mut output.expression);
        }
    }
    slot_formulas(&mut synapse.slots, apply);
}

fn slot_formulas(slots: &mut Slots, mut apply: impl FnMut(&mut String)) {
    let Slots {
        x,
        y,
        rotation,
        color,
        glow,
        opacity,
        text,
        settings,
        ..
    } = slots;
    for formula in [x, y, rotation, color, glow, opacity, text]
        .into_iter()
        .flatten()
    {
        apply(formula);
    }
    for setting in settings {
        apply(&mut setting.formula);
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU16;

    use starvizion_input::{DeviceInfo, DeviceKey, InputEvent};
    use starvizion_model::{
        CaptureBackground, DeviceIdentity, Endpoint, GraphPosition, Local, SignalKind, ValueType,
        WindowPosition, WindowSettings, WindowSize,
    };

    use super::*;

    fn left() -> DeviceIdentity {
        DeviceIdentity::new(0x3344, 0x83f4, Some("080E2000"), "a")
    }

    fn right() -> DeviceIdentity {
        DeviceIdentity::new(0x3344, 0x03f5, None, "b")
    }

    fn axis(device: &DeviceIdentity, number: u16) -> Signal {
        Signal {
            device: device.clone(),
            kind: SignalKind::Axis,
            number: NonZeroU16::new(number).unwrap(),
        }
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
                names: DeviceNames::unsaved(),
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

        fn signal_into(&mut self, signal: Signal, to: (NodeId, PinId)) -> NodeId {
            let node = self.add(NodeKind::Signal(signal));
            self.wire((node, Port::Fixed), to);
            node
        }

        /// Runs the sync, keeps what it changed, and returns how many Synapses changed.
        fn sync(&mut self) -> usize {
            let changed = sync(&self.vizlet, &self.library, &self.names, &self.table);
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
        synapse.slots.x = Some("In1".to_owned());
        synapse.slots.y = Some("In2 * 2".to_owned());
        synapse.locals.push(Local {
            name: "both".to_owned(),
            expression: "In1 + In2 + engram.X".to_owned(),
        });
        (synapse, one, two)
    }

    #[test]
    fn a_wired_signal_names_its_input_and_the_formulas_follow() {
        let mut bench = Bench::new();
        let (synapse, one, two) = xy();
        let node = bench.synapse(&synapse);
        bench.signal_into(axis(&left(), 1), (node, one));
        bench.signal_into(axis(&left(), 2), (node, two));

        assert_eq!(bench.sync(), 1);

        let now = bench.current(&synapse);
        assert_eq!(input_names(&now), ["Axis1", "Axis2"]);
        assert_eq!(now.slots.x.as_deref(), Some("Axis1"));
        assert_eq!(now.slots.y.as_deref(), Some("Axis2 * 2"));
        assert_eq!(now.locals[0].expression, "Axis1 + Axis2 + engram.X");
        assert_eq!(bench.sync(), 0, "names already right change nothing");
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
        assert_eq!(now.slots.x.as_deref(), Some("LeftRoll"));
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
        assert_eq!(now.slots.x.as_deref(), Some("Axis2"));
    }

    #[test]
    fn a_youtube_field_names_its_input_after_the_field() {
        let mut bench = Bench::new();
        let mut synapse = Synapse::new("Banner");
        let author = synapse.add_input("In1", ValueType::Text);
        let showing = synapse.add_input("In2", ValueType::Boolean);
        let node = bench.synapse(&synapse);
        let field = |name| NodeKind::Source(SourceSignal::new("youtube", name));
        let from = bench.add(field("superchat.author"));
        bench.wire((from, Port::Fixed), (node, author));
        let from = bench.add(field("superchat.showing"));
        bench.wire((from, Port::Fixed), (node, showing));

        bench.sync();

        let now = bench.current(&synapse);
        assert_eq!(input_names(&now), ["SuperchatAuthor", "SuperchatShowing"]);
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
        assert_eq!(now.slots.y.as_deref(), Some("D3344_03F5_Axis1 * 2"));

        let to = Endpoint {
            node,
            port: Port::Pin(two),
        };
        bench.vizlet.graph.disconnect(to);
        bench.sync();

        let now = bench.current(&synapse);
        assert_eq!(input_names(&now)[0], "Axis1");
        assert_eq!(now.slots.x.as_deref(), Some("Axis1"));
    }

    #[test]
    fn a_synapse_output_names_the_input_it_feeds() {
        let mut bench = Bench::new();
        let mut first = Synapse::new("Throttle");
        let out = first.add_output("Out", ValueType::Number, "1");
        let mut other = Synapse::new("Brake");
        let other_out = other.add_output("Out", ValueType::Number, "0");
        let (second, one, two) = xy();
        let first_node = bench.synapse(&first);
        let other_node = bench.synapse(&other);
        let node = bench.synapse(&second);
        bench.wire((first_node, Port::Pin(out)), (node, one));
        bench.sync();
        assert_eq!(input_names(&bench.current(&second)), ["Out", "In2"]);

        bench.wire((other_node, Port::Pin(other_out)), (node, two));
        bench.sync();

        let now = bench.current(&second);
        assert_eq!(input_names(&now), ["Throttle_Out", "Brake_Out"]);
        assert_eq!(now.slots.x.as_deref(), Some("Throttle_Out"));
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
}
