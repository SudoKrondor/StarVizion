//! A device as the graph and Input sources show it: what its node keeps, the names and the icon
//! the user gave it, and what it does now (D64). While a device is known its own names are shown;
//! a node of one that is not shows the names it was saved with.

use std::num::NonZeroU16;
use std::ops::RangeInclusive;

use starvizion_input::{SignalKind, SignalValue};
use starvizion_model::{
    DeviceIcon, DeviceIdentity, DeviceNode, Graph, Node, NodeId, NodeKind, Section, SignalNaming,
    button_group,
};

use crate::device_icon;
use crate::device_names::{DeviceNames, numbered};
use crate::signal_table::{DeviceEntry, OnPort, SignalTable};
use crate::synapse_check::formula_name;

/// The devices and what the user calls them, for one graph.
#[derive(Clone, Copy)]
pub struct Devices<'a> {
    pub names: &'a DeviceNames,
    pub table: &'a SignalTable,
    /// The different devices on the graph ([`Graph::device_identities`]); empty away from one.
    pub on_graph: &'a [DeviceIdentity],
}

/// Whether a node's device is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    Connected,
    /// The user's own, and not there now.
    Unplugged,
    /// One the user never had (D65).
    Missing,
}

impl Presence {
    /// Said beside the question mark; `None` while there is nothing to say.
    pub fn word(self) -> Option<&'static str> {
        match self {
            Presence::Connected => None,
            Presence::Unplugged => Some("unplugged"),
            Presence::Missing => Some("missing"),
        }
    }
}

/// The node on `graph` of the connected `device`, if it has one.
pub fn node_of(graph: &Graph, device: &DeviceIdentity, table: &SignalTable) -> Option<NodeId> {
    let on_graph = graph.device_identities();
    let wanted = table.tab_of(device, OnPort::Any)?;
    let found = graph.nodes().iter().find(|node| match &node.kind {
        NodeKind::Device(node) => {
            table.tab_of(&node.device, port_of(&node.device, &on_graph)) == Some(wanted)
        }
        _ => false,
    });
    found.map(|node| node.id)
}

/// Which port `device` must be on, on a graph with the devices `on_graph`: one device never
/// drives the nodes of two (Alan, 2026-12-25).
pub fn port_of(device: &DeviceIdentity, on_graph: &[DeviceIdentity]) -> OnPort {
    if device.needs_its_port(on_graph) {
        OnPort::Own
    } else {
        OnPort::Any
    }
}

impl<'a> Devices<'a> {
    /// The user's name for a device.
    pub fn name<'b>(&'b self, node: &'b DeviceNode) -> Option<&'b str> {
        if let Some(device) = self.known_as(node) {
            return self.names.device_name(device, self.table);
        }
        Some(node.name.as_str()).filter(|name| !name.trim().is_empty())
    }

    /// What a device is called: the user's name for it, else what it calls itself.
    pub fn title(&self, node: &DeviceNode) -> String {
        if let Some(name) = self.name(node) {
            return name.to_owned();
        }
        if node.model.trim().is_empty() {
            let device = &node.device;
            return format!("{:04x}:{:04x}", device.vendor_id(), device.product_id());
        }
        node.model.clone()
    }

    /// The user's name for one Signal of a device.
    pub fn signal_name<'b>(
        &'b self,
        node: &'b DeviceNode,
        kind: SignalKind,
        number: NonZeroU16,
    ) -> Option<&'b str> {
        if let Some(device) = self.known_as(node) {
            return self.names.signal_name(device, kind, number, self.table);
        }
        node.signal_name(kind, number)
            .filter(|name| !name.trim().is_empty())
    }

    /// A Signal's piece name, the plain name an input it feeds gets: the user's name for it as a
    /// StarCalc name, else `Axis1`, `Button3`.
    pub fn piece_name(&self, node: &DeviceNode, kind: SignalKind, number: NonZeroU16) -> String {
        piece_name(self.signal_name(node, kind, number), kind, number)
    }

    /// The icon the user picked for a device, else the one guessed from its model.
    pub fn icon(&self, node: &DeviceNode) -> DeviceIcon {
        self.known_as(node)
            .and_then(|device| self.names.icon(device, self.table))
            .unwrap_or_else(|| device_icon::guess(&node.model))
    }

    pub fn is_connected(&self, node: &DeviceNode) -> bool {
        self.entry(node).is_some_and(DeviceEntry::is_connected)
    }

    pub fn presence(&self, node: &DeviceNode) -> Presence {
        if self.is_connected(node) {
            Presence::Connected
        } else if self.known_as(node).is_some() {
            Presence::Unplugged
        } else {
            Presence::Missing
        }
    }

    /// The device as the user's names have it, to look them up and change them; `None` for one
    /// the user never had, whose names are not theirs to change.
    pub fn known_as<'b>(&'b self, node: &'b DeviceNode) -> Option<&'b DeviceIdentity> {
        let entry = self.entry(node);
        let device = entry.map_or(&node.device, |entry| &entry.identity);
        let is_known = if entry.is_none() && self.port(node) == OnPort::Own {
            // WHY: one on another port may be the other one, whose names are not this one's.
            self.names.has(device)
        } else {
            self.names.knows(device, self.table)
        };
        is_known.then_some(device)
    }

    /// The connected devices that may be the one of `node`, on another port than it was, and
    /// that no other node has. Nothing is guessed: the node asks (Alan, 2026-12-25).
    pub fn maybe(&self, node: &DeviceNode) -> Vec<&'a DeviceEntry> {
        if self.port(node) == OnPort::Any || self.is_connected(node) {
            return Vec::new();
        }
        let table = self.table;
        let others = self.on_graph.iter().filter(|other| **other != node.device);
        let taken: Vec<usize> = others
            .filter_map(|other| table.tab_of(other, port_of(other, self.on_graph)))
            .collect();
        let entries = table.devices().iter().enumerate();
        entries
            .filter(|(tab, entry)| {
                entry.is_connected() && node.device.matches(&entry.identity) && !taken.contains(tab)
            })
            .map(|(_, entry)| entry)
            .collect()
    }

    /// The device's place in the table, if it was there since StarVizion started.
    pub fn tab(&self, node: &DeviceNode) -> Option<usize> {
        self.table.tab_of(&node.device, self.port(node))
    }

    fn port(&self, node: &DeviceNode) -> OnPort {
        port_of(&node.device, self.on_graph)
    }

    /// What a Signal does now, or did last; at rest if its device was not there since StarVizion
    /// started.
    pub fn axis(&self, node: &DeviceNode, number: NonZeroU16) -> f64 {
        let device = (&node.device, self.port(node));
        match self.table.value(device, SignalKind::Axis, number) {
            Some(SignalValue::Axis(value)) => value,
            _ => 0.0,
        }
    }

    /// As [`Devices::axis`], for a button.
    pub fn is_pressed(&self, node: &DeviceNode, number: NonZeroU16) -> bool {
        let device = (&node.device, self.port(node));
        let value = self.table.value(device, SignalKind::Button, number);
        value == Some(SignalValue::Button(true))
    }

    /// Whether any of the buttons in `numbers` is pressed.
    pub fn any_pressed(&self, node: &DeviceNode, mut numbers: RangeInclusive<u16>) -> bool {
        numbers.any(|number| {
            NonZeroU16::new(number).is_some_and(|number| self.is_pressed(node, number))
        })
    }

    /// The node a device gets when it is put on a graph.
    pub fn new_node(&self, entry: &DeviceEntry) -> DeviceNode {
        let count = |length: usize| {
            u16::try_from(length).expect(
                "the input layer numbers at most u8::MAX axes and buttons plus four per hat",
            )
        };
        let (axes, buttons) = (count(entry.axes.len()), count(entry.buttons.len()));
        let mut node = DeviceNode::new(entry.identity.clone(), &entry.name, axes, buttons);
        self.refresh(&mut node, &[]);
        node
    }

    /// `graph` with what its device nodes keep of their devices as it is now: the model, the
    /// counts, and the names, of the Signals only those in use. `None` if nothing changed.
    pub fn refreshed(&self, graph: &Graph) -> Option<Graph> {
        let mut changed: Option<Graph> = None;
        for node in graph.nodes() {
            let NodeKind::Device(before) = &node.kind else {
                continue;
            };
            let mut after = before.clone();
            self.refresh(&mut after, &graph.signals_in_use(node.id));
            if after != *before {
                let graph = changed.get_or_insert_with(|| graph.clone());
                *graph.device_mut(node.id).expect("a node of this graph") = after;
            }
        }
        changed
    }

    fn refresh(&self, node: &mut DeviceNode, in_use: &[(SignalKind, NonZeroU16)]) {
        if let Some(entry) = self.entry(node) {
            node.model.clone_from(&entry.name);
            // WHY: a count too large for a node is not a device's; `new_node` has the reason.
            node.axes = u16::try_from(entry.axes.len()).unwrap_or(node.axes);
            node.buttons = u16::try_from(entry.buttons.len()).unwrap_or(node.buttons);
        }
        let name = self.name(node).unwrap_or_default().trim().to_owned();
        let signals = in_use.iter().filter_map(|&(kind, number)| {
            let name = self.signal_name(node, kind, number)?.trim().to_owned();
            Some(SignalNaming { kind, number, name })
        });
        node.signals = signals.collect();
        node.name = name;
    }

    /// The device as it is now, or was when it was last there.
    pub fn entry(&self, node: &DeviceNode) -> Option<&'a DeviceEntry> {
        Some(&self.table.devices()[self.tab(node)?])
    }
}

/// `name` as a StarCalc name, else the Signal's number as one: `Axis1`, `Button3`.
pub fn piece_name(name: Option<&str>, kind: SignalKind, number: NonZeroU16) -> String {
    name.map(formula_name)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| formula_name(&numbered(kind, number)))
}

/// Which device it is, as its node and the Selected Node tab list it.
pub fn info(device: &DeviceNode) -> [(&'static str, String); 5] {
    let identity = &device.device;
    let count = |count: u16, one: &str, many: &str| match count {
        1 => format!("1 {one}"),
        count => format!("{count} {many}"),
    };
    let axes = count(device.axes, "axis", "axes");
    let buttons = count(device.buttons, "button", "buttons");
    let serial = identity.serial().unwrap_or("none");
    [
        ("Device", device.model.clone()),
        ("VID", format!("{:04x}", identity.vendor_id())),
        ("PID", format!("{:04x}", identity.product_id())),
        ("Serial", serial.to_owned()),
        ("Has", format!("{axes}, {buttons}")),
    ]
}

/// The numbers of a device's Signals of one kind, and of any Signal in use that it no longer has.
pub fn numbers(
    device: &DeviceNode,
    kind: SignalKind,
    in_use: &[(SignalKind, NonZeroU16)],
) -> Vec<NonZeroU16> {
    let count = match kind {
        SignalKind::Axis => device.axes,
        SignalKind::Button => device.buttons,
    };
    let more = in_use
        .iter()
        .filter(|(used, number)| *used == kind && number.get() > count)
        .map(|&(_, number)| number);
    (1..=count)
        .filter_map(NonZeroU16::new)
        .chain(more)
        .collect()
}

/// The Signals a device's node has a pin for, the axes first. One with a wire always has, so no wire
/// ends in nothing (D64); the node may still fold a button's row away (D100). With `in_use_only`, no
/// other one does.
pub fn shown_signals(
    node: &Node,
    device: &DeviceNode,
    in_use: &[(SignalKind, NonZeroU16)],
    in_use_only: bool,
) -> Vec<(SignalKind, NonZeroU16)> {
    let is_open = |kind, number| {
        let (section, group_open) = match kind {
            SignalKind::Axis => (Section::Axes, true),
            SignalKind::Button => {
                let group = button_group(number);
                (Section::Buttons, device.open_groups.contains(&group))
            }
        };
        !in_use_only && group_open && !node.folded.contains(&section)
    };
    [SignalKind::Axis, SignalKind::Button]
        .into_iter()
        .flat_map(|kind| {
            let numbers = numbers(device, kind, in_use).into_iter();
            numbers.map(move |number| (kind, number))
        })
        .filter(|&(kind, number)| in_use.contains(&(kind, number)) || is_open(kind, number))
        .collect()
}

#[cfg(test)]
mod tests {
    use starvizion_input::{DeviceInfo, DeviceKey, InputEvent, SignalId};
    use starvizion_model::{GraphPosition, Library};

    use super::*;

    const AXIS: SignalKind = SignalKind::Axis;
    const BUTTON: SignalKind = SignalKind::Button;

    fn number(number: u16) -> NonZeroU16 {
        NonZeroU16::new(number).unwrap()
    }

    fn stick() -> DeviceIdentity {
        DeviceIdentity::new(0x3344, 0x83f4, Some("A1"), "a")
    }

    fn table() -> SignalTable {
        let mut table = SignalTable::default();
        table.apply(InputEvent::DeviceAdded(DeviceInfo {
            key: DeviceKey::new(1),
            name: "Gladiator".to_owned(),
            identity: stick(),
            axes: vec![0.0; 6],
            buttons: vec![false; 20],
        }));
        table
    }

    /// A graph with a device node made from the table's one device.
    fn graph(devices: Devices) -> (Graph, starvizion_model::NodeId) {
        let mut graph = Graph::default();
        let node = devices.new_node(&devices.table.devices()[0]);
        let kind = NodeKind::Device(node);
        let id = graph
            .add_node(kind, GraphPosition::default(), &Library::default())
            .unwrap();
        (graph, id)
    }

    fn shown(graph: &Graph, in_use: &[(SignalKind, NonZeroU16)]) -> Vec<(SignalKind, NonZeroU16)> {
        let node = &graph.nodes()[0];
        let NodeKind::Device(device) = &node.kind else {
            panic!("the one node is the device");
        };
        shown_signals(node, device, in_use, device.in_use_only)
    }

    #[test]
    fn a_new_node_has_every_axis_and_the_first_eight_buttons_open() {
        let (names, table) = (DeviceNames::default(), table());
        let (graph, _) = graph(Devices {
            names: &names,
            table: &table,
            on_graph: &[],
        });
        let shown = shown(&graph, &[]);
        let count = |kind| shown.iter().filter(|signal| signal.0 == kind).count();
        assert_eq!((count(AXIS), count(BUTTON)), (6, 8));
    }

    #[test]
    fn folding_and_in_use_only_never_hide_a_signal_with_a_wire() {
        let (names, table) = (DeviceNames::default(), table());
        let (mut graph, id) = graph(Devices {
            names: &names,
            table: &table,
            on_graph: &[],
        });
        // Button 40 is one the device no longer has.
        let in_use = [
            (AXIS, number(2)),
            (BUTTON, number(12)),
            (BUTTON, number(40)),
        ];

        for section in [Section::Axes, Section::Buttons] {
            graph.toggle_section(id, section).unwrap();
        }
        assert_eq!(shown(&graph, &in_use), in_use);

        for section in [Section::Axes, Section::Buttons] {
            graph.toggle_section(id, section).unwrap();
        }
        graph.device_mut(id).unwrap().in_use_only = true;
        assert_eq!(shown(&graph, &in_use), in_use);

        graph.device_mut(id).unwrap().in_use_only = false;
        assert!(shown(&graph, &in_use).contains(&(BUTTON, number(12))));
        assert!(!shown(&graph, &in_use).contains(&(BUTTON, number(13))));
    }

    #[test]
    fn a_pressed_button_lights_its_group_and_no_other() {
        let (names, mut table) = (DeviceNames::default(), table());
        table.apply(InputEvent::SignalChanged {
            signal: SignalId {
                device: DeviceKey::new(1),
                kind: BUTTON,
                number: number(12),
            },
            value: SignalValue::Button(true),
        });
        let devices = Devices {
            names: &names,
            table: &table,
            on_graph: &[],
        };
        let node = devices.new_node(&table.devices()[0]);
        let groups = [1..=8, 9..=16, 17..=20];
        let lit = groups.map(|group| devices.any_pressed(&node, group));
        assert_eq!(lit, [false, true, false]);
        assert!(devices.any_pressed(&node, 1..=20));
    }

    #[test]
    fn a_node_keeps_the_names_for_someone_without_the_device() {
        let table = table();
        let mut names = DeviceNames::default();
        names.set_device_name(&stick(), &table, "Left ".to_owned());
        let devices = Devices {
            names: &names,
            table: &table,
            on_graph: &[],
        };
        let (graph, id) = graph(devices);
        assert_eq!(graph.label(id, &Library::default()), "Left");
        assert_eq!(devices.refreshed(&graph), None);

        names.set_device_name(&stick(), &table, "Right".to_owned());
        let devices = Devices {
            names: &names,
            table: &table,
            on_graph: &[],
        };
        let mut graph = devices.refreshed(&graph).unwrap();
        graph.device_mut(id).unwrap().signals.push(SignalNaming {
            kind: AXIS,
            number: number(1),
            name: "Roll".to_owned(),
        });

        // Another computer: neither the device nor its names.
        let (names, table) = (DeviceNames::default(), SignalTable::default());
        let away = Devices {
            names: &names,
            table: &table,
            on_graph: &[],
        };
        let NodeKind::Device(node) = &graph.nodes()[0].kind else {
            panic!("the one node is the device");
        };
        assert_eq!(away.title(node), "Right");
        assert_eq!(away.piece_name(node, AXIS, number(1)), "Roll");
        assert_eq!(away.piece_name(node, AXIS, number(2)), "Axis2");
        assert_eq!((node.axes, node.buttons), (6, 20));
    }

    #[test]
    fn a_device_without_a_name_is_called_by_its_model() {
        let (names, table) = (DeviceNames::default(), table());
        let devices = Devices {
            names: &names,
            table: &table,
            on_graph: &[],
        };
        let node = devices.new_node(&table.devices()[0]);
        assert_eq!(devices.title(&node), "Gladiator");
    }
}
